use std::sync::Arc;

use crate::core::coord::{GridPos, GridRect, GridSize, Rotation};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BreadboardId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HoleId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RailPolarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BreadboardKind {
    Board400,
    Board830,
}

impl BreadboardKind {
    pub const fn def_id(self) -> &'static str {
        match self {
            Self::Board400 => "breadboard_400",
            Self::Board830 => "breadboard_830",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Board400 => "400-Point Breadboard",
            Self::Board830 => "830-Point Breadboard",
        }
    }

    pub const fn columns(self) -> i32 {
        match self {
            Self::Board400 => 30,
            Self::Board830 => 63,
        }
    }

    pub const fn grid_size(self) -> GridSize {
        match self {
            // x: 2..31 (30 cols) + 2 margin each side = 34
            Self::Board400 => GridSize::new(34, 20),
            // x: 2..64 (63 cols) + 2 margin each side = 67
            Self::Board830 => GridSize::new(67, 20),
        }
    }

    pub const fn has_split_rails(self) -> bool {
        matches!(self, Self::Board830)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreadboardHole {
    pub id: HoleId,
    pub label: String,
    pub local_pos: GridPos,
    pub internal_net_group: u16,
    pub rail_polarity: Option<RailPolarity>,
}

#[derive(Debug, Clone)]
pub struct BreadboardLayout {
    pub kind: BreadboardKind,
    pub holes: Vec<BreadboardHole>,
    flat_grid: Vec<Option<HoleId>>,
    grid_w: i32,
}

impl BreadboardLayout {
    pub fn build(kind: BreadboardKind) -> Self {
        let size = kind.grid_size();
        let mut flat_grid = vec![None; (size.width * size.height) as usize];
        let mut holes = Vec::with_capacity(match kind {
            BreadboardKind::Board400 => 400,
            BreadboardKind::Board830 => 830,
        });
        let mut next_id: u16 = 0;
        let mut next_group: u16 = 0;

        // Top and bottom power rails: 4 rails total.
        // Board400: 5 groups of 5 holes = 25 holes per rail (single continuous net per rail).
        // Board830: 10 groups of 5 holes = 50 holes per rail (split into left 25 + right 25 isolated halves).
        let rail_rows = [
            ("TOP+", 1, Some(RailPolarity::Positive)),
            ("TOP-", 2, Some(RailPolarity::Negative)),
            ("BOT+", 17, Some(RailPolarity::Positive)),
            ("BOT-", 18, Some(RailPolarity::Negative)),
        ];

        for &(prefix, y, polarity) in &rail_rows {
            let num_groups = match kind {
                BreadboardKind::Board400 => 5,
                BreadboardKind::Board830 => 10,
            };

            let left_group = next_group;
            next_group += 1;
            let right_group = if kind.has_split_rails() {
                let g = next_group;
                next_group += 1;
                g
            } else {
                left_group
            };

            let mut rail_idx = 1usize;
            for g in 0..num_groups {
                // Groups 0..5 start at x=2 with 1-cell gap every 5 holes.
                // On 830-pt board, add an extra 3-cell split gap between group 4 and group 5.
                let extra_split = if kind.has_split_rails() && g >= 5 {
                    3
                } else {
                    0
                };
                let base_x = 2 + g * 6 + extra_split;
                let net_group = if g < 5 { left_group } else { right_group };
                for offset in 0..5 {
                    let pos = GridPos::new(base_x + offset, y);
                    let id = HoleId(next_id);
                    flat_grid[(pos.y * size.width + pos.x) as usize] = Some(id);
                    holes.push(BreadboardHole {
                        id,
                        label: format!("{prefix}{rail_idx}"),
                        local_pos: pos,
                        internal_net_group: net_group,
                        rail_polarity: polarity,
                    });
                    next_id += 1;
                    rail_idx += 1;
                }
            }
        }

        // Terminal strips: rows A..E at y=4..=8, trench at y=9..=10, rows F..J at y=11..=15.
        let top_rows = [('A', 4), ('B', 5), ('C', 6), ('D', 7), ('E', 8)];
        let bot_rows = [('F', 11), ('G', 12), ('H', 13), ('I', 14), ('J', 15)];

        for col in 0..kind.columns() {
            let x = 2 + col;
            let col_num = col + 1;

            let top_group = next_group;
            next_group += 1;
            for &(row_ch, y) in &top_rows {
                let pos = GridPos::new(x, y);
                let id = HoleId(next_id);
                flat_grid[(pos.y * size.width + pos.x) as usize] = Some(id);
                holes.push(BreadboardHole {
                    id,
                    label: format!("{row_ch}{col_num}"),
                    local_pos: pos,
                    internal_net_group: top_group,
                    rail_polarity: None,
                });
                next_id += 1;
            }

            let bot_group = next_group;
            next_group += 1;
            for &(row_ch, y) in &bot_rows {
                let pos = GridPos::new(x, y);
                let id = HoleId(next_id);
                flat_grid[(pos.y * size.width + pos.x) as usize] = Some(id);
                holes.push(BreadboardHole {
                    id,
                    label: format!("{row_ch}{col_num}"),
                    local_pos: pos,
                    internal_net_group: bot_group,
                    rail_polarity: None,
                });
                next_id += 1;
            }
        }

        Self {
            kind,
            holes,
            flat_grid,
            grid_w: size.width,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BreadboardInstance {
    pub id: BreadboardId,
    pub kind: BreadboardKind,
    pub designator: String,
    pub origin: GridPos,
    pub rotation: Rotation,
    pub locked: bool,
    layout: Arc<BreadboardLayout>,
}

impl BreadboardInstance {
    pub fn new(
        id: BreadboardId,
        kind: BreadboardKind,
        designator: String,
        origin: GridPos,
        rotation: Rotation,
    ) -> Self {
        Self {
            id,
            kind,
            designator,
            origin,
            rotation,
            locked: false,
            layout: Arc::new(BreadboardLayout::build(kind)),
        }
    }

    pub fn holes(&self) -> &[BreadboardHole] {
        &self.layout.holes
    }

    pub fn hole(&self, id: HoleId) -> Option<&BreadboardHole> {
        self.layout.holes.get(id.0 as usize)
    }

    pub fn world_bounds(&self) -> GridRect {
        let sz = self.rotation.rotated_size(self.kind.grid_size());
        GridRect::new(
            self.origin.x,
            self.origin.y,
            self.origin.x + sz.width - 1,
            self.origin.y + sz.height - 1,
        )
    }

    pub fn hole_world_pos(&self, id: HoleId) -> Option<GridPos> {
        let hole = self.hole(id)?;
        let rotated = self.rotation.rotate_local(hole.local_pos, self.kind.grid_size());
        Some(self.origin.offset(rotated.x, rotated.y))
    }

    pub fn hole_at_world_pos(&self, world: GridPos) -> Option<&BreadboardHole> {
        if !self.world_bounds().contains(world) {
            return None;
        }
        let size = self.kind.grid_size();
        let dx = world.x - self.origin.x;
        let dy = world.y - self.origin.y;
        let local = match self.rotation {
            Rotation::Deg0 => GridPos::new(dx, dy),
            Rotation::Deg90 => GridPos::new(dy, size.height - 1 - dx),
            Rotation::Deg180 => GridPos::new(size.width - 1 - dx, size.height - 1 - dy),
            Rotation::Deg270 => GridPos::new(size.width - 1 - dy, dx),
        };
        if local.x < 0 || local.y < 0 || local.x >= size.width || local.y >= size.height {
            return None;
        }
        let idx = (local.y * self.layout.grid_w + local.x) as usize;
        self.layout
            .flat_grid
            .get(idx)
            .and_then(|opt| *opt)
            .and_then(|id| self.hole(id))
    }

    pub fn connected_holes(&self, id: HoleId) -> Vec<HoleId> {
        let Some(target) = self.hole(id) else {
            return Vec::new();
        };
        let group = target.internal_net_group;
        self.layout
            .holes
            .iter()
            .filter(|h| h.internal_net_group == group)
            .map(|h| h.id)
            .collect()
    }
}
