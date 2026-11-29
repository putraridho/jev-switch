//! The empty chat pane before the first message: a calm title, two lines on what jev does,
//! and a few things to try.

use crate::render::look::{self, Look, GUTTER};
use crate::render::wrap::wrap_to_width;
use crate::render::{truncate_to_width, Style};

const TITLE: &str = "What are we working on?";
const ABOUT: &str = "Each request goes to the model that fits it. Big ones get a planner and a team of cheaper workers.";
/// Things to try: what to type, and a faint note after it (empty for a plain request).
const TRY: [(&str, &str); 3] =
    [("explain how this project is laid out", ""), ("add a test for the case nobody covers", ""), ("/resume", "pick up a saved session")];
/// The widest the welcome's text runs, so it reads as a short block on a wide terminal.
const MAX_TEXT: usize = 60;
/// Blank rows above the title when the pane has them to spare.
const TOP: usize = 2;

/// The welcome's rows, indented to line up with the conversation's text column.
pub(super) fn welcome_rows(width: usize, style: Style) -> Vec<String> {
    let lk = Look::new(style);
    let text_w = width.saturating_sub(GUTTER).clamp(1, MAX_TEXT);
    let mut rows = vec![lk.strong(TITLE), String::new()];
    rows.extend(wrap_to_width(ABOUT, text_w).iter().map(|l| lk.secondary(l)));
    rows.push(String::new());
    rows.push(look::section("try", "", text_w, &lk));
    for (what, note) in TRY {
        let note = if note.is_empty() { String::new() } else { format!("   {}", lk.faint(note)) };
        rows.push(format!("{} {}{note}", lk.faint("›"), lk.ink(what)));
    }
    let pad = " ".repeat(GUTTER);
    rows.into_iter().map(|r| if r.is_empty() { r } else { truncate_to_width(&format!("{pad}{r}"), width) }).collect()
}

/// `rows` (the pane, its `used` newest rows at the bottom) with the welcome set into its top,
/// when it fits above them with a blank row between; otherwise `rows` as they were.
pub(super) fn over(mut rows: Vec<String>, used: usize, width: usize, style: Style) -> Vec<String> {
    let block = welcome_rows(width, style);
    let free = rows.len().saturating_sub(used);
    if free < block.len() + 1 {
        return rows;
    }
    let top = TOP.min(free - block.len() - 1);
    for (i, row) in block.into_iter().enumerate() {
        rows[top + i] = row;
    }
    rows
}
