//! Pure renderers for the agent pillars: the workers panel, nested worker transcript,
//! result cards, timeline and conflict warnings ([`workers`]); the orchestration decision
//! card, plan, phase ribbon, review loop, savings meter and flow diagram ([`orch`]); and
//! the live task list ([`tasks`]).
//!
//! Same conventions as [`crate::render`]: plain facts in, a `String` out (no trailing
//! newline), a disabled [`crate::render::Style`] adds no escape bytes, and colour is never
//! the only cue (every state has a glyph AND a word). Text that came from a model or a
//! worker is cleaned to one plain line first.


use crate::render::look::{caps, gutter, rule, Look, GUTTER};
use crate::render::{display_width, strip_ansi, truncate_to_width, MIN_WIDTH};

/// A single plain line from untrusted text: escapes and control characters removed,
/// whitespace runs collapsed.
pub fn clean(s: &str) -> String {
    let plain: String = strip_ansi(s).chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `s` cleaned and cut to `width` columns.
pub fn fit(s: &str, width: usize) -> String {
    truncate_to_width(&clean(s), width)
}

pub fn clamp_width(width: usize) -> usize {
    width.max(MIN_WIDTH)
}

/// A progress bar: `▰▰▰▱▱` for `done` of `total` in `cells` cells. Only a finished job
/// shows full, and a started one shows at least one cell.
pub fn bar(done: usize, total: usize, cells: usize) -> String {
    let filled = bar_cells(done, total, cells);
    format!("{}{}", "▰".repeat(filled), "▱".repeat(cells - filled))
}

/// How many of `cells` a progress meter fills for `done` of `total`: only a finished job
/// fills them all, and a started one fills at least one.
pub fn bar_cells(done: usize, total: usize, cells: usize) -> usize {
    if total == 0 || done == 0 {
        0
    } else if done >= total {
        cells
    } else {
        (done * cells / total).clamp(1, cells.saturating_sub(1))
    }
}

/// A block title set into a faint rule: `PLAN ──────────── 3 parts`. Unlike
/// [`crate::render::look::section`] the caller paints the title (amber while the person
/// decides, strong for a sheet), and `right` comes painted (usually faint) and stays as
/// written, not in capitals.
pub fn title_rule(title: &str, paint: impl Fn(&str) -> String, right: &str, width: usize, lk: &Look) -> String {
    let title = caps(title);
    let rw = if right.is_empty() { 0 } else { display_width(right) + 1 };
    let fill = width.saturating_sub(display_width(&title) + 1 + rw).max(1);
    let mut row = format!("{} {}", paint(&title), lk.rule_ink(&rule(fill)));
    if !right.is_empty() {
        row.push(' ');
        row.push_str(right);
    }
    truncate_to_width(&row, width)
}

/// The width left for a block's body once it sits under the empty speaker column.
pub fn body_width(width: usize) -> usize {
    width.saturating_sub(GUTTER)
}

/// Painted rows set under an empty speaker column and joined: how the orchestration blocks
/// sit in the transcript, lined up with the speaker's text.
pub fn under_gutter(rows: &[String], width: usize, lk: &Look) -> String {
    let set = gutter("", rows, width, lk);
    rows.iter().zip(set).map(|(r, g)| if r.is_empty() { String::new() } else { g }).collect::<Vec<_>>().join("\n")
}

pub fn usd(v: f64) -> String {
    format!("${v:.2}")
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_shows_progress_without_lying_at_the_ends() {
        assert_eq!(bar(0, 5, 5), "▱▱▱▱▱");
        assert_eq!(bar(5, 5, 5), "▰▰▰▰▰");
        assert_eq!(bar(3, 5, 5), "▰▰▰▱▱");
        assert_eq!(bar(4, 5, 5), "▰▰▰▰▱");
        assert_eq!(bar(99, 100, 5), "▰▰▰▰▱", "one short of done never shows full");
        assert_eq!(bar(1, 100, 5), "▰▱▱▱▱", "started shows at least one cell");
        assert_eq!(bar(0, 0, 3), "▱▱▱");
    }

    #[test]
    fn title_rule_fits_and_under_gutter_leaves_blank_rows_empty() {
        let lk = Look::with(crate::render::Style::off(), crate::render::ColorDepth::TrueColor, false);
        let t = title_rule("plan", |t| lk.decide(t), "3 parts", 30, &lk);
        assert_eq!(t, format!("PLAN {} 3 parts", "─".repeat(17)));
        assert_eq!(under_gutter(&[t, String::new()], 37, &lk), format!("       PLAN {} 3 parts\n", "─".repeat(17)));
    }

    #[test]
    fn clean_strips_escapes_and_newlines() {
        assert_eq!(clean("a\x1b[31mb\x1b[0m\n\tc"), "ab c");
    }
}
