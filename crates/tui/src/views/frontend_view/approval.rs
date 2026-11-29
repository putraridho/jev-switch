//! The cards that take the input box's place: a tool's approval and yes/no questions.
//!
//! A card opens under an amber rule with its title set into it (`── ALLOW THIS COMMAND? ───`),
//! shows what the answer approves, then its choices on one row as keycaps
//! (`▸ [y] Allow once   [a] Always for …   [n] No, and say why`): `▸` and ink on the selected
//! one, the rest secondary. No raised band and no bar: amber means the person decides.

use super::theme::Theme;
use super::CARD_INPUT_ROWS;
use crate::input::line_editor::approval::AnswerKey;
use crate::render::look::{self, caps, keys, marker, rule, Look};
use crate::render::{display_width, strip_ansi, truncate_to_width, wrap_to_width};

/// How far the card's body sits in from the rule.
const INDENT: &str = "  ";

/// One choice in a vertical list (a form's answers): `▸ Send answer` in ink when selected,
/// secondary otherwise.
pub(super) fn choice(label: &str, selected: bool, width: usize, th: &Theme) -> String {
    look::list_row(selected, label, width, &Look::new(th.0))
}

/// An amber rule with `title` set into it in spaced capitals, and `right` (may be empty)
/// near its end: `── W1 · CODEX ASKS ────────── for: tests for the empty case ──`.
pub(super) fn decide_rule(title: &str, right: &str, width: usize, lk: &Look) -> String {
    let title = caps(title);
    let tw = display_width(&title);
    let rw = if right.is_empty() { 0 } else { display_width(right) + 4 };
    let fill = width.saturating_sub(4 + tw + rw).max(1);
    let mut row = format!("{} {} {}", lk.decide("──"), lk.decide(&title), lk.decide(&rule(fill)));
    if !right.is_empty() {
        row.push_str(&format!(" {} {}", lk.faint(right), lk.decide("──")));
    }
    truncate_to_width(&row, width)
}

/// The title of an approval card: `allow this command?` for a shell command, `allow Edit?`
/// for another tool, and `w1 · codex asks` when a worker (`id`, `provider`) is the one asking.
pub(super) fn approval_title(tool: &str, asker: Option<(&str, &str)>) -> String {
    match asker {
        Some((id, provider)) => format!("{id} · {provider} asks"),
        None if tool == "Bash" => "allow this command?".to_string(),
        None => format!("allow {tool}?"),
    }
}

/// One choice as it sits in the row: the marker, the keycap, the label.
struct Choice<'a> {
    key: &'a str,
    label: String,
    selected: bool,
}

/// The choices on one row, `▸ [y] Allow once   [a] Always …   [n] No`, or one per row when
/// they do not fit side by side. Every row is cut to `width`.
fn choice_rows(choices: &[Choice], width: usize, lk: &Look) -> Vec<String> {
    let piece = |c: &Choice| {
        let label = if c.selected { lk.ink(&c.label) } else { lk.secondary(&c.label) };
        let mark = if c.selected { lk.ink(marker(true)) } else { marker(false).to_string() };
        format!("{mark}{} {label}", lk.keycap(c.key))
    };
    let pieces: Vec<String> = choices.iter().map(piece).collect();
    let one = format!("{INDENT}{}", pieces.join("  "));
    if display_width(&strip_ansi(&one)) <= width {
        return vec![one];
    }
    pieces.iter().map(|p| truncate_to_width(&format!("{INDENT}{p}"), width)).collect()
}

/// A tool waiting for an answer, in place of the box: the amber title rule, the command (or
/// the tool's input) with its notes as secondary why-lines, the choices on one row, and the
/// keys under it.
pub(super) fn approval_card(a: &crate::app::screen_state::Approval, w: usize, th: &Theme) -> Vec<String> {
    approval_rows(a, w, &Look::new(th.0))
}

fn approval_rows(a: &crate::app::screen_state::Approval, w: usize, lk: &Look) -> Vec<String> {
    let shell = a.tool == "Bash";
    // Two columns of indent, and two more for `$ ` (or its continuation).
    let inner = w.saturating_sub(4).max(1);
    let mut rows = vec![decide_rule(&approval_title(&a.tool, None), "", w, lk), String::new()];
    let mut body: Vec<String> = Vec::new();
    for (i, line) in a.lines.iter().enumerate() {
        for (j, row) in wrap_to_width(line, inner).into_iter().enumerate() {
            let lead = if shell && i == 0 && j == 0 { lk.ink("$ ") } else { "  ".to_string() };
            body.push(format!("{INDENT}{lead}{}", lk.ink(&row)));
        }
    }
    let first = a.scroll.min(body.len().saturating_sub(1));
    for line in body.iter().skip(first).take(CARD_INPUT_ROWS) {
        rows.push(truncate_to_width(line, w));
    }
    let below = body.len().saturating_sub(first + CARD_INPUT_ROWS);
    if first > 0 || below > 0 {
        rows.push(truncate_to_width(&format!("{INDENT}  {}", lk.faint(&format!("… {} more lines · pgup/pgdn to scroll", first + below))), w));
    }
    for note in &a.notes {
        for line in wrap_to_width(note, inner) {
            rows.push(truncate_to_width(&format!("{INDENT}  {}", lk.secondary(&line)), w));
        }
    }
    rows.push(String::new());
    let choices: Vec<Choice> = a
        .choices()
        .iter()
        .enumerate()
        .map(|(i, (key, _))| {
            let (k, label) = match key {
                AnswerKey::Yes => ("y", "Allow once".to_string()),
                AnswerKey::Always => ("a", format!("Always for {}", a.always.as_deref().unwrap_or_default())),
                AnswerKey::No | AnswerKey::Interrupt => ("n", "No, and say why".to_string()),
            };
            Choice { key: k, label, selected: i == a.selected }
        })
        .collect();
    rows.extend(choice_rows(&choices, w, lk));
    if let Some(note) = &a.note {
        for line in wrap_to_width(note, w.saturating_sub(2)) {
            rows.push(format!("{INDENT}{}", lk.decide(&line)));
        }
    }
    rows.push(keys(&[("←→", "choose"), ("enter", "confirm"), ("esc", "no"), ("ctrl c", "stop the turn")], w, lk));
    rows
}

/// A yes/no question in place of the box, shaped like the approval card: an amber `CONFIRM`
/// rule, the question in ink, `▸ [y] Yes   [n] No` with `selected` (0 = yes) marked, and the
/// keys under it.
pub(super) fn confirm_rows(question: &str, selected: usize, width: usize, th: &Theme) -> Vec<String> {
    confirm_rows_in(question, selected, width, &Look::new(th.0))
}

fn confirm_rows_in(question: &str, selected: usize, width: usize, lk: &Look) -> Vec<String> {
    let mut rows = vec![decide_rule("confirm", "", width, lk), String::new()];
    for line in wrap_to_width(question, width.saturating_sub(2).max(1)) {
        rows.push(truncate_to_width(&format!("{INDENT}{}", lk.ink(&line)), width));
    }
    rows.push(String::new());
    let choices = [
        Choice { key: "y", label: "Yes".into(), selected: selected == 0 },
        Choice { key: "n", label: "No".into(), selected: selected != 0 },
    ];
    rows.extend(choice_rows(&choices, width, lk));
    rows.push(keys(&[("←→", "choose"), ("enter", "confirm"), ("esc", "no")], width, lk));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{ColorDepth, Style};

    fn plain() -> Look {
        Look::with(Style::off(), ColorDepth::TrueColor, false)
    }

    #[test]
    fn the_title_is_set_into_an_amber_rule() {
        let r = decide_rule(&approval_title("Bash", None), "", 40, &plain());
        assert!(r.starts_with("── ALLOW THIS COMMAND? ─"), "{r}");
        assert_eq!(display_width(&r), 40);
        let w = decide_rule(&approval_title("Bash", Some(("w1", "codex"))), "for: tests", 50, &plain());
        assert!(w.starts_with("── W1 · CODEX ASKS ─"), "{w}");
        assert!(w.ends_with("─ for: tests ──"), "{w}");
        assert_eq!(display_width(&w), 50);
        assert_eq!(approval_title("Edit", None), "allow Edit?");
        let on = decide_rule("confirm", "", 30, &Look::with(Style::on(), ColorDepth::TrueColor, false));
        assert!(on.contains("38;2;226;174;76"), "amber: {on:?}");
    }

    #[test]
    fn choices_sit_on_one_row_or_stack_when_narrow() {
        let c = |key, label: &str, selected| Choice { key, label: label.into(), selected };
        let cs = [c("y", "Allow once", true), c("n", "No, and say why", false)];
        assert_eq!(choice_rows(&cs, 80, &plain()), vec!["  ▸ [y] Allow once    [n] No, and say why".to_string()]);
        let narrow = choice_rows(&cs, 24, &plain());
        assert_eq!(narrow, vec!["  ▸ [y] Allow once".to_string(), "    [n] No, and say why".to_string()]);
    }

    #[test]
    fn a_confirm_is_shaped_like_the_approval_card() {
        let rows = confirm_rows_in("Discard the draft?", 1, 50, &plain());
        assert!(rows[0].starts_with("── CONFIRM ─"), "{rows:?}");
        assert_eq!(rows[2], "  Discard the draft?");
        assert_eq!(rows[4], "    [y] Yes  ▸ [n] No");
        assert!(rows[5].starts_with("[←→] choose   [enter] confirm   [esc] no"), "{rows:?}");
        for w in [1, 10, 30] {
            assert!(confirm_rows_in("Discard the draft?", 0, w, &plain()).iter().all(|r| display_width(r) <= w.max(1) || r.is_empty()));
        }
    }
}
