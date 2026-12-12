//! Rewind, undo and fork in the live chat: the service puts the files back and the
//! conversation goes back with them. What the notes between turns say is kept here, for the
//! session and the turns it was said about.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use flashboard_usage::application::ports::UsageFeed;
use jev_chat_io::service::{ChatServiceHandle, RewindFailed, RewindRefused};
use jev_chat_core::ipc::{ChatRole, ChatSessionState};
use jev_usage_core::ipc::HourCycle;
use jev_usage_core::text::{time_of_day, LocalTime};
use jev_usage_core::time::UnixSeconds;
use tokio::sync::watch;

use super::map::Snapshot;
use super::sessions;
use crate::application::worktree::{Done, Notes, Rewind};
use crate::domain::rewind::{Forked, Plan, RewindError, Rewound, Running, Undone};
use crate::domain::transcript::SessionId;

/// A note and where it belongs: the session, and how many turns it had when the note was
/// written (a new turn ends the note).
#[derive(Clone)]
struct Placed<T> {
    session: SessionId,
    turns: usize,
    note: T,
}

/// The notes written so far; only the ones that still belong are drawn.
#[derive(Default)]
struct Written {
    rewound: Option<Placed<Rewound>>,
    undone: Option<Placed<Undone>>,
    forked: Option<(SessionId, Forked)>,
}

/// The live chat's rewind port.
pub struct LiveRewind {
    service: ChatServiceHandle,
    runtime: tokio::runtime::Handle,
    seen: Rc<RefCell<watch::Receiver<Arc<Snapshot>>>>,
    usage: Rc<dyn UsageFeed>,
    local: Arc<dyn LocalTime>,
    written: Arc<Mutex<Written>>,
}

/// The session `state` shows, as the screen knows it.
fn session_of(state: &ChatSessionState) -> SessionId {
    state.session_path.as_deref().map_or_else(|| sessions::id_of_chat(state.chat_id), sessions::id_of_path)
}

/// How many turns `state` shows: one for each message you sent.
fn turns_of(state: &ChatSessionState) -> usize {
    state.messages.iter().filter(|m| m.role == ChatRole::User).count()
}

/// What the screen says for a refusal of the service's.
fn error_of(failed: RewindFailed) -> RewindError {
    match failed {
        RewindFailed::NoSuchTurn => RewindError::NoSuchTurn,
        RewindFailed::Refused(why @ RewindRefused::Unknown) => RewindError::NoCheckpoints(why.to_string()),
        other => RewindError::Failed(other.to_string()),
    }
}

impl LiveRewind {
    /// The rewind port over `service`; `seen` is the screen's feed, read without taking its
    /// news.
    pub fn new(service: ChatServiceHandle, runtime: tokio::runtime::Handle, seen: Rc<RefCell<watch::Receiver<Arc<Snapshot>>>>, usage: Rc<dyn UsageFeed>, local: Arc<dyn LocalTime>) -> Self {
        Self { service, runtime, seen, usage, local, written: Arc::default() }
    }

    /// The newest snapshot, leaving it unseen for the screen's feed.
    fn peek(&self) -> Arc<Snapshot> {
        Arc::clone(&self.seen.borrow().borrow())
    }

    /// `secs` on the user's clock, the way the app writes times.
    fn time(&self, secs: u64) -> String {
        time_of_day(UnixSeconds(secs), &*self.local, self.usage.settings().hour_cycle)
    }

    fn now(&self) -> String {
        self.time(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()))
    }

    /// The message you sent that turn `turn` (from 0) starts with.
    fn message(&self, turn: usize) -> Result<u64, RewindError> {
        self.peek().transcript.turns().get(turn).map(|t| t.id.0).ok_or(RewindError::NoSuchTurn)
    }

    /// Runs `work` on the service's runtime.
    fn spawned<T: Send + 'static>(&self, work: impl std::future::Future<Output = Result<T, RewindError>> + Send + 'static) -> Done<T, RewindError> {
        let ran = self.runtime.spawn(work);
        Box::pin(async move { ran.await.unwrap_or_else(|_| Err(RewindError::Failed("It stopped unexpectedly. Nothing was changed.".to_owned()))) })
    }

    fn written(&self) -> std::sync::MutexGuard<'_, Written> {
        self.written.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a note placed for `session` with `turns` turns still belongs in `snapshot`.
    fn belongs<T>(placed: &Placed<T>, snapshot: &Snapshot) -> bool {
        placed.session == snapshot.transcript.head().id && placed.turns == snapshot.transcript.turns().len()
    }

    /// Forks by `fork` and keeps the note the new session opens with.
    fn fork_by(&self, before: Option<usize>, fork: impl FnOnce(ChatServiceHandle, String) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<ChatSessionState, RewindFailed>> + Send>>) -> Done<SessionId, RewindError> {
        let snapshot = self.peek();
        let from = snapshot.transcript.title().to_owned();
        let name = format!("{from} (fork)");
        let note = Forked { from, before, at: self.now(), own_worktree: false };
        let (work, written) = (fork(self.service.clone(), name), Arc::clone(&self.written));
        self.spawned(async move {
            let state = work.await.map_err(error_of)?;
            let session = session_of(&state);
            *written.lock().unwrap_or_else(PoisonError::into_inner) = Written { forked: Some((session, note)), ..Written::default() };
            Ok(session)
        })
    }
}

impl Rewind for LiveRewind {
    fn plan(&self, turn: usize) -> Result<Plan, RewindError> {
        let snapshot = self.peek();
        let turns = snapshot.transcript.turns();
        let ask = turns.get(turn).ok_or(RewindError::NoSuchTurn)?;
        let last = turns.len();
        let running = snapshot.busy.then(|| Running {
            provider: turns.last().and_then(|t| t.reply.as_ref()).map_or_else(|| "The agent".to_owned(), |reply| reply.provider.to_string()),
            turn: last,
        });
        let at = |asked_ms: Option<u64>| asked_ms.map_or_else(|| ask.ask.at.label(self.usage.settings().hour_cycle == HourCycle::H24), |ms| self.time(ms / 1000));
        match self.service.rewind_preview(ask.id.0) {
            Some(Ok(preview)) => Ok(Plan { turn: turn + 1, last, at: at(preview.asked_ms), files: preview.files, kept: Vec::new(), running, committed: None }),
            Some(Err(why)) => Err(error_of(RewindFailed::Refused(why))),
            // The turn running now: what it changed is known once it stops.
            None if running.is_some() => Ok(Plan { turn: turn + 1, last, at: at(None), files: Vec::new(), kept: Vec::new(), running, committed: None }),
            None => Err(RewindError::NoSuchTurn),
        }
    }

    fn rewind(&self, turn: usize) -> Done<Rewound, RewindError> {
        let message = match self.message(turn) {
            Ok(message) => message,
            Err(e) => return Box::pin(std::future::ready(Err(e))),
        };
        let (service, written, at) = (self.service.clone(), Arc::clone(&self.written), self.now());
        let turns = self.peek().transcript.turns().len().saturating_sub(turn);
        self.spawned(async move {
            let report = service.rewind(message).await.map_err(error_of)?;
            let note = Rewound { turns, at, files: report.files.len(), restorable: report.restorable };
            let state = service.state();
            let mut written = written.lock().unwrap_or_else(PoisonError::into_inner);
            written.rewound = Some(Placed { session: session_of(&state), turns: turns_of(&state), note: note.clone() });
            written.undone = None;
            Ok(note)
        })
    }

    fn restore(&self) -> Done<(), RewindError> {
        let (service, written) = (self.service.clone(), Arc::clone(&self.written));
        self.spawned(async move {
            service.restore_rewound().await.map_err(error_of)?;
            written.lock().unwrap_or_else(PoisonError::into_inner).rewound = None;
            Ok(())
        })
    }

    fn fork(&self, turn: Option<usize>) -> Done<SessionId, RewindError> {
        let message = match turn.map(|turn| self.message(turn)).transpose() {
            Ok(message) => message,
            Err(e) => return Box::pin(std::future::ready(Err(e))),
        };
        self.fork_by(turn.map(|n| n + 1), move |service, name| Box::pin(async move { service.fork(message, &name).await }))
    }

    fn fork_rewound(&self) -> Done<SessionId, RewindError> {
        self.fork_by(None, |service, name| Box::pin(async move { service.fork_rewound(&name).await }))
    }

    fn undo(&self) -> Done<Undone, RewindError> {
        let (service, written, at) = (self.service.clone(), Arc::clone(&self.written), self.now());
        self.spawned(async move {
            let files = service.undo_last_turn().await.map_err(error_of)?;
            let note = Undone { at, files };
            let state = service.state();
            written.lock().unwrap_or_else(PoisonError::into_inner).undone = Some(Placed { session: session_of(&state), turns: turns_of(&state), note: note.clone() });
            Ok(note)
        })
    }

    fn redo(&self) -> Done<(), RewindError> {
        let (service, written) = (self.service.clone(), Arc::clone(&self.written));
        self.spawned(async move {
            service.redo_last_turn().await.map_err(error_of)?;
            written.lock().unwrap_or_else(PoisonError::into_inner).undone = None;
            Ok(())
        })
    }

    fn can_undo(&self) -> bool {
        let snapshot = self.peek();
        let undone = self.written().undone.as_ref().is_some_and(|placed| Self::belongs(placed, &snapshot));
        !snapshot.busy && !undone && self.service.rewind_flags().undo
    }

    fn can_rewind(&self) -> bool {
        true
    }

    fn notes(&self) -> Notes {
        let snapshot = self.peek();
        let written = self.written();
        let restorable = written.rewound.is_some() && self.service.rewind_flags().restore;
        Notes {
            rewound: written.rewound.as_ref().filter(|placed| Self::belongs(placed, &snapshot)).map(|placed| Rewound { restorable, ..placed.note.clone() }),
            undone: written.undone.as_ref().filter(|placed| Self::belongs(placed, &snapshot)).map(|placed| placed.note.clone()),
            forked: written.forked.as_ref().filter(|(session, _)| *session == snapshot.transcript.head().id).map(|(_, note)| note.clone()),
        }
    }
}
