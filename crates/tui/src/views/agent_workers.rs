//! The subagent visuals: panel, footer cue, nested transcript, conflicts, result card and
//! timeline.
//!
//! The worker types live here, with the few shapes every worker visual shares (the state
//! mark, the `→` step row, a struck-out provider, a titled rule); each visual is a child
//! module.

use crate::render::look::{caps, rule, Look, Role};
use crate::render::{display_width, truncate_to_width};

/// Where a worker is. Ordered the way the panel sorts: what needs you first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkerState {
    WaitingApproval,
    Running,
    Queued,
    Failed,
    Cancelled,
    Done,
}

impl WorkerState {
    pub fn word(self) -> &'static str {
        match self {
            Self::WaitingApproval => "waiting",
            Self::Running => "running",
            Self::Queued => "queued",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Done => "done",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Self::WaitingApproval => "◆",
            Self::Running => "▶",
            Self::Queued => "○",
            Self::Failed => "✗",
            Self::Cancelled => "■",
            Self::Done => "✓",
        }
    }

    fn live(self) -> bool {
        matches!(self, Self::Running | Self::WaitingApproval | Self::Queued)
    }

    /// The colour role of this state: failed is alert, waiting on you is decide, running is
    /// ink, the rest recede.
    fn role(self) -> Role {
        match self {
            Self::Failed => Role::Alert,
            Self::WaitingApproval => Role::Decide,
            Self::Running => Role::Ink,
            Self::Done => Role::Secondary,
            Self::Queued | Self::Cancelled => Role::Faint,
        }
    }

    fn paint(self, lk: &Look, text: &str) -> String {
        lk.paint(self.role(), text)
    }
}

/// One worker as the panel shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkerInfo {
    pub id: String,
    pub provider: String,
    pub model: String,
    pub task: String,
    pub state: WorkerState,
    pub elapsed_ms: u64,
    pub tokens: u64,
    pub cost_usd: Option<f64>,
    pub files: Vec<String>,
    /// "editing src/parser.rs": what it is doing right now.
    pub last_action: Option<String>,
    /// 0 for a worker of the planner, 1 for one a worker spawned.
    pub depth: usize,
    /// Which try this is: 1 for the first run, 2 after one retry.
    pub attempt: u32,
    /// The provider it left after hitting a limit, shown struck out before the current one.
    pub moved_from: Option<String>,
}

impl WorkerInfo {
    pub fn new(id: &str, provider: &str, model: &str, task: &str, state: WorkerState) -> Self {
        Self {
            id: id.into(),
            provider: provider.into(),
            model: model.into(),
            task: task.into(),
            state,
            elapsed_ms: 0,
            tokens: 0,
            cost_usd: None,
            files: vec![],
            last_action: None,
            depth: 0,
            attempt: 1,
            moved_from: None,
        }
    }

    /// `codex gpt-x`, or `~~codex~~ agy gpt-x` when it moved after a limit (the old provider
    /// struck out and faint).
    fn who(&self, lk: &Look) -> String {
        let now = if self.model.is_empty() { self.provider.clone() } else { format!("{} {}", self.provider, self.model) };
        match &self.moved_from {
            Some(old) => format!("{} {now}", struck(lk, Role::Faint, old)),
            None => now,
        }
    }

    /// `↻ try 2` after a retry; empty on the first try.
    fn retry(&self) -> String {
        if self.attempt > 1 {
            format!("↻ try {}", self.attempt)
        } else {
            String::new()
        }
    }
}

/// `text` struck through, painted in `role`; plain with colour off.
pub(crate) fn struck(lk: &Look, role: Role, text: &str) -> String {
    if !lk.style.enabled || text.is_empty() {
        return text.to_string();
    }
    format!("\x1b[9m{}", lk.paint(role, text))
}

/// A tool call as a step row: `Read src/lib.rs` → `→ read   src/lib.rs`, the tool word in
/// lower case in a seven-column field and its argument in secondary. Cut to `width`.
pub(crate) fn step_row(tool: &str, width: usize, lk: &Look) -> String {
    const VERB: usize = 7;
    let tool = tool.trim();
    let (verb, arg) = tool.split_once(' ').unwrap_or((tool, ""));
    let verb = verb.to_lowercase();
    let pad = VERB.saturating_sub(display_width(&verb)).max(1);
    truncate_to_width(&format!("{} {}{}{}", lk.ink("→"), lk.ink(&verb), " ".repeat(pad), lk.secondary(arg.trim())), width)
}

/// A rule in one colour with spaced capitals set into it: `── SAME FILE, TWO WORKERS ──── docs/a.md`.
/// `right` (may be empty) sits flush right in faint; with `width` 0 the rule stops after
/// the title.
pub(crate) fn titled_rule(title: &str, right: &str, width: usize, role: Role, lk: &Look) -> String {
    let title = caps(title);
    let head = format!("{} {}", lk.paint(role, "──"), lk.paint(role, &title));
    let used = 3 + display_width(&title);
    let rw = if right.is_empty() { 0 } else { display_width(right) + 1 };
    let fill = width.saturating_sub(used + 1 + rw);
    let mut row = head;
    if fill > 0 {
        row.push(' ');
        row.push_str(&lk.paint(role, &rule(fill)));
    } else {
        row.push_str(&format!(" {}", lk.paint(role, "──")));
    }
    if !right.is_empty() {
        row.push(' ');
        row.push_str(&lk.faint(right));
    }
    if width == 0 {
        row
    } else {
        truncate_to_width(&row, width)
    }
}

pub mod conflicts;
pub mod panel;
pub mod result;
pub mod timeline;
pub mod transcript;
#[cfg(test)]
mod tests;
