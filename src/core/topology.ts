import {
  BreadboardId,
  BreadboardInstance,
  BreadboardKind,
  HoleId,
  breadboardHoleAtWorldPos,
  breadboardHoleWorldPos,
  breadboardWorldBounds,
  createBreadboard,
} from './breadboard';
import { ComponentCatalog, ComponentDef } from './catalog';
import { GridPos, GridRect, Rotation, gridRectContains, rotateCW } from './coord';
import { AMBIENT_TEMP_MAX_C, AMBIENT_TEMP_MIN_C, DEFAULT_AMBIENT_TEMP_C } from './datasheet';
import { clampSizeScale } from './electrical';
import { PinId, worldBoundsExact, worldBoundsScaled, worldPinPosExact, worldPinPosScaled } from './geometry';
import {
  applyVariantFootprint,
  defaultVariantIndex,
  getComponentVariant,
  hasVariants,
  legacyScaleToVariantIndex,
  variantsForDef,
} from './variants';

export type ComponentId = number;
export type JunctionId = number;
export type WireId = number;

export interface TerminalRef {
  component: ComponentId;
  pin: PinId;
}

export interface BreadboardHoleRef {
  board: BreadboardId;
  hole: HoleId;
}

export type Endpoint =
  | { kind: 'Terminal'; terminal: TerminalRef }
  | { kind: 'Junction'; id: JunctionId }
  | { kind: 'BreadboardHole'; hole: BreadboardHoleRef };

export function endpointKey(ep: Endpoint): string {
  switch (ep.kind) {
    case 'Terminal':
      return `T:${ep.terminal.component}:${ep.terminal.pin}`;
    case 'Junction':
      return `J:${ep.id}`;
    case 'BreadboardHole':
      return `H:${ep.hole.board}:${ep.hole.hole}`;
  }
}

export function endpointsEqual(a: Endpoint, b: Endpoint): boolean {
  return endpointKey(a) === endpointKey(b);
}

export enum WireColor {
  Signal = 'Signal',
  Red = 'Red',
  Black = 'Black',
  Yellow = 'Yellow',
  Green = 'Green',
  Blue = 'Blue',
  Orange = 'Orange',
}

export const ALL_WIRE_COLORS: WireColor[] = [
  WireColor.Signal,
  WireColor.Red,
  WireColor.Black,
  WireColor.Yellow,
  WireColor.Green,
  WireColor.Blue,
  WireColor.Orange,
];

export function wireColorRgb(c: WireColor): [number, number, number] {
  switch (c) {
    case WireColor.Signal:
      return [72, 199, 255];
    case WireColor.Red:
      return [239, 68, 68];
    case WireColor.Black:
      return [94, 106, 128];
    case WireColor.Yellow:
      return [245, 196, 48];
    case WireColor.Green:
      return [34, 197, 94];
    case WireColor.Blue:
      return [59, 130, 246];
    case WireColor.Orange:
      return [249, 115, 22];
  }
}

export function wireColorHex(c: WireColor): string {
  const [r, g, b] = wireColorRgb(c);
  return `#${r.toString(16).padStart(2, '0')}${g.toString(16).padStart(2, '0')}${b.toString(16).padStart(2, '0')}`;
}

export function wireColorLabel(c: WireColor): string {
  return c === WireColor.Signal ? 'Cyan' : c;
}

export function wireColorAsStr(c: WireColor): string {
  return c.toLowerCase();
}

export function wireColorFromStr(s: string): WireColor {
  switch (s.toLowerCase()) {
    case 'red':
      return WireColor.Red;
    case 'black':
      return WireColor.Black;
    case 'yellow':
      return WireColor.Yellow;
    case 'green':
      return WireColor.Green;
    case 'blue':
      return WireColor.Blue;
    case 'orange':
      return WireColor.Orange;
    default:
      return WireColor.Signal;
  }
}

export interface ComponentInstance {
  id: ComponentId;
  defId: string;
  designator: string;
  origin: GridPos;
  rotation: Rotation;
  params: Record<string, number>;
  sizeScale: number;
  variantIndex: number;
  locked: boolean;
  lockedBoard: BreadboardId | null;
  damage: number;
  damaged: boolean;
  tempC: number;
}

export function componentFootprint(def: ComponentDef, comp: Pick<ComponentInstance, 'defId' | 'variantIndex'>) {
  const variant = getComponentVariant(comp.defId, comp.variantIndex);
  return applyVariantFootprint(def.footprint, variant);
}

export function componentBounds(def: ComponentDef, comp: Pick<ComponentInstance, 'defId' | 'variantIndex' | 'origin' | 'rotation' | 'sizeScale'>): GridRect {
  const fp = componentFootprint(def, comp);
  if (hasVariants(comp.defId)) {
    return worldBoundsExact(fp, comp.origin, comp.rotation);
  }
  return worldBoundsScaled(fp, comp.origin, comp.rotation, comp.sizeScale);
}

export function componentPinWorldPos(
  def: ComponentDef,
  comp: Pick<ComponentInstance, 'defId' | 'variantIndex' | 'origin' | 'rotation' | 'sizeScale'>,
  pinId: PinId
): GridPos | null {
  const fp = componentFootprint(def, comp);
  if (hasVariants(comp.defId)) {
    return worldPinPosExact(fp, comp.origin, comp.rotation, pinId);
  }
  return worldPinPosScaled(fp, comp.origin, comp.rotation, comp.sizeScale, pinId);
}

export interface Junction {
  id: JunctionId;
  pos: GridPos;
}

export interface WireSegment {
  id: WireId;
  a: Endpoint;
  b: Endpoint;
  waypoints: GridPos[];
  color: WireColor;
}

export interface PersistedMcuProgram {
  componentId: ComponentId;
  sketchSource: string;
  firmwareHex: string;
  exampleId: string | null;
}

export class TopologyStore {
  nextComponentId = 1;
  nextBreadboardId = 1;
  nextJunctionId = 1;
  nextWireId = 1;
  ambientTempC: number = DEFAULT_AMBIENT_TEMP_C;
  breadboards: BreadboardInstance[] = [];
  components: ComponentInstance[] = [];
  junctions: Junction[] = [];
  wires: WireSegment[] = [];
  mcuPrograms: PersistedMcuProgram[] = [];
  designatorCounters: Record<string, number> = {};
  version = 1;

  clone(): TopologyStore {
    const c = new TopologyStore();
    c.nextComponentId = this.nextComponentId;
    c.nextBreadboardId = this.nextBreadboardId;
    c.nextJunctionId = this.nextJunctionId;
    c.nextWireId = this.nextWireId;
    c.ambientTempC = this.ambientTempC;
    c.breadboards = this.breadboards.map((b) => ({ ...b, origin: { ...b.origin } }));
    c.components = this.components.map((comp) => ({
      ...comp,
      origin: { ...comp.origin },
      params: { ...comp.params },
    }));
    c.junctions = this.junctions.map((j) => ({ ...j, pos: { ...j.pos } }));
    c.wires = this.wires.map((w) => ({
      ...w,
      a: structuredClone(w.a),
      b: structuredClone(w.b),
      waypoints: w.waypoints.map((p) => ({ ...p })),
    }));
    c.mcuPrograms = this.mcuPrograms.map((p) => ({ ...p }));
    c.designatorCounters = { ...this.designatorCounters };
    c.version = this.version;
    return c;
  }

  bumpVersion(): void {
    this.version++;
  }

  setAmbientTempC(tempC: number): void {
    if (!Number.isFinite(tempC)) return;
    this.ambientTempC = Math.min(AMBIENT_TEMP_MAX_C, Math.max(AMBIENT_TEMP_MIN_C, tempC));
    this.bumpVersion();
  }

  setAmbientTempValidated(tempC: number): string | null {
    if (!Number.isFinite(tempC) || tempC < AMBIENT_TEMP_MIN_C || tempC > AMBIENT_TEMP_MAX_C) {
      return `Invalid ambient temperature ${tempC} C (allowed range -40..125 C).`;
    }
    this.ambientTempC = tempC;
    this.bumpVersion();
    return null;
  }

  setMcuProgram(
    componentId: ComponentId,
    sketchSource: string,
    firmwareHex: string,
    exampleId: string | null
  ): void {
    const existing = this.mcuPrograms.find((p) => p.componentId === componentId);
    if (existing) {
      existing.sketchSource = sketchSource;
      existing.firmwareHex = firmwareHex;
      existing.exampleId = exampleId;
    } else {
      this.mcuPrograms.push({ componentId, sketchSource, firmwareHex, exampleId });
    }
    this.bumpVersion();
  }

  getMcuProgram(componentId: ComponentId): PersistedMcuProgram | undefined {
    return this.mcuPrograms.find((p) => p.componentId === componentId);
  }

  getComponent(id: ComponentId): ComponentInstance | undefined {
    return this.components.find((c) => c.id === id);
  }

  getBreadboard(id: BreadboardId): BreadboardInstance | undefined {
    return this.breadboards.find((b) => b.id === id);
  }

  getJunction(id: JunctionId): Junction | undefined {
    return this.junctions.find((j) => j.id === id);
  }

  getWire(id: WireId): WireSegment | undefined {
    return this.wires.find((w) => w.id === id);
  }

  addBreadboard(kind: BreadboardKind, origin: GridPos, rotation: Rotation = Rotation.Deg0): BreadboardId {
    const id = this.nextBreadboardId++;
    const idx = (this.designatorCounters['BB'] ?? 0) + 1;
    this.designatorCounters['BB'] = idx;
    const bb = createBreadboard(id, kind, `BB${idx}`, { ...origin }, rotation, false);
    this.breadboards.push(bb);
    this.bumpVersion();
    return id;
  }

  addComponent(
    defId: string,
    origin: GridPos,
    rotation: Rotation = Rotation.Deg0,
    sizeScale = 1.0,
    variantIndex?: number
  ): ComponentId {
    const def = ComponentCatalog.byId(defId);
    const id = this.nextComponentId++;
    const shortCode = def?.shortCode ?? 'U';
    const idx = (this.designatorCounters[shortCode] ?? 0) + 1;
    this.designatorCounters[shortCode] = idx;
    const params: Record<string, number> = {};
    if (def) {
      for (const p of def.electrical.params) {
        params[p.key] = p.defaultValue;
      }
    }
    const vList = variantsForDef(defId);
    let resolvedVariantIdx = 0;
    if (vList.length > 0) {
      if (variantIndex !== undefined && variantIndex >= 0 && variantIndex < vList.length) {
        resolvedVariantIdx = variantIndex;
      } else if (Math.abs(sizeScale - 1.0) > 0.05) {
        resolvedVariantIdx = legacyScaleToVariantIndex(defId, sizeScale);
      } else {
        resolvedVariantIdx = defaultVariantIndex(defId);
      }
      const v = vList[resolvedVariantIdx];
      if (v) {
        for (const [k, val] of Object.entries(v.paramDefaults)) {
          params[k] = val;
        }
      }
    }
    const effectiveScale = vList[resolvedVariantIdx]?.legacyScale ?? sizeScale;
    const clampedScale = def
      ? clampSizeScale(def.electrical.model, def.footprint.pins.length, effectiveScale)
      : 1.0;
    const comp: ComponentInstance = {
      id,
      defId,
      designator: `${shortCode}${idx}`,
      origin: { ...origin },
      rotation,
      params,
      sizeScale: clampedScale,
      variantIndex: resolvedVariantIdx,
      locked: false,
      lockedBoard: null,
      damage: 0,
      damaged: false,
      tempC: this.ambientTempC,
    };
    this.components.push(comp);
    this.syncComponentBoardLock(id);
    this.bumpVersion();
    return id;
  }

  syncComponentBoardLock(compId: ComponentId): void {
    const comp = this.getComponent(compId);
    if (!comp) return;
    const def = ComponentCatalog.byId(comp.defId);
    const fp = def ? componentFootprint(def, comp) : null;
    if (!def || !fp || fp.pins.length === 0) {
      comp.lockedBoard = null;
      return;
    }
    let boardMatch: BreadboardId | null = null;
    for (const pin of fp.pins) {
      const wp = componentPinWorldPos(def, comp, pin.id);
      if (!wp) continue;
      const hole = this.findBreadboardHoleAt(wp);
      if (hole) {
        boardMatch = hole.board;
        break;
      }
    }
    comp.lockedBoard = boardMatch;
  }

  findBreadboardHoleAt(world: GridPos): BreadboardHoleRef | null {
    for (let i = this.breadboards.length - 1; i >= 0; i--) {
      const bb = this.breadboards[i];
      const h = breadboardHoleAtWorldPos(bb, world);
      if (h) return { board: bb.id, hole: h.id };
    }
    return null;
  }

  terminalWorldPos(term: TerminalRef): GridPos | null {
    const comp = this.getComponent(term.component);
    if (!comp) return null;
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) return null;
    return componentPinWorldPos(def, comp, term.pin);
  }

  endpointWorldPos(ep: Endpoint): GridPos | null {
    switch (ep.kind) {
      case 'Terminal':
        return this.terminalWorldPos(ep.terminal);
      case 'Junction':
        return this.getJunction(ep.id)?.pos ?? null;
      case 'BreadboardHole': {
        const bb = this.getBreadboard(ep.hole.board);
        if (!bb) return null;
        return breadboardHoleWorldPos(bb, ep.hole.hole);
      }
    }
  }

  moveBreadboard(id: BreadboardId, dx: number, dy: number): boolean {
    const bb = this.getBreadboard(id);
    if (!bb || bb.locked) return false;
    bb.origin = { x: bb.origin.x + dx, y: bb.origin.y + dy };
    for (const comp of this.components) {
      if (comp.lockedBoard === id && !comp.locked) {
        comp.origin = { x: comp.origin.x + dx, y: comp.origin.y + dy };
      }
    }
    this.bumpVersion();
    return true;
  }

  moveComponent(id: ComponentId, dx: number, dy: number): boolean {
    const comp = this.getComponent(id);
    if (!comp || comp.locked) return false;
    comp.origin = { x: comp.origin.x + dx, y: comp.origin.y + dy };
    this.syncComponentBoardLock(id);
    this.bumpVersion();
    return true;
  }

  rotateComponent(id: ComponentId): boolean {
    const comp = this.getComponent(id);
    if (!comp || comp.locked) return false;
    comp.rotation = rotateCW(comp.rotation);
    this.syncComponentBoardLock(id);
    this.bumpVersion();
    return true;
  }

  rotateBreadboard(id: BreadboardId): boolean {
    const bb = this.getBreadboard(id);
    if (!bb || bb.locked) return false;
    bb.rotation = rotateCW(bb.rotation);
    for (const comp of this.components) {
      this.syncComponentBoardLock(comp.id);
    }
    this.bumpVersion();
    return true;
  }

  setComponentParam(id: ComponentId, key: string, value: number): void {
    const comp = this.getComponent(id);
    if (!comp) return;
    comp.params[key] = value;
    this.bumpVersion();
  }

  setComponentSizeScale(id: ComponentId, scale: number): void {
    const comp = this.getComponent(id);
    if (!comp) return;
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) return;
    comp.sizeScale = clampSizeScale(def.electrical.model, def.footprint.pins.length, scale);
    if (hasVariants(comp.defId)) {
      this.setComponentVariant(id, legacyScaleToVariantIndex(comp.defId, comp.sizeScale));
      return;
    }
    this.syncComponentBoardLock(id);
    this.bumpVersion();
  }

  setComponentVariant(id: ComponentId, variantIdx: number): void {
    const comp = this.getComponent(id);
    if (!comp) return;
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) return;
    const vList = variantsForDef(comp.defId);
    if (vList.length === 0) return;
    const clampedIdx = Math.max(0, Math.min(vList.length - 1, Math.trunc(variantIdx)));
    const variant = vList[clampedIdx];
    comp.variantIndex = clampedIdx;
    comp.sizeScale = clampSizeScale(def.electrical.model, def.footprint.pins.length, variant.legacyScale);
    for (const [k, val] of Object.entries(variant.paramDefaults)) {
      comp.params[k] = val;
    }
    this.syncComponentBoardLock(id);
    this.bumpVersion();
  }

  repairComponent(id: ComponentId): boolean {
    const comp = this.getComponent(id);
    if (!comp) return false;
    comp.damage = 0;
    comp.damaged = false;
    comp.tempC = this.ambientTempC;
    this.bumpVersion();
    return true;
  }

  repairAllComponents(): number {
    let repaired = 0;
    for (const comp of this.components) {
      if (comp.damaged || comp.damage > 0 || comp.tempC > this.ambientTempC + 0.5) {
        comp.damage = 0;
        comp.damaged = false;
        comp.tempC = this.ambientTempC;
        repaired++;
      }
    }
    if (repaired > 0) this.bumpVersion();
    return repaired;
  }

  addWire(a: Endpoint, b: Endpoint, waypoints: GridPos[], color: WireColor): WireId | null {
    if (endpointsEqual(a, b) && waypoints.length === 0) return null;
    const id = this.nextWireId++;
    this.wires.push({ id, a, b, waypoints: waypoints.map((p) => ({ ...p })), color });
    this.bumpVersion();
    return id;
  }

  splitWireWithJunction(wireId: WireId, pos: GridPos): JunctionId | null {
    const idx = this.wires.findIndex((w) => w.id === wireId);
    if (idx < 0) return null;
    const w = this.wires[idx];
    const jId = this.nextJunctionId++;
    this.junctions.push({ id: jId, pos: { ...pos } });

    const { before, after } = splitWaypointsAt(w.waypoints, pos);
    this.wires.splice(idx, 1);
    const jEp: Endpoint = { kind: 'Junction', id: jId };
    this.wires.push({ id: this.nextWireId++, a: w.a, b: jEp, waypoints: before, color: w.color });
    this.wires.push({ id: this.nextWireId++, a: jEp, b: w.b, waypoints: after, color: w.color });
    this.bumpVersion();
    return jId;
  }

  removeWire(wireId: WireId): boolean {
    const idx = this.wires.findIndex((w) => w.id === wireId);
    if (idx < 0) return false;
    const w = this.wires[idx];
    this.wires.splice(idx, 1);
    const candidates: JunctionId[] = [];
    if (w.a.kind === 'Junction') candidates.push(w.a.id);
    if (w.b.kind === 'Junction') candidates.push(w.b.id);
    for (const jId of candidates) {
      this.cleanupOrHealJunction(jId);
    }
    this.bumpVersion();
    return true;
  }

  setWireColor(wireId: WireId, color: WireColor): boolean {
    const w = this.getWire(wireId);
    if (!w || w.color === color) return false;
    w.color = color;
    this.bumpVersion();
    return true;
  }

  private cleanupOrHealJunction(jId: JunctionId): void {
    const attached = this.wires.filter(
      (w) =>
        (w.a.kind === 'Junction' && w.a.id === jId) ||
        (w.b.kind === 'Junction' && w.b.id === jId)
    );
    if (attached.length === 0) {
      this.junctions = this.junctions.filter((j) => j.id !== jId);
    } else if (attached.length === 1) {
      const wid = attached[0].id;
      this.wires = this.wires.filter((w) => w.id !== wid);
      this.junctions = this.junctions.filter((j) => j.id !== jId);
    } else if (attached.length === 2) {
      const j = this.getJunction(jId);
      const jPos = j?.pos ?? { x: 0, y: 0 };
      const w1 = attached[0];
      const w2 = attached[1];
      const ep1 = w1.a.kind === 'Junction' && w1.a.id === jId ? w1.b : w1.a;
      const wp1 =
        w1.a.kind === 'Junction' && w1.a.id === jId
          ? [...w1.waypoints].reverse()
          : [...w1.waypoints];
      const ep2 = w2.a.kind === 'Junction' && w2.a.id === jId ? w2.b : w2.a;
      const wp2 =
        w2.a.kind === 'Junction' && w2.a.id === jId
          ? [...w2.waypoints]
          : [...w2.waypoints].reverse();
      this.wires = this.wires.filter((w) => w.id !== w1.id && w.id !== w2.id);
      this.junctions = this.junctions.filter((jn) => jn.id !== jId);
      if (!endpointsEqual(ep1, ep2)) {
        this.wires.push({
          id: this.nextWireId++,
          a: ep1,
          b: ep2,
          waypoints: [...wp1, jPos, ...wp2],
          color: w1.color,
        });
      }
    }
  }

  removeComponent(compId: ComponentId): boolean {
    const comp = this.getComponent(compId);
    if (!comp || comp.defId === 'bench_power_supply') return false;
    this.components = this.components.filter((c) => c.id !== compId);
    this.mcuPrograms = this.mcuPrograms.filter((p) => p.componentId !== compId);
    const toRemove = this.wires
      .filter(
        (w) =>
          (w.a.kind === 'Terminal' && w.a.terminal.component === compId) ||
          (w.b.kind === 'Terminal' && w.b.terminal.component === compId)
      )
      .map((w) => w.id);
    for (const wid of toRemove) {
      this.removeWire(wid);
    }
    this.bumpVersion();
    return true;
  }

  removeBreadboard(bbId: BreadboardId): boolean {
    const idx = this.breadboards.findIndex((b) => b.id === bbId);
    if (idx < 0) return false;
    this.breadboards.splice(idx, 1);
    for (const comp of this.components) {
      if (comp.lockedBoard === bbId) {
        comp.lockedBoard = null;
      }
    }
    const toRemove = this.wires
      .filter(
        (w) =>
          (w.a.kind === 'BreadboardHole' && w.a.hole.board === bbId) ||
          (w.b.kind === 'BreadboardHole' && w.b.hole.board === bbId)
      )
      .map((w) => w.id);
    for (const wid of toRemove) {
      this.removeWire(wid);
    }
    this.bumpVersion();
    return true;
  }

  findBenchPsu(): ComponentInstance | undefined {
    return this.components.find((c) => c.defId === 'bench_power_supply');
  }

  ensureBenchPsu(): ComponentId {
    const existing = this.findBenchPsu();
    if (existing) return existing.id;
    return this.addComponent('bench_power_supply', { x: -10, y: 4 }, Rotation.Deg0, 1.0);
  }

  componentsAtWorld(world: GridPos): ComponentInstance[] {
    const hits: ComponentInstance[] = [];
    for (let i = this.components.length - 1; i >= 0; i--) {
      const comp = this.components[i];
      const def = ComponentCatalog.byId(comp.defId);
      if (!def) continue;
      const rect = componentBounds(def, comp);
      if (gridRectContains(rect, world)) hits.push(comp);
    }
    return hits;
  }

  componentAtWorld(world: GridPos): ComponentInstance | undefined {
    return this.componentsAtWorld(world)[0];
  }

  breadboardAtWorld(world: GridPos): BreadboardInstance | undefined {
    for (let i = this.breadboards.length - 1; i >= 0; i--) {
      if (gridRectContains(breadboardWorldBounds(this.breadboards[i]), world)) {
        return this.breadboards[i];
      }
    }
    return undefined;
  }
}

function splitWaypointsAt(wps: GridPos[], pos: GridPos): { before: GridPos[]; after: GridPos[] } {
  if (wps.length === 0) return { before: [], after: [] };
  let bestIdx = 0;
  let bestD = Infinity;
  for (let i = 0; i < wps.length; i++) {
    const d = Math.hypot(wps[i].x - pos.x, wps[i].y - pos.y);
    if (d < bestD) {
      bestD = d;
      bestIdx = i;
    }
  }
  if (bestD < 1.0) {
    return {
      before: wps.slice(0, bestIdx),
      after: wps.slice(bestIdx + 1),
    };
  }
  return {
    before: wps.slice(0, bestIdx),
    after: wps.slice(bestIdx),
  };
}
