//! A list sheet in the jev look: the shape the `/` menu and the command palette share.
//!
//! ```text
//! ━━ COMMANDS ━━━━━━━━━━━━━━━━━━━━━━━━━ 1/61
//! › /mo
//! ────────────────────────────────────────────
//! MODEL
//! ▸ Pin a model or provider            /model
//!   Set how hard the model thinks     /effort
//! ┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄
//! /model [target]
//! [↑↓] move   [tab] complete   [⏎] run   [esc] close
//! ```
//!
//! Nothing is filled: the selected row gets `▸` and ink, the rest stay secondary. Group labels
//! are faint capitals, and only shown when each group's rows sit together. Every row is cut
//! to the width; plain text with colour off.

use crate::render::look::{self, Look};
use crate::render::{display_width, truncate_to_width};

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRow {
    /// The group it belongs to (`model`, `session`); `None` for an ungrouped list.
    pub group: Option<&'static str>,
    /// What the row says, on the left.
    pub text: String,
    /// Flush right: the command or shortcut (`/model`, `ctrl n`); may be empty.
    pub right: String,
    pub selected: bool,
}

/// What a sheet shows, top to bottom.
#[derive(Debug, Clone, Default)]
pub struct Sheet<'a> {
    /// Set into the bright top rule, in capitals.
    pub title: &'a str,
    /// Faint, flush right on the top rule (`1/61`, `now opus`); may be empty.
    pub meta: &'a str,
    /// What was typed to filter; the placeholder shows while it is empty.
    pub filter: &'a str,
    pub placeholder: &'a str,
    pub rows: Vec<SheetRow>,
    /// Painted rows about the selected row, under a dashed rule; none leaves the rule off.
    pub detail: Vec<String>,
    /// Keycap hints on the last row.
    pub keys: &'a [(&'a str, &'a str)],
    /// Faint, flush right on the keys row (`61 commands`); may be empty.
    pub keys_right: &'a str,
}

/// A list row: `text` on the left (cut to leave room), `right` flush right, painted by
/// [`look::list_row`].
pub fn row(selected: bool, text: &str, right: &str, width: usize, lk: &Look) -> String {
    let body = width.saturating_sub(display_width(look::marker(selected)));
    let rw = display_width(right);
    let line = if right.is_empty() || rw + 2 > body {
        text.to_string()
    } else {
        let left = truncate_to_width(text, body - rw - 2);
        format!("{left}{}{right}", " ".repeat(body - rw - display_width(&left)))
    };
    look::list_row(selected, &line, width, lk)
}

/// Whether every group's rows sit together, so a label above each group reads right.
fn grouped(rows: &[SheetRow]) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for r in rows {
        let Some(g) = r.group else { return false };
        if seen.last() != Some(&g) {
            if seen.contains(&g) {
                return false;
            }
            seen.push(g);
        }
    }
    true
}

/// The sheet's rows, each cut to `width`.
pub fn sheet(s: &Sheet, width: usize, lk: &Look) -> Vec<String> {
    let mut out = vec![look::menu_top(s.title, s.meta, width, lk)];
    if !(s.filter.is_empty() && s.placeholder.is_empty()) {
        out.extend(look::input_line("›", s.filter, s.placeholder, width, false, lk));
    }
    let labels = grouped(&s.rows);
    let mut last = None;
    for r in &s.rows {
        if labels && r.group != last {
            out.push(truncate_to_width(&lk.faint(&look::caps(r.group.unwrap_or_default())), width));
            last = r.group;
        }
        out.push(row(r.selected, &r.text, &r.right, width, lk));
    }
    if !s.detail.is_empty() {
        out.push(look::dashed(width, lk));
        out.extend(s.detail.iter().map(|d| truncate_to_width(d, width)));
    }
    let rw = if s.keys_right.is_empty() { 0 } else { display_width(s.keys_right) + 2 };
    let keys = look::keys(s.keys, width.saturating_sub(rw), lk);
    let kw = display_width(&crate::render::strip_ansi(&keys));
    out.push(if rw == 0 { keys } else { truncate_to_width(&format!("{keys}{}{}", " ".repeat((width + 2).saturating_sub(rw + kw)), lk.faint(s.keys_right)), width) });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{strip_ansi, ColorDepth, Style};

    fn plain() -> Look {
        Look::with(Style::off(), ColorDepth::TrueColor, false)
    }

    fn r(group: Option<&'static str>, text: &str, right: &str, selected: bool) -> SheetRow {
        SheetRow { group, text: text.into(), right: right.into(), selected }
    }

    #[test]
    fn rows_put_the_command_flush_right_and_mark_the_selection() {
        assert_eq!(row(true, "New session", "ctrl n", 30, &plain()), format!("▸ New session{}ctrl n", " ".repeat(11)));
        assert_eq!(row(false, "Resume a session", "/resume", 30, &plain()), format!("  Resume a session{}/resume", " ".repeat(5)));
        assert_eq!(display_width(&row(false, &"long ".repeat(20), "/x", 30, &plain())), 30, "the text is cut, the command kept");
        assert!(row(false, &"long ".repeat(20), "/x", 30, &plain()).ends_with("  /x"));
    }

    #[test]
    fn a_sheet_opens_under_its_title_and_ends_with_keys() {
        let s = Sheet {
            title: "commands",
            meta: "1/3",
            filter: "",
            placeholder: "type to filter",
            rows: vec![r(Some("session"), "New session", "/new", true), r(Some("session"), "Resume", "/resume", false), r(Some("model"), "Pin a model", "/model", false)],
            detail: vec!["/new".into()],
            keys: &[("↑↓", "move"), ("esc", "close")],
            keys_right: "3 commands",
        };
        let rows = sheet(&s, 40, &plain());
        assert_eq!(rows[0], format!("━━ COMMANDS {} 1/3", "━".repeat(24)));
        assert_eq!(rows[1], "› type to filter");
        assert_eq!(rows[2], "─".repeat(40));
        assert_eq!(rows[3], "SESSION");
        assert!(rows[4].starts_with("▸ New session") && rows[4].ends_with("/new"));
        assert_eq!(rows[6], "MODEL");
        assert_eq!(rows[8], "┄".repeat(40));
        assert_eq!(rows[9], "/new");
        assert_eq!(rows[10], format!("[↑↓] move   [esc] close{}3 commands", " ".repeat(7)));
        assert!(rows.iter().all(|x| display_width(x) <= 40), "{rows:#?}");
    }

    #[test]
    fn scattered_groups_drop_their_labels_and_colour_never_fills_a_row() {
        let rows = vec![r(Some("a"), "one", "", true), r(Some("b"), "two", "", false), r(Some("a"), "three", "", false)];
        let s = Sheet { title: "t", rows, ..Default::default() };
        let out = sheet(&s, 30, &plain());
        assert!(!out.iter().any(|x| x == "A" || x == "B"), "{out:#?}");
        let lk = Look::with(Style::on(), ColorDepth::TrueColor, false);
        let on = sheet(&s, 30, &lk);
        assert!(on.iter().all(|x| !x.contains("\x1b[48;")), "nothing is filled: {on:#?}");
        assert_eq!(strip_ansi(&on[1]), "▸ one", "with no filter the rows follow the title");
    }
}
