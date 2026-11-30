//! "Waiting for you": while a chat turn waits on an approval, the tray shows "Chat · …
//! waiting" and, with the window hidden, a desktop notification says so once (setting "Tell
//! me when Chat is waiting for me"). Clicking either opens Chat.

use crate::app::MAIN_WINDOW;
use crate::notifier::OpeningSink;
use jev_chat_core::ipc::ChatEvent;
use jev_chat_core::waiting::{waiting_note, WaitingNote};
use jev_chat_io::service::ChatServiceHandle;
use jev_usage_core::ipc::{Route, Settings};
use jev_usage_io::service::ServiceHandle;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::{broadcast, watch};

/// Whether `note` gets a desktop notification: a new wait (not the one already announced),
/// the window not on screen, and both the master switch and the chat switch on. Pure.
pub fn should_notify(
    note: &WaitingNote,
    announced: Option<&str>,
    window_visible: bool,
    settings: &Settings,
) -> bool {
    announced != Some(note.request_id.as_str())
        && !window_visible
        && settings.notifications
        && settings.notify_chat_waiting
}

/// Follows the chat and returns the tray label of the current wait (`None` when nothing
/// waits) as a watch the tray reads.
pub fn spawn<R: Runtime>(
    app: AppHandle<R>,
    mut events: broadcast::Receiver<ChatEvent>,
    sink: Arc<dyn OpeningSink>,
) -> watch::Receiver<Option<String>> {
    let (tx, rx) = watch::channel(None);
    tauri::async_runtime::spawn(async move {
        let mut announced: Option<String> = None;
        loop {
            match events.recv().await {
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => return,
            }
            let Some(chat) = app.try_state::<ChatServiceHandle>() else {
                continue;
            };
            let note = waiting_note(&chat.state());
            let label = note.as_ref().map(WaitingNote::tray_label);
            tx.send_if_modified(|current| {
                let changed = *current != label;
                current.clone_from(&label);
                changed
            });
            let Some(note) = note else {
                announced = None;
                continue;
            };
            let visible = app
                .get_webview_window(MAIN_WINDOW)
                .is_some_and(|w| w.is_visible().unwrap_or(false));
            let Some(settings) = app.try_state::<ServiceHandle>().map(|s| s.settings()) else {
                continue;
            };
            if should_notify(&note, announced.as_deref(), visible, &settings) {
                announced = Some(note.request_id.clone());
                let (sink, opener) = (Arc::clone(&sink), app.clone());
                std::thread::spawn(move || {
                    let open = Box::new(move || crate::window::open(&opener, Route::Chat));
                    if !sink.deliver_opening(&note.headline, &note.detail, open) {
                        jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::NotifyFailed);
                    }
                });
            }
        }
    });
    rx
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;

    fn note(id: &str) -> WaitingNote {
        WaitingNote {
            headline: "Claude is waiting for you".into(),
            detail: "Run x? Open Flashboard to answer.".into(),
            request_id: id.into(),
        }
    }

    #[test]
    fn a_new_wait_is_announced_once_and_only_while_hidden() {
        let on = Settings::defaults();
        assert!(should_notify(&note("a"), None, false, &on));
        assert!(!should_notify(&note("a"), Some("a"), false, &on), "once per wait");
        assert!(should_notify(&note("b"), Some("a"), false, &on), "the next wait");
        assert!(!should_notify(&note("a"), None, true, &on), "the window shows it");
        let mut off = Settings::defaults();
        off.notify_chat_waiting = false;
        assert!(!should_notify(&note("a"), None, false, &off));
        let mut muted = Settings::defaults();
        muted.notifications = false;
        assert!(!should_notify(&note("a"), None, false, &muted), "the master switch wins");
    }
}
