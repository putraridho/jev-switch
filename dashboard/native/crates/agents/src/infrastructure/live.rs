//! The live agents: the chats Flashboard runs itself (the desktop chat service, steerable)
//! and what `jev-code` runs in terminals (turns and workers, watch only), followed off the
//! UI thread.
//!
//! Two threads keep a shared board current. The terminal one polls jev-code's state folder
//! with backoff (fast while things change, every two seconds when idle), reading only what
//! changed. The desktop one sleeps on the chat service's events and maps its state after
//! each burst. [`AgentSource::agents`] only copies the board and reads the clocks, so the
//! UI thread never touches a file. [`AgentSource::generation`] moves with every change.

mod answer;
mod desktop;
mod map;
mod tail;
mod terminal;
mod wire;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jev_chat_core::ipc::ChatSessionState;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};

pub use desktop::{DesktopChats, ServiceChats};
pub use terminal::{Liveness, ProcLiveness};

use crate::application::ports::{AgentControl, AgentSource, Decision, Delivered};
use crate::domain::agent::{Agent, AgentId};
use map::{ChatClocks, Timed};
use terminal::TerminalScan;
use wire::{AskFact, AskFactKind};

/// The shortest wait between polls of the state folder, right after a change.
const POLL_MIN: Duration = Duration::from_millis(200);
/// The longest, after a quiet spell.
const POLL_MAX: Duration = Duration::from_secs(2);
/// The longest wait between two looks while no window shows: a finished or waiting agent is
/// announced a few seconds late at worst, and the process sleeps meanwhile.
const POLL_MAX_HIDDEN: Duration = Duration::from_secs(8);
/// How long a burst of chat events (streamed text) is gathered before mapping once.
const COALESCE: Duration = Duration::from_millis(60);
/// How often the chats are mapped again while one runs behind the front: the service sends
/// no events for those, so their cards would stand still.
const BEHIND_EVERY: Duration = Duration::from_secs(1);

/// What an agent is, outside the monitor: the key its id is kept under.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum Key {
    /// A desktop chat, by the service's chat id.
    Chat(u32),
    /// A terminal turn, by its process and start (a later turn of the same process is
    /// another agent).
    Turn(u32, u64),
    /// A worker, by its id.
    Worker(String),
}

/// Gives each agent an id that lasts as long as it runs; ids are never reused.
#[derive(Debug, Default)]
struct Ids {
    last: u32,
    by_key: HashMap<Key, AgentId>,
    by_id: HashMap<AgentId, Key>,
}

impl Ids {
    fn of(&mut self, key: Key) -> AgentId {
        if let Some(id) = self.by_key.get(&key) {
            return *id;
        }
        self.last = self.last.saturating_add(1);
        let id = AgentId(self.last);
        self.by_key.insert(key.clone(), id);
        self.by_id.insert(id, key);
        id
    }

    fn turn(&self, id: AgentId) -> Option<(u32, u64)> {
        match self.by_id.get(&id) {
            Some(Key::Turn(pid, started)) => Some((*pid, *started)),
            _ => None,
        }
    }

    fn chat(&self, id: AgentId) -> Option<u32> {
        match self.by_id.get(&id) {
            Some(Key::Chat(chat)) => Some(*chat),
            _ => None,
        }
    }
}

/// The agents as the threads last saw them.
#[derive(Debug, Default)]
struct Board {
    ids: Ids,
    terminal: Vec<Timed>,
    desktop: Vec<Timed>,
    clocks: ChatClocks,
    /// The question each waiting terminal turn posted, by its process.
    asks: HashMap<u32, AskFact>,
}

/// What the threads and the handles share.
#[derive(Debug, Default)]
struct Shared {
    board: Mutex<Board>,
    generation: AtomicU64,
    stop: AtomicBool,
}

impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self) {
        self.generation.fetch_add(1, Ordering::Release);
    }
}

/// Stops the threads when the last handle goes.
#[derive(Debug)]
struct StopOnDrop(Arc<Shared>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Release);
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The live agents, shared between clones so one can be the source while another steers.
#[derive(Clone)]
pub struct LiveAgents {
    shared: Arc<Shared>,
    /// Where terminal turns post their questions (`<state>/asks`), when followed.
    asks_dir: Option<PathBuf>,
    desktop: Option<Arc<dyn DesktopChats>>,
    _stop: Arc<StopOnDrop>,
}

impl LiveAgents {
    /// Follows jev-code's state folder `state` (none: no terminal agents) and the desktop
    /// chat service `desktop` (none: no desktop agents).
    pub fn start(state: Option<PathBuf>, desktop: Option<Arc<dyn DesktopChats>>) -> Self {
        Self::start_with(state, desktop, Box::new(ProcLiveness))
    }

    /// [`Self::start`], asking `liveness` whether a terminal process still runs.
    pub fn start_with(state: Option<PathBuf>, desktop: Option<Arc<dyn DesktopChats>>, liveness: Box<dyn Liveness>) -> Self {
        let shared = Arc::new(Shared::default());
        let asks_dir = state.as_ref().map(|state| state.join("asks"));
        if let Some(state) = state {
            // The first read happens here, so the monitor opens on what runs now (a few
            // small files: logs are read only for running workers); the thread follows on.
            let mut scan = TerminalScan::new(state);
            if scan.poll(liveness.as_ref()) {
                publish_terminal(&shared, &scan);
            }
            let shared = Arc::clone(&shared);
            let _ = std::thread::Builder::new()
                .name("agents-terminal".into())
                .spawn(move || follow_terminal(&shared, scan, liveness.as_ref()));
        }
        if let Some(chats) = &desktop {
            // Subscribed before the first read, so nothing between them is missed.
            let events = chats.subscribe();
            refresh_desktop(&shared, &chats.state());
            let (shared, chats) = (Arc::clone(&shared), Arc::clone(chats));
            let _ = std::thread::Builder::new()
                .name("agents-desktop".into())
                .spawn(move || follow_desktop(&shared, chats.as_ref(), events));
        }
        Self { _stop: Arc::new(StopOnDrop(Arc::clone(&shared))), shared, asks_dir, desktop }
    }

    /// The front chat once `chat` is at the front (brought there when it is behind).
    fn front(&self, id: AgentId) -> Option<(&dyn DesktopChats, ChatSessionState)> {
        let chats = self.desktop.as_deref()?;
        let chat = self.shared.board().ids.chat(id)?;
        let mut st = chats.state();
        if st.chat_id != chat {
            if !chats.show(chat) {
                return None;
            }
            st = chats.state();
        }
        Some((chats, st))
    }

    /// Leaves `answer` for the question terminal agent `id` waits on; `None` when `id` is not a
    /// terminal turn waiting on one.
    fn answer_terminal(&self, id: AgentId, answer: impl FnOnce(&AskFact) -> answer::Answer) -> Option<Delivered> {
        let dir = self.asks_dir.as_deref()?;
        let board = self.shared.board();
        let (pid, _) = board.ids.turn(id)?;
        let ask = board.asks.get(&pid)?;
        Some(answer::send(dir, &ask.stem(), &answer(ask)))
    }

    /// Maps the desktop chats again at once, so the monitor's reload after a steer sees it.
    fn refresh(&self) {
        if let Some(chats) = &self.desktop {
            refresh_desktop(&self.shared, &chats.state());
        }
    }
}

/// Maps the chat service's state `st` onto the board.
fn refresh_desktop(shared: &Shared, st: &ChatSessionState) {
    let now = now_ms();
    let mut board = shared.board();
    let Board { ids, clocks, desktop, .. } = &mut *board;
    let fresh = map::chat_agents(st, &mut |chat| ids.of(Key::Chat(chat)), clocks, now);
    if *desktop != fresh {
        *desktop = fresh;
        drop(board);
        shared.changed();
    }
}

/// The terminal thread: polls with backoff until the last handle goes.
fn follow_terminal(shared: &Shared, mut scan: TerminalScan, liveness: &dyn Liveness) {
    let mut wait = POLL_MIN;
    loop {
        std::thread::sleep(wait);
        if shared.stop.load(Ordering::Acquire) {
            return;
        }
        if scan.poll(liveness) {
            publish_terminal(shared, &scan);
            wait = POLL_MIN;
        } else {
            wait = wait.saturating_mul(2).min(if waffle::presence::is_hidden() { POLL_MAX_HIDDEN } else { POLL_MAX });
        }
    }
}

/// Maps what `scan` holds onto the board: turns first, then workers, each oldest first.
fn publish_terminal(shared: &Shared, scan: &TerminalScan) {
    let mut board = shared.board();
    let Board { ids, terminal, asks, .. } = &mut *board;
    asks.clear();
    let mut fresh: Vec<Timed> = scan
        .turns()
        .map(|turn| {
            let ask = scan.ask_of(turn.pid);
            if let Some(ask) = ask {
                asks.insert(turn.pid, ask.clone());
            }
            map::turn_agent(ids.of(Key::Turn(turn.pid, turn.started_ms)), turn, ask)
        })
        .collect();
    let mut workers: Vec<Timed> = scan
        .workers()
        .filter(|w| w.fact.running)
        .filter_map(|w| map::worker_agent(ids.of(Key::Worker(w.fact.id.clone())), &w.fact, w.alive, w.activity.as_ref(), &w.steps))
        .collect();
    workers.sort_by_key(|w| w.started_ms);
    fresh.append(&mut workers);
    if *terminal != fresh {
        *terminal = fresh;
        drop(board);
        shared.changed();
    }
}

/// The desktop thread: maps the chat service's state after each burst of events, and every
/// [`BEHIND_EVERY`] while a chat runs behind the front one.
fn follow_desktop(shared: &Shared, chats: &dyn DesktopChats, mut events: tokio::sync::broadcast::Receiver<jev_chat_core::ipc::ChatEvent>) {
    let mut behind_busy = chats.state().background.iter().any(|chat| chat.busy);
    loop {
        if behind_busy {
            std::thread::sleep(BEHIND_EVERY);
        } else {
            match events.blocking_recv() {
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
            std::thread::sleep(COALESCE);
        }
        if shared.stop.load(Ordering::Acquire) {
            return;
        }
        loop {
            match events.try_recv() {
                Ok(_) | Err(TryRecvError::Lagged(_)) => {}
                Err(TryRecvError::Closed) => return,
                Err(TryRecvError::Empty) => break,
            }
        }
        let st = chats.state();
        behind_busy = st.background.iter().any(|chat| chat.busy);
        refresh_desktop(shared, &st);
    }
}

impl AgentSource for LiveAgents {
    fn agents(&self) -> Vec<Agent> {
        let now = now_ms();
        let board = self.shared.board();
        board.terminal.iter().chain(&board.desktop).map(|timed| timed.at(now)).collect()
    }

    fn generation(&self) -> u64 {
        self.shared.generation.load(Ordering::Acquire)
    }
}

impl AgentControl for LiveAgents {
    /// A note on a terminal approval is a denial with that note, as in the terminal.
    fn answer(&mut self, id: AgentId, text: &str) -> Delivered {
        let terminal = self.answer_terminal(id, |ask| match &ask.kind {
            AskFactKind::Questions(questions) => answer::question_answer(text, questions.first().map_or(&[][..], |(_, c)| c), questions.len()),
            AskFactKind::Approval { .. } => answer::decision_answer(Decision::Deny, text),
        });
        if let Some(delivered) = terminal {
            return delivered;
        }
        if let Some((chats, _)) = self.front(id) {
            chats.send(text.to_owned());
            self.refresh();
        }
        Delivered::Sent
    }

    fn decide(&mut self, id: AgentId, decision: Decision, note: &str) -> Delivered {
        if let Some(delivered) = self.answer_terminal(id, |_| answer::decision_answer(decision, note)) {
            return delivered;
        }
        let Some((chats, st)) = self.front(id) else { return Delivered::Sent };
        if let Some(prompt) = &st.pending_permission {
            chats.settle(&prompt.request_id, decision);
        }
        if !note.trim().is_empty() {
            chats.send(note.trim().to_owned());
        }
        self.refresh();
        Delivered::Sent
    }

    fn stop(&mut self, id: AgentId) {
        if let Some((chats, _)) = self.front(id) {
            chats.cancel();
            self.refresh();
        }
    }

    fn retry_on_auto(&mut self, id: AgentId) {
        let Some((chats, st)) = self.front(id) else { return };
        if let Some(prompt) = map::last_prompt(&st) {
            chats.send_on_auto(prompt);
        }
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jev_chat_core::ipc::{ChatBackgroundSession, ChatEvent, ChatPermissionPrompt};
    use tokio::sync::broadcast;

    /// A chat service with one chat behind the front one, waiting on an approval that
    /// shows once it is brought to the front.
    struct FakeChats {
        front: Mutex<ChatSessionState>,
        events: broadcast::Sender<ChatEvent>,
        calls: Mutex<Vec<String>>,
    }

    impl FakeChats {
        fn new() -> Self {
            let mut st = ChatSessionState::fresh("/w/jev-router".into(), Vec::new(), Default::default());
            st.background.push(ChatBackgroundSession {
                chat_id: 4,
                title: "Fix fullscreen escape".into(),
                session_path: None,
                workspace: "/w/lunagraph".into(),
                busy: true,
                waiting: true,
                tools: Vec::new(),
                said: String::new(),
                route: None,
                pending_permission: None,
            });
            Self { front: Mutex::new(st), events: broadcast::channel(8).0, calls: Mutex::new(Vec::new()) }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl DesktopChats for FakeChats {
        fn state(&self) -> ChatSessionState {
            self.front.lock().unwrap().clone()
        }
        fn subscribe(&self) -> broadcast::Receiver<ChatEvent> {
            self.events.subscribe()
        }
        fn show(&self, chat_id: u32) -> bool {
            self.calls.lock().unwrap().push(format!("show {chat_id}"));
            let mut st = self.front.lock().unwrap();
            st.chat_id = chat_id;
            st.background.clear();
            st.busy = true;
            st.pending_permission = Some(ChatPermissionPrompt {
                request_id: "r1".into(),
                tool: "Bash".into(),
                summary: "rm -rf dist && make".into(),
                blocked_path: None,
                can_always: true,
                always_label: None,
                edit: None,
            });
            true
        }
        fn settle(&self, request_id: &str, decision: Decision) -> bool {
            self.calls.lock().unwrap().push(format!("settle {request_id} {decision:?}"));
            self.front.lock().unwrap().pending_permission = None;
            true
        }
        fn cancel(&self) {
            self.calls.lock().unwrap().push("cancel".into());
        }
        fn send(&self, prompt: String) {
            self.calls.lock().unwrap().push(format!("send {prompt}"));
        }
        fn send_on_auto(&self, prompt: String) {
            self.calls.lock().unwrap().push(format!("auto {prompt}"));
        }
    }

    #[test]
    fn deciding_for_a_chat_behind_brings_it_forward_then_settles_its_approval() {
        let chats = Arc::new(FakeChats::new());
        let mut live = LiveAgents::start(None, Some(chats.clone()));
        let agents = live.agents();
        let [agent] = agents.as_slice() else { panic!("{agents:?}") };
        assert!(agent.state.is_waiting() && agent.repo == "lunagraph");
        let before = live.generation();
        live.decide(agent.id, Decision::Deny, "use make clean instead");
        assert_eq!(chats.calls(), ["show 4", "settle r1 Deny", "send use make clean instead"]);
        let after = live.agents();
        assert_eq!(after.first().map(|a| (a.id, a.state.clone())), Some((agent.id, crate::domain::agent::AgentState::Working)), "the same agent, now working");
        assert!(live.generation() > before);
    }

    #[test]
    fn terminal_agents_cannot_be_steered() {
        let chats = Arc::new(FakeChats::new());
        let mut live = LiveAgents::start(None, Some(chats.clone()));
        live.stop(AgentId(999));
        live.answer(AgentId(999), "hello");
        assert!(chats.calls().is_empty());
    }
}
