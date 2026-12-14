import { BreadboardId, HoleId, breadboardHoleAtWorldPos } from './breadboard';
import { ComponentCatalog } from './catalog';
import { GridPos } from './coord';
import { LinearRegulatorModel } from './datasheet';
import { PinId, worldPinPosExact, worldPinPosScaled } from './geometry';
import { applyVariantFootprint, getComponentVariant, hasVariants } from './variants';
import {
  BreadboardHoleRef,
  ComponentId,
  Endpoint,
  JunctionId,
  TerminalRef,
  TopologyStore,
  endpointKey,
} from './topology';

export type NetId = number;

export interface NetInfo {
  id: NetId;
  isGround: boolean;
  isAutoRef: boolean;
  islandId: number | null;
  terminals: TerminalRef[];
  junctions: JunctionId[];
  breadboardHoles: BreadboardHoleRef[];
}

export interface CircuitIsland {
  id: number;
  nets: NetId[];
  referenceNet: NetId;
  hasExplicitGround: boolean;
  hasBenchPsuRef: boolean;
  hasOtherComponents: boolean;
}

export type NetDiagnostic =
  | { kind: 'MissingGroundReference' }
  | { kind: 'FloatingCircuitIsland'; islandId: number }
  | { kind: 'FloatingTerminal'; terminal: TerminalRef };

function terminalKey(t: TerminalRef): string {
  return `${t.component}:${t.pin}`;
}

function holeKey(h: BreadboardHoleRef): string {
  return `${h.board}:${h.hole}`;
}

export class CompiledNetlist {
  topologyVersion: number;
  nets: NetInfo[];
  terminalToNet: Map<string, NetId>;
  holeToNet: Map<string, NetId>;
  insertedInto: Map<string, BreadboardHoleRef>;
  groundNet: NetId | null;
  islands: CircuitIsland[];
  netToIsland: Map<NetId, number>;
  floatingTerminals: TerminalRef[];
  diagnostics: NetDiagnostic[];

  private netById: Map<NetId, NetInfo>;
  private islandById: Map<number, CircuitIsland>;
  private junctionToNet: Map<JunctionId, NetId>;

  constructor(params: {
    topologyVersion: number;
    nets: NetInfo[];
    terminalToNet: Map<string, NetId>;
    holeToNet: Map<string, NetId>;
    insertedInto: Map<string, BreadboardHoleRef>;
    groundNet: NetId | null;
    islands: CircuitIsland[];
    netToIsland: Map<NetId, number>;
    floatingTerminals: TerminalRef[];
    diagnostics: NetDiagnostic[];
  }) {
    this.topologyVersion = params.topologyVersion;
    this.nets = params.nets;
    this.terminalToNet = params.terminalToNet;
    this.holeToNet = params.holeToNet;
    this.insertedInto = params.insertedInto;
    this.groundNet = params.groundNet;
    this.islands = params.islands;
    this.netToIsland = params.netToIsland;
    this.floatingTerminals = params.floatingTerminals;
    this.diagnostics = params.diagnostics;

    this.netById = new Map();
    this.junctionToNet = new Map();
    for (const n of this.nets) {
      this.netById.set(n.id, n);
      for (const j of n.junctions) {
        this.junctionToNet.set(j, n.id);
      }
    }
    this.islandById = new Map();
    for (const isl of this.islands) {
      this.islandById.set(isl.id, isl);
    }
  }

  netOf(term: TerminalRef): NetId | null {
    return this.terminalToNet.get(terminalKey(term)) ?? null;
  }

  netOfPin(compId: ComponentId, pinId: PinId): NetId | null {
    return this.terminalToNet.get(`${compId}:${pinId}`) ?? null;
  }

  netOfHole(hole: BreadboardHoleRef): NetId | null {
    return this.holeToNet.get(holeKey(hole)) ?? null;
  }

  netOfEndpoint(ep: Endpoint): NetId | null {
    switch (ep.kind) {
      case 'Terminal':
        return this.netOf(ep.terminal);
      case 'BreadboardHole':
        return this.netOfHole(ep.hole);
      case 'Junction':
        return this.junctionToNet.get(ep.id) ?? null;
    }
  }

  net(netId: NetId): NetInfo | undefined {
    return this.netById.get(netId);
  }

  islandIdOf(netId: NetId): number | null {
    return this.netToIsland.get(netId) ?? null;
  }

  islandOf(netId: NetId): CircuitIsland | undefined {
    const id = this.islandIdOf(netId);
    if (id === null) return undefined;
    return this.islandById.get(id);
  }

  referenceNetFor(netId: NetId): NetId | null {
    const isl = this.islandOf(netId);
    if (isl) return isl.referenceNet;
    return this.groundNet;
  }

  isReferenceNet(netId: NetId): boolean {
    if (this.groundNet === netId) return true;
    return this.islands.some((isl) => isl.referenceNet === netId);
  }

  isExplicitGroundNet(netId: NetId): boolean {
    return this.net(netId)?.isGround ?? false;
  }

  insertedHoleOf(term: TerminalRef): BreadboardHoleRef | undefined {
    return this.insertedInto.get(terminalKey(term));
  }
}

class DisjointSet {
  parent: Int32Array;
  rank: Uint8Array;

  constructor(len: number) {
    this.parent = new Int32Array(len);
    this.rank = new Uint8Array(len);
    for (let i = 0; i < len; i++) {
      this.parent[i] = i;
    }
  }

  find(x: number): number {
    while (this.parent[x] !== x) {
      const p = this.parent[x];
      this.parent[x] = this.parent[p];
      x = p;
    }
    return x;
  }

  union(a: number, b: number): void {
    const ra = this.find(a);
    const rb = this.find(b);
    if (ra === rb) return;
    if (this.rank[ra] < this.rank[rb]) {
      this.parent[ra] = rb;
    } else if (this.rank[ra] > this.rank[rb]) {
      this.parent[rb] = ra;
    } else {
      this.parent[rb] = ra;
      this.rank[ra] += 1;
    }
  }
}

export function compileNetlist(topology: TopologyStore): CompiledNetlist {
  const epToIdx = new Map<string, number>();
  const idxToEp: Endpoint[] = [];
  const groundEndpoints: Endpoint[] = [];
  const benchNegEndpoints: Endpoint[] = [];
  const termWorldPositions: Array<{ term: TerminalRef; wpos: GridPos }> = [];

  const registerEp = (ep: Endpoint): number => {
    const key = endpointKey(ep);
    const existing = epToIdx.get(key);
    if (existing !== undefined) return existing;
    const idx = idxToEp.length;
    idxToEp.push(ep);
    epToIdx.set(key, idx);
    return idx;
  };

  // 1. Register all component terminals.
  for (const comp of topology.components) {
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) continue;
    const fp = applyVariantFootprint(def.footprint, getComponentVariant(comp.defId, comp.variantIndex));
    const useExact = hasVariants(comp.defId);
    const isGroundComp = def.electrical.model.kind === 'GroundRef';
    const isBenchPsu = def.electrical.model.kind === 'BenchPowerSupply';
    for (const pin of fp.pins) {
      const term: TerminalRef = { component: comp.id, pin: pin.id };
      const ep: Endpoint = { kind: 'Terminal', terminal: term };
      registerEp(ep);
      if (isGroundComp) {
        groundEndpoints.push(ep);
      } else if (isBenchPsu && pin.id === 1) {
        benchNegEndpoints.push(ep);
      }
      const wpos = useExact
        ? worldPinPosExact(fp, comp.origin, comp.rotation, pin.id)
        : worldPinPosScaled(fp, comp.origin, comp.rotation, comp.sizeScale, pin.id);
      if (wpos) {
        termWorldPositions.push({ term, wpos });
      }
    }
  }

  // 2. Register all junctions.
  for (const junc of topology.junctions) {
    registerEp({ kind: 'Junction', id: junc.id });
  }

  // 3. Register all breadboard holes.
  for (const bb of topology.breadboards) {
    for (const hole of bb.layout.holes) {
      registerEp({ kind: 'BreadboardHole', hole: { board: bb.id, hole: hole.id } });
    }
  }

  const dsu = new DisjointSet(idxToEp.length);
  const directWireDegree = new Uint32Array(idxToEp.length);

  // 4. Union internal breadboard strips and power rails.
  const bbGroups = new Map<string, number>();
  for (const bb of topology.breadboards) {
    for (const hole of bb.layout.holes) {
      const href: BreadboardHoleRef = { board: bb.id, hole: hole.id };
      const idx = epToIdx.get(endpointKey({ kind: 'BreadboardHole', hole: href }))!;
      const gKey = `${bb.id}:${hole.internalNetGroup}`;
      const rep = bbGroups.get(gKey);
      if (rep !== undefined) {
        dsu.union(rep, idx);
      } else {
        bbGroups.set(gKey, idx);
      }
    }
  }

  // 5. Auto-insert component leads whose world GridPos lands directly in a breadboard hole.
  const insertedInto = new Map<string, BreadboardHoleRef>();
  for (const { term, wpos } of termWorldPositions) {
    const href = topology.findBreadboardHoleAt(wpos);
    if (href) {
      const tIdx = epToIdx.get(endpointKey({ kind: 'Terminal', terminal: term }))!;
      const hIdx = epToIdx.get(endpointKey({ kind: 'BreadboardHole', hole: href }))!;
      dsu.union(tIdx, hIdx);
      insertedInto.set(terminalKey(term), href);
    }
  }

  // 6. Union wire segments.
  for (const wire of topology.wires) {
    const ia = epToIdx.get(endpointKey(wire.a));
    const ib = epToIdx.get(endpointKey(wire.b));
    if (ia !== undefined && ib !== undefined) {
      dsu.union(ia, ib);
      directWireDegree[ia] += 1;
      directWireDegree[ib] += 1;
    }
  }

  // 7. Multiple ground references share the global 0V net.
  if (groundEndpoints.length > 1) {
    const firstIdx = epToIdx.get(endpointKey(groundEndpoints[0]))!;
    for (let i = 1; i < groundEndpoints.length; i++) {
      const idx = epToIdx.get(endpointKey(groundEndpoints[i]));
      if (idx !== undefined) {
        dsu.union(firstIdx, idx);
      }
    }
  }

  const explicitGroundRoot =
    groundEndpoints.length > 0
      ? dsu.find(epToIdx.get(endpointKey(groundEndpoints[0]))!)
      : null;

  let wiredBenchNegRoot: number | null = null;
  if (benchNegEndpoints.length > 0) {
    const idx = epToIdx.get(endpointKey(benchNegEndpoints[0]));
    if (idx !== undefined && directWireDegree[idx] > 0) {
      wiredBenchNegRoot = dsu.find(idx);
    }
  }

  const groundRoot = explicitGroundRoot !== null ? explicitGroundRoot : wiredBenchNegRoot;

  // Group endpoints by DSU root (ordered deterministically by root index).
  const groups = new Map<
    number,
    { terms: TerminalRef[]; juncs: JunctionId[]; holes: BreadboardHoleRef[] }
  >();
  for (let idx = 0; idx < idxToEp.length; idx++) {
    const root = dsu.find(idx);
    let entry = groups.get(root);
    if (!entry) {
      entry = { terms: [], juncs: [], holes: [] };
      groups.set(root, entry);
    }
    const ep = idxToEp[idx];
    if (ep.kind === 'Terminal') entry.terms.push(ep.terminal);
    else if (ep.kind === 'Junction') entry.juncs.push(ep.id);
    else entry.holes.push(ep.hole);
  }

  const sortedRoots = Array.from(groups.keys()).sort((a, b) => a - b);

  const nets: NetInfo[] = [];
  const terminalToNet = new Map<string, NetId>();
  const holeToNet = new Map<string, NetId>();
  let nextNetId = groundRoot !== null ? 1 : 0;
  let groundNet: NetId | null = null;
  let explicitGroundNet: NetId | null = null;

  const sortGroup = (g: {
    terms: TerminalRef[];
    juncs: JunctionId[];
    holes: BreadboardHoleRef[];
  }) => {
    g.terms.sort((a, b) => (a.component !== b.component ? a.component - b.component : a.pin - b.pin));
    g.juncs.sort((a, b) => a - b);
    g.holes.sort((a, b) => (a.board !== b.board ? a.board - b.board : a.hole - b.hole));
  };

  if (groundRoot !== null && groups.has(groundRoot)) {
    const g = groups.get(groundRoot)!;
    groups.delete(groundRoot);
    sortGroup(g);
    const nid: NetId = 0;
    for (const t of g.terms) terminalToNet.set(terminalKey(t), nid);
    for (const h of g.holes) holeToNet.set(holeKey(h), nid);
    groundNet = nid;
    const hasExplicitGnd = explicitGroundRoot === groundRoot;
    if (hasExplicitGnd) explicitGroundNet = nid;
    nets.push({
      id: nid,
      isGround: hasExplicitGnd,
      isAutoRef: false,
      islandId: null,
      terminals: g.terms,
      junctions: g.juncs,
      breadboardHoles: g.holes,
    });
  }

  for (const root of sortedRoots) {
    const g = groups.get(root);
    if (!g) continue;
    sortGroup(g);
    const nid: NetId = nextNetId++;
    for (const t of g.terms) terminalToNet.set(terminalKey(t), nid);
    for (const h of g.holes) holeToNet.set(holeKey(h), nid);
    nets.push({
      id: nid,
      isGround: false,
      isAutoRef: false,
      islandId: null,
      terminals: g.terms,
      junctions: g.juncs,
      breadboardHoles: g.holes,
    });
  }

  // 8. Build electrically disconnected circuit islands across modeled component branches.
  const netToVecIdx = new Map<NetId, number>();
  for (let i = 0; i < nets.length; i++) {
    netToVecIdx.set(nets[i].id, i);
  }
  const islandDsu = new DisjointSet(nets.length);
  const activeNets = new Set<number>();
  const benchComp = topology.findBenchPsu();
  const benchId = benchComp ? benchComp.id : null;
  let benchNegNet: NetId | null = null;

  for (const comp of topology.components) {
    const def = ComponentCatalog.byId(comp.defId);
    if (!def) continue;
    const model = def.electrical.model;
    if (model.kind === 'BreadboardPlaceholder' || model.kind === 'Microcontroller') {
      continue;
    }
    if (model.kind === 'BenchPowerSupply') {
      benchNegNet = terminalToNet.get(`${comp.id}:1`) ?? null;
    }

    const unionPinGroup = (pins: PinId[]) => {
      let first: number | null = null;
      for (const pid of pins) {
        const nid = terminalToNet.get(`${comp.id}:${pid}`);
        if (nid === undefined) continue;
        const nidx = netToVecIdx.get(nid);
        if (nidx === undefined) continue;
        activeNets.add(nidx);
        if (first !== null) {
          islandDsu.union(first, nidx);
        } else {
          first = nidx;
        }
      }
    };

    if (model.kind === 'Transformer') {
      unionPinGroup([1, 2]);
      unionPinGroup([3, 4]);
    } else if (model.kind === 'DipSwitch4') {
      unionPinGroup([1, 5]);
      unionPinGroup([2, 6]);
      unionPinGroup([3, 7]);
      unionPinGroup([4, 8]);
    } else {
      unionPinGroup(def.footprint.pins.map((p) => p.id));
    }
  }

  const islandGroups = new Map<number, NetId[]>();
  for (const nidx of activeNets) {
    const root = islandDsu.find(nidx);
    let arr = islandGroups.get(root);
    if (!arr) {
      arr = [];
      islandGroups.set(root, arr);
    }
    arr.push(nets[nidx].id);
  }

  const rawIslands: NetId[][] = [];
  for (const group of islandGroups.values()) {
    const uniq = Array.from(new Set(group)).sort((a, b) => a - b);
    rawIslands.push(uniq);
  }
  rawIslands.sort((a, b) => a[0] - b[0]);

  const netTermLens = nets.map((n) => n.terminals.length);
  const isTermWired = (term: TerminalRef): boolean => {
    const epIdx = epToIdx.get(endpointKey({ kind: 'Terminal', terminal: term }));
    if (epIdx === undefined) return false;
    if (directWireDegree[epIdx] > 0 || insertedInto.has(terminalKey(term))) return true;
    const nid = terminalToNet.get(terminalKey(term));
    if (nid === undefined) return false;
    const nidx = netToVecIdx.get(nid);
    return nidx !== undefined && netTermLens[nidx] > 1;
  };

  const islands: CircuitIsland[] = [];
  const netToIsland = new Map<NetId, number>();
  const autoRefNets = new Set<NetId>();

  for (let islIdx = 0; islIdx < rawIslands.length; islIdx++) {
    const groupNets = rawIslands[islIdx];
    const islandId = islIdx;
    const groupSet = new Set(groupNets);

    const hasExplicitGround = explicitGroundNet !== null && groupSet.has(explicitGroundNet);
    const hasOtherComponents = groupNets.some((nid) => {
      const nidx = netToVecIdx.get(nid)!;
      return nets[nidx].terminals.some((t) => t.component !== benchId);
    });
    const hasBenchPsuRef = benchNegNet !== null && groupSet.has(benchNegNet);

    let refNet: NetId | null = null;
    if (explicitGroundNet !== null && groupSet.has(explicitGroundNet)) {
      refNet = explicitGroundNet;
    }
    if (refNet === null && benchNegNet !== null && groupSet.has(benchNegNet)) {
      refNet = benchNegNet;
    }
    if (refNet === null) {
      let wiredSourceNeg: [ComponentId, NetId] | null = null;
      let anySourceNeg: [ComponentId, NetId] | null = null;
      let icRefNet: [ComponentId, NetId] | null = null;

      for (const comp of topology.components) {
        const def = ComponentCatalog.byId(comp.defId);
        if (!def) continue;
        const model = def.electrical.model;
        if (
          model.kind === 'DcVoltageSource' ||
          model.kind === 'Battery' ||
          model.kind === 'AcVoltageSource'
        ) {
          const term: TerminalRef = { component: comp.id, pin: 1 };
          const nid = terminalToNet.get(terminalKey(term));
          if (nid !== undefined && groupSet.has(nid)) {
            if (isTermWired(term) && (!wiredSourceNeg || comp.id < wiredSourceNeg[0])) {
              wiredSourceNeg = [comp.id, nid];
            }
            if (!anySourceNeg || comp.id < anySourceNeg[0]) {
              anySourceNeg = [comp.id, nid];
            }
          }
        } else if (
          model.kind === 'VoltageRegulator' ||
          model.kind === 'SwitchingRegulator' ||
          model.kind === 'Timer555' ||
          model.kind === 'OpAmp' ||
          model.kind === 'ArduinoUnoR3'
        ) {
          let refPin: PinId = 1;
          if (model.kind === 'VoltageRegulator') {
            refPin = model.model === LinearRegulatorModel.Lm7805 ? 2 : 1;
          } else if (model.kind === 'SwitchingRegulator') {
            refPin = 3;
          } else if (model.kind === 'Timer555') {
            refPin = 1;
          } else if (model.kind === 'OpAmp') {
            refPin = 4;
          } else if (model.kind === 'ArduinoUnoR3') {
            refPin = 20;
          }
          const nid = terminalToNet.get(`${comp.id}:${refPin}`);
          if (nid !== undefined && groupSet.has(nid)) {
            if (!icRefNet || comp.id < icRefNet[0]) {
              icRefNet = [comp.id, nid];
            }
          }
        }
      }
      refNet = (wiredSourceNeg ?? anySourceNeg ?? icRefNet)?.[1] ?? null;
    }

    const referenceNet = refNet !== null ? refNet : groupNets[0];
    if (!hasExplicitGround) {
      autoRefNets.add(referenceNet);
    }

    for (const nid of groupNets) {
      netToIsland.set(nid, islandId);
      const nidx = netToVecIdx.get(nid);
      if (nidx !== undefined) {
        nets[nidx].islandId = islandId;
      }
    }

    islands.push({
      id: islandId,
      nets: groupNets,
      referenceNet,
      hasExplicitGround,
      hasBenchPsuRef,
      hasOtherComponents,
    });
  }

  for (const net of nets) {
    if (autoRefNets.has(net.id) && !net.isGround) {
      net.isAutoRef = true;
    }
  }

  const netTerminalCounts = new Map<NetId, number>();
  const netWireCounts = new Map<NetId, number>();
  for (const net of nets) {
    netTerminalCounts.set(net.id, net.terminals.length);
    netWireCounts.set(net.id, 0);
  }
  for (const wire of topology.wires) {
    if (wire.a.kind === 'Terminal') {
      const nid = terminalToNet.get(terminalKey(wire.a.terminal));
      if (nid !== undefined) netWireCounts.set(nid, (netWireCounts.get(nid) ?? 0) + 1);
    } else if (wire.a.kind === 'BreadboardHole') {
      const nid = holeToNet.get(holeKey(wire.a.hole));
      if (nid !== undefined) netWireCounts.set(nid, (netWireCounts.get(nid) ?? 0) + 1);
    }
  }

  const floatingTerminals: TerminalRef[] = [];
  const diagnostics: NetDiagnostic[] = [];
  for (const island of islands) {
    if (island.hasOtherComponents && !island.hasExplicitGround) {
      diagnostics.push({ kind: 'FloatingCircuitIsland', islandId: island.id });
    }
  }

  for (let idx = 0; idx < idxToEp.length; idx++) {
    const ep = idxToEp[idx];
    if (ep.kind === 'Terminal') {
      const term = ep.terminal;
      if (term.component === benchId) continue;
      const nid = terminalToNet.get(terminalKey(term));
      const sharedCount = nid !== undefined ? netTerminalCounts.get(nid) ?? 0 : 0;
      const wireCount = nid !== undefined ? netWireCounts.get(nid) ?? 0 : 0;
      const inserted = insertedInto.has(terminalKey(term));
      if (directWireDegree[idx] === 0 && (!inserted || (sharedCount < 2 && wireCount === 0))) {
        floatingTerminals.push(term);
        diagnostics.push({ kind: 'FloatingTerminal', terminal: term });
      }
    }
  }
  floatingTerminals.sort((a, b) =>
    a.component !== b.component ? a.component - b.component : a.pin - b.pin
  );

  return new CompiledNetlist({
    topologyVersion: topology.version,
    nets,
    terminalToNet,
    holeToNet,
    insertedInto,
    groundNet,
    islands,
    netToIsland,
    floatingTerminals,
    diagnostics,
  });
}

// Keep unused-import-free check if breadboardHoleAtWorldPos not directly called here
export type { BreadboardId, HoleId };
void breadboardHoleAtWorldPos;
