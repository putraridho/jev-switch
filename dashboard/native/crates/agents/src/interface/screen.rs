//! The monitor's view inside the Flashboard window: the rail + chat + peek (the Chat page) or
//! the board (the Agents page), with the keys from the spec. The window's header and nav are
//! the shell's.

use gpui::{div, prelude::*, App, Context, FocusHandle, Focusable, KeyBinding, KeyDownEvent, Window};
use waffle::{Mode, Waffle};

use super::{board, chat, rail};
use crate::application::monitor::{steerable, Monitor, Screen};
use crate::application::ports::{AgentControl, AgentSource, Decision};
use crate::domain::agent::{AgentId, AgentState, Ask};

/// The keys' actions. GPUI's `actions!` expands to JSON schema code that names
/// `serde_json::Value`, which the dashboard's clippy settings disallow for app code, and its
/// structs carry no docs; the names say what each key does.
#[allow(clippy::disallowed_types, missing_docs)]
pub mod keys {
    use gpui::actions;

    actions!(
        agents,
        [
            NextWaiting,
            ToggleBoard,
            SelectPrevious,
            SelectNext,
            Confirm,
            ClosePeek,
            Allow,
            Deny,
            Backspace,
            OpenAsMain,
        ]
    );
}
pub use keys::*;

/// How often the monitor looks at its source.
const RELOAD_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

/// Quiet polls between repaints of working agents' clocks (two 500 ms polls: a second).
const POLLS_PER_REPAINT: u8 = 2;

/// Which agent the monitor opens on.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Start {
    /// The chat screen with the peek closed.
    #[default]
    Chat,
    /// The next agent waiting opened in the peek (`Ctrl J` once).
    NextWaiting,
    /// A particular agent opened in the peek.
    Peek(AgentId),
    /// The overview board.
    Board,
}

/// The monitor's view.
pub struct AgentsScreen {
    /// The monitor's state.
    pub monitor: Monitor,
    source: Box<dyn AgentSource>,
    control: Box<dyn AgentControl>,
    mode: Option<Mode>,
    focus: FocusHandle,
    /// The source's generation the monitor last read.
    seen: u64,
    /// Polls since the view last repainted for the elapsed clocks.
    quiet_polls: u8,
}

impl AgentsScreen {
    /// A monitor over `source`, steering through `control`, opened as `start` says.
    pub fn new(
        source: Box<dyn AgentSource>,
        control: Box<dyn AgentControl>,
        mode: Option<Mode>,
        start: Start,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut monitor = Monitor::new(source.agents());
        match start {
            Start::Chat => {}
            Start::NextWaiting => monitor.open_next_waiting(),
            Start::Peek(id) => monitor.open(id),
            Start::Board => monitor.toggle_board(),
        }
        if let Some(draft) = monitor.peeked().and_then(|agent| source.saved_draft(agent.id)) {
            monitor.type_text(&draft);
        }
        let seen = source.generation();
        // The board reads its source again when the source says it changed, and repaints about
        // once a second while agents work so their elapsed clocks move. It ends with the entity.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(RELOAD_EVERY).await;
            if this.update(cx, |screen, cx| screen.poll(cx)).is_err() {
                return;
            }
        })
        .detach();
        Self {
            monitor,
            source,
            control,
            mode,
            focus: cx.focus_handle(),
            seen,
            quiet_polls: 0,
        }
    }

    /// One look at the source: reload and repaint when its generation moved, else repaint on
    /// every second poll while any agent works.
    fn poll(&mut self, cx: &mut Context<Self>) {
        let generation = self.source.generation();
        if generation != self.seen {
            self.seen = generation;
            self.quiet_polls = 0;
            self.monitor.reload(self.source.as_ref());
            cx.notify();
        } else if self.monitor.counts().working > 0 {
            self.quiet_polls += 1;
            if self.quiet_polls >= POLLS_PER_REPAINT {
                self.quiet_polls = 0;
                cx.notify();
            }
        }
    }

    /// Sends the draft, then opens the next agent waiting.
    pub fn send_and_next(&mut self) {
        self.monitor.send_and_next(self.control.as_mut(), self.source.as_ref());
    }

    /// Picks suggested answer `index` of the peeked question.
    pub fn choose(&mut self, index: usize) {
        self.monitor.choose(index, self.control.as_mut(), self.source.as_ref());
    }

    /// Settles the peeked approval.
    pub fn decide(&mut self, decision: Decision) {
        self.monitor.decide(decision, self.control.as_mut(), self.source.as_ref());
    }

    /// Settles `id`'s approval from its board card.
    pub fn decide_for(&mut self, id: AgentId, decision: Decision) {
        self.monitor.decide_for(id, decision, self.control.as_mut(), self.source.as_ref());
    }

    /// Stops `id`.
    pub fn stop(&mut self, id: AgentId) {
        self.monitor.stop(id, self.control.as_mut(), self.source.as_ref());
    }

    /// Runs `id` again on Auto.
    pub fn retry(&mut self, id: AgentId) {
        self.monitor.retry(id, self.control.as_mut(), self.source.as_ref());
    }

    /// Opens the next agent waiting for you on the Chat page, or, with a draft in the
    /// composer, sends it first (`Ctrl J`).
    pub fn next_waiting(&mut self) {
        if self.monitor.draft().trim().is_empty() {
            self.monitor.open_next_waiting();
        } else {
            self.send_and_next();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.control || keys.modifiers.alt || keys.modifiers.platform {
            return;
        }
        let Some(typed) = keys.key_char.as_deref() else {
            return;
        };
        let Some(agent) = self.monitor.peeked() else {
            return;
        };
        if !steerable(agent) {
            return;
        }
        let question = matches!(agent.state, AgentState::WaitingForYou(Ask::Question(_)));
        let choice = typed.parse::<usize>().ok().filter(|n| (1..=9).contains(n));
        match choice {
            Some(number) if question && self.monitor.draft().is_empty() => self.choose(number - 1),
            _ => self.monitor.type_text(typed),
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for AgentsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let body = match self.monitor.screen() {
            Screen::Board => board::board(&self.monitor, &t, cx),
            Screen::Chat => {
                let peek = self.monitor.peeked().map(|agent| chat::peek(&self.monitor, agent, &t, cx));
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(rail::rail(&self.monitor, &t, cx))
                    .child(chat::current_chat(&self.monitor, &t))
                    .children(peek)
            }
        };
        div()
            .key_context("Agents")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(|this, _: &NextWaiting, _, cx| {
                this.next_waiting();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleBoard, _, cx| {
                this.monitor.toggle_board();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.monitor.move_selection(-1);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.monitor.move_selection(1);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Confirm, _, cx| {
                if this.monitor.peeked().is_some() && !this.monitor.draft().trim().is_empty() {
                    this.monitor.send(this.control.as_mut(), this.source.as_ref());
                } else {
                    this.monitor.open_selected();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ClosePeek, _, cx| {
                this.monitor.close_peek();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Allow, _, cx| {
                this.decide(Decision::AllowOnce);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Deny, _, cx| {
                this.decide(Decision::Deny);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenAsMain, _, cx| {
                this.monitor.open_as_main();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                this.monitor.backspace();
                cx.notify();
            }))
            .flex()
            .flex_1()
            .min_h_0()
            .child(body)
    }
}

impl Focusable for AgentsScreen {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The keys from the spec. `Ctrl J` and `Ctrl ⇧ A` work from every page, so they have no
/// context; the shell answers them when the monitor is not on screen.
pub fn bind_keys(cx: &mut App) {
    let context = Some("Agents");
    cx.bind_keys([
        KeyBinding::new("ctrl-j", NextWaiting, None),
        KeyBinding::new("ctrl-shift-a", ToggleBoard, None),
        KeyBinding::new("up", SelectPrevious, context),
        KeyBinding::new("down", SelectNext, context),
        KeyBinding::new("enter", Confirm, context),
        KeyBinding::new("escape", ClosePeek, context),
        KeyBinding::new("alt-a", Allow, context),
        KeyBinding::new("alt-d", Deny, context),
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("ctrl-enter", OpenAsMain, context),
    ]);
}
