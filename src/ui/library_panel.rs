use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::electrical::{
    clamp_size_scale, size_scale_bounds, ComponentCategory, SimSupportLevel,
};
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::state::{AppState, WidgetId};
use crate::render::sprites::SpriteCache;
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, BG_INPUT, BG_PANEL,
    BG_PANEL_HEADER, BG_SELECTED, BG_SURFACE, BG_SURFACE_HOVER, BORDER_FOCUS, BORDER_STRONG,
    BORDER_SUBTLE, PANEL_HEADER_HEIGHT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

#[allow(clippy::too_many_arguments)]
pub fn render_library_panel(
    canvas: &mut WindowCanvas,
    panel_rect: Rect,
    catalog: &ComponentCatalog,
    state: &AppState,
    hit_map: &mut HitMap,
    sprites: &mut SpriteCache<'_>,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    if !state.drawer_open || panel_rect.width() == 0 {
        return Ok(());
    }

    theme::draw_panel_frame(canvas, panel_rect, BG_PANEL, BORDER_SUBTLE)?;

    let header_rect = Rect::new(
        panel_rect.x(),
        panel_rect.y(),
        panel_rect.width(),
        PANEL_HEADER_HEIGHT as u32,
    );
    theme::fill_rect_color(canvas, header_rect, BG_PANEL_HEADER)?;
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line(
        Point::new(header_rect.x(), header_rect.y() + PANEL_HEADER_HEIGHT - 1),
        Point::new(
            header_rect.x() + header_rect.width() as i32,
            header_rect.y() + PANEL_HEADER_HEIGHT - 1,
        ),
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        TEXT_SECONDARY,
        "COMPONENTS",
        header_rect.x() + 12,
        header_rect.y() + 8,
        frame,
    )?;

    // Collapse drawer button in header
    let close_rect = Rect::new(
        header_rect.x() + header_rect.width() as i32 - 30,
        header_rect.y() + 4,
        22,
        22,
    );
    let close_id = WidgetId::DrawerToggle;
    theme::draw_control_box(
        canvas,
        close_rect,
        state.hovered_widget == Some(close_id),
        state.active_widget == Some(close_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        TEXT_SECONDARY,
        "<<",
        close_rect.x() + 3,
        close_rect.y() + 4,
        frame,
    )?;
    hit_map.push(close_rect, close_id, WidgetAction::ToggleDrawer);

    let count_badge = format!("{}", catalog.all().len());
    let (cw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 11, &count_badge)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        11,
        TEXT_MUTED,
        &count_badge,
        close_rect.x() - cw as i32 - 8,
        header_rect.y() + 8,
        frame,
    )?;

    let search_rect = Rect::new(
        panel_rect.x() + 10,
        panel_rect.y() + PANEL_HEADER_HEIGHT + 8,
        panel_rect.width().saturating_sub(20),
        28,
    );
    let search_border = if state.search_focused {
        BORDER_FOCUS
    } else if state.hovered_widget == Some(WidgetId::SearchBox) {
        BORDER_STRONG
    } else {
        BORDER_SUBTLE
    };
    theme::draw_panel_frame(canvas, search_rect, BG_INPUT, search_border)?;
    hit_map.push(search_rect, WidgetId::SearchBox, WidgetAction::FocusSearch);

    if state.search_query.is_empty() {
        let placeholder = if state.search_focused {
            "Type to filter..."
        } else {
            "Search or drag parts..."
        };
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            12,
            TEXT_MUTED,
            placeholder,
            search_rect.x() + 9,
            search_rect.y() + 7,
            frame,
        )?;
    } else {
        let (tw, _) = text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            12,
            TEXT_PRIMARY,
            &state.search_query,
            search_rect.x() + 9,
            search_rect.y() + 7,
            frame,
        )?;
        if state.search_focused && (frame / 30) % 2 == 0 {
            canvas.set_draw_color(ACCENT_BLUE);
            let cx = (search_rect.x() + 10 + tw as i32)
                .min(search_rect.x() + search_rect.width() as i32 - 26);
            canvas.draw_line(
                Point::new(cx, search_rect.y() + 6),
                Point::new(cx, search_rect.y() + 21),
            )?;
        }

        let clear_rect = Rect::new(
            search_rect.x() + search_rect.width() as i32 - 22,
            search_rect.y() + 4,
            18,
            20,
        );
        let c_id = WidgetId::SearchClear;
        if state.hovered_widget == Some(c_id) {
            theme::fill_rect_color(canvas, clear_rect, BG_SURFACE_HOVER)?;
        }
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_SECONDARY,
            "x",
            clear_rect.x() + 6,
            clear_rect.y() + 3,
            frame,
        )?;
        hit_map.push(clear_rect, c_id, WidgetAction::ClearSearch);
    }

    // Placement size slider bar
    let active_def_id = state.placement_def_id.unwrap_or(state.selected_catalog_id);
    let active_def = catalog.by_id(active_def_id);
    let size_bounds = active_def.and_then(|def| {
        size_scale_bounds(def.electrical.model, def.footprint.pins.len())
    });
    let effective_scale = active_def.map_or(1.0, |def| {
        clamp_size_scale(
            def.electrical.model,
            def.footprint.pins.len(),
            state.placement_size_scale,
        )
    });

    let size_rect = Rect::new(
        panel_rect.x() + 10,
        search_rect.y() + search_rect.height() as i32 + 6,
        panel_rect.width().saturating_sub(20),
        44,
    );
    theme::draw_panel_frame(canvas, size_rect, BG_SURFACE, BORDER_SUBTLE)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        TEXT_SECONDARY,
        "Part Size",
        size_rect.x() + 8,
        size_rect.y() + 5,
        frame,
    )?;
    let scale_lbl = if size_bounds.is_some() {
        format!("{effective_scale:.2}x")
    } else {
        "Fixed 1.00x".to_string()
    };
    let (slw, _) = text_cache.measure(fonts, FontRole::MonoBold, 11, &scale_lbl)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        if size_bounds.is_some() { ACCENT_CYAN } else { TEXT_MUTED },
        &scale_lbl,
        size_rect.x() + size_rect.width() as i32 - slw as i32 - 8,
        size_rect.y() + 5,
        frame,
    )?;

    let btn_y = size_rect.y() + 21;
    let minus_r = Rect::new(size_rect.x() + 8, btn_y, 20, 18);
    let plus_r = Rect::new(size_rect.x() + size_rect.width() as i32 - 28, btn_y, 20, 18);
    let track_x = minus_r.x() + minus_r.width() as i32 + 6;
    let track_w = (plus_r.x() - 6 - track_x).max(20) as u32;
    let slider_hit_r = Rect::new(track_x, btn_y, track_w, 18);
    let track_r = Rect::new(track_x, btn_y + 6, track_w, 6);

    if let Some((min_s, max_s)) = size_bounds {
        theme::draw_control_box(
            canvas,
            minus_r,
            state.hovered_widget == Some(WidgetId::PlacementSizeStep(-1)),
            state.active_widget == Some(WidgetId::PlacementSizeStep(-1)),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_PRIMARY,
            "-",
            minus_r.x() + 6,
            minus_r.y() + 2,
            frame,
        )?;
        hit_map.push(
            minus_r,
            WidgetId::PlacementSizeStep(-1),
            WidgetAction::StepPlacementSize(-1),
        );

        theme::draw_control_box(
            canvas,
            plus_r,
            state.hovered_widget == Some(WidgetId::PlacementSizeStep(1)),
            state.active_widget == Some(WidgetId::PlacementSizeStep(1)),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_PRIMARY,
            "+",
            plus_r.x() + 6,
            plus_r.y() + 2,
            frame,
        )?;
        hit_map.push(
            plus_r,
            WidgetId::PlacementSizeStep(1),
            WidgetAction::StepPlacementSize(1),
        );

        theme::draw_panel_frame(canvas, track_r, BG_INPUT, BORDER_SUBTLE)?;
        let frac = ((effective_scale - min_s) / (max_s - min_s).max(0.01)).clamp(0.0, 1.0);
        let fill_w = ((track_w as f32) * frac).round() as u32;
        if fill_w > 0 {
            theme::fill_rect_color(
                canvas,
                Rect::new(track_r.x(), track_r.y(), fill_w, track_r.height()),
                ACCENT_BLUE,
            )?;
        }
        let knob_x = track_r.x() + (fill_w as i32).clamp(3, track_w as i32 - 3) - 4;
        let knob_r = Rect::new(knob_x, btn_y + 2, 8, 14);
        theme::draw_panel_frame(
            canvas,
            knob_r,
            if state.hovered_widget == Some(WidgetId::PlacementSizeSlider) {
                ACCENT_CYAN
            } else {
                TEXT_PRIMARY
            },
            BORDER_STRONG,
        )?;
        hit_map.push(
            slider_hit_r,
            WidgetId::PlacementSizeSlider,
            WidgetAction::StartSizeSliderDrag(false),
        );
    } else {
        theme::draw_panel_frame(canvas, minus_r, BG_INPUT, BORDER_SUBTLE)?;
        theme::draw_panel_frame(canvas, plus_r, BG_INPUT, BORDER_SUBTLE)?;
        theme::draw_panel_frame(canvas, track_r, BG_INPUT, BORDER_SUBTLE)?;
    }

    let list_top = size_rect.y() + size_rect.height() as i32 + 8;
    let list_rect = Rect::new(
        panel_rect.x() + 1,
        list_top,
        panel_rect.width().saturating_sub(2),
        (panel_rect.y() + panel_rect.height() as i32 - list_top - 2).max(10) as u32,
    );
    canvas.set_clip_rect(Some(list_rect));

    let query = state.search_query.trim();
    let filtering = !query.is_empty();
    let mut y = list_rect.y() - state.library_scroll;

    for (cat_idx, &cat) in ComponentCategory::ALL.iter().enumerate() {
        let items = catalog.search(query, Some(cat));
        if items.is_empty() {
            continue;
        }

        let collapsed = !filtering && state.collapsed_categories.contains(&cat);
        let cat_rect = Rect::new(list_rect.x() + 8, y, list_rect.width().saturating_sub(16), 24);
        let cat_id = WidgetId::CategoryHeader(cat_idx);
        let cat_hover = state.hovered_widget == Some(cat_id);
        if cat_rect.y() + 24 >= list_rect.y()
            && cat_rect.y() <= list_rect.y() + list_rect.height() as i32
        {
            theme::fill_rect_color(
                canvas,
                cat_rect,
                if cat_hover { BG_SURFACE } else { BG_PANEL },
            )?;
            let chevron = if collapsed { ">" } else { "v" };
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoBold,
                11,
                TEXT_MUTED,
                chevron,
                cat_rect.x() + 6,
                cat_rect.y() + 5,
                frame,
            )?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiBold,
                12,
                TEXT_SECONDARY,
                cat.label(),
                cat_rect.x() + 20,
                cat_rect.y() + 5,
                frame,
            )?;
            let c_str = format!("{}", items.len());
            let (cw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 10, &c_str)?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                10,
                TEXT_MUTED,
                &c_str,
                cat_rect.x() + cat_rect.width() as i32 - cw as i32 - 6,
                cat_rect.y() + 6,
                frame,
            )?;
            if let Some(clipped) = cat_rect.intersection(list_rect) {
                hit_map.push(clipped, cat_id, WidgetAction::ToggleCategory(cat_idx));
            }
        }
        y += 26;

        if collapsed {
            continue;
        }

        for def in items {
            let global_idx = catalog
                .all()
                .iter()
                .position(|d| d.id == def.id)
                .unwrap_or(0);
            let row_rect = Rect::new(
                list_rect.x() + 10,
                y,
                list_rect.width().saturating_sub(20),
                50,
            );

            if row_rect.y() + 50 >= list_rect.y()
                && row_rect.y() <= list_rect.y() + list_rect.height() as i32
            {
                let item_id = WidgetId::CatalogItem(global_idx);
                let placing = state.placement_def_id == Some(def.id)
                    || state.catalog_drag == Some(def.id);
                let selected = placing || state.selected_catalog_id == def.id;
                let hovered = state.hovered_widget == Some(item_id);
                let bg = if placing {
                    BG_SELECTED
                } else if hovered {
                    BG_SURFACE_HOVER
                } else {
                    BG_SURFACE
                };
                let border = if placing {
                    ACCENT_CYAN
                } else if selected {
                    ACCENT_BLUE
                } else if hovered {
                    BORDER_STRONG
                } else {
                    BORDER_SUBTLE
                };
                theme::draw_panel_frame(canvas, row_rect, bg, border)?;

                // Isometric miniature illustration badge (enlarged for clear identification)
                let icon_box = Rect::new(row_rect.x() + 6, row_rect.y() + 5, 54, 40);
                theme::draw_panel_frame(
                    canvas,
                    icon_box,
                    BG_INPUT,
                    if placing { ACCENT_CYAN } else { BORDER_SUBTLE },
                )?;
                sprites.draw_catalog_icon(canvas, def, icon_box)?;

                text_cache.draw(
                    canvas,
                    fonts,
                    if placing {
                        FontRole::UiBold
                    } else {
                        FontRole::UiRegular
                    },
                    12,
                    TEXT_PRIMARY,
                    def.name,
                    row_rect.x() + 66,
                    row_rect.y() + 8,
                    frame,
                )?;

                let (tag, tag_col) = if def.category == ComponentCategory::Breadboards {
                    ("BOARD", ACCENT_CYAN)
                } else {
                    match def.electrical.model.support_level() {
                        SimSupportLevel::Full => ("SIM", ACCENT_GREEN),
                        SimSupportLevel::Simplified => ("SIMPL", ACCENT_AMBER),
                        SimSupportLevel::Unsupported => ("UNSUP", TEXT_MUTED),
                    }
                };
                let meta = format!(
                    "{}  |  {}P  |  {}",
                    def.short_code,
                    def.footprint.pins.len(),
                    tag
                );
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoRegular,
                    10,
                    if placing { ACCENT_CYAN } else { tag_col },
                    &meta,
                    row_rect.x() + 66,
                    row_rect.y() + 26,
                    frame,
                )?;

                if let Some(clipped) = row_rect.intersection(list_rect) {
                    hit_map.push(clipped, item_id, WidgetAction::StartCatalogDrag(global_idx));
                }
            }
            y += 54;
        }
        y += 4;
    }

    canvas.set_clip_rect(None);
    Ok(())
}
