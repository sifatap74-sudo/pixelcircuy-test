import { BreadboardInstance, RailPolarity, breadboardGridSize, breadboardHoleWorldPos, breadboardWorldBounds } from '../core/breadboard';
import { BENCH_POWER_SUPPLY_DEF, ComponentCatalog } from '../core/catalog';
import { GridPos, Rotation, rotateLocal, rotatedSize } from '../core/coord';
import { CompiledNetlist } from '../core/netlist';
import { ComponentId, Endpoint, TopologyStore, WireColor, wireColorHex } from '../core/topology';
import { DcSolution } from '../sim/dc';
import { OpticalEnvironmentSnapshot, WorkspaceMotionTarget } from '../sim/optics';
import { TransientEngine } from '../sim/transient';
import { IsoCamera, ViewportRect } from './iso';
import { drawComponentSprite } from './sprites';

export interface SnapTarget {
  endpoint: Endpoint;
  worldPos: GridPos;
  screenPos: { x: number; y: number };
  label: string;
}

export interface WorkspaceRenderState {
  topology: TopologyStore;
  netlist: CompiledNetlist;
  solution: DcSolution | null;
  transient: TransientEngine;
  optical: OpticalEnvironmentSnapshot;
  motionTarget: WorkspaceMotionTarget;
  selectedCompId: ComponentId | null;
  selectedBreadboardId: number | null;
  selectedWireId: number | null;
  hoveredCompId: ComponentId | null;
  highlightedCompId: ComponentId | null;
  hoveredHole: { board: number; hole: number } | null;
  hoveredWireId: number | null;
  highlightedWireId?: number | null;
  wireStart: Endpoint | null;
  wireWaypoints: GridPos[];
  wireColor: WireColor;
  wireSnapTarget: SnapTarget | null;
  cursorGrid: GridPos | null;
  placingDefId: string | null;
  placingRotation: Rotation;
  activeTool: 'select' | 'wire' | 'probe' | 'pan';
  interactiveHint?: { compId?: ComponentId | null; worldPos?: { x: number; y: number } | null; text: string } | null;
}

export function wireArchControlPoint(
  a: { x: number; y: number },
  b: { x: number; y: number },
  zoom: number
): { cx: number; cy: number } {
  const dist = Math.hypot(b.x - a.x, b.y - a.y);
  const lift = Math.min(28 * zoom, Math.max(6 * zoom, dist * 0.18));
  return {
    cx: (a.x + b.x) * 0.5,
    cy: (a.y + b.y) * 0.5 - lift,
  };
}

export function renderWorkspace(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  state: WorkspaceRenderState
): void {
  const { width, height } = vp;
  ctx.save();
  ctx.fillStyle = '#0d1015';
  ctx.fillRect(0, 0, width, height);

  drawIsometricGrid(ctx, cam, vp);

  // Render breadboards (sorted back-to-front by origin)
  const sortedBoards = [...state.topology.breadboards].sort(
    (a, b) => a.origin.x + a.origin.y - (b.origin.x + b.origin.y)
  );
  for (const bb of sortedBoards) {
    drawBreadboard(
      ctx,
      cam,
      vp,
      bb,
      bb.id === state.selectedBreadboardId,
      state.hoveredHole && state.hoveredHole.board === bb.id ? state.hoveredHole.hole : null,
      state.netlist,
      state.solution
    );
  }

  // Render LED optical beams & sensor detection cones underneath/around components
  drawOpticalAndSensorOverlays(ctx, cam, vp, state);

  // Render wires behind/around components
  drawAllWires(ctx, cam, vp, state);

  // Render components sorted by painter's depth (gx + gy)
  const sortedComps = [...state.topology.components].sort((a, b) => {
    const da = a.origin.x + a.origin.y;
    const db = b.origin.x + b.origin.y;
    if (da !== db) return da - db;
    return a.id - b.id;
  });

  for (const comp of sortedComps) {
    drawComponentSprite(ctx, cam, vp, comp, {
      reading: state.solution?.componentReadings.get(comp.id),
      unoReadback: state.solution?.unoTelemetry.get(comp.id),
      xfmrInfo: state.solution?.transformerTelemetry.get(comp.id),
      optical: state.optical,
      motorAngleRad: state.transient.motorShaftAngleRad.get(comp.id) ?? 0,
      simTimeSec: state.transient.timeSec,
      selected: comp.id === state.selectedCompId,
      hovered: comp.id === state.hoveredCompId,
      highlighted: comp.id === state.highlightedCompId,
    });
  }

  // Top-pass highlight for selected / hovered / disambiguated wires so wires crossing large boards stay visible & clear
  drawHighlightedWireOverlay(ctx, cam, vp, state);

  // Draggable Motion Target Puck (Phase 3)
  if (state.motionTarget.active) {
    drawMotionTargetPuck(ctx, cam, vp, state.motionTarget);
  }

  // In-progress wire preview + magnetic snap ring (Phase 9)
  drawActiveWirePreview(ctx, cam, vp, state);

  // Ghost placement preview
  if (state.placingDefId && state.cursorGrid) {
    drawPlacementGhost(ctx, cam, vp, state.placingDefId, state.cursorGrid, state.placingRotation);
  }

  // Interactive hover HUD badge (Phase 4 & wire hover)
  if (state.interactiveHint) {
    let anchor: { sx: number; sy: number } | null = null;
    if (state.interactiveHint.compId != null) {
      const comp = state.topology.getComponent(state.interactiveHint.compId);
      if (comp) anchor = cam.worldToScreenFloat(comp.origin.x, comp.origin.y, vp);
    } else if (state.interactiveHint.worldPos) {
      anchor = cam.worldToScreenFloat(state.interactiveHint.worldPos.x, state.interactiveHint.worldPos.y, vp);
    }
    if (anchor) {
      ctx.font = '600 11px "JetBrains Mono", monospace';
      const tw = ctx.measureText(state.interactiveHint.text).width + 14;
      const bx = Math.round(anchor.sx - tw * 0.5);
      const by = Math.round(anchor.sy - 46 * cam.zoom);
      ctx.fillStyle = 'rgba(15, 19, 26, 0.94)';
      ctx.strokeStyle = '#22d3ee';
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.roundRect(bx, by, tw, 20, 4);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = '#e2e8f0';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(state.interactiveHint.text, bx + tw * 0.5, by + 10);
    }
  }

  ctx.restore();
}

function drawIsometricGrid(ctx: CanvasRenderingContext2D, cam: IsoCamera, vp: ViewportRect): void {
  const c00 = cam.screenToWorldF(0, 0, vp);
  const c10 = cam.screenToWorldF(vp.width, 0, vp);
  const c01 = cam.screenToWorldF(0, vp.height, vp);
  const c11 = cam.screenToWorldF(vp.width, vp.height, vp);

  const minX = Math.floor(Math.min(c00.gx, c10.gx, c01.gx, c11.gx)) - 2;
  const maxX = Math.ceil(Math.max(c00.gx, c10.gx, c01.gx, c11.gx)) + 2;
  const minY = Math.floor(Math.min(c00.gy, c10.gy, c01.gy, c11.gy)) - 2;
  const maxY = Math.ceil(Math.max(c00.gy, c10.gy, c01.gy, c11.gy)) + 2;

  const spanX = maxX - minX;
  const spanY = maxY - minY;
  if (spanX > 220 || spanY > 220) return;

  ctx.lineWidth = 1;
  for (let gx = minX; gx <= maxX; gx++) {
    const major = gx % 5 === 0;
    ctx.strokeStyle = gx === 0 ? 'rgba(74, 122, 196, 0.55)' : major ? '#202838' : '#151a24';
    const a = cam.worldToScreenFloat(gx, minY, vp);
    const b = cam.worldToScreenFloat(gx, maxY, vp);
    ctx.beginPath();
    ctx.moveTo(a.sx, a.sy);
    ctx.lineTo(b.sx, b.sy);
    ctx.stroke();
  }
  for (let gy = minY; gy <= maxY; gy++) {
    const major = gy % 5 === 0;
    ctx.strokeStyle = gy === 0 ? 'rgba(45, 155, 130, 0.55)' : major ? '#202838' : '#151a24';
    const a = cam.worldToScreenFloat(minX, gy, vp);
    const b = cam.worldToScreenFloat(maxX, gy, vp);
    ctx.beginPath();
    ctx.moveTo(a.sx, a.sy);
    ctx.lineTo(b.sx, b.sy);
    ctx.stroke();
  }
}

function drawBreadboard(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  bb: BreadboardInstance,
  selected: boolean,
  hoveredHoleId: number | null,
  netlist: CompiledNetlist,
  solution: DcSolution | null
): void {
  const bounds = breadboardWorldBounds(bb);
  const pad = 0.48;
  const p00 = cam.worldToScreenFloat(bounds.minX - pad, bounds.minY - pad, vp);
  const p10 = cam.worldToScreenFloat(bounds.maxX + pad, bounds.minY - pad, vp);
  const p11 = cam.worldToScreenFloat(bounds.maxX + pad, bounds.maxY + pad, vp);
  const p01 = cam.worldToScreenFloat(bounds.minX - pad, bounds.maxY + pad, vp);
  const depthPx = 7 * cam.zoom;

  // Isometric extruded ABS plastic base slab
  ctx.fillStyle = '#bfb9aa';
  ctx.beginPath();
  ctx.moveTo(p01.sx, p01.sy);
  ctx.lineTo(p11.sx, p11.sy);
  ctx.lineTo(p11.sx, p11.sy + depthPx);
  ctx.lineTo(p01.sx, p01.sy + depthPx);
  ctx.closePath();
  ctx.fill();

  ctx.fillStyle = '#9e9788';
  ctx.beginPath();
  ctx.moveTo(p10.sx, p10.sy);
  ctx.lineTo(p11.sx, p11.sy);
  ctx.lineTo(p11.sx, p11.sy + depthPx);
  ctx.lineTo(p10.sx, p10.sy + depthPx);
  ctx.closePath();
  ctx.fill();

  ctx.fillStyle = '#e7e4db';
  ctx.strokeStyle = selected ? '#3b82f6' : '#57534e';
  ctx.lineWidth = selected ? 2.2 : 1.1;
  ctx.beginPath();
  ctx.moveTo(p00.sx, p00.sy);
  ctx.lineTo(p10.sx, p10.sy);
  ctx.lineTo(p11.sx, p11.sy);
  ctx.lineTo(p01.sx, p01.sy);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();

  const size = breadboardGridSize(bb.kind);
  const cols = bb.layout.holes.length > 0 ? size.width - 4 : 0;

  // Draw central DIP isolation trench(es)
  for (const sec of bb.layout.sections) {
    const tL0 = rotateLocal(bb.rotation, { x: 1.5, y: sec.trenchY - 0.35 }, size);
    const tR0 = rotateLocal(bb.rotation, { x: size.width - 2.5, y: sec.trenchY - 0.35 }, size);
    const tR1 = rotateLocal(bb.rotation, { x: size.width - 2.5, y: sec.trenchY + 0.35 }, size);
    const tL1 = rotateLocal(bb.rotation, { x: 1.5, y: sec.trenchY + 0.35 }, size);
    const q0 = cam.worldToScreenFloat(bb.origin.x + tL0.x, bb.origin.y + tL0.y, vp);
    const q1 = cam.worldToScreenFloat(bb.origin.x + tR0.x, bb.origin.y + tR0.y, vp);
    const q2 = cam.worldToScreenFloat(bb.origin.x + tR1.x, bb.origin.y + tR1.y, vp);
    const q3 = cam.worldToScreenFloat(bb.origin.x + tL1.x, bb.origin.y + tL1.y, vp);
    ctx.fillStyle = '#d0cbc0';
    ctx.beginPath();
    ctx.moveTo(q0.sx, q0.sy);
    ctx.lineTo(q1.sx, q1.sy);
    ctx.lineTo(q2.sx, q2.sy);
    ctx.lineTo(q3.sx, q3.sy);
    ctx.closePath();
    ctx.fill();
  }

  // Draw red (+) and blue (-) power bus rail lines (respecting split rails!)
  for (const rail of bb.layout.railRows) {
    const col = rail.polarity === RailPolarity.Positive ? '#dc2626' : '#2563eb';
    const yOff = rail.polarity === RailPolarity.Positive ? rail.y - 0.42 : rail.y + 0.42;
    const drawSeg = (xStart: number, xEnd: number) => {
      const a = rotateLocal(bb.rotation, { x: xStart, y: yOff }, size);
      const b = rotateLocal(bb.rotation, { x: xEnd, y: yOff }, size);
      const sa = cam.worldToScreenFloat(bb.origin.x + a.x, bb.origin.y + a.y, vp);
      const sb = cam.worldToScreenFloat(bb.origin.x + b.x, bb.origin.y + b.y, vp);
      ctx.strokeStyle = col;
      ctx.lineWidth = Math.max(1.1, 1.5 * cam.zoom);
      ctx.beginPath();
      ctx.moveTo(sa.sx, sa.sy);
      ctx.lineTo(sb.sx, sb.sy);
      ctx.stroke();
    };
    if (rail.splitX !== null) {
      drawSeg(2, rail.splitX - 1.2);
      drawSeg(rail.splitX + 0.8, size.width - 2.5);
    } else {
      drawSeg(2, size.width - 2.5);
    }
  }

  // Draw tie-point holes + highlight electrically shared net group of hovered hole
  const hoveredGroup =
    hoveredHoleId !== null ? bb.layout.holes[hoveredHoleId]?.internalNetGroup ?? null : null;
  const holeR = Math.max(1.5, 2.3 * cam.zoom);

  for (const h of bb.layout.holes) {
    const wp = breadboardHoleWorldPos(bb, h.id);
    if (!wp) continue;
    const s = cam.worldToScreenFloat(wp.x, wp.y, vp);
    const sameGroup = hoveredGroup !== null && h.internalNetGroup === hoveredGroup;

    let holeFill = '#18181b';
    if (sameGroup) {
      holeFill = '#22d3ee';
    } else if (solution) {
      const netId = netlist.holeToNet.get(`${bb.id}:${h.id}`);
      const v = netId !== undefined ? solution.nodeVoltages.get(netId) : undefined;
      if (v !== undefined && Math.abs(v) > 0.25) {
        holeFill = v > 0 ? '#7f1d1d' : '#1e3a8a';
      }
    }

    ctx.fillStyle = holeFill;
    ctx.fillRect(s.sx - holeR, s.sy - holeR * 0.72, holeR * 2, holeR * 1.44);
    if (h.id === hoveredHoleId) {
      ctx.strokeStyle = '#38bdf8';
      ctx.lineWidth = 1.6;
      ctx.strokeRect(s.sx - holeR - 1.5, s.sy - holeR - 1.5, holeR * 2 + 3, holeR * 2 + 3);
    }
  }
  void cols;
}

function drawOpticalAndSensorOverlays(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  state: WorkspaceRenderState
): void {
  // Active LED luminous optical cones
  for (const beam of state.optical.ledBeams) {
    if (beam.brightness <= 0.04) continue;
    const [r, g, b] = beam.colorRgb;
    const o = cam.worldToScreenFloat(beam.origin.x, beam.origin.y, vp);
    const endPos = cam.worldToScreenFloat(
      beam.origin.x + Math.cos(beam.dirAngleRad) * Math.min(7, beam.maxRangeGrid * 0.5),
      beam.origin.y + Math.sin(beam.dirAngleRad) * Math.min(7, beam.maxRangeGrid * 0.5),
      vp
    );
    const rad = Math.hypot(endPos.sx - o.sx, endPos.sy - o.sy);
    if (rad < 8) continue;
    const grad = ctx.createRadialGradient(o.sx, o.sy, 2, o.sx, o.sy, rad);
    grad.addColorStop(0, `rgba(${r},${g},${b},${Math.min(0.28, beam.brightness * 0.2)})`);
    grad.addColorStop(1, `rgba(${r},${g},${b},0)`);
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.arc(o.sx, o.sy, rad, 0, Math.PI * 2);
    ctx.fill();
  }

  // PIR & Optical Motion detection cones (when selected, hovered, or active)
  for (const pir of state.optical.pirStates.values()) {
    const show =
      pir.triggered ||
      pir.componentId === state.selectedCompId ||
      pir.componentId === state.hoveredCompId ||
      state.motionTarget.active;
    if (!show) continue;
    drawDetectionCone(
      ctx,
      cam,
      vp,
      pir.origin,
      pir.dirAngleRad,
      pir.halfAngleRad,
      pir.rangeGrid,
      pir.triggered ? 'rgba(245, 158, 11, 0.20)' : 'rgba(59, 130, 246, 0.10)',
      pir.triggered ? 'rgba(245, 158, 11, 0.55)' : 'rgba(59, 130, 246, 0.35)'
    );
  }

  for (const opt of state.optical.opticalMotionStates.values()) {
    const show =
      opt.doHigh ||
      opt.componentId === state.selectedCompId ||
      opt.componentId === state.hoveredCompId ||
      state.motionTarget.active;
    if (!show) continue;
    drawDetectionCone(
      ctx,
      cam,
      vp,
      opt.origin,
      opt.dirAngleRad,
      opt.halfAngleRad,
      opt.rangeGrid,
      opt.doHigh ? 'rgba(34, 211, 238, 0.22)' : 'rgba(34, 211, 238, 0.10)',
      opt.doHigh ? 'rgba(34, 211, 238, 0.65)' : 'rgba(34, 211, 238, 0.35)'
    );
  }
}

function drawDetectionCone(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  origin: { x: number; y: number },
  dirRad: number,
  halfRad: number,
  rangeGrid: number,
  fillCol: string,
  strokeCol: string
): void {
  const o = cam.worldToScreenFloat(origin.x, origin.y, vp);
  const steps = 16;
  ctx.save();
  ctx.fillStyle = fillCol;
  ctx.strokeStyle = strokeCol;
  ctx.lineWidth = 1.2;
  ctx.setLineDash([4, 4]);
  ctx.beginPath();
  ctx.moveTo(o.sx, o.sy);
  for (let i = 0; i <= steps; i++) {
    const a = dirRad - halfRad + (2 * halfRad * i) / steps;
    const p = cam.worldToScreenFloat(origin.x + Math.cos(a) * rangeGrid, origin.y + Math.sin(a) * rangeGrid, vp);
    ctx.lineTo(p.sx, p.sy);
  }
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
  ctx.restore();
}

function drawMotionTargetPuck(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  target: WorkspaceMotionTarget
): void {
  const s = cam.worldToScreenFloat(target.pos.x, target.pos.y, vp);
  const r = Math.max(9, 12 * cam.zoom);
  const grad = ctx.createRadialGradient(s.sx, s.sy, 2, s.sx, s.sy, r * 1.9);
  grad.addColorStop(0, 'rgba(251, 146, 60, 0.55)');
  grad.addColorStop(1, 'rgba(251, 146, 60, 0)');
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.arc(s.sx, s.sy, r * 1.9, 0, Math.PI * 2);
  ctx.fill();

  ctx.fillStyle = '#f97316';
  ctx.strokeStyle = '#fff7ed';
  ctx.lineWidth = 1.8;
  ctx.beginPath();
  ctx.arc(s.sx, s.sy, r * 0.72, 0, Math.PI * 2);
  ctx.fill();
  ctx.stroke();

  ctx.fillStyle = '#fed7aa';
  ctx.font = '700 10px "JetBrains Mono", monospace';
  ctx.textAlign = 'center';
  ctx.fillText('TARGET', s.sx, s.sy - r - 4);
}

function drawAllWires(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  state: WorkspaceRenderState
): void {
  const z = cam.zoom;
  for (const w of state.topology.wires) {
    const pA = state.topology.endpointWorldPos(w.a);
    const pB = state.topology.endpointWorldPos(w.b);
    if (!pA || !pB) continue;

    const pts: Array<{ x: number; y: number }> = [
      pA,
      ...w.waypoints,
      pB,
    ].map((gp) => {
      const sp = cam.worldToScreenFloat(gp.x, gp.y, vp);
      return { x: sp.sx, y: sp.sy };
    });

    const isSel = w.id === state.selectedWireId;
    const isHov = w.id === state.hoveredWireId || w.id === state.highlightedWireId;
    const color = wireColorHex(w.color);

    // Outer dark jacket / glow border
    ctx.save();
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.strokeStyle = isSel ? '#ffffff' : isHov ? '#38bdf8' : '#090c12';
    ctx.lineWidth = Math.max(4.4, (isSel || isHov ? 8.0 : 5.4) * z);
    traceArchWirePath(ctx, pts, z);
    ctx.stroke();

    // Inner colored insulation
    ctx.strokeStyle = color;
    ctx.lineWidth = Math.max(2.5, (isSel || isHov ? 4.0 : 3.4) * z);
    traceArchWirePath(ctx, pts, z);
    ctx.stroke();

    // Animated current-flow pulse if connected to an energized net
    if (state.solution && state.transient.timeSec > 0) {
      const netId = state.netlist.netOfEndpoint(w.a);
      const v = netId !== null ? state.solution.nodeVoltages.get(netId) ?? 0 : 0;
      if (Math.abs(v) > 0.4) {
        ctx.strokeStyle = 'rgba(255,255,255,0.45)';
        ctx.lineWidth = Math.max(1.2, 1.5 * z);
        ctx.setLineDash([4 * z, 14 * z]);
        ctx.lineDashOffset = -(state.transient.timeSec * 36 * z);
        traceArchWirePath(ctx, pts, z);
        ctx.stroke();
      }
    }
    ctx.restore();
  }

  // Render wire junctions
  for (const j of state.topology.junctions) {
    const s = cam.worldToScreenFloat(j.pos.x, j.pos.y, vp);
    ctx.fillStyle = '#eab308';
    ctx.strokeStyle = '#090d14';
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.arc(s.sx, s.sy, Math.max(3, 4.2 * z), 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
  }
}

function drawHighlightedWireOverlay(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  state: WorkspaceRenderState
): void {
  const z = cam.zoom;
  const targets = [state.hoveredWireId, state.highlightedWireId, state.selectedWireId].filter(
    (id, idx, arr): id is number => id !== null && id !== undefined && arr.indexOf(id) === idx
  );
  if (targets.length === 0) return;

  for (const wid of targets) {
    const w = state.topology.getWire(wid);
    if (!w) continue;
    const pA = state.topology.endpointWorldPos(w.a);
    const pB = state.topology.endpointWorldPos(w.b);
    if (!pA || !pB) continue;

    const pts = [pA, ...w.waypoints, pB].map((gp) => {
      const sp = cam.worldToScreenFloat(gp.x, gp.y, vp);
      return { x: sp.sx, y: sp.sy };
    });

    const isSel = wid === state.selectedWireId;
    const isHl = wid === state.highlightedWireId;
    const color = wireColorHex(w.color);

    ctx.save();
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    // Crisp outer halo on top of components so wire path is unmistakable
    ctx.strokeStyle = isSel ? 'rgba(255, 255, 255, 0.92)' : isHl ? 'rgba(34, 211, 238, 0.95)' : 'rgba(56, 189, 248, 0.78)';
    ctx.lineWidth = Math.max(7.2, 8.6 * z);
    traceArchWirePath(ctx, pts, z);
    ctx.stroke();

    // Inner wire core
    ctx.strokeStyle = color;
    ctx.lineWidth = Math.max(3.2, 4.0 * z);
    traceArchWirePath(ctx, pts, z);
    ctx.stroke();

    // Endpoint pin/hole handle rings
    const first = pts[0];
    const last = pts[pts.length - 1];
    for (const ep of [first, last]) {
      ctx.fillStyle = isSel ? '#ffffff' : '#38bdf8';
      ctx.strokeStyle = '#090c12';
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.arc(ep.x, ep.y, Math.max(3.6, 4.4 * z), 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    }
    ctx.restore();
  }
}

function traceArchWirePath(
  ctx: CanvasRenderingContext2D,
  pts: Array<{ x: number; y: number }>,
  zoom: number
): void {
  if (pts.length < 2) return;
  ctx.beginPath();
  ctx.moveTo(pts[0].x, pts[0].y);
  for (let i = 0; i < pts.length - 1; i++) {
    const a = pts[i];
    const b = pts[i + 1];
    const { cx, cy } = wireArchControlPoint(a, b, zoom);
    ctx.quadraticCurveTo(cx, cy, b.x, b.y);
  }
}

function drawActiveWirePreview(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  state: WorkspaceRenderState
): void {
  const z = cam.zoom;
  if (state.wireSnapTarget) {
    const sp = state.wireSnapTarget.screenPos;
    ctx.save();
    ctx.strokeStyle = '#22d3ee';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(sp.x, sp.y, Math.max(7, 9 * z), 0, Math.PI * 2);
    ctx.stroke();

    ctx.font = '600 10px "JetBrains Mono", monospace';
    const w = ctx.measureText(state.wireSnapTarget.label).width + 10;
    ctx.fillStyle = 'rgba(13,16,21,0.92)';
    ctx.fillRect(sp.x + 10, sp.y - 18, w, 16);
    ctx.strokeStyle = '#22d3ee';
    ctx.lineWidth = 1;
    ctx.strokeRect(sp.x + 10, sp.y - 18, w, 16);
    ctx.fillStyle = '#e2e8f0';
    ctx.textBaseline = 'middle';
    ctx.fillText(state.wireSnapTarget.label, sp.x + 15, sp.y - 10);
    ctx.restore();
  }

  if (!state.wireStart) return;
  const startWorld = state.topology.endpointWorldPos(state.wireStart);
  if (!startWorld) return;

  const endWorld = state.wireSnapTarget?.worldPos ?? state.cursorGrid;
  if (!endWorld) return;

  const pts = [startWorld, ...state.wireWaypoints, endWorld].map((gp) => {
    const s = cam.worldToScreenFloat(gp.x, gp.y, vp);
    return { x: s.sx, y: s.sy };
  });

  ctx.save();
  ctx.strokeStyle = wireColorHex(state.wireColor);
  ctx.lineWidth = Math.max(2, 3 * z);
  ctx.setLineDash([6, 4]);
  traceArchWirePath(ctx, pts, z);
  ctx.stroke();
  ctx.restore();
}

function drawPlacementGhost(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  defId: string,
  cursor: GridPos,
  rotation: Rotation
): void {
  const def = ComponentCatalog.byId(defId);
  if (!def) return;
  const size = rotatedSize(rotation, def.footprint.size);
  const p00 = cam.worldToScreenFloat(cursor.x - 0.4, cursor.y - 0.4, vp);
  const p10 = cam.worldToScreenFloat(cursor.x + size.width - 0.6, cursor.y - 0.4, vp);
  const p11 = cam.worldToScreenFloat(cursor.x + size.width - 0.6, cursor.y + size.height - 0.6, vp);
  const p01 = cam.worldToScreenFloat(cursor.x - 0.4, cursor.y + size.height - 0.6, vp);

  ctx.save();
  ctx.fillStyle = 'rgba(59, 130, 246, 0.16)';
  ctx.strokeStyle = '#3b82f6';
  ctx.lineWidth = 1.6;
  ctx.setLineDash([5, 3]);
  ctx.beginPath();
  ctx.moveTo(p00.sx, p00.sy);
  ctx.lineTo(p10.sx, p10.sy);
  ctx.lineTo(p11.sx, p11.sy);
  ctx.lineTo(p01.sx, p01.sy);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
  ctx.restore();
  void rotateLocal;
}
