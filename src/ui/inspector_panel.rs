use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::datasheet::{
    derated_max_power_watts, McuGpioDriver, ThermalProvenance, ThermalRatings,
};
use pixelcircuit::core::electrical::{
    clamp_size_scale, compute_component_stress_thermal, effective_thermal_ratings,
    format_engineering, size_scale_bounds, ElectricalModelKind, ParamUnit, SimSupportLevel,
    StressLevel,
};
use pixelcircuit::core::topology::{TerminalRef, WireColor};
use pixelcircuit::sim::avr::{UnoPowerSource, UnoR3Runtime, UnoRunMode, UNO_BOD_VOLTS};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::commands::Selectable;
use crate::app::state::{AppState, BottomTab, InspectorTab, WidgetId};
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_INPUT, BG_PANEL,
    BG_PANEL_HEADER, BG_SURFACE, BORDER_FOCUS, BORDER_STRONG, BORDER_SUBTLE, PANEL_HEADER_HEIGHT,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

#[allow(clippy::too_many_arguments)]
pub fn render_inspector_panel(
    canvas: &mut WindowCanvas,
    panel_rect: Rect,
    catalog: &ComponentCatalog,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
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
    let header_title = if header_rect.width() >= 275 {
        "PROPERTIES INSPECTOR"
    } else {
        "INSPECTOR"
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        TEXT_SECONDARY,
        header_title,
        header_rect.x() + 12,
        header_rect.y() + 8,
        frame,
    )?;

    let amb_c = state.topology.ambient_temp_c();
    let plus_r = Rect::new(
        header_rect.x() + header_rect.width() as i32 - 24,
        header_rect.y() + 5,
        18,
        18,
    );
    let minus_r = Rect::new(plus_r.x() - 78, header_rect.y() + 5, 18, 18);
    let minus_id = WidgetId::AmbientTempMinus;
    let plus_id = WidgetId::AmbientTempPlus;
    theme::draw_control_box(
        canvas,
        minus_r,
        state.hovered_widget == Some(minus_id),
        state.active_widget == Some(minus_id),
        false,
    )?;
    theme::draw_control_box(
        canvas,
        plus_r,
        state.hovered_widget == Some(plus_id),
        state.active_widget == Some(plus_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        TEXT_PRIMARY,
        "-",
        minus_r.x() + 6,
        minus_r.y() + 2,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        TEXT_PRIMARY,
        "+",
        plus_r.x() + 6,
        plus_r.y() + 2,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        ACCENT_CYAN,
        &format!("Amb {amb_c:.0}C"),
        minus_r.x() + 22,
        header_rect.y() + 7,
        frame,
    )?;
    hit_map.push(minus_r, minus_id, WidgetAction::StepAmbientTemp(-1));
    hit_map.push(plus_r, plus_id, WidgetAction::StepAmbientTemp(1));

    let content_rect = Rect::new(
        panel_rect.x() + 1,
        panel_rect.y() + PANEL_HEADER_HEIGHT,
        panel_rect.width().saturating_sub(2),
        panel_rect.height().saturating_sub(PANEL_HEADER_HEIGHT as u32 + 1),
    );
    canvas.set_clip_rect(Some(content_rect));

    let x = content_rect.x() + 12;
    let inner_w = content_rect.width().saturating_sub(24);
    let mut y = content_rect.y() + 10;

    // Case 1: Active placement mode preview
    if let Some(def_id) = state.placement_def_id {
        if let Some(def) = catalog.by_id(def_id) {
            render_placement_inspector(
                canvas,
                x,
                y,
                inner_w,
                def,
                state,
                hit_map,
                fonts,
                text_cache,
                frame,
            )?;
            canvas.set_clip_rect(None);
            return Ok(());
        }
    }

    // Case 2: Selected workspace component
    if let Some(cid) = state.primary_selected_component() {
        if let Some(comp) = state.topology.component(cid) {
            if let Some(def) = catalog.by_id(comp.def_id) {
                render_component_inspector(
                    canvas,
                    x,
                    y,
                    inner_w,
                    comp,
                    def,
                    catalog,
                    state,
                    hit_map,
                    fonts,
                    text_cache,
                    frame,
                )?;
                canvas.set_clip_rect(None);
                return Ok(());
            }
        }
    }

    // Case 3: Selected breadboard
    if let Some(bb_id) = state.primary_selected_breadboard() {
        if let Some(bb) = state.topology.breadboard(bb_id) {
            let id_card = Rect::new(x, y, inner_w, 72);
            theme::draw_panel_frame(canvas, id_card, BG_SURFACE, BORDER_SUBTLE)?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiBold,
                13,
                TEXT_PRIMARY,
                &format!("{} ({})", bb.designator, bb.kind.label()),
                x + 10,
                y + 10,
                frame,
            )?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                11,
                TEXT_SECONDARY,
                &format!(
                    "Origin ({}, {})  |  Rot {} deg  |  {} holes",
                    bb.origin.x,
                    bb.origin.y,
                    bb.rotation.degrees(),
                    bb.holes().len()
                ),
                x + 10,
                y + 30,
                frame,
            )?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiRegular,
                10,
                TEXT_MUTED,
                if bb.kind.has_split_rails() {
                    "830-pt: Center trench + split L/R power rails"
                } else {
                    "400-pt: Center trench + continuous rails"
                },
                x + 10,
                y + 49,
                frame,
            )?;
            y += 80;

            y = render_transform_buttons(canvas, x, y, inner_w, false, true, state, hit_map, fonts, text_cache, frame)?;

            // Independent breadboard position lock control
            let lock_r = Rect::new(x, y, inner_w, 26);
            let lock_id = WidgetId::SelectedLockToggle;
            theme::draw_control_box(
                canvas,
                lock_r,
                state.hovered_widget == Some(lock_id),
                state.active_widget == Some(lock_id),
                bb.locked,
            )?;
            if bb.locked {
                theme::draw_rect_color(canvas, lock_r, ACCENT_AMBER)?;
            }
            let lock_lbl = if bb.locked {
                "Breadboard Locked (Click to Unlock)"
            } else {
                "Lock Breadboard Position"
            };
            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiBold,
                11,
                if bb.locked { ACCENT_AMBER } else { TEXT_PRIMARY },
                lock_lbl,
                lock_r.x() + 10,
                lock_r.y() + 6,
                frame,
            )?;
            hit_map.push(lock_r, lock_id, WidgetAction::ToggleSelectedLock);
            y += 32;

            let exp_r = Rect::new(x, y, inner_w, 26);
            let exp_id = WidgetId::ExplainComponentBtn;
            theme::draw_control_box(
                canvas,
                exp_r,
                state.hovered_widget == Some(exp_id),
                state.active_widget == Some(exp_id),
                state.explain_def_id == Some(bb.kind.def_id()),
            )?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiBold,
                11,
                ACCENT_CYAN,
                "Explain Component",
                exp_r.x() + 10,
                exp_r.y() + 6,
                frame,
            )?;
            hit_map.push(exp_r, exp_id, WidgetAction::OpenComponentExplanation);
            y += 34;

            if let Some(href) = state.inspected_hole.filter(|h| h.board == bb.id) {
                if let Some(hole) = bb.hole(href.hole) {
                    let net_str = state
                        .netlist
                        .net_of_hole(href)
                        .map_or("Uncompiled".to_string(), |nid| {
                            let v = state
                                .transient
                                .last_solution
                                .as_ref()
                                .map_or(0.0, |s| s.net_voltage(nid));
                            format!("Net #{} ({:.3} V)", nid.0, v)
                        });
                    let hc = Rect::new(x, y, inner_w, 58);
                    theme::draw_panel_frame(canvas, hc, BG_SURFACE, ACCENT_CYAN)?;
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoBold,
                        12,
                        ACCENT_CYAN,
                        &format!("Hole {}:{}", bb.designator, hole.label),
                        x + 10,
                        y + 8,
                        frame,
                    )?;
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoRegular,
                        11,
                        TEXT_PRIMARY,
                        &net_str,
                        x + 10,
                        y + 30,
                        frame,
                    )?;
                }
            }
            canvas.set_clip_rect(None);
            return Ok(());
        }
    }

    // Case 4: Selected wire
    if let Some(Selectable::Wire(wid)) = state.selection.first().copied() {
        if let Some(wire) = state.topology.wire(wid) {
            let card = Rect::new(x, y, inner_w, 64);
            theme::draw_panel_frame(canvas, card, BG_SURFACE, BORDER_SUBTLE)?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiBold,
                13,
                TEXT_PRIMARY,
                &format!("Wire W{}", wire.id.0),
                x + 10,
                y + 10,
                frame,
            )?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                11,
                TEXT_SECONDARY,
                &format!(
                    "Color: {}  |  Bends: {}",
                    wire.color.label(),
                    wire.waypoints.len()
                ),
                x + 10,
                y + 34,
                frame,
            )?;
            y += 74;

            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiBold,
                11,
                TEXT_SECONDARY,
                "Wire Insulation Color",
                x,
                y,
                frame,
            )?;
            y += 20;

            for (idx, wc) in WireColor::ALL.iter().enumerate() {
                let sr = Rect::new(x + idx as i32 * 28, y, 22, 22);
                let wid_btn = WidgetId::WireColorBtn(idx);
                let (r, g, b) = wc.rgb();
                theme::fill_rect_color(canvas, sr, Color::RGB(r, g, b))?;
                theme::draw_rect_color(
                    canvas,
                    sr,
                    if wire.color == *wc {
                        TEXT_PRIMARY
                    } else {
                        BORDER_STRONG
                    },
                )?;
                hit_map.push(sr, wid_btn, WidgetAction::SetSelectedWireColor(idx));
            }
            y += 34;

            let del_r = Rect::new(x, y, inner_w, 26);
            theme::draw_control_box(
                canvas,
                del_r,
                state.hovered_widget == Some(WidgetId::DeleteSelected),
                state.active_widget == Some(WidgetId::DeleteSelected),
                false,
            )?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiBold,
                11,
                ACCENT_RED,
                "Delete Wire (Del)",
                del_r.x() + 12,
                del_r.y() + 6,
                frame,
            )?;
            hit_map.push(del_r, WidgetId::DeleteSelected, WidgetAction::DeleteSelected);

            canvas.set_clip_rect(None);
            return Ok(());
        }
    }

    // Case 5: Empty selection (optionally show probed breadboard hole)
    let hint_card = Rect::new(x, y, inner_w, 92);
    theme::draw_panel_frame(canvas, hint_card, BG_SURFACE, BORDER_SUBTLE)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        12,
        TEXT_PRIMARY,
        "No Item Selected",
        x + 10,
        y + 10,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        TEXT_SECONDARY,
        "Click a component in the library",
        x + 10,
        y + 32,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        TEXT_SECONDARY,
        "to place it, or click an item on",
        x + 10,
        y + 48,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        TEXT_SECONDARY,
        "the canvas to edit & inspect.",
        x + 10,
        y + 64,
        frame,
    )?;
    y += 102;

    if let Some(href) = state.inspected_hole {
        if let Some(bb) = state.topology.breadboard(href.board) {
            if let Some(hole) = bb.hole(href.hole) {
                let net_v = state
                    .netlist
                    .net_of_hole(href)
                    .and_then(|nid| state.transient.last_solution.as_ref().map(|s| (nid, s.net_voltage(nid))));
                let hc = Rect::new(x, y, inner_w, 64);
                theme::draw_panel_frame(canvas, hc, BG_SURFACE, ACCENT_CYAN)?;
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    12,
                    ACCENT_CYAN,
                    &format!("Probed Hole: {}:{}", bb.designator, hole.label),
                    x + 10,
                    y + 10,
                    frame,
                )?;
                let line2 = match net_v {
                    Some((nid, v)) => format!("Net #{}  |  {:.3} V", nid.0, v),
                    None => format!("{} strip holes connected", bb.connected_holes(href.hole).len()),
                };
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoRegular,
                    11,
                    TEXT_PRIMARY,
                    &line2,
                    x + 10,
                    y + 34,
                    frame,
                )?;
            }
        }
    }

    canvas.set_clip_rect(None);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render_placement_inspector(
    canvas: &mut WindowCanvas,
    x: i32,
    mut y: i32,
    inner_w: u32,
    def: &pixelcircuit::core::catalog::ComponentDef,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    let id_card = Rect::new(x, y, inner_w, 74);
    theme::draw_panel_frame(canvas, id_card, BG_SURFACE, ACCENT_CYAN)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        ACCENT_CYAN,
        "PLACING FROM LIBRARY",
        x + 10,
        y + 8,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        13,
        TEXT_PRIMARY,
        def.name,
        x + 10,
        y + 24,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        TEXT_SECONDARY,
        &format!(
            "{}  |  Rot {} deg  |  Click canvas to place",
            def.short_code,
            state.placement_rotation.degrees()
        ),
        x + 10,
        y + 48,
        frame,
    )?;
    y += 84;

    let btn_w = (inner_w.saturating_sub(6)) / 2;
    let ccw_rect = Rect::new(x, y, btn_w, 26);
    let cw_rect = Rect::new(x + btn_w as i32 + 6, y, btn_w, 26);
    theme::draw_control_box(
        canvas,
        ccw_rect,
        state.hovered_widget == Some(WidgetId::RotateCcw),
        state.active_widget == Some(WidgetId::RotateCcw),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        TEXT_PRIMARY,
        "Rotate -90",
        ccw_rect.x() + 14,
        ccw_rect.y() + 6,
        frame,
    )?;
    hit_map.push(ccw_rect, WidgetId::RotateCcw, WidgetAction::RotateCcw);

    theme::draw_control_box(
        canvas,
        cw_rect,
        state.hovered_widget == Some(WidgetId::RotateCw),
        state.active_widget == Some(WidgetId::RotateCw),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        TEXT_PRIMARY,
        "Rotate +90 (R)",
        cw_rect.x() + 10,
        cw_rect.y() + 6,
        frame,
    )?;
    hit_map.push(cw_rect, WidgetId::RotateCw, WidgetAction::RotateCw);
    y += 34;

    let exp_r = Rect::new(x, y, inner_w, 26);
    let exp_id = WidgetId::ExplainComponentBtn;
    theme::draw_control_box(
        canvas,
        exp_r,
        state.hovered_widget == Some(exp_id),
        state.active_widget == Some(exp_id),
        state.explain_def_id == Some(def.id),
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        ACCENT_CYAN,
        "Explain Component",
        exp_r.x() + 10,
        exp_r.y() + 6,
        frame,
    )?;
    hit_map.push(exp_r, exp_id, WidgetAction::OpenComponentExplanation);
    y += 34;

    if def.electrical.model == ElectricalModelKind::DcMotor {
        let rpm_nom = def
            .electrical
            .params
            .iter()
            .find(|p| p.key == "rpm_nominal")
            .map_or(6000.0, |p| p.default_value);
        let v_nom = def
            .electrical
            .params
            .iter()
            .find(|p| p.key == "v_nominal")
            .map_or(6.0, |p| p.default_value);
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            10,
            ACCENT_CYAN,
            &format!("Rated: {rpm_nom:.0} RPM @ {v_nom:.1} V"),
            x,
            y,
            frame,
        )?;
        y += 18;
    }

    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        TEXT_MUTED,
        def.description,
        x,
        y,
        frame,
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render_component_inspector(
    canvas: &mut WindowCanvas,
    x: i32,
    mut y: i32,
    inner_w: u32,
    comp: &pixelcircuit::core::topology::ComponentInstance,
    def: &pixelcircuit::core::catalog::ComponentDef,
    catalog: &ComponentCatalog,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    let support = def.electrical.model.support_level();
    let support_col = match support {
        SimSupportLevel::Full => ACCENT_GREEN,
        SimSupportLevel::Simplified => ACCENT_AMBER,
        SimSupportLevel::Unsupported => TEXT_MUTED,
    };

    // Identity card
    let id_card = Rect::new(x, y, inner_w, 72);
    theme::draw_panel_frame(canvas, id_card, BG_SURFACE, BORDER_SUBTLE)?;

    let badge = Rect::new(x + 10, y + 10, 46, 24);
    theme::draw_panel_frame(canvas, badge, BG_INPUT, ACCENT_BLUE)?;
    let (bw, _) = text_cache.measure(fonts, FontRole::MonoBold, 11, &comp.designator)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        ACCENT_CYAN,
        &comp.designator,
        badge.x() + (46 - bw as i32) / 2,
        badge.y() + 6,
        frame,
    )?;

    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        13,
        TEXT_PRIMARY,
        def.name,
        x + 64,
        y + 10,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        TEXT_SECONDARY,
        &format!(
            "Grid ({}, {})  |  {} deg  |  {}",
            comp.origin.x,
            comp.origin.y,
            comp.rotation.degrees(),
            def.category.label()
        ),
        x + 64,
        y + 28,
        frame,
    )?;
    let status_line = if comp.damaged {
        "FAILED (Burned Out / Open)".to_string()
    } else {
        format!(
            "{} | {}",
            def.datasheet.fidelity.short_label(),
            def.datasheet.identity.part_number
        )
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        if comp.damaged { ACCENT_RED } else { support_col },
        &status_line,
        x + 10,
        y + 49,
        frame,
    )?;
    y += 80;

    let is_permanent_psu = comp.def_id == "bench_power_supply";
    y = render_transform_buttons(
        canvas,
        x,
        y,
        inner_w,
        !is_permanent_psu,
        !is_permanent_psu,
        state,
        hit_map,
        fonts,
        text_cache,
        frame,
    )?;

    // Individual component lock control (attaches to host breadboard when locked)
    let lock_r = Rect::new(x, y, inner_w, 26);
    let lock_id = WidgetId::SelectedLockToggle;
    theme::draw_control_box(
        canvas,
        lock_r,
        state.hovered_widget == Some(lock_id),
        state.active_widget == Some(lock_id),
        comp.locked,
    )?;
    if comp.locked {
        theme::draw_rect_color(canvas, lock_r, ACCENT_AMBER)?;
    }
    let host_bb_name = comp
        .locked_board
        .or_else(|| state.topology.component_host_breadboard(comp.id, catalog))
        .and_then(|bid| state.topology.breadboard(bid))
        .map(|bb| bb.designator.as_str());
    let lock_lbl = if comp.locked {
        match host_bb_name {
            Some(bb_name) => format!("Locked to {bb_name} (Click to Unlock)"),
            None => "Position Locked (Click to Unlock)".to_string(),
        }
    } else {
        match host_bb_name {
            Some(bb_name) => format!("Lock Component to {bb_name}"),
            None => "Lock Component Position".to_string(),
        }
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        if comp.locked { ACCENT_AMBER } else { TEXT_PRIMARY },
        &lock_lbl,
        lock_r.x() + 10,
        lock_r.y() + 6,
        frame,
    )?;
    hit_map.push(lock_r, lock_id, WidgetAction::ToggleSelectedLock);
    y += 32;

    let exp_r = Rect::new(x, y, inner_w, 26);
    let exp_id = WidgetId::ExplainComponentBtn;
    theme::draw_control_box(
        canvas,
        exp_r,
        state.hovered_widget == Some(exp_id),
        state.active_widget == Some(exp_id),
        state.explain_def_id == Some(comp.def_id),
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        ACCENT_CYAN,
        "Explain Component",
        exp_r.x() + 10,
        exp_r.y() + 6,
        frame,
    )?;
    hit_map.push(exp_r, exp_id, WidgetAction::OpenComponentExplanation);
    y += 32;

    // Component scale slider (when size scaling is supported for this part)
    if let Some((min_s, max_s)) = size_scale_bounds(def.electrical.model, def.footprint.pins.len())
    {
        let size_r = Rect::new(x, y, inner_w, 26);
        theme::draw_panel_frame(canvas, size_r, BG_SURFACE, BORDER_SUBTLE)?;
        let scale_now = clamp_size_scale(
            def.electrical.model,
            def.footprint.pins.len(),
            comp.size_scale,
        );
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            11,
            TEXT_SECONDARY,
            "Size",
            size_r.x() + 8,
            size_r.y() + 6,
            frame,
        )?;

        let val_str = format!("{scale_now:.2}x");
        let (vw, _) = text_cache.measure(fonts, FontRole::MonoBold, 11, &val_str)?;
        let val_x = size_r.x() + size_r.width() as i32 - vw as i32 - 8;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            ACCENT_CYAN,
            &val_str,
            val_x,
            size_r.y() + 6,
            frame,
        )?;

        let minus_r = Rect::new(size_r.x() + 40, size_r.y() + 4, 18, 18);
        let plus_r = Rect::new(val_x - 24, size_r.y() + 4, 18, 18);
        let track_x = minus_r.x() + minus_r.width() as i32 + 5;
        let track_w = (plus_r.x() - 5 - track_x).max(16) as u32;
        let slider_hit = Rect::new(track_x, size_r.y() + 4, track_w, 18);
        let track_r = Rect::new(track_x, size_r.y() + 10, track_w, 6);

        theme::draw_control_box(
            canvas,
            minus_r,
            state.hovered_widget == Some(WidgetId::SelectedSizeStep(-1)),
            state.active_widget == Some(WidgetId::SelectedSizeStep(-1)),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_PRIMARY,
            "-",
            minus_r.x() + 5,
            minus_r.y() + 2,
            frame,
        )?;
        hit_map.push(
            minus_r,
            WidgetId::SelectedSizeStep(-1),
            WidgetAction::StepSelectedSize(-1),
        );

        theme::draw_control_box(
            canvas,
            plus_r,
            state.hovered_widget == Some(WidgetId::SelectedSizeStep(1)),
            state.active_widget == Some(WidgetId::SelectedSizeStep(1)),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_PRIMARY,
            "+",
            plus_r.x() + 5,
            plus_r.y() + 2,
            frame,
        )?;
        hit_map.push(
            plus_r,
            WidgetId::SelectedSizeStep(1),
            WidgetAction::StepSelectedSize(1),
        );

        theme::draw_panel_frame(canvas, track_r, BG_INPUT, BORDER_SUBTLE)?;
        let frac = ((scale_now - min_s) / (max_s - min_s).max(0.01)).clamp(0.0, 1.0);
        let fill_w = ((track_w as f32) * frac).round() as u32;
        if fill_w > 0 {
            theme::fill_rect_color(
                canvas,
                Rect::new(track_r.x(), track_r.y(), fill_w, track_r.height()),
                ACCENT_BLUE,
            )?;
        }
        let knob_x = track_r.x() + (fill_w as i32).clamp(3, track_w as i32 - 3) - 4;
        theme::draw_panel_frame(
            canvas,
            Rect::new(knob_x, size_r.y() + 6, 8, 14),
            if state.hovered_widget == Some(WidgetId::SelectedSizeSlider) {
                ACCENT_CYAN
            } else {
                TEXT_PRIMARY
            },
            BORDER_STRONG,
        )?;
        hit_map.push(
            slider_hit,
            WidgetId::SelectedSizeSlider,
            WidgetAction::StartSizeSliderDrag(true),
        );
        y += 32;
    }

    // Live electrical measurements, stress rating & damage card
    if support == SimSupportLevel::Unsupported {
        let warn_r = Rect::new(x, y, inner_w, 42);
        theme::draw_panel_frame(canvas, warn_r, BG_INPUT, ACCENT_AMBER)?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            10,
            ACCENT_AMBER,
            "Unsupported in solver (no electrical model/firmware).",
            x + 8,
            y + 14,
            frame,
        )?;
        y += 50;
    } else {
        let reading = state
            .transient
            .last_solution
            .as_ref()
            .and_then(|s| s.component_readings.get(&comp.id));
        let ambient = state.topology.ambient_temp_c();
        let eff_th = def.datasheet.thermal.as_ref().map(|th| {
            effective_thermal_ratings(
                def.electrical.model,
                &comp.params,
                def.electrical.max_power_watts,
                th,
            )
        });
        let stress = reading
            .and_then(|r| {
                compute_component_stress_thermal(
                    def.electrical.model,
                    &comp.params,
                    def.electrical.max_power_watts,
                    r.voltage_drop,
                    r.current_amps,
                    r.power_watts,
                    comp.damage,
                    comp.damaged,
                    comp.temp_c,
                    ambient,
                    eff_th.as_ref(),
                )
            })
            .or_else(|| {
                if comp.damaged {
                    compute_component_stress_thermal(
                        def.electrical.model,
                        &comp.params,
                        def.electrical.max_power_watts,
                        0.0,
                        0.0,
                        0.0,
                        comp.damage,
                        true,
                        comp.temp_c,
                        ambient,
                        eff_th.as_ref(),
                    )
                } else {
                    None
                }
            });
        let damaged_any = state.topology.components().iter().any(|c| c.damaged || c.damage > 0.0);

        let is_motor = matches!(def.electrical.model, ElectricalModelKind::DcMotor);
        let reg_telem = reading.and_then(|r| r.reg_status);

        if reading.is_some()
            || stress.is_some()
            || comp.damaged
            || comp.damage > 0.0
            || is_motor
            || eff_th.is_some()
        {
            let show_repair_row = comp.damaged || comp.damage > 0.0 || damaged_any;
            let has_extra_line = comp.damaged
                || stress.as_ref().is_some_and(|s| s.reverse_polarity)
                || reading.is_some_and(|r| r.current_limited || r.over_current_limit || matches!(def.electrical.model, ElectricalModelKind::Led(_)));
            let mut card_h = 46u32;
            if eff_th.is_some() {
                card_h += 16;
            }
            if is_motor {
                card_h += 16;
            }
            if let Some(rs) = reg_telem {
                card_h += if rs.is_switching { 48 } else { 16 };
                if rs.cap_issue.is_some() {
                    card_h += 16;
                }
            }
            if stress.is_some() {
                card_h += 24;
            }
            if has_extra_line {
                card_h += 16;
            }
            if show_repair_row {
                card_h += 28;
            }

            let border_col = if comp.damaged {
                ACCENT_RED
            } else if let Some(ref st) = stress {
                match st.level {
                    StressLevel::Safe => BORDER_SUBTLE,
                    StressLevel::HighStress => ACCENT_AMBER,
                    StressLevel::Overloaded | StressLevel::Damaged => ACCENT_RED,
                }
            } else {
                BORDER_SUBTLE
            };

            let m_card = Rect::new(x, y, inner_w, card_h);
            theme::draw_panel_frame(canvas, m_card, BG_INPUT, border_col)?;

            let mut cy = y + 7;
            if let Some(r) = reading {
                let line1 = format!(
                    "V: {}   I: {}",
                    format_engineering(r.voltage_drop, ParamUnit::Volts),
                    format_engineering(r.current_amps, ParamUnit::Amps)
                );
                text_cache.draw(canvas, fonts, FontRole::MonoBold, 11, TEXT_PRIMARY, &line1, x + 8, cy, frame)?;
                cy += 17;
                let power_txt = if eff_th.is_some() {
                    format!(
                        "P: {}  |  Temp: {:.1}C",
                        format_engineering(r.power_watts, ParamUnit::Watts),
                        comp.temp_c
                    )
                } else {
                    format!("Power: {}", format_engineering(r.power_watts, ParamUnit::Watts))
                };
                let power_col = eff_th
                    .as_ref()
                    .map_or(TEXT_SECONDARY, |th| thermal_temp_color(comp.temp_c, ambient, th));
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoRegular,
                    10,
                    power_col,
                    &power_txt,
                    x + 8,
                    cy,
                    frame,
                )?;
                cy += 16;
                if let Some(ref th) = eff_th {
                    let p_der = def.electrical.max_power_watts.map(|p_nom| {
                        let p_rated = if matches!(def.electrical.model, ElectricalModelKind::Resistor) {
                            comp.param("power_rating").unwrap_or(p_nom)
                        } else {
                            p_nom
                        };
                        derated_max_power_watts(p_rated, ambient, th)
                    });
                    let est_tag = if th.provenance == ThermalProvenance::GenericEstimated {
                        " (Est)"
                    } else {
                        ""
                    };
                    let th_detail = match (th.t_junction_max_c, p_der) {
                        (Some(tj_max), Some(pd)) => format!(
                            "Amb {:.0}C | TjMax {:.0}C | Pmax {}{}",
                            ambient,
                            tj_max,
                            format_engineering(pd, ParamUnit::Watts),
                            est_tag
                        ),
                        (Some(tj_max), None) => {
                            format!("Amb {:.0}C | TjMax {:.0}C{}", ambient, tj_max, est_tag)
                        }
                        (None, Some(pd)) => format!(
                            "Amb {:.0}C | Pmax {}{}",
                            ambient,
                            format_engineering(pd, ParamUnit::Watts),
                            est_tag
                        ),
                        (None, None) => format!("Amb {:.0}C{}", ambient, est_tag),
                    };
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoRegular,
                        10,
                        TEXT_MUTED,
                        &th_detail,
                        x + 8,
                        cy,
                        frame,
                    )?;
                    cy += 16;
                }
                if is_motor {
                    let rated_rpm = comp.param("rpm_nominal").unwrap_or(6000.0);
                    let sim_rpm = if comp.damaged { 0.0 } else { r.motor_rpm };
                    let (rpm_txt, rpm_col) = if comp.damaged {
                        (
                            format!("Sim: 0 RPM (Damaged) | Rated: {rated_rpm:.0} RPM"),
                            ACCENT_RED,
                        )
                    } else if sim_rpm.abs() < 1.0 {
                        (
                            format!("Sim: 0 RPM (Stopped) | Rated: {rated_rpm:.0} RPM"),
                            TEXT_SECONDARY,
                        )
                    } else {
                        let dir = if sim_rpm >= 0.0 { "CW" } else { "CCW" };
                        (
                            format!(
                                "Sim: {:.0} RPM ({dir}) | Rated: {rated_rpm:.0} RPM",
                                sim_rpm.abs()
                            ),
                            ACCENT_CYAN,
                        )
                    };
                    text_cache.draw(canvas, fonts, FontRole::MonoBold, 10, rpm_col, &rpm_txt, x + 8, cy, frame)?;
                    cy += 16;
                }
                if let Some(rs) = reg_telem {
                    let mode_col = if rs.thermal_shutdown {
                        ACCENT_RED
                    } else if rs.current_limited || rs.in_dropout {
                        ACCENT_AMBER
                    } else {
                        ACCENT_CYAN
                    };
                    let reg_txt = format!(
                        "{} | Vout {:.2}V | Iq {}",
                        rs.mode.label(),
                        rs.v_out,
                        format_engineering(rs.i_q_amps, ParamUnit::Amps)
                    );
                    text_cache.draw(canvas, fonts, FontRole::MonoBold, 10, mode_col, &reg_txt, x + 8, cy, frame)?;
                    cy += 16;
                    if rs.is_switching {
                        let d_pct = rs.duty_cycle.unwrap_or(0.0) * 100.0;
                        let f_khz = rs.f_sw_hz.unwrap_or(0.0) / 1000.0;
                        let mode_tag = if rs.is_dcm { "DCM" } else { "CCM" };
                        let sw_line1 = format!(
                            "Avg Buck ({mode_tag}) | D={d_pct:.0}% fsw={f_khz:.0}kHz"
                        );
                        text_cache.draw(canvas, fonts, FontRole::MonoRegular, 10, TEXT_SECONDARY, &sw_line1, x + 8, cy, frame)?;
                        cy += 16;
                        let il = rs.inductor_current_a.unwrap_or(0.0);
                        let di = rs.ripple_i_pp_a.unwrap_or(0.0);
                        let dv_mv = rs.ripple_v_pp_v.unwrap_or(0.0) * 1000.0;
                        let eff_pct = rs.efficiency.unwrap_or(0.0) * 100.0;
                        let sw_line2 = format!(
                            "IL={il:.2}A (dI={di:.2}A) dV={dv_mv:.1}mV eff={eff_pct:.0}%"
                        );
                        text_cache.draw(canvas, fonts, FontRole::MonoRegular, 10, ACCENT_CYAN, &sw_line2, x + 8, cy, frame)?;
                        cy += 16;
                    }
                    if let Some(issue) = rs.cap_issue {
                        text_cache.draw(
                            canvas,
                            fonts,
                            FontRole::MonoBold,
                            10,
                            ACCENT_AMBER,
                            &format!("Cap: {issue}"),
                            x + 8,
                            cy,
                            frame,
                        )?;
                        cy += 16;
                    }
                }
            } else {
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    11,
                    if comp.damaged { ACCENT_RED } else { TEXT_SECONDARY },
                    if comp.damaged {
                        "Component Burned Out (Open Circuit)"
                    } else {
                        "Run simulation for live readings"
                    },
                    x + 8,
                    cy,
                    frame,
                )?;
                cy += 22;
                if let Some(ref th) = eff_th {
                    let est_tag = if th.provenance == ThermalProvenance::GenericEstimated {
                        " (Est)"
                    } else {
                        ""
                    };
                    let th_line = if let Some(tj_max) = th.t_junction_max_c {
                        format!(
                            "Temp: {:.1}C / {:.0}C max | Amb {:.0}C{}",
                            comp.temp_c, tj_max, ambient, est_tag
                        )
                    } else {
                        format!("Temp: {:.1}C | Amb {:.0}C{}", comp.temp_c, ambient, est_tag)
                    };
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoRegular,
                        10,
                        thermal_temp_color(comp.temp_c, ambient, th),
                        &th_line,
                        x + 8,
                        cy,
                        frame,
                    )?;
                    cy += 16;
                }
                if is_motor {
                    let rated_rpm = comp.param("rpm_nominal").unwrap_or(6000.0);
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoRegular,
                        10,
                        ACCENT_CYAN,
                        &format!("Rated: {rated_rpm:.0} RPM  |  Sim: -- RPM"),
                        x + 8,
                        cy,
                        frame,
                    )?;
                    cy += 16;
                }
            }

            if let Some(ref st) = stress {
                let st_col = match st.level {
                    StressLevel::Safe => ACCENT_GREEN,
                    StressLevel::HighStress => ACCENT_AMBER,
                    StressLevel::Overloaded | StressLevel::Damaged => ACCENT_RED,
                };
                let stress_txt = format!("Stress: {} ({})", st.summary_label, st.percent_label);
                text_cache.draw(canvas, fonts, FontRole::MonoBold, 10, st_col, &stress_txt, x + 8, cy, frame)?;
                cy += 14;

                // Damage accumulation gauge
                let dmg_frac = (comp.damage as f32).clamp(0.0, 1.0);
                let bar_w = inner_w.saturating_sub(16);
                let bar_r = Rect::new(x + 8, cy, bar_w, 6);
                theme::draw_panel_frame(canvas, bar_r, BG_SURFACE, BORDER_SUBTLE)?;
                let fill_w = ((bar_w as f32) * dmg_frac).round() as u32;
                if fill_w > 0 {
                    theme::fill_rect_color(
                        canvas,
                        Rect::new(bar_r.x() + 1, bar_r.y() + 1, fill_w.saturating_sub(1), 4),
                        if comp.damaged { ACCENT_RED } else { ACCENT_AMBER },
                    )?;
                }
                cy += 10;
            }

            if comp.damaged {
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    10,
                    ACCENT_RED,
                    "DAMAGED: Acts as open circuit until repaired",
                    x + 8,
                    cy,
                    frame,
                )?;
                cy += 16;
            } else if stress.as_ref().is_some_and(|s| s.reverse_polarity) {
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    10,
                    ACCENT_RED,
                    "REVERSE POLARITY: Overload danger!",
                    x + 8,
                    cy,
                    frame,
                )?;
                cy += 16;
            } else if let Some(r) = reading {
                if r.current_limited {
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoBold,
                        10,
                        ACCENT_AMBER,
                        "CC MODE: Output voltage folded back to I limit",
                        x + 8,
                        cy,
                        frame,
                    )?;
                    cy += 16;
                } else if r.reg_status.is_some_and(|rs| rs.thermal_shutdown) {
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoBold,
                        10,
                        ACCENT_RED,
                        "THERMAL SHUTDOWN: Output off until <=135C",
                        x + 8,
                        cy,
                        frame,
                    )?;
                    cy += 16;
                } else if r.over_current_limit {
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoBold,
                        10,
                        ACCENT_RED,
                        "OVERLOAD: Exceeding safe rating!",
                        x + 8,
                        cy,
                        frame,
                    )?;
                    cy += 16;
                } else if matches!(def.electrical.model, ElectricalModelKind::Led(_)) {
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoRegular,
                        10,
                        ACCENT_GREEN,
                        &format!("Luminance: {:.0}%", (r.led_brightness * 100.0).min(150.0)),
                        x + 8,
                        cy,
                        frame,
                    )?;
                    cy += 16;
                }
            }

            if show_repair_row {
                let half_w = (inner_w.saturating_sub(22)) / 2;
                if comp.damaged || comp.damage > 0.0 {
                    let rep_r = Rect::new(x + 8, cy, if damaged_any { half_w } else { inner_w.saturating_sub(16) }, 22);
                    let rep_id = WidgetId::RepairSelectedComponent;
                    theme::draw_control_box(
                        canvas,
                        rep_r,
                        state.hovered_widget == Some(rep_id),
                        state.active_widget == Some(rep_id),
                        false,
                    )?;
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::UiBold,
                        10,
                        ACCENT_GREEN,
                        "Repair Part",
                        rep_r.x() + 10,
                        rep_r.y() + 4,
                        frame,
                    )?;
                    hit_map.push(rep_r, rep_id, WidgetAction::RepairSelectedComponent);
                }
                if damaged_any {
                    let all_x = if comp.damaged || comp.damage > 0.0 { x + 14 + half_w as i32 } else { x + 8 };
                    let all_w = if comp.damaged || comp.damage > 0.0 { half_w } else { inner_w.saturating_sub(16) };
                    let all_r = Rect::new(all_x, cy, all_w, 22);
                    let all_id = WidgetId::RepairAllDamaged;
                    theme::draw_control_box(
                        canvas,
                        all_r,
                        state.hovered_widget == Some(all_id),
                        state.active_widget == Some(all_id),
                        false,
                    )?;
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::UiBold,
                        10,
                        ACCENT_CYAN,
                        "Repair All",
                        all_r.x() + 10,
                        all_r.y() + 4,
                        frame,
                    )?;
                    hit_map.push(all_r, all_id, WidgetAction::RepairAllDamaged);
                }
            }
            y += card_h as i32 + 8;
        }
    }

    if matches!(def.electrical.model, ElectricalModelKind::ArduinoUnoR3) {
        let rt = state.transient.uno_runtimes.get(&comp.id);
        let prog = state.topology.mcu_program(comp.id);
        let card_h = 132u32;
        let card_r = Rect::new(x, y, inner_w, card_h);
        let any_fault = rt.is_some_and(|u| {
            u.power_source.is_fault()
                || u.usb_polyfuse_tripped
                || u.total_pin_current_ma > 200.0
                || u.pin_snapshots
                    .iter()
                    .any(|p| p.overcurrent || p.overvoltage)
        });
        theme::draw_panel_frame(
            canvas,
            card_r,
            BG_INPUT,
            if any_fault { ACCENT_RED } else { ACCENT_CYAN },
        )?;
        let mut cy = y + 6;
        if let Some(u) = rt {
            let mode_str = match u.power_source {
                UnoPowerSource::Unpowered => "UNPOWERED",
                UnoPowerSource::FaultOvervoltage => "OVERVOLT",
                UnoPowerSource::FaultReversePolarity => "REV POL",
                UnoPowerSource::Brownout => "BROWNOUT",
                _ => {
                    if u.in_hardware_reset {
                        if u.vcc_volts < UNO_BOD_VOLTS {
                            "BROWNOUT"
                        } else {
                            "RESET"
                        }
                    } else {
                        match u.run_mode {
                            UnoRunMode::Running => "RUN",
                            UnoRunMode::Paused => "PAUSED",
                            UnoRunMode::Stopped => "STOPPED",
                        }
                    }
                }
            };
            let mode_col = if u.power_source.is_fault() || u.usb_polyfuse_tripped {
                ACCENT_RED
            } else if u.power_source == UnoPowerSource::Unpowered {
                TEXT_MUTED
            } else if u.in_hardware_reset
                || u.power_source == UnoPowerSource::Brownout
                || u.run_mode == UnoRunMode::Stopped
            {
                ACCENT_AMBER
            } else {
                ACCENT_GREEN
            };
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoBold,
                10,
                mode_col,
                &format!(
                    "ATmega328P [{mode_str}]  PC:0x{:04X}  L:{}",
                    u.cpu.pc * 2,
                    if u.l_led_on { "ON" } else { "OFF" }
                ),
                x + 8,
                cy,
                frame,
            )?;
            cy += 15;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                10,
                TEXT_PRIMARY,
                &format!(
                    "USB:{:.2}V 5V:{:.2}V 3V3:{:.2}V VIN:{:.2}V",
                    u.v_usb_volts, u.vcc_volts, u.v_3v3_volts, u.v_in_volts
                ),
                x + 8,
                cy,
                frame,
            )?;
            cy += 15;
            let src_line = if u.usb_polyfuse_tripped {
                format!(
                    "Src: {} | USB PTC (>500mA) TRIPPED",
                    u.power_source.label()
                )
            } else {
                format!(
                    "Src: {} | I_brd:{:.1}mA",
                    u.power_source.label(),
                    u.board_current_ma
                )
            };
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                10,
                if u.usb_polyfuse_tripped || u.power_source.is_fault() {
                    ACCENT_RED
                } else {
                    TEXT_SECONDARY
                },
                &src_line,
                x + 8,
                cy,
                frame,
            )?;
            cy += 15;
            let gpio_col = if any_fault { ACCENT_RED } else { ACCENT_CYAN };
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                10,
                gpio_col,
                &format!(
                    "Cycles: {}  |  GPIO: {:.1}mA",
                    u.cpu.cycles, u.total_pin_current_ma
                ),
                x + 8,
                cy,
                frame,
            )?;
            cy += 15;
            let active_pins: Vec<String> = u
                .pin_snapshots
                .iter()
                .enumerate()
                .filter(|(_, p)| !matches!(p.driver, McuGpioDriver::HighZ) || p.overcurrent)
                .take(4)
                .map(|(idx, p)| {
                    format!(
                        "{}={:.1}V({:.0}mA)",
                        UnoR3Runtime::pin_label(idx),
                        p.net_volts,
                        p.current_ma
                    )
                })
                .collect();
            let pin_line = if u.power_source == UnoPowerSource::Unpowered {
                "Wire USB 5V, +5V, or VIN + GND".to_string()
            } else if active_pins.is_empty() {
                format!(
                    "Firmware: {} ({} words)",
                    prog.map_or("Blink D13", |p| p.example_id.as_deref().unwrap_or("Custom")),
                    u.cpu.firmware_words
                )
            } else {
                active_pins.join(" ")
            };
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                10,
                if any_fault { ACCENT_RED } else { TEXT_SECONDARY },
                &pin_line,
                x + 8,
                cy,
                frame,
            )?;
        } else {
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoBold,
                10,
                ACCENT_CYAN,
                "ATmega328P Ready (16 MHz, BOD 2.7V)",
                x + 8,
                cy,
                frame,
            )?;
            cy += 15;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                10,
                TEXT_SECONDARY,
                &format!(
                    "Sketch: {} (Run sim + wire power)",
                    prog.and_then(|p| p.example_id.as_deref()).unwrap_or("blink_d13")
                ),
                x + 8,
                cy,
                frame,
            )?;
        }
        let btn_r = Rect::new(x + 8, y + card_h as i32 - 28, inner_w.saturating_sub(16), 22);
        let btn_id = WidgetId::BottomTabBtn(BottomTab::Arduino);
        theme::draw_control_box(
            canvas,
            btn_r,
            state.hovered_widget == Some(btn_id),
            state.active_widget == Some(btn_id),
            state.bottom_tab == BottomTab::Arduino,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiBold,
            10,
            ACCENT_CYAN,
            "Open Arduino IDE / Serial Monitor",
            btn_r.x() + 12,
            btn_r.y() + 4,
            frame,
        )?;
        hit_map.push(btn_r, btn_id, WidgetAction::SelectBottomTab(BottomTab::Arduino));
        y += card_h as i32 + 8;
    }

    // Inspector tabs (Parameters | Pinout)
    let tab_w = (inner_w.saturating_sub(4)) / 2;
    for (idx, tab) in InspectorTab::ALL.iter().enumerate() {
        let tr = Rect::new(x + idx as i32 * (tab_w as i32 + 4), y, tab_w, 26);
        let tid = WidgetId::InspectorTabBtn(*tab);
        let selected = state.inspector_tab == *tab;
        theme::draw_control_box(
            canvas,
            tr,
            state.hovered_widget == Some(tid),
            state.active_widget == Some(tid),
            selected,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            if selected {
                FontRole::UiBold
            } else {
                FontRole::UiRegular
            },
            12,
            if selected { TEXT_PRIMARY } else { TEXT_SECONDARY },
            tab.label(),
            tr.x() + 14,
            tr.y() + 6,
            frame,
        )?;
        hit_map.push(tr, tid, WidgetAction::SelectInspectorTab(*tab));
    }
    y += 34;

    match state.inspector_tab {
        InspectorTab::Parameters => {
            if def.electrical.params.is_empty() {
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::UiRegular,
                    12,
                    TEXT_MUTED,
                    "No configurable parameters.",
                    x + 2,
                    y + 4,
                    frame,
                )?;
            } else {
                for (p_idx, spec) in def.electrical.params.iter().enumerate() {
                    let row = Rect::new(x, y, inner_w, 54);
                    theme::draw_panel_frame(canvas, row, BG_SURFACE, BORDER_SUBTLE)?;

                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::UiRegular,
                        11,
                        TEXT_SECONDARY,
                        spec.label,
                        row.x() + 8,
                        row.y() + 5,
                        frame,
                    )?;

                    let cur_val = comp.param(spec.key).unwrap_or(spec.default_value);
                    if spec.unit == ParamUnit::Boolean {
                        let closed = cur_val >= 0.5;
                        let sw_rect = Rect::new(row.x() + 8, row.y() + 24, inner_w.saturating_sub(16), 22);
                        let sw_id = WidgetId::SwitchToggle(p_idx);
                        theme::draw_control_box(
                            canvas,
                            sw_rect,
                            state.hovered_widget == Some(sw_id),
                            state.active_widget == Some(sw_id),
                            closed,
                        )?;
                        text_cache.draw(
                            canvas,
                            fonts,
                            FontRole::MonoBold,
                            11,
                            if closed { ACCENT_GREEN } else { TEXT_SECONDARY },
                            if closed { "CLOSED / ON  (Click to toggle)" } else { "OPEN / OFF  (Click to toggle)" },
                            sw_rect.x() + 10,
                            sw_rect.y() + 4,
                            frame,
                        )?;
                        hit_map.push(sw_rect, sw_id, WidgetAction::ToggleSwitchParam(p_idx));
                    } else {
                        let editing = state
                            .param_edit
                            .as_ref()
                            .filter(|e| e.component_id == comp.id && e.param_idx == p_idx);
                        let edit_w = inner_w.saturating_sub(96);
                        let edit_rect = Rect::new(row.x() + 8, row.y() + 23, edit_w, 24);
                        let edit_id = WidgetId::ParamEditBox(p_idx);
                        let border = if editing.is_some() {
                            BORDER_FOCUS
                        } else if state.hovered_widget == Some(edit_id) {
                            BORDER_STRONG
                        } else {
                            BORDER_SUBTLE
                        };
                        theme::draw_panel_frame(canvas, edit_rect, BG_INPUT, border)?;
                        hit_map.push(edit_rect, edit_id, WidgetAction::StartParamEdit(p_idx));

                        let val_str = if let Some(ed) = editing {
                            ed.buffer.clone()
                        } else {
                            format_engineering(cur_val, spec.unit)
                        };
                        let (tw, _) = text_cache.draw(
                            canvas,
                            fonts,
                            FontRole::MonoBold,
                            11,
                            TEXT_PRIMARY,
                            &val_str,
                            edit_rect.x() + 6,
                            edit_rect.y() + 5,
                            frame,
                        )?;
                        if editing.is_some() && (frame / 30) % 2 == 0 {
                            canvas.set_draw_color(ACCENT_CYAN);
                            let cx = (edit_rect.x() + 7 + tw as i32)
                                .min(edit_rect.x() + edit_rect.width() as i32 - 4);
                            canvas.draw_line(
                                Point::new(cx, edit_rect.y() + 4),
                                Point::new(cx, edit_rect.y() + 19),
                            )?;
                        }

                        let rx = row.x() + row.width() as i32 - 8;
                        let reset_r = Rect::new(rx - 22, row.y() + 24, 22, 22);
                        let plus_r = Rect::new(rx - 48, row.y() + 24, 22, 22);
                        let minus_r = Rect::new(rx - 74, row.y() + 24, 22, 22);
                        for (rect, id, label, action) in [
                            (minus_r, WidgetId::ParamMinus(p_idx), "-", WidgetAction::StepParam(p_idx, -1)),
                            (plus_r, WidgetId::ParamPlus(p_idx), "+", WidgetAction::StepParam(p_idx, 1)),
                            (reset_r, WidgetId::ParamReset(p_idx), "R", WidgetAction::ResetParam(p_idx)),
                        ] {
                            theme::draw_control_box(
                                canvas,
                                rect,
                                state.hovered_widget == Some(id),
                                state.active_widget == Some(id),
                                false,
                            )?;
                            text_cache.draw(
                                canvas,
                                fonts,
                                FontRole::MonoBold,
                                11,
                                TEXT_PRIMARY,
                                label,
                                rect.x() + 7,
                                rect.y() + 4,
                                frame,
                            )?;
                            hit_map.push(rect, id, action);
                        }
                    }
                    y += 58;
                }
            }
        }
        InspectorTab::Pinout => {
            let wpins = def.footprint.world_pins_scaled(comp.origin, comp.rotation, comp.size_scale);
            for wp in wpins {
                let row = Rect::new(x, y, inner_w, 36);
                theme::draw_panel_frame(canvas, row, BG_SURFACE, BORDER_SUBTLE)?;
                let term = TerminalRef::new(comp.id, wp.id);
                let ep = def.electrical.pins.iter().find(|p| p.pin_id == wp.id);
                let role = ep.map_or("Pin", |e| e.role);
                let net_desc = match state.netlist.net_of(term) {
                    Some(nid) => {
                        let v = state
                            .transient
                            .last_solution
                            .as_ref()
                            .map_or(0.0, |s| s.net_voltage(nid));
                        let net = state.netlist.net(nid);
                        let isl = net.and_then(|n| n.island_id);
                        if net.is_some_and(|n| n.is_ground) {
                            "GND (0.00 V)".to_string()
                        } else if net.is_some_and(|n| n.is_auto_ref) {
                            match isl {
                                Some(id) => format!("Auto Ref [Island #{id}] (0.00 V)"),
                                None => "Auto Ref (0.00 V)".to_string(),
                            }
                        } else {
                            match isl {
                                Some(id) => format!("Net #{} [I{id}] ({:.2} V)", nid.0, v),
                                None => format!("Net #{} ({:.2} V)", nid.0, v),
                            }
                        }
                    }
                    None => "Unconnected".to_string(),
                };
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    11,
                    TEXT_PRIMARY,
                    &format!("{}: {}  ->  {}", wp.name, role, net_desc),
                    row.x() + 8,
                    row.y() + 4,
                    frame,
                )?;
                let bb_str = state
                    .netlist
                    .inserted_into
                    .get(&term)
                    .and_then(|href| {
                        state
                            .topology
                            .breadboard(href.board)
                            .and_then(|bb| bb.hole(href.hole).map(|h| format!("Hole {}:{}", bb.designator, h.label)))
                    })
                    .unwrap_or_else(|| format!("Grid ({}, {})", wp.pos.x, wp.pos.y));
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoRegular,
                    10,
                    TEXT_MUTED,
                    &bb_str,
                    row.x() + 8,
                    row.y() + 19,
                    frame,
                )?;
                y += 40;
            }
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render_transform_buttons(
    canvas: &mut WindowCanvas,
    x: i32,
    y: i32,
    inner_w: u32,
    allow_dup: bool,
    allow_del: bool,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<i32, String> {
    let cols = 2 + u32::from(allow_dup) + u32::from(allow_del);
    let gap = 4u32;
    let btn_w = (inner_w.saturating_sub(gap * (cols - 1))) / cols;
    let items: [(&str, WidgetId, WidgetAction, Color); 4] = [
        ("Rot -", WidgetId::RotateCcw, WidgetAction::RotateCcw, TEXT_PRIMARY),
        ("Rot + (X)", WidgetId::RotateCw, WidgetAction::RotateCw, TEXT_PRIMARY),
        ("Dup", WidgetId::DuplicateSelected, WidgetAction::DuplicateSelected, TEXT_PRIMARY),
        ("Del", WidgetId::DeleteSelected, WidgetAction::DeleteSelected, ACCENT_RED),
    ];

    let mut bx = x;
    for (idx, (label, id, action, txt_col)) in items.iter().enumerate() {
        if (!allow_dup && idx == 2) || (!allow_del && idx == 3) {
            continue;
        }
        let r = Rect::new(bx, y, btn_w, 24);
        theme::draw_control_box(
            canvas,
            r,
            state.hovered_widget == Some(*id),
            state.active_widget == Some(*id),
            false,
        )?;
        let (tw, _) = text_cache.measure(fonts, FontRole::UiBold, 11, label)?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiBold,
            11,
            *txt_col,
            label,
            r.x() + (btn_w as i32 - tw as i32) / 2,
            r.y() + 5,
            frame,
        )?;
        hit_map.push(r, *id, *action);
        bx += btn_w as i32 + gap as i32;
    }

    Ok(y + 32)
}

fn thermal_temp_color(temp_c: f64, ambient_c: f64, thermal: &ThermalRatings) -> Color {
    if let Some(tj_max) = thermal.t_junction_max_c {
        if temp_c >= tj_max {
            return ACCENT_RED;
        }
        if tj_max > ambient_c && temp_c >= ambient_c + 0.75 * (tj_max - ambient_c) {
            return ACCENT_AMBER;
        }
    }
    TEXT_SECONDARY
}
