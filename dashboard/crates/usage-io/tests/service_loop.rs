//! The service loop is event-driven (QA F04, F05, F06, F10): a command is answered while a
//! fetch hangs, the history store is pruned on every launch, hidden providers are not
//! fetched, and a hidden window polls at the hidden cadence.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]

use jev_usage_core::alerts::{Alert, AlertMemory};
use jev_usage_core::history::{SeriesData, StoreStats};
use jev_usage_core::ipc::{HourCycle, RefreshTarget, Settings, SettingsPatch};
use jev_usage_core::meter::{MeterId, Reading};
use jev_usage_core::port::{
    Cost, FetchFuture, HistoryStore, Notifier, SettingsStore, SourceDescriptor, SourceError,
    SourceId, StoreError, Trigger, UsageSource,
};
use jev_usage_core::provider::ProviderKey;
use jev_usage_core::time::UnixSeconds;
use jev_usage_io::clock::FakeClock;
use jev_usage_io::probe::{FactsCell, LoginFacts, ScriptedProbe};
use jev_usage_io::service::{self, ServiceDeps, ServiceHandle, SystemJitter};
use jev_usage_io::settings_file::JsonSettingsStore;
use jev_usage_io::store::SqliteStore;
use jev_usage_io::timer::FakeTimer;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

const VISIBLE: Duration = Duration::from_mins(5);
const HIDDEN: Duration = Duration::from_mins(15);

struct Silent;
impl Notifier for Silent {
    fn notify(&self, _alert: &Alert, _hour: HourCycle) {}
}

/// An interval source that counts its fetches; a hanging one never answers.
struct CountingSource {
    provider: ProviderKey,
    fetches: Arc<AtomicU32>,
    hangs: bool,
}

impl UsageSource for CountingSource {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor {
            id: SourceId::CodexAppServer,
            provider: self.provider,
            trigger: Trigger::Interval {
                visible: VISIBLE,
                hidden: HIDDEN,
            },
            cost: Cost::Free,
            timeout: Duration::from_hours(1),
            fresh_for: Duration::from_mins(10),
            needs_login: false,
        }
    }

    fn fetch(&self) -> FetchFuture<'_> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        let hangs = self.hangs;
        Box::pin(async move {
            if hangs {
                std::future::pending::<()>().await;
            }
            Err(SourceError::Unsupported)
        })
    }
}

/// The real store, counting prunes.
struct CountingStore {
    inner: SqliteStore,
    prunes: Arc<AtomicU32>,
}

impl HistoryStore for CountingStore {
    fn record(&self, provider: ProviderKey, reading: &Reading) -> Result<(), StoreError> {
        self.inner.record(provider, reading)
    }
    fn record_all(&self, provider: ProviderKey, readings: &[Reading]) -> Result<u64, StoreError> {
        self.inner.record_all(provider, readings)
    }
    fn series(
        &self,
        provider: ProviderKey,
        meter: &MeterId,
        from: UnixSeconds,
        to: UnixSeconds,
        max_points: u16,
    ) -> Result<SeriesData, StoreError> {
        self.inner.series(provider, meter, from, to, max_points)
    }
    fn load_alerts(&self) -> Result<AlertMemory, StoreError> {
        self.inner.load_alerts()
    }
    fn save_alerts(&self, memory: &AlertMemory) -> Result<(), StoreError> {
        self.inner.save_alerts(memory)
    }
    fn prune(&self, now: UnixSeconds) -> Result<(), StoreError> {
        self.prunes.fetch_add(1, Ordering::SeqCst);
        self.inner.prune(now)
    }
    fn stats(&self) -> Result<StoreStats, StoreError> {
        self.inner.stats()
    }
}

struct Rig {
    handle: ServiceHandle,
    clock: Arc<FakeClock>,
    fetches: Arc<AtomicU32>,
    prunes: Arc<AtomicU32>,
    _dir: tempfile::TempDir,
    _signals: tokio::sync::mpsc::Sender<SourceId>,
}

fn start(hangs: bool, hidden: Vec<ProviderKey>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let clock = FakeClock::at(1_800_000_000_000);
    let fetches = Arc::new(AtomicU32::new(0));
    let prunes = Arc::new(AtomicU32::new(0));
    let settings = JsonSettingsStore::new(dir.path().join("settings.json"));
    let mut initial = Settings::defaults();
    initial.hidden_providers = hidden;
    settings.save(&initial).unwrap();
    let (signals_tx, signals) = tokio::sync::mpsc::channel(8);
    let handle = service::spawn(
        ServiceDeps {
            clock: clock.clone(),
            timer: FakeTimer::new(clock.clone()),
            jitter: Arc::new(SystemJitter),
            sources: vec![Arc::new(CountingSource {
                provider: ProviderKey::Codex,
                fetches: Arc::clone(&fetches),
                hangs,
            })],
            probe: ScriptedProbe::new(vec![LoginFacts::unknown()]),
            facts: FactsCell::new(LoginFacts::unknown()),
            store: Arc::new(CountingStore {
                inner: SqliteStore::open(&dir.path().join("history.db")).unwrap(),
                prunes: Arc::clone(&prunes),
            }),
            settings: Arc::new(settings),
            notifier: Arc::new(Silent),
            signals,
            backfill: None,
        },
        &tokio::runtime::Handle::current(),
    );
    Rig {
        handle,
        clock,
        fetches,
        prunes,
        _dir: dir,
        _signals: signals_tx,
    }
}

async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn eventually(what: &str, check: impl Fn() -> bool) {
    for _ in 0..400 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("never happened: {what}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn commands_are_answered_while_a_fetch_hangs() {
    let rig = start(true, Vec::new());
    eventually("the hanging fetch starts", || {
        rig.fetches.load(Ordering::SeqCst) == 1
    })
    .await;
    let quick = Duration::from_secs(2);
    let patch = SettingsPatch {
        shortcuts: Some(false),
        ..SettingsPatch::default()
    };
    let settings = tokio::time::timeout(quick, rig.handle.update_settings(patch))
        .await
        .expect("update_settings waited behind the fetch")
        .unwrap();
    assert!(!settings.shortcuts);
    let refresh = tokio::time::timeout(
        quick,
        rig.handle.refresh(RefreshTarget::Provider {
            provider: ProviderKey::Codex,
        }),
    )
    .await
    .expect("refresh waited behind the fetch");
    assert_eq!(
        refresh,
        Err(jev_usage_core::ipc::CommandError::Busy),
        "a refresh of a provider being fetched says so"
    );
    tokio::time::timeout(
        quick,
        rig.handle.diagnostics(service::ShellFacts {
            app_version: "t",
            tray_available: false,
        }),
    )
    .await
    .expect("diagnostics waited behind the fetch");
    tokio::time::timeout(quick, rig.handle.shutdown())
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_store_is_pruned_at_every_start_and_then_daily() {
    let rig = start(false, Vec::new());
    eventually("the start-up prune", || rig.prunes.load(Ordering::SeqCst) == 1).await;
    rig.clock.advance(Duration::from_hours(25));
    eventually("the daily prune", || rig.prunes.load(Ordering::SeqCst) == 2).await;
    rig.handle.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hidden_provider_is_not_fetched_until_shown_again() {
    let rig = start(false, vec![ProviderKey::Codex]);
    settle().await;
    rig.clock.advance(HIDDEN * 2);
    settle().await;
    assert_eq!(rig.fetches.load(Ordering::SeqCst), 0);
    let patch = SettingsPatch {
        hidden_providers: Some(Vec::new()),
        ..SettingsPatch::default()
    };
    rig.handle.update_settings(patch).await.unwrap();
    eventually("the fetch once shown", || {
        rig.fetches.load(Ordering::SeqCst) == 1
    })
    .await;
    rig.handle.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hidden_window_polls_at_the_hidden_cadence() {
    let rig = start(false, Vec::new());
    rig.handle.set_visible(false);
    eventually("the first fetch", || rig.fetches.load(Ordering::SeqCst) == 1).await;
    settle().await;
    rig.clock.advance(VISIBLE + Duration::from_secs(1));
    settle().await;
    assert_eq!(
        rig.fetches.load(Ordering::SeqCst),
        1,
        "polled at the visible rate while hidden"
    );
    rig.clock
        .advance(HIDDEN.saturating_sub(VISIBLE) + Duration::from_secs(1));
    eventually("the hidden-rate fetch", || {
        rig.fetches.load(Ordering::SeqCst) == 2
    })
    .await;
    // Shown again: the next fetch comes at the visible cadence from the last attempt.
    rig.handle.set_visible(true);
    settle().await;
    rig.clock.advance(VISIBLE + Duration::from_secs(1));
    eventually("the visible-rate fetch", || {
        rig.fetches.load(Ordering::SeqCst) == 3
    })
    .await;
    rig.handle.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_stored_settings_are_served_from_the_start() {
    let rig = start(false, vec![ProviderKey::Grok]);
    // Read before the loop has had a turn: a restart shows what was saved, not defaults.
    assert_eq!(rig.handle.settings().hidden_providers, vec![ProviderKey::Grok]);
    let patch = SettingsPatch {
        shortcuts: Some(false),
        ..SettingsPatch::default()
    };
    rig.handle.update_settings(patch).await.unwrap();
    // Published even with nobody subscribed.
    let now = rig.handle.settings();
    assert!(!now.shortcuts);
    assert_eq!(now.hidden_providers, vec![ProviderKey::Grok]);
}
