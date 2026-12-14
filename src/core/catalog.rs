use crate::core::coord::{CardinalDir, GridPos, GridSize};
use crate::core::datasheet::{
    make_datasheet, DatasheetSpec, ElectricalEnvelope, ModelFidelity, ThermalProvenance,
    ThermalRatings, ToleranceSpec,
};
use crate::core::electrical::{
    ComponentCategory, ElectricalModelKind, ElectricalPinSpec, ElectricalSpec, GateKind,
    LedColor, LinearRegulatorModel, LogicFamily, ParamSpec, ParamUnit, PinDomain,
    SwitchingRegulatorModel, TransducerKind,
};
use crate::core::geometry::{PhysicalFootprint, PinGeometry, PinId};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComponentDef {
    pub id: &'static str,
    pub name: &'static str,
    pub short_code: &'static str,
    pub category: ComponentCategory,
    pub description: &'static str,
    pub footprint: PhysicalFootprint,
    pub electrical: ElectricalSpec,
    pub datasheet: DatasheetSpec,
}

const PIN_1: PinId = PinId(1);
const PIN_2: PinId = PinId(2);
const PIN_3: PinId = PinId(3);
const PIN_4: PinId = PinId(4);
const PIN_5: PinId = PinId(5);
const PIN_6: PinId = PinId(6);
const PIN_7: PinId = PinId(7);
const PIN_8: PinId = PinId(8);
const PIN_9: PinId = PinId(9);
const PIN_10: PinId = PinId(10);
const PIN_11: PinId = PinId(11);
const PIN_12: PinId = PinId(12);
const PIN_13: PinId = PinId(13);
const PIN_14: PinId = PinId(14);
const PIN_15: PinId = PinId(15);
const PIN_16: PinId = PinId(16);
const PIN_17: PinId = PinId(17);
const PIN_18: PinId = PinId(18);
const PIN_19: PinId = PinId(19);
const PIN_20: PinId = PinId(20);
const PIN_21: PinId = PinId(21);
const PIN_22: PinId = PinId(22);
const PIN_23: PinId = PinId(23);
const PIN_24: PinId = PinId(24);
const PIN_25: PinId = PinId(25);
const PIN_26: PinId = PinId(26);
const PIN_27: PinId = PinId(27);
const PIN_28: PinId = PinId(28);
const PIN_29: PinId = PinId(29);

static ZERO_PINS: [PinGeometry; 0] = [];

static TWO_PIN_HORIZ: [PinGeometry; 2] = [
    PinGeometry {
        id: PIN_1,
        name: "A",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "B",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::East,
    },
];

static BATTERY_PINS: [PinGeometry; 2] = [
    PinGeometry {
        id: PIN_1,
        name: "-",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "+",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::East,
    },
];

static LED_PINS: [PinGeometry; 2] = [
    PinGeometry {
        id: PIN_1,
        name: "A+",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "K-",
        local_pos: GridPos::new(1, 0),
        exit_dir: CardinalDir::East,
    },
];

static DIODE_PINS: [PinGeometry; 2] = [
    PinGeometry {
        id: PIN_1,
        name: "A+",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "K-",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::East,
    },
];

static TWO_HOLE_ANALOG: [PinGeometry; 2] = [
    PinGeometry {
        id: PIN_1,
        name: "A",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "B",
        local_pos: GridPos::new(1, 0),
        exit_dir: CardinalDir::East,
    },
];

static MOTOR_PINS: [PinGeometry; 2] = [
    PinGeometry {
        id: PIN_1,
        name: "+",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "-",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::East,
    },
];

static ONE_PIN_GND: [PinGeometry; 1] = [PinGeometry {
    id: PIN_1,
    name: "GND",
    local_pos: GridPos::new(0, 0),
    exit_dir: CardinalDir::North,
}];

static BENCH_PSU_PINS: [PinGeometry; 2] = [
    PinGeometry {
        id: PIN_1,
        name: "-",
        local_pos: GridPos::new(4, 2),
        exit_dir: CardinalDir::East,
    },
    PinGeometry {
        id: PIN_2,
        name: "+",
        local_pos: GridPos::new(4, 0),
        exit_dir: CardinalDir::East,
    },
];

static THREE_PIN_TRIANGLE: [PinGeometry; 3] = [
    PinGeometry {
        id: PIN_1,
        name: "1",
        local_pos: GridPos::new(0, 1),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "2",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::East,
    },
    PinGeometry {
        id: PIN_3,
        name: "3",
        local_pos: GridPos::new(2, 2),
        exit_dir: CardinalDir::East,
    },
];

static THREE_PIN_INLINE_7805: [PinGeometry; 3] = [
    PinGeometry {
        id: PIN_1,
        name: "IN",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_2,
        name: "GND",
        local_pos: GridPos::new(1, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_3,
        name: "OUT",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::South,
    },
];

static THREE_PIN_INLINE_LM317: [PinGeometry; 3] = [
    PinGeometry {
        id: PIN_1,
        name: "ADJ",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_2,
        name: "OUT",
        local_pos: GridPos::new(1, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_3,
        name: "IN",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::South,
    },
];

static THREE_PIN_INLINE_AMS1117: [PinGeometry; 3] = [
    PinGeometry {
        id: PIN_1,
        name: "GND",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_2,
        name: "OUT",
        local_pos: GridPos::new(1, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_3,
        name: "IN",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::South,
    },
];

static FIVE_PIN_INLINE_LM2596: [PinGeometry; 5] = [
    PinGeometry {
        id: PIN_1,
        name: "VIN",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_2,
        name: "OUT",
        local_pos: GridPos::new(1, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_3,
        name: "GND",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_4,
        name: "FB",
        local_pos: GridPos::new(3, 0),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_5,
        name: "ON/OFF",
        local_pos: GridPos::new(4, 0),
        exit_dir: CardinalDir::South,
    },
];

static FOUR_PIN_QUAD: [PinGeometry; 4] = [
    PinGeometry {
        id: PIN_1,
        name: "P1",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "P2",
        local_pos: GridPos::new(0, 2),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_3,
        name: "S1",
        local_pos: GridPos::new(2, 0),
        exit_dir: CardinalDir::East,
    },
    PinGeometry {
        id: PIN_4,
        name: "S2",
        local_pos: GridPos::new(2, 2),
        exit_dir: CardinalDir::East,
    },
];

static FIVE_PIN_OPAMP: [PinGeometry; 5] = [
    PinGeometry {
        id: PIN_1,
        name: "IN+",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "IN-",
        local_pos: GridPos::new(0, 2),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_3,
        name: "V+",
        local_pos: GridPos::new(1, 0),
        exit_dir: CardinalDir::North,
    },
    PinGeometry {
        id: PIN_4,
        name: "V-",
        local_pos: GridPos::new(1, 2),
        exit_dir: CardinalDir::South,
    },
    PinGeometry {
        id: PIN_5,
        name: "OUT",
        local_pos: GridPos::new(2, 1),
        exit_dir: CardinalDir::East,
    },
];

// 0.3" DIP-8 span (x=0 to x=3 matches Row E to Row F across breadboard center trench!)
static EIGHT_PIN_DIP: [PinGeometry; 8] = [
    PinGeometry {
        id: PIN_1,
        name: "1",
        local_pos: GridPos::new(0, 0),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_2,
        name: "2",
        local_pos: GridPos::new(0, 1),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_3,
        name: "3",
        local_pos: GridPos::new(0, 2),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_4,
        name: "4",
        local_pos: GridPos::new(0, 3),
        exit_dir: CardinalDir::West,
    },
    PinGeometry {
        id: PIN_5,
        name: "5",
        local_pos: GridPos::new(3, 3),
        exit_dir: CardinalDir::East,
    },
    PinGeometry {
        id: PIN_6,
        name: "6",
        local_pos: GridPos::new(3, 2),
        exit_dir: CardinalDir::East,
    },
    PinGeometry {
        id: PIN_7,
        name: "7",
        local_pos: GridPos::new(3, 1),
        exit_dir: CardinalDir::East,
    },
    PinGeometry {
        id: PIN_8,
        name: "8",
        local_pos: GridPos::new(3, 0),
        exit_dir: CardinalDir::East,
    },
];

static UNO_R3_PINS: [PinGeometry; 29] = [
    PinGeometry { id: PIN_1, name: "D0/RX", local_pos: GridPos::new(1, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_2, name: "D1/TX", local_pos: GridPos::new(2, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_3, name: "D2", local_pos: GridPos::new(3, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_4, name: "D3~", local_pos: GridPos::new(4, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_5, name: "D4", local_pos: GridPos::new(5, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_6, name: "D5~", local_pos: GridPos::new(6, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_7, name: "D6~", local_pos: GridPos::new(7, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_8, name: "D7", local_pos: GridPos::new(8, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_9, name: "D8", local_pos: GridPos::new(9, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_10, name: "D9~", local_pos: GridPos::new(10, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_11, name: "D10~", local_pos: GridPos::new(11, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_12, name: "D11~", local_pos: GridPos::new(12, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_13, name: "D12", local_pos: GridPos::new(13, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_14, name: "D13", local_pos: GridPos::new(14, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_15, name: "GND2", local_pos: GridPos::new(15, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_16, name: "AREF", local_pos: GridPos::new(16, 0), exit_dir: CardinalDir::North },
    PinGeometry { id: PIN_17, name: "RESET", local_pos: GridPos::new(3, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_18, name: "3.3V", local_pos: GridPos::new(4, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_19, name: "5V", local_pos: GridPos::new(5, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_20, name: "GND1", local_pos: GridPos::new(6, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_21, name: "GND3", local_pos: GridPos::new(7, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_22, name: "VIN", local_pos: GridPos::new(8, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_23, name: "A0", local_pos: GridPos::new(9, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_24, name: "A1", local_pos: GridPos::new(10, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_25, name: "A2", local_pos: GridPos::new(11, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_26, name: "A3", local_pos: GridPos::new(12, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_27, name: "A4", local_pos: GridPos::new(13, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_28, name: "A5", local_pos: GridPos::new(14, 8), exit_dir: CardinalDir::South },
    PinGeometry { id: PIN_29, name: "USB 5V", local_pos: GridPos::new(0, 3), exit_dir: CardinalDir::West },
];

static EPIN_EMPTY: [ElectricalPinSpec; 0] = [];

static EPIN_GND: [ElectricalPinSpec; 1] = [ElectricalPinSpec {
    pin_id: PIN_1,
    role: "0V Reference",
    domain: PinDomain::Ground,
}];

static EPIN_DC_SOURCE: [ElectricalPinSpec; 2] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Negative (-)",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Positive (+)",
        domain: PinDomain::Power,
    },
];

static EPIN_TWO_ANALOG: [ElectricalPinSpec; 2] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Terminal A",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Terminal B",
        domain: PinDomain::Analog,
    },
];

static EPIN_MOTOR: [ElectricalPinSpec; 2] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Positive (+)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Negative (-)",
        domain: PinDomain::Analog,
    },
];

static EPIN_POT: [ElectricalPinSpec; 3] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "End A",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Wiper",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "End B",
        domain: PinDomain::Analog,
    },
];

static EPIN_SPDT: [ElectricalPinSpec; 3] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Common (COM)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Normally Closed (NC)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "Normally Open (NO)",
        domain: PinDomain::Analog,
    },
];

static EPIN_DIODE: [ElectricalPinSpec; 2] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Anode (+)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Cathode (-)",
        domain: PinDomain::Analog,
    },
];

static EPIN_BJT: [ElectricalPinSpec; 3] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Base (B)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Collector (C)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "Emitter (E)",
        domain: PinDomain::Analog,
    },
];

static EPIN_MOSFET: [ElectricalPinSpec; 3] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Gate (G)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Drain (D)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "Source (S)",
        domain: PinDomain::Analog,
    },
];

static EPIN_REG_7805: [ElectricalPinSpec; 3] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "IN (+Vin)",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "GND (0V)",
        domain: PinDomain::Ground,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "OUT (+5V)",
        domain: PinDomain::Power,
    },
];

static EPIN_REG_LM317: [ElectricalPinSpec; 3] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "ADJ (Adjust)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "OUT (Vreg)",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "IN (+Vin)",
        domain: PinDomain::Power,
    },
];

static EPIN_REG_AMS1117: [ElectricalPinSpec; 3] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "GND (0V)",
        domain: PinDomain::Ground,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "OUT (+3.3V)",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "IN (+Vin)",
        domain: PinDomain::Power,
    },
];

static EPIN_REG_LM2596: [ElectricalPinSpec; 5] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "VIN (+Supply)",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "OUT (Switch SW)",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "GND (0V)",
        domain: PinDomain::Ground,
    },
    ElectricalPinSpec {
        pin_id: PIN_4,
        role: "FB (1.23V Ref)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_5,
        role: "ON/OFF (<=1.3V ON)",
        domain: PinDomain::Analog,
    },
];

static EPIN_TRANSFORMER: [ElectricalPinSpec; 4] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Primary +",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Primary -",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "Secondary +",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_4,
        role: "Secondary -",
        domain: PinDomain::Analog,
    },
];

static EPIN_OPAMP: [ElectricalPinSpec; 5] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Non-Inverting (+)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Inverting (-)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "Rail V+",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_4,
        role: "Rail V-",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_5,
        role: "Output",
        domain: PinDomain::Analog,
    },
];

static EPIN_GATE_2: [ElectricalPinSpec; 3] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Input A",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Input B",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "Output Y",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
];

static EPIN_GATE_NOT: [ElectricalPinSpec; 2] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Input A",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Output Y",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
];

static EPIN_555: [ElectricalPinSpec; 8] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "GND (0V)",
        domain: PinDomain::Ground,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "TRIG (<1/3 Vcc)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "OUT",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_4,
        role: "RESET (Active Low)",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_5,
        role: "CTRL (2/3 Vcc)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_6,
        role: "THRESH (>2/3 Vcc)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_7,
        role: "DISCH (Open Drain)",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_8,
        role: "VCC (+Supply)",
        domain: PinDomain::Power,
    },
];

static EPIN_DIP8_ANALOG: [ElectricalPinSpec; 8] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "Pin 1",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "Pin 2",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "Pin 3",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_4,
        role: "Pin 4",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_5,
        role: "Pin 5",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_6,
        role: "Pin 6",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_7,
        role: "Pin 7",
        domain: PinDomain::Analog,
    },
    ElectricalPinSpec {
        pin_id: PIN_8,
        role: "Pin 8",
        domain: PinDomain::Analog,
    },
];

static EPIN_MCU_8: [ElectricalPinSpec; 8] = [
    ElectricalPinSpec {
        pin_id: PIN_1,
        role: "VCC",
        domain: PinDomain::Power,
    },
    ElectricalPinSpec {
        pin_id: PIN_2,
        role: "GPIO PB0",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_3,
        role: "GPIO PB1 (PWM)",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_4,
        role: "GPIO PB2",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_5,
        role: "GND",
        domain: PinDomain::Ground,
    },
    ElectricalPinSpec {
        pin_id: PIN_6,
        role: "GPIO PB3",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_7,
        role: "GPIO PB4",
        domain: PinDomain::Digital(LogicFamily::Cmos5V),
    },
    ElectricalPinSpec {
        pin_id: PIN_8,
        role: "ADC0 Analog In",
        domain: PinDomain::Analog,
    },
];

static EPIN_UNO_R3: [ElectricalPinSpec; 29] = [
    ElectricalPinSpec { pin_id: PIN_1, role: "D0 / PD0 (USART RX)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_2, role: "D1 / PD1 (USART TX)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_3, role: "D2 / PD2 (INT0)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_4, role: "D3 / PD3 (INT1, OC2B PWM)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_5, role: "D4 / PD4", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_6, role: "D5 / PD5 (OC0B PWM)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_7, role: "D6 / PD6 (OC0A PWM)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_8, role: "D7 / PD7", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_9, role: "D8 / PB0", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_10, role: "D9 / PB1 (OC1A PWM)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_11, role: "D10 / PB2 (OC1B PWM)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_12, role: "D11 / PB3 (OC2A PWM)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_13, role: "D12 / PB4", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_14, role: "D13 / PB5 (Onboard L LED)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_15, role: "GND (Digital Header)", domain: PinDomain::Ground },
    ElectricalPinSpec { pin_id: PIN_16, role: "AREF (ADC Reference)", domain: PinDomain::Analog },
    ElectricalPinSpec { pin_id: PIN_17, role: "RESET (Active-Low w/ 10k Pull-Up)", domain: PinDomain::Digital(LogicFamily::Cmos5V) },
    ElectricalPinSpec { pin_id: PIN_18, role: "+3.3V Rail (LP2985-33 LDO)", domain: PinDomain::Power },
    ElectricalPinSpec { pin_id: PIN_19, role: "+5V Rail (NCP1117 / External 5V)", domain: PinDomain::Power },
    ElectricalPinSpec { pin_id: PIN_20, role: "GND1 (Power Header)", domain: PinDomain::Ground },
    ElectricalPinSpec { pin_id: PIN_21, role: "GND3 (Power Header)", domain: PinDomain::Ground },
    ElectricalPinSpec { pin_id: PIN_22, role: "VIN (7-12V Reg Input)", domain: PinDomain::Power },
    ElectricalPinSpec { pin_id: PIN_23, role: "A0 / PC0 (ADC0 / D14)", domain: PinDomain::Analog },
    ElectricalPinSpec { pin_id: PIN_24, role: "A1 / PC1 (ADC1 / D15)", domain: PinDomain::Analog },
    ElectricalPinSpec { pin_id: PIN_25, role: "A2 / PC2 (ADC2 / D16)", domain: PinDomain::Analog },
    ElectricalPinSpec { pin_id: PIN_26, role: "A3 / PC3 (ADC3 / D17)", domain: PinDomain::Analog },
    ElectricalPinSpec { pin_id: PIN_27, role: "A4 / PC4 (ADC4 / D18)", domain: PinDomain::Analog },
    ElectricalPinSpec { pin_id: PIN_28, role: "A5 / PC5 (ADC5 / D19)", domain: PinDomain::Analog },
    ElectricalPinSpec { pin_id: PIN_29, role: "USB 5V VBUS (500mA Polyfuse)", domain: PinDomain::Power },
];

static PARAMS_EMPTY: [ParamSpec; 0] = [];

static PARAMS_BATTERY_9V: [ParamSpec; 3] = [
    ParamSpec {
        key: "voltage",
        label: "Nominal Voltage",
        unit: ParamUnit::Volts,
        default_value: 9.0,
        min_value: 0.5,
        max_value: 48.0,
    },
    ParamSpec {
        key: "r_internal",
        label: "Internal Resistance",
        unit: ParamUnit::Ohms,
        default_value: 1.5,
        min_value: 0.0,
        max_value: 500.0,
    },
    ParamSpec {
        key: "i_limit",
        label: "Max Safe Current",
        unit: ParamUnit::Amps,
        default_value: 0.5,
        min_value: 0.01,
        max_value: 20.0,
    },
];

static PARAMS_DC_SOURCE: [ParamSpec; 3] = [
    ParamSpec {
        key: "voltage",
        label: "Output Voltage",
        unit: ParamUnit::Volts,
        default_value: 5.0,
        min_value: 0.0,
        max_value: 240.0,
    },
    ParamSpec {
        key: "r_internal",
        label: "Internal Resistance",
        unit: ParamUnit::Ohms,
        default_value: 0.05,
        min_value: 0.0,
        max_value: 1000.0,
    },
    ParamSpec {
        key: "i_limit",
        label: "Current Limit",
        unit: ParamUnit::Amps,
        default_value: 2.0,
        min_value: 0.01,
        max_value: 100.0,
    },
];

static PARAMS_USB_5V: [ParamSpec; 3] = [
    ParamSpec {
        key: "voltage",
        label: "VBUS Voltage",
        unit: ParamUnit::Volts,
        default_value: 5.0,
        min_value: 4.5,
        max_value: 5.25,
    },
    ParamSpec {
        key: "r_internal",
        label: "Cable Resistance",
        unit: ParamUnit::Ohms,
        default_value: 0.08,
        min_value: 0.01,
        max_value: 5.0,
    },
    ParamSpec {
        key: "i_limit",
        label: "USB Current Limit",
        unit: ParamUnit::Amps,
        default_value: 0.5,
        min_value: 0.1,
        max_value: 2.0,
    },
];

static PARAMS_BENCH_PSU: [ParamSpec; 4] = [
    ParamSpec {
        key: "enabled",
        label: "Output Power",
        unit: ParamUnit::Boolean,
        default_value: 1.0,
        min_value: 0.0,
        max_value: 1.0,
    },
    ParamSpec {
        key: "voltage",
        label: "Set Voltage",
        unit: ParamUnit::Volts,
        default_value: 5.0,
        min_value: 0.0,
        max_value: 30.0,
    },
    ParamSpec {
        key: "i_limit",
        label: "Current Limit",
        unit: ParamUnit::Amps,
        default_value: 1.0,
        min_value: 0.01,
        max_value: 5.0,
    },
    ParamSpec {
        key: "r_internal",
        label: "Output Impedance",
        unit: ParamUnit::Ohms,
        default_value: 0.05,
        min_value: 0.0,
        max_value: 100.0,
    },
];

static PARAMS_AC_SOURCE: [ParamSpec; 3] = [
    ParamSpec {
        key: "v_peak",
        label: "Peak Amplitude",
        unit: ParamUnit::Volts,
        default_value: 12.0,
        min_value: 0.1,
        max_value: 340.0,
    },
    ParamSpec {
        key: "freq_hz",
        label: "Frequency",
        unit: ParamUnit::Hertz,
        default_value: 60.0,
        min_value: 0.1,
        max_value: 1_000_000.0,
    },
    ParamSpec {
        key: "r_internal",
        label: "Source Impedance",
        unit: ParamUnit::Ohms,
        default_value: 0.5,
        min_value: 0.0,
        max_value: 1000.0,
    },
];

static PARAMS_RESISTOR: [ParamSpec; 2] = [
    ParamSpec {
        key: "resistance",
        label: "Resistance",
        unit: ParamUnit::Ohms,
        default_value: 330.0,
        min_value: 0.01,
        max_value: 100_000_000.0,
    },
    ParamSpec {
        key: "power_rating",
        label: "Power Rating",
        unit: ParamUnit::Watts,
        default_value: 0.25,
        min_value: 0.05,
        max_value: 500.0,
    },
];

static PARAMS_POT: [ParamSpec; 2] = [
    ParamSpec {
        key: "resistance",
        label: "Total Resistance",
        unit: ParamUnit::Ohms,
        default_value: 10_000.0,
        min_value: 10.0,
        max_value: 10_000_000.0,
    },
    ParamSpec {
        key: "wiper",
        label: "Wiper Position",
        unit: ParamUnit::Percent,
        default_value: 50.0,
        min_value: 0.0,
        max_value: 100.0,
    },
];

static PARAMS_CAP_CERAMIC: [ParamSpec; 3] = [
    ParamSpec {
        key: "capacitance",
        label: "Capacitance",
        unit: ParamUnit::Farads,
        default_value: 100e-9,
        min_value: 1e-12,
        max_value: 1.0,
    },
    ParamSpec {
        key: "esr",
        label: "ESR (Estimated Generic)",
        unit: ParamUnit::Ohms,
        default_value: 0.05,
        min_value: 0.0,
        max_value: 1_000.0,
    },
    ParamSpec {
        key: "v_rating",
        label: "Max Voltage",
        unit: ParamUnit::Volts,
        default_value: 50.0,
        min_value: 1.0,
        max_value: 1000.0,
    },
];

static PARAMS_CAP_ELEC: [ParamSpec; 3] = [
    ParamSpec {
        key: "capacitance",
        label: "Capacitance",
        unit: ParamUnit::Farads,
        default_value: 100e-6,
        min_value: 1e-9,
        max_value: 10.0,
    },
    ParamSpec {
        key: "esr",
        label: "ESR (Estimated Generic)",
        unit: ParamUnit::Ohms,
        default_value: 1.0,
        min_value: 0.0,
        max_value: 1_000.0,
    },
    ParamSpec {
        key: "v_rating",
        label: "Max Voltage",
        unit: ParamUnit::Volts,
        default_value: 25.0,
        min_value: 1.0,
        max_value: 500.0,
    },
];

static PARAMS_CAP_ELEC_LOW_ESR: [ParamSpec; 3] = [
    ParamSpec {
        key: "capacitance",
        label: "Capacitance",
        unit: ParamUnit::Farads,
        default_value: 100e-6,
        min_value: 1e-9,
        max_value: 10.0,
    },
    ParamSpec {
        key: "esr",
        label: "ESR (Datasheet @ 100kHz)",
        unit: ParamUnit::Ohms,
        default_value: 0.13,
        min_value: 0.0,
        max_value: 1_000.0,
    },
    ParamSpec {
        key: "v_rating",
        label: "Max Voltage",
        unit: ParamUnit::Volts,
        default_value: 25.0,
        min_value: 1.0,
        max_value: 500.0,
    },
];

static PARAMS_IND: [ParamSpec; 2] = [
    ParamSpec {
        key: "inductance",
        label: "Inductance",
        unit: ParamUnit::Henries,
        default_value: 10e-3,
        min_value: 1e-9,
        max_value: 100.0,
    },
    ParamSpec {
        key: "r_winding",
        label: "Winding Resistance",
        unit: ParamUnit::Ohms,
        default_value: 0.5,
        min_value: 0.0,
        max_value: 1000.0,
    },
];

static PARAMS_XFMR: [ParamSpec; 2] = [
    ParamSpec {
        key: "turns_ratio",
        label: "Turns Ratio (Np:Ns)",
        unit: ParamUnit::Ratio,
        default_value: 10.0,
        min_value: 0.01,
        max_value: 1000.0,
    },
    ParamSpec {
        key: "coupling",
        label: "Coupling Factor",
        unit: ParamUnit::Percent,
        default_value: 99.0,
        min_value: 10.0,
        max_value: 100.0,
    },
];

static PARAMS_DIODE: [ParamSpec; 2] = [
    ParamSpec {
        key: "v_fwd",
        label: "Forward Voltage @ 10mA",
        unit: ParamUnit::Volts,
        default_value: 0.7,
        min_value: 0.2,
        max_value: 2.0,
    },
    ParamSpec {
        key: "r_series",
        label: "Series Resistance",
        unit: ParamUnit::Ohms,
        default_value: 0.25,
        min_value: 0.01,
        max_value: 100.0,
    },
];

static PARAMS_SCHOTTKY_DIODE: [ParamSpec; 2] = [
    ParamSpec {
        key: "v_fwd",
        label: "Forward Voltage @ 1A",
        unit: ParamUnit::Volts,
        default_value: 0.45,
        min_value: 0.15,
        max_value: 1.2,
    },
    ParamSpec {
        key: "r_series",
        label: "Series Resistance",
        unit: ParamUnit::Ohms,
        default_value: 0.04,
        min_value: 0.005,
        max_value: 10.0,
    },
];

static PARAMS_ZENER: [ParamSpec; 2] = [
    ParamSpec {
        key: "v_zener",
        label: "Zener Voltage (Vz)",
        unit: ParamUnit::Volts,
        default_value: 5.1,
        min_value: 1.8,
        max_value: 100.0,
    },
    ParamSpec {
        key: "r_series",
        label: "Dynamic Impedance",
        unit: ParamUnit::Ohms,
        default_value: 5.0,
        min_value: 0.1,
        max_value: 200.0,
    },
];

static PARAMS_LED_RED: [ParamSpec; 2] = [
    ParamSpec {
        key: "v_fwd",
        label: "Forward Voltage",
        unit: ParamUnit::Volts,
        default_value: 2.0,
        min_value: 1.4,
        max_value: 4.5,
    },
    ParamSpec {
        key: "i_nom",
        label: "Nominal Current",
        unit: ParamUnit::Amps,
        default_value: 0.02,
        min_value: 0.001,
        max_value: 0.1,
    },
];

static PARAMS_LED_GREEN: [ParamSpec; 2] = [
    ParamSpec {
        key: "v_fwd",
        label: "Forward Voltage",
        unit: ParamUnit::Volts,
        default_value: 2.2,
        min_value: 1.5,
        max_value: 4.5,
    },
    ParamSpec {
        key: "i_nom",
        label: "Nominal Current",
        unit: ParamUnit::Amps,
        default_value: 0.02,
        min_value: 0.001,
        max_value: 0.1,
    },
];

static PARAMS_LED_YELLOW: [ParamSpec; 2] = [
    ParamSpec {
        key: "v_fwd",
        label: "Forward Voltage",
        unit: ParamUnit::Volts,
        default_value: 2.1,
        min_value: 1.5,
        max_value: 4.5,
    },
    ParamSpec {
        key: "i_nom",
        label: "Nominal Current",
        unit: ParamUnit::Amps,
        default_value: 0.02,
        min_value: 0.001,
        max_value: 0.1,
    },
];

static PARAMS_LED_BLUE: [ParamSpec; 2] = [
    ParamSpec {
        key: "v_fwd",
        label: "Forward Voltage",
        unit: ParamUnit::Volts,
        default_value: 3.1,
        min_value: 2.0,
        max_value: 5.0,
    },
    ParamSpec {
        key: "i_nom",
        label: "Nominal Current",
        unit: ParamUnit::Amps,
        default_value: 0.02,
        min_value: 0.001,
        max_value: 0.1,
    },
];

static PARAMS_BJT: [ParamSpec; 1] = [ParamSpec {
    key: "beta",
    label: "Forward Gain (hFE)",
    unit: ParamUnit::Ratio,
    default_value: 120.0,
    min_value: 10.0,
    max_value: 800.0,
}];

static PARAMS_MOSFET: [ParamSpec; 2] = [
    ParamSpec {
        key: "v_th",
        label: "Gate Threshold (Vgs)",
        unit: ParamUnit::Volts,
        default_value: 2.0,
        min_value: 0.5,
        max_value: 10.0,
    },
    ParamSpec {
        key: "rds_on",
        label: "On Resistance",
        unit: ParamUnit::Ohms,
        default_value: 0.08,
        min_value: 0.001,
        max_value: 50.0,
    },
];

static PARAMS_SWITCH: [ParamSpec; 2] = [
    ParamSpec {
        key: "closed",
        label: "Contact State",
        unit: ParamUnit::Boolean,
        default_value: 0.0,
        min_value: 0.0,
        max_value: 1.0,
    },
    ParamSpec {
        key: "r_on",
        label: "Contact Resistance",
        unit: ParamUnit::Ohms,
        default_value: 0.01,
        min_value: 0.001,
        max_value: 10.0,
    },
];

static PARAMS_SPDT: [ParamSpec; 1] = [ParamSpec {
    key: "position",
    label: "Throw to NO",
    unit: ParamUnit::Boolean,
    default_value: 0.0,
    min_value: 0.0,
    max_value: 1.0,
}];

static PARAMS_DIP4: [ParamSpec; 4] = [
    ParamSpec {
        key: "sw1",
        label: "Switch 1",
        unit: ParamUnit::Boolean,
        default_value: 0.0,
        min_value: 0.0,
        max_value: 1.0,
    },
    ParamSpec {
        key: "sw2",
        label: "Switch 2",
        unit: ParamUnit::Boolean,
        default_value: 0.0,
        min_value: 0.0,
        max_value: 1.0,
    },
    ParamSpec {
        key: "sw3",
        label: "Switch 3",
        unit: ParamUnit::Boolean,
        default_value: 0.0,
        min_value: 0.0,
        max_value: 1.0,
    },
    ParamSpec {
        key: "sw4",
        label: "Switch 4",
        unit: ParamUnit::Boolean,
        default_value: 0.0,
        min_value: 0.0,
        max_value: 1.0,
    },
];

static PARAMS_OPAMP: [ParamSpec; 2] = [
    ParamSpec {
        key: "gain",
        label: "Open-Loop Gain",
        unit: ParamUnit::Ratio,
        default_value: 100_000.0,
        min_value: 100.0,
        max_value: 1_000_000.0,
    },
    ParamSpec {
        key: "v_slew",
        label: "Rail Supply Span",
        unit: ParamUnit::Volts,
        default_value: 15.0,
        min_value: 1.5,
        max_value: 40.0,
    },
];

static PARAMS_LDR: [ParamSpec; 1] = [ParamSpec {
    key: "illumination",
    label: "Light Level",
    unit: ParamUnit::Percent,
    default_value: 60.0,
    min_value: 0.0,
    max_value: 100.0,
}];

static PARAMS_MOTOR: [ParamSpec; 3] = [
    ParamSpec {
        key: "r_armature",
        label: "Armature Resistance",
        unit: ParamUnit::Ohms,
        default_value: 3.5,
        min_value: 0.1,
        max_value: 1000.0,
    },
    ParamSpec {
        key: "v_nominal",
        label: "Nominal Voltage",
        unit: ParamUnit::Volts,
        default_value: 6.0,
        min_value: 1.0,
        max_value: 48.0,
    },
    ParamSpec {
        key: "rpm_nominal",
        label: "Nominal Speed",
        unit: ParamUnit::Rpm,
        default_value: 6000.0,
        min_value: 100.0,
        max_value: 30000.0,
    },
];

static PARAMS_MCU: [ParamSpec; 1] = [ParamSpec {
    key: "clock_mhz",
    label: "System Clock",
    unit: ParamUnit::MHz,
    default_value: 8.0,
    min_value: 1.0,
    max_value: 168.0,
}];

static TOL_RESISTOR_CARBON: [ToleranceSpec; 1] = [ToleranceSpec {
    param_key: "resistance",
    label: "Resistance Tolerance",
    plus_pct: 5.0,
    minus_pct: 5.0,
    note: "Standard E24 carbon-film +/-5% band tolerance (nominal value solved deterministically).",
}];
static TOL_CAP_CERAMIC: [ToleranceSpec; 1] = [ToleranceSpec {
    param_key: "capacitance",
    label: "Capacitance Tolerance",
    plus_pct: 20.0,
    minus_pct: 20.0,
    note: "Typical X7R/Z5U ceramic disc spread (+/-10% to +80/-20% in practice).",
}];
static TOL_CAP_ELEC: [ToleranceSpec; 1] = [ToleranceSpec {
    param_key: "capacitance",
    label: "Capacitance Tolerance",
    plus_pct: 20.0,
    minus_pct: 20.0,
    note: "Standard aluminum electrolytic capacitance tolerance (+/-20% at 120Hz).",
}];
static TOL_ZENER_5P1: [ToleranceSpec; 1] = [ToleranceSpec {
    param_key: "v_zener",
    label: "Zener Voltage Tolerance",
    plus_pct: 5.0,
    minus_pct: 5.0,
    note: "BZX55C / 1N5231B C-grade +/-5% Vz tolerance at test current I_ZT.",
}];
static TOL_BJT_BETA: [ToleranceSpec; 1] = [ToleranceSpec {
    param_key: "beta",
    label: "DC Gain (hFE) Spread",
    plus_pct: 150.0,
    minus_pct: 50.0,
    note: "Real BJTs exhibit wide batch hFE variation (e.g., 100-300 on 2N3906 / PN2222A).",
}];
static TOL_EMPTY: [ToleranceSpec; 0] = [];

static ASSUMP_BREADBOARD: &[&str] = &[
    "Spring-clip strips & jumper wires are collapsed into ideal 0-Ohm equipotential nets.",
];
static LIMIT_BREADBOARD: &[&str] = &[
    "Does not model contact resistance (~0.05-0.15 Ohm), ~1A strip ampacity limit, or ~2-5pF adjacent row stray capacitance.",
];
static FAIL_NONE: &[&str] = &["No modeled electrical failure condition."];

static BUILTIN_DEFS: &[ComponentDef] = &[
    ComponentDef {
        id: "breadboard_400",
        name: "400-Point Breadboard",
        short_code: "BB400",
        category: ComponentCategory::Breadboards,
        description: "Solderless 30-column breadboard with 5-hole strips, trench, and 4 power rails.",
        footprint: PhysicalFootprint {
            size: GridSize::new(34, 20),
            body_height_px: 10,
            pins: &ZERO_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::BreadboardPlaceholder,
            pins: &EPIN_EMPTY,
            params: &PARAMS_EMPTY,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Prototyping",
            "MB-102 Half (400-Tie-Point)",
            "Mechanical 0.1-inch Tie-Point Geometry",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(30.0), v_abs_max: None, i_cont_max: Some(1.0), p_max_watts: None },
            &TOL_EMPTY,
            None,
            ASSUMP_BREADBOARD,
            LIMIT_BREADBOARD,
            FAIL_NONE,
        ),
    },
    ComponentDef {
        id: "breadboard_830",
        name: "830-Point Breadboard",
        short_code: "BB830",
        category: ComponentCategory::Breadboards,
        description: "Full-size 63-column breadboard with central isolation trench and split power rails.",
        footprint: PhysicalFootprint {
            size: GridSize::new(67, 20),
            body_height_px: 10,
            pins: &ZERO_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::BreadboardPlaceholder,
            pins: &EPIN_EMPTY,
            params: &PARAMS_EMPTY,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Prototyping",
            "MB-102 Full (830-Tie-Point)",
            "Mechanical 0.1-inch Split-Rail Geometry",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(30.0), v_abs_max: None, i_cont_max: Some(1.0), p_max_watts: None },
            &TOL_EMPTY,
            None,
            ASSUMP_BREADBOARD,
            LIMIT_BREADBOARD,
            FAIL_NONE,
        ),
    },
    ComponentDef {
        id: "battery_9v",
        name: "9V Battery",
        short_code: "BAT",
        category: ComponentCategory::Power,
        description: "9V DC battery pack with realistic internal series resistance.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 24,
            pins: &BATTERY_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Battery,
            pins: &EPIN_DC_SOURCE,
            params: &PARAMS_BATTERY_9V,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Primary Cell",
            "6F22 / 6LR61 (PP3 9V)",
            "IEC 6LR61 Typical 9V Discharge & ESR",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(0.0), v_op_max: Some(24.0), v_abs_max: None, i_cont_max: Some(0.5), p_max_watts: None },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -18.0,
                t_ambient_max_c: 55.0,
                t_junction_max_c: None,
                r_theta_ja_c_per_w: None,
                c_th_j_per_c: None,
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &["Static Thevenin cell: V_oc minus constant series R_internal (default 1.5 Ohm)."],
            &["Does not deplete mAh capacity over time, recover open-circuit voltage, or increase R_internal as SoC drops."],
            &["Exceeding continuous i_limit triggers Overload warning & cumulative damage open-circuit."],
        ),
    },
    ComponentDef {
        id: "dc_source",
        name: "Bench DC Power Supply",
        short_code: "VDC",
        category: ComponentCategory::Power,
        description: "Regulated DC supply with configurable output voltage, R_int, and current limit.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 20,
            pins: &BATTERY_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::DcVoltageSource,
            pins: &EPIN_DC_SOURCE,
            params: &PARAMS_DC_SOURCE,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Bench Instrument",
            "Programmable DC Source (CV/CC)",
            "Behavioral Regulated Supply Model",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(-240.0), v_op_max: Some(240.0), v_abs_max: Some(240.0), i_cont_max: Some(2.0), p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Constant-Voltage MNA branch with series R_int until |I| > i_limit triggers CC foldback."],
            &["CC foldback uses up to 8 outer linear iterations; no output capacitor transient dynamics or ripple noise."],
            &["Excessive load trips CC foldback; persistent fault above i_limit can damage source."],
        ),
    },
    ComponentDef {
        id: "usb_5v_source",
        name: "USB 5V Supply",
        short_code: "USB",
        category: ComponentCategory::Power,
        description: "Regulated 5.0 V USB 2.0 host/adapter VBUS supply (500 mA unit-load limit).",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 18,
            pins: &BATTERY_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::DcVoltageSource,
            pins: &EPIN_DC_SOURCE,
            params: &PARAMS_USB_5V,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "USB-IF / Generic Host Port",
            "USB 2.0 5V VBUS (500 mA Unit Load)",
            "USB 2.0 Specification Section 7.2 Power Distribution",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(4.75), v_op_max: Some(5.25), v_abs_max: Some(5.5), i_cont_max: Some(0.5), p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Explicit +5.0 V USB VBUS source with 0.08 Ohm cable resistance and 500 mA port current limit."],
            &["Requires explicit wiring of Pin 2 (+) to Arduino USB 5V (Pin 29) and Pin 1 (-) to GND."],
            &["Drawing > 500 mA triggers USB host current-limit foldback and Uno XF1 polyfuse trip."],
        ),
    },
    ComponentDef {
        id: "ac_source",
        name: "AC Function Generator",
        short_code: "VAC",
        category: ComponentCategory::Power,
        description: "Time-varying sine wave source with configurable frequency and amplitude.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 18,
            pins: &TWO_PIN_HORIZ,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::AcVoltageSource,
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_AC_SOURCE,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Bench Instrument",
            "Ideal AC Sine Generator",
            "Mathematical Sine Source V_pk * sin(2*pi*f*t)",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: Some(0.0), v_op_max: Some(240.0), v_abs_max: Some(240.0), i_cont_max: Some(1.0), p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Instantaneous V(t) = V_peak * sin(2*pi*f*t) with configurable series R_internal."],
            &["DC static solve evaluates at t = 0 (0 V); high-frequency fidelity depends on transient dt step size."],
            &["Exceeding 1.0 A continuous stress triggers source overload damage."],
        ),
    },
    ComponentDef {
        id: "ground",
        name: "Ground Reference",
        short_code: "GND",
        category: ComponentCategory::Power,
        description: "0 V nodal reference terminal required for DC/transient circuit analysis.",
        footprint: PhysicalFootprint {
            size: GridSize::new(1, 1),
            body_height_px: 7,
            pins: &ONE_PIN_GND,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::GroundRef,
            pins: &EPIN_GND,
            params: &PARAMS_EMPTY,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Circuit Nodal Reference",
            "Ideal 0 V Earth/Common",
            "MNA Reference Potential (V = 0.0 V)",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: Some(0.0), v_op_max: Some(0.0), v_abs_max: None, i_cont_max: None, p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Pins connected net to exact 0.0 V reference in MNA solver."],
            &["Does not model ground-plane return impedance or ground bounce."],
            FAIL_NONE,
        ),
    },
    ComponentDef {
        id: "reg_7805",
        name: "7805 5V Linear Regulator",
        short_code: "7805",
        category: ComponentCategory::Power,
        description: "Texas Instruments LM7805CT TO-220 fixed +5.0V linear voltage regulator (1.5A limit, 2.0V typ dropout).",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 26,
            pins: &THREE_PIN_INLINE_7805,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::VoltageRegulator(LinearRegulatorModel::Lm7805),
            pins: &EPIN_REG_7805,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(5.23),
        },
        datasheet: make_datasheet(
            "Texas Instruments",
            "LM7805CT (TO-220)",
            "TI LM340 / LM7805CT Series Datasheet (SNOSBT0)",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope {
                v_op_min: Some(7.0),
                v_op_max: Some(25.0),
                v_abs_max: Some(35.0),
                i_cont_max: Some(1.5),
                p_max_watts: Some(5.23),
            },
            &[ToleranceSpec {
                param_key: "v_out",
                label: "Output Voltage Tolerance",
                plus_pct: 4.0,
                minus_pct: 4.0,
                note: "LM7805CT guaranteed 4.80 V to 5.20 V over 5mA..1A, 7V..25V, 0..125C (4.75..5.25V across full temp).",
            }],
            Some(ThermalRatings {
                t_ambient_min_c: 0.0,
                t_ambient_max_c: 125.0,
                t_junction_max_c: Some(125.0),
                r_theta_ja_c_per_w: Some(23.9),
                c_th_j_per_c: Some(1.20), // TO-220 package-derived tau ~ 28.7 s
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &[
                "Nonlinear pass-element MNA model: V_out = 5.0 V typ with 15 mOhm output load slope, 0.2 mV/V line slope, 2.0 V typical dropout, 5.0 mA quiescent ground current, and 1.5 A current limit with high-(Vin-Vout) SOA foldback.",
                "Die temperature integrates P_diss = (Vin - Vout) * Iout + Vin * Iq via datasheet R_theta_JA = 23.9 C/W (unheatsinked TO-220) and package-derived C_th = 1.20 J/C; internal thermal shutdown latches off at 150 C (recovers at 135 C).",
                "TI SNOSBT0 recommends 0.33 uF on IN and 0.1 uF on OUT for transient response (DC stability does not require an output cap).",
            ],
            &[
                "Nominal 5.0 V output is modeled deterministically (does not inject ±4% unit-to-unit Monte Carlo offset).",
                "Omits MHz PSRR rolloff and output impedance inductive peaking; TO-220 C_th = 1.20 J/C is package-derived (tau ~ 28.7 s).",
            ],
            &[
                "Tj >= 150 C triggers recoverable thermal shutdown protection (output drops off until die cools <= 135 C).",
                "Vin > 35.0 V (Abs Max) or reverse polarity < -0.7 V causes permanent silicon breakdown.",
            ],
        ),
    },
    ComponentDef {
        id: "reg_lm317",
        name: "LM317 Adjustable Regulator",
        short_code: "317",
        category: ComponentCategory::Power,
        description: "Texas Instruments LM317T TO-220 adjustable linear regulator (1.25V ref, 50uA I_adj, 3.5mA min load).",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 26,
            pins: &THREE_PIN_INLINE_LM317,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::VoltageRegulator(LinearRegulatorModel::Lm317),
            pins: &EPIN_REG_LM317,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(4.25),
        },
        datasheet: make_datasheet(
            "Texas Instruments",
            "LM317T (TO-220)",
            "TI LM317 3-Terminal Adjustable Regulator Datasheet (SLVS044)",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope {
                v_op_min: Some(3.0),
                v_op_max: Some(35.0),
                v_abs_max: Some(40.0),
                i_cont_max: Some(1.5),
                p_max_watts: Some(4.25),
            },
            &[ToleranceSpec {
                param_key: "v_ref",
                label: "Reference Voltage Tolerance",
                plus_pct: 4.0,
                minus_pct: 4.0,
                note: "TI LM317T V_REF = 1.25 V typ (1.20 V min .. 1.30 V max over line/load/temp).",
            }],
            Some(ThermalRatings {
                t_ambient_min_c: 0.0,
                t_ambient_max_c: 125.0,
                t_junction_max_c: Some(125.0),
                r_theta_ja_c_per_w: Some(23.5),
                c_th_j_per_c: Some(1.20), // TO-220 package-derived tau ~ 28.2 s
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &[
                "Floating 3-terminal MNA model regulating V_OUT - V_ADJ = 1.25 V typ (with 10 mOhm R_out and 0.01%/V line slope), injecting I_ADJ = 50 uA out of Pin 1 (ADJ) so V_out = 1.25*(1 + R2/R1) + I_adj*R2 emerges naturally via KCL.",
                "Models 3.5 mA typical minimum load current (unloaded OUT floats up toward Vin - Vdo) and TI SOA current foldback from 1.5 A (Vin - Vout <= 15 V) down toward 0.4 A at 40 V.",
                "Die temperature uses TI R_theta_JA = 23.5 C/W (TO-220 no heatsink) and package-derived C_th = 1.20 J/C; thermal shutdown trips at 150 C (recovers <= 135 C).",
            ],
            &[
                "Floating device: has no GND pin (Vin - Vout max differential is 40 V Abs Max, 35 V recommended).",
                "Omits CADJ bypass ripple-rejection dynamics and uses nominal V_ref = 1.25 V.",
            ],
            &[
                "Tj >= 150 C triggers recoverable thermal shutdown protection.",
                "Differential (Vin - Vout) > 40.0 V Abs Max or excessive reverse OUT-to-IN voltage causes permanent damage.",
            ],
        ),
    },
    ComponentDef {
        id: "reg_ams1117_33",
        name: "AMS1117-3.3 LDO Regulator",
        short_code: "1117",
        category: ComponentCategory::Power,
        description: "AMS1117-3.3 SOT-223 3.3V low-dropout regulator (1.15V typ dropout, 1A limit, >=22uF / 0.1..22 Ohm ESR output cap).",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 20,
            pins: &THREE_PIN_INLINE_AMS1117,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::VoltageRegulator(LinearRegulatorModel::Ams1117_3v3),
            pins: &EPIN_REG_AMS1117,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(1.11),
        },
        datasheet: make_datasheet(
            "Advanced Monolithic Systems",
            "AMS1117-3.3 (SOT-223)",
            "AMS1117 1A Low Dropout Voltage Regulator Datasheet",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope {
                v_op_min: Some(4.75),
                v_op_max: Some(12.0),
                v_abs_max: Some(15.0),
                i_cont_max: Some(1.0),
                p_max_watts: Some(1.11),
            },
            &[ToleranceSpec {
                param_key: "v_out",
                label: "Output Voltage Tolerance",
                plus_pct: 1.0,
                minus_pct: 1.0,
                note: "AMS1117-3.3 ±1% at 25 C (3.267..3.333 V); ±2% across operating temperature.",
            }],
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 125.0,
                t_junction_max_c: Some(125.0),
                r_theta_ja_c_per_w: Some(90.0),
                c_th_j_per_c: Some(0.28), // SOT-223 package-derived tau ~ 25.2 s
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &[
                "Nonlinear LDO pass model: V_out = 3.30 V typ with 1.15 V typical dropout (1.30 V guaranteed full-load), 5 mOhm R_out, 0.15 mV/V line regulation, 5.0 mA quiescent current, and 1.0 A current limit.",
                "Output stability follows AMS1117 datasheet requirement: requires >= 22 uF capacitor across OUT-GND with effective ESR within 0.10..22.0 Ohm; missing cap, ultra-low-ESR ceramic (e.g. 100 nF / 0.05 Ohm), or > 22 Ohm ESR induces transient LDO loop oscillation.",
                "Thermal model uses datasheet SOT-223 R_theta_JA = 90.0 C/W and package-derived C_th = 0.28 J/C; thermal shutdown trips at 150 C (recovers <= 135 C).",
            ],
            &[
                "Output-capacitor instability is modeled as bounded behavioral transient oscillation when C_out / ESR falls outside the AMS1117 stability window rather than full high-frequency loop pole-zero AC extraction.",
                "R_theta_JA = 90 C/W assumes minimal SOT-223 pad copper; large PCB heat-spreader pours lower real thermal resistance.",
            ],
            &[
                "Tj >= 150 C triggers recoverable thermal shutdown protection.",
                "Vin > 15.0 V (Abs Max) or reverse polarity < -0.7 V causes permanent silicon damage.",
            ],
        ),
    },
    ComponentDef {
        id: "reg_lm2596_adj",
        name: "LM2596-ADJ Buck Converter",
        short_code: "2596",
        category: ComponentCategory::Power,
        description: "Texas Instruments LM2596T-ADJ TO-220-5 150 kHz 3 A step-down switching buck regulator (requires external inductor + freewheeling diode + Cout).",
        footprint: PhysicalFootprint {
            size: GridSize::new(5, 1),
            body_height_px: 26,
            pins: &FIVE_PIN_INLINE_LM2596,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::SwitchingRegulator(SwitchingRegulatorModel::Lm2596Adj),
            pins: &EPIN_REG_LM2596,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(2.5),
        },
        datasheet: make_datasheet(
            "Texas Instruments",
            "LM2596T-ADJ (TO-220-5)",
            "TI LM2596 SIMPLE SWITCHER 150 kHz 3 A Step-Down Regulator Datasheet (SNVS124)",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope {
                v_op_min: Some(4.5),
                v_op_max: Some(40.0),
                v_abs_max: Some(45.0),
                i_cont_max: Some(3.0),
                p_max_watts: Some(2.5),
            },
            &[ToleranceSpec {
                param_key: "v_fb",
                label: "Feedback Reference Voltage",
                plus_pct: 4.0,
                minus_pct: 4.0,
                note: "TI LM2596T-ADJ V_FB = 1.230 V typ (1.193..1.267 V over line/load @ 25C; 1.180..1.280 V over -40..+125C).",
            }],
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 125.0,
                t_junction_max_c: Some(150.0),
                r_theta_ja_c_per_w: Some(50.0),
                c_th_j_per_c: Some(1.40), // TO-220-5 unheatsinked package-derived tau ~ 70 s
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &[
                "External buck topology solved via averaged CCM/DCM PWM state-space model + analytical 150 kHz ripple estimator (45 kHz foldback below V_FB < 0.6 V): requires an external inductor (Pin 2 OUT -> VOUT), freewheeling diode (GND -> Pin 2 OUT), FB divider, and output capacitor.",
                "Internal NPN Darlington power switch drop uses TI SNVS124 curve V_sat = 0.56 + 0.20*I (1.16 V typ @ 3 A), ~60 ns switching overlap loss, 5 mA active Iq (80 uA standby when ON/OFF >= 2.0 V), 4.5 A typ peak switch current limit, and 3.5 V typ UVLO.",
                "Die temperature integrates P_cond + P_sw + P_q using TI TO-220-5 R_theta_JA = 50 C/W and package-derived C_th = 1.40 J/C; thermal shutdown trips at 150 C (recovers <= 135 C).",
            ],
            &[
                "Uses an AVERAGED CCM/DCM switching model + analytical ripple formula (not cycle-by-cycle 150 kHz time-domain switching waveforms); sub-microsecond EMI ringing and slope compensation are not resolved in transient steps.",
                "Requires an external inductor and freewheeling diode wired to Pin 2 (OUT/SW) to deliver buck power.",
            ],
            &[
                "Tj >= 150 C triggers recoverable thermal shutdown protection.",
                "Vin > 45.0 V (Abs Max) or reverse polarity < -0.7 V causes permanent silicon damage.",
            ],
        ),
    },
    ComponentDef {
        id: "resistor",
        name: "Resistor",
        short_code: "RES",
        category: ComponentCategory::Passive,
        description: "Axial carbon-film resistor obeying Ohm's Law with dynamic color bands.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 8,
            pins: &TWO_PIN_HORIZ,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Resistor,
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_RESISTOR,
            max_power_watts: Some(0.25),
        },
        datasheet: make_datasheet(
            "Generic Passive (CFR-25 Class)",
            "1/4W Carbon-Film Axial Resistor",
            "IEC 60063 / Vishay CFR25 Class Ratings",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(250.0), v_abs_max: Some(250.0), i_cont_max: None, p_max_watts: Some(0.25) },
            &TOL_RESISTOR_CARBON,
            Some(ThermalRatings {
                t_ambient_min_c: -55.0,
                t_ambient_max_c: 155.0,
                t_junction_max_c: Some(155.0),
                r_theta_ja_c_per_w: Some(200.0),
                c_th_j_per_c: Some(0.025), // tau_th ~ 5 s for 0207 axial resistor in still air
                t_derate_start_c: 70.0,
                tcr_ppm_per_c: Some(-350.0), // CFR25 carbon-film typical 0 to -450 ppm/C
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &[
                "Linear Ohm's law I = V / R(T) with carbon-film TCR (-350 ppm/C) and lumped RC thermal network scaled to configured power_rating.",
                "Max allowable power linearly derates from 70 C to 155 C per Vishay/IEC CFR25 class curve; steady-state T_j = T_amb + P * R_theta_JA.",
            ],
            &["Uses literature-derived 5 s 0207 body thermal time constant (tau = R_th * C_th) rather than forced-airflow PCB copper-pad effects; tolerance is informational."],
            &["Sustained power above derated limit or T >= 155 C causes thermal overload and open-circuit burnout."],
        ),
    },
    ComponentDef {
        id: "potentiometer",
        name: "Potentiometer",
        short_code: "POT",
        category: ComponentCategory::Passive,
        description: "3-terminal variable resistor divider with adjustable wiper ratio.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 18,
            pins: &THREE_PIN_TRIANGLE,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Potentiometer,
            pins: &EPIN_POT,
            params: &PARAMS_POT,
            max_power_watts: Some(0.5),
        },
        datasheet: make_datasheet(
            "Generic Passive",
            "Single-Turn Linear Carbon Potentiometer (0.5W)",
            "Linear Dual-Leg Divider Model",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(200.0), v_abs_max: Some(200.0), i_cont_max: None, p_max_watts: Some(0.5) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -20.0,
                t_ambient_max_c: 70.0,
                t_junction_max_c: Some(85.0),
                r_theta_ja_c_per_w: Some(110.0),
                c_th_j_per_c: Some(0.45),
                t_derate_start_c: 40.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &["Models linear track split R_AW = R_total * (1 - wiper), R_WB = R_total * wiper with estimated lumped package heating."],
            &["Uses total power rating rather than per-segment wiper current density (real pots burn out the shorter segment first)."],
            &["Total dissipation > derated 0.5 W, T >= 85 C, or voltage > 200 V overloads the resistive track."],
        ),
    },
    ComponentDef {
        id: "capacitor",
        name: "Ceramic Capacitor",
        short_code: "CAP",
        category: ComponentCategory::Passive,
        description: "Non-polarized ceramic capacitor with configurable series ESR (estimated default).",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 11,
            pins: &TWO_HOLE_ANALOG,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Capacitor { polarized: false },
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_CAP_CERAMIC,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Ceramic (X7R / Class II)",
            "Generic Ceramic Disc / MLCC (50V)",
            "Generic X7R Model (Default ESR 0.05 Ohm Is Estimated / Part-Unspecified)",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(-50.0), v_op_max: Some(50.0), v_abs_max: Some(50.0), i_cont_max: Some(2.0), p_max_watts: None },
            &TOL_CAP_CERAMIC,
            Some(ThermalRatings {
                t_ambient_min_c: -55.0,
                t_ambient_max_c: 125.0,
                t_junction_max_c: Some(125.0),
                r_theta_ja_c_per_w: Some(220.0),
                c_th_j_per_c: Some(0.02),
                t_derate_start_c: 85.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &[
                "Series R_esr + C integrated via Backward Euler companion stamp (G_eq = C / (dt + R_esr*C)); ESR Joule heating P = I^2 * R_esr drives estimated lumped body temperature.",
                "Default 0.05 Ohm ESR and C_th/R_th are estimated generic X7R values because exact ceramic specs depend on package and manufacturer.",
            ],
            &["Uses frequency- and temperature-independent scalar ESR; omits ESL and MLCC DC-bias capacitance loss."],
            &["Exceeding configured v_rating or T >= 125 C breaks down dielectric and trips open-circuit failure."],
        ),
    },
    ComponentDef {
        id: "cap_electrolytic",
        name: "Electrolytic Capacitor",
        short_code: "ECP",
        category: ComponentCategory::Passive,
        description: "Polarized aluminum electrolytic capacitor with configurable ESR (estimated generic default 1.0 Ohm).",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 16,
            pins: &LED_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Capacitor { polarized: true },
            pins: &EPIN_DIODE,
            params: &PARAMS_CAP_ELEC,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Aluminum Electrolytic",
            "Generic Radial Electrolytic (100uF 25V)",
            "Generic Electrolytic Model (Default ESR 1.0 Ohm Is Estimated / Unspecified)",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(-0.5), v_op_max: Some(25.0), v_abs_max: Some(25.0), i_cont_max: Some(2.0), p_max_watts: None },
            &TOL_CAP_ELEC,
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 105.0,
                t_junction_max_c: Some(105.0),
                r_theta_ja_c_per_w: Some(115.0),
                c_th_j_per_c: Some(0.55),
                t_derate_start_c: 85.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &[
                "Series R_esr + Backward Euler capacitance; ripple/charging current dissipates real ESR heat P = I^2 * R_esr in the estimated aluminum-can thermal network.",
                "Default 1.0 Ohm ESR and radial R_theta_JA/C_th are estimated generic values; detects reverse bias < -0.5 V immediately.",
            ],
            &["Scalar ESR does not vary with temperature on unspecified generic electrolytics (unlike Panasonic EEU-FR1E101) and omits DC leakage scaling."],
            &["Reverse voltage > 0.5 V, forward voltage > v_rating, or thermal runaway >= 105 C causes rapid failure."],
        ),
    },
    ComponentDef {
        id: "cap_elec_low_esr",
        name: "Low-ESR Electrolytic (EEU-FR1E101)",
        short_code: "ECP",
        category: ComponentCategory::Passive,
        description: "Panasonic FR-series 100uF 25V low-ESR polarized aluminum electrolytic capacitor (0.13 Ohm @ 100kHz).",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 16,
            pins: &LED_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Capacitor { polarized: true },
            pins: &EPIN_DIODE,
            params: &PARAMS_CAP_ELEC_LOW_ESR,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Panasonic",
            "EEU-FR1E101",
            "Panasonic FR Series Datasheet (100uF 25V): Z_max = 0.13 Ohm @ +20C, 0.43 Ohm @ -10C (100kHz)",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(-0.5), v_op_max: Some(25.0), v_abs_max: Some(25.0), i_cont_max: Some(0.455), p_max_watts: None },
            &TOL_CAP_ELEC,
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 105.0,
                t_junction_max_c: Some(105.0),
                r_theta_ja_c_per_w: Some(115.0), // Typical free-air radial 6.3x11mm empirical estimate (not in FR PDF)
                c_th_j_per_c: Some(0.55),
                t_derate_start_c: 85.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &[
                "Series R_esr + Backward Euler capacitance using Panasonic EEU-FR1E101 datasheet ESR (0.13 Ohm @ +20C, rising to 0.43 Ohm @ -10C below +20C).",
                "ESR ripple dissipation P = I^2 * R_esr(T) heats the can thermal model; temperature bounds (-40 to +105 C) are datasheet-specified while radial R_theta_JA (~115 C/W) and C_th (~0.55 J/C) are geometry-estimated.",
            ],
            &["Models 100kHz datasheet impedance curve below +20 C without adding frequency-dependent 120 Hz tan-delta rise or ultrasonic ESL."],
            &["Reverse voltage > 0.5 V, exceeding 25 V DC, ripple overload, or T >= 105 C degrades electrolyte."],
        ),
    },
    ComponentDef {
        id: "inductor",
        name: "Inductor Coil",
        short_code: "IND",
        category: ComponentCategory::Passive,
        description: "Magnetic flux coil with configurable winding resistance.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 11,
            pins: &TWO_PIN_HORIZ,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Inductor,
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_IND,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Magnetics",
            "Radial/Axial Fixed Inductor (10mH default)",
            "Linear L + Winding R Companion Model",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(120.0), v_abs_max: Some(120.0), i_cont_max: Some(1.5), p_max_watts: Some(1.0) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 125.0,
                t_junction_max_c: Some(125.0),
                r_theta_ja_c_per_w: Some(80.0),
                c_th_j_per_c: Some(0.40),
                t_derate_start_c: 85.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &["Backward Euler companion V = L * dI/dt + I * r_winding; real winding heat P = I^2 * r_winding drives estimated coil thermal model."],
            &["No core magnetic saturation (I_sat), hysteresis/eddy losses, or inter-winding capacitance."],
            &["Current > 1.5 A or winding heating > derated 1.0 W / T >= 125 C triggers open-circuit burnout."],
        ),
    },
    ComponentDef {
        id: "led_red",
        name: "LED (Red 5mm)",
        short_code: "LEDR",
        category: ComponentCategory::Semiconductors,
        description: "Red light-emitting diode solved via Newton-Raphson Shockley model.",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 13,
            pins: &LED_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Led(LedColor::Red),
            pins: &EPIN_DIODE,
            params: &PARAMS_LED_RED,
            max_power_watts: Some(0.1),
        },
        datasheet: make_datasheet(
            "Generic Optoelectronics (GaAsP/AlGaInP)",
            "5mm Through-Hole Red LED (2.0V / 20mA)",
            "Standard 5mm Red LED Datasheet Envelope",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(-5.0), v_op_max: Some(2.4), v_abs_max: Some(5.0), i_cont_max: Some(0.03), p_max_watts: Some(0.1) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 85.0,
                t_junction_max_c: Some(105.0),
                r_theta_ja_c_per_w: Some(350.0),
                c_th_j_per_c: Some(0.018),
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.002),
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &["Shockley exponential PN junction calibrated to V_fwd at I_nom with temperature-dependent V_T = kT/q and -2 mV/C forward-voltage drift."],
            &["Optical binning variance, short-pulse peak current tolerance, and epoxy C_th (~0.018 J/C) are generic 5mm LED approximations."],
            &["Forward current > 1.5 * i_nom, T >= 105 C, or reverse bias > 5 V causes junction burnout."],
        ),
    },
    ComponentDef {
        id: "led_green",
        name: "LED (Green 5mm)",
        short_code: "LEDG",
        category: ComponentCategory::Semiconductors,
        description: "Green light-emitting diode with ~2.2V forward voltage.",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 13,
            pins: &LED_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Led(LedColor::Green),
            pins: &EPIN_DIODE,
            params: &PARAMS_LED_GREEN,
            max_power_watts: Some(0.1),
        },
        datasheet: make_datasheet(
            "Generic Optoelectronics (GaP/InGaN)",
            "5mm Through-Hole Green LED (2.2V / 20mA)",
            "Standard 5mm Green LED Datasheet Envelope",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(-5.0), v_op_max: Some(2.6), v_abs_max: Some(5.0), i_cont_max: Some(0.03), p_max_watts: Some(0.1) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 85.0,
                t_junction_max_c: Some(105.0),
                r_theta_ja_c_per_w: Some(350.0),
                c_th_j_per_c: Some(0.018),
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.002),
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &["Shockley exponential PN junction calibrated to V_fwd at I_nom with temperature-dependent V_T = kT/q and -2 mV/C forward-voltage drift."],
            &["No V_f binning variance or spectral wavelength shift; epoxy C_th (~0.018 J/C) is a generic 5mm approximation."],
            &["Forward current > 1.5 * i_nom, T >= 105 C, or reverse bias > 5 V causes burnout."],
        ),
    },
    ComponentDef {
        id: "led_yellow",
        name: "LED (Yellow 5mm)",
        short_code: "LEDY",
        category: ComponentCategory::Semiconductors,
        description: "Yellow light-emitting diode with ~2.1V forward voltage.",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 13,
            pins: &LED_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Led(LedColor::Yellow),
            pins: &EPIN_DIODE,
            params: &PARAMS_LED_YELLOW,
            max_power_watts: Some(0.1),
        },
        datasheet: make_datasheet(
            "Generic Optoelectronics (GaAsP)",
            "5mm Through-Hole Yellow LED (2.1V / 20mA)",
            "Standard 5mm Yellow LED Datasheet Envelope",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(-5.0), v_op_max: Some(2.5), v_abs_max: Some(5.0), i_cont_max: Some(0.03), p_max_watts: Some(0.1) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 85.0,
                t_junction_max_c: Some(105.0),
                r_theta_ja_c_per_w: Some(350.0),
                c_th_j_per_c: Some(0.018),
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.002),
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &["Shockley exponential PN junction calibrated to V_fwd at I_nom with temperature-dependent V_T = kT/q and -2 mV/C V_f drift."],
            &["No pulsed overcurrent allowance; epoxy package C_th (~0.018 J/C) is estimated."],
            &["Forward current > 1.5 * i_nom, T >= 105 C, or reverse bias > 5 V causes open-circuit failure."],
        ),
    },
    ComponentDef {
        id: "led_blue",
        name: "LED (Blue 5mm)",
        short_code: "LEDB",
        category: ComponentCategory::Semiconductors,
        description: "High-brightness blue LED with ~3.1V forward voltage.",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 13,
            pins: &LED_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Led(LedColor::Blue),
            pins: &EPIN_DIODE,
            params: &PARAMS_LED_BLUE,
            max_power_watts: Some(0.12),
        },
        datasheet: make_datasheet(
            "Generic Optoelectronics (InGaN)",
            "5mm Through-Hole Blue LED (3.1V / 20mA)",
            "Standard 5mm InGaN Blue LED Datasheet Envelope",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(-5.0), v_op_max: Some(3.6), v_abs_max: Some(5.0), i_cont_max: Some(0.03), p_max_watts: Some(0.12) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 85.0,
                t_junction_max_c: Some(110.0),
                r_theta_ja_c_per_w: Some(350.0),
                c_th_j_per_c: Some(0.018),
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.0025),
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &["Shockley exponential model scaled to ~3.1V bandgap forward drop at 20 mA with V_T(T) and -2.5 mV/C InGaN temperature drift."],
            &["Ignores sub-threshold faint glow physics below ~2.3 V; epoxy package C_th (~0.018 J/C) is estimated."],
            &["Forward current > 1.5 * i_nom, P > derated 0.12 W, T >= 110 C, or reverse bias > 5 V causes failure."],
        ),
    },
    ComponentDef {
        id: "diode",
        name: "Silicon Diode (1N4148)",
        short_code: "DIO",
        category: ComponentCategory::Semiconductors,
        description: "General-purpose PN junction diode solved via Newton-Raphson.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 8,
            pins: &DIODE_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Diode,
            pins: &EPIN_DIODE,
            params: &PARAMS_DIODE,
            max_power_watts: Some(0.5),
        },
        datasheet: make_datasheet(
            "Vishay / ON Semiconductor",
            "1N4148 (DO-35)",
            "Vishay / ON Semi 1N4148 Fast Switching Diode Datasheet",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(-75.0), v_op_max: Some(1.0), v_abs_max: Some(75.0), i_cont_max: Some(0.3), p_max_watts: Some(0.5) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -65.0,
                t_ambient_max_c: 175.0,
                t_junction_max_c: Some(175.0),
                r_theta_ja_c_per_w: Some(300.0),
                c_th_j_per_c: Some(0.020), // DO-35 still-air tau_th ~ 6 s
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.002),
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &["Shockley exponential junction calibrated to V_f(25C) @ 10 mA + r_series with temperature-dependent V_T = kT/q and -2 mV/C junction drift."],
            &["Does not simulate reverse avalanche breakdown above V_R=75-100 V or 4 ns reverse-recovery transient; uses DO-35 package-averaged tau_th ~ 6 s."],
            &["Forward current > 300 mA, power > derated 500 mW, T >= 175 C, or reverse voltage > 75 V damages diode open."],
        ),
    },
    ComponentDef {
        id: "diode_schottky",
        name: "Schottky Diode (1N5822)",
        short_code: "SCH",
        category: ComponentCategory::Semiconductors,
        description: "Vishay / ON Semiconductor 1N5822 40V 3A low-Vf Schottky barrier rectifier for buck freewheeling.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 10,
            pins: &DIODE_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::SchottkyDiode,
            pins: &EPIN_DIODE,
            params: &PARAMS_SCHOTTKY_DIODE,
            max_power_watts: Some(2.2),
        },
        datasheet: make_datasheet(
            "Vishay / ON Semiconductor",
            "1N5822 (DO-201AD)",
            "Vishay / ON Semi 1N5822 Axial Schottky Barrier Rectifier Datasheet",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(-40.0), v_op_max: Some(0.55), v_abs_max: Some(40.0), i_cont_max: Some(3.0), p_max_watts: Some(2.2) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -65.0,
                t_ambient_max_c: 150.0,
                t_junction_max_c: Some(150.0),
                r_theta_ja_c_per_w: Some(28.0), // DO-201AD axial typical 28 C/W per Vishay/ON Semi datasheet
                c_th_j_per_c: Some(0.25),       // DO-201AD heavy copper lead package tau_th ~ 7 s
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.002),
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &["Shockley Schottky barrier model calibrated to ~0.45 V @ 1 A / 0.525 V max @ 3 A with r_series = 0.04 Ohm and thermal Vf drift (-2 mV/C)."],
            &["Does not simulate reverse leakage runaway near 150 C / 40 V or junction capacitance at >1 MHz."],
            &["Forward current > 3.0 A, power > derated 2.2 W, T >= 150 C, or reverse voltage > 40 V damages diode."],
        ),
    },
    ComponentDef {
        id: "zener_diode",
        name: "Zener Diode",
        short_code: "ZEN",
        category: ComponentCategory::Semiconductors,
        description: "Voltage reference diode with forward conduction and reverse Zener breakdown.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 8,
            pins: &DIODE_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::ZenerDiode,
            pins: &EPIN_DIODE,
            params: &PARAMS_ZENER,
            max_power_watts: Some(0.5),
        },
        datasheet: make_datasheet(
            "Vishay / ON Semiconductor",
            "BZX55C5V1 / 1N5231B Class (0.5W)",
            "500mW DO-35 Zener Reference Diode Class",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(-5.1), v_op_max: Some(0.9), v_abs_max: Some(10.1), i_cont_max: Some(0.15), p_max_watts: Some(0.5) },
            &TOL_ZENER_5P1,
            Some(ThermalRatings {
                t_ambient_min_c: -65.0,
                t_ambient_max_c: 175.0,
                t_junction_max_c: Some(175.0),
                r_theta_ja_c_per_w: Some(300.0),
                c_th_j_per_c: Some(0.020),
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.002),
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &["Forward PN Shockley (V_T(T), -2 mV/C drift) combined with piecewise linear reverse breakdown slope 1/r_series below -V_zener."],
            &["Uses sharp piecewise breakdown knee and fixed V_zener (near 5.1 V zero-tempco point); DO-35 package-averaged tau_th ~ 6 s."],
            &["Power dissipation > derated 0.5 W, current > 150 mA, or T >= 175 C causes thermal failure."],
        ),
    },
    ComponentDef {
        id: "bjt_npn",
        name: "NPN Transistor (2N2222)",
        short_code: "NPN",
        category: ComponentCategory::Semiconductors,
        description: "TO-92 NPN bipolar junction transistor.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 13,
            pins: &THREE_PIN_TRIANGLE,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Bjt { is_npn: true },
            pins: &EPIN_BJT,
            params: &PARAMS_BJT,
            max_power_watts: Some(0.625),
        },
        datasheet: make_datasheet(
            "ON Semiconductor",
            "PN2222A / P2N2222A (TO-92)",
            "ON Semi PN2222A General-Purpose NPN Datasheet",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(0.0), v_op_max: Some(40.0), v_abs_max: Some(40.0), i_cont_max: Some(0.6), p_max_watts: Some(0.625) },
            &TOL_BJT_BETA,
            Some(ThermalRatings {
                t_ambient_min_c: -55.0,
                t_ambient_max_c: 150.0,
                t_junction_max_c: Some(150.0),
                r_theta_ja_c_per_w: Some(200.0),
                c_th_j_per_c: Some(0.050), // TO-92 ~ 10 s still-air tau
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.002),
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &["Two-diode Ebers-Moll transport model with V_T(T) = kT/q and -2 mV/C V_BE temperature dependence."],
            &["Constant user beta (no high-current beta rolloff or Early voltage V_AF tilt); TO-92 C_th ~ 0.05 J/C is geometry-derived."],
            &["I_C > 600 mA, V_CE > 40 V, P_D > derated 625 mW, or T >= 150 C causes thermal destruction."],
        ),
    },
    ComponentDef {
        id: "bjt_pnp",
        name: "PNP Transistor (2N3906)",
        short_code: "PNP",
        category: ComponentCategory::Semiconductors,
        description: "TO-92 PNP bipolar junction transistor.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 13,
            pins: &THREE_PIN_TRIANGLE,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Bjt { is_npn: false },
            pins: &EPIN_BJT,
            params: &PARAMS_BJT,
            max_power_watts: Some(0.625),
        },
        datasheet: make_datasheet(
            "ON Semiconductor",
            "2N3906 (TO-92)",
            "ON Semi 2N3906 General-Purpose PNP Datasheet",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(0.0), v_op_max: Some(40.0), v_abs_max: Some(40.0), i_cont_max: Some(0.2), p_max_watts: Some(0.625) },
            &TOL_BJT_BETA,
            Some(ThermalRatings {
                t_ambient_min_c: -55.0,
                t_ambient_max_c: 150.0,
                t_junction_max_c: Some(150.0),
                r_theta_ja_c_per_w: Some(200.0),
                c_th_j_per_c: Some(0.050),
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: Some(-0.002),
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &["Complementary Ebers-Moll PNP transport model with V_T(T) = kT/q and -2 mV/C V_EB temperature dependence."],
            &["Does not vary hFE across collector current decades or simulate 5 V V_EBO breakdown; TO-92 C_th ~ 0.05 J/C is geometry-derived."],
            &["Collector current > 200 mA, |V_CE| > 40 V, P_D > derated 625 mW, or T >= 150 C triggers overload burnout."],
        ),
    },
    ComponentDef {
        id: "mosfet_n",
        name: "N-Channel MOSFET",
        short_code: "FET",
        category: ComponentCategory::Semiconductors,
        description: "Enhancement-mode N-channel power MOSFET.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 20,
            pins: &THREE_PIN_TRIANGLE,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Mosfet { is_n_channel: true },
            pins: &EPIN_MOSFET,
            params: &PARAMS_MOSFET,
            max_power_watts: Some(2.0),
        },
        datasheet: make_datasheet(
            "Generic Power Semiconductor",
            "Generic TO-220 Enhancement N-MOSFET",
            "Shichman-Hodges Level-1 Behavioral MOSFET",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(0.0), v_op_max: Some(60.0), v_abs_max: Some(60.0), i_cont_max: Some(5.0), p_max_watts: Some(2.0) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -55.0,
                t_ambient_max_c: 150.0,
                t_junction_max_c: Some(150.0),
                r_theta_ja_c_per_w: Some(62.5),
                c_th_j_per_c: Some(0.72), // unheatsinked TO-220 ~ 45 s
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::GenericEstimated,
            }),
            &["Level-1 triode/saturation square-law derived from rds_on & v_th, plus intrinsic S-to-D body diode & 1 GOhm gate isolation."],
            &["No Miller gate-drain capacitance (C_gd/C_iss) switching delay, sub-threshold conduction, or Rds(on) positive tempco."],
            &["Power > derated 2.0 W (unheatsinked TO-220), T >= 150 C, I_D > 5 A, or V_DS > 60 V causes failure."],
        ),
    },
    ComponentDef {
        id: "spst_switch",
        name: "SPST Toggle Switch",
        short_code: "SW1",
        category: ComponentCategory::Switches,
        description: "Latching single-pole single-throw mechanical switch (click in workspace/inspector).",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 12,
            pins: &TWO_PIN_HORIZ,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Switch { momentary: false },
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_SWITCH,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Electro-Mechanical",
            "Miniature SPST Toggle Switch",
            "Contact Conductance Model (30V DC / 2A)",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(30.0), v_abs_max: Some(30.0), i_cont_max: Some(2.0), p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Switches cleanly between configurable r_on (default 10 mOhm) and 1 GOhm open state."],
            &["Zero contact bounce, inductive arcing, or dry-circuit contact oxidation."],
            &["Contact current > 2.0 A or open voltage > 30 V overloads contacts."],
        ),
    },
    ComponentDef {
        id: "spdt_switch",
        name: "SPDT Slide Switch",
        short_code: "SPDT",
        category: ComponentCategory::Switches,
        description: "Single-pole double-throw selector switch (COM -> NC or NO).",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 13,
            pins: &THREE_PIN_TRIANGLE,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::SpdtSwitch,
            pins: &EPIN_SPDT,
            params: &PARAMS_SPDT,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Electro-Mechanical",
            "Miniature PCB Slide Switch (C&K OS Class)",
            "Break-Before-Make Ideal Selector Model (30V / 0.3A)",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(30.0), v_abs_max: Some(30.0), i_cont_max: Some(0.3), p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Bridges COM to NC or NO at 10 mOhm while holding idle throw at 1 GOhm."],
            &["Instantaneous break-before-make state change with no contact bounce."],
            &["Current > 300 mA or voltage > 30 V stresses miniature slide contacts."],
        ),
    },
    ComponentDef {
        id: "pushbutton",
        name: "Tactile Pushbutton",
        short_code: "BTN",
        category: ComponentCategory::Switches,
        description: "Tactile 2-pin normally-open pushbutton switch.",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 11,
            pins: &TWO_HOLE_ANALOG,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Switch { momentary: true },
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_SWITCH,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Electro-Mechanical (B3F Class)",
            "6x6mm Tactile Dome Pushbutton (24V / 50mA)",
            "Standard Tactile Switch Rating (50 mA resistive)",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(24.0), v_abs_max: Some(24.0), i_cont_max: Some(0.05), p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Clean 10 mOhm closed / 1 GOhm open mechanical dome contact."],
            &["No 5-15 ms real mechanical contact bounce (critical in sequential counter debugging)."],
            &["Current > 50 mA (e.g., switching motors directly) or voltage > 24 V overloads miniature dome."],
        ),
    },
    ComponentDef {
        id: "dip_switch_4",
        name: "4-Way DIP Switch",
        short_code: "DIP4",
        category: ComponentCategory::Switches,
        description: "Breadboard-compatible 8-pin 4-channel DIP switch bank.",
        footprint: PhysicalFootprint {
            size: GridSize::new(4, 4),
            body_height_px: 12,
            pins: &EIGHT_PIN_DIP,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::DipSwitch4,
            pins: &EPIN_DIP8_ANALOG,
            params: &PARAMS_DIP4,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Generic Electro-Mechanical (CTS 206 Class)",
            "4-Position 0.3-inch DIP Switch Bank",
            "Standard 24V / 100mA Steady Carry DIP Rating",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(24.0), v_abs_max: Some(24.0), i_cont_max: Some(0.1), p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Four isolated opposing pin pairs switching cleanly between 10 mOhm and 1 GOhm."],
            &["No hot-switching arc wear differentiation (real 25 mA switching vs 100 mA carry)."],
            &["Exceeding 100 mA or 24 V stresses signal contacts."],
        ),
    },
    ComponentDef {
        id: "voltmeter",
        name: "DC Voltmeter",
        short_code: "VMT",
        category: ComponentCategory::Instruments,
        description: "High-impedance (100 MOhm) differential voltage measurement probe.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 17,
            pins: &BATTERY_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Voltmeter,
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_EMPTY,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Bench Instrument",
            "Ideal Voltmeter Probe (100 MOhm)",
            "High-Impedance Test Instrument Model",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: None, v_abs_max: None, i_cont_max: None, p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Fixed 100 MOhm differential input impedance (exceeds typical 10 MOhm handheld DMM)."],
            &["Does not saturate/clip, model probe capacitance, or switch auto-ranging burden impedance."],
            FAIL_NONE,
        ),
    },
    ComponentDef {
        id: "ammeter",
        name: "DC Ammeter",
        short_code: "AMT",
        category: ComponentCategory::Instruments,
        description: "Low-impedance (1 mOhm shunt) series current meter.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 17,
            pins: &BATTERY_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Ammeter,
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_EMPTY,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Bench Instrument",
            "Ideal Ammeter Shunt (1 mOhm)",
            "Ultra-Low Burden Series Current Shunt",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: None, v_abs_max: None, i_cont_max: None, p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Stamps 1 mOhm branch sensor element in series."],
            &["Does not blow an internal fuse (typical 400 mA / 10 A bench DMM fuses) if shorted across a battery."],
            FAIL_NONE,
        ),
    },
    ComponentDef {
        id: "multimeter",
        name: "Bench Multimeter",
        short_code: "DMM",
        category: ComponentCategory::Instruments,
        description: "Digital multimeter probe measuring differential voltage, current, and power.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 18,
            pins: &BATTERY_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Multimeter,
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_EMPTY,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Bench Instrument",
            "In-Circuit Digital Multimeter Probe",
            "High-Impedance (100 MOhm) Probe Abstraction",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: None, v_abs_max: None, i_cont_max: None, p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["High-Z 100 MOhm differential input sensing branch voltage."],
            &["No internal input protection fuse or ADC quantization noise."],
            FAIL_NONE,
        ),
    },
    ComponentDef {
        id: "oscilloscope_probe",
        name: "Oscilloscope Probe",
        short_code: "OSC",
        category: ComponentCategory::Instruments,
        description: "High-impedance waveform probe feeding the bottom-panel oscilloscope trace.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 17,
            pins: &BATTERY_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::OscilloscopeProbe,
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_EMPTY,
            max_power_watts: None,
        },
        datasheet: make_datasheet(
            "Bench Instrument",
            "Ideal 1x/10x Scope Probe (100 MOhm)",
            "Zero-Capacitance Time-Domain Probe",
            ModelFidelity::Ideal,
            ElectricalEnvelope { v_op_min: None, v_op_max: None, v_abs_max: None, i_cont_max: None, p_max_watts: None },
            &TOL_EMPTY,
            None,
            &["Samples node difference at 100 MOhm per transient time step."],
            &["Omits 10-15 pF probe tip capacitance and bandwidth roll-off."],
            FAIL_NONE,
        ),
    },
    ComponentDef {
        id: "transformer",
        name: "Step-Down Transformer",
        short_code: "XFM",
        category: ComponentCategory::AcTransformers,
        description: "Magnetically coupled 4-terminal transformer with turns ratio Np:Ns.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 22,
            pins: &FOUR_PIN_QUAD,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Transformer,
            pins: &EPIN_TRANSFORMER,
            params: &PARAMS_XFMR,
            max_power_watts: Some(15.0),
        },
        datasheet: make_datasheet(
            "Generic Magnetics",
            "50/60Hz Step-Down Iron-Core Transformer (15VA Ref)",
            "Idealized Coupled Winding Turns-Ratio Model",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(250.0), v_abs_max: Some(250.0), i_cont_max: Some(2.0), p_max_watts: Some(15.0) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: -10.0, t_ambient_max_c: 85.0, t_junction_max_c: Some(115.0), r_theta_ja_c_per_w: Some(25.0), c_th_j_per_c: Some(8.0), t_derate_start_c: 40.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::GenericEstimated }),
            &["Enforces ideal voltage/current reflection scaled by coupling factor, with 5 kOhm primary magnetizing shunt and 0.2 Ohm secondary series R."],
            &["Does not block steady DC offset mathematically through Faraday flux collapse or model core B-H saturation."],
            &["Secondary overload > 2.0 A, power > 15 W, or primary > 250 V fails open."],
        ),
    },
    ComponentDef {
        id: "opamp",
        name: "Operational Amplifier",
        short_code: "OPA",
        category: ComponentCategory::OpAmps,
        description: "5-pin differential amplifier with rail clamping and open-loop gain.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 12,
            pins: &FIVE_PIN_OPAMP,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::OpAmp,
            pins: &EPIN_OPAMP,
            params: &PARAMS_OPAMP,
            max_power_watts: Some(0.5),
        },
        datasheet: make_datasheet(
            "Generic Analog IC",
            "5-Pin Behavioral Op-Amp (Rail-to-Rail Swing)",
            "Macro-Model Linear + Rail Clamp Behavioral Spec",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(1.0), v_op_max: Some(18.0), v_abs_max: Some(18.0), i_cont_max: Some(0.2), p_max_watts: Some(0.5) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: -40.0, t_ambient_max_c: 85.0, t_junction_max_c: Some(150.0), r_theta_ja_c_per_w: Some(120.0), c_th_j_per_c: None, t_derate_start_c: 25.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::GenericEstimated }),
            &["Piecewise linear high-gain differential core (default A_OL=100,000, R_out=50 Ohm) clamped to [V- + 0.05 V, V+ - 0.05 V]."],
            &["No gain-bandwidth product (GBW) roll-off, slew-rate limit in V/us, quiescent power draw (no self-heating), or output current limiting."],
            &["Supply span > 18 V overloads the IC."],
        ),
    },
    ComponentDef {
        id: "ic_555",
        name: "NE555 Timer IC",
        short_code: "555",
        category: ComponentCategory::OpAmps,
        description: "Standard 0.3-inch 8-pin DIP timer IC (fits directly across breadboard trench).",
        footprint: PhysicalFootprint {
            size: GridSize::new(4, 4),
            body_height_px: 12,
            pins: &EIGHT_PIN_DIP,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Timer555,
            pins: &EPIN_555,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(0.6),
        },
        datasheet: make_datasheet(
            "Texas Instruments",
            "NE555P (PDIP-8)",
            "TI NE555 Precision Timers Datasheet (SLFS022I)",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(4.5), v_op_max: Some(16.0), v_abs_max: Some(18.0), i_cont_max: Some(0.2), p_max_watts: Some(0.6) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: 0.0, t_ambient_max_c: 70.0, t_junction_max_c: Some(150.0), r_theta_ja_c_per_w: Some(85.0), c_th_j_per_c: None, t_derate_start_c: 25.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::DatasheetSpecified }),
            &["Models internal 5k-5k-5k resistor ladder (1/3 & 2/3 Vcc), SR comparator latch, DISCH open-collector pull-down (~10 Ohm), & bipolar output drop (Vcc - 1.1 V)."],
            &["Output stage power/quiescent heating is not dynamically integrated; ignores 100 ns propagation & bipolar cross-conduction spikes."],
            &["Supply V_CC > 18 V causes IC failure."],
        ),
    },
    ComponentDef {
        id: "gate_nand",
        name: "2-Input NAND Gate",
        short_code: "NAN",
        category: ComponentCategory::DigitalLogic,
        description: "CMOS 5V digital NAND gate.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 11,
            pins: &THREE_PIN_TRIANGLE,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::DigitalGate(GateKind::Nand),
            pins: &EPIN_GATE_2,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(0.25),
        },
        datasheet: make_datasheet(
            "Generic 5V CMOS (74HC00 Class)",
            "2-Input CMOS 5V NAND Gate",
            "Fixed 5V Threshold Digital Behavioral Model",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(2.0), v_op_max: Some(6.0), v_abs_max: Some(7.0), i_cont_max: Some(0.05), p_max_watts: Some(0.25) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: -40.0, t_ambient_max_c: 85.0, t_junction_max_c: Some(150.0), r_theta_ja_c_per_w: Some(125.0), c_th_j_per_c: None, t_derate_start_c: 25.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::GenericEstimated }),
            &["Evaluates NAND at 2.5 V input threshold with 50 Ohm active push-pull output to 5.0 V or 0.0 V (unconnected inputs pulled down via 10 MOhm)."],
            &["Omits explicit VCC/GND power rails (fixed 5V swing), ns propagation delay, and dynamic switching heating."],
            &["Terminal overvoltage > 6 V causes damage."],
        ),
    },
    ComponentDef {
        id: "gate_and",
        name: "2-Input AND Gate",
        short_code: "AND",
        category: ComponentCategory::DigitalLogic,
        description: "CMOS 5V digital AND gate.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 3),
            body_height_px: 11,
            pins: &THREE_PIN_TRIANGLE,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::DigitalGate(GateKind::And),
            pins: &EPIN_GATE_2,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(0.25),
        },
        datasheet: make_datasheet(
            "Generic 5V CMOS (74HC08 Class)",
            "2-Input CMOS 5V AND Gate",
            "Fixed 5V Threshold Digital Behavioral Model",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(2.0), v_op_max: Some(6.0), v_abs_max: Some(7.0), i_cont_max: Some(0.05), p_max_watts: Some(0.25) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: -40.0, t_ambient_max_c: 85.0, t_junction_max_c: Some(150.0), r_theta_ja_c_per_w: Some(125.0), c_th_j_per_c: None, t_derate_start_c: 25.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::GenericEstimated }),
            &["Evaluates AND at 2.5 V input threshold with 50 Ohm output driver between 0 V and 5 V."],
            &["Omits VCC/GND rail pins, propagation delay, ESD clamp diodes to rails, and dynamic IC heating."],
            &["Terminal overvoltage > 6 V causes failure."],
        ),
    },
    ComponentDef {
        id: "gate_not",
        name: "Inverter (NOT Gate)",
        short_code: "NOT",
        category: ComponentCategory::DigitalLogic,
        description: "CMOS 5V digital inverter gate.",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 10,
            pins: &TWO_HOLE_ANALOG,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::DigitalGate(GateKind::Not),
            pins: &EPIN_GATE_NOT,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(0.25),
        },
        datasheet: make_datasheet(
            "Generic 5V CMOS (74HC04 Class)",
            "Single CMOS 5V Inverter Gate",
            "Fixed 5V Threshold Digital Behavioral Model",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(2.0), v_op_max: Some(6.0), v_abs_max: Some(7.0), i_cont_max: Some(0.05), p_max_watts: Some(0.25) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: -40.0, t_ambient_max_c: 85.0, t_junction_max_c: Some(150.0), r_theta_ja_c_per_w: Some(125.0), c_th_j_per_c: None, t_derate_start_c: 25.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::GenericEstimated }),
            &["Inverts input relative to 2.5 V switching threshold with 50 Ohm push-pull 0/5 V output."],
            &["No linear transfer transition region around 2.5 V or dynamic IC self-heating."],
            &["Terminal overvoltage > 6 V causes damage."],
        ),
    },
    ComponentDef {
        id: "ldr_sensor",
        name: "Photoresistor (LDR)",
        short_code: "LDR",
        category: ComponentCategory::SensorsActuators,
        description: "Light-dependent resistive sensor (resistance drops as illumination increases).",
        footprint: PhysicalFootprint {
            size: GridSize::new(2, 1),
            body_height_px: 8,
            pins: &TWO_HOLE_ANALOG,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor),
            pins: &EPIN_TWO_ANALOG,
            params: &PARAMS_LDR,
            max_power_watts: Some(0.2),
        },
        datasheet: make_datasheet(
            "Generic Optoelectronics (GL5528 Class)",
            "CdS Light-Dependent Resistor (LDR)",
            "Empirical Illumination-to-Resistance Curve",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: None, v_op_max: Some(100.0), v_abs_max: Some(150.0), i_cont_max: None, p_max_watts: Some(0.1) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: -30.0, t_ambient_max_c: 70.0, t_junction_max_c: Some(75.0), r_theta_ja_c_per_w: Some(250.0), c_th_j_per_c: Some(0.03), t_derate_start_c: 25.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::GenericEstimated }),
            &["Maps illumination (0-100%) to resistance between ~250 Ohm (bright) and ~200 kOhm (dark), with estimated lumped CdS cell heating."],
            &["Does not simulate CdS rise/fall light-adaptation memory lag (~20-30 ms)."],
            &["Exceeding derated 0.1 W, T >= 75 C, or 100 V overheats photocell film."],
        ),
    },
    ComponentDef {
        id: "dc_motor",
        name: "Brushed DC Motor",
        short_code: "MTR",
        category: ComponentCategory::SensorsActuators,
        description: "Vertically mounted brushed DC hobby motor with armature resistance, back-EMF, and nominal RPM rating.",
        footprint: PhysicalFootprint {
            size: GridSize::new(3, 1),
            body_height_px: 38,
            pins: &MOTOR_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::DcMotor,
            pins: &EPIN_MOTOR,
            params: &PARAMS_MOTOR,
            max_power_watts: Some(12.0),
        },
        datasheet: make_datasheet(
            "Generic Hobby Electro-Mechanical",
            "Small 130/260-Size Brushed Permanent-Magnet DC Motor",
            "Armature R + First-Order Back-EMF Behavioral Model",
            ModelFidelity::BehavioralApproximation,
            ElectricalEnvelope { v_op_min: Some(1.0), v_op_max: Some(9.0), v_abs_max: Some(12.0), i_cont_max: Some(2.5), p_max_watts: Some(12.0) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: -10.0, t_ambient_max_c: 65.0, t_junction_max_c: Some(110.0), r_theta_ja_c_per_w: Some(15.0), c_th_j_per_c: Some(12.0), t_derate_start_c: 25.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::GenericEstimated }),
            &["Series armature resistance (default 3.5 Ohm) + back-EMF source scaling operating RPM linearly with terminal voltage / v_nominal * rpm_nominal; armature copper loss I^2*R_arm heats estimated housing thermal mass."],
            &["No armature inductance L_a (commutator spikes), static friction deadband (< ~0.5 V), or mechanical shaft load torque input."],
            &["Stalled or overdriven current > 2.5 A, power > 12 W, or armature temp >= 110 C burns windings."],
        ),
    },
    ComponentDef {
        id: "mcu_8pin",
        name: "8-Pin Microcontroller",
        short_code: "MCU",
        category: ComponentCategory::Microcontrollers,
        description: "Breadboard-compatible 8-pin DIP microcontroller (GPIO, PWM, ADC).",
        footprint: PhysicalFootprint {
            size: GridSize::new(4, 4),
            body_height_px: 12,
            pins: &EIGHT_PIN_DIP,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::Microcontroller,
            pins: &EPIN_MCU_8,
            params: &PARAMS_MCU,
            max_power_watts: Some(0.5),
        },
        datasheet: make_datasheet(
            "Microchip (Placeholder Layout)",
            "DIP-8 MCU Package (ATtiny85 Form Factor)",
            "Preview Footprint Only — Firmware Engine Deferred",
            ModelFidelity::PreviewOnly,
            ElectricalEnvelope { v_op_min: Some(2.7), v_op_max: Some(5.5), v_abs_max: Some(6.0), i_cont_max: Some(0.2), p_max_watts: Some(0.5) },
            &TOL_EMPTY,
            Some(ThermalRatings { t_ambient_min_c: -40.0, t_ambient_max_c: 85.0, t_junction_max_c: Some(150.0), r_theta_ja_c_per_w: Some(100.0), c_th_j_per_c: None, t_derate_start_c: 25.0, tcr_ppm_per_c: None, vf_tempco_v_per_c: None, provenance: ThermalProvenance::GenericEstimated }),
            &["Physical 0.3-inch DIP-8 breadboard placement & pin role labels only."],
            &["Explicitly UNSUPPORTED in MNA solver: does not stamp power draw or run GPIO/PWM/ADC firmware."],
            &["No electrical failure simulation while in Preview Only state."],
        ),
    },
    ComponentDef {
        id: "arduino_uno_r3",
        name: "Arduino Uno R3",
        short_code: "UNO",
        category: ComponentCategory::Microcontrollers,
        description: "Arduino Uno R3 Rev3 board powered by a cycle-accurate 16 MHz ATmega328P AVR core, onboard 5V/3.3V regulators, D13 LED, and MNA-coupled GPIO/PWM/ADC/UART pins.",
        footprint: PhysicalFootprint {
            size: GridSize::new(18, 9),
            body_height_px: 18,
            pins: &UNO_R3_PINS,
        },
        electrical: ElectricalSpec {
            model: ElectricalModelKind::ArduinoUnoR3,
            pins: &EPIN_UNO_R3,
            params: &PARAMS_EMPTY,
            max_power_watts: Some(0.5),
        },
        datasheet: make_datasheet(
            "Microchip / Arduino",
            "ATmega328P / Uno R3 Rev3",
            "Microchip ATmega328P (DS40002061) & Arduino Uno R3 Rev3 Schematic",
            ModelFidelity::DatasheetBacked,
            ElectricalEnvelope { v_op_min: Some(2.7), v_op_max: Some(5.5), v_abs_max: Some(20.0), i_cont_max: Some(0.20), p_max_watts: Some(0.5) },
            &TOL_EMPTY,
            Some(ThermalRatings {
                t_ambient_min_c: -40.0,
                t_ambient_max_c: 85.0,
                t_junction_max_c: Some(105.0),
                r_theta_ja_c_per_w: Some(65.0),
                c_th_j_per_c: Some(0.45),
                t_derate_start_c: 25.0,
                tcr_ppm_per_c: None,
                vf_tempco_v_per_c: None,
                provenance: ThermalProvenance::DatasheetPlusDerivedTau,
            }),
            &[
                "Requires an actual electrical power source + GND return: USB 5V Supply to USB 5V (Pin 29), external 5V to +5V (Pin 19), or 7-12V to VIN (Pin 22). Unpowered boards execute 0 instructions.",
                "Models Uno R3 power stage: NCP1117ST50T3G 5V LDO (1.1V dropout, 5mA Iq), LP2985-33DBVR 3.3V LDO, U5A/FDN340P auto-switchover at VIN >= 6.6V, XF1 500mA polyfuse, and 2.7V BOD reset.",
                "Executes compiled ATmega328P AVR machine instructions (.hex/.elf or compiled C++) at 16 MHz; GPIO pins present Thevenin drivers (~28 Ohm push-pull, ~35k Ohm pull-up, 1 GOhm Hi-Z).",
            ],
            &[
                "PWM outputs (OC0A/B, OC1A/B, OC2A/B) apply cycle-averaged DC targets during slower UI transient steps; hardware I2C/SPI bitstreams and EEPROM endurance are not modeled.",
                "Compiling new C/C++ sketches requires an external system installation of arduino-cli or avr-gcc + avr-libc; precompiled HEX/ELF binaries and built-in examples execute everywhere.",
            ],
            &[
                "VCC < 2.7V holds ATmega328P in Brown-Out Reset; GPIO > 40 mA per pin, total > 200 mA, VIN > 20 V, VCC > 6.0 V, or reverse polarity triggers fault/stress.",
            ],
        ),
    },
];

pub static BENCH_POWER_SUPPLY_DEF: ComponentDef = ComponentDef {
    id: "bench_power_supply",
    name: "Lab Bench Power Supply",
    short_code: "PSU",
    category: ComponentCategory::Power,
    description: "Built-in regulated laboratory bench power supply with CV/CC current limiting.",
    footprint: PhysicalFootprint {
        size: GridSize::new(5, 3),
        body_height_px: 26,
        pins: &BENCH_PSU_PINS,
    },
    electrical: ElectricalSpec {
        model: ElectricalModelKind::BenchPowerSupply,
        pins: &EPIN_DC_SOURCE,
        params: &PARAMS_BENCH_PSU,
        max_power_watts: None,
    },
    datasheet: make_datasheet(
        "PixelCircuit Lab Instrument",
        "Integrated CC/CV Bench Supply (0-30V / 5A)",
        "Built-in Constant-Voltage / Constant-Current Model",
        ModelFidelity::BehavioralApproximation,
        ElectricalEnvelope { v_op_min: Some(0.0), v_op_max: Some(30.0), v_abs_max: Some(30.0), i_cont_max: Some(5.0), p_max_watts: Some(150.0) },
        &TOL_EMPTY,
        None,
        &["Provides floating DC rail anchored at (-) when no explicit GND part is placed; enforces CC foldback above i_limit."],
        &["No switch-on soft-start ramp, output capacitance surge, or thermal chassis shutdown."],
        &["Output overload above configured i_limit enters protective CC foldback (excessive fault triggers stress warning)."],
    ),
};

pub struct ComponentCatalog {
    defs: Vec<ComponentDef>,
}

impl Default for ComponentCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl ComponentCatalog {
    pub fn new() -> Self {
        Self {
            defs: BUILTIN_DEFS.to_vec(),
        }
    }

    pub fn all(&self) -> &[ComponentDef] {
        &self.defs
    }

    pub fn by_id(&self, id: &str) -> Option<&ComponentDef> {
        if id == BENCH_POWER_SUPPLY_DEF.id {
            return Some(&BENCH_POWER_SUPPLY_DEF);
        }
        self.defs.iter().find(|d| d.id == id)
    }

    pub fn search<'a>(
        &'a self,
        query: &str,
        category: Option<ComponentCategory>,
    ) -> Vec<&'a ComponentDef> {
        let q = query.trim().to_ascii_lowercase();
        self.defs
            .iter()
            .filter(|def| {
                let cat_ok = category.map_or(true, |c| def.category == c);
                if !cat_ok {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                def.name.to_ascii_lowercase().contains(&q)
                    || def.short_code.to_ascii_lowercase().contains(&q)
                    || def.id.to_ascii_lowercase().contains(&q)
                    || def.description.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }
}
