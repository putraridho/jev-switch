//! `/agents` and `/orchestration` as the REPL runs them: the worker records on disk made
//! into the views' facts. (The records are what a planner can still merge or discard;
//! a live per-tool feed from running workers is not available to the REPL yet.)

use crate::views::agent_orch::flow::flow_diagram;
use crate::views::agent_workers::conflicts::{conflict_warning, file_conflicts};
use crate::views::agent_workers::panel::agents_panel;
use crate::views::agent_workers::{WorkerInfo, WorkerState};
use jev_orchestration::infrastructure::worker_file::StoredWorker;
use crate::render::look::{menu_top, Look};
use crate::render::Style;
use crate::views::agent_render::clamp_width;

/// The panel facts of recorded workers: a running one is running, any other is done and
/// waiting for its merge or discard. `now_ms` dates the elapsed time.
pub fn infos(stored: &[StoredWorker], now_ms: u64) -> Vec<WorkerInfo> {
    stored
        .iter()
        .map(|s| {
            let (state, task) = if s.running { (WorkerState::Running, "working") } else { (WorkerState::Done, "finished, waiting for the planner to merge or discard") };
            let mut w = WorkerInfo::new(&s.id, &s.provider, &s.model, task, state);
            w.elapsed_ms = now_ms.saturating_sub(s.created_ms);
            w.files = s.merged.clone();
            w
        })
        .collect()
}

/// `/agents`.
pub fn agents_text(stored: &[StoredWorker], now_ms: u64, width: usize, style: Style) -> String {
    let workers = infos(stored, now_ms);
    let mut out = agents_panel(&workers, width, style);
    if let Some(w) = conflict_warning(&file_conflicts(&workers), style) {
        out.push_str(&format!("\n{w}"));
    }
    out
}

/// `/orchestration`: a sheet whose top rule says whether it is on, then the team strip.
pub fn orchestration_text(on: bool, stored: &[StoredWorker], now_ms: u64, width: usize, style: Style) -> String {
    let top = menu_top("orchestration", if on { "on" } else { "off" }, clamp_width(width), &Look::new(style));
    let diagram = flow_diagram("chosen per turn (Opus or Fable class)", &infos(stored, now_ms), width, style);
    format!("{top}\n{diagram}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, running: bool) -> StoredWorker {
        StoredWorker { id: id.into(), provider: "codex".into(), model: "gpt-x".into(), running, created_ms: 1_000, merged: vec![] }
    }

    #[test]
    fn records_become_running_or_done_workers_with_elapsed_time() {
        let w = infos(&[rec("a", true), rec("b", false)], 61_000);
        assert_eq!(w[0].state, WorkerState::Running);
        assert_eq!(w[1].state, WorkerState::Done);
        assert_eq!(w[0].elapsed_ms, 60_000);
    }

    #[test]
    fn agents_text_lists_records_or_explains_the_empty_case() {
        let t = agents_text(&[rec("a", true), rec("b", false)], 5_000, 100, Style::off());
        assert!(t.contains("running") && t.contains("codex gpt-x"), "{t}");
        assert!(agents_text(&[], 0, 100, Style::off()).contains("No workers yet"));
    }

    #[test]
    fn orchestration_text_shows_state_and_diagram() {
        let t = orchestration_text(true, &[rec("a", false)], 5_000, 100, Style::off());
        let top = t.lines().next().unwrap_or_default();
        assert!(top.starts_with("━━ ORCHESTRATION ─") && top.ends_with(" on"), "{t}");
        assert!(t.contains("● planner chosen per turn") && t.contains("merge → review → report"), "{t}");
        assert!(orchestration_text(false, &[], 0, 80, Style::off()).lines().next().unwrap_or_default().ends_with(" off"));
    }
}
