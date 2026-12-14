use crate::core::datasheet::{derated_max_power_watts, ThermalRatings, DEFAULT_AMBIENT_TEMP_C};
use crate::core::geometry::PinId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComponentCategory {
    Breadboards,
    Power,
    Passive,
    Semiconductors,
    Switches,
    Instruments,
    AcTransformers,
    OpAmps,
    DigitalLogic,
    SensorsActuators,
    Microcontrollers,
}

impl ComponentCategory {
    pub const ALL: [Self; 11] = [
        Self::Breadboards,
        Self::Power,
        Self::Passive,
        Self::Semiconductors,
        Self::Switches,
        Self::Instruments,
        Self::AcTransformers,
        Self::OpAmps,
        Self::DigitalLogic,
        Self::SensorsActuators,
        Self::Microcontrollers,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Breadboards => "Breadboards",
            Self::Power => "Power & Ground",
            Self::Passive => "Basic & Passive",
            Self::Semiconductors => "Semiconductors",
            Self::Switches => "Switches & Inputs",
            Self::Instruments => "Instruments",
            Self::AcTransformers => "AC & Transformers",
            Self::OpAmps => "Op-Amps & Analog IC",
            Self::DigitalLogic => "Digital Logic & IC",
            Self::SensorsActuators => "Sensors & Motors",
            Self::Microcontrollers => "Microcontrollers",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogicFamily {
    Cmos5V,
    Cmos3V3,
    Ttl5V,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PinDomain {
    Power,
    Ground,
    Analog,
    Digital(LogicFamily),
    MechanicalProxy,
}

impl PinDomain {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Power => "Power",
            Self::Ground => "Ground",
            Self::Analog => "Analog",
            Self::Digital(LogicFamily::Cmos5V) => "CMOS 5V",
            Self::Digital(LogicFamily::Cmos3V3) => "CMOS 3.3V",
            Self::Digital(LogicFamily::Ttl5V) => "TTL 5V",
            Self::MechanicalProxy => "Mech/Env",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParamUnit {
    Ohms,
    Volts,
    Amps,
    Farads,
    Henries,
    Hertz,
    Watts,
    Ratio,
    Percent,
    Boolean,
    MHz,
    Rpm,
}

impl ParamUnit {
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Ohms => "Ohm",
            Self::Volts => "V",
            Self::Amps => "A",
            Self::Farads => "F",
            Self::Henries => "H",
            Self::Hertz => "Hz",
            Self::Watts => "W",
            Self::Ratio => "x",
            Self::Percent => "%",
            Self::Boolean => "",
            Self::MHz => "MHz",
            Self::Rpm => "RPM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: ParamUnit,
    pub default_value: f64,
    pub min_value: f64,
    pub max_value: f64,
}

/// Validates that a numeric parameter value is finite and within the declared `[min_value, max_value]` range.
pub fn validate_param_value(spec: &ParamSpec, value: f64) -> Result<f64, String> {
    if !value.is_finite() {
        return Err(format!(
            "Invalid {} ({}): value must be a finite number.",
            spec.label, spec.key
        ));
    }
    if value < spec.min_value || value > spec.max_value {
        return Err(format!(
            "Invalid {} ({}): {} is outside valid range [{} .. {}].",
            spec.label,
            spec.key,
            format_engineering(value, spec.unit),
            format_engineering(spec.min_value, spec.unit),
            format_engineering(spec.max_value, spec.unit),
        ));
    }
    Ok(value)
}

pub fn format_engineering(value: f64, unit: ParamUnit) -> String {
    match unit {
        ParamUnit::Boolean => {
            if value >= 0.5 {
                "Closed / On".to_string()
            } else {
                "Open / Off".to_string()
            }
        }
        ParamUnit::Percent => format!("{value:.0}%"),
        ParamUnit::Ratio => format!("{value:.2}:1"),
        ParamUnit::MHz => format!("{value:.1} MHz"),
        ParamUnit::Rpm => format!("{value:.0} RPM"),
        _ => {
            let abs = value.abs();
            let (scaled, prefix) = if abs == 0.0 {
                (0.0, "")
            } else if abs >= 1e9 {
                (value / 1e9, "G")
            } else if abs >= 1e6 {
                (value / 1e6, "M")
            } else if abs >= 1e3 {
                (value / 1e3, "k")
            } else if abs >= 1.0 {
                (value, "")
            } else if abs >= 1e-3 {
                (value * 1e3, "m")
            } else if abs >= 1e-6 {
                (value * 1e6, "u")
            } else if abs >= 1e-9 {
                (value * 1e9, "n")
            } else {
                (value * 1e12, "p")
            };
            let suffix = unit.symbol();
            if prefix.is_empty() && suffix.is_empty() {
                format!("{scaled:.2}")
            } else {
                format!("{scaled:.2} {prefix}{suffix}")
            }
        }
    }
}

/// Parses human engineering notation such as "4.7k", "220uF", "10 nF", "9V", "1.5MΩ", "500mA".
pub fn parse_engineering(raw: &str, unit: ParamUnit) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if matches!(unit, ParamUnit::Boolean) {
        let low = trimmed.to_ascii_lowercase();
        return match low.as_str() {
            "1" | "on" | "closed" | "true" | "yes" => Some(1.0),
            "0" | "off" | "open" | "false" | "no" => Some(0.0),
            _ => None,
        };
    }

    let cleaned = trimmed
        .replace('Ω', "")
        .replace('μ', "u")
        .replace('µ', "u")
        .replace("ohm", "")
        .replace("Ohm", "")
        .replace("OHM", "")
        .replace("Hz", "")
        .replace("hz", "")
        .replace("MHz", "M")
        .replace("RPM", "")
        .replace("rpm", "")
        .replace([' ', ',', '%'], "");

    // Strip trailing base unit letter (V, A, F, H, W) if present after optional SI prefix.
    let mut s = cleaned.as_str();
    if let Some(last) = s.chars().last() {
        if matches!(last, 'V' | 'v' | 'A' | 'a' | 'F' | 'f' | 'H' | 'h' | 'W' | 'w') {
            s = &s[..s.len() - last.len_utf8()];
        }
    }

    if s.is_empty() {
        return None;
    }

    let mut mult = 1.0_f64;
    let num_str = match s.chars().last() {
        Some('p') => {
            mult = 1e-12;
            &s[..s.len() - 1]
        }
        Some('n') => {
            mult = 1e-9;
            &s[..s.len() - 1]
        }
        Some('u') => {
            mult = 1e-6;
            &s[..s.len() - 1]
        }
        Some('m') => {
            mult = 1e-3;
            &s[..s.len() - 1]
        }
        Some('k' | 'K') => {
            mult = 1e3;
            &s[..s.len() - 1]
        }
        Some('M') => {
            mult = 1e6;
            &s[..s.len() - 1]
        }
        Some('G') => {
            mult = 1e9;
            &s[..s.len() - 1]
        }
        _ => s,
    };

    let base: f64 = num_str.parse().ok()?;
    if !base.is_finite() {
        return None;
    }
    Some(base * mult)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedColor {
    Red,
    Green,
    Yellow,
    Blue,
}

impl LedColor {
    pub const fn rgba(self) -> (u8, u8, u8) {
        match self {
            Self::Red => (255, 58, 58),
            Self::Green => (52, 232, 118),
            Self::Yellow => (252, 204, 48),
            Self::Blue => (64, 156, 255),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateKind {
    Not,
    And,
    Or,
    Nand,
    Nor,
    Xor,
    DFlipFlop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransducerKind {
    Photoresistor,
    Thermistor,
    ServoActuator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimSupportLevel {
    Full,
    Simplified,
    Unsupported,
}

impl SimSupportLevel {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Full => "Supported (Validated)",
            Self::Simplified => "Simplified Model",
            Self::Unsupported => "Unsupported (Preview Only)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinearRegulatorModel {
    Lm7805,
    Lm317,
    Ams1117_3v3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SwitchingRegulatorModel {
    Lm2596Adj,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElectricalModelKind {
    BreadboardPlaceholder,
    GroundRef,
    DcVoltageSource,
    BenchPowerSupply,
    Battery,
    AcVoltageSource,
    VoltageRegulator(LinearRegulatorModel),
    SwitchingRegulator(SwitchingRegulatorModel),
    Resistor,
    Potentiometer,
    Capacitor { polarized: bool },
    Inductor,
    Transformer,
    Diode,
    SchottkyDiode,
    ZenerDiode,
    Led(LedColor),
    Bjt { is_npn: bool },
    Mosfet { is_n_channel: bool },
    OpAmp,
    Switch { momentary: bool },
    SpdtSwitch,
    DipSwitch4,
    Voltmeter,
    Ammeter,
    Multimeter,
    OscilloscopeProbe,
    DigitalGate(GateKind),
    SensorActuator(TransducerKind),
    DcMotor,
    Timer555,
    Microcontroller,
    ArduinoUnoR3,
}

impl ElectricalModelKind {
    pub const fn support_level(self) -> SimSupportLevel {
        match self {
            Self::GroundRef
            | Self::DcVoltageSource
            | Self::BenchPowerSupply
            | Self::Battery
            | Self::AcVoltageSource
            | Self::VoltageRegulator(_)
            | Self::Resistor
            | Self::Potentiometer
            | Self::Diode
            | Self::SchottkyDiode
            | Self::ZenerDiode
            | Self::Led(_)
            | Self::Bjt { .. }
            | Self::Mosfet { .. }
            | Self::Switch { .. }
            | Self::SpdtSwitch
            | Self::DipSwitch4
            | Self::Voltmeter
            | Self::Ammeter
            | Self::Multimeter
            | Self::OscilloscopeProbe
            | Self::ArduinoUnoR3 => SimSupportLevel::Full,

            Self::Capacitor { .. }
            | Self::Inductor
            | Self::Transformer
            | Self::SwitchingRegulator(_)
            | Self::OpAmp
            | Self::DigitalGate(_)
            | Self::SensorActuator(TransducerKind::Photoresistor)
            | Self::DcMotor
            | Self::Timer555 => SimSupportLevel::Simplified,

            Self::BreadboardPlaceholder
            | Self::SensorActuator(_)
            | Self::Microcontroller => SimSupportLevel::Unsupported,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElectricalPinSpec {
    pub pin_id: PinId,
    pub role: &'static str,
    pub domain: PinDomain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectricalSpec {
    pub model: ElectricalModelKind,
    pub pins: &'static [ElectricalPinSpec],
    pub params: &'static [ParamSpec],
    pub max_power_watts: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StressMetric {
    Power,
    Current,
    Voltage,
}

impl StressMetric {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Power => "Power",
            Self::Current => "Current",
            Self::Voltage => "Voltage",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StressLevel {
    Safe,
    HighStress,
    Overloaded,
    Damaged,
}

impl StressLevel {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Safe => "Safe",
            Self::HighStress => "High Stress",
            Self::Overloaded => "Overloaded",
            Self::Damaged => "Damaged",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComponentRatings {
    pub primary_metric: StressMetric,
    pub max_voltage: Option<f64>,
    pub max_current: Option<f64>,
    pub max_power_watts: Option<f64>,
    pub allow_reverse_polarity: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComponentStress {
    pub metric: StressMetric,
    pub operating_value: f64,
    pub rated_max: f64,
    pub utilization: f64,
    pub level: StressLevel,
    pub reverse_polarity: bool,
    pub summary_label: String,
    pub percent_label: String,
}

pub fn size_scale_bounds(model: ElectricalModelKind, pin_count: usize) -> Option<(f32, f32)> {
    match model {
        ElectricalModelKind::BreadboardPlaceholder
        | ElectricalModelKind::GroundRef
        | ElectricalModelKind::BenchPowerSupply
        | ElectricalModelKind::ArduinoUnoR3 => None,
        _ if pin_count <= 2 => Some((0.5, 2.0)),
        _ => Some((1.0, 2.0)),
    }
}

pub fn clamp_size_scale(model: ElectricalModelKind, pin_count: usize, scale: f32) -> f32 {
    let Some((min_s, max_s)) = size_scale_bounds(model, pin_count) else {
        return 1.0;
    };
    if !scale.is_finite() {
        return 1.0;
    }
    let stepped = (scale * 4.0).round() / 4.0;
    stepped.clamp(min_s, max_s)
}

fn find_param(params: &[(&str, f64)], key: &str) -> Option<f64> {
    params.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

pub fn component_ratings(
    model: ElectricalModelKind,
    params: &[(&str, f64)],
    def_max_power: Option<f64>,
) -> Option<ComponentRatings> {
    match model {
        ElectricalModelKind::BreadboardPlaceholder
        | ElectricalModelKind::GroundRef
        | ElectricalModelKind::Voltmeter
        | ElectricalModelKind::Ammeter
        | ElectricalModelKind::Multimeter
        | ElectricalModelKind::OscilloscopeProbe
        | ElectricalModelKind::Microcontroller
        | ElectricalModelKind::SensorActuator(TransducerKind::Thermistor)
        | ElectricalModelKind::SensorActuator(TransducerKind::ServoActuator) => None,

        ElectricalModelKind::ArduinoUnoR3 => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: Some(20.0), // Arduino Uno R3 VIN Abs Max
            max_current: Some(0.20), // ATmega328P Vcc/GND absolute max 200 mA
            max_power_watts: Some(def_max_power.unwrap_or(0.5)),
            allow_reverse_polarity: false,
        }),

        ElectricalModelKind::Resistor => Some(ComponentRatings {
            primary_metric: StressMetric::Power,
            max_voltage: Some(250.0),
            max_current: None,
            max_power_watts: Some(
                find_param(params, "power_rating")
                    .or(def_max_power)
                    .unwrap_or(0.25)
                    .max(0.01),
            ),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::Potentiometer => Some(ComponentRatings {
            primary_metric: StressMetric::Power,
            max_voltage: Some(200.0),
            max_current: None,
            max_power_watts: Some(def_max_power.unwrap_or(0.5).max(0.05)),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::Capacitor { polarized } => {
            let v_max = find_param(params, "v_rating")
                .unwrap_or(if polarized { 25.0 } else { 50.0 })
                .max(1.0);
            Some(ComponentRatings {
                primary_metric: StressMetric::Voltage,
                max_voltage: Some(v_max),
                max_current: Some(2.0),
                max_power_watts: None,
                allow_reverse_polarity: !polarized,
            })
        }
        ElectricalModelKind::Inductor => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: Some(120.0),
            max_current: Some(1.5),
            max_power_watts: Some(1.0),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::Transformer => Some(ComponentRatings {
            primary_metric: StressMetric::Power,
            max_voltage: Some(250.0),
            max_current: Some(2.0),
            max_power_watts: Some(def_max_power.unwrap_or(15.0)),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::Led(_) => {
            let i_nom = find_param(params, "i_nom").unwrap_or(0.02).max(0.001);
            Some(ComponentRatings {
                primary_metric: StressMetric::Current,
                max_voltage: Some(5.0),
                max_current: Some(i_nom * 1.5),
                max_power_watts: Some(def_max_power.unwrap_or(0.1)),
                allow_reverse_polarity: false,
            })
        }
        ElectricalModelKind::Diode => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: Some(75.0),
            max_current: Some(0.3),
            max_power_watts: Some(def_max_power.unwrap_or(0.5)),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::SchottkyDiode => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: Some(40.0), // 1N5822 V_RRM = 40 V
            max_current: Some(3.0),  // 1N5822 I_F(AV) = 3.0 A
            max_power_watts: Some(def_max_power.unwrap_or(2.2)),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::ZenerDiode => Some(ComponentRatings {
            primary_metric: StressMetric::Power,
            max_voltage: Some(find_param(params, "v_zener").unwrap_or(5.1) + 5.0),
            max_current: Some(0.15),
            max_power_watts: Some(def_max_power.unwrap_or(0.5)),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::Bjt { is_npn } => Some(ComponentRatings {
            primary_metric: StressMetric::Power,
            max_voltage: Some(40.0),
            max_current: Some(if is_npn { 0.6 } else { 0.2 }),
            max_power_watts: Some(def_max_power.unwrap_or(0.625)),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::Mosfet { .. } => Some(ComponentRatings {
            primary_metric: StressMetric::Power,
            max_voltage: Some(60.0),
            max_current: Some(5.0),
            max_power_watts: Some(def_max_power.unwrap_or(2.0)),
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::Battery => {
            let i_lim = find_param(params, "i_limit").unwrap_or(0.5).max(0.01);
            Some(ComponentRatings {
                primary_metric: StressMetric::Current,
                max_voltage: None,
                max_current: Some(i_lim),
                max_power_watts: None,
                allow_reverse_polarity: true,
            })
        }
        ElectricalModelKind::DcVoltageSource | ElectricalModelKind::BenchPowerSupply => {
            let i_lim = find_param(params, "i_limit").unwrap_or(1.0).max(0.01);
            Some(ComponentRatings {
                primary_metric: StressMetric::Current,
                max_voltage: None,
                max_current: Some(i_lim),
                max_power_watts: None,
                allow_reverse_polarity: true,
            })
        }
        ElectricalModelKind::AcVoltageSource => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: None,
            max_current: Some(1.0),
            max_power_watts: None,
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::VoltageRegulator(reg) => match reg {
            LinearRegulatorModel::Lm7805 => Some(ComponentRatings {
                primary_metric: StressMetric::Power,
                max_voltage: Some(35.0), // Abs Max Vin (TI LM7805CT SNOSBT0)
                max_current: Some(1.5),
                max_power_watts: Some(def_max_power.unwrap_or(5.23)),
                allow_reverse_polarity: false,
            }),
            LinearRegulatorModel::Lm317 => Some(ComponentRatings {
                primary_metric: StressMetric::Power,
                max_voltage: Some(40.0), // Abs Max Vin - Vout diff (TI LM317T SLVS044)
                max_current: Some(1.5),
                max_power_watts: Some(def_max_power.unwrap_or(4.25)),
                allow_reverse_polarity: false,
            }),
            LinearRegulatorModel::Ams1117_3v3 => Some(ComponentRatings {
                primary_metric: StressMetric::Power,
                max_voltage: Some(15.0), // Abs Max Vin (AMS1117-3.3 datasheet)
                max_current: Some(1.0),
                max_power_watts: Some(def_max_power.unwrap_or(1.11)),
                allow_reverse_polarity: false,
            }),
        },
        ElectricalModelKind::SwitchingRegulator(reg) => match reg {
            SwitchingRegulatorModel::Lm2596Adj => Some(ComponentRatings {
                primary_metric: StressMetric::Power,
                max_voltage: Some(45.0), // Abs Max Vin (TI LM2596 SNVS124)
                max_current: Some(3.0),  // Rated continuous output current (4.5A typ peak switch limit)
                max_power_watts: Some(def_max_power.unwrap_or(2.5)), // TO-220-5 R_theta_JA = 50 C/W (150C - 25C)
                allow_reverse_polarity: false,
            }),
        },
        ElectricalModelKind::Switch { momentary: false } => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: Some(30.0),
            max_current: Some(2.0),
            max_power_watts: None,
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::Switch { momentary: true } => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: Some(24.0),
            max_current: Some(0.05),
            max_power_watts: None,
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::SpdtSwitch => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: Some(30.0),
            max_current: Some(0.3),
            max_power_watts: None,
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::DipSwitch4 => Some(ComponentRatings {
            primary_metric: StressMetric::Current,
            max_voltage: Some(24.0),
            max_current: Some(0.1),
            max_power_watts: None,
            allow_reverse_polarity: true,
        }),
        ElectricalModelKind::DcMotor => {
            let v_nom = find_param(params, "v_nominal").unwrap_or(6.0).max(1.0);
            Some(ComponentRatings {
                primary_metric: StressMetric::Power,
                max_voltage: Some(v_nom * 1.5),
                max_current: Some(2.5),
                max_power_watts: Some(def_max_power.unwrap_or(12.0)),
                allow_reverse_polarity: true,
            })
        }
        ElectricalModelKind::OpAmp | ElectricalModelKind::Timer555 => Some(ComponentRatings {
            primary_metric: StressMetric::Voltage,
            max_voltage: Some(18.0),
            max_current: Some(0.2),
            max_power_watts: Some(0.5),
            allow_reverse_polarity: false,
        }),
        ElectricalModelKind::DigitalGate(_) => Some(ComponentRatings {
            primary_metric: StressMetric::Voltage,
            max_voltage: Some(6.0),
            max_current: Some(0.05),
            max_power_watts: Some(0.25),
            allow_reverse_polarity: false,
        }),
        ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor) => Some(ComponentRatings {
            primary_metric: StressMetric::Power,
            max_voltage: Some(100.0),
            max_current: None,
            max_power_watts: Some(def_max_power.unwrap_or(0.1)),
            allow_reverse_polarity: true,
        }),
    }
}

pub fn format_stress_pair(op: f64, max_v: f64, metric: StressMetric) -> String {
    let unit = match metric {
        StressMetric::Power => ParamUnit::Watts,
        StressMetric::Current => ParamUnit::Amps,
        StressMetric::Voltage => ParamUnit::Volts,
    };
    format!(
        "{} / {}",
        format_engineering(op, unit),
        format_engineering(max_v, unit)
    )
}

/// Adjusts nominal thermal ratings for parameterized power envelopes (e.g. 5W power resistors vs 0.25W CFR25).
pub fn effective_thermal_ratings(
    model: ElectricalModelKind,
    params: &[(&str, f64)],
    def_max_power: Option<f64>,
    thermal: &ThermalRatings,
) -> ThermalRatings {
    let mut eff = *thermal;
    if matches!(model, ElectricalModelKind::Resistor) {
        let base_p = def_max_power.unwrap_or(0.25).max(0.05);
        let p_rating = find_param(params, "power_rating")
            .unwrap_or(base_p)
            .max(0.05);
        let scale = p_rating / base_p;
        if let Some(r_th) = eff.r_theta_ja_c_per_w {
            eff.r_theta_ja_c_per_w = Some((r_th / scale).clamp(2.0, 1000.0));
        }
        if let Some(c_th) = eff.c_th_j_per_c {
            eff.c_th_j_per_c = Some((c_th * scale).clamp(0.002, 10.0));
        }
    }
    eff
}

#[allow(clippy::too_many_arguments)]
pub fn compute_component_stress(
    model: ElectricalModelKind,
    params: &[(&str, f64)],
    def_max_power: Option<f64>,
    voltage_drop: f64,
    current_amps: f64,
    power_watts: f64,
    damage: f64,
    damaged: bool,
) -> Option<ComponentStress> {
    compute_component_stress_thermal(
        model,
        params,
        def_max_power,
        voltage_drop,
        current_amps,
        power_watts,
        damage,
        damaged,
        DEFAULT_AMBIENT_TEMP_C,
        DEFAULT_AMBIENT_TEMP_C,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn compute_component_stress_thermal(
    model: ElectricalModelKind,
    params: &[(&str, f64)],
    def_max_power: Option<f64>,
    voltage_drop: f64,
    current_amps: f64,
    power_watts: f64,
    damage: f64,
    damaged: bool,
    temp_c: f64,
    ambient_temp_c: f64,
    thermal: Option<&ThermalRatings>,
) -> Option<ComponentStress> {
    let mut ratings = component_ratings(model, params, def_max_power)?;
    if !voltage_drop.is_finite() || !current_amps.is_finite() || !power_watts.is_finite() {
        return None;
    }

    let eff_thermal = thermal.map(|th| effective_thermal_ratings(model, params, def_max_power, th));
    if let (Some(p_nom), Some(ref th)) = (ratings.max_power_watts, eff_thermal.as_ref()) {
        ratings.max_power_watts = Some(derated_max_power_watts(p_nom, ambient_temp_c, th));
    }

    let op_v = voltage_drop.abs();
    let op_i = current_amps.abs();
    let op_p = power_watts.abs();

    let (primary_op, primary_max) = match ratings.primary_metric {
        StressMetric::Power => (op_p, ratings.max_power_watts.unwrap_or(0.25).max(1e-6)),
        StressMetric::Current => (op_i, ratings.max_current.unwrap_or(0.5).max(1e-6)),
        StressMetric::Voltage => (op_v, ratings.max_voltage.unwrap_or(15.0).max(1e-6)),
    };
    let primary_util = primary_op / primary_max;

    let v_util = ratings
        .max_voltage
        .filter(|m| *m > 0.0)
        .map_or(0.0, |m| match model {
            // Forward-conducting diode/LED drops only Vf normally; reverse voltage > 5V stresses LED.
            ElectricalModelKind::Led(_) => {
                if voltage_drop < 0.0 {
                    (-voltage_drop) / m
                } else {
                    0.0
                }
            }
            ElectricalModelKind::Diode | ElectricalModelKind::SchottkyDiode => {
                if voltage_drop < 0.0 {
                    (-voltage_drop) / m
                } else {
                    0.0
                }
            }
            ElectricalModelKind::ZenerDiode => 0.0,
            _ => op_v / m,
        });
    let i_util = ratings
        .max_current
        .filter(|m| *m > 0.0)
        .map_or(0.0, |m| op_i / m);
    let p_util = ratings
        .max_power_watts
        .filter(|m| *m > 0.0)
        .map_or(0.0, |m| op_p / m);

    let reverse_polarity = !ratings.allow_reverse_polarity && match model {
        ElectricalModelKind::Capacitor { polarized: true } => voltage_drop < -0.5,
        ElectricalModelKind::Led(_) => voltage_drop < -5.0,
        ElectricalModelKind::VoltageRegulator(_)
        | ElectricalModelKind::SwitchingRegulator(_) => voltage_drop < -0.7,
        _ => false,
    };
    let rev_util = if reverse_polarity {
        ((-voltage_drop) / 0.5).max(1.25)
    } else {
        0.0
    };

    let t_util = eff_thermal
        .as_ref()
        .and_then(|th| th.t_junction_max_c)
        .filter(|tj_max| tj_max.is_finite() && temp_c.is_finite())
        .map_or(0.0, |tj_max| {
            if temp_c >= tj_max {
                1.0 + ((temp_c - tj_max) / 25.0).max(0.05)
            } else if tj_max > ambient_temp_c {
                ((temp_c - ambient_temp_c) / (tj_max - ambient_temp_c)).clamp(0.0, 0.999)
            } else {
                0.0
            }
        });

    // Choose display metric: if primary is safe but secondary limit (e.g. voltage/reverse or power) tripped overload,
    // surface the limiting stress cleanly so the user sees why it overloaded.
    let (metric, op_val, max_val, max_util) = if p_util > primary_util && p_util > 1.0 {
        (
            StressMetric::Power,
            op_p,
            ratings.max_power_watts.unwrap_or(1.0),
            p_util.max(rev_util).max(t_util),
        )
    } else if v_util > primary_util && v_util > 1.0 {
        (
            StressMetric::Voltage,
            op_v,
            ratings.max_voltage.unwrap_or(5.0),
            v_util.max(rev_util).max(t_util),
        )
    } else if i_util > primary_util && i_util > 1.0 {
        (
            StressMetric::Current,
            op_i,
            ratings.max_current.unwrap_or(0.5),
            i_util.max(rev_util).max(t_util),
        )
    } else {
        (
            ratings.primary_metric,
            primary_op,
            primary_max,
            primary_util
                .max(v_util)
                .max(i_util)
                .max(p_util)
                .max(rev_util)
                .max(t_util),
        )
    };

    let level = if damaged || damage >= 1.0 {
        StressLevel::Damaged
    } else if max_util > 1.0 {
        StressLevel::Overloaded
    } else if max_util >= 0.75 {
        StressLevel::HighStress
    } else {
        StressLevel::Safe
    };

    let summary_label = if damaged {
        "FAILED (Open)".to_string()
    } else if reverse_polarity {
        format!("REV {:.1}V", voltage_drop.abs())
    } else {
        format_stress_pair(op_val, max_val, metric)
    };
    let pct = (max_util * 100.0).min(999.0);
    let percent_label = if damaged {
        "DAMAGED".to_string()
    } else {
        format!("{pct:.0}%")
    };

    Some(ComponentStress {
        metric,
        operating_value: op_val,
        rated_max: max_val,
        utilization: max_util,
        level,
        reverse_polarity,
        summary_label,
        percent_label,
    })
}

/// Identifies the positive (`+`) metal terminal pin for polarized components.
pub const fn is_positive_terminal(model: ElectricalModelKind, pin_id: PinId) -> bool {
    match model {
        ElectricalModelKind::Led(_)
        | ElectricalModelKind::Diode
        | ElectricalModelKind::SchottkyDiode
        | ElectricalModelKind::ZenerDiode
        | ElectricalModelKind::Capacitor { polarized: true }
        | ElectricalModelKind::DcMotor => pin_id.0 == 1,
        ElectricalModelKind::Battery
        | ElectricalModelKind::DcVoltageSource
        | ElectricalModelKind::BenchPowerSupply
        | ElectricalModelKind::Voltmeter
        | ElectricalModelKind::Ammeter
        | ElectricalModelKind::Multimeter
        | ElectricalModelKind::OscilloscopeProbe => pin_id.0 == 2,
        _ => false,
    }
}


