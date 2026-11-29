//! The card a confirm-then-run command opens with: its title set into one bright rule, a
//! secondary line saying how the work is done, the body behind a dashed left rule, the files
//! it touches in secondary, and keycaps for the keys that exist. `/commit`, `/pr`,
//! `/project check` and the guard commands share this shape.

use crate::render::look::{keys, menu_top, Look};
use crate::render::{display_width, truncate_to_width, wrap::wrap_to_width};

/// The widest a card is drawn, however wide the terminal.
pub const CARD_WIDTH: usize = 80;

/// The dashed left rule the body sits behind.
const BODY_RULE: &str = "┊ ";

/// What one card shows; every part but the title may be empty.
#[derive(Debug, Default, Clone)]
pub struct Card<'a> {
    pub title: &'a str,
    /// Flush right on the title rule: `3 files`, `feat/x → main`.
    pub right: String,
    /// One secondary line under the title.
    pub about: Option<String>,
    /// The proposal, in ink behind the dashed left rule; each entry is wrapped to fit.
    pub body: Vec<String>,
    /// File paths, secondary, as many to a row as fit.
    pub files: Vec<String>,
    /// Only keys the command answers to.
    pub keys: &'a [(&'a str, &'a str)],
}

/// The columns a card takes in a terminal `width` wide.
pub fn card_width(width: usize) -> usize {
    width.clamp(20, CARD_WIDTH)
}

/// The card's rows, each cut to `width`.
pub fn render(card: &Card, width: usize, lk: &Look) -> Vec<String> {
    let mut rows = vec![menu_top(card.title, &card.right, width, lk)];
    if let Some(about) = &card.about {
        rows.push(truncate_to_width(&lk.secondary(about), width));
    }
    let inner = width.saturating_sub(display_width(BODY_RULE)).max(1);
    for para in &card.body {
        let lines = if para.is_empty() { vec![String::new()] } else { wrap_to_width(para, inner) };
        rows.extend(lines.iter().map(|l| truncate_to_width(&format!("{}{}", lk.rule_ink(BODY_RULE), lk.ink(l)), width)));
    }
    rows.extend(file_rows(&card.files, width).iter().map(|r| lk.secondary(r)));
    if !card.keys.is_empty() {
        rows.push(keys(card.keys, width, lk));
    }
    rows
}

/// Paths two spaces apart, a new row when the next one does not fit.
fn file_rows(files: &[String], width: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for f in files {
        match rows.last_mut() {
            Some(row) if display_width(row) + 2 + display_width(f) <= width => {
                row.push_str("  ");
                row.push_str(f);
            }
            _ => rows.push(truncate_to_width(f, width)),
        }
    }
    rows
}

/// `1 file`, `3 files`.
pub fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{ColorDepth, Style};

    fn plain() -> Look {
        Look::with(Style::off(), ColorDepth::TrueColor, false)
    }

    #[test]
    fn the_commit_shape_in_plain_text() {
        let files = ["src/importer.rs", "tests/importer.rs", "docs/importer.md"].map(String::from).to_vec();
        let card = Card {
            title: "commit",
            right: count(3, "file"),
            about: Some("written in this repo's message style".into()),
            body: vec!["importer: retry fetches with backoff".into(), String::new(), "fetch() now retries.".into()],
            files,
            keys: &[("⏎", "Commit"), ("e", "edit message")],
        };
        let rows = render(&card, 44, &plain());
        assert_eq!(
            rows,
            [
                "━━ COMMIT ━━━━━━━━━━━━━━━━━━━━━━━━━━ 3 files",
                "written in this repo's message style",
                "┊ importer: retry fetches with backoff",
                "┊ ",
                "┊ fetch() now retries.",
                "src/importer.rs  tests/importer.rs",
                "docs/importer.md",
                "[⏎] Commit   [e] edit message",
            ]
        );
    }

    #[test]
    fn every_row_fits_and_colour_leaves_no_bytes_when_off() {
        let card = Card { title: "pr", right: "a-very-long-branch-name → main".into(), about: Some("x".repeat(90)), body: vec!["word ".repeat(40)], files: vec!["f".repeat(50)], keys: &[] };
        for row in render(&card, 30, &plain()) {
            assert!(display_width(&row) <= 30, "{row}");
            assert!(!row.contains('\x1b'));
        }
        assert_eq!(card_width(200), CARD_WIDTH);
        assert_eq!(count(1, "file"), "1 file");
    }
}
