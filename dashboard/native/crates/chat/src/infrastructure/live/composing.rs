//! The composer's ports over the live service: the folder's skills and commands, the sessions an
//! @ can point at, and the last turn's reported context size. The service reports a turn's
//! tokens but no window, so the live meter says "?" and the card says what it does know;
//! nothing here guesses a window, and nothing can compact (the service has no way to).

use std::rc::Rc;
use std::sync::Arc;

use super::LiveChat;
use crate::application::composing::{CompactAnswer, Compaction, Composing, ContextUse, Opening};
use crate::domain::context::{Card, CompactError, Reading};
use crate::infrastructure::composing::{DiskFiles, SessionReferences, SkillCommands};

/// Every composer port over `chat`.
pub fn of(chat: &LiveChat) -> Composing {
    let context = Rc::new(LiveContext { chat: chat.clone() });
    Composing {
        opening: Opening::Nothing,
        commands: Rc::new(SkillCommands::new(Rc::new(chat.clone()))),
        files: Arc::new(DiskFiles),
        references: Rc::new(SessionReferences::new(Rc::new(chat.clone()))),
        context: context.clone(),
        compaction: Rc::new(NoCompaction),
        // No speech engine yet: the mic is not drawn.
        speech: Rc::new(crate::infrastructure::speech::NoSpeech),
    }
}

/// The last turn's size, read from the newest snapshot without marking it seen.
struct LiveContext {
    chat: LiveChat,
}

impl LiveContext {
    fn used(&self) -> Option<u64> {
        self.chat.seen.borrow().borrow().context
    }
}

impl ContextUse for LiveContext {
    fn reading(&self) -> Option<Reading> {
        Some(Reading { used: self.used(), window: None })
    }

    fn card(&self) -> Option<Card> {
        let reading = self.reading()?;
        Some(Card { model: "".into(), provider: "".into(), reading, parts: Vec::new(), fits: Vec::new(), cache: None, after: None, cost: None, auto: None })
    }
}

/// The service cannot compact: asking says so and changes nothing.
struct NoCompaction;

impl Compaction for NoCompaction {
    fn compact(&self, _: &str) -> CompactAnswer {
        Box::pin(async { Err(CompactError::Unavailable) })
    }

    fn undo(&self) -> bool {
        false
    }
}
