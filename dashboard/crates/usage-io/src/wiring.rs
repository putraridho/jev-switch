//! Starting the usage service with the real adapters (DESIGN 8.8): the app folder, the
//! history store, the settings file, the sources, the gateway-log watch. Every Flashboard
//! shell (the Tauri app, the native app) starts it through here, so the wiring lives once.

use crate::{clock, diag, engine_bridge, fsutil, http, probe, proc, registry, secrets, service};
use crate::{settings_file, store, timer, watch};
use jev_usage_core::port::{Notifier, SourceId, StoreError};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The app's own private folder (settings, history, the chat's choices), created when
/// missing; `None` when there is none to use.
pub fn app_dir() -> Option<PathBuf> {
    // `dashboard-dev` in a debug build, so a development run never shares the installed
    // app's files (F09). Without a home, the per-user runtime folder, never a shared /tmp
    // path another user could create first (F29).
    let dashboard_dir = engine_bridge::dashboard_dir().or_else(|| {
        std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|d| !d.is_empty())
            .map(|d| PathBuf::from(d).join("jev-dashboard"))
    })?;
    if fsutil::ensure_private_dir(&dashboard_dir).is_err() {
        diag::emit(diag::DiagEvent::StoreFailed {
            error: StoreError::Unavailable,
        });
        return None;
    }
    Some(dashboard_dir)
}

/// A running usage service and what keeps it fed.
pub struct Started {
    /// The service.
    pub handle: service::ServiceHandle,
    /// Tells the service a source has news (the chat sends one after each turn).
    pub signal: tokio::sync::mpsc::Sender<SourceId>,
    /// The gateway-log watch, when there is a log; dropping it stops the watch.
    pub watch: Option<watch::WatchGuard>,
}

/// Starts the service on `rt`, its files in `dashboard_dir`, alerts going to `notifier`.
/// `None` when the history store or the HTTP client cannot be opened.
pub fn start(
    dashboard_dir: &Path,
    notifier: Arc<dyn Notifier>,
    rt: &tokio::runtime::Handle,
) -> Option<Started> {
    let usage_log = engine_bridge::usage_log_path();
    let Ok(store) = store::SqliteStore::open(&dashboard_dir.join("history.db")) else {
        diag::emit(diag::DiagEvent::StoreFailed {
            error: StoreError::Unavailable,
        });
        return None;
    };
    let store = Arc::new(store);
    let settings = Arc::new(settings_file::JsonSettingsStore::new(
        dashboard_dir.join("settings.json"),
    ));
    let clock: Arc<dyn jev_usage_core::time::Clock> = Arc::new(clock::SystemClock);
    let timer: Arc<dyn timer::WallTimer> = Arc::new(timer::SystemTimer::new());
    let jitter: Arc<dyn service::Jitter> = Arc::new(service::SystemJitter);

    // The usage CLIs run in the app's own private folder, never wherever it was started (F28).
    let runner = Arc::new(proc::ProcRunner::system(dashboard_dir.to_path_buf()));
    let probe: Arc<dyn probe::LoginProbe> = Arc::new(probe::CliProbe::new(Arc::clone(&runner)));
    let facts = probe::FactsCell::new(probe::LoginFacts::unknown());
    let http = Arc::new(http::HttpClient::new().ok()?);
    let keys: Arc<dyn Fn() -> secrets::KeySources + Send + Sync> =
        Arc::new(secrets::KeySources::system);

    let inputs = registry::RegistryInputs {
        usage_log: usage_log.clone(),
        facts: Arc::clone(&facts),
        clock: Arc::clone(&clock),
        runner,
        http,
        keys,
    };
    let sources = registry::build(&inputs);
    let backfill = registry::backfill_job(usage_log.clone(), Arc::clone(&store));
    let (signal, signals) = tokio::sync::mpsc::channel::<SourceId>(64);
    let deps = service::ServiceDeps {
        clock,
        timer,
        jitter,
        sources,
        probe,
        facts,
        store,
        settings,
        notifier,
        signals,
        backfill,
    };
    let handle = service::spawn(deps, rt);
    let watch = usage_log.map(|log| {
        watch::watch_file(
            &log,
            SourceId::ClaudeGatewayLog,
            signal.clone(),
            watch::WatchOptions::default(),
            rt,
        )
    });
    Some(Started { handle, signal, watch })
}
