use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::electrical::{format_engineering, ParamUnit};
use pixelcircuit::core::topology::Endpoint;
use pixelcircuit::sim::dc::ResistanceMeasureResult;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::state::{AppState, MultimeterMode, ProbePolarity, WidgetId};
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_INPUT, BG_PANEL,
    BG_PANEL_HEADER, BG_SURFACE, BG_SURFACE_HOVER, BORDER_STRONG, BORDER_SUBTLE, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

#[derive(Debug, Clone)]
pub struct DmmReadout {
    pub value_str: String,
    pub status_str: String,
    pub is_warning: bool,
    pub is_error: bool,
}

pub fn compute_dmm_readout(state: &AppState, mode: MultimeterMode) -> DmmReadout {
    let (Some(red_ep), Some(black_ep)) =
        (state.floating_dmm.red_probe, state.floating_dmm.black_probe)
    else {
        return DmmReadout {
            value_str: "---".to_string(),
            status_str: "Attach Red (+) & Black (COM) probes".to_string(),
            is_warning: true,
            is_error: false,
        };
    };

    let Some(red_net) = state.netlist.net_of_endpoint(red_ep) else {
        return DmmReadout {
            value_str: "OPEN".to_string(),
            status_str: "Red (+) probe disconnected".to_string(),
            is_warning: true,
            is_error: false,
        };
    };
    let Some(black_net) = state.netlist.net_of_endpoint(black_ep) else {
        return DmmReadout {
            value_str: "OPEN".to_string(),
            status_str: "Black (COM) probe disconnected".to_string(),
            is_warning: true,
            is_error: false,
        };
    };

    if mode == MultimeterMode::Resistance {
        return match &state.floating_dmm.last_ohm_result {
            Some(ResistanceMeasureResult::Ohms(ohms)) => DmmReadout {
                value_str: format_engineering(*ohms, ParamUnit::Ohms),
                status_str: if *ohms < 1.0 {
                    "Continuity / Direct short".to_string()
                } else {
                    "Equivalent resistance".to_string()
                },
                is_warning: false,
                is_error: false,
            },
            Some(ResistanceMeasureResult::OpenCircuit) => DmmReadout {
                value_str: "OL".to_string(),
                status_str: "Open circuit (> 50 MOhm)".to_string(),
                is_warning: false,
                is_error: false,
            },
            Some(ResistanceMeasureResult::LiveVoltageDetected(dv)) => DmmReadout {
                value_str: "LIVE V!".to_string(),
                status_str: format!("Disable power for Ohm ({:.2} V)", dv),
                is_warning: true,
                is_error: true,
            },
            Some(ResistanceMeasureResult::Invalid(msg)) => DmmReadout {
                value_str: "ERR".to_string(),
                status_str: (*msg).to_string(),
                is_warning: true,
                is_error: true,
            },
            None => DmmReadout {
                value_str: "---".to_string(),
                status_str: "Computing resistance...".to_string(),
                is_warning: false,
                is_error: false,
            },
        };
    }

    if let Some(err) = &state.last_sim_error {
        return DmmReadout {
            value_str: "ERR".to_string(),
            status_str: err.clone(),
            is_warning: true,
            is_error: true,
        };
    }

    let Some(sol) = state.transient.last_solution.as_ref() else {
        return DmmReadout {
            value_str: "IDLE".to_string(),
            status_str: "Press Run or Step to measure".to_string(),
            is_warning: true,
            is_error: false,
        };
    };

    let same_node = red_net == black_net;
    let red_isl = state.netlist.island_id_of(red_net);
    let black_isl = state.netlist.island_id_of(black_net);
    if red_isl.is_none() || red_isl != black_isl {
        return DmmReadout {
            value_str: "NO REF".to_string(),
            status_str: "Isolated islands (no return path)".to_string(),
            is_warning: true,
            is_error: true,
        };
    }
    match mode {
        MultimeterMode::Voltage => {
            let dv = sol.net_voltage(red_net) - sol.net_voltage(black_net);
            DmmReadout {
                value_str: format_engineering(dv, ParamUnit::Volts),
                status_str: if same_node {
                    "Same node (0 V)".to_string()
                } else {
                    format!("DC: Net #{} - Net #{}", red_net.0, black_net.0)
                },
                is_warning: same_node,
                is_error: false,
            }
        }
        MultimeterMode::AcVoltage => {
            let v_rms = state
                .transient
                .dmm_ac_rms()
                .unwrap_or_else(|| (sol.net_voltage(red_net) - sol.net_voltage(black_net)).abs());
            DmmReadout {
                value_str: format!("{} rms", format_engineering(v_rms, ParamUnit::Volts)),
                status_str: if same_node {
                    "Same node (0 Vrms)".to_string()
                } else {
                    "True-RMS potential difference".to_string()
                },
                is_warning: same_node,
                is_error: false,
            }
        }
        MultimeterMode::Current => {
            if same_node {
                return DmmReadout {
                    value_str: "0.00 A".to_string(),
                    status_str: "Probes on same node (series break needed)".to_string(),
                    is_warning: true,
                    is_error: false,
                };
            }
            if let Some(i_shunt) = sol.multimeter_shunt_current {
                let overload = i_shunt.abs() > 10.0;
                DmmReadout {
                    value_str: if overload {
                        format!("OL {}", format_engineering(i_shunt, ParamUnit::Amps))
                    } else {
                        format_engineering(i_shunt, ParamUnit::Amps)
                    },
                    status_str: if overload {
                        "OVERLOAD (>10A fuse threshold)!".to_string()
                    } else {
                        "1 mOhm series shunt current".to_string()
                    },
                    is_warning: overload,
                    is_error: overload,
                }
            } else {
                DmmReadout {
                    value_str: "0.00 A".to_string(),
                    status_str: "Step/Run to measure shunt current".to_string(),
                    is_warning: true,
                    is_error: false,
                }
            }
        }
        MultimeterMode::Resistance => unreachable!(),
    }
}

pub fn endpoint_short_label(
    ep: Option<Endpoint>,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> String {
    let Some(ep) = ep else {
        return "Unattached".to_string();
    };
    match ep {
        Endpoint::Terminal(t) => {
            let cname = state
                .topology
                .component(t.component)
                .map_or("?", |c| c.designator.as_str());
            let pname = state
                .topology
                .component(t.component)
                .and_then(|c| catalog.by_id(c.def_id))
                .and_then(|d| d.footprint.pins.iter().find(|p| p.id == t.pin))
                .map_or("P", |p| p.name);
            format!("{cname}.{pname}")
        }
        Endpoint::BreadboardHole(h) => {
            if let Some(bb) = state.topology.breadboard(h.board) {
                let hlbl = bb.hole(h.hole).map_or("?", |hl| hl.label.as_str());
                format!("{}:{hlbl}", bb.designator)
            } else {
                "Hole".to_string()
            }
        }
        Endpoint::Junction(j) => format!("J{}", j.0),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_floating_multimeter(
    canvas: &mut WindowCanvas,
    state: &AppState,
    catalog: &ComponentCatalog,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    if !state.floating_dmm.open {
        return Ok(());
    }

    let win = Rect::new(
        state.floating_dmm.x,
        state.floating_dmm.y,
        state.floating_dmm.w,
        state.floating_dmm.h,
    );

    // Drop shadow
    theme::fill_rect_color(
        canvas,
        Rect::new(win.x() + 4, win.y() + 5, win.width(), win.height()),
        Color::RGBA(0, 0, 0, 140),
    )?;
    theme::draw_panel_frame(canvas, win, BG_PANEL, BORDER_STRONG)?;

    // Draggable header bar
    let header = Rect::new(win.x() + 1, win.y() + 1, win.width() - 2, 26);
    theme::fill_rect_color(canvas, header, BG_PANEL_HEADER)?;
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line(
        Point::new(header.x(), header.y() + 25),
        Point::new(header.x() + header.width() as i32, header.y() + 25),
    )?;
    hit_map.push(
        Rect::new(header.x(), header.y(), header.width().saturating_sub(26), 26),
        WidgetId::MultimeterDragBar,
        WidgetAction::StartDmmDrag,
    );

    theme::fill_rect_color(canvas, Rect::new(header.x() + 8, header.y() + 9, 8, 8), ACCENT_AMBER)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        TEXT_PRIMARY,
        "DIGITAL MULTIMETER",
        header.x() + 22,
        header.y() + 6,
        frame,
    )?;

    let close_r = Rect::new(header.x() + header.width() as i32 - 24, header.y() + 3, 20, 20);
    let close_id = WidgetId::MultimeterClose;
    if state.hovered_widget == Some(close_id) {
        theme::fill_rect_color(canvas, close_r, ACCENT_RED)?;
    } else {
        theme::fill_rect_color(canvas, close_r, BG_SURFACE_HOVER)?;
    }
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        TEXT_PRIMARY,
        "x",
        close_r.x() + 6,
        close_r.y() + 2,
        frame,
    )?;
    hit_map.push(close_r, close_id, WidgetAction::CloseFloatingMultimeter);

    let x = win.x() + 10;
    let inner_w = win.width().saturating_sub(20);
    let mut y = win.y() + 34;

    // LCD display bezel
    let readout = compute_dmm_readout(state, state.floating_dmm.mode);
    let lcd_rect = Rect::new(x, y, inner_w, 64);
    let lcd_border = if readout.is_error {
        ACCENT_RED
    } else if readout.is_warning {
        ACCENT_AMBER
    } else {
        ACCENT_CYAN
    };
    theme::draw_panel_frame(canvas, lcd_rect, BG_INPUT, lcd_border)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        TEXT_MUTED,
        state.floating_dmm.mode.label(),
        lcd_rect.x() + 8,
        lcd_rect.y() + 6,
        frame,
    )?;
    let val_col = if readout.is_error {
        ACCENT_RED
    } else if readout.is_warning {
        ACCENT_AMBER
    } else {
        Color::RGB(163, 230, 53)
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        18,
        val_col,
        &readout.value_str,
        lcd_rect.x() + 8,
        lcd_rect.y() + 20,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        10,
        TEXT_SECONDARY,
        &readout.status_str,
        lcd_rect.x() + 8,
        lcd_rect.y() + 46,
        frame,
    )?;
    y += 72;

    // Mode selector row: V DC | V AC | A | Ohm
    let mode_w = (inner_w.saturating_sub(12)) / 4;
    for (idx, &mode) in MultimeterMode::ALL.iter().enumerate() {
        let mr = Rect::new(x + idx as i32 * (mode_w as i32 + 4), y, mode_w, 24);
        let id = WidgetId::MultimeterModeWin(mode);
        let selected = state.floating_dmm.mode == mode;
        theme::draw_control_box(
            canvas,
            mr,
            state.hovered_widget == Some(id),
            state.active_widget == Some(id),
            selected,
        )?;
        let (tw, _) = text_cache.measure(fonts, FontRole::MonoBold, 11, mode.label())?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            if selected { ACCENT_CYAN } else { TEXT_PRIMARY },
            mode.label(),
            mr.x() + (mode_w as i32 - tw as i32) / 2,
            mr.y() + 5,
            frame,
        )?;
        hit_map.push(mr, id, WidgetAction::SetFloatingDmmMode(mode));
    }
    y += 32;

    // Probe terminal selector rows: Red (+) and Black (COM)
    let probe_specs = [
        (
            "RED (+)",
            ACCENT_RED,
            state.floating_dmm.red_probe,
            ProbePolarity::Red,
            WidgetId::MultimeterPickRed,
        ),
        (
            "BLK (COM)",
            TEXT_SECONDARY,
            state.floating_dmm.black_probe,
            ProbePolarity::Black,
            WidgetId::MultimeterPickBlack,
        ),
    ];

    for (tag, tag_col, ep, pol, id) in probe_specs {
        let pr = Rect::new(x, y, inner_w, 28);
        let picking = state.floating_dmm.picking_probe == Some(pol);
        theme::draw_panel_frame(
            canvas,
            pr,
            if picking {
                crate::ui::theme::BG_SELECTED
            } else {
                BG_SURFACE
            },
            if picking {
                ACCENT_CYAN
            } else if state.hovered_widget == Some(id) {
                BORDER_STRONG
            } else {
                BORDER_SUBTLE
            },
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            10,
            tag_col,
            tag,
            pr.x() + 8,
            pr.y() + 8,
            frame,
        )?;
        let ep_str = if picking {
            "Click pin / hole...".to_string()
        } else {
            endpoint_short_label(ep, state, catalog)
        };
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoRegular,
            11,
            if picking { ACCENT_CYAN } else { TEXT_PRIMARY },
            &ep_str,
            pr.x() + 74,
            pr.y() + 7,
            frame,
        )?;
        hit_map.push(pr, id, WidgetAction::PickDmmProbe(pol));
        y += 32;
    }

    // Bottom action row: Swap Probes | Clear Probes
    let half_w = (inner_w.saturating_sub(6)) / 2;
    for (idx, (lbl, id, act, col)) in [
        ("Swap Probes", WidgetId::MultimeterSwap, WidgetAction::SwapDmmProbes, TEXT_PRIMARY),
        ("Clear Probes", WidgetId::MultimeterClear, WidgetAction::ClearDmmProbes, TEXT_SECONDARY),
    ]
    .iter()
    .enumerate()
    {
        let br = Rect::new(x + idx as i32 * (half_w as i32 + 6), y + 2, half_w, 24);
        theme::draw_control_box(
            canvas,
            br,
            state.hovered_widget == Some(*id),
            state.active_widget == Some(*id),
            false,
        )?;
        let (tw, _) = text_cache.measure(fonts, FontRole::UiRegular, 11, lbl)?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            11,
            *col,
            lbl,
            br.x() + (half_w as i32 - tw as i32) / 2,
            br.y() + 5,
            frame,
        )?;
        hit_map.push(br, *id, *act);
    }

    // Subtle green dot when actively connected to valid circuit nets
    if state.floating_dmm.red_probe.is_some()
        && state.floating_dmm.black_probe.is_some()
        && !readout.is_error
    {
        theme::fill_rect_color(
            canvas,
            Rect::new(win.x() + win.width() as i32 - 20, win.y() + 40, 6, 6),
            ACCENT_GREEN,
        )?;
    } else {
        theme::fill_rect_color(
            canvas,
            Rect::new(win.x() + win.width() as i32 - 20, win.y() + 40, 6, 6),
            ACCENT_BLUE,
        )?;
    }

    Ok(())
}
