use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::WindowCanvas;

pub const BG_CANVAS: Color = Color::RGBA(13, 16, 21, 255);
pub const BG_PANEL: Color = Color::RGBA(20, 24, 32, 255);
pub const BG_PANEL_HEADER: Color = Color::RGBA(25, 30, 40, 255);
pub const BG_SURFACE: Color = Color::RGBA(28, 34, 46, 255);
pub const BG_SURFACE_HOVER: Color = Color::RGBA(38, 46, 62, 255);
pub const BG_SURFACE_ACTIVE: Color = Color::RGBA(47, 57, 77, 255);
pub const BG_INPUT: Color = Color::RGBA(15, 19, 26, 255);
pub const BG_SELECTED: Color = Color::RGBA(28, 56, 102, 255);
pub const BG_SELECTED_HOVER: Color = Color::RGBA(36, 69, 124, 255);
pub const BG_DROPDOWN: Color = Color::RGBA(24, 29, 39, 250);

pub const BORDER_SUBTLE: Color = Color::RGBA(38, 46, 61, 255);
pub const BORDER_STRONG: Color = Color::RGBA(58, 70, 92, 255);
pub const BORDER_FOCUS: Color = Color::RGBA(59, 130, 246, 255);
pub const SPLITTER_HOVER: Color = Color::RGBA(59, 130, 246, 180);

pub const ACCENT_BLUE: Color = Color::RGBA(59, 130, 246, 255);
pub const ACCENT_CYAN: Color = Color::RGBA(34, 211, 238, 255);
pub const ACCENT_GREEN: Color = Color::RGBA(34, 197, 94, 255);
pub const ACCENT_AMBER: Color = Color::RGBA(245, 158, 11, 255);
pub const ACCENT_RED: Color = Color::RGBA(239, 68, 68, 255);

pub const TEXT_PRIMARY: Color = Color::RGBA(230, 237, 243, 255);
pub const TEXT_SECONDARY: Color = Color::RGBA(154, 166, 184, 255);
pub const TEXT_MUTED: Color = Color::RGBA(102, 116, 138, 255);

pub const GRID_MINOR: Color = Color::RGBA(26, 32, 43, 255);
pub const GRID_MAJOR: Color = Color::RGBA(39, 49, 66, 255);
pub const GRID_AXIS_X: Color = Color::RGBA(74, 122, 196, 180);
pub const GRID_AXIS_Y: Color = Color::RGBA(45, 155, 130, 180);

pub const TITLE_BAR_HEIGHT: i32 = 32;
pub const TOOLBAR_HEIGHT: i32 = 38;
pub const STATUS_BAR_HEIGHT: i32 = 24;
pub const PANEL_HEADER_HEIGHT: i32 = 30;
pub const SPLITTER_SIZE: i32 = 5;

pub fn fill_rect_color(canvas: &mut WindowCanvas, rect: Rect, color: Color) -> Result<(), String> {
    canvas.set_draw_color(color);
    canvas.fill_rect(rect)
}

pub fn draw_rect_color(canvas: &mut WindowCanvas, rect: Rect, color: Color) -> Result<(), String> {
    canvas.set_draw_color(color);
    canvas.draw_rect(rect)
}

pub fn draw_panel_frame(
    canvas: &mut WindowCanvas,
    rect: Rect,
    bg: Color,
    border: Color,
) -> Result<(), String> {
    fill_rect_color(canvas, rect, bg)?;
    draw_rect_color(canvas, rect, border)
}

pub fn draw_control_box(
    canvas: &mut WindowCanvas,
    rect: Rect,
    hovered: bool,
    active: bool,
    selected: bool,
) -> Result<(), String> {
    let bg = if selected {
        if hovered {
            BG_SELECTED_HOVER
        } else {
            BG_SELECTED
        }
    } else if active {
        BG_SURFACE_ACTIVE
    } else if hovered {
        BG_SURFACE_HOVER
    } else {
        BG_SURFACE
    };

    let border = if selected {
        ACCENT_BLUE
    } else if hovered || active {
        BORDER_STRONG
    } else {
        BORDER_SUBTLE
    };

    fill_rect_color(canvas, rect, bg)?;
    draw_rect_color(canvas, rect, border)?;

    // Subtle 1px top inner highlight gives controls depth without visual noise.
    if rect.width() > 4 && rect.height() > 4 {
        let highlight = if selected {
            Color::RGBA(147, 197, 253, 55)
        } else {
            Color::RGBA(255, 255, 255, 16)
        };
        canvas.set_draw_color(highlight);
        canvas.draw_line(
            (rect.x() + 1, rect.y() + 1),
            (rect.x() + rect.width() as i32 - 2, rect.y() + 1),
        )?;
    }

    Ok(())
}
