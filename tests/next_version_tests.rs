use pixelcircuit::core::breadboard::BreadboardKind;
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::electrical::{
    component_ratings, compute_component_stress, size_scale_bounds, StressLevel, StressMetric,
};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::transient::advance_component_damage;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn led_overload_damages_without_resistor_and_is_protected_by_series_resistor() {
    let catalog = ComponentCatalog::new();

    // Case 1: 9V direct across LED without current-limiting resistor -> overload -> burnout
    let mut topo_raw = TopologyStore::new();
    let vdc = topo_raw
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_raw.set_component_param(vdc, "voltage", 9.0);
    topo_raw.set_component_param(vdc, "r_internal", 0.0);

    let led = topo_raw
        .add_component("led_red", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo_raw
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo_raw
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(led, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_raw
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(led, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_raw
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_raw = compile_netlist(&topo_raw, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol_raw = solve_dc(&topo_raw, &nl_raw, &catalog, &mut ws).unwrap();
    assert!(sol_raw.component_readings[&led].over_current_limit);

    let led_def = catalog.by_id("led_red").unwrap();
    let led_comp = topo_raw.component(led).unwrap();
    let led_r = &sol_raw.component_readings[&led];
    let stress_raw = compute_component_stress(
        led_def.electrical.model,
        &led_comp.params,
        led_def.electrical.max_power_watts,
        led_r.voltage_drop,
        led_r.current_amps,
        led_r.power_watts,
        led_comp.damage,
        led_comp.damaged,
    )
    .unwrap();
    assert_eq!(stress_raw.level, StressLevel::Overloaded);
    assert!(stress_raw.utilization > 1.0);

    let mut burned = false;
    for _ in 0..40 {
        let events = advance_component_damage(&mut topo_raw, &sol_raw, &catalog, 0.25);
        if events.iter().any(|(id, _)| *id == led) {
            burned = true;
            break;
        }
    }
    assert!(burned, "LED without series resistor should fail from overload");
    assert!(topo_raw.component(led).unwrap().damaged);

    // Failed LED behaves as open circuit in DC solver
    let sol_failed = solve_dc(&topo_raw, &nl_raw, &catalog, &mut ws).unwrap();
    assert!(sol_failed.component_readings[&led].current_amps.abs() < 1e-6);
    assert_eq!(sol_failed.component_readings[&led].led_brightness, 0.0);
    let led_failed_c = topo_raw.component(led).unwrap();
    let led_failed_r = &sol_failed.component_readings[&led];
    let stress_failed = compute_component_stress(
        led_def.electrical.model,
        &led_failed_c.params,
        led_def.electrical.max_power_watts,
        led_failed_r.voltage_drop,
        led_failed_r.current_amps,
        led_failed_r.power_watts,
        led_failed_c.damage,
        led_failed_c.damaged,
    )
    .unwrap();
    assert_eq!(stress_failed.level, StressLevel::Damaged);

    // Repair restores normal LED conduction
    assert!(topo_raw.repair_component(led));
    assert!(!topo_raw.component(led).unwrap().damaged);
    let sol_repaired = solve_dc(&topo_raw, &nl_raw, &catalog, &mut ws).unwrap();
    assert!(sol_repaired.component_readings[&led].current_amps > 0.05);

    // Case 2: 9V with 330 Ohm series resistor protects LED safely
    let mut topo_safe = TopologyStore::new();
    let vdc2 = topo_safe
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_safe.set_component_param(vdc2, "voltage", 9.0);
    topo_safe.set_component_param(vdc2, "r_internal", 0.0);
    let r330 = topo_safe
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_safe.set_component_param(r330, "resistance", 330.0);
    let led2 = topo_safe
        .add_component("led_red", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd2 = topo_safe
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo_safe
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc2, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(r330, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_safe
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(r330, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(led2, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_safe
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(led2, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(gnd2, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_safe
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc2, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(gnd2, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_safe = compile_netlist(&topo_safe, &catalog);
    let sol_safe = solve_dc(&topo_safe, &nl_safe, &catalog, &mut ws).unwrap();
    for _ in 0..40 {
        let events = advance_component_damage(&mut topo_safe, &sol_safe, &catalog, 0.25);
        assert!(events.is_empty());
    }
    assert!(!topo_safe.component(led2).unwrap().damaged);
    assert!(!topo_safe.component(r330).unwrap().damaged);
}

#[test]
fn resistor_power_rating_and_capacitor_reverse_polarity_overload() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 5.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    // 10 Ohm resistor across 5V dissipates 2.5W > 0.25W default rating
    let r_low = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_low, "resistance", 10.0);
    topo.set_component_param(r_low, "power_rating", 0.25);

    // 10 Ohm 5W resistor handles 2.5W safely
    let r_high = topo
        .add_component("resistor", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_high, "resistance", 10.0);
    topo.set_component_param(r_high, "power_rating", 5.0);

    // Electrolytic capacitor reverse-biased by 5V
    let cap_rev = topo
        .add_component("cap_electrolytic", GridPos::new(12, 0), Rotation::Deg0, &catalog)
        .unwrap();

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    for cid in [r_low, r_high] {
        topo.add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(cid, PinId(1))),
            vec![],
        )
        .unwrap();
        topo.add_wire(
            Endpoint::Terminal(TerminalRef::new(cid, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
            vec![],
        )
        .unwrap();
    }
    // Wire electrolytic cap backwards: + (Pin 1) to GND, - (Pin 2) to +5V
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(cap_rev, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(cap_rev, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();

    let cap_def = catalog.by_id("cap_electrolytic").unwrap();
    let cap_comp = topo.component(cap_rev).unwrap();
    let cap_r = &sol.component_readings[&cap_rev];
    let cap_stress = compute_component_stress(
        cap_def.electrical.model,
        &cap_comp.params,
        cap_def.electrical.max_power_watts,
        cap_r.voltage_drop,
        cap_r.current_amps,
        cap_r.power_watts,
        cap_comp.damage,
        cap_comp.damaged,
    )
    .unwrap();
    assert!(cap_stress.reverse_polarity);
    assert_eq!(cap_stress.level, StressLevel::Overloaded);

    for _ in 0..40 {
        advance_component_damage(&mut topo, &sol, &catalog, 0.25);
    }
    assert!(topo.component(r_low).unwrap().damaged);
    assert!(!topo.component(r_high).unwrap().damaged);
    assert!(topo.component(cap_rev).unwrap().damaged);

    // Failed 0.25W resistor drops to open circuit while surviving 5W resistor warms with realistic TCR drift
    let sol_after = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol_after.component_readings[&r_low].current_amps.abs() < 1e-6);
    assert!(approx_eq(sol_after.component_readings[&r_high].current_amps, 0.5, 0.008));
    assert!(topo.component(r_high).unwrap().temp_c > 35.0);

    assert_eq!(topo.repair_all_components(), 2);
    assert!(!topo.component(r_low).unwrap().damaged);
    assert!(!topo.component(cap_rev).unwrap().damaged);
}

#[test]
fn component_stress_uses_type_specific_ratings_and_skips_unrated_or_unsupported() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let res = topo
        .add_component("resistor", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let led = topo
        .add_component("led_red", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let cap = topo
        .add_component("capacitor", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    let mcu = topo
        .add_component("mcu_8pin", GridPos::new(12, 0), Rotation::Deg0, &catalog)
        .unwrap();

    let res_def = catalog.by_id("resistor").unwrap();
    let led_def = catalog.by_id("led_red").unwrap();
    let cap_def = catalog.by_id("capacitor").unwrap();
    let gnd_def = catalog.by_id("ground").unwrap();
    let mcu_def = catalog.by_id("mcu_8pin").unwrap();

    assert_eq!(
        component_ratings(
            res_def.electrical.model,
            &topo.component(res).unwrap().params,
            res_def.electrical.max_power_watts,
        )
        .unwrap()
        .primary_metric,
        StressMetric::Power
    );
    assert_eq!(
        component_ratings(
            led_def.electrical.model,
            &topo.component(led).unwrap().params,
            led_def.electrical.max_power_watts,
        )
        .unwrap()
        .primary_metric,
        StressMetric::Current
    );
    assert_eq!(
        component_ratings(
            cap_def.electrical.model,
            &topo.component(cap).unwrap().params,
            cap_def.electrical.max_power_watts,
        )
        .unwrap()
        .primary_metric,
        StressMetric::Voltage
    );
    assert!(component_ratings(
        gnd_def.electrical.model,
        &topo.component(gnd).unwrap().params,
        gnd_def.electrical.max_power_watts,
    )
    .is_none());

    assert!(compute_component_stress(
        gnd_def.electrical.model,
        &topo.component(gnd).unwrap().params,
        gnd_def.electrical.max_power_watts,
        0.0,
        0.0,
        0.0,
        0.0,
        false,
    )
    .is_none());
    assert!(compute_component_stress(
        mcu_def.electrical.model,
        &topo.component(mcu).unwrap().params,
        mcu_def.electrical.max_power_watts,
        0.0,
        0.0,
        0.0,
        0.0,
        false,
    )
    .is_none());
}

#[test]
fn revised_locking_board_and_individual_component_semantics() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let bb1 = topo.add_breadboard(BreadboardKind::Board400, GridPos::new(0, 0), Rotation::Deg0);
    let bb1_bounds = topo.breadboard(bb1).unwrap().world_bounds();
    // Place two resistors inside bb1's footprint
    let r1_origin = GridPos::new(bb1_bounds.min_x + 2, bb1_bounds.min_y + 4);
    let r2_origin = GridPos::new(bb1_bounds.min_x + 8, bb1_bounds.min_y + 4);
    let r1 = topo
        .add_component("resistor", r1_origin, Rotation::Deg0, &catalog)
        .unwrap();
    let r2 = topo
        .add_component("resistor", r2_origin, Rotation::Deg0, &catalog)
        .unwrap();

    assert_eq!(topo.component_host_breadboard(r1, &catalog), Some(bb1));
    assert_eq!(topo.component_host_breadboard(r2, &catalog), Some(bb1));

    // Locking breadboard prevents moving/rotating the board, without locking components on it
    assert!(topo.set_breadboard_locked(bb1, true));
    assert!(!topo.move_breadboard(bb1, GridPos::new(5, 5)));
    assert!(!topo.rotate_breadboard(bb1, Rotation::Deg90));
    assert!(!topo.component(r1).unwrap().locked);
    assert!(!topo.component(r2).unwrap().locked);
    assert!(topo.move_component(r1, r1_origin.offset(1, 0)));
    assert!(topo.move_component(r1, r1_origin));

    // Unlock breadboard, lock ONLY r1 -> attaches r1 to bb1; r2 stays unlocked
    assert!(topo.set_breadboard_locked(bb1, false));
    assert!(topo.set_component_locked(r1, true, &catalog));
    assert!(topo.component(r1).unwrap().locked);
    assert_eq!(topo.component(r1).unwrap().locked_board, Some(bb1));
    assert!(!topo.component(r2).unwrap().locked);

    // Locked component cannot move or rotate independently; unlocked r2 still moves
    assert!(!topo.move_component(r1, r1_origin.offset(2, 1)));
    assert!(!topo.rotate_component(r1, Rotation::Deg90));
    assert!(topo.move_component(r2, r2_origin.offset(0, 1)));
    assert_eq!(topo.component(r2).unwrap().origin, r2_origin.offset(0, 1));

    // Moving unlocked bb1 moves attached locked r1 by exact same offset, leaving unlocked r2 behind
    let nl_before = compile_netlist(&topo, &catalog);
    let r1_p1_hole_before = nl_before.inserted_into.get(&TerminalRef::new(r1, PinId(1))).copied();
    assert!(topo.move_breadboard(bb1, GridPos::new(6, 4)));
    assert_eq!(topo.component(r1).unwrap().origin, r1_origin.offset(6, 4));
    assert_eq!(topo.component(r2).unwrap().origin, r2_origin.offset(0, 1));

    let nl_after = compile_netlist(&topo, &catalog);
    let r1_p1_hole_after = nl_after.inserted_into.get(&TerminalRef::new(r1, PinId(1))).copied();
    assert_eq!(r1_p1_hole_before, r1_p1_hole_after);

    // Locking bb1 freezes both bb1 and its attached locked r1; unlocking lets them move together again
    assert!(topo.set_breadboard_locked(bb1, true));
    assert!(!topo.move_breadboard(bb1, GridPos::new(10, 10)));
    assert_eq!(topo.component(r1).unwrap().origin, r1_origin.offset(6, 4));

    assert!(topo.set_breadboard_locked(bb1, false));
    assert!(topo.move_breadboard(bb1, GridPos::new(8, 6)));
    assert_eq!(topo.component(r1).unwrap().origin, r1_origin.offset(8, 6));
}

#[test]
fn component_size_scaling_geometry_netlist_and_persistence() {
    let catalog = ComponentCatalog::new();

    let bb_def = catalog.by_id("breadboard_400").unwrap();
    let gnd_def = catalog.by_id("ground").unwrap();
    let psu_def = catalog.by_id("bench_power_supply").unwrap();
    let res_def = catalog.by_id("resistor").unwrap();
    let op_def = catalog.by_id("opamp").unwrap();

    assert!(size_scale_bounds(bb_def.electrical.model, bb_def.footprint.pins.len()).is_none());
    assert!(size_scale_bounds(gnd_def.electrical.model, gnd_def.footprint.pins.len()).is_none());
    assert!(size_scale_bounds(psu_def.electrical.model, psu_def.footprint.pins.len()).is_none());
    assert_eq!(
        size_scale_bounds(res_def.electrical.model, res_def.footprint.pins.len()),
        Some((0.5, 2.0))
    );
    assert_eq!(
        size_scale_bounds(op_def.electrical.model, op_def.footprint.pins.len()),
        Some((1.0, 2.0))
    );

    let mut topo = TopologyStore::new();
    let bb = topo.add_breadboard(BreadboardKind::Board400, GridPos::new(0, 0), Rotation::Deg0);
    topo.set_breadboard_locked(bb, true);

    let r_id = topo
        .add_component_scaled("resistor", GridPos::new(0, 0), Rotation::Deg0, 2.0, &catalog)
        .unwrap();
    assert_eq!(topo.component(r_id).unwrap().size_scale, 2.0);
    let p1 = res_def
        .footprint
        .world_pin_pos_scaled(GridPos::new(0, 0), Rotation::Deg0, 2.0, PinId(1))
        .unwrap();
    let p2 = res_def
        .footprint
        .world_pin_pos_scaled(GridPos::new(0, 0), Rotation::Deg0, 2.0, PinId(2))
        .unwrap();
    assert!(p2.x - p1.x >= 4, "2.0x scaled resistor pin span should double");

    let vdc = topo
        .add_component("dc_source", GridPos::new(-6, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 6.0);
    topo.set_component_param(vdc, "r_internal", 0.0);
    topo.set_component_param(r_id, "resistance", 1_000.0);
    let gnd = topo
        .add_component("ground", GridPos::new(-6, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r_id, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r_id, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();

    assert!(topo.set_component_locked(r_id, true, &catalog));
    if let Some(c) = topo.component_mut(r_id) {
        c.damage = 0.45;
    }

    let json = serialize_topology(&topo);
    let restored = deserialize_topology(&json, &catalog).unwrap();
    assert!(restored.breadboard(bb).unwrap().locked);
    let r_rest = restored.component(r_id).unwrap();
    assert_eq!(r_rest.size_scale, 2.0);
    assert!(r_rest.locked);
    assert!(approx_eq(r_rest.damage, 0.45, 1e-6));

    let nl = compile_netlist(&restored, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&restored, &nl, &catalog, &mut ws).unwrap();
    assert!(approx_eq(sol.component_readings[&r_id].current_amps, 0.006, 1e-4));
}
