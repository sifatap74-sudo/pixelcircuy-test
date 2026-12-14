use pixelcircuit::core::breadboard::BreadboardId;
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, GridRect};
use pixelcircuit::core::electrical::{
    clamp_size_scale, compute_component_stress_thermal, effective_thermal_ratings,
    ElectricalModelKind, PinDomain, StressLevel,
};
use pixelcircuit::core::topology::{
    BreadboardHoleRef, ComponentId, Endpoint, TerminalRef, WireId,
};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::commands::Selectable;
use crate::app::state::{AppState, ProbePolarity, ToolMode};
use crate::render::iso::IsoCamera;
use crate::render::sprites::{component_sprite_variant, component_sprite_variant_live, SpriteCache};
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_CANVAS,
    BORDER_SUBTLE, GRID_AXIS_X, GRID_AXIS_Y, GRID_MAJOR, GRID_MINOR, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};

const BREADBOARD_SURFACE_Z: f32 = 9.0;

#[allow(clippy::too_many_arguments)]
pub fn render_workspace(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
    sprites: &mut SpriteCache<'_>,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    theme::fill_rect_color(canvas, viewport, BG_CANVAS)?;
    canvas.set_clip_rect(Some(viewport));

    if state.show_grid {
        draw_isometric_grid(canvas, viewport, camera)?;
    }

    // 1. Render all breadboards sorted back-to-front.
    let mut bb_order: Vec<usize> = (0..state.topology.breadboards().len()).collect();
    bb_order.sort_by_key(|&idx| {
        let b = &state.topology.breadboards()[idx];
        (b.origin.x + b.origin.y, b.id.0)
    });

    for idx in bb_order {
        let bb = &state.topology.breadboards()[idx];
        sprites.draw_breadboard(
            canvas,
            bb.kind,
            bb.origin,
            bb.rotation,
            viewport,
            camera,
            255,
        )?;

        let bounds = bb.world_bounds();
        if state.is_selected(Selectable::Breadboard(bb.id)) {
            draw_iso_bounds_outline(canvas, bounds, viewport, camera, 9.0, ACCENT_CYAN)?;
        }

        // Designator tag at top-left corner of breadboard (+ lock tag if locked)
        let (bx, by) = camera.world_to_screen(bb.origin.x as f32, bb.origin.y as f32, viewport);
        let bb_tag = if bb.locked {
            format!("{} [LOCK]", bb.designator)
        } else {
            bb.designator.clone()
        };
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            10,
            if bb.locked { ACCENT_AMBER } else { TEXT_SECONDARY },
            &bb_tag,
            bx - 18,
            by - (14.0 * camera.zoom).round() as i32,
            frame,
        )?;
    }

    // 2. Highlight connected holes on hovered or inspected breadboard hole.
    draw_breadboard_hole_highlights(canvas, viewport, camera, state)?;

    // 3. Render wires and junctions on top of breadboards (thicker, cleaner strokes).
    let sol = state.transient.last_solution.as_ref();
    for wire in state.topology.wires() {
        let Some(pts) = state.topology.wire_polyline(wire.id, catalog) else {
            continue;
        };
        if pts.len() < 2 {
            continue;
        }
        let selected = state.is_selected(Selectable::Wire(wire.id));
        let hovered = state.hovered_wire == Some(wire.id);
        let (r, g, b) = wire.color.rgb();
        let line_color = if selected {
            ACCENT_CYAN
        } else if hovered {
            Color::RGB(r.saturating_add(45), g.saturating_add(45), b.saturating_add(45))
        } else {
            Color::RGB(r, g, b)
        };

        let mut screen_pts = Vec::with_capacity(pts.len());
        for (idx, gp) in pts.iter().enumerate() {
            let z_lift = if idx == 0 {
                endpoint_z_lift(wire.a, state)
            } else if idx + 1 == pts.len() {
                endpoint_z_lift(wire.b, state)
            } else {
                0.0
            };
            let (sx, sy) = camera.world_to_screen(gp.x as f32, gp.y as f32, viewport);
            screen_pts.push((sx, sy - (z_lift * camera.zoom).round() as i32));
        }

        draw_thick_polyline(canvas, &screen_pts, Color::RGBA(10, 12, 18, 225), selected || hovered, true)?;
        draw_thick_polyline(canvas, &screen_pts, line_color, selected || hovered, false)?;

        // Clean endpoint solder dots (keep terminal pins visible around them)
        for &(ex, ey) in &[screen_pts[0], screen_pts[screen_pts.len() - 1]] {
            theme::fill_rect_color(canvas, Rect::new(ex - 3, ey - 3, 6, 6), Color::RGBA(10, 12, 18, 220))?;
            theme::fill_rect_color(canvas, Rect::new(ex - 2, ey - 2, 4, 4), line_color)?;
        }
    }

    for junc in state.topology.junctions() {
        let (jx, jy) = camera.world_to_screen(junc.pos.x as f32, junc.pos.y as f32, viewport);
        theme::fill_rect_color(canvas, Rect::new(jx - 5, jy - 5, 10, 10), Color::RGBA(12, 15, 22, 245))?;
        theme::fill_rect_color(canvas, Rect::new(jx - 3, jy - 3, 6, 6), ACCENT_CYAN)?;
    }

    // 4. Render placed components sorted back-to-front by isometric depth.
    // NOTE: Floating component labels/badges are intentionally omitted here (preserved user patch).
    let mut comp_order: Vec<usize> = (0..state.topology.components().len()).collect();
    comp_order.sort_by_key(|&idx| {
        let c = &state.topology.components()[idx];
        (c.origin.x + c.origin.y, c.id.0)
    });

    for idx in comp_order {
        let comp = &state.topology.components()[idx];
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        let reading = sol.and_then(|s| s.component_readings.get(&comp.id));
        let led_brightness = if comp.damaged {
            0.0
        } else {
            reading.map_or(0.0, |r| r.led_brightness)
        };
        let eff_th = def.datasheet.thermal.as_ref().map(|th| {
            effective_thermal_ratings(
                def.electrical.model,
                &comp.params,
                def.electrical.max_power_watts,
                th,
            )
        });
        let ambient_c = state.topology.ambient_temp_c();
        let stress_opt = reading.and_then(|r| {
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
                ambient_c,
                eff_th.as_ref(),
            )
        });
        let fault_state = if comp.damaged {
            2
        } else if stress_opt
            .as_ref()
            .is_some_and(|st| matches!(st.level, StressLevel::Overloaded))
            || reading.is_some_and(|r| r.over_current_limit)
        {
            1
        } else {
            0
        };

        let variant = if comp.damaged {
            component_sprite_variant(def, &comp.params, 0.0)
        } else {
            component_sprite_variant_live(def, &comp.params, reading, led_brightness, frame)
        };
        let lift_z = component_z_lift(comp.id, state, catalog);
        let lift_px = (lift_z * camera.zoom).round() as i32;
        let comp_vp = Rect::new(
            viewport.x(),
            viewport.y() - lift_px,
            viewport.width(),
            viewport.height(),
        );

        sprites.draw_component(
            canvas,
            def,
            comp.origin,
            comp.rotation,
            comp.size_scale,
            variant,
            fault_state,
            comp_vp,
            camera,
            255,
        )?;

        let bounds =
            def.footprint
                .world_bounds_scaled(comp.origin, comp.rotation, comp.size_scale);

        // Subtle ambient light pool when an LED is energized by real simulated current
        if let ElectricalModelKind::Led(led_color) = def.electrical.model {
            if led_brightness > 0.02 {
                let cx = (bounds.min_x + bounds.max_x) as f32 * 0.5;
                let cy = (bounds.min_y + bounds.max_y) as f32 * 0.5;
                let (lx, ly) = camera.world_to_screen(cx, cy, viewport);
                let (lr, lg, lb) = led_color.rgba();
                let rad = ((12.0 + led_brightness.min(1.3) * 11.0) * camera.zoom.clamp(0.7, 1.5)) as i32;
                let a = (led_brightness.min(1.2) * 34.0) as u8;
                theme::fill_rect_color(
                    canvas,
                    Rect::new(lx - rad, ly - lift_px - (9.0 * camera.zoom) as i32 - rad / 2, (rad * 2) as u32, rad as u32),
                    Color::RGBA(lr, lg, lb, a),
                )?;
            }
        }

        // Terminal pads / floating warnings / hover highlights
        let picking_probe = state.floating_dmm.picking_probe.is_some();
        for pin in def
            .footprint
            .world_pins_scaled(comp.origin, comp.rotation, comp.size_scale)
        {
            let term = TerminalRef::new(comp.id, pin.id);
            let (px, py_base) = camera.world_to_screen(pin.pos.x as f32, pin.pos.y as f32, viewport);
            let py = py_base - lift_px;

            let is_hovered = state.hovered_terminal == Some(term);
            let is_floating = state.topology.components().len() > 1
                && state.netlist.floating_terminals.contains(&term);

            if is_hovered {
                theme::draw_rect_color(canvas, Rect::new(px - 6, py - 6, 13, 13), ACCENT_CYAN)?;
                theme::draw_rect_color(canvas, Rect::new(px - 5, py - 5, 11, 11), TEXT_PRIMARY)?;
            } else if state.active_tool == ToolMode::Wire || picking_probe {
                let dom_col = def
                    .electrical
                    .pins
                    .iter()
                    .find(|ep| ep.pin_id == pin.id)
                    .map_or(ACCENT_BLUE, |ep| match ep.domain {
                        PinDomain::Power => ACCENT_RED,
                        PinDomain::Ground => ACCENT_GREEN,
                        PinDomain::Analog => ACCENT_AMBER,
                        PinDomain::Digital(_) => ACCENT_CYAN,
                        PinDomain::MechanicalProxy => ACCENT_BLUE,
                    });
                theme::draw_rect_color(canvas, Rect::new(px - 4, py - 4, 9, 9), dom_col)?;
            } else if is_floating {
                theme::draw_rect_color(canvas, Rect::new(px - 4, py - 4, 9, 9), ACCENT_AMBER)?;
            }
        }

        if fault_state == 2 {
            draw_iso_bounds_outline(canvas, bounds, viewport, camera, lift_z, ACCENT_RED)?;
        } else if fault_state == 1 {
            draw_iso_bounds_outline(
                canvas,
                bounds,
                viewport,
                camera,
                lift_z,
                Color::RGB(249, 115, 22),
            )?;
        }
        if state.is_selected(Selectable::Component(comp.id)) {
            draw_iso_bounds_outline(canvas, bounds, viewport, camera, lift_z, ACCENT_CYAN)?;
        }
        if comp.locked {
            let (lx, ly) =
                camera.world_to_screen(bounds.min_x as f32, bounds.min_y as f32, viewport);
            draw_padlock_glyph(canvas, lx - 12, ly - lift_px - 18, ACCENT_AMBER)?;
        }

        // Dedicated Component Stress View overlay (only active when stress_view is toggled ON).
        if state.stress_view {
            if let Some(st) = stress_opt.or_else(|| {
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
                        ambient_c,
                        eff_th.as_ref(),
                    )
                } else {
                    None
                }
            }) {
                let cx = (bounds.min_x + bounds.max_x) as f32 * 0.5;
                let cy = (bounds.min_y + bounds.max_y) as f32 * 0.5;
                let (scx, scy) = camera.world_to_screen(cx, cy, viewport);
                let top_h = if def.footprint.body_height_px > 24 {
                    def.footprint.body_height_px as f32 * comp.size_scale.clamp(0.75, 1.65) + 6.0
                } else {
                    28.0
                };
                let pill_y = scy - lift_px - (top_h * camera.zoom.clamp(0.75, 1.4)).round() as i32;
                let (border_col, text_col) = match st.level {
                    StressLevel::Safe => (ACCENT_GREEN, ACCENT_GREEN),
                    StressLevel::HighStress => (ACCENT_AMBER, ACCENT_AMBER),
                    StressLevel::Overloaded => (Color::RGB(249, 115, 22), Color::RGB(253, 186, 116)),
                    StressLevel::Damaged => (ACCENT_RED, ACCENT_RED),
                };
                let has_thermal = def.datasheet.thermal.is_some();
                let label = if st.level == StressLevel::Damaged {
                    if has_thermal {
                        format!("{} DAMAGED ({:.0}C)", comp.designator, comp.temp_c)
                    } else {
                        format!("{} DAMAGED", comp.designator)
                    }
                } else if has_thermal {
                    format!("{} ({}) {:.0}C", st.summary_label, st.percent_label, comp.temp_c)
                } else {
                    format!("{} ({})", st.summary_label, st.percent_label)
                };
                let (tw, th) = text_cache.measure(fonts, FontRole::MonoBold, 10, &label)?;
                let box_w = tw + 10;
                let box_h = th + 6;
                let box_r = Rect::new(scx - (box_w as i32) / 2, pill_y - box_h as i32, box_w, box_h);
                theme::fill_rect_color(canvas, box_r, Color::RGBA(13, 17, 25, 232))?;
                theme::draw_rect_color(canvas, box_r, border_col)?;
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    10,
                    text_col,
                    &label,
                    box_r.x() + 5,
                    box_r.y() + 3,
                    frame,
                )?;
            }
        }
    }

    // 4b. Render attached Red (+) / Black (-) multimeter probe tips on workspace endpoints.
    if state.floating_dmm.open {
        draw_dmm_probe_marker(
            canvas,
            viewport,
            camera,
            state,
            catalog,
            state.floating_dmm.red_probe,
            ProbePolarity::Red,
        )?;
        draw_dmm_probe_marker(
            canvas,
            viewport,
            camera,
            state,
            catalog,
            state.floating_dmm.black_probe,
            ProbePolarity::Black,
        )?;
    }

    // 5. Render active wire draft polyline.
    if let Some(draft) = &state.wire_draft {
        if let Some(start_gp) = state.topology.endpoint_world_pos(draft.start, catalog) {
            let mut screen_pts = Vec::with_capacity(draft.waypoints.len() + 2);
            let (sx0, sy0) = camera.world_to_screen(start_gp.x as f32, start_gp.y as f32, viewport);
            let z0 = (endpoint_z_lift(draft.start, state) * camera.zoom).round() as i32;
            screen_pts.push((sx0, sy0 - z0));

            for wp in &draft.waypoints {
                let (wx, wy) = camera.world_to_screen(wp.x as f32, wp.y as f32, viewport);
                screen_pts.push((wx, wy));
            }

            let (end_gp, end_z) = if let Some(term) = state.hovered_terminal {
                let pos = state
                    .topology
                    .terminal_world_pos(term, catalog)
                    .unwrap_or(state.cursor_grid);
                (pos, endpoint_z_lift(Endpoint::Terminal(term), state))
            } else if let Some(href) = state.hovered_hole {
                let pos = state
                    .topology
                    .endpoint_world_pos(Endpoint::BreadboardHole(href), catalog)
                    .unwrap_or(state.cursor_grid);
                (pos, BREADBOARD_SURFACE_Z)
            } else {
                (state.cursor_grid, 0.0)
            };

            let (ex, ey) = camera.world_to_screen(end_gp.x as f32, end_gp.y as f32, viewport);
            screen_pts.push((ex, ey - (end_z * camera.zoom).round() as i32));

            let (r, g, b) = draft.color.rgb();
            draw_thick_polyline(canvas, &screen_pts, Color::RGBA(r, g, b, 230), true, false)?;
            theme::draw_rect_color(
                canvas,
                Rect::new(ex - 5, ey - (end_z * camera.zoom).round() as i32 - 5, 11, 11),
                ACCENT_CYAN,
            )?;
        }
    }

    // 6. Render ghost placement preview when placing or dragging a component from drawer.
    let active_place_id = state.placement_def_id.or(state.catalog_drag);
    if let Some(def_id) = active_place_id {
        if viewport.contains_point(state.cursor_pos) {
            if let Some(def) = catalog.by_id(def_id) {
                if let Some(kind) = breadboard_kind_for_def(def_id) {
                    sprites.draw_breadboard(
                        canvas,
                        kind,
                        state.cursor_grid,
                        state.placement_rotation,
                        viewport,
                        camera,
                        145,
                    )?;
                } else {
                    let ghost_scale = clamp_size_scale(
                        def.electrical.model,
                        def.footprint.pins.len(),
                        state.placement_size_scale,
                    );
                    let on_bb = def
                        .footprint
                        .world_pins_scaled(
                            state.cursor_grid,
                            state.placement_rotation,
                            ghost_scale,
                        )
                        .iter()
                        .any(|p| state.topology.find_breadboard_hole_at(p.pos).is_some());
                    let lift = if on_bb {
                        (BREADBOARD_SURFACE_Z * camera.zoom).round() as i32
                    } else {
                        0
                    };
                    let ghost_vp =
                        Rect::new(viewport.x(), viewport.y() - lift, viewport.width(), viewport.height());
                    let default_params: Vec<(&'static str, f64)> = def
                        .electrical
                        .params
                        .iter()
                        .map(|p| (p.key, p.default_value))
                        .collect();
                    let variant = component_sprite_variant(def, &default_params, 0.0);
                    sprites.draw_component(
                        canvas,
                        def,
                        state.cursor_grid,
                        state.placement_rotation,
                        ghost_scale,
                        variant,
                        0,
                        ghost_vp,
                        camera,
                        155,
                    )?;

                    for pin in def.footprint.world_pins_scaled(
                        state.cursor_grid,
                        state.placement_rotation,
                        ghost_scale,
                    ) {
                        let (px, py) =
                            camera.world_to_screen(pin.pos.x as f32, pin.pos.y as f32, viewport);
                        let snapped = state.topology.find_breadboard_hole_at(pin.pos).is_some();
                        let col = if snapped { ACCENT_GREEN } else { ACCENT_CYAN };
                        theme::draw_rect_color(canvas, Rect::new(px - 4, py - lift - 4, 9, 9), col)?;
                    }
                }
            }
        }
    }

    // 7. Box marquee selection rectangle.
    if let Some((a, b)) = state.marquee_drag {
        let rx = a.0.min(b.0);
        let ry = a.1.min(b.1);
        let rw = (a.0 - b.0).abs().max(1) as u32;
        let rh = (a.1 - b.1).abs().max(1) as u32;
        let r = Rect::new(rx, ry, rw, rh);
        theme::fill_rect_color(canvas, r, Color::RGBA(59, 130, 246, 40))?;
        theme::draw_rect_color(canvas, r, ACCENT_BLUE)?;
    }

    // 8. Top-left workspace HUD strip.
    let hud_text = if let Some(pol) = state.floating_dmm.picking_probe {
        match pol {
            ProbePolarity::Red => "Multimeter: Click a pin or breadboard hole for RED (+) probe  |  Esc to cancel".to_string(),
            ProbePolarity::Black => "Multimeter: Click a pin or breadboard hole for BLACK (COM) probe  |  Esc to cancel".to_string(),
        }
    } else if let Some(def_id) = active_place_id {
        let name = catalog.by_id(def_id).map_or(def_id, |d| d.name);
        format!(
            "Place: {} ({} deg)  |  Click/Drop to place, X/R to rotate, Esc to cancel",
            name,
            state.placement_rotation.degrees()
        )
    } else if state.wire_draft.is_some() {
        format!(
            "Routing {} wire  |  Click grid to bend, click terminal/hole/wire to finish, Esc to cancel",
            state.active_wire_color.label()
        )
    } else if state.movement_locked {
        format!(
            "MOVEMENT LOCKED  |  Circuit: {} comps, {} boards, {} wires  |  Zoom {}%",
            state.topology.components().len(),
            state.topology.breadboards().len(),
            state.topology.wires().len(),
            camera.zoom_percent()
        )
    } else {
        format!(
            "Circuit: {} comps, {} boards, {} wires  |  Zoom {}%",
            state.topology.components().len(),
            state.topology.breadboards().len(),
            state.topology.wires().len(),
            camera.zoom_percent()
        )
    };
    let (hud_tw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 11, &hud_text)?;
    let hud_w = (hud_tw + 20).min(viewport.width().saturating_sub(24));
    let hud_rect = Rect::new(viewport.x() + 12, viewport.y() + 10, hud_w, 26);
    theme::fill_rect_color(canvas, hud_rect, Color::RGBA(20, 24, 32, 224))?;
    theme::draw_rect_color(
        canvas,
        hud_rect,
        if state.movement_locked {
            ACCENT_AMBER
        } else {
            BORDER_SUBTLE
        },
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        11,
        if state.movement_locked {
            ACCENT_AMBER
        } else {
            TEXT_SECONDARY
        },
        &hud_text,
        hud_rect.x() + 9,
        hud_rect.y() + 6,
        frame,
    )?;

    // Bottom-right navigation hint.
    let hint = "Click: Select/Place  |  W: Wire  |  X/R: Rotate  |  Del: Delete  |  Right-drag: Pan  |  Scroll: Zoom";
    let (hw, _) = text_cache.measure(fonts, FontRole::UiRegular, 11, hint)?;
    let hint_x = viewport.x() + viewport.width() as i32 - hw as i32 - 14;
    let hint_y = viewport.y() + viewport.height() as i32 - 22;
    if hint_x > viewport.x() + 10 {
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            11,
            TEXT_MUTED,
            hint,
            hint_x,
            hint_y,
            frame,
        )?;
    }

    canvas.set_clip_rect(None);
    Ok(())
}

fn draw_dmm_probe_marker(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
    endpoint: Option<Endpoint>,
    polarity: ProbePolarity,
) -> Result<(), String> {
    let Some(ep) = endpoint else {
        return Ok(());
    };
    let Some(gp) = state.topology.endpoint_world_pos(ep, catalog) else {
        return Ok(());
    };
    let z_lift = endpoint_z_lift(ep, state);
    let (sx, sy0) = camera.world_to_screen(gp.x as f32, gp.y as f32, viewport);
    let sy = sy0 - (z_lift * camera.zoom).round() as i32;

    let (body_col, ring_col, x_off) = match polarity {
        ProbePolarity::Red => (ACCENT_RED, Color::RGB(254, 202, 202), -6),
        ProbePolarity::Black => (Color::RGB(28, 32, 40), Color::RGB(226, 232, 240), 6),
    };

    // Diagonal test lead needle pointing cleanly at pin/hole
    canvas.set_draw_color(ring_col);
    canvas.draw_line(Point::new(sx, sy), Point::new(sx + x_off, sy - 14))?;
    canvas.draw_line(Point::new(sx + 1, sy), Point::new(sx + x_off + 1, sy - 14))?;
    let cap = Rect::new(sx + x_off - 4, sy - 22, 9, 10);
    theme::fill_rect_color(canvas, cap, body_col)?;
    theme::draw_rect_color(canvas, cap, ring_col)?;
    Ok(())
}

pub fn breadboard_kind_for_def(def_id: &str) -> Option<pixelcircuit::core::breadboard::BreadboardKind> {
    match def_id {
        "breadboard_400" => Some(pixelcircuit::core::breadboard::BreadboardKind::Board400),
        "breadboard_830" => Some(pixelcircuit::core::breadboard::BreadboardKind::Board830),
        _ => None,
    }
}

pub fn component_z_lift(comp_id: ComponentId, state: &AppState, catalog: &ComponentCatalog) -> f32 {
    if let Some(comp) = state.topology.component(comp_id) {
        if let Some(def) = catalog.by_id(comp.def_id) {
            for pin in def.footprint.pins {
                if state
                    .netlist
                    .inserted_into
                    .contains_key(&TerminalRef::new(comp_id, pin.id))
                {
                    return BREADBOARD_SURFACE_Z;
                }
                if let Some(wpos) = def.footprint.world_pin_pos_scaled(
                    comp.origin,
                    comp.rotation,
                    comp.size_scale,
                    pin.id,
                ) {
                    if state.topology.find_breadboard_hole_at(wpos).is_some() {
                        return BREADBOARD_SURFACE_Z;
                    }
                }
            }
        }
    }
    0.0
}

fn endpoint_z_lift(ep: Endpoint, state: &AppState) -> f32 {
    match ep {
        Endpoint::BreadboardHole(_) => BREADBOARD_SURFACE_Z,
        Endpoint::Terminal(t) => {
            if state.netlist.inserted_into.contains_key(&t) {
                BREADBOARD_SURFACE_Z
            } else {
                0.0
            }
        }
        Endpoint::Junction(_) => 0.0,
    }
}

fn draw_breadboard_hole_highlights(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
) -> Result<(), String> {
    let target = state.hovered_hole.or(state.inspected_hole);
    let Some(href) = target else {
        return Ok(());
    };
    let Some(bb) = state.topology.breadboard(href.board) else {
        return Ok(());
    };
    let lift_px = (BREADBOARD_SURFACE_Z * camera.zoom).round() as i32;

    for cid in bb.connected_holes(href.hole) {
        if let Some(pos) = bb.hole_world_pos(cid) {
            let (hx, hy) = camera.world_to_screen(pos.x as f32, pos.y as f32, viewport);
            let sy = hy - lift_px;
            let color = if cid == href.hole {
                ACCENT_GREEN
            } else {
                ACCENT_CYAN
            };
            theme::draw_rect_color(canvas, Rect::new(hx - 4, sy - 4, 9, 9), color)?;
        }
    }
    Ok(())
}

fn draw_isometric_grid(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
) -> Result<(), String> {
    let extent = 48;
    for i in -extent..=extent {
        let is_origin = i == 0;
        let is_major = i % 4 == 0;

        let color_x = if is_origin {
            GRID_AXIS_Y
        } else if is_major {
            GRID_MAJOR
        } else {
            GRID_MINOR
        };
        canvas.set_draw_color(color_x);
        let (x1, y1) = camera.world_to_screen(i as f32, -extent as f32, viewport);
        let (x2, y2) = camera.world_to_screen(i as f32, extent as f32, viewport);
        canvas.draw_line(Point::new(x1, y1), Point::new(x2, y2))?;

        let color_y = if is_origin {
            GRID_AXIS_X
        } else if is_major {
            GRID_MAJOR
        } else {
            GRID_MINOR
        };
        canvas.set_draw_color(color_y);
        let (x3, y3) = camera.world_to_screen(-extent as f32, i as f32, viewport);
        let (x4, y4) = camera.world_to_screen(extent as f32, i as f32, viewport);
        canvas.draw_line(Point::new(x3, y3), Point::new(x4, y4))?;
    }
    Ok(())
}

fn draw_iso_bounds_outline(
    canvas: &mut WindowCanvas,
    bounds: GridRect,
    viewport: Rect,
    camera: &IsoCamera,
    z_lift: f32,
    color: Color,
) -> Result<(), String> {
    let lift_px = (z_lift * camera.zoom).round() as i32;
    let x0 = bounds.min_x as f32 - 0.55;
    let y0 = bounds.min_y as f32 - 0.55;
    let x1 = bounds.max_x as f32 + 0.55;
    let y1 = bounds.max_y as f32 + 0.55;
    let p0 = camera.world_to_screen(x0, y0, viewport);
    let p1 = camera.world_to_screen(x1, y0, viewport);
    let p2 = camera.world_to_screen(x1, y1, viewport);
    let p3 = camera.world_to_screen(x0, y1, viewport);
    canvas.set_draw_color(color);
    canvas.draw_line(Point::new(p0.0, p0.1 - lift_px), Point::new(p1.0, p1.1 - lift_px))?;
    canvas.draw_line(Point::new(p1.0, p1.1 - lift_px), Point::new(p2.0, p2.1 - lift_px))?;
    canvas.draw_line(Point::new(p2.0, p2.1 - lift_px), Point::new(p3.0, p3.1 - lift_px))?;
    canvas.draw_line(Point::new(p3.0, p3.1 - lift_px), Point::new(p0.0, p0.1 - lift_px))?;
    Ok(())
}

fn draw_thick_polyline(
    canvas: &mut WindowCanvas,
    pts: &[(i32, i32)],
    color: Color,
    thick: bool,
    outer_shadow: bool,
) -> Result<(), String> {
    canvas.set_draw_color(color);
    for seg in pts.windows(2) {
        let (x0, y0) = seg[0];
        let (x1, y1) = seg[1];
        // Clean uniform 3px base wire width, 4-5px outer shadow or active highlight
        canvas.draw_line(Point::new(x0, y0), Point::new(x1, y1))?;
        canvas.draw_line(Point::new(x0 + 1, y0), Point::new(x1 + 1, y1))?;
        canvas.draw_line(Point::new(x0, y0 + 1), Point::new(x1, y1 + 1))?;
        canvas.draw_line(Point::new(x0 - 1, y0), Point::new(x1 - 1, y1))?;
        canvas.draw_line(Point::new(x0, y0 - 1), Point::new(x1, y1 - 1))?;
        if thick || outer_shadow {
            canvas.draw_line(Point::new(x0 + 1, y0 + 1), Point::new(x1 + 1, y1 + 1))?;
            canvas.draw_line(Point::new(x0 - 1, y0 - 1), Point::new(x1 - 1, y1 - 1))?;
            if outer_shadow {
                canvas.draw_line(Point::new(x0 + 2, y0), Point::new(x1 + 2, y1))?;
                canvas.draw_line(Point::new(x0, y0 + 2), Point::new(x1, y1 + 2))?;
                canvas.draw_line(Point::new(x0 - 2, y0), Point::new(x1 - 2, y1))?;
                canvas.draw_line(Point::new(x0, y0 - 2), Point::new(x1, y1 - 2))?;
            }
        }
    }
    Ok(())
}

// =========================================================================
// Workspace Screen-Space Hit Testing
// =========================================================================

pub fn hit_test_terminal(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Option<TerminalRef> {
    let max_r2 = (12.0 * camera.zoom.clamp(0.8, 1.8)).powi(2) as i32;
    let mut best: Option<(i32, TerminalRef)> = None;
    for comp in state.topology.components().iter().rev() {
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        let lift_px = (component_z_lift(comp.id, state, catalog) * camera.zoom).round() as i32;
        for pin in def
            .footprint
            .world_pins_scaled(comp.origin, comp.rotation, comp.size_scale)
        {
            let (px, py) = camera.world_to_screen(pin.pos.x as f32, pin.pos.y as f32, viewport);
            let dx = sx - px;
            let dy = sy - (py - lift_px);
            let d2 = dx * dx + dy * dy;
            if d2 <= max_r2 && best.map_or(true, |(bd, _)| d2 < bd) {
                best = Some((d2, TerminalRef::new(comp.id, pin.id)));
            }
        }
    }
    best.map(|(_, t)| t)
}

pub fn hit_test_breadboard_hole(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
) -> Option<BreadboardHoleRef> {
    let lift_px = (BREADBOARD_SURFACE_Z * camera.zoom).round() as i32;
    let (wx, wy) = camera.screen_to_world_f(sx, sy + lift_px, viewport);
    let cand = GridPos::new(wx.round() as i32, wy.round() as i32);
    let max_r2 = (10.5 * camera.zoom.clamp(0.75, 1.8)).powi(2) as i32;

    for bb in state.topology.breadboards().iter().rev() {
        for dx in -1..=1 {
            for dy in -1..=1 {
                let p = cand.offset(dx, dy);
                if let Some(hole) = bb.hole_at_world_pos(p) {
                    let (hx, hy) = camera.world_to_screen(p.x as f32, p.y as f32, viewport);
                    let dist2 = (sx - hx).pow(2) + (sy - (hy - lift_px)).pow(2);
                    if dist2 <= max_r2 {
                        return Some(BreadboardHoleRef::new(bb.id, hole.id));
                    }
                }
            }
        }
    }
    None
}

pub fn hit_test_wire(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Option<(WireId, GridPos)> {
    let threshold2 = 64.0_f32; // 8 px matches slightly thicker wire stroke
    for wire in state.topology.wires().iter().rev() {
        let Some(pts) = state.topology.wire_polyline(wire.id, catalog) else {
            continue;
        };
        let mut spts = Vec::with_capacity(pts.len());
        for (idx, gp) in pts.iter().enumerate() {
            let z = if idx == 0 {
                endpoint_z_lift(wire.a, state)
            } else if idx + 1 == pts.len() {
                endpoint_z_lift(wire.b, state)
            } else {
                0.0
            };
            let (px, py) = camera.world_to_screen(gp.x as f32, gp.y as f32, viewport);
            spts.push((px as f32, (py - (z * camera.zoom).round() as i32) as f32));
        }
        for seg in spts.windows(2) {
            let d2 = dist_sq_to_segment(sx as f32, sy as f32, seg[0], seg[1]);
            if d2 <= threshold2 {
                let grid_pos = camera.screen_to_grid(sx, sy, viewport);
                return Some((wire.id, grid_pos));
            }
        }
    }
    None
}

pub fn hit_test_component(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Option<ComponentId> {
    let mut comp_order: Vec<usize> = (0..state.topology.components().len()).collect();
    comp_order.sort_by_key(|&idx| {
        let c = &state.topology.components()[idx];
        (c.origin.x + c.origin.y, c.id.0)
    });

    for idx in comp_order.into_iter().rev() {
        let comp = &state.topology.components()[idx];
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        let lift_px = (component_z_lift(comp.id, state, catalog) * camera.zoom).round() as i32;
        let (gx, gy) = camera.screen_to_world_f(sx, sy + lift_px + (8.0 * camera.zoom) as i32, viewport);
        let bounds =
            def.footprint
                .world_bounds_scaled(comp.origin, comp.rotation, comp.size_scale);
        if gx >= bounds.min_x as f32 - 0.65
            && gx <= bounds.max_x as f32 + 0.65
            && gy >= bounds.min_y as f32 - 0.65
            && gy <= bounds.max_y as f32 + 0.65
        {
            return Some(comp.id);
        }
        if def.electrical.model == ElectricalModelKind::DcMotor {
            let sz = comp.size_scale.clamp(0.75, 1.65);
            let cx = (bounds.min_x + bounds.max_x) as f32 * 0.5;
            let cy = (bounds.min_y + bounds.max_y) as f32 * 0.5;
            for (z_probe, half_span) in [(16.0, 0.72), (26.0, 0.68), (36.0, 0.42)] {
                let z_off = (z_probe * sz * camera.zoom).round() as i32;
                let (ugx, ugy) = camera.screen_to_world_f(sx, sy + lift_px + z_off, viewport);
                if (ugx - cx).abs() <= half_span && (ugy - cy).abs() <= half_span {
                    return Some(comp.id);
                }
            }
        }
    }
    None
}

pub fn hit_test_breadboard(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
) -> Option<BreadboardId> {
    let lift_px = (BREADBOARD_SURFACE_Z * camera.zoom).round() as i32;
    let (gx, gy) = camera.screen_to_world_f(sx, sy + lift_px, viewport);
    for bb in state.topology.breadboards().iter().rev() {
        let b = bb.world_bounds();
        if gx >= b.min_x as f32 - 0.5
            && gx <= b.max_x as f32 + 0.5
            && gy >= b.min_y as f32 - 0.5
            && gy <= b.max_y as f32 + 0.5
        {
            return Some(bb.id);
        }
    }
    None
}

pub fn collect_marquee_selection(
    rect: Rect,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Vec<Selectable> {
    let mut out = Vec::new();
    for comp in state.topology.components() {
        if let Some(def) = catalog.by_id(comp.def_id) {
            let b = def
                .footprint
                .world_bounds_scaled(comp.origin, comp.rotation, comp.size_scale);
            let cx = (b.min_x + b.max_x) as f32 * 0.5;
            let cy = (b.min_y + b.max_y) as f32 * 0.5;
            let lift_px = (component_z_lift(comp.id, state, catalog) * camera.zoom).round() as i32;
            let (sx, sy) = camera.world_to_screen(cx, cy, viewport);
            if rect.contains_point((sx, sy - lift_px)) {
                out.push(Selectable::Component(comp.id));
            }
        }
    }
    for bb in state.topology.breadboards() {
        let b = bb.world_bounds();
        let cx = (b.min_x + b.max_x) as f32 * 0.5;
        let cy = (b.min_y + b.max_y) as f32 * 0.5;
        let (sx, sy) = camera.world_to_screen(cx, cy, viewport);
        if rect.contains_point((sx, sy)) {
            out.push(Selectable::Breadboard(bb.id));
        }
    }
    out
}

fn draw_padlock_glyph(
    canvas: &mut WindowCanvas,
    x: i32,
    y: i32,
    color: Color,
) -> Result<(), String> {
    theme::fill_rect_color(canvas, Rect::new(x - 1, y + 3, 9, 7), Color::RGBA(12, 16, 24, 225))?;
    theme::draw_rect_color(canvas, Rect::new(x, y + 4, 7, 5), color)?;
    canvas.set_draw_color(color);
    canvas.draw_rect(Rect::new(x + 1, y, 5, 5))?;
    Ok(())
}

fn dist_sq_to_segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    if len2 <= 1e-4 {
        return (px - a.0).powi(2) + (py - a.1).powi(2);
    }
    let t = (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0);
    let qx = a.0 + t * dx;
    let qy = a.1 + t * dy;
    (px - qx).powi(2) + (py - qy).powi(2)
}
