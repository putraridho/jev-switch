//! The ports Chat uses: the conversation's feed, sending, stopping, approving, the sessions.
//!
//! The feed is a read model (the open session's transcript, rebuilt by the adapter as events
//! stream in) plus a way to hear that it changed, as Usage's feed is; the actions are
//! fire-and-forget commands whose effects come back through the feed. Each trait is small so
//! a view depends only on what it uses.

use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use crate::domain::attachment::Outgoing;
use crate::domain::constellation::TurnShape;
use crate::domain::outcomes::{Banner, NoRoute};
use crate::domain::permission::Waiting;
use crate::domain::pick::{Catalog, Pin};
use crate::domain::question::{Question, Refusal, Reply as QuestionReply};
use crate::domain::room::{Footprint, ProviderRoom};
use crate::domain::sessions::{Activity, Day, FolderLister, RowAction, Session};
use crate::domain::transcript::{SessionId, Text, Transcript};

/// A future that resolves when something changed: `true`, or `false` once nothing more will
/// come.
pub type Changed = std::pin::Pin<Box<dyn Future<Output = bool> + Send>>;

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
    /// What you pinned the turn to; Auto lets the router choose.
    pub pin: Pin,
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

    /// The mode after it, in the composer's order, back to Ask after Auto (Shift Tab).
    pub fn next(self) -> Self {
        let at = Self::ALL.iter().position(|mode| *mode == self).unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()]
    }

    /// What it lets a turn do, on hover.
    pub fn tip(self) -> &'static str {
        match self {
            Self::Ask => "Ask: every edit and command asks you first",
            Self::Edit => "Edit: edits apply, commands ask you first",
            Self::Plan => "Plan: reads and plans, changes nothing until you approve the plan",
            Self::Auto => "Auto: edits apply and commands run without asking",
        }
    }

    /// What it lets a turn do, beside the modes at full width.
    pub fn help(self) -> &'static str {
        match self {
            Self::Ask => "Asks before edits and commands",
            Self::Edit => "Edits apply, commands ask",
            Self::Plan => "Read only",
            Self::Auto => "Runs unattended",
        }
    }
}

/// Why a message could not be sent; nothing changes (the domain's words for it).
pub use crate::domain::outcomes::SendError;

/// A send's answer: the message is in the transcript (started or queued), or why not.
pub type SendAnswer = std::pin::Pin<Box<dyn Future<Output = Result<(), SendError>> + Send>>;

/// Sending a message to the open session. A message sent while a turn is live is queued.
pub trait Sender {
    /// Sends `draft` to `session`.
    fn send(&self, session: SessionId, draft: Draft) -> SendAnswer;

    /// Takes back the queued message at `position` (1 is next) so it doesn't run; false when
    /// nothing is queued there (or the adapter keeps no queue, the default).
    fn unqueue(&self, _position: usize) -> bool {
        false
    }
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

    /// The tool call waiting for you, with what it would do; `None` when the transcript's
    /// waiting command says it all (the samples) or nothing waits.
    fn waiting(&self) -> Option<Waiting> {
        None
    }
}

/// An answer to a question: sent, or why not.
pub type QuestionAnswer = std::pin::Pin<Box<dyn Future<Output = Result<(), Refusal>> + Send>>;

/// Questions an MCP server asks you through the agent. They are never answered by permission
/// rules or Auto mode.
pub trait Ask {
    /// The question waiting for you, if any.
    fn question(&self) -> Option<Question>;

    /// Answers `question`. A refusal leaves it waiting, so the form can be fixed and sent
    /// again.
    fn answer(&self, question: &Question, reply: QuestionReply) -> QuestionAnswer;
}

/// The sessions: the list, opening one, starting one.
pub trait Sessions {
    /// Every session (the list keeps them newest first).
    fn list(&self) -> Vec<Session>;

    /// Today, in the list's days (for its Today / Yesterday groups).
    fn today(&self) -> Day;

    /// What each open session is doing now (a session not listed here sits still).
    fn activity(&self) -> Vec<(SessionId, Activity)> {
        Vec::new()
    }

    /// Opens `session`: the feed now follows it.
    fn open(&self, session: SessionId);

    /// Starts a new session in the open session's folder and opens it.
    fn create(&self) -> SessionId;

    /// Opens the session saved at `path`, which the list may not show yet (a scheduled run's).
    /// Returns false, and changes nothing, when the adapter can't (the default).
    fn open_path(&self, _path: &str) -> bool {
        false
    }

    /// Moves `session` into the archive (`archived`) or brings it back; `list` says which
    /// ones are archived afterwards. Returns false, and changes nothing, when the adapter
    /// can't keep an archive (the default) or has no such session.
    fn archive(&self, _session: SessionId, _archived: bool) -> bool {
        false
    }

    /// Pins `session` to the top of the list or unpins it; `list` says which are pinned
    /// afterwards. Returns false, and changes nothing, when the adapter can't (the default) or
    /// has no such session.
    fn pin(&self, _session: SessionId, _pinned: bool) -> bool {
        false
    }

    /// Adds `tag` (already a valid one, see `parse_tag`) to `session`. Returns false, and
    /// changes nothing, when the adapter can't (the default) or has no such session.
    fn tag(&self, _session: SessionId, _tag: &str) -> bool {
        false
    }

    /// Whether the adapter can carry out a row's `action`; the menu leaves out the ones it
    /// can't. The default is all of them (the samples).
    fn supports(&self, _action: RowAction) -> bool {
        true
    }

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

    /// The banner above the box while a provider is at its limit ("Claude is at its limit
    /// until 4:10 PM. Auto sends turns to Codex."); `None` when none is (the default).
    fn limit(&self) -> Option<Banner> {
        None
    }

    /// The card for a turn no provider could take: each provider's reason as it stands now,
    /// and what happens to the message. `None` (the default) when the adapter cannot tell,
    /// and the turn shows its line instead.
    fn no_route(&self) -> Option<NoRoute> {
        None
    }

    /// The open session's last turn as the "This turn" constellation draws it; `None` when
    /// the session has no turn yet.
    fn turn_shape(&self) -> Option<TurnShape> {
        None
    }
}

/// What the composer starts from: the choices kept between runs (`chat.json`, shared with the
/// Tauri app).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Standing {
    /// The model pin.
    pub pin: Pin,
    /// The permission mode.
    pub mode: Mode,
    /// Whether turns may split into workers.
    pub orchestrate: bool,
}

/// The model pin: the providers and models to choose from, and choosing one.
pub trait Choices {
    /// The choices in force now.
    fn standing(&self) -> Standing;

    /// The providers, their models and the pin in force.
    fn catalog(&self) -> Catalog;

    /// Pins the next turns to `pin`; it is kept for the next run. Nothing changes when the
    /// adapter cannot (the default).
    fn pick(&self, _pin: Pin) {}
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
    /// A long session scrolled to its sixth turn, the outline at rest.
    Turns,
    /// The outline's card is open.
    TurnsOpen,
    /// The card is open and the pointer rests on turn 3.
    TurnsHover,
    /// The title chip's list is open as a sheet.
    TurnsSheet,
    /// A turn runs and the box holds the next message to queue.
    Queued,
    /// The right-to-left session, with a Hebrew draft in the box.
    Rtl,
    /// The rail without its 3D scenes (the GPU path is not available): words only.
    NoScene,
    /// The mode and model picker is open.
    Pickers,
    /// The tray holds files that cannot be sent (too big, moved, unreadable).
    AttachRefused,
    /// A session is opening: its turns are being read from the shared history.
    Loading,
    /// The last message could not be sent: the alert over the box, the message back in it.
    SendError,
    /// One of the worktree, rewind and fork frames.
    Worktree(super::worktree::Frame),
    /// One of the "Media & attachments" frames.
    Media(super::media::MediaFrame),
}

/// The message you were typing in each session, kept for when you come back to it.
pub trait DraftStore {
    /// `session`'s draft, if one was kept.
    fn load(&self, session: SessionId) -> Option<String>;

    /// Keeps `text` as `session`'s draft; blank text forgets it. May be called at every
    /// keystroke, so it returns at once (a slow disk is the adapter's to hide).
    fn keep(&self, session: SessionId, text: &str);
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
    /// Questions from MCP servers.
    pub ask: Rc<dyn Ask>,
    /// The sessions.
    pub sessions: Rc<dyn Sessions>,
    /// Room and footprint.
    pub room: Box<dyn Room>,
    /// The model pin.
    pub choices: Rc<dyn Choices>,
    /// The drafts of each session.
    pub drafts: Rc<dyn DraftStore>,
    /// What the composer's menus and the context meter read.
    pub composing: super::composing::Composing,
    /// The open session's worktree, as the Branch block shows it.
    pub worktree: Rc<dyn super::worktree::WorktreeHome>,
    /// What the Branch block's buttons do to git.
    pub worktree_actions: Rc<dyn super::worktree::WorktreeActions>,
    /// Rewind, undo and fork.
    pub rewind: Rc<dyn super::worktree::Rewind>,
    /// The session's repositories, when it works across several.
    pub repos: Rc<dyn super::repos::Repositories>,
    /// Asking on the side.
    pub aside: Rc<dyn super::side_chat::AskAside>,
}
