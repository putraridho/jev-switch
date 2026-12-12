//! Chat over the real chat service (`jev_chat_io`), the one the Tauri app drives: the same
//! engine, sessions, approvals and MCP questions, behind Chat's ports.
//!
//! The service runs on a tokio runtime the app owns. A background task ([`drain`]) follows
//! its events, folds a burst into one update per frame, builds the domain snapshot there
//! ([`map`]) and publishes it; the UI thread only reads the newest finished snapshot and
//! never waits. Every call that can wait (sending, opening a session, a folder change)
//! runs on that runtime and answers through a future or comes back through the feed. The
//! service's wire types stay in this module: only domain values leave it.

mod catalog;
mod choices;
mod clock;
mod composing;
mod drain;
mod elicit;
mod map;
mod rewind;
mod room;
mod side_chat;
mod sessions;
mod worktree;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use jev_chat_core::ipc::ChatSessionMark;
use jev_chat_io::service::{default_workspace, ChatServiceHandle};
use jev_usage_core::ipc::CommandError;
use jev_usage_core::port::SourceId;
use flashboard_usage::domain::copy::Clock;
use jev_usage_core::text::LocalTime;
use jev_usage_core::time::UnixMillis;
use jev_usage_io::localtime::SystemLocalTime;
use tokio::sync::{mpsc, watch};

use self::drain::{Feeds, Listing};
use self::map::Snapshot;
use crate::application::ports::{
    Approve, Ask, ChatPorts, Changed, Choices, DraftStore, Standing, ConversationFeed, Decision, Draft, Preview, QuestionAnswer, Room, SendAnswer, SendError, Sender, Sessions, Stop,
    WorkingFolder,
};
use crate::domain::attachment::{Delivery, Source};
use crate::domain::constellation::TurnShape;
use crate::domain::outcomes::{Banner, NoRoute};
use crate::domain::permission::Waiting;
use crate::domain::pick::{Catalog, Pin};
use crate::domain::question::{Question, Refusal, Reply as QuestionReply};
use crate::domain::room::{Footprint, ProviderRoom};
use crate::domain::sessions::{Activity, Day, FolderLister, RowAction, Session, SessionId};
use crate::domain::transcript::{Text, Transcript};
use crate::infrastructure::drafts::{FileDrafts, MemoryDrafts};
use crate::infrastructure::folders::DiskFolders;

pub use self::sessions::{id_of_chat, id_of_path};
pub use self::worktree::root as worktree_root;

/// What the service says to a send that did not go.
fn send_error(error: CommandError) -> SendError {
    match error {
        CommandError::InvalidArgument => SendError::Refused,
        CommandError::Busy => SendError::Busy,
        CommandError::StoreUnavailable | CommandError::Io => SendError::NotSaved,
        CommandError::NotEnabled | CommandError::Internal => SendError::AgentStopped,
    }
}

/// Chat, live. Clones share one service and one feed; each clone keeps its own place in the
/// feed, so the screen hears about every change once.
#[derive(Clone)]
pub struct LiveChat {
    service: ChatServiceHandle,
    runtime: tokio::runtime::Handle,
    seen: Rc<RefCell<watch::Receiver<Arc<Snapshot>>>>,
    listing: Rc<RefCell<watch::Receiver<Arc<Listing>>>>,
    listed: Arc<watch::Sender<Arc<Listing>>>,
    usage: Rc<dyn flashboard_usage::application::ports::UsageFeed>,
    local: Arc<dyn LocalTime>,
    home: Option<PathBuf>,
    /// The drafts of each session: in memory, or in the app's folder when `start` has one.
    drafts: Rc<dyn DraftStore>,
    /// The session's own worktree.
    worktree: Rc<worktree::LiveWorktree>,
    /// Rewind, undo and fork, and the notes they leave.
    rewind: Rc<rewind::LiveRewind>,
}

impl LiveChat {
    /// Starts the chat service in the user's folder (or the home folder from a launcher) on
    /// `runtime`. `app_dir` keeps the mode, Orchestrate switch and pin between runs (in
    /// memory only without it); `usage_signal` tells the usage service a turn ended; `usage`
    /// is where the rail reads each provider's room. Returns the live chat and the service
    /// itself, so the agents monitor can follow the same chats.
    pub fn start(
        runtime: &tokio::runtime::Handle,
        app_dir: Option<&Path>,
        usage_signal: Option<mpsc::Sender<SourceId>>,
        usage: Rc<dyn flashboard_usage::application::ports::UsageFeed>,
    ) -> (Self, ChatServiceHandle) {
        let choices: Arc<dyn jev_chat_io::settings::ChoicesStore> = match app_dir {
            Some(dir) => Arc::new(choices::JsonChoices::in_dir(dir)),
            None => Arc::new(jev_chat_io::settings::MemoryChoices::default()),
        };
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
        let workspace = default_workspace(std::env::current_dir().ok(), home.clone());
        // Questions from MCP servers are shown here, so the service waits for the answer.
        let service = ChatServiceHandle::start(workspace, choices, usage_signal, runtime.clone()).with_elicitation_prompts();
        let mut chat = Self::over(service.clone(), runtime, usage, home);
        if let Some(dir) = app_dir {
            chat.drafts = Rc::new(FileDrafts::in_dir(dir));
        }
        (chat, service)
    }

    /// Chat over a running `service`.
    pub fn over(
        service: ChatServiceHandle,
        runtime: &tokio::runtime::Handle,
        usage: Rc<dyn flashboard_usage::application::ports::UsageFeed>,
        home: Option<PathBuf>,
    ) -> Self {
        let local: Arc<dyn LocalTime> = Arc::new(SystemLocalTime);
        let home_text = home.as_ref().map(|h| h.to_string_lossy().into_owned());
        let Feeds { snapshot, listing, listing_tx } = drain::start(runtime, service.clone(), home_text, Arc::clone(&local));
        let seen = Rc::new(RefCell::new(snapshot));
        let worktree = worktree::LiveWorktree::start(service.clone(), runtime, Rc::clone(&seen), home.clone());
        let rewind = Rc::new(rewind::LiveRewind::new(service.clone(), runtime.clone(), Rc::clone(&seen), Rc::clone(&usage), Arc::clone(&local)));
        Self { service, runtime: runtime.clone(), seen, listing: Rc::new(RefCell::new(listing)), listed: listing_tx, usage, local, home, drafts: Rc::new(MemoryDrafts::default()), worktree, rewind }
    }

    /// Every port, over this service. Chat opens in no preview: this is the real thing.
    pub fn ports(&self) -> ChatPorts {
        ChatPorts {
            preview: Preview::Live,
            folder: Rc::new(self.clone()),
            feed: Box::new(self.clone()),
            send: Rc::new(self.clone()),
            stop: Rc::new(self.clone()),
            approve: Rc::new(self.clone()),
            ask: Rc::new(self.clone()),
            sessions: Rc::new(self.clone()),
            room: Box::new(self.clone()),
            choices: Rc::new(self.clone()),
            drafts: Rc::clone(&self.drafts),
            worktree: self.worktree.clone(),
            worktree_actions: self.worktree.clone(),
            rewind: self.rewind.clone(),
            repos: self.worktree.clone(),
            composing: composing::of(self),
            aside: Rc::new(side_chat::CliAside::new(self.runtime.clone(), Arc::clone(&self.local), self.home.clone())),
        }
    }

    /// Chat's folder as it is now, readable from any thread (Settings' Workspace pages read
    /// the folder Chat works in, not the one Flashboard was launched from).
    pub fn folder_reader(&self) -> Arc<dyn Fn() -> PathBuf + Send + Sync> {
        let seen = self.seen.borrow().clone();
        Arc::new(move || PathBuf::from(&*seen.borrow().folder))
    }

    /// The newest snapshot; this reader has now seen it.
    fn now(&self) -> Arc<Snapshot> {
        Arc::clone(&self.seen.borrow_mut().borrow_and_update())
    }

    /// The newest listing; this reader has now seen it.
    fn listed(&self) -> Arc<Listing> {
        Arc::clone(&self.listing.borrow_mut().borrow_and_update())
    }
}

impl ConversationFeed for LiveChat {
    fn transcript(&self) -> Arc<Transcript> {
        Arc::clone(&self.now().transcript)
    }

    fn changed(&self) -> Changed {
        // Another reader that has seen what this one has: it resolves at the next snapshot, or
        // at once when one came since the last read.
        let mut next = self.seen.borrow().clone();
        Box::pin(async move { next.changed().await.is_ok() })
    }
}

impl Sender for LiveChat {
    /// Applies the composer's mode, Orchestrate switch and provider, then sends. The message
    /// is in the transcript (started, or queued behind a live turn) once the service takes it.
    fn send(&self, session: SessionId, draft: Draft) -> SendAnswer {
        let service = self.service.clone();
        let workspace = self.now().folder.to_string();
        // Its folder gone (a worktree removed outside the app), every provider would fail to
        // start there: say so instead, and keep the message.
        if !Path::new(&workspace).is_dir() {
            return Box::pin(std::future::ready(Err(SendError::FolderGone)));
        }
        // The first send of a new session in a git folder makes its worktree first.
        let start = self.worktree.before_send(&draft.text);
        let sent = self.runtime.spawn(async move {
            if let Some(start) = start {
                start.run(&service).await?;
            }
            let mut paths = Vec::with_capacity(draft.attachments.len());
            for outgoing in &draft.attachments {
                match &outgoing.source {
                    // A file sent as a path (big, not readable, or a folder) is copied into the
                    // session's folder first, off the runtime's async threads.
                    Some(Source::File(path)) if outgoing.attachment.delivery == Delivery::Path => {
                        let (service, from, key) = (service.clone(), path.to_string_lossy().into_owned(), session.0.to_string());
                        let kept = tokio::task::spawn_blocking(move || service.keep_path(&key, &from)).await.map_err(|_| CommandError::Io)??;
                        match kept {
                            jev_chat_core::ipc::ChatAttachResult::Ready { attachment } => paths.push(attachment.path),
                            jev_chat_core::ipc::ChatAttachResult::Refused { .. } => return Err(CommandError::InvalidArgument),
                        }
                    }
                    Some(Source::File(path)) => paths.push(path.to_string_lossy().into_owned()),
                    Some(Source::Reference(path)) => {
                        let path = Path::new(&**path);
                        paths.push(if path.is_absolute() { path.to_string_lossy().into_owned() } else { Path::new(&workspace).join(path).to_string_lossy().into_owned() });
                    }
                    // Pasted text is kept as a file first, so the prompt stays short.
                    Some(Source::Pasted(text)) => match service.attach_text(text) {
                        Ok(jev_chat_core::ipc::ChatAttachResult::Ready { attachment }) => paths.push(attachment.path),
                        Ok(jev_chat_core::ipc::ChatAttachResult::Refused { .. }) => return Err(CommandError::InvalidArgument),
                        Err(error) => return Err(error),
                    },
                    None => {}
                }
            }
            service.set_mode(catalog::chat_mode(draft.mode)).await?;
            service.set_orchestrate(draft.orchestrate).await?;
            if let Some(pin) = catalog::chat_pin(&draft.pin) {
                service.set_pin(pin).await?;
            }
            service.send_prompt(draft.text.to_string(), paths).await.map(|_| ())
        });
        Box::pin(async move {
            match sent.await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(error)) => Err(send_error(error)),
                Err(_) => Err(SendError::AgentStopped),
            }
        })
    }

    fn unqueue(&self, position: usize) -> bool {
        let Some(id) = self.queued_id(position) else {
            return false;
        };
        let service = self.service.clone();
        self.runtime.spawn(async move {
            let _ = service.unqueue(id);
        });
        true
    }
}

impl LiveChat {
    /// Applies `mark` to the saved session `session` off the UI thread, then reads the list
    /// again. False when the list does not hold it (an unsaved chat).
    fn mark(&self, session: SessionId, mark: ChatSessionMark) -> bool {
        let Some(path) = self.listed().paths.get(session).map(str::to_owned) else {
            return false;
        };
        let (service, local, tx) = (self.service.clone(), Arc::clone(&self.local), Arc::clone(&self.listed));
        self.runtime.spawn(async move {
            if service.mark_session(path, mark).await.is_ok() {
                drain::relist(&service, &*local, &tx).await;
            }
        });
        true
    }

    /// The service's id for the queued message at `position` (1 is next).
    fn queued_id(&self, position: usize) -> Option<u64> {
        position.checked_sub(1).and_then(|index| self.now().queue.get(index).copied())
    }
}

impl Stop for LiveChat {
    fn stop(&self, _: SessionId) {
        let service = self.service.clone();
        self.runtime.spawn(async move {
            service.cancel_turn();
        });
    }
}

impl Approve for LiveChat {
    fn decide(&self, _: SessionId, decision: Decision) {
        let Some(waiting) = self.now().waiting.clone() else {
            return;
        };
        let (service, reply) = (self.service.clone(), elicit::permission_reply(&waiting.request_id, decision));
        self.runtime.spawn(async move {
            // A request already settled elsewhere answers "no longer waiting": nothing to do.
            let _ = service.answer_permission(reply);
        });
    }

    fn waiting(&self) -> Option<Waiting> {
        self.now().waiting.clone()
    }
}

impl Ask for LiveChat {
    fn question(&self) -> Option<Question> {
        self.now().question.clone()
    }

    fn answer(&self, question: &Question, reply: QuestionReply) -> QuestionAnswer {
        let (service, wire) = (self.service.clone(), elicit::reply(question, reply));
        let answered = self.runtime.spawn(async move { service.answer_elicitation(&wire) });
        Box::pin(async move { answered.await.ok().and_then(Result::ok).ok_or(Refusal::Rejected) })
    }
}

impl Sessions for LiveChat {
    fn list(&self) -> Vec<Session> {
        self.listed().sessions.clone()
    }

    fn today(&self) -> Day {
        clock::day(clock::now(&*self.local))
    }

    fn activity(&self) -> Vec<(SessionId, Activity)> {
        self.listed().activity.clone()
    }

    fn open(&self, session: SessionId) {
        if let Some(chat) = sessions::chat_of(session) {
            // A chat whose first turn has not been saved yet: bring it to the front.
            let _ = self.service.show(chat);
            return;
        }
        let Some(path) = self.listed().paths.get(session).map(str::to_owned) else {
            return;
        };
        let service = self.service.clone();
        self.runtime.spawn(async move {
            let _ = service.open_session(path).await;
        });
    }

    /// The service opens the file itself: a run's session needs no listing first.
    fn open_path(&self, path: &str) -> bool {
        let (service, path) = (self.service.clone(), path.to_owned());
        self.runtime.spawn(async move {
            let _ = service.open_session(path).await;
        });
        true
    }

    /// The new session shows through the feed once the service has started it; the id this
    /// returns is the open one's. A session working in its own worktree (or across other
    /// folders) hands the new one its repository's folder, so the new session starts clean and
    /// gets a worktree of its own on its first send.
    fn create(&self) -> SessionId {
        let service = self.service.clone();
        let folder = PathBuf::from(&*self.now().folder);
        let root = worktree::root();
        self.runtime.spawn(async move {
            let others = !service.state().other_folders.is_empty();
            let at = folder.clone();
            let fresh = tokio::task::spawn_blocking(move || worktree::fresh_folder(&at, &root, changes::infrastructure::git_worktrees::main_of)).await.ok().flatten();
            match fresh {
                Some(main) => {
                    let _ = service.set_workspace(main.to_string_lossy().into_owned()).await;
                }
                None if others => {
                    let _ = service.set_workspace(folder.to_string_lossy().into_owned()).await;
                }
                None => {
                    let _ = service.new_session().await;
                }
            }
        });
        self.now().transcript.head().id
    }

    /// Archives or restores the saved session `session` in the store the terminal's
    /// `/sessions` shares, then reads the list again.
    fn archive(&self, session: SessionId, archived: bool) -> bool {
        self.mark(session, ChatSessionMark::Archive { on: archived })
    }

    /// Pins or unpins the saved session `session` in the same store.
    fn pin(&self, session: SessionId, pinned: bool) -> bool {
        self.mark(session, ChatSessionMark::Pin { on: pinned })
    }

    /// Tags the saved session `session`, as `/sessions tag` does.
    fn tag(&self, session: SessionId, tag: &str) -> bool {
        self.mark(session, ChatSessionMark::Tag { tag: tag.to_owned() })
    }

    /// The store keeps no titles apart from the one the agent wrote, and the service has no
    /// way to rename a saved session (the Tauri app has none either); exporting is the
    /// terminal's `/sessions export`.
    fn supports(&self, action: RowAction) -> bool {
        !matches!(action, RowAction::Rename | RowAction::Export)
    }

    fn changed(&self) -> Changed {
        let mut next = self.listing.borrow().clone();
        Box::pin(async move { next.changed().await.is_ok() })
    }
}

impl WorkingFolder for LiveChat {
    fn path(&self) -> PathBuf {
        PathBuf::from(&*self.now().folder)
    }

    fn home(&self) -> Option<PathBuf> {
        self.home.clone()
    }

    fn lister(&self) -> Arc<dyn FolderLister> {
        Arc::new(DiskFolders)
    }

    /// A new conversation starts in `path`; a turn still running carries on behind it. When
    /// the session's own folder is gone, the conversation carries on in `path` instead.
    fn change(&self, path: PathBuf) {
        let service = self.service.clone();
        let gone = !self.path().is_dir();
        self.runtime.spawn(async move {
            let path = path.to_string_lossy().into_owned();
            let _ = if gone { service.carry_on_in(path).await } else { service.set_workspace(path).await };
        });
    }
}

impl Room for LiveChat {
    fn providers(&self) -> Vec<ProviderRoom> {
        match self.usage.shared_snapshot() {
            Some(snapshot) => room::rooms(&snapshot, clock::now_millis(), &*self.local, &self.now().catalog),
            None => Vec::new(),
        }
    }

    /// The usage service's warning mark.
    fn warn_at(&self) -> u8 {
        u8::try_from(self.usage.settings().warn_bp / 100).unwrap_or(80)
    }

    fn footprint(&self) -> Footprint {
        self.now().footprint.clone()
    }

    fn limit(&self) -> Option<Banner> {
        let snapshot = self.usage.shared_snapshot()?;
        let clock = Clock { now: UnixMillis(clock::now_millis()), local: &*self.local, hour: self.usage.settings().hour_cycle };
        room::limit_banner(&snapshot, &clock, &self.now().catalog)
    }

    fn no_route(&self) -> Option<NoRoute> {
        let snapshot = self.usage.shared_snapshot()?;
        let clock = Clock { now: UnixMillis(clock::now_millis()), local: &*self.local, hour: self.usage.settings().hour_cycle };
        Some(room::no_route_card(&snapshot, &clock, &self.now().catalog))
    }

    fn recent_turns(&self) -> Vec<Text> {
        self.now().recent.clone()
    }

    /// The last turn that has a reply, drawn from its steps.
    fn turn_shape(&self) -> Option<TurnShape> {
        let snapshot = self.now();
        let reply = snapshot.transcript.turns().iter().rev().find_map(|turn| turn.reply.as_ref())?;
        TurnShape::of(reply)
    }
}

impl Choices for LiveChat {
    fn standing(&self) -> Standing {
        self.now().standing.clone()
    }

    fn catalog(&self) -> Catalog {
        self.now().catalog.clone()
    }

    /// Pins the service, which keeps it in `chat.json`; a turn already running keeps the pin
    /// it started with.
    fn pick(&self, pin: Pin) {
        let Some(wire) = catalog::chat_pin(&pin) else {
            return;
        };
        let service = self.service.clone();
        self.runtime.spawn(async move {
            let _ = service.set_pin(wire).await;
        });
    }
}
