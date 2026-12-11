//! Desktop notifications (DESIGN 9.12, "Tray, close-to-tray and notifications" · 3 and 5;
//! "Notifications & terminal answers" · N1). Threshold crossings come from the usage service
//! itself (`jev_usage_io::notifier`, wired in `services`). This module adds the agents': a
//! banner when an agent starts waiting on the person or finishes, only while no window is on
//! screen, by the switches "When an agent waits for me" and "When an agent finishes or
//! stops" under "Notifications" ([`banners`]); a click opens that agent. It also keeps the
//! dock badge at the waiting count and the tray's "◆ … waiting for you" row current.
//!
//! The tray row follows [`set_chat_waiting`], which [`follow_monitor`] drives from the agents
//! monitor (desktop chats and terminal agents alike).

pub mod banners;
pub mod desktop;

use std::sync::Arc;
use std::time::Instant;

use flashboard_agents::domain::agent::{Agent, AgentId};
use flashboard_agents::interface::screen::AgentsScreen;
use gpui::{App, Entity, Global};
use jev_chat_core::waiting::WaitingNote;
use jev_usage_core::ipc::Settings;
use tokio::sync::watch;

use crate::tray::badge::Badge;
use banners::{Allowed, Banners, Step};
use desktop::BannerSink;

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

/// The tray's row for the agents waiting on the person, oldest first: "Codex is waiting for
/// you", "3 agents are waiting for you".
fn waiting_row(agents: &AgentsScreen) -> Option<WaitingNote> {
    let waiting: Vec<&Agent> = agents.monitor.rail().into_iter().filter(|agent| agent.state.is_waiting()).collect();
    let first = waiting.first()?;
    let providers: Vec<&str> = waiting.iter().map(|agent| agent.provider.as_str()).collect();
    Some(WaitingNote { headline: banners::waiting_headline(&providers), detail: String::new(), request_id: format!("agent-{}", first.id.0) })
}

/// Keeps the tray's waiting row in step with the agents monitor.
pub fn follow_monitor(cx: &mut App, agents: &Entity<AgentsScreen>) {
    let note = waiting_row(agents.read(cx));
    set_chat_waiting(cx, note);
    cx.observe(agents, |agents, cx| {
        let note = waiting_row(agents.read(cx));
        set_chat_waiting(cx, note);
    })
    .detach();
}

/// How many agents wait on the person: the number on the dock or taskbar icon.
pub fn waiting_count(agents: &[&Agent]) -> u32 {
    u32::try_from(agents.iter().filter(|agent| agent.state.is_waiting()).count()).unwrap_or(u32::MAX)
}

/// Which banners may be shown: none while a window is on screen or the master switch is off,
/// then each kind by its own switch. Pure.
pub fn allowed(window_shown: bool, settings: &Settings) -> Allowed {
    let on = !window_shown && settings.notifications;
    Allowed { waits: on && settings.notify_chat_waiting, finishes: on && settings.notify_agent_finished }
}

/// Opens the agents monitor on an agent in the peek, or on the next one waiting (`None`).
pub type OpenAgent = Box<dyn Fn(&mut App, Option<AgentId>)>;

/// What following the agents needs from the app.
pub struct AgentAlerts {
    /// Shows and takes back the banners.
    pub sink: Arc<dyn BannerSink>,
    /// The badge on the dock or taskbar icon.
    pub badge: Arc<dyn Badge>,
    /// The settings now.
    pub settings: Box<dyn Fn(&App) -> Settings>,
    /// Whether a window is on screen.
    pub window_shown: Box<dyn Fn(&App) -> bool>,
    /// Opens the agents monitor: that agent in the peek, or the next one waiting (a click on
    /// a banner).
    pub open_agent: OpenAgent,
}

/// Keeps the badge at the waiting count, and shows a banner when an agent starts waiting or
/// finishes while no window shows, taking a waiting one back once it is answered anywhere.
pub fn follow_agents(cx: &mut App, agents: &Entity<AgentsScreen>, alerts: AgentAlerts) {
    let AgentAlerts { sink, badge, settings, window_shown, open_agent } = alerts;
    let (clicks, mut clicked) = tokio::sync::mpsc::unbounded_channel::<Option<AgentId>>();
    cx.spawn(async move |cx| {
        while let Some(agent) = clicked.recv().await {
            cx.update(|cx| open_agent(cx, agent));
        }
    })
    .detach();
    let mut banners = Banners::default();
    let mut shown = None;
    let mut look = move |agents: &Entity<AgentsScreen>, cx: &mut App| {
        let rail = agents.read(cx).monitor.rail();
        let count = waiting_count(&rail);
        if shown != Some(count) {
            shown = Some(count);
            badge.set(count);
        }
        let allowed = allowed(window_shown(cx), &settings(cx));
        for step in banners.look(&rail, allowed, Instant::now()) {
            match step {
                Step::Show(banner) => {
                    let (clicks, opens) = (clicks.clone(), banner.opens);
                    sink.show(&banner, Box::new(move || {
                        let _ = clicks.send(opens);
                    }));
                }
                Step::Withdraw(key) => sink.withdraw(key),
            }
        }
    };
    look(agents, cx);
    cx.observe(agents, move |agents, cx| look(&agents, cx)).detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use flashboard_agents::domain::agent::AgentState;

    #[test]
    fn banners_show_only_while_hidden_and_by_their_switches() {
        let on = Settings::defaults();
        assert_eq!(allowed(false, &on), Allowed { waits: true, finishes: true });
        assert_eq!(allowed(true, &on), Allowed { waits: false, finishes: false }, "the window shows it");
        let mut no_waits = Settings::defaults();
        no_waits.notify_chat_waiting = false;
        assert_eq!(allowed(false, &no_waits), Allowed { waits: false, finishes: true });
        let mut no_finishes = Settings::defaults();
        no_finishes.notify_agent_finished = false;
        assert_eq!(allowed(false, &no_finishes), Allowed { waits: true, finishes: false });
        let mut muted = Settings::defaults();
        muted.notifications = false;
        assert_eq!(allowed(false, &muted), Allowed { waits: false, finishes: false }, "the master switch wins");
    }

    fn agent(id: u32, state: AgentState) -> Agent {
        Agent {
            id: AgentId(id),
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
        let ask = flashboard_agents::domain::agent::Ask::Question(flashboard_agents::domain::agent::Question { text: "Release?".into(), choices: Vec::new(), short: "Release?".into(), note: String::new() });
        let (a, b, c) = (agent(1, AgentState::Working), agent(2, AgentState::WaitingForYou(ask.clone())), agent(3, AgentState::WaitingForYou(ask)));
        assert_eq!(waiting_count(&[&a, &b, &c]), 2);
        assert_eq!(waiting_count(&[]), 0);
    }
}
