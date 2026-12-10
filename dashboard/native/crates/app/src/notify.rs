//! Desktop notifications (DESIGN 9.12, "Tray, close-to-tray and notifications" · 3 and 5).
//! Threshold crossings come from the usage service itself (`jev_usage_io::notifier`, wired
//! in `services`). This module adds the chat's: "Claude is waiting for you", sent once per
//! wait while no window is on screen and both "Notifications" and "Tell me when Chat is
//! waiting for me" are on; clicking it opens Chat. Notifications are delivered on their own
//! threads, never the UI thread.
//!
//! The seam for Chat: whoever knows that a turn waits calls [`set_chat_waiting`] with
//! `jev_chat_core::waiting::waiting_note(&state)`; the tray's "◆ Chat · …" row and the
//! notification follow it. Until the Chat page drives it, [`follow_monitor`] derives the wait
//! from the agents monitor.

use std::sync::Arc;

use flashboard_agents::domain::agent::{AgentState, Ask};
use flashboard_agents::interface::screen::AgentsScreen;
use gpui::{App, Entity, Global};
use jev_chat_core::waiting::WaitingNote;
use jev_usage_core::ipc::Settings;
use jev_usage_io::notifier::OpeningSink;
use tokio::sync::watch;

/// The turn waiting on the person now, if any.
struct ChatWaiting(watch::Sender<Option<WaitingNote>>);

impl Global for ChatWaiting {}

fn sender(cx: &mut App) -> &watch::Sender<Option<WaitingNote>> {
    if !cx.has_global::<ChatWaiting>() {
        cx.set_global(ChatWaiting(watch::channel(None).0));
    }
    &cx.global::<ChatWaiting>().0
}

/// Says which turn waits on the person (`None`: none does). The same wait set twice changes
/// nothing.
pub fn set_chat_waiting(cx: &mut App, note: Option<WaitingNote>) {
    sender(cx).send_if_modified(|current| {
        let changed = *current != note;
        if changed {
            current.clone_from(&note);
        }
        changed
    });
}

/// Follows the chat's wait.
pub fn chat_waiting(cx: &mut App) -> watch::Receiver<Option<WaitingNote>> {
    sender(cx).subscribe()
}

/// Whether `note` gets a desktop notification: a new wait (not the one already announced),
/// no window on screen, and both the master switch and the chat switch on. Pure.
pub fn should_notify(note: &WaitingNote, announced: Option<&str>, window_shown: bool, settings: &Settings) -> bool {
    announced != Some(note.request_id.as_str()) && !window_shown && settings.notifications && settings.notify_chat_waiting
}

/// What the notifier asks of the app.
pub struct ChatNotifier {
    /// Delivers a notification that opens something when clicked.
    pub sink: Arc<dyn OpeningSink>,
    /// The settings now.
    pub settings: Box<dyn Fn(&App) -> Settings>,
    /// Whether a window is on screen.
    pub window_shown: Box<dyn Fn(&App) -> bool>,
    /// Opens Chat (a click on the notification).
    pub open_chat: Box<dyn Fn(&mut App)>,
}

/// Announces each new wait while no window shows it.
pub fn follow(cx: &mut App, notifier: ChatNotifier) {
    let mut waits = chat_waiting(cx);
    let (clicks, mut clicked) = tokio::sync::mpsc::unbounded_channel::<()>();
    let ChatNotifier { sink, settings, window_shown, open_chat } = notifier;
    cx.spawn(async move |cx| {
        while clicked.recv().await.is_some() {
            cx.update(|cx| open_chat(cx));
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let mut announced: Option<String> = None;
        while waits.changed().await.is_ok() {
            let Some(note) = waits.borrow_and_update().clone() else {
                announced = None;
                continue;
            };
            let send = cx.update(|cx| should_notify(&note, announced.as_deref(), window_shown(cx), &settings(cx)));
            if !send {
                continue;
            }
            announced = Some(note.request_id.clone());
            let (sink, clicks) = (Arc::clone(&sink), clicks.clone());
            std::thread::spawn(move || {
                let open = Box::new(move || {
                    let _ = clicks.send(());
                });
                if !sink.deliver_opening(&note.headline, &note.detail, open) {
                    jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::NotifyFailed);
                }
            });
        }
    })
    .detach();
}

/// The words for an agent waiting on the person, in the chat's form: "Claude is waiting for
/// you", "Release as 1.41.0? Open Flashboard to answer.".
pub fn monitor_note(provider: &str, ask: &str, id: u32) -> WaitingNote {
    let ask = ask.trim().trim_end_matches('?');
    WaitingNote {
        headline: format!("{provider} is waiting for you"),
        detail: format!("{ask}? Open Flashboard to answer."),
        request_id: format!("agent-{id}"),
    }
}

/// The first agent waiting on the person, as a note.
fn first_waiting(agents: &AgentsScreen) -> Option<WaitingNote> {
    agents.monitor.rail().into_iter().find_map(|agent| match &agent.state {
        AgentState::WaitingForYou(ask) => {
            let words = match ask {
                Ask::Question(q) => q.short.clone(),
                Ask::Approval(a) => format!("Run {}", a.short),
            };
            Some(monitor_note(&agent.provider, &words, agent.id.0))
        }
        _ => None,
    })
}

/// Keeps the chat's wait in step with the agents monitor (until Chat drives it itself).
pub fn follow_monitor(cx: &mut App, agents: &Entity<AgentsScreen>) {
    let note = first_waiting(agents.read(cx));
    set_chat_waiting(cx, note);
    cx.observe(agents, |agents, cx| {
        let note = first_waiting(agents.read(cx));
        set_chat_waiting(cx, note);
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: &str) -> WaitingNote {
        WaitingNote { headline: "Claude is waiting for you".into(), detail: "Run x? Open Flashboard to answer.".into(), request_id: id.into() }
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

    #[test]
    fn an_agents_ask_reads_like_the_chats() {
        let n = monitor_note("Codex", "release as 1.41.0?", 3);
        assert_eq!(n.headline, "Codex is waiting for you");
        assert_eq!(n.detail, "release as 1.41.0? Open Flashboard to answer.");
        assert_eq!(n.tray_label(), "Chat · Codex is waiting for you");
        assert_eq!(n.request_id, "agent-3");
    }
}
