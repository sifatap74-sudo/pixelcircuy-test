use pixelcircuit::core::catalog::{ComponentCatalog, BENCH_POWER_SUPPLY_DEF};
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::datasheet::{
    derated_max_power_watts, diode_thermal_voltage_v, estimate_junction_temp_c,
    evaluate_regulator_dc, tolerance_bounds, McuFamily, McuFirmwareRuntime, McuGpioDriver,
    McuHardwareProfile, ModelFidelity, VoltageRegulatorKind, DEFAULT_AMBIENT_TEMP_C, REF_MCUS,
    REF_REGULATORS,
};
use pixelcircuit::core::electrical::{
    component_ratings, compute_component_stress, SimSupportLevel, StressLevel,
};
use pixelcircuit::core::explanations::explain_component;
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn all_components_have_honest_datasheet_specs_and_fidelity_classifications() {
    let catalog = ComponentCatalog::new();

    for def in catalog
        .all()
        .iter()
        .chain(std::iter::once(&BENCH_POWER_SUPPLY_DEF))
    {
        let ds = &def.datasheet;
        assert!(
            !ds.identity.manufacturer.trim().is_empty(),
            "{} missing manufacturer",
            def.id
        );
        assert!(
            !ds.identity.part_number.trim().is_empty(),
            "{} missing part_number",
            def.id
        );
        assert!(
            !ds.identity.datasheet_ref.trim().is_empty(),
            "{} missing datasheet_ref",
            def.id
        );
        assert!(
            !ds.assumptions.is_empty(),
            "{} missing model assumptions",
            def.id
        );
        assert!(
            !ds.limitations.is_empty(),
            "{} missing model limitations",
            def.id
        );
        assert!(
            !ds.failure_modes.is_empty(),
            "{} missing failure modes",
            def.id
        );

        if let Some(th) = ds.thermal {
            assert!(
                th.t_ambient_min_c < th.t_ambient_max_c,
                "{} invalid ambient range",
                def.id
            );
            if let Some(tj) = th.t_junction_max_c {
                assert!(
                    tj >= th.t_derate_start_c,
                    "{} invalid thermal derating range",
                    def.id
                );
            }
        }

        // Cross-check PreviewOnly matches Unsupported in solver
        if def.electrical.model.support_level() == SimSupportLevel::Unsupported
            && !def.id.starts_with("breadboard")
        {
            assert_eq!(ds.fidelity, ModelFidelity::PreviewOnly);
        }

        let exp = explain_component(def);
        assert!(!exp.part_identity.is_empty());
        assert!(!exp.fidelity_notes.is_empty());
        assert!(exp.part_identity.contains(ds.identity.part_number));
    }

    // Verify specific verified classifications
    assert_eq!(
        catalog.by_id("diode").unwrap().datasheet.fidelity,
        ModelFidelity::DatasheetBacked
    );
    assert_eq!(
        catalog.by_id("diode").unwrap().datasheet.identity.part_number,
        "1N4148 (DO-35)"
    );
    assert_eq!(
        catalog.by_id("bjt_npn").unwrap().datasheet.fidelity,
        ModelFidelity::DatasheetBacked
    );
    assert_eq!(
        catalog.by_id("ic_555").unwrap().datasheet.fidelity,
        ModelFidelity::BehavioralApproximation
    );
    assert_eq!(
        catalog.by_id("ground").unwrap().datasheet.fidelity,
        ModelFidelity::Ideal
    );
    assert_eq!(
        catalog.by_id("mcu_8pin").unwrap().datasheet.fidelity,
        ModelFidelity::PreviewOnly
    );
}

#[test]
fn thermal_and_tolerance_reference_calculations_match_datasheet_physics() {
    let catalog = ComponentCatalog::new();
    let res_def = catalog.by_id("resistor").unwrap();
    let th = res_def.datasheet.thermal.unwrap();

    // 1/4W Carbon-film resistor derates from 70 C to 155 C
    assert!(approx_eq(derated_max_power_watts(0.25, 25.0, &th), 0.25, 1e-6));
    assert!(approx_eq(derated_max_power_watts(0.25, 70.0, &th), 0.25, 1e-6));
    let t_mid = 0.5 * (70.0 + 155.0);
    assert!(approx_eq(derated_max_power_watts(0.25, t_mid, &th), 0.125, 1e-6));
    assert_eq!(derated_max_power_watts(0.25, 160.0, &th), 0.0);

    // Junction temp rise T_j = T_amb + P * R_theta_ja (25 + 0.25 * 200 = 75 C)
    let tj = estimate_junction_temp_c(DEFAULT_AMBIENT_TEMP_C, 0.25, &th).unwrap();
    assert!(approx_eq(tj, 75.0, 1e-6));

    // Standard +/-5% tolerance bounds on 1 kOhm resistor
    let tol = &res_def.datasheet.tolerances[0];
    let (r_min, r_max) = tolerance_bounds(1_000.0, tol);
    assert!(approx_eq(r_min, 950.0, 1e-6));
    assert!(approx_eq(r_max, 1_050.0, 1e-6));

    // Thermal voltage kT/q at 25 C (~25.69 mV)
    assert!(approx_eq(diode_thermal_voltage_v(25.0), 0.02569, 1e-4));
}

#[test]
fn datasheet_ratings_distinguish_bjt_polarity_and_switch_contact_limits() {
    let catalog = ComponentCatalog::new();

    // PN2222A NPN (600 mA) vs 2N3906 PNP (200 mA)
    let npn_def = catalog.by_id("bjt_npn").unwrap();
    let pnp_def = catalog.by_id("bjt_pnp").unwrap();
    let npn_rat = component_ratings(npn_def.electrical.model, &[], npn_def.electrical.max_power_watts).unwrap();
    let pnp_rat = component_ratings(pnp_def.electrical.model, &[], pnp_def.electrical.max_power_watts).unwrap();
    assert!(approx_eq(npn_rat.max_current.unwrap(), 0.6, 1e-6));
    assert!(approx_eq(pnp_rat.max_current.unwrap(), 0.2, 1e-6));

    // Tactile pushbutton (50 mA @ 24V) vs Toggle switch (2.0 A @ 30V)
    let btn_def = catalog.by_id("pushbutton").unwrap();
    let sw_def = catalog.by_id("spst_switch").unwrap();
    let btn_stress = compute_component_stress(
        btn_def.electrical.model,
        &[],
        None,
        0.002,
        0.2, // 200 mA exceeds 50 mA dome limit
        0.0004,
        0.0,
        false,
    )
    .unwrap();
    assert_eq!(btn_stress.level, StressLevel::Overloaded);

    let sw_stress = compute_component_stress(
        sw_def.electrical.model,
        &[],
        None,
        0.002,
        0.2, // 200 mA well inside 2 A toggle switch rating
        0.0004,
        0.0,
        false,
    )
    .unwrap();
    assert_eq!(sw_stress.level, StressLevel::Safe);
}

#[test]
fn diode_1n4148_pnp_2n3906_led_blue_and_555_divider_match_datasheet_physics() {
    let catalog = ComponentCatalog::new();
    let mut ws = SolverWorkspace::new();

    // 1. Blue LED (Vf ~ 3.1V) stays dim/off at 2.0V vs bright at 5.0V with 100 Ohm series resistor
    let mut topo_led = TopologyStore::new();
    let v_blue = topo_led
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_led.set_component_param(v_blue, "voltage", 2.0);
    topo_led.set_component_param(v_blue, "r_internal", 0.0);
    let r_lim = topo_led
        .add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo_led.set_component_param(r_lim, "resistance", 100.0);
    let led_b = topo_led
        .add_component("led_blue", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo_led
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();
    topo_led.add_wire(Endpoint::Terminal(TerminalRef::new(v_blue, PinId(2))), Endpoint::Terminal(TerminalRef::new(r_lim, PinId(1))), vec![]).unwrap();
    topo_led.add_wire(Endpoint::Terminal(TerminalRef::new(r_lim, PinId(2))), Endpoint::Terminal(TerminalRef::new(led_b, PinId(1))), vec![]).unwrap();
    topo_led.add_wire(Endpoint::Terminal(TerminalRef::new(led_b, PinId(2))), Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))), vec![]).unwrap();
    topo_led.add_wire(Endpoint::Terminal(TerminalRef::new(v_blue, PinId(1))), Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))), vec![]).unwrap();

    let nl_b = compile_netlist(&topo_led, &catalog);
    let sol_low = solve_dc(&topo_led, &nl_b, &catalog, &mut ws).unwrap();
    assert!(sol_low.component_readings[&led_b].current_amps < 1e-3);

    topo_led.set_component_param(v_blue, "voltage", 5.0);
    let sol_5v = solve_dc(&topo_led, &nl_b, &catalog, &mut ws).unwrap();
    // (5.0 - 3.1) / 100 ~ 19 mA
    assert!(approx_eq(sol_5v.component_readings[&led_b].current_amps, 0.019, 0.003));

    // 2. 1N4148 Diode forward drop ~0.7V @ 10mA and reverse blocking
    let mut topo_d = TopologyStore::new();
    let vd_src = topo_d.add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog).unwrap();
    topo_d.set_component_param(vd_src, "voltage", 5.7);
    topo_d.set_component_param(vd_src, "r_internal", 0.0);
    let r_d = topo_d.add_component("resistor", GridPos::new(4, 0), Rotation::Deg0, &catalog).unwrap();
    topo_d.set_component_param(r_d, "resistance", 500.0);
    let d_1n4148 = topo_d.add_component("diode", GridPos::new(8, 0), Rotation::Deg0, &catalog).unwrap();
    let g_d = topo_d.add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog).unwrap();
    topo_d.add_wire(Endpoint::Terminal(TerminalRef::new(vd_src, PinId(2))), Endpoint::Terminal(TerminalRef::new(r_d, PinId(1))), vec![]).unwrap();
    topo_d.add_wire(Endpoint::Terminal(TerminalRef::new(r_d, PinId(2))), Endpoint::Terminal(TerminalRef::new(d_1n4148, PinId(1))), vec![]).unwrap();
    topo_d.add_wire(Endpoint::Terminal(TerminalRef::new(d_1n4148, PinId(2))), Endpoint::Terminal(TerminalRef::new(g_d, PinId(1))), vec![]).unwrap();
    topo_d.add_wire(Endpoint::Terminal(TerminalRef::new(vd_src, PinId(1))), Endpoint::Terminal(TerminalRef::new(g_d, PinId(1))), vec![]).unwrap();

    let nl_d = compile_netlist(&topo_d, &catalog);
    let sol_df = solve_dc(&topo_d, &nl_d, &catalog, &mut ws).unwrap();
    assert!(approx_eq(sol_df.component_readings[&d_1n4148].voltage_drop, 0.7, 0.05));
    assert!(approx_eq(sol_df.component_readings[&d_1n4148].current_amps, 0.01, 0.001));

    // Reverse bias (-10 V) blocks current
    topo_d.set_component_param(vd_src, "voltage", -10.0);
    let sol_dr = solve_dc(&topo_d, &nl_d, &catalog, &mut ws).unwrap();
    assert!(sol_dr.component_readings[&d_1n4148].current_amps.abs() < 1e-5);

    // 3. NE555 internal 5k-5k-5k divider puts CTRL (Pin 5) at 2/3 Vcc (6.0V when Vcc=9.0V)
    let mut topo_555 = TopologyStore::new();
    let v5 = topo_555.add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog).unwrap();
    topo_555.set_component_param(v5, "voltage", 9.0);
    topo_555.set_component_param(v5, "r_internal", 0.0);
    let ic = topo_555.add_component("ic_555", GridPos::new(5, 0), Rotation::Deg0, &catalog).unwrap();
    let g5 = topo_555.add_component("ground", GridPos::new(0, 5), Rotation::Deg0, &catalog).unwrap();
    topo_555.add_wire(Endpoint::Terminal(TerminalRef::new(v5, PinId(2))), Endpoint::Terminal(TerminalRef::new(ic, PinId(8))), vec![]).unwrap();
    topo_555.add_wire(Endpoint::Terminal(TerminalRef::new(ic, PinId(1))), Endpoint::Terminal(TerminalRef::new(g5, PinId(1))), vec![]).unwrap();
    topo_555.add_wire(Endpoint::Terminal(TerminalRef::new(v5, PinId(1))), Endpoint::Terminal(TerminalRef::new(g5, PinId(1))), vec![]).unwrap();
    let nl_5 = compile_netlist(&topo_555, &catalog);
    let sol_5 = solve_dc(&topo_555, &nl_5, &catalog, &mut ws).unwrap();
    let v_ctrl = sol_5.net_voltage(nl_5.net_of(TerminalRef::new(ic, PinId(5))).unwrap());
    assert!(approx_eq(v_ctrl, 6.0, 0.05), "expected 2/3*9V = 6.0V on CTRL, got {v_ctrl}");

    // 4. Persistence round-trip regression check
    let json = serialize_topology(&topo_d);
    let restored = deserialize_topology(&json, &catalog).unwrap();
    assert_eq!(restored.components().len(), topo_d.components().len());
    assert_eq!(restored.wires().len(), topo_d.wires().len());
}

struct StubAvrRuntime {
    profile: &'static McuHardwareProfile,
    pin_states: [McuGpioDriver; 14],
    tx_buf: String,
}

impl McuFirmwareRuntime for StubAvrRuntime {
    fn hardware_profile(&self) -> &'static McuHardwareProfile {
        self.profile
    }
    fn reset(&mut self) {
        self.pin_states = [McuGpioDriver::HighZ; 14];
        self.tx_buf.clear();
    }
    fn step_time(&mut self, _dt_sec: f64, vcc_volts: f64) {
        if vcc_volts >= 4.5 {
            self.pin_states[13] = McuGpioDriver::PushPull {
                target_volts: vcc_volts,
                r_out_ohms: 25.0,
            };
        } else {
            self.pin_states[13] = McuGpioDriver::HighZ;
        }
    }
    fn sample_pin_voltage(&mut self, _pin_index: u16, _volts: f64) {}
    fn pin_driver(&self, pin_index: u16) -> McuGpioDriver {
        self.pin_states.get(pin_index as usize).copied().unwrap_or(McuGpioDriver::HighZ)
    }
    fn pwm_duty(&self, _pin_index: u16) -> Option<f64> {
        None
    }
    fn drain_serial_tx(&mut self) -> String {
        std::mem::take(&mut self.tx_buf)
    }
    fn push_serial_rx(&mut self, _bytes: &[u8]) {}
}

#[test]
fn future_regulator_and_mcu_contracts_validate_datasheet_behavior() {
    // 1. LM7805 fixed linear regulation, dropout, and thermal shutdown
    let lm7805 = REF_REGULATORS
        .iter()
        .find(|r| r.part_number == "LM7805CT")
        .unwrap();
    let op_reg = evaluate_regulator_dc(lm7805, 9.0, 0.0, 0.0, 0.5, 25.0);
    assert!(!op_reg.in_dropout);
    assert!(!op_reg.thermal_shutdown);
    assert!(approx_eq(op_reg.actual_v_out, 5.0, 1e-6));
    assert!(approx_eq(op_reg.power_dissipated_watts, (9.0 - 5.0) * 0.5 + 9.0 * 0.005, 1e-4));

    let op_drop = evaluate_regulator_dc(lm7805, 6.0, 0.0, 0.0, 0.2, 25.0);
    assert!(op_drop.in_dropout);
    assert!(approx_eq(op_drop.actual_v_out, 4.0, 1e-6));

    // Extreme thermal stress triggers thermal shutdown protection (Vout -> 0)
    let op_hot = evaluate_regulator_dc(lm7805, 24.0, 0.0, 0.0, 1.5, 95.0);
    assert!(op_hot.thermal_shutdown);
    assert_eq!(op_hot.actual_v_out, 0.0);

    // 2. LM317 adjustable output equation: 1.25 * (1 + 720/240) + 50uA*720 = 5.036V
    let lm317 = REF_REGULATORS
        .iter()
        .find(|r| r.part_number == "LM317T")
        .unwrap();
    let op_317 = evaluate_regulator_dc(lm317, 10.0, 240.0, 720.0, 0.2, 25.0);
    assert!(approx_eq(op_317.actual_v_out, 5.036, 1e-3));

    // 3. AMS1117-3.3 LDO cap/ESR requirement + dropout
    let ams1117 = REF_REGULATORS
        .iter()
        .find(|r| r.part_number == "AMS1117-3.3")
        .unwrap();
    assert_eq!(ams1117.kind, VoltageRegulatorKind::LowDropout);
    assert!(ams1117.min_out_cap_f >= 22e-6);
    assert!(ams1117.max_out_cap_esr_ohms.is_some());
    let op_ldo = evaluate_regulator_dc(ams1117, 5.0, 0.0, 0.0, 0.3, 25.0);
    assert!(!op_ldo.in_dropout);
    assert!(approx_eq(op_ldo.actual_v_out, 3.3, 1e-6));

    // 4. LM2596-5.0 Buck switching efficiency reduces wasted power vs LM7805
    let lm2596 = REF_REGULATORS
        .iter()
        .find(|r| r.part_number == "LM2596S-5.0")
        .unwrap();
    let op_buck = evaluate_regulator_dc(lm2596, 12.0, 0.0, 0.0, 0.5, 25.0);
    let op_lin = evaluate_regulator_dc(lm7805, 12.0, 0.0, 0.0, 0.5, 25.0);
    assert!(op_buck.power_dissipated_watts < op_lin.power_dissipated_watts * 0.25);

    // 5. Microcontroller hardware profiles (Uno R3, Nano, Mega 2560, ESP32)
    let uno = REF_MCUS.iter().find(|m| m.family == McuFamily::ArduinoUnoR3).unwrap();
    let nano = REF_MCUS.iter().find(|m| m.family == McuFamily::ArduinoNano).unwrap();
    let mega = REF_MCUS.iter().find(|m| m.family == McuFamily::ArduinoMega2560).unwrap();
    let esp = REF_MCUS.iter().find(|m| m.family == McuFamily::Esp32DevKit).unwrap();

    assert_eq!(uno.v_logic_volts, 5.0);
    assert!(uno.five_volt_tolerant_gpio);
    assert_eq!(nano.adc_channel_count, 8);
    assert_eq!(mega.uart_count, 4);
    assert_eq!(esp.v_logic_volts, 3.3);
    assert!(!esp.five_volt_tolerant_gpio);
    assert_eq!(esp.adc_resolution_bits, 12);

    let mut mcu_rt = StubAvrRuntime {
        profile: uno,
        pin_states: [McuGpioDriver::HighZ; 14],
        tx_buf: String::new(),
    };
    mcu_rt.step_time(0.001, 5.0);
    assert!(matches!(
        mcu_rt.pin_driver(13),
        McuGpioDriver::PushPull { target_volts, .. } if (target_volts - 5.0).abs() < 1e-6
    ));
}
