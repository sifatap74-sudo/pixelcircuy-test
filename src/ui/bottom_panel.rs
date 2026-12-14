use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::electrical::{format_engineering, ElectricalModelKind, ParamUnit};
use pixelcircuit::sim::avr::examples::ARDUINO_EXAMPLES;
use pixelcircuit::sim::avr::{UnoPowerSource, UnoRunMode};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::sketch_editor;
use crate::app::state::{AppState, BottomTab, LogLevel, MultimeterMode, UnoTextField, WidgetId};
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_INPUT, BG_PANEL,
    BG_PANEL_HEADER, BG_SURFACE, BORDER_FOCUS, BORDER_SUBTLE, PANEL_HEADER_HEIGHT, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

#[allow(clippy::too_many_arguments)]
pub fn render_bottom_panel(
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

    let header = Rect::new(
        panel_rect.x(),
        panel_rect.y(),
        panel_rect.width(),
        PANEL_HEADER_HEIGHT as u32,
    );
    theme::fill_rect_color(canvas, header, BG_PANEL_HEADER)?;
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line(
        Point::new(header.x(), header.y() + PANEL_HEADER_HEIGHT - 1),
        Point::new(
            header.x() + header.width() as i32,
            header.y() + PANEL_HEADER_HEIGHT - 1,
        ),
    )?;

    let mut tx = header.x() + 8;
    for tab in BottomTab::ALL {
        let label = tab.label();
        let (tw, _) = text_cache.measure(fonts, FontRole::UiBold, 11, label)?;
        let tab_r = Rect::new(tx, header.y() + 4, tw + 20, 22);
        let id = WidgetId::BottomTabBtn(tab);
        let selected = state.bottom_tab == tab;
        theme::draw_control_box(
            canvas,
            tab_r,
            state.hovered_widget == Some(id),
            state.active_widget == Some(id),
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
            11,
            if selected {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            label,
            tab_r.x() + 10,
            tab_r.y() + 4,
            frame,
        )?;
        hit_map.push(tab_r, id, WidgetAction::SelectBottomTab(tab));
        tx += tab_r.width() as i32 + 6;
    }

    if state.bottom_tab == BottomTab::Console {
        let clr_rect = Rect::new(
            header.x() + header.width() as i32 - 64,
            header.y() + 4,
            56,
            22,
        );
        let clr_id = WidgetId::ConsoleClear;
        theme::draw_control_box(
            canvas,
            clr_rect,
            state.hovered_widget == Some(clr_id),
            state.active_widget == Some(clr_id),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            11,
            TEXT_SECONDARY,
            "Clear",
            clr_rect.x() + 14,
            clr_rect.y() + 4,
            frame,
        )?;
        hit_map.push(clr_rect, clr_id, WidgetAction::ClearConsole);
    }

    let body = Rect::new(
        panel_rect.x() + 1,
        panel_rect.y() + PANEL_HEADER_HEIGHT,
        panel_rect.width().saturating_sub(2),
        panel_rect.height().saturating_sub(PANEL_HEADER_HEIGHT as u32 + 1),
    );
    canvas.set_clip_rect(Some(body));

    match state.bottom_tab {
        BottomTab::Measurements => {
            render_measurements_tab(canvas, body, catalog, state, hit_map, fonts, text_cache, frame)?;
        }
        BottomTab::Oscilloscope => {
            render_oscilloscope_tab(canvas, body, state, hit_map, fonts, text_cache, frame)?;
        }
        BottomTab::Arduino => {
            render_arduino_tab(canvas, body, state, hit_map, fonts, text_cache, frame)?;
        }
        BottomTab::Console => {
            let line_h = 20i32;
            let max_lines = ((body.height() as i32 - 12) / line_h).max(1) as usize;
            let start = state.console_logs.len().saturating_sub(max_lines);
            let mut y = body.y() + 8;

            for entry in &state.console_logs[start..] {
                let tag_color = match entry.level {
                    LogLevel::Info => ACCENT_BLUE,
                    LogLevel::Success => ACCENT_GREEN,
                    LogLevel::Warn => ACCENT_AMBER,
                };
                let tag = format!("[{}]", entry.tag);
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    11,
                    tag_color,
                    &tag,
                    body.x() + 12,
                    y,
                    frame,
                )?;
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoRegular,
                    11,
                    TEXT_PRIMARY,
                    &entry.message,
                    body.x() + 84,
                    y,
                    frame,
                )?;
                y += line_h;
            }
        }
    }

    canvas.set_clip_rect(None);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render_measurements_tab(
    canvas: &mut WindowCanvas,
    body: Rect,
    catalog: &ComponentCatalog,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    let sol = state.transient.last_solution.as_ref();
    let sel_cid = state.primary_selected_component();
    let sel_comp = sel_cid.and_then(|id| state.topology.component(id));

    // Find an explicit Multimeter/Voltmeter/Ammeter if selected, or first in circuit.
    let dmm_comp = sel_comp
        .filter(|c| {
            catalog.by_id(c.def_id).is_some_and(|d| {
                matches!(
                    d.electrical.model,
                    ElectricalModelKind::Multimeter
                        | ElectricalModelKind::Voltmeter
                        | ElectricalModelKind::Ammeter
                )
            })
        })
        .or_else(|| {
            state.topology.components().iter().find(|c| {
                catalog.by_id(c.def_id).is_some_and(|d| {
                    matches!(
                        d.electrical.model,
                        ElectricalModelKind::Multimeter
                            | ElectricalModelKind::Voltmeter
                            | ElectricalModelKind::Ammeter
                    )
                })
            })
        });

    let target_comp = sel_comp.or(dmm_comp);
    let target_reading = target_comp.and_then(|c| sol.and_then(|s| s.component_readings.get(&c.id)));

    let (dmm_val, dmm_sub) = if state.floating_dmm.red_probe.is_some()
        && state.floating_dmm.black_probe.is_some()
    {
        let r = crate::ui::multimeter_window::compute_dmm_readout(state, state.multimeter_mode);
        (r.value_str, r.status_str)
    } else {
        match state.multimeter_mode {
            MultimeterMode::Voltage => {
                if let Some(r) = target_reading {
                    let name = target_comp.map_or("Probe", |c| c.designator.as_str());
                    (
                        format_engineering(r.voltage_drop, ParamUnit::Volts),
                        format!("Across {name}"),
                    )
                } else if let Some(href) = state.inspected_hole {
                    let net_opt = state.netlist.net_of_hole(href);
                    let v = net_opt
                        .and_then(|nid| sol.map(|s| s.net_voltage(nid)))
                        .unwrap_or(0.0);
                    let ref_lbl = if state.netlist.ground_net.is_some() {
                        "Probed hole vs GND"
                    } else {
                        "Probed hole vs Ref"
                    };
                    (format_engineering(v, ParamUnit::Volts), ref_lbl.to_string())
                } else {
                    ("0.00 V".to_string(), "Select part or attach probes".to_string())
                }
            }
            MultimeterMode::AcVoltage => {
                if let Some(v_rms) = state.transient.scope.rms_voltage() {
                    (
                        format!("{} rms", format_engineering(v_rms, ParamUnit::Volts)),
                        "Scope AC RMS window".to_string(),
                    )
                } else if let Some(r) = target_reading {
                    let name = target_comp.map_or("Probe", |c| c.designator.as_str());
                    (
                        format!("{} rms", format_engineering(r.voltage_drop.abs(), ParamUnit::Volts)),
                        format!("Across {name}"),
                    )
                } else {
                    ("0.00 V rms".to_string(), "Run AC or attach probes".to_string())
                }
            }
            MultimeterMode::Current => {
                if let Some(r) = target_reading {
                    let name = target_comp.map_or("Branch", |c| c.designator.as_str());
                    (
                        format_engineering(r.current_amps, ParamUnit::Amps),
                        format!("Through {name}"),
                    )
                } else {
                    ("0.00 A".to_string(), "Select part or Ammeter".to_string())
                }
            }
            MultimeterMode::Resistance => {
                if let Some(c) = target_comp {
                    if let Some(r_param) = c.param("resistance") {
                        (
                            format_engineering(r_param, ParamUnit::Ohms),
                            format!("{} nominal R", c.designator),
                        )
                    } else if let Some(r) = target_reading {
                        if r.current_amps.abs() > 1e-9 {
                            (
                                format_engineering((r.voltage_drop / r.current_amps).abs(), ParamUnit::Ohms),
                                format!("{} V/I equiv", c.designator),
                            )
                        } else {
                            ("Open".to_string(), format!("{} (I ~ 0)", c.designator))
                        }
                    } else {
                        ("-- Ohm".to_string(), c.designator.clone())
                    }
                } else {
                    ("-- Ohm".to_string(), "Select part or attach probes".to_string())
                }
            }
        }
    };

    let (branch_val, branch_sub) = if let Some(r) = target_reading {
        let name = target_comp.map_or("Active", |c| c.designator.as_str());
        (
            format_engineering(r.current_amps, ParamUnit::Amps),
            format!("{}  |  P = {}", name, format_engineering(r.power_watts, ParamUnit::Watts)),
        )
    } else if let Some(s) = sol {
        let max_i = s
            .component_readings
            .values()
            .map(|r| r.current_amps.abs())
            .fold(0.0_f64, f64::max);
        (
            format_engineering(max_i, ParamUnit::Amps),
            "Peak branch current".to_string(),
        )
    } else {
        ("0.00 A".to_string(), "Solver idle".to_string())
    };

    let (pwr_val, pwr_sub) = if let Some(s) = sol {
        (
            format_engineering(s.total_power_watts, ParamUnit::Watts),
            format!(
                "{} in {} NR iter(s)",
                if s.converged { "Converged" } else { "Max iter" },
                s.iterations
            ),
        )
    } else {
        ("0.00 W".to_string(), "Press Run or Step".to_string())
    };

    let float_cnt = state.netlist.floating_terminals.len();
    let island_cnt = state.netlist.islands.len();
    let auto_ref_cnt = state
        .netlist
        .islands
        .iter()
        .filter(|i| !i.has_explicit_ground)
        .count();
    let has_explicit_gnd = state.netlist.ground_net.is_some();

    let net_val = if let Some(err) = &state.last_sim_error {
        (err.as_str(), ACCENT_RED)
    } else if island_cnt > 1 {
        (state.sim_status.label(), ACCENT_CYAN)
    } else if auto_ref_cnt > 0 && !has_explicit_gnd {
        (state.sim_status.label(), ACCENT_GREEN)
    } else {
        (state.sim_status.label(), ACCENT_BLUE)
    };
    let ref_summary = if island_cnt == 0 {
        "No active loop".to_string()
    } else if island_cnt > 1 {
        format!("{island_cnt} isolated islands ({auto_ref_cnt} Auto Ref)")
    } else if has_explicit_gnd {
        "Explicit GND (0 V)".to_string()
    } else {
        "Auto Ref (Floating)".to_string()
    };
    let net_sub = if let Some(s) = sol {
        if !s.unsupported_components.is_empty() {
            format!("{} | {} preview-only", ref_summary, s.unsupported_components.len())
        } else {
            format!("{} nets | {}", state.netlist.nets.len(), ref_summary)
        }
    } else {
        format!(
            "{} nets | {} | {} floating pins",
            state.netlist.nets.len(),
            ref_summary,
            float_cnt
        )
    };

    let pad = 10i32;
    let cols = 4i32;
    let avail_w = (body.width() as i32 - pad * (cols + 1)).max(160);
    let card_w = (avail_w / cols) as u32;
    let card_h = (body.height() as i32 - 20).clamp(64, 118) as u32;

    let cards = [
        ("MULTIMETER", dmm_val, dmm_sub, ACCENT_CYAN, true),
        ("CURRENT / LOAD", branch_val, branch_sub, ACCENT_AMBER, false),
        ("TOTAL POWER", pwr_val, pwr_sub, ACCENT_GREEN, false),
        ("SIMULATOR STATUS", net_val.0.to_string(), net_sub, net_val.1, false),
    ];

    for (i, (title, val, sub, accent, show_modes)) in cards.iter().enumerate() {
        let cx = body.x() + pad + i as i32 * (card_w as i32 + pad);
        let cy = body.y() + 10;
        let r = Rect::new(cx, cy, card_w, card_h);
        theme::draw_panel_frame(canvas, r, BG_SURFACE, BORDER_SUBTLE)?;
        theme::fill_rect_color(canvas, Rect::new(cx, cy, 3, card_h), *accent)?;

        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiBold,
            10,
            TEXT_MUTED,
            title,
            cx + 12,
            cy + 8,
            frame,
        )?;

        if *show_modes {
            let mut mx = cx + card_w as i32 - 8;
            for mode in MultimeterMode::ALL.iter().rev() {
                let lbl = mode.label();
                let (mw, _) = text_cache.measure(fonts, FontRole::MonoBold, 10, lbl)?;
                let bw = (mw as i32 + 10).max(20);
                mx -= bw + 3;
                let mr = Rect::new(mx, cy + 5, bw as u32, 18);
                let id = WidgetId::MultimeterModeBtn(*mode);
                let selected = state.multimeter_mode == *mode;
                theme::draw_control_box(
                    canvas,
                    mr,
                    state.hovered_widget == Some(id),
                    state.active_widget == Some(id),
                    selected,
                )?;
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    10,
                    if selected { ACCENT_CYAN } else { TEXT_SECONDARY },
                    lbl,
                    mr.x() + 5,
                    mr.y() + 3,
                    frame,
                )?;
                hit_map.push(mr, id, WidgetAction::SelectMultimeterMode(*mode));
            }
        }

        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            15,
            TEXT_PRIMARY,
            val,
            cx + 12,
            cy + 28,
            frame,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            11,
            TEXT_SECONDARY,
            sub,
            cx + 12,
            cy + 56,
            frame,
        )?;
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render_oscilloscope_tab(
    canvas: &mut WindowCanvas,
    body: Rect,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    let scope = Rect::new(
        body.x() + 10,
        body.y() + 8,
        body.width().saturating_sub(20),
        body.height().saturating_sub(16),
    );
    theme::draw_panel_frame(canvas, scope, BG_INPUT, BORDER_SUBTLE)?;

    canvas.set_draw_color(Color::RGBA(30, 44, 42, 255));
    let divs_x = 10;
    let divs_y = 4;
    for i in 1..divs_x {
        let gx = scope.x() + (scope.width() as i32 * i) / divs_x;
        canvas.draw_line(
            Point::new(gx, scope.y() + 1),
            Point::new(gx, scope.y() + scope.height() as i32 - 2),
        )?;
    }
    for j in 1..divs_y {
        let gy = scope.y() + (scope.height() as i32 * j) / divs_y;
        canvas.draw_line(
            Point::new(scope.x() + 1, gy),
            Point::new(scope.x() + scope.width() as i32 - 2, gy),
        )?;
    }

    let mid_y = scope.y() + scope.height() as i32 / 2;
    canvas.set_draw_color(Color::RGBA(52, 74, 72, 255));
    canvas.draw_line(
        Point::new(scope.x() + 2, mid_y),
        Point::new(scope.x() + scope.width() as i32 - 3, mid_y),
    )?;

    let buf = &state.transient.scope;
    let latest_v = buf.samples.back().map(|(_, v)| *v);
    if buf.samples.len() >= 2 {
        let total_span_sec = (buf.time_per_div_ms / 1000.0) * divs_x as f64;
        let t_end = buf.samples.back().map_or(0.0, |(t, _)| *t);
        let t_start = t_end - total_span_sec;
        let px_per_div_y = (scope.height() as f64 - 8.0) / divs_y as f64;

        canvas.set_draw_color(ACCENT_CYAN);
        let mut prev: Option<(i32, i32)> = None;
        for &(t, v) in &buf.samples {
            if t < t_start {
                continue;
            }
            let norm_x = ((t - t_start) / total_span_sec.max(1e-9)).clamp(0.0, 1.0);
            let sx = scope.x() + 2 + (norm_x * (scope.width() as f64 - 4.0)).round() as i32;
            let dy = (v / buf.volts_per_div.max(1e-6)) * px_per_div_y;
            let sy = (mid_y as f64 - dy)
                .round()
                .clamp((scope.y() + 2) as f64, (scope.y() + scope.height() as i32 - 3) as f64)
                as i32;

            if let Some((px0, py0)) = prev {
                canvas.draw_line(Point::new(px0, py0), Point::new(sx, sy))?;
                canvas.draw_line(Point::new(px0, py0 + 1), Point::new(sx, sy + 1))?;
            }
            prev = Some((sx, sy));
        }
    } else {
        canvas.set_draw_color(ACCENT_CYAN);
        canvas.draw_line(
            Point::new(scope.x() + 2, mid_y),
            Point::new(scope.x() + scope.width() as i32 - 3, mid_y),
        )?;
    }

    // Oscilloscope interactive scale controls
    let info = match latest_v {
        Some(v) => format!(
            "CH1: {:.1} V/div  |  Time: {:.1} ms/div  |  V(t) = {:.3} V",
            buf.volts_per_div, buf.time_per_div_ms, v
        ),
        None => format!(
            "CH1: {:.1} V/div  |  Time: {:.1} ms/div  |  Place Scope Probe or Run to capture V(t)",
            buf.volts_per_div, buf.time_per_div_ms
        ),
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        11,
        TEXT_SECONDARY,
        &info,
        scope.x() + 10,
        scope.y() + 7,
        frame,
    )?;

    let mut rx = scope.x() + scope.width() as i32 - 10;
    let ctrl_y = scope.y() + 5;
    for (label, id, action) in [
        ("T+", WidgetId::ScopeTimePlus, WidgetAction::ScopeTimeStep(1)),
        ("T-", WidgetId::ScopeTimeMinus, WidgetAction::ScopeTimeStep(-1)),
        ("V+", WidgetId::ScopeVoltPlus, WidgetAction::ScopeVoltStep(1)),
        ("V-", WidgetId::ScopeVoltMinus, WidgetAction::ScopeVoltStep(-1)),
    ] {
        rx -= 30;
        let br = Rect::new(rx, ctrl_y, 26, 20);
        theme::draw_control_box(
            canvas,
            br,
            state.hovered_widget == Some(id),
            state.active_widget == Some(id),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            10,
            TEXT_PRIMARY,
            label,
            br.x() + 5,
            br.y() + 4,
            frame,
        )?;
        hit_map.push(br, id, action);
        rx -= 4;
    }

    Ok(())
}

/// Computes the geometry of the Uno C++ sketch editor pane given `layout.bottom_panel`:
/// returns `(editor_rect, text_origin_x, text_origin_y, line_height_px, max_visible_lines)`.
pub fn uno_editor_layout(panel_rect: Rect) -> (Rect, i32, i32, i32, usize) {
    let body = Rect::new(
        panel_rect.x() + 1,
        panel_rect.y() + PANEL_HEADER_HEIGHT,
        panel_rect.width().saturating_sub(2),
        panel_rect.height().saturating_sub(PANEL_HEADER_HEIGHT as u32 + 1),
    );
    let pad = 8i32;
    let top_y = body.y() + 6;
    let pane_y = top_y + 28;
    let pane_h = (body.height() as i32 - (pane_y - body.y()) - 6).max(40) as u32;
    let left_w = ((body.width() as i32 - pad * 3) as f32 * 0.56).round().max(180.0) as u32;
    let ed_y = pane_y + 26;
    let ed_h = pane_h.saturating_sub(26).max(24);
    let ed_r = Rect::new(body.x() + pad, ed_y, left_w, ed_h);
    let text_x = ed_r.x() + 34;
    let text_y = ed_r.y() + 4;
    let line_h = 14i32;
    let max_ed_lines = ((ed_h as i32 - 20) / line_h).max(1) as usize;
    (ed_r, text_x, text_y, line_h, max_ed_lines)
}

#[allow(clippy::too_many_arguments)]
fn render_arduino_tab(
    canvas: &mut WindowCanvas,
    body: Rect,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    let Some(uno_cid) = state.target_uno_id() else {
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            12,
            TEXT_MUTED,
            "No Arduino Uno R3 placed. Pick 'Arduino Uno R3 (ATmega328P)' under Microcontrollers to edit code, load .hex/.elf, and monitor Serial.",
            body.x() + 14,
            body.y() + 18,
            frame,
        )?;
        return Ok(());
    };

    let Some(comp) = state.topology.component(uno_cid) else {
        return Ok(());
    };
    let rt = state.transient.uno_runtimes.get(&uno_cid);
    let prog = state.topology.mcu_program(uno_cid);

    let (ed_r, text_x, _text_y, line_h, max_ed_lines) = uno_editor_layout(
        Rect::new(
            body.x() - 1,
            body.y() - PANEL_HEADER_HEIGHT,
            body.width() + 2,
            body.height() + PANEL_HEADER_HEIGHT as u32 + 1,
        ),
    );
    let pad = 8i32;
    let mut bx = body.x() + pad;
    let top_y = body.y() + 6;

    // Designator badge + real solved electrical power/fault status
    let tel = state
        .transient
        .last_solution
        .as_ref()
        .and_then(|s| s.uno_telemetry.get(&uno_cid));
    let pwr_source = rt
        .map(|r| r.power_source)
        .or_else(|| tel.map(|u| u.power_source))
        .unwrap_or(UnoPowerSource::Unpowered);
    let v_5v = rt
        .map(|r| r.vcc_volts)
        .or_else(|| tel.map(|u| u.v_5v - u.v_gnd))
        .unwrap_or(0.0);
    let pwr_col = if pwr_source.is_valid_operating() {
        ACCENT_GREEN
    } else if pwr_source == UnoPowerSource::Brownout {
        ACCENT_AMBER
    } else if pwr_source.is_fault() {
        ACCENT_RED
    } else {
        TEXT_MUTED
    };
    let pwr_border = if pwr_source.is_fault() {
        ACCENT_RED
    } else if pwr_source == UnoPowerSource::Brownout {
        ACCENT_AMBER
    } else if pwr_source.is_valid_operating() {
        ACCENT_GREEN
    } else {
        BORDER_SUBTLE
    };
    let pwr_label = format!("{}: {} ({:.1}V)", comp.designator, pwr_source.label(), v_5v);
    let (uw, _) = text_cache.measure(fonts, FontRole::MonoBold, 10, &pwr_label)?;
    let pwr_r = Rect::new(bx, top_y, uw + 14, 22);
    theme::draw_panel_frame(canvas, pwr_r, BG_INPUT, pwr_border)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        pwr_col,
        &pwr_label,
        pwr_r.x() + 7,
        pwr_r.y() + 5,
        frame,
    )?;
    bx += pwr_r.width() as i32 + 8;

    // Example preset buttons
    let active_ex_id = prog
        .and_then(|p| p.example_id.as_deref())
        .or_else(|| rt.map(|r| r.selected_example_id));
    for (idx, ex) in ARDUINO_EXAMPLES.iter().enumerate() {
        let short_lbl = match ex.id {
            "blink_d13" => "Blink",
            "pwm_fade_d9" => "PWM D9",
            "adc_threshold_serial" => "ADC+TX",
            "uart_echo" => "Echo",
            _ => ex.title,
        };
        let (tw, _) = text_cache.measure(fonts, FontRole::UiRegular, 10, short_lbl)?;
        let br = Rect::new(bx, top_y, tw + 12, 22);
        let id = WidgetId::UnoExampleBtn(idx);
        let sel = active_ex_id == Some(ex.id);
        theme::draw_control_box(
            canvas,
            br,
            state.hovered_widget == Some(id),
            state.active_widget == Some(id),
            sel,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            if sel { FontRole::UiBold } else { FontRole::UiRegular },
            10,
            if sel { ACCENT_CYAN } else { TEXT_PRIMARY },
            short_lbl,
            br.x() + 6,
            br.y() + 5,
            frame,
        )?;
        hit_map.push(br, id, WidgetAction::UnoLoadExample(idx));
        bx += br.width() as i32 + 4;
    }
    bx += 6;

    // MCU Run / Pause / Reset / Stop controls
    let cur_mode = rt.map_or(UnoRunMode::Running, |r| r.run_mode);
    for (lbl, id, act, selected, col) in [
        ("Run", WidgetId::UnoRunBtn, WidgetAction::UnoRun, cur_mode == UnoRunMode::Running, ACCENT_GREEN),
        ("Pause", WidgetId::UnoPauseBtn, WidgetAction::UnoPause, cur_mode == UnoRunMode::Paused, ACCENT_AMBER),
        ("Reset", WidgetId::UnoResetBtn, WidgetAction::UnoReset, false, ACCENT_CYAN),
        ("Stop", WidgetId::UnoStopBtn, WidgetAction::UnoStop, cur_mode == UnoRunMode::Stopped, ACCENT_RED),
    ] {
        let (tw, _) = text_cache.measure(fonts, FontRole::UiBold, 10, lbl)?;
        let br = Rect::new(bx, top_y, tw + 12, 22);
        theme::draw_control_box(
            canvas,
            br,
            state.hovered_widget == Some(id),
            state.active_widget == Some(id),
            selected,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiBold,
            10,
            if selected { col } else { TEXT_PRIMARY },
            lbl,
            br.x() + 6,
            br.y() + 5,
            frame,
        )?;
        hit_map.push(br, id, act);
        bx += br.width() as i32 + 4;
    }

    // Compile button on far right of toolbar
    let comp_lbl = if state.uno_compile_rx.is_some() {
        "Compiling..."
    } else {
        "Compile C++"
    };
    let (cw, _) = text_cache.measure(fonts, FontRole::UiBold, 10, comp_lbl)?;
    let comp_r = Rect::new(
        (body.x() + body.width() as i32 - cw as i32 - 22).max(bx + 6),
        top_y,
        cw + 14,
        22,
    );
    let comp_id = WidgetId::UnoCompileBtn;
    theme::draw_control_box(
        canvas,
        comp_r,
        state.hovered_widget == Some(comp_id),
        state.active_widget == Some(comp_id),
        state.uno_compile_rx.is_some(),
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        10,
        if state.uno_compile_rx.is_some() {
            ACCENT_AMBER
        } else {
            ACCENT_CYAN
        },
        comp_lbl,
        comp_r.x() + 7,
        comp_r.y() + 5,
        frame,
    )?;
    hit_map.push(comp_r, comp_id, WidgetAction::UnoCompileSketch);

    // Dual-pane layout below top bar
    let pane_y = top_y + 28;
    let pane_h = (body.height() as i32 - (pane_y - body.y()) - 6).max(40) as u32;
    let left_w = ((body.width() as i32 - pad * 3) as f32 * 0.56).round().max(180.0) as u32;
    let right_x = body.x() + pad * 2 + left_w as i32;
    let right_w = (body.x() + body.width() as i32 - pad - right_x).max(160) as u32;

    // Left Pane: HEX/ELF load row + C++ Sketch source box
    let hex_btn_w = 82u32;
    let path_w = left_w.saturating_sub(hex_btn_w + 6);
    let path_r = Rect::new(body.x() + pad, pane_y, path_w, 22);
    let path_id = WidgetId::UnoTextInput(UnoTextField::HexPath);
    let path_focus = state.uno_focused_field == Some(UnoTextField::HexPath);
    theme::draw_panel_frame(
        canvas,
        path_r,
        BG_INPUT,
        if path_focus { BORDER_FOCUS } else { BORDER_SUBTLE },
    )?;
    hit_map.push(path_r, path_id, WidgetAction::UnoFocusField(UnoTextField::HexPath));
    let path_txt = if state.uno_hex_path_buf.is_empty() && !path_focus {
        "Path to .hex or .elf firmware..."
    } else {
        &state.uno_hex_path_buf
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        if state.uno_hex_path_buf.is_empty() && !path_focus {
            TEXT_MUTED
        } else {
            TEXT_PRIMARY
        },
        path_txt,
        path_r.x() + 6,
        path_r.y() + 5,
        frame,
    )?;

    let load_r = Rect::new(path_r.x() + path_w as i32 + 6, pane_y, hex_btn_w, 22);
    let load_id = WidgetId::UnoLoadFileBtn;
    theme::draw_control_box(
        canvas,
        load_r,
        state.hovered_widget == Some(load_id),
        state.active_widget == Some(load_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        10,
        TEXT_PRIMARY,
        "Load HEX/ELF",
        load_r.x() + 7,
        load_r.y() + 5,
        frame,
    )?;
    hit_map.push(load_r, load_id, WidgetAction::UnoLoadFirmwareFile);

    // Sketch editor area
    let ed_h = ed_r.height();
    let ed_id = WidgetId::UnoTextInput(UnoTextField::SketchSource);
    let ed_focus = state.uno_focused_field == Some(UnoTextField::SketchSource);
    theme::draw_panel_frame(
        canvas,
        ed_r,
        BG_SURFACE,
        if ed_focus { BORDER_FOCUS } else { BORDER_SUBTLE },
    )?;
    hit_map.push(
        ed_r,
        ed_id,
        WidgetAction::UnoFocusField(UnoTextField::SketchSource),
    );

    let sketch_src: &str = prog
        .map(|p| p.sketch_source.as_str())
        .or_else(|| rt.map(|r| r.sketch_source.as_str()))
        .unwrap_or(ARDUINO_EXAMPLES[0].cpp_source);
    let line_ranges = sketch_editor::line_byte_ranges(sketch_src);
    let cur_byte = sketch_editor::clamp_char_boundary(sketch_src, state.uno_sketch_cursor);
    let (cur_line, cur_col) = sketch_editor::cursor_line_col(sketch_src, cur_byte);
    let sel_range =
        sketch_editor::selected_range(sketch_src, cur_byte, state.uno_sketch_sel_anchor);

    let start_line = state
        .uno_sketch_scroll
        .min(line_ranges.len().saturating_sub(1));
    let ed_clip = Rect::new(
        ed_r.x() + 1,
        ed_r.y() + 1,
        ed_r.width().saturating_sub(2),
        ed_h.saturating_sub(18).max(1),
    );
    canvas.set_clip_rect(Some(ed_clip));

    let mut ly = ed_r.y() + 4;
    for (offset, &(ls, le)) in line_ranges
        .iter()
        .enumerate()
        .skip(start_line)
        .take(max_ed_lines)
    {
        let line_idx = start_line + offset;
        let line_no = line_idx + 1;
        let line_str = &sketch_src[ls..le];

        if ed_focus && line_idx == cur_line {
            theme::fill_rect_color(
                canvas,
                Rect::new(
                    ed_r.x() + 2,
                    ly,
                    left_w.saturating_sub(4),
                    line_h as u32,
                ),
                Color::RGBA(40, 56, 82, 110),
            )?;
        }

        if let Some((sa, sb)) = sel_range {
            if sb > ls && sa <= le {
                let seg_a = sa.max(ls) - ls;
                let seg_b = sb.min(le) - ls;
                let (xa_off, _) =
                    text_cache.measure(fonts, FontRole::MonoRegular, 10, &line_str[..seg_a])?;
                let (xb_off, _) =
                    text_cache.measure(fonts, FontRole::MonoRegular, 10, &line_str[..seg_b])?;
                let trailing_nl_w = if sb > le { 6 } else { 0 };
                let sel_x = text_x + xa_off as i32;
                let sel_w = (xb_off as i32 - xa_off as i32 + trailing_nl_w).max(4) as u32;
                theme::fill_rect_color(
                    canvas,
                    Rect::new(sel_x, ly, sel_w, line_h as u32),
                    Color::RGBA(56, 130, 210, 115),
                )?;
            }
        }

        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoRegular,
            10,
            if ed_focus && line_idx == cur_line {
                ACCENT_CYAN
            } else {
                TEXT_MUTED
            },
            &format!("{line_no:>2} |"),
            ed_r.x() + 5,
            ly,
            frame,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoRegular,
            10,
            TEXT_PRIMARY,
            line_str,
            text_x,
            ly,
            frame,
        )?;

        if ed_focus && line_idx == cur_line {
            let prefix_len = cur_byte.clamp(ls, le) - ls;
            let (cw, _) =
                text_cache.measure(fonts, FontRole::MonoRegular, 10, &line_str[..prefix_len])?;
            let caret_x = text_x + cw as i32;
            theme::fill_rect_color(
                canvas,
                Rect::new(caret_x, ly + 1, 2, (line_h - 2).max(8) as u32),
                ACCENT_CYAN,
            )?;
        }

        ly += line_h;
    }

    canvas.set_clip_rect(Some(body));
    let dirty_tag = if state.uno_source_dirty {
        " | Modified"
    } else {
        ""
    };
    let footer_txt = format!(
        "Ln {}, Col {}{} | {}",
        cur_line + 1,
        cur_col + 1,
        dirty_tag,
        state.uno_compile_status
    );
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        9,
        if state.uno_source_dirty {
            ACCENT_AMBER
        } else {
            TEXT_MUTED
        },
        &footer_txt,
        ed_r.x() + 6,
        ed_r.y() + ed_h as i32 - 14,
        frame,
    )?;

    // Right Pane: MCU Serial Monitor + Status + RX Send
    let ser_r = Rect::new(right_x, pane_y, right_w, pane_h.saturating_sub(26).max(24));
    theme::draw_panel_frame(canvas, ser_r, BG_INPUT, BORDER_SUBTLE)?;

    let status_txt = if let Some(u) = rt {
        format!(
            "USART0 9600 | {} 5V:{:.2}V  PC:0x{:04X}  Cyc:{}",
            u.power_source.label(),
            u.vcc_volts,
            u.cpu.pc * 2,
            u.cpu.cycles
        )
    } else {
        format!(
            "USART0 9600 | {} | Press Run to execute ATmega328P",
            pwr_source.label()
        )
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        if pwr_source.is_fault() {
            ACCENT_RED
        } else if pwr_source == UnoPowerSource::Brownout {
            ACCENT_AMBER
        } else {
            ACCENT_CYAN
        },
        &status_txt,
        ser_r.x() + 6,
        ser_r.y() + 5,
        frame,
    )?;

    let clr_r = Rect::new(ser_r.x() + right_w as i32 - 38, ser_r.y() + 3, 34, 17);
    let clr_id = WidgetId::UnoClearSerialBtn;
    theme::draw_control_box(
        canvas,
        clr_r,
        state.hovered_widget == Some(clr_id),
        state.active_widget == Some(clr_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        9,
        TEXT_SECONDARY,
        "Clr",
        clr_r.x() + 8,
        clr_r.y() + 3,
        frame,
    )?;
    hit_map.push(clr_r, clr_id, WidgetAction::UnoClearSerial);

    let serial_txt = rt.map_or("", |u| u.serial_console.as_str());
    let ser_lines: Vec<&str> = if serial_txt.is_empty() {
        vec!["(Serial TX output appears here)"]
    } else {
        serial_txt.lines().collect()
    };
    let max_ser_lines = ((ser_r.height() as i32 - 24) / 14).max(1) as usize;
    let ser_start = ser_lines.len().saturating_sub(max_ser_lines);
    let mut sy = ser_r.y() + 22;
    for sline in &ser_lines[ser_start..] {
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoRegular,
            10,
            if serial_txt.is_empty() { TEXT_MUTED } else { ACCENT_GREEN },
            sline,
            ser_r.x() + 8,
            sy,
            frame,
        )?;
        sy += 14;
    }

    // Bottom RX input + Send button
    let rx_y = pane_y + pane_h as i32 - 22;
    let send_w = 52u32;
    let rx_w = right_w.saturating_sub(send_w + 6);
    let rx_r = Rect::new(right_x, rx_y, rx_w, 22);
    let rx_id = WidgetId::UnoTextInput(UnoTextField::SerialRx);
    let rx_focus = state.uno_focused_field == Some(UnoTextField::SerialRx);
    theme::draw_panel_frame(
        canvas,
        rx_r,
        BG_SURFACE,
        if rx_focus { BORDER_FOCUS } else { BORDER_SUBTLE },
    )?;
    hit_map.push(rx_r, rx_id, WidgetAction::UnoFocusField(UnoTextField::SerialRx));
    let rx_disp = if state.uno_serial_rx_buf.is_empty() && !rx_focus {
        "Serial RX text..."
    } else {
        &state.uno_serial_rx_buf
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        if state.uno_serial_rx_buf.is_empty() && !rx_focus {
            TEXT_MUTED
        } else {
            TEXT_PRIMARY
        },
        rx_disp,
        rx_r.x() + 6,
        rx_r.y() + 5,
        frame,
    )?;

    let send_r = Rect::new(rx_r.x() + rx_w as i32 + 6, rx_y, send_w, 22);
    let send_id = WidgetId::UnoSendSerialBtn;
    theme::draw_control_box(
        canvas,
        send_r,
        state.hovered_widget == Some(send_id),
        state.active_widget == Some(send_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        10,
        ACCENT_CYAN,
        "Send",
        send_r.x() + 12,
        send_r.y() + 5,
        frame,
    )?;
    hit_map.push(send_r, send_id, WidgetAction::UnoSendSerial);

    Ok(())
}
