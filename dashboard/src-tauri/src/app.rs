//! The wiring (DESIGN 8.8): the service, the tray, the signal listener and the window
//! lifecycle.

use crate::{cli, commands, hardening, tray, window};
use jev_usage_core::ipc::Route;
use jev_usage_core::port::SourceId;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Manager;

/// The label of the one window; the capability file grants it and nothing else.
pub const MAIN_WINDOW: &str = "main";
/// The product name: window title, tray tooltip, notifications (DESIGN 1a).
pub const PRODUCT_NAME: &str = "Flashboard";

/// The app's own private folder (settings, history, the chat's choices), created when
/// missing; `None` when there is none to use.
fn app_dir() -> Option<PathBuf> {
    // `dashboard-dev` in a debug build, so a development run never shares the installed
    // app's files (F09). Without a home, the per-user runtime folder, never a shared /tmp
    // path another user could create first (F29).
    let dashboard_dir = jev_usage_io::engine_bridge::dashboard_dir().or_else(|| {
        std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|d| !d.is_empty())
            .map(|d| PathBuf::from(d).join("jev-dashboard"))
    })?;
    if jev_usage_io::fsutil::ensure_private_dir(&dashboard_dir).is_err() {
        jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::StoreFailed {
            error: jev_usage_core::port::StoreError::Unavailable,
        });
        return None;
    }
    Some(dashboard_dir)
}

/// Builds the service dependencies and starts the service; returns the usage signal sender
/// when set up so the chat service can notify usage refresh on completed turns.
fn start_service(
    app: &tauri::AppHandle,
    dashboard_dir: &Path,
) -> Option<tokio::sync::mpsc::Sender<SourceId>> {
    let store_path = dashboard_dir.join("history.db");
    let settings_path = dashboard_dir.join("settings.json");
    let usage_log = jev_usage_io::engine_bridge::usage_log_path();

    let Ok(store) = jev_usage_io::store::SqliteStore::open(&store_path) else {
        jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::StoreFailed {
            error: jev_usage_core::port::StoreError::Unavailable,
        });
        return None;
    };
    let store = Arc::new(store);
    let settings = Arc::new(jev_usage_io::settings_file::JsonSettingsStore::new(
        settings_path,
    ));

    let clock: Arc<dyn jev_usage_core::time::Clock> = Arc::new(jev_usage_io::clock::SystemClock);
    let timer: Arc<dyn jev_usage_io::timer::WallTimer> =
        Arc::new(jev_usage_io::timer::SystemTimer::new());
    let jitter: Arc<dyn jev_usage_io::service::Jitter> =
        Arc::new(jev_usage_io::service::SystemJitter);

    // The usage CLIs run in the app's own private folder, never wherever it was started (F28).
    let workdir = dashboard_dir.to_path_buf();
    let runner = Arc::new(jev_usage_io::proc::ProcRunner::system(workdir));
    let probe: Arc<dyn jev_usage_io::probe::LoginProbe> =
        Arc::new(jev_usage_io::probe::CliProbe::new(Arc::clone(&runner)));
    let facts = jev_usage_io::probe::FactsCell::new(jev_usage_io::probe::LoginFacts::unknown());

    let Ok(http) = jev_usage_io::http::HttpClient::new() else {
        return None;
    };
    let http = Arc::new(http);
    let keys: Arc<dyn Fn() -> jev_usage_io::secrets::KeySources + Send + Sync> =
        Arc::new(jev_usage_io::secrets::KeySources::system);

    let inputs = jev_usage_io::registry::RegistryInputs {
        usage_log: usage_log.clone(),
        facts: Arc::clone(&facts),
        clock: Arc::clone(&clock),
        runner: Arc::clone(&runner),
        http: Arc::clone(&http),
        keys,
    };
    let sources = jev_usage_io::registry::build(&inputs);
    let backfill = jev_usage_io::registry::backfill_job(usage_log.clone(), Arc::clone(&store));

    let notifier: Arc<dyn jev_usage_core::port::Notifier> =
        Arc::new(crate::notifier::DesktopNotifier::new(
            Arc::new(crate::localtime::SystemLocalTime),
            Arc::clone(&clock),
            Arc::new(crate::notifier::NotifyRustSink),
        ));

    let (signal_tx, signal_rx) = tokio::sync::mpsc::channel::<SourceId>(64);
    let chat_signal = signal_tx.clone();

    let deps = jev_usage_io::service::ServiceDeps {
        clock,
        timer,
        jitter,
        sources,
        probe,
        facts,
        store,
        settings,
        notifier,
        signals: signal_rx,
        backfill,
    };

    let runtime_handle = tauri::async_runtime::handle();
    let rt = runtime_handle.inner();
    let handle = jev_usage_io::service::spawn(deps, rt);
    crate::events::forward_snapshots(app.clone(), handle.subscribe());
    app.manage(handle);

    if let Some(log) = usage_log {
        let guard = jev_usage_io::watch::watch_file(
            &log,
            SourceId::ClaudeGatewayLog,
            signal_tx,
            jev_usage_io::watch::WatchOptions::default(),
            rt,
        );
        app.manage(guard);
    }
    Some(chat_signal)
}

/// Starts the chat with the mode, Orchestrate switch and pin saved in the app's folder (in
/// memory only when there is no folder).
fn start_chat_service(
    app: &tauri::AppHandle,
    dashboard_dir: Option<&Path>,
    usage_signal: Option<tokio::sync::mpsc::Sender<SourceId>>,
) {
    let choices: Arc<dyn jev_chat_io::settings::ChoicesStore> = match dashboard_dir {
        Some(dir) => Arc::new(crate::chat_choices::JsonChoicesStore::new(
            dir.join(crate::chat_choices::FILE_NAME),
        )),
        None => Arc::new(jev_chat_io::settings::MemoryChoices::default()),
    };
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let workspace = jev_chat_io::service::default_workspace(std::env::current_dir().ok(), home);
    let runtime_handle = tauri::async_runtime::handle();
    let rt = runtime_handle.inner().clone();
    let handle =
        jev_chat_io::service::ChatServiceHandle::start(workspace, choices, usage_signal, rt);
    crate::events::forward_chat_events(app.clone(), handle.subscribe());
    app.manage(handle);
}

/// SIGTERM (or Ctrl-C on Windows) ends the app through its normal exit, so the service is
/// shut down and any subprocess it started does not outlive it.
fn exit_on_sigterm(handle: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        #[cfg(unix)]
        {
            let Ok(mut term) =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            else {
                return;
            };
            term.recv().await;
            handle.exit(0);
        }
        #[cfg(not(unix))]
        {
            if tokio::signal::ctrl_c().await.is_ok() {
                handle.exit(0);
            }
        }
    });
}

/// Starts the parts that follow the service and the chat: the tray's model and the
/// "waiting for you" watch.
fn follow_state(app: &tauri::AppHandle) {
    let Some(chat) = app.try_state::<jev_chat_io::service::ChatServiceHandle>() else {
        return;
    };
    let waiting = crate::chat_watch::spawn(
        app.clone(),
        chat.subscribe(),
        std::sync::Arc::new(crate::notifier::NotifyRustSink),
    );
    if let Some(svc) = app.try_state::<jev_usage_io::service::ServiceHandle>() {
        tray::follow(
            app.clone(),
            svc.subscribe(),
            svc.subscribe_settings(),
            waiting,
        );
    }
}

/// Runs `--update` or `--check-update` from the terminal and exits without starting the GUI.
fn run_cli_update(install: bool) -> ! {
    use std::io::Write;
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        let _ = std::io::stderr().write_all(b"Flashboard: could not start update runtime\n");
        std::process::exit(1);
    };
    let code = rt.block_on(async {
        let Ok(http) = jev_usage_io::http::HttpClient::new() else {
            let _ = std::io::stderr().write_all(b"Flashboard: could not initialize HTTP client\n");
            return 1;
        };
        let current = env!("CARGO_PKG_VERSION");
        let Ok(release) = jev_usage_io::updater::check_for_update(&http, current).await else {
            let _ = std::io::stderr()
                .write_all(b"Flashboard: could not check GitHub for releases\n");
            return 1;
        };
        let latest = format!(
            "{}.{}.{}",
            release.latest.major, release.latest.minor, release.latest.patch
        );
        if !release.available {
            let msg = format!("Flashboard {current} is up to date.\n");
            let _ = std::io::stdout().write_all(msg.as_bytes());
            return 0;
        }
        if !install {
            let msg = format!(
                "Flashboard {latest} is available (installed: {current}). Run `jev-dashboard --update` to update.\n"
            );
            let _ = std::io::stdout().write_all(msg.as_bytes());
            return 0;
        }
        let msg = format!("Updating Flashboard {current} -> {latest}...\n");
        let _ = std::io::stdout().write_all(msg.as_bytes());
        match jev_usage_io::updater::install_update(&http, &release).await {
            Ok((res, placement)) if res.updated => {
                let done = match placement {
                    Some(jev_usage_io::updater::Placement::Saved(path)) => format!(
                        "Downloaded verified Flashboard {latest} installer to {}\n",
                        path.display()
                    ),
                    _ => format!("Updated Flashboard to {latest}. Restart Flashboard to use it.\n"),
                };
                let _ = std::io::stdout().write_all(done.as_bytes());
                0
            }
            Ok(_) => 0,
            Err(_) => {
                let _ = std::io::stderr()
                    .write_all(b"Flashboard: update failed (download or checksum verification failed)\n");
                1
            }
        }
    });
    std::process::exit(code);
}

/// Checks GitHub once after startup when `auto_update` is enabled and notifies the WebView if a
/// newer `flashboard-v*` release exists.
fn spawn_auto_update_check(handle: tauri::AppHandle) {
    use tauri::Emitter;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
        let enabled = handle
            .try_state::<jev_usage_io::service::ServiceHandle>()
            .is_some_and(|svc| svc.settings().auto_update);
        if !enabled {
            return;
        }
        let Ok(http) = jev_usage_io::http::HttpClient::new() else {
            return;
        };
        if let Ok(release) =
            jev_usage_io::updater::check_for_update(&http, env!("CARGO_PKG_VERSION")).await
        {
            if release.available {
                let _ = handle.emit("update_available", release.to_ipc());
            }
        }
    });
}

/// Runs the app until it exits.
pub fn run() {
    hardening::apply();
    let args = cli::parse(std::env::args().skip(1));
    if args.update || args.check_update {
        run_cli_update(args.update);
    }
    let built = tauri::Builder::default()
        // Registered first: a second process ends here, before anything else is created.
        // Its arguments and working directory are dropped, never stored or logged. A second
        // launch, with `--hidden` or without, brings the running window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show(app);
        }))
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::refresh,
            commands::get_history,
            commands::get_settings,
            commands::update_settings,
            commands::get_diagnostics,
            commands::check_update,
            commands::install_update,
            commands::chat_get_state,
            commands::chat_send,
            commands::chat_cancel,
            commands::chat_set_workspace,
            commands::chat_set_mode,
            commands::chat_set_pin,
            commands::chat_set_orchestrate,
            commands::chat_answer_permission,
            commands::chat_new_session,
            commands::chat_list_dirs,
            commands::chat_attach_data,
            commands::chat_attach_text,
            commands::chat_history,
            commands::chat_open,
            commands::chat_unqueue,
            commands::chat_show,
            commands::chat_mark_session,
            commands::app_quit,
            commands::app_open_url,
            commands::mcp_list,
            commands::mcp_reload,
            commands::mcp_preview,
            commands::mcp_add,
            commands::mcp_remove,
            commands::mcp_login,
            commands::mcp_approve,
            commands::skills_list,
            commands::skills_preview,
            commands::skills_add,
            commands::skills_remove,
            commands::skills_set_enabled,
            commands::skills_search,
            commands::permissions_list,
            commands::permissions_preview,
            commands::permissions_add,
            commands::permissions_remove
        ])
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                window::close_requested(window.app_handle(), &crate::bus::SessionBusTrayHost);
            }
            tauri::WindowEvent::Destroyed => {
                if let Some(svc) = window
                    .app_handle()
                    .try_state::<jev_usage_io::service::ServiceHandle>()
                {
                    svc.set_visible(false);
                }
            }
            _ => {}
        })
        .setup(move |app| {
            let dashboard_dir = app_dir();
            let usage_signal = dashboard_dir
                .as_deref()
                .and_then(|dir| start_service(app.handle(), dir));
            start_chat_service(app.handle(), dashboard_dir.as_deref(), usage_signal);
            if let Some(svc) = app.try_state::<jev_usage_io::service::ServiceHandle>() {
                // A development build never rewrites the installed app's login entry (F09).
                if !cfg!(debug_assertions) {
                    crate::autostart::apply(svc.settings().autostart);
                }
                svc.set_visible(!args.hidden);
            }
            let _ = tray::install(app.handle());
            follow_state(app.handle());
            spawn_auto_update_check(app.handle().clone());
            if !args.hidden {
                window::open(app.handle(), Route::Overview);
            }
            exit_on_sigterm(app.handle().clone());
            jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::Started);
            Ok(())
        })
        .build(tauri::generate_context!());
    let Ok(app) = built else {
        std::process::exit(1);
    };
    app.run(|handle, event| match event {
        // The last window went away (hidden to the tray, then destroyed): keep running. An
        // explicit exit (Quit, SIGTERM) carries a code and goes through.
        tauri::RunEvent::ExitRequested { code: None, api, .. } if tray::installed(handle) => {
            api.prevent_exit();
        }
        tauri::RunEvent::Exit => {
            jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::Stopping);
            if let Some(chat) = handle.try_state::<jev_chat_io::service::ChatServiceHandle>() {
                chat.cancel_all();
            }
            if let Some(svc) = handle.try_state::<jev_usage_io::service::ServiceHandle>() {
                tauri::async_runtime::block_on(svc.shutdown());
            }
        }
        _ => {}
    });
}
