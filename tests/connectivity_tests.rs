use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::{compile_netlist, NetDiagnostic};
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};

#[test]
fn wire_branching_creates_junction_and_unifies_net() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let r1 = topo
        .add_component("resistor", GridPos::new(6, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let r2 = topo
        .add_component("resistor", GridPos::new(6, 4), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    // Wire VDC(+) to R1(A)
    let w_top = topo
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(r1, PinId(1))),
            vec![GridPos::new(4, 0)],
        )
        .unwrap();

    // Branch R2(A) into the middle of w_top at (4, 0)
    let (_jid, w_branch) = topo
        .connect_to_wire(
            Endpoint::Terminal(TerminalRef::new(r2, PinId(1))),
            w_top,
            GridPos::new(4, 0),
            vec![GridPos::new(4, 4)],
        )
        .unwrap();

    assert_eq!(topo.junctions().len(), 1);
    assert_eq!(topo.wires().len(), 3);

    // Connect GND to VDC(-)
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
        vec![],
    )
    .unwrap();

    let netlist = compile_netlist(&topo, &catalog);
    let n_vpos = netlist.net_of(TerminalRef::new(vdc, PinId(2))).unwrap();
    let n_r1 = netlist.net_of(TerminalRef::new(r1, PinId(1))).unwrap();
    let n_r2 = netlist.net_of(TerminalRef::new(r2, PinId(1))).unwrap();
    assert_eq!(n_vpos, n_r1);
    assert_eq!(n_vpos, n_r2);

    // Removing the branch heals the degree-2 junction back into a single wire.
    assert!(topo.remove_wire(w_branch));
    assert_eq!(topo.junctions().len(), 0);
    assert_eq!(topo.wires().len(), 2);

    let netlist_after = compile_netlist(&topo, &catalog);
    assert_ne!(
        netlist_after.net_of(TerminalRef::new(vdc, PinId(2))),
        netlist_after.net_of(TerminalRef::new(r2, PinId(1)))
    );
}

#[test]
fn moving_and_rotating_component_updates_terminal_coords_while_keeping_connectivity() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let r1 = topo
        .add_component("resistor", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();

    let wire_id = topo
        .add_wire(
            Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(r1, PinId(1))),
            vec![],
        )
        .unwrap();

    let v_before = topo.topology_version();
    topo.move_component(r1, GridPos::new(8, 2));
    topo.rotate_component(r1, Rotation::Deg90);
    assert!(topo.topology_version() > v_before);

    let poly = topo.wire_polyline(wire_id, &catalog).unwrap();
    assert_eq!(poly.first().copied(), Some(GridPos::new(2, 0)));
    assert_eq!(poly.last().copied(), Some(GridPos::new(8, 2)));

    let netlist = compile_netlist(&topo, &catalog);
    assert_eq!(
        netlist.net_of(TerminalRef::new(vdc, PinId(2))),
        netlist.net_of(TerminalRef::new(r1, PinId(1)))
    );
    assert!(netlist
        .diagnostics
        .iter()
        .any(|d| matches!(d, NetDiagnostic::FloatingCircuitIsland(_))));
    assert!(!netlist
        .diagnostics
        .contains(&NetDiagnostic::MissingGroundReference));
}
