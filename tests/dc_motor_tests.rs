use std::collections::HashSet;

use pixelcircuit::core::breadboard::BreadboardKind;
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, GridSize, Rotation};
use pixelcircuit::core::electrical::{
    format_engineering, is_positive_terminal, parse_engineering, size_scale_bounds, ParamUnit,
};
use pixelcircuit::core::explanations::explain_component;
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

#[test]
fn dc_motor_has_rpm_rating_and_breadboard_compatible_geometry() {
    let catalog = ComponentCatalog::new();
    let def = catalog.by_id("dc_motor").expect("dc_motor exists");

    // Upright taller motor housing + protruding shaft reflected in body height
    assert!(def.footprint.body_height_px >= 34);
    assert_eq!(def.footprint.size, GridSize::new(3, 1));
    assert_eq!(def.footprint.pins.len(), 2);
    assert_eq!(def.footprint.pins[0].local_pos, GridPos::new(0, 0));
    assert_eq!(def.footprint.pins[1].local_pos, GridPos::new(2, 0));

    // Positive polarity on Pin 1 (+) and negative on Pin 2 (-)
    assert!(is_positive_terminal(def.electrical.model, PinId(1)));
    assert!(!is_positive_terminal(def.electrical.model, PinId(2)));

    // Configurable nominal RPM rating with sensible hobby motor default + formatting/parsing
    let rpm_spec = def
        .electrical
        .params
        .iter()
        .find(|p| p.key == "rpm_nominal")
        .expect("rpm_nominal param present");
    assert_eq!(rpm_spec.unit, ParamUnit::Rpm);
    assert!((rpm_spec.default_value - 6000.0).abs() < 1e-6);
    assert!(rpm_spec.min_value < rpm_spec.default_value && rpm_spec.max_value > rpm_spec.default_value);
    assert_eq!(format_engineering(6000.0, ParamUnit::Rpm), "6000 RPM");
    assert_eq!(parse_engineering("4500 rpm", ParamUnit::Rpm), Some(4500.0));
    assert_eq!(parse_engineering("6k RPM", ParamUnit::Rpm), Some(6000.0));

    // Rotations and scaling preserve distinct world pin positions and bounds containment
    let (min_s, max_s) =
        size_scale_bounds(def.electrical.model, def.footprint.pins.len()).expect("scalable");
    let mut scale = min_s;
    while scale <= max_s + 1e-4 {
        for rot in Rotation::ALL {
            let pins = def.footprint.world_pins_scaled(GridPos::new(8, 8), rot, scale);
            let bounds = def.footprint.world_bounds_scaled(GridPos::new(8, 8), rot, scale);
            let unique: HashSet<GridPos> = pins.iter().map(|p| p.pos).collect();
            assert_eq!(unique.len(), 2, "collapsed motor pins at {rot:?} {scale}");
            for p in &pins {
                assert!(bounds.contains(p.pos));
            }
        }
        scale += 0.25;
    }

    // Compatible with breadboard hole insertion across distinct columns
    let mut topo = TopologyStore::new();
    topo.add_breadboard(BreadboardKind::Board400, GridPos::new(0, 0), Rotation::Deg0);
    let mtr = topo
        .add_component("dc_motor", GridPos::new(5, 6), Rotation::Deg0, &catalog)
        .unwrap();
    let nl = compile_netlist(&topo, &catalog);
    let h1 = nl.inserted_into[&TerminalRef::new(mtr, PinId(1))];
    let h2 = nl.inserted_into[&TerminalRef::new(mtr, PinId(2))];
    assert_ne!(h1, h2);
    assert_ne!(
        nl.net_of(TerminalRef::new(mtr, PinId(1))),
        nl.net_of(TerminalRef::new(mtr, PinId(2)))
    );

    // Explanation covers upright form and RPM behavior
    let exp = explain_component(def);
    let combined = format!(
        "{} {} {} {} {}",
        exp.what_it_is,
        exp.what_it_does,
        exp.how_it_works,
        exp.characteristics.join(" "),
        exp.terminals.join(" ")
    )
    .to_ascii_lowercase();
    assert!(combined.contains("rpm"));
    assert!(combined.contains("shaft"));
    assert!(combined.contains("cylindrical"));
}

#[test]
fn dc_motor_operating_rpm_responds_to_voltage_series_load_polarity_and_faults() {
    let catalog = ComponentCatalog::new();
    let mut ws = SolverWorkspace::new();

    // Circuit: DC Source -> Series Resistor -> Switch -> DC Motor -> GND
    let mut topo = TopologyStore::new();
    let src = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(src, "voltage", 6.0);
    let res = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(res, "resistance", 0.001);
    let sw = topo
        .add_component("spst_switch", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(sw, "closed", 1.0);
    let mtr = topo
        .add_component("dc_motor", GridPos::new(12, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(src, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(res, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(res, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(sw, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(sw, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(mtr, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(mtr, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(src, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();

    // 1. At 6V supply with real source internal + switch resistance, operating RPM tracks terminal voltage (~5897 RPM < 6000 rated)
    let nl = compile_netlist(&topo, &catalog);
    let sol_rated = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let rpm_rated = sol_rated.component_readings[&mtr].motor_rpm;
    assert!(
        (5850.0..=6005.0).contains(&rpm_rated),
        "expected ~5897 RPM at 6V with real source/switch impedance, got {rpm_rated}"
    );

    // 2. Half supply voltage (3V) -> operating RPM (~2948) is meaningfully lower than rated 6000 RPM
    topo.set_component_param(src, "voltage", 3.0);
    let sol_half_v = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let rpm_half_v = sol_half_v.component_readings[&mtr].motor_rpm;
    assert!(
        (2900.0..=3010.0).contains(&rpm_half_v),
        "expected ~2948 RPM at 3V, got {rpm_half_v}"
    );

    // 3. Adding series resistance (3.5 Ohm equal to r_armature) drops terminal voltage and halves RPM (~2974)
    topo.set_component_param(src, "voltage", 6.0);
    topo.set_component_param(res, "resistance", 3.5);
    let sol_loaded = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let rpm_loaded = sol_loaded.component_readings[&mtr].motor_rpm;
    assert!(
        (2900.0..=3050.0).contains(&rpm_loaded),
        "expected ~2974 RPM with 3.5 Ohm series load, got {rpm_loaded}"
    );

    // 4. Reverse polarity (-6V) produces negative operating RPM (reverse rotation)
    topo.set_component_param(res, "resistance", 0.001);
    topo.set_component_param(src, "voltage", -6.0);
    let sol_rev = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let rpm_rev = sol_rev.component_readings[&mtr].motor_rpm;
    assert!(
        (-6005.0..=-5850.0).contains(&rpm_rev),
        "expected ~-5897 RPM on reverse polarity, got {rpm_rev}"
    );

    // 5. Configuring higher nominal RPM rating (12000 RPM) scales operating RPM proportionally
    topo.set_component_param(src, "voltage", 4.5);
    topo.set_component_param(mtr, "rpm_nominal", 12000.0);
    let sol_custom = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let rpm_custom = sol_custom.component_readings[&mtr].motor_rpm;
    assert!(
        (8750.0..=9010.0).contains(&rpm_custom),
        "expected ~8846 RPM for 12000 RPM motor at 4.5V/6V, got {rpm_custom}"
    );

    // 6. Opening switch stops motor completely (0 RPM)
    topo.set_component_param(sw, "closed", 0.0);
    let sol_open = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert_eq!(sol_open.component_readings[&mtr].motor_rpm, 0.0);

    // 7. Damaged motor stays at 0 RPM even with closed switch
    topo.set_component_param(sw, "closed", 1.0);
    topo.component_mut(mtr).unwrap().damaged = true;
    let sol_dmg = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert_eq!(sol_dmg.component_readings[&mtr].motor_rpm, 0.0);

    // 8. Transient engine continues updating RPM cleanly while repaired motor ramps back-EMF
    topo.component_mut(mtr).unwrap().damaged = false;
    let mut engine = TransientEngine::new();
    let sol_tr = engine
        .step(0.02, &topo, &nl, &catalog, &mut ws, Some(mtr))
        .unwrap();
    assert!(sol_tr.component_readings[&mtr].motor_rpm > 8500.0);

    // 9. Persistence round-trip preserves configured rpm_nominal
    let json = serialize_topology(&topo);
    let restored = deserialize_topology(&json, &catalog).unwrap();
    assert_eq!(
        restored.component(mtr).unwrap().param("rpm_nominal"),
        Some(12000.0)
    );
}
