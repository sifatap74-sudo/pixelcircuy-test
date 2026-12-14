import {
  LinearRegulatorModel,
  SwitchingRegulatorModel,
  ThermalRatings,
  DEFAULT_AMBIENT_TEMP_C,
  deratedMaxPowerWatts,
} from './datasheet';
import { PinId } from './geometry';

export enum ComponentCategory {
  Breadboards = 'Breadboards',
  Power = 'Power',
  Passive = 'Passive',
  Semiconductors = 'Semiconductors',
  Switches = 'Switches',
  Instruments = 'Instruments',
  AcTransformers = 'AcTransformers',
  OpAmps = 'OpAmps',
  DigitalLogic = 'DigitalLogic',
  SensorsActuators = 'SensorsActuators',
  Microcontrollers = 'Microcontrollers',
}

export const ALL_CATEGORIES: ComponentCategory[] = [
  ComponentCategory.Breadboards,
  ComponentCategory.Power,
  ComponentCategory.Passive,
  ComponentCategory.Semiconductors,
  ComponentCategory.Switches,
  ComponentCategory.Instruments,
  ComponentCategory.AcTransformers,
  ComponentCategory.OpAmps,
  ComponentCategory.DigitalLogic,
  ComponentCategory.SensorsActuators,
  ComponentCategory.Microcontrollers,
];

export function categoryLabel(c: ComponentCategory): string {
  switch (c) {
    case ComponentCategory.Breadboards:
      return 'Breadboards';
    case ComponentCategory.Power:
      return 'Power & Ground';
    case ComponentCategory.Passive:
      return 'Basic & Passive';
    case ComponentCategory.Semiconductors:
      return 'Semiconductors';
    case ComponentCategory.Switches:
      return 'Switches & Inputs';
    case ComponentCategory.Instruments:
      return 'Instruments';
    case ComponentCategory.AcTransformers:
      return 'AC & Transformers';
    case ComponentCategory.OpAmps:
      return 'Op-Amps & Analog IC';
    case ComponentCategory.DigitalLogic:
      return 'Digital Logic & IC';
    case ComponentCategory.SensorsActuators:
      return 'Sensors & Motors';
    case ComponentCategory.Microcontrollers:
      return 'Microcontrollers';
  }
}

export enum LogicFamily {
  Cmos5V = 'Cmos5V',
  Cmos3V3 = 'Cmos3V3',
  Ttl5V = 'Ttl5V',
}

export type PinDomain =
  | { kind: 'Power' }
  | { kind: 'Ground' }
  | { kind: 'Analog' }
  | { kind: 'Digital'; family: LogicFamily }
  | { kind: 'MechanicalProxy' };

export function pinDomainLabel(d: PinDomain): string {
  switch (d.kind) {
    case 'Power':
      return 'Power';
    case 'Ground':
      return 'Ground';
    case 'Analog':
      return 'Analog';
    case 'Digital':
      return d.family === LogicFamily.Cmos5V
        ? 'CMOS 5V'
        : d.family === LogicFamily.Cmos3V3
        ? 'CMOS 3.3V'
        : 'TTL 5V';
    case 'MechanicalProxy':
      return 'Mech/Env';
  }
}

export enum ParamUnit {
  Ohms = 'Ohms',
  Volts = 'Volts',
  Amps = 'Amps',
  Farads = 'Farads',
  Henries = 'Henries',
  Hertz = 'Hertz',
  Watts = 'Watts',
  Ratio = 'Ratio',
  Percent = 'Percent',
  Boolean = 'Boolean',
  MHz = 'MHz',
  Rpm = 'Rpm',
}

export function paramUnitSymbol(u: ParamUnit): string {
  switch (u) {
    case ParamUnit.Ohms:
      return 'Ohm';
    case ParamUnit.Volts:
      return 'V';
    case ParamUnit.Amps:
      return 'A';
    case ParamUnit.Farads:
      return 'F';
    case ParamUnit.Henries:
      return 'H';
    case ParamUnit.Hertz:
      return 'Hz';
    case ParamUnit.Watts:
      return 'W';
    case ParamUnit.Ratio:
      return 'x';
    case ParamUnit.Percent:
      return '%';
    case ParamUnit.Boolean:
      return '';
    case ParamUnit.MHz:
      return 'MHz';
    case ParamUnit.Rpm:
      return 'RPM';
  }
}

export interface ParamSpec {
  key: string;
  label: string;
  unit: ParamUnit;
  defaultValue: number;
  minValue: number;
  maxValue: number;
}

export function formatEngineering(value: number, unit: ParamUnit): string {
  if (!Number.isFinite(value)) return '---';
  switch (unit) {
    case ParamUnit.Boolean:
      return value >= 0.5 ? 'Closed / On' : 'Open / Off';
    case ParamUnit.Percent:
      return `${value.toFixed(0)}%`;
    case ParamUnit.Ratio:
      return `${value.toFixed(2)}:1`;
    case ParamUnit.MHz:
      return `${value.toFixed(1)} MHz`;
    case ParamUnit.Rpm:
      return `${value.toFixed(0)} RPM`;
    default: {
      const abs = Math.abs(value);
      let scaled: number;
      let prefix: string;
      if (abs === 0) {
        scaled = 0;
        prefix = '';
      } else if (abs >= 1e9) {
        scaled = value / 1e9;
        prefix = 'G';
      } else if (abs >= 1e6) {
        scaled = value / 1e6;
        prefix = 'M';
      } else if (abs >= 1e3) {
        scaled = value / 1e3;
        prefix = 'k';
      } else if (abs >= 1.0) {
        scaled = value;
        prefix = '';
      } else if (abs >= 1e-3) {
        scaled = value * 1e3;
        prefix = 'm';
      } else if (abs >= 1e-6) {
        scaled = value * 1e6;
        prefix = 'u';
      } else if (abs >= 1e-9) {
        scaled = value * 1e9;
        prefix = 'n';
      } else {
        scaled = value * 1e12;
        prefix = 'p';
      }
      const suffix = paramUnitSymbol(unit);
      if (!prefix && !suffix) return scaled.toFixed(2);
      return `${scaled.toFixed(2)} ${prefix}${suffix}`;
    }
  }
}

export function parseEngineering(raw: string, unit: ParamUnit): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  if (unit === ParamUnit.Boolean) {
    const low = trimmed.toLowerCase();
    if (['1', 'on', 'closed', 'true', 'yes'].includes(low)) return 1.0;
    if (['0', 'off', 'open', 'false', 'no'].includes(low)) return 0.0;
    return null;
  }

  let s = trimmed
    .replace(/Ω/g, '')
    .replace(/μ/g, 'u')
    .replace(/µ/g, 'u')
    .replace(/ohms?/gi, '')
    .replace(/hz/gi, '')
    .replace(/MHz/g, 'M')
    .replace(/rpm/gi, '')
    .replace(/[\s,%]/g, '');

  if (s.length > 0 && /[vafhwVAFHW]$/.test(s)) {
    s = s.slice(0, -1);
  }
  if (!s) return null;

  let mult = 1.0;
  const last = s[s.length - 1];
  let numStr = s;
  if (last === 'p') {
    mult = 1e-12;
    numStr = s.slice(0, -1);
  } else if (last === 'n') {
    mult = 1e-9;
    numStr = s.slice(0, -1);
  } else if (last === 'u') {
    mult = 1e-6;
    numStr = s.slice(0, -1);
  } else if (last === 'm') {
    mult = 1e-3;
    numStr = s.slice(0, -1);
  } else if (last === 'k' || last === 'K') {
    mult = 1e3;
    numStr = s.slice(0, -1);
  } else if (last === 'M') {
    mult = 1e6;
    numStr = s.slice(0, -1);
  } else if (last === 'G') {
    mult = 1e9;
    numStr = s.slice(0, -1);
  }

  const base = Number(numStr);
  if (!Number.isFinite(base)) return null;
  return base * mult;
}

export function validateParamValue(spec: ParamSpec, value: number): string | null {
  if (!Number.isFinite(value)) {
    return `Invalid ${spec.label} (${spec.key}): value must be finite.`;
  }
  if (value < spec.minValue || value > spec.maxValue) {
    return `Invalid ${spec.label} (${spec.key}): ${formatEngineering(value, spec.unit)} is outside valid range [${formatEngineering(spec.minValue, spec.unit)} .. ${formatEngineering(spec.maxValue, spec.unit)}].`;
  }
  return null;
}

export enum LedColor {
  Red = 'Red',
  Green = 'Green',
  Yellow = 'Yellow',
  Blue = 'Blue',
}

export function ledColorRgb(c: LedColor): [number, number, number] {
  switch (c) {
    case LedColor.Red:
      return [255, 58, 58];
    case LedColor.Green:
      return [52, 232, 118];
    case LedColor.Yellow:
      return [252, 204, 48];
    case LedColor.Blue:
      return [64, 156, 255];
  }
}

export enum GateKind {
  Not = 'Not',
  And = 'And',
  Or = 'Or',
  Nand = 'Nand',
  Nor = 'Nor',
  Xor = 'Xor',
  DFlipFlop = 'DFlipFlop',
}

export enum TransducerKind {
  Photoresistor = 'Photoresistor',
  PirMotion = 'PirMotion',
  OpticalMotion = 'OpticalMotion',
  Thermistor = 'Thermistor',
  ServoActuator = 'ServoActuator',
}

export enum SimSupportLevel {
  Full = 'Full',
  Simplified = 'Simplified',
  Unsupported = 'Unsupported',
}

export function simSupportLabel(s: SimSupportLevel): string {
  switch (s) {
    case SimSupportLevel.Full:
      return 'Supported (Validated)';
    case SimSupportLevel.Simplified:
      return 'Simplified Model';
    case SimSupportLevel.Unsupported:
      return 'Unsupported (Preview Only)';
  }
}

export type ElectricalModelKind =
  | { kind: 'BreadboardPlaceholder' }
  | { kind: 'GroundRef' }
  | { kind: 'DcVoltageSource' }
  | { kind: 'BenchPowerSupply' }
  | { kind: 'Battery' }
  | { kind: 'AcVoltageSource' }
  | { kind: 'VoltageRegulator'; model: LinearRegulatorModel }
  | { kind: 'SwitchingRegulator'; model: SwitchingRegulatorModel }
  | { kind: 'Resistor' }
  | { kind: 'Potentiometer' }
  | { kind: 'Capacitor'; polarized: boolean }
  | { kind: 'Inductor' }
  | { kind: 'Transformer' }
  | { kind: 'Diode' }
  | { kind: 'SchottkyDiode' }
  | { kind: 'ZenerDiode' }
  | { kind: 'Led'; color: LedColor }
  | { kind: 'Bjt'; isNpn: boolean }
  | { kind: 'Mosfet'; isNChannel: boolean }
  | { kind: 'OpAmp' }
  | { kind: 'Switch'; momentary: boolean }
  | { kind: 'SpdtSwitch' }
  | { kind: 'DipSwitch4' }
  | { kind: 'Voltmeter' }
  | { kind: 'Ammeter' }
  | { kind: 'Multimeter' }
  | { kind: 'OscilloscopeProbe' }
  | { kind: 'DigitalGate'; gate: GateKind }
  | { kind: 'SensorActuator'; transducer: TransducerKind }
  | { kind: 'DcMotor' }
  | { kind: 'Timer555' }
  | { kind: 'Microcontroller' }
  | { kind: 'ArduinoUnoR3' };

export function modelSupportLevel(m: ElectricalModelKind): SimSupportLevel {
  switch (m.kind) {
    case 'GroundRef':
    case 'DcVoltageSource':
    case 'BenchPowerSupply':
    case 'Battery':
    case 'AcVoltageSource':
    case 'VoltageRegulator':
    case 'Resistor':
    case 'Potentiometer':
    case 'Diode':
    case 'SchottkyDiode':
    case 'ZenerDiode':
    case 'Led':
    case 'Bjt':
    case 'Mosfet':
    case 'Switch':
    case 'SpdtSwitch':
    case 'DipSwitch4':
    case 'Voltmeter':
    case 'Ammeter':
    case 'Multimeter':
    case 'OscilloscopeProbe':
    case 'ArduinoUnoR3':
      return SimSupportLevel.Full;
    case 'Capacitor':
    case 'Inductor':
    case 'Transformer':
    case 'SwitchingRegulator':
    case 'OpAmp':
    case 'DigitalGate':
    case 'DcMotor':
    case 'Timer555':
      return SimSupportLevel.Simplified;
    case 'SensorActuator':
      return m.transducer === TransducerKind.Photoresistor ||
        m.transducer === TransducerKind.PirMotion ||
        m.transducer === TransducerKind.OpticalMotion
        ? SimSupportLevel.Simplified
        : SimSupportLevel.Unsupported;
    case 'BreadboardPlaceholder':
    case 'Microcontroller':
      return SimSupportLevel.Unsupported;
  }
}

export interface ElectricalPinSpec {
  pinId: PinId;
  role: string;
  domain: PinDomain;
}

export interface ElectricalSpec {
  model: ElectricalModelKind;
  pins: ElectricalPinSpec[];
  params: ParamSpec[];
  maxPowerWatts: number | null;
}

export enum StressMetric {
  Power = 'Power',
  Current = 'Current',
  Voltage = 'Voltage',
}

export enum StressLevel {
  Safe = 'Safe',
  HighStress = 'HighStress',
  Overloaded = 'Overloaded',
  Damaged = 'Damaged',
}

export interface ComponentRatings {
  primaryMetric: StressMetric;
  maxVoltage: number | null;
  maxCurrent: number | null;
  maxPowerWatts: number | null;
  maxVgs?: number | null;
  allowReversePolarity: boolean;
}

export interface RatingOverrides {
  maxVoltage?: number | null;
  maxCurrent?: number | null;
  maxPowerWatts?: number | null;
  maxVgs?: number | null;
}

export interface ComponentStress {
  metric: StressMetric;
  operatingValue: number;
  ratedMax: number;
  utilization: number;
  level: StressLevel;
  reversePolarity: boolean;
  summaryLabel: string;
  percentLabel: string;
}

export function sizeScaleBounds(model: ElectricalModelKind, pinCount: number): [number, number] | null {
  switch (model.kind) {
    case 'BreadboardPlaceholder':
    case 'GroundRef':
    case 'BenchPowerSupply':
    case 'ArduinoUnoR3':
      return null;
    default:
      return pinCount <= 2 ? [0.5, 2.0] : [1.0, 2.0];
  }
}

export function clampSizeScale(model: ElectricalModelKind, pinCount: number, scale: number): number {
  const bounds = sizeScaleBounds(model, pinCount);
  if (!bounds || !Number.isFinite(scale)) return 1.0;
  const stepped = Math.round(scale * 4.0) / 4.0;
  return Math.min(bounds[1], Math.max(bounds[0], stepped));
}

function getParam(params: Record<string, number>, key: string): number | undefined {
  const v = params[key];
  return Number.isFinite(v) ? v : undefined;
}

export function componentRatings(
  model: ElectricalModelKind,
  params: Record<string, number>,
  defMaxPower: number | null,
  overrides?: RatingOverrides | null
): ComponentRatings | null {
  const applyOv = (r: ComponentRatings): ComponentRatings => {
    if (!overrides) return r;
    return {
      ...r,
      maxVoltage: overrides.maxVoltage !== undefined ? overrides.maxVoltage : r.maxVoltage,
      maxCurrent: overrides.maxCurrent !== undefined ? overrides.maxCurrent : r.maxCurrent,
      maxPowerWatts: overrides.maxPowerWatts !== undefined ? overrides.maxPowerWatts : r.maxPowerWatts,
      maxVgs: overrides.maxVgs !== undefined ? overrides.maxVgs : r.maxVgs,
    };
  };

  switch (model.kind) {
    case 'BreadboardPlaceholder':
    case 'GroundRef':
    case 'Voltmeter':
    case 'Ammeter':
    case 'Multimeter':
    case 'OscilloscopeProbe':
    case 'Microcontroller':
      return null;
    case 'SensorActuator':
      if (model.transducer === TransducerKind.Photoresistor) {
        return applyOv({
          primaryMetric: StressMetric.Power,
          maxVoltage: 150.0,
          maxCurrent: null,
          maxPowerWatts: defMaxPower ?? 0.1,
          allowReversePolarity: true,
        });
      }
      if (model.transducer === TransducerKind.PirMotion) {
        return applyOv({
          primaryMetric: StressMetric.Voltage,
          maxVoltage: 20.0,
          maxCurrent: 0.065,
          maxPowerWatts: defMaxPower ?? 0.35,
          allowReversePolarity: false,
        });
      }
      if (model.transducer === TransducerKind.OpticalMotion) {
        return applyOv({
          primaryMetric: StressMetric.Voltage,
          maxVoltage: 5.5,
          maxCurrent: 0.05,
          maxPowerWatts: defMaxPower ?? 0.25,
          allowReversePolarity: false,
        });
      }
      return null;
    case 'ArduinoUnoR3':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 20.0,
        maxCurrent: 0.2,
        maxPowerWatts: defMaxPower ?? 0.5,
        allowReversePolarity: false,
      });
    case 'Resistor':
      return applyOv({
        primaryMetric: StressMetric.Power,
        maxVoltage: 250.0,
        maxCurrent: null,
        maxPowerWatts: Math.max(getParam(params, 'power_rating') ?? defMaxPower ?? 0.25, 0.01),
        allowReversePolarity: true,
      });
    case 'Potentiometer':
      return applyOv({
        primaryMetric: StressMetric.Power,
        maxVoltage: 200.0,
        maxCurrent: null,
        maxPowerWatts: Math.max(defMaxPower ?? 0.5, 0.05),
        allowReversePolarity: true,
      });
    case 'Capacitor': {
      const vMax = Math.max(getParam(params, 'v_rating') ?? (model.polarized ? 25.0 : 50.0), 1.0);
      return applyOv({
        primaryMetric: StressMetric.Voltage,
        maxVoltage: vMax,
        maxCurrent: 2.0,
        maxPowerWatts: null,
        allowReversePolarity: !model.polarized,
      });
    }
    case 'Inductor':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 120.0,
        maxCurrent: 1.5,
        maxPowerWatts: 1.0,
        allowReversePolarity: true,
      });
    case 'Transformer': {
      const maxVa = Math.max(getParam(params, 'max_va') ?? defMaxPower ?? 15.0, 1.0);
      return applyOv({
        primaryMetric: StressMetric.Power,
        maxVoltage: 600.0,
        maxCurrent: 10.0,
        maxPowerWatts: maxVa,
        allowReversePolarity: true,
      });
    }
    case 'Led': {
      const iNom = Math.max(getParam(params, 'i_nom') ?? 0.02, 0.001);
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 5.0,
        maxCurrent: iNom * 1.5,
        maxPowerWatts: defMaxPower ?? 0.1,
        allowReversePolarity: false,
      });
    }
    case 'Diode':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 75.0,
        maxCurrent: 0.3,
        maxPowerWatts: defMaxPower ?? 0.5,
        allowReversePolarity: true,
      });
    case 'SchottkyDiode':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 40.0,
        maxCurrent: 3.0,
        maxPowerWatts: defMaxPower ?? 2.2,
        allowReversePolarity: true,
      });
    case 'ZenerDiode':
      return applyOv({
        primaryMetric: StressMetric.Power,
        maxVoltage: (getParam(params, 'v_zener') ?? 5.1) + 5.0,
        maxCurrent: 0.15,
        maxPowerWatts: defMaxPower ?? 0.5,
        allowReversePolarity: true,
      });
    case 'Bjt':
      return applyOv({
        primaryMetric: StressMetric.Power,
        maxVoltage: 40.0,
        maxCurrent: model.isNpn ? 0.6 : 0.2,
        maxPowerWatts: defMaxPower ?? 0.625,
        allowReversePolarity: true,
      });
    case 'Mosfet':
      return applyOv({
        primaryMetric: StressMetric.Power,
        maxVoltage: 60.0,
        maxCurrent: 5.0,
        maxPowerWatts: defMaxPower ?? 2.0,
        maxVgs: 20.0,
        allowReversePolarity: true,
      });
    case 'Battery':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: null,
        maxCurrent: Math.max(getParam(params, 'i_limit') ?? 0.5, 0.01),
        maxPowerWatts: null,
        allowReversePolarity: true,
      });
    case 'DcVoltageSource':
    case 'BenchPowerSupply':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 200.0,
        maxCurrent: Math.max(getParam(params, 'i_limit') ?? 1.0, 0.01),
        maxPowerWatts: null,
        allowReversePolarity: true,
      });
    case 'AcVoltageSource':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 340.0,
        maxCurrent: 10.0,
        maxPowerWatts: null,
        allowReversePolarity: true,
      });
    case 'VoltageRegulator':
      switch (model.model) {
        case LinearRegulatorModel.Lm7805:
          return applyOv({
            primaryMetric: StressMetric.Power,
            maxVoltage: 35.0,
            maxCurrent: 1.5,
            maxPowerWatts: defMaxPower ?? 5.23,
            allowReversePolarity: false,
          });
        case LinearRegulatorModel.Lm317:
          return applyOv({
            primaryMetric: StressMetric.Power,
            maxVoltage: 40.0,
            maxCurrent: 1.5,
            maxPowerWatts: defMaxPower ?? 4.25,
            allowReversePolarity: false,
          });
        case LinearRegulatorModel.Ams1117_3v3:
          return applyOv({
            primaryMetric: StressMetric.Power,
            maxVoltage: 15.0,
            maxCurrent: 1.0,
            maxPowerWatts: defMaxPower ?? 1.11,
            allowReversePolarity: false,
          });
      }
      break;
    case 'SwitchingRegulator':
      return applyOv({
        primaryMetric: StressMetric.Power,
        maxVoltage: 45.0,
        maxCurrent: 3.0,
        maxPowerWatts: defMaxPower ?? 2.5,
        allowReversePolarity: false,
      });
    case 'Switch':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: model.momentary ? 24.0 : 30.0,
        maxCurrent: model.momentary ? 0.05 : 2.0,
        maxPowerWatts: null,
        allowReversePolarity: true,
      });
    case 'SpdtSwitch':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 30.0,
        maxCurrent: 0.3,
        maxPowerWatts: null,
        allowReversePolarity: true,
      });
    case 'DipSwitch4':
      return applyOv({
        primaryMetric: StressMetric.Current,
        maxVoltage: 24.0,
        maxCurrent: 0.1,
        maxPowerWatts: null,
        allowReversePolarity: true,
      });
    case 'DcMotor': {
      const vNom = Math.max(getParam(params, 'v_nominal') ?? 6.0, 1.0);
      return applyOv({
        primaryMetric: StressMetric.Power,
        maxVoltage: vNom * 1.5,
        maxCurrent: 2.5,
        maxPowerWatts: defMaxPower ?? 12.0,
        allowReversePolarity: true,
      });
    }
    case 'OpAmp':
    case 'Timer555':
      return applyOv({
        primaryMetric: StressMetric.Voltage,
        maxVoltage: 18.0,
        maxCurrent: 0.2,
        maxPowerWatts: 0.5,
        allowReversePolarity: false,
      });
    case 'DigitalGate':
      return applyOv({
        primaryMetric: StressMetric.Voltage,
        maxVoltage: 6.0,
        maxCurrent: 0.05,
        maxPowerWatts: 0.25,
        allowReversePolarity: false,
      });
  }
  return null;
}

export function effectiveThermalRatings(
  model: ElectricalModelKind,
  params: Record<string, number>,
  defMaxPower: number | null,
  thermal: ThermalRatings
): ThermalRatings {
  const eff = { ...thermal };
  if (model.kind === 'Resistor') {
    const baseP = Math.max(defMaxPower ?? 0.25, 0.05);
    const pRating = Math.max(getParam(params, 'power_rating') ?? baseP, 0.05);
    const scale = pRating / baseP;
    if (eff.rThetaJaCPerW !== null && Math.abs(scale - 1.0) > 0.05) {
      eff.rThetaJaCPerW = Math.min(1000.0, Math.max(2.0, eff.rThetaJaCPerW / scale));
    }
    if (eff.cThJPerC !== null && Math.abs(scale - 1.0) > 0.05) {
      eff.cThJPerC = Math.min(10.0, Math.max(0.002, eff.cThJPerC * scale));
    }
  }
  return eff;
}

export function formatStressPair(op: number, maxV: number, metric: StressMetric): string {
  const unit =
    metric === StressMetric.Power
      ? ParamUnit.Watts
      : metric === StressMetric.Current
      ? ParamUnit.Amps
      : ParamUnit.Volts;
  return `${formatEngineering(op, unit)} / ${formatEngineering(maxV, unit)}`;
}

export function computeComponentStressThermal(
  model: ElectricalModelKind,
  params: Record<string, number>,
  defMaxPower: number | null,
  voltageDrop: number,
  currentAmps: number,
  powerWatts: number,
  damage: number,
  damaged: boolean,
  tempC: number = DEFAULT_AMBIENT_TEMP_C,
  ambientTempC: number = DEFAULT_AMBIENT_TEMP_C,
  thermal: ThermalRatings | null = null,
  overrides: RatingOverrides | null = null,
  vgsVolts: number | null = null
): ComponentStress | null {
  const ratings = componentRatings(model, params, defMaxPower, overrides);
  if (!ratings) return null;
  if (!Number.isFinite(voltageDrop) || !Number.isFinite(currentAmps) || !Number.isFinite(powerWatts)) {
    return null;
  }

  const effThermal = thermal ? effectiveThermalRatings(model, params, defMaxPower, thermal) : null;
  if (ratings.maxPowerWatts !== null && effThermal) {
    ratings.maxPowerWatts = deratedMaxPowerWatts(ratings.maxPowerWatts, ambientTempC, effThermal);
  }

  const opV = Math.abs(voltageDrop);
  const opI = Math.abs(currentAmps);
  const opP = Math.abs(powerWatts);

  const [primaryOp, primaryMax] =
    ratings.primaryMetric === StressMetric.Power
      ? [opP, Math.max(ratings.maxPowerWatts ?? 0.25, 1e-6)]
      : ratings.primaryMetric === StressMetric.Current
      ? [opI, Math.max(ratings.maxCurrent ?? 0.5, 1e-6)]
      : [opV, Math.max(ratings.maxVoltage ?? 15.0, 1e-6)];
  const primaryUtil = primaryOp / primaryMax;

  let vUtil = 0;
  if (ratings.maxVoltage && ratings.maxVoltage > 0) {
    if (model.kind === 'Led' || model.kind === 'Diode' || model.kind === 'SchottkyDiode') {
      vUtil = voltageDrop < 0 ? -voltageDrop / ratings.maxVoltage : 0;
    } else if (model.kind === 'ZenerDiode') {
      vUtil = 0;
    } else {
      vUtil = opV / ratings.maxVoltage;
    }
  }
  const vgsLimit = ratings.maxVgs ?? null;
  const vgsUtil =
    model.kind === 'Mosfet' && vgsLimit && vgsLimit > 0 && vgsVolts !== null && Number.isFinite(vgsVolts)
      ? Math.abs(vgsVolts) / vgsLimit
      : 0;
  const iUtil = ratings.maxCurrent && ratings.maxCurrent > 0 ? opI / ratings.maxCurrent : 0;
  const pUtil = ratings.maxPowerWatts && ratings.maxPowerWatts > 0 ? opP / ratings.maxPowerWatts : 0;

  let reversePolarity = false;
  if (!ratings.allowReversePolarity) {
    if (model.kind === 'Capacitor' && model.polarized) reversePolarity = voltageDrop < -0.5;
    else if (model.kind === 'Led') reversePolarity = voltageDrop < -5.0;
    else if (model.kind === 'VoltageRegulator' || model.kind === 'SwitchingRegulator') {
      reversePolarity = voltageDrop < -0.7;
    }
  }
  const revUtil = reversePolarity ? Math.max(-voltageDrop / 0.5, 1.25) : 0;

  let tUtil = 0;
  if (effThermal && effThermal.tJunctionMaxC !== null && Number.isFinite(effThermal.tJunctionMaxC) && Number.isFinite(tempC)) {
    const tjMax = effThermal.tJunctionMaxC;
    if (tempC >= tjMax) {
      tUtil = 1.0 + Math.max((tempC - tjMax) / 25.0, 0.05);
    } else if (tjMax > ambientTempC) {
      tUtil = Math.min(0.999, Math.max(0.0, (tempC - ambientTempC) / (tjMax - ambientTempC)));
    }
  }

  let metric: StressMetric;
  let opVal: number;
  let maxVal: number;
  let maxUtil: number;
  if (vgsUtil > primaryUtil && vgsUtil > 1.0 && vgsVolts !== null && vgsLimit) {
    metric = StressMetric.Voltage;
    opVal = Math.abs(vgsVolts);
    maxVal = vgsLimit;
    maxUtil = Math.max(vgsUtil, vUtil, pUtil, revUtil, tUtil);
  } else if (pUtil > primaryUtil && pUtil > 1.0) {
    metric = StressMetric.Power;
    opVal = opP;
    maxVal = ratings.maxPowerWatts ?? 1.0;
    maxUtil = Math.max(pUtil, vgsUtil, revUtil, tUtil);
  } else if (vUtil > primaryUtil && vUtil > 1.0) {
    metric = StressMetric.Voltage;
    opVal = opV;
    maxVal = ratings.maxVoltage ?? 5.0;
    maxUtil = Math.max(vUtil, vgsUtil, revUtil, tUtil);
  } else if (iUtil > primaryUtil && iUtil > 1.0) {
    metric = StressMetric.Current;
    opVal = opI;
    maxVal = ratings.maxCurrent ?? 0.5;
    maxUtil = Math.max(iUtil, vgsUtil, revUtil, tUtil);
  } else {
    metric = ratings.primaryMetric;
    opVal = primaryOp;
    maxVal = primaryMax;
    maxUtil = Math.max(primaryUtil, vUtil, vgsUtil, iUtil, pUtil, revUtil, tUtil);
  }

  const level =
    damaged || damage >= 1.0
      ? StressLevel.Damaged
      : maxUtil > 1.0
      ? StressLevel.Overloaded
      : maxUtil >= 0.75
      ? StressLevel.HighStress
      : StressLevel.Safe;

  const summaryLabel = damaged
    ? 'FAILED (Open)'
    : reversePolarity
    ? `REV ${Math.abs(voltageDrop).toFixed(1)}V`
    : vgsUtil > 1.0 && vgsVolts !== null && vgsLimit
    ? `VGS ${formatStressPair(Math.abs(vgsVolts), vgsLimit, StressMetric.Voltage)}`
    : formatStressPair(opVal, maxVal, metric);

  const pct = Math.min(999.0, maxUtil * 100.0);
  const percentLabel = damaged ? 'DAMAGED' : `${pct.toFixed(0)}%`;

  return {
    metric,
    operatingValue: opVal,
    ratedMax: maxVal,
    utilization: maxUtil,
    level,
    reversePolarity,
    summaryLabel,
    percentLabel,
  };
}

export function isPositiveTerminal(model: ElectricalModelKind, pinId: PinId): boolean {
  switch (model.kind) {
    case 'Led':
    case 'Diode':
    case 'SchottkyDiode':
    case 'ZenerDiode':
    case 'DcMotor':
      return pinId === 1;
    case 'Capacitor':
      return model.polarized && pinId === 1;
    case 'Battery':
    case 'DcVoltageSource':
    case 'BenchPowerSupply':
    case 'Voltmeter':
    case 'Ammeter':
    case 'Multimeter':
    case 'OscilloscopeProbe':
      return pinId === 2;
    default:
      return false;
  }
}
