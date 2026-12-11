//! What the composer's menus and the context meter read, as ports: the registry of commands and
//! skills, the files and sessions an @ can point at, the last turn's reported context size, and
//! compacting. Each is small so the composer depends only on what it uses; the samples and the
//! live gateway implement them.

use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use crate::domain::context::{Card, CompactError, Compacted, Reading};
use crate::domain::mentions::{Item, Reference};

/// The commands and skills a message may start with.
pub trait Commands {
    /// Every command and skill, commands first, in the order the menu keeps. Cheap: called
    /// when the menu opens.
    fn items(&self) -> Arc<[Item]>;
}

/// A walk of a folder's files, as the @ menu lists them.
pub trait Files: Send + Sync {
    /// The files and folders below `root`, as paths relative to it (folders end with a slash),
    /// with what each adds to the context. Reads the disk: the composer calls it off the UI
    /// thread, once per folder, and the adapter caps what it returns.
    fn walk(&self, root: PathBuf) -> Vec<Reference>;
}

/// The sessions and agents an @ can point at.
pub trait References {
    /// The past sessions and running agents, newest first.
    fn references(&self) -> Vec<Reference>;
}

/// The last turn's reported size and the window it is measured against.
pub trait ContextUse {
    /// The reading for the meter; `None` when this session shows no meter.
    fn reading(&self) -> Option<Reading>;

    /// The card the meter opens; `None` when there is nothing to say yet.
    fn card(&self) -> Option<Card>;

    /// The smallest window Auto may use for the next turn, which mentions and auto-compact
    /// measure against; `None` when it is not known.
    fn smallest_window(&self) -> Option<u64> {
        self.reading().and_then(|reading| reading.window)
    }
}

/// A compacting that finished: what it did, or why nothing changed.
pub type CompactAnswer = std::pin::Pin<Box<dyn Future<Output = Result<Compacted, CompactError>>>>;

/// Compacting the open session's conversation into a summary.
pub trait Compaction {
    /// Compacts, keeping what `focus` names (empty: nothing in particular). On failure nothing
    /// changes: the full conversation and its saved session stay.
    fn compact(&self, focus: &str) -> CompactAnswer;

    /// Puts the full conversation back after a compacting, until the next message is sent;
    /// false when there is nothing to undo.
    fn undo(&self) -> bool;

    /// Turns "Compact by itself at 90%" on or off; nothing changes when this session cannot.
    fn set_auto(&self, _on: bool) {}

    /// The compacting the transcript shows a divider for.
    fn done(&self) -> Option<Compacted> {
        None
    }

    /// Undo is still there: no message has been sent since the compacting.
    fn undoable(&self) -> bool {
        false
    }

    /// A message was sent: a compacting can no longer be undone.
    fn sent(&self) {}
}

/// A state the design's frames open the composer in (a menu with a query typed, the context
/// card). The live gateway never sets one; the samples do, and whatever it opens answers to the
/// same keys and clicks as when you open it yourself.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Opening {
    /// Nothing is open.
    #[default]
    Nothing,
    /// "/re" typed: the commands and skills.
    Slash,
    /// "/review " completed: the argument hint follows the caret.
    SlashHint,
    /// "/rewnd" typed: nothing matches.
    SlashNoMatch,
    /// A turn runs and "/compact" is typed.
    SlashRunning,
    /// A message with a mention inserted, and "@set" being typed.
    Mention,
    /// "@back" typed: a folder bigger than the room left.
    MentionTooBig,
    /// The context card is open.
    Card,
    /// The read-only call is running.
    Compacting,
    /// Compacting failed: the card's failed line.
    CompactFailed,
    /// The side chat open beside the working turn, with the design's question asked.
    SideChat,
    /// A dictation take listening.
    Dictating,
    /// The mic pressed before the speech model is here: the offer card.
    DictationOffer,
}

/// Everything the composer reads, handed over together.
#[derive(Clone)]
pub struct Composing {
    /// The state to open in.
    pub opening: Opening,
    /// Commands and skills.
    pub commands: Rc<dyn Commands>,
    /// The folder's files.
    pub files: Arc<dyn Files>,
    /// Sessions and agents an @ can point at.
    pub references: Rc<dyn References>,
    /// The context size.
    pub context: Rc<dyn ContextUse>,
    /// Compacting.
    pub compaction: Rc<dyn Compaction>,
    /// The speech engine behind the mic.
    pub speech: Rc<dyn super::dictation::Speech>,
}
