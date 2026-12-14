use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::datasheet::{buck_solver_profile, ModelFidelity};
use pixelcircuit::core::electrical::SwitchingRegulatorModel;
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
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

struct BuckRig {
    topo: TopologyStore,
    catalog: ComponentCatalog,
    v_in: ComponentId,
    buck: ComponentId,
    inductor: ComponentId,
    diode: ComponentId,
    c_out: ComponentId,
    r_top: ComponentId,
    r_bot: ComponentId,
    r_load: ComponentId,
    gnd: ComponentId,
    onoff_src: ComponentId,
}

fn build_lm2596_rig(v_in_val: f64, r_top_val: f64, r_bot_val: f64, r_load_val: f64) -> BuckRig {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let v_in = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_in, "voltage", v_in_val);
    topo.set_component_param(v_in, "r_internal", 0.0);
    topo.set_component_param(v_in, "i_limit", 10.0);

    let buck = topo
        .add_component("reg_lm2596_adj", GridPos::new(6, 0), Rotation::Deg0, &catalog)
        .unwrap();

    let inductor = topo
        .add_component("inductor", GridPos::new(12, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(inductor, "inductance", 33e-6);
    topo.set_component_param(inductor, "r_winding", 0.04);

    let diode = topo
        .add_component("diode_schottky", GridPos::new(10, 4), Rotation::Deg0, &catalog)
        .unwrap();

    let c_out = topo
        .add_component("cap_elec_low_esr", GridPos::new(16, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(c_out, "capacitance", 330e-6);
    topo.set_component_param(c_out, "esr", 0.05);

    let r_top = topo
        .add_component("resistor", GridPos::new(20, 2), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_top, "resistance", r_top_val);

    let r_bot = topo
        .add_component("resistor", GridPos::new(20, 6), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_bot, "resistance", r_bot_val);

    let r_load = topo
        .add_component("resistor", GridPos::new(24, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_load, "resistance", r_load_val);
    topo.set_component_param(r_load, "power_rating", 100.0);

    let onoff_src = topo
        .add_component("dc_source", GridPos::new(6, 6), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(onoff_src, "voltage", 0.0); // <= 1.3 V ON
    topo.set_component_param(onoff_src, "r_internal", 0.0);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();

    // LM2596 pins: 1=VIN, 2=OUT(SW), 3=GND, 4=FB, 5=ON/OFF
    wire(&mut topo, v_in, 2, buck, 1);
    wire(&mut topo, v_in, 1, gnd, 1);
    wire(&mut topo, buck, 3, gnd, 1);

    // Switch node (Pin 2 OUT) -> Inductor Pin 1; Freewheel Schottky Anode(1)=GND -> Cathode(2)=SW
    wire(&mut topo, buck, 2, inductor, 1);
    wire(&mut topo, diode, 1, gnd, 1);
    wire(&mut topo, diode, 2, buck, 2);

    // Output node VOUT = Inductor Pin 2 -> Cout+, R_top, R_load
    wire(&mut topo, inductor, 2, c_out, 1);
    wire(&mut topo, c_out, 2, gnd, 1);
    wire(&mut topo, inductor, 2, r_top, 1);
    wire(&mut topo, r_top, 2, buck, 4); // FB
    wire(&mut topo, buck, 4, r_bot, 1);
    wire(&mut topo, r_bot, 2, gnd, 1);

    wire(&mut topo, inductor, 2, r_load, 1);
    wire(&mut topo, r_load, 2, gnd, 1);

    wire(&mut topo, onoff_src, 1, gnd, 1);
    wire(&mut topo, onoff_src, 2, buck, 5);

    BuckRig {
        topo,
        catalog,
        v_in,
        buck,
        inductor,
        diode,
        c_out,
        r_top,
        r_bot,
        r_load,
        gnd,
        onoff_src,
    }
}

#[test]
fn lm2596_feedback_divider_regulation_and_switching_telemetry() {
    let rig = build_lm2596_rig(12.0, 3065.0, 1000.0, 5.0);
    let def = rig.catalog.by_id("reg_lm2596_adj").unwrap();
    assert_eq!(def.datasheet.identity.manufacturer, "Texas Instruments");
    assert_eq!(def.datasheet.identity.part_number, "LM2596T-ADJ (TO-220-5)");
    assert_eq!(def.datasheet.fidelity, ModelFidelity::BehavioralApproximation);

    let nl = compile_netlist(&rig.topo, &rig.catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&rig.topo, &nl, &rig.catalog, &mut ws).unwrap();
    assert!(sol.converged);

    let st = sol.component_readings[&rig.buck].reg_status.unwrap();
    assert_eq!(st.mode, RegulatorMode::Regulating);
    assert!(st.is_switching);
    // Vout = 1.230 * (1 + 3065/1000) = 5.00 V
    assert!(approx(st.v_out, 5.0, 0.06), "expected ~5.0 V, got {}", st.v_out);
    assert!(!st.is_dcm, "1 A load @ 33uH should be CCM");
    let eff = st.efficiency.unwrap();
    assert!(eff > 0.70 && eff < 0.96, "unrealistic efficiency {eff}");
    assert!(approx(st.f_sw_hz.unwrap(), 150_000.0, 1.0));

    // Change divider for 3.3V: 1.230 * (1 + 1683/1000) = 3.30 V
    let mut rig33 = build_lm2596_rig(12.0, 1683.0, 1000.0, 3.3);
    let nl33 = compile_netlist(&rig33.topo, &rig33.catalog);
    let sol33 = solve_dc(&rig33.topo, &nl33, &rig33.catalog, &mut ws).unwrap();
    let st33 = sol33.component_readings[&rig33.buck].reg_status.unwrap();
    assert!(approx(st33.v_out, 3.3, 0.06), "expected ~3.3 V, got {}", st33.v_out);

    // Line sweep 12V -> 24V maintains tight ~5.0V regulation
    rig33.topo.set_component_param(rig33.v_in, "voltage", 24.0);
    let sol24 = solve_dc(&rig33.topo, &nl33, &rig33.catalog, &mut ws).unwrap();
    let v_24 = sol24.component_readings[&rig33.buck].reg_status.unwrap().v_out;
    assert!(approx(v_24, 3.3, 0.08), "24V Vin line reg drift: {v_24}");
}

#[test]
fn lm2596_requires_external_inductor_and_freewheel_diode() {
    let mut rig = build_lm2596_rig(12.0, 3065.0, 1000.0, 10.0);
    let _ = rig.c_out;
    let _ = rig.r_top;
    let _ = rig.r_bot;
    let _ = rig.r_load;
    let _ = rig.gnd;
    let _ = rig.inductor;
    rig.topo.remove_component(rig.diode);
    let nl = compile_netlist(&rig.topo, &rig.catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&rig.topo, &nl, &rig.catalog, &mut ws).unwrap();
    let st = sol.component_readings[&rig.buck].reg_status.unwrap();
    assert_eq!(st.mode, RegulatorMode::MissingExternalStage);
}

#[test]
fn lm2596_onoff_standby_dropout_dcm_esr_ripple_and_current_limit() {
    let mut ws = SolverWorkspace::new();

    // 1. ON/OFF pin pulled HIGH (>= 2.0 V) enters 80 uA standby
    let mut rig = build_lm2596_rig(12.0, 3065.0, 1000.0, 10.0);
    rig.topo.set_component_param(rig.onoff_src, "voltage", 3.3);
    let nl = compile_netlist(&rig.topo, &rig.catalog);
    let sol_sb = solve_dc(&rig.topo, &nl, &rig.catalog, &mut ws).unwrap();
    let st_sb = sol_sb.component_readings[&rig.buck].reg_status.unwrap();
    assert_eq!(st_sb.mode, RegulatorMode::StandbyOff);
    assert!(approx(st_sb.i_q_amps, 80e-6, 1e-6));
    assert!(st_sb.v_out < 0.05);

    // 2. Back ON -> Dropout when Vin = 4.6V (< Vout_target 5V + Vsat + drops)
    rig.topo.set_component_param(rig.onoff_src, "voltage", 0.0);
    rig.topo.set_component_param(rig.v_in, "voltage", 4.6);
    let sol_do = solve_dc(&rig.topo, &nl, &rig.catalog, &mut ws).unwrap();
    let st_do = sol_do.component_readings[&rig.buck].reg_status.unwrap();
    assert_eq!(st_do.mode, RegulatorMode::Dropout);
    assert!(st_do.in_dropout);
    assert!(st_do.v_out < 4.5 && st_do.v_out > 2.5);

    // 3. Light load enters DCM (I_L < 0.5 * dI_L)
    rig.topo.set_component_param(rig.v_in, "voltage", 20.0);
    rig.topo.set_component_param(rig.r_load, "resistance", 250.0); // 20 mA
    let sol_dcm = solve_dc(&rig.topo, &nl, &rig.catalog, &mut ws).unwrap();
    let st_dcm = sol_dcm.component_readings[&rig.buck].reg_status.unwrap();
    assert!(st_dcm.is_dcm, "20mA load @ 33uH should be DCM");

    // 4. Higher output capacitor ESR increases output ripple voltage
    rig.topo.set_component_param(rig.r_load, "resistance", 5.0);
    rig.topo.set_component_param(rig.c_out, "esr", 0.02);
    let rip_low = solve_dc(&rig.topo, &nl, &rig.catalog, &mut ws).unwrap()
        .component_readings[&rig.buck]
        .reg_status
        .unwrap()
        .ripple_v_pp_v
        .unwrap();
    rig.topo.set_component_param(rig.c_out, "esr", 0.40);
    let rip_high = solve_dc(&rig.topo, &nl, &rig.catalog, &mut ws).unwrap()
        .component_readings[&rig.buck]
        .reg_status
        .unwrap()
        .ripple_v_pp_v
        .unwrap();
    assert!(
        rip_high > rip_low * 3.0,
        "expected ESR to raise ripple: low={rip_low} high={rip_high}"
    );

    // 5. Severe overload hits peak switch limit + frequency foldback
    rig.topo.set_component_param(rig.v_in, "voltage", 15.0);
    rig.topo.set_component_param(rig.r_load, "resistance", 0.25);
    let sol_cc = solve_dc(&rig.topo, &nl, &rig.catalog, &mut ws).unwrap();
    let st_cc = sol_cc.component_readings[&rig.buck].reg_status.unwrap();
    assert_eq!(st_cc.mode, RegulatorMode::CurrentLimited);
    assert!(st_cc.current_limited);
    assert!(st_cc.f_sw_hz.unwrap() < 150_000.0);
    assert!(st_cc.inductor_current_a.unwrap() <= buck_solver_profile(SwitchingRegulatorModel::Lm2596Adj).i_switch_peak_limit_amps + 0.05);
}

#[test]
fn lm2596_thermal_shutdown_recovers_while_abs_max_overvoltage_destroys() {
    let mut rig = build_lm2596_rig(28.0, 3065.0, 1000.0, 1.8); // ~2.8 A load
    let nl = compile_netlist(&rig.topo, &rig.catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();
    // Elevated enclosure ambient (95 C) + heavy load heats junction past 150 C TSD
    rig.topo.set_ambient_temp_c(95.0);
    rig.topo.set_component_param(rig.r_load, "resistance", 1.3);
    rig.topo.component_mut(rig.buck).unwrap().temp_c = 145.0;
    let mut tripped = false;
    for _ in 0..120 {
        engine
            .step_with_thermal(0.01, 0.5, &mut rig.topo, &nl, &rig.catalog, &mut ws, None)
            .unwrap();
        let st = engine.last_solution.as_ref().unwrap().component_readings[&rig.buck]
            .reg_status
            .unwrap();
        if st.thermal_shutdown {
            tripped = true;
            assert!(!rig.topo.component(rig.buck).unwrap().damaged);
            assert!(st.v_out < 0.5, "v_out should drop immediately on TSD, got {}", st.v_out);
            engine
                .step_with_thermal(0.01, 0.01, &mut rig.topo, &nl, &rig.catalog, &mut ws, None)
                .unwrap();
            let st_next = engine.last_solution.as_ref().unwrap().component_readings[&rig.buck]
                .reg_status
                .unwrap();
            assert!(st_next.v_out < 0.05, "Cout should discharge <0.05V in TSD, got {}", st_next.v_out);
            break;
        }
    }
    assert!(tripped, "LM2596 should enter protective TSD at >=150C without permanent damage");

    // Remove heavy load and cool ambient to 25 C so die cools <= 135C and recovers regulation
    rig.topo.set_ambient_temp_c(25.0);
    rig.topo.set_component_param(rig.r_load, "resistance", 1000.0);
    let mut recovered = false;
    for _ in 0..1000 {
        engine
            .step_with_thermal(0.01, 0.5, &mut rig.topo, &nl, &rig.catalog, &mut ws, None)
            .unwrap();
        let st = engine.last_solution.as_ref().unwrap().component_readings[&rig.buck]
            .reg_status
            .unwrap();
        if !st.thermal_shutdown && approx(st.v_out, 5.0, 0.15) {
            recovered = true;
            break;
        }
    }
    assert!(recovered, "LM2596 should resume 5V regulation once Tj cools <= 135C");

    // Vin > 45V Abs Max permanently destroys IC
    rig.topo.set_component_param(rig.v_in, "voltage", 50.0);
    for _ in 0..30 {
        let _ = engine
            .step_with_thermal(0.01, 0.5, &mut rig.topo, &nl, &rig.catalog, &mut ws, None)
            .unwrap();
        if rig.topo.component(rig.buck).unwrap().damaged {
            break;
        }
    }
    assert!(
        rig.topo.component(rig.buck).unwrap().damaged,
        "Vin=50V (>45V Abs Max) must permanently damage LM2596"
    );
}
