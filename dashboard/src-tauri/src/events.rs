//! The events, Rust to UI only (DESIGN 7.3).

use crate::app::MAIN_WINDOW;
use jev_chat_core::ipc::ChatEvent;
use jev_chat_io::service::ChatServiceHandle;
use jev_usage_core::ipc::Snapshot;
use jev_usage_io::service::ServiceHandle;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::sync::{broadcast, watch};

/// The event that carries a changed `Snapshot`.
pub const EVENT_SNAPSHOT: &str = "snapshot";
/// The event that carries a `Route` from the tray menu or a notification.
pub const EVENT_NAVIGATE: &str = "navigate";
/// The event that carries live coding-agent chat updates.
pub const EVENT_CHAT: &str = "chat_event";
/// Quit was asked while a chat turn runs: the UI shows the "Quit Flashboard?" confirmation
/// and calls `app_quit` on "Stop and quit". No payload.
pub const EVENT_QUIT_REQUESTED: &str = "quit_requested";

/// Emits every changed snapshot to the `main` window while it is visible (a hidden one gets
/// the latest on show: [`resync`]).
pub fn forward_snapshots<R: Runtime>(app: AppHandle<R>, mut rx: watch::Receiver<Snapshot>) {
    tauri::async_runtime::spawn(async move {
        loop {
            if rx.changed().await.is_err() {
                return;
            }
            let snapshot = rx.borrow().clone();
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                if window.is_visible().unwrap_or(false) {
                    let _ = window.emit(EVENT_SNAPSHOT, snapshot);
                }
            }
        }
    });
}

/// Emits live coding-agent chat events to the `main` window whenever it exists, hidden or
/// not, so no delta or approval prompt is lost while it sits in the tray (F14). When the
/// channel overflowed, the full state goes instead.
pub fn forward_chat_events<R: Runtime>(app: AppHandle<R>, mut rx: broadcast::Receiver<ChatEvent>) {
    tauri::async_runtime::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                        let _ = window.emit(EVENT_CHAT, event);
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => emit_chat_state(&app),
                Err(broadcast::error::RecvError::Closed) => return,
            }
        }
    });
}

fn emit_chat_state<R: Runtime>(app: &AppHandle<R>) {
    let (Some(window), Some(chat)) = (
        app.get_webview_window(MAIN_WINDOW),
        app.try_state::<ChatServiceHandle>(),
    ) else {
        return;
    };
    let _ = window.emit(
        EVENT_CHAT,
        ChatEvent::State {
            state: Box::new(chat.state()),
        },
    );
}

/// The window was shown: it gets the latest snapshot and the full chat state, whatever it
/// missed while hidden.
pub fn resync<R: Runtime>(app: &AppHandle<R>) {
    if let (Some(window), Some(svc)) = (
        app.get_webview_window(MAIN_WINDOW),
        app.try_state::<ServiceHandle>(),
    ) {
        let _ = window.emit(EVENT_SNAPSHOT, svc.snapshot());
    }
    emit_chat_state(app);
}
