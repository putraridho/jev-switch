//! The live usage service (`jev_usage_io`), behind the page's ports. The service runs on a
//! tokio runtime the app owns; its watch channels work from any executor, so GPUI awaits them
//! directly.

use jev_usage_core::ipc::{HistoryQuery, ProviderKey, RefreshTarget, Settings, SettingsPatch, Snapshot};
use jev_usage_core::text::LocalTime;
use jev_usage_core::time::UnixMillis;
use jev_usage_io::localtime::SystemLocalTime;
use jev_usage_io::service::ServiceHandle;

use crate::application::ports::{
    Changed, HistoryAnswer, SettingsAnswer, Time, UsageActions, UsageFeed, UsageHistory, UsageSettings,
};

/// The running service.
#[derive(Clone)]
pub struct LiveUsage {
    handle: ServiceHandle,
    runtime: tokio::runtime::Handle,
}

impl LiveUsage {
    /// Wraps a started service; `runtime` is the one it runs on, for the refresh calls.
    pub fn new(handle: ServiceHandle, runtime: tokio::runtime::Handle) -> Self {
        Self { handle, runtime }
    }

    fn refresh(&self, target: RefreshTarget) {
        let handle = self.handle.clone();
        // A refresh only queues the fetches; the new snapshot arrives through `changed`.
        self.runtime.spawn(async move { handle.refresh(target).await });
    }
}

impl UsageFeed for LiveUsage {
    fn snapshot(&self) -> Option<Snapshot> {
        // The service starts with a placeholder (no providers, built at time zero) until its
        // first pass; that is "loading", not "every provider is hidden".
        Some(self.handle.snapshot()).filter(|snapshot| snapshot.generated_at > 0)
    }

    fn settings(&self) -> Settings {
        self.handle.settings()
    }

    fn changed(&self) -> Changed {
        let mut snapshots = self.handle.subscribe();
        let mut settings = self.handle.subscribe_settings();
        Box::pin(async move {
            tokio::select! {
                changed = snapshots.changed() => changed.is_ok(),
                changed = settings.changed() => changed.is_ok(),
            }
        })
    }
}

impl UsageActions for LiveUsage {
    fn refresh_all(&self) {
        self.refresh(RefreshTarget::All);
    }

    fn retry(&self, provider: ProviderKey) {
        self.refresh(RefreshTarget::Provider { provider });
    }
}

impl UsageHistory for LiveUsage {
    fn history(&self, query: HistoryQuery) -> HistoryAnswer {
        let handle = self.handle.clone();
        // The service answers on its own task; the channels it uses work from any executor.
        Box::pin(async move { handle.history(query).await })
    }
}

impl UsageSettings for LiveUsage {
    fn update(&self, patch: SettingsPatch) -> SettingsAnswer {
        let handle = self.handle.clone();
        let autostart = patch.autostart.is_some();
        Box::pin(async move {
            let settings = handle.update_settings(patch).await?;
            // The entry outside the state folder follows the saved setting.
            if autostart {
                jev_usage_io::autostart::apply(settings.autostart);
            }
            Ok(settings)
        })
    }
}

/// The system clock and zone.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemTime;

impl Time for SystemTime {
    fn now(&self) -> UnixMillis {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        UnixMillis(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
    }

    fn local(&self) -> &dyn LocalTime {
        &SystemLocalTime
    }
}
