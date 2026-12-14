use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::datasheet::{
    capacitor_esr_provenance, datasheet_capacitor_by_part, EsrProvenance, ModelFidelity,
};
use pixelcircuit::core::electrical::{
    compute_component_stress, parse_engineering, validate_param_value, ParamUnit, StressLevel,
};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn capacitor_catalog_differentiates_esr_and_identifies_generic_vs_datasheet() {
    let catalog = ComponentCatalog::new();

    let ceramic = catalog.by_id("capacitor").unwrap();
    let generic_elec = catalog.by_id("cap_electrolytic").unwrap();
    let panasonic_fr = catalog.by_id("cap_elec_low_esr").unwrap();

    let c_esr = ceramic
        .electrical
        .params
        .iter()
        .find(|p| p.key == "esr")
        .expect("ceramic esr param");
    let ge_esr = generic_elec
        .electrical
        .params
        .iter()
        .find(|p| p.key == "esr")
        .expect("generic elec esr param");
    let fr_esr = panasonic_fr
        .electrical
        .params
        .iter()
        .find(|p| p.key == "esr")
        .expect("Panasonic FR esr param");

    // Must all be expressed in Ohms and never silently identical across parts.
    assert_eq!(c_esr.unit, ParamUnit::Ohms);
    assert_eq!(ge_esr.unit, ParamUnit::Ohms);
    assert_eq!(fr_esr.unit, ParamUnit::Ohms);
    assert!((c_esr.default_value - ge_esr.default_value).abs() > 0.1);
    assert!((ge_esr.default_value - fr_esr.default_value).abs() > 0.1);
    assert!((c_esr.default_value - fr_esr.default_value).abs() > 0.01);

    // Generic capacitors must clearly disclose estimated/unspecified ESR provenance.
    assert_eq!(ceramic.datasheet.fidelity, ModelFidelity::BehavioralApproximation);
    assert_eq!(
        capacitor_esr_provenance(ceramic.datasheet.identity.part_number),
        EsrProvenance::GenericEstimated
    );
    assert!(ceramic.datasheet.identity.datasheet_ref.to_ascii_lowercase().contains("estimated"));

    assert_eq!(generic_elec.datasheet.fidelity, ModelFidelity::BehavioralApproximation);
    assert_eq!(
        capacitor_esr_provenance(generic_elec.datasheet.identity.part_number),
        EsrProvenance::GenericEstimated
    );
    assert!(generic_elec.datasheet.identity.datasheet_ref.to_ascii_lowercase().contains("estimated"));

    // Identified manufacturer part uses datasheet specification.
    assert_eq!(panasonic_fr.datasheet.fidelity, ModelFidelity::DatasheetBacked);
    assert_eq!(panasonic_fr.datasheet.identity.manufacturer, "Panasonic");
    assert_eq!(panasonic_fr.datasheet.identity.part_number, "EEU-FR1E101");
    assert!(approx_eq(fr_esr.default_value, 0.13, 1e-9));
    let ds_spec = datasheet_capacitor_by_part("EEU-FR1E101").unwrap();
    assert_eq!(ds_spec.esr_provenance, EsrProvenance::DatasheetSpecified);
    assert!(approx_eq(ds_spec.esr_ohms, 0.13, 1e-9));
}

#[test]
fn zero_esr_matches_ideal_exponential_rc_step_response() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 10.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let r = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", 1_000.0);

    let cap = topo
        .add_component("capacitor", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    assert!(topo.set_component_param(cap, "capacitance", 10e-6));
    assert!(topo.set_component_param(cap, "esr", 0.0));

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

    // DC steady state stays open-circuit (no current, cap at 10V via 1 GOhm leak path vs 1 kOhm).
    let dc_sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(dc_sol.component_readings[&cap].current_amps.abs() < 1e-8);

    // Integrate with fine dt = 50 us for 200 steps (t = 10 ms = 1.0 * tau).
    let dt = 5e-5;
    for _ in 0..200 {
        engine
            .step(dt, &topo, &nl, &catalog, &mut ws, Some(cap))
            .unwrap();
    }

    let t = engine.time_sec;
    let tau = 1_000.0 * 10e-6;
    let v_exact = 10.0 * (1.0 - (-t / tau).exp());
    let i_exact = (10.0 / 1_000.0) * (-t / tau).exp();

    let reading = &engine.last_solution.as_ref().unwrap().component_readings[&cap];
    assert!(
        approx_eq(reading.voltage_drop, v_exact, 0.02),
        "ideal ESR=0 Vc expected ~{v_exact:.4}V, got {:.4}V",
        reading.voltage_drop
    );
    assert!(
        approx_eq(reading.current_amps, i_exact, 5e-5),
        "ideal ESR=0 Ic expected ~{i_exact:.6}A, got {:.6}A",
        reading.current_amps
    );
    // With ESR = 0, terminal voltage equals internal dielectric voltage.
    assert!(approx_eq(engine.cap_prev_v[&cap], reading.voltage_drop, 1e-12));
}

#[test]
fn nonzero_esr_matches_analytical_charging_voltage_jump_and_time_constant() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let v_src = 10.0;
    let r_ext = 100.0;
    let r_esr = 25.0; // Total R = 125 Ohm; tau = 125 * 100uF = 12.5 ms
    let c_val = 100e-6;

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", v_src);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let r = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r, "resistance", r_ext);

    let cap = topo
        .add_component("cap_electrolytic", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    assert!(topo.set_component_param(cap, "capacitance", c_val));
    assert!(topo.set_component_param(cap, "esr", r_esr));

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

    // First small step (dt = 25 us << tau = 12.5 ms):
    // Terminal voltage must jump immediately to divider V_s * R_esr / (R_ext + R_esr) = 2.0 V!
    let dt = 25e-6;
    engine
        .step(dt, &topo, &nl, &catalog, &mut ws, Some(cap))
        .unwrap();
    let r1 = &engine.last_solution.as_ref().unwrap().component_readings[&cap];
    let i_expected_0 = v_src / (r_ext + r_esr + dt / c_val);
    let v_term_expected_0 = i_expected_0 * (r_esr + dt / c_val);
    assert!(
        approx_eq(r1.current_amps, i_expected_0, 1e-6),
        "step 1 current expected {i_expected_0:.6}A, got {:.6}A",
        r1.current_amps
    );
    assert!(
        approx_eq(r1.voltage_drop, v_term_expected_0, 1e-5),
        "step 1 ESR voltage pedestal expected {v_term_expected_0:.5}V (~2.0V), got {:.5}V",
        r1.voltage_drop
    );
    // Internal dielectric voltage must remain separate from terminal voltage (only dt/C * i).
    assert!(
        approx_eq(engine.cap_prev_v[&cap], i_expected_0 * (dt / c_val), 1e-6),
        "internal plate Vc should start near 0V, got {}",
        engine.cap_prev_v[&cap]
    );

    // Advance to t = 12.5 ms (= 1 * tau_eff = (R_ext + R_esr) * C) => 500 total steps.
    for _ in 1..500 {
        engine
            .step(dt, &topo, &nl, &catalog, &mut ws, Some(cap))
            .unwrap();
    }
    let t = engine.time_sec;
    let tau_eff = (r_ext + r_esr) * c_val;
    let i_analytical = (v_src / (r_ext + r_esr)) * (-t / tau_eff).exp();
    let vc_analytical = v_src * (1.0 - (-t / tau_eff).exp());
    let v_term_analytical = vc_analytical + i_analytical * r_esr;

    let r_end = &engine.last_solution.as_ref().unwrap().component_readings[&cap];
    assert!(
        approx_eq(engine.cap_prev_v[&cap], vc_analytical, 0.02),
        "internal Vc(tau) expected ~{vc_analytical:.4}V, got {:.4}V",
        engine.cap_prev_v[&cap]
    );
    assert!(
        approx_eq(r_end.voltage_drop, v_term_analytical, 0.02),
        "terminal V(tau) expected ~{v_term_analytical:.4}V, got {:.4}V",
        r_end.voltage_drop
    );
    assert!(
        approx_eq(r_end.current_amps, i_analytical, 2e-4),
        "current I(tau) expected ~{i_analytical:.5}A, got {:.5}A",
        r_end.current_amps
    );
}

#[test]
fn capacitor_discharge_exhibits_esr_load_droop_and_slower_decay() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    // Charge phase circuit (switch closed) -> Discharge phase circuit (switch opened).
    // V_src (12V, 0 Ohm) -> SW (r_on=0.01) -> Node X -> Cap (100uF, ESR=10 Ohm) -> GND
    //                                                \-> R_load (40 Ohm) ----------> GND
    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 12.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let sw = topo
        .add_component("spst_switch", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(sw, "closed", 1.0);
    topo.set_component_param(sw, "r_on", 0.01);

    let r_load = topo
        .add_component("resistor", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let r_l = 40.0;
    topo.set_component_param(r_load, "resistance", r_l);

    let cap = topo
        .add_component("cap_electrolytic", GridPos::new(12, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let c_val = 100e-6;
    let r_esr = 10.0;
    topo.set_component_param(cap, "capacitance", c_val);
    topo.set_component_param(cap, "esr", r_esr);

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
        Endpoint::Terminal(TerminalRef::new(cap, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(cap, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(r_load, PinId(1))),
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

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();

    // 1. Charge capacitor fully (> 15 time constants of 10 Ohm * 100 uF = 1 ms => 20 ms)
    let dt = 5e-5;
    for _ in 0..400 {
        engine.step(dt, &topo, &nl, &catalog, &mut ws, None).unwrap();
    }
    let v_init = engine.cap_prev_v[&cap];
    assert!(approx_eq(v_init, 12.0, 0.01), "charged Vc expected ~12V, got {v_init}");

    // 2. Open switch -> capacitor discharges through ESR (10 Ohm) + R_load (40 Ohm) = 50 Ohm.
    topo.set_component_param(sw, "closed", 0.0);
    engine.step(dt, &topo, &nl, &catalog, &mut ws, None).unwrap();

    // Immediate ESR load droop: V_term drops to v_init * R_L / (R_L + R_esr) = 12 * 40 / 50 = 9.6 V!
    let r_first_disch = &engine.last_solution.as_ref().unwrap().component_readings[&cap];
    let i_disch_0 = -v_init / (r_l + r_esr + dt / c_val);
    let v_term_droop_0 = v_init + i_disch_0 * (r_esr + dt / c_val);
    assert!(
        r_first_disch.current_amps < -0.2,
        "discharge current must flow out of + pin (negative), got {}",
        r_first_disch.current_amps
    );
    assert!(
        approx_eq(r_first_disch.voltage_drop, v_term_droop_0, 1e-4)
            && r_first_disch.voltage_drop < 9.7,
        "ESR discharge droop expected ~9.6V, got {}",
        r_first_disch.voltage_drop
    );

    // Continue discharging to t_disch = 5 ms = 1 * tau_disch ((40 + 10) * 100 uF)
    for _ in 1..100 {
        engine.step(dt, &topo, &nl, &catalog, &mut ws, None).unwrap();
    }
    let tau_disch = (r_l + r_esr) * c_val;
    let t_disch = 100.0 * dt;
    let vc_expected = v_init * (-t_disch / tau_disch).exp();
    let i_expected = -(vc_expected / (r_l + r_esr));
    let v_term_expected = vc_expected * (r_l / (r_l + r_esr));

    let r_tau = &engine.last_solution.as_ref().unwrap().component_readings[&cap];
    assert!(
        approx_eq(engine.cap_prev_v[&cap], vc_expected, 0.03),
        "discharging Vc(tau) expected ~{vc_expected:.4}V, got {:.4}V",
        engine.cap_prev_v[&cap]
    );
    assert!(
        approx_eq(r_tau.voltage_drop, v_term_expected, 0.03),
        "discharging terminal voltage expected ~{v_term_expected:.4}V, got {:.4}V",
        r_tau.voltage_drop
    );
    assert!(
        approx_eq(r_tau.current_amps, i_expected, 1e-3),
        "discharging current expected ~{i_expected:.4}A, got {:.4}A",
        r_tau.current_amps
    );
}

#[test]
fn direct_voltage_step_inrush_and_large_esr_regime_remain_numerically_stable() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    // Ideal voltage source directly across capacitor: with ESR > 0, peak inrush is bounded by V/ESR.
    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 5.0);
    topo.set_component_param(vdc, "r_internal", 0.0);
    topo.set_component_param(vdc, "i_limit", 100.0);

    let cap_fr = topo
        .add_component("cap_elec_low_esr", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    // Panasonic EEU-FR1E101 defaults: C=100uF, ESR=0.13 Ohm
    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(cap_fr, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(cap_fr, PinId(2))),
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

    let dt = 1e-6; // 1 us step: dt/C = 0.01 Ohm << ESR (0.13 Ohm)
    engine.step(dt, &topo, &nl, &catalog, &mut ws, None).unwrap();
    let i_inrush = engine.last_solution.as_ref().unwrap().component_readings[&cap_fr].current_amps;
    let i_expected = 5.0 / (0.13 + dt / 100e-6); // ~35.71 A (NOT 500 A from dt/C alone)
    assert!(approx_eq(i_inrush, i_expected, 1e-4));

    // Also test extreme large ESR * C >> dt stability (ESR = 100 Ohm, C = 0.1 F, dt = 1e-4 s)
    assert!(topo.set_component_param(cap_fr, "capacitance", 0.1));
    assert!(topo.set_component_param(cap_fr, "esr", 100.0));
    engine.reset();
    for _ in 0..10 {
        engine.step(1e-4, &topo, &nl, &catalog, &mut ws, None).unwrap();
    }
    let vc_after = engine.cap_prev_v[&cap_fr];
    let expected_small = 5.0 * (1.0 - (-1e-3 / 10.0_f64).exp());
    assert!(vc_after.is_finite());
    assert!(
        approx_eq(vc_after, expected_small, 1e-5),
        "extreme R_esr*C >> dt regime expected {expected_small:.6}V, got {vc_after:.6}V"
    );
}

#[test]
fn high_esr_degrades_ac_ripple_filtering_realism() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    // 10 Vpk @ 1 kHz AC source -> 10 Ohm source resistor -> Capacitor to GND.
    // At 1 kHz, C = 100 uF has |X_C| = 1.59 Ohm.
    // Low-ESR (0.13 Ohm) attenuates strongly (~1.6/11.6 ~ 1.4 Vpk), whereas high-ESR (10 Ohm)
    // limits attenuation floor to ~10 / (10 + 10) = 5.0 Vpk!
    let vac = topo
        .add_component("ac_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vac, "v_peak", 10.0);
    topo.set_component_param(vac, "freq_hz", 1_000.0);
    topo.set_component_param(vac, "r_internal", 0.0);

    let r_src = topo
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_src, "resistance", 10.0);

    let cap = topo
        .add_component("cap_elec_low_esr", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(cap, "capacitance", 100e-6);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vac, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r_src, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r_src, PinId(2))),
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
        Endpoint::Terminal(TerminalRef::new(vac, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();

    let mut measure_peak = |eng: &mut TransientEngine, t: &TopologyStore| -> f64 {
        eng.reset();
        let mut peak = 0.0_f64;
        // Run 4 full 1ms cycles at 20 us step, measure peak across last 2 cycles.
        for step_idx in 0..200 {
            let sol = eng.step(2e-5, t, &nl, &catalog, &mut ws, None).unwrap();
            if step_idx >= 100 {
                peak = peak.max(sol.component_readings[&cap].voltage_drop.abs());
            }
        }
        peak
    };

    topo.set_component_param(cap, "esr", 0.13);
    let peak_low_esr = measure_peak(&mut engine, &topo);

    topo.set_component_param(cap, "esr", 10.0);
    let peak_high_esr = measure_peak(&mut engine, &topo);

    assert!(
        peak_low_esr < 2.0,
        "low-ESR 100uF cap should attenuate 1kHz ripple well (<2V), got {peak_low_esr:.3}V"
    );
    assert!(
        peak_high_esr > 4.5,
        "high-ESR degraded cap must fail to filter ripple (>4.5V), got {peak_high_esr:.3}V"
    );
}

#[test]
fn invalid_esr_values_are_rejected_everywhere_and_legacy_projects_stay_compatible() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();
    let cap = topo
        .add_component("cap_electrolytic", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();

    let orig_esr = topo.component(cap).unwrap().param("esr").unwrap();
    assert!(approx_eq(orig_esr, 1.0, 1e-12));

    // Reject negative, NaN, Infinite, and out-of-range ESR values.
    for bad in [-0.01, -5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1000.1] {
        assert!(!topo.set_component_param(cap, "esr", bad));
        assert!(topo
            .set_component_param_validated(cap, "esr", bad, &catalog)
            .is_err());
        assert_eq!(topo.component(cap).unwrap().param("esr"), Some(orig_esr));
    }

    // Valid engineering parsing & spec validation
    let parsed_mohm = parse_engineering("130 mOhm", ParamUnit::Ohms).unwrap();
    assert!(approx_eq(parsed_mohm, 0.13, 1e-9));
    let esr_spec = catalog
        .by_id("cap_electrolytic")
        .unwrap()
        .electrical
        .params
        .iter()
        .find(|p| p.key == "esr")
        .unwrap();
    assert!(validate_param_value(esr_spec, parsed_mohm).is_ok());
    assert!(validate_param_value(esr_spec, 0.0).is_ok());
    assert!(validate_param_value(esr_spec, -1.0).is_err());
    assert!(topo
        .set_component_param_validated(cap, "esr", parsed_mohm, &catalog)
        .is_ok());
    assert_eq!(topo.component(cap).unwrap().param("esr"), Some(0.13));

    // Legacy project JSON saved WITHOUT "esr" in capacitor params must load with catalog default
    let old_project_without_esr = r#"{
        "format": "pixelcircuit-project",
        "version": 1,
        "breadboards": [],
        "components": [
            {"id": 1, "def_id": "dc_source", "designator": "V1", "x": 0, "y": 0, "rot": 0, "params": {"voltage": 5.0, "r_internal": 0.0, "i_limit": 2.0}},
            {"id": 2, "def_id": "capacitor", "designator": "C1", "x": 4, "y": 0, "rot": 0, "params": {"capacitance": 4.7e-6, "v_rating": 16.0}},
            {"id": 3, "def_id": "cap_electrolytic", "designator": "ECP1", "x": 8, "y": 0, "rot": 0, "params": {"capacitance": 220e-6, "v_rating": 35.0}},
            {"id": 4, "def_id": "ground", "designator": "GND1", "x": 0, "y": 4, "rot": 0, "params": {}}
        ],
        "junctions": [],
        "wires": []
    }"#;
    let loaded = deserialize_topology(old_project_without_esr, &catalog)
        .expect("old project without esr must remain compatible");
    let c1 = loaded.components()[1].id;
    let ec1 = loaded.components()[2].id;
    assert_eq!(loaded.component(c1).unwrap().param("capacitance"), Some(4.7e-6));
    assert_eq!(loaded.component(c1).unwrap().param("v_rating"), Some(16.0));
    assert_eq!(loaded.component(c1).unwrap().param("esr"), Some(0.05));
    assert_eq!(loaded.component(ec1).unwrap().param("capacitance"), Some(220e-6));
    assert_eq!(loaded.component(ec1).unwrap().param("esr"), Some(1.0));

    // Roundtrip re-serialization persists the configured ESR.
    let saved_again = serialize_topology(&loaded);
    assert!(saved_again.contains("\"esr\""));

    // Corrupted project files with invalid ESR (negative, above max, or non-numeric) must be rejected.
    let neg_esr_project = r#"{
        "format": "pixelcircuit-project",
        "version": 1,
        "breadboards": [],
        "components": [
            {"id": 1, "def_id": "capacitor", "designator": "C1", "x": 0, "y": 0, "rot": 0, "params": {"capacitance": 1e-6, "esr": -0.25, "v_rating": 50.0}}
        ],
        "junctions": [],
        "wires": []
    }"#;
    assert!(deserialize_topology(neg_esr_project, &catalog).is_err());

    let huge_esr_project = r#"{
        "format": "pixelcircuit-project",
        "version": 1,
        "breadboards": [],
        "components": [
            {"id": 1, "def_id": "cap_elec_low_esr", "designator": "ECP1", "x": 0, "y": 0, "rot": 0, "params": {"capacitance": 100e-6, "esr": 5000.0, "v_rating": 25.0}}
        ],
        "junctions": [],
        "wires": []
    }"#;
    assert!(deserialize_topology(huge_esr_project, &catalog).is_err());

    let str_esr_project = r#"{
        "format": "pixelcircuit-project",
        "version": 1,
        "breadboards": [],
        "components": [
            {"id": 1, "def_id": "capacitor", "designator": "C1", "x": 0, "y": 0, "rot": 0, "params": {"capacitance": 1e-6, "esr": "bad", "v_rating": 50.0}}
        ],
        "junctions": [],
        "wires": []
    }"#;
    assert!(deserialize_topology(str_esr_project, &catalog).is_err());

    // Polarized low-ESR capacitor still detects reverse polarity stress accurately.
    let rev_stress = compute_component_stress(
        catalog.by_id("cap_elec_low_esr").unwrap().electrical.model,
        &topo.component(cap).unwrap().params,
        None,
        -2.0,
        0.0,
        0.0,
        0.0,
        false,
    )
    .unwrap();
    assert!(rev_stress.reverse_polarity);
    assert_eq!(rev_stress.level, StressLevel::Overloaded);
}
