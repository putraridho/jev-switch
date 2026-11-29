//! A worker watched in the chat pane's place: who it is and how long it has run, then every
//! step it has logged (tool calls, what they returned, its reasoning and what it wrote).

use jev_orchestration::domain::worker_step::WorkerStep;

use crate::app::screen_state::{App, WorkerView};
use crate::render::wrap::wrap_to_width;
use crate::render::{truncate_to_width, Style};

use super::layout::spread;

/// Rows of a tool's output shown under its call.
const RESULT_ROWS: usize = 6;
/// Rows of reasoning shown for one thought.
const THOUGHT_ROWS: usize = 3;

/// Exactly `height` rows for the pane: the title, then the newest steps that fit (or older
/// ones as far as the view is scrolled back).
pub(super) fn worker_rows(app: &App, view: &WorkerView, width: usize, height: usize, style: Style) -> Vec<String> {
    let chip = app.workers.iter().find(|w| w.id == view.id);
    let who = chip.map_or(String::new(), |c| if c.model.is_empty() { format!(" · {}", c.provider) } else { format!(" · {} {}", c.provider, c.model) });
    let state = match chip {
        Some(c) if c.running => format!(" · running {}", clock(c.age_ms)),
        Some(_) => " · done, waiting for the planner to review".to_string(),
        None => " · finished".to_string(),
    };
    let calls = view.steps.iter().filter(|s| matches!(s, WorkerStep::Tool(_))).count();
    let title = format!("  {} {}{who}{state} · {calls} tool calls", style.accent("◆"), style.bold(&format!("Worker {}", view.id)));
    let keys = style.dim("Esc back");
    let mut out = vec![spread(&title, &keys, width), String::new()];

    let body = step_lines(&view.steps, width, style);
    let room = height.saturating_sub(out.len());
    let back = view.scroll.min(body.len().saturating_sub(room));
    let end = body.len() - back;
    let start = end.saturating_sub(room);
    if body.is_empty() {
        out.push(style.dim("  No steps logged yet. A worker started before this version logs none."));
    }
    out.extend(body[start..end].iter().cloned());
    out.truncate(height);
    while out.len() < height {
        out.push(String::new());
    }
    out
}

/// A worker's steps as printed text (`/worker` outside the full screen).
pub fn worker_log_text(id: &str, steps: &[WorkerStep], width: usize, style: Style) -> String {
    let mut out = vec![style.bold(&format!("Worker {id}"))];
    let body = step_lines(steps, width.saturating_sub(1).max(20), style);
    if body.is_empty() {
        out.push(style.dim("  No steps logged."));
    }
    out.extend(body);
    out.join("\n")
}

/// Every step laid out in rows of `width`.
fn step_lines(steps: &[WorkerStep], width: usize, style: Style) -> Vec<String> {
    let inner = width.saturating_sub(6).max(10);
    let mut out = Vec::new();
    for step in steps {
        match step {
            WorkerStep::Tool(t) => out.push(truncate_to_width(&format!("  {} {}", style.accent("⏺"), t), width)),
            WorkerStep::Result { ok, text } => {
                let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
                for (i, l) in lines.iter().take(RESULT_ROWS).enumerate() {
                    let lead = if i == 0 { "⎿ " } else { "  " };
                    let shown = format!("    {lead}{l}");
                    out.push(truncate_to_width(&if *ok { style.dim(&shown) } else { style.red(&shown) }, width));
                }
                if lines.len() > RESULT_ROWS {
                    out.push(style.dim(&format!("      … {} more lines", lines.len() - RESULT_ROWS)));
                }
            }
            WorkerStep::Thought(t) => {
                for (i, l) in wrap_to_width(t.trim(), inner).into_iter().take(THOUGHT_ROWS).enumerate() {
                    let lead = if i == 0 { "✻ " } else { "  " };
                    out.push(style.dim(&style.italic(&format!("  {lead}{l}"))));
                }
            }
            WorkerStep::Said(t) => {
                out.push(String::new());
                for l in t.trim().lines() {
                    for w in wrap_to_width(l, inner) {
                        out.push(format!("    {w}"));
                    }
                }
                out.push(String::new());
            }
        }
    }
    out
}

/// `0:42`, `12:05`.
fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::screen_state::tests_support::app_for_view;

    #[test]
    fn the_view_shows_the_newest_steps_and_scrolls_back() {
        let app = app_for_view();
        let mut steps = vec![WorkerStep::Tool("Read src/lib.rs".into()), WorkerStep::Result { ok: false, text: "error: nope".into() }];
        steps.extend((0..30).map(|i| WorkerStep::Tool(format!("Bash step {i}"))));
        steps.push(WorkerStep::Said("All done.".into()));
        let mut view = WorkerView { id: "w1-1".into(), steps, scroll: 0 };
        let rows = worker_rows(&app, &view, 80, 10, Style::off());
        assert_eq!(rows.len(), 10);
        assert!(rows[0].contains("Worker w1-1") && rows[0].contains("31 tool calls") && rows[0].contains("Esc back"), "{}", rows[0]);
        assert!(rows.iter().any(|r| r.contains("All done.")));
        view.scroll = 1000;
        let top = worker_rows(&app, &view, 80, 10, Style::off());
        assert!(top[2].contains("Read src/lib.rs") && top[3].contains("⎿ error: nope"), "{top:?}");
    }
}
