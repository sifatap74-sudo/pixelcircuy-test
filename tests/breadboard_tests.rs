use pixelcircuit::core::breadboard::{BreadboardId, BreadboardInstance, BreadboardKind};
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::topology::{BreadboardHoleRef, Endpoint, TerminalRef, TopologyStore, WireColor};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::workspace::SolverWorkspace;

#[test]
fn breadboard_400_and_830_hole_counts_and_rail_isolation() {
    let bb400 = BreadboardInstance::new(
        BreadboardId(1),
        BreadboardKind::Board400,
        "BB1".to_string(),
        GridPos::new(0, 0),
        Rotation::Deg0,
    );
    assert_eq!(bb400.holes().len(), 400);

    let bb830 = BreadboardInstance::new(
        BreadboardId(2),
        BreadboardKind::Board830,
        "BB2".to_string(),
        GridPos::new(0, 0),
        Rotation::Deg0,
    );
    assert_eq!(bb830.holes().len(), 830);

    // 400-pt: A1 and E1 share a strip; F1 is isolated across trench; A2 is in column 2.
    let a1 = bb400.holes().iter().find(|h| h.label == "A1").unwrap();
    let e1 = bb400.holes().iter().find(|h| h.label == "E1").unwrap();
    let f1 = bb400.holes().iter().find(|h| h.label == "F1").unwrap();
    let a2 = bb400.holes().iter().find(|h| h.label == "A2").unwrap();
    assert_eq!(a1.internal_net_group, e1.internal_net_group);
    assert_ne!(a1.internal_net_group, f1.internal_net_group);
    assert_ne!(a1.internal_net_group, a2.internal_net_group);

    // 400-pt: TOP+1 and TOP+25 are on the same continuous rail.
    let top_p1 = bb400.holes().iter().find(|h| h.label == "TOP+1").unwrap();
    let top_p25 = bb400.holes().iter().find(|h| h.label == "TOP+25").unwrap();
    let top_m1 = bb400.holes().iter().find(|h| h.label == "TOP-1").unwrap();
    assert_eq!(top_p1.internal_net_group, top_p25.internal_net_group);
    assert_ne!(top_p1.internal_net_group, top_m1.internal_net_group);

    // 830-pt: TOP+1..25 is isolated from TOP+26..50 (split power rails).
    let b8_p1 = bb830.holes().iter().find(|h| h.label == "TOP+1").unwrap();
    let b8_p25 = bb830.holes().iter().find(|h| h.label == "TOP+25").unwrap();
    let b8_p26 = bb830.holes().iter().find(|h| h.label == "TOP+26").unwrap();
    assert_eq!(b8_p1.internal_net_group, b8_p25.internal_net_group);
    assert_ne!(b8_p1.internal_net_group, b8_p26.internal_net_group);
}

#[test]
fn breadboard_rotation_inverse_lookup_matches_forward_transform() {
    for rot in Rotation::ALL {
        let bb = BreadboardInstance::new(
            BreadboardId(1),
            BreadboardKind::Board400,
            "BB1".to_string(),
            GridPos::new(-6, 4),
            rot,
        );
        for hole in bb.holes() {
            let world = bb.hole_world_pos(hole.id).expect("world pos");
            let found = bb.hole_at_world_pos(world).expect("inverse hole hit");
            assert_eq!(found.id, hole.id, "mismatch at rot {:?} for {}", rot, hole.label);
        }
    }
}

#[test]
fn breadboard_dip8_straddles_trench_and_battery_resistor_led_simulates() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let bb_id = topo.add_breadboard(BreadboardKind::Board400, GridPos::new(0, 0), Rotation::Deg0);

    // Verify 555 DIP-8 IC rotated 90 deg at (5, 8) straddles Row E (y=8) and Row F (y=11)
    let ic = topo
        .add_component("ic_555", GridPos::new(5, 8), Rotation::Deg90, &catalog)
        .unwrap();

    // Battery + Ground + Resistor + Red LED wired on breadboard strips & rails
    let bat = topo
        .add_component("battery_9v", GridPos::new(-5, 1), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(bat, "voltage", 9.0);
    topo.set_component_param(bat, "r_internal", 0.0);

    let gnd = topo
        .add_component("ground", GridPos::new(-5, 3), Rotation::Deg0, &catalog)
        .unwrap();

    // Resistor placed horizontally on row B: (3, 5) [B2] -> (5, 5) [B4]
    let res = topo
        .add_component("resistor", GridPos::new(3, 5), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(res, "resistance", 330.0);

    // Red LED placed horizontally on row C: (5, 6) [C4] -> (6, 6) [C5]
    let led = topo
        .add_component("led_red", GridPos::new(5, 6), Rotation::Deg0, &catalog)
        .unwrap();

    let bb = topo.breadboard(bb_id).unwrap().clone();
    let hole_id = |label: &str| bb.holes().iter().find(|h| h.label == label).unwrap().id;
    let href = |label: &str| BreadboardHoleRef::new(bb_id, hole_id(label));

    // Wire Battery (-) -> GND, GND -> TOP-1 rail, Battery (+) -> TOP+1 rail
    topo.add_wire_colored(
        Endpoint::Terminal(TerminalRef::new(bat, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
        WireColor::Black,
    )
    .unwrap();
    topo.add_wire_colored(
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        Endpoint::BreadboardHole(href("TOP-1")),
        vec![],
        WireColor::Black,
    )
    .unwrap();
    topo.add_wire_colored(
        Endpoint::Terminal(TerminalRef::new(bat, PinId(2))),
        Endpoint::BreadboardHole(href("TOP+1")),
        vec![],
        WireColor::Red,
    )
    .unwrap();

    // Jumper TOP+2 -> A2 (supplies resistor pin A at B2) and A5 (LED cathode at C5) -> TOP-5
    topo.add_wire_colored(
        Endpoint::BreadboardHole(href("TOP+2")),
        Endpoint::BreadboardHole(href("A2")),
        vec![],
        WireColor::Red,
    )
    .unwrap();
    topo.add_wire_colored(
        Endpoint::BreadboardHole(href("A5")),
        Endpoint::BreadboardHole(href("TOP-5")),
        vec![],
        WireColor::Black,
    )
    .unwrap();

    let netlist = compile_netlist(&topo, &catalog);
    // Confirm DIP-8 pins landed in holes across trench (different nets on top vs bottom rows)
    let ic_p1 = netlist.net_of(TerminalRef::new(ic, PinId(1))).unwrap();
    let ic_p8 = netlist.net_of(TerminalRef::new(ic, PinId(8))).unwrap();
    assert_ne!(ic_p1, ic_p8);

    // Resistor & LED pins auto-inserted into breadboard holes
    assert!(netlist.inserted_into.contains_key(&TerminalRef::new(res, PinId(1))));
    assert!(netlist.inserted_into.contains_key(&TerminalRef::new(led, PinId(2))));

    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).expect("solve breadboard LED circuit");
    assert!(sol.converged);

    let r_read = &sol.component_readings[&res];
    let led_read = &sol.component_readings[&led];
    // 9V supply - ~2.0V LED drop = ~7V across 330 Ohm => ~21 mA
    assert!(
        r_read.current_amps > 0.015 && r_read.current_amps < 0.025,
        "expected ~21mA, got {}",
        r_read.current_amps
    );
    assert!(led_read.led_brightness > 0.7, "LED should light up");

    // Increasing resistor to 3.3k must cut current ~10x
    topo.set_component_param(res, "resistance", 3_300.0);
    let nl2 = compile_netlist(&topo, &catalog);
    let sol2 = solve_dc(&topo, &nl2, &catalog, &mut ws).unwrap();
    let i2 = sol2.component_readings[&res].current_amps;
    assert!(i2 < r_read.current_amps * 0.2, "expected reduced current, got {i2}");
}
