//! Runs a task's prompt for real: a chat service of its own in the task's folder (so a run
//! never moves the session you have open), a worktree of its own when the folder is in git,
//! the task's mode, and the prompt as the first turn. The service's events become the run's
//! progress; a tool call waiting for approval is answered through [`Runner::decide`].
//!
//! This module is the anti-corruption layer over `jev_chat_io`: its wire types stop here.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use changes::application::worktrees::{new_worktree, Worktrees as _};
use changes::infrastructure::git_worktrees::{top_of, GitWorktrees};
use jev_chat_core::choices::ChatChoices;
use jev_chat_core::ipc::{ChatDecision, ChatEvent, ChatMessage, ChatMode, ChatPermissionReply, ChatPin, ChatRole, ChatSessionState, ChatTurnStatus};
use jev_chat_io::service::ChatServiceHandle;
use jev_chat_io::settings::MemoryChoices;
use tokio::sync::broadcast::error::RecvError;

use super::clock::expand;
use crate::application::ports::{Progress, Report, Runner};
use crate::domain::run::{Outcome, RunId};
use crate::domain::task::{May, Task};

/// The longest summary a finished run keeps (the list's line).
const WORDS_MAX: usize = 90;

/// A run in the runner's hands: its service, and the request it waits on, if any.
struct Live {
    service: ChatServiceHandle,
    waiting: Option<String>,
}

type Held = Arc<Mutex<HashMap<RunId, Live>>>;

/// The runner over chat services on a tokio runtime.
pub struct LiveRunner {
    runtime: tokio::runtime::Handle,
    /// Where worktrees are made (Chat's own: `<state folder>/worktrees`).
    root: PathBuf,
    held: Held,
}

impl LiveRunner {
    /// Runs on `runtime`, making worktrees under `root`.
    pub fn new(runtime: tokio::runtime::Handle, root: PathBuf) -> Self {
        Self { runtime, root, held: Arc::default() }
    }
}

fn mode(may: May) -> ChatMode {
    match may {
        May::Ask => ChatMode::Ask,
        May::Plan => ChatMode::Plan,
        May::Edit => ChatMode::Edit,
        May::Auto => ChatMode::Auto,
    }
}

impl Runner for LiveRunner {
    fn start(&self, run: RunId, task: &Task, report: Arc<dyn Report>) {
        let (folder, prompt, name, mode, root, held, runtime) = (expand(&task.folder), task.prompt.clone(), task.name.clone(), mode(task.may), self.root.clone(), Arc::clone(&self.held), self.runtime.clone());
        self.runtime.spawn(async move {
            let fail = |words: String| report.report(run, Progress { outcome: Outcome::Failed { words }, provider: None, session: None });
            let choices = Arc::new(MemoryChoices::new(ChatChoices { mode, orchestrate: false, pin: ChatPin::Auto }));
            let service = ChatServiceHandle::start(folder.clone(), choices, None, runtime);
            // In git, the run's own worktree from the folder's branch; elsewhere the folder.
            let day = chrono::Local::now().date_naive();
            let made = tokio::task::spawn_blocking(move || {
                top_of(&folder).map(|top| {
                    let branch = crate::domain::task::run_branch(&name, day, |b| GitWorktrees.branch_exists(&top, b));
                    new_worktree(&GitWorktrees, &top, &branch, &root, false)
                })
            })
            .await
            .ok()
            .flatten();
            match made {
                Some(Ok(created)) => {
                    if service.set_workspace(created.path.to_string_lossy().into_owned()).await.is_err() {
                        return fail("Couldn't open the run's worktree".to_owned());
                    }
                }
                Some(Err(error)) => return fail(format!("Couldn't make a worktree: {error}")),
                None => {}
            }
            let _ = service.set_mode(mode).await;
            let mut events = service.subscribe();
            held.lock().unwrap_or_else(PoisonError::into_inner).insert(run, Live { service: service.clone(), waiting: None });
            if service.send_prompt(prompt, Vec::new()).await.is_err() {
                held.lock().unwrap_or_else(PoisonError::into_inner).remove(&run);
                return fail("The agent couldn't start".to_owned());
            }
            loop {
                let state = match events.recv().await {
                    Ok(ChatEvent::State { state }) => *state,
                    Ok(_) | Err(RecvError::Lagged(_)) => service.state(),
                    Err(RecvError::Closed) => break,
                };
                let progress = progress_of(&state);
                let waiting = state.pending_permission.as_ref().map(|p| p.request_id.clone());
                if let Some(live) = held.lock().unwrap_or_else(PoisonError::into_inner).get_mut(&run) {
                    live.waiting = waiting;
                }
                let ended = !progress.outcome.is_live();
                report.report(run, progress);
                if ended {
                    break;
                }
            }
            held.lock().unwrap_or_else(PoisonError::into_inner).remove(&run);
        });
    }

    fn decide(&self, run: RunId, allow: bool) -> bool {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(Live { service, waiting: Some(request_id) }) = held.get(&run) else { return false };
        let decision = if allow { ChatDecision::Allow } else { ChatDecision::Deny };
        service.answer_permission(ChatPermissionReply { request_id: request_id.clone(), decision }).is_ok()
    }

    fn holds(&self, run: RunId) -> bool {
        self.held.lock().unwrap_or_else(PoisonError::into_inner).contains_key(&run)
    }
}

/// The run's progress in a service state.
fn progress_of(state: &ChatSessionState) -> Progress {
    let provider = state.active_route.as_ref().map(|r| r.provider).or_else(|| last_reply(state).and_then(|m| m.provider)).map(|p| jev_usage_core::text::provider_name(p).to_owned());
    let outcome = if let Some(p) = &state.pending_permission {
        Outcome::Waiting { what: p.summary.clone() }
    } else if state.busy || !state.queued.is_empty() {
        Outcome::Running
    } else {
        match last_reply(state) {
            Some(m) => match m.status {
                ChatTurnStatus::Answered => Outcome::Done { words: summary(&m.content) },
                ChatTurnStatus::Failed => Outcome::Failed { words: format!("Failed: {}", summary(&m.content)) },
                ChatTurnStatus::Cancelled => Outcome::Failed { words: "Stopped".to_owned() },
                ChatTurnStatus::NoRoute => Outcome::Failed { words: "No provider had room for it".to_owned() },
            },
            // Not answered yet and not busy: the turn is starting.
            None => Outcome::Running,
        }
    };
    Progress { outcome, provider, session: state.session_path.clone() }
}

fn last_reply(state: &ChatSessionState) -> Option<&ChatMessage> {
    state.messages.iter().rev().find(|m| m.role == ChatRole::Assistant)
}

/// The first sentence of `text`, plain, at most [`WORDS_MAX`] characters.
fn summary(text: &str) -> String {
    let plain: String = text.lines().map(|l| l.trim_start_matches(['#', '-', '*', '>', ' '])).find(|l| !l.trim().is_empty()).unwrap_or("").replace(['*', '`'], "");
    let sentence = plain.split_inclusive(". ").next().unwrap_or(&plain).trim().trim_end_matches('.');
    if sentence.chars().count() <= WORDS_MAX {
        return sentence.to_owned();
    }
    let cut: String = sentence.chars().take(WORDS_MAX - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_reads_as_its_first_sentence() {
        assert_eq!(summary("Seven updates, all minor. The checks pass."), "Seven updates, all minor");
        assert_eq!(summary("## Done\n\n**Opened PR #61** and asked you to review it."), "Done");
        assert_eq!(summary("- `cargo update` found nothing to do"), "cargo update found nothing to do");
        assert_eq!(summary(&"word ".repeat(40)).chars().count(), WORDS_MAX);
    }

    #[test]
    fn modes_map_one_to_one() {
        assert_eq!(May::ALL.map(mode), [ChatMode::Ask, ChatMode::Plan, ChatMode::Edit, ChatMode::Auto]);
    }
}
