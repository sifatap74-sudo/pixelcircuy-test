import { ComponentCatalog, ComponentDef } from '../core/catalog';
import {
  LinearRegulatorModel,
  RegulatorMode,
  RegulatorTelemetry,
  SwitchingRegulatorModel,
  buckSolverProfile,
  diodeThermalVoltageV,
  effectiveCapacitorEsrAtTemp,
  effectiveResistanceAtTemp,
  effectiveVfAtTemp,
  regulatorSolverProfile,
} from '../core/datasheet';
import { GateKind, SimSupportLevel, TransducerKind, modelSupportLevel } from '../core/electrical';
import { PinId } from '../core/geometry';
import { CompiledNetlist, NetId } from '../core/netlist';
import { ComponentId, ComponentInstance, TopologyStore } from '../core/topology';
import { getComponentVariant } from '../core/variants';
import { UNO_BOD_VOLTS, UNO_DIGITAL_PIN_COUNT, UnoElectricalSnapshot, UnoPowerSource } from './avr';
import { SimError, SimErrorCode, SolverWorkspace, solveLinearSystem } from './linear';
import { OpticalEnvironmentSnapshot } from './optics';

const G_MIN_SHUNT = 1e-12;
const G_LEAK_DIODE = 1e-9;
const R_SWITCH_OPEN = 1e9;
const R_VOLTMETER = 1e8;
const R_AMMETER_SHUNT = 1e-3;

export interface TransistorReadingState {
  region: string;
  vbeOrVgs: number;
  vceOrVds: number;
  ibOrIg: number;
  icOrId: number;
  effectiveBetaOrRds: number;
  vgsFault?: boolean;
}

export interface ComponentDcReading {
  voltageDrop: number;
  currentAmps: number;
  powerWatts: number;
  ledBrightness: number;
  overCurrentLimit: boolean;
  currentLimited: boolean;
  motorSpeed: number;
  motorRpm: number;
  logicHigh: boolean;
  regStatus: RegulatorTelemetry | null;
  transistorState?: TransistorReadingState;
  extraMeta?: string;
}

export interface UnoSolveReadback {
  vGnd: number;
  v5v: number;
  v3v3: number;
  vVin: number;
  vUsb: number;
  vAref: number;
  vReset: number;
  inReset: boolean;
  powerSource: UnoPowerSource;
  usbPolyfuseTripped: boolean;
  boardCurrentMa: number;
  lLedOn: boolean;
  pinVoltages: number[];
}

export interface TransformerSolveInfo {
  vPriCoil: number;
  iPriCoil: number;
  iMagNext: number;
  vSec: number;
  iSec: number;
  apparentVa: number;
  coreSaturated: boolean;
}

export interface DcSolution {
  nodeVoltages: Map<NetId, number>;
  componentReadings: Map<ComponentId, ComponentDcReading>;
  iterations: number;
  converged: boolean;
  unsupportedComponents: string[];
  totalPowerWatts: number;
  multimeterShuntCurrent: number | null;
  timer555NextQ: Map<ComponentId, boolean>;
  unoTelemetry: Map<ComponentId, UnoSolveReadback>;
  transformerTelemetry: Map<ComponentId, TransformerSolveInfo>;
}

export interface TransientCapStamp {
  gEq: number;
  iEq: number;
  rEsr: number;
  cFarads: number;
  dtSec: number;
  vCPrev: number;
}

export interface TransientIndStamp {
  rEq: number;
  vHist: number;
}

export interface TransientXfmrStamp {
  gMag: number;
  iMagHist: number;
  dtSec: number;
  lMag: number;
}

export interface TransientMosGateStamp {
  gCiss: number;
  iCissEq: number;
}

export interface ReactiveHistory {
  timeSec: number;
  capStamps: Map<ComponentId, TransientCapStamp>;
  indStamps: Map<ComponentId, TransientIndStamp>;
  xfmrStamps: Map<ComponentId, TransientXfmrStamp>;
  mosGateStamps?: Map<ComponentId, TransientMosGateStamp>;
  timer555Q: Map<ComponentId, boolean>;
  motorBemf: Map<ComponentId, number>;
  regThermalShutdown: Map<ComponentId, boolean>;
  unoSnapshots: Map<ComponentId, UnoElectricalSnapshot>;
  optical: OpticalEnvironmentSnapshot | null;
  multimeterShunt: [NetId, NetId] | null;
}

export type ResistanceMeasureResult =
  | { kind: 'Ohms'; value: number }
  | { kind: 'OpenCircuit' }
  | { kind: 'LiveVoltageDetected'; volts: number }
  | { kind: 'Invalid'; reason: string };

type OpAmpRegion = 'Linear' | 'SatHigh' | 'SatLow';

interface UnoIterState {
  vGnd: number;
  vVin: number;
  vUsb: number;
  v5v: number;
  v3v3: number;
  vReset: number;
  vD13: number;
}

function unoPinId(pinIndex: number): PinId {
  return pinIndex < 14 ? pinIndex + 1 : pinIndex + 9;
}

function paramOf(comp: ComponentInstance, key: string, fallback: number): number {
  const v = comp.params[key];
  return Number.isFinite(v) ? v : fallback;
}

function netFor(netlist: CompiledNetlist, compId: ComponentId, pin: PinId): NetId | null {
  return netlist.netOfPin(compId, pin);
}

function localRefNet(netlist: CompiledNetlist, preferred: NetId | null, fallback: NetId | null): NetId | null {
  const pick = preferred ?? fallback;
  if (pick !== null) {
    const r = netlist.referenceNetFor(pick);
    if (r !== null) return r;
  }
  return netlist.groundNet;
}

function voltageOf(net: NetId | null, netToVar: Map<NetId, number>, x: Float64Array): number {
  if (net === null) return 0.0;
  const idx = netToVar.get(net);
  if (idx === undefined) return 0.0;
  return x[idx] ?? 0.0;
}

function stampConductance(
  ws: SolverWorkspace,
  n: number,
  netToVar: Map<NetId, number>,
  netA: NetId | null,
  netB: NetId | null,
  g: number
): void {
  const ia = netA !== null ? netToVar.get(netA) : undefined;
  const ib = netB !== null ? netToVar.get(netB) : undefined;
  if (ia !== undefined) ws.addA(n, ia, ia, g);
  if (ib !== undefined) ws.addA(n, ib, ib, g);
  if (ia !== undefined && ib !== undefined) {
    ws.addA(n, ia, ib, -g);
    ws.addA(n, ib, ia, -g);
  }
}

function stampConductanceVars(ws: SolverWorkspace, n: number, ia: number | undefined, ib: number | undefined, g: number): void {
  if (ia !== undefined) ws.addA(n, ia, ia, g);
  if (ib !== undefined) ws.addA(n, ib, ib, g);
  if (ia !== undefined && ib !== undefined) {
    ws.addA(n, ia, ib, -g);
    ws.addA(n, ib, ia, -g);
  }
}

function stampCurrentSourceVars(ws: SolverWorkspace, ia: number | undefined, ib: number | undefined, iEq: number): void {
  if (ia !== undefined) ws.addZ(ia, iEq);
  if (ib !== undefined) ws.addZ(ib, -iEq);
}

function stampVccs(
  ws: SolverWorkspace,
  n: number,
  netToVar: Map<NetId, number>,
  outP: NetId | null,
  outN: NetId | null,
  ctrlP: NetId | null,
  ctrlN: NetId | null,
  gm: number
): void {
  const op = outP !== null ? netToVar.get(outP) : undefined;
  const on = outN !== null ? netToVar.get(outN) : undefined;
  const cp = ctrlP !== null ? netToVar.get(ctrlP) : undefined;
  const cn = ctrlN !== null ? netToVar.get(ctrlN) : undefined;
  if (op !== undefined) {
    if (cp !== undefined) ws.addA(n, op, cp, gm);
    if (cn !== undefined) ws.addA(n, op, cn, -gm);
  }
  if (on !== undefined) {
    if (cp !== undefined) ws.addA(n, on, cp, -gm);
    if (cn !== undefined) ws.addA(n, on, cn, gm);
  }
}

function stampCurrentSource(
  ws: SolverWorkspace,
  netToVar: Map<NetId, number>,
  netA: NetId | null,
  netB: NetId | null,
  iEq: number
): void {
  const ia = netA !== null ? netToVar.get(netA) : undefined;
  const ib = netB !== null ? netToVar.get(netB) : undefined;
  if (ia !== undefined) ws.addZ(ia, iEq);
  if (ib !== undefined) ws.addZ(ib, -iEq);
}

function stampVoltageBranch(
  ws: SolverWorkspace,
  n: number,
  netToVar: Map<NetId, number>,
  netPos: NetId | null,
  netNeg: NetId | null,
  bIdx: number,
  rSeries: number,
  vOc: number
): void {
  const vp = netPos !== null ? netToVar.get(netPos) : undefined;
  const vn = netNeg !== null ? netToVar.get(netNeg) : undefined;
  if (vp !== undefined) {
    ws.addA(n, vp, bIdx, 1.0);
    ws.addA(n, bIdx, vp, 1.0);
  }
  if (vn !== undefined) {
    ws.addA(n, vn, bIdx, -1.0);
    ws.addA(n, bIdx, vn, -1.0);
  }
  if (rSeries > 0.0) {
    ws.addA(n, bIdx, bIdx, -rSeries);
  }
  ws.addZ(bIdx, vOc);
}

function stampCurrentLimitedBranch(
  ws: SolverWorkspace,
  n: number,
  netToVar: Map<NetId, number>,
  netPos: NetId | null,
  netNeg: NetId | null,
  bIdx: number,
  iLimit: number
): void {
  const vp = netPos !== null ? netToVar.get(netPos) : undefined;
  const vn = netNeg !== null ? netToVar.get(netNeg) : undefined;
  if (vp !== undefined) ws.addA(n, vp, bIdx, 1.0);
  if (vn !== undefined) ws.addA(n, vn, bIdx, -1.0);
  ws.addA(n, bIdx, bIdx, -1.0);
  ws.addZ(bIdx, iLimit);
  stampConductance(ws, n, netToVar, netPos, netNeg, 1e-9);
}

function diodeModelParams(vFwdNom: number, iNom: number, rSeries: number, vThermal: number): [number, number, number] {
  const nIdeality = Math.min(4.5, Math.max(1.0, vFwdNom / 0.7));
  const nvT = nIdeality * Math.max(vThermal, 1e-4);
  const iSat = iNom / Math.max(Math.exp(vFwdNom / nvT) - 1.0, 1e-12);
  const gMax = 1.0 / Math.max(rSeries, 0.01);
  const vKneeNat = nvT * Math.log(Math.max((gMax * nvT) / Math.max(iSat, 1e-30), 1.0));
  const vKnee = Math.min(vFwdNom + 0.5, Math.max(vFwdNom + 2.0 * nvT, vKneeNat));
  return [nvT, iSat, vKnee];
}

function evalDiodeCurrent(
  vd: number,
  vFwdNom: number,
  iNom: number,
  rSeries: number,
  vZener: number | null,
  vThermal: number
): number {
  const [nvT, iSat, vKnee] = diodeModelParams(vFwdNom, iNom, rSeries, vThermal);
  let iFwd: number;
  if (vd <= vKnee) {
    const e = Math.exp(Math.min(45.0, Math.max(-45.0, vd / nvT)));
    iFwd = iSat * (e - 1.0);
  } else {
    const eK = Math.exp(Math.min(45.0, Math.max(-45.0, vKnee / nvT)));
    const iBase = iSat * (eK - 1.0);
    const gKnee = (iSat / nvT) * eK;
    iFwd = iBase + gKnee * (vd - vKnee);
  }
  let iTotal = iFwd + G_LEAK_DIODE * vd;
  if (vZener !== null && vd < -vZener) {
    iTotal -= (-vd - vZener) / rSeries;
  }
  return iTotal;
}

function linearizeDiode(
  vd: number,
  vFwdNom: number,
  iNom: number,
  rSeries: number,
  vZener: number | null,
  vThermal: number
): [number, number] {
  const [nvT, iSat, vKnee] = diodeModelParams(vFwdNom, iNom, rSeries, vThermal);
  let iFwd: number;
  let gFwd: number;
  if (vd <= vKnee) {
    const e = Math.exp(Math.min(45.0, Math.max(-45.0, vd / nvT)));
    iFwd = iSat * (e - 1.0);
    gFwd = (iSat / nvT) * e;
  } else {
    const eK = Math.exp(Math.min(45.0, Math.max(-45.0, vKnee / nvT)));
    const iBase = iSat * (eK - 1.0);
    gFwd = (iSat / nvT) * eK;
    iFwd = iBase + gFwd * (vd - vKnee);
  }
  let iVal = iFwd + G_LEAK_DIODE * vd;
  let gEq = gFwd + G_LEAK_DIODE;
  if (vZener !== null && vd < -vZener) {
    const vRev = -vd - vZener;
    iVal -= vRev / rSeries;
    gEq += 1.0 / rSeries;
  }
  gEq = Math.max(gEq, G_LEAK_DIODE);
  const iEq = gEq * vd - iVal;
  return [gEq, iEq];
}

function pnjlim(vNew: number, vOld: number, vTe: number): number {
  const vCrit = vTe * 10.0;
  if (vNew > vCrit && Math.abs(vNew - vOld) > 2.0 * vTe) {
    if (vOld > 0.0) {
      const arg = 1.0 + (vNew - vOld) / vTe;
      return arg > 0.0 ? vOld + vTe * Math.log(arg) : Math.max(0.5 * (vOld + vNew), vCrit);
    }
    return vTe * Math.log(Math.max(vNew / vTe, 1.0));
  }
  if (vOld > vCrit && vNew < -0.5) return Math.max(vOld - 0.5, -0.5);
  if (vNew < -100.0 && Math.abs(vNew - vOld) > 2.0) return vOld - 2.0;
  return vNew;
}

function effectiveBjtBeta(
  betaNom: number,
  icMagA: number,
  hfeTestIcA: number,
  icMaxA: number,
  tempC: number
): number {
  const iRef = Math.max(1e-5, hfeTestIcA);
  const iLowKnee = Math.max(1e-6, 0.02 * iRef);
  const iHighKnee = Math.max(0.05, 0.65 * Math.max(icMaxA, iRef));
  const fCurve = (i: number): number => {
    const ic = Math.max(1e-7, i);
    const low = Math.pow(ic / (ic + iLowKnee), 0.35);
    const high = 1.0 / (1.0 + Math.pow(ic / iHighKnee, 1.35));
    return low * high;
  };
  const ratio = fCurve(icMagA) / Math.max(fCurve(iRef), 1e-6);
  const tempFactor = Math.min(1.65, Math.max(0.55, 1.0 + 0.004 * (tempC - 25.0)));
  const scaled = betaNom * ratio * tempFactor;
  return Math.min(10_000, Math.max(Math.max(4, 0.15 * betaNom), scaled));
}

function evalMosfetChannel(
  vgs: number,
  vds: number,
  vTh: number,
  rdsOnT: number,
  vGsTest: number
): { iDs: number; gDs: number; gm: number; region: string } {
  const vGsOver = Math.max(0.5, vGsTest - vTh);
  const kN = 1.0 / (Math.max(rdsOnT, 1e-4) * vGsOver);
  const vdsPos = Math.max(0.0, vds);

  // Weak-inversion / subthreshold onset anchored at ~250 uA @ Vgs = Vth
  const thVds = Math.tanh(vdsPos / 0.08);
  const sech2 = 1.0 - thVds * thVds;
  let iSub = 0.0;
  let gDsSub = 0.0;
  let gmSub = 0.0;
  if (vgs <= vTh) {
    const eSub = Math.exp(Math.max(-40.0, (vgs - vTh) / 0.12));
    iSub = 2.5e-4 * eSub * thVds;
    gDsSub = vds >= 0 ? (2.5e-4 * eSub * sech2) / 0.08 : 0.0;
    gmSub = (2.5e-4 * eSub * thVds) / 0.12;
  } else {
    iSub = 2.5e-4 * thVds;
    gDsSub = vds >= 0 ? (2.5e-4 * sech2) / 0.08 : 0.0;
  }

  let iChan = 0.0;
  let gDsChan = 1e-9;
  let gmChan = 0.0;
  let region = 'Cutoff';

  if (vgs <= vTh) {
    if (vds < 0) region = 'Body Diode';
    else if (vgs >= vTh - 0.35 && iSub > 1e-6) region = 'Subthreshold';
  } else {
    const vOv = vgs - vTh;
    if (vds < 0) {
      // Third-quadrant synchronous channel alongside body diode
      const gRev = kN * vOv;
      iChan = gRev * vds;
      gDsChan = gRev + 1e-9;
      gmChan = kN * vds;
      region = 'Body Diode + Chan';
    } else if (vds < vOv) {
      iChan = kN * (vOv * vds - 0.5 * vds * vds) + 1e-9 * vds;
      gDsChan = Math.max(kN * (vOv - vds), 1e-9);
      gmChan = kN * vds;
      region = 'Triode (Ohmic)';
    } else {
      iChan = 0.5 * kN * vOv * vOv * (1.0 + 0.02 * vds) + 1e-9 * vds;
      gDsChan = 0.5 * kN * vOv * vOv * 0.02 + 1e-9;
      gmChan = kN * vOv * (1.0 + 0.02 * vds);
      region = 'Saturation';
    }
  }

  return {
    iDs: iSub + iChan,
    gDs: Math.max(1e-9, gDsSub + gDsChan),
    gm: gmSub + gmChan,
    region,
  };
}

function evalGateLogic(kind: GateKind, a: boolean, b: boolean): boolean {
  switch (kind) {
    case GateKind.Not:
      return !a;
    case GateKind.And:
      return a && b;
    case GateKind.Or:
      return a || b;
    case GateKind.Nand:
      return !(a && b);
    case GateKind.Nor:
      return !(a || b);
    case GateKind.Xor:
      return a !== b;
    case GateKind.DFlipFlop:
      return a;
  }
}

function eval555Latch(qPrev: boolean, vGnd: number, vCtrl: number, vTrig: number, vThresh: number, vRst: number): boolean {
  if (vRst < vGnd + 0.7) return false;
  const upper = vCtrl;
  const lower = vGnd + 0.5 * (vCtrl - vGnd);
  if (vTrig < lower) return true;
  if (vThresh > upper) return false;
  return qPrev;
}

interface RegulatorCapAnalysis {
  totalCF: number;
  effEsrOhms: number | null;
  stable: boolean;
  issue: string | null;
}

function regulatorPinNets(netlist: CompiledNetlist, compId: ComponentId, model: LinearRegulatorModel): [NetId | null, NetId | null, NetId | null] {
  if (model === LinearRegulatorModel.Lm7805) {
    return [netFor(netlist, compId, 1), netFor(netlist, compId, 2), netFor(netlist, compId, 3)];
  }
  return [netFor(netlist, compId, 3), netFor(netlist, compId, 1), netFor(netlist, compId, 2)];
}

function evaluateRegulatorOutputCap(
  topology: TopologyStore,
  netlist: CompiledNetlist,
  regId: ComponentId,
  model: LinearRegulatorModel,
  groundNet: NetId
): RegulatorCapAnalysis {
  const profile = regulatorSolverProfile(model);
  const [, nRef, nOut] = regulatorPinNets(netlist, regId, model);
  if (nOut === null) {
    return {
      totalCF: 0,
      effEsrOhms: null,
      stable: !profile.outCapMandatory,
      issue: profile.outCapMandatory ? 'OUT pin unconnected' : null,
    };
  }
  const targetRef = profile.isAdjustable ? groundNet : nRef ?? groundNet;
  const wLoop = 2 * Math.PI * 50_000;
  let totalC = 0;
  let yRe = 0;
  let yIm = 0;

  for (const cap of topology.components) {
    if (cap.damaged) continue;
    const def = ComponentCatalog.byId(cap.defId);
    if (!def || def.electrical.model.kind !== 'Capacitor') continue;
    const pa = netFor(netlist, cap.id, 1);
    const pb = netFor(netlist, cap.id, 2);
    const matches =
      pa !== null &&
      pb !== null &&
      ((pa === nOut && (pb === targetRef || (profile.isAdjustable && pb === nRef))) ||
        (pb === nOut && (pa === targetRef || (profile.isAdjustable && pa === nRef))));
    if (!matches) continue;

    const cVal = Math.max(paramOf(cap, 'capacitance', 100e-6), 1e-12);
    const esrNom = Math.max(paramOf(cap, 'esr', 0), 0);
    const esrEff = effectiveCapacitorEsrAtTemp(def.datasheet.identity.partNumber, esrNom, cap.tempC);
    totalC += cVal;
    const xC = 1 / (wLoop * cVal);
    const denom = Math.max(esrEff * esrEff + xC * xC, 1e-12);
    yRe += esrEff / denom;
    yIm += xC / denom;
  }

  if (totalC <= 0) {
    return {
      totalCF: 0,
      effEsrOhms: null,
      stable: !profile.outCapMandatory,
      issue: profile.outCapMandatory ? 'Missing >=22uF Cout (ESR 0.1..22 Ohm)' : null,
    };
  }
  const yMag2 = Math.max(yRe * yRe + yIm * yIm, 1e-18);
  const effEsr = yRe / yMag2;
  if (!profile.outCapMandatory) return { totalCF: totalC, effEsrOhms: effEsr, stable: true, issue: null };
  if (totalC + 1e-12 < profile.minOutCapF) return { totalCF: totalC, effEsrOhms: effEsr, stable: false, issue: 'Cout < 22uF minimum' };
  if (effEsr + 1e-6 < profile.minOutCapEsrOhms) return { totalCF: totalC, effEsrOhms: effEsr, stable: false, issue: 'Cout ESR < 0.10 Ohm' };
  if (profile.maxOutCapEsrOhms !== null && effEsr > profile.maxOutCapEsrOhms + 1e-6) {
    return { totalCF: totalC, effEsrOhms: effEsr, stable: false, issue: 'Cout ESR > 22 Ohm' };
  }
  return { totalCF: totalC, effEsrOhms: effEsr, stable: true, issue: null };
}

function evalRegulatorPass(
  model: LinearRegulatorModel,
  vIn: number,
  vRef: number,
  vOut: number,
  vOsc: number,
  thermalShutdown: boolean
) {
  const profile = regulatorSolverProfile(model);
  const vSup = vIn - vRef;
  if (thermalShutdown || vSup < 0.8) {
    return { iPass: 0, gIn: 0, gRef: 0, gOut: 0, iQActive: vSup >= 0.8 ? 50e-6 : 0, branch: 'Off' as const };
  }
  const iqRamp = Math.min(1, Math.max(0, (vSup - 0.8) / 1.0));
  const iQActive = profile.iQAmps * iqRamp;
  const vLineRef = model === LinearRegulatorModel.Lm7805 ? 10 : model === LinearRegulatorModel.Lm317 ? vOut + 5 : 5;
  const dvLine = Math.min(30, Math.max(-10, vIn - vLineRef));
  const lineShift = Math.min(0.02, Math.max(-0.02, dvLine * profile.lineRegVPerV));
  const vRegEff = Math.max(0.25, profile.vRegNom + lineShift + vOsc);

  const dvIo = Math.max(0, vIn - vOut);
  const iLimitEff =
    dvIo <= profile.vDiffSoaKnee
      ? profile.iOutMaxAmps
      : profile.iOutMaxAmps -
        Math.min(1, Math.max(0, (dvIo - profile.vDiffSoaKnee) / Math.max(1, profile.vInAbsMax - profile.vDiffSoaKnee))) *
          (profile.iOutMaxAmps - profile.iOutSoaHighVAmps);

  const gOut = 1 / Math.max(profile.rOutOhms, 1e-4);
  const gDo = 1 / 0.15;
  const gCc = 1e-3;
  const iReg = gOut * (vRef + vRegEff - vOut);
  const iDo = gDo * (vIn - profile.vDropoutTyp - vOut);
  const iCc = iLimitEff + gCc * (vRef + vRegEff - vOut);
  const iBiasFloor = profile.iLoadMinAmps > 0 ? profile.iLoadMinAmps * Math.min(1, Math.max(0, (dvIo - 0.5) / 1.0)) : 0;

  let coreI = iBiasFloor;
  let coreGRef = 0;
  let coreGOut = 0;
  let coreBranch: 'Regulating' | 'CurrentLimit' | 'Cutoff' | 'MinLoadBias' = iBiasFloor > 0 ? 'MinLoadBias' : 'Cutoff';

  if (iCc <= iReg) {
    if (iCc >= iBiasFloor) {
      coreI = iCc;
      coreGRef = gCc;
      coreGOut = -gCc;
      coreBranch = 'CurrentLimit';
    }
  } else if (iReg >= iBiasFloor - 1e-8) {
    coreI = Math.max(iReg, iBiasFloor);
    coreGRef = gOut;
    coreGOut = -gOut;
    coreBranch = 'Regulating';
  }

  if (iDo < coreI) {
    if (iDo >= 0) {
      return { iPass: iDo, gIn: gDo, gRef: 0, gOut: -gDo, iQActive, branch: 'Dropout' as const };
    }
    return { iPass: 0, gIn: 0, gRef: 0, gOut: 0, iQActive, branch: 'Cutoff' as const };
  }
  return { iPass: coreI, gIn: 0, gRef: coreGRef, gOut: coreGOut, iQActive, branch: coreBranch };
}

interface BuckIterState {
  vIn: number;
  vSw: number;
  vGnd: number;
  vFb: number;
  vOnoff: number;
  vOut: number;
  iL: number;
  vSwBase: number;
}

interface BuckExternalStage {
  hasInductor: boolean;
  indCompId: ComponentId | null;
  nVout: NetId | null;
  indSignSwToOut: number;
  inductanceH: number;
  hasFreewheelDiode: boolean;
  diodeVf: number;
  diodeRs: number;
  outCapF: number;
  outCapEsrOhms: number | null;
  hasOutCap: boolean;
  capIssue: string | null;
}

function analyzeBuckExternalStage(topology: TopologyStore, netlist: CompiledNetlist, regId: ComponentId): BuckExternalStage {
  const nSw = netFor(netlist, regId, 2);
  const nGnd = netFor(netlist, regId, 3);
  let indCompId: ComponentId | null = null;
  let nVout: NetId | null = null;
  let indSignSwToOut = 1;
  let inductanceH = 33e-6;

  if (nSw !== null) {
    for (const comp of topology.components) {
      if (comp.damaged) continue;
      const def = ComponentCatalog.byId(comp.defId);
      if (!def || def.electrical.model.kind !== 'Inductor') continue;
      const p1 = netFor(netlist, comp.id, 1);
      const p2 = netFor(netlist, comp.id, 2);
      if (p1 === nSw && p2 !== null && p2 !== nSw) {
        indCompId = comp.id;
        nVout = p2;
        indSignSwToOut = 1;
        inductanceH = Math.max(paramOf(comp, 'inductance', 10e-3), 1e-9);
        break;
      }
      if (p2 === nSw && p1 !== null && p1 !== nSw) {
        indCompId = comp.id;
        nVout = p1;
        indSignSwToOut = -1;
        inductanceH = Math.max(paramOf(comp, 'inductance', 10e-3), 1e-9);
        break;
      }
    }
  }

  let hasFreewheelDiode = false;
  let diodeVf = 0.45;
  let diodeRs = 0.04;
  if (nSw !== null && nGnd !== null) {
    for (const comp of topology.components) {
      if (comp.damaged) continue;
      const def = ComponentCatalog.byId(comp.defId);
      if (!def) continue;
      const isSch = def.electrical.model.kind === 'SchottkyDiode';
      if (!isSch && def.electrical.model.kind !== 'Diode') continue;
      if (netFor(netlist, comp.id, 1) === nGnd && netFor(netlist, comp.id, 2) === nSw) {
        hasFreewheelDiode = true;
        const vfNom = paramOf(comp, 'v_fwd', isSch ? 0.45 : 0.7);
        diodeVf = effectiveVfAtTemp(vfNom, comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? null);
        diodeRs = Math.max(paramOf(comp, 'r_series', isSch ? 0.04 : 0.25), 0.005);
        break;
      }
    }
  }

  const targetRef = nGnd ?? localRefNet(netlist, nVout, nGnd);
  let totalC = 0;
  let yRe = 0;
  let yIm = 0;
  const wSw = 2 * Math.PI * 150_000;
  if (nVout !== null && targetRef !== null) {
    for (const cap of topology.components) {
      if (cap.damaged) continue;
      const def = ComponentCatalog.byId(cap.defId);
      if (!def || def.electrical.model.kind !== 'Capacitor') continue;
      const pa = netFor(netlist, cap.id, 1);
      const pb = netFor(netlist, cap.id, 2);
      if ((pa === nVout && pb === targetRef) || (pb === nVout && pa === targetRef)) {
        const cVal = Math.max(paramOf(cap, 'capacitance', 100e-6), 1e-12);
        const esrNom = Math.max(paramOf(cap, 'esr', 0.13), 0);
        const esrEff = effectiveCapacitorEsrAtTemp(def.datasheet.identity.partNumber, esrNom, cap.tempC);
        totalC += cVal;
        const xC = 1 / (wSw * cVal);
        const denom = Math.max(esrEff * esrEff + xC * xC, 1e-12);
        yRe += esrEff / denom;
        yIm += xC / denom;
      }
    }
  }

  const effEsr = totalC > 0 ? yRe / Math.max(yRe * yRe + yIm * yIm, 1e-18) : null;
  const capIssue = indCompId !== null && totalC <= 0 ? 'Missing Cout on Vout (high ripple)' : null;
  return {
    hasInductor: indCompId !== null,
    indCompId,
    nVout,
    indSignSwToOut,
    inductanceH,
    hasFreewheelDiode,
    diodeVf,
    diodeRs,
    outCapF: totalC,
    outCapEsrOhms: effEsr,
    hasOutCap: totalC > 0,
    capIssue,
  };
}

function evalLm2596Buck(model: SwitchingRegulatorModel, stage: BuckExternalStage, st: BuckIterState) {
  const profile = buckSolverProfile(model);
  const vSup = Math.max(0, st.vIn - st.vGnd);
  const vFbRel = st.vFb - st.vGnd;
  const vOutRel = Math.max(0, st.vOut - st.vGnd);
  const iLPos = Math.max(0, st.iL);
  const vSat = profile.vSatKneeV + profile.rSwOnOhms * iLPos;
  const vD = stage.diodeVf + stage.diodeRs * iLPos;
  const vInAvail = Math.max(0.1, vSup - vSat);

  const fSwHz =
    vFbRel < 0.45
      ? profile.fSwFoldbackHz
      : vFbRel < 0.7
      ? profile.fSwFoldbackHz + ((vFbRel - 0.45) / 0.25) * (profile.fSwNomHz - profile.fSwFoldbackHz)
      : profile.fSwNomHz;

  const dEst = Math.min(profile.dMax, Math.max(0, (vOutRel + vD) / (vInAvail + vD)));
  const deltaIL = ((vOutRel + vD) * (1 - dEst)) / (fSwHz * Math.max(stage.inductanceH, 1e-9));
  const iLLimit = Math.min(profile.iSwitchPeakLimitAmps, Math.max(0.5, profile.iSwitchPeakLimitAmps - 0.5 * deltaIL));
  const vSwMax = profile.dMax * vInAvail - (1 - profile.dMax) * vD;
  const vSwMin = -vD;
  const vSwCmd = st.vSwBase + 400 * (profile.vFbRefTyp - vFbRel);
  const currentLimited = st.iL >= iLLimit - 5e-3;
  const inDropout = !currentLimited && vSwCmd > vSwMax - 1e-3;
  const vSwRel = Math.min(Math.max(vSwMin, vSwMax), Math.max(vSwMin, st.vSw - st.vGnd));
  const dEff = Math.min(profile.dMax, Math.max(0, (vSwRel + vD) / (vInAvail + vD)));
  const isDcm = iLPos < 0.5 * deltaIL;
  let dActual = dEff;
  if (isDcm && vInAvail > vOutRel + 0.05) {
    const num = 2 * stage.inductanceH * fSwHz * iLPos * (vOutRel + vD);
    const den = Math.max((vInAvail - vOutRel) * (vInAvail + vD), 1e-3);
    dActual = Math.min(dEff, Math.max(0, Math.sqrt(num / den)));
  }

  return { fSwHz, dEff, dActual, deltaIL, iLPos, iLLimit, vSwMin, vSwMax: Math.max(vSwMin, vSwMax), vSwCmd, isDcm, inDropout, currentLimited };
}

export function solveDc(topology: TopologyStore, netlist: CompiledNetlist, ws: SolverWorkspace): DcSolution {
  return solveMnaNonlinear(topology, netlist, ws, null);
}

export function solveMnaNonlinear(
  topology: TopologyStore,
  netlist: CompiledNetlist,
  ws: SolverWorkspace,
  reactive: ReactiveHistory | null
): DcSolution {
  if (topology.components.length === 0) {
    throw new SimError(SimErrorCode.EmptyCircuit);
  }
  const timeSec = reactive ? reactive.timeSec : 0.0;

  const refNets = new Set<NetId>();
  for (const isl of netlist.islands) refNets.add(isl.referenceNet);
  if (netlist.groundNet !== null) refNets.add(netlist.groundNet);

  const netToVar = new Map<NetId, number>();
  const nonRefNets: NetId[] = [];
  for (const net of netlist.nets) {
    if (!refNets.has(net.id)) {
      netToVar.set(net.id, nonRefNets.length);
      nonRefNets.push(net.id);
    }
  }
  let nodeCount = nonRefNets.length;

  // Allocate internal virtual primary-core nodes for active Transformers so r_primary + L_mag sit strictly in series/shunt
  const xfmrPriIntNode = new Map<ComponentId, number>();
  for (const comp of topology.components) {
    if (comp.damaged) continue;
    const def = ComponentCatalog.byId(comp.defId);
    if (def && def.electrical.model.kind === 'Transformer') {
      xfmrPriIntNode.set(comp.id, nodeCount++);
    }
  }

  const branchComponents: Array<{ id: ComponentId; idx: number }> = [];
  const unsupportedComponents: string[] = [];
  let hasNonlinear = false;

  for (const comp of topology.components) {
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) continue;
    if (modelSupportLevel(def.electrical.model) === SimSupportLevel.Unsupported) {
      unsupportedComponents.push(`${comp.designator} (${def.name})`);
    }
    if (comp.damaged) continue;
    const k = def.electrical.model.kind;
    if (
      k === 'DcVoltageSource' ||
      k === 'Battery' ||
      k === 'AcVoltageSource' ||
      k === 'Ammeter' ||
      k === 'Inductor' ||
      k === 'Transformer' ||
      k === 'DcMotor'
    ) {
      branchComponents.push({ id: comp.id, idx: nodeCount + branchComponents.length });
    } else if (k === 'BenchPowerSupply') {
      if (paramOf(comp, 'enabled', 1.0) >= 0.5) {
        branchComponents.push({ id: comp.id, idx: nodeCount + branchComponents.length });
      }
    } else if (
      k === 'Diode' ||
      k === 'SchottkyDiode' ||
      k === 'ZenerDiode' ||
      k === 'Led' ||
      k === 'Bjt' ||
      k === 'Mosfet' ||
      k === 'OpAmp' ||
      k === 'DigitalGate' ||
      k === 'Timer555' ||
      k === 'VoltageRegulator' ||
      k === 'SwitchingRegulator' ||
      k === 'ArduinoUnoR3' ||
      k === 'SensorActuator'
    ) {
      hasNonlinear = true;
    }
  }

  const shuntBranchIdx = reactive?.multimeterShunt ? nodeCount + branchComponents.length : null;
  const n = nodeCount + branchComponents.length + (shuntBranchIdx !== null ? 1 : 0);
  const branchLookup = new Map<ComponentId, number>();
  for (const b of branchComponents) branchLookup.set(b.id, b.idx);

  const diodeVd = new Map<ComponentId, number>();
  const bjtVbe = new Map<ComponentId, number>();
  const bjtVbc = new Map<ComponentId, number>();
  const mosVgs = new Map<ComponentId, number>();
  const mosVds = new Map<ComponentId, number>();
  const activePrevV = new Map<ComponentId, number>();
  const opampRegion = new Map<ComponentId, OpAmpRegion>();
  const opampRailsReady = new Map<ComponentId, boolean>();
  const ccLimited = new Map<ComponentId, boolean>();
  const regPinV = new Map<ComponentId, [number, number, number]>();
  const regCapCache = new Map<ComponentId, RegulatorCapAnalysis>();
  const buckIter = new Map<ComponentId, BuckIterState>();
  const buckStageCache = new Map<ComponentId, BuckExternalStage>();
  const unoIter = new Map<ComponentId, UnoIterState>();

  for (const comp of topology.components) {
    if (comp.damaged) continue;
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) continue;
    const m = def.electrical.model;
    if (m.kind === 'Diode' || m.kind === 'ZenerDiode' || m.kind === 'Led') diodeVd.set(comp.id, 0.5);
    else if (m.kind === 'SchottkyDiode') diodeVd.set(comp.id, 0.35);
    else if (m.kind === 'Bjt') {
      bjtVbe.set(comp.id, 0.4);
      bjtVbc.set(comp.id, -0.5);
    } else if (m.kind === 'Mosfet') {
      mosVgs.set(comp.id, 0.0);
      mosVds.set(comp.id, 0.0);
    } else if (m.kind === 'OpAmp') {
      activePrevV.set(comp.id, 0.0);
      opampRegion.set(comp.id, 'Linear');
      opampRailsReady.set(comp.id, false);
    } else if (m.kind === 'DigitalGate' || m.kind === 'Timer555') {
      activePrevV.set(comp.id, 0.0);
    } else if (m.kind === 'VoltageRegulator') {
      regPinV.set(comp.id, [0, 0, 0]);
      const [, nRef, nOut] = regulatorPinNets(netlist, comp.id, m.model);
      const regRef = localRefNet(netlist, nOut, nRef) ?? 0;
      regCapCache.set(comp.id, evaluateRegulatorOutputCap(topology, netlist, comp.id, m.model, regRef));
    } else if (m.kind === 'SwitchingRegulator') {
      buckStageCache.set(comp.id, analyzeBuckExternalStage(topology, netlist, comp.id));
      buckIter.set(comp.id, { vIn: 0, vSw: 0, vGnd: 0, vFb: 0, vOnoff: 0, vOut: 0, iL: 0, vSwBase: 0 });
    } else if (m.kind === 'ArduinoUnoR3') {
      unoIter.set(comp.id, { vGnd: 0, vVin: 0, vUsb: 0, v5v: 0, v3v3: 0, vReset: 0, vD13: 0 });
    }
  }

  let converged = false;
  let iterations = 0;
  const maxNrIters = hasNonlinear ? 85 : 1;

  for (let ccPass = 0; ccPass < 8; ccPass++) {
    const prevX = new Float64Array(n);
    for (const k of opampRegion.keys()) opampRegion.set(k, 'Linear');
    for (const k of opampRailsReady.keys()) opampRailsReady.set(k, false);
    converged = false;

    for (let iter = 0; iter < maxNrIters; iter++) {
      iterations++;
      ws.prepare(n);

      for (let i = 0; i < nodeCount; i++) {
        ws.addA(n, i, i, G_MIN_SHUNT);
      }

      if (shuntBranchIdx !== null && reactive?.multimeterShunt) {
        stampVoltageBranch(ws, n, netToVar, reactive.multimeterShunt[0], reactive.multimeterShunt[1], shuntBranchIdx, R_AMMETER_SHUNT, 0.0);
      }

      for (const comp of topology.components) {
        const def = ComponentCatalog.byId(comp.defId);
        if (!def) continue;
        if (comp.damaged) {
          if (def.footprint.pins.length >= 2) {
            stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), G_LEAK_DIODE);
          }
          continue;
        }

        const m = def.electrical.model;
        switch (m.kind) {
          case 'GroundRef':
          case 'BreadboardPlaceholder':
          case 'Microcontroller':
            break;
          case 'Resistor': {
            const tcr = def.datasheet.thermal?.tcrPpmPerC ?? null;
            const rNom = Math.max(paramOf(comp, 'resistance', 1000), 1e-6);
            const r = effectiveResistanceAtTemp(rNom, comp.tempC, tcr);
            stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / r);
            break;
          }
          case 'SensorActuator': {
            if (m.transducer === TransducerKind.Photoresistor) {
              const light = Math.min(100, Math.max(0, reactive?.optical?.ldrEffectivePct.get(comp.id) ?? paramOf(comp, 'illumination', 60)));
              const r = 250 + Math.pow(1 - light / 100, 2) * 100_000;
              stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / r);
            } else if (m.transducer === TransducerKind.PirMotion) {
              const nVcc = netFor(netlist, comp.id, 1);
              const nOut = netFor(netlist, comp.id, 2);
              const nGnd = netFor(netlist, comp.id, 3);
              const vVcc = voltageOf(nVcc, netToVar, prevX) - voltageOf(nGnd, netToVar, prevX);
              stampConductance(ws, n, netToVar, nVcc, nGnd, 1e-7);
              stampConductance(ws, n, netToVar, nOut, nGnd, 1e-7);
              if (vVcc >= 4.2 && vVcc <= 20.5) {
                stampCurrentSource(ws, netToVar, nVcc, nGnd, -50e-6);
                const triggered =
                  reactive?.optical?.pirStates.get(comp.id)?.triggered ?? paramOf(comp, 'motion_target', 0) >= 0.5;
                const gOut = 1 / 100.0;
                stampConductance(ws, n, netToVar, nOut, nGnd, gOut);
                if (triggered) stampCurrentSource(ws, netToVar, nOut, nGnd, gOut * 3.3);
              } else if (vVcc < -0.5) {
                stampConductance(ws, n, netToVar, nGnd, nVcc, 0.5);
              }
            } else if (m.transducer === TransducerKind.OpticalMotion) {
              const nVcc = netFor(netlist, comp.id, 1);
              const nDo = netFor(netlist, comp.id, 2);
              const nAo = netFor(netlist, comp.id, 3);
              const nGnd = netFor(netlist, comp.id, 4);
              const vVcc = voltageOf(nVcc, netToVar, prevX) - voltageOf(nGnd, netToVar, prevX);
              stampConductance(ws, n, netToVar, nVcc, nGnd, 1e-7);
              stampConductance(ws, n, netToVar, nDo, nGnd, 1e-7);
              stampConductance(ws, n, netToVar, nAo, nGnd, 1e-7);
              if (vVcc >= 3.0 && vVcc <= 5.8) {
                // 20 mA IR emitter + LM393 draw
                stampCurrentSource(ws, netToVar, nVcc, nGnd, -0.018);
                const optState = reactive?.optical?.opticalMotionStates.get(comp.id);
                const reflPct = optState ? optState.reflectancePct : paramOf(comp, 'manual_target', 0) >= 0.5 ? 92 : 4;
                const threshPct = paramOf(comp, 'threshold_pct', 40);
                const doHigh = optState ? optState.doHigh : reflPct >= threshPct;
                const gDo = 1 / 100.0;
                stampConductance(ws, n, netToVar, nDo, nGnd, gDo);
                if (doHigh) stampCurrentSource(ws, netToVar, nDo, nGnd, gDo * vVcc);
                const gAo = 1 / 1000.0;
                const vAo = Math.min(0.98, Math.max(0.02, reflPct / 100.0)) * vVcc;
                stampConductance(ws, n, netToVar, nAo, nGnd, gAo);
                stampCurrentSource(ws, netToVar, nAo, nGnd, gAo * vAo);
              } else if (vVcc < -0.5) {
                stampConductance(ws, n, netToVar, nGnd, nVcc, 0.5);
              }
            }
            break;
          }
          case 'Potentiometer': {
            const total = Math.max(paramOf(comp, 'resistance', 10_000), 1e-3);
            const ratio = Math.min(0.999, Math.max(0.001, paramOf(comp, 'wiper', 50) / 100));
            const n1 = netFor(netlist, comp.id, 1);
            const nw = netFor(netlist, comp.id, 2);
            const n3 = netFor(netlist, comp.id, 3);
            stampConductance(ws, n, netToVar, n1, nw, 1 / Math.max(total * ratio, 1e-4));
            stampConductance(ws, n, netToVar, nw, n3, 1 / Math.max(total * (1 - ratio), 1e-4));
            break;
          }
          case 'Switch': {
            const closed = paramOf(comp, 'closed', 0) >= 0.5;
            const r = closed ? Math.max(paramOf(comp, 'r_on', 0.01), 1e-6) : R_SWITCH_OPEN;
            stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / r);
            break;
          }
          case 'SpdtSwitch': {
            const toNo = paramOf(comp, 'position', 0) >= 0.5;
            const nCom = netFor(netlist, comp.id, 1);
            stampConductance(ws, n, netToVar, nCom, netFor(netlist, comp.id, 2), 1 / (toNo ? R_SWITCH_OPEN : 0.01));
            stampConductance(ws, n, netToVar, nCom, netFor(netlist, comp.id, 3), 1 / (toNo ? 0.01 : R_SWITCH_OPEN));
            break;
          }
          case 'DipSwitch4': {
            const pairs: Array<[string, number, number]> = [
              ['sw1', 1, 5],
              ['sw2', 2, 6],
              ['sw3', 3, 7],
              ['sw4', 4, 8],
            ];
            for (const [k, pa, pb] of pairs) {
              const r = paramOf(comp, k, 0) >= 0.5 ? 0.01 : R_SWITCH_OPEN;
              stampConductance(ws, n, netToVar, netFor(netlist, comp.id, pa), netFor(netlist, comp.id, pb), 1 / r);
            }
            break;
          }
          case 'Voltmeter':
          case 'Multimeter':
          case 'OscilloscopeProbe': {
            stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / R_VOLTMETER);
            break;
          }
          case 'Battery': {
            const bIdx = branchLookup.get(comp.id)!;
            const vOc = paramOf(comp, 'voltage', 9.0);
            const rInt = Math.max(paramOf(comp, 'r_internal', 1.5), 0.001);
            stampVoltageBranch(ws, n, netToVar, netFor(netlist, comp.id, 2), netFor(netlist, comp.id, 1), bIdx, rInt, vOc);
            break;
          }
          case 'DcVoltageSource': {
            const bIdx = branchLookup.get(comp.id)!;
            const vOc = Math.min(200, Math.max(0, paramOf(comp, 'voltage', 5.0)));
            const rInt = Math.max(paramOf(comp, 'r_internal', 0.05), 1e-4);
            const iLim = Math.min(1000, Math.max(paramOf(comp, 'i_limit', 2.0), 1e-3));
            const nNeg = netFor(netlist, comp.id, 1);
            const nPos = netFor(netlist, comp.id, 2);
            if (ccLimited.get(comp.id)) {
              stampCurrentLimitedBranch(ws, n, netToVar, nPos, nNeg, bIdx, iLim);
            } else {
              stampVoltageBranch(ws, n, netToVar, nPos, nNeg, bIdx, rInt, vOc);
            }
            break;
          }
          case 'BenchPowerSupply': {
            const enabled = paramOf(comp, 'enabled', 1.0) >= 0.5;
            const nNeg = netFor(netlist, comp.id, 1);
            const nPos = netFor(netlist, comp.id, 2);
            if (!enabled) {
              stampConductance(ws, n, netToVar, nPos, nNeg, 1e-9);
            } else {
              const bIdx = branchLookup.get(comp.id)!;
              const vOc = Math.min(200, Math.max(0, paramOf(comp, 'voltage', 5.0)));
              const rInt = Math.max(paramOf(comp, 'r_internal', 0.05), 1e-4);
              const iLim = Math.min(1000, Math.max(paramOf(comp, 'i_limit', 1.0), 1e-3));
              if (ccLimited.get(comp.id)) {
                stampCurrentLimitedBranch(ws, n, netToVar, nPos, nNeg, bIdx, iLim);
              } else {
                stampVoltageBranch(ws, n, netToVar, nPos, nNeg, bIdx, rInt, vOc);
              }
            }
            break;
          }
          case 'AcVoltageSource': {
            const bIdx = branchLookup.get(comp.id)!;
            const vPeak = paramOf(comp, 'v_peak', 12.0);
            const freqHz = paramOf(comp, 'freq_hz', 60.0);
            const rInt = Math.max(paramOf(comp, 'r_internal', 0.5), 1e-4);
            const vInst = vPeak * Math.sin(2 * Math.PI * freqHz * timeSec);
            stampVoltageBranch(ws, n, netToVar, netFor(netlist, comp.id, 2), netFor(netlist, comp.id, 1), bIdx, rInt, vInst);
            break;
          }
          case 'Ammeter': {
            const bIdx = branchLookup.get(comp.id)!;
            stampVoltageBranch(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), bIdx, R_AMMETER_SHUNT, 0.0);
            break;
          }
          case 'Capacitor': {
            const na = netFor(netlist, comp.id, 1);
            const nb = netFor(netlist, comp.id, 2);
            const stamp = reactive?.capStamps.get(comp.id);
            if (stamp) {
              stampConductance(ws, n, netToVar, na, nb, stamp.gEq);
              stampCurrentSource(ws, netToVar, na, nb, stamp.iEq);
            } else {
              stampConductance(ws, n, netToVar, na, nb, 1e-9);
            }
            break;
          }
          case 'Inductor': {
            const bIdx = branchLookup.get(comp.id)!;
            const na = netFor(netlist, comp.id, 1);
            const nb = netFor(netlist, comp.id, 2);
            const rW = Math.max(paramOf(comp, 'r_winding', 0.5), 1e-4);
            const stamp = reactive?.indStamps.get(comp.id);
            if (stamp) {
              stampVoltageBranch(ws, n, netToVar, na, nb, bIdx, stamp.rEq, stamp.vHist);
            } else {
              stampVoltageBranch(ws, n, netToVar, na, nb, bIdx, rW, 0.0);
            }
            break;
          }
          case 'DcMotor': {
            const bIdx = branchLookup.get(comp.id)!;
            const rArm = Math.max(paramOf(comp, 'r_armature', 3.5), 0.05);
            const bemf = reactive?.motorBemf.get(comp.id) ?? 0.0;
            stampVoltageBranch(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), bIdx, rArm, bemf);
            break;
          }
          case 'Transformer': {
            const bIdx = branchLookup.get(comp.id)!;
            const vInt = xfmrPriIntNode.get(comp.id)!;
            const turns = Math.min(100, Math.max(0.005, paramOf(comp, 'turns_ratio', 10.0)));
            const coupling = Math.min(1.0, Math.max(0.1, paramOf(comp, 'coupling', 99.0) / 100.0));
            const rPri = Math.max(0.01, paramOf(comp, 'r_primary', 1.0));
            const rSec = Math.max(0.01, paramOf(comp, 'r_secondary', 0.2));
            const invA = coupling / turns;

            const npP = netFor(netlist, comp.id, 1);
            const npN = netFor(netlist, comp.id, 2);
            const nsP = netFor(netlist, comp.id, 3);
            const nsN = netFor(netlist, comp.id, 4);

            const vpP = npP !== null ? netToVar.get(npP) : undefined;
            const vpN = npN !== null ? netToVar.get(npN) : undefined;
            const vsP = nsP !== null ? netToVar.get(nsP) : undefined;
            const vsN = nsN !== null ? netToVar.get(nsN) : undefined;

            // 1. Primary winding copper series resistance (P1 -> vInt)
            stampConductanceVars(ws, n, vpP, vInt, 1 / rPri);

            // 2. Magnetizing inductance shunt across (vInt, P2) — Backward Euler in transient, DC short-ish ~0.1 Ohm in pure DC
            const xStamp = reactive?.xfmrStamps.get(comp.id);
            if (xStamp) {
              stampConductanceVars(ws, n, vInt, vpN, xStamp.gMag + 1e-6);
              stampCurrentSourceVars(ws, vInt, vpN, -xStamp.iMagHist);
            } else {
              // At DC (t=0, f=0 Hz), steady magnetizing reactance is near zero (~0.25 Ohm core bypass)
              stampConductanceVars(ws, n, vInt, vpN, 4.0);
            }

            // 3. Coupled winding branch equation: invA * (V(vInt) - V(P2)) - (V(S1) - V(S2)) - rSec * I_sec = 0
            ws.addA(n, vInt, bIdx, invA);
            ws.addA(n, bIdx, vInt, invA);
            if (vpN !== undefined) {
              ws.addA(n, vpN, bIdx, -invA);
              ws.addA(n, bIdx, vpN, -invA);
            }
            if (vsP !== undefined) {
              ws.addA(n, vsP, bIdx, -1.0);
              ws.addA(n, bIdx, vsP, -1.0);
            }
            if (vsN !== undefined) {
              ws.addA(n, vsN, bIdx, 1.0);
              ws.addA(n, bIdx, vsN, 1.0);
            }
            ws.addA(n, bIdx, bIdx, -rSec);
            break;
          }
          case 'Diode':
          case 'SchottkyDiode': {
            const isSch = m.kind === 'SchottkyDiode';
            const vd = diodeVd.get(comp.id)!;
            const vFwdNom = Math.min(2.5, Math.max(0.15, paramOf(comp, 'v_fwd', isSch ? 0.45 : 0.7)));
            const vFwd = effectiveVfAtTemp(vFwdNom, comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? null);
            const vt = diodeThermalVoltageV(comp.tempC);
            const rS = Math.max(paramOf(comp, 'r_series', isSch ? 0.04 : 0.25), isSch ? 0.005 : 0.05);
            const [gEq, iEq] = linearizeDiode(vd, vFwd, isSch ? 1.0 : 0.01, rS, null, vt);
            const na = netFor(netlist, comp.id, 1);
            const nb = netFor(netlist, comp.id, 2);
            stampConductance(ws, n, netToVar, na, nb, gEq);
            stampCurrentSource(ws, netToVar, na, nb, iEq);
            break;
          }
          case 'Led': {
            const vd = diodeVd.get(comp.id)!;
            const vFwdNom = Math.min(5.0, Math.max(1.2, paramOf(comp, 'v_fwd', 2.0)));
            const vFwd = effectiveVfAtTemp(vFwdNom, comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? null);
            const vt = diodeThermalVoltageV(comp.tempC);
            const iNom = Math.min(0.5, Math.max(0.001, paramOf(comp, 'i_nom', 0.02)));
            const [gEq, iEq] = linearizeDiode(vd, vFwd, iNom, 2.0, null, vt);
            const na = netFor(netlist, comp.id, 1);
            const nb = netFor(netlist, comp.id, 2);
            stampConductance(ws, n, netToVar, na, nb, gEq);
            stampCurrentSource(ws, netToVar, na, nb, iEq);
            break;
          }
          case 'ZenerDiode': {
            const vd = diodeVd.get(comp.id)!;
            const vZ = Math.min(100, Math.max(1.5, paramOf(comp, 'v_zener', 5.1)));
            const rS = Math.max(0.1, paramOf(comp, 'r_series', 5.0));
            const vFwd = effectiveVfAtTemp(0.7, comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? null);
            const vt = diodeThermalVoltageV(comp.tempC);
            const [gEq, iEq] = linearizeDiode(vd, vFwd, 0.01, rS, vZ, vt);
            const na = netFor(netlist, comp.id, 1);
            const nb = netFor(netlist, comp.id, 2);
            stampConductance(ws, n, netToVar, na, nb, gEq);
            stampCurrentSource(ws, netToVar, na, nb, iEq);
            break;
          }
          case 'Bjt': {
            const variant = getComponentVariant(comp.defId, comp.variantIndex);
            const spec = variant?.transistorSpec;
            const isDarlington = spec?.isDarlington ?? false;
            const sign = m.isNpn ? 1 : -1;
            const vBeNomBase = spec?.vbeOnTypV ?? 0.68;
            const vBeTempco = isDarlington ? -0.0038 : (def.datasheet.thermal?.vfTempcoVPerC ?? -0.002);
            const vBeNom = effectiveVfAtTemp(vBeNomBase, comp.tempC, vBeTempco);
            const vBcNom = effectiveVfAtTemp(isDarlington ? 0.28 : 0.56, comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? -0.002);
            const iNomF = isDarlington ? 0.05 : 1e-3;
            const iNomR = isDarlington ? 0.05 : 1e-3;
            const rBeSeries = isDarlington ? 0.12 : 0.25;
            const rBcSeries = isDarlington ? 0.02 : 0.04;
            const vt = diodeThermalVoltageV(comp.tempC);
            const vBe = bjtVbe.get(comp.id)!;
            const vBc = bjtVbc.get(comp.id)!;

            const iFEst = Math.max(1e-6, evalDiodeCurrent(vBe, vBeNom, iNomF, rBeSeries, null, vt));
            const betaNom = Math.min(10_000, Math.max(10, paramOf(comp, 'beta', spec?.hfeTyp ?? 150)));
            const betaEff = effectiveBjtBeta(
              betaNom,
              iFEst,
              spec?.hfeTestIcA ?? 0.01,
              spec?.icMaxA ?? 0.6,
              comp.tempC
            );
            const alphaF = betaEff / (betaEff + 1.0);
            const alphaR = 0.5;

            const [gf, ifEq] = linearizeDiode(vBe, vBeNom, iNomF, rBeSeries, null, vt);
            const [gr, irEq] = linearizeDiode(vBc, vBcNom, iNomR, rBcSeries, null, vt);
            const nb = netFor(netlist, comp.id, 1);
            const nc = netFor(netlist, comp.id, 2);
            const ne = netFor(netlist, comp.id, 3);

            stampConductance(ws, n, netToVar, nb, ne, (1 - alphaF) * gf);
            stampCurrentSource(ws, netToVar, nb, ne, sign * (1 - alphaF) * ifEq);
            stampConductance(ws, n, netToVar, nb, nc, (1 - alphaR) * gr);
            stampCurrentSource(ws, netToVar, nb, nc, sign * (1 - alphaR) * irEq);
            stampVccs(ws, n, netToVar, nc, ne, nb, ne, alphaF * gf);
            stampCurrentSource(ws, netToVar, nc, ne, sign * alphaF * ifEq);
            stampVccs(ws, n, netToVar, ne, nc, nb, nc, alphaR * gr);
            stampCurrentSource(ws, netToVar, ne, nc, sign * alphaR * irEq);
            if (spec?.rBeShuntOhms && spec.rBeShuntOhms > 0) {
              stampConductance(ws, n, netToVar, nb, ne, 1.0 / spec.rBeShuntOhms);
            }
            break;
          }
          case 'Mosfet': {
            const variant = getComponentVariant(comp.defId, comp.variantIndex);
            const spec = variant?.mosfetSpec;
            const sign = m.isNChannel ? 1 : -1;
            const vTh = Math.min(12, Math.max(0.3, paramOf(comp, 'v_th', spec?.vgsThTypV ?? 2.0)));
            const rdsOn25 = Math.max(paramOf(comp, 'rds_on', spec?.rdsOnTypOhms ?? 0.08), 1e-3);
            const rdsOnT = rdsOn25 * Math.min(2.6, Math.max(0.6, 1.0 + 0.006 * (comp.tempC - 25.0)));
            const vGsTest = spec?.rdsOnTestVgsV ?? (vTh <= 2.2 ? 5.0 : 10.0);
            const bodyVf = effectiveVfAtTemp(spec?.bodyDiodeVfTypV ?? 0.9, comp.tempC, -0.002);

            const ng = netFor(netlist, comp.id, 1);
            const nd = netFor(netlist, comp.id, 2);
            const ns = netFor(netlist, comp.id, 3);
            stampConductance(ws, n, netToVar, ng, ns, 1e-9);
            stampConductance(ws, n, netToVar, ng, nd, 1e-9);
            const gStamp = reactive?.mosGateStamps?.get(comp.id);
            if (gStamp) {
              stampConductance(ws, n, netToVar, ng, ns, gStamp.gCiss);
              stampCurrentSource(ws, netToVar, ng, ns, gStamp.iCissEq);
            }

            const vgs = mosVgs.get(comp.id)!;
            const vds = mosVds.get(comp.id)!;

            // Intrinsic body diode: S -> D for N-Channel, D -> S for P-Channel
            const vt = diodeThermalVoltageV(comp.tempC);
            const nBdPos = m.isNChannel ? ns : nd;
            const nBdNeg = m.isNChannel ? nd : ns;
            const [gBd, iBd] = linearizeDiode(-vds, bodyVf, 0.01, 0.25, null, vt);
            stampConductance(ws, n, netToVar, nBdPos, nBdNeg, gBd);
            stampCurrentSource(ws, netToVar, nBdPos, nBdNeg, iBd);

            // Channel linearization (valid across cutoff, subthreshold, triode, saturation)
            const ch = evalMosfetChannel(vgs, vds, vTh, rdsOnT, vGsTest);
            const iEq = sign * (ch.gDs * vds + ch.gm * vgs - ch.iDs);
            stampConductance(ws, n, netToVar, nd, ns, ch.gDs);
            stampVccs(ws, n, netToVar, nd, ns, ng, ns, ch.gm);
            stampCurrentSource(ws, netToVar, nd, ns, iEq);
            break;
          }
          case 'OpAmp': {
            const gain = Math.min(1e6, Math.max(10, paramOf(comp, 'gain', 100_000)));
            const nInp = netFor(netlist, comp.id, 1);
            const nInn = netFor(netlist, comp.id, 2);
            const nVp = netFor(netlist, comp.id, 3);
            const nVm = netFor(netlist, comp.id, 4);
            const nOut = netFor(netlist, comp.id, 5);
            stampConductance(ws, n, netToVar, nInp, nInn, 1e-7);

            const vVp = voltageOf(nVp, netToVar, prevX);
            const vVm = voltageOf(nVm, netToVar, prevX);
            const railsOk = nVp !== null && nVm !== null && vVp - vVm >= 1.0;
            const opRef = localRefNet(netlist, nVm, nOut);
            if (!railsOk) {
              stampConductance(ws, n, netToVar, nOut, null, 1e-5);
            } else {
              const gOut = 1 / 50;
              const vMid = 0.5 * (vVp + vVm);
              const reg = opampRegion.get(comp.id) ?? 'Linear';
              if (reg === 'SatHigh') {
                stampConductance(ws, n, netToVar, nOut, opRef, gOut);
                stampCurrentSource(ws, netToVar, nOut, opRef, gOut * (vVp - 0.05));
              } else if (reg === 'SatLow') {
                stampConductance(ws, n, netToVar, nOut, opRef, gOut);
                stampCurrentSource(ws, netToVar, nOut, opRef, gOut * (vVm + 0.05));
              } else {
                stampConductance(ws, n, netToVar, nOut, opRef, gOut);
                stampVccs(ws, n, netToVar, opRef, nOut, nInp, nInn, gOut * gain);
                stampCurrentSource(ws, netToVar, nOut, opRef, gOut * vMid);
              }
            }
            break;
          }
          case 'DigitalGate': {
            const inA = 1;
            const inB = m.gate === GateKind.Not ? 1 : 2;
            const outP = m.gate === GateKind.Not ? 2 : 3;
            const na = netFor(netlist, comp.id, inA);
            const nb = netFor(netlist, comp.id, inB);
            const nout = netFor(netlist, comp.id, outP);
            const gateRef = localRefNet(netlist, nout, na);
            stampConductance(ws, n, netToVar, na, gateRef, 1e-7);
            if (inB !== inA) stampConductance(ws, n, netToVar, nb, gateRef, 1e-7);
            const aHi = voltageOf(na, netToVar, prevX) >= 2.5;
            const bHi = voltageOf(nb, netToVar, prevX) >= 2.5;
            const vOut = evalGateLogic(m.gate, aHi, bHi) ? 5.0 : 0.0;
            const gOut = 1 / 50;
            stampConductance(ws, n, netToVar, nout, gateRef, gOut);
            stampCurrentSource(ws, netToVar, nout, gateRef, gOut * vOut);
            break;
          }
          case 'Timer555': {
            const nGnd = netFor(netlist, comp.id, 1);
            const nTrig = netFor(netlist, comp.id, 2);
            const nOut = netFor(netlist, comp.id, 3);
            const nRst = netFor(netlist, comp.id, 4);
            const nCtrl = netFor(netlist, comp.id, 5);
            const nThresh = netFor(netlist, comp.id, 6);
            const nDisch = netFor(netlist, comp.id, 7);
            const nVcc = netFor(netlist, comp.id, 8);
            stampConductance(ws, n, netToVar, nVcc, nCtrl, 1 / 5000);
            stampConductance(ws, n, netToVar, nCtrl, nGnd, 1 / 10000);
            stampConductance(ws, n, netToVar, nTrig, nGnd, 1e-8);
            stampConductance(ws, n, netToVar, nThresh, nGnd, 1e-8);
            stampConductance(ws, n, netToVar, nRst, nVcc, 1e-6);

            const vGnd = voltageOf(nGnd, netToVar, prevX);
            const vVcc = voltageOf(nVcc, netToVar, prevX);
            const vCtrl = voltageOf(nCtrl, netToVar, prevX);
            const vTrig = voltageOf(nTrig, netToVar, prevX);
            const vThresh = voltageOf(nThresh, netToVar, prevX);
            const vRst = voltageOf(nRst, netToVar, prevX);
            if (vVcc - vGnd >= 2.7) {
              const hasLatched = reactive?.timer555Q.has(comp.id) ?? false;
              const qPrev = reactive?.timer555Q.get(comp.id) ?? false;
              const q = hasLatched ? qPrev : eval555Latch(qPrev, vGnd, vCtrl, vTrig, vThresh, vRst);
              const vOut = q ? vVcc - 1.1 : vGnd + 0.1;
              const gOut = 1 / 40;
              stampConductance(ws, n, netToVar, nOut, nGnd, gOut);
              stampCurrentSource(ws, netToVar, nOut, nGnd, gOut * (vOut - vGnd));
              stampConductance(ws, n, netToVar, nDisch, nGnd, q ? 1e-8 : 0.1);
            } else {
              stampConductance(ws, n, netToVar, nOut, nGnd, 1e-7);
              stampConductance(ws, n, netToVar, nDisch, nGnd, 1e-8);
            }
            break;
          }
          case 'VoltageRegulator': {
            const profile = regulatorSolverProfile(m.model);
            const [nIn, nRef, nOut] = regulatorPinNets(netlist, comp.id, m.model);
            const [vInK, vRefK, vOutK] = regPinV.get(comp.id)!;
            const tsd = reactive?.regThermalShutdown.get(comp.id) ?? false;
            const capOk = regCapCache.get(comp.id)?.stable ?? true;
            const vOsc = reactive && profile.outCapMandatory && !capOk ? 0.35 * Math.sin(2 * Math.PI * 240 * timeSec) : 0.0;
            stampConductance(ws, n, netToVar, nIn, nRef, 1e-9);
            stampConductance(ws, n, netToVar, nOut, nRef, 1e-9);
            stampConductance(ws, n, netToVar, nIn, nOut, 1e-9);

            const ev = evalRegulatorPass(m.model, vInK, vRefK, vOutK, vOsc, tsd);
            const iEqPass = ev.gIn * vInK + ev.gRef * vRefK + ev.gOut * vOutK - ev.iPass;
            const ii = nIn !== null ? netToVar.get(nIn) : undefined;
            const ir = nRef !== null ? netToVar.get(nRef) : undefined;
            const io = nOut !== null ? netToVar.get(nOut) : undefined;
            if (ii !== undefined) {
              if (ev.gIn !== 0) ws.addA(n, ii, ii, ev.gIn);
              if (ir !== undefined && ev.gRef !== 0) ws.addA(n, ii, ir, ev.gRef);
              if (io !== undefined && ev.gOut !== 0) ws.addA(n, ii, io, ev.gOut);
              ws.addZ(ii, iEqPass);
            }
            if (io !== undefined) {
              if (ii !== undefined && ev.gIn !== 0) ws.addA(n, io, ii, -ev.gIn);
              if (ir !== undefined && ev.gRef !== 0) ws.addA(n, io, ir, -ev.gRef);
              if (ev.gOut !== 0) ws.addA(n, io, io, -ev.gOut);
              ws.addZ(io, -iEqPass);
            }
            if (ev.iQActive > 0) stampCurrentSource(ws, netToVar, nIn, nRef, -ev.iQActive);
            const vdRev = vOutK - vInK;
            if (vdRev > 0.25) {
              const vt = diodeThermalVoltageV(comp.tempC);
              const [gRev, iRev] = linearizeDiode(vdRev, 0.7, 0.05, 0.5, null, vt);
              stampConductance(ws, n, netToVar, nOut, nIn, gRev);
              stampCurrentSource(ws, netToVar, nOut, nIn, iRev);
            }
            break;
          }
          case 'SwitchingRegulator': {
            const profile = buckSolverProfile(m.model);
            const stage = buckStageCache.get(comp.id)!;
            const st = buckIter.get(comp.id)!;
            const nVin = netFor(netlist, comp.id, 1);
            const nSw = netFor(netlist, comp.id, 2);
            const nGnd = netFor(netlist, comp.id, 3);
            const nFb = netFor(netlist, comp.id, 4);
            const nOnoff = netFor(netlist, comp.id, 5);
            stampConductance(ws, n, netToVar, nVin, nGnd, 1e-9);
            stampConductance(ws, n, netToVar, nSw, nGnd, 1e-9);
            stampConductance(ws, n, netToVar, nFb, nGnd, 1e-9);
            stampConductance(ws, n, netToVar, nOnoff, nGnd, 1e-9);

            const tsd = reactive?.regThermalShutdown.get(comp.id) ?? false;
            const vSup = st.vIn - st.vGnd;
            const standbyOff = nOnoff !== null && st.vOnoff - st.vGnd >= profile.vOnoffOffMin;
            const stageReady = stage.hasInductor && stage.hasFreewheelDiode;
            if (!stageReady || tsd || standbyOff || vSup < profile.vUvloOn) {
              const iQ = vSup < 0.8 ? 0 : standbyOff && vSup >= profile.vUvloOn && !tsd ? profile.iQStandbyAmps : 1e-6;
              if (iQ > 0) stampCurrentSource(ws, netToVar, nVin, nGnd, -iQ);
            } else {
              const ev = evalLm2596Buck(m.model, stage, st);
              stampCurrentSource(ws, netToVar, nFb, nGnd, -profile.iFbBiasAmps);
              if (ev.currentLimited) {
                const gCc = 0.01;
                const vSwCur = Math.max(0, st.vSw - st.vGnd);
                stampConductance(ws, n, netToVar, nSw, nGnd, gCc);
                stampCurrentSource(ws, netToVar, nSw, nGnd, ev.iLLimit + gCc * vSwCur);
              } else if (ev.inDropout) {
                const gSw = 25.0;
                stampConductance(ws, n, netToVar, nSw, nGnd, gSw);
                stampCurrentSource(ws, netToVar, nSw, nGnd, gSw * ev.vSwMax);
              } else if (ev.vSwCmd <= ev.vSwMin + 1e-4 && ev.iLPos <= 1e-6) {
                stampConductance(ws, n, netToVar, nSw, nGnd, 1e-5);
              } else {
                const gSw = 25.0;
                const aFb = 400.0;
                stampConductance(ws, n, netToVar, nSw, nGnd, gSw);
                stampVccs(ws, n, netToVar, nSw, nGnd, nFb, nGnd, gSw * aFb);
                stampCurrentSource(ws, netToVar, nSw, nGnd, gSw * (st.vSwBase + aFb * profile.vFbRefTyp));
              }
              stampCurrentSource(ws, netToVar, nVin, nGnd, -(ev.dEff * ev.iLPos + profile.iQActiveAmps));
            }
            break;
          }
          case 'ArduinoUnoR3': {
            const st = unoIter.get(comp.id)!;
            const nGnd1 = netFor(netlist, comp.id, 20);
            const nGnd2 = netFor(netlist, comp.id, 15);
            const nGnd3 = netFor(netlist, comp.id, 21);
            const nGnd = nGnd1 ?? nGnd2 ?? nGnd3;
            if (nGnd !== nGnd2) stampConductance(ws, n, netToVar, nGnd, nGnd2, 1000.0);
            if (nGnd !== nGnd3) stampConductance(ws, n, netToVar, nGnd, nGnd3, 1000.0);

            const nVin = netFor(netlist, comp.id, 22);
            const nUsb = netFor(netlist, comp.id, 29);
            const n5v = netFor(netlist, comp.id, 19);
            const n3v3 = netFor(netlist, comp.id, 18);
            const nReset = netFor(netlist, comp.id, 17);
            const nAref = netFor(netlist, comp.id, 16);
            const nD13 = netFor(netlist, comp.id, 14);

            stampConductance(ws, n, netToVar, nVin, nGnd, 5e-5);
            stampConductance(ws, n, netToVar, nUsb, nGnd, 1e-5);
            stampConductance(ws, n, netToVar, n5v, nGnd, 1e-5);
            stampConductance(ws, n, netToVar, n3v3, nGnd, 1e-5);
            stampConductance(ws, n, netToVar, nReset, n5v, 1e-4);
            stampConductance(ws, n, netToVar, nAref, nGnd, 1e-7);

            const snap = reactive?.unoSnapshots.get(comp.id);
            const vVinRel = st.vVin - st.vGnd;
            const vUsbRel = st.vUsb - st.vGnd;
            const v5vCur = st.v5v - st.vGnd;
            const v3v3Cur = st.v3v3 - st.vGnd;
            const reverseFault = v5vCur < -0.5 || vVinRel < -0.5 || vUsbRel < -0.5;
            const overvoltageFault = v5vCur > 6.0 || vVinRel > 20.0 || (vUsbRel > 6.0 && vVinRel < 6.6);

            if (v5vCur < -0.6) {
              stampConductance(ws, n, netToVar, n5v, nGnd, 0.5);
              stampCurrentSource(ws, netToVar, n5v, nGnd, -0.3);
            } else if (v5vCur > 6.2) {
              stampConductance(ws, n, netToVar, n5v, nGnd, 0.1);
              stampCurrentSource(ws, netToVar, n5v, nGnd, 0.62);
            }

            const usbMosfetOn = vVinRel < 6.6 && !reverseFault;
            const dvUsb5v = vUsbRel - v5vCur;
            if (usbMosfetOn) {
              const gNom = 5.0;
              const iMag = Math.abs(dvUsb5v * gNom);
              const gUsbPath = iMag > 0.5 ? Math.min(gNom, 0.5 / Math.max(Math.abs(dvUsb5v), 0.1)) : gNom;
              stampConductance(ws, n, netToVar, nUsb, n5v, gUsbPath);
            } else if (dvUsb5v > 0.7 && !reverseFault) {
              stampConductance(ws, n, netToVar, nUsb, n5v, 2.0);
              stampCurrentSource(ws, netToVar, nUsb, n5v, 1.4);
            } else {
              stampConductance(ws, n, netToVar, nUsb, n5v, G_LEAK_DIODE);
            }

            const vinValid = vVinRel >= 2.2 && vVinRel <= 20.0 && !reverseFault;
            const vLdoTarget = Math.min(5.0, Math.max(0.0, vVinRel - 1.1));
            const iQLdo = vVinRel > 1.2 ? 0.005 * Math.min(1.0, Math.max(0.0, vVinRel - 1.2)) : 0;
            if (vinValid && vLdoTarget > v5vCur - 0.02) {
              const gLdo = Math.min(12.5, 0.8 / Math.max(Math.abs(vLdoTarget - v5vCur), 1e-3));
              const iLdoEst = Math.min(0.8, Math.max(0, (vLdoTarget - v5vCur) * gLdo));
              stampConductance(ws, n, netToVar, n5v, nGnd, gLdo);
              stampCurrentSource(ws, netToVar, n5v, nGnd, gLdo * vLdoTarget);
              stampConductance(ws, n, netToVar, nVin, nGnd, (iLdoEst + iQLdo) / Math.max(vVinRel, 1.0));
            } else if (iQLdo > 0) {
              stampConductance(ws, n, netToVar, nVin, nGnd, iQLdo / Math.max(vVinRel, 1.0));
            }

            const v5vEff = Math.max(0, v5vCur);
            if (v5vEff >= 2.4 && v5vCur <= 6.0 && !reverseFault) {
              const v3v3Target = Math.min(3.3, Math.max(0, v5vEff - 0.15));
              const g3v3 = Math.min(10.0, 0.15 / Math.max(Math.abs(v3v3Target - v3v3Cur), 1e-3));
              const i3v3Est = Math.min(0.15, Math.max(0, (v3v3Target - v3v3Cur) * g3v3));
              stampConductance(ws, n, netToVar, n3v3, nGnd, g3v3);
              stampCurrentSource(ws, netToVar, n3v3, nGnd, g3v3 * v3v3Target);
              stampConductance(ws, n, netToVar, n5v, nGnd, (i3v3Est + 0.0001) / Math.max(v5vEff, 1.0));
            }

            const resetLow = st.vReset - st.vGnd < Math.max(0.7, 0.3 * v5vEff);
            const inReset = resetLow || v5vEff < UNO_BOD_VOLTS || overvoltageFault || reverseFault;
            const iCore = reverseFault || v5vEff < 1.8 ? 0 : inReset ? 0.002 : 0.015;
            if (iCore > 0) stampConductance(ws, n, netToVar, n5v, nGnd, iCore / Math.max(v5vEff, 1.0));
            if (v5vCur > 1.8) {
              stampConductance(ws, n, netToVar, n5v, nGnd, 1e-3);
              stampCurrentSource(ws, netToVar, n5v, nGnd, 1e-3 * 1.8);
            }
            if (st.vD13 - st.vGnd > 1.8) {
              stampConductance(ws, n, netToVar, nD13, nGnd, 1e-3);
              stampCurrentSource(ws, netToVar, nD13, nGnd, 1e-3 * 1.8);
            } else {
              stampConductance(ws, n, netToVar, nD13, nGnd, G_LEAK_DIODE);
            }

            for (let pinIdx = 0; pinIdx < UNO_DIGITAL_PIN_COUNT; pinIdx++) {
              const nPin = netFor(netlist, comp.id, unoPinId(pinIdx));
              if (inReset || v5vEff < UNO_BOD_VOLTS || !snap?.activeFirmware) {
                stampConductance(ws, n, netToVar, nPin, nGnd, G_LEAK_DIODE);
                continue;
              }
              const drv = snap.drivers[pinIdx];
              const pwm = snap.pwmDuties[pinIdx];
              if (drv.kind === 'HighZ') {
                stampConductance(ws, n, netToVar, nPin, nGnd, G_LEAK_DIODE);
              } else if (drv.kind === 'PushPull') {
                const g = 1 / Math.max(drv.rOutOhms, 1.0);
                const vDrv = pwm !== null ? Math.min(v5vEff, Math.max(0, pwm * v5vEff)) : drv.targetVolts > 0.1 ? v5vEff : 0;
                stampConductance(ws, n, netToVar, nPin, nGnd, g);
                stampCurrentSource(ws, netToVar, nPin, nGnd, g * vDrv);
              } else if (drv.kind === 'PullUp') {
                const g = 1 / Math.max(drv.rPullOhms, 1.0);
                stampConductance(ws, n, netToVar, nPin, nGnd, g);
                stampCurrentSource(ws, netToVar, nPin, nGnd, g * v5vEff);
              } else if (drv.kind === 'PullDown') {
                stampConductance(ws, n, netToVar, nPin, nGnd, 1 / Math.max(drv.rPullOhms, 1.0));
              }
            }
            break;
          }
        }
      }

      solveLinearSystem(n, ws);

      if (!hasNonlinear) {
        converged = true;
        break;
      }

      let maxDelta = 0;
      for (let i = 0; i < n; i++) {
        maxDelta = Math.max(maxDelta, Math.abs(ws.x[i] - prevX[i]));
        prevX[i] = ws.x[i];
      }

      let maxVdDelta = 0;
      let stateChanged = false;
      for (const comp of topology.components) {
        if (comp.damaged) continue;
        const def = ComponentCatalog.byId(comp.defId);
        if (!def) continue;
        const m = def.electrical.model;
        if (m.kind === 'Diode' || m.kind === 'SchottkyDiode' || m.kind === 'ZenerDiode' || m.kind === 'Led') {
          const va = voltageOf(netFor(netlist, comp.id, 1), netToVar, ws.x);
          const vb = voltageOf(netFor(netlist, comp.id, 2), netToVar, ws.x);
          const vNew = va - vb;
          const vOld = diodeVd.get(comp.id)!;
          const vFwd = paramOf(comp, 'v_fwd', m.kind === 'SchottkyDiode' ? 0.45 : 0.7);
          const nId = Math.min(4.5, Math.max(1.0, vFwd / 0.7));
          const vLim = pnjlim(vNew, vOld, nId * diodeThermalVoltageV(comp.tempC));
          maxVdDelta = Math.max(maxVdDelta, Math.abs(vNew - vOld));
          diodeVd.set(comp.id, vLim);
        } else if (m.kind === 'Bjt') {
          const variant = getComponentVariant(comp.defId, comp.variantIndex);
          const isDarlington = variant?.transistorSpec?.isDarlington ?? false;
          const sign = m.isNpn ? 1 : -1;
          const vb = voltageOf(netFor(netlist, comp.id, 1), netToVar, ws.x);
          const vc = voltageOf(netFor(netlist, comp.id, 2), netToVar, ws.x);
          const ve = voltageOf(netFor(netlist, comp.id, 3), netToVar, ws.x);
          const vbeNew = sign * (vb - ve);
          const vbcNew = sign * (vb - vc);
          const vbeOld = bjtVbe.get(comp.id)!;
          const vbcOld = bjtVbc.get(comp.id)!;
          const vt = diodeThermalVoltageV(comp.tempC);
          const nId = isDarlington ? 2.0 : 1.0;
          maxVdDelta = Math.max(maxVdDelta, Math.abs(vbeNew - vbeOld), Math.abs(vbcNew - vbcOld));
          bjtVbe.set(comp.id, pnjlim(vbeNew, vbeOld, nId * vt));
          bjtVbc.set(comp.id, pnjlim(vbcNew, vbcOld, vt));
        } else if (m.kind === 'Mosfet') {
          const sign = m.isNChannel ? 1 : -1;
          const vg = voltageOf(netFor(netlist, comp.id, 1), netToVar, ws.x);
          const vd = voltageOf(netFor(netlist, comp.id, 2), netToVar, ws.x);
          const vs = voltageOf(netFor(netlist, comp.id, 3), netToVar, ws.x);
          const vgsNew = sign * (vg - vs);
          const vdsNew = sign * (vd - vs);
          const vgsOld = mosVgs.get(comp.id)!;
          const vdsOld = mosVds.get(comp.id)!;
          maxVdDelta = Math.max(maxVdDelta, Math.abs(vgsNew - vgsOld), Math.abs(vdsNew - vdsOld));
          mosVgs.set(comp.id, vgsOld + Math.min(1.5, Math.max(-1.5, vgsNew - vgsOld)));
          const vt = diodeThermalVoltageV(comp.tempC);
          const vBdLimited = -pnjlim(-vdsNew, -vdsOld, vt);
          mosVds.set(comp.id, vdsOld + Math.min(2.5, Math.max(-2.5, vBdLimited - vdsOld)));
        } else if (m.kind === 'OpAmp') {
          const gain = Math.min(1e6, Math.max(10, paramOf(comp, 'gain', 100_000)));
          const nVp = netFor(netlist, comp.id, 3);
          const nVm = netFor(netlist, comp.id, 4);
          const vVpS = voltageOf(nVp, netToVar, ws.x);
          const vVmS = voltageOf(nVm, netToVar, ws.x);
          const vInpS = voltageOf(netFor(netlist, comp.id, 1), netToVar, ws.x);
          const vInnS = voltageOf(netFor(netlist, comp.id, 2), netToVar, ws.x);
          const vOutS = voltageOf(netFor(netlist, comp.id, 5), netToVar, ws.x);
          const oldV = activePrevV.get(comp.id)!;
          maxVdDelta = Math.max(maxVdDelta, Math.abs(vOutS - oldV));
          activePrevV.set(comp.id, vOutS);

          const railsNow = nVp !== null && nVm !== null && vVpS - vVmS >= 1.0;
          const wasReady = opampRailsReady.get(comp.id) ?? false;
          opampRailsReady.set(comp.id, railsNow);
          const curReg = opampRegion.get(comp.id) ?? 'Linear';
          if (!railsNow) {
            if (wasReady || curReg !== 'Linear') {
              opampRegion.set(comp.id, 'Linear');
              stateChanged = true;
            }
          } else if (!wasReady) {
            opampRegion.set(comp.id, 'Linear');
            stateChanged = true;
          } else {
            const vMidS = 0.5 * (vVpS + vVmS);
            const vHiS = vVpS - 0.05;
            const vLoS = vVmS + 0.05;
            const vUncS = vMidS + gain * (vInpS - vInnS);
            let nextReg: OpAmpRegion = curReg;
            if (curReg === 'Linear') {
              if (vUncS > vHiS + 1e-4) nextReg = 'SatHigh';
              else if (vUncS < vLoS - 1e-4) nextReg = 'SatLow';
            } else if (curReg === 'SatHigh') {
              if (vUncS < vHiS - 0.05) nextReg = 'Linear';
            } else if (vUncS > vLoS + 0.05) {
              nextReg = 'Linear';
            }
            if (nextReg !== curReg) {
              opampRegion.set(comp.id, nextReg);
              stateChanged = true;
            }
          }
        } else if (m.kind === 'DigitalGate' || m.kind === 'Timer555') {
          const outPin = m.kind === 'DigitalGate' && m.gate === GateKind.Not ? 2 : 3;
          const vOut = voltageOf(netFor(netlist, comp.id, outPin), netToVar, ws.x);
          const old = activePrevV.get(comp.id)!;
          maxVdDelta = Math.max(maxVdDelta, Math.abs(vOut - old));
          activePrevV.set(comp.id, vOut);
        } else if (m.kind === 'VoltageRegulator') {
          const profile = regulatorSolverProfile(m.model);
          const [nIn, nRef, nOut] = regulatorPinNets(netlist, comp.id, m.model);
          const vinNew = voltageOf(nIn, netToVar, ws.x);
          const vrefNew = voltageOf(nRef, netToVar, ws.x);
          const voutNew = voltageOf(nOut, netToVar, ws.x);
          const [vinOld, vrefOld, voutOld] = regPinV.get(comp.id)!;
          const dVin = vinNew - vinOld;
          const dVref = vrefNew - vrefOld;
          const dVout = voutNew - voutOld;
          const vinLim = vinOld + Math.min(25, Math.max(-25, dVin));
          const maxDv = Math.max(Math.abs(dVref), Math.abs(dVout));
          let alpha = maxDv > 2.5 ? 2.5 / maxDv : 1.0;

          const eOld = voutOld - (vrefOld + profile.vRegNom);
          const eNext = voutOld + alpha * dVout - (vrefOld + alpha * dVref + profile.vRegNom);
          if ((eOld < -0.008 && eNext > -0.001) || (eOld > 0.002 && eNext < -0.008)) {
            const denom = dVout - dVref;
            if (Math.abs(denom) > 1e-6) {
              const aReg = (-0.003 - eOld) / denom;
              if (aReg > 0 && aReg < alpha) alpha = Math.max(1e-7, aReg);
            }
          }
          maxVdDelta = Math.max(maxVdDelta, Math.abs(dVin), Math.abs(dVref), Math.abs(dVout));
          regPinV.set(comp.id, [vinLim, vrefOld + alpha * dVref, voutOld + alpha * dVout]);
        } else if (m.kind === 'SwitchingRegulator') {
          const profile = buckSolverProfile(m.model);
          const stage = buckStageCache.get(comp.id)!;
          const old = buckIter.get(comp.id)!;
          const vInNew = voltageOf(netFor(netlist, comp.id, 1), netToVar, ws.x);
          const vSwNew = voltageOf(netFor(netlist, comp.id, 2), netToVar, ws.x);
          const vGndNew = voltageOf(netFor(netlist, comp.id, 3), netToVar, ws.x);
          const vFbNew = voltageOf(netFor(netlist, comp.id, 4), netToVar, ws.x);
          const vOnoffNew = voltageOf(netFor(netlist, comp.id, 5), netToVar, ws.x);
          const vOutNew = voltageOf(stage.nVout, netToVar, ws.x);
          const iLRaw = stage.indCompId !== null ? (ws.x[branchLookup.get(stage.indCompId)!] ?? 0) * stage.indSignSwToOut : 0;
          const dIl = iLRaw - old.iL;
          const vSup = vInNew - vGndNew;
          const vSat = profile.vSatKneeV + profile.rSwOnOhms * Math.max(0, iLRaw);
          const vD = stage.diodeVf + stage.diodeRs * Math.max(0, iLRaw);
          const vSwMax = profile.dMax * Math.max(0.1, vSup - vSat) - (1 - profile.dMax) * vD;
          const vSwMin = -vD;
          const vSwBaseNew = Math.min(Math.max(vSwMin, vSwMax), Math.max(vSwMin, vSwNew - vGndNew));
          const dSwb = vSwBaseNew - old.vSwBase;
          maxVdDelta = Math.max(maxVdDelta, Math.abs(vInNew - old.vIn), Math.abs(vSwNew - old.vSw), Math.abs(dIl), Math.abs(dSwb));
          buckIter.set(comp.id, {
            vIn: old.vIn + 0.7 * (vInNew - old.vIn),
            vSw: old.vSw + 0.7 * (vSwNew - old.vSw),
            vGnd: old.vGnd + 0.7 * (vGndNew - old.vGnd),
            vFb: old.vFb + 0.7 * (vFbNew - old.vFb),
            vOnoff: old.vOnoff + 0.7 * (vOnoffNew - old.vOnoff),
            vOut: old.vOut + 0.7 * (vOutNew - old.vOut),
            iL: old.iL + 0.55 * dIl,
            vSwBase: old.vSwBase + 0.55 * dSwb,
          });
        } else if (m.kind === 'ArduinoUnoR3') {
          const old = unoIter.get(comp.id)!;
          const nGnd = netFor(netlist, comp.id, 20) ?? netFor(netlist, comp.id, 15) ?? netFor(netlist, comp.id, 21);
          const vGndNew = voltageOf(nGnd, netToVar, ws.x);
          const vVinNew = voltageOf(netFor(netlist, comp.id, 22), netToVar, ws.x);
          const vUsbNew = voltageOf(netFor(netlist, comp.id, 29), netToVar, ws.x);
          const v5vNew = voltageOf(netFor(netlist, comp.id, 19), netToVar, ws.x);
          const v3v3New = voltageOf(netFor(netlist, comp.id, 18), netToVar, ws.x);
          const vResetNew = voltageOf(netFor(netlist, comp.id, 17), netToVar, ws.x);
          const vD13New = voltageOf(netFor(netlist, comp.id, 14), netToVar, ws.x);
          maxVdDelta = Math.max(
            maxVdDelta,
            Math.abs(vGndNew - old.vGnd),
            Math.abs(vVinNew - old.vVin),
            Math.abs(vUsbNew - old.vUsb),
            Math.abs(v5vNew - old.v5v),
            Math.abs(v3v3New - old.v3v3),
            Math.abs(vResetNew - old.vReset),
            Math.abs(vD13New - old.vD13)
          );
          unoIter.set(comp.id, {
            vGnd: old.vGnd + 0.75 * (vGndNew - old.vGnd),
            vVin: old.vVin + 0.75 * (vVinNew - old.vVin),
            vUsb: old.vUsb + 0.75 * (vUsbNew - old.vUsb),
            v5v: old.v5v + 0.75 * (v5vNew - old.v5v),
            v3v3: old.v3v3 + 0.75 * (v3v3New - old.v3v3),
            vReset: old.vReset + 0.75 * (vResetNew - old.vReset),
            vD13: old.vD13 + 0.75 * (vD13New - old.vD13),
          });
        }
      }

      if (!stateChanged && maxDelta < 1e-6 && maxVdDelta < 1e-5) {
        converged = true;
        break;
      }
    }

    let ccChanged = false;
    for (const comp of topology.components) {
      if (comp.damaged) continue;
      const def = ComponentCatalog.byId(comp.defId);
      if (!def) continue;
      const enabled =
        def.electrical.model.kind === 'DcVoltageSource' ||
        (def.electrical.model.kind === 'BenchPowerSupply' && paramOf(comp, 'enabled', 1) >= 0.5);
      if (!enabled) continue;
      const bIdx = branchLookup.get(comp.id);
      if (bIdx === undefined) continue;
      const vSet = paramOf(comp, 'voltage', 5.0);
      const iLim = Math.max(paramOf(comp, 'i_limit', 1.0), 1e-3);
      const iDeliv = -ws.x[bIdx];
      const wasCc = ccLimited.get(comp.id) ?? false;
      if (!wasCc && iDeliv > iLim + 1e-4) {
        ccLimited.set(comp.id, true);
        ccChanged = true;
      } else if (wasCc) {
        const vp = voltageOf(netFor(netlist, comp.id, 2), netToVar, ws.x);
        const vn = voltageOf(netFor(netlist, comp.id, 1), netToVar, ws.x);
        if (vp - vn > vSet + 1e-3) {
          ccLimited.set(comp.id, false);
          ccChanged = true;
        }
      }
    }
    if (!ccChanged) break;
  }

  const nodeVoltages = new Map<NetId, number>();
  for (const refNid of refNets) nodeVoltages.set(refNid, 0.0);
  for (let i = 0; i < nonRefNets.length; i++) nodeVoltages.set(nonRefNets[i], ws.x[i]);

  const vNet = (nid: NetId | null) => (nid !== null ? nodeVoltages.get(nid) ?? 0.0 : 0.0);
  const componentReadings = new Map<ComponentId, ComponentDcReading>();
  const timer555NextQ = new Map<ComponentId, boolean>();
  const unoTelemetry = new Map<ComponentId, UnoSolveReadback>();
  const transformerTelemetry = new Map<ComponentId, TransformerSolveInfo>();
  let totalPowerWatts = 0;

  for (const comp of topology.components) {
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) continue;
    const v1 = vNet(netFor(netlist, comp.id, 1));
    const v2 = vNet(netFor(netlist, comp.id, 2));

    if (comp.damaged) {
      componentReadings.set(comp.id, {
        voltageDrop: v1 - v2,
        currentAmps: 0,
        powerWatts: 0,
        ledBrightness: 0,
        overCurrentLimit: true,
        currentLimited: false,
        motorSpeed: 0,
        motorRpm: 0,
        logicHigh: false,
        regStatus: null,
      });
      continue;
    }

    const m = def.electrical.model;
    let reading: ComponentDcReading = {
      voltageDrop: v1 - v2,
      currentAmps: 0,
      powerWatts: 0,
      ledBrightness: 0,
      overCurrentLimit: false,
      currentLimited: false,
      motorSpeed: 0,
      motorRpm: 0,
      logicHigh: false,
      regStatus: null,
    };

    switch (m.kind) {
      case 'Resistor': {
        const r = effectiveResistanceAtTemp(Math.max(paramOf(comp, 'resistance', 1000), 1e-6), comp.tempC, def.datasheet.thermal?.tcrPpmPerC ?? null);
        const dv = v1 - v2;
        const i = dv / r;
        const p = dv * i;
        totalPowerWatts += p;
        reading = { ...reading, voltageDrop: dv, currentAmps: i, powerWatts: p, overCurrentLimit: p > paramOf(comp, 'power_rating', 0.25) };
        break;
      }
      case 'SensorActuator': {
        if (m.transducer === TransducerKind.Photoresistor) {
          const light = Math.min(100, Math.max(0, reactive?.optical?.ldrEffectivePct.get(comp.id) ?? paramOf(comp, 'illumination', 60)));
          const r = 250 + Math.pow(1 - light / 100, 2) * 100_000;
          const dv = v1 - v2;
          const i = dv / r;
          const p = dv * i;
          totalPowerWatts += p;
          reading = { ...reading, voltageDrop: dv, currentAmps: i, powerWatts: p, extraMeta: `${light.toFixed(0)}% lux (${r >= 1000 ? `${(r / 1000).toFixed(1)} kOhm` : `${r.toFixed(0)} Ohm`})` };
        } else if (m.transducer === TransducerKind.PirMotion) {
          const v3 = vNet(netFor(netlist, comp.id, 3));
          const vOut = v2 - v3;
          const vVcc = v1 - v3;
          const triggered = reactive?.optical?.pirStates.get(comp.id)?.triggered ?? paramOf(comp, 'motion_target', 0) >= 0.5;
          const iLoad = vOut / 100;
          const p = Math.max(0, vVcc * 50e-6 + Math.abs(vOut * iLoad) * 0.1);
          reading = {
            ...reading,
            voltageDrop: vVcc,
            currentAmps: 50e-6 + Math.abs(iLoad),
            powerWatts: p,
            logicHigh: vVcc >= 4.2 && triggered,
            overCurrentLimit: vVcc > 20 || vVcc < -0.5,
            extraMeta: triggered ? 'MOTION DETECTED (OUT=3.3V)' : 'IDLE (OUT=0V)',
          };
        } else if (m.transducer === TransducerKind.OpticalMotion) {
          const vAo = vNet(netFor(netlist, comp.id, 3));
          const vGnd = vNet(netFor(netlist, comp.id, 4));
          const vVcc = v1 - vGnd;
          const optState = reactive?.optical?.opticalMotionStates.get(comp.id);
          const refl = optState ? optState.reflectancePct : paramOf(comp, 'manual_target', 0) >= 0.5 ? 92 : 4;
          const doHigh = optState ? optState.doHigh : refl >= paramOf(comp, 'threshold_pct', 40);
          reading = {
            ...reading,
            voltageDrop: vVcc,
            currentAmps: vVcc >= 3.0 ? 0.018 : 0,
            powerWatts: vVcc >= 3.0 ? vVcc * 0.018 : 0,
            logicHigh: vVcc >= 3.0 && doHigh,
            overCurrentLimit: vVcc > 5.8 || vVcc < -0.5,
            extraMeta: `Refl ${refl.toFixed(0)}% | AO ${(vAo - vGnd).toFixed(2)}V | DO ${doHigh ? 'HIGH' : 'LOW'}`,
          };
        }
        break;
      }
      case 'Potentiometer': {
        const total = Math.max(paramOf(comp, 'resistance', 10_000), 1e-3);
        const ratio = Math.min(0.999, Math.max(0.001, paramOf(comp, 'wiper', 50) / 100));
        const v3 = vNet(netFor(netlist, comp.id, 3));
        const i1 = (v1 - v2) / Math.max(total * ratio, 1e-4);
        const i2 = (v2 - v3) / Math.max(total * (1 - ratio), 1e-4);
        const p = (v1 - v2) * i1 + (v2 - v3) * i2;
        totalPowerWatts += p;
        reading = { ...reading, voltageDrop: v1 - v3, currentAmps: i1, powerWatts: p };
        break;
      }
      case 'Switch': {
        const closed = paramOf(comp, 'closed', 0) >= 0.5;
        const r = closed ? Math.max(paramOf(comp, 'r_on', 0.01), 1e-6) : R_SWITCH_OPEN;
        const dv = v1 - v2;
        const i = dv / r;
        reading = { ...reading, voltageDrop: dv, currentAmps: i, powerWatts: dv * i, logicHigh: closed && Math.abs(i) > 1e-5 };
        break;
      }
      case 'SpdtSwitch': {
        const toNo = paramOf(comp, 'position', 0) >= 0.5;
        const v3 = vNet(netFor(netlist, comp.id, 3));
        const dv = toNo ? v1 - v3 : v1 - v2;
        const i = dv / 0.01;
        reading = { ...reading, voltageDrop: dv, currentAmps: i, powerWatts: dv * i, logicHigh: Math.abs(i) > 1e-5 };
        break;
      }
      case 'Voltmeter':
      case 'Multimeter':
      case 'OscilloscopeProbe': {
        const dv = v2 - v1;
        reading = { ...reading, voltageDrop: dv, currentAmps: dv / R_VOLTMETER, logicHigh: Math.abs(dv) > 0.05 };
        break;
      }
      case 'Battery': {
        const bIdx = branchLookup.get(comp.id)!;
        const iDeliv = -ws.x[bIdx];
        const dv = v2 - v1;
        reading = { ...reading, voltageDrop: dv, currentAmps: iDeliv, powerWatts: dv * iDeliv, overCurrentLimit: Math.abs(iDeliv) > paramOf(comp, 'i_limit', 0.5), logicHigh: Math.abs(iDeliv) > 1e-5 };
        break;
      }
      case 'DcVoltageSource': {
        const bIdx = branchLookup.get(comp.id)!;
        const iDeliv = -ws.x[bIdx];
        const dv = v2 - v1;
        const limited = ccLimited.get(comp.id) ?? false;
        reading = { ...reading, voltageDrop: dv, currentAmps: iDeliv, powerWatts: dv * iDeliv, currentLimited: limited, overCurrentLimit: limited || Math.abs(iDeliv) > paramOf(comp, 'i_limit', 2.0) + 1e-4, logicHigh: true };
        break;
      }
      case 'BenchPowerSupply': {
        const enabled = paramOf(comp, 'enabled', 1) >= 0.5;
        if (enabled) {
          const bIdx = branchLookup.get(comp.id)!;
          const iDeliv = -ws.x[bIdx];
          const dv = v2 - v1;
          const limited = ccLimited.get(comp.id) ?? false;
          reading = { ...reading, voltageDrop: dv, currentAmps: iDeliv, powerWatts: dv * iDeliv, currentLimited: limited, overCurrentLimit: limited || Math.abs(iDeliv) > paramOf(comp, 'i_limit', 1.0) + 1e-4, logicHigh: true };
        }
        break;
      }
      case 'AcVoltageSource': {
        const bIdx = branchLookup.get(comp.id)!;
        const iDeliv = -ws.x[bIdx];
        const dv = v2 - v1;
        reading = { ...reading, voltageDrop: dv, currentAmps: iDeliv, powerWatts: dv * iDeliv, logicHigh: Math.abs(dv) > 0.05 };
        break;
      }
      case 'Ammeter': {
        const bIdx = branchLookup.get(comp.id)!;
        const iThru = -ws.x[bIdx];
        reading = { ...reading, voltageDrop: v2 - v1, currentAmps: iThru, powerWatts: Math.abs((v2 - v1) * iThru), logicHigh: Math.abs(iThru) > 1e-5 };
        break;
      }
      case 'Transformer': {
        const bIdx = branchLookup.get(comp.id)!;
        const vIntIdx = xfmrPriIntNode.get(comp.id)!;
        const vPriInt = ws.x[vIntIdx] ?? 0;
        const v3 = vNet(netFor(netlist, comp.id, 3));
        const v4 = vNet(netFor(netlist, comp.id, 4));
        const vSec = v3 - v4;
        const iSec = ws.x[bIdx] ?? 0;
        const rPri = Math.max(0.01, paramOf(comp, 'r_primary', 1.0));
        const rSec = Math.max(0.01, paramOf(comp, 'r_secondary', 0.2));
        const maxVa = Math.max(1.0, paramOf(comp, 'max_va', 15.0));
        const vPriCoil = vPriInt - v2;
        const iPriCoil = (v1 - vPriInt) / rPri;
        const xStamp = reactive?.xfmrStamps.get(comp.id);
        const iMagNext = xStamp ? xStamp.gMag * vPriCoil + xStamp.iMagHist : 4.0 * vPriCoil;
        const apparentVa = Math.abs(vSec * iSec);
        const copperLoss = iPriCoil * iPriCoil * rPri + iSec * iSec * rSec;
        const coreLoss = apparentVa * 0.02;
        const pTotal = copperLoss + coreLoss;
        totalPowerWatts += pTotal;
        const coreSaturated = apparentVa > maxVa || Math.abs(iMagNext) > 2.5;
        transformerTelemetry.set(comp.id, { vPriCoil, iPriCoil, iMagNext, vSec, iSec, apparentVa, coreSaturated });
        reading = {
          ...reading,
          voltageDrop: vSec,
          currentAmps: iSec,
          powerWatts: pTotal,
          overCurrentLimit: apparentVa > maxVa,
          logicHigh: Math.abs(v1 - v2) > 0.2 || Math.abs(vSec) > 0.1,
          extraMeta: `Vpri=${(v1 - v2).toFixed(1)}V | Vsec=${vSec.toFixed(1)}V | ${apparentVa.toFixed(2)} VA`,
        };
        break;
      }
      case 'Diode':
      case 'SchottkyDiode': {
        const isSch = m.kind === 'SchottkyDiode';
        const vd = v1 - v2;
        const vFwd = effectiveVfAtTemp(Math.min(2.5, Math.max(0.15, paramOf(comp, 'v_fwd', isSch ? 0.45 : 0.7))), comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? null);
        const rS = Math.max(paramOf(comp, 'r_series', isSch ? 0.04 : 0.25), isSch ? 0.005 : 0.05);
        const i = evalDiodeCurrent(vd, vFwd, isSch ? 1.0 : 0.01, rS, null, diodeThermalVoltageV(comp.tempC));
        const p = Math.max(0, vd * i);
        totalPowerWatts += p;
        reading = { ...reading, voltageDrop: vd, currentAmps: i, powerWatts: p, overCurrentLimit: isSch ? i > 3.0 || vd < -40 : i > 0.3 || vd < -75, logicHigh: i > 1e-4 };
        break;
      }
      case 'Led': {
        const vd = v1 - v2;
        const vFwd = effectiveVfAtTemp(Math.min(5.0, Math.max(1.2, paramOf(comp, 'v_fwd', 2.0))), comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? null);
        const iNom = Math.min(0.5, Math.max(0.001, paramOf(comp, 'i_nom', 0.02)));
        const i = evalDiodeCurrent(vd, vFwd, iNom, 2.0, null, diodeThermalVoltageV(comp.tempC));
        const p = Math.max(0, vd * i);
        totalPowerWatts += p;
        const brightness = i > 1e-4 ? Math.min(1.5, Math.max(0.05, i / iNom)) : 0;
        reading = { ...reading, voltageDrop: vd, currentAmps: i, powerWatts: p, ledBrightness: brightness, overCurrentLimit: i > iNom * 1.5 || vd < -5.0, logicHigh: brightness > 0.05 };
        break;
      }
      case 'ZenerDiode': {
        const vd = v1 - v2;
        const vZ = Math.min(100, Math.max(1.5, paramOf(comp, 'v_zener', 5.1)));
        const rS = Math.max(0.1, paramOf(comp, 'r_series', 5.0));
        const vFwd = effectiveVfAtTemp(0.7, comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? null);
        const i = evalDiodeCurrent(vd, vFwd, 0.01, rS, vZ, diodeThermalVoltageV(comp.tempC));
        const p = Math.max(0, vd * i);
        totalPowerWatts += p;
        reading = { ...reading, voltageDrop: vd, currentAmps: i, powerWatts: p, logicHigh: Math.abs(i) > 1e-4 };
        break;
      }
      case 'Bjt': {
        const variant = getComponentVariant(comp.defId, comp.variantIndex);
        const spec = variant?.transistorSpec;
        const isDarlington = spec?.isDarlington ?? false;
        const sign = m.isNpn ? 1 : -1;
        const v3 = vNet(netFor(netlist, comp.id, 3));
        const vBeSigned = sign * (v1 - v3);
        const vBcSigned = sign * (v1 - v2);
        const vCe = v2 - v3;
        const vBeNomBase = spec?.vbeOnTypV ?? 0.68;
        const vBeTempco = isDarlington ? -0.0038 : (def.datasheet.thermal?.vfTempcoVPerC ?? -0.002);
        const vBeNom = effectiveVfAtTemp(vBeNomBase, comp.tempC, vBeTempco);
        const vBcNom = effectiveVfAtTemp(isDarlington ? 0.28 : 0.56, comp.tempC, def.datasheet.thermal?.vfTempcoVPerC ?? -0.002);
        const iNomF = isDarlington ? 0.05 : 1e-3;
        const iNomR = isDarlington ? 0.05 : 1e-3;
        const rBeSeries = isDarlington ? 0.12 : 0.25;
        const rBcSeries = isDarlington ? 0.02 : 0.04;
        const vt = diodeThermalVoltageV(comp.tempC);

        const iF = evalDiodeCurrent(vBeSigned, vBeNom, iNomF, rBeSeries, null, vt);
        const iR = evalDiodeCurrent(vBcSigned, vBcNom, iNomR, rBcSeries, null, vt);
        const betaNom = Math.min(10_000, Math.max(10, paramOf(comp, 'beta', spec?.hfeTyp ?? 150)));
        const betaEff = effectiveBjtBeta(
          betaNom,
          Math.max(1e-6, iF),
          spec?.hfeTestIcA ?? 0.01,
          spec?.icMaxA ?? 0.6,
          comp.tempC
        );
        const alphaF = betaEff / (betaEff + 1.0);
        const alphaR = 0.5;
        const iShunt = spec?.rBeShuntOhms && spec.rBeShuntOhms > 0 ? (v1 - v3) / spec.rBeShuntOhms : 0.0;
        const iB = sign * ((1 - alphaF) * iF + (1 - alphaR) * iR) + iShunt;
        const iC = sign * (alphaF * iF - iR);
        const p = Math.max(0, vCe * iC + (v1 - v3) * iB);
        totalPowerWatts += p;

        const vceMag = Math.abs(vCe);
        const icMag = Math.abs(iC);
        const ibMag = Math.abs(iB);
        const vceoMax = spec?.vceoMaxV ?? 40;
        const vcboMax = spec?.vcboMaxV ?? vceoMax;
        const veboMax = spec?.veboMaxV ?? 5;
        const icMax = spec?.icMaxA ?? 0.6;
        const pMax = spec?.pTotMaxW ?? 0.625;
        const region =
          icMag < 1e-5 && vBeSigned < (isDarlington ? 0.95 : 0.45)
            ? 'Cutoff'
            : vBcSigned > (isDarlington ? 0.05 : 0.2) && vceMag < (isDarlington ? 1.65 : 0.45)
            ? 'Saturation'
            : 'Active';
        const overRating =
          vceMag > vceoMax ||
          Math.abs(v2 - v1) > vcboMax ||
          -vBeSigned > veboMax ||
          icMag > icMax ||
          p > pMax;
        const effGain = ibMag > 1e-8 ? icMag / ibMag : betaEff;

        reading = {
          ...reading,
          voltageDrop: vCe,
          currentAmps: iC,
          powerWatts: p,
          overCurrentLimit: overRating,
          logicHigh: icMag > 1e-4,
          transistorState: {
            region,
            vbeOrVgs: v1 - v3,
            vceOrVds: vCe,
            ibOrIg: iB,
            icOrId: iC,
            effectiveBetaOrRds: effGain,
          },
          extraMeta: `${variant?.partNumber ?? (m.isNpn ? 'NPN' : 'PNP')} · ${region} · hFE(eff)=${effGain.toFixed(0)}`,
        };
        break;
      }
      case 'Mosfet': {
        const variant = getComponentVariant(comp.defId, comp.variantIndex);
        const spec = variant?.mosfetSpec;
        const sign = m.isNChannel ? 1 : -1;
        const v3 = vNet(netFor(netlist, comp.id, 3));
        const vTh = Math.min(12, Math.max(0.3, paramOf(comp, 'v_th', spec?.vgsThTypV ?? 2.0)));
        const rdsOn25 = Math.max(paramOf(comp, 'rds_on', spec?.rdsOnTypOhms ?? 0.08), 1e-3);
        const rdsOnT = rdsOn25 * Math.min(2.6, Math.max(0.6, 1.0 + 0.006 * (comp.tempC - 25.0)));
        const vGsTest = spec?.rdsOnTestVgsV ?? (vTh <= 2.2 ? 5.0 : 10.0);
        const bodyVf = effectiveVfAtTemp(spec?.bodyDiodeVfTypV ?? 0.9, comp.tempC, -0.002);

        const vgsCircuit = v1 - v3;
        const vdsCircuit = v2 - v3;
        const vgs = sign * vgsCircuit;
        const vds = sign * vdsCircuit;

        const ch = evalMosfetChannel(vgs, vds, vTh, rdsOnT, vGsTest);
        const iBody = evalDiodeCurrent(-vds, bodyVf, 0.01, 0.25, null, diodeThermalVoltageV(comp.tempC));
        const iDevice = ch.iDs - iBody;
        const iDrain = sign * iDevice;
        const gStamp = reactive?.mosGateStamps?.get(comp.id);
        const iGate = gStamp ? gStamp.gCiss * vgsCircuit - gStamp.iCissEq : 0.0;
        const p = Math.max(0, vdsCircuit * iDrain);
        totalPowerWatts += p;

        const vdsMax = spec?.vdsMaxV ?? 60;
        const vgsMax = spec?.vgsMaxV ?? 20;
        const idMax = spec?.idContMaxA ?? 5.0;
        const pMax = spec?.pTotMaxW ?? 2.4;
        const vgsFault = Math.abs(vgsCircuit) > vgsMax;
        const rdsEff = Math.abs(iDrain) > 1e-6 ? Math.abs(vdsCircuit / iDrain) : 1e9;
        const regionLabel = ch.region;

        reading = {
          ...reading,
          voltageDrop: vdsCircuit,
          currentAmps: iDrain,
          powerWatts: p,
          overCurrentLimit: vgsFault || Math.abs(vdsCircuit) > vdsMax || Math.abs(iDrain) > idMax || p > pMax,
          logicHigh: vgs > vTh && Math.abs(iDrain) > 1e-4,
          transistorState: {
            region: regionLabel,
            vbeOrVgs: vgsCircuit,
            vceOrVds: vdsCircuit,
            ibOrIg: iGate,
            icOrId: iDrain,
            effectiveBetaOrRds: rdsEff,
            vgsFault,
          },
          extraMeta: `${variant?.partNumber ?? (m.isNChannel ? 'N-FET' : 'P-FET')} · ${regionLabel}${vgsFault ? ' · VGS OVERVOLTAGE' : ''}`,
        };
        break;
      }
      case 'OpAmp': {
        const v3 = vNet(netFor(netlist, comp.id, 3));
        const v4 = vNet(netFor(netlist, comp.id, 4));
        const vOut = vNet(netFor(netlist, comp.id, 5));
        reading = { ...reading, voltageDrop: vOut, logicHigh: netFor(netlist, comp.id, 3) !== null && netFor(netlist, comp.id, 4) !== null && v3 - v4 >= 1.0 };
        break;
      }
      case 'DigitalGate': {
        const vOut = vNet(netFor(netlist, comp.id, m.gate === GateKind.Not ? 2 : 3));
        reading = { ...reading, voltageDrop: vOut, logicHigh: vOut >= 2.5 };
        break;
      }
      case 'Timer555': {
        const vGnd = v1;
        const vTrig = v2;
        const vOut = vNet(netFor(netlist, comp.id, 3));
        const vRst = vNet(netFor(netlist, comp.id, 4));
        const vCtrl = vNet(netFor(netlist, comp.id, 5));
        const vThresh = vNet(netFor(netlist, comp.id, 6));
        const vVcc = vNet(netFor(netlist, comp.id, 8));
        const powered = vVcc - vGnd >= 2.7;
        const qNext = powered ? eval555Latch(reactive?.timer555Q.get(comp.id) ?? false, vGnd, vCtrl, vTrig, vThresh, vRst) : false;
        timer555NextQ.set(comp.id, qNext);
        reading = { ...reading, voltageDrop: vOut - vGnd, logicHigh: powered && qNext };
        break;
      }
      case 'Capacitor': {
        const dv = v1 - v2;
        const stamp = reactive?.capStamps.get(comp.id);
        const i = stamp ? stamp.gEq * dv - stamp.iEq : 0;
        const rEsr = stamp ? stamp.rEsr : 0;
        const pEsr = i * i * rEsr;
        totalPowerWatts += pEsr;
        const vMax = paramOf(comp, 'v_rating', 25.0);
        reading = { ...reading, voltageDrop: dv, currentAmps: i, powerWatts: pEsr, overCurrentLimit: (m.polarized && dv < -0.5) || Math.abs(dv) > vMax };
        break;
      }
      case 'Inductor': {
        const bIdx = branchLookup.get(comp.id)!;
        const i = ws.x[bIdx];
        const pWind = i * i * Math.max(paramOf(comp, 'r_winding', 0.5), 1e-4);
        totalPowerWatts += pWind;
        reading = { ...reading, voltageDrop: v1 - v2, currentAmps: i, powerWatts: pWind };
        break;
      }
      case 'DcMotor': {
        const bIdx = branchLookup.get(comp.id)!;
        const i = ws.x[bIdx];
        const dv = v1 - v2;
        const vNom = Math.max(paramOf(comp, 'v_nominal', 6.0), 0.5);
        const rpmNom = Math.max(paramOf(comp, 'rpm_nominal', 6000.0), 1.0);
        const speed = Math.abs(i) > 1e-3 && Math.abs(dv) > 0.15 ? Math.min(1.5, Math.max(-1.5, dv / vNom)) : 0;
        const motorRpm = speed * rpmNom;
        const p = Math.abs(dv * i);
        totalPowerWatts += p;
        reading = { ...reading, voltageDrop: dv, currentAmps: i, powerWatts: p, motorSpeed: speed, motorRpm, overCurrentLimit: p > 12.0, logicHigh: Math.abs(speed) > 0.05 };
        break;
      }
      case 'VoltageRegulator': {
        const profile = regulatorSolverProfile(m.model);
        const [nIn, nRef, nOut] = regulatorPinNets(netlist, comp.id, m.model);
        const vIn = vNet(nIn);
        const vRef = vNet(nRef);
        const vOut = vNet(nOut);
        const tsd = reactive?.regThermalShutdown.get(comp.id) ?? false;
        const capEval = regCapCache.get(comp.id) ?? evaluateRegulatorOutputCap(topology, netlist, comp.id, m.model, localRefNet(netlist, nOut, nRef) ?? 0);
        const vOsc = reactive && profile.outCapMandatory && !capEval.stable ? 0.35 * Math.sin(2 * Math.PI * 240 * timeSec) : 0;
        const ev = evalRegulatorPass(m.model, vIn, vRef, vOut, vOsc, tsd);
        const revI = vOut - vIn > 0.25 ? Math.max(0, evalDiodeCurrent(vOut - vIn, 0.7, 0.05, 0.5, null, diodeThermalVoltageV(comp.tempC))) : 0;
        const pTotal = Math.max(0, (ev.iPass > 0 && vIn > vOut ? (vIn - vOut) * ev.iPass : 0) + Math.max(0, vIn - vRef) * ev.iQActive + Math.max(0, vOut - vIn) * revI);
        totalPowerWatts += pTotal;
        const currentLimited = ev.branch === 'CurrentLimit';
        const floatingUnloaded = !tsd && !currentLimited && (ev.branch === 'MinLoadBias' || (profile.iLoadMinAmps > 0 && vIn - vRef >= 0.8 && vOut - vRef > profile.vRegNom + 0.05));
        const inDropout = !tsd && !floatingUnloaded && vIn - vRef >= 0.8 && (ev.branch === 'Dropout' || vIn - vOut < profile.vDropoutTyp - 1e-3);
        const mode = tsd
          ? RegulatorMode.ThermalShutdown
          : vOut > vIn + 0.3 && revI > 1e-4
          ? RegulatorMode.ReverseBias
          : vIn - vRef < 0.8
          ? RegulatorMode.UndervoltageOff
          : currentLimited
          ? RegulatorMode.CurrentLimited
          : floatingUnloaded
          ? RegulatorMode.FloatingUnloaded
          : inDropout
          ? RegulatorMode.Dropout
          : RegulatorMode.Regulating;
        const vDrop = profile.isAdjustable ? vIn - vOut : vIn - vRef;
        reading = {
          ...reading,
          voltageDrop: vDrop,
          currentAmps: ev.iPass,
          powerWatts: pTotal,
          currentLimited,
          overCurrentLimit: currentLimited || tsd || vDrop > profile.vInAbsMax || vDrop < -0.7,
          logicHigh: mode === RegulatorMode.Regulating || mode === RegulatorMode.Dropout || mode === RegulatorMode.FloatingUnloaded,
          regStatus: {
            mode,
            vIn,
            vOut,
            iQAmps: ev.iQActive,
            outCapF: capEval.totalCF,
            outCapEsrOhms: capEval.effEsrOhms,
            outCapStable: capEval.stable,
            capIssue: capEval.issue,
            inDropout,
            currentLimited,
            thermalShutdown: tsd,
            isSwitching: false,
            dutyCycle: null,
            fSwHz: null,
            inductorCurrentA: null,
            rippleIPpA: null,
            rippleVPpV: null,
            efficiency: null,
            isDcm: false,
            stageNote: null,
          },
        };
        break;
      }
      case 'SwitchingRegulator': {
        const profile = buckSolverProfile(m.model);
        const stage = buckStageCache.get(comp.id) ?? analyzeBuckExternalStage(topology, netlist, comp.id);
        const vIn = vNet(netFor(netlist, comp.id, 1));
        const vSw = vNet(netFor(netlist, comp.id, 2));
        const vGnd = vNet(netFor(netlist, comp.id, 3));
        const vFb = vNet(netFor(netlist, comp.id, 4));
        const vOnoff = vNet(netFor(netlist, comp.id, 5));
        const vOut = stage.nVout !== null ? vNet(stage.nVout) : vSw;
        const iL = stage.indCompId !== null ? (ws.x[branchLookup.get(stage.indCompId)!] ?? 0) * stage.indSignSwToOut : 0;
        const tsd = reactive?.regThermalShutdown.get(comp.id) ?? false;
        const vSup = vIn - vGnd;
        const standbyOff = netFor(netlist, comp.id, 5) !== null && vOnoff - vGnd >= profile.vOnoffOffMin;
        const stageReady = stage.hasInductor && stage.hasFreewheelDiode;

        if (!stageReady || tsd || standbyOff || vSup < profile.vUvloOn) {
          const iQ = vSup < 0.8 ? 0 : standbyOff && vSup >= profile.vUvloOn && !tsd ? profile.iQStandbyAmps : 1e-6;
          const pTotal = Math.max(0, vSup * iQ);
          totalPowerWatts += pTotal;
          const mode = !stageReady
            ? RegulatorMode.MissingTopology
            : tsd
            ? RegulatorMode.ThermalShutdown
            : standbyOff
            ? RegulatorMode.StandbyOff
            : RegulatorMode.UndervoltageOff;
          reading = {
            ...reading,
            voltageDrop: vSup,
            currentAmps: Math.max(0, iL),
            powerWatts: pTotal,
            overCurrentLimit: tsd || vSup > profile.vInAbsMax || vSup < -0.7,
            regStatus: {
              mode,
              vIn,
              vOut,
              iQAmps: iQ,
              outCapF: stage.outCapF,
              outCapEsrOhms: stage.outCapEsrOhms,
              outCapStable: stage.hasOutCap,
              capIssue: !stage.hasInductor ? 'Connect Inductor from Pin 2 OUT' : !stage.hasFreewheelDiode ? 'Connect Diode GND -> Pin 2 OUT' : stage.capIssue,
              inDropout: false,
              currentLimited: false,
              thermalShutdown: tsd,
              isSwitching: true,
              dutyCycle: 0,
              fSwHz: 0,
              inductorCurrentA: iL,
              rippleIPpA: 0,
              rippleVPpV: 0,
              efficiency: 0,
              isDcm: false,
              stageNote: 'Averaged CCM/DCM + analytical ripple',
            },
          };
        } else {
          const ev = evalLm2596Buck(m.model, stage, { vIn, vSw, vGnd, vFb, vOnoff, vOut, iL, vSwBase: vSw - vGnd });
          const iPos = Math.max(0, iL);
          const vSat = profile.vSatKneeV + profile.rSwOnOhms * iPos;
          const pIc = Math.max(0, ev.dEff * vSat * iPos + 0.5 * Math.max(0, vSup) * iPos * ev.fSwHz * profile.tSwitchOverlapSec + Math.max(0, vSup) * profile.iQActiveAmps);
          totalPowerWatts += pIc;
          const pOut = Math.max(0, Math.max(0, vOut - vGnd) * iPos);
          const pIn = Math.max(pOut + pIc, Math.max(0, vSup) * (ev.dEff * iPos + profile.iQActiveAmps));
          const eff = pIn > 1e-6 ? Math.min(1, Math.max(0, pOut / pIn)) : 0;
          const dvPp = stage.outCapF > 1e-12 ? ev.deltaIL * (stage.outCapEsrOhms ?? 0) + ev.deltaIL / (8 * ev.fSwHz * stage.outCapF) : 0;
          const mode = ev.currentLimited ? RegulatorMode.CurrentLimited : ev.inDropout ? RegulatorMode.Dropout : ev.isDcm ? RegulatorMode.DcmLightLoad : RegulatorMode.Regulating;
          reading = {
            ...reading,
            voltageDrop: vSup,
            currentAmps: iPos,
            powerWatts: pIc,
            currentLimited: ev.currentLimited,
            overCurrentLimit: ev.currentLimited || iPos > profile.iOutContRatedAmps || vSup > profile.vInAbsMax || vSup < -0.7,
            logicHigh: true,
            regStatus: {
              mode,
              vIn,
              vOut,
              iQAmps: profile.iQActiveAmps,
              outCapF: stage.outCapF,
              outCapEsrOhms: stage.outCapEsrOhms,
              outCapStable: stage.hasOutCap,
              capIssue: stage.capIssue,
              inDropout: ev.inDropout,
              currentLimited: ev.currentLimited,
              thermalShutdown: false,
              isSwitching: true,
              dutyCycle: ev.dActual,
              fSwHz: ev.fSwHz,
              inductorCurrentA: iPos,
              rippleIPpA: ev.deltaIL,
              rippleVPpV: dvPp,
              efficiency: eff,
              isDcm: ev.isDcm,
              stageNote: 'Averaged CCM/DCM + analytical ripple',
            },
          };
        }
        break;
      }
      case 'ArduinoUnoR3': {
        const nGnd = netFor(netlist, comp.id, 20) ?? netFor(netlist, comp.id, 15) ?? netFor(netlist, comp.id, 21);
        const vGnd = vNet(nGnd);
        const v5v = netFor(netlist, comp.id, 19) !== null ? vNet(netFor(netlist, comp.id, 19)) : vGnd;
        const v3v3 = netFor(netlist, comp.id, 18) !== null ? vNet(netFor(netlist, comp.id, 18)) : vGnd;
        const vVin = netFor(netlist, comp.id, 22) !== null ? vNet(netFor(netlist, comp.id, 22)) : vGnd;
        const vUsb = netFor(netlist, comp.id, 29) !== null ? vNet(netFor(netlist, comp.id, 29)) : vGnd;
        const vAref = netFor(netlist, comp.id, 16) !== null ? vNet(netFor(netlist, comp.id, 16)) : vGnd;
        const vReset = netFor(netlist, comp.id, 17) !== null ? vNet(netFor(netlist, comp.id, 17)) : vGnd;

        const pinVoltages = Array.from({ length: UNO_DIGITAL_PIN_COUNT }, (_, idx) => {
          const nid = netFor(netlist, comp.id, unoPinId(idx));
          return nid !== null ? vNet(nid) : vGnd;
        });

        const v5vRel = v5v - vGnd;
        const v5vEff = Math.max(0, v5vRel);
        const vVinRel = vVin - vGnd;
        const vUsbRel = vUsb - vGnd;
        const v3v3Rel = Math.max(0, v3v3 - vGnd);
        const reverseFault = v5vRel < -0.5 || vVinRel < -0.5 || vUsbRel < -0.5;
        const overvoltageFault = v5vRel > 6.0 || vVinRel > 20.0 || (vUsbRel > 6.0 && vVinRel < 6.6);
        const usbMosfetOn = vVinRel < 6.6 && !reverseFault;
        const dvUsb5v = vUsbRel - v5vRel;
        const iUsbRaw = usbMosfetOn ? dvUsb5v * 5.0 : dvUsb5v > 0.7 && !reverseFault ? (dvUsb5v - 0.7) * 2.0 : 0;
        const usbPolyfuseTripped = usbMosfetOn && Math.abs(iUsbRaw) > 0.5;

        let powerSource: UnoPowerSource = UnoPowerSource.Unpowered;
        if (reverseFault) powerSource = UnoPowerSource.FaultReversePolarity;
        else if (overvoltageFault) powerSource = UnoPowerSource.FaultOvervoltage;
        else if (v5vEff >= UNO_BOD_VOLTS) {
          const vLdoT = Math.min(5.0, Math.max(0, vVinRel - 1.1));
          if (vVinRel >= 6.6 || (vVinRel >= 2.2 && vLdoT >= UNO_BOD_VOLTS - 0.1 && v5vEff <= vLdoT + 0.05)) {
            powerSource = UnoPowerSource.VinRegulator;
          } else if (vUsbRel >= UNO_BOD_VOLTS && iUsbRaw > 0.0005) {
            powerSource = UnoPowerSource.Usb5V;
          } else {
            powerSource = UnoPowerSource.External5V;
          }
        } else if (v5vEff >= 0.4 || vVinRel >= 0.4 || vUsbRel >= 0.4) {
          powerSource = UnoPowerSource.Brownout;
        }

        const resetLow = vReset - vGnd < Math.max(0.7, 0.3 * v5vEff);
        const snap = reactive?.unoSnapshots.get(comp.id);
        const inReset = v5vEff < UNO_BOD_VOLTS || resetLow || reverseFault || overvoltageFault;
        const lLedOn = !reverseFault && !overvoltageFault && v5vEff >= 1.8 && pinVoltages[13] - vGnd >= 2.2;

        let totalPinCurrent = 0;
        let anyPinOver40Ma = false;
        let pGpio = 0;
        if (!inReset && v5vEff >= UNO_BOD_VOLTS && snap?.activeFirmware) {
          for (let pinIdx = 0; pinIdx < UNO_DIGITAL_PIN_COUNT; pinIdx++) {
            const vRel = pinVoltages[pinIdx] - vGnd;
            const drv = snap.drivers[pinIdx];
            if (drv.kind === 'PushPull') {
              const pwm = snap.pwmDuties[pinIdx];
              const vDrv = pwm !== null ? Math.min(v5vEff, Math.max(0, pwm * v5vEff)) : drv.targetVolts > 0.1 ? v5vEff : 0;
              const iPin = (vDrv - vRel) / Math.max(drv.rOutOhms, 1.0);
              totalPinCurrent += Math.abs(iPin);
              if (Math.abs(iPin) > 0.04) anyPinOver40Ma = true;
              pGpio += iPin * iPin * Math.max(drv.rOutOhms, 1.0);
            } else if (drv.kind === 'PullUp') {
              const iPin = (v5vEff - vRel) / Math.max(drv.rPullOhms, 1.0);
              totalPinCurrent += Math.abs(iPin);
              pGpio += iPin * iPin * Math.max(drv.rPullOhms, 1.0);
            } else if (drv.kind === 'PullDown') {
              const iPin = vRel / Math.max(drv.rPullOhms, 1.0);
              totalPinCurrent += Math.abs(iPin);
              pGpio += iPin * iPin * Math.max(drv.rPullOhms, 1.0);
            }
          }
        }

        const iCore = reverseFault || v5vEff < 1.8 ? 0 : inReset ? 0.002 : 0.015;
        const iOnLed = v5vRel > 1.8 ? (v5vRel - 1.8) * 1e-3 : 0;
        const i3v3Load = v5vEff >= 2.4 && v5vRel <= 6.0 && !reverseFault ? Math.min(0.15, Math.max(0, (Math.min(3.3, v5vEff - 0.15) - v3v3Rel) * 10)) + 0.0001 : 0;
        const iLdoPass =
          vVinRel >= 2.2 && !reverseFault && (powerSource === UnoPowerSource.VinRegulator || powerSource === UnoPowerSource.Brownout)
            ? Math.min(0.8, Math.max(0, (Math.min(5.0, Math.max(0, vVinRel - 1.1)) - v5vRel) * 12.5))
            : 0;
        const iQLdo = vVinRel > 1.2 ? 0.005 * Math.min(1, Math.max(0, vVinRel - 1.2)) : 0;
        const boardCurr = iCore + iOnLed + i3v3Load + totalPinCurrent + iQLdo;
        const pTotal = Math.max(
          0,
          v5vEff * (iCore + iOnLed) +
            Math.max(0, v5vEff - v3v3Rel) * i3v3Load +
            pGpio +
            Math.max(0, vVinRel - v5vEff) * (iLdoPass + iQLdo)
        );
        totalPowerWatts += pTotal;

        unoTelemetry.set(comp.id, {
          vGnd,
          v5v,
          v3v3,
          vVin,
          vUsb,
          vAref,
          vReset,
          inReset,
          powerSource,
          usbPolyfuseTripped,
          boardCurrentMa: boardCurr * 1000,
          lLedOn,
          pinVoltages,
        });

        reading = {
          ...reading,
          voltageDrop: reverseFault ? Math.min(v5vRel, vVinRel, vUsbRel) : vVinRel >= 6.6 ? vVinRel : v5vEff,
          currentAmps: boardCurr,
          powerWatts: pTotal,
          ledBrightness: lLedOn ? 1 : 0,
          overCurrentLimit: anyPinOver40Ma || totalPinCurrent > 0.2 || usbPolyfuseTripped || overvoltageFault || reverseFault,
          currentLimited: usbPolyfuseTripped,
          logicHigh: lLedOn,
        };
        break;
      }
    }

    componentReadings.set(comp.id, reading);
  }

  return {
    nodeVoltages,
    componentReadings,
    iterations,
    converged,
    unsupportedComponents,
    totalPowerWatts,
    multimeterShuntCurrent: shuntBranchIdx !== null ? ws.x[shuntBranchIdx] : null,
    timer555NextQ,
    unoTelemetry,
    transformerTelemetry,
  };
}

export function componentDissipatedPowerWatts(comp: ComponentInstance, def: ComponentDef, reading: ComponentDcReading): number {
  if (comp.damaged) return 0;
  const k = def.electrical.model.kind;
  if (k === 'DcMotor') {
    const rArm = Math.max(paramOf(comp, 'r_armature', 3.5), 0.05);
    return Math.max(0, reading.currentAmps * reading.currentAmps * rArm);
  }
  if (k === 'Battery') {
    return Math.max(0, reading.currentAmps * reading.currentAmps * Math.max(paramOf(comp, 'r_internal', 1.5), 0));
  }
  if (k === 'DcVoltageSource' || k === 'BenchPowerSupply' || k === 'AcVoltageSource') {
    return Math.max(0, reading.currentAmps * reading.currentAmps * Math.max(paramOf(comp, 'r_internal', 0.05), 0));
  }
  return Math.max(0, reading.powerWatts);
}

export function measureEquivalentResistance(
  topology: TopologyStore,
  netlist: CompiledNetlist,
  ws: SolverWorkspace,
  netA: NetId,
  netB: NetId,
  lastSol: DcSolution | null
): ResistanceMeasureResult {
  if (netA === netB) return { kind: 'Ohms', value: 0 };
  const probeIsland = netlist.islandIdOf(netA);
  if (probeIsland === null || probeIsland !== netlist.islandIdOf(netB)) {
    return { kind: 'OpenCircuit' };
  }
  if (lastSol) {
    const dv = Math.abs((lastSol.nodeVoltages.get(netA) ?? 0) - (lastSol.nodeVoltages.get(netB) ?? 0));
    if (dv > 0.05) return { kind: 'LiveVoltageDetected', volts: dv };
  }

  const excludedRefs = new Set<NetId>([netB]);
  for (const isl of netlist.islands) {
    if (isl.id !== probeIsland) excludedRefs.add(isl.referenceNet);
  }
  const netToVar = new Map<NetId, number>();
  const nonRef: NetId[] = [];
  for (const net of netlist.nets) {
    if (!excludedRefs.has(net.id)) {
      netToVar.set(net.id, nonRef.length);
      nonRef.push(net.id);
    }
  }
  const varA = netToVar.get(netA);
  if (varA === undefined) return { kind: 'Invalid', reason: 'Probe node missing' };
  const n = nonRef.length;
  ws.prepare(n);
  for (let i = 0; i < n; i++) ws.addA(n, i, i, G_MIN_SHUNT);

  for (const comp of topology.components) {
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) continue;
    if (comp.damaged) {
      if (def.footprint.pins.length >= 2) {
        stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), G_LEAK_DIODE);
      }
      continue;
    }
    const m = def.electrical.model;
    if (m.kind === 'Resistor') {
      const r = effectiveResistanceAtTemp(Math.max(paramOf(comp, 'resistance', 1000), 1e-6), comp.tempC, def.datasheet.thermal?.tcrPpmPerC ?? null);
      stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / r);
    } else if (m.kind === 'SensorActuator' && m.transducer === TransducerKind.Photoresistor) {
      const light = Math.min(100, Math.max(0, paramOf(comp, 'illumination', 60)));
      const r = 250 + Math.pow(1 - light / 100, 2) * 100_000;
      stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / r);
    } else if (m.kind === 'Potentiometer') {
      const total = Math.max(paramOf(comp, 'resistance', 10_000), 1e-3);
      const ratio = Math.min(0.999, Math.max(0.001, paramOf(comp, 'wiper', 50) / 100));
      stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / Math.max(total * ratio, 1e-4));
      stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 2), netFor(netlist, comp.id, 3), 1 / Math.max(total * (1 - ratio), 1e-4));
    } else if (m.kind === 'Switch') {
      const r = paramOf(comp, 'closed', 0) >= 0.5 ? Math.max(paramOf(comp, 'r_on', 0.01), 1e-6) : R_SWITCH_OPEN;
      stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / r);
    } else if (m.kind === 'Inductor') {
      stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / Math.max(paramOf(comp, 'r_winding', 0.5), 1e-4));
    } else if (m.kind === 'DcMotor') {
      stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / Math.max(paramOf(comp, 'r_armature', 3.5), 0.05));
    } else if (m.kind === 'Battery' || m.kind === 'DcVoltageSource' || m.kind === 'AcVoltageSource') {
      stampConductance(ws, n, netToVar, netFor(netlist, comp.id, 1), netFor(netlist, comp.id, 2), 1 / Math.max(paramOf(comp, 'r_internal', 0.5), 0.05));
    }
  }

  ws.addZ(varA, 1.0);
  try {
    solveLinearSystem(n, ws);
  } catch {
    return { kind: 'Invalid', reason: 'Solver failed' };
  }
  const rEq = ws.x[varA];
  if (!Number.isFinite(rEq) || rEq > 5e7) return { kind: 'OpenCircuit' };
  return { kind: 'Ohms', value: Math.max(0, rEq) };
}
