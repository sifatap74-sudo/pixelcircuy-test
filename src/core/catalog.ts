import { CardinalDir, GridSize } from './coord';
import {
  DatasheetSpec,
  LinearRegulatorModel,
  ModelFidelity,
  SwitchingRegulatorModel,
  ThermalProvenance,
  ThermalRatings,
  ToleranceSpec,
  makeDatasheet,
} from './datasheet';
import {
  ComponentCategory,
  ElectricalModelKind,
  ElectricalPinSpec,
  ElectricalSpec,
  GateKind,
  LedColor,
  LogicFamily,
  ParamSpec,
  ParamUnit,
  PinDomain,
  TransducerKind,
} from './electrical';
import { PhysicalFootprint, PinGeometry } from './geometry';

export interface ComponentDef {
  id: string;
  name: string;
  shortCode: string;
  category: ComponentCategory;
  description: string;
  footprint: PhysicalFootprint;
  electrical: ElectricalSpec;
  datasheet: DatasheetSpec;
}

const ZERO_PINS: PinGeometry[] = [];
const TWO_PIN_HORIZ: PinGeometry[] = [
  { id: 1, name: 'A', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: 'B', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.East },
];
const BATTERY_PINS: PinGeometry[] = [
  { id: 1, name: '-', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: '+', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.East },
];
const LED_PINS: PinGeometry[] = [
  { id: 1, name: 'A+', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: 'K-', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.East },
];
const DIODE_PINS: PinGeometry[] = [
  { id: 1, name: 'A+', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: 'K-', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.East },
];
const TWO_HOLE_ANALOG: PinGeometry[] = [
  { id: 1, name: 'A', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: 'B', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.East },
];
const MOTOR_PINS: PinGeometry[] = [
  { id: 1, name: '+', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: '-', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.East },
];
const ONE_PIN_GND: PinGeometry[] = [
  { id: 1, name: 'GND', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.North },
];
const BENCH_PSU_PINS: PinGeometry[] = [
  { id: 1, name: '-', localPos: { x: 4, y: 2 }, exitDir: CardinalDir.East },
  { id: 2, name: '+', localPos: { x: 4, y: 0 }, exitDir: CardinalDir.East },
];
const THREE_PIN_TRIANGLE: PinGeometry[] = [
  { id: 1, name: '1', localPos: { x: 0, y: 1 }, exitDir: CardinalDir.West },
  { id: 2, name: '2', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.East },
  { id: 3, name: '3', localPos: { x: 2, y: 2 }, exitDir: CardinalDir.East },
];
const THREE_PIN_INLINE_BJT_EBC: PinGeometry[] = [
  { id: 3, name: 'E', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.South },
  { id: 1, name: 'B', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.South },
  { id: 2, name: 'C', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.South },
];
const THREE_PIN_INLINE_MOSFET_GDS: PinGeometry[] = [
  { id: 1, name: 'G', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.South },
  { id: 2, name: 'D', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.South },
  { id: 3, name: 'S', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.South },
];
const THREE_PIN_INLINE_7805: PinGeometry[] = [
  { id: 1, name: 'IN', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.South },
  { id: 2, name: 'GND', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.South },
  { id: 3, name: 'OUT', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.South },
];
const THREE_PIN_INLINE_LM317: PinGeometry[] = [
  { id: 1, name: 'ADJ', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.South },
  { id: 2, name: 'OUT', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.South },
  { id: 3, name: 'IN', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.South },
];
const THREE_PIN_INLINE_AMS1117: PinGeometry[] = [
  { id: 1, name: 'GND', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.South },
  { id: 2, name: 'OUT', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.South },
  { id: 3, name: 'IN', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.South },
];
const FIVE_PIN_INLINE_LM2596: PinGeometry[] = [
  { id: 1, name: 'VIN', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.South },
  { id: 2, name: 'OUT', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.South },
  { id: 3, name: 'GND', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.South },
  { id: 4, name: 'FB', localPos: { x: 3, y: 0 }, exitDir: CardinalDir.South },
  { id: 5, name: 'ON/OFF', localPos: { x: 4, y: 0 }, exitDir: CardinalDir.South },
];
const FOUR_PIN_QUAD: PinGeometry[] = [
  { id: 1, name: 'P1', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: 'P2', localPos: { x: 0, y: 2 }, exitDir: CardinalDir.West },
  { id: 3, name: 'S1', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.East },
  { id: 4, name: 'S2', localPos: { x: 2, y: 2 }, exitDir: CardinalDir.East },
];
const THREE_PIN_PIR: PinGeometry[] = [
  { id: 1, name: 'VCC', localPos: { x: 0, y: 2 }, exitDir: CardinalDir.South },
  { id: 2, name: 'OUT', localPos: { x: 1, y: 2 }, exitDir: CardinalDir.South },
  { id: 3, name: 'GND', localPos: { x: 2, y: 2 }, exitDir: CardinalDir.South },
];
const FOUR_PIN_OPTICAL_MOTION: PinGeometry[] = [
  { id: 1, name: 'VCC', localPos: { x: 0, y: 2 }, exitDir: CardinalDir.South },
  { id: 2, name: 'DO', localPos: { x: 1, y: 2 }, exitDir: CardinalDir.South },
  { id: 3, name: 'AO', localPos: { x: 2, y: 2 }, exitDir: CardinalDir.South },
  { id: 4, name: 'GND', localPos: { x: 3, y: 2 }, exitDir: CardinalDir.South },
];
const FIVE_PIN_OPAMP: PinGeometry[] = [
  { id: 1, name: 'IN+', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: 'IN-', localPos: { x: 0, y: 2 }, exitDir: CardinalDir.West },
  { id: 3, name: 'V+', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.North },
  { id: 4, name: 'V-', localPos: { x: 1, y: 2 }, exitDir: CardinalDir.South },
  { id: 5, name: 'OUT', localPos: { x: 2, y: 1 }, exitDir: CardinalDir.East },
];
const EIGHT_PIN_DIP: PinGeometry[] = [
  { id: 1, name: '1', localPos: { x: 0, y: 0 }, exitDir: CardinalDir.West },
  { id: 2, name: '2', localPos: { x: 0, y: 1 }, exitDir: CardinalDir.West },
  { id: 3, name: '3', localPos: { x: 0, y: 2 }, exitDir: CardinalDir.West },
  { id: 4, name: '4', localPos: { x: 0, y: 3 }, exitDir: CardinalDir.West },
  { id: 5, name: '5', localPos: { x: 3, y: 3 }, exitDir: CardinalDir.East },
  { id: 6, name: '6', localPos: { x: 3, y: 2 }, exitDir: CardinalDir.East },
  { id: 7, name: '7', localPos: { x: 3, y: 1 }, exitDir: CardinalDir.East },
  { id: 8, name: '8', localPos: { x: 3, y: 0 }, exitDir: CardinalDir.East },
];
const UNO_R3_PINS: PinGeometry[] = [
  { id: 1, name: 'D0/RX', localPos: { x: 1, y: 0 }, exitDir: CardinalDir.North },
  { id: 2, name: 'D1/TX', localPos: { x: 2, y: 0 }, exitDir: CardinalDir.North },
  { id: 3, name: 'D2', localPos: { x: 3, y: 0 }, exitDir: CardinalDir.North },
  { id: 4, name: 'D3~', localPos: { x: 4, y: 0 }, exitDir: CardinalDir.North },
  { id: 5, name: 'D4', localPos: { x: 5, y: 0 }, exitDir: CardinalDir.North },
  { id: 6, name: 'D5~', localPos: { x: 6, y: 0 }, exitDir: CardinalDir.North },
  { id: 7, name: 'D6~', localPos: { x: 7, y: 0 }, exitDir: CardinalDir.North },
  { id: 8, name: 'D7', localPos: { x: 8, y: 0 }, exitDir: CardinalDir.North },
  { id: 9, name: 'D8', localPos: { x: 9, y: 0 }, exitDir: CardinalDir.North },
  { id: 10, name: 'D9~', localPos: { x: 10, y: 0 }, exitDir: CardinalDir.North },
  { id: 11, name: 'D10~', localPos: { x: 11, y: 0 }, exitDir: CardinalDir.North },
  { id: 12, name: 'D11~', localPos: { x: 12, y: 0 }, exitDir: CardinalDir.North },
  { id: 13, name: 'D12', localPos: { x: 13, y: 0 }, exitDir: CardinalDir.North },
  { id: 14, name: 'D13', localPos: { x: 14, y: 0 }, exitDir: CardinalDir.North },
  { id: 15, name: 'GND2', localPos: { x: 15, y: 0 }, exitDir: CardinalDir.North },
  { id: 16, name: 'AREF', localPos: { x: 16, y: 0 }, exitDir: CardinalDir.North },
  { id: 17, name: 'RESET', localPos: { x: 3, y: 8 }, exitDir: CardinalDir.South },
  { id: 18, name: '3.3V', localPos: { x: 4, y: 8 }, exitDir: CardinalDir.South },
  { id: 19, name: '5V', localPos: { x: 5, y: 8 }, exitDir: CardinalDir.South },
  { id: 20, name: 'GND1', localPos: { x: 6, y: 8 }, exitDir: CardinalDir.South },
  { id: 21, name: 'GND3', localPos: { x: 7, y: 8 }, exitDir: CardinalDir.South },
  { id: 22, name: 'VIN', localPos: { x: 8, y: 8 }, exitDir: CardinalDir.South },
  { id: 23, name: 'A0', localPos: { x: 9, y: 8 }, exitDir: CardinalDir.South },
  { id: 24, name: 'A1', localPos: { x: 10, y: 8 }, exitDir: CardinalDir.South },
  { id: 25, name: 'A2', localPos: { x: 11, y: 8 }, exitDir: CardinalDir.South },
  { id: 26, name: 'A3', localPos: { x: 12, y: 8 }, exitDir: CardinalDir.South },
  { id: 27, name: 'A4', localPos: { x: 13, y: 8 }, exitDir: CardinalDir.South },
  { id: 28, name: 'A5', localPos: { x: 14, y: 8 }, exitDir: CardinalDir.South },
  { id: 29, name: 'USB 5V', localPos: { x: 0, y: 3 }, exitDir: CardinalDir.West },
];

const P_PWR: PinDomain = { kind: 'Power' };
const P_GND: PinDomain = { kind: 'Ground' };
const P_ANG: PinDomain = { kind: 'Analog' };
const P_DIG5: PinDomain = { kind: 'Digital', family: LogicFamily.Cmos5V };

const EPIN_EMPTY: ElectricalPinSpec[] = [];
const EPIN_GND: ElectricalPinSpec[] = [{ pinId: 1, role: '0V Reference', domain: P_GND }];
const EPIN_DC_SOURCE: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Negative (-)', domain: P_PWR },
  { pinId: 2, role: 'Positive (+)', domain: P_PWR },
];
const EPIN_TWO_ANALOG: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Terminal A', domain: P_ANG },
  { pinId: 2, role: 'Terminal B', domain: P_ANG },
];
const EPIN_MOTOR: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Positive (+)', domain: P_ANG },
  { pinId: 2, role: 'Negative (-)', domain: P_ANG },
];
const EPIN_POT: ElectricalPinSpec[] = [
  { pinId: 1, role: 'End A', domain: P_ANG },
  { pinId: 2, role: 'Wiper', domain: P_ANG },
  { pinId: 3, role: 'End B', domain: P_ANG },
];
const EPIN_SPDT: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Common (COM)', domain: P_ANG },
  { pinId: 2, role: 'Normally Closed (NC)', domain: P_ANG },
  { pinId: 3, role: 'Normally Open (NO)', domain: P_ANG },
];
const EPIN_DIODE: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Anode (+)', domain: P_ANG },
  { pinId: 2, role: 'Cathode (-)', domain: P_ANG },
];
const EPIN_BJT: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Base (B)', domain: P_ANG },
  { pinId: 2, role: 'Collector (C)', domain: P_ANG },
  { pinId: 3, role: 'Emitter (E)', domain: P_ANG },
];
const EPIN_MOSFET: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Gate (G)', domain: P_ANG },
  { pinId: 2, role: 'Drain (D)', domain: P_ANG },
  { pinId: 3, role: 'Source (S)', domain: P_ANG },
];
const EPIN_REG_7805: ElectricalPinSpec[] = [
  { pinId: 1, role: 'IN (+Vin)', domain: P_PWR },
  { pinId: 2, role: 'GND (0V)', domain: P_GND },
  { pinId: 3, role: 'OUT (+5V)', domain: P_PWR },
];
const EPIN_REG_LM317: ElectricalPinSpec[] = [
  { pinId: 1, role: 'ADJ (Adjust)', domain: P_ANG },
  { pinId: 2, role: 'OUT (Vreg)', domain: P_PWR },
  { pinId: 3, role: 'IN (+Vin)', domain: P_PWR },
];
const EPIN_REG_AMS1117: ElectricalPinSpec[] = [
  { pinId: 1, role: 'GND (0V)', domain: P_GND },
  { pinId: 2, role: 'OUT (+3.3V)', domain: P_PWR },
  { pinId: 3, role: 'IN (+Vin)', domain: P_PWR },
];
const EPIN_REG_LM2596: ElectricalPinSpec[] = [
  { pinId: 1, role: 'VIN (+Supply)', domain: P_PWR },
  { pinId: 2, role: 'OUT (Switch SW)', domain: P_PWR },
  { pinId: 3, role: 'GND (0V)', domain: P_GND },
  { pinId: 4, role: 'FB (1.23V Ref)', domain: P_ANG },
  { pinId: 5, role: 'ON/OFF (<=1.3V ON)', domain: P_ANG },
];
const EPIN_TRANSFORMER: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Primary +', domain: P_ANG },
  { pinId: 2, role: 'Primary -', domain: P_ANG },
  { pinId: 3, role: 'Secondary +', domain: P_ANG },
  { pinId: 4, role: 'Secondary -', domain: P_ANG },
];
const EPIN_PIR: ElectricalPinSpec[] = [
  { pinId: 1, role: 'VCC (+4.5..20V)', domain: P_PWR },
  { pinId: 2, role: 'OUT (Digital Motion)', domain: P_DIG5 },
  { pinId: 3, role: 'GND (0V)', domain: P_GND },
];
const EPIN_OPTICAL_MOTION: ElectricalPinSpec[] = [
  { pinId: 1, role: 'VCC (+3.3..5.5V)', domain: P_PWR },
  { pinId: 2, role: 'DO (Digital Detect)', domain: P_DIG5 },
  { pinId: 3, role: 'AO (Analog Reflect)', domain: P_ANG },
  { pinId: 4, role: 'GND (0V)', domain: P_GND },
];
const EPIN_OPAMP: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Non-Inverting (+)', domain: P_ANG },
  { pinId: 2, role: 'Inverting (-)', domain: P_ANG },
  { pinId: 3, role: 'Rail V+', domain: P_PWR },
  { pinId: 4, role: 'Rail V-', domain: P_PWR },
  { pinId: 5, role: 'Output', domain: P_ANG },
];
const EPIN_GATE_2: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Input A', domain: P_DIG5 },
  { pinId: 2, role: 'Input B', domain: P_DIG5 },
  { pinId: 3, role: 'Output Y', domain: P_DIG5 },
];
const EPIN_GATE_NOT: ElectricalPinSpec[] = [
  { pinId: 1, role: 'Input A', domain: P_DIG5 },
  { pinId: 2, role: 'Output Y', domain: P_DIG5 },
];
const EPIN_555: ElectricalPinSpec[] = [
  { pinId: 1, role: 'GND (0V)', domain: P_GND },
  { pinId: 2, role: 'TRIG (<1/3 Vcc)', domain: P_ANG },
  { pinId: 3, role: 'OUT', domain: P_DIG5 },
  { pinId: 4, role: 'RESET (Active Low)', domain: P_DIG5 },
  { pinId: 5, role: 'CTRL (2/3 Vcc)', domain: P_ANG },
  { pinId: 6, role: 'THRESH (>2/3 Vcc)', domain: P_ANG },
  { pinId: 7, role: 'DISCH (Open Drain)', domain: P_ANG },
  { pinId: 8, role: 'VCC (+Supply)', domain: P_PWR },
];
const EPIN_DIP8_ANALOG: ElectricalPinSpec[] = Array.from({ length: 8 }, (_, i) => ({
  pinId: i + 1,
  role: `Pin ${i + 1}`,
  domain: P_ANG,
}));
const EPIN_MCU_8: ElectricalPinSpec[] = [
  { pinId: 1, role: 'VCC', domain: P_PWR },
  { pinId: 2, role: 'GPIO PB0', domain: P_DIG5 },
  { pinId: 3, role: 'GPIO PB1 (PWM)', domain: P_DIG5 },
  { pinId: 4, role: 'GPIO PB2', domain: P_DIG5 },
  { pinId: 5, role: 'GND', domain: P_GND },
  { pinId: 6, role: 'GPIO PB3', domain: P_DIG5 },
  { pinId: 7, role: 'GPIO PB4', domain: P_DIG5 },
  { pinId: 8, role: 'ADC0 Analog In', domain: P_ANG },
];
const EPIN_UNO_R3: ElectricalPinSpec[] = [
  { pinId: 1, role: 'D0 / PD0 (USART RX)', domain: P_DIG5 },
  { pinId: 2, role: 'D1 / PD1 (USART TX)', domain: P_DIG5 },
  { pinId: 3, role: 'D2 / PD2 (INT0)', domain: P_DIG5 },
  { pinId: 4, role: 'D3 / PD3 (INT1, OC2B PWM)', domain: P_DIG5 },
  { pinId: 5, role: 'D4 / PD4', domain: P_DIG5 },
  { pinId: 6, role: 'D5 / PD5 (OC0B PWM)', domain: P_DIG5 },
  { pinId: 7, role: 'D6 / PD6 (OC0A PWM)', domain: P_DIG5 },
  { pinId: 8, role: 'D7 / PD7', domain: P_DIG5 },
  { pinId: 9, role: 'D8 / PB0', domain: P_DIG5 },
  { pinId: 10, role: 'D9 / PB1 (OC1A PWM)', domain: P_DIG5 },
  { pinId: 11, role: 'D10 / PB2 (OC1B PWM)', domain: P_DIG5 },
  { pinId: 12, role: 'D11 / PB3 (OC2A PWM)', domain: P_DIG5 },
  { pinId: 13, role: 'D12 / PB4', domain: P_DIG5 },
  { pinId: 14, role: 'D13 / PB5 (Onboard L LED)', domain: P_DIG5 },
  { pinId: 15, role: 'GND (Digital Header)', domain: P_GND },
  { pinId: 16, role: 'AREF (ADC Reference)', domain: P_ANG },
  { pinId: 17, role: 'RESET (Active-Low w/ 10k Pull-Up)', domain: P_DIG5 },
  { pinId: 18, role: '+3.3V Rail (LP2985-33 LDO)', domain: P_PWR },
  { pinId: 19, role: '+5V Rail (NCP1117 / External 5V)', domain: P_PWR },
  { pinId: 20, role: 'GND1 (Power Header)', domain: P_GND },
  { pinId: 21, role: 'GND3 (Power Header)', domain: P_GND },
  { pinId: 22, role: 'VIN (7-12V Reg Input)', domain: P_PWR },
  { pinId: 23, role: 'A0 / PC0 (ADC0 / D14)', domain: P_ANG },
  { pinId: 24, role: 'A1 / PC1 (ADC1 / D15)', domain: P_ANG },
  { pinId: 25, role: 'A2 / PC2 (ADC2 / D16)', domain: P_ANG },
  { pinId: 26, role: 'A3 / PC3 (ADC3 / D17)', domain: P_ANG },
  { pinId: 27, role: 'A4 / PC4 (ADC4 / D18)', domain: P_ANG },
  { pinId: 28, role: 'A5 / PC5 (ADC5 / D19)', domain: P_ANG },
  { pinId: 29, role: 'USB 5V VBUS (500mA Polyfuse)', domain: P_PWR },
];

const PARAMS_EMPTY: ParamSpec[] = [];
const PARAMS_BATTERY_9V: ParamSpec[] = [
  { key: 'voltage', label: 'Nominal Voltage', unit: ParamUnit.Volts, defaultValue: 9.0, minValue: 0.5, maxValue: 48.0 },
  { key: 'r_internal', label: 'Internal Resistance', unit: ParamUnit.Ohms, defaultValue: 1.5, minValue: 0.0, maxValue: 500.0 },
  { key: 'i_limit', label: 'Max Safe Current', unit: ParamUnit.Amps, defaultValue: 0.5, minValue: 0.01, maxValue: 20.0 },
];
const PARAMS_DC_SOURCE: ParamSpec[] = [
  { key: 'voltage', label: 'Output Voltage', unit: ParamUnit.Volts, defaultValue: 5.0, minValue: 0.0, maxValue: 200.0 },
  { key: 'r_internal', label: 'Internal Resistance', unit: ParamUnit.Ohms, defaultValue: 0.05, minValue: 0.0, maxValue: 1000.0 },
  { key: 'i_limit', label: 'Current Limit', unit: ParamUnit.Amps, defaultValue: 2.0, minValue: 0.01, maxValue: 1000.0 },
];
const PARAMS_USB_5V: ParamSpec[] = [
  { key: 'voltage', label: 'VBUS Voltage', unit: ParamUnit.Volts, defaultValue: 5.0, minValue: 4.5, maxValue: 5.25 },
  { key: 'r_internal', label: 'Cable Resistance', unit: ParamUnit.Ohms, defaultValue: 0.08, minValue: 0.01, maxValue: 5.0 },
  { key: 'i_limit', label: 'USB Current Limit', unit: ParamUnit.Amps, defaultValue: 0.5, minValue: 0.1, maxValue: 2.0 },
];
const PARAMS_BENCH_PSU: ParamSpec[] = [
  { key: 'enabled', label: 'Output Power', unit: ParamUnit.Boolean, defaultValue: 1.0, minValue: 0.0, maxValue: 1.0 },
  { key: 'voltage', label: 'Set Voltage', unit: ParamUnit.Volts, defaultValue: 5.0, minValue: 0.0, maxValue: 200.0 },
  { key: 'i_limit', label: 'Current Limit', unit: ParamUnit.Amps, defaultValue: 1.0, minValue: 0.01, maxValue: 1000.0 },
  { key: 'r_internal', label: 'Output Impedance', unit: ParamUnit.Ohms, defaultValue: 0.05, minValue: 0.0, maxValue: 100.0 },
];
const PARAMS_AC_SOURCE: ParamSpec[] = [
  { key: 'v_peak', label: 'Peak Amplitude', unit: ParamUnit.Volts, defaultValue: 12.0, minValue: 0.1, maxValue: 340.0 },
  { key: 'freq_hz', label: 'Frequency', unit: ParamUnit.Hertz, defaultValue: 60.0, minValue: 0.1, maxValue: 1_000_000.0 },
  { key: 'r_internal', label: 'Source Impedance', unit: ParamUnit.Ohms, defaultValue: 0.5, minValue: 0.0, maxValue: 1000.0 },
];
const PARAMS_RESISTOR: ParamSpec[] = [
  { key: 'resistance', label: 'Resistance', unit: ParamUnit.Ohms, defaultValue: 330.0, minValue: 0.01, maxValue: 100_000_000.0 },
  { key: 'power_rating', label: 'Power Rating', unit: ParamUnit.Watts, defaultValue: 0.25, minValue: 0.05, maxValue: 500.0 },
];
const PARAMS_POT: ParamSpec[] = [
  { key: 'resistance', label: 'Total Resistance', unit: ParamUnit.Ohms, defaultValue: 10_000.0, minValue: 10.0, maxValue: 10_000_000.0 },
  { key: 'wiper', label: 'Wiper Position', unit: ParamUnit.Percent, defaultValue: 50.0, minValue: 0.0, maxValue: 100.0 },
];
const PARAMS_CAP_CERAMIC: ParamSpec[] = [
  { key: 'capacitance', label: 'Capacitance', unit: ParamUnit.Farads, defaultValue: 100e-9, minValue: 1e-12, maxValue: 1.0 },
  { key: 'esr', label: 'ESR (Estimated Generic)', unit: ParamUnit.Ohms, defaultValue: 0.05, minValue: 0.0, maxValue: 1000.0 },
  { key: 'v_rating', label: 'Max Voltage', unit: ParamUnit.Volts, defaultValue: 50.0, minValue: 1.0, maxValue: 1000.0 },
];
const PARAMS_CAP_ELEC: ParamSpec[] = [
  { key: 'capacitance', label: 'Capacitance', unit: ParamUnit.Farads, defaultValue: 100e-6, minValue: 1e-9, maxValue: 10.0 },
  { key: 'esr', label: 'ESR (Estimated Generic)', unit: ParamUnit.Ohms, defaultValue: 1.0, minValue: 0.0, maxValue: 1000.0 },
  { key: 'v_rating', label: 'Max Voltage', unit: ParamUnit.Volts, defaultValue: 25.0, minValue: 1.0, maxValue: 500.0 },
];
const PARAMS_CAP_ELEC_LOW_ESR: ParamSpec[] = [
  { key: 'capacitance', label: 'Capacitance', unit: ParamUnit.Farads, defaultValue: 100e-6, minValue: 1e-9, maxValue: 10.0 },
  { key: 'esr', label: 'ESR (Datasheet @ 100kHz)', unit: ParamUnit.Ohms, defaultValue: 0.13, minValue: 0.0, maxValue: 1000.0 },
  { key: 'v_rating', label: 'Max Voltage', unit: ParamUnit.Volts, defaultValue: 25.0, minValue: 1.0, maxValue: 500.0 },
];
const PARAMS_IND: ParamSpec[] = [
  { key: 'inductance', label: 'Inductance', unit: ParamUnit.Henries, defaultValue: 10e-3, minValue: 1e-9, maxValue: 100.0 },
  { key: 'r_winding', label: 'Winding Resistance', unit: ParamUnit.Ohms, defaultValue: 0.5, minValue: 0.0, maxValue: 1000.0 },
];
const PARAMS_XFMR: ParamSpec[] = [
  { key: 'turns_ratio', label: 'Turns Ratio (Np:Ns)', unit: ParamUnit.Ratio, defaultValue: 10.0, minValue: 0.01, maxValue: 100.0 },
  { key: 'coupling', label: 'Coupling Factor', unit: ParamUnit.Percent, defaultValue: 99.0, minValue: 50.0, maxValue: 100.0 },
  { key: 'r_primary', label: 'Primary Resistance', unit: ParamUnit.Ohms, defaultValue: 8.5, minValue: 0.01, maxValue: 1000.0 },
  { key: 'r_secondary', label: 'Secondary Resistance', unit: ParamUnit.Ohms, defaultValue: 0.18, minValue: 0.01, maxValue: 2000.0 },
  { key: 'l_mag', label: 'Magnetizing Inductance', unit: ParamUnit.Henries, defaultValue: 2.5, minValue: 0.01, maxValue: 50.0 },
  { key: 'max_va', label: 'Rated Apparent Power', unit: ParamUnit.Watts, defaultValue: 15.0, minValue: 1.0, maxValue: 500.0 },
];
const PARAMS_XFMR_STEPUP: ParamSpec[] = [
  { key: 'turns_ratio', label: 'Turns Ratio (Np:Ns)', unit: ParamUnit.Ratio, defaultValue: 0.1, minValue: 0.005, maxValue: 1.0 },
  { key: 'coupling', label: 'Coupling Factor', unit: ParamUnit.Percent, defaultValue: 98.8, minValue: 50.0, maxValue: 100.0 },
  { key: 'r_primary', label: 'Primary Resistance', unit: ParamUnit.Ohms, defaultValue: 0.12, minValue: 0.01, maxValue: 200.0 },
  { key: 'r_secondary', label: 'Secondary Resistance', unit: ParamUnit.Ohms, defaultValue: 14.0, minValue: 0.05, maxValue: 5000.0 },
  { key: 'l_mag', label: 'Magnetizing Inductance', unit: ParamUnit.Henries, defaultValue: 0.45, minValue: 0.005, maxValue: 20.0 },
  { key: 'max_va', label: 'Rated Apparent Power', unit: ParamUnit.Watts, defaultValue: 30.0, minValue: 1.0, maxValue: 500.0 },
];
const PARAMS_DIODE: ParamSpec[] = [
  { key: 'v_fwd', label: 'Forward Voltage @ 10mA', unit: ParamUnit.Volts, defaultValue: 0.7, minValue: 0.2, maxValue: 2.0 },
  { key: 'r_series', label: 'Series Resistance', unit: ParamUnit.Ohms, defaultValue: 0.25, minValue: 0.01, maxValue: 100.0 },
];
const PARAMS_SCHOTTKY: ParamSpec[] = [
  { key: 'v_fwd', label: 'Forward Voltage @ 1A', unit: ParamUnit.Volts, defaultValue: 0.45, minValue: 0.15, maxValue: 1.2 },
  { key: 'r_series', label: 'Series Resistance', unit: ParamUnit.Ohms, defaultValue: 0.04, minValue: 0.005, maxValue: 10.0 },
];
const PARAMS_ZENER: ParamSpec[] = [
  { key: 'v_zener', label: 'Zener Voltage (Vz)', unit: ParamUnit.Volts, defaultValue: 5.1, minValue: 1.8, maxValue: 100.0 },
  { key: 'r_series', label: 'Dynamic Impedance', unit: ParamUnit.Ohms, defaultValue: 5.0, minValue: 0.1, maxValue: 200.0 },
];
const PARAMS_LED = (vf: number, maxVf = 4.5): ParamSpec[] => [
  { key: 'v_fwd', label: 'Forward Voltage', unit: ParamUnit.Volts, defaultValue: vf, minValue: 1.4, maxValue: maxVf },
  { key: 'i_nom', label: 'Nominal Current', unit: ParamUnit.Amps, defaultValue: 0.02, minValue: 0.001, maxValue: 0.1 },
];
const PARAMS_BJT: ParamSpec[] = [
  { key: 'beta', label: 'Forward Gain (hFE @ Test Ic)', unit: ParamUnit.Ratio, defaultValue: 150.0, minValue: 10.0, maxValue: 10000.0 },
];
const PARAMS_MOSFET: ParamSpec[] = [
  { key: 'v_th', label: 'Gate Threshold (|Vgs(th)|)', unit: ParamUnit.Volts, defaultValue: 2.0, minValue: 0.3, maxValue: 10.0 },
  { key: 'rds_on', label: 'Rated On-Resistance (RDS(on))', unit: ParamUnit.Ohms, defaultValue: 0.08, minValue: 0.001, maxValue: 50.0 },
];
const PARAMS_SWITCH: ParamSpec[] = [
  { key: 'closed', label: 'Contact State', unit: ParamUnit.Boolean, defaultValue: 0.0, minValue: 0.0, maxValue: 1.0 },
  { key: 'r_on', label: 'Contact Resistance', unit: ParamUnit.Ohms, defaultValue: 0.01, minValue: 0.001, maxValue: 10.0 },
];
const PARAMS_SPDT: ParamSpec[] = [
  { key: 'position', label: 'Throw to NO', unit: ParamUnit.Boolean, defaultValue: 0.0, minValue: 0.0, maxValue: 1.0 },
];
const PARAMS_DIP4: ParamSpec[] = [
  { key: 'sw1', label: 'Switch 1', unit: ParamUnit.Boolean, defaultValue: 0.0, minValue: 0.0, maxValue: 1.0 },
  { key: 'sw2', label: 'Switch 2', unit: ParamUnit.Boolean, defaultValue: 0.0, minValue: 0.0, maxValue: 1.0 },
  { key: 'sw3', label: 'Switch 3', unit: ParamUnit.Boolean, defaultValue: 0.0, minValue: 0.0, maxValue: 1.0 },
  { key: 'sw4', label: 'Switch 4', unit: ParamUnit.Boolean, defaultValue: 0.0, minValue: 0.0, maxValue: 1.0 },
];
const PARAMS_OPAMP: ParamSpec[] = [
  { key: 'gain', label: 'Open-Loop Gain', unit: ParamUnit.Ratio, defaultValue: 100_000.0, minValue: 100.0, maxValue: 1_000_000.0 },
  { key: 'v_slew', label: 'Rail Supply Span', unit: ParamUnit.Volts, defaultValue: 15.0, minValue: 1.5, maxValue: 40.0 },
];
const PARAMS_LDR: ParamSpec[] = [
  { key: 'illumination', label: 'Ambient Light', unit: ParamUnit.Percent, defaultValue: 60.0, minValue: 0.0, maxValue: 100.0 },
];
const PARAMS_PIR: ParamSpec[] = [
  { key: 'motion_target', label: 'Motion Trigger', unit: ParamUnit.Boolean, defaultValue: 0.0, minValue: 0.0, maxValue: 1.0 },
  { key: 'range_grid', label: 'Detection Range', unit: ParamUnit.Ratio, defaultValue: 14.0, minValue: 4.0, maxValue: 30.0 },
  { key: 'sensitivity_pct', label: 'Sensitivity', unit: ParamUnit.Percent, defaultValue: 75.0, minValue: 10.0, maxValue: 100.0 },
];
const PARAMS_OPTICAL_MOTION: ParamSpec[] = [
  { key: 'manual_target', label: 'Manual Target', unit: ParamUnit.Boolean, defaultValue: 0.0, minValue: 0.0, maxValue: 1.0 },
  { key: 'range_grid', label: 'Sensing Range', unit: ParamUnit.Ratio, defaultValue: 8.0, minValue: 2.0, maxValue: 24.0 },
  { key: 'threshold_pct', label: 'Trip Threshold', unit: ParamUnit.Percent, defaultValue: 40.0, minValue: 5.0, maxValue: 95.0 },
];
const PARAMS_MOTOR: ParamSpec[] = [
  { key: 'r_armature', label: 'Armature Resistance', unit: ParamUnit.Ohms, defaultValue: 3.5, minValue: 0.1, maxValue: 1000.0 },
  { key: 'v_nominal', label: 'Nominal Voltage', unit: ParamUnit.Volts, defaultValue: 6.0, minValue: 1.0, maxValue: 48.0 },
  { key: 'rpm_nominal', label: 'Nominal Speed', unit: ParamUnit.Rpm, defaultValue: 6000.0, minValue: 100.0, maxValue: 30000.0 },
];
const PARAMS_MCU: ParamSpec[] = [
  { key: 'clock_mhz', label: 'System Clock', unit: ParamUnit.MHz, defaultValue: 8.0, minValue: 1.0, maxValue: 168.0 },
];

const TOL_RES: ToleranceSpec[] = [{ paramKey: 'resistance', label: 'Resistance Tolerance', plusPct: 5, minusPct: 5, note: 'Standard E24 carbon-film +/-5% band tolerance.' }];
const TOL_CAP: ToleranceSpec[] = [{ paramKey: 'capacitance', label: 'Capacitance Tolerance', plusPct: 20, minusPct: 20, note: 'Typical +/-20% tolerance.' }];
const TOL_ZEN: ToleranceSpec[] = [{ paramKey: 'v_zener', label: 'Zener Voltage Tolerance', plusPct: 5, minusPct: 5, note: 'BZX55C +/-5% Vz tolerance.' }];
const TOL_BJT: ToleranceSpec[] = [{ paramKey: 'beta', label: 'DC Gain (hFE) Spread', plusPct: 150, minusPct: 50, note: 'Real BJTs exhibit wide batch hFE variation.' }];

function th(
  tAmbientMinC: number,
  tAmbientMaxC: number,
  tJunctionMaxC: number | null,
  rThetaJaCPerW: number | null,
  cThJPerC: number | null,
  tDerateStartC: number,
  tcrPpmPerC: number | null,
  vfTempcoVPerC: number | null,
  provenance: ThermalProvenance
): ThermalRatings {
  return { tAmbientMinC, tAmbientMaxC, tJunctionMaxC, rThetaJaCPerW, cThJPerC, tDerateStartC, tcrPpmPerC, vfTempcoVPerC, provenance };
}

export const BUILTIN_DEFS: ComponentDef[] = [
  {
    id: 'breadboard_170',
    name: '170-Point Mini Breadboard',
    shortCode: 'BB170',
    category: ComponentCategory.Breadboards,
    description: 'Compact 17-column SYB-170 mini solderless breadboard (rows A-J, no outer rails).',
    footprint: { size: { width: 21, height: 14 }, bodyHeightPx: 9, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'SYB-170 Mini (170-Tie-Point)', 'Mechanical 0.1-inch Mini Strip', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['17 columns of twin 5-hole vertical strips separated by a 0.3-inch DIP trench.'], ['No outer +/- power rails.'], ['No modeled failure condition.']),
  },
  {
    id: 'breadboard_270',
    name: '270-Point Compact + Rail',
    shortCode: 'BB270',
    category: ComponentCategory.Breadboards,
    description: '23-column compact breadboard with a single top +/- power bus rail.',
    footprint: { size: { width: 27, height: 17 }, bodyHeightPx: 10, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'SYB-46 Compact (270-Tie-Point)', 'Mechanical 0.1-inch Single-Bus Geometry', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['23 columns (A-E / F-J) plus 40 continuous rail tie-points on the top +/- bus.'], ['Single top rail bank only.'], ['No modeled failure condition.']),
  },
  {
    id: 'breadboard_400',
    name: '400-Point Breadboard',
    shortCode: 'BB400',
    category: ComponentCategory.Breadboards,
    description: 'Solderless 30-column breadboard with 5-hole strips, trench, and 4 power rails.',
    footprint: { size: { width: 34, height: 20 }, bodyHeightPx: 10, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'MB-102 Half (400-Tie-Point)', 'Mechanical 0.1-inch Tie-Point Geometry', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['Spring-clip strips & jumper wires are collapsed into ideal 0-Ohm equipotential nets.'], ['Does not model contact resistance (~0.05-0.15 Ohm) or 1A strip ampacity.'], ['No modeled electrical failure condition.']),
  },
  {
    id: 'breadboard_830',
    name: '830-Point Breadboard',
    shortCode: 'BB830',
    category: ComponentCategory.Breadboards,
    description: 'Full-size 63-column breadboard with central isolation trench and split power rails.',
    footprint: { size: { width: 67, height: 20 }, bodyHeightPx: 10, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'MB-102 Full (830-Tie-Point)', 'Mechanical 0.1-inch Split-Rail Geometry', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['Spring-clip strips & jumper wires are collapsed into ideal 0-Ohm equipotential nets.'], ['Split power rails leave left 25 and right 25 holes isolated until bridged.'], ['No modeled electrical failure condition.']),
  },
  {
    id: 'breadboard_400_split',
    name: '400-Point Split-Rail',
    shortCode: 'BB400S',
    category: ComponentCategory.Breadboards,
    description: '30-column half-size breadboard with isolated left (15-hole) and right (10-hole) dual power rails.',
    footprint: { size: { width: 36, height: 20 }, bodyHeightPx: 10, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'BB-400SR Split-Rail', 'Mechanical 0.1-inch Dual-Rail Geometry', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['Supports dual supply voltages (e.g. 5V left / 3.3V right) without external jumpers.'], ['Mid-rail gap breaks electrical continuity until explicitly jumpered.'], ['No modeled failure condition.']),
  },
  {
    id: 'breadboard_630',
    name: '630-Point Strip Breadboard',
    shortCode: 'BB630',
    category: ComponentCategory.Breadboards,
    description: 'Full 63-column terminal strip breadboard without outer power rails.',
    footprint: { size: { width: 67, height: 14 }, bodyHeightPx: 10, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'EIC-102J Terminal Strip', 'Mechanical 63-Column Strip Geometry', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['63 columns A-J for dense multi-IC arrays; stackable without power rail border.'], ['No integrated +/- bus rails.'], ['No modeled failure condition.']),
  },
  {
    id: 'breadboard_700',
    name: '700-Point Medium Dual-Rail',
    shortCode: 'BB700',
    category: ComponentCategory.Breadboards,
    description: 'Medium 50-column workbench breadboard with continuous 50-hole top & bottom power rails.',
    footprint: { size: { width: 54, height: 20 }, bodyHeightPx: 10, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'MB-700M (700-Tie-Point)', 'Mechanical 50-Column Continuous-Rail Geometry', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['50 columns A-J plus full-span continuous top and bottom +/- bus strips.'], ['Ideal zero-Ohm spring clips.'], ['No modeled failure condition.']),
  },
  {
    id: 'breadboard_830_cont',
    name: '830-Point Continuous Rail',
    shortCode: 'BB830C',
    category: ComponentCategory.Breadboards,
    description: 'Full-size 63-column breadboard with unbroken continuous 50-hole end-to-end power rails.',
    footprint: { size: { width: 67, height: 20 }, bodyHeightPx: 10, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'GL-12 Continuous (830-Tie-Point)', 'Mechanical 0.1-inch Continuous-Rail Geometry', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['All 50 holes along each +/- bus strip are electrically continuous across the center.'], ['Ideal spring-clip conductivity.'], ['No modeled failure condition.']),
  },
  {
    id: 'breadboard_1660',
    name: '1660-Point Twin Lab Station',
    shortCode: 'BB1660',
    category: ComponentCategory.Breadboards,
    description: 'Dual stacked 63-column prototyping deck with 3 split +/- power bus banks and twin IC trenches.',
    footprint: { size: { width: 67, height: 36 }, bodyHeightPx: 11, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'ZY-204 Twin (1660-Tie-Point)', 'Twin 63-Column Bench Prototyping Deck', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['Two full 63-column terminal sections separated by top, middle, and bottom split +/- bus rails.'], ['Split bus halves require center jumper wires to span left and right sides.'], ['No modeled failure condition.']),
  },
  {
    id: 'breadboard_2420',
    name: '2420-Point Triple Lab Deck',
    shortCode: 'BB2420',
    category: ComponentCategory.Breadboards,
    description: 'Triple 63-column system prototyping deck with 4 split +/- bus strips for complex multi-IC circuits.',
    footprint: { size: { width: 67, height: 52 }, bodyHeightPx: 12, pins: ZERO_PINS },
    electrical: { model: { kind: 'BreadboardPlaceholder' }, pins: EPIN_EMPTY, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Prototyping', 'ZY-206 Triple (2420-Tie-Point)', 'Triple 63-Column Lab Prototyping Deck', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: null, iContMax: 1.0, pMaxWatts: null }, [], null, ['Three independent 63-column IC prototyping sections with 4 split +/- power rail strips.'], ['Split bus halves require center jumper wires to bridge left and right rails.'], ['No modeled failure condition.']),
  },
  {
    id: 'battery_9v',
    name: '9V Battery',
    shortCode: 'BAT',
    category: ComponentCategory.Power,
    description: '9V DC battery pack with realistic internal series resistance.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 24, pins: BATTERY_PINS },
    electrical: { model: { kind: 'Battery' }, pins: EPIN_DC_SOURCE, params: PARAMS_BATTERY_9V, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Primary Cell', '6F22 / 6LR61 (PP3 9V)', 'IEC 6LR61 Typical 9V Discharge & ESR', ModelFidelity.BehavioralApproximation, { vOpMin: 0, vOpMax: 24, vAbsMax: null, iContMax: 0.5, pMaxWatts: null }, [], th(-18, 55, null, null, null, 25, null, null, ThermalProvenance.GenericEstimated), ['Static Thevenin cell: V_oc minus constant series R_internal (1.5 Ohm).'], ['Does not deplete mAh capacity over time.'], ['Exceeding continuous i_limit triggers Overload warning & damage.']),
  },
  {
    id: 'dc_source',
    name: 'Bench DC Power Supply',
    shortCode: 'VDC',
    category: ComponentCategory.Power,
    description: 'Regulated high-capacity DC supply (0-200V, 0.01-1000A) with internal R and CV/CC limiting.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 20, pins: BATTERY_PINS },
    electrical: { model: { kind: 'DcVoltageSource' }, pins: EPIN_DC_SOURCE, params: PARAMS_DC_SOURCE, maxPowerWatts: null },
    datasheet: makeDatasheet('Bench Instrument', 'Programmable DC Source (0-200V / 1000A CV/CC)', 'Behavioral Regulated Supply Model', ModelFidelity.BehavioralApproximation, { vOpMin: 0, vOpMax: 200, vAbsMax: 200, iContMax: 1000.0, pMaxWatts: null }, [], null, ['Constant-Voltage MNA branch with series R_int and outer CC foldback.'], ['CC foldback uses numerical damping up to 1000 A without matrix singularity.'], ['Excessive load trips CC foldback.']),
  },
  {
    id: 'usb_5v_source',
    name: 'USB 5V Supply',
    shortCode: 'USB',
    category: ComponentCategory.Power,
    description: 'Regulated 5.0 V USB 2.0 host/adapter VBUS supply (500 mA unit-load limit).',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 18, pins: BATTERY_PINS },
    electrical: { model: { kind: 'DcVoltageSource' }, pins: EPIN_DC_SOURCE, params: PARAMS_USB_5V, maxPowerWatts: null },
    datasheet: makeDatasheet('USB-IF / Generic Host Port', 'USB 2.0 5V VBUS (500 mA)', 'USB 2.0 Specification Section 7.2', ModelFidelity.DatasheetBacked, { vOpMin: 4.75, vOpMax: 5.25, vAbsMax: 5.5, iContMax: 0.5, pMaxWatts: null }, [], null, ['+5.0 V USB VBUS source with 0.08 Ohm cable resistance and 500 mA limit.'], ['Wire Pin 2 (+) to Arduino USB 5V (Pin 29) and Pin 1 (-) to GND.'], ['Drawing > 500 mA triggers USB host foldback.']),
  },
  {
    id: 'ac_source',
    name: 'AC Function Generator',
    shortCode: 'VAC',
    category: ComponentCategory.Power,
    description: 'Time-varying sine wave source with configurable frequency and amplitude.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 18, pins: TWO_PIN_HORIZ },
    electrical: { model: { kind: 'AcVoltageSource' }, pins: EPIN_TWO_ANALOG, params: PARAMS_AC_SOURCE, maxPowerWatts: null },
    datasheet: makeDatasheet('Bench Instrument', 'Ideal AC Sine Generator', 'V_pk * sin(2*pi*f*t)', ModelFidelity.Ideal, { vOpMin: 0, vOpMax: 240, vAbsMax: 240, iContMax: 1.0, pMaxWatts: null }, [], null, ['Instantaneous V(t) = V_peak * sin(2*pi*f*t) with series R_internal.'], ['DC solve evaluates at t = 0 (0 V).'], ['Current > 1.0 A triggers overload stress.']),
  },
  {
    id: 'ground',
    name: 'Ground Reference',
    shortCode: 'GND',
    category: ComponentCategory.Power,
    description: '0 V nodal reference terminal required for DC/transient circuit analysis.',
    footprint: { size: { width: 1, height: 1 }, bodyHeightPx: 7, pins: ONE_PIN_GND },
    electrical: { model: { kind: 'GroundRef' }, pins: EPIN_GND, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Circuit Nodal Reference', 'Ideal 0 V Earth/Common', 'MNA Reference Potential (V = 0.0 V)', ModelFidelity.Ideal, { vOpMin: 0, vOpMax: 0, vAbsMax: null, iContMax: null, pMaxWatts: null }, [], null, ['Pins connected net to exact 0.0 V reference in MNA solver.'], ['Ideal 0-Ohm common return.'], ['No modeled failure condition.']),
  },
  {
    id: 'reg_7805',
    name: '7805 5V Linear Regulator',
    shortCode: '7805',
    category: ComponentCategory.Power,
    description: 'Texas Instruments LM7805CT TO-220 fixed +5.0V linear voltage regulator (1.5A limit, 2.0V typ dropout).',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 26, pins: THREE_PIN_INLINE_7805 },
    electrical: { model: { kind: 'VoltageRegulator', model: LinearRegulatorModel.Lm7805 }, pins: EPIN_REG_7805, params: PARAMS_EMPTY, maxPowerWatts: 5.23 },
    datasheet: makeDatasheet('Texas Instruments', 'LM7805CT (TO-220)', 'TI LM340 / LM7805CT Datasheet (SNOSBT0)', ModelFidelity.DatasheetBacked, { vOpMin: 7, vOpMax: 25, vAbsMax: 35, iContMax: 1.5, pMaxWatts: 5.23 }, [], th(0, 125, 125, 23.9, 1.2, 25, null, null, ThermalProvenance.DatasheetPlusDerivedTau), ['V_out = 5.0 V typ, 2.0 V dropout, 5 mA Iq, 1.5 A SOA-limited pass element.', 'Thermal shutdown latches off at 150 C (recovers at 135 C).'], ['Uses package-derived TO-220 C_th = 1.20 J/C.'], ['Tj >= 150 C triggers thermal shutdown; Vin > 35 V damages device.']),
  },
  {
    id: 'reg_lm317',
    name: 'LM317 Adjustable Regulator',
    shortCode: '317',
    category: ComponentCategory.Power,
    description: 'Texas Instruments LM317T TO-220 adjustable linear regulator (1.25V ref, 50uA I_adj, 3.5mA min load).',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 26, pins: THREE_PIN_INLINE_LM317 },
    electrical: { model: { kind: 'VoltageRegulator', model: LinearRegulatorModel.Lm317 }, pins: EPIN_REG_LM317, params: PARAMS_EMPTY, maxPowerWatts: 4.25 },
    datasheet: makeDatasheet('Texas Instruments', 'LM317T (TO-220)', 'TI LM317 Datasheet (SLVS044)', ModelFidelity.DatasheetBacked, { vOpMin: 3, vOpMax: 35, vAbsMax: 40, iContMax: 1.5, pMaxWatts: 4.25 }, [], th(0, 125, 125, 23.5, 1.2, 25, null, null, ThermalProvenance.DatasheetPlusDerivedTau), ['Floating V_OUT - V_ADJ = 1.25 V with 50 uA I_ADJ and 3.5 mA min load.', 'Thermal shutdown at 150 C (recovers <= 135 C).'], ['Floating device has no GND pin.'], ['Vin - Vout > 40 V or Tj >= 150 C trips fault/shutdown.']),
  },
  {
    id: 'reg_ams1117_33',
    name: 'AMS1117-3.3 LDO Regulator',
    shortCode: '1117',
    category: ComponentCategory.Power,
    description: 'AMS1117-3.3 SOT-223 3.3V low-dropout regulator (1.15V typ dropout, 1A limit, >=22uF / 0.1..22 Ohm ESR output cap).',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 20, pins: THREE_PIN_INLINE_AMS1117 },
    electrical: { model: { kind: 'VoltageRegulator', model: LinearRegulatorModel.Ams1117_3v3 }, pins: EPIN_REG_AMS1117, params: PARAMS_EMPTY, maxPowerWatts: 1.11 },
    datasheet: makeDatasheet('Advanced Monolithic Systems', 'AMS1117-3.3 (SOT-223)', 'AMS1117 1A LDO Datasheet', ModelFidelity.DatasheetBacked, { vOpMin: 4.75, vOpMax: 12, vAbsMax: 15, iContMax: 1.0, pMaxWatts: 1.11 }, [], th(-40, 125, 125, 90, 0.28, 25, null, null, ThermalProvenance.DatasheetPlusDerivedTau), ['3.30 V LDO with 1.15 V dropout, 5 mA Iq, 1.0 A limit.', 'Requires >= 22 uF output cap with ESR in 0.10..22.0 Ohm for transient stability.'], ['Instability modeled as bounded oscillation when Cout/ESR is outside window.'], ['Vin > 15 V or Tj >= 150 C trips shutdown/damage.']),
  },
  {
    id: 'reg_lm2596_adj',
    name: 'LM2596-ADJ Buck Converter',
    shortCode: '2596',
    category: ComponentCategory.Power,
    description: 'Texas Instruments LM2596T-ADJ TO-220-5 150 kHz 3 A step-down switching buck regulator (requires external inductor + freewheeling diode + Cout).',
    footprint: { size: { width: 5, height: 1 }, bodyHeightPx: 26, pins: FIVE_PIN_INLINE_LM2596 },
    electrical: { model: { kind: 'SwitchingRegulator', model: SwitchingRegulatorModel.Lm2596Adj }, pins: EPIN_REG_LM2596, params: PARAMS_EMPTY, maxPowerWatts: 2.5 },
    datasheet: makeDatasheet('Texas Instruments', 'LM2596T-ADJ (TO-220-5)', 'TI SNVS124 150 kHz 3 A Buck Regulator', ModelFidelity.BehavioralApproximation, { vOpMin: 4.5, vOpMax: 40, vAbsMax: 45, iContMax: 3.0, pMaxWatts: 2.5 }, [], th(-40, 125, 150, 50, 1.4, 25, null, null, ThermalProvenance.DatasheetPlusDerivedTau), ['Averaged CCM/DCM PWM state-space model + 150 kHz analytical ripple.', 'Requires external inductor (OUT->VOUT), catch diode (GND->OUT), FB divider, and Cout.'], ['Averaged model (not cycle-by-cycle switching waveform).'], ['Tj >= 150 C thermal shutdown; Vin > 45 V damages IC.']),
  },
  {
    id: 'resistor',
    name: 'Resistor',
    shortCode: 'RES',
    category: ComponentCategory.Passive,
    description: "Axial carbon-film resistor obeying Ohm's Law with dynamic color bands.",
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 8, pins: TWO_PIN_HORIZ },
    electrical: { model: { kind: 'Resistor' }, pins: EPIN_TWO_ANALOG, params: PARAMS_RESISTOR, maxPowerWatts: 0.25 },
    datasheet: makeDatasheet('Generic Passive (CFR-25)', '1/4W Carbon-Film Axial Resistor', 'IEC 60063 / Vishay CFR25 Class', ModelFidelity.DatasheetBacked, { vOpMin: null, vOpMax: 250, vAbsMax: 250, iContMax: null, pMaxWatts: 0.25 }, TOL_RES, th(-55, 155, 155, 200, 0.025, 70, -350, null, ThermalProvenance.DatasheetPlusDerivedTau), ["Ohm's law I = V/R(T) with -350 ppm/C TCR and lumped RC thermal model."], ['Uses 5s still-air axial thermal time constant.'], ['Sustained power > derated power_rating or T >= 155 C burns open.']),
  },
  {
    id: 'potentiometer',
    name: 'Potentiometer',
    shortCode: 'POT',
    category: ComponentCategory.Passive,
    description: '3-terminal variable resistor divider with adjustable wiper ratio.',
    footprint: { size: { width: 3, height: 3 }, bodyHeightPx: 18, pins: THREE_PIN_TRIANGLE },
    electrical: { model: { kind: 'Potentiometer' }, pins: EPIN_POT, params: PARAMS_POT, maxPowerWatts: 0.5 },
    datasheet: makeDatasheet('Generic Passive', 'Single-Turn Linear Potentiometer (0.5W)', 'Linear Dual-Leg Divider Model', ModelFidelity.BehavioralApproximation, { vOpMin: null, vOpMax: 200, vAbsMax: 200, iContMax: null, pMaxWatts: 0.5 }, [], th(-20, 70, 85, 110, 0.45, 40, null, null, ThermalProvenance.GenericEstimated), ['Linear track split R_AW = R*(1-w), R_WB = R*w.'], ['Total dissipation used rather than per-segment heating.'], ['Power > 0.5 W or T >= 85 C overloads track.']),
  },
  {
    id: 'capacitor',
    name: 'Ceramic Capacitor',
    shortCode: 'CAP',
    category: ComponentCategory.Passive,
    description: 'Non-polarized ceramic capacitor with configurable series ESR (estimated default).',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 11, pins: TWO_HOLE_ANALOG },
    electrical: { model: { kind: 'Capacitor', polarized: false }, pins: EPIN_TWO_ANALOG, params: PARAMS_CAP_CERAMIC, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Ceramic (X7R)', 'Generic Ceramic Disc / MLCC (50V)', 'Generic X7R Behavioral Model', ModelFidelity.BehavioralApproximation, { vOpMin: -50, vOpMax: 50, vAbsMax: 50, iContMax: 2.0, pMaxWatts: null }, TOL_CAP, th(-55, 125, 125, 220, 0.02, 85, null, null, ThermalProvenance.GenericEstimated), ['Backward Euler companion stamp with ESR Joule heating.'], ['Scalar ESR; omits ESL and DC-bias derating.'], ['Exceeding v_rating or T >= 125 C fails open.']),
  },
  {
    id: 'cap_electrolytic',
    name: 'Electrolytic Capacitor',
    shortCode: 'ECP',
    category: ComponentCategory.Passive,
    description: 'Polarized aluminum electrolytic capacitor with configurable ESR (estimated generic default 1.0 Ohm).',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 16, pins: LED_PINS },
    electrical: { model: { kind: 'Capacitor', polarized: true }, pins: EPIN_DIODE, params: PARAMS_CAP_ELEC, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Electrolytic', 'Generic Radial Electrolytic (100uF 25V)', 'Generic Polarized Model', ModelFidelity.BehavioralApproximation, { vOpMin: -0.5, vOpMax: 25, vAbsMax: 25, iContMax: 2.0, pMaxWatts: null }, TOL_CAP, th(-40, 105, 105, 115, 0.55, 85, null, null, ThermalProvenance.GenericEstimated), ['Series R_esr + Backward Euler capacitance; detects reverse bias < -0.5 V.'], ['Constant ESR (use EEU-FR1E101 for cold ESR temperature curve).'], ['Reverse bias > 0.5 V or > v_rating causes failure.']),
  },
  {
    id: 'cap_elec_low_esr',
    name: 'Low-ESR Electrolytic (EEU-FR1E101)',
    shortCode: 'ECP',
    category: ComponentCategory.Passive,
    description: 'Panasonic FR-series 100uF 25V low-ESR polarized aluminum electrolytic capacitor (0.13 Ohm @ 100kHz).',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 16, pins: LED_PINS },
    electrical: { model: { kind: 'Capacitor', polarized: true }, pins: EPIN_DIODE, params: PARAMS_CAP_ELEC_LOW_ESR, maxPowerWatts: null },
    datasheet: makeDatasheet('Panasonic', 'EEU-FR1E101', 'Panasonic FR Series Datasheet (Z_max = 0.13 Ohm @ 20C, 0.43 Ohm @ -10C)', ModelFidelity.DatasheetBacked, { vOpMin: -0.5, vOpMax: 25, vAbsMax: 25, iContMax: 0.455, pMaxWatts: null }, TOL_CAP, th(-40, 105, 105, 115, 0.55, 85, null, null, ThermalProvenance.GenericEstimated), ['Datasheet cold ESR Arrhenius curve below +20 C (0.13 -> 0.43 Ohm @ -10 C).'], ['100 kHz datasheet impedance curve without ultrasonic ESL.'], ['Reverse voltage > 0.5 V or > 25 V DC fails capacitor.']),
  },
  {
    id: 'inductor',
    name: 'Inductor Coil',
    shortCode: 'IND',
    category: ComponentCategory.Passive,
    description: 'Magnetic flux coil with configurable winding resistance.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 11, pins: TWO_PIN_HORIZ },
    electrical: { model: { kind: 'Inductor' }, pins: EPIN_TWO_ANALOG, params: PARAMS_IND, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Magnetics', 'Radial/Axial Fixed Inductor (10mH)', 'Linear L + Winding R Companion', ModelFidelity.BehavioralApproximation, { vOpMin: null, vOpMax: 120, vAbsMax: 120, iContMax: 1.5, pMaxWatts: 1.0 }, [], th(-40, 125, 125, 80, 0.4, 85, null, null, ThermalProvenance.GenericEstimated), ['Backward Euler V = L*dI/dt + I*r_winding with winding heating.'], ['No core magnetic saturation.'], ['Current > 1.5 A or T >= 125 C burns open.']),
  },
  {
    id: 'led_red',
    name: 'LED (Red 5mm)',
    shortCode: 'LEDR',
    category: ComponentCategory.Semiconductors,
    description: 'Red light-emitting diode solved via Newton-Raphson Shockley model.',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 13, pins: LED_PINS },
    electrical: { model: { kind: 'Led', color: LedColor.Red }, pins: EPIN_DIODE, params: PARAMS_LED(2.0), maxPowerWatts: 0.1 },
    datasheet: makeDatasheet('Generic Optoelectronics', '5mm Red LED (2.0V / 20mA)', 'Standard 5mm Red LED Envelope', ModelFidelity.DatasheetBacked, { vOpMin: -5, vOpMax: 2.4, vAbsMax: 5, iContMax: 0.03, pMaxWatts: 0.1 }, [], th(-40, 85, 105, 350, 0.018, 25, null, -0.002, ThermalProvenance.GenericEstimated), ['Shockley exponential junction with -2 mV/C Vf tempco.'], ['Generic 5mm thermal capacitance 0.018 J/C.'], ['Current > 1.5*i_nom or reverse > 5 V burns LED open.']),
  },
  {
    id: 'led_green',
    name: 'LED (Green 5mm)',
    shortCode: 'LEDG',
    category: ComponentCategory.Semiconductors,
    description: 'Green light-emitting diode with ~2.2V forward voltage.',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 13, pins: LED_PINS },
    electrical: { model: { kind: 'Led', color: LedColor.Green }, pins: EPIN_DIODE, params: PARAMS_LED(2.2), maxPowerWatts: 0.1 },
    datasheet: makeDatasheet('Generic Optoelectronics', '5mm Green LED (2.2V / 20mA)', 'Standard 5mm Green LED Envelope', ModelFidelity.DatasheetBacked, { vOpMin: -5, vOpMax: 2.6, vAbsMax: 5, iContMax: 0.03, pMaxWatts: 0.1 }, [], th(-40, 85, 105, 350, 0.018, 25, null, -0.002, ThermalProvenance.GenericEstimated), ['Shockley exponential junction calibrated to 2.2 V @ 20 mA.'], ['Generic 5mm thermal approximation.'], ['Current > 1.5*i_nom or reverse > 5 V burns LED open.']),
  },
  {
    id: 'led_yellow',
    name: 'LED (Yellow 5mm)',
    shortCode: 'LEDY',
    category: ComponentCategory.Semiconductors,
    description: 'Yellow light-emitting diode with ~2.1V forward voltage.',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 13, pins: LED_PINS },
    electrical: { model: { kind: 'Led', color: LedColor.Yellow }, pins: EPIN_DIODE, params: PARAMS_LED(2.1), maxPowerWatts: 0.1 },
    datasheet: makeDatasheet('Generic Optoelectronics', '5mm Yellow LED (2.1V / 20mA)', 'Standard 5mm Yellow LED Envelope', ModelFidelity.DatasheetBacked, { vOpMin: -5, vOpMax: 2.5, vAbsMax: 5, iContMax: 0.03, pMaxWatts: 0.1 }, [], th(-40, 85, 105, 350, 0.018, 25, null, -0.002, ThermalProvenance.GenericEstimated), ['Shockley exponential junction calibrated to 2.1 V @ 20 mA.'], ['Generic 5mm thermal approximation.'], ['Current > 1.5*i_nom or reverse > 5 V burns LED open.']),
  },
  {
    id: 'led_blue',
    name: 'LED (Blue 5mm)',
    shortCode: 'LEDB',
    category: ComponentCategory.Semiconductors,
    description: 'High-brightness blue LED with ~3.1V forward voltage.',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 13, pins: LED_PINS },
    electrical: { model: { kind: 'Led', color: LedColor.Blue }, pins: EPIN_DIODE, params: PARAMS_LED(3.1, 5.0), maxPowerWatts: 0.12 },
    datasheet: makeDatasheet('Generic Optoelectronics', '5mm Blue LED (3.1V / 20mA)', 'Standard 5mm InGaN Blue LED', ModelFidelity.DatasheetBacked, { vOpMin: -5, vOpMax: 3.6, vAbsMax: 5, iContMax: 0.03, pMaxWatts: 0.12 }, [], th(-40, 85, 110, 350, 0.018, 25, null, -0.0025, ThermalProvenance.GenericEstimated), ['Shockley exponential junction calibrated to 3.1 V @ 20 mA.'], ['Generic 5mm thermal approximation.'], ['Current > 1.5*i_nom or reverse > 5 V burns LED open.']),
  },
  {
    id: 'diode',
    name: 'Silicon Diode (1N4148)',
    shortCode: 'DIO',
    category: ComponentCategory.Semiconductors,
    description: 'General-purpose PN junction diode solved via Newton-Raphson.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 8, pins: DIODE_PINS },
    electrical: { model: { kind: 'Diode' }, pins: EPIN_DIODE, params: PARAMS_DIODE, maxPowerWatts: 0.5 },
    datasheet: makeDatasheet('Vishay / ON Semi', '1N4148 (DO-35)', '1N4148 Fast Switching Diode Datasheet', ModelFidelity.DatasheetBacked, { vOpMin: -75, vOpMax: 1.0, vAbsMax: 75, iContMax: 0.3, pMaxWatts: 0.5 }, [], th(-65, 175, 175, 300, 0.02, 25, null, -0.002, ThermalProvenance.DatasheetPlusDerivedTau), ['Shockley exponential junction + r_series with -2 mV/C tempco.'], ['No ns reverse-recovery transient.'], ['Current > 300 mA or reverse > 75 V damages diode.']),
  },
  {
    id: 'diode_schottky',
    name: 'Schottky Diode (1N5822)',
    shortCode: 'SCH',
    category: ComponentCategory.Semiconductors,
    description: 'Vishay / ON Semiconductor 1N5822 40V 3A low-Vf Schottky barrier rectifier for buck freewheeling.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 10, pins: DIODE_PINS },
    electrical: { model: { kind: 'SchottkyDiode' }, pins: EPIN_DIODE, params: PARAMS_SCHOTTKY, maxPowerWatts: 2.2 },
    datasheet: makeDatasheet('Vishay / ON Semi', '1N5822 (DO-201AD)', '1N5822 40V 3A Schottky Rectifier Datasheet', ModelFidelity.DatasheetBacked, { vOpMin: -40, vOpMax: 0.55, vAbsMax: 40, iContMax: 3.0, pMaxWatts: 2.2 }, [], th(-65, 150, 150, 28, 0.25, 25, null, -0.002, ThermalProvenance.DatasheetPlusDerivedTau), ['Shockley Schottky barrier calibrated to ~0.45 V @ 1 A + 0.04 Ohm.'], ['Omits >1 MHz junction capacitance.'], ['Current > 3 A or reverse > 40 V damages diode.']),
  },
  {
    id: 'zener_diode',
    name: 'Zener Diode',
    shortCode: 'ZEN',
    category: ComponentCategory.Semiconductors,
    description: 'Voltage reference diode with forward conduction and reverse Zener breakdown.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 8, pins: DIODE_PINS },
    electrical: { model: { kind: 'ZenerDiode' }, pins: EPIN_DIODE, params: PARAMS_ZENER, maxPowerWatts: 0.5 },
    datasheet: makeDatasheet('Vishay / ON Semi', 'BZX55C5V1 / 1N5231B', '500mW DO-35 Zener Reference Diode', ModelFidelity.BehavioralApproximation, { vOpMin: -5.1, vOpMax: 0.9, vAbsMax: 10.1, iContMax: 0.15, pMaxWatts: 0.5 }, TOL_ZEN, th(-65, 175, 175, 300, 0.02, 25, null, -0.002, ThermalProvenance.DatasheetPlusDerivedTau), ['Forward Shockley + piecewise reverse Zener clamp at -V_zener.'], ['Sharp piecewise breakdown knee.'], ['Power > 0.5 W or current > 150 mA causes failure.']),
  },
  {
    id: 'bjt_npn',
    name: 'NPN Transistor (PN2222A / BC547 / TIP120)',
    shortCode: 'NPN',
    category: ComponentCategory.Semiconductors,
    description: 'NPN BJT & Darlington family: 2N3904, PN2222A, 2N2222A TO-18 can, MMBT3904 SOT-23, BC547B, BC548B, SS8050, BD139, TIP31C, TIP120.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 13, pins: THREE_PIN_INLINE_BJT_EBC },
    electrical: { model: { kind: 'Bjt', isNpn: true }, pins: EPIN_BJT, params: PARAMS_BJT, maxPowerWatts: 0.625 },
    datasheet: makeDatasheet('ON Semiconductor', 'PN2222A (TO-92 E-B-C)', 'PN2222A General-Purpose NPN Datasheet', ModelFidelity.DatasheetBacked, { vOpMin: 0, vOpMax: 40, vAbsMax: 40, iContMax: 0.6, pMaxWatts: 0.625 }, TOL_BJT, th(-55, 150, 150, 200, 0.05, 25, null, -0.002, ThermalProvenance.DatasheetPlusDerivedTau), ['Ebers-Moll transport model with Ic/T-dependent hFE, V_T(T), -2 mV/C Vbe drift, and Darlington twin-Vbe/8k1 shunt for TIP120.'], ['Package pinout & ratings follow selected variant (E-B-C, C-B-E, E-C-B, B-C-E, TO-18, SOT-23).'], ['Exceeding VCEO, IC_max, or PD/Tj_max damages transistor.']),
  },
  {
    id: 'bjt_pnp',
    name: 'PNP Transistor (2N3906 / BC557 / TIP125)',
    shortCode: 'PNP',
    category: ComponentCategory.Semiconductors,
    description: 'PNP BJT & Darlington family: 2N3906, PN2907A, 2N2907A TO-18 can, BC557B, BC558B, SS8550, BD140, TIP32C, TIP125, TIP127.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 13, pins: THREE_PIN_INLINE_BJT_EBC },
    electrical: { model: { kind: 'Bjt', isNpn: false }, pins: EPIN_BJT, params: PARAMS_BJT, maxPowerWatts: 0.625 },
    datasheet: makeDatasheet('ON Semiconductor', '2N3906 (TO-92 E-B-C)', '2N3906 General-Purpose PNP Datasheet', ModelFidelity.DatasheetBacked, { vOpMin: 0, vOpMax: 40, vAbsMax: 40, iContMax: 0.2, pMaxWatts: 0.625 }, TOL_BJT, th(-55, 150, 150, 200, 0.05, 25, null, -0.002, ThermalProvenance.DatasheetPlusDerivedTau), ['Complementary Ebers-Moll PNP transport model with Ic/T-dependent hFE and Darlington twin-Vbe for TIP125/TIP127.'], ['Package pinout & ratings follow selected variant (E-B-C, C-B-E, E-C-B, B-C-E, TO-18).'], ['Exceeding |VCEO|, |IC_max|, or PD/Tj_max damages transistor.']),
  },
  {
    id: 'mosfet_n',
    name: 'N-Channel MOSFET (IRFZ44N / IRLZ44N / 2N7000)',
    shortCode: 'FET',
    category: ComponentCategory.Semiconductors,
    description: 'Enhancement N-MOSFET family: 2N7000 (S-G-D), BS170 (D-G-S), IRFZ44N (10V gate), IRLZ44N (5V logic), STP55NF06L, IRF540N, IRFP250N.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 20, pins: THREE_PIN_INLINE_MOSFET_GDS },
    electrical: { model: { kind: 'Mosfet', isNChannel: true }, pins: EPIN_MOSFET, params: PARAMS_MOSFET, maxPowerWatts: 2.4 },
    datasheet: makeDatasheet('Infineon / IR', 'IRFZ44N (TO-220AB G-D-S)', 'IRFZ44N Standard-Gate N-MOSFET Datasheet', ModelFidelity.DatasheetBacked, { vOpMin: 0, vOpMax: 55, vAbsMax: 55, iContMax: 49.0, pMaxWatts: 2.4 }, [], th(-55, 175, 175, 62, 0.72, 25, null, null, ThermalProvenance.DatasheetPlusDerivedTau), ['Gate-overdrive-calibrated Shichman-Hodges channel + PTC RDS(on)(T) + S->D body diode + Backward Euler Ciss input cap.'], ['Requires full gate drive (10V for IRFZ44N vs 4.5-5V for IRLZ44N/STP55NF06L) to reach datasheet RDS(on); omits Miller Crss plateau.'], ['|VGS| > VGS_max (e.g. ±16V IRLZ44N / ±20V IRFZ44N), VDS > VDS_max, ID > ID_max, or Tj >= 175 C damages FET.']),
  },
  {
    id: 'mosfet_p',
    name: 'P-Channel MOSFET (IRF9540N / BS250P / IRLML6402)',
    shortCode: 'PFET',
    category: ComponentCategory.Semiconductors,
    description: 'Enhancement P-MOSFET family: BS250P (TO-92 D-G-S), IRF9540N (TO-220 100V/23A), FQP27P06 (60V/27A), IRLML6402 (SOT-23 logic-level).',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 20, pins: THREE_PIN_INLINE_MOSFET_GDS },
    electrical: { model: { kind: 'Mosfet', isNChannel: false }, pins: EPIN_MOSFET, params: PARAMS_MOSFET, maxPowerWatts: 2.4 },
    datasheet: makeDatasheet('Infineon / IR', 'IRF9540N (TO-220AB G-D-S)', 'IRF9540N P-Channel Power MOSFET Datasheet', ModelFidelity.DatasheetBacked, { vOpMin: 0, vOpMax: 100, vAbsMax: 100, iContMax: 23.0, pMaxWatts: 2.4 }, [], th(-55, 175, 175, 62, 0.85, 25, null, null, ThermalProvenance.DatasheetPlusDerivedTau), ['Complementary P-Channel model turning ON when VGS < -|Vth|, with D->S body diode and Backward Euler Ciss.'], ['Standard-gate IRF9540N/FQP27P06/BS250P need VGS = -10V for full RDS(on); IRLML6402 saturates at -4.5V (±12V Vgs max).'], ['|VGS| > VGS_max, |VDS| > VDS_max, |ID| > ID_max, or Tj >= Tj_max damages FET.']),
  },
  {
    id: 'spst_switch',
    name: 'SPST Toggle Switch',
    shortCode: 'SW1',
    category: ComponentCategory.Switches,
    description: 'Latching single-pole single-throw mechanical switch (click in workspace/inspector).',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 12, pins: TWO_PIN_HORIZ },
    electrical: { model: { kind: 'Switch', momentary: false }, pins: EPIN_TWO_ANALOG, params: PARAMS_SWITCH, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Electro-Mechanical', 'Miniature SPST Toggle Switch', '30V DC / 2A Contact Model', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: 30, iContMax: 2.0, pMaxWatts: null }, [], null, ['Switches between r_on (10 mOhm) and 1 GOhm open state.'], ['Zero contact bounce.'], ['Current > 2 A stresses contacts.']),
  },
  {
    id: 'spdt_switch',
    name: 'SPDT Slide Switch',
    shortCode: 'SPDT',
    category: ComponentCategory.Switches,
    description: 'Single-pole double-throw selector switch (COM -> NC or NO).',
    footprint: { size: { width: 3, height: 3 }, bodyHeightPx: 13, pins: THREE_PIN_TRIANGLE },
    electrical: { model: { kind: 'SpdtSwitch' }, pins: EPIN_SPDT, params: PARAMS_SPDT, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Electro-Mechanical', 'Miniature Slide Switch', 'Break-Before-Make Selector (30V / 0.3A)', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 30, vAbsMax: 30, iContMax: 0.3, pMaxWatts: null }, [], null, ['Bridges COM to NC or NO at 10 mOhm.'], ['No contact bounce.'], ['Current > 300 mA stresses contacts.']),
  },
  {
    id: 'pushbutton',
    name: 'Tactile Pushbutton',
    shortCode: 'BTN',
    category: ComponentCategory.Switches,
    description: 'Tactile 2-pin normally-open pushbutton switch.',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 11, pins: TWO_HOLE_ANALOG },
    electrical: { model: { kind: 'Switch', momentary: true }, pins: EPIN_TWO_ANALOG, params: PARAMS_SWITCH, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Electro-Mechanical', '6x6mm Tactile Pushbutton (24V / 50mA)', 'Standard Tactile Dome Rating', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 24, vAbsMax: 24, iContMax: 0.05, pMaxWatts: null }, [], null, ['10 mOhm closed / 1 GOhm open contact.'], ['No mechanical bounce.'], ['Current > 50 mA overloads dome.']),
  },
  {
    id: 'dip_switch_4',
    name: '4-Way DIP Switch',
    shortCode: 'DIP4',
    category: ComponentCategory.Switches,
    description: 'Breadboard-compatible 8-pin 4-channel DIP switch bank.',
    footprint: { size: { width: 4, height: 4 }, bodyHeightPx: 12, pins: EIGHT_PIN_DIP },
    electrical: { model: { kind: 'DipSwitch4' }, pins: EPIN_DIP8_ANALOG, params: PARAMS_DIP4, maxPowerWatts: null },
    datasheet: makeDatasheet('Generic Electro-Mechanical', '4-Position 0.3-inch DIP Switch', '24V / 100mA Steady Carry Rating', ModelFidelity.Ideal, { vOpMin: null, vOpMax: 24, vAbsMax: 24, iContMax: 0.1, pMaxWatts: null }, [], null, ['Four isolated opposing pin pairs switching between 10 mOhm and 1 GOhm.'], ['Ideal switch contacts.'], ['Current > 100 mA stresses contacts.']),
  },
  {
    id: 'voltmeter',
    name: 'DC Voltmeter',
    shortCode: 'VMT',
    category: ComponentCategory.Instruments,
    description: 'High-impedance (100 MOhm) differential voltage measurement probe.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 17, pins: BATTERY_PINS },
    electrical: { model: { kind: 'Voltmeter' }, pins: EPIN_TWO_ANALOG, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Bench Instrument', 'Ideal Voltmeter (100 MOhm)', 'High-Impedance Probe', ModelFidelity.Ideal, { vOpMin: null, vOpMax: null, vAbsMax: null, iContMax: null, pMaxWatts: null }, [], null, ['100 MOhm differential input impedance.'], ['Does not clip or saturate.'], ['No modeled failure condition.']),
  },
  {
    id: 'ammeter',
    name: 'DC Ammeter',
    shortCode: 'AMT',
    category: ComponentCategory.Instruments,
    description: 'Low-impedance (1 mOhm shunt) series current meter.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 17, pins: BATTERY_PINS },
    electrical: { model: { kind: 'Ammeter' }, pins: EPIN_TWO_ANALOG, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Bench Instrument', 'Ideal Ammeter Shunt (1 mOhm)', 'Low Burden Series Current Shunt', ModelFidelity.Ideal, { vOpMin: null, vOpMax: null, vAbsMax: null, iContMax: null, pMaxWatts: null }, [], null, ['Stamps 1 mOhm branch sensor element in series.'], ['Does not blow an internal fuse.'], ['No modeled failure condition.']),
  },
  {
    id: 'multimeter',
    name: 'Bench Multimeter',
    shortCode: 'DMM',
    category: ComponentCategory.Instruments,
    description: 'Digital multimeter probe measuring differential voltage, current, and power.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 18, pins: BATTERY_PINS },
    electrical: { model: { kind: 'Multimeter' }, pins: EPIN_TWO_ANALOG, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Bench Instrument', 'In-Circuit Digital Multimeter', 'High-Impedance (100 MOhm) Probe', ModelFidelity.Ideal, { vOpMin: null, vOpMax: null, vAbsMax: null, iContMax: null, pMaxWatts: null }, [], null, ['100 MOhm differential input sensing branch voltage.'], ['Ideal meter readout.'], ['No modeled failure condition.']),
  },
  {
    id: 'oscilloscope_probe',
    name: 'Oscilloscope Probe',
    shortCode: 'OSC',
    category: ComponentCategory.Instruments,
    description: 'High-impedance waveform probe feeding the bottom-panel oscilloscope trace.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 17, pins: BATTERY_PINS },
    electrical: { model: { kind: 'OscilloscopeProbe' }, pins: EPIN_TWO_ANALOG, params: PARAMS_EMPTY, maxPowerWatts: null },
    datasheet: makeDatasheet('Bench Instrument', 'Ideal 1x/10x Scope Probe (100 MOhm)', 'Zero-Capacitance Time-Domain Probe', ModelFidelity.Ideal, { vOpMin: null, vOpMax: null, vAbsMax: null, iContMax: null, pMaxWatts: null }, [], null, ['Samples node difference at 100 MOhm per transient time step.'], ['Omits 10-15 pF probe tip capacitance.'], ['No modeled failure condition.']),
  },
  {
    id: 'transformer',
    name: 'Step-Down Transformer',
    shortCode: 'XFM',
    category: ComponentCategory.AcTransformers,
    description: 'Magnetically coupled 4-terminal step-down AC transformer with magnetizing inductance, winding resistance, and VA limit.',
    footprint: { size: { width: 3, height: 3 }, bodyHeightPx: 22, pins: FOUR_PIN_QUAD },
    electrical: { model: { kind: 'Transformer' }, pins: EPIN_TRANSFORMER, params: PARAMS_XFMR, maxPowerWatts: 15.0 },
    datasheet: makeDatasheet('Hammond Manufacturing', '166G12 (120V -> 12V / 15VA)', 'Magnetic Core + Winding R + L_mag Model', ModelFidelity.BehavioralApproximation, { vOpMin: null, vOpMax: 350, vAbsMax: 350, iContMax: 3.0, pMaxWatts: 15.0 }, [], th(-10, 85, 115, 25, 8.0, 40, null, null, ThermalProvenance.GenericEstimated), ['Backward Euler magnetizing L_mag blocks steady DC while transforming AC by k * Ns/Np.', 'Includes primary/secondary copper resistances and soft VA core saturation.'], ['Simplified core hysteresis loop.'], ['Sustained overload > max_va or T >= 115 C overheats windings.']),
  },
  {
    id: 'transformer_stepup',
    name: 'Step-Up Transformer',
    shortCode: 'XFU',
    category: ComponentCategory.AcTransformers,
    description: 'Dedicated step-up AC transformer (e.g. 1:10 / 1:20 boost) with magnetizing L_mag, copper resistance, and VA rating.',
    footprint: { size: { width: 3, height: 3 }, bodyHeightPx: 24, pins: FOUR_PIN_QUAD },
    electrical: { model: { kind: 'Transformer' }, pins: EPIN_TRANSFORMER, params: PARAMS_XFMR_STEPUP, maxPowerWatts: 30.0 },
    datasheet: makeDatasheet('Triad / Hammond Class', '1:10 Step-Up Inverter Transformer (30VA)', 'Magnetic Core Step-Up Model', ModelFidelity.BehavioralApproximation, { vOpMin: null, vOpMax: 600, vAbsMax: 800, iContMax: 5.0, pMaxWatts: 30.0 }, [], th(-10, 85, 125, 18, 12.0, 40, null, null, ThermalProvenance.GenericEstimated), ['Boosts AC input by k * Ns/Np (default 10x step-up when turns_ratio Np:Ns = 0.10).', 'Models magnetizing inductance L_mag (blocks steady DC), primary/secondary winding resistance, and VA knee.'], ['Secondary capacitance resonance above 50 kHz is approximated.'], ['Exceeding VA rating or T >= 125 C burns insulation open.']),
  },
  {
    id: 'opamp',
    name: 'Operational Amplifier',
    shortCode: 'OPA',
    category: ComponentCategory.OpAmps,
    description: '5-pin differential amplifier with rail clamping and open-loop gain.',
    footprint: { size: { width: 3, height: 3 }, bodyHeightPx: 12, pins: FIVE_PIN_OPAMP },
    electrical: { model: { kind: 'OpAmp' }, pins: EPIN_OPAMP, params: PARAMS_OPAMP, maxPowerWatts: 0.5 },
    datasheet: makeDatasheet('Generic Analog IC', '5-Pin Behavioral Op-Amp', 'Linear + Rail Clamp Macro-Model', ModelFidelity.BehavioralApproximation, { vOpMin: 1, vOpMax: 18, vAbsMax: 18, iContMax: 0.2, pMaxWatts: 0.5 }, [], th(-40, 85, 150, 120, null, 25, null, null, ThermalProvenance.GenericEstimated), ['High-gain differential core clamped to [V- + 0.05V, V+ - 0.05V].'], ['No GBW rolloff or slew rate limit.'], ['Supply span > 18 V overloads IC.']),
  },
  {
    id: 'ic_555',
    name: 'NE555 Timer IC',
    shortCode: '555',
    category: ComponentCategory.OpAmps,
    description: 'Standard 0.3-inch 8-pin DIP timer IC (fits directly across breadboard trench).',
    footprint: { size: { width: 4, height: 4 }, bodyHeightPx: 12, pins: EIGHT_PIN_DIP },
    electrical: { model: { kind: 'Timer555' }, pins: EPIN_555, params: PARAMS_EMPTY, maxPowerWatts: 0.6 },
    datasheet: makeDatasheet('Texas Instruments', 'NE555P (PDIP-8)', 'TI NE555 Datasheet (SLFS022I)', ModelFidelity.BehavioralApproximation, { vOpMin: 4.5, vOpMax: 16, vAbsMax: 18, iContMax: 0.2, pMaxWatts: 0.6 }, [], th(0, 70, 150, 85, null, 25, null, null, ThermalProvenance.DatasheetSpecified), ['Internal 5k-5k-5k ladder, SR comparator latch, DISCH open-collector pull-down, and output stage.'], ['Ignores ns propagation spikes.'], ['Supply Vcc > 18 V damages IC.']),
  },
  {
    id: 'gate_nand',
    name: '2-Input NAND Gate',
    shortCode: 'NAN',
    category: ComponentCategory.DigitalLogic,
    description: 'CMOS 5V digital NAND gate.',
    footprint: { size: { width: 3, height: 3 }, bodyHeightPx: 11, pins: THREE_PIN_TRIANGLE },
    electrical: { model: { kind: 'DigitalGate', gate: GateKind.Nand }, pins: EPIN_GATE_2, params: PARAMS_EMPTY, maxPowerWatts: 0.25 },
    datasheet: makeDatasheet('Generic 5V CMOS', '2-Input CMOS 5V NAND Gate', 'Fixed 5V Threshold Behavioral Model', ModelFidelity.BehavioralApproximation, { vOpMin: 2, vOpMax: 6, vAbsMax: 7, iContMax: 0.05, pMaxWatts: 0.25 }, [], th(-40, 85, 150, 125, null, 25, null, null, ThermalProvenance.GenericEstimated), ['NAND at 2.5 V threshold with 50 Ohm output driver to 5 V / 0 V.'], ['Fixed 5V rail swing without external VCC pin.'], ['Terminal > 6 V causes damage.']),
  },
  {
    id: 'gate_and',
    name: '2-Input AND Gate',
    shortCode: 'AND',
    category: ComponentCategory.DigitalLogic,
    description: 'CMOS 5V digital AND gate.',
    footprint: { size: { width: 3, height: 3 }, bodyHeightPx: 11, pins: THREE_PIN_TRIANGLE },
    electrical: { model: { kind: 'DigitalGate', gate: GateKind.And }, pins: EPIN_GATE_2, params: PARAMS_EMPTY, maxPowerWatts: 0.25 },
    datasheet: makeDatasheet('Generic 5V CMOS', '2-Input CMOS 5V AND Gate', 'Fixed 5V Threshold Behavioral Model', ModelFidelity.BehavioralApproximation, { vOpMin: 2, vOpMax: 6, vAbsMax: 7, iContMax: 0.05, pMaxWatts: 0.25 }, [], th(-40, 85, 150, 125, null, 25, null, null, ThermalProvenance.GenericEstimated), ['AND at 2.5 V threshold with 50 Ohm output driver.'], ['Fixed 5V rail swing.'], ['Terminal > 6 V causes failure.']),
  },
  {
    id: 'gate_not',
    name: 'Inverter (NOT Gate)',
    shortCode: 'NOT',
    category: ComponentCategory.DigitalLogic,
    description: 'CMOS 5V digital inverter gate.',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 10, pins: TWO_HOLE_ANALOG },
    electrical: { model: { kind: 'DigitalGate', gate: GateKind.Not }, pins: EPIN_GATE_NOT, params: PARAMS_EMPTY, maxPowerWatts: 0.25 },
    datasheet: makeDatasheet('Generic 5V CMOS', 'Single CMOS 5V Inverter Gate', 'Fixed 5V Threshold Behavioral Model', ModelFidelity.BehavioralApproximation, { vOpMin: 2, vOpMax: 6, vAbsMax: 7, iContMax: 0.05, pMaxWatts: 0.25 }, [], th(-40, 85, 150, 125, null, 25, null, null, ThermalProvenance.GenericEstimated), ['Inverts input relative to 2.5 V threshold with 50 Ohm push-pull driver.'], ['Fixed 5V output swing.'], ['Terminal > 6 V causes damage.']),
  },
  {
    id: 'ldr_sensor',
    name: 'Photoresistor (LDR)',
    shortCode: 'LDR',
    category: ComponentCategory.SensorsActuators,
    description: 'Light-dependent CdS resistor responding dynamically to both ambient light and real LED beams in the workspace.',
    footprint: { size: { width: 2, height: 1 }, bodyHeightPx: 8, pins: TWO_HOLE_ANALOG },
    electrical: { model: { kind: 'SensorActuator', transducer: TransducerKind.Photoresistor }, pins: EPIN_TWO_ANALOG, params: PARAMS_LDR, maxPowerWatts: 0.2 },
    datasheet: makeDatasheet('Senba Optoelectronics', 'GL5528 CdS Photoresistor', 'Optical Flux + Ambient Light Model', ModelFidelity.BehavioralApproximation, { vOpMin: null, vOpMax: 150, vAbsMax: 150, iContMax: null, pMaxWatts: 0.1 }, [], th(-30, 70, 75, 250, 0.03, 25, null, null, ThermalProvenance.GenericEstimated), ['Combines ambient illumination with directional optical flux from active LEDs (with beam cone + occlusion).'], ['CdS ~20 ms rise/fall time is smoothed per transient step.'], ['Power > 0.1 W or T >= 75 C overheats cell.']),
  },
  {
    id: 'pir_sensor',
    name: 'PIR Motion Sensor (HC-SR501)',
    shortCode: 'PIR',
    category: ComponentCategory.SensorsActuators,
    description: 'Passive infrared pyroelectric motion detector (VCC, 3.3V active-HIGH OUT, GND) with configurable range & sensitivity cone.',
    footprint: { size: { width: 3, height: 3 }, bodyHeightPx: 18, pins: THREE_PIN_PIR },
    electrical: { model: { kind: 'SensorActuator', transducer: TransducerKind.PirMotion }, pins: EPIN_PIR, params: PARAMS_PIR, maxPowerWatts: 0.35 },
    datasheet: makeDatasheet('Generic Pyroelectric', 'HC-SR501 Fresnel PIR Module', 'BISS0001 + RE200B Motion Cone Model', ModelFidelity.BehavioralApproximation, { vOpMin: 4.5, vOpMax: 20, vAbsMax: 20, iContMax: 0.065, pMaxWatts: 0.35 }, [], th(-15, 70, 85, 95, 0.4, 25, null, null, ThermalProvenance.GenericEstimated), ['Draws ~50 uA quiescent from VCC->GND; outputs 3.3V HIGH (~100 Ohm) when triggered by workspace motion or manual trigger.'], ['Detects simulated warm motion targets inside its viewing cone.'], ['Reverse polarity or VCC > 20 V damages internal 3.3V regulator.']),
  },
  {
    id: 'optical_motion_sensor',
    name: 'Optical Motion Sensor (TCRT5000)',
    shortCode: 'OPT',
    category: ComponentCategory.SensorsActuators,
    description: 'Active IR reflective / tachometer sensor (VCC, DO, AO, GND) detecting nearby moving targets and spinning DC motor shafts.',
    footprint: { size: { width: 4, height: 3 }, bodyHeightPx: 14, pins: FOUR_PIN_OPTICAL_MOTION },
    electrical: { model: { kind: 'SensorActuator', transducer: TransducerKind.OpticalMotion }, pins: EPIN_OPTICAL_MOTION, params: PARAMS_OPTICAL_MOTION, maxPowerWatts: 0.25 },
    datasheet: makeDatasheet('Vishay / LM393 Class', 'TCRT5000L + LM393 IR Module', '950nm Reflective Optical & Tachometer Model', ModelFidelity.BehavioralApproximation, { vOpMin: 3.3, vOpMax: 5.5, vAbsMax: 6.0, iContMax: 0.05, pMaxWatts: 0.25 }, [], th(-25, 85, 100, 110, 0.3, 25, null, null, ThermalProvenance.GenericEstimated), ['Senses spinning DC motors or workspace targets inside its sensing cone; drives analog AO and comparator DO.'], ['Tachometer modulation simplifies high-RPM pulse trains into averaged frequency/reflectance level.'], ['VCC > 6.0 V or reverse polarity damages IR LED / comparator.']),
  },
  {
    id: 'dc_motor',
    name: 'Brushed DC Motor',
    shortCode: 'MTR',
    category: ComponentCategory.SensorsActuators,
    description: 'Vertically mounted brushed DC hobby motor with armature resistance, back-EMF, and nominal RPM rating.',
    footprint: { size: { width: 3, height: 1 }, bodyHeightPx: 38, pins: MOTOR_PINS },
    electrical: { model: { kind: 'DcMotor' }, pins: EPIN_MOTOR, params: PARAMS_MOTOR, maxPowerWatts: 12.0 },
    datasheet: makeDatasheet('Generic Electro-Mechanical', '130/260 Brushed PM DC Motor', 'Armature R + Back-EMF Behavioral Model', ModelFidelity.BehavioralApproximation, { vOpMin: 1, vOpMax: 9, vAbsMax: 12, iContMax: 2.5, pMaxWatts: 12.0 }, [], th(-10, 65, 110, 15, 12.0, 25, null, null, ThermalProvenance.GenericEstimated), ['Armature R (3.5 Ohm) + back-EMF scaling RPM linearly with terminal voltage.'], ['No static friction deadband or shaft load torque input.'], ['Current > 2.5 A or T >= 110 C burns windings.']),
  },
  {
    id: 'mcu_8pin',
    name: '8-Pin Microcontroller',
    shortCode: 'MCU',
    category: ComponentCategory.Microcontrollers,
    description: 'Breadboard-compatible 8-pin DIP microcontroller (GPIO, PWM, ADC).',
    footprint: { size: { width: 4, height: 4 }, bodyHeightPx: 12, pins: EIGHT_PIN_DIP },
    electrical: { model: { kind: 'Microcontroller' }, pins: EPIN_MCU_8, params: PARAMS_MCU, maxPowerWatts: 0.5 },
    datasheet: makeDatasheet('Microchip (Placeholder)', 'DIP-8 MCU Package (ATtiny85 Form)', 'Preview Footprint Only', ModelFidelity.PreviewOnly, { vOpMin: 2.7, vOpMax: 5.5, vAbsMax: 6.0, iContMax: 0.2, pMaxWatts: 0.5 }, [], th(-40, 85, 150, 100, null, 25, null, null, ThermalProvenance.GenericEstimated), ['Physical 0.3-inch DIP-8 breadboard placement & pinout labels only.'], ['Unsupported in MNA solver (Preview Only).'], ['No electrical failure simulation.']),
  },
  {
    id: 'arduino_uno_r3',
    name: 'Arduino Uno R3',
    shortCode: 'UNO',
    category: ComponentCategory.Microcontrollers,
    description: 'Arduino Uno R3 Rev3 board powered by a cycle-accurate 16 MHz ATmega328P AVR core, onboard 5V/3.3V regulators, D13 LED, and MNA-coupled GPIO/PWM/ADC/UART pins.',
    footprint: { size: { width: 18, height: 9 }, bodyHeightPx: 18, pins: UNO_R3_PINS },
    electrical: { model: { kind: 'ArduinoUnoR3' }, pins: EPIN_UNO_R3, params: PARAMS_EMPTY, maxPowerWatts: 0.5 },
    datasheet: makeDatasheet('Microchip / Arduino', 'ATmega328P / Uno R3 Rev3', 'Microchip ATmega328P (DS40002061) & Uno R3 Schematic', ModelFidelity.DatasheetBacked, { vOpMin: 2.7, vOpMax: 5.5, vAbsMax: 20.0, iContMax: 0.2, pMaxWatts: 0.5 }, [], th(-40, 85, 105, 65, 0.45, 25, null, null, ThermalProvenance.DatasheetPlusDerivedTau), ['Requires electrical power + GND return: USB 5V (Pin 29), ext 5V (Pin 19), or VIN (Pin 22).', 'Models NCP1117 5V LDO, LP2985 3.3V LDO, U5A switchover >= 6.6V, XF1 500mA polyfuse, and 2.7V BOD.', 'Executes ATmega328P instructions & Arduino sketches with 28 Ohm GPIO drivers.'], ['PWM uses cycle-averaged DC targets during UI transient steps.'], ['VCC < 2.7V holds BOD reset; GPIO > 40 mA or VIN > 20 V triggers fault.']),
  },
];

export const BENCH_POWER_SUPPLY_DEF: ComponentDef = {
  id: 'bench_power_supply',
  name: 'Lab Bench Power Supply',
  shortCode: 'PSU',
  category: ComponentCategory.Power,
  description: 'Built-in regulated laboratory bench power supply (0-200V, 0.01-1000A) with CV/CC limiting.',
  footprint: { size: { width: 5, height: 3 }, bodyHeightPx: 26, pins: BENCH_PSU_PINS },
  electrical: { model: { kind: 'BenchPowerSupply' }, pins: EPIN_DC_SOURCE, params: PARAMS_BENCH_PSU, maxPowerWatts: null },
  datasheet: makeDatasheet('PixelCircuit Lab Instrument', 'Integrated CC/CV Bench Supply (0-200V / 1000A)', 'Built-in CV/CC Model', ModelFidelity.BehavioralApproximation, { vOpMin: 0, vOpMax: 200, vAbsMax: 200, iContMax: 1000.0, pMaxWatts: 200000 }, [], null, ['Provides DC rail anchored at (-) when no explicit GND is placed; enforces CC foldback above i_limit.'], ['High-power bench range (200V / 1000A) stays numerically well-conditioned across series/load paths.'], ['Overload above i_limit enters protective CC foldback.']),
};

const defMap = new Map<string, ComponentDef>();
for (const d of BUILTIN_DEFS) {
  defMap.set(d.id, d);
}
defMap.set(BENCH_POWER_SUPPLY_DEF.id, BENCH_POWER_SUPPLY_DEF);

export const ComponentCatalog = {
  all(): ComponentDef[] {
    return BUILTIN_DEFS;
  },
  byId(id: string): ComponentDef | undefined {
    return defMap.get(id);
  },
  search(query: string, category: ComponentCategory | null): ComponentDef[] {
    const q = query.trim().toLowerCase();
    return BUILTIN_DEFS.filter((def) => {
      if (category !== null && def.category !== category) return false;
      if (!q) return true;
      return (
        def.name.toLowerCase().includes(q) ||
        def.shortCode.toLowerCase().includes(q) ||
        def.id.toLowerCase().includes(q) ||
        def.description.toLowerCase().includes(q)
      );
    });
  },
};
