use std::collections::HashSet;

use pixelcircuit::core::breadboard::BreadboardKind;
use pixelcircuit::core::catalog::{ComponentCatalog, BENCH_POWER_SUPPLY_DEF};
use pixelcircuit::core::coord::{GridPos, GridSize, Rotation};
use pixelcircuit::core::electrical::{is_positive_terminal, size_scale_bounds, SimSupportLevel};
use pixelcircuit::core::explanations::explain_component;
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::workspace::SolverWorkspace;

#[test]
fn realistic_component_dimensions_and_breadboard_pin_alignment() {
    let catalog = ComponentCatalog::new();

    // Compact 5mm LEDs occupy 2 adjacent holes (0.1" / 2.54mm pitch) instead of 3 holes.
    for id in ["led_red", "led_green", "led_yellow", "led_blue"] {
        let def = catalog.by_id(id).expect("led exists");
        assert_eq!(def.footprint.size, GridSize::new(2, 1));
        assert_eq!(def.footprint.pins[0].local_pos, GridPos::new(0, 0));
        assert_eq!(def.footprint.pins[1].local_pos, GridPos::new(1, 0));
        assert!(def.footprint.body_height_px <= 14);
    }

    // Other compact radial/disc components also use 2-hole footprints, while axial resistor stays 3-hole.
    for id in ["capacitor", "cap_electrolytic", "pushbutton", "ldr_sensor", "gate_not"] {
        let def = catalog.by_id(id).expect("compact part exists");
        assert_eq!(def.footprint.size, GridSize::new(2, 1));
    }
    let resistor = catalog.by_id("resistor").unwrap();
    assert_eq!(resistor.footprint.size, GridSize::new(3, 1));

    // Verify all scaled bounds keep distinct world pin coordinates across allowed scale range.
    for def in catalog.all() {
        if let Some((min_s, max_s)) = size_scale_bounds(def.electrical.model, def.footprint.pins.len()) {
            let mut s = min_s;
            while s <= max_s + 1e-4 {
                for rot in Rotation::ALL {
                    let pins = def.footprint.world_pins_scaled(GridPos::new(10, 10), rot, s);
                    let bounds = def.footprint.world_bounds_scaled(GridPos::new(10, 10), rot, s);
                    let unique: HashSet<GridPos> = pins.iter().map(|p| p.pos).collect();
                    assert_eq!(
                        unique.len(),
                        pins.len(),
                        "{} collapsed pins at rot={:?}, scale={}",
                        def.id,
                        rot,
                        s
                    );
                    for p in &pins {
                        assert!(bounds.contains(p.pos));
                    }
                }
                s += 0.25;
            }
        }
    }

    // Verify 2-hole LED inserts cleanly into two adjacent breadboard strip holes (different columns).
    let mut topo = TopologyStore::new();
    let _bb = topo.add_breadboard(BreadboardKind::Board400, GridPos::new(0, 0), Rotation::Deg0);
    let led = topo
        .add_component("led_red", GridPos::new(5, 6), Rotation::Deg0, &catalog)
        .unwrap();
    let nl = compile_netlist(&topo, &catalog);
    let h1 = nl.inserted_into[&TerminalRef::new(led, PinId(1))];
    let h2 = nl.inserted_into[&TerminalRef::new(led, PinId(2))];
    assert_ne!(h1, h2);
    assert_ne!(
        nl.net_of(TerminalRef::new(led, PinId(1))),
        nl.net_of(TerminalRef::new(led, PinId(2)))
    );
}

#[test]
fn all_components_have_unique_beginner_friendly_explanations() {
    let catalog = ComponentCatalog::new();
    let mut seen_what = HashSet::new();

    for def in catalog.all().iter().chain(std::iter::once(&BENCH_POWER_SUPPLY_DEF)) {
        let exp = explain_component(def);
        assert_eq!(exp.title, def.name);
        assert!(!exp.what_it_is.trim().is_empty());
        assert!(!exp.what_it_does.trim().is_empty());
        assert!(!exp.how_it_works.trim().is_empty());
        assert!(!exp.applications.trim().is_empty());
        assert!(!exp.terminals.is_empty());
        assert!(!exp.characteristics.is_empty());
        assert!(
            seen_what.insert(exp.what_it_is),
            "duplicate explanation text found for {}",
            def.id
        );

        if def.electrical.model.support_level() == SimSupportLevel::Unsupported
            && !def.id.starts_with("breadboard")
        {
            assert!(
                exp.characteristics.iter().any(|c| c.to_ascii_lowercase().contains("unsupported")),
                "unsupported part {} should disclose unsupported status",
                def.id
            );
        }
    }
}

#[test]
fn positive_terminal_leg_markers_match_electrical_polarity_and_nonpolarized_remain_steel() {
    let catalog = ComponentCatalog::new();

    // Pin 1 (+) positive polarized parts
    for id in ["led_red", "led_green", "diode", "diode_schottky", "zener_diode", "cap_electrolytic", "dc_motor"] {
        let def = catalog.by_id(id).unwrap();
        assert!(is_positive_terminal(def.electrical.model, PinId(1)), "{id} Pin 1 must be +");
        assert!(!is_positive_terminal(def.electrical.model, PinId(2)), "{id} Pin 2 must be -");
    }

    // Pin 2 (+) positive sources and polarized instruments
    for id in ["battery_9v", "dc_source", "bench_power_supply", "voltmeter", "ammeter", "multimeter", "oscilloscope_probe"] {
        let def = catalog.by_id(id).unwrap();
        assert!(!is_positive_terminal(def.electrical.model, PinId(1)), "{id} Pin 1 must be -");
        assert!(is_positive_terminal(def.electrical.model, PinId(2)), "{id} Pin 2 must be +");
    }

    // Non-polarized / multi-pin components keep all legs steel
    for id in ["resistor", "capacitor", "inductor", "ac_source", "potentiometer", "spst_switch", "bjt_npn", "mosfet_n", "opamp", "ic_555", "gate_and", "ldr_sensor"] {
        let def = catalog.by_id(id).unwrap();
        for p in def.footprint.pins {
            assert!(
                !is_positive_terminal(def.electrical.model, p.id),
                "{id} pin {:?} should remain steel-colored",
                p.id
            );
        }
    }

    // Confirm electrical verification: battery (+) -> resistor -> LED (+) -> (-) -> GND illuminates LED,
    // and motor (+) -> (-) spins in positive direction.
    let mut topo = TopologyStore::new();
    let bat = topo.add_component("battery_9v", GridPos::new(0, 0), Rotation::Deg0, &catalog).unwrap();
    topo.set_component_param(bat, "r_internal", 0.0);
    let res = topo.add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog).unwrap();
    topo.set_component_param(res, "resistance", 330.0);
    let led = topo.add_component("led_red", GridPos::new(8, 0), Rotation::Deg0, &catalog).unwrap();
    let mtr = topo.add_component("dc_motor", GridPos::new(4, 3), Rotation::Deg0, &catalog).unwrap();
    let gnd = topo.add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog).unwrap();

    topo.add_wire(Endpoint::Terminal(TerminalRef::new(bat, PinId(2))), Endpoint::Terminal(TerminalRef::new(res, PinId(1))), vec![]).unwrap();
    topo.add_wire(Endpoint::Terminal(TerminalRef::new(res, PinId(2))), Endpoint::Terminal(TerminalRef::new(led, PinId(1))), vec![]).unwrap();
    topo.add_wire(Endpoint::Terminal(TerminalRef::new(led, PinId(2))), Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))), vec![]).unwrap();
    topo.add_wire(Endpoint::Terminal(TerminalRef::new(bat, PinId(2))), Endpoint::Terminal(TerminalRef::new(mtr, PinId(1))), vec![]).unwrap();
    topo.add_wire(Endpoint::Terminal(TerminalRef::new(mtr, PinId(2))), Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))), vec![]).unwrap();
    topo.add_wire(Endpoint::Terminal(TerminalRef::new(bat, PinId(1))), Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))), vec![]).unwrap();

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol.converged);
    assert!(sol.component_readings[&led].led_brightness > 0.7);
    assert!(sol.component_readings[&mtr].motor_speed > 0.5);
}
