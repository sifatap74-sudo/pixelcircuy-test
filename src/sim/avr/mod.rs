pub mod cpu;
pub mod examples;
pub mod loader;
pub mod peripherals;

use std::collections::BTreeMap;

use crate::core::datasheet::{McuFirmwareRuntime, McuGpioDriver, McuHardwareProfile, REF_MCUS};
use cpu::Atmega328pCpu;
use examples::{build_blink_d13_firmware, ARDUINO_EXAMPLES};
use loader::{load_firmware_bytes, parse_intel_hex, FirmwareImage};
use peripherals::{ATMEGA328P_CLOCK_HZ, UNO_DIGITAL_PIN_COUNT};

/// ATmega328P Brown-Out Detection threshold on Arduino Uno R3 (`efuse = 0xFD`, BODLEVEL = 2.7 V typ).
pub const UNO_BOD_VOLTS: f64 = 2.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnoRunMode {
    Running,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnoPowerSource {
    Unpowered,
    Usb5V,
    VinRegulator,
    External5V,
    Brownout,
    FaultOvervoltage,
    FaultReversePolarity,
}

impl UnoPowerSource {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unpowered => "UNPOWERED",
            Self::Usb5V => "USB 5V",
            Self::VinRegulator => "VIN LDO",
            Self::External5V => "EXT 5V",
            Self::Brownout => "BROWNOUT",
            Self::FaultOvervoltage => "OVERVOLT",
            Self::FaultReversePolarity => "REV POL",
        }
    }

    pub const fn is_valid_operating(self) -> bool {
        matches!(self, Self::Usb5V | Self::VinRegulator | Self::External5V)
    }

    pub const fn is_fault(self) -> bool {
        matches!(self, Self::FaultOvervoltage | Self::FaultReversePolarity)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnoPinSnapshot {
    pub driver: McuGpioDriver,
    pub pwm_duty: Option<f64>,
    pub net_volts: f64,
    pub current_ma: f64,
    pub overcurrent: bool,
    pub overvoltage: bool,
}

impl Default for UnoPinSnapshot {
    fn default() -> Self {
        Self {
            driver: McuGpioDriver::HighZ,
            pwm_duty: None,
            net_volts: 0.0,
            current_ma: 0.0,
            overcurrent: false,
            overvoltage: false,
        }
    }
}

/// Electrical interface snapshot passed between `TransientEngine` (holding real AVR VM state)
/// and `solve_mna_nonlinear` (which stamps Thevenin drivers into the MNA matrix).
#[derive(Debug, Clone, PartialEq)]
pub struct UnoElectricalSnapshot {
    pub power_source: UnoPowerSource,
    pub drivers: [McuGpioDriver; UNO_DIGITAL_PIN_COUNT],
    pub pwm_duties: [Option<f64>; UNO_DIGITAL_PIN_COUNT],
    pub active_firmware: bool,
    pub in_reset: bool,
}

impl Default for UnoElectricalSnapshot {
    fn default() -> Self {
        Self {
            power_source: UnoPowerSource::Unpowered,
            drivers: [McuGpioDriver::HighZ; UNO_DIGITAL_PIN_COUNT],
            pwm_duties: [None; UNO_DIGITAL_PIN_COUNT],
            active_firmware: false,
            in_reset: true,
        }
    }
}

/// Complete Arduino Uno R3 runtime state per placed Uno component instance.
#[derive(Debug, Clone)]
pub struct UnoR3Runtime {
    pub cpu: Atmega328pCpu,
    pub run_mode: UnoRunMode,
    pub vcc_volts: f64,
    pub v_3v3_volts: f64,
    pub v_in_volts: f64,
    pub v_usb_volts: f64,
    pub power_source: UnoPowerSource,
    pub usb_polyfuse_tripped: bool,
    pub board_current_ma: f64,
    pub in_hardware_reset: bool,
    pub l_led_on: bool,
    pub total_pin_current_ma: f64,
    pub pin_snapshots: [UnoPinSnapshot; UNO_DIGITAL_PIN_COUNT],
    pub serial_console: String,
    pub sketch_source: String,
    pub firmware_hex: String,
    pub selected_example_id: &'static str,
    frac_cycles: f64,
}

impl Default for UnoR3Runtime {
    fn default() -> Self {
        Self::with_default_blink()
    }
}

impl UnoR3Runtime {
    pub fn new_blank() -> Self {
        Self {
            cpu: Atmega328pCpu::new(),
            run_mode: UnoRunMode::Running,
            vcc_volts: 0.0,
            v_3v3_volts: 0.0,
            v_in_volts: 0.0,
            v_usb_volts: 0.0,
            power_source: UnoPowerSource::Unpowered,
            usb_polyfuse_tripped: false,
            board_current_ma: 0.0,
            in_hardware_reset: true,
            l_led_on: false,
            total_pin_current_ma: 0.0,
            pin_snapshots: [UnoPinSnapshot::default(); UNO_DIGITAL_PIN_COUNT],
            serial_console: String::new(),
            sketch_source: ARDUINO_EXAMPLES[0].cpp_source.to_string(),
            firmware_hex: String::new(),
            selected_example_id: ARDUINO_EXAMPLES[0].id,
            frac_cycles: 0.0,
        }
    }

    pub fn with_default_blink() -> Self {
        let mut rt = Self::new_blank();
        let img = build_blink_d13_firmware();
        rt.firmware_hex = img.to_intel_hex();
        rt.cpu.load_firmware(&img);
        rt
    }

    pub fn load_example(&mut self, example_id: &str) -> bool {
        if let Some(ex) = ARDUINO_EXAMPLES.iter().find(|e| e.id == example_id) {
            let img = (ex.hex_builder)();
            self.selected_example_id = ex.id;
            self.sketch_source = ex.cpp_source.to_string();
            self.firmware_hex = img.to_intel_hex();
            self.cpu.load_firmware(&img);
            self.serial_console.clear();
            self.frac_cycles = 0.0;
            self.run_mode = UnoRunMode::Running;
            true
        } else {
            false
        }
    }

    pub fn load_firmware(&mut self, img: &FirmwareImage, cpp_source: Option<String>) {
        self.firmware_hex = img.to_intel_hex();
        if let Some(src) = cpp_source {
            self.sketch_source = src;
        }
        self.cpu.load_firmware(img);
        self.serial_console.clear();
        self.frac_cycles = 0.0;
        self.run_mode = UnoRunMode::Running;
    }

    pub fn load_firmware_bytes(&mut self, raw: &[u8], label: &str) -> Result<usize, String> {
        let img = load_firmware_bytes(raw, label)?;
        let words = img.programmed_words;
        self.load_firmware(&img, None);
        Ok(words)
    }

    pub fn load_hex_str(&mut self, hex_str: &str, label: &str) -> Result<usize, String> {
        let img = parse_intel_hex(hex_str, label)?;
        let words = img.programmed_words;
        self.load_firmware(&img, None);
        Ok(words)
    }

    pub fn electrical_snapshot(&self) -> UnoElectricalSnapshot {
        let mut drivers = [McuGpioDriver::HighZ; UNO_DIGITAL_PIN_COUNT];
        let mut pwm_duties = [None; UNO_DIGITAL_PIN_COUNT];
        let active = self.cpu.firmware_words > 0
            && self.run_mode != UnoRunMode::Stopped
            && !self.in_hardware_reset
            && self.vcc_volts >= UNO_BOD_VOLTS
            && self.vcc_volts <= 6.0
            && self.power_source.is_valid_operating();

        if active {
            for pin in 0..UNO_DIGITAL_PIN_COUNT {
                drivers[pin] = self.cpu.peripherals.pin_driver(pin);
                pwm_duties[pin] = self.cpu.peripherals.pwm_duty(pin);
            }
        }

        UnoElectricalSnapshot {
            power_source: self.power_source,
            drivers,
            pwm_duties,
            active_firmware: active,
            in_reset: self.in_hardware_reset,
        }
    }

    pub fn step_firmware(
        &mut self,
        dt_sec: f64,
        vcc_volts: f64,
        in_reset: bool,
        power_source: UnoPowerSource,
    ) {
        self.vcc_volts = vcc_volts;
        self.power_source = power_source;
        self.cpu.peripherals.vcc_volts = vcc_volts;
        self.in_hardware_reset = in_reset
            || power_source.is_fault()
            || !power_source.is_valid_operating()
            || vcc_volts < UNO_BOD_VOLTS;

        if self.run_mode == UnoRunMode::Stopped || self.in_hardware_reset {
            self.cpu.reset();
            self.frac_cycles = 0.0;
            return;
        }
        if self.run_mode == UnoRunMode::Paused {
            return;
        }

        self.cpu.peripherals.refresh_input_latches();
        let exact_cycles = dt_sec.max(0.0) * (ATMEGA328P_CLOCK_HZ as f64) + self.frac_cycles;
        let whole_cycles = exact_cycles.floor() as u64;
        self.frac_cycles = exact_cycles - (whole_cycles as f64);

        if whole_cycles > 0 {
            self.cpu.run_cycles(whole_cycles);
        }
        let tx = self.cpu.peripherals.drain_serial_tx();
        if !tx.is_empty() {
            self.serial_console.push_str(&tx);
            if self.serial_console.len() > 8192 {
                let keep_from = self.serial_console.len() - 6000;
                self.serial_console = self.serial_console[keep_from..].to_string();
            }
        }
    }

    /// Updates post-solve electrical pin voltages, currents, over-limit flags, and onboard L LED state.
    #[allow(clippy::too_many_arguments)]
    pub fn record_electrical_feedback(
        &mut self,
        v_gnd: f64,
        v_5v: f64,
        v_3v3: f64,
        v_in: f64,
        v_usb: f64,
        v_aref: f64,
        in_reset: bool,
        power_source: UnoPowerSource,
        usb_polyfuse_tripped: bool,
        board_current_ma: f64,
        pin_voltages: &[f64; UNO_DIGITAL_PIN_COUNT],
    ) {
        self.vcc_volts = v_5v - v_gnd;
        self.v_3v3_volts = (v_3v3 - v_gnd).max(0.0);
        self.v_in_volts = v_in - v_gnd;
        self.v_usb_volts = v_usb - v_gnd;
        self.power_source = power_source;
        self.usb_polyfuse_tripped = usb_polyfuse_tripped;
        self.board_current_ma = board_current_ma;
        self.in_hardware_reset = in_reset;
        self.cpu.peripherals.vcc_volts = self.vcc_volts.max(0.0);
        self.cpu.peripherals.sampled_aref_v = (v_aref - v_gnd).max(0.0);

        if in_reset {
            self.cpu.reset();
            self.frac_cycles = 0.0;
        }

        let mcu_active = !in_reset
            && self.run_mode != UnoRunMode::Stopped
            && self.vcc_volts >= UNO_BOD_VOLTS
            && power_source.is_valid_operating();

        let mut total_ma = 0.0_f64;
        for pin in 0..UNO_DIGITAL_PIN_COUNT {
            let v_rel = pin_voltages[pin] - v_gnd;
            self.cpu.peripherals.sample_pin_voltage(pin, v_rel);
            let drv = if mcu_active {
                self.cpu.peripherals.pin_driver(pin)
            } else {
                McuGpioDriver::HighZ
            };
            let current_ma = match drv {
                McuGpioDriver::HighZ => 0.0,
                McuGpioDriver::PushPull { target_volts, r_out_ohms } => {
                    let tgt = if target_volts > 0.1 { self.vcc_volts.max(0.0) } else { 0.0 };
                    ((tgt - v_rel) / r_out_ohms.max(1.0)) * 1000.0
                }
                McuGpioDriver::PullUp { r_pull_ohms, .. } => {
                    ((self.vcc_volts.max(0.0) - v_rel) / r_pull_ohms.max(1.0)) * 1000.0
                }
                McuGpioDriver::PullDown { r_pull_ohms } => (-v_rel / r_pull_ohms.max(1.0)) * 1000.0,
            };
            total_ma += current_ma.abs();
            let overcurrent = current_ma.abs() > 40.0;
            let overvoltage = if self.vcc_volts >= 0.5 {
                v_rel > self.vcc_volts + 0.5 || v_rel < -0.5
            } else {
                v_rel > 0.5 || v_rel < -0.5
            };
            self.pin_snapshots[pin] = UnoPinSnapshot {
                driver: drv,
                pwm_duty: if mcu_active {
                    self.cpu.peripherals.pwm_duty(pin)
                } else {
                    None
                },
                net_volts: v_rel,
                current_ma,
                overcurrent,
                overvoltage,
            };
        }

        // Onboard D13 L LED illuminates proportionally above green LED knee (~2.2V on D13).
        let d13_v = pin_voltages[13] - v_gnd;
        self.l_led_on = !power_source.is_fault() && self.vcc_volts >= 1.8 && d13_v >= 2.2;
        self.total_pin_current_ma = total_ma;
        self.cpu.peripherals.refresh_input_latches();
    }

    pub fn pin_label(pin_index: usize) -> &'static str {
        match pin_index {
            0 => "D0/RX",
            1 => "D1/TX",
            2 => "D2",
            3 => "D3~",
            4 => "D4",
            5 => "D5~",
            6 => "D6~",
            7 => "D7",
            8 => "D8",
            9 => "D9~",
            10 => "D10~",
            11 => "D11~",
            12 => "D12",
            13 => "D13",
            14 => "A0",
            15 => "A1",
            16 => "A2",
            17 => "A3",
            18 => "A4",
            19 => "A5",
            _ => "?",
        }
    }
}

impl McuFirmwareRuntime for UnoR3Runtime {
    fn hardware_profile(&self) -> &'static McuHardwareProfile {
        &REF_MCUS[0]
    }

    fn reset(&mut self) {
        self.cpu.reset();
        self.frac_cycles = 0.0;
    }

    fn step_time(&mut self, dt_sec: f64, vcc_volts: f64) {
        self.step_firmware(dt_sec, vcc_volts, self.in_hardware_reset, self.power_source);
    }

    fn sample_pin_voltage(&mut self, pin_index: u16, volts: f64) {
        self.cpu.peripherals.sample_pin_voltage(pin_index as usize, volts);
    }

    fn pin_driver(&self, pin_index: u16) -> McuGpioDriver {
        if self.in_hardware_reset
            || self.run_mode == UnoRunMode::Stopped
            || self.cpu.firmware_words == 0
            || self.vcc_volts < UNO_BOD_VOLTS
            || !self.power_source.is_valid_operating()
        {
            McuGpioDriver::HighZ
        } else {
            self.cpu.peripherals.pin_driver(pin_index as usize)
        }
    }

    fn pwm_duty(&self, pin_index: u16) -> Option<f64> {
        self.cpu.peripherals.pwm_duty(pin_index as usize)
    }

    fn drain_serial_tx(&mut self) -> String {
        let tx = self.cpu.peripherals.drain_serial_tx();
        if !tx.is_empty() {
            self.serial_console.push_str(&tx);
        }
        tx
    }

    fn push_serial_rx(&mut self, bytes: &[u8]) {
        self.cpu.peripherals.push_serial_rx(bytes);
    }
}

pub type UnoRuntimeMap = BTreeMap<u32, UnoR3Runtime>;
