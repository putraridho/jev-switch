//! The background half of the live adapter: it follows the chat service's events on the
//! service's runtime, folds a burst of them (streaming text arrives token by token) into one
//! update per frame, builds the domain snapshot there, and publishes it. The UI thread only
//! ever reads the newest finished snapshot.

use std::sync::Arc;
use std::time::{Duration, Instant};

use jev_chat_core::ipc::{ChatEvent, ChatSessionState};
use jev_chat_io::service::{ChatServiceHandle, HISTORY_PAGE_MAX};
use jev_usage_core::text::LocalTime;
use tokio::sync::{broadcast, watch};

use super::map::{self, Snapshot, Stamps};
use super::sessions::{self, Paths};
use super::clock;
use crate::domain::sessions::{Activity, Session, SessionId};

/// How long a burst of events is gathered into one update: a frame.
pub const FRAME: Duration = Duration::from_millis(16);

/// How often a running turn's clock is brought up to date.
pub const TICK: Duration = Duration::from_secs(1);

/// The saved sessions as the list shows them, and where each one is.
#[derive(Debug, Default)]
pub struct Listing {
    /// The list, as the service gave it (newest first, pinned first).
    pub sessions: Vec<Session>,
    /// Which file each session is.
    pub paths: Paths,
    /// What each open session is doing.
    pub activity: Vec<(SessionId, Activity)>,
}

/// What the background task publishes.
pub struct Feeds {
    /// The open chat.
    pub snapshot: watch::Receiver<Arc<Snapshot>>,
    /// The saved sessions.
    pub listing: watch::Receiver<Arc<Listing>>,
    /// Where the sessions are published, for whoever changes them (an archive).
    pub listing_tx: Arc<watch::Sender<Arc<Listing>>>,
}

/// Reads the saved sessions again, the archived ones too (the list marks them `archived`),
/// and publishes them.
pub async fn relist(service: &ChatServiceHandle, local: &dyn LocalTime, tx: &watch::Sender<Arc<Listing>>) {
    let (saved, archived) = tokio::join!(service.history(None, None, HISTORY_PAGE_MAX, false), service.history(None, None, HISTORY_PAGE_MAX, true));
    let entries: Vec<_> = saved.entries.into_iter().chain(archived.entries).collect();
    let today = clock::day(clock::now(local));
    let (mut sessions, activity) = sessions::open_chats(&service.state(), today);
    sessions.extend(entries.iter().map(|entry| sessions::session(entry, local)));
    tx.send_replace(Arc::new(Listing { sessions, paths: Paths::of(&entries), activity }));
}

/// What makes the sessions list worth fetching again: the open chat's session, its title, a
/// first message, a turn starting, waiting or ending (a first turn saves the session), or a
/// chat behind it doing the same.
#[derive(Clone, Debug, Eq, PartialEq)]
struct ListKey {
    chat_id: u32,
    path: Option<String>,
    title: Option<String>,
    said: bool,
    busy: bool,
    waiting: bool,
    behind: Vec<(u32, Option<String>, bool, bool)>,
}

impl ListKey {
    fn of(state: &ChatSessionState) -> Self {
        Self {
            chat_id: state.chat_id,
            path: state.session_path.clone(),
            title: state.title.clone(),
            said: !state.messages.is_empty(),
            busy: state.busy,
            waiting: state.pending_permission.is_some() || state.pending_elicitation.is_some(),
            behind: state.background.iter().map(|c| (c.chat_id, c.session_path.clone(), c.busy, c.waiting)).collect(),
        }
    }
}

/// Folds events into updates: the state is read once the burst is over, so one update covers
/// every event that arrived within the frame.
pub struct Coalescer {
    events: broadcast::Receiver<ChatEvent>,
}

impl Coalescer {
    /// Follows `events`.
    pub fn new(events: broadcast::Receiver<ChatEvent>) -> Self {
        Self { events }
    }

    /// Waits for the next update: an event, or `tick` while `ticking`, then gathers the rest
    /// of the burst for one `frame`. `false` once the service is gone.
    pub async fn next(&mut self, ticking: bool, tick: Duration, frame: Duration) -> bool {
        let woke = tokio::select! {
            event = self.events.recv() => !matches!(event, Err(broadcast::error::RecvError::Closed)),
            () = tokio::time::sleep(tick), if ticking => true,
        };
        if !woke {
            return false;
        }
        tokio::time::sleep(frame).await;
        loop {
            match self.events.try_recv() {
                Ok(_) | Err(broadcast::error::TryRecvError::Lagged(_)) => {}
                Err(broadcast::error::TryRecvError::Empty) => return true,
                Err(broadcast::error::TryRecvError::Closed) => return false,
            }
        }
    }
}

/// Publishes `next` only when the open session's snapshot actually changed, so a background
/// chat ticking in another session does not wake the open conversation's screen.
fn publish_snapshot(tx: &watch::Sender<Arc<Snapshot>>, next: Snapshot) -> bool {
    tx.send_if_modified(|current| {
        if **current == next {
            false
        } else {
            *current = Arc::new(next);
            true
        }
    })
}

/// Starts following `service` on `runtime`. `home` writes folders as `~`.
pub fn start(runtime: &tokio::runtime::Handle, service: ChatServiceHandle, home: Option<String>, local: Arc<dyn LocalTime>) -> Feeds {
    let mut stamps = Stamps::default();
    let first = service.state();
    let saved = |local: &dyn LocalTime, millis| clock::clock_time(clock::at_millis(local, millis));
    stamps.observe(&first, clock::clock_time(clock::now(&*local)), &|ms| saved(&*local, ms), Instant::now());
    let (snapshot_tx, snapshot) = watch::channel(Arc::new(map::snapshot(&first, &stamps, Instant::now(), home.as_deref())));
    let (listing_tx, listing) = watch::channel(Arc::new(Listing::default()));
    let listing_tx = Arc::new(listing_tx);
    let mut coalescer = Coalescer::new(service.subscribe());
    let feeds_tx = Arc::clone(&listing_tx);
    let relist_in_background = |service: &ChatServiceHandle, local: &Arc<dyn LocalTime>, tx: &Arc<watch::Sender<Arc<Listing>>>| {
        let (service, local, tx) = (service.clone(), Arc::clone(local), Arc::clone(tx));
        tokio::spawn(async move { relist(&service, &*local, &tx).await });
    };
    runtime.spawn(async move {
        let mut key = ListKey::of(&first);
        relist_in_background(&service, &local, &listing_tx);
        loop {
            // A chat behind the open one sends no events: its row's mark is looked at each tick.
            let ticking = snapshot_tx.borrow().busy || key.behind.iter().any(|chat| chat.2);
            if !coalescer.next(ticking, TICK, FRAME).await {
                break;
            }
            let state = service.state();
            let now = Instant::now();
            stamps.observe(&state, clock::clock_time(clock::now(&*local)), &|ms| saved(&*local, ms), now);
            publish_snapshot(&snapshot_tx, map::snapshot(&state, &stamps, now, home.as_deref()));
            let fresh = ListKey::of(&state);
            if fresh != key {
                key = fresh;
                relist_in_background(&service, &local, &listing_tx);
            }
        }
    });
    Feeds { snapshot, listing, listing_tx: feeds_tx }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note() -> ChatEvent {
        ChatEvent::Note { line: "x".into() }
    }

    #[tokio::test(start_paused = true)]
    async fn a_burst_of_events_is_one_update() {
        let (tx, rx) = broadcast::channel(64);
        let mut coalescer = Coalescer::new(rx);
        for _ in 0..40 {
            tx.send(note()).expect("a listener");
        }
        assert!(coalescer.next(false, TICK, FRAME).await);
        // Nothing is left over: the next update waits for a new event.
        let waited = tokio::time::timeout(Duration::from_millis(500), coalescer.next(false, TICK, FRAME)).await;
        assert!(waited.is_err(), "the burst made one update");
        tx.send(note()).expect("a listener");
        assert!(coalescer.next(false, TICK, FRAME).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_running_turn_ticks_without_events() {
        let (_tx, rx) = broadcast::channel::<ChatEvent>(4);
        let mut coalescer = Coalescer::new(rx);
        assert!(coalescer.next(true, TICK, FRAME).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_gone_service_ends_the_following() {
        let (tx, rx) = broadcast::channel::<ChatEvent>(4);
        let mut coalescer = Coalescer::new(rx);
        drop(tx);
        assert!(!coalescer.next(false, TICK, FRAME).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_lagging_follower_still_updates() {
        let (tx, rx) = broadcast::channel(2);
        let mut coalescer = Coalescer::new(rx);
        for _ in 0..10 {
            tx.send(note()).expect("a listener");
        }
        assert!(coalescer.next(false, TICK, FRAME).await);
    }

    #[test]
    fn an_unchanged_snapshot_does_not_notify_the_feed() {
        let state = jev_chat_core::ipc::ChatSessionState::fresh("/home/r/src/jev-switch".into(), Vec::new(), Default::default());
        let stamps = Stamps::default();
        let now = Instant::now();
        let first = map::snapshot(&state, &stamps, now, Some("/home/r"));
        let (tx, rx) = watch::channel(Arc::new(first.clone()));
        assert!(!publish_snapshot(&tx, first), "equal snapshot is not published");
        assert!(!rx.has_changed().unwrap_or(true), "feed watcher stays idle");

        let mut changed = state;
        changed.busy = true;
        let second = map::snapshot(&changed, &stamps, now, Some("/home/r"));
        assert!(publish_snapshot(&tx, second), "changed snapshot is published");
        assert!(rx.has_changed().unwrap_or(false), "feed watcher wakes when open chat changes");
    }
}
