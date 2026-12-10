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

use std::collections::HashSet;
use std::sync::Arc;

use flashboard_agents::domain::agent::{Agent, AgentState, Ask};
use flashboard_agents::interface::screen::AgentsScreen;
use gpui::{App, Entity, Global};
use jev_chat_core::waiting::WaitingNote;
use jev_usage_core::ipc::Settings;
use jev_usage_io::notifier::OpeningSink;
use tokio::sync::watch;

use crate::tray::badge::Badge;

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

/// How many agents wait on the person: the number on the dock or taskbar icon.
pub fn waiting_count(agents: &[&Agent]) -> u32 {
    u32::try_from(agents.iter().filter(|agent| agent.state.is_waiting()).count()).unwrap_or(u32::MAX)
}

/// Which agents were running a step at the last look, to tell when one stops.
#[derive(Debug, Default)]
pub struct Finishes {
    working: HashSet<u32>,
}

impl Finishes {
    /// Looks at the agents now and returns a note for each that was working at the last look
    /// and has stopped since ("Codex finished"). An agent seen for the first time stopped is
    /// not news.
    pub fn look(&mut self, agents: &[&Agent]) -> Vec<WaitingNote> {
        let mut notes = Vec::new();
        for agent in agents {
            match &agent.state {
                AgentState::Working => {
                    self.working.insert(agent.id.0);
                }
                AgentState::Stopped { reason } if self.working.remove(&agent.id.0) => notes.push(finished_note(agent, reason)),
                AgentState::Stopped { .. } => {}
                AgentState::WaitingForYou(_) => {
                    self.working.remove(&agent.id.0);
                }
            }
        }
        self.working.retain(|id| agents.iter().any(|agent| agent.id.0 == *id));
        notes
    }
}

/// The words for an agent that stopped: "Codex finished", with what it worked on.
pub fn finished_note(agent: &Agent, reason: &str) -> WaitingNote {
    let reason = reason.trim();
    let detail = if reason.is_empty() { format!("{}. Open Flashboard to see it.", agent.title) } else { format!("{} \u{b7} {reason}. Open Flashboard to see it.", agent.title) };
    WaitingNote { headline: format!("{} finished", agent.provider), detail, request_id: format!("agent-{}-finished", agent.id.0) }
}

/// Whether a finish gets a desktop notification: no window on screen and the master switch on.
pub fn should_notify_finish(window_shown: bool, settings: &Settings) -> bool {
    !window_shown && settings.notifications
}

/// What following the agents needs from the app.
pub struct AgentAlerts {
    /// Delivers a notification that opens something when clicked.
    pub sink: Arc<dyn OpeningSink>,
    /// The badge on the dock or taskbar icon.
    pub badge: Arc<dyn Badge>,
    /// The settings now.
    pub settings: Box<dyn Fn(&App) -> Settings>,
    /// Whether a window is on screen.
    pub window_shown: Box<dyn Fn(&App) -> bool>,
    /// Opens the agents monitor (a click on the notification).
    pub open_agents: Box<dyn Fn(&mut App)>,
}

/// Keeps the badge at the waiting count and says when an agent finishes while no window shows.
pub fn follow_agents(cx: &mut App, agents: &Entity<AgentsScreen>, alerts: AgentAlerts) {
    let AgentAlerts { sink, badge, settings, window_shown, open_agents } = alerts;
    let (clicks, mut clicked) = tokio::sync::mpsc::unbounded_channel::<()>();
    cx.spawn(async move |cx| {
        while clicked.recv().await.is_some() {
            cx.update(|cx| open_agents(cx));
        }
    })
    .detach();
    let mut finishes = Finishes::default();
    let mut shown = None;
    let mut look = move |agents: &Entity<AgentsScreen>, cx: &mut App| {
        let rail = agents.read(cx).monitor.rail();
        let count = waiting_count(&rail);
        let notes = finishes.look(&rail);
        if shown != Some(count) {
            shown = Some(count);
            badge.set(count);
        }
        if notes.is_empty() || !should_notify_finish(window_shown(cx), &settings(cx)) {
            return;
        }
        for note in notes {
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
    };
    look(agents, cx);
    cx.observe(agents, move |agents, cx| look(&agents, cx)).detach();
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

    fn agent(id: u32, state: AgentState) -> Agent {
        Agent {
            id: flashboard_agents::domain::agent::AgentId(id),
            title: "Dark-mode toggle".into(),
            provider: "Codex".into(),
            model: String::new(),
            repo: String::new(),
            origin: flashboard_agents::domain::agent::Origin::Desktop,
            here: false,
            state,
            elapsed_secs: 0,
            waiting_secs: 0,
            step_count: 0,
            recent: Vec::new(),
            summary: String::new(),
            turn: Vec::new(),
        }
    }

    #[test]
    fn the_badge_counts_agents_waiting_on_you() {
        let ask = Ask::Question(flashboard_agents::domain::agent::Question { text: "Release?".into(), choices: Vec::new(), short: "Release?".into(), note: String::new() });
        let (a, b, c) = (agent(1, AgentState::Working), agent(2, AgentState::WaitingForYou(ask.clone())), agent(3, AgentState::WaitingForYou(ask)));
        assert_eq!(waiting_count(&[&a, &b, &c]), 2);
        assert_eq!(waiting_count(&[]), 0);
    }

    #[test]
    fn an_agent_that_stops_after_working_is_news_once() {
        let mut finishes = Finishes::default();
        let stopped = |id| agent(id, AgentState::Stopped { reason: "done".into() });
        assert!(finishes.look(&[&stopped(1)]).is_empty(), "never seen working");
        assert!(finishes.look(&[&agent(1, AgentState::Working)]).is_empty());
        let notes = finishes.look(&[&stopped(1)]);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].headline, "Codex finished");
        assert_eq!(notes[0].detail, "Dark-mode toggle \u{b7} done. Open Flashboard to see it.");
        assert!(finishes.look(&[&stopped(1)]).is_empty(), "once");
    }

    #[test]
    fn a_finish_is_announced_only_while_hidden_and_not_muted() {
        let on = Settings::defaults();
        assert!(should_notify_finish(false, &on));
        assert!(!should_notify_finish(true, &on));
        let mut muted = Settings::defaults();
        muted.notifications = false;
        assert!(!should_notify_finish(false, &muted));
    }
}
