pub fn clamp_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn line_byte_ranges(s: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        if ch == '\n' {
            let end = if idx > start && s.as_bytes()[idx - 1] == b'\r' {
                idx - 1
            } else {
                idx
            };
            ranges.push((start, end));
            start = idx + 1;
        }
    }
    let end = if s.len() > start && s.as_bytes()[s.len() - 1] == b'\r' {
        s.len() - 1
    } else {
        s.len()
    };
    ranges.push((start, end));
    ranges
}

pub fn cursor_line_col(s: &str, cursor: usize) -> (usize, usize) {
    let cur = clamp_char_boundary(s, cursor);
    let ranges = line_byte_ranges(s);
    for (line_idx, &(start, end)) in ranges.iter().enumerate() {
        if cur >= start && cur <= end {
            return (line_idx, s[start..cur].chars().count());
        }
        // Cursor positioned right on '\r' of "\r\n" maps to end of line
        if cur > end && line_idx + 1 < ranges.len() && cur < ranges[line_idx + 1].0 {
            return (line_idx, s[start..end].chars().count());
        }
    }
    let last_idx = ranges.len().saturating_sub(1);
    let (ls, le) = ranges[last_idx];
    (last_idx, s[ls..le].chars().count())
}

pub fn line_col_to_byte(s: &str, line: usize, col: usize) -> usize {
    let ranges = line_byte_ranges(s);
    let clamped_line = line.min(ranges.len().saturating_sub(1));
    let (start, end) = ranges[clamped_line];
    let slice = &s[start..end];
    let mut byte_off = slice.len();
    for (ci, (bi, _)) in slice.char_indices().enumerate() {
        if ci == col {
            byte_off = bi;
            break;
        }
    }
    start + byte_off
}

pub fn selected_range(s: &str, cursor: usize, sel_anchor: Option<usize>) -> Option<(usize, usize)> {
    let anchor = clamp_char_boundary(s, sel_anchor?);
    let cur = clamp_char_boundary(s, cursor);
    if anchor == cur {
        None
    } else if anchor < cur {
        Some((anchor, cur))
    } else {
        Some((cur, anchor))
    }
}

pub fn selected_text(s: &str, cursor: usize, sel_anchor: Option<usize>) -> Option<String> {
    let (a, b) = selected_range(s, cursor, sel_anchor)?;
    Some(s[a..b].to_string())
}

fn delete_selection_if_any(
    s: &mut String,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
) -> bool {
    if let Some((a, b)) = selected_range(s, *cursor, *sel_anchor) {
        s.replace_range(a..b, "");
        *cursor = a;
        *sel_anchor = None;
        true
    } else {
        *sel_anchor = None;
        false
    }
}

pub fn insert_text(
    s: &mut String,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    raw_text: &str,
) {
    let normalized = raw_text.replace("\r\n", "\n").replace('\r', "\n");
    if normalized.is_empty() && selected_range(s, *cursor, *sel_anchor).is_none() {
        return;
    }
    delete_selection_if_any(s, cursor, sel_anchor);
    let pos = clamp_char_boundary(s, *cursor);
    s.insert_str(pos, &normalized);
    *cursor = pos + normalized.len();
    *preferred_col = None;
}

pub fn insert_newline_auto_indent(
    s: &mut String,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
) {
    delete_selection_if_any(s, cursor, sel_anchor);
    let pos = clamp_char_boundary(s, *cursor);
    let (line_idx, _) = cursor_line_col(s, pos);
    let ranges = line_byte_ranges(s);
    let (ls, _) = ranges[line_idx];
    let prefix = &s[ls..pos];
    let mut indent: String = prefix
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    if prefix.trim_end().ends_with('{') {
        indent.push_str("  ");
    }
    let insertion = format!("\n{indent}");
    s.insert_str(pos, &insertion);
    *cursor = pos + insertion.len();
    *preferred_col = None;
}

pub fn backspace(
    s: &mut String,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
) -> bool {
    *preferred_col = None;
    if delete_selection_if_any(s, cursor, sel_anchor) {
        return true;
    }
    let cur = clamp_char_boundary(s, *cursor);
    if cur == 0 {
        *cursor = 0;
        return false;
    }
    let prev = s[..cur]
        .char_indices()
        .last()
        .map(|(idx, _)| idx)
        .unwrap_or(0);
    s.replace_range(prev..cur, "");
    *cursor = prev;
    true
}

pub fn delete_forward(
    s: &mut String,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
) -> bool {
    *preferred_col = None;
    if delete_selection_if_any(s, cursor, sel_anchor) {
        return true;
    }
    let cur = clamp_char_boundary(s, *cursor);
    if cur >= s.len() {
        *cursor = s.len();
        return false;
    }
    let ch_len = s[cur..].chars().next().map(|c| c.len_utf8()).unwrap_or(0);
    if ch_len == 0 {
        return false;
    }
    s.replace_range(cur..cur + ch_len, "");
    *cursor = cur;
    true
}

pub fn cut_selection(
    s: &mut String,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
) -> Option<String> {
    let copied = selected_text(s, *cursor, *sel_anchor)?;
    delete_selection_if_any(s, cursor, sel_anchor);
    *preferred_col = None;
    Some(copied)
}

pub fn select_all(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
) {
    *sel_anchor = Some(0);
    *cursor = s.len();
    *preferred_col = None;
}

fn update_selection_for_move(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    extend_selection: bool,
) {
    let cur = clamp_char_boundary(s, *cursor);
    if extend_selection {
        if sel_anchor.is_none() {
            *sel_anchor = Some(cur);
        }
    } else {
        *sel_anchor = None;
    }
}

pub fn move_left(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    extend_selection: bool,
) {
    *preferred_col = None;
    if !extend_selection {
        if let Some((a, _)) = selected_range(s, *cursor, *sel_anchor) {
            *cursor = a;
            *sel_anchor = None;
            return;
        }
    }
    update_selection_for_move(s, cursor, sel_anchor, extend_selection);
    let cur = clamp_char_boundary(s, *cursor);
    if cur > 0 {
        *cursor = s[..cur]
            .char_indices()
            .last()
            .map(|(i, _)| i)
            .unwrap_or(0);
    }
    if *sel_anchor == Some(*cursor) {
        *sel_anchor = None;
    }
}

pub fn move_right(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    extend_selection: bool,
) {
    *preferred_col = None;
    if !extend_selection {
        if let Some((_, b)) = selected_range(s, *cursor, *sel_anchor) {
            *cursor = b;
            *sel_anchor = None;
            return;
        }
    }
    update_selection_for_move(s, cursor, sel_anchor, extend_selection);
    let cur = clamp_char_boundary(s, *cursor);
    if cur < s.len() {
        let len = s[cur..].chars().next().map(|c| c.len_utf8()).unwrap_or(0);
        *cursor = cur + len;
    }
    if *sel_anchor == Some(*cursor) {
        *sel_anchor = None;
    }
}

pub fn move_up(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    extend_selection: bool,
) {
    move_vertical(s, cursor, sel_anchor, preferred_col, -1, extend_selection);
}

pub fn move_down(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    extend_selection: bool,
) {
    move_vertical(s, cursor, sel_anchor, preferred_col, 1, extend_selection);
}

pub fn move_page(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    page_lines: usize,
    down: bool,
    extend_selection: bool,
) {
    let delta = page_lines.max(1) as isize * if down { 1 } else { -1 };
    move_vertical(s, cursor, sel_anchor, preferred_col, delta, extend_selection);
}

fn move_vertical(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    line_delta: isize,
    extend_selection: bool,
) {
    update_selection_for_move(s, cursor, sel_anchor, extend_selection);
    let ranges = line_byte_ranges(s);
    let (cur_line, cur_col) = cursor_line_col(s, *cursor);
    let target_col = preferred_col.unwrap_or(cur_col);
    *preferred_col = Some(target_col);

    let max_line = ranges.len().saturating_sub(1) as isize;
    let next_line = (cur_line as isize + line_delta).clamp(0, max_line) as usize;
    *cursor = line_col_to_byte(s, next_line, target_col);
    if *sel_anchor == Some(*cursor) {
        *sel_anchor = None;
    }
}

pub fn move_home(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    extend_selection: bool,
) {
    update_selection_for_move(s, cursor, sel_anchor, extend_selection);
    let (line_idx, _) = cursor_line_col(s, *cursor);
    *cursor = line_col_to_byte(s, line_idx, 0);
    *preferred_col = None;
    if *sel_anchor == Some(*cursor) {
        *sel_anchor = None;
    }
}

pub fn move_end(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    extend_selection: bool,
) {
    update_selection_for_move(s, cursor, sel_anchor, extend_selection);
    let ranges = line_byte_ranges(s);
    let (line_idx, _) = cursor_line_col(s, *cursor);
    *cursor = ranges[line_idx].1;
    *preferred_col = None;
    if *sel_anchor == Some(*cursor) {
        *sel_anchor = None;
    }
}

pub fn set_cursor_from_line_col(
    s: &str,
    cursor: &mut usize,
    sel_anchor: &mut Option<usize>,
    preferred_col: &mut Option<usize>,
    line: usize,
    col: usize,
    extend_selection: bool,
) {
    update_selection_for_move(s, cursor, sel_anchor, extend_selection);
    *cursor = line_col_to_byte(s, line, col);
    *preferred_col = None;
    if *sel_anchor == Some(*cursor) {
        *sel_anchor = None;
    }
}

pub fn ensure_cursor_visible(
    s: &str,
    cursor: usize,
    scroll: &mut usize,
    visible_lines: usize,
) {
    let vis = visible_lines.max(1);
    let (line_idx, _) = cursor_line_col(s, cursor);
    if line_idx < *scroll {
        *scroll = line_idx;
    } else if line_idx >= *scroll + vis {
        *scroll = line_idx + 1 - vis;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_move_backspace_and_auto_indent_work() {
        let mut s = "void setup() {\n  pinMode(13, OUTPUT);\n}".to_string();
        let mut cur = s.len() - 2; // end of second line before \n}
        let mut anchor = None;
        let mut pref = None;

        insert_newline_auto_indent(&mut s, &mut cur, &mut anchor, &mut pref);
        assert_eq!(s, "void setup() {\n  pinMode(13, OUTPUT);\n  \n}");
        assert_eq!(cursor_line_col(&s, cur), (2, 2));

        insert_text(&mut s, &mut cur, &mut anchor, &mut pref, "digitalWrite(13, HIGH);");
        assert_eq!(cursor_line_col(&s, cur), (2, 25));

        move_home(&s, &mut cur, &mut anchor, &mut pref, false);
        assert_eq!(cursor_line_col(&s, cur), (2, 0));
        move_right(&s, &mut cur, &mut anchor, &mut pref, true);
        move_right(&s, &mut cur, &mut anchor, &mut pref, true);
        assert_eq!(selected_text(&s, cur, anchor).as_deref(), Some("  "));
        let cut = cut_selection(&mut s, &mut cur, &mut anchor, &mut pref);
        assert_eq!(cut.as_deref(), Some("  "));
        assert_eq!(cursor_line_col(&s, cur), (2, 0));

        backspace(&mut s, &mut cur, &mut anchor, &mut pref); // joins line 2 back to line 1
        assert_eq!(cursor_line_col(&s, cur), (1, 22));
    }

    #[test]
    fn trailing_blank_line_is_counted_and_navigable() {
        let mut s = "int x = 1;".to_string();
        let mut cur = s.len();
        let mut anchor = None;
        let mut pref = None;
        insert_newline_auto_indent(&mut s, &mut cur, &mut anchor, &mut pref);
        assert_eq!(s, "int x = 1;\n");
        let ranges = line_byte_ranges(&s);
        assert_eq!(ranges.len(), 2);
        assert_eq!(cursor_line_col(&s, cur), (1, 0));

        move_up(&s, &mut cur, &mut anchor, &mut pref, false);
        assert_eq!(cursor_line_col(&s, cur), (0, 0));
        move_end(&s, &mut cur, &mut anchor, &mut pref, false);
        assert_eq!(cursor_line_col(&s, cur), (0, 10));
        delete_forward(&mut s, &mut cur, &mut anchor, &mut pref);
        assert_eq!(s, "int x = 1;");
    }

    #[test]
    fn click_line_col_and_select_all_replace() {
        let mut s = "abc\ndefg\nh".to_string();
        let mut cur = 0usize;
        let mut anchor = None;
        let mut pref = None;

        set_cursor_from_line_col(&s, &mut cur, &mut anchor, &mut pref, 1, 99, false);
        assert_eq!(cursor_line_col(&s, cur), (1, 4));

        select_all(&s, &mut cur, &mut anchor, &mut pref);
        insert_text(&mut s, &mut cur, &mut anchor, &mut pref, "new\r\ncode");
        assert_eq!(s, "new\ncode");
        assert_eq!(cursor_line_col(&s, cur), (1, 4));
    }
}
