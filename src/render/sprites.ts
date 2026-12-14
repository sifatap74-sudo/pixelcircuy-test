import { BreadboardKind, breadboardFromDefId, breadboardSpec } from '../core/breadboard';
import { BENCH_POWER_SUPPLY_DEF, ComponentCatalog, ComponentDef } from '../core/catalog';
import { Rotation } from '../core/coord';
import { LedColor, ParamUnit, componentRatings, formatEngineering, ledColorRgb } from '../core/electrical';
import { ComponentInstance, componentBounds, componentFootprint, componentPinWorldPos } from '../core/topology';
import { getComponentVariant } from '../core/variants';
import { ComponentDcReading, TransformerSolveInfo, UnoSolveReadback } from '../sim/dc';
import { OpticalEnvironmentSnapshot } from '../sim/optics';
import { IsoCamera, ViewportRect } from './iso';

export interface SpriteRenderContext {
  reading?: ComponentDcReading;
  unoReadback?: UnoSolveReadback;
  xfmrInfo?: TransformerSolveInfo;
  optical?: OpticalEnvironmentSnapshot;
  motorAngleRad?: number;
  simTimeSec?: number;
  selected?: boolean;
  hovered?: boolean;
  highlighted?: boolean;
}

const EIA_COLORS = [
  '#18181b', // 0 black
  '#7c3f1d', // 1 brown
  '#dc2626', // 2 red
  '#ea580c', // 3 orange
  '#eab308', // 4 yellow
  '#16a34a', // 5 green
  '#2563eb', // 6 blue
  '#9333ea', // 7 violet
  '#71717a', // 8 grey
  '#f4f4f5', // 9 white
];

function eiaBandsForOhms(ohms: number, precision5Band: boolean): string[] {
  const val = Math.max(0.01, Math.abs(ohms));
  if (precision5Band) {
    let exp = Math.floor(Math.log10(val)) - 2;
    let mant = Math.round(val / Math.pow(10, exp));
    if (mant >= 1000) {
      mant = Math.round(mant / 10);
      exp += 1;
    }
    const d1 = Math.max(0, Math.min(9, Math.floor(mant / 100)));
    const d2 = Math.max(0, Math.min(9, Math.floor((mant % 100) / 10)));
    const d3 = Math.max(0, Math.min(9, mant % 10));
    const mult =
      exp === -1 ? '#d4af37' : exp === -2 ? '#cbd5e1' : EIA_COLORS[Math.max(0, Math.min(9, exp))];
    return [EIA_COLORS[d1], EIA_COLORS[d2], EIA_COLORS[d3], mult, '#7c3f1d'];
  }
  let exp = Math.floor(Math.log10(val)) - 1;
  let mant = Math.round(val / Math.pow(10, exp));
  if (mant >= 100) {
    mant = Math.round(mant / 10);
    exp += 1;
  }
  const d1 = Math.max(0, Math.min(9, Math.floor(mant / 10)));
  const d2 = Math.max(0, Math.min(9, mant % 10));
  const mult =
    exp === -1 ? '#d4af37' : exp === -2 ? '#cbd5e1' : EIA_COLORS[Math.max(0, Math.min(9, exp))];
  return [EIA_COLORS[d1], EIA_COLORS[d2], mult, '#d4af37'];
}

function pt(cam: IsoCamera, vp: ViewportRect, gx: number, gy: number, zPx = 0): { x: number; y: number } {
  const s = cam.worldToScreenFloat(gx, gy, vp);
  return { x: s.sx, y: s.sy - zPx * cam.zoom };
}

function fillIsoBox(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  z0: number,
  z1: number,
  topCol: string,
  leftCol: string,
  rightCol: string,
  strokeCol = 'rgba(9,12,18,0.85)'
): void {
  const b00 = pt(cam, vp, x0, y0, z0);
  const b10 = pt(cam, vp, x1, y0, z0);
  const b11 = pt(cam, vp, x1, y1, z0);
  const b01 = pt(cam, vp, x0, y1, z0);
  const t00 = pt(cam, vp, x0, y0, z1);
  const t10 = pt(cam, vp, x1, y0, z1);
  const t11 = pt(cam, vp, x1, y1, z1);
  const t01 = pt(cam, vp, x0, y1, z1);

  ctx.lineWidth = Math.max(0.8, cam.zoom * 0.9);
  ctx.lineJoin = 'round';

  // Left visible face (x0..x1 at y1)
  ctx.fillStyle = leftCol;
  ctx.beginPath();
  ctx.moveTo(b01.x, b01.y);
  ctx.lineTo(b11.x, b11.y);
  ctx.lineTo(t11.x, t11.y);
  ctx.lineTo(t01.x, t01.y);
  ctx.closePath();
  ctx.fill();
  ctx.strokeStyle = strokeCol;
  ctx.stroke();

  // Right visible face (y0..y1 at x1)
  ctx.fillStyle = rightCol;
  ctx.beginPath();
  ctx.moveTo(b10.x, b10.y);
  ctx.lineTo(b11.x, b11.y);
  ctx.lineTo(t11.x, t11.y);
  ctx.lineTo(t10.x, t10.y);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();

  // Top face
  ctx.fillStyle = topCol;
  ctx.beginPath();
  ctx.moveTo(t00.x, t00.y);
  ctx.lineTo(t10.x, t10.y);
  ctx.lineTo(t11.x, t11.y);
  ctx.lineTo(t01.x, t01.y);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
  void b00;
}

function drawCylinderIso(
  ctx: CanvasRenderingContext2D,
  cx: number,
  botY: number,
  rx: number,
  ry: number,
  h: number,
  sideGradLeft: string,
  sideGradRight: string,
  topCol: string,
  stripeCol?: string
): void {
  const grad = ctx.createLinearGradient(cx - rx, 0, cx + rx, 0);
  grad.addColorStop(0, sideGradLeft);
  grad.addColorStop(0.35, topCol);
  grad.addColorStop(1, sideGradRight);

  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.moveTo(cx - rx, botY - h);
  ctx.lineTo(cx - rx, botY);
  ctx.ellipse(cx, botY, rx, ry, 0, Math.PI, 0, true);
  ctx.lineTo(cx + rx, botY - h);
  ctx.closePath();
  ctx.fill();
  ctx.strokeStyle = 'rgba(8,10,16,0.85)';
  ctx.lineWidth = Math.max(0.8, rx * 0.08);
  ctx.stroke();

  if (stripeCol) {
    ctx.fillStyle = stripeCol;
    ctx.fillRect(cx + rx * 0.34, botY - h + ry * 0.25, rx * 0.32, h - ry * 0.15);
  }

  ctx.fillStyle = topCol;
  ctx.beginPath();
  ctx.ellipse(cx, botY - h, rx, ry, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.stroke();
}

function boundsBox(def: ComponentDef, comp: ComponentInstance): { x: number; y: number; width: number; height: number } {
  const r = componentBounds(def, comp);
  return {
    x: r.minX,
    y: r.minY,
    width: r.maxX - r.minX + 1,
    height: r.maxY - r.minY + 1,
  };
}

function drawPinLeads(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  def: ComponentDef,
  comp: ComponentInstance,
  zBody: number,
  polarizedPositivePinId: number | null
): Array<{ pinId: number; name: string; pos: { x: number; y: number } }> {
  const fp = componentFootprint(def, comp);
  const out: Array<{ pinId: number; name: string; pos: { x: number; y: number } }> = [];
  const bounds = boundsBox(def, comp);
  const cx = bounds.x + bounds.width * 0.5 - 0.5;
  const cy = bounds.y + bounds.height * 0.5 - 0.5;
  const bodyCenter = pt(cam, vp, cx, cy, zBody);

  for (const pin of fp.pins) {
    const wp = componentPinWorldPos(def, comp, pin.id);
    if (!wp) continue;
    const p = pt(cam, vp, wp.x, wp.y, 0);
    const r = Math.max(2.2, 3.2 * cam.zoom);

    // Metallic lead from raised component body down into pin hole
    ctx.strokeStyle = '#9aa6b8';
    ctx.lineWidth = Math.max(1.2, 2.0 * cam.zoom);
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(bodyCenter.x + (p.x - bodyCenter.x) * 0.45, bodyCenter.y + (p.y - bodyCenter.y) * 0.3);
    ctx.lineTo(p.x, p.y - 4 * cam.zoom);
    ctx.lineTo(p.x, p.y);
    ctx.stroke();

    // Pin socket ring + red positive sleeve if polarized anode/+
    const isPos = polarizedPositivePinId !== null && pin.id === polarizedPositivePinId;
    if (isPos) {
      ctx.strokeStyle = '#ef4444';
      ctx.lineWidth = Math.max(1.5, 2.4 * cam.zoom);
      ctx.beginPath();
      ctx.moveTo(p.x, p.y - 5.5 * cam.zoom);
      ctx.lineTo(p.x, p.y - 1.5 * cam.zoom);
      ctx.stroke();
    }
    ctx.fillStyle = isPos ? '#f87171' : '#d1d5db';
    ctx.beginPath();
    ctx.arc(p.x, p.y, r, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = '#090d14';
    ctx.lineWidth = 1;
    ctx.stroke();

    out.push({ pinId: pin.id, name: pin.name, pos: p });
  }
  return out;
}

function drawStatusOverlayEffects(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  comp: ComponentInstance,
  center: { x: number; y: number },
  def: ComponentDef,
  rc: SpriteRenderContext
): void {
  const bounds = boundsBox(def, comp);
  // Selection / hover / disambiguation outline
  if (rc.selected || rc.hovered || rc.highlighted) {
    const p00 = pt(cam, vp, bounds.x - 0.35, bounds.y - 0.35, 0);
    const p10 = pt(cam, vp, bounds.x + bounds.width - 0.65, bounds.y - 0.35, 0);
    const p11 = pt(cam, vp, bounds.x + bounds.width - 0.65, bounds.y + bounds.height - 0.65, 0);
    const p01 = pt(cam, vp, bounds.x - 0.35, bounds.y + bounds.height - 0.65, 0);
    ctx.save();
    ctx.strokeStyle = rc.highlighted ? '#22d3ee' : rc.selected ? '#3b82f6' : 'rgba(148,163,184,0.85)';
    ctx.lineWidth = rc.selected || rc.highlighted ? 2.2 : 1.4;
    if (!rc.selected && !rc.highlighted) ctx.setLineDash([4, 3]);
    ctx.beginPath();
    ctx.moveTo(p00.x, p00.y);
    ctx.lineTo(p10.x, p10.y);
    ctx.lineTo(p11.x, p11.y);
    ctx.lineTo(p01.x, p01.y);
    ctx.closePath();
    ctx.stroke();
    ctx.restore();
  }

  // Thermal glow above 65 C
  if (comp.tempC > 65 && !comp.damaged) {
    const heat = Math.min(1, (comp.tempC - 65) / 85);
    const rad = Math.max(14, 24 * cam.zoom);
    const g = ctx.createRadialGradient(center.x, center.y, 1, center.x, center.y, rad);
    g.addColorStop(0, `rgba(249,115,22,${0.38 * heat})`);
    g.addColorStop(0.6, `rgba(239,68,68,${0.18 * heat})`);
    g.addColorStop(1, 'rgba(239,68,68,0)');
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(center.x, center.y, rad, 0, Math.PI * 2);
    ctx.fill();
  }

  // Burnt / damaged scorch mark & X tag
  if (comp.damaged) {
    const rad = Math.max(12, 20 * cam.zoom);
    const g = ctx.createRadialGradient(center.x, center.y, 2, center.x, center.y, rad);
    g.addColorStop(0, 'rgba(15,15,15,0.85)');
    g.addColorStop(0.7, 'rgba(30,20,18,0.45)');
    g.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(center.x, center.y, rad, 0, Math.PI * 2);
    ctx.fill();

    ctx.strokeStyle = '#ef4444';
    ctx.lineWidth = Math.max(1.8, 2.2 * cam.zoom);
    const s = 6 * cam.zoom;
    ctx.beginPath();
    ctx.moveTo(center.x - s, center.y - s);
    ctx.lineTo(center.x + s, center.y + s);
    ctx.moveTo(center.x + s, center.y - s);
    ctx.lineTo(center.x - s, center.y + s);
    ctx.stroke();
  }
}

export function drawComponentSprite(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  comp: ComponentInstance,
  rc: SpriteRenderContext = {}
): void {
  const def = ComponentCatalog.byId(comp.defId) ?? (comp.defId === 'bench_power_supply' ? BENCH_POWER_SUPPLY_DEF : undefined);
  if (!def) return;

  const variant = getComponentVariant(comp.defId, comp.variantIndex);
  const style = variant?.visualStyle ?? 'default';
  const fp = componentFootprint(def, comp);
  const bounds = boundsBox(def, comp);
  const cx = bounds.x + bounds.width * 0.5 - 0.5;
  const cy = bounds.y + bounds.height * 0.5 - 0.5;
  const z = cam.zoom;
  const centerScreen = pt(cam, vp, cx, cy, fp.bodyHeightPx * 0.5);

  const ratings = componentRatings(def.electrical.model, comp.params, def.electrical.maxPowerWatts);
  const isPolarized = ratings ? !ratings.allowReversePolarity : false;
  const posPin = isPolarized && fp.pins.length >= 2 ? 1 : null;
  void posPin;

  // Special multi-pin / large board renderers first
  if (comp.defId === 'arduino_uno_r3') {
    drawArduinoUnoR3(ctx, cam, vp, def, comp, rc);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'bench_power_supply') {
    drawBenchPsuUnit(ctx, cam, vp, def, comp, rc);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'resistor') {
    const p1 = componentPinWorldPos(def, comp, 1) ?? { x: bounds.x, y: bounds.y };
    const p2 = componentPinWorldPos(def, comp, 2) ?? { x: bounds.x + 1, y: bounds.y };
    drawPinLeads(ctx, cam, vp, def, comp, 9, null);
    drawResistorBody(ctx, cam, vp, p1, p2, comp.params['resistance'] ?? 1000, style);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 16 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'potentiometer') {
    drawPinLeads(ctx, cam, vp, def, comp, 11, null);
    drawPotentiometerBody(ctx, cam, vp, bounds, comp.params['wiper'] ?? 0.5, style);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 20 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'capacitor' || comp.defId === 'cap_electrolytic' || comp.defId === 'cap_elec_low_esr') {
    const polarized = comp.defId !== 'capacitor';
    drawPinLeads(ctx, cam, vp, def, comp, 10, polarized ? 1 : null);
    drawCapacitorBody(ctx, cam, vp, comp, bounds, style, polarized);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 22 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'inductor') {
    const p1 = componentPinWorldPos(def, comp, 1) ?? { x: bounds.x, y: bounds.y };
    const p2 = componentPinWorldPos(def, comp, 2) ?? { x: bounds.x + 1, y: bounds.y };
    drawPinLeads(ctx, cam, vp, def, comp, 10, null);
    drawInductorBody(ctx, cam, vp, p1, p2, centerScreen, style);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 20 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (def.electrical.model.kind === 'Led') {
    drawPinLeads(ctx, cam, vp, def, comp, 12, 1);
    drawLedBody(ctx, centerScreen, def.electrical.model.color, rc.reading?.ledBrightness ?? 0, comp.damaged, z, style);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 24 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'diode' || comp.defId === 'diode_schottky' || comp.defId === 'zener_diode') {
    const p1 = componentPinWorldPos(def, comp, 1) ?? { x: bounds.x, y: bounds.y };
    const p2 = componentPinWorldPos(def, comp, 2) ?? { x: bounds.x + 1, y: bounds.y };
    drawPinLeads(ctx, cam, vp, def, comp, 8, 1);
    drawDiodeBody(ctx, cam, vp, p1, p2, comp.defId, style);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 16 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'bjt_npn' || comp.defId === 'bjt_pnp' || comp.defId === 'mosfet_n' || comp.defId === 'mosfet_p') {
    const pkg = variant?.transistorSpec?.packageStyle ?? variant?.mosfetSpec?.packageStyle ?? 'to92';
    const isSmd = pkg === 'sot23';
    if (!isSmd) {
      const leadZ = pkg === 'to220' || pkg === 'to247' || pkg === 'to126' ? 14 : pkg === 'to92l' ? 13 : 10;
      drawPinLeads(ctx, cam, vp, def, comp, leadZ, null);
    }
    drawTransistorBody(ctx, cam, vp, def, comp, bounds, centerScreen, variant, style, rc);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - (isSmd ? 18 : 26) * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId.startsWith('reg_')) {
    drawPinLeads(ctx, cam, vp, def, comp, 12, null);
    drawRegulatorBody(ctx, cam, vp, bounds, centerScreen, comp.defId, style, rc.reading?.regStatus?.mode);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 26 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'dc_motor') {
    drawPinLeads(ctx, cam, vp, def, comp, 12, 1);
    drawDcMotorBody(ctx, centerScreen, rc.motorAngleRad ?? 0, rc.reading?.motorRpm ?? 0, z, style);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 34 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'transformer' || comp.defId === 'transformer_stepup') {
    drawPinLeads(ctx, cam, vp, def, comp, 8, null);
    drawTransformerBody(ctx, cam, vp, def, comp, bounds, rc.xfmrInfo, style);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 34 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'ldr_sensor' || comp.defId === 'pir_sensor' || comp.defId === 'optical_motion_sensor') {
    drawPinLeads(ctx, cam, vp, def, comp, 9, comp.defId !== 'ldr_sensor' ? 1 : null);
    drawSensorBody(ctx, cam, vp, comp, bounds, centerScreen, rc, style);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 24 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (
    comp.defId === 'spst_switch' ||
    comp.defId === 'spdt_switch' ||
    comp.defId === 'pushbutton' ||
    comp.defId === 'dip_switch_4'
  ) {
    drawPinLeads(ctx, cam, vp, def, comp, 9, null);
    drawSwitchBody(ctx, cam, vp, comp, bounds, centerScreen);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 22 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (comp.defId === 'battery_9v' || comp.defId === 'dc_source' || comp.defId === 'usb_5v_source' || comp.defId === 'ac_source' || comp.defId === 'ground') {
    if (comp.defId !== 'ground') {
      drawPinLeads(ctx, cam, vp, def, comp, 10, comp.defId !== 'ac_source' ? 2 : null);
    } else {
      drawPinLeads(ctx, cam, vp, def, comp, 6, null);
    }
    drawSourceOrGroundBody(ctx, cam, vp, comp, bounds, centerScreen, rc.simTimeSec ?? 0);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 24 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  if (
    comp.defId === 'voltmeter' ||
    comp.defId === 'ammeter' ||
    comp.defId === 'multimeter' ||
    comp.defId === 'oscilloscope_probe'
  ) {
    drawPinLeads(ctx, cam, vp, def, comp, 10, comp.defId === 'oscilloscope_probe' ? 2 : 1);
    drawInstrumentBody(ctx, cam, vp, comp, bounds, centerScreen, rc.reading);
    drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 24 * z, z, rc.selected);
    drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
    return;
  }

  // DIP ICs: 555, OpAmp, Logic gates, 8-pin MCU
  drawPinLeads(ctx, cam, vp, def, comp, 8, null);
  drawIcPackageBody(ctx, cam, vp, def, comp, bounds, centerScreen);
  drawDesignatorTag(ctx, comp.designator, centerScreen.x, centerScreen.y - 20 * z, z, rc.selected);
  drawStatusOverlayEffects(ctx, cam, vp, comp, centerScreen, def, rc);
}

function drawDesignatorTag(
  ctx: CanvasRenderingContext2D,
  label: string,
  x: number,
  y: number,
  zoom: number,
  selected?: boolean
): void {
  if (zoom < 0.45) return;
  ctx.save();
  ctx.font = `600 ${Math.max(9, Math.round(10 * Math.min(1.25, zoom)))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  const w = ctx.measureText(label).width + 8;
  const h = Math.max(13, 14 * Math.min(1.2, zoom));
  ctx.fillStyle = selected ? 'rgba(30, 58, 138, 0.92)' : 'rgba(13, 16, 21, 0.82)';
  ctx.fillRect(x - w * 0.5, y - h * 0.5, w, h);
  ctx.strokeStyle = selected ? '#3b82f6' : 'rgba(58,70,92,0.75)';
  ctx.lineWidth = 1;
  ctx.strokeRect(x - w * 0.5, y - h * 0.5, w, h);
  ctx.fillStyle = selected ? '#f8fafc' : '#cbd5e1';
  ctx.fillText(label, x, y + 0.5);
  ctx.restore();
}

function drawResistorBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  p1: { x: number; y: number },
  p2: { x: number; y: number },
  resistance: number,
  style: string
): void {
  const z = cam.zoom;
  const s1 = pt(cam, vp, p1.x, p1.y, 9);
  const s2 = pt(cam, vp, p2.x, p2.y, 9);
  const dx = s2.x - s1.x;
  const dy = s2.y - s1.y;
  const len = Math.max(12, Math.hypot(dx, dy));
  const angle = Math.atan2(dy, dx);

  let bodyColor = '#d8b989';
  let bodyShade = '#a68757';
  let bodyRadius = 5.4 * z;
  let precision5 = false;
  if (style === 'axial_mini') {
    bodyRadius = 3.8 * z;
  } else if (style === 'axial_blue_1pct') {
    bodyColor = '#4aa8c9';
    bodyShade = '#2d7691';
    precision5 = true;
  } else if (style === 'axial_green_oxide') {
    bodyColor = '#3f8a66';
    bodyShade = '#265c42';
    bodyRadius = 6.5 * z;
  } else if (style === 'axial_power_2w') {
    bodyColor = '#5b7c68';
    bodyShade = '#374e40';
    bodyRadius = 7.4 * z;
  } else if (style === 'ceramic_sand_5w' || style === 'wirewound_10w') {
    bodyColor = style === 'wirewound_10w' ? '#c26939' : '#d8d6cf';
    bodyShade = style === 'wirewound_10w' ? '#85401d' : '#9c998f';
    bodyRadius = 8.4 * z;
  }

  ctx.save();
  ctx.translate((s1.x + s2.x) * 0.5, (s1.y + s2.y) * 0.5);
  ctx.rotate(angle);

  const bodyHalfLen = Math.min(len * 0.38, len * 0.44);
  // Lead spine behind body
  ctx.strokeStyle = '#9aa6b8';
  ctx.lineWidth = Math.max(1.4, 2 * z);
  ctx.beginPath();
  ctx.moveTo(-len * 0.5, 0);
  ctx.lineTo(len * 0.5, 0);
  ctx.stroke();

  if (style === 'ceramic_sand_5w') {
    ctx.fillStyle = bodyColor;
    ctx.strokeStyle = '#1f2937';
    ctx.lineWidth = 1.1;
    ctx.fillRect(-bodyHalfLen, -bodyRadius * 0.85, bodyHalfLen * 2, bodyRadius * 1.7);
    ctx.strokeRect(-bodyHalfLen, -bodyRadius * 0.85, bodyHalfLen * 2, bodyRadius * 1.7);
    ctx.fillStyle = '#374151';
    ctx.font = `700 ${Math.max(7, Math.round(7.5 * z))}px "JetBrains Mono", monospace`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText('5W', 0, 0);
    ctx.restore();
    return;
  }

  const grad = ctx.createLinearGradient(0, -bodyRadius, 0, bodyRadius);
  grad.addColorStop(0, bodyColor);
  grad.addColorStop(0.35, '#f4ebd9');
  grad.addColorStop(0.55, bodyColor);
  grad.addColorStop(1, bodyShade);

  // Peanut / dog-bone ceramic resistor body
  const r = bodyRadius;
  const hw = bodyHalfLen;
  ctx.fillStyle = grad;
  ctx.strokeStyle = 'rgba(10,12,18,0.88)';
  ctx.lineWidth = Math.max(0.9, 1.1 * z);
  ctx.beginPath();
  ctx.roundRect(-hw, -r, hw * 2, r * 2, r * 0.65);
  ctx.fill();
  ctx.stroke();

  // Dynamic EIA color bands
  const bands = eiaBandsForOhms(resistance, precision5);
  const startX = -hw * 0.68;
  const bandStep = (hw * 1.36) / bands.length;
  const bw = Math.max(2, bandStep * 0.52);
  bands.forEach((col, idx) => {
    const bx = idx === bands.length - 1 ? hw * 0.54 : startX + idx * bandStep;
    ctx.fillStyle = col;
    ctx.fillRect(bx, -r * 0.92, bw, r * 1.84);
  });

  ctx.restore();
}

function drawPotentiometerBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  bounds: { x: number; y: number; width: number; height: number },
  wiper: number,
  style: string
): void {
  const z = cam.zoom;
  const isTrim = style.includes('trim');
  const bodyTop = isTrim ? '#2563eb' : '#2b4c7e';
  const bodyL = isTrim ? '#1d4ed8' : '#1e3559';
  const bodyR = isTrim ? '#172554' : '#13223a';
  fillIsoBox(
    ctx,
    cam,
    vp,
    bounds.x + 0.1,
    bounds.y + 0.1,
    bounds.x + bounds.width - 1.1,
    bounds.y + bounds.height - 1.1,
    4,
    14,
    bodyTop,
    bodyL,
    bodyR
  );
  const topC = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 14);
  const rx = 10 * z;
  const ry = 5.5 * z;
  drawCylinderIso(ctx, topC.x, topC.y, rx, ry, isTrim ? 3 * z : 11 * z, '#475569', '#1e293b', '#94a3b8');

  // Dial pointer showing live wiper position (-135deg .. +135deg)
  const knobY = topC.y - (isTrim ? 3 * z : 11 * z);
  const ang = (-0.75 + 1.5 * Math.max(0, Math.min(1, wiper))) * Math.PI - Math.PI * 0.5;
  ctx.strokeStyle = '#fbbf24';
  ctx.lineWidth = Math.max(1.6, 2.2 * z);
  ctx.beginPath();
  ctx.moveTo(topC.x, knobY);
  ctx.lineTo(topC.x + Math.cos(ang) * rx * 0.85, knobY + Math.sin(ang) * ry * 0.85);
  ctx.stroke();
}

function drawCapacitorBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  comp: ComponentInstance,
  bounds: { x: number; y: number; width: number; height: number },
  style: string,
  polarized: boolean
): void {
  const z = cam.zoom;
  const cx = bounds.x + bounds.width * 0.5 - 0.5;
  const cy = bounds.y + bounds.height * 0.5 - 0.5;
  const base = pt(cam, vp, cx, cy, 4);

  if (!polarized) {
    if (style.includes('box') || style.includes('film')) {
      fillIsoBox(ctx, cam, vp, cx - 0.45, cy - 0.25, cx + 0.45, cy + 0.25, 4, 16, '#3b82f6', '#2563eb', '#1d4ed8');
      return;
    }
    // Ceramic disc
    const w = 9 * z;
    const h = 11 * z;
    ctx.fillStyle = style.includes('mlcc') ? '#ca8a04' : '#e07b39';
    ctx.strokeStyle = '#18181b';
    ctx.lineWidth = Math.max(0.9, z);
    ctx.beginPath();
    ctx.ellipse(base.x, base.y - h * 0.65, w, h * 0.68, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = 'rgba(255,255,255,0.35)';
    ctx.beginPath();
    ctx.ellipse(base.x - w * 0.28, base.y - h * 0.82, w * 0.28, h * 0.18, -0.3, 0, Math.PI * 2);
    ctx.fill();
    return;
  }

  const isLowEsr = comp.defId === 'cap_elec_low_esr';
  const leftC = isLowEsr ? '#172554' : '#1f2937';
  const rightC = isLowEsr ? '#0f172a' : '#111827';
  const topSilver = '#cbd5e1';
  const rx = 9.5 * z;
  const ry = 5.2 * z;
  const ch = (isLowEsr ? 20 : 18) * z;
  drawCylinderIso(ctx, base.x, base.y, rx, ry, ch, leftC, rightC, topSilver, isLowEsr ? '#eab308' : '#e2e8f0');

  // Scored X vent on aluminum top
  ctx.strokeStyle = 'rgba(71,85,105,0.75)';
  ctx.lineWidth = Math.max(0.8, z * 0.9);
  ctx.beginPath();
  ctx.moveTo(base.x - rx * 0.55, base.y - ch);
  ctx.lineTo(base.x + rx * 0.55, base.y - ch);
  ctx.moveTo(base.x, base.y - ch - ry * 0.55);
  ctx.lineTo(base.x, base.y - ch + ry * 0.55);
  ctx.stroke();
}

function drawInductorBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  p1: { x: number; y: number },
  p2: { x: number; y: number },
  center: { x: number; y: number },
  style: string
): void {
  const z = cam.zoom;
  if (style.includes('toroid')) {
    const rx = 11 * z;
    const ry = 6.5 * z;
    drawCylinderIso(ctx, center.x, center.y + 4 * z, rx, ry, 8 * z, '#b45309', '#78350f', '#d97706');
    ctx.fillStyle = '#0f172a';
    ctx.beginPath();
    ctx.ellipse(center.x, center.y - 4 * z, rx * 0.42, ry * 0.42, 0, 0, Math.PI * 2);
    ctx.fill();
    return;
  }
  // Copper coil drum / axial ferrite choke
  const s1 = pt(cam, vp, p1.x, p1.y, 10);
  const s2 = pt(cam, vp, p2.x, p2.y, 10);
  const angle = Math.atan2(s2.y - s1.y, s2.x - s1.x);
  const len = Math.max(14, Math.hypot(s2.x - s1.x, s2.y - s1.y));
  ctx.save();
  ctx.translate((s1.x + s2.x) * 0.5, (s1.y + s2.y) * 0.5);
  ctx.rotate(angle);
  const r = 6.5 * z;
  const hw = len * 0.34;
  ctx.fillStyle = '#334155';
  ctx.strokeStyle = '#090d14';
  ctx.beginPath();
  ctx.roundRect(-hw, -r, hw * 2, r * 2, r * 0.35);
  ctx.fill();
  ctx.stroke();
  // Copper windings
  const turns = 6;
  for (let i = 0; i < turns; i++) {
    const tx = -hw * 0.72 + (i / (turns - 1)) * hw * 1.44;
    ctx.strokeStyle = i % 2 === 0 ? '#d97706' : '#b45309';
    ctx.lineWidth = Math.max(1.4, 2.2 * z);
    ctx.beginPath();
    ctx.moveTo(tx, -r * 0.96);
    ctx.lineTo(tx, r * 0.96);
    ctx.stroke();
  }
  ctx.restore();
}

function drawLedBody(
  ctx: CanvasRenderingContext2D,
  center: { x: number; y: number },
  ledColor: LedColor,
  brightness: number,
  damaged: boolean,
  z: number,
  style: string
): void {
  const [cr, cg, cb] = ledColorRgb(ledColor);
  const b = damaged ? 0 : Math.min(1.5, Math.max(0, brightness));
  const rx = (style.includes('10mm') ? 10.5 : style.includes('8mm') ? 9.5 : style.includes('3mm') ? 6.2 : style.includes('1_8mm') ? 4.8 : 7.8) * z;
  const h = (style.includes('straw') ? 8 : 13) * z;

  if (b > 0.03) {
    const glowR = rx * (2.6 + b * 2.2);
    const g = ctx.createRadialGradient(center.x, center.y - h * 0.5, rx * 0.2, center.x, center.y - h * 0.5, glowR);
    g.addColorStop(0, `rgba(${cr},${cg},${cb},${Math.min(0.82, 0.28 + b * 0.45)})`);
    g.addColorStop(0.5, `rgba(${cr},${cg},${cb},${Math.min(0.35, b * 0.24)})`);
    g.addColorStop(1, `rgba(${cr},${cg},${cb},0)`);
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(center.x, center.y - h * 0.5, glowR, 0, Math.PI * 2);
    ctx.fill();
  }

  // Rim flange
  ctx.fillStyle = `rgb(${Math.round(cr * 0.48)},${Math.round(cg * 0.48)},${Math.round(cb * 0.48)})`;
  ctx.strokeStyle = '#0a0d14';
  ctx.lineWidth = Math.max(0.8, z);
  ctx.beginPath();
  ctx.ellipse(center.x, center.y + 2 * z, rx * 1.18, rx * 0.62, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.stroke();

  // Translucent dome
  const litBoost = b > 0.05 ? 0.55 + Math.min(0.45, b * 0.35) : 0.42;
  const dGrad = ctx.createRadialGradient(center.x - rx * 0.25, center.y - h * 0.75, 1, center.x, center.y - h * 0.35, rx * 1.3);
  dGrad.addColorStop(0, b > 0.08 ? '#ffffff' : `rgba(${Math.min(255, cr + 90)},${Math.min(255, cg + 90)},${Math.min(255, cb + 90)},0.92)`);
  dGrad.addColorStop(0.4, `rgba(${cr},${cg},${cb},${Math.min(1, litBoost + 0.3)})`);
  dGrad.addColorStop(1, `rgb(${Math.round(cr * 0.45)},${Math.round(cg * 0.45)},${Math.round(cb * 0.45)})`);

  ctx.fillStyle = dGrad;
  ctx.beginPath();
  ctx.moveTo(center.x - rx, center.y + 1 * z);
  ctx.lineTo(center.x - rx, center.y - h * 0.45);
  ctx.arc(center.x, center.y - h * 0.45, rx, Math.PI, 0, false);
  ctx.lineTo(center.x + rx, center.y + 1 * z);
  ctx.ellipse(center.x, center.y + 1 * z, rx, rx * 0.46, 0, 0, Math.PI, false);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
}

function drawDiodeBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  p1: { x: number; y: number },
  p2: { x: number; y: number },
  defId: string,
  style: string
): void {
  const z = cam.zoom;
  const s1 = pt(cam, vp, p1.x, p1.y, 8);
  const s2 = pt(cam, vp, p2.x, p2.y, 8);
  const angle = Math.atan2(s2.y - s1.y, s2.x - s1.x);
  const len = Math.max(12, Math.hypot(s2.x - s1.x, s2.y - s1.y));
  const r = (defId === 'diode_schottky' || style.includes('do201') ? 6.2 : 4.5) * z;
  const hw = len * 0.34;

  ctx.save();
  ctx.translate((s1.x + s2.x) * 0.5, (s1.y + s2.y) * 0.5);
  ctx.rotate(angle);

  ctx.strokeStyle = '#9aa6b8';
  ctx.lineWidth = Math.max(1.4, 1.9 * z);
  ctx.beginPath();
  ctx.moveTo(-len * 0.5, 0);
  ctx.lineTo(len * 0.5, 0);
  ctx.stroke();

  if (defId === 'diode' || defId === 'zener_diode') {
    // Glass orange-amber DO-35 body with dark cathode ring on Pin 2 (+X side)
    ctx.fillStyle = defId === 'zener_diode' ? '#e11d48' : '#ea580c';
    ctx.strokeStyle = '#090d14';
    ctx.lineWidth = Math.max(0.9, z);
    ctx.beginPath();
    ctx.roundRect(-hw, -r, hw * 2, r * 2, r * 0.4);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#0f172a';
    ctx.fillRect(hw * 0.42, -r * 0.94, hw * 0.34, r * 1.88);
  } else {
    // Matte black Schottky DO-41 / DO-201 with bright silver/gold cathode band
    ctx.fillStyle = '#18181b';
    ctx.strokeStyle = '#000000';
    ctx.beginPath();
    ctx.roundRect(-hw, -r, hw * 2, r * 2, r * 0.3);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#e2e8f0';
    ctx.fillRect(hw * 0.42, -r * 0.94, hw * 0.34, r * 1.88);
  }
  ctx.restore();
}

function drawTransistorPinLegend(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  def: ComponentDef,
  comp: ComponentInstance
): void {
  const fp = componentFootprint(def, comp);
  const z = cam.zoom;
  ctx.save();
  ctx.font = `700 ${Math.max(8, Math.round(8.5 * Math.min(1.25, z)))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  for (const pin of fp.pins) {
    const wp = componentPinWorldPos(def, comp, pin.id);
    if (!wp) continue;
    const p = pt(cam, vp, wp.x, wp.y, 0);
    const ly = p.y + 9 * z;
    ctx.fillStyle = 'rgba(13,16,21,0.88)';
    ctx.fillRect(p.x - 6 * z, ly - 5 * z, 12 * z, 10 * z);
    ctx.fillStyle = pin.id === 1 ? '#fbbf24' : pin.id === 2 ? '#7dd3fc' : '#e2e8f0';
    ctx.fillText(pin.name, p.x, ly);
  }
  ctx.restore();
}

function drawTransistorBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  def: ComponentDef,
  comp: ComponentInstance,
  bounds: { x: number; y: number; width: number; height: number },
  center: { x: number; y: number },
  variant: ReturnType<typeof getComponentVariant>,
  style: string,
  rc: SpriteRenderContext
): void {
  const z = cam.zoom;
  const tSpec = variant?.transistorSpec;
  const mSpec = variant?.mosfetSpec;
  const pkg = tSpec?.packageStyle ?? mSpec?.packageStyle ?? (comp.defId.startsWith('mosfet') ? 'to220' : 'to92');
  const partText = variant?.partNumber ?? (comp.defId === 'bjt_pnp' ? 'PNP' : comp.defId === 'mosfet_p' ? 'P-FET' : comp.defId === 'mosfet_n' ? 'N-FET' : 'NPN');
  const showPinLetters = Boolean(rc.selected || rc.hovered);

  if (pkg === 'sot23') {
    const fp = componentFootprint(def, comp);
    const cx = bounds.x + bounds.width * 0.5 - 0.5;
    const cy = bounds.y + bounds.height * 0.5 - 0.5;
    // SMD gull-wing solder pads aligned to rotated physical pin positions
    for (const pin of fp.pins) {
      const wp = componentPinWorldPos(def, comp, pin.id);
      if (!wp) continue;
      const p = pt(cam, vp, wp.x, wp.y, 0);
      const pw = 6.5 * z;
      const ph = 4.2 * z;
      ctx.fillStyle = '#d1d5db';
      ctx.strokeStyle = '#1e293b';
      ctx.lineWidth = Math.max(0.8, 0.9 * z);
      ctx.fillRect(p.x - pw * 0.5, p.y - ph * 0.5, pw, ph);
      ctx.strokeRect(p.x - pw * 0.5, p.y - ph * 0.5, pw, ph);
      // Tin gull-wing leg bridging from pad to central epoxy package
      ctx.strokeStyle = '#cbd5e1';
      ctx.lineWidth = Math.max(1.4, 2.2 * z);
      ctx.beginPath();
      ctx.moveTo(p.x, p.y);
      ctx.lineTo(center.x + (p.x - center.x) * 0.35, center.y + (p.y - center.y) * 0.35);
      ctx.stroke();
    }
    fillIsoBox(ctx, cam, vp, cx - 0.55, cy - 0.38, cx + 0.55, cy + 0.38, 1, 6, '#27272a', '#18181b', '#09090b');
    const topCenter = pt(cam, vp, cx, cy, 6);
    const mark = partText === 'MMBT3904' ? '1AM' : partText === 'IRLML6402' ? '6402' : partText.slice(0, 5);
    ctx.fillStyle = '#e2e8f0';
    ctx.font = `700 ${Math.max(6, Math.round(6.5 * z))}px "JetBrains Mono", monospace`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(mark, topCenter.x, topCenter.y);
    if (showPinLetters) drawTransistorPinLegend(ctx, cam, vp, def, comp);
    return;
  }

  if (pkg === 'to18') {
    const rx = 8.4 * z;
    const ry = 4.8 * z;
    const h = 11.5 * z;
    const baseY = center.y + 3 * z;
    // Emitter orientation tab pointing toward rotated Emitter pin (id 3)
    const ePos = componentPinWorldPos(def, comp, 3);
    if (ePos) {
      const eScreen = pt(cam, vp, ePos.x, ePos.y, 0);
      const ang = Math.atan2(eScreen.y - baseY, eScreen.x - center.x);
      ctx.save();
      ctx.translate(center.x, baseY - 1.5 * z);
      ctx.rotate(ang);
      ctx.fillStyle = '#cbd5e1';
      ctx.strokeStyle = '#334155';
      ctx.lineWidth = Math.max(0.8, 0.9 * z);
      ctx.fillRect(rx * 0.65, -2.0 * z, 5.2 * z, 4.0 * z);
      ctx.strokeRect(rx * 0.65, -2.0 * z, 5.2 * z, 4.0 * z);
      ctx.restore();
    }
    // Lower weld flange rim + metallic nickel TO-18 can
    ctx.fillStyle = '#94a3b8';
    ctx.strokeStyle = '#1e293b';
    ctx.lineWidth = Math.max(0.8, 0.9 * z);
    ctx.beginPath();
    ctx.ellipse(center.x, baseY, rx * 1.16, ry * 1.16, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    drawCylinderIso(ctx, center.x, baseY, rx, ry, h, '#94a3b8', '#475569', '#e2e8f0');
    ctx.fillStyle = '#0f172a';
    ctx.font = `700 ${Math.max(5.5, Math.round(6 * z))}px "JetBrains Mono", monospace`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(partText.slice(0, 7), center.x, baseY - h);
    if (showPinLetters) drawTransistorPinLegend(ctx, cam, vp, def, comp);
    return;
  }

  if (pkg === 'to126') {
    const w = 13.5 * z;
    const h = 16.5 * z;
    // Slotted TO-126 epoxy body with exposed metal rear slug lip + central mounting hole
    ctx.fillStyle = '#cbd5e1';
    ctx.strokeStyle = '#0f172a';
    ctx.lineWidth = Math.max(0.8, 0.9 * z);
    ctx.fillRect(center.x - w * 0.45, center.y - h - 2.5 * z, w * 0.9, 3 * z);
    ctx.strokeRect(center.x - w * 0.45, center.y - h - 2.5 * z, w * 0.9, 3 * z);

    ctx.fillStyle = '#18181b';
    ctx.strokeStyle = '#090d14';
    ctx.fillRect(center.x - w * 0.5, center.y - h, w, h);
    ctx.strokeRect(center.x - w * 0.5, center.y - h, w, h);

    // Central circular mounting bore through epoxy body
    ctx.fillStyle = '#94a3b8';
    ctx.beginPath();
    ctx.arc(center.x, center.y - h * 0.68, 3.0 * z, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = '#0d1015';
    ctx.beginPath();
    ctx.arc(center.x, center.y - h * 0.68, 2.0 * z, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = tSpec?.polarity === 'PNP' ? '#93c5fd' : '#fde68a';
    ctx.font = `700 ${Math.max(6, Math.round(6.8 * z))}px "JetBrains Mono", monospace`;
    ctx.textAlign = 'center';
    ctx.fillText(partText.slice(0, 6), center.x, center.y - h * 0.24);
    if (showPinLetters) drawTransistorPinLegend(ctx, cam, vp, def, comp);
    return;
  }

  if (pkg === 'to220' || pkg === 'to247') {
    const isTo247 = pkg === 'to247' || style.includes('to247');
    const w = (isTo247 ? 17.5 : 14) * z;
    const h = (isTo247 ? 18 : 15) * z;
    const tabH = (isTo247 ? 10 : 8.5) * z;
    // Metallic mounting tab with hole
    ctx.fillStyle = '#94a3b8';
    ctx.strokeStyle = '#0f172a';
    ctx.lineWidth = Math.max(0.9, z);
    ctx.fillRect(center.x - w * 0.5, center.y - h - tabH, w, tabH + 1 * z);
    ctx.strokeRect(center.x - w * 0.5, center.y - h - tabH, w, tabH + 1 * z);
    ctx.fillStyle = '#cbd5e1';
    ctx.fillRect(center.x - w * 0.5 + 1, center.y - h - tabH + 1, w - 2, 2 * z);
    ctx.fillStyle = '#0d1015';
    ctx.beginPath();
    ctx.arc(center.x, center.y - h - tabH * 0.5, (isTo247 ? 3.0 : 2.5) * z, 0, Math.PI * 2);
    ctx.fill();

    // Molded epoxy body
    ctx.fillStyle = '#18181b';
    ctx.strokeStyle = '#090d14';
    ctx.fillRect(center.x - w * 0.5, center.y - h, w, h);
    ctx.strokeRect(center.x - w * 0.5, center.y - h, w, h);

    // Subtle polarity/family accent stripe along top edge of plastic body
    const accent = tSpec?.isDarlington
      ? '#f59e0b'
      : mSpec?.polarity === 'P-Channel'
      ? '#c084fc'
      : mSpec?.logicLevel
      ? '#38bdf8'
      : '#64748b';
    ctx.fillStyle = accent;
    ctx.fillRect(center.x - w * 0.5 + 1, center.y - h + 1, w - 2, 2.2 * z);

    const shortCode = partText.length > 7 ? partText.slice(0, 7) : partText;
    ctx.fillStyle = '#e2e8f0';
    ctx.font = `700 ${Math.max(5.5, Math.round(6.3 * z))}px "JetBrains Mono", monospace`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(shortCode, center.x, center.y - h * 0.42);
    if (showPinLetters) drawTransistorPinLegend(ctx, cam, vp, def, comp);
    return;
  }

  // TO-92 / TO-92L molded D-shaped plastic body (rounded dome back + flat marked front face)
  const isTall = pkg === 'to92l' || style.includes('to92l');
  const rx = (isTall ? 8.2 : 7.5) * z;
  const ry = (isTall ? 4.5 : 4.2) * z;
  const bodyH = (isTall ? 17.5 : 13) * z;
  const botY = center.y + 1 * z;
  drawCylinderIso(ctx, center.x, botY, rx, ry, bodyH, '#27272a', '#09090b', '#3f3f46');

  // Distinct front flat face bevel for TO-92 D-profile clarity
  ctx.fillStyle = '#1f232c';
  ctx.strokeStyle = '#090d14';
  ctx.lineWidth = Math.max(0.7, 0.8 * z);
  ctx.fillRect(center.x - rx * 0.78, botY - bodyH * 0.84, rx * 1.56, bodyH * 0.78);
  ctx.strokeRect(center.x - rx * 0.78, botY - bodyH * 0.84, rx * 1.56, bodyH * 0.78);

  ctx.fillStyle =
    comp.defId === 'bjt_pnp' || mSpec?.polarity === 'P-Channel'
      ? '#93c5fd'
      : comp.defId === 'mosfet_n'
      ? '#7dd3fc'
      : '#fcd34d';
  ctx.font = `700 ${Math.max(5.5, Math.round(6.0 * z))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(partText.slice(0, 7), center.x, botY - bodyH * 0.44);
  if (showPinLetters) drawTransistorPinLegend(ctx, cam, vp, def, comp);
}

function drawRegulatorBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  bounds: { x: number; y: number; width: number; height: number },
  center: { x: number; y: number },
  defId: string,
  _style: string,
  regMode?: string
): void {
  const z = cam.zoom;
  if (defId === 'reg_ams1117_33') {
    fillIsoBox(ctx, cam, vp, bounds.x + 0.1, bounds.y - 0.1, bounds.x + bounds.width - 1.1, bounds.y + 0.4, 3, 9, '#1f2937', '#111827', '#090d14');
    // Broad copper heatsink tab
    ctx.fillStyle = '#cbd5e1';
    ctx.fillRect(center.x - 6 * z, center.y - 8 * z, 12 * z, 4 * z);
    return;
  }
  const w = (defId === 'reg_lm2596_adj' ? 20 : 14) * z;
  const h = 15 * z;
  ctx.fillStyle = '#94a3b8';
  ctx.strokeStyle = '#090d14';
  ctx.lineWidth = Math.max(0.9, z);
  ctx.fillRect(center.x - w * 0.5, center.y - h - 8 * z, w, 9 * z);
  ctx.strokeRect(center.x - w * 0.5, center.y - h - 8 * z, w, 9 * z);
  ctx.fillStyle = '#0d1015';
  ctx.beginPath();
  ctx.arc(center.x, center.y - h - 3.5 * z, 2.5 * z, 0, Math.PI * 2);
  ctx.fill();

  ctx.fillStyle = '#18181b';
  ctx.fillRect(center.x - w * 0.5, center.y - h, w, h);
  ctx.strokeRect(center.x - w * 0.5, center.y - h, w, h);

  const label =
    defId === 'reg_7805'
      ? '7805'
      : defId === 'reg_lm317'
      ? 'LM317'
      : '2596';
  ctx.fillStyle = regMode && regMode.includes('Thermal') ? '#ef4444' : '#e2e8f0';
  ctx.font = `700 ${Math.max(6, Math.round(7.5 * z))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.fillText(label, center.x, center.y - h * 0.38);
}

function drawDcMotorBody(
  ctx: CanvasRenderingContext2D,
  center: { x: number; y: number },
  angleRad: number,
  rpm: number,
  z: number,
  style: string
): void {
  const rx = (style.includes('775') ? 17 : style.includes('micro') ? 10 : 14) * z;
  const ry = rx * 0.55;
  const ch = (style.includes('775') ? 26 : 21) * z;
  // Endbell dark slate base + brushed silver steel motor can
  drawCylinderIso(ctx, center.x, center.y + 4 * z, rx, ry, ch, '#64748b', '#334155', '#cbd5e1');
  // Top bearing boss
  const topY = center.y + 4 * z - ch;
  drawCylinderIso(ctx, center.x, topY, rx * 0.42, ry * 0.42, 4 * z, '#475569', '#1e293b', '#94a3b8');
  // Rotating shaft + white/orange optical tachometer marker blade
  const shaftTopY = topY - 4 * z;
  drawCylinderIso(ctx, center.x, shaftTopY, rx * 0.16, ry * 0.16, 11 * z, '#94a3b8', '#475569', '#e2e8f0');

  const bladeY = shaftTopY - 9 * z;
  const rBlade = rx * 0.72;
  const bx1 = center.x + Math.cos(angleRad) * rBlade;
  const by1 = bladeY + Math.sin(angleRad) * rBlade * 0.52;
  const bx2 = center.x - Math.cos(angleRad) * rBlade;
  const by2 = bladeY - Math.sin(angleRad) * rBlade * 0.52;

  ctx.strokeStyle = Math.abs(rpm) > 25 ? '#f59e0b' : '#cbd5e1';
  ctx.lineWidth = Math.max(2, 3 * z);
  ctx.lineCap = 'round';
  ctx.beginPath();
  ctx.moveTo(bx1, by1);
  ctx.lineTo(bx2, by2);
  ctx.stroke();

  ctx.fillStyle = '#ef4444';
  ctx.beginPath();
  ctx.arc(bx1, by1, Math.max(2, 2.5 * z), 0, Math.PI * 2);
  ctx.fill();
}

function drawTransformerBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  def: ComponentDef,
  comp: ComponentInstance,
  bounds: { x: number; y: number; width: number; height: number },
  xfmrInfo: TransformerSolveInfo | undefined,
  style: string
): void {
  const z = cam.zoom;
  const isStepUp = comp.defId === 'transformer_stepup';
  const x0 = bounds.x + 0.15;
  const y0 = bounds.y + 0.15;
  const x1 = bounds.x + bounds.width - 1.15;
  const y1 = bounds.y + bounds.height - 1.15;

  if (style.includes('toroidal')) {
    const c = pt(cam, vp, (x0 + x1) * 0.5, (y0 + y1) * 0.5, 4);
    drawCylinderIso(ctx, c.x, c.y, 24 * z, 13 * z, 15 * z, isStepUp ? '#7f1d1d' : '#1e3a8a', '#090d14', isStepUp ? '#b91c1c' : '#2563eb');
  } else {
    // E-I laminated iron core
    fillIsoBox(ctx, cam, vp, x0, y0, x1, y1, 3, 22, '#64748b', '#475569', '#334155');
    // Copper bobbin coils peeking from center core
    const mx = (x0 + x1) * 0.5;
    fillIsoBox(ctx, cam, vp, x0 + 0.25, y0 + 0.25, mx - 0.05, y1 - 0.25, 6, 25, '#d97706', '#b45309', '#78350f');
    fillIsoBox(
      ctx,
      cam,
      vp,
      mx + 0.05,
      y0 + 0.25,
      x1 - 0.25,
      y1 - 0.25,
      6,
      25,
      isStepUp ? '#ef4444' : '#f59e0b',
      isStepUp ? '#b91c1c' : '#d97706',
      isStepUp ? '#7f1d1d' : '#92400e'
    );
  }

  // Polarity dot markers on P1 (pin 1) and S1 (pin 3)
  for (const pid of [1, 3]) {
    const wp = componentPinWorldPos(def, comp, pid);
    if (!wp) continue;
    const sp = pt(cam, vp, wp.x, wp.y, 25);
    ctx.fillStyle = '#f8fafc';
    ctx.strokeStyle = '#090d14';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.arc(sp.x, sp.y, Math.max(2, 2.8 * z), 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
  }

  if (xfmrInfo?.coreSaturated) {
    const c = pt(cam, vp, (x0 + x1) * 0.5, (y0 + y1) * 0.5, 28);
    ctx.fillStyle = '#f59e0b';
    ctx.font = `700 ${Math.max(8, Math.round(9 * z))}px "JetBrains Mono", monospace`;
    ctx.textAlign = 'center';
    ctx.fillText('SAT!', c.x, c.y);
  }
}

function drawSensorBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  comp: ComponentInstance,
  bounds: { x: number; y: number; width: number; height: number },
  center: { x: number; y: number },
  rc: SpriteRenderContext,
  _style: string
): void {
  const z = cam.zoom;
  if (comp.defId === 'ldr_sensor') {
    const base = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 4);
    drawCylinderIso(ctx, base.x, base.y, 10 * z, 6 * z, 5 * z, '#b45309', '#78350f', '#fde68a');
    // Wavy CdS serpentine trace on ceramic face
    ctx.strokeStyle = '#dc2626';
    ctx.lineWidth = Math.max(1.2, 1.8 * z);
    ctx.beginPath();
    const ty = base.y - 5 * z;
    ctx.moveTo(base.x - 6 * z, ty - 1.5 * z);
    ctx.lineTo(base.x + 6 * z, ty - 1.5 * z);
    ctx.lineTo(base.x - 6 * z, ty);
    ctx.lineTo(base.x + 6 * z, ty);
    ctx.lineTo(base.x - 6 * z, ty + 1.5 * z);
    ctx.lineTo(base.x + 6 * z, ty + 1.5 * z);
    ctx.stroke();
    return;
  }

  if (comp.defId === 'pir_sensor') {
    const pirState = rc.optical?.pirStates.get(comp.id);
    const triggered = pirState?.triggered ?? (comp.params['motion_target'] ?? 0) >= 0.5;
    fillIsoBox(ctx, cam, vp, bounds.x + 0.05, bounds.y + 0.05, bounds.x + bounds.width - 1.05, bounds.y + bounds.height - 1.05, 4, 8, '#15803d', '#166534', '#14532d');
    const domeCenter = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 8);
    const r = 13 * z;
    const domeGrad = ctx.createRadialGradient(domeCenter.x - r * 0.25, domeCenter.y - r * 0.4, 1, domeCenter.x, domeCenter.y - 4 * z, r);
    domeGrad.addColorStop(0, triggered ? '#fef08a' : '#f8fafc');
    domeGrad.addColorStop(0.7, triggered ? '#f59e0b' : '#cbd5e1');
    domeGrad.addColorStop(1, triggered ? '#b45309' : '#64748b');
    ctx.fillStyle = domeGrad;
    ctx.strokeStyle = '#1e293b';
    ctx.beginPath();
    ctx.arc(domeCenter.x, domeCenter.y - 2 * z, r, Math.PI, 0, false);
    ctx.ellipse(domeCenter.x, domeCenter.y - 2 * z, r, r * 0.45, 0, 0, Math.PI, false);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    return;
  }

  // TCRT5000 Optical Motion Sensor module
  const optState = rc.optical?.opticalMotionStates.get(comp.id);
  const active = optState?.doHigh ?? false;
  fillIsoBox(ctx, cam, vp, bounds.x + 0.05, bounds.y + 0.05, bounds.x + bounds.width - 1.05, bounds.y + bounds.height - 1.05, 4, 8, '#1d4ed8', '#1e40af', '#1e3a8a');
  // Blue IR emitter + Black IR phototransistor barrels
  const ePt = pt(cam, vp, bounds.x + 0.7, bounds.y + 0.6, 8);
  const dPt = pt(cam, vp, bounds.x + 1.5, bounds.y + 0.6, 8);
  drawCylinderIso(ctx, ePt.x, ePt.y, 4.5 * z, 2.8 * z, 7 * z, '#2563eb', '#1e3a8a', '#60a5fa');
  drawCylinderIso(ctx, dPt.x, dPt.y, 4.5 * z, 2.8 * z, 7 * z, '#18181b', '#09090b', '#3f3f46');
  // Status LED on PCB
  ctx.fillStyle = active ? '#22c55e' : '#334155';
  ctx.beginPath();
  ctx.arc(center.x, center.y + 2 * z, 2.6 * z, 0, Math.PI * 2);
  ctx.fill();
}

function drawSwitchBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  comp: ComponentInstance,
  bounds: { x: number; y: number; width: number; height: number },
  center: { x: number; y: number }
): void {
  const z = cam.zoom;
  if (comp.defId === 'dip_switch_4') {
    fillIsoBox(ctx, cam, vp, bounds.x + 0.1, bounds.y + 0.1, bounds.x + bounds.width - 1.1, bounds.y + bounds.height - 1.1, 3, 12, '#dc2626', '#b91c1c', '#7f1d1d');
    for (let i = 0; i < 4; i++) {
      const on = (comp.params[`sw${i + 1}`] ?? 0) >= 0.5;
      const sx = pt(cam, vp, bounds.x + 0.35 + i * 0.78, bounds.y + (on ? 0.55 : 1.05), 12.5);
      ctx.fillStyle = on ? '#f8fafc' : '#94a3b8';
      ctx.fillRect(sx.x - 2.5 * z, sx.y - 2.5 * z, 5 * z, 5 * z);
    }
    return;
  }

  fillIsoBox(ctx, cam, vp, bounds.x + 0.1, bounds.y + 0.1, bounds.x + bounds.width - 1.1, bounds.y + bounds.height - 1.1, 3, 11, '#334155', '#1e293b', '#0f172a');
  const top = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 11);

  if (comp.defId === 'pushbutton') {
    const pressed = (comp.params['closed'] ?? 0) >= 0.5;
    drawCylinderIso(
      ctx,
      top.x,
      top.y,
      6.5 * z,
      3.8 * z,
      (pressed ? 2.5 : 6.5) * z,
      pressed ? '#16a34a' : '#dc2626',
      pressed ? '#14532d' : '#7f1d1d',
      pressed ? '#4ade80' : '#f87171'
    );
    return;
  }

  // Toggle bat lever for SPST / SPDT
  const state = comp.defId === 'spdt_switch' ? (comp.params['position'] ?? 0) >= 0.5 : (comp.params['closed'] ?? 0) >= 0.5;
  ctx.fillStyle = '#94a3b8';
  ctx.beginPath();
  ctx.ellipse(top.x, top.y, 4 * z, 2.5 * z, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = state ? '#22c55e' : '#e2e8f0';
  ctx.lineWidth = Math.max(2.2, 3.2 * z);
  ctx.lineCap = 'round';
  ctx.beginPath();
  ctx.moveTo(top.x, top.y);
  ctx.lineTo(top.x + (state ? 7 * z : -7 * z), top.y - 12 * z);
  ctx.stroke();
  void center;
}

function drawSourceOrGroundBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  comp: ComponentInstance,
  bounds: { x: number; y: number; width: number; height: number },
  center: { x: number; y: number },
  simTimeSec: number
): void {
  const z = cam.zoom;
  if (comp.defId === 'ground') {
    const g = pt(cam, vp, bounds.x, bounds.y, 0);
    ctx.strokeStyle = '#22c55e';
    ctx.lineWidth = Math.max(1.8, 2.2 * z);
    ctx.beginPath();
    ctx.moveTo(g.x, g.y - 14 * z);
    ctx.lineTo(g.x, g.y - 5 * z);
    ctx.moveTo(g.x - 8 * z, g.y - 5 * z);
    ctx.lineTo(g.x + 8 * z, g.y - 5 * z);
    ctx.moveTo(g.x - 5 * z, g.y - 2 * z);
    ctx.lineTo(g.x + 5 * z, g.y - 2 * z);
    ctx.moveTo(g.x - 2 * z, g.y + 1 * z);
    ctx.lineTo(g.x + 2 * z, g.y + 1 * z);
    ctx.stroke();
    return;
  }

  if (comp.defId === 'battery_9v') {
    fillIsoBox(ctx, cam, vp, bounds.x + 0.05, bounds.y + 0.05, bounds.x + bounds.width - 1.05, bounds.y + bounds.height - 1.05, 3, 24, '#d97706', '#18181b', '#09090b');
    const c = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 24);
    ctx.fillStyle = '#fbbf24';
    ctx.font = `700 ${Math.max(7, Math.round(9 * z))}px "JetBrains Mono", monospace`;
    ctx.textAlign = 'center';
    ctx.fillText('9V', c.x, c.y + 2 * z);
    return;
  }

  const label =
    comp.defId === 'usb_5v_source'
      ? 'USB 5V'
      : comp.defId === 'ac_source'
      ? `${(comp.params['v_peak'] ?? 12).toFixed(0)}Vac`
      : `${(comp.params['voltage'] ?? 5).toFixed(1)}V`;

  const topCol = comp.defId === 'usb_5v_source' ? '#0f766e' : comp.defId === 'ac_source' ? '#7c3aed' : '#2563eb';
  fillIsoBox(ctx, cam, vp, bounds.x + 0.05, bounds.y + 0.05, bounds.x + bounds.width - 1.05, bounds.y + bounds.height - 1.05, 3, 18, topCol, '#1e293b', '#0f172a');
  const c = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 18);
  ctx.fillStyle = '#f8fafc';
  ctx.font = `700 ${Math.max(6, Math.round(8 * z))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.fillText(label, c.x, c.y + 2 * z);
  void center;
  void simTimeSec;
}

function drawInstrumentBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  comp: ComponentInstance,
  bounds: { x: number; y: number; width: number; height: number },
  center: { x: number; y: number },
  reading?: ComponentDcReading
): void {
  const z = cam.zoom;
  const topCol = comp.defId === 'oscilloscope_probe' ? '#0e7490' : '#ca8a04';
  fillIsoBox(ctx, cam, vp, bounds.x + 0.05, bounds.y + 0.05, bounds.x + bounds.width - 1.05, bounds.y + bounds.height - 1.05, 3, 16, topCol, '#1e293b', '#0f172a');
  const c = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 16);
  let text = comp.defId === 'oscilloscope_probe' ? 'CH1' : comp.defId === 'ammeter' ? 'A' : 'V';
  if (reading) {
    if (comp.defId === 'ammeter') text = formatEngineering(reading.currentAmps, ParamUnit.Amps);
    else text = formatEngineering(reading.voltageDrop, ParamUnit.Volts);
  }
  ctx.fillStyle = '#0f172a';
  ctx.fillRect(c.x - 15 * z, c.y - 5 * z, 30 * z, 11 * z);
  ctx.fillStyle = '#22d3ee';
  ctx.font = `700 ${Math.max(6, Math.round(7.5 * z))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.fillText(text, c.x, c.y + 3 * z);
  void center;
}

function drawIcPackageBody(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  def: ComponentDef,
  comp: ComponentInstance,
  bounds: { x: number; y: number; width: number; height: number },
  _center: { x: number; y: number }
): void {
  const z = cam.zoom;
  fillIsoBox(
    ctx,
    cam,
    vp,
    bounds.x + 0.05,
    bounds.y + 0.05,
    bounds.x + bounds.width - 1.05,
    bounds.y + bounds.height - 1.05,
    3,
    11,
    '#27272a',
    '#18181b',
    '#09090b'
  );
  const c = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 11);
  const label =
    comp.defId === 'ic_555'
      ? 'NE555'
      : comp.defId === 'opamp'
      ? 'LM358'
      : comp.defId === 'mcu_8pin'
      ? 'ATtiny'
      : comp.defId.replace('gate_', '').toUpperCase();
  ctx.fillStyle = '#e2e8f0';
  ctx.font = `700 ${Math.max(6, Math.round(7.5 * z))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.fillText(label, c.x, c.y + 2 * z);
  void def;
}

function drawBenchPsuUnit(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  def: ComponentDef,
  comp: ComponentInstance,
  rc: SpriteRenderContext
): void {
  const z = cam.zoom;
  const bounds = boundsBox(def, comp);
  const enabled = (comp.params['enabled'] ?? 1) >= 0.5;
  drawPinLeads(ctx, cam, vp, def, comp, 10, 2);
  fillIsoBox(ctx, cam, vp, bounds.x, bounds.y, bounds.x + bounds.width - 1, bounds.y + bounds.height - 1, 2, 24, '#334155', '#1e293b', '#0f172a');
  const c = pt(cam, vp, bounds.x + bounds.width * 0.5 - 0.5, bounds.y + bounds.height * 0.5 - 0.5, 24);
  ctx.fillStyle = '#090d14';
  ctx.fillRect(c.x - 24 * z, c.y - 9 * z, 48 * z, 18 * z);
  ctx.strokeStyle = enabled ? '#22c55e' : '#64748b';
  ctx.lineWidth = 1;
  ctx.strokeRect(c.x - 24 * z, c.y - 9 * z, 48 * z, 18 * z);
  const vOut = rc.reading ? Math.abs(rc.reading.voltageDrop).toFixed(1) : (comp.params['voltage'] ?? 5).toFixed(1);
  ctx.fillStyle = enabled ? '#4ade80' : '#64748b';
  ctx.font = `700 ${Math.max(7, Math.round(9 * z))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.fillText(enabled ? `${vOut}V PSU` : 'PSU OFF', c.x, c.y + 3 * z);
}

function drawArduinoUnoR3(
  ctx: CanvasRenderingContext2D,
  cam: IsoCamera,
  vp: ViewportRect,
  def: ComponentDef,
  comp: ComponentInstance,
  rc: SpriteRenderContext
): void {
  const z = cam.zoom;
  const bounds = boundsBox(def, comp);
  fillIsoBox(ctx, cam, vp, bounds.x, bounds.y, bounds.x + bounds.width - 1, bounds.y + bounds.height - 1, 1, 6, '#0e7490', '#155e75', '#164e63', '#083344');

  // Metallic USB-B port (West/left edge)
  const usbP = pt(cam, vp, bounds.x + 0.4, bounds.y + 1.5, 6);
  ctx.fillStyle = '#cbd5e1';
  ctx.strokeStyle = '#1e293b';
  ctx.fillRect(usbP.x - 9 * z, usbP.y - 8 * z, 18 * z, 14 * z);
  ctx.strokeRect(usbP.x - 9 * z, usbP.y - 8 * z, 18 * z, 14 * z);

  // DC Barrel Jack
  const dcP = pt(cam, vp, bounds.x + 0.7, bounds.y + bounds.height - 2.3, 6);
  ctx.fillStyle = '#18181b';
  ctx.fillRect(dcP.x - 8 * z, dcP.y - 6 * z, 16 * z, 11 * z);

  // ATmega328P DIP-28 chip
  fillIsoBox(ctx, cam, vp, bounds.x + 4.5, bounds.y + 3.2, bounds.x + bounds.width - 3.2, bounds.y + 5.2, 6, 10, '#27272a', '#18181b', '#09090b');

  // Pin headers along top and bottom rails
  const fp = componentFootprint(def, comp);
  for (const pin of fp.pins) {
    const wp = componentPinWorldPos(def, comp, pin.id);
    if (!wp) continue;
    const sp = pt(cam, vp, wp.x, wp.y, 6);
    ctx.fillStyle = '#18181b';
    ctx.fillRect(sp.x - 3 * z, sp.y - 2.5 * z, 6 * z, 5 * z);
    ctx.fillStyle = '#eab308';
    ctx.fillRect(sp.x - 1 * z, sp.y - 1 * z, 2 * z, 2 * z);
  }

  // ON & L (D13) LEDs
  const uno = rc.unoReadback;
  const powered = uno ? uno.v5v >= 2.7 : false;
  const lLed = uno?.lLedOn ?? false;
  const onLedPos = pt(cam, vp, bounds.x + bounds.width - 2.5, bounds.y + 2.5, 7);
  ctx.fillStyle = powered ? '#22c55e' : '#14532d';
  ctx.beginPath();
  ctx.arc(onLedPos.x, onLedPos.y, 2.8 * z, 0, Math.PI * 2);
  ctx.fill();

  const lLedPos = pt(cam, vp, bounds.x + 3.5, bounds.y + 2.2, 7);
  ctx.fillStyle = lLed ? '#f59e0b' : '#451a03';
  ctx.beginPath();
  ctx.arc(lLedPos.x, lLedPos.y, 2.8 * z, 0, Math.PI * 2);
  ctx.fill();

  const labelP = pt(cam, vp, bounds.x + bounds.width * 0.52, bounds.y + bounds.height * 0.45, 11);
  ctx.fillStyle = '#f8fafc';
  ctx.font = `700 ${Math.max(7, Math.round(9 * z))}px "JetBrains Mono", monospace`;
  ctx.textAlign = 'center';
  ctx.fillText('UNO R3', labelP.x, labelP.y);
}

/**
 * Renders a standalone thumbnail preview for the Component Library & Variant Picker.
 */
export function renderComponentPreview(
  canvas: HTMLCanvasElement,
  defId: string,
  variantIndex = 0
): void {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  const bbKind = breadboardFromDefId(defId);
  if (bbKind) {
    drawBreadboardThumbnail(ctx, w, h, bbKind);
    return;
  }

  const def = ComponentCatalog.byId(defId);
  if (!def) return;

  const variant = getComponentVariant(defId, variantIndex);
  const params: Record<string, number> = {};
  for (const p of def.electrical.params) params[p.key] = p.defaultValue;
  if (variant) {
    for (const [k, v] of Object.entries(variant.paramDefaults)) params[k] = v;
  }

  const fakeComp: ComponentInstance = {
    id: 1,
    defId,
    designator: def.shortCode,
    origin: { x: 0, y: 0 },
    rotation: Rotation.Deg0,
    params,
    sizeScale: variant?.legacyScale ?? 1.0,
    variantIndex,
    locked: false,
    lockedBoard: null,
    damage: 0,
    damaged: false,
    tempC: 25,
  };

  const bounds = boundsBox(def, fakeComp);
  const span = Math.max(2, bounds.width, bounds.height);
  const cam = new IsoCamera();
  cam.zoom = Math.min(1.5, Math.max(0.32, (Math.min(w, h) * 0.56) / (span * 22)));
  const cx = bounds.x + bounds.width * 0.5 - 0.5;
  const cy = bounds.y + bounds.height * 0.5 - 0.5;
  const vp: ViewportRect = { x: 0, y: 0, width: w, height: h };
  const s = cam.worldToScreenFloat(cx, cy, vp);
  cam.panX = w * 0.5 - s.sx;
  cam.panY = h * 0.58 - s.sy;

  drawComponentSprite(ctx, cam, vp, fakeComp, {
    reading:
      def.electrical.model.kind === 'Led'
        ? {
            voltageDrop: 2.0,
            currentAmps: 0.02,
            powerWatts: 0.04,
            ledBrightness: 0.85,
            overCurrentLimit: false,
            currentLimited: false,
            motorSpeed: 0,
            motorRpm: 0,
            logicHigh: false,
            regStatus: null,
          }
        : undefined,
    motorAngleRad: 0.4,
    simTimeSec: 0,
  });
}

function drawBreadboardThumbnail(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  kind: BreadboardKind
): void {
  const spec = breadboardSpec(kind);
  const padX = 7;
  const padY = 8;
  const bw = w - padX * 2;
  const bh = h - padY * 2;
  ctx.fillStyle = '#e5e7eb';
  ctx.strokeStyle = '#64748b';
  ctx.lineWidth = 1.2;
  ctx.beginPath();
  ctx.roundRect(padX, padY, bw, bh, 3);
  ctx.fill();
  ctx.stroke();

  if (spec.railBanks > 0) {
    ctx.strokeStyle = '#ef4444';
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(padX + 4, padY + 4);
    ctx.lineTo(padX + bw - 4, padY + 4);
    ctx.stroke();
    ctx.strokeStyle = '#2563eb';
    ctx.beginPath();
    ctx.moveTo(padX + 4, padY + bh - 4);
    ctx.lineTo(padX + bw - 4, padY + bh - 4);
    ctx.stroke();
  }

  // Central trench line(s)
  ctx.fillStyle = '#cbd5e1';
  const sections = spec.terminalSections;
  for (let s = 0; s < sections; s++) {
    const ty = padY + ((s + 0.5) / sections) * bh;
    ctx.fillRect(padX + 3, ty - 1.5, bw - 6, 3);
  }
  ctx.fillStyle = '#1f2937';
  const dots = Math.min(10, Math.max(4, Math.round(spec.columns / 6)));
  for (let i = 0; i < dots; i++) {
    const dx = padX + 6 + (i / (dots - 1)) * (bw - 12);
    ctx.fillRect(dx, padY + bh * 0.28, 1.5, 1.5);
    ctx.fillRect(dx, padY + bh * 0.68, 1.5, 1.5);
  }
}
