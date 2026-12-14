use crate::core::coord::{CardinalDir, GridPos, GridRect, GridSize, Rotation};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PinId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinGeometry {
    pub id: PinId,
    pub name: &'static str,
    pub local_pos: GridPos,
    pub exit_dir: CardinalDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldPin {
    pub id: PinId,
    pub name: &'static str,
    pub pos: GridPos,
    pub exit_dir: CardinalDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalFootprint {
    pub size: GridSize,
    pub body_height_px: u16,
    pub pins: &'static [PinGeometry],
}

impl PhysicalFootprint {
    pub const fn rotated_size(&self, rotation: Rotation) -> GridSize {
        rotation.rotated_size(self.size)
    }

    pub const fn world_bounds(&self, origin: GridPos, rotation: Rotation) -> GridRect {
        let rsize = self.rotated_size(rotation);
        GridRect::new(
            origin.x,
            origin.y,
            origin.x + rsize.width - 1,
            origin.y + rsize.height - 1,
        )
    }

    pub fn world_pin_pos(
        &self,
        origin: GridPos,
        rotation: Rotation,
        pin_id: PinId,
    ) -> Option<GridPos> {
        self.pins.iter().find(|p| p.id == pin_id).map(|pin| {
            let rotated = rotation.rotate_local(pin.local_pos, self.size);
            origin.offset(rotated.x, rotated.y)
        })
    }

    pub fn world_pin_dir(&self, rotation: Rotation, pin_id: PinId) -> Option<CardinalDir> {
        self.pins
            .iter()
            .find(|p| p.id == pin_id)
            .map(|pin| pin.exit_dir.rotate(rotation))
    }

    pub fn world_pins(&self, origin: GridPos, rotation: Rotation) -> Vec<WorldPin> {
        self.world_pins_scaled(origin, rotation, 1.0)
    }

    pub fn scaled_pin_local(&self, local_pos: GridPos, scale: f32) -> GridPos {
        if (scale - 1.0).abs() < 1e-4 {
            return local_pos;
        }
        let s = scale.max(0.25);
        GridPos::new(
            (local_pos.x as f32 * s).round() as i32,
            (local_pos.y as f32 * s).round() as i32,
        )
    }

    pub fn scaled_size(&self, scale: f32) -> GridSize {
        if (scale - 1.0).abs() < 1e-4 {
            return self.size;
        }
        let s = scale.max(0.25);
        let mut max_x = ((self.size.width - 1).max(0) as f32 * s).round() as i32;
        let mut max_y = ((self.size.height - 1).max(0) as f32 * s).round() as i32;
        for pin in self.pins {
            let sp = self.scaled_pin_local(pin.local_pos, s);
            max_x = max_x.max(sp.x);
            max_y = max_y.max(sp.y);
        }
        GridSize::new((max_x + 1).max(1), (max_y + 1).max(1))
    }

    pub fn rotated_size_scaled(&self, rotation: Rotation, scale: f32) -> GridSize {
        rotation.rotated_size(self.scaled_size(scale))
    }

    pub fn world_bounds_scaled(&self, origin: GridPos, rotation: Rotation, scale: f32) -> GridRect {
        let rsize = self.rotated_size_scaled(rotation, scale);
        GridRect::new(
            origin.x,
            origin.y,
            origin.x + rsize.width - 1,
            origin.y + rsize.height - 1,
        )
    }

    pub fn world_pin_pos_scaled(
        &self,
        origin: GridPos,
        rotation: Rotation,
        scale: f32,
        pin_id: PinId,
    ) -> Option<GridPos> {
        let sz = self.scaled_size(scale);
        self.pins.iter().find(|p| p.id == pin_id).map(|pin| {
            let local = self.scaled_pin_local(pin.local_pos, scale);
            let rotated = rotation.rotate_local(local, sz);
            origin.offset(rotated.x, rotated.y)
        })
    }

    pub fn world_pins_scaled(
        &self,
        origin: GridPos,
        rotation: Rotation,
        scale: f32,
    ) -> Vec<WorldPin> {
        let sz = self.scaled_size(scale);
        self.pins
            .iter()
            .map(|pin| {
                let local = self.scaled_pin_local(pin.local_pos, scale);
                let rotated = rotation.rotate_local(local, sz);
                WorldPin {
                    id: pin.id,
                    name: pin.name,
                    pos: origin.offset(rotated.x, rotated.y),
                    exit_dir: pin.exit_dir.rotate(rotation),
                }
            })
            .collect()
    }
}

