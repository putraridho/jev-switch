//! The window: the monitor, its source and control, the keys from the spec, and the layout
//! (header, then the rail + chat + peek, or the board).

use gpui::{
    div, font, prelude::*, px, App, Bounds, Context, FocusHandle, FontFallbacks, KeyBinding,
    KeyDownEvent, Window, WindowAppearance, WindowBounds, WindowOptions,
};

use super::theme::{face, Mode, Waffle};
use super::{board, chat, chrome, fonts};
use crate::application::monitor::{steerable, Monitor, Screen};
use crate::application::ports::{AgentControl, AgentSource, Decision};
use crate::domain::agent::{AgentId, AgentState, Ask};

/// The keys' actions. GPUI's `actions!` expands to JSON schema code that names
/// `serde_json::Value`, which the dashboard's clippy settings disallow for app code.
#[allow(clippy::disallowed_types)]
mod keys {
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
use keys::*;

/// How the window starts.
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

/// The window's root view.
pub struct AgentsWindow {
    /// The monitor's state.
    pub monitor: Monitor,
    source: Box<dyn AgentSource>,
    control: Box<dyn AgentControl>,
    mode: Option<Mode>,
    focus: FocusHandle,
}

impl AgentsWindow {
    fn new(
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
        Self {
            monitor,
            source,
            control,
            mode,
            focus: cx.focus_handle(),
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

    fn tokens(&self, window: &Window) -> Waffle {
        let mode = self.mode.unwrap_or(match window.appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Mode::Dark,
            WindowAppearance::Light | WindowAppearance::VibrantLight => Mode::Light,
        });
        Waffle::new(mode)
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

impl Render for AgentsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.tokens(window);
        let mut root_font = font(face::SANS);
        root_font.fallbacks = Some(FontFallbacks::from_fonts(vec![face::MARKS.to_owned()]));
        let body = match self.monitor.screen() {
            Screen::Board => board::board(&self.monitor, &t, cx),
            Screen::Chat => {
                let peek = self.monitor.peeked().map(|agent| chat::peek(&self.monitor, agent, &t, cx));
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(chrome::rail(&self.monitor, &t, cx))
                    .child(chat::current_chat(&self.monitor, &t))
                    .children(peek)
            }
        };
        div()
            .key_context("Agents")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(|this, _: &NextWaiting, _, cx| {
                if this.monitor.draft().trim().is_empty() {
                    this.monitor.open_next_waiting();
                } else {
                    this.send_and_next();
                }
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
            .flex_col()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .font(root_font)
            .text_size(px(14.0))
            .line_height(px(20.0))
            .child(chrome::header(&self.monitor, &t))
            .child(body)
    }
}

/// The keys from the spec.
fn bind_keys(cx: &mut App) {
    let context = Some("Agents");
    cx.bind_keys([
        KeyBinding::new("ctrl-j", NextWaiting, context),
        KeyBinding::new("ctrl-shift-a", ToggleBoard, context),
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

/// Opens the monitor window: 1440 × 900, the size every number in the spec is given at.
pub fn open(
    cx: &mut App,
    source: Box<dyn AgentSource>,
    control: Box<dyn AgentControl>,
    mode: Option<Mode>,
    start: Start,
) -> gpui::Result<()> {
    fonts::load(cx)?;
    bind_keys(cx);
    let bounds = Bounds::centered(None, gpui::size(px(1440.0), px(900.0)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            app_id: Some("flashboard-agents".to_owned()),
            ..Default::default()
        },
        move |window, cx| {
            let view = cx.new(|cx| AgentsWindow::new(source, control, mode, start, cx));
            window.focus(&view.read(cx).focus.clone(), cx);
            view
        },
    )
    .detach_and_log_err(cx);
    Ok(())
}
