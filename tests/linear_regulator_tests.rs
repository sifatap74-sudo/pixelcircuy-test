use pixelcircuit::core::breadboard::BreadboardKind;
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::datasheet::ModelFidelity;
use pixelcircuit::core::electrical::{compute_component_stress_thermal, StressLevel};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{ComponentId, Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::{solve_dc, RegulatorMode};
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn approx(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn wire(topo: &mut TopologyStore, a: ComponentId, pa: u16, b: ComponentId, pb: u16) {
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(a, PinId(pa))),
        Endpoint::Terminal(TerminalRef::new(b, PinId(pb))),
        vec![],
    )
    .unwrap();
}

#[test]
fn lm7805_pinout_regulation_line_load_dropout_current_limit_and_iq() {
    let catalog = ComponentCatalog::new();
    let def = catalog.by_id("reg_7805").unwrap();
    assert_eq!(def.datasheet.identity.manufacturer, "Texas Instruments");
    assert_eq!(def.datasheet.identity.part_number, "LM7805CT (TO-220)");
    assert_eq!(def.datasheet.fidelity, ModelFidelity::DatasheetBacked);
    assert_eq!(def.footprint.pins[0].name, "IN");
    assert_eq!(def.footprint.pins[1].name, "GND");
    assert_eq!(def.footprint.pins[2].name, "OUT");

    let mut topo = TopologyStore::new();
    let v_in = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_in, "voltage", 9.0);
    topo.set_component_param(v_in, "r_internal", 0.0);
    topo.set_component_param(v_in, "i_limit", 5.0);

    let reg = topo
        .add_component("reg_7805", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let r_load = topo
        .add_component("resistor", GridPos::new(10, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_load, "resistance", 50.0); // 100 mA @ 5V
    topo.set_component_param(r_load, "power_rating", 10.0);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    // Pin 1 = IN, Pin 2 = GND, Pin 3 = OUT
    wire(&mut topo, v_in, 2, reg, 1);
    wire(&mut topo, v_in, 1, gnd, 1);
    wire(&mut topo, reg, 2, gnd, 1);
    wire(&mut topo, reg, 3, r_load, 1);
    wire(&mut topo, r_load, 2, gnd, 1);

    let mut ws = SolverWorkspace::new();
    let nl = compile_netlist(&topo, &catalog);

    // 1. Nominal regulation at Vin=9V, Rload=50 Ohm (Iout=100mA, Iq=5mA)
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(sol.converged);
    let r_reg = &sol.component_readings[&reg];
    let st = r_reg.reg_status.unwrap();
    assert_eq!(st.mode, RegulatorMode::Regulating);
    assert!(approx(st.v_out, 5.0, 0.02), "expected ~5.0V, got {}", st.v_out);
    assert!(approx(r_reg.current_amps, 0.10, 0.002));
    assert!(approx(st.i_q_amps, 0.005, 1e-4));
    let i_src = sol.component_readings[&v_in].current_amps;
    assert!(
        approx(i_src, 0.105, 0.003),
        "expected I_in = I_out + Iq = 105 mA, got {i_src}"
    );
    let p_expected = (9.0 - st.v_out) * r_reg.current_amps + 9.0 * 0.005;
    assert!(approx(r_reg.power_watts, p_expected, 0.01));

    // 2. Line regulation across 7.5V .. 24V (< 25 mV shift)
    topo.set_component_param(v_in, "voltage", 7.5);
    let v_7p5 = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap().component_readings[&reg]
        .reg_status
        .unwrap()
        .v_out;
    topo.set_component_param(v_in, "voltage", 24.0);
    let v_24 = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap().component_readings[&reg]
        .reg_status
        .unwrap()
        .v_out;
    assert!((v_24 - v_7p5).abs() < 0.03, "line reg shift too high: {} -> {}", v_7p5, v_24);

    // 3. Load regulation between 500 Ohm (10mA) and 5.0 Ohm (1.0A) at Vin=10V
    topo.set_component_param(v_in, "voltage", 10.0);
    topo.set_component_param(r_load, "resistance", 500.0);
    let v_light = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap().component_readings[&reg]
        .reg_status
        .unwrap()
        .v_out;
    topo.set_component_param(r_load, "resistance", 5.0);
    let v_heavy = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap().component_readings[&reg]
        .reg_status
        .unwrap()
        .v_out;
    assert!(v_light >= v_heavy && (v_light - v_heavy) < 0.05);

    // 4. Dropout behavior: Vin=6.0V with 50 Ohm load -> ~4.0V
    topo.set_component_param(v_in, "voltage", 6.0);
    topo.set_component_param(r_load, "resistance", 50.0);
    let sol_do = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let st_do = sol_do.component_readings[&reg].reg_status.unwrap();
    assert_eq!(st_do.mode, RegulatorMode::Dropout);
    assert!(st_do.in_dropout);
    assert!(approx(st_do.v_out, 4.0, 0.15), "dropout v_out={}", st_do.v_out);

    // 5. Current limit under heavy short: Vin=9V, Rload=1.0 Ohm -> Iout ~ 1.5A, Vout ~ 1.5V
    topo.set_component_param(v_in, "voltage", 9.0);
    topo.set_component_param(r_load, "resistance", 1.0);
    let sol_cc = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let r_cc = &sol_cc.component_readings[&reg];
    let st_cc = r_cc.reg_status.unwrap();
    assert_eq!(st_cc.mode, RegulatorMode::CurrentLimited);
    assert!(st_cc.current_limited);
    assert!(r_cc.current_amps <= 1.55 && r_cc.current_amps >= 1.40);
    assert!(approx(st_cc.v_out, r_cc.current_amps * 1.0, 0.05));

    // 6. Reverse polarity stress detection
    topo.set_component_param(v_in, "voltage", -5.0);
    let sol_rev = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let r_rev = &sol_rev.component_readings[&reg];
    let stress_rev = compute_component_stress_thermal(
        def.electrical.model,
        &[],
        def.electrical.max_power_watts,
        r_rev.voltage_drop,
        r_rev.current_amps,
        r_rev.power_watts,
        0.0,
        false,
        25.0,
        25.0,
        def.datasheet.thermal.as_ref(),
    )
    .unwrap();
    assert!(stress_rev.reverse_polarity);
    assert_eq!(stress_rev.level, StressLevel::Overloaded);
}

#[test]
fn lm7805_thermal_shutdown_protects_and_recovers_while_abs_max_destroys() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();
    let v_in = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_in, "voltage", 20.0); // Safe < 35V Abs Max, but high P_diss
    topo.set_component_param(v_in, "r_internal", 0.0);
    topo.set_component_param(v_in, "i_limit", 5.0);

    let reg = topo
        .add_component("reg_7805", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let r_load = topo
        .add_component("resistor", GridPos::new(10, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_load, "resistance", 5.0); // 1.0A -> ~15.1 W dissipated
    topo.set_component_param(r_load, "power_rating", 50.0);
    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    wire(&mut topo, v_in, 2, reg, 1);
    wire(&mut topo, v_in, 1, gnd, 1);
    wire(&mut topo, reg, 2, gnd, 1);
    wire(&mut topo, reg, 3, r_load, 1);
    wire(&mut topo, r_load, 2, gnd, 1);

    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();
    let nl = compile_netlist(&topo, &catalog);

    // Heat up to >= 150 C (tau ~ 28.7 s -> ~15 W * 23.9 = 358 C rise -> trips ~14 s)
    let mut tripped = false;
    for _ in 0..20 {
        engine
            .step_with_thermal(0.001, 2.0, &mut topo, &nl, &catalog, &mut ws, None)
            .unwrap();
        if topo.component(reg).unwrap().temp_c >= 150.0 {
            tripped = true;
            break;
        }
    }
    assert!(tripped, "expected 7805 to heat to >=150 C thermal shutdown threshold");

    // Next electrical step engages latched thermal shutdown and cuts output without permanent damage
    let sol_tsd = engine
        .step(0.001, &topo, &nl, &catalog, &mut ws, None)
        .unwrap();
    let st_tsd = sol_tsd.component_readings[&reg].reg_status.unwrap();
    assert!(st_tsd.thermal_shutdown);
    assert_eq!(st_tsd.mode, RegulatorMode::ThermalShutdown);
    assert!(st_tsd.v_out < 0.05);
    assert!(!topo.component(reg).unwrap().damaged);

    // Lower load so once it cools <= 135 C it regulates cleanly again
    topo.set_component_param(r_load, "resistance", 100.0);
    let mut recovered = false;
    for _ in 0..25 {
        engine
            .step_with_thermal(0.001, 1.0, &mut topo, &nl, &catalog, &mut ws, None)
            .unwrap();
        let temp = topo.component(reg).unwrap().temp_c;
        let sol_now = engine.last_solution.as_ref().unwrap();
        let st_now = sol_now.component_readings[&reg].reg_status.unwrap();
        if temp <= 135.0 && !st_now.thermal_shutdown && st_now.v_out > 4.9 {
            recovered = true;
            break;
        }
    }
    assert!(recovered, "expected 7805 to cool below 135 C hysteresis and resume 5V regulation");

    // Exceeding Abs Max Vin = 35V permanently destroys the IC
    topo.set_component_param(v_in, "voltage", 42.0);
    let mut burned = false;
    for _ in 0..20 {
        let failed = engine
            .step_with_thermal(0.001, 0.5, &mut topo, &nl, &catalog, &mut ws, None)
            .unwrap();
        if !failed.is_empty() {
            burned = true;
            break;
        }
    }
    assert!(burned && topo.component(reg).unwrap().damaged);
}

#[test]
fn lm317_adjustable_equation_iadj_min_load_dropout_and_soa_limit() {
    let catalog = ComponentCatalog::new();
    let def = catalog.by_id("reg_lm317").unwrap();
    assert_eq!(def.datasheet.identity.manufacturer, "Texas Instruments");
    assert_eq!(def.datasheet.identity.part_number, "LM317T (TO-220)");
    assert_eq!(def.footprint.pins[0].name, "ADJ");
    assert_eq!(def.footprint.pins[1].name, "OUT");
    assert_eq!(def.footprint.pins[2].name, "IN");

    let mut topo = TopologyStore::new();
    let v_in = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_in, "voltage", 12.0);
    topo.set_component_param(v_in, "r_internal", 0.0);
    topo.set_component_param(v_in, "i_limit", 5.0);

    let reg = topo
        .add_component("reg_lm317", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let r1 = topo
        .add_component("resistor", GridPos::new(9, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r1, "resistance", 240.0);
    let r2 = topo
        .add_component("resistor", GridPos::new(13, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r2, "resistance", 720.0);
    let r_load = topo
        .add_component("resistor", GridPos::new(17, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_load, "resistance", 100.0);
    topo.set_component_param(r_load, "power_rating", 20.0);
    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    // Pin 1 = ADJ, Pin 2 = OUT, Pin 3 = IN
    wire(&mut topo, v_in, 2, reg, 3);
    wire(&mut topo, v_in, 1, gnd, 1);
    wire(&mut topo, reg, 2, r1, 1);
    wire(&mut topo, r1, 2, reg, 1);
    wire(&mut topo, reg, 1, r2, 1);
    wire(&mut topo, r2, 2, gnd, 1);
    wire(&mut topo, reg, 2, r_load, 1);
    wire(&mut topo, r_load, 2, gnd, 1);

    let mut ws = SolverWorkspace::new();
    let nl = compile_netlist(&topo, &catalog);

    // 1. Standard equation: 1.25 * (1 + 720/240) + 50uA * 720 = 5.036 V
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let st = sol.component_readings[&reg].reg_status.unwrap();
    assert_eq!(st.mode, RegulatorMode::Regulating);
    assert!(approx(st.v_out, 5.036, 0.03), "got v_out={}", st.v_out);

    // 2. Verify I_adj (50uA) contributes I_adj * R2 with higher R2 (R1=240, R2=2400 -> 13.87V @ Vin=20V)
    topo.set_component_param(v_in, "voltage", 20.0);
    topo.set_component_param(r2, "resistance", 2400.0);
    let sol_hi = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let v_out_hi = sol_hi.component_readings[&reg].reg_status.unwrap().v_out;
    // Ideal without I_adj would be 13.75 V; with I_adj*R2 = 0.12 V -> ~13.87 V
    assert!(
        approx(v_out_hi, 13.87, 0.04),
        "expected ~13.87V including I_adj*R2, got {v_out_hi}"
    );

    // 3. Minimum load current check: huge divider (R1=10k, R2=30k -> < 0.13 mA) and tiny load (Rload=1M)
    topo.set_component_param(v_in, "voltage", 12.0);
    topo.set_component_param(r1, "resistance", 10_000.0);
    topo.set_component_param(r2, "resistance", 30_000.0);
    topo.set_component_param(r_load, "resistance", 1_000_000.0);
    let sol_unload = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let st_unload = sol_unload.component_readings[&reg].reg_status.unwrap();
    assert_eq!(st_unload.mode, RegulatorMode::FloatingUnloaded);
    assert!(
        st_unload.v_out > 8.5,
        "expected unloaded LM317 Vout to float toward Vin-Vdo (~10V), got {}",
        st_unload.v_out
    );

    // Restoring 240 / 720 regulates back to ~5.036 V
    topo.set_component_param(r1, "resistance", 240.0);
    topo.set_component_param(r2, "resistance", 720.0);
    topo.set_component_param(r_load, "resistance", 100.0);
    let sol_norm = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    assert!(approx(
        sol_norm.component_readings[&reg].reg_status.unwrap().v_out,
        5.036,
        0.03
    ));

    // 4. Dropout at Vin = 6.0V (below 5.036 + 2.0)
    topo.set_component_param(v_in, "voltage", 6.0);
    let sol_do = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    let st_do = sol_do.component_readings[&reg].reg_status.unwrap();
    assert!(st_do.in_dropout);
    assert!(approx(st_do.v_out, 4.0, 0.15));

    // 5. SOA current limit foldback: short at Vin=10V (~1.5A) vs Vin=36V (< 0.8A)
    topo.set_component_param(r_load, "resistance", 1.0);
    topo.set_component_param(v_in, "voltage", 10.0);
    let i_low_v = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap().component_readings[&reg].current_amps;
    topo.set_component_param(v_in, "voltage", 36.0);
    let i_high_v = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap().component_readings[&reg].current_amps;
    assert!(i_low_v >= 1.35 && i_low_v <= 1.55);
    assert!(
        i_high_v < 0.85 && i_high_v >= 0.35,
        "expected SOA current foldback at high Vin-Vout, got {i_high_v}"
    );
}

#[test]
fn ams1117_33_ldo_dropout_and_output_cap_esr_stability() {
    let catalog = ComponentCatalog::new();
    let def = catalog.by_id("reg_ams1117_33").unwrap();
    assert_eq!(
        def.datasheet.identity.manufacturer,
        "Advanced Monolithic Systems"
    );
    assert_eq!(def.datasheet.identity.part_number, "AMS1117-3.3 (SOT-223)");
    assert_eq!(def.footprint.pins[0].name, "GND");
    assert_eq!(def.footprint.pins[1].name, "OUT");
    assert_eq!(def.footprint.pins[2].name, "IN");

    let mut topo = TopologyStore::new();
    let v_in = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_in, "voltage", 4.8); // Valid LDO headroom (3.3 + 1.15 = 4.45V)
    topo.set_component_param(v_in, "r_internal", 0.0);
    topo.set_component_param(v_in, "i_limit", 5.0);

    let reg = topo
        .add_component("reg_ams1117_33", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let r_load = topo
        .add_component("resistor", GridPos::new(10, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_load, "resistance", 100.0); // 33 mA @ 3.3V
    topo.set_component_param(r_load, "power_rating", 20.0);
    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    // Pin 1 = GND, Pin 2 = OUT, Pin 3 = IN
    wire(&mut topo, v_in, 2, reg, 3);
    wire(&mut topo, v_in, 1, gnd, 1);
    wire(&mut topo, reg, 1, gnd, 1);
    wire(&mut topo, reg, 2, r_load, 1);
    wire(&mut topo, r_load, 2, gnd, 1);

    let mut ws = SolverWorkspace::new();

    // Helper: measure transient Vout min/max swing over 12ms
    let measure_transient_swing = |topo_ref: &TopologyStore, ws_ref: &mut SolverWorkspace| -> (bool, f64, f64) {
        let nl = compile_netlist(topo_ref, &catalog);
        let mut engine = TransientEngine::new();
        let mut v_min = f64::INFINITY;
        let mut v_max = f64::NEG_INFINITY;
        let mut stable = true;
        for _ in 0..24 {
            let sol = engine.step(0.0005, topo_ref, &nl, &catalog, ws_ref, None).unwrap();
            let st = sol.component_readings[&reg].reg_status.unwrap();
            stable = st.out_cap_stable;
            v_min = v_min.min(st.v_out);
            v_max = v_max.max(st.v_out);
        }
        (stable, v_min, v_max - v_min)
    };

    // 1. No output capacitor -> flagged unstable & oscillates in transient
    let (stable_none, _, swing_none) = measure_transient_swing(&topo, &mut ws);
    assert!(!stable_none);
    assert!(swing_none > 0.4, "expected LDO oscillation without Cout, got swing {swing_none}");

    // 2. 100 nF ceramic cap (0.05 Ohm ESR) -> flagged unstable & oscillates
    let c_cer = topo
        .add_component("capacitor", GridPos::new(14, 0), Rotation::Deg0, &catalog)
        .unwrap();
    wire(&mut topo, reg, 2, c_cer, 1);
    wire(&mut topo, c_cer, 2, gnd, 1);
    let (stable_cer, _, swing_cer) = measure_transient_swing(&topo, &mut ws);
    assert!(!stable_cer);
    assert!(swing_cer > 0.4);

    // Remove ceramic, attach 100uF electrolytic: check ESR < 0.10 and ESR > 22 vs valid 1.0 Ohm
    topo.remove_component(c_cer);
    let c_elec = topo
        .add_component("cap_electrolytic", GridPos::new(14, 0), Rotation::Deg0, &catalog)
        .unwrap();
    wire(&mut topo, reg, 2, c_elec, 1);
    wire(&mut topo, c_elec, 2, gnd, 1);

    topo.set_component_param(c_elec, "esr", 0.01); // below 0.10 Ohm
    let (stable_low_esr, _, swing_low_esr) = measure_transient_swing(&topo, &mut ws);
    assert!(!stable_low_esr);
    assert!(swing_low_esr > 0.4);

    topo.set_component_param(c_elec, "esr", 30.0); // above 22 Ohm
    let (stable_hi_esr, _, swing_hi_esr) = measure_transient_swing(&topo, &mut ws);
    assert!(!stable_hi_esr);
    assert!(swing_hi_esr > 0.4);

    // Restore valid 1.0 Ohm ESR electrolytic -> stable 3.30 V regulation!
    topo.set_component_param(c_elec, "esr", 1.0);
    let (stable_ok, v_min_ok, swing_ok) = measure_transient_swing(&topo, &mut ws);
    assert!(stable_ok);
    assert!(approx(v_min_ok, 3.30, 0.03), "expected stable 3.30V, got {v_min_ok}");
    assert!(swing_ok < 0.02, "expected ripple-free 3.30V, got swing {swing_ok}");

    // 3. Panasonic EEU-FR1E101 (100uF, 0.13 Ohm @ 100kHz) also stabilizes cleanly at 25C
    topo.remove_component(c_elec);
    let c_fr = topo
        .add_component("cap_elec_low_esr", GridPos::new(14, 0), Rotation::Deg0, &catalog)
        .unwrap();
    wire(&mut topo, reg, 2, c_fr, 1);
    wire(&mut topo, c_fr, 2, gnd, 1);
    let (stable_fr, v_min_fr, swing_fr) = measure_transient_swing(&topo, &mut ws);
    assert!(stable_fr);
    assert!(approx(v_min_fr, 3.30, 0.03));
    assert!(swing_fr < 0.02);

    // 4. LDO Dropout at Vin = 4.0V (< 3.3 + 1.15) -> Vout ~ 2.85V
    let nl = compile_netlist(&topo, &catalog);
    topo.set_component_param(v_in, "voltage", 4.0);
    let st_do = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap().component_readings[&reg]
        .reg_status
        .unwrap();
    assert!(st_do.in_dropout);
    assert!(approx(st_do.v_out, 2.85, 0.12), "got {}", st_do.v_out);

    // 5. Current limit 1.0A under 1.0 Ohm short at Vin=5.0V
    topo.set_component_param(v_in, "voltage", 5.0);
    topo.set_component_param(r_load, "resistance", 1.0);
    let r_lim = &solve_dc(&topo, &nl, &catalog, &mut ws).unwrap().component_readings[&reg];
    assert!(r_lim.current_limited);
    assert!(r_lim.current_amps <= 1.05 && r_lim.current_amps >= 0.90);

    // 6. SOT-223 Abs Max Vin = 15V check: Vin = 18V burns out IC
    topo.set_component_param(v_in, "voltage", 18.0);
    topo.set_component_param(r_load, "resistance", 100.0);
    let mut engine = TransientEngine::new();
    let mut damaged = false;
    for _ in 0..20 {
        let failed = engine
            .step_with_thermal(0.001, 0.5, &mut topo, &nl, &catalog, &mut ws, None)
            .unwrap();
        if !failed.is_empty() {
            damaged = true;
            break;
        }
    }
    assert!(damaged && topo.component(reg).unwrap().damaged);
}

#[test]
fn regulators_plug_cleanly_into_breadboard_and_serialize_roundtrip() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();
    let bb_id = topo.add_breadboard(BreadboardKind::Board830, GridPos::new(0, 0), Rotation::Deg0);

    // Inline 3 pins along horizontal rows plug cleanly into 3 consecutive breadboard holes
    // Row A = y=4, columns x=2..51 (col 1..50).
    let r7805 = topo
        .add_component("reg_7805", GridPos::new(4, 4), Rotation::Deg0, &catalog)
        .unwrap();
    let r317 = topo
        .add_component("reg_lm317", GridPos::new(10, 5), Rotation::Deg0, &catalog)
        .unwrap();
    let r1117 = topo
        .add_component("reg_ams1117_33", GridPos::new(16, 6), Rotation::Deg0, &catalog)
        .unwrap();

    let bb = topo.breadboard(bb_id).unwrap();
    for cid in [r7805, r317, r1117] {
        let def_id = topo.component(cid).unwrap().def_id;
        let def = catalog.by_id(def_id).unwrap();
        let holes: Vec<_> = def
            .footprint
            .pins
            .iter()
            .map(|p| {
                let wpos = topo
                    .terminal_world_pos(TerminalRef::new(cid, p.id), &catalog)
                    .unwrap();
                let h = bb.hole_at_world_pos(wpos).expect("pin must align to breadboard hole");
                h.internal_net_group
            })
            .collect();
        assert_eq!(holes.len(), 3);
        assert_ne!(holes[0], holes[1]);
        assert_ne!(holes[1], holes[2]);
        assert_ne!(holes[0], holes[2]);
    }

    let saved = serialize_topology(&topo);
    let loaded = deserialize_topology(&saved, &catalog).unwrap();
    assert_eq!(loaded.components().len(), topo.components().len());
    assert_eq!(loaded.component(r7805).unwrap().def_id, "reg_7805");
    assert_eq!(loaded.component(r317).unwrap().def_id, "reg_lm317");
    assert_eq!(loaded.component(r1117).unwrap().def_id, "reg_ams1117_33");
}
