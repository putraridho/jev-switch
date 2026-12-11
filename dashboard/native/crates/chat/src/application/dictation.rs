//! Dictation's port: the speech engine. The adapter captures the microphone and turns speech
//! into text on this computer; the composer drives a take and reads what was heard. Tests and
//! the design frames use a scripted engine; a build with no engine says [`Availability::Off`]
//! and the mic is not drawn.

use std::future::Future;
use std::pin::Pin;

use crate::domain::dictation::{Availability, Heard};

/// The speech model being fetched: done, or why not.
pub type Fetch = Pin<Box<dyn Future<Output = Result<(), String>>>>;

/// A take the engine is listening to.
pub trait Listening {
    /// What was heard since the last call, oldest first. Cheap: the composer calls it about
    /// twenty times a second while a window is on screen.
    fn heard(&mut self) -> Vec<Heard>;

    /// Stops listening; the last words settle and [`Heard::Done`] follows.
    fn stop(&mut self);

    /// Throws the take away: nothing more is heard.
    fn cancel(&mut self);
}

/// The speech engine.
pub trait Speech {
    /// Whether a take can start now.
    fn availability(&self) -> Availability;

    /// Fetches the speech model, after you agreed; nothing is fetched otherwise.
    fn fetch(&self) -> Fetch;

    /// How much of the model has arrived, in megabytes (got, total), while it is fetched.
    fn fetching(&self) -> Option<(u32, u32)> {
        None
    }

    /// Starts a take; `Err` says why it could not (nothing is listening then).
    fn start(&self) -> Result<Box<dyn Listening>, String>;
}
