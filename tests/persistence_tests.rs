use pixelcircuit::core::breadboard::BreadboardKind;
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::electrical::{parse_engineering, ParamUnit};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{
    deserialize_topology, load_project_from_file, save_project_to_file, serialize_topology,
};
use pixelcircuit::core::topology::{
    BreadboardHoleRef, Endpoint, TerminalRef, TopologyStore, WireColor,
};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::workspace::SolverWorkspace;

#[test]
fn engineering_unit_parser_handles_si_prefixes_and_units() {
    assert!((parse_engineering("4.7k", ParamUnit::Ohms).unwrap() - 4_700.0).abs() < 1e-6);
    assert!((parse_engineering("1.5 MΩ", ParamUnit::Ohms).unwrap() - 1_500_000.0).abs() < 1e-3);
    assert!((parse_engineering("220uF", ParamUnit::Farads).unwrap() - 220e-6).abs() < 1e-9);
    assert!((parse_engineering("10 nF", ParamUnit::Farads).unwrap() - 10e-9).abs() < 1e-12);
    assert!((parse_engineering("500mA", ParamUnit::Amps).unwrap() - 0.5).abs() < 1e-6);
    assert!((parse_engineering("9V", ParamUnit::Volts).unwrap() - 9.0).abs() < 1e-6);
    assert_eq!(parse_engineering("closed", ParamUnit::Boolean), Some(1.0));
    assert_eq!(parse_engineering("open", ParamUnit::Boolean), Some(0.0));
}

#[test]
fn save_and_load_roundtrip_preserves_topology_params_colors_and_solution() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let bb = topo.add_breadboard(BreadboardKind::Board830, GridPos::new(0, 0), Rotation::Deg0);
    let hole_a1 = topo.breadboard(bb).unwrap().holes()[0].id;

    let vdc = topo
        .add_component("dc_source", GridPos::new(-5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 5.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let r1 = topo
        .add_component("resistor", GridPos::new(2, -4), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r1, "resistance", 4_700.0);

    let gnd = topo
        .add_component("ground", GridPos::new(-5, 3), Rotation::Deg0, &catalog)
        .unwrap();

    let w1 = topo
        .add_wire_colored(
            Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(r1, PinId(1))),
            vec![GridPos::new(0, -4)],
            WireColor::Red,
        )
        .unwrap();
    topo.add_wire_colored(
        Endpoint::Terminal(TerminalRef::new(r1, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
        WireColor::Black,
    )
    .unwrap();
    topo.add_wire_colored(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
        WireColor::Black,
    )
    .unwrap();
    topo.connect_to_wire_colored(
        Endpoint::BreadboardHole(BreadboardHoleRef::new(bb, hole_a1)),
        w1,
        GridPos::new(0, -4),
        vec![],
        WireColor::Yellow,
    )
    .unwrap();

    let json = serialize_topology(&topo);
    let restored = deserialize_topology(&json, &catalog).expect("valid pxc json");

    assert_eq!(restored.breadboards().len(), 1);
    assert_eq!(restored.breadboards()[0].kind, BreadboardKind::Board830);
    assert_eq!(restored.components().len(), 3);
    assert_eq!(restored.junctions().len(), 1);
    assert_eq!(restored.wires().len(), 5);
    assert_eq!(
        restored.component(r1).unwrap().param("resistance"),
        Some(4_700.0)
    );
    assert!(restored.wires().iter().any(|w| w.color == WireColor::Yellow));

    // Also verify disk save/load roundtrip
    let tmp_path = std::env::temp_dir().join("pixelcircuit_roundtrip_test.pxc");
    save_project_to_file(&tmp_path, &topo).expect("write pxc");
    let from_disk = load_project_from_file(&tmp_path, &catalog).expect("read pxc");
    let _ = std::fs::remove_file(&tmp_path);

    let nl_orig = compile_netlist(&topo, &catalog);
    let nl_disk = compile_netlist(&from_disk, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol_orig = solve_dc(&topo, &nl_orig, &catalog, &mut ws).unwrap();
    let sol_disk = solve_dc(&from_disk, &nl_disk, &catalog, &mut ws).unwrap();
    assert!(
        (sol_orig.component_readings[&r1].current_amps
            - sol_disk.component_readings[&r1].current_amps)
            .abs()
            < 1e-12
    );
}

#[test]
fn legacy_v1_json_without_new_fields_loads_with_safe_defaults() {
    let catalog = ComponentCatalog::new();
    let legacy = r#"{
        "version": 1,
        "breadboards": [
            {"id": 1, "kind": "400", "origin": [0, 0], "rotation": 0, "designator": "BB1"}
        ],
        "components": [
            {"id": 1, "def_id": "resistor", "origin": [2, 2], "rotation": 0, "designator": "R1", "params": {"resistance": 330}}
        ],
        "junctions": [],
        "wires": []
    }"#;
    let topo = deserialize_topology(legacy, &catalog).expect("legacy v1 json should load");
    let bb = topo.breadboards().first().unwrap();
    assert_eq!(bb.origin, GridPos::new(0, 0));
    assert_eq!(bb.rotation, Rotation::Deg0);
    assert!(!bb.locked);
    let comp = topo.components().first().unwrap();
    assert_eq!(comp.origin, GridPos::new(2, 2));
    assert_eq!(comp.rotation, Rotation::Deg0);
    assert_eq!(comp.param("resistance"), Some(330.0));
    assert_eq!(comp.size_scale, 1.0);
    assert!(!comp.locked);
    assert!(comp.locked_board.is_none());
    assert_eq!(comp.damage, 0.0);
    assert!(!comp.damaged);
}

#[test]
fn legacy_v1_origin_rotation_and_simulation_roundtrip() {
    let catalog = ComponentCatalog::new();
    let legacy = r#"{
        "version": 1,
        "breadboards": [
            {"id": 1, "kind": "830", "origin": [-4, 2], "rotation": 90, "designator": "BB1"}
        ],
        "components": [
            {"id": 1, "def_id": "dc_source", "origin": [-10, 0], "rotation": 0, "designator": "V1", "params": {"voltage": 10.0, "r_internal": 0.0}},
            {"id": 2, "def_id": "resistor", "origin": [2, -3], "rotation": 270, "designator": "R1", "params": {"resistance": 1000}},
            {"id": 3, "def_id": "ground", "origin": [-10, 4], "rotation": 180, "designator": "GND1"}
        ],
        "junctions": [],
        "wires": [
            {"id": 1, "a": {"kind": "term", "comp": 1, "pin": 2}, "b": {"kind": "term", "comp": 2, "pin": 1}, "color": "red", "waypoints": []},
            {"id": 2, "a": {"kind": "term", "comp": 2, "pin": 2}, "b": {"kind": "term", "comp": 3, "pin": 1}, "color": "black", "waypoints": []},
            {"id": 3, "a": {"kind": "term", "comp": 1, "pin": 1}, "b": {"kind": "term", "comp": 3, "pin": 1}, "color": "black", "waypoints": []}
        ]
    }"#;

    let topo = deserialize_topology(legacy, &catalog).expect("legacy v1 circuit should load");
    let bb = &topo.breadboards()[0];
    assert_eq!(bb.kind, BreadboardKind::Board830);
    assert_eq!(bb.origin, GridPos::new(-4, 2));
    assert_eq!(bb.rotation, Rotation::Deg90);
    assert!(!bb.locked);

    let r1 = topo.components()[1].id;
    assert_eq!(topo.component(r1).unwrap().origin, GridPos::new(2, -3));
    assert_eq!(topo.component(r1).unwrap().rotation, Rotation::Deg270);
    assert_eq!(topo.component(r1).unwrap().size_scale, 1.0);
    assert!(!topo.component(r1).unwrap().locked);
    assert!(topo.component(r1).unwrap().locked_board.is_none());
    assert_eq!(topo.component(r1).unwrap().damage, 0.0);
    assert!(!topo.component(r1).unwrap().damaged);

    // Re-serializes into current format and preserves DC simulation result
    let current_json = serialize_topology(&topo);
    assert!(current_json.contains("\"format\": \"pixelcircuit-project\""));
    let re_loaded = deserialize_topology(&current_json, &catalog).expect("re-serialized json loads");

    let nl_legacy = compile_netlist(&topo, &catalog);
    let nl_current = compile_netlist(&re_loaded, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol_legacy = solve_dc(&topo, &nl_legacy, &catalog, &mut ws).unwrap();
    let sol_current = solve_dc(&re_loaded, &nl_current, &catalog, &mut ws).unwrap();
    assert!((sol_legacy.component_readings[&r1].current_amps - 0.01).abs() < 1e-9);
    assert!(
        (sol_legacy.component_readings[&r1].current_amps
            - sol_current.component_readings[&r1].current_amps)
            .abs()
            < 1e-12
    );
}

#[test]
fn rejects_unsupported_versions_invalid_headers_and_malformed_coords() {
    let catalog = ComponentCatalog::new();

    // Invalid format identifier
    let bad_format = r#"{"format": "other-sim", "version": 1, "breadboards": [], "components": [], "junctions": [], "wires": []}"#;
    assert!(deserialize_topology(bad_format, &catalog).is_err());

    // Unsupported version with current format
    let bad_ver_current = r#"{"format": "pixelcircuit-project", "version": 2, "breadboards": [], "components": [], "junctions": [], "wires": []}"#;
    assert!(deserialize_topology(bad_ver_current, &catalog).is_err());

    // Unsupported version without format header
    let bad_ver_legacy = r#"{"version": 2, "breadboards": [], "components": [], "junctions": [], "wires": []}"#;
    assert!(deserialize_topology(bad_ver_legacy, &catalog).is_err());

    // Missing version altogether
    let missing_ver = r#"{"format": "pixelcircuit-project", "breadboards": []}"#;
    assert!(deserialize_topology(missing_ver, &catalog).is_err());

    // Current format requires x/y rather than legacy origin
    let current_with_legacy_origin = r#"{
        "format": "pixelcircuit-project",
        "version": 1,
        "breadboards": [{"id": 1, "kind": "400", "origin": [0, 0], "rotation": 0}],
        "components": [],
        "junctions": [],
        "wires": []
    }"#;
    assert!(deserialize_topology(current_with_legacy_origin, &catalog).is_err());

    // Legacy v1 rejects malformed origin array
    let legacy_bad_origin = r#"{
        "version": 1,
        "breadboards": [{"id": 1, "kind": "400", "origin": [0], "rotation": 0}],
        "components": [],
        "junctions": [],
        "wires": []
    }"#;
    assert!(deserialize_topology(legacy_bad_origin, &catalog).is_err());
}

