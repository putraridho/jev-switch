//! The STOP menu: what Esc offers while a team works, instead of stopping at once.
//!
//! Only what the engine can do is offered: the planner's turn and its workers stop together
//! (the workers run under the planner's delegate server), or nothing stops. Stopping one
//! worker, or the planning alone, is not possible yet.

use crate::render::look::{dashed, list_row, menu_top, Look};
use crate::render::width::pad_to_width;
use crate::render::{display_width, truncate_to_width, Style};

/// The choices, in order: what each does, and what it means for the team.
pub const CHOICES: [(&str, &str); 2] = [("stop everything", "planner and workers stop"), ("keep going", "close this")];

/// Which choice stops the turn.
pub const STOP: usize = 0;

/// The keys the menu answers.
pub const KEYS: [(&str, &str); 3] = [("↑↓", "choose"), ("⏎", "pick"), ("esc", "esc again stops everything")];

/// The menu's rows: `━━ STOP ─── opus planning · 2 workers running`, the choices with the selected
/// one marked (`stop everything` in alert, since it loses work), then what stops.
pub fn stop_menu_text(selected: usize, planner: &str, running: usize, width: usize, style: Style) -> String {
    let lk = Look::new(style);
    let width = width.clamp(20, 72);
    let noun = if running == 1 { "worker" } else { "workers" };
    let mut rows = vec![menu_top("stop", &format!("{planner} planning · {running} {noun} running"), width, &lk), String::new()];
    let what_w = CHOICES.iter().map(|(w, _)| display_width(w)).max().unwrap_or(0) + 4;
    for (i, (what, means)) in CHOICES.iter().enumerate() {
        let means = if i == STOP { format!("{running} {noun} lose unsaved work") } else { means.to_string() };
        let text = format!("{}{means}", pad_to_width(what, what_w));
        let row = list_row(i == selected, &text, width, &lk);
        rows.push(if i == selected && i == STOP { lk.alert(&crate::render::strip_ansi(&row)) } else { row });
    }
    rows.push(String::new());
    rows.push(dashed(width, &lk));
    for line in ["Nothing a worker did lands until the planner merges it.", "Stopping one worker or the planning alone: not possible yet."] {
        rows.push(truncate_to_width(&lk.secondary(line), width));
    }
    rows.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::strip_ansi;

    #[test]
    fn the_stop_menu_offers_what_the_engine_can_stop() {
        let text = stop_menu_text(0, "opus", 2, 60, Style::off());
        let rows: Vec<&str> = text.lines().collect();
        assert!(rows[0].starts_with("━━ STOP ─") && rows[0].ends_with("opus planning · 2 workers running"), "{text}");
        assert_eq!(rows[2], "▸ stop everything    2 workers lose unsaved work");
        assert_eq!(rows[3], "  keep going         close this");
        assert!(text.contains("not possible yet"), "{text}");
        assert!(stop_menu_text(1, "opus", 1, 60, Style::off()).contains("▸ keep going"));
        let on = stop_menu_text(0, "opus", 2, 60, Style::on());
        assert_eq!(strip_ansi(&on), text);
        assert!(on.lines().nth(2).unwrap().contains("\x1b["), "the stop choice is in alert");
    }
}
