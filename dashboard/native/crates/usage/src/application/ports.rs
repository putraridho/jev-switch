//! What the Usage page needs from outside: the service's read model and settings, a way to
//! hear that they changed, a way to ask for fresh numbers, and the clock.

use std::future::Future;
use std::pin::Pin;

use jev_usage_core::ipc::{ProviderKey, Settings, Snapshot};
use jev_usage_core::text::LocalTime;
use jev_usage_core::time::UnixMillis;

/// A future that resolves when something changed: `true`, or `false` once nothing more will
/// come.
pub type Changed = Pin<Box<dyn Future<Output = bool> + Send>>;

/// The usage service's read model.
pub trait UsageFeed {
    /// The latest snapshot; `None` until the service has built its first.
    fn snapshot(&self) -> Option<Snapshot>;

    /// The thresholds, clock and hidden providers the page reads.
    fn settings(&self) -> Settings;

    /// Resolves at the next change of the snapshot or the settings.
    fn changed(&self) -> Changed;
}

/// Asking for fresh numbers.
pub trait UsageActions {
    /// Refreshes every provider's free sources (the header's refresh button).
    fn refresh_all(&self);

    /// Refreshes one provider (its Retry button).
    fn retry(&self, provider: ProviderKey);
}

/// Now and the user's zone.
pub trait Time {
    /// Now.
    fn now(&self) -> UnixMillis;

    /// The user's zone.
    fn local(&self) -> &dyn LocalTime;
}
