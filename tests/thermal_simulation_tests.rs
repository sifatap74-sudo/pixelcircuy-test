use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::datasheet::{
    derated_max_power_watts, effective_capacitor_esr_at_temp, effective_resistance_at_temp,
    step_lumped_thermal_c, ThermalProvenance, ThermalRatings, DEFAULT_AMBIENT_TEMP_C,
};
use pixelcircuit::core::electrical::{
    compute_component_stress_thermal, effective_thermal_ratings, StressLevel,
};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::transient::{advance_component_damage, TransientEngine};
use pixelcircuit::sim::workspace::SolverWorkspace;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn lumped_thermal_rc_heating_and_cooling_match_exact_exponential_and_timestep_invariance() {
    let th = ThermalRatings {
        t_ambient_min_c: -55.0,
        t_ambient_max_c: 155.0,
        t_junction_max_c: Some(155.0),
        r_theta_ja_c_per_w: Some(140.0),
        c_th_j_per_c: Some(0.035),
        t_derate_start_c: 70.0,
        tcr_ppm_per_c: Some(-350.0),
        vf_tempco_v_per_c: None,
        provenance: ThermalProvenance::DatasheetPlusDerivedTau,
    };
    let tau = th.thermal_time_constant_sec().expect("tau = R * C");
    assert!(approx_eq(tau, 140.0 * 0.035, 1e-12));

    let t_amb = 25.0;
    let p_heat = 0.5; // T_steady = 25 + 0.5 * 140 = 95 C
    let total_t = 4.9; // 1 tau

    let mut t_fine = t_amb;
    for _ in 0..98 {
        t_fine = step_lumped_thermal_c(t_fine, t_amb, p_heat, 0.05, &th).unwrap();
    }
    let mut t_coarse = t_amb;
    for _ in 0..5 {
        t_coarse = step_lumped_thermal_c(t_coarse, t_amb, p_heat, 0.98, &th).unwrap();
    }
    let t_single = step_lumped_thermal_c(t_amb, t_amb, p_heat, total_t, &th).unwrap();
    let t_analytical = 95.0 + (25.0 - 95.0) * (-total_t / tau).exp();

    assert!(approx_eq(t_fine, t_analytical, 1e-9));
    assert!(approx_eq(t_coarse, t_analytical, 1e-9));
    assert!(approx_eq(t_single, t_analytical, 1e-9));

    // Cooling back toward ambient when power is removed (P = 0 W)
    let t_after_cool = step_lumped_thermal_c(t_single, t_amb, 0.0, 20.0 * tau, &th).unwrap();
    assert!(approx_eq(t_after_cool, t_amb, 1e-6));
}

#[test]
fn catalog_thermal_provenance_and_power_scaled_networks_are_distinct() {
    let catalog = ComponentCatalog::new();

    let res = catalog.by_id("resistor").unwrap();
    let res_th = res.datasheet.thermal.expect("resistor thermal");
    assert_eq!(res_th.provenance, ThermalProvenance::DatasheetPlusDerivedTau);
    assert!(res_th.c_th_j_per_c.is_some());
    assert!(res_th.tcr_ppm_per_c.is_some());

    let th_quarter_w = effective_thermal_ratings(
        res.electrical.model,
        &[("power_rating", 0.25)],
        res.electrical.max_power_watts,
        &res_th,
    );
    let th_five_w = effective_thermal_ratings(
        res.electrical.model,
        &[("power_rating", 5.0)],
        res.electrical.max_power_watts,
        &res_th,
    );
    assert!(th_five_w.r_theta_ja_c_per_w.unwrap() < th_quarter_w.r_theta_ja_c_per_w.unwrap());
    assert!(th_five_w.c_th_j_per_c.unwrap() > th_quarter_w.c_th_j_per_c.unwrap());

    let diode = catalog.by_id("diode").unwrap();
    let d_th = diode.datasheet.thermal.expect("1N4148 thermal");
    assert_eq!(d_th.provenance, ThermalProvenance::DatasheetPlusDerivedTau);

    let panasonic = catalog.by_id("cap_elec_low_esr").unwrap();
    let p_th = panasonic.datasheet.thermal.expect("Panasonic FR thermal");
    assert_eq!(p_th.provenance, ThermalProvenance::GenericEstimated);

    let generic_led = catalog.by_id("led_red").unwrap();
    let l_th = generic_led.datasheet.thermal.expect("generic LED thermal");
    assert_eq!(l_th.provenance, ThermalProvenance::GenericEstimated);
}

#[test]
fn resistor_heating_and_cooling_couple_with_tcr_in_transient_simulation() {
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
    topo.set_component_param(r, "resistance", 10.0);
    topo.set_component_param(r, "power_rating", 5.0);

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
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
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
    let mut engine = TransientEngine::new();
    let mut ws = SolverWorkspace::default();

    // Initial current at 25 C should be exactly 5V / 10 Ohm = 0.500 A.
    let i_initial = engine
        .step(0.01, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .component_readings[&r]
        .current_amps
        .abs();
    assert!(approx_eq(i_initial, 0.5, 1e-4));

    // Heat resistor over 15 seconds at ~2.5 W.
    for _ in 0..30 {
        let failed = engine
            .step_with_thermal(0.01, 0.5, &mut topo, &netlist, &catalog, &mut ws, None)
            .unwrap();
        assert!(failed.is_empty(), "5W resistor must survive 2.5W dissipation");
    }

    let hot_temp = topo.component(r).unwrap().temp_c;
    assert!(hot_temp > 38.0, "expected self-heating above 38 C, got {hot_temp:.2} C");

    let hot_sol = engine
        .step(0.01, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap();
    let r_def = catalog.by_id("resistor").unwrap();
    let tcr = r_def.datasheet.thermal.unwrap().tcr_ppm_per_c;
    let expected_r = effective_resistance_at_temp(10.0, hot_temp, tcr);
    let expected_i = 5.0 / expected_r;
    let i_hot = hot_sol.component_readings[&r].current_amps.abs();
    assert!(approx_eq(i_hot, expected_i, 1e-4));
    assert!(i_hot > i_initial + 0.002, "negative TCR must raise current slightly as carbon film heats");

    // Turn source to 0V -> resistor cools back down toward ambient 25 C.
    topo.set_component_param(vdc, "voltage", 0.0);
    for _ in 0..60 {
        engine
            .step_with_thermal(0.01, 2.0, &mut topo, &netlist, &catalog, &mut ws, None)
            .unwrap();
    }
    let cooled_temp = topo.component(r).unwrap().temp_c;
    assert!(cooled_temp < hot_temp - 10.0);
    assert!(approx_eq(cooled_temp, DEFAULT_AMBIENT_TEMP_C, 0.2));
}

#[test]
fn semiconductor_forward_voltage_decreases_at_elevated_temperature() {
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
    topo.set_component_param(r, "resistance", 330.0);

    let d = topo
        .add_component("diode", GridPos::new(8, 0), Rotation::Deg0, &catalog)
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
        Endpoint::Terminal(TerminalRef::new(d, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(d, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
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
    let mut ws = SolverWorkspace::default();

    topo.set_ambient_temp_c(25.0);
    topo.reset_thermal_state();
    let mut eng_cold = TransientEngine::new();
    let vf_25c = eng_cold
        .step(0.01, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .component_readings[&d]
        .voltage_drop;

    topo.set_ambient_temp_c(110.0);
    topo.reset_thermal_state();
    let mut eng_hot = TransientEngine::new();
    let vf_110c = eng_hot
        .step(0.01, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .component_readings[&d]
        .voltage_drop;

    assert!(
        vf_110c < vf_25c - 0.08,
        "1N4148 Vf should drop meaningfully from 25C ({vf_25c:.3}V) to 110C ({vf_110c:.3}V)"
    );
}

#[test]
fn capacitor_cold_esr_increase_and_ohmic_self_heating_work_in_solver() {
    let esr_20c = effective_capacitor_esr_at_temp("EEU-FR1E101", 0.13, 20.0);
    let esr_m10c = effective_capacitor_esr_at_temp("EEU-FR1E101", 0.13, -10.0);
    assert!(approx_eq(esr_20c, 0.13, 1e-9));
    assert!(approx_eq(esr_m10c, 0.43, 1e-6));

    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();
    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 5.0);
    topo.set_component_param(vdc, "r_internal", 0.0);
    topo.set_component_param(vdc, "i_limit", 5.0);

    let r = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 1.0);
    topo.set_component_param(r, "power_rating", 10.0);

    let cap = topo
        .add_component("cap_elec_low_esr", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(cap, "capacitance", 10e-3);
    topo.set_component_param(cap, "esr", 1.5);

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
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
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
    let mut ws = SolverWorkspace::default();

    // First verify -10 C reduces initial charging current due to increased EEU-FR1E101 ESR (~4.96 Ohm vs 1.5 Ohm).
    topo.set_ambient_temp_c(25.0);
    topo.reset_thermal_state();
    let mut eng_warm = TransientEngine::new();
    let warm_r = eng_warm
        .step(1e-4, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .component_readings[&cap]
        .clone();

    topo.set_ambient_temp_c(-10.0);
    topo.reset_thermal_state();
    let mut eng_cold = TransientEngine::new();
    let cold_r = eng_cold
        .step(1e-4, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .component_readings[&cap]
        .clone();

    assert!(
        cold_r.current_amps.abs() < warm_r.current_amps.abs() * 0.65,
        "cold Panasonic FR ESR increase should significantly lower surge current (warm={}, cold={})",
        warm_r.current_amps,
        cold_r.current_amps
    );
    assert!(warm_r.power_watts > 1.0, "capacitor ESR ohmic heating should report real watts");

    // Verify thermal step raises capacitor temperature above ambient from I^2 * R_esr dissipation.
    topo.set_ambient_temp_c(25.0);
    topo.reset_thermal_state();
    let mut eng = TransientEngine::new();
    eng.step_with_thermal(1e-4, 0.5, &mut topo, &netlist, &catalog, &mut ws, None)
        .unwrap();
    assert!(
        topo.component(cap).unwrap().temp_c > 25.5,
        "capacitor ohmic ESR dissipation should warm cap above ambient"
    );
}

#[test]
fn ambient_derating_and_thermal_mass_govern_failure_and_cool_after_burnout() {
    let catalog = ComponentCatalog::new();
    let res_def = catalog.by_id("resistor").unwrap();
    let res_th = res_def.datasheet.thermal.unwrap();

    // Verify derating: CFR25 starts derating at 70 C and reaches 0 W at Tj_max = 155 C.
    let p_25 = derated_max_power_watts(0.25, 25.0, &res_th);
    let p_112 = derated_max_power_watts(0.25, 112.5, &res_th);
    assert!(approx_eq(p_25, 0.25, 1e-9));
    assert!(approx_eq(p_112, 0.125, 1e-6));

    // At 125 C ambient, 0.16W (safe at 25 C) exceeds derated P_max (~0.088 W) -> Overloaded.
    let s_room = compute_component_stress_thermal(
        res_def.electrical.model,
        &[("resistance", 100.0), ("power_rating", 0.25)],
        res_def.electrical.max_power_watts,
        4.0,
        0.04,
        0.16,
        0.0,
        false,
        47.4,
        25.0,
        Some(&res_th),
    )
    .unwrap();
    assert_eq!(s_room.level, StressLevel::Safe);

    let s_hot_amb = compute_component_stress_thermal(
        res_def.electrical.model,
        &[("resistance", 100.0), ("power_rating", 0.25)],
        res_def.electrical.max_power_watts,
        4.0,
        0.04,
        0.16,
        0.0,
        false,
        147.4,
        125.0,
        Some(&res_th),
    )
    .unwrap();
    assert_eq!(s_hot_amb.level, StressLevel::Overloaded);

    // Thermal mass prevents instant burnout from a brief 0.2s ~2W surge on 0.25W resistor.
    let mut topo = TopologyStore::new();
    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 10.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let r = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 50.0); // 10^2 / 50 = 2.0 W on 0.25 W part
    topo.set_component_param(r, "power_rating", 0.25);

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
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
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
    let mut engine = TransientEngine::new();
    let mut ws = SolverWorkspace::default();

    let brief_fail = engine
        .step_with_thermal(0.01, 0.2, &mut topo, &netlist, &catalog, &mut ws, None)
        .unwrap();
    assert!(brief_fail.is_empty(), "thermal mass should buffer brief 0.2s surge");
    assert!(!topo.component(r).unwrap().damaged);
    assert!(topo.component(r).unwrap().temp_c < 155.0);

    // Sustained overload heats past Tj_max = 155 C and fails open circuit.
    let mut failed_ever = false;
    for _ in 0..40 {
        let failed = engine
            .step_with_thermal(0.01, 0.5, &mut topo, &netlist, &catalog, &mut ws, None)
            .unwrap();
        if !failed.is_empty() {
            failed_ever = true;
            break;
        }
    }
    assert!(failed_ever, "sustained 2W on 0.25W resistor must exceed Tj_max and fail");
    let burned = topo.component(r).unwrap();
    assert!(burned.damaged);
    assert!(burned.temp_c >= 155.0);
    let temp_at_burnout = burned.temp_c;

    // Damaged open-circuit resistor conducts 0 A and cools back down toward ambient over subsequent steps.
    let post_sol = engine
        .step(0.01, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    assert!(approx_eq(post_sol.component_readings[&r].current_amps, 0.0, 1e-9));
    advance_component_damage(&mut topo, &post_sol, &catalog, 25.0);
    assert!(topo.component(r).unwrap().temp_c < temp_at_burnout - 50.0);

    // Repairing restores temp_c to ambient.
    topo.set_ambient_temp_c(35.0);
    assert!(topo.repair_component(r));
    assert!(!topo.component(r).unwrap().damaged);
    assert!(approx_eq(topo.component(r).unwrap().temp_c, 35.0, 1e-9));
}

#[test]
fn thermal_state_persistence_roundtrip_validation_and_v1_compat() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();
    topo.set_ambient_temp_c(42.5);
    let r = topo
        .add_component("resistor", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.component_mut(r).unwrap().temp_c = 88.25;

    let json = serialize_topology(&topo);
    let loaded = deserialize_topology(&json, &catalog).unwrap();
    assert!(approx_eq(loaded.ambient_temp_c(), 42.5, 1e-9));
    assert!(approx_eq(loaded.component(r).unwrap().temp_c, 88.25, 1e-9));

    // Reject out-of-range ambient or component temperatures.
    let bad_amb = json.replace("42.5", "250.0");
    assert!(deserialize_topology(&bad_amb, &catalog).is_err());

    let bad_comp = json.replace("88.25", "950.0");
    assert!(deserialize_topology(&bad_comp, &catalog).is_err());

    // Backward compatibility: legacy v1 JSON without thermal fields loads cleanly at 25 C.
    let legacy_json = r#"{
  "version": 1,
  "breadboards": [],
  "components": [
    {
      "id": 1,
      "def_id": "resistor",
      "origin": [0, 0],
      "rotation": 0,
      "designator": "R1",
      "params": { "resistance": 1000.0 }
    }
  ],
  "junctions": [],
  "wires": []
}"#;
    let legacy = deserialize_topology(legacy_json, &catalog).unwrap();
    assert!(approx_eq(legacy.ambient_temp_c(), DEFAULT_AMBIENT_TEMP_C, 1e-9));
    assert!(approx_eq(
        legacy.components()[0].temp_c,
        DEFAULT_AMBIENT_TEMP_C,
        1e-9
    ));
}
