//! How the live app ends: a termination signal (SIGTERM, or Ctrl-C on Windows) quits through the
//! normal path, and quitting stops the chat's running turns (what streamed is kept) and the usage
//! service, which kills the fetches it started, so no subprocess outlives the app.

use std::sync::{Mutex, OnceLock};

use gpui::App;
use jev_chat_io::service::ChatServiceHandle;
use jev_usage_io::diag::{emit, DiagEvent};
use jev_usage_io::service::ServiceHandle;
use jev_usage_io::watch::WatchGuard;

/// What has to be stopped when the app quits.
struct Running {
    runtime: tokio::runtime::Handle,
    usage: ServiceHandle,
    chat: ChatServiceHandle,
    watch: Mutex<Option<WatchGuard>>,
}

/// The live services, set once when they start; a `--sample` run has none.
static RUNNING: OnceLock<Running> = OnceLock::new();

/// Notes the services to stop at quit. Called once, when the live services start.
pub fn arm(runtime: tokio::runtime::Handle, usage: ServiceHandle, chat: ChatServiceHandle, watch: Option<WatchGuard>) {
    let _ = RUNNING.set(Running { runtime, usage, chat, watch: Mutex::new(watch) });
}

/// Stops the chat's turns and the usage service; the usage service's own stop is bounded (2 s).
async fn stop() {
    emit(DiagEvent::Stopping);
    let Some(running) = RUNNING.get() else { return };
    if let Ok(mut watch) = running.watch.lock() {
        watch.take();
    }
    running.chat.cancel_all();
    let usage = running.usage.clone();
    // The service lives on the services' runtime, so it is stopped there.
    let _ = running.runtime.spawn(async move { usage.shutdown().await }).await;
}

/// Makes quitting stop the services, and a termination signal quit.
pub fn follow(cx: &mut App, runtime: &tokio::runtime::Handle) {
    cx.on_app_quit(|_| stop()).detach();
    let (term, mut terminated) = tokio::sync::mpsc::unbounded_channel::<()>();
    runtime.spawn(async move {
        if terminated_by_signal().await {
            let _ = term.send(());
        }
    });
    cx.spawn(async move |cx| {
        if terminated.recv().await.is_some() {
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

/// Waits for SIGTERM (Unix) or Ctrl-C (elsewhere); `false` when the signal can't be listened to.
async fn terminated_by_signal() -> bool {
    #[cfg(unix)]
    {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut term) => term.recv().await.is_some(),
            Err(_) => false,
        }
    }
    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await.is_ok()
    }
}
