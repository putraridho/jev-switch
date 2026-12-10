//! The live usage service (`jev_usage_io`), behind the page's ports. The service runs on a
//! tokio runtime the app owns; its watch channels work from any executor, so GPUI awaits them
//! directly. Everything that waits on the disk or a process (a refresh, a history query, a
//! settings save, the autostart entry) runs on that runtime, never on the UI thread: the UI
//! only reads the newest snapshot, kept as one shared copy until the next one arrives.

use std::cell::RefCell;
use std::sync::Arc;

use jev_usage_core::ipc::{CommandError, HistoryQuery, ProviderKey, RefreshTarget, Settings, SettingsPatch, Snapshot};
use jev_usage_core::text::LocalTime;
use jev_usage_core::time::UnixMillis;
use jev_usage_io::localtime::SystemLocalTime;
use jev_usage_io::service::ServiceHandle;
use tokio::sync::watch;

use crate::application::ports::{
    Changed, HistoryAnswer, SettingsAnswer, Time, UsageActions, UsageFeed, UsageHistory, UsageSettings,
};

/// The running service.
pub struct LiveUsage {
    handle: ServiceHandle,
    runtime: tokio::runtime::Handle,
    kept: RefCell<Kept>,
}

/// The newest snapshot as one shared copy, made when the service publishes it and handed out
/// until the next: a view reads the snapshot many times a frame, and a deep copy each time
/// costs more than the frame's own work on it.
struct Kept {
    /// Says whether the service published since the copy was made.
    seen: watch::Receiver<Snapshot>,
    shared: Option<Arc<Snapshot>>,
}

impl Kept {
    fn new(seen: watch::Receiver<Snapshot>) -> RefCell<Self> {
        RefCell::new(Self { seen, shared: None })
    }

    /// The copy, made again only when the service has published since.
    fn get(&mut self) -> Arc<Snapshot> {
        // A closed channel keeps its last snapshot: the copy stays good.
        let published = self.seen.has_changed().unwrap_or(false);
        match &self.shared {
            Some(shared) if !published => Arc::clone(shared),
            _ => Arc::clone(self.shared.insert(Arc::new(self.seen.borrow_and_update().clone()))),
        }
    }
}

impl Clone for LiveUsage {
    /// Another handle on the same service, with a copy of its own.
    fn clone(&self) -> Self {
        Self { handle: self.handle.clone(), runtime: self.runtime.clone(), kept: Kept::new(self.handle.subscribe()) }
    }
}

impl LiveUsage {
    /// Wraps a started service; `runtime` is the one it runs on, for the refresh calls.
    pub fn new(handle: ServiceHandle, runtime: tokio::runtime::Handle) -> Self {
        let kept = Kept::new(handle.subscribe());
        Self { handle, runtime, kept }
    }

    fn refresh(&self, target: RefreshTarget) {
        let handle = self.handle.clone();
        // A refresh only queues the fetches; the new snapshot arrives through `changed`.
        self.runtime.spawn(async move { handle.refresh(target).await });
    }
}

impl UsageFeed for LiveUsage {
    fn snapshot(&self) -> Option<Snapshot> {
        self.shared_snapshot().map(|snapshot| Snapshot::clone(&snapshot))
    }

    fn shared_snapshot(&self) -> Option<Arc<Snapshot>> {
        // The service starts with a placeholder (no providers, built at time zero) until its
        // first pass; that is "loading", not "every provider is hidden".
        Some(self.kept.borrow_mut().get()).filter(|snapshot| snapshot.generated_at > 0)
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
        // The query and the store's read run on the service's runtime; the page awaits only
        // the answer.
        let answer = self.runtime.spawn(async move { handle.history(query).await });
        Box::pin(async move { answer.await.unwrap_or(Err(CommandError::Internal)) })
    }
}

impl UsageSettings for LiveUsage {
    fn update(&self, patch: SettingsPatch) -> SettingsAnswer {
        let handle = self.handle.clone();
        let autostart = patch.autostart.is_some();
        let saved = self.runtime.spawn(async move {
            let settings = handle.update_settings(patch).await?;
            // The entry outside the state folder follows the saved setting: a file write (a
            // process on some systems), so on a blocking thread.
            if autostart {
                let enabled = settings.autostart;
                let _ = tokio::task::spawn_blocking(move || jev_usage_io::autostart::apply(enabled)).await;
            }
            Ok(settings)
        });
        Box::pin(async move { saved.await.unwrap_or(Err(CommandError::Internal)) })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(at: u64) -> Snapshot {
        Snapshot { generated_at: at, providers: Vec::new(), headline: None }
    }

    #[test]
    fn the_copy_is_shared_until_the_service_publishes_again() {
        let (publish, seen) = watch::channel(snapshot(1));
        let kept = Kept::new(seen);
        let first = kept.borrow_mut().get();
        let again = kept.borrow_mut().get();
        assert!(Arc::ptr_eq(&first, &again));
        publish.send_replace(snapshot(2));
        let fresh = kept.borrow_mut().get();
        assert!(!Arc::ptr_eq(&first, &fresh));
        assert_eq!(fresh.generated_at, 2);
        assert!(Arc::ptr_eq(&fresh, &kept.borrow_mut().get()));
    }

    #[test]
    fn a_closed_service_keeps_its_last_snapshot() {
        let (publish, seen) = watch::channel(snapshot(1));
        let kept = Kept::new(seen);
        let first = kept.borrow_mut().get();
        drop(publish);
        let after = kept.borrow_mut().get();
        assert!(Arc::ptr_eq(&first, &after));
        assert_eq!(after.generated_at, 1);
    }
}
