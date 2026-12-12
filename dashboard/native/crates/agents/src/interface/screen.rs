//! The monitor's view inside the Flashboard window: the rail + chat + peek (the Chat page) or
//! the board (the Agents page), with the keys from the spec. The window's header and nav are
//! the shell's.

use std::time::{Duration, Instant};

use std::collections::HashMap;

use changes::application::ports::ChangesPorts;
use changes::domain::branch::BlockState;
use changes::interface::sheet::{OpenChanges, Opening};
use changes::interface::watch::BranchWatch;
use gpui::{div, prelude::*, App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, Window};
use waffle::{Mode, Waffle};

use super::{board, chat, rail};
use crate::application::monitor::{answerable, Monitor, Notice, Screen};
use crate::application::ports::{AgentControl, AgentSource, Decision};
use crate::domain::agent::{AgentId, AgentState, Ask};
use crate::domain::place::Place;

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
            SelectPrevious,
            SelectNext,
            SelectFirst,
            SelectLast,
            Confirm,
            Peek,
            ClosePeek,
            Allow,
            AllowAlways,
            Deny,
            PressChoice,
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
    /// The peek's reply box: focus lands here when a question opens.
    reply: FocusHandle,
    /// The peek's approval card: focus lands here when an approval opens.
    card: FocusHandle,
    /// The agent the peek showed when focus was last moved for it, and when.
    settled: Option<(AgentId, Instant)>,
    /// Where an agent's branch is read, when the app can say.
    changes_of: Option<ChangesFor>,
    /// The branch each peeked agent works on, kept current while it is in view.
    branches: HashMap<AgentId, (ChangesPorts, Entity<BranchWatch>)>,
    /// The rail is hidden (Mod B), the peek takes its room.
    rail_hidden: bool,
    /// Toasts over the monitor: why an answer was not sent.
    toasts: Entity<waffle::toast::Toasts>,
}

/// The Changes ports of the folder an agent works in, if it is a place git can be read.
pub type ChangesFor = Box<dyn Fn(&crate::domain::agent::Agent) -> Option<ChangesPorts>>;

impl EventEmitter<OpenChanges> for AgentsScreen {}

/// "New" on the rail and "Start a session" on the empty board: a new session in Chat, which
/// the shell opens (the board only watches sessions; Chat starts them).
#[derive(Clone, Copy, Debug)]
pub struct StartSession;

impl EventEmitter<StartSession> for AgentsScreen {}

/// Keys pressed this soon after an approval card appears are ignored, so typing ahead cannot
/// approve a call you have not read.
pub const ARM_DELAY: Duration = Duration::from_millis(250);

/// Whether keys answer a card shown at `shown`, at `now`.
pub fn armed(shown: Instant, now: Instant) -> bool {
    now.duration_since(shown) >= ARM_DELAY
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
            waffle::presence::until_shown(cx).await;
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
            reply: cx.focus_handle(),
            card: cx.focus_handle(),
            settled: None,
            changes_of: None,
            branches: HashMap::new(),
            rail_hidden: false,
            toasts: waffle::toast::stack(mode, cx),
        }
    }

    /// Shows why the last answer was not sent, if it was not.
    fn show_notice(&mut self, cx: &mut Context<Self>) {
        let Some(notice) = self.monitor.take_notice() else { return };
        let tone = match notice {
            Notice::TurnEnded => waffle::toast::Tone::Fail,
            Notice::AnsweredInTerminal | Notice::AnsweredElsewhere => waffle::toast::Tone::Info,
        };
        self.toasts.update(cx, |toasts, cx| {
            toasts.push(waffle::toast::Toast::new(notice.words()).tone(tone), cx);
        });
    }

    /// Lets the peek show an agent's branch and open its Changes: `of` says where to read it.
    pub fn set_changes(&mut self, of: ChangesFor, cx: &mut Context<Self>) {
        self.changes_of = Some(of);
        self.branches.clear();
        cx.notify();
    }

    /// The peeked agent's branch, read in the background the first time it is shown.
    fn branch_of(&mut self, id: AgentId, cx: &mut Context<Self>) -> Option<changes::domain::branch::Branch> {
        if !self.branches.contains_key(&id) {
            let of = self.changes_of.as_ref()?;
            let ports = of(self.monitor.peeked().filter(|agent| agent.id == id)?)?;
            let shown = ports.folder.to_string_lossy().into_owned();
            let watch = cx.new(|cx| BranchWatch::new(ports.clone(), shown, cx));
            cx.observe(&watch, |_, _, cx| cx.notify()).detach();
            self.branches.insert(id, (ports, watch));
        }
        match self.branches.get(&id)?.1.read(cx).state() {
            BlockState::Branch(branch) => Some(branch.clone()),
            _ => None,
        }
    }

    /// The peek's "Changes" link: asks the window for the sheet over that agent's folder.
    pub(super) fn open_changes(&mut self, id: AgentId, cx: &mut Context<Self>) {
        if let Some((ports, _)) = self.branches.get(&id) {
            cx.emit(OpenChanges { ports: ports.clone(), opening: Opening::default() });
        }
    }

    /// One look at the source: reload and repaint when its generation moved, else, on every
    /// second poll while any agent works or waits, read the agents again so their clocks move
    /// (a source measures elapsed time when it is read).
    fn poll(&mut self, cx: &mut Context<Self>) {
        let generation = self.source.generation();
        let counts = self.monitor.counts();
        if generation != self.seen {
            self.seen = generation;
            self.quiet_polls = 0;
            self.monitor.reload(self.source.as_ref());
            cx.notify();
        } else if counts.working + counts.waiting > 0 {
            self.quiet_polls += 1;
            if self.quiet_polls >= POLLS_PER_REPAINT {
                self.quiet_polls = 0;
                self.monitor.reload(self.source.as_ref());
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

    /// An answer to `id` from a paired phone; `None` when it no longer waits for that answer.
    pub fn reply(&mut self, id: AgentId, reply: &crate::application::ports::Reply, cx: &mut Context<Self>) -> Option<crate::application::ports::Delivered> {
        let delivered = self.monitor.reply(id, reply, self.control.as_mut(), self.source.as_ref());
        cx.notify();
        delivered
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

    /// Shows or hides the agents rail (Mod B).
    pub fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        self.rail_hidden = !self.rail_hidden;
        cx.notify();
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

    /// What the keys do in the reply box: type, delete, and (for a question with nothing typed)
    /// a digit picks that suggested answer.
    pub(super) fn on_reply_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.control || keys.modifiers.alt || keys.modifiers.platform {
            return;
        }
        let Some(agent) = self.monitor.peeked() else {
            return;
        };
        if !answerable(agent) {
            return;
        }
        if keys.key == "backspace" {
            self.monitor.backspace();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let Some(typed) = keys.key_char.as_deref() else {
            return;
        };
        let question = matches!(agent.state, AgentState::WaitingForYou(Ask::Question(_)));
        let choice = typed.parse::<usize>().ok().filter(|n| (1..=9).contains(n));
        match choice {
            Some(number) if question && self.monitor.draft().is_empty() => self.choose(number - 1),
            _ => self.monitor.type_text(typed),
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Moves keyboard focus when the peek shows another agent: an approval takes it on its
    /// card, a question in its reply box; closing the peek gives it back to the list.
    fn settle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let peeked = self.monitor.peeked().map(|agent| (agent.id, answerable(agent), &agent.state));
        if peeked.map(|p| p.0) == self.settled.map(|s| s.0) {
            return;
        }
        match peeked {
            Some((id, true, AgentState::WaitingForYou(Ask::Approval(_)))) => {
                self.settled = Some((id, Instant::now()));
                window.focus(&self.card, cx);
            }
            Some((id, true, AgentState::WaitingForYou(Ask::Question(_)))) => {
                self.settled = Some((id, Instant::now()));
                window.focus(&self.reply, cx);
            }
            Some((id, ..)) => {
                // Nothing to answer: the screen takes the keys, so Escape closes the peek
                // even when it was opened with the mouse.
                self.settled = Some((id, Instant::now()));
                if !self.focus.contains_focused(window, cx) {
                    window.focus(&self.focus, cx);
                }
            }
            None => {
                self.settled = None;
                if self.reply.contains_focused(window, cx) || self.card.contains_focused(window, cx) {
                    window.focus(&self.focus, cx);
                }
            }
        }
    }

    /// Whether the card's keys answer yet.
    fn armed(&self) -> bool {
        self.settled.is_none_or(|(_, shown)| armed(shown, Instant::now()))
    }

    /// The decision Enter presses on a card: Allow once, or Deny when the call reaches
    /// outside the folder.
    fn default_decision(&self) -> Decision {
        match self.monitor.peeked().map(|agent| &agent.state) {
            Some(AgentState::WaitingForYou(Ask::Approval(approval))) if approval.destructive.is_some() => Decision::Deny,
            _ => Decision::AllowOnce,
        }
    }

    /// A key's answer to the peeked approval, once the card is armed.
    fn answer(&mut self, decision: Decision, cx: &mut Context<Self>) {
        if self.armed() {
            self.decide(decision);
        }
        cx.notify();
    }

    /// What the palette lists: every agent, in rail order.
    pub fn places(&self) -> Vec<Place> {
        self.monitor.rail().into_iter().map(Place::of).collect()
    }

    /// Opens agent `id` in the peek, or as the main chat.
    pub fn go_to(&mut self, id: AgentId, main: bool) {
        self.monitor.show(Screen::Chat);
        self.monitor.open(id);
        if main {
            self.monitor.open_as_main();
        }
    }
}

impl Render for AgentsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settle_focus(window, cx);
        self.show_notice(cx);
        let t = Waffle::for_window(self.mode, window);
        let body = match self.monitor.screen() {
            Screen::Board => board::board(&self.monitor, &t, cx),
            Screen::Chat => {
                let branch = self.monitor.peeked().map(|agent| agent.id).and_then(|id| self.branch_of(id, cx));
                let handles = chat::Handles { reply: &self.reply, card: &self.card, card_focused: self.card.is_focused(window) };
                let peek = self.monitor.peeked().map(|agent| chat::peek(&self.monitor, agent, branch.as_ref(), &handles, &t, cx));
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .children((!self.rail_hidden).then(|| rail::rail(&self.monitor, &t, cx)))
                    // The peek of the chat open here is that chat: it takes the middle
                    // column's room rather than showing the same turn twice.
                    .when(!self.monitor.peeking_current(), |row| row.child(chat::current_chat(&self.monitor, &t)))
                    .children(peek)
            }
        };
        div()
            .key_context("Agents")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &NextWaiting, _, cx| {
                this.next_waiting();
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
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| {
                this.monitor.move_selection(isize::MIN / 2);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectLast, _, cx| {
                this.monitor.move_selection(isize::MAX / 2);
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
            .on_action(cx.listener(|this, _: &Peek, _, cx| {
                this.monitor.open_selected();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ClosePeek, _, cx| {
                this.monitor.close_peek();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Allow, _, cx| this.answer(Decision::AllowOnce, cx)))
            .on_action(cx.listener(|this, _: &AllowAlways, _, cx| this.answer(Decision::AllowAlways, cx)))
            .on_action(cx.listener(|this, _: &Deny, _, cx| this.answer(Decision::Deny, cx)))
            .on_action(cx.listener(|this, _: &PressChoice, window, cx| {
                // Enter presses the focused choice; with a button focused, the button does.
                if this.card.is_focused(window) {
                    let decision = this.default_decision();
                    this.answer(decision, cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &OpenAsMain, _, cx| {
                this.monitor.open_as_main();
                cx.notify();
            }))
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .child(body)
            .child(self.toasts.clone())
    }
}

impl Focusable for AgentsScreen {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
