import { BreadboardKind } from '../core/breadboard';
import { Rotation } from '../core/coord';
import { BreadboardHoleRef, ComponentId, Endpoint, TopologyStore, WireColor } from '../core/topology';

export interface CircuitPreset {
  id: string;
  name: string;
  summary: string;
  build: () => TopologyStore;
}

function term(component: ComponentId, pin: number): Endpoint {
  return { kind: 'Terminal', terminal: { component, pin } };
}

function hole(t: TopologyStore, bbId: number, label: string): Endpoint {
  const bb = t.getBreadboard(bbId);
  const h = bb?.layout.holes.find((x) => x.label === label);
  if (!h) {
    throw new Error(`Preset breadboard hole '${label}' not found on board ${bbId}`);
  }
  const ref: BreadboardHoleRef = { board: bbId, hole: h.id };
  return { kind: 'BreadboardHole', hole: ref };
}

function buildBreadboardLedSwitchDemo(): TopologyStore {
  const t = new TopologyStore();
  const psu = t.ensureBenchPsu();
  t.setComponentParam(psu, 'voltage', 5.0);
  t.setComponentParam(psu, 'i_limit', 1.0);
  t.setComponentParam(psu, 'enabled', 1);

  const gnd = t.addComponent('ground', { x: -8, y: 8 });
  t.addWire(term(psu, 1), term(gnd, 1), [], WireColor.Black);

  const bb = t.addBreadboard(BreadboardKind.Board400, { x: -2, y: -6 });
  // BB origin (-2,-6): Top rail T+ at y=-5, T- at y=-4; Row E at y=2, F at y=5, Row B at y=-1, Row D at y=1

  // Connect PSU + and - to breadboard top rails
  t.addWire(term(psu, 2), hole(t, bb, 'TOP+1'), [{ x: -3, y: -5 }], WireColor.Red);
  t.addWire(term(psu, 1), hole(t, bb, 'TOP-1'), [{ x: -4, y: 6 }, { x: -4, y: -4 }], WireColor.Black);

  // SPST Switch spanning columns 4..6 on Row B (pin 1 at col 4, pin 2 at col 6)
  // bb origin (-2,-6) + col offset (col 1 = x:2 => world x=0). Row B = local y:5 => world y=-1
  const sw = t.addComponent('spst_switch', { x: 3, y: -1 }, Rotation.Deg0);
  t.setComponentParam(sw, 'closed', 1);

  // Wire TOP+4 -> A4 (feed switch input via column 4 top bank)
  t.addWire(hole(t, bb, 'TOP+4'), hole(t, bb, 'A4'), [], WireColor.Red);

  // 220 Ohm Resistor spanning cols 6..8 on Row D
  const rLim = t.addComponent('resistor', { x: 5, y: 1 }, Rotation.Deg0);
  t.setComponentParam(rLim, 'resistance', 220);

  // Green LED from col 8 to col 9 (Row E: E8 -> E9)
  t.addComponent('led_green', { x: 7, y: 2 }, Rotation.Deg0);
  // Cathode at col 9 grounded to TOP-9
  t.addWire(hole(t, bb, 'C9'), hole(t, bb, 'TOP-9'), [], WireColor.Black);

  // Second branch: Yellow/Amber LED indicator fed from TOP+14 -> col 14..16 -> col 16..17
  const r2 = t.addComponent('resistor', { x: 13, y: -1 }, Rotation.Deg0);
  t.setComponentParam(r2, 'resistance', 150);
  t.addWire(hole(t, bb, 'TOP+14'), hole(t, bb, 'A14'), [], WireColor.Red);

  t.addComponent('led_yellow', { x: 15, y: 2 }, Rotation.Deg0);
  t.addWire(hole(t, bb, 'C17'), hole(t, bb, 'TOP-17'), [], WireColor.Black);

  // Oscilloscope probe across Green LED anode to ground
  const scopeProbe = t.addComponent('oscilloscope_probe', { x: 11, y: 5 }, Rotation.Deg0);
  t.addWire(term(scopeProbe, 1), hole(t, bb, 'E8'), [], WireColor.Signal);
  t.addWire(term(scopeProbe, 2), hole(t, bb, 'TOP-12'), [], WireColor.Black);

  return t;
}

function buildArduinoUnoBlinkDemo(): TopologyStore {
  const t = new TopologyStore();
  t.ensureBenchPsu();
  const usb = t.addComponent('usb_5v_source', { x: -12, y: -3 }, Rotation.Deg0);
  const gnd = t.addComponent('ground', { x: -12, y: 0 }, Rotation.Deg0);
  const uno = t.addComponent('arduino_uno_r3', { x: -5, y: -6 }, Rotation.Deg0);

  // Wire USB 5V -> Uno Pin 29 (USB 5V) and USB - / GND1 -> Ground
  t.addWire(term(usb, 2), term(uno, 29), [{ x: -7, y: -3 }], WireColor.Red);
  t.addWire(term(usb, 1), term(gnd, 1), [], WireColor.Black);
  t.addWire(term(uno, 20), term(gnd, 1), [{ x: 1, y: 4 }, { x: -12, y: 4 }], WireColor.Black);

  // Breadboard on the right with external LED on D13 -> 220 Ohm -> LED -> GND
  const bb = t.addBreadboard(BreadboardKind.Board270, { x: 15, y: -6 }, Rotation.Deg0);
  // Uno D13 = pin 14 -> bb A4, 220R col 4->6 (Row C), LED col 6->7 (Row E), C7 -> TOP-7 -> Uno GND2 (pin 15)
  const r220 = t.addComponent('resistor', { x: 20, y: 0 }, Rotation.Deg0);
  t.setComponentParam(r220, 'resistance', 220);
  t.addComponent('led_red', { x: 22, y: 2 }, Rotation.Deg0);

  t.addWire(term(uno, 14), hole(t, bb, 'A4'), [{ x: 9, y: -8 }, { x: 20, y: -8 }], WireColor.Yellow);
  t.addWire(hole(t, bb, 'C7'), hole(t, bb, 'TOP-7'), [], WireColor.Black);
  t.addWire(hole(t, bb, 'TOP-1'), term(uno, 15), [{ x: 10, y: -7 }], WireColor.Black);

  // Oscilloscope probe monitoring D13 waveform
  const probe = t.addComponent('oscilloscope_probe', { x: 15, y: -11 }, Rotation.Deg0);
  t.addWire(term(probe, 1), term(uno, 14), [], WireColor.Signal);
  t.addWire(term(probe, 2), term(uno, 15), [], WireColor.Black);

  t.setMcuProgram(uno, '', '', 'blink_d13');
  return t;
}

function buildArduinoPwmFadeDemo(): TopologyStore {
  const t = new TopologyStore();
  t.ensureBenchPsu();
  const usb = t.addComponent('usb_5v_source', { x: -12, y: -3 }, Rotation.Deg0);
  const gnd = t.addComponent('ground', { x: -12, y: 0 }, Rotation.Deg0);
  const uno = t.addComponent('arduino_uno_r3', { x: -5, y: -6 }, Rotation.Deg0);

  t.addWire(term(usb, 2), term(uno, 29), [], WireColor.Red);
  t.addWire(term(usb, 1), term(gnd, 1), [], WireColor.Black);
  t.addWire(term(uno, 20), term(gnd, 1), [{ x: 1, y: 4 }, { x: -12, y: 4 }], WireColor.Black);

  // D9 (Pin 10) -> 220 Ohm -> Blue LED -> GND
  const r = t.addComponent('resistor', { x: 4, y: -10 }, Rotation.Deg0);
  t.setComponentParam(r, 'resistance', 220);
  const led = t.addComponent('led_blue', { x: 8, y: -10 }, Rotation.Deg0);
  const probe = t.addComponent('oscilloscope_probe', { x: 12, y: -10 }, Rotation.Deg0);

  t.addWire(term(uno, 10), term(r, 1), [], WireColor.Signal);
  t.addWire(term(r, 2), term(led, 1), [], WireColor.Blue);
  t.addWire(term(led, 2), term(uno, 15), [], WireColor.Black);
  t.addWire(term(probe, 1), term(uno, 10), [], WireColor.Signal);
  t.addWire(term(probe, 2), term(uno, 15), [], WireColor.Black);

  t.setMcuProgram(uno, '', '', 'pwm_fade_d9');
  return t;
}

function buildNe555AstableDemo(): TopologyStore {
  const t = new TopologyStore();
  const psu = t.ensureBenchPsu();
  t.setComponentParam(psu, 'voltage', 5.0);
  t.setComponentParam(psu, 'enabled', 1);
  const gnd = t.addComponent('ground', { x: -8, y: 8 }, Rotation.Deg0);
  t.addWire(term(psu, 1), term(gnd, 1), [], WireColor.Black);

  // NE555 astable oscillator: R1=1k, R2=4.7k, C=10uF (~13 Hz)
  // Pins: 1=GND, 2=TRIG, 3=OUT, 4=RESET, 5=CTRL, 6=THRES, 7=DISCH, 8=VCC
  const ic = t.addComponent('ic_555', { x: 0, y: -2 }, Rotation.Deg0);
  const r1 = t.addComponent('resistor', { x: -5, y: -5 }, Rotation.Deg0);
  t.setComponentParam(r1, 'resistance', 1000);
  const r2 = t.addComponent('resistor', { x: -5, y: -2 }, Rotation.Deg0);
  t.setComponentParam(r2, 'resistance', 4700);
  const cap = t.addComponent('capacitor', { x: -5, y: 1 }, Rotation.Deg0);
  t.setComponentParam(cap, 'capacitance', 10e-6);

  const rLed = t.addComponent('resistor', { x: 6, y: 0 }, Rotation.Deg0);
  t.setComponentParam(rLed, 'resistance', 220);
  const led = t.addComponent('led_yellow', { x: 10, y: 0 }, Rotation.Deg0);
  const probe = t.addComponent('oscilloscope_probe', { x: 6, y: 3 }, Rotation.Deg0);

  // VCC (PSU + -> Pin 8 & Pin 4 & R1.1)
  t.addWire(term(psu, 2), term(ic, 8), [], WireColor.Red);
  t.addWire(term(ic, 8), term(ic, 4), [], WireColor.Red);
  t.addWire(term(ic, 8), term(r1, 1), [], WireColor.Red);

  // GND (PSU - -> Pin 1 & C.2 & LED K-)
  t.addWire(term(ic, 1), term(gnd, 1), [], WireColor.Black);
  t.addWire(term(cap, 2), term(gnd, 1), [], WireColor.Black);
  t.addWire(term(led, 2), term(gnd, 1), [{ x: 11, y: 8 }], WireColor.Black);

  // Timing network: R1.2 -> Pin 7 (DISCH) -> R2.1; R2.2 -> Pin 6 -> Pin 2 -> C.1
  t.addWire(term(r1, 2), term(ic, 7), [], WireColor.Yellow);
  t.addWire(term(ic, 7), term(r2, 1), [], WireColor.Yellow);
  t.addWire(term(r2, 2), term(ic, 6), [], WireColor.Green);
  t.addWire(term(ic, 6), term(ic, 2), [], WireColor.Green);
  t.addWire(term(ic, 2), term(cap, 1), [], WireColor.Green);

  // Output Pin 3 -> 220R -> LED & Scope
  t.addWire(term(ic, 3), term(rLed, 1), [], WireColor.Signal);
  t.addWire(term(rLed, 2), term(led, 1), [], WireColor.Signal);
  t.addWire(term(probe, 1), term(ic, 3), [], WireColor.Signal);
  t.addWire(term(probe, 2), term(gnd, 1), [], WireColor.Black);

  return t;
}

function buildLm2596BuckDemo(): TopologyStore {
  const t = new TopologyStore();
  const psu = t.ensureBenchPsu();
  t.setComponentParam(psu, 'voltage', 12.0);
  t.setComponentParam(psu, 'i_limit', 3.0);
  t.setComponentParam(psu, 'enabled', 1);
  const gnd = t.addComponent('ground', { x: -8, y: 8 }, Rotation.Deg0);
  t.addWire(term(psu, 1), term(gnd, 1), [], WireColor.Black);

  // LM2596T-ADJ Buck Stage: VIN=12V -> 5.0V out (FB = 1.23V -> Rtop=3.06k, Rbot=1k -> Vout = 1.23*(1 + 3.06) = 5.00V)
  const buck = t.addComponent('reg_lm2596_adj', { x: 0, y: -4 }, Rotation.Deg0);
  const ind = t.addComponent('inductor', { x: 1, y: 0 }, Rotation.Deg0);
  t.setComponentParam(ind, 'inductance', 33e-6);
  const schottky = t.addComponent('diode_schottky', { x: 1, y: 3 }, Rotation.Deg0);
  const cout = t.addComponent('cap_electrolytic', { x: 6, y: 0 }, Rotation.Deg0);
  t.setComponentParam(cout, 'capacitance', 220e-6);
  t.setComponentParam(cout, 'esr', 0.08);

  const rTop = t.addComponent('resistor', { x: 10, y: -2 }, Rotation.Deg0);
  t.setComponentParam(rTop, 'resistance', 3060);
  const rBot = t.addComponent('resistor', { x: 10, y: 1 }, Rotation.Deg0);
  t.setComponentParam(rBot, 'resistance', 1000);

  const rLoad = t.addComponent('resistor', { x: 14, y: 0 }, Rotation.Deg0);
  t.setComponentParam(rLoad, 'resistance', 10);
  t.setComponentVariant(rLoad, 6); // 5W ceramic wirewound

  // Connections: VIN(1) <- PSU(+), GND(3) -> GND, ON/OFF(5) -> GND
  t.addWire(term(psu, 2), term(buck, 1), [], WireColor.Red);
  t.addWire(term(buck, 3), term(gnd, 1), [], WireColor.Black);
  t.addWire(term(buck, 5), term(gnd, 1), [], WireColor.Black);

  // SW(2) -> Inductor.1 & Schottky K-(2); Schottky A+(1) -> GND
  t.addWire(term(buck, 2), term(ind, 1), [], WireColor.Orange);
  t.addWire(term(buck, 2), term(schottky, 2), [], WireColor.Orange);
  t.addWire(term(schottky, 1), term(gnd, 1), [], WireColor.Black);

  // VOUT node: Inductor.2 -> Cout.1 -> Rtop.1 -> Rload.1
  t.addWire(term(ind, 2), term(cout, 1), [], WireColor.Red);
  t.addWire(term(ind, 2), term(rTop, 1), [], WireColor.Red);
  t.addWire(term(ind, 2), term(rLoad, 1), [], WireColor.Red);

  // FB divider: Rtop.2 -> FB(4) -> Rbot.1
  t.addWire(term(rTop, 2), term(buck, 4), [], WireColor.Yellow);
  t.addWire(term(rTop, 2), term(rBot, 1), [], WireColor.Yellow);

  // Ground returns: Cout.2, Rbot.2, Rload.2 -> GND
  t.addWire(term(cout, 2), term(gnd, 1), [], WireColor.Black);
  t.addWire(term(rBot, 2), term(gnd, 1), [], WireColor.Black);
  t.addWire(term(rLoad, 2), term(gnd, 1), [], WireColor.Black);

  const probe = t.addComponent('oscilloscope_probe', { x: 14, y: 4 }, Rotation.Deg0);
  t.addWire(term(probe, 1), term(ind, 2), [], WireColor.Signal);
  t.addWire(term(probe, 2), term(gnd, 1), [], WireColor.Black);

  return t;
}

function buildOpticalSensorMotorDemo(): TopologyStore {
  const t = new TopologyStore();
  const psu = t.ensureBenchPsu();
  t.setComponentParam(psu, 'voltage', 5.0);
  t.setComponentParam(psu, 'enabled', 1);
  const gnd = t.addComponent('ground', { x: -8, y: 8 }, Rotation.Deg0);
  t.addWire(term(psu, 1), term(gnd, 1), [], WireColor.Black);

  // Optical Motion Sensor (TCRT5000) facing South (+Y), with spinning DC Motor inside cone
  const opt = t.addComponent('optical_motion_sensor', { x: 0, y: -4 }, Rotation.Deg0);
  t.setComponentParam(opt, 'range_grid', 8);
  t.setComponentParam(opt, 'threshold_pct', 35);

  const motor = t.addComponent('dc_motor', { x: 0, y: 1 }, Rotation.Deg0);
  const pot = t.addComponent('potentiometer', { x: -5, y: 1 }, Rotation.Deg0);
  t.setComponentParam(pot, 'resistance', 100);
  t.setComponentParam(pot, 'wiper', 0.85);

  const rLed = t.addComponent('resistor', { x: 6, y: -2 }, Rotation.Deg0);
  t.setComponentParam(rLed, 'resistance', 220);
  const doLed = t.addComponent('led_green', { x: 10, y: -2 }, Rotation.Deg0);

  // Power Opt & Pot from PSU + / GND
  t.addWire(term(psu, 2), term(opt, 1), [], WireColor.Red);
  t.addWire(term(opt, 4), term(gnd, 1), [], WireColor.Black);
  t.addWire(term(psu, 2), term(pot, 1), [], WireColor.Red);
  t.addWire(term(pot, 3), term(gnd, 1), [], WireColor.Black);

  // Pot wiper drives DC Motor
  t.addWire(term(pot, 2), term(motor, 1), [], WireColor.Yellow);
  t.addWire(term(motor, 2), term(gnd, 1), [], WireColor.Black);

  // Optical DO drives Green indicator LED
  t.addWire(term(opt, 2), term(rLed, 1), [], WireColor.Signal);
  t.addWire(term(rLed, 2), term(doLed, 1), [], WireColor.Signal);
  t.addWire(term(doLed, 2), term(gnd, 1), [], WireColor.Black);

  return t;
}

export const CIRCUIT_PRESETS: CircuitPreset[] = [
  {
    id: 'breadboard_led_demo',
    name: 'Breadboard Dual-LED Starter',
    summary: '5V Bench PSU feeding a 400-pt breadboard with switch, current-limiting resistors, and oscilloscope probe.',
    build: buildBreadboardLedSwitchDemo,
  },
  {
    id: 'arduino_uno_blink',
    name: 'Arduino Uno R3 — Blink D13',
    summary: 'Real 16 MHz ATmega328P AVR core driving onboard L + breadboard LED over D13.',
    build: buildArduinoUnoBlinkDemo,
  },
  {
    id: 'arduino_uno_pwm_fade',
    name: 'Arduino Uno R3 — PWM Fade D9',
    summary: 'Hardware Timer1 Fast PWM ramping blue LED duty cycle on D9 (OC1A).',
    build: buildArduinoPwmFadeDemo,
  },
  {
    id: 'ne555_astable',
    name: 'NE555 Astable Oscillator',
    summary: 'Classic NE555 timer flashing an amber LED with RC timing waveform on the Oscilloscope.',
    build: buildNe555AstableDemo,
  },
  {
    id: 'lm2596_buck_5v',
    name: 'LM2596T-ADJ 12V -> 5V Buck',
    summary: 'TI 150 kHz switching buck converter with inductor, Schottky diode, feedback divider & ripple scope.',
    build: buildLm2596BuckDemo,
  },
  {
    id: 'optical_tachometer',
    name: 'Optical Tachometer & DC Motor',
    summary: 'TCRT5000 reflective IR sensor detecting a spinning DC motor shaft inside its South detection cone.',
    build: buildOpticalSensorMotorDemo,
  },
];
