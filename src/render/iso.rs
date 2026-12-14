use pixelcircuit::core::coord::GridPos;
use sdl2::rect::Rect;

#[derive(Debug, Clone)]
pub struct IsoCamera {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub base_tile_w: f32,
    pub base_tile_h: f32,
}

impl Default for IsoCamera {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.2,
            base_tile_w: 40.0,
            base_tile_h: 20.0,
        }
    }
}

impl IsoCamera {
    pub fn zoom_percent(&self) -> u32 {
        (self.zoom * 100.0).round() as u32
    }

    pub fn world_to_screen(&self, gx: f32, gy: f32, viewport: Rect) -> (i32, i32) {
        let cx = viewport.x() as f32 + viewport.width() as f32 * 0.5 + self.pan_x;
        let cy = viewport.y() as f32 + viewport.height() as f32 * 0.48 + self.pan_y;
        let half_w = self.base_tile_w * 0.5 * self.zoom;
        let half_h = self.base_tile_h * 0.5 * self.zoom;

        let sx = cx + (gx - gy) * half_w;
        let sy = cy + (gx + gy) * half_h;
        (sx.round() as i32, sy.round() as i32)
    }

    pub fn screen_to_world_f(&self, sx: i32, sy: i32, viewport: Rect) -> (f32, f32) {
        let cx = viewport.x() as f32 + viewport.width() as f32 * 0.5 + self.pan_x;
        let cy = viewport.y() as f32 + viewport.height() as f32 * 0.48 + self.pan_y;
        let half_w = (self.base_tile_w * 0.5 * self.zoom).max(1.0);
        let half_h = (self.base_tile_h * 0.5 * self.zoom).max(1.0);

        let dx = (sx as f32 - cx) / half_w;
        let dy = (sy as f32 - cy) / half_h;
        let gx = (dx + dy) * 0.5;
        let gy = (dy - dx) * 0.5;
        (gx, gy)
    }

    pub fn screen_to_grid(&self, sx: i32, sy: i32, viewport: Rect) -> GridPos {
        let (gx, gy) = self.screen_to_world_f(sx, sy, viewport);
        GridPos::new(gx.round() as i32, gy.round() as i32)
    }

    pub fn zoom_at(&mut self, wheel_y: i32, cursor_x: i32, cursor_y: i32, viewport: Rect) {
        if wheel_y == 0 {
            return;
        }
        let (wx, wy) = self.screen_to_world_f(cursor_x, cursor_y, viewport);
        let factor = if wheel_y > 0 { 1.12 } else { 1.0 / 1.12 };
        let new_zoom = (self.zoom * factor).clamp(0.40, 3.00);
        if (new_zoom - self.zoom).abs() < f32::EPSILON {
            return;
        }
        self.zoom = new_zoom;

        let (after_x, after_y) = self.world_to_screen(wx, wy, viewport);
        self.pan_x += (cursor_x - after_x) as f32;
        self.pan_y += (cursor_y - after_y) as f32;
    }

    pub fn reset(&mut self) {
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.zoom = 1.0;
    }
}
