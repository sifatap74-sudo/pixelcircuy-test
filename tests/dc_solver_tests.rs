use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::linear::SimError;
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn voltage_divider_matches_analytical_solution() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 12.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let r1 = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r1, "resistance", 1_000.0);

    let r2 = topo
        .add_component("resistor", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r2, "resistance", 3_000.0);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r1, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r1, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r2, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r2, PinId(2))),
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

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).expect("DC solve succeeds");

    let mid_net = netlist.net_of(TerminalRef::new(r1, PinId(2))).unwrap();
    let v_mid = sol.net_voltage(mid_net);
    assert!(approx_eq(v_mid, 9.0, 1e-6), "expected 9.0V, got {v_mid}");

    let r1_reading = &sol.component_readings[&r1];
    assert!(
        approx_eq(r1_reading.current_amps, 0.003, 1e-7),
        "expected 3mA, got {}",
        r1_reading.current_amps
    );
}

#[test]
fn dc_source_internal_resistance_causes_realistic_terminal_droop() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 10.0);
    topo.set_component_param(vdc, "r_internal", 1.0);

    let r_load = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_load, "resistance", 9.0);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r_load, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r_load, PinId(2))),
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

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();

    let pos_net = netlist.net_of(TerminalRef::new(vdc, PinId(2))).unwrap();
    assert!(approx_eq(sol.net_voltage(pos_net), 9.0, 1e-6));
    assert!(approx_eq(
        sol.component_readings[&vdc].current_amps,
        1.0,
        1e-6
    ));
}

#[test]
fn floating_circuit_simulates_via_auto_reference_and_conflicting_ideal_sources_error() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();
    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 9.0);
    let r = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 1_000.0);
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
        vec![],
    )
    .unwrap();

    let netlist = compile_netlist(&topo, &catalog);
    assert_eq!(netlist.islands.len(), 1);
    assert!(!netlist.islands[0].has_explicit_ground);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).expect("floating loop solves cleanly");
    assert!(approx_eq(sol.component_readings[&r].current_amps, 0.009, 1e-4));

    // Genuine topological singularity: two 0-Ohm ideal voltage sources tied in parallel across the same nodes.
    let mut bad_topo = TopologyStore::new();
    let v1 = bad_topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    bad_topo.set_component_param(v1, "voltage", 5.0);
    bad_topo.set_component_param(v1, "r_internal", 0.0);
    let v2 = bad_topo
        .add_component("dc_source", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    bad_topo.set_component_param(v2, "voltage", 9.0);
    bad_topo.set_component_param(v2, "r_internal", 0.0);
    bad_topo
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v1, PinId(1))),
            Endpoint::Terminal(TerminalRef::new(v2, PinId(1))),
            vec![],
        )
        .unwrap();
    bad_topo
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(v1, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(v2, PinId(2))),
            vec![],
        )
        .unwrap();
    let bad_nl = compile_netlist(&bad_topo, &catalog);
    let err = solve_dc(&bad_topo, &bad_nl, &catalog, &mut ws).unwrap_err();
    assert_eq!(err, SimError::SingularMatrix);
}

#[test]
fn nonlinear_led_newton_raphson_converges_and_illuminates() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 5.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let r = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 150.0);

    let led = topo
        .add_component("led_red", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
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

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol.converged);

    let led_read = &sol.component_readings[&led];
    // 5V - 2.0V Vf = 3.0V / 150 Ohm = 20 mA
    assert!(approx_eq(led_read.voltage_drop, 2.0, 0.15));
    assert!(approx_eq(led_read.current_amps, 0.02, 0.002));
    assert!(led_read.led_brightness > 0.85);
}

#[test]
fn zener_diode_clamps_reverse_breakdown_voltage() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 12.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let r = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 1_000.0);

    let zener = topo
        .add_component("zener_diode", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(zener, "v_zener", 5.1);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    // Reverse bias: +12V -> R -> Zener Cathode (Pin 2), Anode (Pin 1) -> GND
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(zener, PinId(2))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(zener, PinId(1))),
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

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol.converged);

    let v_out = sol.net_voltage(nl.net_of(TerminalRef::new(zener, PinId(2))).unwrap());
    assert!(
        approx_eq(v_out, 5.1, 0.1),
        "expected Zener clamp near 5.1V, got {v_out}"
    );
}

#[test]
fn transient_rc_step_response_charges_exponentially() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 5.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let r = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 1_000.0);

    let cap = topo
        .add_component("capacitor", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(cap, "capacitance", 10e-6); // tau = 10ms

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(cap, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(cap, PinId(2))),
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

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();

    // Advance 10ms (= 1 tau) in 0.2ms steps => Vc ~ 5 * (1 - e^-1) ~ 3.16V
    for _ in 0..50 {
        engine
            .step(0.0002, &topo, &nl, &catalog, &mut ws, Some(cap))
            .unwrap();
    }
    let vc = engine
        .last_solution
        .as_ref()
        .unwrap()
        .component_readings[&cap]
        .voltage_drop;
    assert!(
        approx_eq(vc, 3.16, 0.15),
        "expected ~3.16V at t=tau, got {vc}"
    );
    assert_eq!(engine.scope.samples.len(), 50);
}
