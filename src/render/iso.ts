import { GridPos } from '../core/coord';

export interface ViewportRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export class IsoCamera {
  panX = 0;
  panY = 0;
  zoom = 1.2;
  baseTileW = 40;
  baseTileH = 20;

  zoomPercent(): number {
    return Math.round(this.zoom * 100);
  }

  worldToScreenFloat(gx: number, gy: number, vp: ViewportRect): { sx: number; sy: number } {
    const cx = vp.x + vp.width * 0.5 + this.panX;
    const cy = vp.y + vp.height * 0.48 + this.panY;
    const halfW = this.baseTileW * 0.5 * this.zoom;
    const halfH = this.baseTileH * 0.5 * this.zoom;
    return {
      sx: cx + (gx - gy) * halfW,
      sy: cy + (gx + gy) * halfH,
    };
  }

  worldToScreen(gx: number, gy: number, vp: ViewportRect): { sx: number; sy: number } {
    const p = this.worldToScreenFloat(gx, gy, vp);
    return { sx: Math.round(p.sx), sy: Math.round(p.sy) };
  }

  screenToWorldF(sx: number, sy: number, vp: ViewportRect): { gx: number; gy: number } {
    const cx = vp.x + vp.width * 0.5 + this.panX;
    const cy = vp.y + vp.height * 0.48 + this.panY;
    const halfW = Math.max(1, this.baseTileW * 0.5 * this.zoom);
    const halfH = Math.max(1, this.baseTileH * 0.5 * this.zoom);
    const dx = (sx - cx) / halfW;
    const dy = (sy - cy) / halfH;
    return {
      gx: (dx + dy) * 0.5,
      gy: (dy - dx) * 0.5,
    };
  }

  screenToGrid(sx: number, sy: number, vp: ViewportRect): GridPos {
    const w = this.screenToWorldF(sx, sy, vp);
    return {
      x: Math.round(w.gx),
      y: Math.round(w.gy),
    };
  }

  zoomAt(wheelDelta: number, cursorX: number, cursorY: number, vp: ViewportRect): void {
    if (wheelDelta === 0) return;
    const { gx, gy } = this.screenToWorldF(cursorX, cursorY, vp);
    const factor = wheelDelta > 0 ? 1.12 : 1 / 1.12;
    const nextZoom = Math.min(3.0, Math.max(0.4, this.zoom * factor));
    if (Math.abs(nextZoom - this.zoom) < 1e-6) return;
    this.zoom = nextZoom;
    const after = this.worldToScreenFloat(gx, gy, vp);
    this.panX += cursorX - after.sx;
    this.panY += cursorY - after.sy;
  }

  reset(): void {
    this.panX = 0;
    this.panY = 0;
    this.zoom = 1.15;
  }
}
