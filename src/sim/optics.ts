import { ComponentCatalog } from '../core/catalog';
import { Rotation } from '../core/coord';
import { TransducerKind, ledColorRgb } from '../core/electrical';
import { ComponentId, ComponentInstance, TopologyStore, componentBounds } from '../core/topology';
import { getComponentVariant } from '../core/variants';

export interface WorldPointF {
  x: number;
  y: number;
}

export interface WorkspaceMotionTarget {
  active: boolean;
  pos: WorldPointF;
  vx: number;
  vy: number;
  speedGridPerSec: number;
}

export function createDefaultMotionTarget(): WorkspaceMotionTarget {
  return {
    active: false,
    pos: { x: 8.0, y: -4.0 },
    vx: 0.0,
    vy: 0.0,
    speedGridPerSec: 0.0,
  };
}

export interface LedOpticalBeam {
  componentId: ComponentId;
  origin: WorldPointF;
  dirAngleRad: number;
  halfAngleDeg: number;
  intensityMcd: number;
  brightness: number;
  maxRangeGrid: number;
  colorRgb: [number, number, number];
}

export interface PirSensorRuntime {
  componentId: ComponentId;
  origin: WorldPointF;
  dirAngleRad: number;
  halfAngleRad: number;
  rangeGrid: number;
  triggered: boolean;
  holdTimerSec: number;
  detectedLabel: string | null;
}

export interface OpticalMotionRuntime {
  componentId: ComponentId;
  origin: WorldPointF;
  dirAngleRad: number;
  halfAngleRad: number;
  rangeGrid: number;
  reflectancePct: number;
  doHigh: boolean;
  detectedLabel: string | null;
}

export interface OpticalEnvironmentSnapshot {
  ledBeams: LedOpticalBeam[];
  ldrAmbientPct: Map<ComponentId, number>;
  ldrOpticalPct: Map<ComponentId, number>;
  ldrEffectivePct: Map<ComponentId, number>;
  pirStates: Map<ComponentId, PirSensorRuntime>;
  opticalMotionStates: Map<ComponentId, OpticalMotionRuntime>;
}

export function emptyOpticalSnapshot(): OpticalEnvironmentSnapshot {
  return {
    ledBeams: [],
    ldrAmbientPct: new Map(),
    ldrOpticalPct: new Map(),
    ldrEffectivePct: new Map(),
    pirStates: new Map(),
    opticalMotionStates: new Map(),
  };
}

function rotationToAngleRad(rot: Rotation): number {
  switch (rot) {
    case Rotation.Deg0:
      return 0;
    case Rotation.Deg90:
      return Math.PI * 0.5;
    case Rotation.Deg180:
      return Math.PI;
    case Rotation.Deg270:
      return -Math.PI * 0.5;
  }
}

export function componentCenterWorld(comp: ComponentInstance): WorldPointF {
  const def = ComponentCatalog.byId(comp.defId);
  if (!def) return { x: comp.origin.x, y: comp.origin.y };
  const b = componentBounds(def, comp);
  return {
    x: (b.minX + b.maxX) * 0.5,
    y: (b.minY + b.maxY) * 0.5,
  };
}

function normalizeAngleDiff(a: number, b: number): number {
  let d = a - b;
  while (d > Math.PI) d -= Math.PI * 2;
  while (d < -Math.PI) d += Math.PI * 2;
  return Math.abs(d);
}

/**
 * Slab-method ray-vs-AABB intersection for 2D grid segment P0 -> P1.
 * Returns true if segment intersects expanded opaque obstacle rect strictly between t in (0.08, 0.92).
 */
function segmentIntersectsRect(
  p0: WorldPointF,
  p1: WorldPointF,
  rx: number,
  ry: number,
  rw: number,
  rh: number
): boolean {
  const minX = rx - 0.15;
  const maxX = rx + rw - 0.85;
  const minY = ry - 0.15;
  const maxY = ry + rh - 0.85;
  const dx = p1.x - p0.x;
  const dy = p1.y - p0.y;

  let tMin = 0.08;
  let tMax = 0.92;

  if (Math.abs(dx) < 1e-8) {
    if (p0.x < minX || p0.x > maxX) return false;
  } else {
    const invDx = 1.0 / dx;
    let t1 = (minX - p0.x) * invDx;
    let t2 = (maxX - p0.x) * invDx;
    if (t1 > t2) [t1, t2] = [t2, t1];
    tMin = Math.max(tMin, t1);
    tMax = Math.min(tMax, t2);
    if (tMin > tMax) return false;
  }

  if (Math.abs(dy) < 1e-8) {
    if (p0.y < minY || p0.y > maxY) return false;
  } else {
    const invDy = 1.0 / dy;
    let t1 = (minY - p0.y) * invDy;
    let t2 = (maxY - p0.y) * invDy;
    if (t1 > t2) [t1, t2] = [t2, t1];
    tMin = Math.max(tMin, t1);
    tMax = Math.min(tMax, t2);
    if (tMin > tMax) return false;
  }

  return tMax >= tMin;
}

function isOpaqueObstacle(defId: string): boolean {
  if (defId === 'ground') return false;
  if (defId.startsWith('breadboard_')) return false;
  if (defId.startsWith('led_')) return false;
  if (defId === 'ldr_sensor') return false;
  if (defId === 'resistor') return false;
  return true;
}

export interface SimpleReadingLookup {
  ledBrightness?: number;
  motorRpm?: number;
}

export function evaluateOpticalAndMotionEnvironment(
  topology: TopologyStore,
  readings: Map<ComponentId, SimpleReadingLookup>,
  motionTarget: WorkspaceMotionTarget,
  prevPirHoldTimers: Map<ComponentId, number>,
  dtSec: number
): OpticalEnvironmentSnapshot {
  const snap = emptyOpticalSnapshot();
  const obstacles: Array<{ id: ComponentId; x: number; y: number; w: number; h: number }> = [];
  const motors: Array<{ id: ComponentId; pos: WorldPointF; rpm: number }> = [];

  for (const comp of topology.components) {
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) continue;
    const center = componentCenterWorld(comp);

    if (isOpaqueObstacle(comp.defId)) {
      const b = componentBounds(def, comp);
      obstacles.push({
        id: comp.id,
        x: b.minX,
        y: b.minY,
        w: b.maxX - b.minX + 1,
        h: b.maxY - b.minY + 1,
      });
    }

    if (def.electrical.model.kind === 'DcMotor') {
      const r = readings.get(comp.id);
      motors.push({ id: comp.id, pos: center, rpm: r?.motorRpm ?? 0 });
    }

    if (def.electrical.model.kind === 'Led' && !comp.damaged) {
      const r = readings.get(comp.id);
      const brightness = Math.max(0, r?.ledBrightness ?? 0);
      if (brightness > 0.02) {
        const variant = getComponentVariant(comp.defId, comp.variantIndex);
        const opt = variant?.opticalProfile ?? {
          luminousIntensityMcd: 1400,
          viewingHalfAngleDeg: 25,
          wavelengthNm: 630,
          lensType: 'diffused' as const,
        };
        const dirAngleRad = rotationToAngleRad(comp.rotation);
        const intensityMcd = opt.luminousIntensityMcd * brightness;
        const maxRangeGrid = Math.min(22, 3.5 + Math.sqrt(intensityMcd / 120.0) * 1.4);
        snap.ledBeams.push({
          componentId: comp.id,
          origin: center,
          dirAngleRad,
          halfAngleDeg: opt.viewingHalfAngleDeg,
          intensityMcd,
          brightness,
          maxRangeGrid,
          colorRgb: ledColorRgb(def.electrical.model.color),
        });
      }
    }
  }

  // Evaluate LED -> LDR optical coupling with inverse-square falloff, angular dome weighting, & AABB occlusion
  for (const comp of topology.components) {
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) continue;
    const model = def.electrical.model;

    if (model.kind === 'SensorActuator' && model.transducer === TransducerKind.Photoresistor) {
      const ldrCenter = componentCenterWorld(comp);
      const ambientPct = Math.max(0, Math.min(100, comp.params['illumination'] ?? 60));
      let opticalGain = 0;

      for (const beam of snap.ledBeams) {
        const dx = ldrCenter.x - beam.origin.x;
        const dy = ldrCenter.y - beam.origin.y;
        const dist = Math.hypot(dx, dy);
        if (dist > beam.maxRangeGrid) continue;

        let occluded = false;
        for (const obs of obstacles) {
          if (obs.id === comp.id || obs.id === beam.componentId) continue;
          if (segmentIntersectsRect(beam.origin, ldrCenter, obs.x, obs.y, obs.w, obs.h)) {
            occluded = true;
            break;
          }
        }
        if (occluded) continue;

        // Dome LED radiates strongly upward + laterally; narrow beam adds directional boost
        const angleToLdr = Math.atan2(dy, dx);
        const angleOff = normalizeAngleDiff(angleToLdr, beam.dirAngleRad);
        const halfRad = (beam.halfAngleDeg * Math.PI) / 180;
        const angularWeight =
          angleOff <= halfRad
            ? 1.0
            : Math.max(0.28, Math.cos(Math.min(Math.PI * 0.5, (angleOff - halfRad) * 0.75)));
        const falloff = 1.0 / (1.0 + 0.14 * dist * dist);
        const luxFactor = Math.min(2.2, Math.sqrt(beam.intensityMcd / 900.0));
        opticalGain += 72.0 * angularWeight * falloff * luxFactor;
      }

      const opticalClamped = Math.min(100, opticalGain);
      const effectivePct = Math.min(100, ambientPct + opticalClamped);
      snap.ldrAmbientPct.set(comp.id, ambientPct);
      snap.ldrOpticalPct.set(comp.id, opticalClamped);
      snap.ldrEffectivePct.set(comp.id, effectivePct);
    } else if (model.kind === 'SensorActuator' && model.transducer === TransducerKind.PirMotion) {
      const origin = componentCenterWorld(comp);
      const variant = getComponentVariant(comp.defId, comp.variantIndex);
      const manual = (comp.params['motion_target'] ?? 0) >= 0.5;
      const rangeGrid = Math.max(2, comp.params['range_grid'] ?? 14);
      const sensitivity = Math.max(10, Math.min(100, comp.params['sensitivity_pct'] ?? 75));
      const halfAngleDeg = variant?.opticalProfile?.viewingHalfAngleDeg ?? 55;
      const halfAngleRad = (halfAngleDeg * Math.PI) / 180;
      // Sensor cone points South (+Y) at Deg0, rotating CW
      const dirAngleRad = rotationToAngleRad(comp.rotation) + Math.PI * 0.5;

      let detectedLabel: string | null = manual ? 'Manual Test' : null;
      if (!detectedLabel && motionTarget.active) {
        const dx = motionTarget.pos.x - origin.x;
        const dy = motionTarget.pos.y - origin.y;
        const dist = Math.hypot(dx, dy);
        const ang = normalizeAngleDiff(Math.atan2(dy, dx), dirAngleRad);
        const minSpeed = 0.08 * (1.25 - sensitivity / 100.0);
        if (dist <= rangeGrid && ang <= halfAngleRad && (motionTarget.speedGridPerSec >= minSpeed || dist <= rangeGrid * 0.85)) {
          detectedLabel = `Target (${dist.toFixed(1)}u)`;
        }
      }

      const prevHold = prevPirHoldTimers.get(comp.id) ?? 0;
      let holdTimer = prevHold;
      if (detectedLabel !== null) {
        holdTimer = 1.8; // HC-SR501 realistic minimum hold window
      } else if (dtSec > 0) {
        holdTimer = Math.max(0, prevHold - dtSec);
      }
      const triggered = detectedLabel !== null || holdTimer > 0;
      snap.pirStates.set(comp.id, {
        componentId: comp.id,
        origin,
        dirAngleRad,
        halfAngleRad,
        rangeGrid,
        triggered,
        holdTimerSec: holdTimer,
        detectedLabel,
      });
    } else if (model.kind === 'SensorActuator' && model.transducer === TransducerKind.OpticalMotion) {
      const origin = componentCenterWorld(comp);
      const variant = getComponentVariant(comp.defId, comp.variantIndex);
      const manual = (comp.params['manual_target'] ?? 0) >= 0.5;
      const rangeGrid = Math.max(1.5, comp.params['range_grid'] ?? 8);
      const thresholdPct = Math.max(5, Math.min(95, comp.params['threshold_pct'] ?? 40));
      const halfAngleDeg = variant?.opticalProfile?.viewingHalfAngleDeg ?? 25;
      const halfAngleRad = (halfAngleDeg * Math.PI) / 180;
      const dirAngleRad = rotationToAngleRad(comp.rotation) + Math.PI * 0.5;

      let reflectancePct = manual ? 92 : 4;
      let detectedLabel: string | null = manual ? 'Manual Target' : null;

      if (motionTarget.active) {
        const dx = motionTarget.pos.x - origin.x;
        const dy = motionTarget.pos.y - origin.y;
        const dist = Math.hypot(dx, dy);
        const ang = normalizeAngleDiff(Math.atan2(dy, dx), dirAngleRad);
        if (dist <= rangeGrid && ang <= halfAngleRad) {
          const refl = 95 * (1.0 - Math.min(0.92, (dist / rangeGrid) * 0.82));
          if (refl > reflectancePct) {
            reflectancePct = refl;
            detectedLabel = `Puck (${dist.toFixed(1)}u)`;
          }
        }
      }

      // Detect spinning DC motor shafts (tachometer reflective marker pulse)
      for (const m of motors) {
        if (Math.abs(m.rpm) < 30) continue;
        const dx = m.pos.x - origin.x;
        const dy = m.pos.y - origin.y;
        const dist = Math.hypot(dx, dy);
        const ang = normalizeAngleDiff(Math.atan2(dy, dx), dirAngleRad);
        if (dist <= rangeGrid && ang <= halfAngleRad) {
          const rpmNorm = Math.min(1.0, Math.abs(m.rpm) / 4000.0);
          const motorRefl = (60 + 36 * rpmNorm) * (1.0 - Math.min(0.65, (dist / rangeGrid) * 0.5));
          if (motorRefl > reflectancePct) {
            reflectancePct = motorRefl;
            detectedLabel = `Motor ${Math.abs(m.rpm).toFixed(0)} RPM`;
          }
        }
      }

      const doHigh = reflectancePct >= thresholdPct;
      snap.opticalMotionStates.set(comp.id, {
        componentId: comp.id,
        origin,
        dirAngleRad,
        halfAngleRad,
        rangeGrid,
        reflectancePct,
        doHigh,
        detectedLabel,
      });
    }
  }

  return snap;
}
