//! Chat over the real chat service (`jev_chat_io`), the one the Tauri app drives: the same
//! engine, sessions, approvals and MCP questions, behind Chat's ports.
//!
//! The service runs on a tokio runtime the app owns. A background task ([`drain`]) follows
//! its events, folds a burst into one update per frame, builds the domain snapshot there
//! ([`map`]) and publishes it; the UI thread only reads the newest finished snapshot and
//! never waits. Every call that can wait (sending, opening a session, a folder change)
//! runs on that runtime and answers through a future or comes back through the feed. The
//! service's wire types stay in this module: only domain values leave it.

mod choices;
mod clock;
mod drain;
mod elicit;
mod map;
mod room;
mod sessions;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use jev_chat_core::ipc::{ChatMode, ChatPin, ChatSessionMark};
use jev_chat_io::service::{default_workspace, ChatServiceHandle};
use jev_usage_core::ipc::CommandError;
use jev_usage_core::port::SourceId;
use jev_usage_core::provider::ProviderKey;
use jev_usage_core::text::{provider_name, LocalTime};
use jev_usage_io::localtime::SystemLocalTime;
use tokio::sync::{mpsc, watch};

use self::drain::{Feeds, Listing};
use self::map::Snapshot;
use crate::application::ports::{
    Approve, Ask, ChatPorts, Changed, ConversationFeed, Decision, Draft, Mode, Preview, QuestionAnswer, Room, SendAnswer, SendError, Sender, Sessions, Stop,
    WorkingFolder,
};
use crate::domain::attachment::Source;
use crate::domain::permission::Waiting;
use crate::domain::question::{Question, Refusal, Reply as QuestionReply};
use crate::domain::room::{Footprint, ProviderRoom};
use crate::domain::sessions::{Day, FolderLister, Session, SessionId};
use crate::domain::transcript::{Text, Transcript};
use crate::infrastructure::folders::DiskFolders;

pub use self::sessions::{id_of_chat, id_of_path};

/// What the service says to a send that did not go.
fn send_error(error: CommandError) -> SendError {
    match error {
        CommandError::InvalidArgument => SendError::Refused("The message or one of its attachments couldn't be sent.".into()),
        CommandError::Busy => SendError::Refused("Too many messages are waiting. Wait for the turn to finish.".into()),
        CommandError::NotEnabled | CommandError::StoreUnavailable | CommandError::Io | CommandError::Internal => SendError::Offline,
    }
}

/// The service's word for a mode.
fn chat_mode(mode: Mode) -> ChatMode {
    match mode {
        Mode::Ask => ChatMode::Ask,
        Mode::Edit => ChatMode::Edit,
        Mode::Plan => ChatMode::Plan,
        Mode::Auto => ChatMode::Auto,
    }
}

/// The provider a name in the composer picks.
fn provider_key(name: &str) -> Option<ProviderKey> {
    ProviderKey::ALL.into_iter().find(|key| provider_name(*key).eq_ignore_ascii_case(name))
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
        (Self::over(service.clone(), runtime, usage, home), service)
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
        Self { service, runtime: runtime.clone(), seen: Rc::new(RefCell::new(snapshot)), listing: Rc::new(RefCell::new(listing)), listed: listing_tx, usage, local, home }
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
        }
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
    fn send(&self, _: SessionId, draft: Draft) -> SendAnswer {
        let service = self.service.clone();
        let workspace = self.now().folder.to_string();
        let sent = self.runtime.spawn(async move {
            let mut paths = Vec::with_capacity(draft.attachments.len());
            for outgoing in &draft.attachments {
                match &outgoing.source {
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
            service.set_mode(chat_mode(draft.mode)).await?;
            service.set_orchestrate(draft.orchestrate).await?;
            if let Some(key) = draft.provider.as_deref().and_then(provider_key) {
                service.set_pin(ChatPin::Provider { provider: key }).await?;
            }
            service.send_prompt(draft.text.to_string(), paths).await.map(|_| ())
        });
        Box::pin(async move {
            match sent.await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(error)) => Err(send_error(error)),
                Err(_) => Err(SendError::Offline),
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

    fn open(&self, session: SessionId) {
        let Some(path) = self.listed().paths.get(session).map(str::to_owned) else {
            return;
        };
        let service = self.service.clone();
        self.runtime.spawn(async move {
            let _ = service.open_session(path).await;
        });
    }

    /// The new session shows through the feed once the service has started it; the id this
    /// returns is the open one's.
    fn create(&self) -> SessionId {
        let service = self.service.clone();
        self.runtime.spawn(async move {
            let _ = service.new_session().await;
        });
        self.now().transcript.head().id
    }

    /// Archives or restores the saved session `session` in the store the terminal's
    /// `/sessions` shares, then reads the list again.
    fn archive(&self, session: SessionId, archived: bool) -> bool {
        let Some(path) = self.listed().paths.get(session).map(str::to_owned) else {
            return false;
        };
        let (service, local, tx) = (self.service.clone(), Arc::clone(&self.local), Arc::clone(&self.listed));
        self.runtime.spawn(async move {
            if service.mark_session(path, ChatSessionMark::Archive { on: archived }).await.is_ok() {
                drain::relist(&service, &*local, &tx).await;
            }
        });
        true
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

    /// A new conversation starts in `path`; a turn still running carries on behind it.
    fn change(&self, path: PathBuf) {
        let service = self.service.clone();
        self.runtime.spawn(async move {
            let _ = service.set_workspace(path.to_string_lossy().into_owned()).await;
        });
    }
}

impl Room for LiveChat {
    fn providers(&self) -> Vec<ProviderRoom> {
        match self.usage.shared_snapshot() {
            Some(snapshot) => room::rooms(&snapshot, clock::now_millis(), &*self.local),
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

    fn recent_turns(&self) -> Vec<Text> {
        self.now().recent.clone()
    }
}
