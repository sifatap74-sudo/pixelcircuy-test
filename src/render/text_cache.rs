use std::collections::HashMap;
use std::path::{Path, PathBuf};

use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::{Texture, TextureCreator, TextureQuery, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};
use sdl2::video::WindowContext;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontRole {
    UiRegular,
    UiBold,
    MonoRegular,
    MonoBold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FontKey {
    role: FontRole,
    size: u16,
}

pub struct FontBank<'ttf> {
    ttf: &'ttf Sdl2TtfContext,
    paths: HashMap<FontRole, PathBuf>,
    loaded: HashMap<FontKey, Font<'ttf, 'static>>,
}

impl<'ttf> FontBank<'ttf> {
    pub fn load(ttf: &'ttf Sdl2TtfContext) -> Result<Self, String> {
        let mut paths = HashMap::new();
        paths.insert(
            FontRole::UiRegular,
            resolve_font_path(&[
                "assets/fonts/LiberationSans-Regular.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ])?,
        );
        paths.insert(
            FontRole::UiBold,
            resolve_font_path(&[
                "assets/fonts/LiberationSans-Bold.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            ])?,
        );
        paths.insert(
            FontRole::MonoRegular,
            resolve_font_path(&[
                "assets/fonts/JetBrainsMono-Regular.ttf",
                "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            ])?,
        );
        paths.insert(
            FontRole::MonoBold,
            resolve_font_path(&[
                "assets/fonts/JetBrainsMono-Bold.ttf",
                "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Bold.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
            ])?,
        );

        Ok(Self {
            ttf,
            paths,
            loaded: HashMap::new(),
        })
    }

    pub fn font(&mut self, role: FontRole, size: u16) -> Result<&Font<'ttf, 'static>, String> {
        let key = FontKey { role, size };
        if !self.loaded.contains_key(&key) {
            let path = self
                .paths
                .get(&role)
                .ok_or_else(|| format!("missing font path for {role:?}"))?;
            let font = self
                .ttf
                .load_font(path, size)
                .map_err(|e| format!("failed to load {}: {e}", path.display()))?;
            self.loaded.insert(key, font);
        }
        Ok(&self.loaded[&key])
    }
}

fn resolve_font_path(candidates: &[&str]) -> Result<PathBuf, String> {
    for c in candidates {
        let p = Path::new(c);
        if p.exists() {
            return Ok(p.to_path_buf());
        }
    }
    Err(format!(
        "No usable TrueType font found. Checked: {}",
        candidates.join(", ")
    ))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct TextKey {
    role: FontRole,
    size: u16,
    rgba: (u8, u8, u8, u8),
    text: String,
}

struct CachedText<'tex> {
    texture: Texture<'tex>,
    width: u32,
    height: u32,
    last_used_frame: u64,
}

pub struct TextCache<'tex> {
    creator: &'tex TextureCreator<WindowContext>,
    entries: HashMap<TextKey, CachedText<'tex>>,
    max_entries: usize,
}

impl<'tex> TextCache<'tex> {
    pub fn new(creator: &'tex TextureCreator<WindowContext>, max_entries: usize) -> Self {
        Self {
            creator,
            entries: HashMap::with_capacity(max_entries.min(512)),
            max_entries: max_entries.max(64),
        }
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn measure(
        &self,
        fonts: &mut FontBank<'_>,
        role: FontRole,
        size: u16,
        text: &str,
    ) -> Result<(u32, u32), String> {
        if text.is_empty() {
            return Ok((0, size as u32));
        }
        let font = fonts.font(role, size)?;
        font.size_of(text).map_err(|e| e.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        canvas: &mut WindowCanvas,
        fonts: &mut FontBank<'_>,
        role: FontRole,
        size: u16,
        color: Color,
        text: &str,
        x: i32,
        y: i32,
        frame: u64,
    ) -> Result<(u32, u32), String> {
        if text.is_empty() {
            return Ok((0, 0));
        }

        let key = TextKey {
            role,
            size,
            rgba: (color.r, color.g, color.b, color.a),
            text: text.to_owned(),
        };

        if !self.entries.contains_key(&key) {
            if self.entries.len() >= self.max_entries {
                self.evict_stale(frame);
            }
            let font = fonts.font(role, size)?;
            let surface = font
                .render(text)
                .blended(color)
                .map_err(|e| e.to_string())?;
            let texture = self
                .creator
                .create_texture_from_surface(&surface)
                .map_err(|e| e.to_string())?;
            let TextureQuery { width, height, .. } = texture.query();
            self.entries.insert(
                key.clone(),
                CachedText {
                    texture,
                    width,
                    height,
                    last_used_frame: frame,
                },
            );
        }

        let entry = self
            .entries
            .get_mut(&key)
            .expect("inserted key must exist");
        entry.last_used_frame = frame;
        let dst = Rect::new(x, y, entry.width, entry.height);
        canvas.copy(&entry.texture, None, dst)?;
        Ok((entry.width, entry.height))
    }

    fn evict_stale(&mut self, current_frame: u64) {
        self.entries
            .retain(|_, v| current_frame.saturating_sub(v.last_used_frame) <= 240);
        if self.entries.len() >= self.max_entries {
            // Drop oldest quartile if cache is still full.
            let target = self.max_entries / 4;
            let mut ages: Vec<(u64, TextKey)> = self
                .entries
                .iter()
                .map(|(k, v)| (v.last_used_frame, k.clone()))
                .collect();
            ages.sort_by_key(|(f, _)| *f);
            for (_, k) in ages.into_iter().take(target) {
                self.entries.remove(&k);
            }
        }
    }
}
