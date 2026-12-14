use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{
    ComponentId, Endpoint, PersistedMcuProgram, TerminalRef, TopologyStore,
};
use pixelcircuit::sim::avr::examples::{
    build_adc_threshold_firmware, build_blink_d13_firmware, build_pwm_fade_d9_firmware,
};
use pixelcircuit::sim::avr::UnoPowerSource;
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn wire(topo: &mut TopologyStore, a: ComponentId, pa: u16, b: ComponentId, pb: u16) {
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(a, PinId(pa))),
        Endpoint::Terminal(TerminalRef::new(b, PinId(pb))),
        vec![],
    )
    .unwrap();
}

fn wire_usb_power(topo: &mut TopologyStore, uno: ComponentId, catalog: &ComponentCatalog) -> ComponentId {
    let usb = topo
        .add_component("usb_5v_source", GridPos::new(0, 12), Rotation::Deg0, catalog)
        .unwrap();
    // usb_5v_source Pin 2 (+) -> Uno Pin 29 (USB 5V), Pin 1 (-) -> Uno Pin 20 (GND1)
    wire(topo, usb, 2, uno, 29);
    wire(topo, usb, 1, uno, 20);
    usb
}

#[test]
fn uno_r3_unpowered_and_open_gnd_do_not_execute_firmware() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let led = topo
        .add_component("led_green", GridPos::new(30, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let r_lim = topo
        .add_component("resistor", GridPos::new(34, 10), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_lim, "resistance", 330.0);

    // D13 -> LED -> 330 Ohm -> GND1 (no power supply connected!)
    wire(&mut topo, uno, 14, led, 1);
    wire(&mut topo, led, 2, r_lim, 1);
    wire(&mut topo, r_lim, 2, uno, 20);

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();
    engine
        .uno_runtimes
        .entry(uno)
        .or_default()
        .load_firmware(&build_blink_d13_firmware(), None);

    for _ in 0..3 {
        let sol = engine
            .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
            .unwrap();
        let telem = &sol.uno_telemetry[&uno];
        assert_eq!(telem.power_source, UnoPowerSource::Unpowered);
        assert!(telem.in_reset);
        assert!(!telem.l_led_on);
        assert!(telem.board_current_ma.abs() < 1e-6);
        assert!(sol.component_readings[&led].current_amps.abs() < 1e-6);
    }
    assert_eq!(
        engine.uno_runtimes[&uno].cpu.cycles, 0,
        "Unpowered Uno must execute 0 AVR cycles"
    );

    // Connect USB 5V (+) ONLY without any ground return path -> still unpowered!
    let usb = topo
        .add_component("usb_5v_source", GridPos::new(0, 12), Rotation::Deg0, &catalog)
        .unwrap();
    wire(&mut topo, usb, 2, uno, 29);
    let open_gnd_netlist = compile_netlist(&topo, &catalog);
    let sol_open_gnd = engine
        .step(0.010, &topo, &open_gnd_netlist, &catalog, &mut ws, None)
        .unwrap();
    let t_open = &sol_open_gnd.uno_telemetry[&uno];
    assert!(
        (t_open.v_5v - t_open.v_gnd).abs() < 0.05,
        "Open GND must keep rail differential ~0V (got {:.3}V)",
        t_open.v_5v - t_open.v_gnd
    );
    assert_eq!(t_open.power_source, UnoPowerSource::Unpowered);
    assert_eq!(
        engine.uno_runtimes[&uno].cpu.cycles, 0,
        "Open GND return must execute 0 AVR cycles"
    );
}

#[test]
fn uno_r3_usb_disconnect_and_polyfuse_overload() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let usb = topo
        .add_component("usb_5v_source", GridPos::new(0, 12), Rotation::Deg0, &catalog)
        .unwrap();
    let usb_sw = topo
        .add_component("spst_switch", GridPos::new(4, 12), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(usb_sw, "closed", 1.0);
    let led = topo
        .add_component("led_green", GridPos::new(30, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let r_lim = topo
        .add_component("resistor", GridPos::new(34, 10), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_lim, "resistance", 330.0);

    // USB+ -> Switch -> Uno.USB_5V (Pin 29), USB- -> Uno.GND1 (Pin 20)
    wire(&mut topo, usb, 2, usb_sw, 1);
    wire(&mut topo, usb_sw, 2, uno, 29);
    wire(&mut topo, usb, 1, uno, 20);
    wire(&mut topo, uno, 14, led, 1);
    wire(&mut topo, led, 2, r_lim, 1);
    wire(&mut topo, r_lim, 2, uno, 20);

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();
    engine
        .uno_runtimes
        .entry(uno)
        .or_default()
        .load_firmware(&build_blink_d13_firmware(), None);

    // Closed USB switch -> Uno boots, draws real current from USB source, lights D13 LED
    let sol_on = engine
        .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    assert_eq!(sol_on.uno_telemetry[&uno].power_source, UnoPowerSource::Usb5V);
    assert!(sol_on.uno_telemetry[&uno].board_current_ma > 10.0);
    assert!(sol_on.component_readings[&usb].current_amps > 0.010);
    assert!(sol_on.component_readings[&led].current_amps > 0.004);
    assert!(engine.uno_runtimes[&uno].cpu.cycles > 10_000);

    // Open USB switch -> power removed -> execution halts, GPIOs High-Z, LED goes dark
    topo.set_component_param(usb_sw, "closed", 0.0);
    let _ = engine.step(0.005, &topo, &netlist, &catalog, &mut ws, None).unwrap();
    let sol_off = engine
        .step(0.005, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    assert_eq!(sol_off.uno_telemetry[&uno].power_source, UnoPowerSource::Unpowered);
    assert!(sol_off.uno_telemetry[&uno].in_reset);
    assert!(sol_off.component_readings[&led].current_amps.abs() < 1e-4);

    // Reclose switch and overload 5V rail with 6 Ohm load -> >500 mA trips XF1 PTC polyfuse
    topo.set_component_param(usb_sw, "closed", 1.0);
    let r_ovl = topo
        .add_component("resistor", GridPos::new(20, 24), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_ovl, "resistance", 6.0);
    wire(&mut topo, uno, 19, r_ovl, 1);
    wire(&mut topo, r_ovl, 2, uno, 20);

    let netlist_ovl = compile_netlist(&topo, &catalog);
    let sol_ovl = engine
        .step(0.005, &topo, &netlist_ovl, &catalog, &mut ws, None)
        .unwrap();
    assert!(
        sol_ovl.uno_telemetry[&uno].usb_polyfuse_tripped,
        "Heavy >500mA load on 5V via USB must trip XF1 polyfuse"
    );
}

#[test]
fn uno_r3_external_5v_overvoltage_and_reverse_polarity_faults() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let v_ext = topo
        .add_component("dc_source", GridPos::new(0, 14), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_ext, "voltage", 5.0);
    topo.set_component_param(v_ext, "r_internal", 0.05);
    wire(&mut topo, v_ext, 2, uno, 19); // + -> +5V pin
    wire(&mut topo, v_ext, 1, uno, 20); // - -> GND1

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();
    engine
        .uno_runtimes
        .entry(uno)
        .or_default()
        .load_firmware(&build_blink_d13_firmware(), None);

    // Valid external 5.0V runs firmware
    let sol_ok = engine
        .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    assert_eq!(sol_ok.uno_telemetry[&uno].power_source, UnoPowerSource::External5V);
    assert!(!sol_ok.uno_telemetry[&uno].in_reset);
    assert!(sol_ok.uno_telemetry[&uno].l_led_on);

    // Overvoltage 8.0V directly on 5V pin -> FaultOvervoltage, MCU halted/reset
    topo.set_component_param(v_ext, "voltage", 8.0);
    let _ = engine.step(0.005, &topo, &netlist, &catalog, &mut ws, None).unwrap();
    let sol_ov = engine
        .step(0.005, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    assert_eq!(
        sol_ov.uno_telemetry[&uno].power_source,
        UnoPowerSource::FaultOvervoltage
    );
    assert!(sol_ov.uno_telemetry[&uno].in_reset);
    assert!(sol_ov.component_readings[&uno].over_current_limit);

    // Reverse polarity -3.0V across 5V/GND -> FaultReversePolarity, MCU halted
    topo.set_component_param(v_ext, "voltage", 3.0);
    let mut rev_topo = TopologyStore::new();
    let uno_rev = rev_topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let v_rev = rev_topo
        .add_component("dc_source", GridPos::new(0, 14), Rotation::Deg0, &catalog)
        .unwrap();
    rev_topo.set_component_param(v_rev, "voltage", 3.0);
    rev_topo.set_component_param(v_rev, "r_internal", 0.05);
    wire(&mut rev_topo, v_rev, 1, uno_rev, 19); // - -> 5V pin (reversed!)
    wire(&mut rev_topo, v_rev, 2, uno_rev, 20); // + -> GND1
    let rev_nl = compile_netlist(&rev_topo, &catalog);
    let mut rev_engine = TransientEngine::new();
    let sol_rev = rev_engine
        .step(0.005, &rev_topo, &rev_nl, &catalog, &mut ws, None)
        .unwrap();
    assert_eq!(
        sol_rev.uno_telemetry[&uno_rev].power_source,
        UnoPowerSource::FaultReversePolarity
    );
    assert!(sol_rev.uno_telemetry[&uno_rev].in_reset);
    assert_eq!(rev_engine.uno_runtimes[&uno_rev].cpu.cycles, 0);
}

#[test]
fn uno_r3_vin_auto_switchover_isolates_usb_rail() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let usb = wire_usb_power(&mut topo, uno, &catalog);
    let v_vin = topo
        .add_component("dc_source", GridPos::new(0, 18), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_vin, "voltage", 9.0);
    topo.set_component_param(v_vin, "r_internal", 0.1);
    wire(&mut topo, v_vin, 2, uno, 22); // + -> VIN
    wire(&mut topo, v_vin, 1, uno, 20); // - -> GND1

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
    let t = &sol.uno_telemetry[&uno];
    assert_eq!(t.power_source, UnoPowerSource::VinRegulator);
    assert!(
        sol.component_readings[&usb].current_amps.abs() < 0.0005,
        "FDN340P switchover must isolate USB supply when VIN >= 6.6V (I_usb = {:.4} A)",
        sol.component_readings[&usb].current_amps
    );
    assert!(
        sol.component_readings[&v_vin].current_amps > 0.015,
        "VIN source should supply board current when selected (got {:.4} A)",
        sol.component_readings[&v_vin].current_amps
    );
}

#[test]
fn uno_r3_blink_firmware_drives_real_external_led_and_onboard_l_led() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let _usb = wire_usb_power(&mut topo, uno, &catalog);
    let led = topo
        .add_component("led_green", GridPos::new(30, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let r_lim = topo
        .add_component("resistor", GridPos::new(34, 10), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_lim, "resistance", 330.0);

    // Uno.D13 (Pin 14) -> LED+ (Pin 1); LED- (Pin 2) -> R.1 (Pin 1); R.2 (Pin 2) -> Uno.GND1 (Pin 20)
    wire(&mut topo, uno, 14, led, 1);
    wire(&mut topo, led, 2, r_lim, 1);
    wire(&mut topo, r_lim, 2, uno, 20);

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();

    engine
        .uno_runtimes
        .entry(uno)
        .or_default()
        .load_firmware(&build_blink_d13_firmware(), None);

    // Step 10 ms -> firmware sets DDRB.5 & PORTB.5 HIGH -> external LED illuminates
    let sol_high = engine
        .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    let led_high = &sol_high.component_readings[&led];
    let uno_high = sol_high.uno_telemetry[&uno].clone();
    assert!(
        uno_high.l_led_on,
        "Onboard L LED should turn ON when D13 is driven HIGH (v_d13 = {:.3}V)",
        uno_high.pin_voltages[13] - uno_high.v_gnd
    );
    assert!(
        led_high.current_amps > 0.004 && led_high.led_brightness > 0.2,
        "External LED should conduct realistic ~6-8 mA through 330 Ohm (got {:.3} mA)",
        led_high.current_amps * 1000.0
    );

    // Advance past 50 ms delay -> Blink toggles D13 LOW -> LED turns OFF
    let mut sol_low = sol_high;
    for _ in 0..6 {
        sol_low = engine
            .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
            .unwrap()
            .clone();
    }
    let led_low = &sol_low.component_readings[&led];
    let uno_low = sol_low.uno_telemetry[&uno].clone();
    assert!(
        !uno_low.l_led_on,
        "Onboard L LED should turn OFF after D13 toggles LOW"
    );
    assert!(
        led_low.current_amps.abs() < 1e-4 && led_low.led_brightness < 0.02,
        "External LED current should drop to ~0 when D13 toggles LOW (got {:.3} mA)",
        led_low.current_amps * 1000.0
    );
}

#[test]
fn uno_r3_reset_pin_halts_cpu_and_tristates_gpio_then_restarts() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let _usb = wire_usb_power(&mut topo, uno, &catalog);
    let rst_sw = topo
        .add_component("spst_switch", GridPos::new(10, 22), Rotation::Deg0, &catalog)
        .unwrap();
    let led = topo
        .add_component("led_green", GridPos::new(30, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let r_lim = topo
        .add_component("resistor", GridPos::new(34, 10), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_lim, "resistance", 330.0);

    // RESET (Pin 17) <-> Switch <-> GND1 (Pin 20)
    wire(&mut topo, uno, 17, rst_sw, 1);
    wire(&mut topo, rst_sw, 2, uno, 20);
    // D13 (Pin 14) -> LED -> 330 Ohm -> GND1 (Pin 20)
    wire(&mut topo, uno, 14, led, 1);
    wire(&mut topo, led, 2, r_lim, 1);
    wire(&mut topo, r_lim, 2, uno, 20);

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();

    // Switch OPEN: 10k pull-up holds RESET ~ 5V, D13 blinks HIGH
    topo.set_component_param(rst_sw, "closed", 0.0);
    let sol1 = engine
        .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    assert!(sol1.uno_telemetry[&uno].v_reset - sol1.uno_telemetry[&uno].v_gnd > 4.5);
    assert!(sol1.component_readings[&led].current_amps > 0.004);

    // Close switch: pulls RESET to 0V -> MCU enters reset and tri-states GPIO
    topo.set_component_param(rst_sw, "closed", 1.0);
    let _ = engine.step(0.005, &topo, &netlist, &catalog, &mut ws, None).unwrap();
    let sol_rst = engine
        .step(0.005, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    assert!(sol_rst.uno_telemetry[&uno].in_reset);
    assert!(
        sol_rst.component_readings[&led].current_amps.abs() < 1e-4,
        "LED must turn off when RESET tri-states D13"
    );

    // Reopen switch: RESET returns to ~5V and Blink firmware restarts from 0x0000 -> D13 HIGH again
    topo.set_component_param(rst_sw, "closed", 0.0);
    let _ = engine.step(0.005, &topo, &netlist, &catalog, &mut ws, None).unwrap();
    let sol_rec = engine
        .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    assert!(!sol_rec.uno_telemetry[&uno].in_reset);
    assert!(sol_rec.component_readings[&led].current_amps > 0.004);
}

#[test]
fn uno_r3_pwm_d9_drives_rc_lowpass_filter_voltage() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let _usb = wire_usb_power(&mut topo, uno, &catalog);
    let r_filt = topo
        .add_component("resistor", GridPos::new(26, 6), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_filt, "resistance", 1000.0);
    let c_filt = topo
        .add_component("capacitor", GridPos::new(30, 6), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(c_filt, "capacitance", 22e-6);

    // D9~ (Pin 10) -> R_filt -> C_filt -> GND2 (Pin 15)
    wire(&mut topo, uno, 10, r_filt, 1);
    wire(&mut topo, r_filt, 2, c_filt, 1);
    wire(&mut topo, c_filt, 2, uno, 15);

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();
    engine
        .uno_runtimes
        .entry(uno)
        .or_default()
        .load_firmware(&build_pwm_fade_d9_firmware(), None);

    let mut v_early = 0.0;
    let mut v_mid = 0.0;
    let mut v_high = 0.0;
    for step_idx in 0..45 {
        let sol = engine
            .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
            .unwrap();
        let v_cap = sol.component_readings[&c_filt].voltage_drop;
        if step_idx == 2 {
            v_early = v_cap;
        } else if step_idx == 18 {
            v_mid = v_cap;
        } else if step_idx == 40 {
            v_high = v_cap;
        }
    }
    assert!(
        v_early < v_mid && v_mid < v_high && v_high > 1.8,
        "Filtered RC capacitor voltage should rise monotonically with D9 PWM fade: early={v_early:.3}V mid={v_mid:.3}V high={v_high:.3}V"
    );
}

#[test]
fn uno_r3_adc_a0_threshold_drives_d13_and_serial_tx() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let _usb = wire_usb_power(&mut topo, uno, &catalog);
    let r_top = topo
        .add_component("resistor", GridPos::new(22, 22), Rotation::Deg0, &catalog)
        .unwrap();
    let r_bot = topo
        .add_component("resistor", GridPos::new(26, 22), Rotation::Deg0, &catalog)
        .unwrap();

    // Divider: 5V (Pin 19) -> R_top -> A0 (Pin 23) -> R_bot -> GND1 (Pin 20)
    wire(&mut topo, uno, 19, r_top, 1);
    wire(&mut topo, r_top, 2, uno, 23);
    wire(&mut topo, uno, 23, r_bot, 1);
    wire(&mut topo, r_bot, 2, uno, 20);

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();
    engine
        .uno_runtimes
        .entry(uno)
        .or_default()
        .load_firmware(&build_adc_threshold_firmware(), None);

    // Case 1: V(A0) = 1.25 V (< 2.5V threshold): R_top = 30k, R_bot = 10k
    topo.set_component_param(r_top, "resistance", 30_000.0);
    topo.set_component_param(r_bot, "resistance", 10_000.0);
    let mut sol_lo = engine
        .step(0.015, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap()
        .clone();
    for _ in 0..4 {
        sol_lo = engine
            .step(0.015, &topo, &netlist, &catalog, &mut ws, None)
            .unwrap()
            .clone();
    }
    assert!(!sol_lo.uno_telemetry[&uno].l_led_on);
    let ser1 = engine.uno_runtimes[&uno].serial_console.clone();
    assert!(
        ser1.contains('L'),
        "Expected USART0 serial log 'L' below 2.5V, got '{ser1}'"
    );

    // Case 2: V(A0) = 3.75 V (> 2.5V threshold): R_top = 10k, R_bot = 30k
    topo.set_component_param(r_top, "resistance", 10_000.0);
    topo.set_component_param(r_bot, "resistance", 30_000.0);
    let mut sol_hi = sol_lo;
    for _ in 0..5 {
        sol_hi = engine
            .step(0.015, &topo, &netlist, &catalog, &mut ws, None)
            .unwrap()
            .clone();
    }
    assert!(sol_hi.uno_telemetry[&uno].l_led_on, "D13 L LED should turn ON when A0 > 2.5V");
    let ser2 = engine.uno_runtimes[&uno].serial_console.clone();
    assert!(
        ser2.contains('H'),
        "Expected USART0 serial log 'H' above 2.5V, got '{ser2}'"
    );
}

#[test]
fn uno_r3_vin_ldos_brownout_and_gpio_overcurrent_detection() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let v_ext = topo
        .add_component("dc_source", GridPos::new(2, 18), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(v_ext, "voltage", 9.0);
    topo.set_component_param(v_ext, "r_internal", 0.1);

    wire(&mut topo, v_ext, 2, uno, 22); // + -> VIN
    wire(&mut topo, v_ext, 1, uno, 20); // - -> GND1

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();

    // 9V VIN -> 5V ~ 5.0V and 3.3V ~ 3.3V
    let sol_9v = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
    let telem = &sol_9v.uno_telemetry[&uno];
    assert_eq!(telem.power_source, UnoPowerSource::VinRegulator);
    assert!(
        (telem.v_5v - telem.v_gnd - 5.0).abs() < 0.15,
        "5V rail: {}",
        telem.v_5v - telem.v_gnd
    );
    assert!(
        (telem.v_3v3 - telem.v_gnd - 3.3).abs() < 0.12,
        "3.3V rail: {}",
        telem.v_3v3 - telem.v_gnd
    );

    // 4.5V VIN -> NCP1117 enters dropout (~1.1V drop -> ~3.4V on 5V rail, still above 2.7V BOD)
    topo.set_component_param(v_ext, "voltage", 4.5);
    let sol_drop = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
    let v_5_drop = sol_drop.uno_telemetry[&uno].v_5v - sol_drop.uno_telemetry[&uno].v_gnd;
    assert!(
        v_5_drop < 4.2 && v_5_drop > 2.7,
        "Expected LDO dropout Vcc ~3.4V, got {v_5_drop:.2}V"
    );

    // 3.2V VIN -> NCP1117 drops 5V rail below 2.7V ATmega328P BOD threshold -> Brownout Reset!
    topo.set_component_param(v_ext, "voltage", 3.2);
    let mut bod_engine = TransientEngine::new();
    let sol_bod = bod_engine
        .step(0.010, &topo, &netlist, &catalog, &mut ws, None)
        .unwrap();
    assert_eq!(
        sol_bod.uno_telemetry[&uno].power_source,
        UnoPowerSource::Brownout
    );
    assert!(sol_bod.uno_telemetry[&uno].in_reset);
    assert_eq!(bod_engine.uno_runtimes[&uno].cpu.cycles, 0);

    // Pin overcurrent: powered from explicit USB 5V source, short D13 to GND1 via 10 Ohm -> >40 mA!
    let mut short_topo = TopologyStore::new();
    let uno_s = short_topo
        .add_component("arduino_uno_r3", GridPos::new(10, 10), Rotation::Deg0, &catalog)
        .unwrap();
    let _usb = wire_usb_power(&mut short_topo, uno_s, &catalog);
    let r_short = short_topo
        .add_component("resistor", GridPos::new(30, 10), Rotation::Deg0, &catalog)
        .unwrap();
    short_topo.set_component_param(r_short, "resistance", 10.0);
    wire(&mut short_topo, uno_s, 14, r_short, 1);
    wire(&mut short_topo, r_short, 2, uno_s, 20);

    let netlist_short = compile_netlist(&short_topo, &catalog);
    let mut engine = TransientEngine::new();
    let sol_short = engine
        .step(0.010, &short_topo, &netlist_short, &catalog, &mut ws, None)
        .unwrap();
    assert!(sol_short.component_readings[&uno_s].over_current_limit);
    assert!(engine.uno_runtimes[&uno_s].pin_snapshots[13].overcurrent);
}

#[test]
fn uno_r3_persistence_roundtrip_and_v1_clean_serialization() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();
    let uno = topo
        .add_component("arduino_uno_r3", GridPos::new(5, 5), Rotation::Deg0, &catalog)
        .unwrap();
    let _usb = wire_usb_power(&mut topo, uno, &catalog);
    topo.set_mcu_program(PersistedMcuProgram {
        component_id: uno,
        example_id: Some("pwm_fade_d9".to_string()),
        sketch_source: "// custom fade".to_string(),
        firmware_hex: build_pwm_fade_d9_firmware().to_intel_hex(),
    });

    let json = serialize_topology(&topo);
    assert!(json.contains("\"arduino_uno_r3\""));
    assert!(json.contains("\"usb_5v_source\""));
    assert!(json.contains("\"mcu_programs\""));

    let loaded = deserialize_topology(&json, &catalog).expect("reload Uno project");
    assert!(loaded.component(uno).is_some());
    let prog = loaded.mcu_program(uno).expect("reloaded MCU program");
    assert_eq!(prog.example_id.as_deref(), Some("pwm_fade_d9"));
    assert_eq!(prog.sketch_source, "// custom fade");

    // Legacy project JSON containing removed `"usb_power"` parameter must still load cleanly
    let legacy_json = json.replace("\"params\": {}", "\"params\": { \"usb_power\": 0.0 }");
    let legacy_loaded = deserialize_topology(&legacy_json, &catalog).expect("reload legacy Uno JSON");
    assert!(legacy_loaded.component(uno).is_some());

    // Verify non-MCU projects omit mcu_programs field cleanly
    let mut plain_topo = TopologyStore::new();
    plain_topo.add_component("resistor", GridPos::new(1, 1), Rotation::Deg0, &catalog);
    let plain_json = serialize_topology(&plain_topo);
    assert!(!plain_json.contains("mcu_programs"));
}
