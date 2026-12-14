use sdl2::rect::Rect;

use crate::ui::theme::{SPLITTER_SIZE, STATUS_BAR_HEIGHT, TITLE_BAR_HEIGHT, TOOLBAR_HEIGHT};

#[derive(Debug, Clone, Copy)]
pub struct WorkspaceLayout {
    pub window_w: i32,
    pub window_h: i32,
    pub title_bar: Rect,
    pub toolbar: Rect,
    pub left_panel: Rect,
    pub left_splitter: Rect,
    pub center_workspace: Rect,
    pub right_splitter: Rect,
    pub right_panel: Rect,
    pub bottom_splitter: Rect,
    pub bottom_panel: Rect,
    pub status_bar: Rect,
}

impl WorkspaceLayout {
    pub fn compute(
        window_w: u32,
        window_h: u32,
        desired_left_w: i32,
        desired_right_w: i32,
        desired_bottom_h: i32,
        drawer_open: bool,
    ) -> Self {
        let w = (window_w as i32).max(720);
        let h = (window_h as i32).max(480);

        let title_bar = Rect::new(0, 0, w as u32, TITLE_BAR_HEIGHT as u32);
        let toolbar = Rect::new(0, TITLE_BAR_HEIGHT, w as u32, TOOLBAR_HEIGHT as u32);
        let status_bar = Rect::new(0, h - STATUS_BAR_HEIGHT, w as u32, STATUS_BAR_HEIGHT as u32);

        let body_top = TITLE_BAR_HEIGHT + TOOLBAR_HEIGHT;
        let body_bottom = h - STATUS_BAR_HEIGHT;
        let body_h = (body_bottom - body_top).max(200);

        let min_center_w = 280;
        let (left_w, left_split_w) = if drawer_open {
            let max_left = (w - min_center_w - 220 - SPLITTER_SIZE * 2).max(190);
            (desired_left_w.clamp(190, max_left.min(420)), SPLITTER_SIZE)
        } else {
            (0, 0)
        };

        let max_right = (w - min_center_w - left_w - left_split_w - SPLITTER_SIZE).max(210);
        let right_w = desired_right_w.clamp(210, max_right.min(440));

        let center_col_x = left_w + left_split_w;
        let center_col_w = (w - left_w - left_split_w - right_w - SPLITTER_SIZE).max(min_center_w);

        let min_workspace_h = 160;
        let max_bottom = (body_h - min_workspace_h - SPLITTER_SIZE).max(110);
        let bottom_h = desired_bottom_h.clamp(110, max_bottom.min(360));
        let workspace_h = (body_h - bottom_h - SPLITTER_SIZE).max(min_workspace_h);

        let left_panel = Rect::new(0, body_top, left_w as u32, body_h as u32);
        let left_splitter = Rect::new(left_w, body_top, left_split_w as u32, body_h as u32);

        let right_x = center_col_x + center_col_w + SPLITTER_SIZE;
        let right_splitter = Rect::new(
            center_col_x + center_col_w,
            body_top,
            SPLITTER_SIZE as u32,
            body_h as u32,
        );
        let right_panel = Rect::new(right_x, body_top, right_w as u32, body_h as u32);

        let center_workspace = Rect::new(
            center_col_x,
            body_top,
            center_col_w as u32,
            workspace_h as u32,
        );
        let bottom_splitter = Rect::new(
            center_col_x,
            body_top + workspace_h,
            center_col_w as u32,
            SPLITTER_SIZE as u32,
        );
        let bottom_panel = Rect::new(
            center_col_x,
            body_top + workspace_h + SPLITTER_SIZE,
            center_col_w as u32,
            bottom_h as u32,
        );

        Self {
            window_w: w,
            window_h: h,
            title_bar,
            toolbar,
            left_panel,
            left_splitter,
            center_workspace,
            right_splitter,
            right_panel,
            bottom_splitter,
            bottom_panel,
            status_bar,
        }
    }
}
