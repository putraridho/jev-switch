//! The side chat's port: asking a question beside the main chat. The adapter answers from the
//! snapshot of the main chat it is given, may read files and search in the session's folder,
//! and never edits, runs commands or touches the main session.

use std::future::Future;
use std::pin::Pin;

use crate::domain::side_chat::Answer;
use crate::domain::transcript::ClockTime;

/// A side answer on its way: answered, or failed with the reason; never `Waiting`.
pub type SideAnswer = Pin<Box<dyn Future<Output = Answer>>>;

/// Asking on the side.
pub trait AskAside {
    /// The time on your clock, for when a question was asked.
    fn now(&self) -> ClockTime;

    /// Asks `question` about `snapshot` (the main chat as it stands, oldest first) in the
    /// session's `folder`. On failure nothing changes anywhere; the answer says why.
    fn ask(&self, folder: String, snapshot: String, question: String) -> SideAnswer;
}
