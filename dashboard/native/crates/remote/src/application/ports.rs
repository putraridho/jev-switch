//! What phone answers need from outside: where the paired phones are kept, randomness, the
//! clock, and the agents monitor (which lives on the app's UI thread).

use std::future::Future;
use std::pin::Pin;

use crate::domain::answer::{Outcome, PhoneAnswer};
use crate::domain::phones::Phone;
use crate::domain::view::PhoneView;

/// Where the paired phones are kept between runs (only their names and token hashes).
pub trait PhoneStore: Send + Sync {
    /// The phones kept; none when there is no file or it can't be read.
    fn load(&self) -> Vec<Phone>;
    /// Keeps `phones`, replacing what was kept.
    fn save(&self, phones: &[Phone]) -> std::io::Result<()>;
}

/// The operating system's random source.
pub trait Random: Send + Sync {
    /// Fills `bytes`; false when the source failed (nothing may be made from them then).
    fn fill(&self, bytes: &mut [u8]) -> bool;
}

/// Wall-clock time.
pub trait Clock: Send + Sync {
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
}

/// Something to wait for.
pub type Later<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// The agents monitor, as the phone page sees it.
pub trait Desk: Send + Sync {
    /// The view now, and a number that moves whenever it changes.
    fn look(&self) -> (u64, PhoneView);
    /// Resolves once the number has moved past `seen` (at once when it already has).
    fn changed(&self, seen: u64) -> Later<()>;
    /// Sends `answer` through the monitor's control, and says what became of it.
    fn answer(&self, answer: PhoneAnswer) -> Later<Outcome>;
}
