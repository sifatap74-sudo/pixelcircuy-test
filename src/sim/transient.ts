import { ComponentCatalog } from '../core/catalog';
import {
  buckSolverProfile,
  effectiveCapacitorEsrAtTemp,
  regulatorSolverProfile,
  stepLumpedThermalC,
} from '../core/datasheet';
import {
  componentRatings,
  computeComponentStressThermal,
  effectiveThermalRatings,
} from '../core/electrical';
import { CompiledNetlist, NetId } from '../core/netlist';
import { ComponentId, TopologyStore } from '../core/topology';
import { applyVariantThermal, getComponentVariant } from '../core/variants';
import { ARDUINO_EXAMPLES, UnoPowerSource, UnoR3Runtime } from './avr';
import {
  DcSolution,
  ReactiveHistory,
  TransientCapStamp,
  TransientIndStamp,
  TransientMosGateStamp,
  TransientXfmrStamp,
  componentDissipatedPowerWatts,
  solveMnaNonlinear,
} from './dc';
import { SolverWorkspace } from './linear';
import {
  OpticalEnvironmentSnapshot,
  SimpleReadingLookup,
  WorkspaceMotionTarget,
  emptyOpticalSnapshot,
  evaluateOpticalAndMotionEnvironment,
} from './optics';
import { OscilloscopeBuffer } from './probes';

export class TransientEngine {
  timeSec = 0;
  capPrevV = new Map<ComponentId, number>();
  indPrevI = new Map<ComponentId, number>();
  xfmrMagPrevI = new Map<ComponentId, number>();
  mosGatePrevV = new Map<ComponentId, number>();
  timer555Q = new Map<ComponentId, boolean>();
  motorBemf = new Map<ComponentId, number>();
  motorShaftAngleRad = new Map<ComponentId, number>();
  pirHoldTimers = new Map<ComponentId, number>();
  regThermalShutdown = new Map<ComponentId, boolean>();
  unoRuntimes = new Map<ComponentId, UnoR3Runtime>();
  dmmAcSamples: Array<{ tSec: number; vInst: number }> = [];
  scope = new OscilloscopeBuffer(400, 5.0, 2.0);
  lastSolution: DcSolution | null = null;
  lastOptical: OpticalEnvironmentSnapshot = emptyOpticalSnapshot();

  clearAllMcus(): void {
    this.unoRuntimes.clear();
  }

  reset(): void {
    this.timeSec = 0;
    this.capPrevV.clear();
    this.indPrevI.clear();
    this.xfmrMagPrevI.clear();
    this.mosGatePrevV.clear();
    this.timer555Q.clear();
    this.motorBemf.clear();
    this.motorShaftAngleRad.clear();
    this.pirHoldTimers.clear();
    this.regThermalShutdown.clear();
    for (const rt of this.unoRuntimes.values()) {
      rt.resetCpuState();
      rt.inHardwareReset = true;
      rt.vccVolts = 0;
      rt.v3v3Volts = 0;
      rt.vInVolts = 0;
      rt.vUsbVolts = 0;
      rt.powerSource = UnoPowerSource.Unpowered;
      rt.usbPolyfuseTripped = false;
      rt.boardCurrentMa = 0;
      rt.lLedOn = false;
      rt.totalPinCurrentMa = 0;
    }
    this.dmmAcSamples = [];
    this.scope.clear();
    this.lastSolution = null;
    this.lastOptical = emptyOpticalSnapshot();
  }

  clearDmmAcSamples(): void {
    this.dmmAcSamples = [];
  }

  pushDmmAcSample(tSec: number, vInst: number): void {
    while (this.dmmAcSamples.length >= 180) this.dmmAcSamples.shift();
    this.dmmAcSamples.push({ tSec, vInst });
  }

  dmmAcRms(): number | null {
    if (this.dmmAcSamples.length === 0) return null;
    let sumSq = 0;
    for (const s of this.dmmAcSamples) sumSq += s.vInst * s.vInst;
    return Math.sqrt(sumSq / this.dmmAcSamples.length);
  }

  private getOrCreateUnoRuntime(compId: ComponentId, topology: TopologyStore): UnoR3Runtime {
    let rt = this.unoRuntimes.get(compId);
    if (!rt) {
      rt = UnoR3Runtime.withDefaultBlink();
      const prog = topology.getMcuProgram(compId);
      if (prog) {
        if (prog.exampleId) {
          const ex = ARDUINO_EXAMPLES.find((e) => e.id === prog.exampleId);
          if (ex) rt.loadExample(ex.id);
        }
        if (prog.sketchSource) {
          rt.compileAndUploadSketch(prog.sketchSource);
        }
      }
      this.unoRuntimes.set(compId, rt);
    }
    return rt;
  }

  step(
    dtSec: number,
    topology: TopologyStore,
    netlist: CompiledNetlist,
    ws: SolverWorkspace,
    watchedComponent: ComponentId | null = null,
    multimeterShunt: [NetId, NetId] | null = null,
    motionTarget: WorkspaceMotionTarget | null = null
  ): DcSolution {
    const dt = Math.max(dtSec, 1e-7);
    const nextTime = this.timeSec + dt;

    // Evaluate optical & motion environment using latest LED/motor state
    const lookup = new Map<ComponentId, SimpleReadingLookup>();
    if (this.lastSolution) {
      for (const [cid, r] of this.lastSolution.componentReadings) {
        lookup.set(cid, { ledBrightness: r.ledBrightness, motorRpm: r.motorRpm });
      }
    }
    const mt: WorkspaceMotionTarget = motionTarget ?? { active: false, pos: { x: 0, y: 0 }, vx: 0, vy: 0, speedGridPerSec: 0 };
    const optical = evaluateOpticalAndMotionEnvironment(topology, lookup, mt, this.pirHoldTimers, dtSec > 0 ? dt : 0);
    for (const [cid, p] of optical.pirStates) {
      this.pirHoldTimers.set(cid, p.holdTimerSec);
    }
    this.lastOptical = optical;

    const history: ReactiveHistory = {
      timeSec: nextTime,
      capStamps: new Map<ComponentId, TransientCapStamp>(),
      indStamps: new Map<ComponentId, TransientIndStamp>(),
      xfmrStamps: new Map<ComponentId, TransientXfmrStamp>(),
      mosGateStamps: new Map<ComponentId, TransientMosGateStamp>(),
      timer555Q: new Map(this.timer555Q),
      motorBemf: new Map(this.motorBemf),
      regThermalShutdown: new Map(),
      unoSnapshots: new Map(),
      optical,
      multimeterShunt,
    };

    // Prune deleted Arduino runtimes
    for (const cid of Array.from(this.unoRuntimes.keys())) {
      const c = topology.getComponent(cid);
      if (!c || c.defId !== 'arduino_uno_r3') {
        this.unoRuntimes.delete(cid);
      }
    }

    for (const comp of topology.components) {
      if (comp.damaged) {
        this.regThermalShutdown.delete(comp.id);
        continue;
      }
      const def = ComponentCatalog.byId(comp.defId);
      if (!def) continue;
      const m = def.electrical.model;
      if (m.kind === 'Capacitor') {
        const c = Math.max(comp.params['capacitance'] ?? 100e-6, 1e-12);
        const rEsrNom = Math.max(comp.params['esr'] ?? 0, 0);
        const rEsr = effectiveCapacitorEsrAtTemp(def.datasheet.identity.partNumber, rEsrNom, comp.tempC);
        const vCPrev = this.capPrevV.get(comp.id) ?? 0;
        const gEq = c / (dt + rEsr * c);
        const iEq = gEq * vCPrev;
        history.capStamps.set(comp.id, { gEq, iEq, rEsr, cFarads: c, dtSec: dt, vCPrev });
      } else if (m.kind === 'Inductor') {
        const l = Math.max(comp.params['inductance'] ?? 10e-3, 1e-9);
        const rW = Math.max(comp.params['r_winding'] ?? 0.5, 1e-4);
        const lDt = l / dt;
        const iPrev = this.indPrevI.get(comp.id) ?? 0;
        history.indStamps.set(comp.id, { rEq: lDt + rW, vHist: -lDt * iPrev });
      } else if (m.kind === 'Transformer') {
        const lMag = Math.max(comp.params['l_mag'] ?? 1.0, 1e-3);
        const gMag = dt / lMag;
        const iMagHist = this.xfmrMagPrevI.get(comp.id) ?? 0;
        history.xfmrStamps.set(comp.id, { gMag, iMagHist, dtSec: dt, lMag });
      } else if (m.kind === 'VoltageRegulator') {
        const profile = regulatorSolverProfile(m.model);
        const wasTsd = this.regThermalShutdown.get(comp.id) ?? false;
        const nextTsd = comp.tempC >= profile.tShutdownTripC ? true : comp.tempC <= profile.tShutdownRecoverC ? false : wasTsd;
        this.regThermalShutdown.set(comp.id, nextTsd);
        history.regThermalShutdown.set(comp.id, nextTsd);
      } else if (m.kind === 'SwitchingRegulator') {
        const profile = buckSolverProfile(m.model);
        const wasTsd = this.regThermalShutdown.get(comp.id) ?? false;
        const nextTsd = comp.tempC >= profile.tShutdownTripC ? true : comp.tempC <= profile.tShutdownRecoverC ? false : wasTsd;
        this.regThermalShutdown.set(comp.id, nextTsd);
        history.regThermalShutdown.set(comp.id, nextTsd);
      } else if (m.kind === 'Mosfet' && dtSec > 0) {
        const variant = getComponentVariant(comp.defId, comp.variantIndex);
        const cissF = Math.max(1e-12, (variant?.mosfetSpec?.cissPf ?? 1000) * 1e-12);
        const vPrev = this.mosGatePrevV.get(comp.id) ?? 0;
        const gCiss = cissF / dt;
        history.mosGateStamps?.set(comp.id, { gCiss, iCissEq: gCiss * vPrev });
      }
    }

    const hasUno = topology.components.some((c) => !c.damaged && c.defId === 'arduino_uno_r3');
    let bootstrapSol: DcSolution | null = null;
    if (hasUno && !this.lastSolution) {
      for (const comp of topology.components) {
        if (!comp.damaged && comp.defId === 'arduino_uno_r3') {
          const rt = this.getOrCreateUnoRuntime(comp.id, topology);
          history.unoSnapshots.set(comp.id, rt.electricalSnapshot());
        }
      }
      bootstrapSol = solveMnaNonlinear(topology, netlist, ws, history);
    }

    const refSol = this.lastSolution ?? bootstrapSol;
    for (const comp of topology.components) {
      if (comp.damaged || comp.defId !== 'arduino_uno_r3') continue;
      const rt = this.getOrCreateUnoRuntime(comp.id, topology);
      const prevUno = refSol?.unoTelemetry.get(comp.id);
      const vccPrev = prevUno ? Math.max(0, prevUno.v5v - prevUno.vGnd) : 0;
      const resetPrev = prevUno ? prevUno.inReset : true;
      const srcPrev = prevUno ? prevUno.powerSource : UnoPowerSource.Unpowered;
      if (dtSec > 0) rt.stepFirmware(dtSec, vccPrev, resetPrev, srcPrev);
      history.unoSnapshots.set(comp.id, rt.electricalSnapshot());
    }

    const sol = solveMnaNonlinear(topology, netlist, ws, history);
    this.timeSec = nextTime;
    this.timer555Q = new Map(sol.timer555NextQ);

    let scopeVoltage: number | null = null;
    for (const comp of topology.components) {
      if (comp.damaged) {
        this.capPrevV.delete(comp.id);
        this.indPrevI.delete(comp.id);
        this.xfmrMagPrevI.delete(comp.id);
        this.mosGatePrevV.delete(comp.id);
        this.motorBemf.delete(comp.id);
        continue;
      }
      const def = ComponentCatalog.byId(comp.defId);
      if (!def) continue;
      const reading = sol.componentReadings.get(comp.id);
      if (!reading) continue;

      if (def.electrical.model.kind === 'Capacitor') {
        const stamp = history.capStamps.get(comp.id);
        let vCNext = reading.voltageDrop;
        if (stamp && stamp.rEsr > 0) {
          if (stamp.rEsr * stamp.cFarads > stamp.dtSec) {
            vCNext = stamp.vCPrev + reading.currentAmps * (stamp.dtSec / stamp.cFarads);
          } else {
            vCNext = reading.voltageDrop - reading.currentAmps * stamp.rEsr;
          }
        }
        this.capPrevV.set(comp.id, vCNext);
      } else if (def.electrical.model.kind === 'Inductor') {
        this.indPrevI.set(comp.id, reading.currentAmps);
      } else if (def.electrical.model.kind === 'Transformer') {
        const xInfo = sol.transformerTelemetry.get(comp.id);
        if (xInfo) this.xfmrMagPrevI.set(comp.id, xInfo.iMagNext);
      } else if (def.electrical.model.kind === 'Mosfet') {
        if (reading.transistorState) {
          this.mosGatePrevV.set(comp.id, reading.transistorState.vbeOrVgs);
        }
      } else if (def.electrical.model.kind === 'DcMotor') {
        const rArm = Math.max(comp.params['r_armature'] ?? 3.5, 0.05);
        const targetBemf = Math.min(24, Math.max(-24, reading.voltageDrop - reading.currentAmps * rArm * 0.25)) * 0.55;
        const prevBemf = this.motorBemf.get(comp.id) ?? 0;
        const alpha = Math.min(0.35, Math.max(0.02, dt / 0.08));
        this.motorBemf.set(comp.id, prevBemf + alpha * (targetBemf - prevBemf));
        const omega = (reading.motorRpm * 2 * Math.PI) / 60;
        const prevAng = this.motorShaftAngleRad.get(comp.id) ?? 0;
        this.motorShaftAngleRad.set(comp.id, (prevAng + omega * dt) % (Math.PI * 2));
      } else if (def.electrical.model.kind === 'OscilloscopeProbe') {
        if (scopeVoltage === null) scopeVoltage = reading.voltageDrop;
      } else if (def.electrical.model.kind === 'ArduinoUnoR3') {
        const rt = this.unoRuntimes.get(comp.id);
        const u = sol.unoTelemetry.get(comp.id);
        if (rt && u) rt.recordElectricalFeedback({ ...u, vIn: u.vVin });
      }
    }

    if (scopeVoltage === null) {
      if (watchedComponent !== null) {
        const r = sol.componentReadings.get(watchedComponent);
        if (r) scopeVoltage = r.voltageDrop;
      } else {
        for (const [nid, v] of sol.nodeVoltages) {
          if (!netlist.isReferenceNet(nid)) {
            scopeVoltage = v;
            break;
          }
        }
      }
    }
    if (scopeVoltage !== null) {
      this.scope.push(this.timeSec, scopeVoltage);
    }

    this.lastSolution = sol;
    return sol;
  }

  stepWithThermal(
    elecDtSec: number,
    thermalDtSec: number,
    topology: TopologyStore,
    netlist: CompiledNetlist,
    ws: SolverWorkspace,
    watchedComponent: ComponentId | null = null,
    multimeterShunt: [NetId, NetId] | null = null,
    motionTarget: WorkspaceMotionTarget | null = null
  ): Array<{ id: ComponentId; designator: string }> {
    const sol = this.step(elecDtSec, topology, netlist, ws, watchedComponent, multimeterShunt, motionTarget);
    const failed = advanceComponentDamage(topology, sol, thermalDtSec);
    if (failed.length > 0) {
      this.step(0, topology, netlist, ws, watchedComponent, multimeterShunt, motionTarget);
    }
    return failed;
  }
}

export function advanceComponentDamage(
  topology: TopologyStore,
  sol: DcSolution,
  dtSec: number
): Array<{ id: ComponentId; designator: string }> {
  const dt = Math.min(600, Math.max(0, dtSec));
  if (dt <= 0) return [];
  const ambient = topology.ambientTempC;
  const newlyFailed: Array<{ id: ComponentId; designator: string }> = [];
  let damagedAnyNew = false;

  for (const c of topology.components) {
    const def = ComponentCatalog.byId(c.defId);
    if (!def) continue;
    const variant = getComponentVariant(c.defId, c.variantIndex);
    const baseThermal = applyVariantThermal(def.datasheet.thermal, variant);
    const effThermal = baseThermal
      ? effectiveThermalRatings(def.electrical.model, c.params, def.electrical.maxPowerWatts, baseThermal)
      : null;

    if (c.damaged) {
      c.tempC = (effThermal ? stepLumpedThermalC(c.tempC, ambient, 0, dt, effThermal) : null) ?? ambient;
      continue;
    }
    const reading = sol.componentReadings.get(c.id);
    if (!reading) continue;

    const vgsVolts = def.electrical.model.kind === 'Mosfet' ? (reading.transistorState?.vbeOrVgs ?? null) : null;
    const pDiss = componentDissipatedPowerWatts(c, def, reading);
    const nextTemp = (effThermal ? stepLumpedThermalC(c.tempC, ambient, pDiss, dt, effThermal) : null) ?? ambient;
    const stress = computeComponentStressThermal(
      def.electrical.model,
      c.params,
      def.electrical.maxPowerWatts,
      reading.voltageDrop,
      reading.currentAmps,
      reading.powerWatts,
      c.damage,
      c.damaged,
      nextTemp,
      ambient,
      effThermal,
      variant?.ratingOverrides ?? null,
      vgsVolts
    );

    if (stress) {
      const ratings = componentRatings(def.electrical.model, c.params, def.electrical.maxPowerWatts, variant?.ratingOverrides ?? null);
      const hardOvervoltage =
        (ratings?.maxVoltage != null &&
          (def.electrical.model.kind === 'Diode' || def.electrical.model.kind === 'SchottkyDiode' || def.electrical.model.kind === 'Led'
            ? reading.voltageDrop < -ratings.maxVoltage
            : def.electrical.model.kind === 'ZenerDiode'
            ? false
            : Math.abs(reading.voltageDrop) > ratings.maxVoltage)) ||
        (def.electrical.model.kind === 'Mosfet' &&
          ratings?.maxVgs != null &&
          vgsVolts !== null &&
          Math.abs(vgsVolts) > ratings.maxVgs);
      const hardFault = stress.reversePolarity || hardOvervoltage;
      const tjMax = effThermal?.tJunctionMaxC ?? null;
      const hasThermalMass = effThermal?.rThetaJaCPerW != null && effThermal?.cThJPerC != null && tjMax !== null;

      let nextDmg = c.damage;
      if (hardFault) {
        const excess = Math.min(10, Math.max(0.25, stress.utilization - 1));
        nextDmg = Math.min(1, c.damage + excess * dt * 0.5);
      } else if (def.electrical.model.kind === 'VoltageRegulator' || def.electrical.model.kind === 'SwitchingRegulator') {
        nextDmg = Math.max(0, c.damage - dt * 0.04);
      } else if (hasThermalMass && tjMax !== null) {
        if (nextTemp >= tjMax) {
          const rate = Math.min(8, Math.max(0.6, (nextTemp - tjMax) / 20 + 0.6));
          nextDmg = Math.min(1, c.damage + rate * dt);
        } else if (stress.utilization <= 1.0) {
          nextDmg = Math.max(0, c.damage - dt * 0.04);
        }
      } else if (stress.utilization > 1.0) {
        const excess = Math.min(10, Math.max(0.25, stress.utilization - 1));
        nextDmg = Math.min(1, c.damage + excess * dt * 0.5);
      } else {
        nextDmg = Math.max(0, c.damage - dt * 0.04);
      }

      c.damage = nextDmg;
      if (nextDmg >= 1.0) {
        c.damaged = true;
        damagedAnyNew = true;
        newlyFailed.push({ id: c.id, designator: c.designator });
      }
    }
    c.tempC = nextTemp;
  }

  if (damagedAnyNew) topology.bumpVersion();
  return newlyFailed;
}
