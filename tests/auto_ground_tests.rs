use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::{compile_netlist, NetDiagnostic};
use pixelcircuit::core::topology::{ComponentId, Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn wire(topo: &mut TopologyStore, a: ComponentId, pa: u16, b: ComponentId, pb: u16) {
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(a, PinId(pa))),
        Endpoint::Terminal(TerminalRef::new(b, PinId(pb))),
        vec![],
    )
    .unwrap();
}

#[test]
fn floating_single_island_selects_auto_reference_and_solves_accurately() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    // No explicit GND symbol placed.
    let bat = topo
        .add_component("battery_9v", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(bat, "r_internal", 0.0);

    let r1 = topo
        .add_component("resistor", GridPos::new(6, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r1, "resistance", 1000.0);

    let r2 = topo
        .add_component("resistor", GridPos::new(10, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r2, "resistance", 2000.0);

    wire(&mut topo, bat, 2, r1, 1);
    wire(&mut topo, r1, 2, r2, 1);
    wire(&mut topo, r2, 2, bat, 1);

    let nl = compile_netlist(&topo, &catalog);
    assert!(nl.ground_net.is_none());
    assert_eq!(nl.islands.len(), 1);
    assert!(!nl.islands[0].has_explicit_ground);
    assert!(nl
        .diagnostics
        .iter()
        .any(|d| matches!(d, NetDiagnostic::FloatingCircuitIsland(_))));

    let neg_net = nl.net_of(TerminalRef::new(bat, PinId(1))).unwrap();
    assert_eq!(nl.islands[0].reference_net, neg_net);
    assert!(nl.net(neg_net).unwrap().is_auto_ref);
    assert!(!nl.net(neg_net).unwrap().is_ground);

    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol.converged);
    let mid_net = nl.net_of(TerminalRef::new(r1, PinId(2))).unwrap();
    let v_mid = sol.net_voltage(mid_net);
    assert!(
        (v_mid - 6.0).abs() < 1e-3,
        "expected 9V*(2k/3k)=6.0V, got {v_mid}"
    );
    assert!((sol.component_readings[&r1].current_amps - 0.003).abs() < 1e-5);
}

#[test]
fn explicit_ground_overrides_auto_reference_priority() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let src = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(src, "voltage", 12.0);
    topo.set_component_param(src, "r_internal", 0.0);

    let r1 = topo
        .add_component("resistor", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r1, "resistance", 1000.0);
    let r2 = topo
        .add_component("resistor", GridPos::new(9, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r2, "resistance", 1000.0);

    let gnd = topo
        .add_component("ground", GridPos::new(7, 4), Rotation::Deg0, &catalog)
        .unwrap();

    wire(&mut topo, src, 2, r1, 1);
    wire(&mut topo, r1, 2, r2, 1);
    wire(&mut topo, r2, 2, src, 1);
    // Explicitly ground the midpoint between R1 and R2 -> +6V / -6V split supply!
    wire(&mut topo, r1, 2, gnd, 1);

    let nl = compile_netlist(&topo, &catalog);
    assert_eq!(nl.islands.len(), 1);
    assert!(nl.islands[0].has_explicit_ground);
    let mid_net = nl.net_of(TerminalRef::new(r1, PinId(2))).unwrap();
    assert_eq!(nl.ground_net, Some(mid_net));
    assert_eq!(nl.islands[0].reference_net, mid_net);

    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol.converged);
    let v_pos = sol.net_voltage(nl.net_of(TerminalRef::new(src, PinId(2))).unwrap());
    let v_neg = sol.net_voltage(nl.net_of(TerminalRef::new(src, PinId(1))).unwrap());
    assert!((v_pos - 6.0).abs() < 1e-3, "v_pos={v_pos}");
    assert!((v_neg + 6.0).abs() < 1e-3, "v_neg={v_neg}");
}

#[test]
fn multi_island_isolation_and_transformer_galactic_separation_work() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    // Island A: 5V battery + 1k resistor (floating -> auto ref)
    let bat_a = topo
        .add_component("battery_9v", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(bat_a, "voltage", 5.0);
    topo.set_component_param(bat_a, "r_internal", 0.0);
    let ra = topo
        .add_component("resistor", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(ra, "resistance", 1000.0);
    wire(&mut topo, bat_a, 2, ra, 1);
    wire(&mut topo, ra, 2, bat_a, 1);

    // Island B: Transformer secondary (isolated AC/DC loop) vs primary
    let ac = topo
        .add_component("ac_source", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(ac, "v_peak", 10.0);
    topo.set_component_param(ac, "freq_hz", 50.0);
    let xfmr = topo
        .add_component("transformer", GridPos::new(6, 8), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(xfmr, "turns_ratio", 2.0);
    topo.set_component_param(xfmr, "coupling", 100.0);
    let r_sec = topo
        .add_component("resistor", GridPos::new(12, 8), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_sec, "resistance", 100.0);
    let gnd_p = topo
        .add_component("ground", GridPos::new(0, 12), Rotation::Deg0, &catalog)
        .unwrap();

    // Primary explicitly grounded
    wire(&mut topo, ac, 2, xfmr, 1);
    wire(&mut topo, ac, 1, xfmr, 2);
    wire(&mut topo, ac, 1, gnd_p, 1);

    // Secondary completely isolated from primary and Island A
    wire(&mut topo, xfmr, 3, r_sec, 1);
    wire(&mut topo, xfmr, 4, r_sec, 2);

    let nl = compile_netlist(&topo, &catalog);
    // 3 isolated islands: Battery+Ra, Primary+GND, Secondary+Rsec
    assert_eq!(nl.islands.len(), 3, "expected 3 isolated islands, got {}", nl.islands.len());

    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol.converged);
    assert!((sol.component_readings[&ra].current_amps - 0.005).abs() < 1e-4);
}
