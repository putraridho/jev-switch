//! What the Usage page needs from outside: the service's read model and settings, a way to
//! hear that they changed, a way to ask for fresh numbers, a meter's history, changing a
//! setting, and the clock.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use jev_usage_core::ipc::{CommandError, HistoryQuery, HistorySeries, ProviderKey, Settings, SettingsPatch, Snapshot};
use jev_usage_core::text::LocalTime;
use jev_usage_core::time::UnixMillis;

/// A future that resolves when something changed: `true`, or `false` once nothing more will
/// come.
pub type Changed = Pin<Box<dyn Future<Output = bool> + Send>>;

/// The usage service's read model.
pub trait UsageFeed {
    /// The latest snapshot; `None` until the service has built its first.
    fn snapshot(&self) -> Option<Snapshot>;

    /// The latest snapshot, shared: what a view reads several times a frame. A feed that keeps
    /// its snapshot hands out the same `Arc` until the next change, so a call costs a reference
    /// count instead of a deep copy; the default copies once, through [`UsageFeed::snapshot`].
    fn shared_snapshot(&self) -> Option<Arc<Snapshot>> {
        self.snapshot().map(Arc::new)
    }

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

/// A settings answer: the settings now in force, or why the change was refused.
pub type SettingsAnswer = Pin<Box<dyn Future<Output = Result<Settings, CommandError>> + Send>>;

/// Changing a setting (the first run's Start at login and Continue). On failure nothing
/// changes.
pub trait UsageSettings {
    /// Applies `patch`, saves it, and answers with the new settings.
    fn update(&self, patch: SettingsPatch) -> SettingsAnswer;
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
    /// Changing a setting.
    pub settings: Rc<dyn UsageSettings>,
    /// The clock.
    pub time: Box<dyn Time>,
}
