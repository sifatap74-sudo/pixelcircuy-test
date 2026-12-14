use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::electrical::SimSupportLevel;
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::{measure_equivalent_resistance, solve_dc, ResistanceMeasureResult};
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn bench_power_supply_is_permanent_and_powers_wired_led_with_cv_cc() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    // Default TopologyStore remains empty for backwards compatibility,
    // while application workspace ensures a single permanent Bench PSU exists.
    assert!(topo.bench_supply().is_none());
    let psu = topo.ensure_bench_supply(&catalog);
    assert_eq!(topo.ensure_bench_supply(&catalog), psu);
    assert_eq!(topo.bench_supply().unwrap().designator, "PSU");

    // Non-deletable & non-duplicatable invariants
    assert!(!topo.remove_component(psu));
    assert!(topo.bench_supply().is_some());
    assert!(topo
        .duplicate_component(psu, GridPos::new(1, 1), &catalog)
        .is_none());

    // Wire LED + 150 Ohm resistor ONLY to Bench PSU (+ and -), with no separate ground component.
    let r = topo
        .add_component("resistor", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 150.0);
    let led = topo
        .add_component("led_red", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(psu, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(led, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(led, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(psu, PinId(1))),
        vec![],
    )
    .unwrap();

    // Enabled 5V, 1A limit -> CV mode, LED illuminates
    topo.set_component_param(psu, "enabled", 1.0);
    topo.set_component_param(psu, "voltage", 5.0);
    topo.set_component_param(psu, "i_limit", 1.0);

    let nl = compile_netlist(&topo, &catalog);
    assert!(nl.ground_net.is_some());
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol.converged);
    assert!(!sol.component_readings[&psu].current_limited);
    assert!(sol.component_readings[&led].led_brightness > 0.7);

    // Disabled PSU -> LED turns completely off
    topo.set_component_param(psu, "enabled", 0.0);
    let nl_off = compile_netlist(&topo, &catalog);
    let sol_off = solve_dc(&topo, &nl_off, &catalog, &mut ws).unwrap();
    assert_eq!(sol_off.component_readings[&psu].current_amps, 0.0);
    assert_eq!(sol_off.component_readings[&led].led_brightness, 0.0);

    // Re-enable with tight current limit (0.01 A) -> CC foldback activates!
    topo.set_component_param(psu, "enabled", 1.0);
    topo.set_component_param(psu, "i_limit", 0.01);
    let nl_cc = compile_netlist(&topo, &catalog);
    let sol_cc = solve_dc(&topo, &nl_cc, &catalog, &mut ws).unwrap();
    assert!(sol_cc.component_readings[&psu].current_limited);
    assert!(approx_eq(
        sol_cc.component_readings[&psu].current_amps,
        0.01,
        1e-4
    ));
}

#[test]
fn led_illumination_requires_closed_forward_biased_powered_circuit() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 5.0);
    let sw = topo
        .add_component("spst_switch", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(sw, "closed", 0.0);
    let r = topo
        .add_component("resistor", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 150.0);
    let led = topo
        .add_component("led_green", GridPos::new(12, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(sw, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(sw, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(led, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(led, PinId(2))),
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

    let mut ws = SolverWorkspace::new();

    // 1. Open switch -> LED stays dark
    let nl_open = compile_netlist(&topo, &catalog);
    let sol_open = solve_dc(&topo, &nl_open, &catalog, &mut ws).unwrap();
    assert_eq!(sol_open.component_readings[&led].led_brightness, 0.0);

    // 2. Close switch -> LED lights up
    topo.set_component_param(sw, "closed", 1.0);
    let nl_closed = compile_netlist(&topo, &catalog);
    let sol_closed = solve_dc(&topo, &nl_closed, &catalog, &mut ws).unwrap();
    assert!(sol_closed.component_readings[&led].led_brightness > 0.7);

    // 3. Reverse-biased LED -> stays dark
    let mut topo_rev = TopologyStore::new();
    let v2 = topo_rev
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_rev.set_component_param(v2, "voltage", 5.0);
    let r2 = topo_rev
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let led2 = topo_rev
        .add_component("led_red", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let g2 = topo_rev
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_rev
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v2, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(r2, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_rev
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(r2, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(led2, PinId(2))), // Cathode to +
            vec![],
        )
        .unwrap();
    topo_rev
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(led2, PinId(1))), // Anode to GND
            Endpoint::Terminal(TerminalRef::new(g2, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_rev
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v2, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(g2, PinId(1))),
            vec![],
        )
        .unwrap();
    let nl_rev = compile_netlist(&topo_rev, &catalog);
    let sol_rev = solve_dc(&topo_rev, &nl_rev, &catalog, &mut ws).unwrap();
    assert_eq!(sol_rev.component_readings[&led2].led_brightness, 0.0);
}

#[test]
fn multimeter_dc_ac_rms_shunt_current_and_ohmmeter_measurements() {
    let catalog = ComponentCatalog::new();
    let mut ws = SolverWorkspace::new();

    // A. Shunt Current Measurement (10V / 250 Ohm = 40mA across multimeter shunt)
    let mut topo_i = TopologyStore::new();
    let vdc = topo_i
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_i.set_component_param(vdc, "voltage", 10.0);
    topo_i.set_component_param(vdc, "r_internal", 0.0);
    let r = topo_i
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_i.set_component_param(r, "resistance", 250.0);
    let gnd = topo_i
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    // Break loop between R(2) and GND so DMM shunt bridges them
    topo_i
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(r, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_i
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_i = compile_netlist(&topo_i, &catalog);
    let red_net = nl_i.net_of(TerminalRef::new(r, PinId(2))).unwrap();
    let black_net = nl_i.net_of(TerminalRef::new(gnd, PinId(1))).unwrap();

    let mut engine = TransientEngine::new();
    let sol_i = engine
        .step_with_shunt(
            0.001,
            &topo_i,
            &nl_i,
            &catalog,
            &mut ws,
            None,
            Some((red_net, black_net)),
        )
        .unwrap();
    let i_shunt = sol_i.multimeter_shunt_current.expect("shunt current recorded");
    assert!(
        approx_eq(i_shunt, 0.040, 1e-4),
        "expected 40mA shunt current, got {i_shunt}"
    );

    // B. AC RMS Voltage Measurement: 10V peak 50Hz sine wave over 1 full cycle (20ms) -> 10/sqrt(2) ~ 7.071V
    let mut topo_ac = TopologyStore::new();
    let vac = topo_ac
        .add_component("ac_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_ac.set_component_param(vac, "v_peak", 10.0);
    topo_ac.set_component_param(vac, "freq_hz", 50.0);
    topo_ac.set_component_param(vac, "r_internal", 0.0);
    let r_ac = topo_ac
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_ac.set_component_param(r_ac, "resistance", 1_000.0);
    let g_ac = topo_ac
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_ac
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vac, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(r_ac, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_ac
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(r_ac, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(g_ac, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_ac
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vac, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(g_ac, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_ac = compile_netlist(&topo_ac, &catalog);
    let ac_pos = nl_ac.net_of(TerminalRef::new(vac, PinId(2))).unwrap();
    let ac_gnd = nl_ac.net_of(TerminalRef::new(g_ac, PinId(1))).unwrap();

    engine.reset();
    for _ in 0..40 {
        let sol = engine
            .step(0.0005, &topo_ac, &nl_ac, &catalog, &mut ws, None)
            .unwrap();
        let dv = sol.net_voltage(ac_pos) - sol.net_voltage(ac_gnd);
        engine.push_dmm_ac_sample(engine.time_sec, dv);
    }
    let rms = engine.dmm_ac_rms().expect("AC RMS present");
    assert!(
        approx_eq(rms, 10.0 / std::f64::consts::SQRT_2, 0.15),
        "expected ~7.07V RMS, got {rms}"
    );

    // C. Equivalent Resistance (Series 1k + 2k = 3k; Parallel 1k || 1k = 500 Ohm; OpenCircuit)
    let mut topo_r = TopologyStore::new();
    let rs1 = topo_r
        .add_component("resistor", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_r.set_component_param(rs1, "resistance", 1_000.0);
    let rs2 = topo_r
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_r.set_component_param(rs2, "resistance", 2_000.0);
    let rp_open = topo_r
        .add_component("resistor", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo_r
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(rs1, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(rs2, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_r = compile_netlist(&topo_r, &catalog);
    let n_a = nl_r.net_of(TerminalRef::new(rs1, PinId(1))).unwrap();
    let n_b = nl_r.net_of(TerminalRef::new(rs2, PinId(2))).unwrap();
    let n_isolated = nl_r.net_of(TerminalRef::new(rp_open, PinId(1))).unwrap();

    match measure_equivalent_resistance(&topo_r, &nl_r, &catalog, &mut ws, n_a, n_b, None) {
        ResistanceMeasureResult::Ohms(ohms) => {
            assert!(approx_eq(ohms, 3_000.0, 1e-3), "expected 3000 Ohm, got {ohms}");
        }
        other => panic!("expected Ohms(3000), got {other:?}"),
    }

    assert_eq!(
        measure_equivalent_resistance(&topo_r, &nl_r, &catalog, &mut ws, n_a, n_isolated, None),
        ResistanceMeasureResult::OpenCircuit
    );

    // Parallel 1k || 1k
    let mut topo_par = TopologyStore::new();
    let pa = topo_par
        .add_component("resistor", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_par.set_component_param(pa, "resistance", 1_000.0);
    let pb = topo_par
        .add_component("resistor", GridPos::new(0, 3), Rotation::Deg0, &catalog)
        .unwrap();
    topo_par.set_component_param(pb, "resistance", 1_000.0);
    topo_par
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(pa, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(pb, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_par
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(pa, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(pb, PinId(2))),
            vec![],
        )
        .unwrap();
    let nl_par = compile_netlist(&topo_par, &catalog);
    match measure_equivalent_resistance(
        &topo_par,
        &nl_par,
        &catalog,
        &mut ws,
        nl_par.net_of(TerminalRef::new(pa, PinId(1))).unwrap(),
        nl_par.net_of(TerminalRef::new(pa, PinId(2))).unwrap(),
        None,
    ) {
        ResistanceMeasureResult::Ohms(ohms) => {
            assert!(approx_eq(ohms, 500.0, 1e-3), "expected 500 Ohm, got {ohms}");
        }
        other => panic!("expected Ohms(500), got {other:?}"),
    }
}

#[test]
fn component_rotation_steps_and_preserves_connectivity() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let led = topo
        .add_component("led_red", GridPos::new(6, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo
        .add_component("ground", GridPos::new(0, 5), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(led, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(led, PinId(2))),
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

    let orig_a = topo
        .terminal_world_pos(TerminalRef::new(led, PinId(1)), &catalog)
        .unwrap();
    let orig_k = topo
        .terminal_world_pos(TerminalRef::new(led, PinId(2)), &catalog)
        .unwrap();

    // Simulate pressing 'X' 4 times (90 deg CW each time)
    for step in 1..=4 {
        let next_rot = topo.component(led).unwrap().rotation.cw();
        assert!(topo.rotate_component(led, next_rot));
        let nl = compile_netlist(&topo, &catalog);
        assert_eq!(
            nl.net_of(TerminalRef::new(vdc, PinId(2))),
            nl.net_of(TerminalRef::new(led, PinId(1))),
            "connectivity lost at rotation step {step}"
        );
        assert_eq!(
            nl.net_of(TerminalRef::new(led, PinId(2))),
            nl.net_of(TerminalRef::new(gnd, PinId(1)))
        );
    }

    assert_eq!(topo.component(led).unwrap().rotation, Rotation::Deg0);
    assert_eq!(
        topo.terminal_world_pos(TerminalRef::new(led, PinId(1)), &catalog),
        Some(orig_a)
    );
    assert_eq!(
        topo.terminal_world_pos(TerminalRef::new(led, PinId(2)), &catalog),
        Some(orig_k)
    );
}

#[test]
fn bjt_npn_and_mosfet_n_switch_cutoff_and_conduction() {
    let catalog = ComponentCatalog::new();
    let mut ws = SolverWorkspace::new();

    // 1. NPN BJT low-side switch driving 100 Ohm load
    let mut topo_bjt = TopologyStore::new();
    let vcc = topo_bjt
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_bjt.set_component_param(vcc, "voltage", 5.0);
    topo_bjt.set_component_param(vcc, "r_internal", 0.0);

    let v_in = topo_bjt
        .add_component("dc_source", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_bjt.set_component_param(v_in, "voltage", 0.0);
    topo_bjt.set_component_param(v_in, "r_internal", 0.0);

    let rb = topo_bjt
        .add_component("resistor", GridPos::new(4, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_bjt.set_component_param(rb, "resistance", 1_000.0);

    let rc = topo_bjt
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_bjt.set_component_param(rc, "resistance", 220.0);

    let npn = topo_bjt
        .add_component("bjt_npn", GridPos::new(8, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo_bjt
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();

    topo_bjt
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vcc, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(rc, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_bjt
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(rc, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(npn, PinId(2))), // C
            vec![],
        )
        .unwrap();
    topo_bjt
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v_in, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(rb, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_bjt
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(rb, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(npn, PinId(1))), // B
            vec![],
        )
        .unwrap();
    topo_bjt
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(npn, PinId(3))), // E
            Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_bjt
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vcc, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_bjt
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v_in, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
            vec![],
        )
        .unwrap();

    // Cutoff (V_in = 0V)
    let nl_cut = compile_netlist(&topo_bjt, &catalog);
    let sol_cut = solve_dc(&topo_bjt, &nl_cut, &catalog, &mut ws).unwrap();
    assert!(sol_cut.component_readings[&npn].current_amps.abs() < 1e-4);

    // Saturated (V_in = 5V -> Ib ~ 4.3mA -> Ic saturates ~ 22mA)
    topo_bjt.set_component_param(v_in, "voltage", 5.0);
    let nl_sat = compile_netlist(&topo_bjt, &catalog);
    let sol_sat = solve_dc(&topo_bjt, &nl_sat, &catalog, &mut ws).unwrap();
    assert!(sol_sat.converged);
    assert!(sol_sat.component_readings[&npn].current_amps > 0.015);

    // 2. N-Channel MOSFET cutoff vs conducting
    let mut topo_fet = TopologyStore::new();
    let vf_dd = topo_fet
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_fet.set_component_param(vf_dd, "voltage", 12.0);
    let vf_g = topo_fet
        .add_component("dc_source", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_fet.set_component_param(vf_g, "voltage", 0.5); // < Vth=2.0V
    let rd = topo_fet
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_fet.set_component_param(rd, "resistance", 100.0);
    let fet = topo_fet
        .add_component("mosfet_n", GridPos::new(8, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let fgnd = topo_fet
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();

    topo_fet
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vf_dd, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(rd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_fet
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(rd, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(fet, PinId(2))), // Drain
            vec![],
        )
        .unwrap();
    topo_fet
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vf_g, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(fet, PinId(1))), // Gate
            vec![],
        )
        .unwrap();
    topo_fet
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(fet, PinId(3))), // Source
            Endpoint::Terminal(TerminalRef::new(fgnd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_fet
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vf_dd, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(fgnd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_fet
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vf_g, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(fgnd, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_f0 = compile_netlist(&topo_fet, &catalog);
    let sol_f0 = solve_dc(&topo_fet, &nl_f0, &catalog, &mut ws).unwrap();
    assert!(sol_f0.component_readings[&fet].current_amps < 1e-4);

    topo_fet.set_component_param(vf_g, "voltage", 5.0); // Vgs=5V > 2V
    let nl_f1 = compile_netlist(&topo_fet, &catalog);
    let sol_f1 = solve_dc(&topo_fet, &nl_f1, &catalog, &mut ws).unwrap();
    assert!(sol_f1.component_readings[&fet].current_amps > 0.10);
}

#[test]
fn opamp_transformer_gates_555_motor_and_unsupported_mcu() {
    let catalog = ComponentCatalog::new();
    let mut ws = SolverWorkspace::new();

    // 1. Op-Amp unity-gain voltage follower (Vout tracks Vin = 3.2V)
    let mut topo_op = TopologyStore::new();
    let v_pos = topo_op
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_op.set_component_param(v_pos, "voltage", 12.0);
    let v_in = topo_op
        .add_component("dc_source", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_op.set_component_param(v_in, "voltage", 3.2);
    let op = topo_op
        .add_component("opamp", GridPos::new(6, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let ognd = topo_op
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();

    topo_op
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v_pos, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(op, PinId(3))), // V+
            vec![],
        )
        .unwrap();
    topo_op
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(op, PinId(4))), // V-
            Endpoint::Terminal(TerminalRef::new(ognd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_op
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v_in, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(op, PinId(1))), // IN+
            vec![],
        )
        .unwrap();
    topo_op
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(op, PinId(5))), // OUT -> IN-
            Endpoint::Terminal(TerminalRef::new(op, PinId(2))),
            vec![],
        )
        .unwrap();
    topo_op
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v_pos, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(ognd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_op
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v_in, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(ognd, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_op = compile_netlist(&topo_op, &catalog);
    let sol_op = solve_dc(&topo_op, &nl_op, &catalog, &mut ws).unwrap();
    let v_out = sol_op.net_voltage(nl_op.net_of(TerminalRef::new(op, PinId(5))).unwrap());
    assert!(approx_eq(v_out, 3.2, 0.05), "expected 3.2V follower, got {v_out}");

    // 2. Step-Down Transformer (20Vpk 50Hz -> 5:1 -> ~4V across secondary load)
    let mut topo_xf = TopologyStore::new();
    let vac = topo_xf
        .add_component("ac_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_xf.set_component_param(vac, "v_peak", 20.0);
    topo_xf.set_component_param(vac, "freq_hz", 50.0);
    topo_xf.set_component_param(vac, "r_internal", 0.0);
    let xf = topo_xf
        .add_component("transformer", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_xf.set_component_param(xf, "turns_ratio", 5.0);
    topo_xf.set_component_param(xf, "coupling", 100.0);
    let r_load = topo_xf
        .add_component("resistor", GridPos::new(10, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_xf.set_component_param(r_load, "resistance", 1_000.0);
    let xgnd = topo_xf
        .add_component("ground", GridPos::new(0, 5), Rotation::Deg0, &catalog)
        .unwrap();

    topo_xf
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vac, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(xf, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_xf
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vac, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(xf, PinId(2))),
            vec![],
        )
        .unwrap();
    topo_xf
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vac, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(xgnd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_xf
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(xf, PinId(3))),
            Endpoint::Terminal(TerminalRef::new(r_load, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_xf
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(xf, PinId(4))),
            Endpoint::Terminal(TerminalRef::new(r_load, PinId(2))),
            vec![],
        )
        .unwrap();
    topo_xf
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(xf, PinId(4))),
            Endpoint::Terminal(TerminalRef::new(xgnd, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_xf = compile_netlist(&topo_xf, &catalog);
    let mut engine = TransientEngine::new();
    // Quarter period at 50Hz = 5ms -> peak +20V primary -> ~+4V secondary
    let sol_xf = engine
        .step(0.005, &topo_xf, &nl_xf, &catalog, &mut ws, None)
        .unwrap();
    assert!(approx_eq(sol_xf.component_readings[&xf].voltage_drop, 4.0, 0.2));

    // 3. Digital Gates (NOT & AND truth table)
    let mut topo_g = TopologyStore::new();
    let va = topo_g
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_g.set_component_param(va, "voltage", 5.0);
    let vb = topo_g
        .add_component("dc_source", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_g.set_component_param(vb, "voltage", 0.0);
    let inv = topo_g
        .add_component("gate_not", GridPos::new(4, 4), Rotation::Deg0, &catalog)
        .unwrap();
    let and_g = topo_g
        .add_component("gate_and", GridPos::new(9, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let ggnd = topo_g
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();

    topo_g
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vb, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(inv, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_g
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(va, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(and_g, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_g
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(inv, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(and_g, PinId(2))),
            vec![],
        )
        .unwrap();
    topo_g
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(va, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(ggnd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_g
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vb, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(ggnd, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_g = compile_netlist(&topo_g, &catalog);
    let sol_g = solve_dc(&topo_g, &nl_g, &catalog, &mut ws).unwrap();
    // V_B=0 -> NOT=5V (HI); V_A=5V & NOT=5V -> AND=5V (HI)
    assert!(sol_g.component_readings[&inv].logic_high);
    assert!(sol_g.component_readings[&and_g].logic_high);

    // 4. NE555 Astable Oscillator toggles output between High and Low
    let mut topo_555 = TopologyStore::new();
    let v5 = topo_555
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_555.set_component_param(v5, "voltage", 5.0);
    let ic = topo_555
        .add_component("ic_555", GridPos::new(6, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let ra = topo_555
        .add_component("resistor", GridPos::new(12, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_555.set_component_param(ra, "resistance", 1_000.0);
    let rb = topo_555
        .add_component("resistor", GridPos::new(12, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_555.set_component_param(rb, "resistance", 1_000.0);
    let c5 = topo_555
        .add_component("capacitor", GridPos::new(12, 8), Rotation::Deg0, &catalog)
        .unwrap();
    topo_555.set_component_param(c5, "capacitance", 10e-6);
    let g5 = topo_555
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();

    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v5, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(ic, PinId(8))), // VCC
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v5, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(ic, PinId(4))), // RESET = VCC
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(ic, PinId(1))), // GND
            Endpoint::Terminal(TerminalRef::new(g5, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v5, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(g5, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v5, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(ra, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(ra, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(ic, PinId(7))), // DISCH
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(ic, PinId(7))),
            Endpoint::Terminal(TerminalRef::new(rb, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(rb, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(ic, PinId(6))), // THRESH
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(ic, PinId(6))),
            Endpoint::Terminal(TerminalRef::new(ic, PinId(2))), // TRIG
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(ic, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(c5, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_555
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(c5, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(g5, PinId(1))),
            vec![],
        )
        .unwrap();

    let nl_555 = compile_netlist(&topo_555, &catalog);
    engine.reset();
    let mut saw_high = false;
    let mut saw_low = false;
    for _ in 0..70 {
        let sol = engine
            .step(0.001, &topo_555, &nl_555, &catalog, &mut ws, None)
            .unwrap();
        if sol.component_readings[&ic].logic_high {
            saw_high = true;
        } else {
            saw_low = true;
        }
    }
    assert!(saw_high && saw_low, "NE555 astable failed to oscillate (hi={saw_high}, lo={saw_low})");

    // 5. Brushed DC Motor spins and develops back-EMF; MCU reported as Unsupported
    let mut topo_m = TopologyStore::new();
    let vm = topo_m
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_m.set_component_param(vm, "voltage", 6.0);
    let mtr = topo_m
        .add_component("dc_motor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let mcu = topo_m
        .add_component("mcu_8pin", GridPos::new(10, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let mgnd = topo_m
        .add_component("ground", GridPos::new(0, 5), Rotation::Deg0, &catalog)
        .unwrap();

    topo_m
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vm, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(mtr, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_m
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(mtr, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(mgnd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_m
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vm, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(mgnd, PinId(1))),
            vec![],
        )
        .unwrap();

    assert_eq!(
        catalog.by_id("mcu_8pin").unwrap().electrical.model.support_level(),
        SimSupportLevel::Unsupported
    );

    let nl_m = compile_netlist(&topo_m, &catalog);
    engine.reset();
    let sol_m = engine
        .step(0.02, &topo_m, &nl_m, &catalog, &mut ws, Some(mcu))
        .unwrap();
    assert!(sol_m.component_readings[&mtr].motor_speed > 0.5);
    assert!(!sol_m.unsupported_components.is_empty());
    assert!(engine.motor_bemf.get(&mtr).copied().unwrap_or(0.0) > 0.1);
}

#[test]
fn opamp_saturation_open_loop_and_inverting_feedback() {
    let catalog = ComponentCatalog::new();
    let mut ws = SolverWorkspace::new();

    // 1. Open-loop comparator saturates to V+ - 0.05 (high) and V- + 0.05 (low)
    let mut topo = TopologyStore::new();
    let v_pos = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_pos, "voltage", 12.0);
    let v_in = topo
        .add_component("dc_source", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_in, "voltage", 3.2);
    let op = topo
        .add_component("opamp", GridPos::new(6, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(v_pos, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(op, PinId(3))), // V+ = 12V
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(op, PinId(4))), // V- = 0V
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(v_in, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(op, PinId(1))), // IN+ = 3.2V
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(op, PinId(2))), // IN- = 0V
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(v_pos, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(v_in, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();

    let nl_hi = compile_netlist(&topo, &catalog);
    let sol_hi = solve_dc(&topo, &nl_hi, &catalog, &mut ws).unwrap();
    assert!(sol_hi.converged);
    let v_out_hi = sol_hi.net_voltage(nl_hi.net_of(TerminalRef::new(op, PinId(5))).unwrap());
    assert!(
        approx_eq(v_out_hi, 11.95, 0.05),
        "expected upper rail saturation ~11.95V, got {v_out_hi}"
    );

    // Flip IN+ below IN- -> saturates near lower rail (0.05V)
    topo.set_component_param(v_in, "voltage", -1.5);
    let nl_lo = compile_netlist(&topo, &catalog);
    let sol_lo = solve_dc(&topo, &nl_lo, &catalog, &mut ws).unwrap();
    assert!(sol_lo.converged);
    let v_out_lo = sol_lo.net_voltage(nl_lo.net_of(TerminalRef::new(op, PinId(5))).unwrap());
    assert!(
        approx_eq(v_out_lo, 0.05, 0.05),
        "expected lower rail saturation ~0.05V, got {v_out_lo}"
    );

    // 2. Inverting amplifier: Gain = -Rf/Rin = -2k/1k = -2, Vin = 2V, split rails +/-12V -> Vout ~ -4V
    let mut topo_inv = TopologyStore::new();
    let vp = topo_inv
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_inv.set_component_param(vp, "voltage", 12.0);
    let vm = topo_inv
        .add_component("dc_source", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_inv.set_component_param(vm, "voltage", 12.0);
    let vin = topo_inv
        .add_component("dc_source", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();
    topo_inv.set_component_param(vin, "voltage", 2.0);
    let rin = topo_inv
        .add_component("resistor", GridPos::new(4, 8), Rotation::Deg0, &catalog)
        .unwrap();
    topo_inv.set_component_param(rin, "resistance", 1_000.0);
    let rf = topo_inv
        .add_component("resistor", GridPos::new(8, 8), Rotation::Deg0, &catalog)
        .unwrap();
    topo_inv.set_component_param(rf, "resistance", 2_000.0);
    let opi = topo_inv
        .add_component("opamp", GridPos::new(8, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let ignd = topo_inv
        .add_component("ground", GridPos::new(0, 12), Rotation::Deg0, &catalog)
        .unwrap();

    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vp, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(opi, PinId(3))), // V+ = +12V
            vec![],
        )
        .unwrap();
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vp, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(ignd, PinId(1))),
            vec![],
        )
        .unwrap();
    // Vm negative rail: + to GND, - to opi V- (-12V)
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vm, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(ignd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vm, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(opi, PinId(4))),
            vec![],
        )
        .unwrap();
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(opi, PinId(1))), // IN+ = GND
            Endpoint::Terminal(TerminalRef::new(ignd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vin, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(ignd, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vin, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(rin, PinId(1))),
            vec![],
        )
        .unwrap();
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(rin, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(opi, PinId(2))), // IN-
            vec![],
        )
        .unwrap();
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(rf, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(opi, PinId(2))),
            vec![],
        )
        .unwrap();
    topo_inv
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(rf, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(opi, PinId(5))), // OUT
            vec![],
        )
        .unwrap();

    let nl_inv = compile_netlist(&topo_inv, &catalog);
    let sol_inv = solve_dc(&topo_inv, &nl_inv, &catalog, &mut ws).unwrap();
    assert!(sol_inv.converged);
    let v_out_inv = sol_inv.net_voltage(nl_inv.net_of(TerminalRef::new(opi, PinId(5))).unwrap());
    assert!(
        approx_eq(v_out_inv, -4.0, 0.05),
        "expected inverting amp -4.0V, got {v_out_inv}"
    );
}

