//! The ports Chat uses: the conversation's feed, sending, stopping, approving, the sessions.
//!
//! The feed is a read model (the open session's transcript, rebuilt by the adapter as events
//! stream in) plus a way to hear that it changed, as Usage's feed is; the actions are
//! fire-and-forget commands whose effects come back through the feed. Each trait is small so
//! a view depends only on what it uses.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use crate::domain::attachment::Outgoing;
use crate::domain::constellation::TurnShape;
use crate::domain::room::{Footprint, ProviderRoom};
use crate::domain::sessions::{Day, FolderLister, Session};
use crate::domain::transcript::{ClockTime, SessionId, Text, Transcript};

/// A future that resolves when something changed: `true`, or `false` once nothing more will
/// come.
pub type Changed = Pin<Box<dyn Future<Output = bool> + Send>>;

/// The open session's conversation, as it streams.
pub trait ConversationFeed {
    /// The transcript now. Shared: the adapter swaps in a new one on each change, so reading
    /// it never copies the turns.
    fn transcript(&self) -> Arc<Transcript>;

    /// Resolves at the next change of the transcript.
    fn changed(&self) -> Changed;
}

/// What you send: the text, and the composer's choices for the turn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Draft {
    /// The message.
    pub text: Text,
    /// The mode it runs in.
    pub mode: Mode,
    /// A provider you picked; `None` lets the router choose (Auto).
    pub provider: Option<Text>,
    /// Whether the turn may split into workers (Orchestrate).
    pub orchestrate: bool,
    /// What leaves with it, in the tray's order.
    pub attachments: Vec<Outgoing>,
}

/// How much a turn may do without asking (the composer's Ask · Edit · Plan · Auto).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    /// Answers only; every edit and command asks.
    Ask,
    /// Edits apply, commands ask.
    #[default]
    Edit,
    /// Plans first, changes nothing until you approve the plan.
    Plan,
    /// Edits apply and commands run.
    Auto,
}

impl Mode {
    /// The four, in the composer's order.
    pub const ALL: [Self; 4] = [Self::Ask, Self::Edit, Self::Plan, Self::Auto];

    /// Its label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ask => "Ask",
            Self::Edit => "Edit",
            Self::Plan => "Plan",
            Self::Auto => "Auto",
        }
    }

    /// What it lets a turn do, beside the modes at full width.
    pub fn help(self) -> &'static str {
        match self {
            Self::Ask => "Edits and commands ask",
            Self::Edit => "Edits apply, commands ask",
            Self::Plan => "Plans first, changes nothing",
            Self::Auto => "Edits apply, commands run",
        }
    }
}

/// Why a message could not be sent; nothing changes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SendError {
    /// The gateway did not answer.
    Offline,
    /// Every provider that could take it is at its limit until then.
    NoRoom(ClockTime),
    /// Refused, in the gateway's words.
    Refused(Text),
}

/// A send's answer: the message is in the transcript (started or queued), or why not.
pub type SendAnswer = Pin<Box<dyn Future<Output = Result<(), SendError>> + Send>>;

/// Sending a message to the open session. A message sent while a turn is live is queued.
pub trait Sender {
    /// Sends `draft` to `session`.
    fn send(&self, session: SessionId, draft: Draft) -> SendAnswer;
}

/// Stopping the live turn.
pub trait Stop {
    /// Stops `session`'s live turn; does nothing when none is live.
    fn stop(&self, session: SessionId);
}

/// Your answer to a command waiting for approval.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// Run it this once.
    AllowOnce,
    /// Run it, and every command starting the same way from now on.
    AlwaysAllow,
    /// Don't run it; the agent carries on without it.
    Deny,
}

/// Answering an approval.
pub trait Approve {
    /// Answers the command waiting in `session`.
    fn decide(&self, session: SessionId, decision: Decision);
}

/// The sessions: the list, opening one, starting one.
pub trait Sessions {
    /// Every session (the list keeps them newest first).
    fn list(&self) -> Vec<Session>;

    /// Today, in the list's days (for its Today / Yesterday groups).
    fn today(&self) -> Day;

    /// Opens `session`: the feed now follows it.
    fn open(&self, session: SessionId);

    /// Starts a new session in the open session's folder and opens it.
    fn create(&self) -> SessionId;

    /// Resolves at the next change of the list.
    fn changed(&self) -> Changed;
}

/// How much room each provider has, and what the open session has changed and spent (the
/// rail, the usage sheet, the welcome's "are ready").
pub trait Room {
    /// Every provider, in the rail's order.
    fn providers(&self) -> Vec<ProviderRoom>;

    /// The warning mark, in percent ("▸ 80% warning mark").
    fn warn_at(&self) -> u8;

    /// What the open session has changed and spent.
    fn footprint(&self) -> Footprint;

    /// The providers that answered the last turns across your sessions, oldest first (the
    /// routing scene's strands). The default is none yet.
    fn recent_turns(&self) -> Vec<Text> {
        Vec::new()
    }

    /// The open session's last turn as the "This turn" constellation draws it; `None` when
    /// the session has no turn yet.
    fn turn_shape(&self) -> Option<TurnShape> {
        None
    }
}

/// The folder the open session works in, and the way to pick another.
pub trait WorkingFolder {
    /// Where the session works now.
    fn path(&self) -> PathBuf;

    /// The home folder, which the picker writes as `~`.
    fn home(&self) -> Option<PathBuf>;

    /// What lists the folders inside a folder (it reads the disk: the picker calls it off the
    /// UI thread).
    fn lister(&self) -> Arc<dyn FolderLister>;

    /// The session works in `path` from now on.
    fn change(&self, path: PathBuf);
}

/// A state the design's frames open Chat in (a menu open, files hovering, a card waiting).
/// The live gateway never sets one; the samples use it so each frame can be drawn and
/// compared. Whatever it opens answers to the same keys and clicks as when you open it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Preview {
    /// Nothing is open.
    #[default]
    Live,
    /// The + menu is open over the composer.
    AttachMenu,
    /// The tray holds the design's five attachments over a draft.
    AttachTray,
    /// The tray without the pasted text (the compact frame's four).
    AttachTrayFour,
    /// A command waits for approval in Ask mode.
    Approval,
    /// Files are being dragged over the window.
    AttachDropping,
    /// A message was sent with its attachments.
    AttachSent,
    /// An edit waits for approval.
    ApprovalEdit,
    /// A long command waits for approval.
    ApprovalLong,
    /// An MCP server asks a question.
    Question,
    /// The sessions drawer is open.
    SessionsDrawer,
    /// The sessions drawer is open with a search typed.
    SessionSearch,
    /// The working-folder picker is open.
    FolderPicker,
    /// The usage sheet is open.
    UsageSheet,
}

/// Every port Chat uses, handed over together.
pub struct ChatPorts {
    /// The state to open in.
    pub preview: Preview,
    /// The working folder.
    pub folder: Rc<dyn WorkingFolder>,
    /// The open conversation.
    pub feed: Box<dyn ConversationFeed>,
    /// Sending.
    pub send: Rc<dyn Sender>,
    /// Stopping.
    pub stop: Rc<dyn Stop>,
    /// Approving.
    pub approve: Rc<dyn Approve>,
    /// The sessions.
    pub sessions: Rc<dyn Sessions>,
    /// Room and footprint.
    pub room: Box<dyn Room>,
}
