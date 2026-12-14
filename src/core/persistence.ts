import {
  BreadboardId,
  BreadboardKind,
  HoleId,
  breadboardFromLegacyKind,
  breadboardPersistenceCode,
  createBreadboard,
} from './breadboard';
import { ComponentCatalog } from './catalog';
import { rotFromDegrees } from './coord';
import { DEFAULT_AMBIENT_TEMP_C } from './datasheet';
import { clampSizeScale, validateParamValue } from './electrical';
import {
  defaultVariantIndex,
  getComponentVariant,
  legacyScaleToVariantIndex,
  variantIndexById,
} from './variants';
import {
  ComponentId,
  Endpoint,
  JunctionId,
  TopologyStore,
  WireColor,
  WireId,
  wireColorAsStr,
  wireColorFromStr,
} from './topology';

export const PROJECT_FORMAT_VERSION = 1;

function serializeEndpointObj(ep: Endpoint): unknown {
  switch (ep.kind) {
    case 'Terminal':
      return { kind: 'term', comp: ep.terminal.component, pin: ep.terminal.pin };
    case 'Junction':
      return { kind: 'junc', id: ep.id };
    case 'BreadboardHole':
      return { kind: 'hole', board: ep.hole.board, hole: ep.hole.hole };
  }
}

export function serializeTopology(topo: TopologyStore): string {
  const payload: Record<string, unknown> = {
    format: 'pixelcircuit-project',
    version: PROJECT_FORMAT_VERSION,
    ambient_temp_c: Number(topo.ambientTempC.toFixed(2)),
    breadboards: topo.breadboards.map((bb) => ({
      id: bb.id,
      kind: breadboardPersistenceCode(bb.kind),
      designator: bb.designator,
      x: bb.origin.x,
      y: bb.origin.y,
      rot: bb.rotation,
      locked: bb.locked,
    })),
    components: topo.components.map((comp) => {
      const variant = getComponentVariant(comp.defId, comp.variantIndex);
      return {
        id: comp.id,
        def_id: comp.defId,
        designator: comp.designator,
        x: comp.origin.x,
        y: comp.origin.y,
        rot: comp.rotation,
        size_scale: Number(comp.sizeScale.toFixed(2)),
        variant_idx: comp.variantIndex,
        variant_id: variant?.id ?? null,
        locked: comp.locked,
        locked_board: comp.lockedBoard,
        damage: Number(comp.damage.toFixed(4)),
        damaged: comp.damaged,
        temp_c: Number(comp.tempC.toFixed(3)),
        params: { ...comp.params },
      };
    }),
    junctions: topo.junctions.map((j) => ({
      id: j.id,
      x: j.pos.x,
      y: j.pos.y,
    })),
    wires: topo.wires.map((w) => ({
      id: w.id,
      a: serializeEndpointObj(w.a),
      b: serializeEndpointObj(w.b),
      color: wireColorAsStr(w.color),
      waypoints: w.waypoints.map((wp) => [wp.x, wp.y]),
    })),
  };

  if (topo.mcuPrograms.length > 0) {
    payload.mcu_programs = topo.mcuPrograms.map((p) => ({
      comp: p.componentId,
      example_id: p.exampleId,
      sketch_source: p.sketchSource,
      firmware_hex: p.firmwareHex,
    }));
  }

  return `${JSON.stringify(payload, null, 2)}\n`;
}

function parseEndpoint(raw: unknown): Endpoint {
  if (!raw || typeof raw !== 'object') {
    throw new Error('Invalid endpoint object');
  }
  const m = raw as Record<string, unknown>;
  const kind = m.kind;
  if (kind === 'term') {
    if (typeof m.comp !== 'number' || typeof m.pin !== 'number') {
      throw new Error('Invalid terminal endpoint');
    }
    return { kind: 'Terminal', terminal: { component: Math.trunc(m.comp), pin: Math.trunc(m.pin) } };
  }
  if (kind === 'junc') {
    if (typeof m.id !== 'number') {
      throw new Error('Invalid junction endpoint');
    }
    return { kind: 'Junction', id: Math.trunc(m.id) };
  }
  if (kind === 'hole') {
    if (typeof m.board !== 'number' || typeof m.hole !== 'number') {
      throw new Error('Invalid breadboard hole endpoint');
    }
    return {
      kind: 'BreadboardHole',
      hole: { board: Math.trunc(m.board) as BreadboardId, hole: Math.trunc(m.hole) as HoleId },
    };
  }
  throw new Error(`Unknown endpoint kind: ${String(kind)}`);
}

function parseEntityTransform(
  m: Record<string, unknown>,
  isLegacyV1: boolean,
  entity: string
): { x: number; y: number; rot: ReturnType<typeof rotFromDegrees> } {
  if (isLegacyV1) {
    const origin = m.origin;
    if (!Array.isArray(origin) || origin.length !== 2) {
      throw new Error(`${entity} origin must have 2 elements`);
    }
    const x = Number(origin[0]);
    const y = Number(origin[1]);
    if (!Number.isFinite(x) || !Number.isFinite(y)) {
      throw new Error(`${entity} origin coordinates invalid`);
    }
    const rotDeg = typeof m.rotation === 'number' ? m.rotation : 0;
    return { x: Math.trunc(x), y: Math.trunc(y), rot: rotFromDegrees(rotDeg) };
  }
  const x = m.x;
  const y = m.y;
  if (typeof x !== 'number' || typeof y !== 'number' || !Number.isFinite(x) || !Number.isFinite(y)) {
    throw new Error(`Missing or invalid ${entity} x/y`);
  }
  const rotDeg = typeof m.rot === 'number' ? m.rot : 0;
  return { x: Math.trunc(x), y: Math.trunc(y), rot: rotFromDegrees(rotDeg) };
}

function bumpCounter(topo: TopologyStore, prefix: string, designator: string): void {
  if (designator.startsWith(prefix)) {
    const num = Number(designator.slice(prefix.length));
    if (Number.isInteger(num) && num > (topo.designatorCounters[prefix] ?? 0)) {
      topo.designatorCounters[prefix] = num;
      return;
    }
  }
  topo.designatorCounters[prefix] = (topo.designatorCounters[prefix] ?? 0) + 1;
}

export function deserializeTopology(raw: string): TopologyStore {
  let obj: unknown;
  try {
    obj = JSON.parse(raw);
  } catch (e) {
    throw new Error(`Invalid JSON project file: ${(e as Error).message}`);
  }
  if (!obj || typeof obj !== 'object' || Array.isArray(obj)) {
    throw new Error('Expected JSON object at project root');
  }
  const root = obj as Record<string, unknown>;

  const versionNum = root.version;
  if (
    typeof versionNum !== 'number' ||
    !Number.isFinite(versionNum) ||
    !Number.isInteger(versionNum) ||
    versionNum < 0
  ) {
    throw new Error(`Missing or unsupported project version: ${String(versionNum)}`);
  }

  let isLegacyV1 = false;
  if (root.format !== undefined) {
    if (typeof root.format !== 'string') {
      throw new Error('Invalid project format header');
    }
    if (root.format !== 'pixelcircuit-project') {
      throw new Error(`Unsupported project format: ${root.format}`);
    }
    if (versionNum !== PROJECT_FORMAT_VERSION) {
      throw new Error(`Unsupported project version: ${versionNum}`);
    }
  } else {
    if (versionNum !== 1) {
      throw new Error(`Unsupported project version: ${versionNum}`);
    }
    isLegacyV1 = true;
  }

  const topo = new TopologyStore();

  if (root.ambient_temp_c !== undefined) {
    const amb = root.ambient_temp_c;
    if (typeof amb !== 'number' || !Number.isFinite(amb)) {
      throw new Error('Invalid ambient_temp_c in project file');
    }
    const err = topo.setAmbientTempValidated(amb);
    if (err) throw new Error(err);
  } else {
    topo.setAmbientTempC(DEFAULT_AMBIENT_TEMP_C);
  }

  if (Array.isArray(root.breadboards)) {
    for (const item of root.breadboards) {
      if (!item || typeof item !== 'object') throw new Error('Invalid breadboard entry');
      const m = item as Record<string, unknown>;
      if (typeof m.id !== 'number') throw new Error('Missing breadboard id');
      const id = Math.trunc(m.id) as BreadboardId;
      const kind = typeof m.kind === 'string' ? breadboardFromLegacyKind(m.kind) : BreadboardKind.Board400;
      const designator = typeof m.designator === 'string' ? m.designator : 'BB1';
      const { x, y, rot } = parseEntityTransform(m, isLegacyV1, 'bb');
      const locked = Boolean(m.locked);
      const bb = createBreadboard(id, kind, designator, { x, y }, rot, locked);
      topo.breadboards.push(bb);
      if (id >= topo.nextBreadboardId) topo.nextBreadboardId = id + 1;
      bumpCounter(topo, 'BB', designator);
    }
  }

  if (Array.isArray(root.components)) {
    for (const item of root.components) {
      if (!item || typeof item !== 'object') throw new Error('Invalid component entry');
      const m = item as Record<string, unknown>;
      if (typeof m.id !== 'number') throw new Error('Missing component id');
      const id = Math.trunc(m.id) as ComponentId;
      const defIdRaw = m.def_id;
      if (typeof defIdRaw !== 'string') throw new Error('Missing component def_id');
      const def = ComponentCatalog.byId(defIdRaw);
      if (!def) {
        throw new Error(`Unknown component definition: ${defIdRaw}`);
      }
      const designator = typeof m.designator === 'string' ? m.designator : def.shortCode;
      const { x, y, rot } = parseEntityTransform(m, isLegacyV1, 'comp');
      const rawScale = typeof m.size_scale === 'number' ? m.size_scale : 1.0;
      const sizeScale = clampSizeScale(
        def.electrical.model,
        def.footprint.pins.length,
        rawScale
      );
      let variantIndex = defaultVariantIndex(def.id);
      if (typeof m.variant_id === 'string') {
        const byId = variantIndexById(def.id, m.variant_id);
        if (byId !== null) variantIndex = byId;
      } else if (typeof m.variant_idx === 'number' && Number.isInteger(m.variant_idx)) {
        variantIndex = Math.max(0, m.variant_idx);
      } else if (Math.abs(rawScale - 1.0) > 0.05) {
        variantIndex = legacyScaleToVariantIndex(def.id, sizeScale);
      }
      const locked = Boolean(m.locked);
      const lockedBoard =
        typeof m.locked_board === 'number' ? (Math.trunc(m.locked_board) as BreadboardId) : null;
      const rawDmg = typeof m.damage === 'number' && Number.isFinite(m.damage) ? m.damage : 0;
      const damage = Math.min(1, Math.max(0, rawDmg));
      const damaged = Boolean(m.damaged) || damage >= 1.0;

      let tempC = topo.ambientTempC;
      if (m.temp_c !== undefined) {
        const t = m.temp_c;
        if (typeof t !== 'number' || !Number.isFinite(t) || t < -100 || t > 600) {
          throw new Error(`Invalid temperature 'temp_c' on component '${def.id}'`);
        }
        tempC = t;
      }

      const params: Record<string, number> = {};
      for (const spec of def.electrical.params) {
        params[spec.key] = spec.defaultValue;
      }
      if (m.params && typeof m.params === 'object' && !Array.isArray(m.params)) {
        const pObj = m.params as Record<string, unknown>;
        const isCap = def.electrical.model.kind === 'Capacitor';
        for (const spec of def.electrical.params) {
          if (pObj[spec.key] !== undefined) {
            const val = pObj[spec.key];
            if (typeof val !== 'number' || !Number.isFinite(val)) {
              throw new Error(
                `Invalid numeric parameter '${spec.key}' on component '${def.id}'`
              );
            }
            if (isCap) {
              const err = validateParamValue(spec, val);
              if (err) throw new Error(err);
            }
            params[spec.key] = val;
          }
        }
      }

      topo.components.push({
        id,
        defId: def.id,
        designator,
        origin: { x, y },
        rotation: rot,
        params,
        sizeScale,
        variantIndex,
        locked,
        lockedBoard,
        damage,
        damaged,
        tempC,
      });
      if (id >= topo.nextComponentId) topo.nextComponentId = id + 1;
      bumpCounter(topo, def.shortCode, designator);
    }
  }

  if (Array.isArray(root.junctions)) {
    for (const item of root.junctions) {
      if (!item || typeof item !== 'object') throw new Error('Invalid junction entry');
      const m = item as Record<string, unknown>;
      if (typeof m.id !== 'number') throw new Error('Missing junction id');
      const id = Math.trunc(m.id) as JunctionId;
      let x: number;
      let y: number;
      if (isLegacyV1 && m.x === undefined) {
        const arr = (m.pos ?? m.origin) as unknown;
        if (!Array.isArray(arr) || arr.length !== 2) {
          throw new Error('junc pos must have 2 elements');
        }
        x = Math.trunc(Number(arr[0]));
        y = Math.trunc(Number(arr[1]));
      } else {
        if (typeof m.x !== 'number' || typeof m.y !== 'number') {
          throw new Error('Missing junction x/y');
        }
        x = Math.trunc(m.x);
        y = Math.trunc(m.y);
      }
      topo.junctions.push({ id, pos: { x, y } });
      if (id >= topo.nextJunctionId) topo.nextJunctionId = id + 1;
    }
  }

  if (Array.isArray(root.wires)) {
    for (const item of root.wires) {
      if (!item || typeof item !== 'object') throw new Error('Invalid wire entry');
      const m = item as Record<string, unknown>;
      if (typeof m.id !== 'number') throw new Error('Missing wire id');
      const id = Math.trunc(m.id) as WireId;
      const a = parseEndpoint(m.a);
      const b = parseEndpoint(m.b);
      const color: WireColor =
        typeof m.color === 'string' ? wireColorFromStr(m.color) : WireColor.Signal;
      const waypoints: { x: number; y: number }[] = [];
      if (Array.isArray(m.waypoints)) {
        for (const wp of m.waypoints) {
          if (Array.isArray(wp) && wp.length >= 2) {
            waypoints.push({ x: Math.trunc(Number(wp[0])), y: Math.trunc(Number(wp[1])) });
          }
        }
      }
      topo.wires.push({ id, a, b, waypoints, color });
      if (id >= topo.nextWireId) topo.nextWireId = id + 1;
    }
  }

  if (Array.isArray(root.mcu_programs)) {
    for (const item of root.mcu_programs) {
      if (!item || typeof item !== 'object') throw new Error('Invalid mcu_program entry');
      const m = item as Record<string, unknown>;
      if (typeof m.comp !== 'number') throw new Error('Missing mcu comp id');
      topo.mcuPrograms.push({
        componentId: Math.trunc(m.comp),
        sketchSource: typeof m.sketch_source === 'string' ? m.sketch_source : '',
        firmwareHex: typeof m.firmware_hex === 'string' ? m.firmware_hex : '',
        exampleId: typeof m.example_id === 'string' ? m.example_id : null,
      });
    }
  }

  topo.bumpVersion();
  return topo;
}
