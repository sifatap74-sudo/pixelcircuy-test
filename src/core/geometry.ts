import { CardinalDir, GridPos, GridRect, GridSize, Rotation, rotateDir, rotateLocal, rotatedSize } from './coord';

export type PinId = number;

export interface PinGeometry {
  id: PinId;
  name: string;
  localPos: GridPos;
  exitDir: CardinalDir;
}

export interface WorldPin {
  id: PinId;
  name: string;
  pos: GridPos;
  exitDir: CardinalDir;
}

export interface PhysicalFootprint {
  size: GridSize;
  bodyHeightPx: number;
  pins: PinGeometry[];
}

export function scaleLocalPinPos(
  localPos: GridPos,
  size: GridSize,
  pinCount: number,
  sizeScale: number
): GridPos {
  const s = Number.isFinite(sizeScale) ? sizeScale : 1.0;
  if (Math.abs(s - 1.0) <= 0.01 || pinCount === 0) {
    return localPos;
  }
  if (pinCount === 2) {
    const dx = localPos.x;
    const dy = localPos.y;
    return {
      x: Math.round(dx * s),
      y: Math.round(dy * s),
    };
  }
  const cx = (size.width - 1) * 0.5;
  const cy = (size.height - 1) * 0.5;
  return {
    x: Math.round(cx + (localPos.x - cx) * s),
    y: Math.round(cy + (localPos.y - cy) * s),
  };
}

export function worldPinPosScaled(
  fp: PhysicalFootprint,
  origin: GridPos,
  rotation: Rotation,
  sizeScale: number,
  pinId: PinId
): GridPos | null {
  const pin = fp.pins.find((p) => p.id === pinId);
  if (!pin) return null;
  const scaled = scaleLocalPinPos(pin.localPos, fp.size, fp.pins.length, sizeScale);
  const rotated = rotateLocal(rotation, scaled, fp.size);
  return { x: origin.x + rotated.x, y: origin.y + rotated.y };
}

export function worldPinsScaled(
  fp: PhysicalFootprint,
  origin: GridPos,
  rotation: Rotation,
  sizeScale: number
): WorldPin[] {
  return fp.pins.map((pin) => {
    const scaled = scaleLocalPinPos(pin.localPos, fp.size, fp.pins.length, sizeScale);
    const rotated = rotateLocal(rotation, scaled, fp.size);
    return {
      id: pin.id,
      name: pin.name,
      pos: { x: origin.x + rotated.x, y: origin.y + rotated.y },
      exitDir: rotateDir(pin.exitDir, rotation),
    };
  });
}

export function worldBoundsScaled(
  fp: PhysicalFootprint,
  origin: GridPos,
  rotation: Rotation,
  sizeScale: number
): GridRect {
  const sz = rotatedSize(rotation, fp.size);
  let minX = origin.x;
  let minY = origin.y;
  let maxX = origin.x + sz.width - 1;
  let maxY = origin.y + sz.height - 1;
  for (const wp of worldPinsScaled(fp, origin, rotation, sizeScale)) {
    minX = Math.min(minX, wp.pos.x);
    minY = Math.min(minY, wp.pos.y);
    maxX = Math.max(maxX, wp.pos.x);
    maxY = Math.max(maxY, wp.pos.y);
  }
  return { minX, minY, maxX, maxY };
}

export function worldPinPosExact(
  fp: PhysicalFootprint,
  origin: GridPos,
  rotation: Rotation,
  pinId: PinId
): GridPos | null {
  const pin = fp.pins.find((p) => p.id === pinId);
  if (!pin) return null;
  const rotated = rotateLocal(rotation, pin.localPos, fp.size);
  return { x: origin.x + rotated.x, y: origin.y + rotated.y };
}

export function worldPinsExact(
  fp: PhysicalFootprint,
  origin: GridPos,
  rotation: Rotation
): WorldPin[] {
  return fp.pins.map((pin) => {
    const rotated = rotateLocal(rotation, pin.localPos, fp.size);
    return {
      id: pin.id,
      name: pin.name,
      pos: { x: origin.x + rotated.x, y: origin.y + rotated.y },
      exitDir: rotateDir(pin.exitDir, rotation),
    };
  });
}

export function worldBoundsExact(
  fp: PhysicalFootprint,
  origin: GridPos,
  rotation: Rotation
): GridRect {
  const sz = rotatedSize(rotation, fp.size);
  let minX = origin.x;
  let minY = origin.y;
  let maxX = origin.x + sz.width - 1;
  let maxY = origin.y + sz.height - 1;
  for (const wp of worldPinsExact(fp, origin, rotation)) {
    minX = Math.min(minX, wp.pos.x);
    minY = Math.min(minY, wp.pos.y);
    maxX = Math.max(maxX, wp.pos.x);
    maxY = Math.max(maxY, wp.pos.y);
  }
  return { minX, minY, maxX, maxY };
}

