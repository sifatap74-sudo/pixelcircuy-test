use pixelcircuit::core::catalog::ComponentCatalog;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::state::{AppState, SimStatus, WidgetId};
use crate::render::iso::IsoCamera;
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_GREEN, ACCENT_RED, BG_PANEL_HEADER, BORDER_STRONG, BORDER_SUBTLE,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

#[allow(clippy::too_many_arguments)]
pub fn render_status_bar(
    canvas: &mut WindowCanvas,
    bar_rect: Rect,
    catalog: &ComponentCatalog,
    state: &AppState,
    camera: &IsoCamera,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    theme::fill_rect_color(canvas, bar_rect, BG_PANEL_HEADER)?;
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line(
        Point::new(bar_rect.x(), bar_rect.y()),
        Point::new(bar_rect.x() + bar_rect.width() as i32, bar_rect.y()),
    )?;

    let dot_color = if state.last_sim_error.is_some() {
        ACCENT_RED
    } else {
        match state.sim_status {
            SimStatus::Running | SimStatus::Ready => ACCENT_GREEN,
            SimStatus::Paused => ACCENT_AMBER,
        }
    };
    theme::fill_rect_color(
        canvas,
        Rect::new(bar_rect.x() + 12, bar_rect.y() + 9, 6, 6),
        dot_color,
    )?;

    let hover_info = if let Some(term) = state.hovered_terminal {
        let comp_name = state
            .topology
            .component(term.component)
            .map_or("?", |c| c.designator.as_str());
        let net_v = state
            .netlist
            .net_of(term)
            .and_then(|nid| state.transient.last_solution.as_ref().map(|s| (nid, s.net_voltage(nid))));
        match net_v {
            Some((nid, v)) => {
                let net = state.netlist.net(nid);
                let ref_tag = if net.is_some_and(|n| n.is_ground) {
                    " [GND]"
                } else if net.is_some_and(|n| n.is_auto_ref) {
                    " [Auto Ref]"
                } else {
                    ""
                };
                let isl_tag = net
                    .and_then(|n| n.island_id)
                    .map_or_else(String::new, |id| format!(" I{id}"));
                format!(
                    "Pin {}.P{} (Net #{}{} = {:.2} V{})",
                    comp_name, term.pin.0, nid.0, isl_tag, v, ref_tag
                )
            }
            None => format!("Pin {}.P{}", comp_name, term.pin.0),
        }
    } else if let Some(href) = state.hovered_hole {
        if let Some(bb) = state.topology.breadboard(href.board) {
            let hole_lbl = bb.hole(href.hole).map_or("?", |h| h.label.as_str());
            let net_v = state
                .netlist
                .net_of_hole(href)
                .and_then(|nid| state.transient.last_solution.as_ref().map(|s| (nid, s.net_voltage(nid))));
            match net_v {
                Some((nid, v)) => {
                    let net = state.netlist.net(nid);
                    let ref_tag = if net.is_some_and(|n| n.is_ground) {
                        " [GND]"
                    } else if net.is_some_and(|n| n.is_auto_ref) {
                        " [Auto Ref]"
                    } else {
                        ""
                    };
                    format!("{}:{} (Net #{} = {:.2} V{})", bb.designator, hole_lbl, nid.0, v, ref_tag)
                }
                None => format!("{}:{}", bb.designator, hole_lbl),
            }
        } else {
            "Hole".to_string()
        }
    } else if let Some(cid) = state.primary_selected_component() {
        let comp = state.topology.component(cid);
        let def = comp.and_then(|c| catalog.by_id(c.def_id));
        match (comp, def) {
            (Some(c), Some(d)) => format!("Selected: {} ({})", c.designator, d.name),
            _ => "Selected: None".to_string(),
        }
    } else if let Some(def_id) = state.placement_def_id.or(state.catalog_drag) {
        let name = catalog.by_id(def_id).map_or(def_id, |d| d.name);
        format!("Placing: {name}")
    } else {
        format!("Tool: {}", state.active_tool.label())
    };

    let lock_tag = if state.movement_locked {
        "  |  LOCKED"
    } else {
        ""
    };
    let stress_tag = if state.stress_view {
        "  |  STRESS [S]"
    } else {
        ""
    };
    let damaged_cnt = state.topology.components().iter().filter(|c| c.damaged).count();
    let dmg_tag = if damaged_cnt > 0 {
        format!("  |  FAILED: {damaged_cnt}")
    } else {
        String::new()
    };
    let left_text = format!(
        "{}  |  {}{}{}{}",
        state.sim_status.label(),
        hover_info,
        lock_tag,
        stress_tag,
        dmg_tag
    );
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        if damaged_cnt > 0 {
            ACCENT_RED
        } else if state.movement_locked || state.stress_view {
            ACCENT_AMBER
        } else {
            TEXT_SECONDARY
        },
        &left_text,
        bar_rect.x() + 24,
        bar_rect.y() + 5,
        frame,
    )?;

    // Bottom-right window resize grip (for borderless window)
    let grip_rect = Rect::new(
        bar_rect.x() + bar_rect.width() as i32 - 14,
        bar_rect.y() + 4,
        14,
        bar_rect.height().saturating_sub(4),
    );
    canvas.set_draw_color(if state.hovered_widget == Some(WidgetId::WindowResizeGrip) {
        ACCENT_AMBER
    } else {
        BORDER_STRONG
    });
    for off in [3i32, 7, 11] {
        canvas.draw_line(
            Point::new(grip_rect.x() + off, bar_rect.y() + bar_rect.height() as i32 - 2),
            Point::new(bar_rect.x() + bar_rect.width() as i32 - 2, bar_rect.y() + bar_rect.height() as i32 - 14 + off),
        )?;
    }
    hit_map.push(
        grip_rect,
        WidgetId::WindowResizeGrip,
        WidgetAction::StartWindowResize,
    );

    let right_text = format!(
        "Comps: {}  Wires: {}  |  Grid ({}, {})  Zoom {}%",
        state.topology.components().len(),
        state.topology.wires().len(),
        state.cursor_grid.x,
        state.cursor_grid.y,
        camera.zoom_percent(),
    );
    let (rw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 11, &right_text)?;
    let rx = bar_rect.x() + bar_rect.width() as i32 - rw as i32 - 22;
    if rx > bar_rect.x() + 340 {
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoRegular,
            11,
            if state.cursor_grid.x == 0 && state.cursor_grid.y == 0 {
                TEXT_MUTED
            } else {
                TEXT_PRIMARY
            },
            &right_text,
            rx,
            bar_rect.y() + 5,
            frame,
        )?;
    }

    Ok(())
}
