import { PinId } from './geometry';

export const DEFAULT_AMBIENT_TEMP_C = 25.0;
export const AMBIENT_TEMP_MIN_C = -40.0;
export const AMBIENT_TEMP_MAX_C = 125.0;

export enum ModelFidelity {
  DatasheetBacked = 'DatasheetBacked',
  BehavioralApproximation = 'BehavioralApproximation',
  Ideal = 'Ideal',
  PreviewOnly = 'PreviewOnly',
}

export function modelFidelityLabel(f: ModelFidelity): string {
  switch (f) {
    case ModelFidelity.DatasheetBacked:
      return 'Datasheet-Backed Model';
    case ModelFidelity.BehavioralApproximation:
      return 'Behavioral Approximation';
    case ModelFidelity.Ideal:
      return 'Idealized Abstraction';
    case ModelFidelity.PreviewOnly:
      return 'Preview Only (No Electrical Model)';
  }
}

export function modelFidelityShortLabel(f: ModelFidelity): string {
  switch (f) {
    case ModelFidelity.DatasheetBacked:
      return 'Datasheet';
    case ModelFidelity.BehavioralApproximation:
      return 'Behavioral';
    case ModelFidelity.Ideal:
      return 'Ideal';
    case ModelFidelity.PreviewOnly:
      return 'Preview Only';
  }
}

export enum ThermalProvenance {
  DatasheetSpecified = 'DatasheetSpecified',
  DatasheetPlusDerivedTau = 'DatasheetPlusDerivedTau',
  GenericEstimated = 'GenericEstimated',
}

export function thermalProvenanceLabel(p: ThermalProvenance): string {
  switch (p) {
    case ThermalProvenance.DatasheetSpecified:
      return 'Datasheet Specified';
    case ThermalProvenance.DatasheetPlusDerivedTau:
      return 'Datasheet Limits + Geometry-Derived C_th';
    case ThermalProvenance.GenericEstimated:
      return 'Estimated Generic Package Model';
  }
}

export interface ComponentIdentity {
  manufacturer: string;
  partNumber: string;
  datasheetRef: string;
}

export interface ToleranceSpec {
  paramKey: string;
  label: string;
  plusPct: number;
  minusPct: number;
  note: string;
}

export interface ThermalRatings {
  tAmbientMinC: number;
  tAmbientMaxC: number;
  tJunctionMaxC: number | null;
  rThetaJaCPerW: number | null;
  cThJPerC: number | null;
  tDerateStartC: number;
  tcrPpmPerC: number | null;
  vfTempcoVPerC: number | null;
  provenance: ThermalProvenance;
}

export function thermalTimeConstantSec(th: ThermalRatings): number | null {
  if (
    th.rThetaJaCPerW !== null &&
    th.cThJPerC !== null &&
    Number.isFinite(th.rThetaJaCPerW) &&
    Number.isFinite(th.cThJPerC) &&
    th.rThetaJaCPerW > 0 &&
    th.cThJPerC > 0
  ) {
    return th.rThetaJaCPerW * th.cThJPerC;
  }
  return null;
}

export interface ElectricalEnvelope {
  vOpMin: number | null;
  vOpMax: number | null;
  vAbsMax: number | null;
  iContMax: number | null;
  pMaxWatts: number | null;
}

export interface DatasheetSpec {
  identity: ComponentIdentity;
  fidelity: ModelFidelity;
  envelope: ElectricalEnvelope;
  tolerances: ToleranceSpec[];
  thermal: ThermalRatings | null;
  assumptions: string[];
  limitations: string[];
  failureModes: string[];
}

export function makeDatasheet(
  manufacturer: string,
  partNumber: string,
  datasheetRef: string,
  fidelity: ModelFidelity,
  envelope: ElectricalEnvelope,
  tolerances: ToleranceSpec[],
  thermal: ThermalRatings | null,
  assumptions: string[],
  limitations: string[],
  failureModes: string[]
): DatasheetSpec {
  return {
    identity: { manufacturer, partNumber, datasheetRef },
    fidelity,
    envelope,
    tolerances,
    thermal,
    assumptions,
    limitations,
    failureModes,
  };
}

export function estimateJunctionTempC(
  tAmbientC: number,
  powerWatts: number,
  thermal: ThermalRatings
): number | null {
  if (!Number.isFinite(tAmbientC) || !Number.isFinite(powerWatts)) return null;
  if (thermal.rThetaJaCPerW === null || !Number.isFinite(thermal.rThetaJaCPerW) || thermal.rThetaJaCPerW <= 0) {
    return null;
  }
  return tAmbientC + Math.abs(powerWatts) * thermal.rThetaJaCPerW;
}

export function stepLumpedThermalC(
  tCurrentC: number,
  tAmbientC: number,
  pDissipatedWatts: number,
  dtSec: number,
  thermal: ThermalRatings
): number | null {
  if (
    !Number.isFinite(tCurrentC) ||
    !Number.isFinite(tAmbientC) ||
    !Number.isFinite(pDissipatedWatts) ||
    !Number.isFinite(dtSec) ||
    dtSec < 0
  ) {
    return null;
  }
  const rTh = thermal.rThetaJaCPerW;
  const cTh = thermal.cThJPerC;
  if (rTh === null || cTh === null || !Number.isFinite(rTh) || !Number.isFinite(cTh) || rTh <= 0 || cTh <= 0) {
    return null;
  }
  if (dtSec === 0) return tCurrentC;
  const pDiss = Math.max(0, pDissipatedWatts);
  const tSteady = tAmbientC + pDiss * rTh;
  const tau = Math.max(rTh * cTh, 1e-6);
  const decay = Math.exp(-dtSec / tau);
  return tSteady + (tCurrentC - tSteady) * decay;
}

export function effectiveResistanceAtTemp(
  rNom25C: number,
  tempC: number,
  tcrPpmPerC: number | null
): number {
  const base = Math.max(rNom25C, 1e-6);
  if (tcrPpmPerC !== null && Number.isFinite(tcrPpmPerC) && Number.isFinite(tempC)) {
    const factor = Math.min(4.0, Math.max(0.25, 1.0 + tcrPpmPerC * 1e-6 * (tempC - DEFAULT_AMBIENT_TEMP_C)));
    return Math.max(base * factor, 1e-6);
  }
  return base;
}

export function effectiveVfAtTemp(
  vfNom25C: number,
  tempC: number,
  vfTempcoVPerC: number | null
): number {
  const base = Math.max(vfNom25C, 0.1);
  if (vfTempcoVPerC !== null && Number.isFinite(vfTempcoVPerC) && Number.isFinite(tempC)) {
    return Math.max(base + vfTempcoVPerC * (tempC - DEFAULT_AMBIENT_TEMP_C), 0.15);
  }
  return base;
}

export function effectiveCapacitorEsrAtTemp(
  partNumber: string,
  rEsrNom: number,
  tempC: number
): number {
  const base = Math.max(rEsrNom, 0.0);
  if (base <= 0 || !Number.isFinite(tempC)) return base;
  if (partNumber.trim().toUpperCase() === 'EEU-FR1E101' && tempC < 20.0) {
    const alpha = Math.log(0.43 / 0.13) / 30.0;
    const tClamped = Math.min(20.0, Math.max(-55.0, tempC));
    const scale = Math.exp(alpha * (20.0 - tClamped));
    return base * scale;
  }
  return base;
}

export function deratedMaxPowerWatts(
  nominalMaxP: number,
  tAmbientC: number,
  thermal: ThermalRatings
): number {
  if (!Number.isFinite(nominalMaxP) || nominalMaxP <= 0 || !Number.isFinite(tAmbientC)) return 0;
  if (tAmbientC <= thermal.tDerateStartC) return nominalMaxP;
  const tMax = thermal.tJunctionMaxC ?? thermal.tAmbientMaxC;
  if (tAmbientC >= tMax || tMax <= thermal.tDerateStartC) return 0;
  const span = tMax - thermal.tDerateStartC;
  const remaining = (tMax - tAmbientC) / span;
  return Math.min(nominalMaxP, Math.max(0, nominalMaxP * remaining));
}

export function toleranceBounds(nominal: number, tol: ToleranceSpec): [number, number] {
  const minV = nominal * (1.0 - tol.minusPct / 100.0);
  const maxV = nominal * (1.0 + tol.plusPct / 100.0);
  return [Math.min(minV, maxV), Math.max(minV, maxV)];
}

export function diodeThermalVoltageV(tempC: number): number {
  const K_BOLTZMANN = 1.380649e-23;
  const Q_ELECTRON = 1.602176634e-19;
  const tKelvin = Math.max(tempC + 273.15, 1.0);
  return (K_BOLTZMANN * tKelvin) / Q_ELECTRON;
}

export enum LinearRegulatorModel {
  Lm7805 = 'Lm7805',
  Lm317 = 'Lm317',
  Ams1117_3v3 = 'Ams1117_3v3',
}

export enum SwitchingRegulatorModel {
  Lm2596Adj = 'Lm2596Adj',
}

export enum RegulatorMode {
  Regulating = 'Regulating',
  Dropout = 'Dropout',
  CurrentLimited = 'CurrentLimited',
  ThermalShutdown = 'ThermalShutdown',
  UndervoltageOff = 'UndervoltageOff',
  ReverseBias = 'ReverseBias',
  FloatingUnloaded = 'FloatingUnloaded',
  StandbyOff = 'StandbyOff',
  MissingTopology = 'MissingTopology',
  DcmLightLoad = 'DcmLightLoad',
}

export function regulatorModeLabel(m: RegulatorMode): string {
  switch (m) {
    case RegulatorMode.Regulating:
      return 'Regulating';
    case RegulatorMode.Dropout:
      return 'In Dropout';
    case RegulatorMode.CurrentLimited:
      return 'Current Limited';
    case RegulatorMode.ThermalShutdown:
      return 'Thermal Shutdown';
    case RegulatorMode.UndervoltageOff:
      return 'UVLO / Off';
    case RegulatorMode.ReverseBias:
      return 'Reverse Bias';
    case RegulatorMode.FloatingUnloaded:
      return 'Unloaded (<I_min)';
    case RegulatorMode.StandbyOff:
      return 'Standby (OFF)';
    case RegulatorMode.MissingTopology:
      return 'Missing L/D/C';
    case RegulatorMode.DcmLightLoad:
      return 'Buck DCM';
  }
}

export interface RegulatorSolverProfile {
  model: LinearRegulatorModel;
  manufacturer: string;
  partNumber: string;
  isAdjustable: boolean;
  vRegNom: number;
  vDropoutTyp: number;
  vInOpMin: number;
  vInOpMax: number;
  vInAbsMax: number;
  rOutOhms: number;
  lineRegVPerV: number;
  iQAmps: number;
  iOutMaxAmps: number;
  vDiffSoaKnee: number;
  iOutSoaHighVAmps: number;
  iLoadMinAmps: number;
  tOpJunctionMaxC: number;
  tShutdownTripC: number;
  tShutdownRecoverC: number;
  minOutCapF: number;
  outCapMandatory: boolean;
  minOutCapEsrOhms: number;
  maxOutCapEsrOhms: number | null;
}

export function regulatorSolverProfile(model: LinearRegulatorModel): RegulatorSolverProfile {
  switch (model) {
    case LinearRegulatorModel.Lm7805:
      return {
        model,
        manufacturer: 'Texas Instruments',
        partNumber: 'LM7805CT',
        isAdjustable: false,
        vRegNom: 5.0,
        vDropoutTyp: 2.0,
        vInOpMin: 7.0,
        vInOpMax: 25.0,
        vInAbsMax: 35.0,
        rOutOhms: 0.015,
        lineRegVPerV: 0.0002,
        iQAmps: 0.005,
        iOutMaxAmps: 1.5,
        vDiffSoaKnee: 15.0,
        iOutSoaHighVAmps: 0.8,
        iLoadMinAmps: 0.0,
        tOpJunctionMaxC: 125.0,
        tShutdownTripC: 150.0,
        tShutdownRecoverC: 135.0,
        minOutCapF: 0.1e-6,
        outCapMandatory: false,
        minOutCapEsrOhms: 0.0,
        maxOutCapEsrOhms: null,
      };
    case LinearRegulatorModel.Lm317:
      return {
        model,
        manufacturer: 'Texas Instruments',
        partNumber: 'LM317T',
        isAdjustable: true,
        vRegNom: 1.25,
        vDropoutTyp: 2.0,
        vInOpMin: 3.0,
        vInOpMax: 35.0,
        vInAbsMax: 40.0,
        rOutOhms: 0.01,
        lineRegVPerV: 0.00015,
        iQAmps: 50e-6,
        iOutMaxAmps: 1.5,
        vDiffSoaKnee: 15.0,
        iOutSoaHighVAmps: 0.4,
        iLoadMinAmps: 0.0035,
        tOpJunctionMaxC: 125.0,
        tShutdownTripC: 150.0,
        tShutdownRecoverC: 135.0,
        minOutCapF: 1.0e-6,
        outCapMandatory: false,
        minOutCapEsrOhms: 0.0,
        maxOutCapEsrOhms: null,
      };
    case LinearRegulatorModel.Ams1117_3v3:
      return {
        model,
        manufacturer: 'Advanced Monolithic Systems',
        partNumber: 'AMS1117-3.3',
        isAdjustable: false,
        vRegNom: 3.3,
        vDropoutTyp: 1.15,
        vInOpMin: 4.75,
        vInOpMax: 12.0,
        vInAbsMax: 15.0,
        rOutOhms: 0.005,
        lineRegVPerV: 0.00015,
        iQAmps: 0.005,
        iOutMaxAmps: 1.0,
        vDiffSoaKnee: 8.0,
        iOutSoaHighVAmps: 0.65,
        iLoadMinAmps: 0.0,
        tOpJunctionMaxC: 125.0,
        tShutdownTripC: 150.0,
        tShutdownRecoverC: 135.0,
        minOutCapF: 22.0e-6,
        outCapMandatory: true,
        minOutCapEsrOhms: 0.1,
        maxOutCapEsrOhms: 22.0,
      };
  }
}

export interface BuckSolverProfile {
  model: SwitchingRegulatorModel;
  manufacturer: string;
  partNumber: string;
  datasheetRef: string;
  vFbRefTyp: number;
  vFbRefMin: number;
  vFbRefMax: number;
  iFbBiasAmps: number;
  vInOpMin: number;
  vInOpMax: number;
  vInAbsMax: number;
  vUvloOn: number;
  vOutMin: number;
  vOutMax: number;
  fSwNomHz: number;
  fSwFoldbackHz: number;
  vSatKneeV: number;
  rSwOnOhms: number;
  tSwitchOverlapSec: number;
  iSwitchPeakLimitAmps: number;
  iOutContRatedAmps: number;
  dMax: number;
  iQActiveAmps: number;
  iQStandbyAmps: number;
  vOnoffOnMax: number;
  vOnoffOffMin: number;
  tOpJunctionMaxC: number;
  tShutdownTripC: number;
  tShutdownRecoverC: number;
}

export function buckSolverProfile(model: SwitchingRegulatorModel): BuckSolverProfile {
  return {
    model,
    manufacturer: 'Texas Instruments',
    partNumber: 'LM2596T-ADJ',
    datasheetRef: 'TI SNVS124 LM2596 SIMPLE SWITCHER 150kHz 3-A Step-Down Regulator',
    vFbRefTyp: 1.23,
    vFbRefMin: 1.193,
    vFbRefMax: 1.267,
    iFbBiasAmps: 10e-9,
    vInOpMin: 4.5,
    vInOpMax: 40.0,
    vInAbsMax: 45.0,
    vUvloOn: 3.5,
    vOutMin: 1.23,
    vOutMax: 37.0,
    fSwNomHz: 150_000.0,
    fSwFoldbackHz: 45_000.0,
    vSatKneeV: 0.56,
    rSwOnOhms: 0.2,
    tSwitchOverlapSec: 60e-9,
    iSwitchPeakLimitAmps: 4.5,
    iOutContRatedAmps: 3.0,
    dMax: 0.98,
    iQActiveAmps: 0.005,
    iQStandbyAmps: 80e-6,
    vOnoffOnMax: 1.3,
    vOnoffOffMin: 2.0,
    tOpJunctionMaxC: 125.0,
    tShutdownTripC: 150.0,
    tShutdownRecoverC: 135.0,
  };
}

export type McuGpioDriver =
  | { kind: 'HighZ' }
  | { kind: 'PushPull'; targetVolts: number; rOutOhms: number }
  | { kind: 'PullUp'; targetVolts: number; rPullOhms: number }
  | { kind: 'PullDown'; rPullOhms: number };

export interface RegulatorTelemetry {
  mode: RegulatorMode;
  vIn: number;
  vOut: number;
  iQAmps: number;
  outCapF: number;
  outCapEsrOhms: number | null;
  outCapStable: boolean;
  capIssue: string | null;
  inDropout: boolean;
  currentLimited: boolean;
  thermalShutdown: boolean;
  isSwitching: boolean;
  dutyCycle: number | null;
  fSwHz: number | null;
  inductorCurrentA: number | null;
  rippleIPpA: number | null;
  rippleVPpV: number | null;
  efficiency: number | null;
  isDcm: boolean;
  stageNote: string | null;
}

export enum EsrProvenance {
  DatasheetSpecified = 'DatasheetSpecified',
  DatasheetDerived120Hz = 'DatasheetDerived120Hz',
  FrequencyDependentCurve = 'FrequencyDependentCurve',
  GenericEstimated = 'GenericEstimated',
}

export function esrProvenanceLabel(p: EsrProvenance): string {
  switch (p) {
    case EsrProvenance.DatasheetSpecified:
      return 'Datasheet Specified';
    case EsrProvenance.DatasheetDerived120Hz:
      return 'Datasheet Derived (tan delta @ 120 Hz)';
    case EsrProvenance.FrequencyDependentCurve:
      return 'Frequency-Dependent (Curve Only in Datasheet)';
    case EsrProvenance.GenericEstimated:
      return 'Generic Estimated (Unspecified Part)';
  }
}

export function capacitorEsrProvenance(partNumber: string): EsrProvenance {
  const norm = partNumber.trim().toUpperCase();
  if (norm === 'EEU-FR1E101' || norm === 'UPW1E101MED') {
    return EsrProvenance.DatasheetSpecified;
  }
  if (norm === 'UVR1E101MDD') {
    return EsrProvenance.DatasheetDerived120Hz;
  }
  if (norm === 'GRM188R71H104KA93D') {
    return EsrProvenance.FrequencyDependentCurve;
  }
  return EsrProvenance.GenericEstimated;
}

export interface PinGeometryRef {
  id: PinId;
}
