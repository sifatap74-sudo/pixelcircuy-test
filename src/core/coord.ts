export interface GridPos {
  x: number;
  y: number;
}

export interface GridSize {
  width: number;
  height: number;
}

export interface GridRect {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

export enum Rotation {
  Deg0 = 0,
  Deg90 = 90,
  Deg180 = 180,
  Deg270 = 270,
}

export enum CardinalDir {
  North = 'North',
  East = 'East',
  South = 'South',
  West = 'West',
}

export function gridPos(x: number, y: number): GridPos {
  return { x: Math.round(x), y: Math.round(y) };
}

export function gridSize(width: number, height: number): GridSize {
  return { width, height };
}

export function gridRect(minX: number, minY: number, maxX: number, maxY: number): GridRect {
  return { minX, minY, maxX, maxY };
}

export function gridRectContains(r: GridRect, p: GridPos): boolean {
  return p.x >= r.minX && p.x <= r.maxX && p.y >= r.minY && p.y <= r.maxY;
}

export function gridRectIntersects(a: GridRect, b: GridRect): boolean {
  return a.minX <= b.maxX && a.maxX >= b.minX && a.minY <= b.maxY && a.maxY >= b.minY;
}

export function rotateCW(rot: Rotation): Rotation {
  switch (rot) {
    case Rotation.Deg0:
      return Rotation.Deg90;
    case Rotation.Deg90:
      return Rotation.Deg180;
    case Rotation.Deg180:
      return Rotation.Deg270;
    case Rotation.Deg270:
      return Rotation.Deg0;
  }
}

export function rotateDir(dir: CardinalDir, rot: Rotation): CardinalDir {
  const order = [CardinalDir.North, CardinalDir.East, CardinalDir.South, CardinalDir.West];
  const idx = order.indexOf(dir);
  const steps = (rot / 90) % 4;
  return order[(idx + steps) % 4];
}

export function rotatedSize(rot: Rotation, size: GridSize): GridSize {
  if (rot === Rotation.Deg90 || rot === Rotation.Deg270) {
    return { width: size.height, height: size.width };
  }
  return size;
}

export function rotateLocal(rot: Rotation, p: GridPos, size: GridSize): GridPos {
  switch (rot) {
    case Rotation.Deg0:
      return { x: p.x, y: p.y };
    case Rotation.Deg90:
      return { x: size.height - 1 - p.y, y: p.x };
    case Rotation.Deg180:
      return { x: size.width - 1 - p.x, y: size.height - 1 - p.y };
    case Rotation.Deg270:
      return { x: p.y, y: size.width - 1 - p.x };
  }
}

export function rotFromDegrees(deg: number): Rotation {
  const norm = ((Math.round(deg) % 360) + 360) % 360;
  if (norm === 90) return Rotation.Deg90;
  if (norm === 180) return Rotation.Deg180;
  if (norm === 270) return Rotation.Deg270;
  return Rotation.Deg0;
}
