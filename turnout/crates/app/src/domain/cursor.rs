//! Pure UTF-8 caret, word, line and paragraph navigation helpers for Turnout's composer draft.

/// Returns the nearest UTF-8 character boundary strictly before `idx` (or `0`).
pub fn prev_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len()).saturating_sub(1);
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Returns the nearest UTF-8 character boundary strictly after `idx` (or `s.len()`).
pub fn next_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len()).saturating_add(1).min(s.len());
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

fn clamp_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Returns the start of the previous word before `idx` (macOS `Option+Left` / `Ctrl+Left`).
pub fn prev_word_boundary(s: &str, idx: usize) -> usize {
    let mut pos = clamp_char_boundary(s, idx);
    while pos > 0 {
        let prev = prev_char_boundary(s, pos);
        let ch = s[prev..pos].chars().next().unwrap_or(' ');
        if is_word_char(ch) {
            break;
        }
        pos = prev;
    }
    while pos > 0 {
        let prev = prev_char_boundary(s, pos);
        let ch = s[prev..pos].chars().next().unwrap_or(' ');
        if !is_word_char(ch) {
            break;
        }
        pos = prev;
    }
    pos
}

/// Returns the end of the next word after `idx` (macOS `Option+Right` / `Ctrl+Right`).
pub fn next_word_boundary(s: &str, idx: usize) -> usize {
    let mut pos = clamp_char_boundary(s, idx);
    let len = s.len();
    while pos < len {
        let next = next_char_boundary(s, pos);
        let ch = s[pos..next].chars().next().unwrap_or(' ');
        if is_word_char(ch) {
            break;
        }
        pos = next;
    }
    while pos < len {
        let next = next_char_boundary(s, pos);
        let ch = s[pos..next].chars().next().unwrap_or(' ');
        if !is_word_char(ch) {
            break;
        }
        pos = next;
    }
    pos
}

/// Returns the byte offset of the start of the line containing `idx` (`Cmd+Left` / `Home`).
pub fn line_start_at(s: &str, idx: usize) -> usize {
    let pos = clamp_char_boundary(s, idx);
    s[..pos].rfind('\n').map_or(0, |nl| nl + 1)
}

/// Returns the byte offset of the end of the line containing `idx` (`Cmd+Right` / `End`).
pub fn line_end_at(s: &str, idx: usize) -> usize {
    let pos = clamp_char_boundary(s, idx);
    s[pos..].find('\n').map_or(s.len(), |rel| pos + rel)
}

/// Moves one line up from `idx`, preserving the character column (or to `0` on the first line).
pub fn move_line_up(s: &str, idx: usize) -> usize {
    let pos = clamp_char_boundary(s, idx);
    let cur_start = line_start_at(s, pos);
    if cur_start == 0 {
        return 0;
    }
    let col = s[cur_start..pos].chars().count();
    let prev_end = cur_start - 1;
    let prev_start = line_start_at(s, prev_end);
    byte_at_char_col(s, prev_start, prev_end, col)
}

/// Moves one line down from `idx`, preserving the character column (or to `s.len()` on the last line).
pub fn move_line_down(s: &str, idx: usize) -> usize {
    let pos = clamp_char_boundary(s, idx);
    let cur_start = line_start_at(s, pos);
    let cur_end = line_end_at(s, pos);
    if cur_end >= s.len() {
        return s.len();
    }
    let col = s[cur_start..pos].chars().count();
    let next_start = cur_end + 1;
    let next_end = line_end_at(s, next_start);
    byte_at_char_col(s, next_start, next_end, col)
}

/// Moves to the start of the current paragraph/line, or the previous line if already at line start (`Option+Up`).
pub fn prev_paragraph_boundary(s: &str, idx: usize) -> usize {
    let pos = clamp_char_boundary(s, idx);
    let start = line_start_at(s, pos);
    if pos > start || start == 0 {
        start
    } else {
        line_start_at(s, start - 1)
    }
}

/// Moves to the end of the current paragraph/line, or the next line if already at line end (`Option+Down`).
pub fn next_paragraph_boundary(s: &str, idx: usize) -> usize {
    let pos = clamp_char_boundary(s, idx);
    let end = line_end_at(s, pos);
    if pos < end || end >= s.len() {
        end
    } else {
        line_end_at(s, end + 1)
    }
}

fn byte_at_char_col(s: &str, line_start: usize, line_end: usize, target_col: usize) -> usize {
    let line = &s[line_start..line_end];
    for (col, (byte_off, _)) in line.char_indices().enumerate() {
        if col == target_col {
            return line_start + byte_off;
        }
    }
    line_end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_boundaries_skip_words_and_punctuation_like_macos() {
        let s = "hello, world! src/app/live.rs";
        assert_eq!(prev_word_boundary(s, s.len()), 27); // before "rs"
        assert_eq!(prev_word_boundary(s, 27), 22); // before "live"
        assert_eq!(prev_word_boundary(s, 22), 18); // before "app"
        assert_eq!(prev_word_boundary(s, 18), 14); // before "src"
        assert_eq!(prev_word_boundary(s, 14), 7); // before "world"
        assert_eq!(prev_word_boundary(s, 7), 0); // before "hello"

        assert_eq!(next_word_boundary(s, 0), 5); // after "hello"
        assert_eq!(next_word_boundary(s, 5), 12); // after "world"
        assert_eq!(next_word_boundary(s, 12), 17); // after "src"
        assert_eq!(next_word_boundary(s, 17), 21); // after "app"
        assert_eq!(next_word_boundary(s, 21), 26); // after "live"
        assert_eq!(next_word_boundary(s, 26), s.len()); // after "rs"
    }

    #[test]
    fn line_and_vertical_navigation_respects_newlines_and_utf8() {
        let s = "first line\ncafé\nlast line";
        let line2_start = 11;
        let line2_end = line2_start + "café".len();
        let line3_start = line2_end + 1;

        assert_eq!(line_start_at(s, line2_start + 3), line2_start);
        assert_eq!(line_end_at(s, line2_start + 3), line2_end);
        assert_eq!(move_line_up(s, line3_start + 6), line2_end); // clamps column 6 to end of "café"
        assert_eq!(move_line_up(s, line2_start + 2), 2); // column 2 on line 1
        assert_eq!(move_line_up(s, 4), 0); // first line goes to 0
        assert_eq!(move_line_down(s, 2), line2_start + 2);
        assert_eq!(move_line_down(s, line3_start + 1), s.len()); // last line goes to end

        assert_eq!(prev_paragraph_boundary(s, line2_start + 3), line2_start);
        assert_eq!(prev_paragraph_boundary(s, line2_start), 0);
        assert_eq!(next_paragraph_boundary(s, line2_start + 1), line2_end);
        assert_eq!(next_paragraph_boundary(s, line2_end), s.len());
    }
}
