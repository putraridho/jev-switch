//! What the Usage page needs from outside: the service's read model and settings, a way to
//! hear that they changed, a way to ask for fresh numbers, a meter's history, and the clock.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use jev_usage_core::ipc::{CommandError, HistoryQuery, HistorySeries, ProviderKey, Settings, Snapshot};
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

/// A history answer: the series, or why there is none.
pub type HistoryAnswer = Pin<Box<dyn Future<Output = Result<HistorySeries, CommandError>> + Send>>;

/// A meter's readings over a range (the detail page's chart).
pub trait UsageHistory {
    /// The series `query` asks for.
    fn history(&self, query: HistoryQuery) -> HistoryAnswer;
}

/// Now and the user's zone.
pub trait Time {
    /// Now.
    fn now(&self) -> UnixMillis;

    /// The user's zone.
    fn local(&self) -> &dyn LocalTime;
}

/// Every port the Usage page uses, handed over together.
pub struct UsagePorts {
    /// The read model.
    pub feed: Box<dyn UsageFeed>,
    /// Refreshing it.
    pub actions: Rc<dyn UsageActions>,
    /// A meter's history.
    pub history: Rc<dyn UsageHistory>,
    /// The clock.
    pub time: Box<dyn Time>,
}
