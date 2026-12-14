use pixelcircuit::core::topology::WireColor;
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::state::{AppState, SimStatus, ToolMode, TopMenu, WidgetId};
use crate::render::iso::IsoCamera;
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_DROPDOWN,
    BG_INPUT, BG_PANEL, BG_PANEL_HEADER, BG_SURFACE_HOVER, BORDER_STRONG, BORDER_SUBTLE,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub fn menu_items(menu: TopMenu) -> &'static [&'static str] {
    match menu {
        TopMenu::File => &[
            "New Circuit (Ctrl+N)",
            "Open Circuit (Ctrl+O)",
            "Save Circuit (Ctrl+S)",
            "Exit",
        ],
        TopMenu::Edit => &[
            "Undo (Ctrl+Z)",
            "Redo (Ctrl+Y)",
            "Duplicate (Ctrl+D)",
            "Rotate +90 (X / R)",
            "Delete Selected (Del)",
            "Lock / Unlock Parts (L)",
            "Clear Console",
        ],
        TopMenu::View => &[
            "Toggle Parts Drawer (Tab)",
            "Toggle Floating Multimeter (M)",
            "Toggle Stress View (S)",
            "Toggle Isometric Grid (G)",
            "Reset Camera View",
            "Reset Panel Layout",
        ],
        TopMenu::Simulation => &[
            "Run / Pause (Space)",
            "Single Step",
            "Reset Simulation",
            "Repair All Damaged Parts",
        ],
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_title_bar(
    canvas: &mut WindowCanvas,
    title_rect: Rect,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    theme::fill_rect_color(canvas, title_rect, BG_PANEL_HEADER)?;
    canvas.set_draw_color(BORDER_SUBTLE);
    let bottom_y = title_rect.y() + title_rect.height() as i32 - 1;
    canvas.draw_line(
        Point::new(title_rect.x(), bottom_y),
        Point::new(title_rect.x() + title_rect.width() as i32, bottom_y),
    )?;

    // Draggable background zone for moving the borderless desktop window.
    let win_btns_w = 132i32;
    let drag_rect = Rect::new(
        title_rect.x(),
        title_rect.y(),
        (title_rect.width() as i32 - win_btns_w).max(40) as u32,
        title_rect.height(),
    );
    hit_map.push(drag_rect, WidgetId::TitleBarDrag, WidgetAction::StartWindowDrag);

    let mut x = title_rect.x() + 10;
    let y = title_rect.y() + 6;

    // Brand emblem + PixelCircuit title
    let emblem = Rect::new(x, y + 1, 18, 18);
    theme::fill_rect_color(canvas, emblem, crate::ui::theme::BG_SELECTED)?;
    theme::draw_rect_color(canvas, emblem, ACCENT_BLUE)?;
    canvas.set_draw_color(ACCENT_CYAN);
    let cx = emblem.x() + 9;
    let cy = emblem.y() + 9;
    canvas.draw_line(Point::new(cx, cy - 4), Point::new(cx + 5, cy))?;
    canvas.draw_line(Point::new(cx + 5, cy), Point::new(cx, cy + 4))?;
    canvas.draw_line(Point::new(cx, cy + 4), Point::new(cx - 5, cy))?;
    canvas.draw_line(Point::new(cx - 5, cy), Point::new(cx, cy - 4))?;
    x += 25;

    let (bw, _) = text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        13,
        TEXT_PRIMARY,
        "PixelCircuit",
        x,
        y + 2,
        frame,
    )?;
    x += bw as i32 + 12;

    draw_divider(canvas, x, title_rect.y() + 7, title_rect.height() as i32 - 14)?;
    x += 8;

    // Menus: File, Edit, View, Simulation
    for menu in TopMenu::ALL {
        let label = menu.label();
        let (tw, _) = text_cache.measure(fonts, FontRole::UiRegular, 12, label)?;
        let btn_w = tw as i32 + 16;
        let rect = Rect::new(x, title_rect.y() + 4, btn_w as u32, 24);
        let id = WidgetId::Menu(menu);
        let hovered = state.hovered_widget == Some(id);
        let selected = state.active_menu == Some(menu);
        if selected {
            theme::fill_rect_color(canvas, rect, crate::ui::theme::BG_SELECTED)?;
            theme::draw_rect_color(canvas, rect, ACCENT_BLUE)?;
        } else if hovered {
            theme::fill_rect_color(canvas, rect, BG_SURFACE_HOVER)?;
        }
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            12,
            if selected || hovered {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            label,
            x + 8,
            title_rect.y() + 8,
            frame,
        )?;
        hit_map.push(rect, id, WidgetAction::ToggleMenu(menu));
        x += btn_w + 2;
    }

    // Centered current project name badge
    let proj_label = state.project_display_name();
    let (pw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 11, &proj_label)?;
    let badge_w = pw as i32 + 20;
    let badge_x = title_rect.x() + (title_rect.width() as i32 - badge_w) / 2;
    if badge_x > x + 16 && badge_x + badge_w < title_rect.x() + title_rect.width() as i32 - win_btns_w - 10 {
        let proj_rect = Rect::new(badge_x, title_rect.y() + 5, badge_w as u32, 22);
        theme::draw_panel_frame(canvas, proj_rect, BG_INPUT, BORDER_SUBTLE)?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoRegular,
            11,
            if state.dirty_project {
                ACCENT_AMBER
            } else {
                TEXT_SECONDARY
            },
            &proj_label,
            proj_rect.x() + 10,
            proj_rect.y() + 4,
            frame,
        )?;
    }

    // Right-aligned window controls: Minimize, Maximize/Restore, Close
    let ctrl_w = 40i32;
    let right_edge = title_rect.x() + title_rect.width() as i32;
    let btn_specs = [
        (WidgetId::WinMin, WidgetAction::WindowMinimize, right_edge - ctrl_w * 3, 0u8),
        (WidgetId::WinMax, WidgetAction::WindowMaximizeRestore, right_edge - ctrl_w * 2, 1u8),
        (WidgetId::WinClose, WidgetAction::WindowClose, right_edge - ctrl_w, 2u8),
    ];
    for (id, action, bx, kind) in btn_specs {
        let br = Rect::new(bx, title_rect.y(), ctrl_w as u32, (title_rect.height() - 1) as u32);
        let hovered = state.hovered_widget == Some(id);
        let active = state.active_widget == Some(id);
        if kind == 2 && hovered {
            theme::fill_rect_color(canvas, br, ACCENT_RED)?;
        } else if active {
            theme::fill_rect_color(canvas, br, crate::ui::theme::BG_SURFACE_ACTIVE)?;
        } else if hovered {
            theme::fill_rect_color(canvas, br, BG_SURFACE_HOVER)?;
        }

        let icon_col = if kind == 2 && hovered {
            TEXT_PRIMARY
        } else if hovered {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        canvas.set_draw_color(icon_col);
        let icx = br.x() + ctrl_w / 2;
        let icy = br.y() + br.height() as i32 / 2;
        match kind {
            0 => {
                // Minimize bar
                canvas.draw_line(Point::new(icx - 5, icy + 3), Point::new(icx + 5, icy + 3))?;
            }
            1 => {
                // Maximize / Restore square(s)
                if state.window_maximized {
                    canvas.draw_rect(Rect::new(icx - 5, icy - 3, 8, 8))?;
                    canvas.draw_line(Point::new(icx - 2, icy - 5), Point::new(icx + 5, icy - 5))?;
                    canvas.draw_line(Point::new(icx + 5, icy - 5), Point::new(icx + 5, icy + 2))?;
                } else {
                    canvas.draw_rect(Rect::new(icx - 5, icy - 5, 10, 10))?;
                }
            }
            _ => {
                // Close X
                canvas.draw_line(Point::new(icx - 4, icy - 4), Point::new(icx + 4, icy + 4))?;
                canvas.draw_line(Point::new(icx + 4, icy - 4), Point::new(icx - 4, icy + 4))?;
            }
        }
        hit_map.push(br, id, action);
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn render_toolbar(
    canvas: &mut WindowCanvas,
    bar_rect: Rect,
    state: &AppState,
    camera: &IsoCamera,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    theme::fill_rect_color(canvas, bar_rect, BG_PANEL)?;
    canvas.set_draw_color(BORDER_SUBTLE);
    let bottom_y = bar_rect.y() + bar_rect.height() as i32 - 1;
    canvas.draw_line(
        Point::new(bar_rect.x(), bottom_y),
        Point::new(bar_rect.x() + bar_rect.width() as i32, bottom_y),
    )?;

    let mut x = bar_rect.x() + 10;
    let y = bar_rect.y() + 6;

    // Collapsible Component Drawer toggle button
    let drawer_lbl = if state.drawer_open { "< Parts [Tab]" } else { "> Parts [Tab]" };
    let (dw, _) = text_cache.measure(fonts, FontRole::UiBold, 12, drawer_lbl)?;
    let drawer_rect = Rect::new(x, y, dw + 16, 25);
    let d_id = WidgetId::DrawerToggle;
    theme::draw_control_box(
        canvas,
        drawer_rect,
        state.hovered_widget == Some(d_id),
        state.active_widget == Some(d_id),
        state.drawer_open,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        12,
        if state.drawer_open { ACCENT_CYAN } else { TEXT_PRIMARY },
        drawer_lbl,
        drawer_rect.x() + 8,
        y + 5,
        frame,
    )?;
    hit_map.push(drawer_rect, d_id, WidgetAction::ToggleDrawer);
    x += drawer_rect.width() as i32 + 8;

    draw_divider(canvas, x, bar_rect.y() + 8, bar_rect.height() as i32 - 16)?;
    x += 8;

    // Reserve right side for Lock + Stress + DMM + Run/Step/Reset + Grid + Zoom
    let right_reserved = bar_rect.x() + bar_rect.width() as i32 - 615;

    // Workspace tools cluster
    for tool in ToolMode::ALL {
        let label = format!("{} [{}]", tool.label(), tool.shortcut());
        let (tw, _) = text_cache.measure(fonts, FontRole::UiRegular, 12, &label)?;
        let btn_w = tw as i32 + 14;
        if x + btn_w > right_reserved {
            break;
        }
        let rect = Rect::new(x, y, btn_w as u32, 25);
        let id = WidgetId::Tool(tool);
        let selected = state.active_tool == tool && state.placement_def_id.is_none();
        let hovered = state.hovered_widget == Some(id);
        let active = state.active_widget == Some(id);
        theme::draw_control_box(canvas, rect, hovered, active, selected)?;
        text_cache.draw(
            canvas,
            fonts,
            if selected {
                FontRole::UiBold
            } else {
                FontRole::UiRegular
            },
            12,
            if selected {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            &label,
            x + 7,
            y + 5,
            frame,
        )?;
        hit_map.push(rect, id, WidgetAction::SelectTool(tool));
        x += btn_w + 4;
    }

    // Compact wire-color swatches when space permits
    let swatches_w = (WireColor::ALL.len() as i32) * 20 + 16;
    if x + swatches_w < right_reserved {
        x += 4;
        draw_divider(canvas, x, bar_rect.y() + 8, bar_rect.height() as i32 - 16)?;
        x += 8;
        for (idx, wc) in WireColor::ALL.iter().enumerate() {
            let sr = Rect::new(x, y + 4, 17, 17);
            let id = WidgetId::WireColorBtn(idx);
            let (r, g, b) = wc.rgb();
            let selected = state.active_wire_color == *wc;
            let hovered = state.hovered_widget == Some(id);
            theme::fill_rect_color(canvas, sr, Color::RGB(r, g, b))?;
            theme::draw_rect_color(
                canvas,
                sr,
                if selected {
                    TEXT_PRIMARY
                } else if hovered {
                    ACCENT_CYAN
                } else {
                    BORDER_STRONG
                },
            )?;
            if selected {
                theme::draw_rect_color(
                    canvas,
                    Rect::new(sr.x() + 1, sr.y() + 1, 15, 15),
                    BG_PANEL,
                )?;
            }
            hit_map.push(sr, id, WidgetAction::SelectWireColor(idx));
            x += 20;
        }
    }

    // Right-aligned Lock + Multimeter + Sim + View controls
    let mut rx = bar_rect.x() + bar_rect.width() as i32 - 10;

    let zoom_label = format!("{}%", camera.zoom_percent());
    let zoom_rect = Rect::new(rx - 50, y, 50, 25);
    let z_id = WidgetId::ZoomReset;
    theme::draw_control_box(
        canvas,
        zoom_rect,
        state.hovered_widget == Some(z_id),
        state.active_widget == Some(z_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        11,
        TEXT_PRIMARY,
        &zoom_label,
        zoom_rect.x() + 9,
        y + 6,
        frame,
    )?;
    hit_map.push(zoom_rect, z_id, WidgetAction::ResetZoom);
    rx -= 56;

    let grid_rect = Rect::new(rx - 48, y, 48, 25);
    let g_id = WidgetId::GridToggle;
    theme::draw_control_box(
        canvas,
        grid_rect,
        state.hovered_widget == Some(g_id),
        state.active_widget == Some(g_id),
        state.show_grid,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        12,
        if state.show_grid {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        },
        "Grid",
        grid_rect.x() + 11,
        y + 5,
        frame,
    )?;
    hit_map.push(grid_rect, g_id, WidgetAction::ToggleGrid);
    rx -= 56;

    draw_divider(canvas, rx, bar_rect.y() + 8, bar_rect.height() as i32 - 16)?;
    rx -= 8;

    let reset_rect = Rect::new(rx - 48, y, 48, 25);
    let r_id = WidgetId::SimReset;
    theme::draw_control_box(
        canvas,
        reset_rect,
        state.hovered_widget == Some(r_id),
        state.active_widget == Some(r_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        12,
        TEXT_SECONDARY,
        "Reset",
        reset_rect.x() + 7,
        y + 5,
        frame,
    )?;
    hit_map.push(reset_rect, r_id, WidgetAction::ResetSim);
    rx -= 53;

    let step_rect = Rect::new(rx - 44, y, 44, 25);
    let st_id = WidgetId::SimStep;
    theme::draw_control_box(
        canvas,
        step_rect,
        state.hovered_widget == Some(st_id),
        state.active_widget == Some(st_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        12,
        TEXT_SECONDARY,
        "Step",
        step_rect.x() + 8,
        y + 5,
        frame,
    )?;
    hit_map.push(step_rect, st_id, WidgetAction::StepSim);
    rx -= 49;

    let run_label = if state.sim_status == SimStatus::Running {
        "Pause"
    } else {
        "Run"
    };
    let run_rect = Rect::new(rx - 64, y, 64, 25);
    let run_id = WidgetId::SimRunToggle;
    theme::draw_control_box(
        canvas,
        run_rect,
        state.hovered_widget == Some(run_id),
        state.active_widget == Some(run_id),
        state.sim_status == SimStatus::Running,
    )?;
    let dot_color = match state.sim_status {
        SimStatus::Running => ACCENT_GREEN,
        SimStatus::Paused => ACCENT_AMBER,
        SimStatus::Ready => TEXT_MUTED,
    };
    theme::fill_rect_color(
        canvas,
        Rect::new(run_rect.x() + 8, y + 9, 6, 6),
        dot_color,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        12,
        TEXT_PRIMARY,
        run_label,
        run_rect.x() + 19,
        y + 5,
        frame,
    )?;
    hit_map.push(run_rect, run_id, WidgetAction::ToggleSimRun);
    rx -= 72;

    draw_divider(canvas, rx, bar_rect.y() + 8, bar_rect.height() as i32 - 16)?;
    rx -= 8;

    // Floating Multimeter window toggle
    let dmm_lbl = "Multimeter [M]";
    let (dmm_tw, _) = text_cache.measure(fonts, FontRole::UiBold, 11, dmm_lbl)?;
    let dmm_w = dmm_tw + 16;
    let dmm_rect = Rect::new(rx - dmm_w as i32, y, dmm_w, 25);
    let dmm_id = WidgetId::MultimeterWindowToggle;
    theme::draw_control_box(
        canvas,
        dmm_rect,
        state.hovered_widget == Some(dmm_id),
        state.active_widget == Some(dmm_id),
        state.floating_dmm.open,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        if state.floating_dmm.open {
            ACCENT_CYAN
        } else {
            TEXT_PRIMARY
        },
        dmm_lbl,
        dmm_rect.x() + 8,
        y + 6,
        frame,
    )?;
    hit_map.push(dmm_rect, dmm_id, WidgetAction::ToggleFloatingMultimeter);
    rx -= dmm_w as i32 + 6;

    // Component Stress View toggle button
    let stress_lbl = "Stress [S]";
    let (st_tw, _) = text_cache.measure(fonts, FontRole::UiBold, 11, stress_lbl)?;
    let stress_w = st_tw + 16;
    let stress_rect = Rect::new(rx - stress_w as i32, y, stress_w, 25);
    let stress_id = WidgetId::StressViewToggle;
    theme::draw_control_box(
        canvas,
        stress_rect,
        state.hovered_widget == Some(stress_id),
        state.active_widget == Some(stress_id),
        state.stress_view,
    )?;
    if state.stress_view {
        theme::draw_rect_color(canvas, stress_rect, ACCENT_AMBER)?;
    }
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        if state.stress_view {
            ACCENT_AMBER
        } else {
            TEXT_PRIMARY
        },
        stress_lbl,
        stress_rect.x() + 8,
        y + 6,
        frame,
    )?;
    hit_map.push(stress_rect, stress_id, WidgetAction::ToggleStressView);
    rx -= stress_w as i32 + 6;

    // Global Component Movement Lock toggle button (with procedural padlock icon)
    let lock_lbl = if state.movement_locked {
        "Locked [L]"
    } else {
        "Unlocked [L]"
    };
    let (lw, _) = text_cache.measure(fonts, FontRole::UiBold, 11, lock_lbl)?;
    let lock_w = lw + 30;
    let lock_rect = Rect::new(rx - lock_w as i32, y, lock_w, 25);
    let lock_id = WidgetId::LockMovementToggle;
    theme::draw_control_box(
        canvas,
        lock_rect,
        state.hovered_widget == Some(lock_id),
        state.active_widget == Some(lock_id),
        state.movement_locked,
    )?;
    if state.movement_locked {
        theme::draw_rect_color(canvas, lock_rect, ACCENT_AMBER)?;
    }
    let lock_col = if state.movement_locked {
        ACCENT_AMBER
    } else {
        TEXT_SECONDARY
    };
    draw_padlock_icon(canvas, lock_rect.x() + 8, y + 6, state.movement_locked, lock_col)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        if state.movement_locked {
            ACCENT_AMBER
        } else {
            TEXT_PRIMARY
        },
        lock_lbl,
        lock_rect.x() + 23,
        y + 6,
        frame,
    )?;
    hit_map.push(lock_rect, lock_id, WidgetAction::ToggleMovementLock);

    Ok(())
}

pub fn render_active_dropdown(
    canvas: &mut WindowCanvas,
    title_rect: Rect,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    let Some(open_menu) = state.active_menu else {
        return Ok(());
    };

    let mut x = title_rect.x() + 10 + 25;
    let (bw, _) = text_cache.measure(fonts, FontRole::UiBold, 13, "PixelCircuit")?;
    x += bw as i32 + 12 + 8;

    let mut menu_x = x;
    for menu in TopMenu::ALL {
        let (tw, _) = text_cache.measure(fonts, FontRole::UiRegular, 12, menu.label())?;
        let btn_w = tw as i32 + 16;
        if menu == open_menu {
            menu_x = x;
            break;
        }
        x += btn_w + 2;
    }

    let items = menu_items(open_menu);
    let drop_w = 256u32;
    let row_h = 28i32;
    let drop_h = (items.len() as i32 * row_h + 8) as u32;
    let drop_rect = Rect::new(
        menu_x,
        title_rect.y() + title_rect.height() as i32 - 1,
        drop_w,
        drop_h,
    );

    theme::fill_rect_color(
        canvas,
        Rect::new(drop_rect.x() + 3, drop_rect.y() + 3, drop_w, drop_h),
        Color::RGBA(0, 0, 0, 120),
    )?;
    theme::draw_panel_frame(canvas, drop_rect, BG_DROPDOWN, BORDER_STRONG)?;

    for (idx, item) in items.iter().enumerate() {
        let r = Rect::new(
            drop_rect.x() + 4,
            drop_rect.y() + 4 + idx as i32 * row_h,
            drop_w - 8,
            (row_h - 2) as u32,
        );
        let id = WidgetId::MenuItem(open_menu, idx);
        let hovered = state.hovered_widget == Some(id);
        if hovered {
            theme::fill_rect_color(canvas, r, crate::ui::theme::BG_SELECTED)?;
        }
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            12,
            if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY },
            item,
            r.x() + 10,
            r.y() + 6,
            frame,
        )?;
        hit_map.push(r, id, WidgetAction::TriggerMenuItem(open_menu, idx));
    }

    Ok(())
}

fn draw_padlock_icon(
    canvas: &mut WindowCanvas,
    x: i32,
    y: i32,
    locked: bool,
    color: Color,
) -> Result<(), String> {
    canvas.set_draw_color(color);
    // Shackle
    let shackle_shift = if locked { 0 } else { -2 };
    canvas.draw_line(
        Point::new(x + 2, y + 5 + shackle_shift),
        Point::new(x + 2, y + 1 + shackle_shift),
    )?;
    canvas.draw_line(
        Point::new(x + 2, y + 1 + shackle_shift),
        Point::new(x + 8, y + 1 + shackle_shift),
    )?;
    if locked {
        canvas.draw_line(Point::new(x + 8, y + 1), Point::new(x + 8, y + 5))?;
    } else {
        canvas.draw_line(Point::new(x + 8, y - 1), Point::new(x + 8, y + 1))?;
    }
    // Lock body
    theme::fill_rect_color(canvas, Rect::new(x + 1, y + 5, 9, 7), color)?;
    Ok(())
}

fn draw_divider(canvas: &mut WindowCanvas, x: i32, y: i32, h: i32) -> Result<(), String> {
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line(Point::new(x, y), Point::new(x, y + h))
}
