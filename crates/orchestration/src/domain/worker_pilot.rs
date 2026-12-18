//! Piloting a running worker from jev-code: what the person can send it (a message, a stop, a
//! restart, the answer to a question it asked) and the question a worker puts to the person.
//!
//! The words here are the pure part. jev-code writes [`PilotMessage`]s to the worker's inbox
//! and the delegate server reads them while the worker runs; a question goes the other way
//! ([`crate::infrastructure::worker_pilot_file`] keeps both in files).

use crate::domain::worker_step::WorkerStep;

/// Something the person sent a running worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PilotMessage {
    /// A message for the worker's running turn.
    Say(String),
    /// Stop the worker: its run ends and nothing of it is kept.
    Stop,
    /// Stop its run and start it again from its brief, keeping what it already changed.
    Restart,
    /// The answer to question `question` the worker asked.
    Answer { question: u64, allow: bool },
}

/// A tool call a worker wants and the rules would deny, put to the person watching it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PilotQuestion {
    /// Counts up from 1 within one worker; the answer names it.
    pub number: u64,
    /// The tool (`Bash`, `Edit`, `WebFetch`).
    pub tool: String,
    /// What it would do: the command, the file, the address.
    pub detail: String,
}

impl PilotQuestion {
    /// `Bash cargo build --release`, for a step and the card.
    #[must_use]
    pub fn summary(&self) -> String {
        if self.detail.is_empty() { self.tool.clone() } else { format!("{} {}", self.tool, self.detail) }
    }
}

/// How many of the worker's last steps a restarted run is told about.
const RECAP_STEPS: usize = 12;
/// The most characters of one step in that recap.
const RECAP_STEP_CHARS: usize = 300;

/// The prompt of a worker's next run when its CLI cannot take a message mid-turn (or the person
/// asked for a restart): its brief, what it did before it was stopped, and the person's message.
/// Its edits are still in its folder, so it is told to check them rather than start over.
#[must_use]
pub fn restart_prompt(brief_prompt: &str, steps: &[WorkerStep], message: Option<&str>) -> String {
    let recap: Vec<String> = steps
        .iter()
        .filter_map(|s| match s {
            WorkerStep::Tool(t) => Some(format!("- ran {t}")),
            WorkerStep::Said(t) => Some(format!("- said: {t}")),
            WorkerStep::You(t) => Some(format!("- the person wrote: {t}")),
            WorkerStep::Result { .. } | WorkerStep::Thought(_) | WorkerStep::Note(_) => None,
        })
        .map(|l| if l.chars().count() > RECAP_STEP_CHARS { format!("{}…", l.chars().take(RECAP_STEP_CHARS).collect::<String>()) } else { l })
        .collect();
    let start = recap.len().saturating_sub(RECAP_STEPS);
    let mut out = String::from(brief_prompt.trim_end());
    out.push_str("\n\n---\nYou already worked on this task and were stopped part way. Your changes so far are still in this folder: check them with git status and git diff, and carry on from there instead of starting over.");
    if !recap.is_empty() {
        out.push_str("\nYour last steps before the stop:\n");
        out.push_str(&recap[start..].join("\n"));
    }
    match message {
        Some(m) => {
            out.push_str("\n\nThe person watching you sent this message, which is why you were stopped. Follow it:\n");
            out.push_str(m.trim());
        }
        None => out.push_str("\n\nThe person watching you asked for a fresh start of your run."),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_reads_as_its_tool_and_what_it_would_do() {
        let q = PilotQuestion { number: 2, tool: "Bash".into(), detail: "cargo build --release".into() };
        assert_eq!(q.summary(), "Bash cargo build --release");
        assert_eq!(PilotQuestion { detail: String::new(), ..q }.summary(), "Bash");
    }

    #[test]
    fn a_restart_keeps_the_brief_recaps_the_last_steps_and_ends_on_the_message() {
        let mut steps: Vec<WorkerStep> = (0..20).map(|i| WorkerStep::Tool(format!("Read f{i}.rs"))).collect();
        steps.push(WorkerStep::Thought("hidden".into()));
        steps.push(WorkerStep::Result { ok: true, text: "hidden too".into() });
        let p = restart_prompt("Fix the importer.", &steps, Some("use the old parser"));
        assert!(p.starts_with("Fix the importer.\n\n---\n"), "{p}");
        assert!(p.contains("- ran Read f19.rs") && p.contains("- ran Read f8.rs") && !p.contains("f7.rs"), "only the last steps: {p}");
        assert!(!p.contains("hidden"), "{p}");
        assert!(p.contains("git status") && p.trim_end().ends_with("use the old parser"), "{p}");
        let fresh = restart_prompt("Fix it.", &[], None);
        assert!(!fresh.contains("last steps") && fresh.ends_with("fresh start of your run."), "{fresh}");
    }
}
