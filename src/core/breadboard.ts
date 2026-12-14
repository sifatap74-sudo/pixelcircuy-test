import { GridPos, GridRect, GridSize, Rotation, gridRectContains, rotateLocal, rotatedSize } from './coord';

export type BreadboardId = number;
export type HoleId = number;

export enum RailPolarity {
  Positive = 'Positive',
  Negative = 'Negative',
}

export enum BreadboardKind {
  Board170 = 'Board170',
  Board270 = 'Board270',
  Board400 = 'Board400',
  Board400Split = 'Board400Split',
  Board630 = 'Board630',
  Board700 = 'Board700',
  Board830 = 'Board830',
  Board830Continuous = 'Board830Continuous',
  Board1660 = 'Board1660',
  Board2420 = 'Board2420',
}

export const ALL_BREADBOARD_KINDS: BreadboardKind[] = [
  BreadboardKind.Board170,
  BreadboardKind.Board270,
  BreadboardKind.Board400,
  BreadboardKind.Board400Split,
  BreadboardKind.Board630,
  BreadboardKind.Board700,
  BreadboardKind.Board830,
  BreadboardKind.Board830Continuous,
  BreadboardKind.Board1660,
  BreadboardKind.Board2420,
];

export interface BreadboardSpec {
  kind: BreadboardKind;
  defId: string;
  label: string;
  partNumber: string;
  tiePoints: number;
  columns: number;
  terminalSections: number;
  railBanks: number; // total horizontal +/- rail pairs
  splitRails: boolean;
  gridSize: GridSize;
  description: string;
}

const BREADBOARD_SPECS: Record<BreadboardKind, BreadboardSpec> = {
  [BreadboardKind.Board170]: {
    kind: BreadboardKind.Board170,
    defId: 'breadboard_170',
    label: '170-Point Mini Breadboard',
    partNumber: 'SYB-170',
    tiePoints: 170,
    columns: 17,
    terminalSections: 1,
    railBanks: 0,
    splitRails: false,
    gridSize: { width: 21, height: 14 },
    description: 'Compact 17-column solderless mini breadboard (rows A-J, no outer power rails).',
  },
  [BreadboardKind.Board270]: {
    kind: BreadboardKind.Board270,
    defId: 'breadboard_270',
    label: '270-Point Compact + Rail',
    partNumber: 'SYB-46 Class',
    tiePoints: 270,
    columns: 23,
    terminalSections: 1,
    railBanks: 1,
    splitRails: false,
    gridSize: { width: 27, height: 17 },
    description: '23-column strip breadboard with a single top +/- power bus strip (40 rail tie-points).',
  },
  [BreadboardKind.Board400]: {
    kind: BreadboardKind.Board400,
    defId: 'breadboard_400',
    label: '400-Point Breadboard',
    partNumber: 'MB-102 Half+',
    tiePoints: 400,
    columns: 30,
    terminalSections: 1,
    railBanks: 2,
    splitRails: false,
    gridSize: { width: 34, height: 20 },
    description: 'Solderless 30-column breadboard with 5-hole strips, DIP trench, and 4 continuous power rails.',
  },
  [BreadboardKind.Board400Split]: {
    kind: BreadboardKind.Board400Split,
    defId: 'breadboard_400_split',
    label: '400-Point Split-Rail',
    partNumber: 'BB-400SR',
    tiePoints: 400,
    columns: 30,
    terminalSections: 1,
    railBanks: 2,
    splitRails: true,
    gridSize: { width: 36, height: 20 },
    description: '30-column half-size board with dual-voltage isolated left (15-hole) and right (10-hole) power rails.',
  },
  [BreadboardKind.Board630]: {
    kind: BreadboardKind.Board630,
    defId: 'breadboard_630',
    label: '630-Point Strip Breadboard',
    partNumber: 'EIC-102J Strip',
    tiePoints: 630,
    columns: 63,
    terminalSections: 1,
    railBanks: 0,
    splitRails: false,
    gridSize: { width: 67, height: 14 },
    description: 'Full 63-column terminal strip breadboard without outer power rails for dense modular panels.',
  },
  [BreadboardKind.Board700]: {
    kind: BreadboardKind.Board700,
    defId: 'breadboard_700',
    label: '700-Point Medium Dual-Rail',
    partNumber: 'MB-700M',
    tiePoints: 700,
    columns: 50,
    terminalSections: 1,
    railBanks: 2,
    splitRails: false,
    gridSize: { width: 54, height: 20 },
    description: 'Medium 50-column workbench board with full-length 50-hole top & bottom continuous power buses.',
  },
  [BreadboardKind.Board830]: {
    kind: BreadboardKind.Board830,
    defId: 'breadboard_830',
    label: '830-Point Breadboard',
    partNumber: 'MB-102 Full',
    tiePoints: 830,
    columns: 63,
    terminalSections: 1,
    railBanks: 2,
    splitRails: true,
    gridSize: { width: 67, height: 20 },
    description: 'Full-size 63-column breadboard with central isolation trench and center-split power rails.',
  },
  [BreadboardKind.Board830Continuous]: {
    kind: BreadboardKind.Board830Continuous,
    defId: 'breadboard_830_cont',
    label: '830-Point Continuous Rail',
    partNumber: 'GL-12 Continuous',
    tiePoints: 830,
    columns: 63,
    terminalSections: 1,
    railBanks: 2,
    splitRails: false,
    gridSize: { width: 67, height: 20 },
    description: 'Full-size 63-column breadboard with electrically continuous 50-hole power rails end-to-end.',
  },
  [BreadboardKind.Board1660]: {
    kind: BreadboardKind.Board1660,
    defId: 'breadboard_1660',
    label: '1660-Point Twin Lab Station',
    partNumber: 'ZY-204 Twin',
    tiePoints: 1660,
    columns: 63,
    terminalSections: 2,
    railBanks: 3,
    splitRails: true,
    gridSize: { width: 67, height: 34 },
    description: 'Dual stacked 63-column prototyping deck with 3 split +/- bus strips and twin DIP trenches.',
  },
  [BreadboardKind.Board2420]: {
    kind: BreadboardKind.Board2420,
    defId: 'breadboard_2420',
    label: '2420-Point Triple Lab Deck',
    partNumber: 'ZY-206 Triple',
    tiePoints: 2420,
    columns: 63,
    terminalSections: 3,
    railBanks: 4,
    splitRails: true,
    gridSize: { width: 67, height: 48 },
    description: 'Triple 63-column system prototyping deck with 4 split +/- bus strips for complex multi-IC builds.',
  },
};

export function breadboardSpec(kind: BreadboardKind): BreadboardSpec {
  return BREADBOARD_SPECS[kind];
}

export function breadboardDefId(kind: BreadboardKind): string {
  return BREADBOARD_SPECS[kind].defId;
}

export function breadboardFromDefId(defId: string): BreadboardKind | null {
  for (const kind of ALL_BREADBOARD_KINDS) {
    if (BREADBOARD_SPECS[kind].defId === defId) return kind;
  }
  return null;
}

export function breadboardFromLegacyKind(raw: string): BreadboardKind {
  switch (raw) {
    case '170':
    case 'breadboard_170':
      return BreadboardKind.Board170;
    case '270':
    case 'breadboard_270':
      return BreadboardKind.Board270;
    case '400':
    case 'breadboard_400':
      return BreadboardKind.Board400;
    case '400_split':
    case 'breadboard_400_split':
      return BreadboardKind.Board400Split;
    case '630':
    case 'breadboard_630':
      return BreadboardKind.Board630;
    case '700':
    case 'breadboard_700':
      return BreadboardKind.Board700;
    case '830':
    case 'breadboard_830':
      return BreadboardKind.Board830;
    case '830_cont':
    case 'breadboard_830_cont':
      return BreadboardKind.Board830Continuous;
    case '1660':
    case 'breadboard_1660':
      return BreadboardKind.Board1660;
    case '2420':
    case 'breadboard_2420':
      return BreadboardKind.Board2420;
    default:
      return BreadboardKind.Board400;
  }
}

export function breadboardPersistenceCode(kind: BreadboardKind): string {
  switch (kind) {
    case BreadboardKind.Board170:
      return '170';
    case BreadboardKind.Board270:
      return '270';
    case BreadboardKind.Board400:
      return '400';
    case BreadboardKind.Board400Split:
      return '400_split';
    case BreadboardKind.Board630:
      return '630';
    case BreadboardKind.Board700:
      return '700';
    case BreadboardKind.Board830:
      return '830';
    case BreadboardKind.Board830Continuous:
      return '830_cont';
    case BreadboardKind.Board1660:
      return '1660';
    case BreadboardKind.Board2420:
      return '2420';
  }
}

export function breadboardLabel(kind: BreadboardKind): string {
  return BREADBOARD_SPECS[kind].label;
}

export function breadboardColumns(kind: BreadboardKind): number {
  return BREADBOARD_SPECS[kind].columns;
}

export function breadboardGridSize(kind: BreadboardKind): GridSize {
  return BREADBOARD_SPECS[kind].gridSize;
}

export function breadboardHasSplitRails(kind: BreadboardKind): boolean {
  return BREADBOARD_SPECS[kind].splitRails;
}

export interface BreadboardHole {
  id: HoleId;
  label: string;
  localPos: GridPos;
  internalNetGroup: number;
  railPolarity: RailPolarity | null;
}

export interface BreadboardSectionMeta {
  topY: number; // local Y of Row A
  botY: number; // local Y of Row F
  trenchY: number; // local Y of middle DIP trench (between E and F)
  sectionIdx: number;
}

export interface BreadboardRailRowMeta {
  prefix: string;
  y: number;
  polarity: RailPolarity;
  splitX: number | null;
}

export interface BreadboardLayout {
  kind: BreadboardKind;
  holes: BreadboardHole[];
  flatGrid: (HoleId | null)[];
  gridW: number;
  sections: BreadboardSectionMeta[];
  railRows: BreadboardRailRowMeta[];
}

const layoutCache = new Map<BreadboardKind, BreadboardLayout>();

export function buildBreadboardLayout(kind: BreadboardKind): BreadboardLayout {
  const cached = layoutCache.get(kind);
  if (cached) return cached;

  const spec = BREADBOARD_SPECS[kind];
  const size = spec.gridSize;
  const flatGrid: (HoleId | null)[] = new Array(size.width * size.height).fill(null);
  const holes: BreadboardHole[] = [];
  const sections: BreadboardSectionMeta[] = [];
  const railRows: BreadboardRailRowMeta[] = [];

  let nextId = 0;
  let nextGroup = 0;

  // Determine vertical layout geometry cleanly so standard 400/830 coordinates remain bit-exact!
  // On 400 / 830: top rail (y=1,2), top bank A-E (y=4..8), trench y=9..10, bot bank F-J (y=11..15), bot rail (y=17,18).
  const hasTopRail = spec.railBanks >= 1;
  const numSections = spec.terminalSections;

  const addRailPair = (prefix: string, yPos: number) => {
    const pairRows: [string, number, RailPolarity][] = [
      [`${prefix}+`, yPos, RailPolarity.Positive],
      [`${prefix}-`, yPos + 1, RailPolarity.Negative],
    ];
    let numGroups = 5;
    let splitAfterGroup = 5;
    let extraGap = 0;
    if (kind === BreadboardKind.Board270) {
      numGroups = 4; // 4 * 5 = 20 holes per row (40 total) -> 230 + 40 = 270
      splitAfterGroup = 4;
    } else if (kind === BreadboardKind.Board400) {
      numGroups = 5;
      splitAfterGroup = 5;
    } else if (kind === BreadboardKind.Board400Split) {
      numGroups = 5;
      splitAfterGroup = 3; // 15 left + 10 right isolated halves
      extraGap = 2;
    } else if (kind === BreadboardKind.Board700) {
      numGroups = 10; // 50 holes continuous per rail (4*50 = 200 + 500 = 700)
      splitAfterGroup = 10;
    } else if (
      kind === BreadboardKind.Board830 ||
      kind === BreadboardKind.Board1660 ||
      kind === BreadboardKind.Board2420
    ) {
      numGroups = 10;
      splitAfterGroup = 5;
      extraGap = 3;
    } else if (kind === BreadboardKind.Board830Continuous) {
      numGroups = 10;
      splitAfterGroup = 10;
      extraGap = 3; // physical group gap exists on standard 63-col width, but bridged electrically
    }

    for (const [rPrefix, y, polarity] of pairRows) {
      const leftGroup = nextGroup++;
      const rightGroup = spec.splitRails ? nextGroup++ : leftGroup;
      let railIdx = 1;
      for (let g = 0; g < numGroups; g++) {
        const xOffset = g >= splitAfterGroup ? extraGap : (kind === BreadboardKind.Board830Continuous && g >= 5 ? 3 : 0);
        const startX = kind === BreadboardKind.Board700 ? 2 + g * 5 : 2 + g * 6 + xOffset;
        const netGroup = !spec.splitRails || g < splitAfterGroup ? leftGroup : rightGroup;
        for (let off = 0; off < 5; off++) {
          const x = Math.min(size.width - 2, startX + off);
          const pos = { x, y };
          const id = nextId++;
          flatGrid[pos.y * size.width + pos.x] = id;
          holes.push({
            id,
            label: `${rPrefix}${railIdx}`,
            localPos: pos,
            internalNetGroup: netGroup,
            railPolarity: polarity,
          });
          railIdx++;
        }
      }
      const splitX =
        spec.splitRails && splitAfterGroup < numGroups
          ? 2 + splitAfterGroup * 6 + Math.floor(extraGap / 2)
          : null;
      railRows.push({ prefix: rPrefix, y, polarity, splitX });
    }
  };

  if (spec.railBanks === 0) {
    // 170 / 630: No power rails, single main strip starting at y = 1
    const topStartY = 1;
    const botStartY = 8;
    sections.push({ topY: topStartY, botY: botStartY, trenchY: 6.5, sectionIdx: 0 });
    for (let col = 0; col < spec.columns; col++) {
      const x = 2 + col;
      const colNum = col + 1;
      const topGroup = nextGroup++;
      for (let r = 0; r < 5; r++) {
        const y = topStartY + r;
        const id = nextId++;
        flatGrid[y * size.width + x] = id;
        holes.push({
          id,
          label: `${String.fromCharCode(65 + r)}${colNum}`,
          localPos: { x, y },
          internalNetGroup: topGroup,
          railPolarity: null,
        });
      }
      const botGroup = nextGroup++;
      for (let r = 0; r < 5; r++) {
        const y = botStartY + r;
        const id = nextId++;
        flatGrid[y * size.width + x] = id;
        holes.push({
          id,
          label: `${String.fromCharCode(70 + r)}${colNum}`,
          localPos: { x, y },
          internalNetGroup: botGroup,
          railPolarity: null,
        });
      }
    }
  } else if (spec.railBanks === 1) {
    // 270: top rail at y=1,2, then main strip A-E y=4..8, F-J y=11..15
    addRailPair('TOP', 1);
    const topStartY = 4;
    const botStartY = 11;
    sections.push({ topY: topStartY, botY: botStartY, trenchY: 9.5, sectionIdx: 0 });
    for (let col = 0; col < spec.columns; col++) {
      const x = 2 + col;
      const colNum = col + 1;
      const topGroup = nextGroup++;
      for (let r = 0; r < 5; r++) {
        const y = topStartY + r;
        const id = nextId++;
        flatGrid[y * size.width + x] = id;
        holes.push({
          id,
          label: `${String.fromCharCode(65 + r)}${colNum}`,
          localPos: { x, y },
          internalNetGroup: topGroup,
          railPolarity: null,
        });
      }
      const botGroup = nextGroup++;
      for (let r = 0; r < 5; r++) {
        const y = botStartY + r;
        const id = nextId++;
        flatGrid[y * size.width + x] = id;
        holes.push({
          id,
          label: `${String.fromCharCode(70 + r)}${colNum}`,
          localPos: { x, y },
          internalNetGroup: botGroup,
          railPolarity: null,
        });
      }
    }
  } else {
    // Multi-section boards with alternating Rail Pair (2 rows) + Section (top 5, 2 trench, bot 5 = 12) + gap 1 = pitch 14!
    // Section 0: Rail 0 at y=1..2, Strip A-E y=4..8, Strip F-J y=11..15
    // Section 1: Rail 1 at y=17..18 (Wait: for 400/700/830, BOT rail is at y=17..18; for 1660 MID rail is at y=17..18, Strip 1 at y=20..31, BOT rail at y=33? Wait grid height = 34 => max y=32: y=1..2 (R0), 4..8, 11..15, 17..18 (R1), 20..24, 27..31? Wait then R2 needs 2 more rows! Wait let's check gridHeight!)
    // On 1-section (400/700/830): height = 20 => y=1..2 (TOP), 4..8, 11..15, 17..18 (BOT). 18+1 margin = 20 (indices 0..19)!
    // On 2-section (1660): if pitch per section+rail = 16: TOP y=1..2, S0 (4..15), MID y=17..18, S1 (20..31)? Wait where is R2? R2 at y=33..34 => height = 36! Let's adjust 1660 height cleanly if needed or keep tight spacing! Let's compute exact y dynamically and ensure `size.height` fits cleanly.
    let cursorY = 1;
    for (let s = 0; s < numSections; s++) {
      const rPrefix =
        s === 0 ? 'TOP' : numSections === 2 ? 'MID' : s === 1 ? 'MID1' : 'MID2';
      if (hasTopRail) {
        addRailPair(rPrefix, cursorY);
        cursorY += 3; // 2 rail rows + 1 gap
      }
      const topStartY = cursorY;
      const botStartY = cursorY + 7; // 5 rows + 2 trench rows
      sections.push({
        topY: topStartY,
        botY: botStartY,
        trenchY: cursorY + 5.5,
        sectionIdx: s,
      });

      const rowPrefix = numSections > 1 ? `S${s + 1}_` : '';
      for (let col = 0; col < spec.columns; col++) {
        const x = 2 + col;
        const colNum = col + 1;
        const topGroup = nextGroup++;
        for (let r = 0; r < 5; r++) {
          const y = topStartY + r;
          const id = nextId++;
          flatGrid[y * size.width + x] = id;
          holes.push({
            id,
            label: `${rowPrefix}${String.fromCharCode(65 + r)}${colNum}`,
            localPos: { x, y },
            internalNetGroup: topGroup,
            railPolarity: null,
          });
        }
        const botGroup = nextGroup++;
        for (let r = 0; r < 5; r++) {
          const y = botStartY + r;
          const id = nextId++;
          flatGrid[y * size.width + x] = id;
          holes.push({
            id,
            label: `${rowPrefix}${String.fromCharCode(70 + r)}${colNum}`,
            localPos: { x, y },
            internalNetGroup: botGroup,
            railPolarity: null,
          });
        }
      }
      cursorY = botStartY + 5 + 1; // after bot F-J (5 rows) + 1 gap row => y=17 for section 0!
    }
    // Final bottom rail at cursorY (=17 on single section -> exactly matches 400/830!)
    if (spec.railBanks > numSections) {
      // Expand gridHeight if needed for multi-section bottom rail
      addRailPair('BOT', cursorY);
      const neededH = cursorY + 3;
      if (neededH > size.height) {
        const extra = new Array((neededH - size.height) * size.width).fill(null);
        flatGrid.push(...extra);
        spec.gridSize = { width: size.width, height: neededH };
      }
    }
  }

  const layout: BreadboardLayout = {
    kind,
    holes,
    flatGrid,
    gridW: size.width,
    sections,
    railRows,
  };
  layoutCache.set(kind, layout);
  return layout;
}

// Re-sync 1660 / 2420 heights on initialization so breadboardGridSize() matches flatGrid immediately
BREADBOARD_SPECS[BreadboardKind.Board1660].gridSize = { width: 67, height: 36 };
BREADBOARD_SPECS[BreadboardKind.Board2420].gridSize = { width: 67, height: 52 };

export interface BreadboardInstance {
  id: BreadboardId;
  kind: BreadboardKind;
  designator: string;
  origin: GridPos;
  rotation: Rotation;
  locked: boolean;
  layout: BreadboardLayout;
}

export function createBreadboard(
  id: BreadboardId,
  kind: BreadboardKind,
  designator: string,
  origin: GridPos,
  rotation: Rotation = Rotation.Deg0,
  locked = false
): BreadboardInstance {
  return {
    id,
    kind,
    designator,
    origin,
    rotation,
    locked,
    layout: buildBreadboardLayout(kind),
  };
}

export function breadboardWorldBounds(bb: BreadboardInstance): GridRect {
  const sz = rotatedSize(bb.rotation, breadboardGridSize(bb.kind));
  return {
    minX: bb.origin.x,
    minY: bb.origin.y,
    maxX: bb.origin.x + sz.width - 1,
    maxY: bb.origin.y + sz.height - 1,
  };
}

export function breadboardHoleWorldPos(bb: BreadboardInstance, holeId: HoleId): GridPos | null {
  const hole = bb.layout.holes[holeId];
  if (!hole) return null;
  const rot = rotateLocal(bb.rotation, hole.localPos, breadboardGridSize(bb.kind));
  return { x: bb.origin.x + rot.x, y: bb.origin.y + rot.y };
}

export function breadboardHoleAtWorldPos(bb: BreadboardInstance, world: GridPos): BreadboardHole | null {
  if (!gridRectContains(breadboardWorldBounds(bb), world)) return null;
  const size = breadboardGridSize(bb.kind);
  const dx = world.x - bb.origin.x;
  const dy = world.y - bb.origin.y;
  let local: GridPos;
  switch (bb.rotation) {
    case Rotation.Deg0:
      local = { x: dx, y: dy };
      break;
    case Rotation.Deg90:
      local = { x: dy, y: size.height - 1 - dx };
      break;
    case Rotation.Deg180:
      local = { x: size.width - 1 - dx, y: size.height - 1 - dy };
      break;
    case Rotation.Deg270:
      local = { x: size.width - 1 - dy, y: dx };
      break;
  }
  if (local.x < 0 || local.y < 0 || local.x >= size.width || local.y >= size.height) return null;
  const hid = bb.layout.flatGrid[local.y * bb.layout.gridW + local.x];
  if (hid === null || hid === undefined) return null;
  return bb.layout.holes[hid] ?? null;
}

export function breadboardConnectedHoles(bb: BreadboardInstance, holeId: HoleId): HoleId[] {
  const target = bb.layout.holes[holeId];
  if (!target) return [];
  const g = target.internalNetGroup;
  return bb.layout.holes.filter((h) => h.internalNetGroup === g).map((h) => h.id);
}
