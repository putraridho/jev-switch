//! Hook command runner port, output clipping, and async dispatch helpers.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::{Event, Hooks, Outcome};

pub(super) fn clip(command: &str) -> String {
    let one_line = command.lines().next().unwrap_or("");
    if one_line.chars().count() > 50 {
        format!("{}...", one_line.chars().take(47).collect::<String>())
    } else {
        one_line.to_string()
    }
}

/// Outcome of executing a single hook command.
pub enum Ran {
    Exited { code: i32, stderr: String },
    TimedOut,
    NotStarted(String),
}

/// Port for running a single hook command in the host shell with a timeout.
pub trait HookCommandRunner: std::fmt::Debug + Send + Sync {
    fn run(&self, command: &str, dir: &Path, input: &str, event: Event, tool: Option<&str>, timeout: Duration) -> Ran;
}

/// Default no-op runner used when [`Hooks`] is constructed purely for inspection.
#[derive(Debug, Default)]
pub(super) struct NoopHookRunner;

impl HookCommandRunner for NoopHookRunner {
    fn run(&self, _command: &str, _dir: &Path, _input: &str, _event: Event, _tool: Option<&str>, _timeout: Duration) -> Ran {
        Ran::NotStarted("no hook runner configured".into())
    }
}

/// How much of a hook's stderr is kept.
pub const STDERR_LIMIT: usize = 64 * 1024;

/// The gathered stderr as text: cut at a character boundary, and marked when it was cut (the
/// reader keeps one byte past the limit to tell).
pub fn kept_text(bytes: &[u8]) -> String {
    if bytes.len() <= STDERR_LIMIT {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let cut = &bytes[..STDERR_LIMIT];
    let end = match std::str::from_utf8(cut) {
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        _ => STDERR_LIMIT,
    };
    let mut text = String::from_utf8_lossy(&cut[..end]).into_owned();
    text.push_str("…(cut)");
    text
}

/// Run `pre_tool` hooks off the async runtime's threads; the refusal text when one refused.
pub async fn refusal_for(hooks: &Arc<Hooks>, tool: &str, summary: &str) -> Option<Outcome> {
    if hooks.is_empty() {
        return None;
    }
    let (hooks, tool, summary) = (hooks.clone(), tool.to_string(), summary.to_string());
    tokio::task::spawn_blocking(move || hooks.run(Event::PreTool, Some(&tool), Some(&summary))).await.ok()
}

/// Run hooks for an event nobody waits for: on their own thread, results dropped.
pub fn fire(hooks: &Arc<Hooks>, event: Event, tool: Option<&str>, summary: Option<&str>) {
    if hooks.is_empty() {
        return;
    }
    let (hooks, tool, summary) = (hooks.clone(), tool.map(str::to_string), summary.map(str::to_string));
    std::thread::spawn(move || {
        hooks.run(event, tool.as_deref(), summary.as_deref());
    });
}
