import React, { useCallback, useEffect, useRef, useState } from 'react';
import { breadboardHoleWorldPos, breadboardHoleAtWorldPos } from '../core/breadboard';
import { ComponentCatalog } from '../core/catalog';
import { GridPos, Rotation } from '../core/coord';
import { CompiledNetlist } from '../core/netlist';
import {
  ComponentId,
  ComponentInstance,
  Endpoint,
  TopologyStore,
  WireColor,
  WireId,
  WireSegment,
  componentFootprint,
  componentPinWorldPos,
  endpointsEqual,
  wireColorHex,
  wireColorLabel,
} from '../core/topology';
import { IsoCamera, ViewportRect } from '../render/iso';
import {
  SnapTarget,
  WorkspaceRenderState,
  renderWorkspace,
  wireArchControlPoint,
} from '../render/workspaceView';
import { DcSolution } from '../sim/dc';
import { OpticalEnvironmentSnapshot, WorkspaceMotionTarget, WorldPointF } from '../sim/optics';
import { TransientEngine } from '../sim/transient';
import { WorkspaceTool } from './Toolbar';

export interface WorkspaceCanvasProps {
  topology: TopologyStore;
  netlist: CompiledNetlist;
  solution: DcSolution | null;
  transient: TransientEngine;
  optical: OpticalEnvironmentSnapshot;
  motionTarget: WorkspaceMotionTarget;
  activeTool: WorkspaceTool;
  wireColor: WireColor;
  placingDefId: string | null;
  placingRotation: Rotation;
  selectedCompId: ComponentId | null;
  selectedBreadboardId: number | null;
  selectedWireId: WireId | null;
  cameraRef: React.MutableRefObject<IsoCamera>;
  renderTick: number;
  onSelectComp: (cid: ComponentId | null) => void;
  onSelectBreadboard: (bid: number | null) => void;
  onSelectWire: (wid: WireId | null) => void;
  onCommitTopologyMutation: (fn: (t: TopologyStore) => void) => void;
  onLiveParamAdjust: (cid: ComponentId, key: string, val: number) => void;
  onPlaceComponent: (defId: string, gridPos: GridPos, rot: Rotation) => void;
  onCancelPlace: () => void;
  onMotionTargetMove: (pos: WorldPointF, vx: number, vy: number) => void;
  onProbeClick: (cid: ComponentId | null) => void;
  onCursorGridChange: (pos: GridPos | null, zoomPct: number) => void;
}

interface WireHitCandidate {
  wire: WireSegment;
  distPx: number;
  closestWorld: GridPos;
  label: string;
}

type DragState =
  | { kind: 'none' }
  | {
      kind: 'pan';
      startClientX: number;
      startClientY: number;
      startPanX: number;
      startPanY: number;
      moved: boolean;
    }
  | {
      kind: 'comp';
      compId: ComponentId;
      startWorldF: { gx: number; gy: number };
      lastDx: number;
      lastDy: number;
      moved: boolean;
      downClientX: number;
      downClientY: number;
    }
  | {
      kind: 'board';
      boardId: number;
      startWorldF: { gx: number; gy: number };
      lastDx: number;
      lastDy: number;
      moved: boolean;
      downClientX: number;
      downClientY: number;
    }
  | {
      kind: 'motion';
      lastTimeMs: number;
      lastPos: WorldPointF;
    };

const WIRE_HIT_RADIUS_PX = 14;
const SWITCH_DEFS = new Set(['spst_switch', 'spdt_switch', 'pushbutton', 'dip_switch_4']);

function distPointToSegPx(
  px: number,
  py: number,
  ax: number,
  ay: number,
  bx: number,
  by: number
): number {
  const dx = bx - ax;
  const dy = by - ay;
  const lenSq = dx * dx + dy * dy;
  if (lenSq < 1e-6) return Math.hypot(px - ax, py - ay);
  const t = Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / lenSq));
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy));
}

function quadBezierPt(
  a: { x: number; y: number },
  c: { cx: number; cy: number },
  b: { x: number; y: number },
  t: number
): { x: number; y: number } {
  const mt = 1 - t;
  return {
    x: mt * mt * a.x + 2 * mt * t * c.cx + t * t * b.x,
    y: mt * mt * a.y + 2 * mt * t * c.cy + t * t * b.y,
  };
}

function describeEndpointShort(topo: TopologyStore, ep: Endpoint): string {
  if (ep.kind === 'Terminal') {
    const c = topo.getComponent(ep.terminal.component);
    return c ? `${c.designator}.${ep.terminal.pin}` : `#${ep.terminal.component}`;
  }
  if (ep.kind === 'BreadboardHole') {
    const bb = topo.getBreadboard(ep.hole.board);
    const h = bb?.layout.holes[ep.hole.hole];
    return bb && h ? `${bb.designator}:${h.label}` : `BB${ep.hole.board}`;
  }
  return `J${ep.id}`;
}

export const WorkspaceCanvas: React.FC<WorkspaceCanvasProps> = ({
  topology,
  netlist,
  solution,
  transient,
  optical,
  motionTarget,
  activeTool,
  wireColor,
  placingDefId,
  placingRotation,
  selectedCompId,
  selectedBreadboardId,
  selectedWireId,
  cameraRef,
  renderTick,
  onSelectComp,
  onSelectBreadboard,
  onSelectWire,
  onCommitTopologyMutation,
  onLiveParamAdjust,
  onPlaceComponent,
  onCancelPlace,
  onMotionTargetMove,
  onProbeClick,
  onCursorGridChange,
}) => {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const vpRef = useRef<ViewportRect>({ x: 0, y: 0, width: 800, height: 600 });
  const dragRef = useRef<DragState>({ kind: 'none' });
  const lastWireClickRef = useRef<{ sx: number; sy: number; ids: WireId[] } | null>(null);

  const [hoveredCompId, setHoveredCompId] = useState<ComponentId | null>(null);
  const [hoveredWireId, setHoveredWireId] = useState<WireId | null>(null);
  const [highlightedWireId, setHighlightedWireId] = useState<WireId | null>(null);
  const [hoveredHole, setHoveredHole] = useState<{ board: number; hole: number } | null>(null);
  const [wireStart, setWireStart] = useState<Endpoint | null>(null);
  const [wireWaypoints, setWireWaypoints] = useState<GridPos[]>([]);
  const [wireSnapTarget, setWireSnapTarget] = useState<SnapTarget | null>(null);
  const [cursorGrid, setCursorGrid] = useState<GridPos | null>(null);
  const [overlapChoices, setOverlapChoices] = useState<WireHitCandidate[]>([]);
  const [localRedraw, setLocalRedraw] = useState(0);

  // Cancel active wire draft when switching away from Wire tool
  useEffect(() => {
    if (activeTool !== 'wire') {
      setWireStart(null);
      setWireWaypoints([]);
      setWireSnapTarget(null);
    }
    if (activeTool !== 'select') {
      setOverlapChoices([]);
      setHighlightedWireId(null);
    }
  }, [activeTool]);

  // Prune stale wire choices when topology changes
  useEffect(() => {
    setOverlapChoices((prev) =>
      prev.filter((c) => topology.getWire(c.wire.id) !== undefined)
    );
  }, [topology.version, renderTick]);

  // Track container dimensions with ResizeObserver
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const syncSize = () => {
      const r = el.getBoundingClientRect();
      vpRef.current = {
        x: 0,
        y: 0,
        width: Math.max(120, Math.round(r.width)),
        height: Math.max(120, Math.round(r.height)),
      };
      setLocalRedraw((n) => (n + 1) % 100000);
    };
    syncSize();
    const ro = new ResizeObserver(syncSize);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Escape cancels wire drafting or component placement
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      if (wireStart) {
        setWireStart(null);
        setWireWaypoints([]);
      } else if (placingDefId) {
        onCancelPlace();
      } else if (overlapChoices.length > 0) {
        setOverlapChoices([]);
        setHighlightedWireId(null);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [onCancelPlace, overlapChoices.length, placingDefId, wireStart]);

  const findWireHitsAtScreen = useCallback(
    (sx: number, sy: number, maxRadiusPx = WIRE_HIT_RADIUS_PX): WireHitCandidate[] => {
      const cam = cameraRef.current;
      const vp = vpRef.current;
      const hits: WireHitCandidate[] = [];

      for (const w of topology.wires) {
        const pA = topology.endpointWorldPos(w.a);
        const pB = topology.endpointWorldPos(w.b);
        if (!pA || !pB) continue;

        const worldPts = [pA, ...w.waypoints, pB];
        const screenPts = worldPts.map((gp) => {
          const sp = cam.worldToScreenFloat(gp.x, gp.y, vp);
          return { x: sp.sx, y: sp.sy };
        });

        let bestDist = Infinity;
        for (let i = 0; i < screenPts.length - 1; i++) {
          const a = screenPts[i];
          const b = screenPts[i + 1];
          // Quick bounding box rejection
          const minX = Math.min(a.x, b.x) - maxRadiusPx - 36 * cam.zoom;
          const maxX = Math.max(a.x, b.x) + maxRadiusPx + 36 * cam.zoom;
          const minY = Math.min(a.y, b.y) - maxRadiusPx - 36 * cam.zoom;
          const maxY = Math.max(a.y, b.y) + maxRadiusPx + 36 * cam.zoom;
          if (sx < minX || sx > maxX || sy < minY || sy > maxY) continue;

          const ctrl = wireArchControlPoint(a, b, cam.zoom);
          const steps = 18;
          let prev = a;
          for (let s = 1; s <= steps; s++) {
            const cur = quadBezierPt(a, ctrl, b, s / steps);
            const d = distPointToSegPx(sx, sy, prev.x, prev.y, cur.x, cur.y);
            if (d < bestDist) bestDist = d;
            prev = cur;
          }
        }

        if (bestDist <= maxRadiusPx) {
          const wf = cam.screenToWorldF(sx, sy, vp);
          hits.push({
            wire: w,
            distPx: bestDist,
            closestWorld: { x: Math.round(wf.gx), y: Math.round(wf.gy) },
            label: `#${w.id} ${wireColorLabel(w.color)} (${describeEndpointShort(topology, w.a)} ↔ ${describeEndpointShort(topology, w.b)})`,
          });
        }
      }

      hits.sort((a, b) => a.distPx - b.distPx || a.wire.id - b.wire.id);
      return hits;
    },
    [cameraRef, topology]
  );

  const findBestSnapTarget = useCallback(
    (sx: number, sy: number): SnapTarget | null => {
      const cam = cameraRef.current;
      const vp = vpRef.current;
      const snapRadius = Math.max(14, 15 * cam.zoom);
      let best: { dist: number; target: SnapTarget } | null = null;

      // 1. Component pins
      for (const comp of topology.components) {
        const def = ComponentCatalog.byId(comp.defId);
        if (!def) continue;
        const fp = componentFootprint(def, comp);
        for (const pin of fp.pins) {
          const wp = componentPinWorldPos(def, comp, pin.id);
          if (!wp) continue;
          const sp = cam.worldToScreenFloat(wp.x, wp.y, vp);
          const d = Math.hypot(sx - sp.sx, sy - sp.sy);
          if (d <= snapRadius && (!best || d < best.dist)) {
            best = {
              dist: d,
              target: {
                endpoint: { kind: 'Terminal', terminal: { component: comp.id, pin: pin.id } },
                worldPos: wp,
                screenPos: { x: sp.sx, y: sp.sy },
                label: `${comp.designator}.${pin.name}`,
              },
            };
          }
        }
      }

      // 2. Existing wire junctions
      for (const j of topology.junctions) {
        const sp = cam.worldToScreenFloat(j.pos.x, j.pos.y, vp);
        const d = Math.hypot(sx - sp.sx, sy - sp.sy);
        if (d <= snapRadius && (!best || d < best.dist)) {
          best = {
            dist: d,
            target: {
              endpoint: { kind: 'Junction', id: j.id },
              worldPos: j.pos,
              screenPos: { x: sp.sx, y: sp.sy },
              label: `Junction J${j.id}`,
            },
          };
        }
      }

      // 3. Breadboard tie holes near cursor grid
      const grid = cam.screenToGrid(sx, sy, vp);
      for (let dx = -1; dx <= 1; dx++) {
        for (let dy = -1; dy <= 1; dy++) {
          const probePos = { x: grid.x + dx, y: grid.y + dy };
          for (const bb of topology.breadboards) {
            const hole = breadboardHoleAtWorldPos(bb, probePos);
            if (!hole) continue;
            const wp = breadboardHoleWorldPos(bb, hole.id);
            if (!wp) continue;
            const sp = cam.worldToScreenFloat(wp.x, wp.y, vp);
            const d = Math.hypot(sx - sp.sx, sy - sp.sy);
            // Slightly prefer exact component pin if tied on top of a breadboard hole
            const bias = d + 1.5;
            if (d <= snapRadius && (!best || bias < best.dist)) {
              best = {
                dist: bias,
                target: {
                  endpoint: { kind: 'BreadboardHole', hole: { board: bb.id, hole: hole.id } },
                  worldPos: wp,
                  screenPos: { x: sp.sx, y: sp.sy },
                  label: `${bb.designator} ${hole.label}`,
                },
              };
            }
          }
        }
      }

      return best ? best.target : null;
    },
    [cameraRef, topology]
  );

  // Render workspace to DPR-scaled canvas
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const vp = vpRef.current;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const targetW = Math.round(vp.width * dpr);
    const targetH = Math.round(vp.height * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    let interactiveHint: WorkspaceRenderState['interactiveHint'] = null;
    if (hoveredWireId !== null) {
      const w = topology.getWire(hoveredWireId);
      if (w) {
        const pA = topology.endpointWorldPos(w.a);
        const pB = topology.endpointWorldPos(w.b);
        const mid =
          pA && pB
            ? { x: (pA.x + pB.x) * 0.5, y: (pA.y + pB.y) * 0.5 }
            : cursorGrid;
        interactiveHint = {
          worldPos: mid,
          text: `Wire #${w.id} (${wireColorLabel(w.color)}) · Click to select`,
        };
      }
    } else if (hoveredCompId !== null) {
      const hc = topology.getComponent(hoveredCompId);
      if (hc && SWITCH_DEFS.has(hc.defId)) {
        interactiveHint = {
          compId: hc.id,
          text: `${hc.designator} · Click to toggle`,
        };
      }
    }

    const state: WorkspaceRenderState = {
      topology,
      netlist,
      solution,
      transient,
      optical,
      motionTarget,
      selectedCompId,
      selectedBreadboardId,
      selectedWireId,
      hoveredCompId,
      highlightedCompId: null,
      hoveredHole,
      hoveredWireId,
      highlightedWireId,
      wireStart,
      wireWaypoints,
      wireColor,
      wireSnapTarget,
      cursorGrid,
      placingDefId,
      placingRotation,
      activeTool,
      interactiveHint,
    };

    renderWorkspace(ctx, cameraRef.current, vp, state);
  }, [
    activeTool,
    cameraRef,
    cursorGrid,
    highlightedWireId,
    hoveredCompId,
    hoveredHole,
    hoveredWireId,
    localRedraw,
    motionTarget,
    netlist,
    optical,
    placingDefId,
    placingRotation,
    renderTick,
    selectedBreadboardId,
    selectedCompId,
    selectedWireId,
    solution,
    topology,
    transient,
    wireColor,
    wireSnapTarget,
    wireStart,
    wireWaypoints,
  ]);

  const toCanvasLocal = (clientX: number, clientY: number): { sx: number; sy: number } => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return { sx: clientX, sy: clientY };
    return { sx: clientX - rect.left, sy: clientY - rect.top };
  };

  const handleToggleSwitch = useCallback(
    (comp: ComponentInstance) => {
      if (comp.defId === 'spst_switch' || comp.defId === 'pushbutton') {
        const cur = comp.params['closed'] ?? 0;
        onLiveParamAdjust(comp.id, 'closed', cur >= 0.5 ? 0 : 1);
      } else if (comp.defId === 'spdt_switch') {
        const cur = comp.params['position'] ?? 0;
        onLiveParamAdjust(comp.id, 'position', cur >= 0.5 ? 0 : 1);
      } else if (comp.defId === 'dip_switch_4') {
        const cur = comp.params['sw1'] ?? 0;
        onLiveParamAdjust(comp.id, 'sw1', cur >= 0.5 ? 0 : 1);
      }
    },
    [onLiveParamAdjust]
  );

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const { sx, sy } = toCanvasLocal(e.clientX, e.clientY);
    const cam = cameraRef.current;
    const vp = vpRef.current;
    const grid = cam.screenToGrid(sx, sy, vp);
    const worldF = cam.screenToWorldF(sx, sy, vp);

    canvasRef.current?.setPointerCapture(e.pointerId);

    // Right click cancels drafting or placement
    if (e.button === 2) {
      if (wireStart) {
        setWireStart(null);
        setWireWaypoints([]);
      } else if (placingDefId) {
        onCancelPlace();
      }
      return;
    }

    // Middle mouse or Pan tool always pans
    if (e.button === 1 || activeTool === 'pan') {
      dragRef.current = {
        kind: 'pan',
        startClientX: e.clientX,
        startClientY: e.clientY,
        startPanX: cam.panX,
        startPanY: cam.panY,
        moved: false,
      };
      return;
    }

    // Place mode
    if (placingDefId) {
      onPlaceComponent(placingDefId, grid, placingRotation);
      if (!e.shiftKey) {
        onCancelPlace();
      }
      return;
    }

    // Probe mode
    if (activeTool === 'probe') {
      const comp = topology.componentAtWorld(grid);
      onProbeClick(comp ? comp.id : null);
      return;
    }

    // Wire drafting mode
    if (activeTool === 'wire') {
      const snap = findBestSnapTarget(sx, sy);
      if (snap) {
        if (!wireStart) {
          setWireStart(snap.endpoint);
          setWireWaypoints([]);
        } else {
          if (!endpointsEqual(wireStart, snap.endpoint) || wireWaypoints.length > 0) {
            const startEp = wireStart;
            const endEp = snap.endpoint;
            const wps = [...wireWaypoints];
            onCommitTopologyMutation((t) => {
              const newId = t.addWire(startEp, endEp, wps, wireColor);
              if (newId !== null) onSelectWire(newId);
            });
          }
          setWireStart(null);
          setWireWaypoints([]);
          onSelectComp(null);
          onSelectBreadboard(null);
        }
        return;
      }

      // Allow tapping into an existing wire span cleanly via junction split
      const wireHits = findWireHitsAtScreen(sx, sy, 12);
      if (wireHits.length > 0) {
        const hitWire = wireHits[0];
        if (!wireStart) {
          onCommitTopologyMutation((t) => {
            const jId = t.splitWireWithJunction(hitWire.wire.id, hitWire.closestWorld);
            if (jId !== null) {
              setWireStart({ kind: 'Junction', id: jId });
              setWireWaypoints([]);
            }
          });
        } else {
          const startEp = wireStart;
          const wps = [...wireWaypoints];
          onCommitTopologyMutation((t) => {
            const jId = t.splitWireWithJunction(hitWire.wire.id, hitWire.closestWorld);
            if (jId !== null) {
              const newId = t.addWire(startEp, { kind: 'Junction', id: jId }, wps, wireColor);
              if (newId !== null) onSelectWire(newId);
            }
          });
          setWireStart(null);
          setWireWaypoints([]);
        }
        return;
      }

      // Intermediate waypoint or cancel
      if (wireStart) {
        setWireWaypoints((prev) => [...prev, grid]);
      }
      return;
    }

    // Select mode
    if (motionTarget.active) {
      const puckScreen = cam.worldToScreenFloat(motionTarget.pos.x, motionTarget.pos.y, vp);
      if (Math.hypot(sx - puckScreen.sx, sy - puckScreen.sy) <= Math.max(16, 16 * cam.zoom)) {
        dragRef.current = {
          kind: 'motion',
          lastTimeMs: performance.now(),
          lastPos: { ...motionTarget.pos },
        };
        return;
      }
    }

    // Generous wire selection (wires take precedence over breadboards and loose edges)
    const wireHits = findWireHitsAtScreen(sx, sy, WIRE_HIT_RADIUS_PX);
    const directComp = topology.componentAtWorld(grid);
    const directIsSwitch = directComp !== undefined && SWITCH_DEFS.has(directComp.defId);

    // If a wire is within 14px (and we aren't clicking right on a switch unless wire is right under cursor <5px)
    if (wireHits.length > 0 && (!directIsSwitch || wireHits[0].distPx <= 5)) {
      const hitIds = wireHits.map((h) => h.wire.id);
      let chosen = wireHits[0].wire.id;

      // Repeated click in the same spot cycles cleanly through overlapping wires
      const prevClick = lastWireClickRef.current;
      if (
        prevClick &&
        Math.hypot(sx - prevClick.sx, sy - prevClick.sy) <= 7 &&
        hitIds.length > 1 &&
        selectedWireId !== null &&
        hitIds.includes(selectedWireId)
      ) {
        const curIdx = hitIds.indexOf(selectedWireId);
        chosen = hitIds[(curIdx + 1) % hitIds.length];
      }
      lastWireClickRef.current = { sx, sy, ids: hitIds };

      onSelectWire(chosen);
      onSelectComp(null);
      onSelectBreadboard(null);
      setOverlapChoices(wireHits.length > 1 ? wireHits : []);
      setHighlightedWireId(null);
      return;
    }

    setOverlapChoices([]);
    lastWireClickRef.current = null;

    if (directComp) {
      onSelectComp(directComp.id);
      onSelectBreadboard(null);
      onSelectWire(null);
      if (!directComp.locked) {
        dragRef.current = {
          kind: 'comp',
          compId: directComp.id,
          startWorldF: worldF,
          lastDx: 0,
          lastDy: 0,
          moved: false,
          downClientX: e.clientX,
          downClientY: e.clientY,
        };
      }
      return;
    }

    const bb = topology.breadboardAtWorld(grid);
    if (bb) {
      onSelectBreadboard(bb.id);
      onSelectComp(null);
      onSelectWire(null);
      if (!bb.locked) {
        dragRef.current = {
          kind: 'board',
          boardId: bb.id,
          startWorldF: worldF,
          lastDx: 0,
          lastDy: 0,
          moved: false,
          downClientX: e.clientX,
          downClientY: e.clientY,
        };
      }
      return;
    }

    // Empty background: clear selection & drag to pan
    onSelectComp(null);
    onSelectBreadboard(null);
    onSelectWire(null);
    dragRef.current = {
      kind: 'pan',
      startClientX: e.clientX,
      startClientY: e.clientY,
      startPanX: cam.panX,
      startPanY: cam.panY,
      moved: false,
    };
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const { sx, sy } = toCanvasLocal(e.clientX, e.clientY);
    const cam = cameraRef.current;
    const vp = vpRef.current;
    const grid = cam.screenToGrid(sx, sy, vp);
    const worldF = cam.screenToWorldF(sx, sy, vp);

    setCursorGrid(grid);
    onCursorGridChange(grid, cam.zoomPercent());

    const drag = dragRef.current;
    if (drag.kind === 'pan') {
      const dx = e.clientX - drag.startClientX;
      const dy = e.clientY - drag.startClientY;
      if (Math.hypot(dx, dy) > 3) drag.moved = true;
      cam.panX = drag.startPanX + dx;
      cam.panY = drag.startPanY + dy;
      setLocalRedraw((n) => (n + 1) % 100000);
      return;
    }

    if (drag.kind === 'motion') {
      const now = performance.now();
      const dt = Math.max(0.008, (now - drag.lastTimeMs) / 1000);
      const nextPos: WorldPointF = { x: worldF.gx, y: worldF.gy };
      const vx = (nextPos.x - drag.lastPos.x) / dt;
      const vy = (nextPos.y - drag.lastPos.y) / dt;
      drag.lastTimeMs = now;
      drag.lastPos = nextPos;
      onMotionTargetMove(nextPos, vx, vy);
      return;
    }

    if (drag.kind === 'comp') {
      if (
        !drag.moved &&
        Math.hypot(e.clientX - drag.downClientX, e.clientY - drag.downClientY) < 5
      ) {
        return;
      }
      drag.moved = true;
      const totalDx = Math.round(worldF.gx - drag.startWorldF.gx);
      const totalDy = Math.round(worldF.gy - drag.startWorldF.gy);
      const stepDx = totalDx - drag.lastDx;
      const stepDy = totalDy - drag.lastDy;
      if (stepDx !== 0 || stepDy !== 0) {
        topology.moveComponent(drag.compId, stepDx, stepDy);
        drag.lastDx = totalDx;
        drag.lastDy = totalDy;
        setLocalRedraw((n) => (n + 1) % 100000);
      }
      return;
    }

    if (drag.kind === 'board') {
      if (
        !drag.moved &&
        Math.hypot(e.clientX - drag.downClientX, e.clientY - drag.downClientY) < 5
      ) {
        return;
      }
      drag.moved = true;
      const totalDx = Math.round(worldF.gx - drag.startWorldF.gx);
      const totalDy = Math.round(worldF.gy - drag.startWorldF.gy);
      const stepDx = totalDx - drag.lastDx;
      const stepDy = totalDy - drag.lastDy;
      if (stepDx !== 0 || stepDy !== 0) {
        topology.moveBreadboard(drag.boardId, stepDx, stepDy);
        drag.lastDx = totalDx;
        drag.lastDy = totalDy;
        setLocalRedraw((n) => (n + 1) % 100000);
      }
      return;
    }

    // Hover tracking
    if (activeTool === 'wire') {
      const snap = findBestSnapTarget(sx, sy);
      setWireSnapTarget(snap);
      if (snap && snap.endpoint.kind === 'BreadboardHole') {
        setHoveredHole({ board: snap.endpoint.hole.board, hole: snap.endpoint.hole.hole });
      } else {
        setHoveredHole(null);
      }
      const wHits = snap ? [] : findWireHitsAtScreen(sx, sy, 12);
      setHoveredWireId(wHits.length > 0 ? wHits[0].wire.id : null);
      setHoveredCompId(null);
      return;
    }

    setWireSnapTarget(null);
    const holeRef = topology.findBreadboardHoleAt(grid);
    setHoveredHole(holeRef);

    const wHits = findWireHitsAtScreen(sx, sy, WIRE_HIT_RADIUS_PX);
    if (wHits.length > 0) {
      setHoveredWireId(wHits[0].wire.id);
      setHoveredCompId(null);
    } else {
      setHoveredWireId(null);
      const hc = topology.componentAtWorld(grid);
      setHoveredCompId(hc ? hc.id : null);
    }
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (canvasRef.current?.hasPointerCapture(e.pointerId)) {
      canvasRef.current.releasePointerCapture(e.pointerId);
    }
    const drag = dragRef.current;
    dragRef.current = { kind: 'none' };

    if (drag.kind === 'comp') {
      if (drag.moved && (drag.lastDx !== 0 || drag.lastDy !== 0)) {
        const dx = drag.lastDx;
        const dy = drag.lastDy;
        // Restore pre-drag position then record one atomic Undo mutation
        topology.moveComponent(drag.compId, -dx, -dy);
        onCommitTopologyMutation((t) => {
          t.moveComponent(drag.compId, dx, dy);
        });
      } else if (!drag.moved) {
        const comp = topology.getComponent(drag.compId);
        if (comp && SWITCH_DEFS.has(comp.defId)) {
          handleToggleSwitch(comp);
        }
      }
    } else if (drag.kind === 'board' && drag.moved && (drag.lastDx !== 0 || drag.lastDy !== 0)) {
      const dx = drag.lastDx;
      const dy = drag.lastDy;
      topology.moveBreadboard(drag.boardId, -dx, -dy);
      onCommitTopologyMutation((t) => {
        t.moveBreadboard(drag.boardId, dx, dy);
      });
    }
  };

  const handleWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    const { sx, sy } = toCanvasLocal(e.clientX, e.clientY);
    const cam = cameraRef.current;
    const vp = vpRef.current;
    cam.zoomAt(-e.deltaY, sx, sy, vp);
    const grid = cam.screenToGrid(sx, sy, vp);
    setCursorGrid(grid);
    onCursorGridChange(grid, cam.zoomPercent());
    setLocalRedraw((n) => (n + 1) % 100000);
  };

  const cursorClass =
    activeTool === 'pan'
      ? 'cursor-grab active:cursor-grabbing'
      : activeTool === 'wire' || activeTool === 'probe' || placingDefId
      ? 'cursor-crosshair'
      : hoveredWireId !== null || hoveredCompId !== null
      ? 'cursor-pointer'
      : 'cursor-default';

  return (
    <div ref={containerRef} className="relative flex-1 min-h-0 min-w-0 bg-[#0d1015] overflow-hidden">
      <canvas
        ref={canvasRef}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerLeave={() => {
          setHoveredWireId(null);
          setHoveredCompId(null);
          setHoveredHole(null);
          setWireSnapTarget(null);
          onCursorGridChange(null, cameraRef.current.zoomPercent());
        }}
        onWheel={handleWheel}
        onContextMenu={(e) => e.preventDefault()}
        className={`w-full h-full block touch-none ${cursorClass}`}
      />

      {/* Overlapping wire quick-picker when multiple closely spaced wires fall under the click */}
      {overlapChoices.length > 1 && activeTool === 'select' && (
        <div className="absolute top-3 left-3 z-20 bg-[#141820]/95 border border-[#2d3748] rounded p-1.5 shadow-lg max-w-[280px] space-y-1">
          <div className="flex items-center justify-between gap-3 px-1">
            <span className="text-[10px] font-semibold uppercase tracking-wider text-[#7c8ba1]">
              Overlapping Wires ({overlapChoices.length})
            </span>
            <button
              type="button"
              onClick={() => {
                setOverlapChoices([]);
                setHighlightedWireId(null);
              }}
              className="text-[11px] text-[#7c8ba1] hover:text-white px-1 cursor-pointer"
            >
              ×
            </button>
          </div>
          <div className="space-y-0.5">
            {overlapChoices.slice(0, 5).map((item) => {
              const active = selectedWireId === item.wire.id;
              return (
                <button
                  key={item.wire.id}
                  type="button"
                  onMouseEnter={() => setHighlightedWireId(item.wire.id)}
                  onMouseLeave={() => setHighlightedWireId(null)}
                  onClick={() => {
                    onSelectWire(item.wire.id);
                    onSelectComp(null);
                    onSelectBreadboard(null);
                  }}
                  className={`w-full px-2 py-1 rounded text-left text-[11px] font-mono-tech flex items-center gap-2 cursor-pointer transition-colors ${
                    active
                      ? 'bg-[#0284c7]/35 text-white border border-[#38bdf8]/70'
                      : 'text-[#cbd5e1] hover:bg-[#1e2636] border border-transparent'
                  }`}
                >
                  <span
                    className="w-2.5 h-2.5 rounded-sm shrink-0 border border-black/40"
                    style={{ backgroundColor: wireColorHex(item.wire.color) }}
                  />
                  <span className="truncate">{item.label}</span>
                </button>
              );
            })}
          </div>
        </div>
      )}

      {/* Subtle active wire drafting hint */}
      {activeTool === 'wire' && wireStart && (
        <div className="absolute bottom-3 left-3 pointer-events-none px-2.5 py-1 rounded bg-[#141820]/90 border border-[#2a3344] text-[11px] font-mono-tech text-[#9fb0c7]">
          Routing {wireColorLabel(wireColor)} wire · Click destination pin/hole or empty grid waypoint · Right-click/Esc to cancel
        </div>
      )}
    </div>
  );
};
