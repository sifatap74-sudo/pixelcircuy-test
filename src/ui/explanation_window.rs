use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::datasheet::ModelFidelity;
use pixelcircuit::core::electrical::SimSupportLevel;
use pixelcircuit::core::explanations::explain_component;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::state::{AppState, WidgetId};
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_INPUT, BG_PANEL,
    BG_PANEL_HEADER, BG_SURFACE, BORDER_STRONG, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};

pub fn explanation_modal_rect(win_w: u32, win_h: u32) -> Rect {
    let w = (win_w as i32 - 80).clamp(420, 620) as u32;
    let h = (win_h as i32 - 96).clamp(360, 560) as u32;
    let x = (win_w as i32 - w as i32) / 2;
    let y = (win_h as i32 - h as i32) / 2;
    Rect::new(x.max(16), y.max(36), w, h)
}

fn wrap_text(
    text: &str,
    max_w: u32,
    fonts: &mut FontBank<'_>,
    text_cache: &TextCache<'_>,
    role: FontRole,
    size: u16,
) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        let (cw, _) = text_cache.measure(fonts, role, size, &candidate)?;
        if cw <= max_w || current.is_empty() {
            current = candidate;
        } else {
            lines.push(current);
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    Ok(lines)
}

pub fn render_explanation_window(
    canvas: &mut WindowCanvas,
    win_w: u32,
    win_h: u32,
    state: &AppState,
    catalog: &ComponentCatalog,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    let Some(def_id) = state.explain_def_id else {
        return Ok(());
    };
    let Some(def) = catalog.by_id(def_id) else {
        return Ok(());
    };

    // Dim backdrop captures clicks outside card to close modal cleanly
    let full_rect = Rect::new(0, 0, win_w.max(1), win_h.max(1));
    theme::fill_rect_color(canvas, full_rect, Color::RGBA(8, 12, 18, 165))?;
    hit_map.push(
        full_rect,
        WidgetId::ExplainBackdrop,
        WidgetAction::CloseComponentExplanation,
    );

    let win_r = explanation_modal_rect(win_w, win_h);
    theme::draw_panel_frame(canvas, win_r, BG_PANEL, BORDER_STRONG)?;
    // Swallow clicks inside the modal body so clicking blank card space doesn't close it
    hit_map.push(win_r, WidgetId::ExplainBackdrop, WidgetAction::OpenComponentExplanation);

    // Header
    let header_h = 46u32;
    let header_r = Rect::new(win_r.x() + 1, win_r.y() + 1, win_r.width() - 2, header_h);
    theme::fill_rect_color(canvas, header_r, BG_PANEL_HEADER)?;
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line(
        Point::new(header_r.x(), header_r.y() + header_h as i32),
        Point::new(
            header_r.x() + header_r.width() as i32,
            header_r.y() + header_h as i32,
        ),
    )?;

    let exp = explain_component(def);
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        15,
        TEXT_PRIMARY,
        exp.title,
        win_r.x() + 16,
        win_r.y() + 8,
        frame,
    )?;

    let support_col = match def.datasheet.fidelity {
        ModelFidelity::DatasheetBacked => ACCENT_GREEN,
        ModelFidelity::BehavioralApproximation => ACCENT_AMBER,
        ModelFidelity::Ideal => ACCENT_CYAN,
        ModelFidelity::PreviewOnly => ACCENT_RED,
    };
    let sub_text = format!(
        "{}  |  {}  |  {}",
        exp.category, exp.fidelity_badge, exp.support_badge
    );
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        support_col,
        &sub_text,
        win_r.x() + 16,
        win_r.y() + 28,
        frame,
    )?;

    // Close [X] button
    let close_r = Rect::new(win_r.x() + win_r.width() as i32 - 36, win_r.y() + 10, 24, 24);
    theme::draw_control_box(
        canvas,
        close_r,
        state.hovered_widget == Some(WidgetId::ExplainClose),
        state.active_widget == Some(WidgetId::ExplainClose),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        12,
        TEXT_PRIMARY,
        "X",
        close_r.x() + 8,
        close_r.y() + 4,
        frame,
    )?;
    hit_map.push(
        close_r,
        WidgetId::ExplainClose,
        WidgetAction::CloseComponentExplanation,
    );

    // Footer bar
    let footer_h = 28u32;
    let footer_y = win_r.y() + win_r.height() as i32 - footer_h as i32;
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line(
        Point::new(win_r.x() + 1, footer_y),
        Point::new(win_r.x() + win_r.width() as i32 - 1, footer_y),
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        10,
        TEXT_MUTED,
        "Scroll wheel to read more  |  Press Esc or X to close",
        win_r.x() + 16,
        footer_y + 8,
        frame,
    )?;

    // Scrollable body
    let body_r = Rect::new(
        win_r.x() + 12,
        win_r.y() + header_h as i32 + 8,
        win_r.width().saturating_sub(24),
        win_r.height().saturating_sub(header_h + footer_h + 16),
    );
    canvas.set_clip_rect(Some(body_r));

    let text_w = body_r.width().saturating_sub(24);
    let mut y = body_r.y() - state.explain_scroll.max(0);
    let bx = body_r.x();

    let mut draw_paragraph_section = |heading: &str,
                                      accent: Color,
                                      paragraphs: &[String],
                                      y_cursor: &mut i32|
     -> Result<(), String> {
        let mut wrapped_blocks: Vec<Vec<String>> = Vec::with_capacity(paragraphs.len());
        let mut line_count = 0usize;
        for p in paragraphs {
            let lines = wrap_text(p, text_w, fonts, text_cache, FontRole::UiRegular, 12)?;
            line_count += lines.len();
            wrapped_blocks.push(lines);
        }
        let card_h = 30 + (line_count as u32 * 16) + ((paragraphs.len().saturating_sub(1)) as u32 * 4);
        let card = Rect::new(bx, *y_cursor, body_r.width(), card_h);
        theme::draw_panel_frame(canvas, card, BG_SURFACE, BORDER_SUBTLE)?;

        // Subtle left accent stripe
        theme::fill_rect_color(
            canvas,
            Rect::new(card.x(), card.y(), 3, card.height()),
            accent,
        )?;

        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            10,
            accent,
            heading,
            card.x() + 12,
            card.y() + 8,
            frame,
        )?;

        let mut ly = card.y() + 25;
        for lines in wrapped_blocks {
            for line in lines {
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::UiRegular,
                    12,
                    TEXT_PRIMARY,
                    &line,
                    card.x() + 12,
                    ly,
                    frame,
                )?;
                ly += 16;
            }
            ly += 4;
        }
        *y_cursor += card_h as i32 + 8;
        Ok(())
    };

    draw_paragraph_section(
        "WHAT IT IS",
        ACCENT_CYAN,
        &[exp.what_it_is.to_string()],
        &mut y,
    )?;
    draw_paragraph_section(
        "WHAT IT DOES IN A CIRCUIT",
        ACCENT_BLUE,
        &[exp.what_it_does.to_string()],
        &mut y,
    )?;
    draw_paragraph_section(
        "HOW IT WORKS",
        ACCENT_GREEN,
        &[exp.how_it_works.to_string()],
        &mut y,
    )?;
    draw_paragraph_section(
        "PURPOSE & COMMON APPLICATIONS",
        ACCENT_AMBER,
        &[exp.applications.to_string()],
        &mut y,
    )?;
    draw_paragraph_section(
        "TERMINALS & FUNCTIONS",
        TEXT_SECONDARY,
        &exp.terminals,
        &mut y,
    )?;
    draw_paragraph_section(
        "ELECTRICAL CHARACTERISTICS & RATINGS",
        if def.electrical.model.support_level() == SimSupportLevel::Unsupported {
            ACCENT_RED
        } else {
            ACCENT_CYAN
        },
        &exp.characteristics,
        &mut y,
    )?;
    let mut ds_lines = vec![exp.part_identity];
    ds_lines.extend(exp.fidelity_notes);
    draw_paragraph_section(
        "DATASHEET IDENTITY & MODEL FIDELITY",
        support_col,
        &ds_lines,
        &mut y,
    )?;

    // Subtle bottom fade / scroll indicator bar if overflowing
    let content_end = y + state.explain_scroll.max(0);
    let max_scroll = (content_end - (body_r.y() + body_r.height() as i32)).max(0);
    if max_scroll > 0 {
        let thumb_area_h = body_r.height() as i32;
        let thumb_h = ((thumb_area_h * thumb_area_h) / (content_end - body_r.y()).max(1)).clamp(20, thumb_area_h);
        let frac = (state.explain_scroll as f32 / max_scroll as f32).clamp(0.0, 1.0);
        let thumb_y = body_r.y() + ((thumb_area_h - thumb_h) as f32 * frac).round() as i32;
        theme::fill_rect_color(
            canvas,
            Rect::new(win_r.x() + win_r.width() as i32 - 8, thumb_y, 4, thumb_h as u32),
            BG_INPUT,
        )?;
        theme::fill_rect_color(
            canvas,
            Rect::new(win_r.x() + win_r.width() as i32 - 8, thumb_y, 4, thumb_h as u32),
            ACCENT_CYAN,
        )?;
    }

    canvas.set_clip_rect(None);
    Ok(())
}
