use std::collections::{hash_map::Entry, HashMap};

use pixelcircuit::core::breadboard::{BreadboardKind, BreadboardLayout, RailPolarity};
use pixelcircuit::core::catalog::ComponentDef;
use pixelcircuit::core::coord::{GridPos, GridSize, Rotation};
use pixelcircuit::core::electrical::{ElectricalModelKind, GateKind, TransducerKind};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::sim::dc::ComponentDcReading;
use sdl2::pixels::PixelFormatEnum;
use sdl2::rect::Rect;
use sdl2::render::{Texture, TextureCreator, TextureQuery, WindowCanvas};
use sdl2::surface::Surface;
use sdl2::video::WindowContext;

use crate::render::iso::IsoCamera;

const SPRITE_HALF_W: i32 = 20;
const SPRITE_HALF_H: i32 = 10;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpriteKey {
    pub def_id: &'static str,
    pub rotation: Rotation,
    pub variant: u32,
    pub scale_q: u16,
    pub fault_state: u8,
}

pub struct CachedSprite<'tex> {
    pub texture: Texture<'tex>,
    pub width: u32,
    pub height: u32,
    pub anchor_x: i32,
    pub anchor_y: i32,
}

pub struct SpriteCache<'tex> {
    creator: &'tex TextureCreator<WindowContext>,
    sprites: HashMap<SpriteKey, CachedSprite<'tex>>,
}

impl<'tex> SpriteCache<'tex> {
    pub fn new(creator: &'tex TextureCreator<WindowContext>) -> Self {
        Self {
            creator,
            sprites: HashMap::with_capacity(96),
        }
    }

    pub fn draw_breadboard(
        &mut self,
        canvas: &mut WindowCanvas,
        kind: BreadboardKind,
        origin: GridPos,
        rotation: Rotation,
        viewport: Rect,
        camera: &IsoCamera,
        alpha: u8,
    ) -> Result<(), String> {
        let key = SpriteKey {
            def_id: kind.def_id(),
            rotation,
            variant: 0,
            scale_q: 100,
            fault_state: 0,
        };
        let sprite = match self.sprites.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let built = build_breadboard_sprite(self.creator, kind, rotation)?;
                entry.insert(built)
            }
        };
        sprite.texture.set_alpha_mod(alpha);
        blit_sprite_at(canvas, sprite, origin, viewport, camera)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_component(
        &mut self,
        canvas: &mut WindowCanvas,
        def: &ComponentDef,
        origin: GridPos,
        rotation: Rotation,
        size_scale: f32,
        variant: u32,
        fault_state: u8,
        viewport: Rect,
        camera: &IsoCamera,
        alpha: u8,
    ) -> Result<(), String> {
        let scale_q = ((size_scale * 100.0).round() as i32).clamp(25, 300) as u16;
        let key = SpriteKey {
            def_id: def.id,
            rotation,
            variant,
            scale_q,
            fault_state,
        };
        let sprite = match self.sprites.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let built = build_component_sprite(
                    self.creator,
                    def,
                    rotation,
                    size_scale,
                    variant,
                    fault_state,
                )?;
                entry.insert(built)
            }
        };
        sprite.texture.set_alpha_mod(alpha);
        blit_sprite_at(canvas, sprite, origin, viewport, camera)
    }

    /// Renders a scaled miniature isometric preview of any catalog part or breadboard inside `dst_rect`.
    pub fn draw_catalog_icon(
        &mut self,
        canvas: &mut WindowCanvas,
        def: &ComponentDef,
        dst_rect: Rect,
    ) -> Result<(), String> {
        let key = SpriteKey {
            def_id: def.id,
            rotation: Rotation::Deg0,
            variant: match def.electrical.model {
                ElectricalModelKind::Resistor => encode_resistor_bands(330.0),
                ElectricalModelKind::Led(_) => 3,
                ElectricalModelKind::Switch { .. } => 0,
                _ => 0,
            },
            scale_q: 100,
            fault_state: 0,
        };
        let sprite = match self.sprites.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let icon_variant = entry.key().variant;
                let built = match def.id {
                    "breadboard_400" => build_breadboard_sprite(
                        self.creator,
                        BreadboardKind::Board400,
                        Rotation::Deg0,
                    )?,
                    "breadboard_830" => build_breadboard_sprite(
                        self.creator,
                        BreadboardKind::Board830,
                        Rotation::Deg0,
                    )?,
                    _ => build_component_sprite(
                        self.creator,
                        def,
                        Rotation::Deg0,
                        1.0,
                        icon_variant,
                        0,
                    )?,
                };
                entry.insert(built)
            }
        };
        sprite.texture.set_alpha_mod(255);
        let pad = 2i32;
        let max_w = (dst_rect.width() as i32 - pad * 2).max(4) as f32;
        let max_h = (dst_rect.height() as i32 - pad * 2).max(4) as f32;
        let sw = sprite.width.max(1) as f32;
        let sh = sprite.height.max(1) as f32;
        let scale = (max_w / sw).min(max_h / sh).min(2.2);
        let draw_w = (sw * scale).round().max(4.0) as u32;
        let draw_h = (sh * scale).round().max(4.0) as u32;
        let dx = dst_rect.x() + (dst_rect.width() as i32 - draw_w as i32) / 2;
        let dy = dst_rect.y() + (dst_rect.height() as i32 - draw_h as i32) / 2;
        canvas.copy(&sprite.texture, None, Rect::new(dx, dy, draw_w, draw_h))
    }
}

pub fn component_sprite_variant(
    def: &ComponentDef,
    params: &[(&'static str, f64)],
    led_brightness: f32,
) -> u32 {
    component_sprite_variant_live(def, params, None, led_brightness, 0)
}

pub fn component_sprite_variant_live(
    def: &ComponentDef,
    params: &[(&'static str, f64)],
    reading: Option<&ComponentDcReading>,
    led_brightness_override: f32,
    frame: u64,
) -> u32 {
    let led_brightness = reading.map_or(led_brightness_override, |r| r.led_brightness);
    let over_current = reading.is_some_and(|r| r.over_current_limit);
    let current_limited = reading.is_some_and(|r| r.current_limited);
    let logic_high = reading.is_some_and(|r| r.logic_high);
    let motor_speed = reading.map_or(0.0, |r| r.motor_speed);
    let motor_rpm = reading.map_or(0.0, |r| r.motor_rpm);

    match def.electrical.model {
        ElectricalModelKind::Resistor => {
            let r = params
                .iter()
                .find(|(k, _)| *k == "resistance")
                .map(|(_, v)| *v)
                .unwrap_or(330.0);
            let base = encode_resistor_bands(r);
            base | (u32::from(over_current) << 12)
        }
        ElectricalModelKind::Switch { .. } => {
            let closed = params
                .iter()
                .find(|(k, _)| *k == "closed")
                .map(|(_, v)| *v >= 0.5)
                .unwrap_or(false);
            u32::from(closed)
        }
        ElectricalModelKind::SpdtSwitch => {
            let pos = params
                .iter()
                .find(|(k, _)| *k == "position")
                .map(|(_, v)| *v >= 0.5)
                .unwrap_or(false);
            u32::from(pos)
        }
        ElectricalModelKind::DipSwitch4 => {
            let mut mask = 0u32;
            for (idx, k) in ["sw1", "sw2", "sw3", "sw4"].iter().enumerate() {
                let on = params
                    .iter()
                    .find(|(pk, _)| pk == k)
                    .map(|(_, v)| *v >= 0.5)
                    .unwrap_or(false);
                if on {
                    mask |= 1 << idx;
                }
            }
            mask
        }
        ElectricalModelKind::Led(_) => {
            if led_brightness <= 0.02 {
                0
            } else if led_brightness < 0.25 {
                1
            } else if led_brightness < 0.55 {
                2
            } else if led_brightness < 0.85 {
                3
            } else if led_brightness < 1.15 {
                4
            } else {
                5
            }
        }
        ElectricalModelKind::BenchPowerSupply => {
            let enabled = params
                .iter()
                .find(|(k, _)| *k == "enabled")
                .map(|(_, v)| *v >= 0.5)
                .unwrap_or(true);
            if !enabled {
                0
            } else if current_limited {
                2
            } else {
                1
            }
        }
        ElectricalModelKind::DcMotor => {
            let effective_rpm = if motor_rpm.abs() >= 1.0 {
                motor_rpm
            } else {
                (motor_speed as f64) * 6000.0
            };
            if effective_rpm.abs() < 1.0 || motor_speed.abs() <= 0.01 {
                0
            } else {
                let step_div = (18_000.0 / effective_rpm.abs().max(150.0))
                    .round()
                    .clamp(1.0, 24.0) as u64;
                let phase = ((frame / step_div) % 8) as u32;
                let dir_phase = if effective_rpm >= 0.0 {
                    phase
                } else {
                    (8 - phase) % 8
                };
                1 + dir_phase
            }
        }
        ElectricalModelKind::VoltageRegulator(_) | ElectricalModelKind::SwitchingRegulator(_) => {
            if let Some(rs) = reading.and_then(|r| r.reg_status) {
                if rs.thermal_shutdown {
                    3
                } else if rs.current_limited || !rs.out_cap_stable || rs.in_dropout {
                    2
                } else if logic_high {
                    1
                } else {
                    0
                }
            } else {
                0
            }
        }
        ElectricalModelKind::ArduinoUnoR3 => {
            let power_on = reading
                .is_some_and(|r| r.voltage_drop >= 1.8 && r.power_watts > 1e-4);
            let l_led_on = reading.is_some_and(|r| r.logic_high || r.led_brightness > 0.2);
            u32::from(power_on) | (u32::from(l_led_on) << 1)
        }
        ElectricalModelKind::Voltmeter
        | ElectricalModelKind::Ammeter
        | ElectricalModelKind::Multimeter
        | ElectricalModelKind::OscilloscopeProbe
        | ElectricalModelKind::DcVoltageSource
        | ElectricalModelKind::AcVoltageSource
        | ElectricalModelKind::Timer555
        | ElectricalModelKind::OpAmp
        | ElectricalModelKind::DigitalGate(_)
        | ElectricalModelKind::Transformer => u32::from(logic_high),
        _ => 0,
    }
}

pub fn is_positive_leg_pin(model: ElectricalModelKind, pin_id: PinId) -> bool {
    pixelcircuit::core::electrical::is_positive_terminal(model, pin_id)
}

fn encode_resistor_bands(ohms: f64) -> u32 {
    let val = ohms.clamp(0.1, 99_000_000.0);
    let exp = val.log10().floor() as i32;
    let scaled = (val / 10f64.powi(exp - 1)).round() as u32;
    let d1 = (scaled / 10).min(9);
    let d2 = (scaled % 10).min(9);
    let mult = (exp - 1).clamp(-1, 7) + 1;
    (d1 << 8) | (d2 << 4) | (mult as u32)
}

fn band_color(digit: u32) -> [u8; 4] {
    match digit {
        0 => [24, 24, 28, 255],
        1 => [124, 72, 38, 255],
        2 => [216, 48, 44, 255],
        3 => [238, 128, 32, 255],
        4 => [242, 206, 46, 255],
        5 => [42, 168, 76, 255],
        6 => [48, 112, 224, 255],
        7 => [156, 78, 208, 255],
        8 => [136, 144, 156, 255],
        9 => [240, 242, 246, 255],
        _ => [212, 172, 68, 255],
    }
}

fn blit_sprite_at(
    canvas: &mut WindowCanvas,
    sprite: &CachedSprite<'_>,
    origin: GridPos,
    viewport: Rect,
    camera: &IsoCamera,
) -> Result<(), String> {
    let (sx, sy) = camera.world_to_screen(origin.x as f32, origin.y as f32, viewport);
    let scale = (camera.base_tile_w * camera.zoom) / (SPRITE_HALF_W as f32 * 2.0);
    let dst_x = sx - (sprite.anchor_x as f32 * scale).round() as i32;
    let dst_y = sy - (sprite.anchor_y as f32 * scale).round() as i32;
    let dst_w = (sprite.width as f32 * scale).round().max(1.0) as u32;
    let dst_h = (sprite.height as f32 * scale).round().max(1.0) as u32;
    canvas.copy(&sprite.texture, None, Rect::new(dst_x, dst_y, dst_w, dst_h))
}

struct PixelBuffer {
    w: usize,
    h: usize,
    anchor_x: i32,
    anchor_y: i32,
    iso_sx: f32,
    iso_sy: f32,
    iso_sz: f32,
    data: Vec<u8>,
}

impl PixelBuffer {
    fn new(w: usize, h: usize, anchor_x: i32, anchor_y: i32) -> Self {
        Self {
            w,
            h,
            anchor_x,
            anchor_y,
            iso_sx: 1.0,
            iso_sy: 1.0,
            iso_sz: 1.0,
            data: vec![0; w * h * 4],
        }
    }

    fn set_component_scale(&mut self, rotation: Rotation, sx: f32, sy: f32, sz: f32) {
        let (rx, ry) = match rotation {
            Rotation::Deg0 | Rotation::Deg180 => (sx, sy),
            Rotation::Deg90 | Rotation::Deg270 => (sy, sx),
        };
        self.iso_sx = rx;
        self.iso_sy = ry;
        self.iso_sz = sz;
    }

    fn apply_overload_tint(&mut self) {
        for chunk in self.data.chunks_exact_mut(4) {
            if chunk[3] > 20 {
                chunk[0] = chunk[0].saturating_add(58);
                chunk[1] = chunk[1].saturating_sub(14);
                chunk[2] = chunk[2].saturating_sub(28);
            }
        }
    }

    fn apply_damaged_scorch(&mut self) {
        let w = self.w;
        let h = self.h;
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) * 4;
                if self.data[idx + 3] > 20 {
                    let avg = (self.data[idx] as u16 + self.data[idx + 1] as u16 + self.data[idx + 2] as u16) / 3;
                    let charred = (avg / 3).min(72) as u8;
                    self.data[idx] = charred.saturating_add(10);
                    self.data[idx + 1] = charred;
                    self.data[idx + 2] = charred;
                    // Diagonal crack lines across charred surface
                    if ((x + y) % 9 == 0) || ((x as i32 - y as i32).rem_euclid(11) == 0) {
                        self.data[idx] = 24;
                        self.data[idx + 1] = 14;
                        self.data[idx + 2] = 14;
                    }
                }
            }
        }
        let cx = self.anchor_x;
        let cy = self.anchor_y - 8;
        self.fill_circle(cx, cy, 3, [239, 68, 68, 240]);
    }

    #[inline]
    fn iso(&self, gx: f32, gy: f32, gz: f32) -> (i32, i32) {
        let sx = gx * self.iso_sx;
        let sy = gy * self.iso_sy;
        let sz = gz * self.iso_sz;
        let px = self.anchor_x + ((sx - sy) * SPRITE_HALF_W as f32).round() as i32;
        let py = self.anchor_y + ((sx + sy) * SPRITE_HALF_H as f32).round() as i32 - sz.round() as i32;
        (px, py)
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || rgba[3] == 0 {
            return;
        }
        let idx = ((y as usize) * self.w + (x as usize)) * 4;
        let a = rgba[3] as f32 / 255.0;
        let inv = 1.0 - a;
        let dst_a = self.data[idx + 3] as f32 / 255.0;
        if rgba[3] == 255 || dst_a == 0.0 {
            self.data[idx] = rgba[0];
            self.data[idx + 1] = rgba[1];
            self.data[idx + 2] = rgba[2];
            self.data[idx + 3] = rgba[3];
        } else {
            let out_a = a + dst_a * inv;
            self.data[idx] = ((rgba[0] as f32 * a + self.data[idx] as f32 * dst_a * inv) / out_a)
                .clamp(0.0, 255.0) as u8;
            self.data[idx + 1] = ((rgba[1] as f32 * a + self.data[idx + 1] as f32 * dst_a * inv) / out_a)
                .clamp(0.0, 255.0) as u8;
            self.data[idx + 2] = ((rgba[2] as f32 * a + self.data[idx + 2] as f32 * dst_a * inv) / out_a)
                .clamp(0.0, 255.0) as u8;
            self.data[idx + 3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
        }
    }

    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.blend_px(x, y, rgba);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn thick_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
        self.line(x0, y0, x1, y1, rgba);
        self.line(x0 + 1, y0, x1 + 1, y1, rgba);
        self.line(x0, y0 + 1, x1, y1 + 1, rgba);
    }

    fn fill_quad(&mut self, p0: (i32, i32), p1: (i32, i32), p2: (i32, i32), p3: (i32, i32), rgba: [u8; 4]) {
        let pts = [p0, p1, p2, p3];
        let min_y = pts.iter().map(|p| p.1).min().unwrap_or(0).max(0);
        let max_y = pts.iter().map(|p| p.1).max().unwrap_or(0).min(self.h as i32 - 1);
        for y in min_y..=max_y {
            let mut xs = [0i32; 4];
            let mut count = 0usize;
            for i in 0..4 {
                let a = pts[i];
                let b = pts[(i + 1) % 4];
                if (a.1 <= y && b.1 > y) || (b.1 <= y && a.1 > y) {
                    let t = (y - a.1) as f32 / (b.1 - a.1) as f32;
                    xs[count] = (a.0 as f32 + t * (b.0 - a.0) as f32).round() as i32;
                    count += 1;
                }
            }
            if count >= 2 {
                xs[..count].sort_unstable();
                for x in xs[0]..=xs[count - 1] {
                    self.blend_px(x, y, rgba);
                }
            }
        }
    }

    fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, rgba: [u8; 4]) {
        let r2 = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    self.blend_px(cx + dx, cy + dy, rgba);
                }
            }
        }
    }

    fn fill_iso_ellipse(
        &mut self,
        cx: i32,
        cy: i32,
        rx: i32,
        ry: i32,
        rgba: [u8; 4],
        rim: Option<[u8; 4]>,
    ) {
        let rx_f = rx.max(1) as f32;
        let ry_f = ry.max(1) as f32;
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                let d2 = (dx as f32 / rx_f).powi(2) + (dy as f32 / ry_f).powi(2);
                if d2 <= 1.0 {
                    if let Some(rim_col) = rim {
                        if d2 >= 0.72 {
                            self.blend_px(cx + dx, cy + dy, rim_col);
                            continue;
                        }
                    }
                    self.blend_px(cx + dx, cy + dy, rgba);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_shaded_cylinder(
        &mut self,
        cx: i32,
        cy_bot: i32,
        cy_top: i32,
        rx: i32,
        ry: i32,
        base_rgb: [u8; 3],
        spec_boost: f32,
        outline: [u8; 4],
    ) {
        let rx_i = rx.max(1);
        let ry_f = ry.max(1) as f32;
        let col_arc = |dx: i32| -> i32 {
            let nx = (dx as f32 / rx_i as f32).clamp(-1.0, 1.0);
            ((1.0 - nx * nx).max(0.0).sqrt() * ry_f).round() as i32
        };

        for dx in -rx_i..=rx_i {
            let nx = dx as f32 / rx_i as f32;
            let arc = col_arc(dx);
            let arc_l = if dx > -rx_i { col_arc(dx - 1) } else { 0 };
            let arc_r = if dx < rx_i { col_arc(dx + 1) } else { 0 };
            let min_neighbor_arc = arc_l.min(arc_r);

            let diff = (0.68 - 0.34 * nx).clamp(0.28, 1.04);
            let spec = (-((nx + 0.40) / 0.20).powi(2)).exp() * spec_boost;
            let rim = (-((nx - 0.80) / 0.16).powi(2)).exp() * 0.14;
            let shade = [
                ((base_rgb[0] as f32 * (diff + rim)) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                ((base_rgb[1] as f32 * (diff + rim)) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                ((base_rgb[2] as f32 * (diff + rim)) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                255,
            ];

            let y0 = cy_top + arc;
            let y1 = cy_bot + arc;
            for y in y0..=y1 {
                let is_side = dx == -rx_i || dx == rx_i;
                let is_bottom_rim = y >= cy_bot + min_neighbor_arc.min(arc) && y >= cy_bot + arc - 1;
                let rgba = if is_side || is_bottom_rim {
                    outline
                } else {
                    shade
                };
                self.blend_px(cx + dx, y, rgba);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn iso_box(
        &mut self,
        gx0: f32,
        gy0: f32,
        gx1: f32,
        gy1: f32,
        gz0: f32,
        gz1: f32,
        top: [u8; 4],
        left: [u8; 4],
        right: [u8; 4],
        outline: [u8; 4],
    ) {
        let bt = self.iso(gx0, gy0, gz0);
        let br = self.iso(gx1, gy0, gz0);
        let bb = self.iso(gx1, gy1, gz0);
        let bl = self.iso(gx0, gy1, gz0);

        let tt = self.iso(gx0, gy0, gz1);
        let tr = self.iso(gx1, gy0, gz1);
        let tb = self.iso(gx1, gy1, gz1);
        let tl = self.iso(gx0, gy1, gz1);

        if gz0 <= 1.0 {
            self.fill_quad(
                (bt.0 + 2, bt.1 + 2),
                (br.0 + 3, br.1 + 3),
                (bb.0 + 3, bb.1 + 3),
                (bl.0 + 2, bl.1 + 2),
                [0, 0, 0, 95],
            );
        }

        self.fill_quad(tl, tb, bb, bl, left);
        self.fill_quad(tb, tr, br, bb, right);
        self.fill_quad(tt, tr, tb, tl, top);

        let highlight = [
            top[0].saturating_add(28),
            top[1].saturating_add(28),
            top[2].saturating_add(28),
            220,
        ];
        self.line(tt.0, tt.1, tr.0, tr.1, outline);
        self.line(tr.0, tr.1, tb.0, tb.1, highlight);
        self.line(tb.0, tb.1, tl.0, tl.1, highlight);
        self.line(tl.0, tl.1, tt.0, tt.1, outline);
        self.line(tl.0, tl.1, bl.0, bl.1, outline);
        self.line(tb.0, tb.1, bb.0, bb.1, outline);
        self.line(tr.0, tr.1, br.0, br.1, outline);
        self.line(bl.0, bl.1, bb.0, bb.1, outline);
        self.line(bb.0, bb.1, br.0, br.1, outline);
    }

    fn draw_pin_lead(
        &mut self,
        gx: f32,
        gy: f32,
        top_x: f32,
        top_y: f32,
        top_z: f32,
        positive_tip: bool,
    ) {
        let p_pad = self.iso(gx, gy, 0.0);
        let p_knee = self.iso(gx, gy, top_z);
        let p_body = self.iso(top_x, top_y, top_z);

        // Entire metal shaft remains metallic steel-colored.
        self.thick_line(p_pad.0, p_pad.1, p_knee.0, p_knee.1, [160, 174, 192, 255]);
        self.line(p_pad.0, p_pad.1, p_knee.0, p_knee.1, [224, 232, 242, 255]);
        self.thick_line(p_knee.0, p_knee.1, p_body.0, p_body.1, [160, 174, 192, 255]);
        self.line(p_knee.0, p_knee.1, p_body.0, p_body.1, [224, 232, 242, 255]);

        if positive_tip {
            // Only the final ~2-3px tip at the bottom end of the positive metal leg is painted red.
            let dx = p_knee.0 - p_pad.0;
            let dy = p_knee.1 - p_pad.1;
            let len = ((dx * dx + dy * dy) as f32).sqrt().max(1.0);
            let tip_px = (len * 0.28).clamp(2.0, 3.0);
            let tip_x = p_pad.0 + ((dx as f32 / len) * tip_px).round() as i32;
            let tip_y = p_pad.1 + ((dy as f32 / len) * tip_px).round() as i32;
            self.fill_circle(p_pad.0, p_pad.1, 2, [196, 36, 36, 255]);
            self.thick_line(p_pad.0, p_pad.1, tip_x, tip_y, [226, 44, 44, 255]);
            self.line(p_pad.0, p_pad.1, tip_x, tip_y, [242, 72, 72, 255]);
        } else {
            self.fill_circle(p_pad.0, p_pad.1, 3, [96, 108, 126, 230]);
            self.fill_circle(p_pad.0, p_pad.1, 2, [212, 222, 235, 255]);
        }
    }

    fn into_sprite(self, creator: &TextureCreator<WindowContext>) -> Result<CachedSprite<'_>, String> {
        let mut surface = Surface::new(self.w as u32, self.h as u32, PixelFormatEnum::RGBA32)
            .map_err(|e| e.to_string())?;
        let pitch = surface.pitch() as usize;
        let row_bytes = self.w * 4;
        surface.with_lock_mut(|dst| {
            for y in 0..self.h {
                let src_off = y * row_bytes;
                let dst_off = y * pitch;
                dst[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&self.data[src_off..src_off + row_bytes]);
            }
        });
        let texture = creator
            .create_texture_from_surface(&surface)
            .map_err(|e| e.to_string())?;
        let TextureQuery { width, height, .. } = texture.query();
        Ok(CachedSprite {
            texture,
            width,
            height,
            anchor_x: self.anchor_x,
            anchor_y: self.anchor_y,
        })
    }
}

fn allocate_iso_canvas(size: GridSize, rotation: Rotation, max_height_px: i32, pad: i32) -> PixelBuffer {
    let rsize = rotation.rotated_size(size);
    let w_f = rsize.width as f32;
    let h_f = rsize.height as f32;
    let min_x = (-h_f) * SPRITE_HALF_W as f32;
    let max_x = w_f * SPRITE_HALF_W as f32;
    let min_y = -(max_height_px as f32);
    let max_y = (w_f + h_f) * SPRITE_HALF_H as f32;

    let width = ((max_x - min_x).ceil() as usize) + (pad as usize) * 2;
    let height = ((max_y - min_y).ceil() as usize) + (pad as usize) * 2;
    let anchor_x = (-min_x).ceil() as i32 + pad;
    let anchor_y = (-min_y).ceil() as i32 + pad;
    PixelBuffer::new(width.max(32), height.max(32), anchor_x, anchor_y)
}

#[inline]
fn rot_f(gx: f32, gy: f32, size: GridSize, rotation: Rotation) -> (f32, f32) {
    let w = (size.width - 1) as f32;
    let h = (size.height - 1) as f32;
    match rotation {
        Rotation::Deg0 => (gx, gy),
        Rotation::Deg90 => (h - gy, gx),
        Rotation::Deg180 => (w - gx, h - gy),
        Rotation::Deg270 => (gy, w - gx),
    }
}

#[allow(clippy::too_many_arguments)]
fn rot_box(
    pb: &mut PixelBuffer,
    size: GridSize,
    rotation: Rotation,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    z0: f32,
    z1: f32,
    top: [u8; 4],
    left: [u8; 4],
    right: [u8; 4],
    outline: [u8; 4],
) {
    let (ax, ay) = rot_f(x0, y0, size, rotation);
    let (bx, by) = rot_f(x1, y1, size, rotation);
    pb.iso_box(
        ax.min(bx),
        ay.min(by),
        ax.max(bx),
        ay.max(by),
        z0,
        z1,
        top,
        left,
        right,
        outline,
    );
}

fn build_breadboard_sprite<'tex>(
    creator: &'tex TextureCreator<WindowContext>,
    kind: BreadboardKind,
    rotation: Rotation,
) -> Result<CachedSprite<'tex>, String> {
    let size = kind.grid_size();
    let mut pb = allocate_iso_canvas(size, rotation, 24, 18);

    rot_box(
        &mut pb,
        size,
        rotation,
        -0.45,
        -0.45,
        size.width as f32 - 0.55,
        size.height as f32 - 0.55,
        0.0,
        9.0,
        [234, 230, 220, 255],
        [192, 187, 176, 255],
        [164, 159, 148, 255],
        [72, 76, 86, 255],
    );

    rot_box(
        &mut pb,
        size,
        rotation,
        0.6,
        8.6,
        size.width as f32 - 1.6,
        10.4,
        7.5,
        9.1,
        [188, 183, 173, 255],
        [150, 145, 136, 255],
        [135, 130, 122, 255],
        [130, 126, 118, 255],
    );

    let draw_rail_stripe = |pb: &mut PixelBuffer, x_start: f32, x_end: f32, y_line: f32, col: [u8; 4]| {
        let (ax, ay) = rot_f(x_start, y_line, size, rotation);
        let (bx, by) = rot_f(x_end, y_line, size, rotation);
        let p0 = pb.iso(ax, ay, 9.5);
        let p1 = pb.iso(bx, by, 9.5);
        pb.thick_line(p0.0, p0.1, p1.0, p1.1, col);
    };

    let x_end = size.width as f32 - 2.0;
    let red_line = [214, 62, 62, 220];
    let blue_line = [54, 124, 224, 220];
    if kind.has_split_rails() {
        draw_rail_stripe(&mut pb, 1.5, 30.8, 0.4, red_line);
        draw_rail_stripe(&mut pb, 34.4, x_end, 0.4, red_line);
        draw_rail_stripe(&mut pb, 1.5, 30.8, 2.55, blue_line);
        draw_rail_stripe(&mut pb, 34.4, x_end, 2.55, blue_line);

        draw_rail_stripe(&mut pb, 1.5, 30.8, 16.4, red_line);
        draw_rail_stripe(&mut pb, 34.4, x_end, 16.4, red_line);
        draw_rail_stripe(&mut pb, 1.5, 30.8, 18.55, blue_line);
        draw_rail_stripe(&mut pb, 34.4, x_end, 18.55, blue_line);
    } else {
        draw_rail_stripe(&mut pb, 1.5, x_end, 0.4, red_line);
        draw_rail_stripe(&mut pb, 1.5, x_end, 2.55, blue_line);
        draw_rail_stripe(&mut pb, 1.5, x_end, 16.4, red_line);
        draw_rail_stripe(&mut pb, 1.5, x_end, 18.55, blue_line);
    }

    let layout = BreadboardLayout::build(kind);
    for hole in &layout.holes {
        let lp = rotation.rotate_local(hole.local_pos, size);
        let (hx, hy) = pb.iso(lp.x as f32, lp.y as f32, 9.2);

        pb.fill_quad(
            (hx, hy - 3),
            (hx + 5, hy),
            (hx, hy + 3),
            (hx - 5, hy),
            [142, 138, 130, 255],
        );
        pb.fill_quad(
            (hx, hy - 2),
            (hx + 3, hy),
            (hx, hy + 2),
            (hx - 3, hy),
            [26, 29, 36, 255],
        );
        let contact_col = match hole.rail_polarity {
            Some(RailPolarity::Positive) => [170, 120, 120, 220],
            Some(RailPolarity::Negative) => [115, 138, 175, 220],
            None => [120, 128, 140, 200],
        };
        pb.blend_px(hx, hy, contact_col);
    }

    pb.into_sprite(creator)
}

fn build_component_sprite<'tex>(
    creator: &'tex TextureCreator<WindowContext>,
    def: &ComponentDef,
    rotation: Rotation,
    size_scale: f32,
    variant: u32,
    fault_state: u8,
) -> Result<CachedSprite<'tex>, String> {
    let base_size = def.footprint.size;
    let scaled_size = def.footprint.scaled_size(size_scale);
    let sx = if base_size.width > 1 {
        (scaled_size.width - 1) as f32 / (base_size.width - 1) as f32
    } else {
        1.0
    };
    let sy = if base_size.height > 1 {
        (scaled_size.height - 1) as f32 / (base_size.height - 1) as f32
    } else {
        size_scale.clamp(0.70, 1.65)
    };
    let sz = size_scale.clamp(0.75, 1.65);

    let max_h = match def.electrical.model {
        ElectricalModelKind::BenchPowerSupply => 64,
        ElectricalModelKind::DcMotor => (56.0 * sz).ceil() as i32,
        _ => (46.0 * sz).ceil() as i32,
    };
    let mut pb = allocate_iso_canvas(scaled_size, rotation, max_h, 16);

    // Draw tinned leads anchored at exact scaled & rotated terminal positions.
    if !matches!(def.electrical.model, ElectricalModelKind::BenchPowerSupply) {
        for pin in def.footprint.pins {
            let local_p = def.footprint.scaled_pin_local(pin.local_pos, size_scale);
            let rp = rotation.rotate_local(local_p, scaled_size);
            let (cx, cy) = rot_f(
                (scaled_size.width as f32 - 1.0) * 0.5,
                (scaled_size.height as f32 - 1.0) * 0.5,
                scaled_size,
                rotation,
            );
            let dx = (cx - rp.x as f32).clamp(-0.6, 0.6);
            let dy = (cy - rp.y as f32).clamp(-0.6, 0.6);
            let lead_z = match def.electrical.model {
                ElectricalModelKind::GroundRef => 2.5,
                ElectricalModelKind::Led(_) => 4.2 * sz,
                ElectricalModelKind::DcMotor => 4.6 * sz,
                ElectricalModelKind::Resistor
                | ElectricalModelKind::Diode
                | ElectricalModelKind::SchottkyDiode
                | ElectricalModelKind::ZenerDiode => 6.8 * sz,
                ElectricalModelKind::Capacitor { polarized: false }
                | ElectricalModelKind::SensorActuator(_) => 5.5 * sz,
                ElectricalModelKind::Switch { momentary: true }
                | ElectricalModelKind::DigitalGate(GateKind::Not)
                | ElectricalModelKind::Capacitor { polarized: true } => 4.5 * sz,
                ElectricalModelKind::VoltageRegulator(_)
                | ElectricalModelKind::SwitchingRegulator(_) => 5.5 * sz,
                _ => 6.0 * sz,
            };
            let pos_tip = is_positive_leg_pin(def.electrical.model, pin.id);
            pb.draw_pin_lead(
                rp.x as f32,
                rp.y as f32,
                rp.x as f32 + dx,
                rp.y as f32 + dy,
                lead_z,
                pos_tip,
            );
        }
    }

    let size = base_size;
    pb.set_component_scale(rotation, sx, sy, sz);

    match def.electrical.model {
        ElectricalModelKind::BenchPowerSupply => {
            // Laboratory Bench PSU chassis (5x3): brushed dark steel housing + sloped front bezel
            let is_on = variant >= 1;
            let is_cc = variant == 2;
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.25,
                -0.30,
                3.72,
                2.30,
                0.0,
                30.0,
                [64, 74, 92, 255],
                [42, 50, 64, 255],
                [30, 36, 48, 255],
                [14, 18, 26, 255],
            );
            // Front instrumentation deck bezel
            rot_box(
                &mut pb,
                size,
                rotation,
                0.05,
                -0.12,
                3.48,
                2.12,
                30.0,
                33.0,
                [36, 42, 54, 255],
                [26, 32, 42, 255],
                [22, 26, 34, 255],
                [16, 20, 28, 255],
            );
            // Dual-line V/I LCD display panel
            let lcd_top = if !is_on {
                [18, 24, 30, 255]
            } else if is_cc {
                [56, 36, 14, 255]
            } else {
                [14, 48, 66, 255]
            };
            let lcd_border = if !is_on {
                [44, 52, 66, 255]
            } else if is_cc {
                [245, 158, 11, 255]
            } else {
                [34, 211, 238, 255]
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.35,
                0.15,
                2.15,
                1.45,
                33.0,
                35.0,
                lcd_top,
                [20, 26, 34, 255],
                [16, 20, 28, 255],
                lcd_border,
            );
            if is_on {
                // Bright 7-segment simulated digit bars inside LCD
                let seg_col = if is_cc {
                    [251, 191, 36, 255]
                } else {
                    [103, 232, 249, 255]
                };
                for row_y in [0.52_f32, 1.02_f32] {
                    let (ax, ay) = rot_f(0.55, row_y, size, rotation);
                    let (bx, by) = rot_f(1.85, row_y, size, rotation);
                    let p0 = pb.iso(ax, ay, 35.5);
                    let p1 = pb.iso(bx, by, 35.5);
                    pb.thick_line(p0.0, p0.1, p1.0, p1.1, seg_col);
                }
            }
            // Rotary V & I control knobs
            for ky in [0.35_f32, 1.35_f32] {
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    2.45,
                    ky,
                    3.15,
                    ky + 0.55,
                    33.0,
                    39.5,
                    [172, 182, 198, 255],
                    [116, 126, 144, 255],
                    [92, 102, 118, 255],
                    [24, 28, 36, 255],
                );
            }
            // Power switch & CV/CC status LED
            let led_col = if !is_on {
                [72, 82, 96, 255]
            } else if is_cc {
                [239, 68, 68, 255]
            } else {
                [34, 197, 94, 255]
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.40,
                1.65,
                1.10,
                1.98,
                33.0,
                36.0,
                led_col,
                [34, 40, 50, 255],
                [26, 30, 40, 255],
                [14, 16, 22, 255],
            );
            // Physical Banana Binding Posts at exact rotated terminal pins:
            // Pin 2 = (+) Red at local (4,0), Pin 1 = (-) Black at local (4,2)
            for pin in def.footprint.pins {
                let is_pos = pin.id.0 == 2;
                let lx = pin.local_pos.x as f32;
                let ly = pin.local_pos.y as f32;
                let (rp_x, rp_y) = rot_f(lx, ly, size, rotation);
                let (cx, cy) = rot_f(3.65, ly, size, rotation);
                let p_pad = pb.iso(rp_x, rp_y, 0.0);
                let p_post = pb.iso(rp_x, rp_y, 7.0);
                let p_chassis = pb.iso(cx, cy, 7.0);
                pb.thick_line(p_pad.0, p_pad.1, p_post.0, p_post.1, [202, 212, 226, 255]);
                pb.thick_line(p_post.0, p_post.1, p_chassis.0, p_chassis.1, [164, 174, 192, 255]);
                if is_pos {
                    let dx = p_post.0 - p_pad.0;
                    let dy = p_post.1 - p_pad.1;
                    let len = ((dx * dx + dy * dy) as f32).sqrt().max(1.0);
                    let tip_px = (len * 0.30).clamp(2.0, 3.0);
                    let tip_x = p_pad.0 + ((dx as f32 / len) * tip_px).round() as i32;
                    let tip_y = p_pad.1 + ((dy as f32 / len) * tip_px).round() as i32;
                    pb.fill_circle(p_pad.0, p_pad.1, 2, [196, 36, 36, 255]);
                    pb.thick_line(p_pad.0, p_pad.1, tip_x, tip_y, [232, 52, 52, 255]);
                } else {
                    pb.fill_circle(p_pad.0, p_pad.1, 4, [72, 82, 98, 240]);
                    pb.fill_circle(p_pad.0, p_pad.1, 2, [218, 226, 238, 255]);
                }
                let (top_c, left_c, right_c) = if is_pos {
                    ([232, 62, 62, 255], [184, 42, 42, 255], [148, 32, 32, 255])
                } else {
                    ([46, 52, 62, 255], [30, 34, 42, 255], [22, 26, 32, 255])
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    lx - 0.25,
                    ly - 0.25,
                    lx + 0.25,
                    ly + 0.25,
                    6.0,
                    14.0,
                    top_c,
                    left_c,
                    right_c,
                    [16, 18, 24, 255],
                );
            }
        }
        ElectricalModelKind::Resistor => {
            let overloaded = ((variant >> 12) & 1) == 1;
            let body_top = if overloaded {
                [245, 138, 92, 255]
            } else {
                [218, 192, 146, 255]
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.42,
                -0.15,
                1.58,
                0.15,
                5.0,
                9.2,
                body_top,
                [182, 154, 112, 255],
                [152, 126, 88, 255],
                if overloaded {
                    [239, 68, 68, 255]
                } else {
                    [56, 48, 36, 255]
                },
            );
            let d1 = (variant >> 8) & 0xF;
            let d2 = (variant >> 4) & 0xF;
            let mult = variant & 0xF;
            let bands = [
                (0.56, band_color(d1)),
                (0.78, band_color(d2)),
                (1.00, band_color(mult)),
                (1.36, [212, 172, 68, 255]),
            ];
            for (bx, col) in bands {
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    bx,
                    -0.17,
                    bx + 0.09,
                    0.17,
                    5.0,
                    9.6,
                    col,
                    col,
                    col,
                    [40, 34, 28, 200],
                );
            }
            if overloaded {
                let (cx, cy) = rot_f(1.0, 0.0, size, rotation);
                let (px, py) = pb.iso(cx, cy, 8.0);
                for dy in -6..=6 {
                    for dx in -6..=6 {
                        if dx * dx + dy * dy <= 36 {
                            pb.blend_px(px + dx, py + dy, [249, 115, 22, 60]);
                        }
                    }
                }
            }
        }
        ElectricalModelKind::Battery => {
            rot_box(
                &mut pb,
                size,
                rotation,
                0.18,
                -0.48,
                1.82,
                0.48,
                4.0,
                23.5,
                [48, 54, 64, 255],
                [34, 38, 46, 255],
                [26, 30, 36, 255],
                [14, 16, 22, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                1.20,
                -0.48,
                1.82,
                0.48,
                15.5,
                23.8,
                [212, 146, 56, 255],
                [172, 112, 38, 255],
                [142, 92, 30, 255],
                [60, 42, 18, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                1.36,
                -0.24,
                1.64,
                -0.04,
                23.8,
                27.5,
                [215, 222, 232, 255],
                [160, 170, 184, 255],
                [130, 140, 155, 255],
                [48, 54, 66, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                1.36,
                0.04,
                1.64,
                0.24,
                23.8,
                27.5,
                [215, 222, 232, 255],
                [160, 170, 184, 255],
                [130, 140, 155, 255],
                [48, 54, 66, 255],
            );
        }
        ElectricalModelKind::DcVoltageSource | ElectricalModelKind::AcVoltageSource => {
            let active = variant >= 1;
            if def.id == "usb_5v_source" {
                // USB 5V VBUS adapter housing + silver connector collar + cyan/green USB emblem
                let accent = if active {
                    [34, 197, 94, 255]
                } else {
                    [34, 178, 196, 255]
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.35,
                    -0.40,
                    1.75,
                    0.40,
                    4.0,
                    18.5,
                    [44, 52, 66, 255],
                    [30, 36, 46, 255],
                    [22, 27, 36, 255],
                    [12, 15, 22, 255],
                );
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.12,
                    -0.30,
                    0.42,
                    0.30,
                    5.5,
                    15.5,
                    [198, 208, 222, 255],
                    [154, 164, 178, 255],
                    [126, 136, 150, 255],
                    [38, 44, 54, 255],
                );
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.64,
                    -0.22,
                    1.50,
                    0.22,
                    18.5,
                    20.2,
                    accent,
                    accent,
                    accent,
                    [18, 24, 34, 255],
                );
            } else {
                let accent = if matches!(def.electrical.model, ElectricalModelKind::AcVoltageSource) {
                    if active { [192, 132, 252, 255] } else { [92, 54, 134, 255] }
                } else if active {
                    [56, 189, 248, 255]
                } else {
                    [44, 78, 128, 255]
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.25,
                    -0.42,
                    1.75,
                    0.42,
                    4.0,
                    20.0,
                    [56, 66, 84, 255],
                    [40, 48, 62, 255],
                    [30, 37, 48, 255],
                    [16, 20, 28, 255],
                );
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.48,
                    -0.26,
                    1.52,
                    0.26,
                    19.5,
                    21.5,
                    accent,
                    accent,
                    accent,
                    [20, 28, 42, 255],
                );
            }
        }
        ElectricalModelKind::GroundRef => {
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.30,
                -0.30,
                0.30,
                0.30,
                2.0,
                7.0,
                [64, 188, 114, 255],
                [42, 142, 84, 255],
                [32, 112, 66, 255],
                [18, 56, 36, 255],
            );
        }
        ElectricalModelKind::Led(led_color) => {
            let (lr, lg, lb) = led_color.rgba();
            let lit_level = variant.min(5); // 0 = off, 1..=5 scaled brightness
            let factor = match lit_level {
                0 => 0.36,
                1 => 0.62,
                2 => 0.78,
                3 => 0.90,
                4 => 0.98,
                _ => 1.0,
            };
            let dome_alpha = if lit_level == 0 { 205 } else { 242 };
            let top = [
                ((lr as f32) * factor).min(255.0) as u8,
                ((lg as f32) * factor).min(255.0) as u8,
                ((lb as f32) * factor).min(255.0) as u8,
                dome_alpha,
            ];
            let left = [
                (top[0] as f32 * 0.76) as u8,
                (top[1] as f32 * 0.76) as u8,
                (top[2] as f32 * 0.76) as u8,
                dome_alpha,
            ];
            let right = [
                (top[0] as f32 * 0.58) as u8,
                (top[1] as f32 * 0.58) as u8,
                (top[2] as f32 * 0.58) as u8,
                dome_alpha,
            ];
            // Compact 5mm LED base flange (2-hole footprint centered at x = 0.5)
            rot_box(
                &mut pb,
                size,
                rotation,
                0.22,
                -0.23,
                0.78,
                0.23,
                3.8,
                5.6,
                [top[0] / 2, top[1] / 2, top[2] / 2, 255],
                [42, 46, 56, 255],
                [32, 36, 44, 255],
                [16, 18, 24, 255],
            );
            // Compact 5mm epoxy dome
            rot_box(
                &mut pb,
                size,
                rotation,
                0.28,
                -0.18,
                0.72,
                0.18,
                5.6,
                13.8,
                top,
                left,
                right,
                if lit_level > 0 {
                    [255, 255, 255, 190]
                } else {
                    [150, 160, 175, 140]
                },
            );
            if lit_level > 0 {
                let (cx, cy) = rot_f(0.5, 0.0, size, rotation);
                let (px, py) = pb.iso(cx, cy, 10.5);
                let rad = 4 + lit_level as i32 * 2;
                for dy in -rad..=rad {
                    for dx in -rad..=rad {
                        let d2 = dx * dx + dy * dy;
                        if d2 <= rad * rad {
                            let falloff = 1.0 - (d2 as f32).sqrt() / rad as f32;
                            let alpha = (falloff * falloff * (55.0 + lit_level as f32 * 36.0))
                                .min(230.0) as u8;
                            pb.blend_px(px + dx, py + dy, [lr, lg, lb, alpha]);
                        }
                    }
                }
                let core_r = if lit_level >= 4 { 3 } else { 2 };
                pb.fill_circle(px, py, core_r, [255, 255, 255, 165 + lit_level as u8 * 18]);
            }
        }
        ElectricalModelKind::Diode
        | ElectricalModelKind::SchottkyDiode
        | ElectricalModelKind::ZenerDiode => {
            let is_zener = matches!(def.electrical.model, ElectricalModelKind::ZenerDiode);
            let is_schottky = matches!(def.electrical.model, ElectricalModelKind::SchottkyDiode);
            let (body_top, body_l, body_r) = if is_zener {
                ([226, 108, 42, 255], [182, 82, 30, 255], [148, 64, 24, 255])
            } else if is_schottky {
                ([30, 34, 42, 255], [20, 24, 30, 255], [16, 18, 24, 255])
            } else {
                ([38, 42, 50, 255], [26, 30, 36, 255], [20, 22, 28, 255])
            };
            let (y_half, z_top) = if is_schottky { (0.18, 10.2) } else { (0.13, 9.0) };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.56,
                -y_half,
                1.44,
                y_half,
                5.2,
                z_top,
                body_top,
                body_l,
                body_r,
                [14, 16, 20, 255],
            );
            let band_col = if is_zener {
                [24, 26, 32, 255]
            } else if is_schottky {
                [238, 184, 58, 255]
            } else {
                [214, 220, 230, 255]
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                1.22,
                -(y_half + 0.01),
                1.38,
                y_half + 0.01,
                5.2,
                z_top + 0.3,
                band_col,
                band_col,
                band_col,
                [30, 34, 42, 255],
            );
        }
        ElectricalModelKind::Capacitor { polarized } => {
            if polarized {
                // Radial electrolytic cylinder on 2-hole pitch (centered at x = 0.5)
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.18,
                    -0.26,
                    0.82,
                    0.26,
                    4.0,
                    17.5,
                    [204, 210, 220, 255],
                    [34, 72, 134, 255],
                    [24, 54, 104, 255],
                    [16, 24, 42, 255],
                );
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.64,
                    -0.27,
                    0.82,
                    0.27,
                    4.0,
                    17.1,
                    [198, 205, 214, 255],
                    [184, 192, 204, 255],
                    [156, 164, 178, 255],
                    [48, 54, 68, 255],
                );
            } else {
                // Compact ceramic disc on 2-hole pitch (centered at x = 0.5)
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.26,
                    -0.11,
                    0.74,
                    0.11,
                    4.5,
                    12.2,
                    [236, 176, 86, 255],
                    [208, 148, 64, 255],
                    [178, 122, 48, 255],
                    [78, 52, 22, 255],
                );
            }
        }
        ElectricalModelKind::Inductor => {
            rot_box(
                &mut pb,
                size,
                rotation,
                0.45,
                -0.21,
                1.55,
                0.21,
                4.5,
                11.2,
                [192, 114, 58, 255],
                [156, 88, 42, 255],
                [128, 72, 34, 255],
                [44, 30, 22, 255],
            );
            for cx in [0.62, 0.84, 1.06, 1.28] {
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    cx,
                    -0.23,
                    cx + 0.08,
                    0.23,
                    4.5,
                    11.6,
                    [232, 152, 84, 255],
                    [192, 118, 56, 255],
                    [158, 96, 44, 255],
                    [56, 36, 20, 255],
                );
            }
        }
        ElectricalModelKind::Potentiometer => {
            rot_box(
                &mut pb,
                size,
                rotation,
                0.45,
                0.45,
                1.55,
                1.55,
                4.0,
                13.0,
                [46, 112, 208, 255],
                [32, 86, 168, 255],
                [26, 70, 138, 255],
                [16, 28, 52, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                0.75,
                0.75,
                1.25,
                1.25,
                13.0,
                21.0,
                [214, 220, 232, 255],
                [164, 172, 188, 255],
                [136, 144, 160, 255],
                [48, 54, 68, 255],
            );
        }
        ElectricalModelKind::Bjt { is_npn } => {
            // Compact TO-92 transistor package (smaller than TO-220 MOSFET)
            let cap = if is_npn { [42, 46, 56, 255] } else { [56, 50, 68, 255] };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.72,
                0.68,
                1.34,
                1.32,
                5.0,
                14.0,
                cap,
                [28, 32, 40, 255],
                [22, 25, 32, 255],
                [12, 14, 18, 255],
            );
        }
        ElectricalModelKind::Mosfet { .. } => {
            // Larger TO-220 power package + heatsink tab
            rot_box(
                &mut pb,
                size,
                rotation,
                0.52,
                0.56,
                1.50,
                1.44,
                5.0,
                17.5,
                [36, 40, 48, 255],
                [24, 28, 34, 255],
                [18, 20, 26, 255],
                [10, 12, 16, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                0.58,
                0.56,
                1.44,
                0.72,
                17.5,
                24.5,
                [202, 210, 224, 255],
                [156, 164, 178, 255],
                [128, 136, 150, 255],
                [44, 48, 58, 255],
            );
        }
        ElectricalModelKind::VoltageRegulator(reg) => {
            use pixelcircuit::core::electrical::LinearRegulatorModel;
            match reg {
                LinearRegulatorModel::Lm7805 | LinearRegulatorModel::Lm317 => {
                    // TO-220 inline 3-pin package on 3x1 grid (pins at x=0, 1, 2; y=0)
                    let top_col = if matches!(reg, LinearRegulatorModel::Lm7805) {
                        [38, 44, 56, 255]
                    } else {
                        [46, 40, 62, 255]
                    };
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.08,
                        -0.21,
                        1.92,
                        0.21,
                        5.0,
                        17.0,
                        top_col,
                        [24, 28, 36, 255],
                        [18, 20, 28, 255],
                        [10, 12, 16, 255],
                    );
                    // Metallic TO-220 heatsink tab
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.12,
                        -0.23,
                        1.88,
                        -0.02,
                        17.0,
                        24.0,
                        [204, 212, 226, 255],
                        [158, 166, 182, 255],
                        [130, 138, 152, 255],
                        [46, 52, 62, 255],
                    );
                }
                LinearRegulatorModel::Ams1117_3v3 => {
                    // Compact SOT-223 inline package with wide middle OUT heatsink tab
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.38,
                        -0.30,
                        1.62,
                        -0.12,
                        4.8,
                        8.2,
                        [206, 212, 222, 255],
                        [162, 170, 184, 255],
                        [134, 142, 156, 255],
                        [48, 54, 66, 255],
                    );
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.12,
                        -0.18,
                        1.88,
                        0.20,
                        5.0,
                        11.0,
                        [44, 48, 58, 255],
                        [28, 32, 40, 255],
                        [20, 24, 30, 255],
                        [12, 14, 18, 255],
                    );
                }
            }
            if variant >= 2 {
                let badge = if variant == 3 {
                    [239, 68, 68, 255]
                } else {
                    [245, 158, 11, 255]
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.84,
                    -0.06,
                    1.16,
                    0.12,
                    17.1,
                    17.6,
                    badge,
                    badge,
                    badge,
                    badge,
                );
            }
        }
        ElectricalModelKind::SwitchingRegulator(_) => {
            // Wide 5-pin TO-220-5 buck converter package on 5x1 grid (pins x=0..4, y=0)
            rot_box(
                &mut pb,
                size,
                rotation,
                0.15,
                -0.23,
                3.85,
                0.23,
                5.0,
                18.0,
                [36, 48, 64, 255],
                [22, 30, 42, 255],
                [16, 22, 32, 255],
                [10, 12, 18, 255],
            );
            // Metallic TO-220-5 heatsink tab
            rot_box(
                &mut pb,
                size,
                rotation,
                0.22,
                -0.25,
                3.78,
                -0.02,
                18.0,
                25.5,
                [204, 212, 226, 255],
                [158, 166, 182, 255],
                [130, 138, 152, 255],
                [46, 52, 62, 255],
            );
            if variant >= 1 {
                let badge = if variant == 3 {
                    [239, 68, 68, 255]
                } else if variant == 2 {
                    [245, 158, 11, 255]
                } else {
                    [56, 189, 248, 255]
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    1.75,
                    -0.06,
                    2.25,
                    0.14,
                    18.1,
                    18.6,
                    badge,
                    badge,
                    badge,
                    badge,
                );
            }
        }
        ElectricalModelKind::Switch { momentary } => {
            let closed = variant >= 1;
            if momentary {
                // 6mm tactile pushbutton on 2-hole footprint (centered at x = 0.5)
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.16,
                    -0.28,
                    0.84,
                    0.28,
                    3.0,
                    8.5,
                    [54, 62, 78, 255],
                    [36, 42, 54, 255],
                    [28, 33, 44, 255],
                    [16, 18, 24, 255],
                );
                let cap_col = if closed { [52, 211, 153, 255] } else { [184, 52, 52, 255] };
                let z_top = if closed { 11.0 } else { 13.5 };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.34,
                    -0.16,
                    0.66,
                    0.16,
                    8.5,
                    z_top,
                    cap_col,
                    [126, 38, 38, 255],
                    [102, 30, 30, 255],
                    [44, 18, 18, 255],
                );
            } else {
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.48,
                    -0.24,
                    1.52,
                    0.24,
                    3.0,
                    9.2,
                    [54, 62, 78, 255],
                    [36, 42, 54, 255],
                    [28, 33, 44, 255],
                    [16, 18, 24, 255],
                );
                let (cx, cy) = rot_f(1.0, 0.0, size, rotation);
                let (lx, ly) = rot_f(if closed { 1.44 } else { 0.56 }, 0.0, size, rotation);
                let p_base = pb.iso(cx, cy, 9.2);
                let p_tip = pb.iso(lx, ly, 19.0);
                pb.thick_line(p_base.0, p_base.1, p_tip.0, p_tip.1, [206, 216, 232, 255]);
                pb.fill_circle(
                    p_tip.0,
                    p_tip.1,
                    3,
                    if closed { [52, 211, 153, 255] } else { [224, 230, 240, 255] },
                );
            }
        }
        ElectricalModelKind::SpdtSwitch => {
            let to_no = variant >= 1;
            rot_box(
                &mut pb,
                size,
                rotation,
                0.45,
                0.45,
                1.55,
                1.55,
                4.0,
                11.0,
                [64, 74, 92, 255],
                [44, 52, 66, 255],
                [34, 40, 52, 255],
                [16, 20, 26, 255],
            );
            let sy0 = if to_no { 1.05 } else { 0.55 };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.75,
                sy0,
                1.25,
                sy0 + 0.40,
                11.0,
                16.0,
                if to_no { [52, 211, 153, 255] } else { [226, 232, 240, 255] },
                [172, 180, 194, 255],
                [142, 150, 164, 255],
                [42, 48, 60, 255],
            );
        }
        ElectricalModelKind::DipSwitch4 => {
            rot_box(
                &mut pb,
                size,
                rotation,
                0.35,
                -0.25,
                2.65,
                3.25,
                3.0,
                13.0,
                [206, 46, 52, 255],
                [164, 34, 40, 255],
                [136, 28, 32, 255],
                [56, 14, 18, 255],
            );
            for i in 0..4 {
                let on = (variant >> i) & 1 == 1;
                let y_mid = i as f32;
                let x_slide = if on { 1.65 } else { 0.85 };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    x_slide,
                    y_mid - 0.14,
                    x_slide + 0.55,
                    y_mid + 0.14,
                    13.0,
                    15.5,
                    if on { [134, 239, 172, 255] } else { [242, 244, 248, 255] },
                    [184, 190, 200, 255],
                    [156, 162, 174, 255],
                    [62, 24, 26, 255],
                );
            }
        }
        ElectricalModelKind::Voltmeter
        | ElectricalModelKind::Ammeter
        | ElectricalModelKind::Multimeter
        | ElectricalModelKind::OscilloscopeProbe => {
            let active = variant >= 1;
            let (body_top, screen_col) = match def.electrical.model {
                ElectricalModelKind::Voltmeter => ([218, 166, 38, 255], [34, 211, 238, 255]),
                ElectricalModelKind::Ammeter => ([218, 166, 38, 255], [251, 146, 60, 255]),
                ElectricalModelKind::Multimeter => ([234, 179, 8, 255], [163, 230, 53, 255]),
                _ => ([71, 85, 105, 255], [56, 189, 248, 255]),
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.30,
                -0.38,
                1.70,
                0.38,
                4.0,
                18.0,
                body_top,
                [168, 124, 26, 255],
                [138, 100, 20, 255],
                [46, 38, 14, 255],
            );
            let lcd_fill = if active {
                [
                    (screen_col[0] as f32 * 0.28) as u8,
                    (screen_col[1] as f32 * 0.28) as u8,
                    (screen_col[2] as f32 * 0.28) as u8,
                    255,
                ]
            } else {
                [20, 28, 32, 255]
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.48,
                -0.24,
                1.52,
                0.24,
                18.0,
                19.5,
                lcd_fill,
                [18, 28, 32, 255],
                [16, 24, 28, 255],
                if active { screen_col } else { [64, 72, 84, 255] },
            );
            if active {
                let (ax, ay) = rot_f(0.65, 0.0, size, rotation);
                let (bx, by) = rot_f(1.35, 0.0, size, rotation);
                let p0 = pb.iso(ax, ay, 20.0);
                let p1 = pb.iso(bx, by, 20.0);
                pb.thick_line(p0.0, p0.1, p1.0, p1.1, screen_col);
            }
        }
        ElectricalModelKind::Timer555 | ElectricalModelKind::Microcontroller => {
            rot_box(
                &mut pb,
                size,
                rotation,
                0.35,
                -0.25,
                2.65,
                3.25,
                3.5,
                13.5,
                [44, 48, 56, 255],
                [28, 31, 38, 255],
                [22, 24, 30, 255],
                [12, 14, 18, 255],
            );
            let (dx, dy) = rot_f(0.65, 0.10, size, rotation);
            let (px, py) = pb.iso(dx, dy, 13.8);
            pb.fill_circle(px, py, 2, [196, 204, 218, 230]);
            if matches!(def.electrical.model, ElectricalModelKind::Timer555) && variant >= 1 {
                let (lx, ly) = rot_f(1.5, 1.5, size, rotation);
                let (ipx, ipy) = pb.iso(lx, ly, 14.0);
                pb.fill_circle(ipx, ipy, 3, [34, 197, 94, 240]);
            }
        }
        ElectricalModelKind::ArduinoUnoR3 => {
            let pwr_on = (variant & 1) != 0;
            let l_on = (variant & 2) != 0;
            let w_end = size.width as f32 - 0.65;
            let h_end = size.height as f32 - 0.65;
            // Teal-blue Arduino Uno R3 PCB
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.35,
                -0.35,
                w_end,
                h_end,
                1.5,
                5.5,
                [16, 128, 142, 255],
                [11, 92, 104, 255],
                [8, 70, 80, 255],
                [6, 38, 44, 255],
            );
            // Metallic USB-B port (West upper)
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.55,
                1.5,
                1.7,
                4.1,
                5.5,
                17.5,
                [208, 216, 228, 255],
                [160, 170, 184, 255],
                [132, 142, 156, 255],
                [38, 44, 54, 255],
            );
            // Black 2.1mm DC Barrel Jack (West lower, VIN)
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.45,
                5.4,
                2.1,
                7.6,
                5.5,
                16.0,
                [34, 38, 46, 255],
                [22, 24, 30, 255],
                [16, 18, 24, 255],
                [8, 10, 14, 255],
            );
            // Top & bottom black female pin headers aligned to D0..AREF and RESET..A5
            rot_box(
                &mut pb,
                size,
                rotation,
                0.70,
                -0.28,
                16.30,
                0.28,
                5.5,
                11.5,
                [38, 42, 50, 255],
                [24, 26, 32, 255],
                [18, 20, 26, 255],
                [10, 12, 16, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                2.70,
                7.72,
                14.30,
                8.28,
                5.5,
                11.5,
                [38, 42, 50, 255],
                [24, 26, 32, 255],
                [18, 20, 26, 255],
                [10, 12, 16, 255],
            );
            // Centered 28-pin ATmega328P PDIP microcontroller package
            rot_box(
                &mut pb,
                size,
                rotation,
                6.4,
                3.0,
                13.6,
                5.2,
                5.5,
                11.0,
                [46, 50, 58, 255],
                [30, 34, 42, 255],
                [22, 24, 30, 255],
                [12, 14, 18, 255],
            );
            let (n_x, n_y) = rot_f(6.8, 3.4, size, rotation);
            let (nx, ny) = pb.iso(n_x, n_y, 11.4);
            pb.fill_circle(nx, ny, 2, [190, 198, 212, 220]);
            // 16 MHz HC-49S crystal resonator
            rot_box(
                &mut pb,
                size,
                rotation,
                3.7,
                3.5,
                5.1,
                4.7,
                5.5,
                9.5,
                [214, 222, 232, 255],
                [168, 178, 192, 255],
                [142, 152, 166, 255],
                [54, 62, 74, 255],
            );
            // Tactile Reset button (top-left corner)
            rot_box(
                &mut pb,
                size,
                rotation,
                0.7,
                0.55,
                1.6,
                1.35,
                5.5,
                9.0,
                [184, 52, 52, 255],
                [134, 38, 38, 255],
                [106, 30, 30, 255],
                [32, 14, 14, 255],
            );
            // Onboard green ON LED
            let (ox, oy) = rot_f(14.5, 4.4, size, rotation);
            let (opx, opy) = pb.iso(ox, oy, 6.2);
            pb.fill_circle(
                opx,
                opy,
                3,
                if pwr_on {
                    [34, 197, 94, 255]
                } else {
                    [28, 66, 40, 255]
                },
            );
            // Onboard yellow/amber L LED (D13 / PB5)
            let (lx, ly) = rot_f(11.6, 1.35, size, rotation);
            let (lpx, lpy) = pb.iso(lx, ly, 6.2);
            if l_on {
                pb.fill_circle(lpx, lpy, 5, [250, 204, 21, 95]);
                pb.fill_circle(lpx, lpy, 3, [253, 224, 71, 255]);
            } else {
                pb.fill_circle(lpx, lpy, 3, [92, 76, 24, 255]);
            }
        }
        ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor) => {
            // Flat 5mm CdS disc on 2-hole pitch (centered at x = 0.5)
            rot_box(
                &mut pb,
                size,
                rotation,
                0.20,
                -0.24,
                0.80,
                0.24,
                5.0,
                8.8,
                [206, 128, 86, 255],
                [168, 98, 64, 255],
                [142, 82, 54, 255],
                [58, 34, 24, 255],
            );
        }
        ElectricalModelKind::DcMotor => {
            // Realistic vertically oriented brushed DC hobby motor:
            // bottom insulator brush cap + terminals -> brushed cylindrical metal can ->
            // circular top end-cap + bronze bearing boss -> upward rotating steel shaft.
            let (mcx, mcy) = rot_f(1.0, 0.0, size, rotation);
            let (cx, cy_ground) = pb.iso(mcx, mcy, 0.0);

            let can_scale = if size_scale < 1.0 {
                size_scale.clamp(0.68, 1.0)
            } else {
                sz
            };
            let rx = (13.0 * can_scale).round().max(8.0) as i32;
            let ry = ((rx as f32) * 0.52).round().max(4.0) as i32;

            // Subtle ambient drop shadow strictly beneath the cylindrical housing (clear of pins)
            pb.fill_iso_ellipse(
                cx + 1,
                cy_ground + 2,
                rx - 1,
                (ry - 1).max(3),
                [0, 0, 0, 82],
                None,
            );

            let (_, cy_bell_bot) = pb.iso(mcx, mcy, 4.4);
            let (_, cy_bell_top) = pb.iso(mcx, mcy, 7.6);
            let (_, cy_can_top) = pb.iso(mcx, mcy, 25.8);
            let (_, cy_boss_top) = pb.iso(mcx, mcy, 29.8);
            let (_, cy_shaft_top) = pb.iso(mcx, mcy, 40.8);

            // 1. Bottom brush end-bell / polymer insulator base + terminal seats
            let bell_rx = (rx - 1).max(6);
            let bell_ry = (ry - 1).max(3);
            pb.draw_shaded_cylinder(
                cx,
                cy_bell_bot,
                cy_bell_top,
                bell_rx,
                bell_ry,
                [54, 60, 72],
                0.08,
                [18, 22, 30, 255],
            );
            // Copper/brass brush-holder band near lower end-bell
            pb.draw_shaded_cylinder(
                cx,
                cy_bell_bot - 1,
                cy_bell_bot - 2,
                bell_rx,
                bell_ry,
                [172, 110, 56],
                0.18,
                [36, 22, 12, 255],
            );

            // 2. Cylindrical brushed-steel motor housing
            pb.draw_shaded_cylinder(
                cx,
                cy_bell_top,
                cy_can_top,
                rx,
                ry,
                [152, 166, 184],
                0.36,
                [22, 28, 38, 255],
            );

            // Recessed magnetic flux / stator band around middle of cylinder
            let band_bot = cy_bell_top - ((cy_bell_top - cy_can_top) as f32 * 0.34).round() as i32;
            let band_top = cy_bell_top - ((cy_bell_top - cy_can_top) as f32 * 0.62).round() as i32;
            pb.draw_shaded_cylinder(
                cx,
                band_bot,
                band_top,
                rx,
                ry,
                [98, 112, 130],
                0.22,
                [24, 30, 42, 255],
            );

            // Subtle crimp grooves near bottom & top rims of the steel motor shell
            for groove_y in [cy_bell_top - 2, cy_can_top + 2] {
                for dx in -(rx - 1)..=(rx - 1) {
                    let nx = dx as f32 / rx.max(1) as f32;
                    let arc = ((1.0 - nx * nx).max(0.0).sqrt() * ry as f32).round() as i32;
                    pb.blend_px(cx + dx, groove_y + arc, [56, 66, 82, 210]);
                }
            }

            // Cooling vent slots stamped on lower-left and lower-right motor shell flanks
            if rx >= 10 {
                let vent_y0 = cy_can_top + 4;
                let vent_y1 = (band_top - 1).max(vent_y0 + 1);
                for slot_nx in [-0.55_f32, 0.55_f32] {
                    let sx_c = cx + (slot_nx * rx as f32).round() as i32;
                    let arc = ((1.0 - slot_nx * slot_nx).max(0.0).sqrt() * ry as f32).round() as i32;
                    for vy in vent_y0..=vent_y1 {
                        pb.blend_px(sx_c, vy + arc, [30, 36, 48, 235]);
                        pb.blend_px(sx_c + 1, vy + arc, [42, 50, 66, 220]);
                    }
                }
            }

            // 3. Circular top metallic end-cap with beveled highlight rim
            pb.fill_iso_ellipse(
                cx,
                cy_can_top,
                rx,
                ry,
                [188, 198, 212, 255],
                Some([28, 34, 46, 255]),
            );
            // Bright front-left bevel crescent along top cap rim
            for dx in -(rx - 1)..=(rx - 2) {
                let nx = dx as f32 / rx.max(1) as f32;
                let arc = ((1.0 - nx * nx).max(0.0).sqrt() * (ry - 1).max(1) as f32).round() as i32;
                if nx < 0.35 {
                    pb.blend_px(cx + dx, cy_can_top + arc, [236, 244, 252, 230]);
                }
            }
            // Two small recessed mounting screw / vent holes on top end-cap
            if rx >= 10 {
                let screw_off = (rx as f32 * 0.58).round() as i32;
                pb.fill_circle(cx - screw_off, cy_can_top, 1, [54, 64, 80, 255]);
                pb.fill_circle(cx + screw_off, cy_can_top, 1, [54, 64, 80, 255]);
            }

            // 4. Stepped central bearing boss + bronze oilite bushing collar
            let boss_rx = ((rx as f32) * 0.38).round().max(4.0) as i32;
            let boss_ry = ((ry as f32) * 0.40).round().max(2.0) as i32;
            pb.draw_shaded_cylinder(
                cx,
                cy_can_top,
                cy_boss_top,
                boss_rx,
                boss_ry,
                [168, 180, 196],
                0.32,
                [26, 32, 44, 255],
            );
            pb.fill_iso_ellipse(
                cx,
                cy_boss_top,
                boss_rx,
                boss_ry,
                [198, 152, 74, 255],
                Some([58, 44, 24, 255]),
            );
            let bore_rx = (boss_rx - 1).max(2);
            let bore_ry = (boss_ry - 1).max(1);
            pb.fill_iso_ellipse(cx, cy_boss_top, bore_rx, bore_ry, [34, 40, 52, 255], None);

            // 5. Upward-pointing central steel shaft with animated machined keyway / D-flat
            let shaft_rx = ((rx as f32) * 0.18).round().max(2.0) as i32;
            let shaft_ry = ((shaft_rx as f32) * 0.55).round().max(1.0) as i32;
            pb.draw_shaded_cylinder(
                cx,
                cy_boss_top,
                cy_shaft_top,
                shaft_rx,
                shaft_ry,
                [198, 208, 222],
                0.42,
                [30, 38, 50, 255],
            );
            pb.fill_iso_ellipse(
                cx,
                cy_shaft_top,
                shaft_rx,
                shaft_ry,
                [230, 238, 248, 255],
                Some([36, 44, 58, 255]),
            );

            // Shaft rotational position (variant 0 = stopped; 1..=8 = 8 smooth rotational angles)
            let theta = if variant == 0 {
                0.65_f32
            } else {
                ((variant - 1) as f32) * (std::f32::consts::TAU / 8.0)
            };
            let rot_sin = theta.sin();
            let rot_cos = theta.cos();

            // Machined D-flat / keyway stripe along the upper steel shaft
            if rot_cos > -0.35 && shaft_rx >= 2 {
                let flat_dx = (rot_sin * (shaft_rx as f32 - 0.5)).round() as i32;
                let flat_y0 = cy_shaft_top + shaft_ry + 1;
                let flat_y1 = (cy_boss_top - 1).max(flat_y0 + 1);
                for fy in flat_y0..=flat_y1 {
                    pb.blend_px(cx + flat_dx, fy, [66, 78, 96, 255]);
                    if flat_dx + 1 < shaft_rx {
                        pb.blend_px(cx + flat_dx + 1, fy, [248, 252, 255, 245]);
                    }
                }
            }
            // Subtle rotating index chamfer mark on top shaft face & bearing collar for 360-deg visibility
            let tip_dx = (rot_sin * (shaft_rx as f32 * 0.65)).round() as i32;
            let tip_dy = (rot_cos * (shaft_ry as f32 * 0.65)).round() as i32;
            pb.blend_px(cx + tip_dx, cy_shaft_top + tip_dy, [44, 54, 70, 255]);
            if variant > 0 {
                let col_dx = (rot_sin * (boss_rx as f32 * 0.72)).round() as i32;
                let col_dy = (rot_cos * (boss_ry as f32 * 0.72)).round() as i32;
                pb.blend_px(cx + col_dx, cy_boss_top + col_dy, [250, 212, 128, 255]);
            }
        }
        ElectricalModelKind::Transformer => {
            // Laminated iron core + twin copper primary/secondary bobbins
            rot_box(
                &mut pb,
                size,
                rotation,
                0.30,
                0.20,
                1.70,
                2.80,
                4.0,
                16.0,
                [92, 102, 118, 255],
                [64, 72, 86, 255],
                [48, 54, 66, 255],
                [18, 22, 28, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                0.45,
                0.40,
                0.95,
                2.60,
                6.0,
                19.0,
                [212, 126, 62, 255],
                [172, 96, 44, 255],
                [142, 78, 34, 255],
                [54, 30, 14, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                1.05,
                0.40,
                1.55,
                2.60,
                6.0,
                19.0,
                [212, 126, 62, 255],
                [172, 96, 44, 255],
                [142, 78, 34, 255],
                [54, 30, 14, 255],
            );
            if variant >= 1 {
                let (cx, cy) = rot_f(1.0, 1.5, size, rotation);
                let (px, py) = pb.iso(cx, cy, 19.5);
                pb.fill_circle(px, py, 3, [56, 189, 248, 230]);
            }
        }
        ElectricalModelKind::OpAmp | ElectricalModelKind::DigitalGate(_) => {
            let is_not = matches!(def.electrical.model, ElectricalModelKind::DigitalGate(GateKind::Not));
            let ic_top = if is_not {
                [52, 62, 78, 255]
            } else {
                [48, 56, 72, 255]
            };
            let (bx0, by0, bx1, by1, bz1) = if is_not {
                (0.18, -0.24, 0.82, 0.24, 11.5)
            } else {
                (
                    0.35,
                    0.20,
                    (size.width as f32 - 1.35).max(0.8),
                    (size.height as f32 - 1.20).max(0.8),
                    13.5,
                )
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                bx0,
                by0,
                bx1,
                by1,
                4.0,
                bz1,
                ic_top,
                [34, 40, 52, 255],
                [26, 30, 40, 255],
                [14, 16, 22, 255],
            );
            let (cx, cy) = rot_f(
                (size.width as f32 - 1.0) * 0.5,
                (size.height as f32 - 1.0) * 0.5,
                size,
                rotation,
            );
            let (px, py) = pb.iso(cx, cy, bz1 + 0.5);
            let dot_col = if variant >= 1 {
                [34, 211, 238, 255]
            } else {
                [88, 98, 114, 220]
            };
            pb.fill_circle(px, py, 2, dot_col);
        }
        _ => {
            rot_box(
                &mut pb,
                size,
                rotation,
                0.35,
                0.20,
                (size.width as f32 - 1.35).max(0.8),
                (size.height as f32 - 1.20).max(0.8),
                4.0,
                15.0,
                [56, 64, 80, 255],
                [38, 44, 56, 255],
                [28, 34, 44, 255],
                [16, 18, 24, 255],
            );
        }
    }

    if fault_state == 1 {
        pb.apply_overload_tint();
    } else if fault_state == 2 {
        pb.apply_damaged_scorch();
    }

    pb.into_sprite(creator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixelcircuit::core::catalog::ComponentCatalog;

    fn motor_reading(speed: f32, rpm: f64) -> ComponentDcReading {
        ComponentDcReading {
            voltage_drop: 6.0 * speed as f64,
            current_amps: 1.0 * speed as f64,
            power_watts: (6.0 * speed * speed) as f64,
            led_brightness: 0.0,
            over_current_limit: false,
            current_limited: false,
            motor_speed: speed,
            motor_rpm: rpm,
            logic_high: speed.abs() > 0.05,
            reg_status: None,
        }
    }

    #[test]
    fn motor_shaft_animation_tracks_rpm_and_stops_when_idle() {
        let catalog = ComponentCatalog::new();
        let def = catalog.by_id("dc_motor").unwrap();

        // Stopped at 0 RPM stays fixed at variant 0 across frames
        let idle = motor_reading(0.0, 0.0);
        for f in [0u64, 3, 12, 37] {
            assert_eq!(component_sprite_variant_live(def, &[], Some(&idle), 0.0, f), 0);
        }

        // Running CW cycles forward across variants 1..=8 proportional to RPM
        let fast = motor_reading(1.0, 6000.0);
        let slow = motor_reading(0.25, 1500.0);
        let f0 = component_sprite_variant_live(def, &[], Some(&fast), 0.0, 0);
        let f3 = component_sprite_variant_live(def, &[], Some(&fast), 0.0, 3);
        let f6 = component_sprite_variant_live(def, &[], Some(&fast), 0.0, 6);
        assert_eq!((f0, f3, f6), (1, 2, 3));

        // Slow motor advances fewer steps over the same frame window
        let s0 = component_sprite_variant_live(def, &[], Some(&slow), 0.0, 0);
        let s6 = component_sprite_variant_live(def, &[], Some(&slow), 0.0, 6);
        assert_eq!((s0, s6), (1, 1));
        assert_eq!(component_sprite_variant_live(def, &[], Some(&slow), 0.0, 12), 2);

        // Reverse polarity reverses rotational sequence
        let rev = motor_reading(-1.0, -6000.0);
        let r0 = component_sprite_variant_live(def, &[], Some(&rev), 0.0, 0);
        let r3 = component_sprite_variant_live(def, &[], Some(&rev), 0.0, 3);
        assert_eq!((r0, r3), (1, 8));
    }
}

