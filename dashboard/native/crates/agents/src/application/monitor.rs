//! The monitor: which screen shows, which agent the rail points at, which one is open in
//! the peek, and what the person typed. Every action from the keys and buttons in the
//! spec is a method here, so the interface only draws and forwards.

use super::ports::{AgentControl, AgentSource, Decision, Delivered, Reply};
use crate::domain::agent::{Agent, AgentId, AgentState, Ask, Origin};
use crate::domain::board::{self, Counts};

/// The screen that fills the body.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Screen {
    /// The rail, the current chat and, when open, the peek.
    Chat,
    /// The overview board.
    Board,
}

/// Why an answer was not sent, for a toast.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The terminal answered first.
    AnsweredInTerminal,
    /// Another window answered first.
    AnsweredElsewhere,
    /// The turn ended before the answer arrived.
    TurnEnded,
}

impl Notice {
    /// What the toast says.
    pub fn words(self) -> &'static str {
        match self {
            Self::AnsweredInTerminal => "Already answered in the terminal. Yours wasn't sent.",
            Self::AnsweredElsewhere => "Already answered. Yours wasn't sent.",
            Self::TurnEnded => "The turn ended before your answer arrived.",
        }
    }

    /// The notice for `delivered`, when it was not sent.
    pub fn of(delivered: Delivered) -> Option<Self> {
        match delivered {
            Delivered::Sent => None,
            Delivered::AlreadyAnswered { in_terminal: true } => Some(Self::AnsweredInTerminal),
            Delivered::AlreadyAnswered { in_terminal: false } => Some(Self::AnsweredElsewhere),
            Delivered::TurnEnded => Some(Self::TurnEnded),
        }
    }
}

/// The monitor's state.
#[derive(Clone, Debug)]
pub struct Monitor {
    agents: Vec<Agent>,
    screen: Screen,
    selected: Option<AgentId>,
    peek: Option<AgentId>,
    main: Option<AgentId>,
    draft: String,
    notice: Option<Notice>,
}

impl Monitor {
    /// A monitor over `agents`, on the chat screen with the peek closed.
    pub fn new(agents: Vec<Agent>) -> Self {
        let mut monitor = Self {
            agents,
            screen: Screen::Chat,
            selected: None,
            peek: None,
            main: None,
            draft: String::new(),
            notice: None,
        };
        monitor.selected = monitor.rail().first().map(|agent| agent.id);
        monitor
    }

    /// Takes in the latest agents. Selection, the open peek and the draft stay; a peek whose
    /// agent is gone closes.
    pub fn refresh(&mut self, agents: Vec<Agent>) {
        self.agents = agents;
        if self.peek.is_some_and(|id| self.agent(id).is_none()) {
            self.peek = None;
            self.draft.clear();
        }
        if self.selected.is_none_or(|id| self.agent(id).is_none()) {
            self.selected = self.peek.or_else(|| self.rail().first().map(|agent| agent.id));
        }
    }

    /// Re-reads `source`.
    pub fn reload(&mut self, source: &dyn AgentSource) {
        self.refresh(source.agents());
    }

    /// The agents in rail order.
    pub fn rail(&self) -> Vec<&Agent> {
        board::rail_order(&self.agents)
    }

    /// The agents in board order.
    pub fn board(&self) -> Vec<&Agent> {
        board::board_order(&self.agents)
    }

    /// The counts per group.
    pub fn counts(&self) -> Counts {
        Counts::of(&self.agents)
    }

    /// The agent with `id`.
    pub fn agent(&self, id: AgentId) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id == id)
    }

    /// The chat open in the middle column: the one opened as main, else the one open here.
    pub fn current(&self) -> Option<&Agent> {
        self.main
            .and_then(|id| self.agent(id))
            .or_else(|| self.agents.iter().find(|agent| agent.here))
    }

    /// Whether the peek shows the chat open in the middle column.
    pub fn peeking_current(&self) -> bool {
        matches!((self.peeked(), self.current()), (Some(peeked), Some(current)) if peeked.id == current.id)
    }

    /// "Open as main" (`Ctrl ↵`): the peeked agent becomes the current chat and the peek
    /// closes.
    pub fn open_as_main(&mut self) {
        if let Some(id) = self.peek {
            self.main = Some(id);
            self.close_peek();
        }
    }

    /// The agent open in the peek.
    pub fn peeked(&self) -> Option<&Agent> {
        self.peek.and_then(|id| self.agent(id))
    }

    /// The agent the rail points at.
    pub fn selected(&self) -> Option<AgentId> {
        self.selected
    }

    /// The screen that shows.
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Why the last answer was not sent, once: the view shows it as a toast.
    pub fn take_notice(&mut self) -> Option<Notice> {
        self.notice.take()
    }

    fn delivered(&mut self, delivered: Delivered) {
        self.notice = Notice::of(delivered);
    }

    /// What the person typed in the peek's composer.
    pub fn draft(&self) -> &str {
        &self.draft
    }

    /// Waiting agents other than the one in the peek ("1 more waiting").
    pub fn more_waiting(&self) -> usize {
        self.agents
            .iter()
            .filter(|agent| agent.state.is_waiting() && Some(agent.id) != self.peek)
            .count()
    }

    /// `Ctrl J`: opens the next agent waiting for the person in the peek, on the chat
    /// screen. With none waiting, nothing changes.
    pub fn open_next_waiting(&mut self) {
        if let Some(id) = board::next_waiting(&self.agents, self.peek) {
            self.open(id);
        }
    }

    /// `Enter` or a click on a row: opens `id` in the peek.
    pub fn open(&mut self, id: AgentId) {
        if self.agent(id).is_none() {
            return;
        }
        if self.peek != Some(id) {
            self.draft.clear();
        }
        self.peek = Some(id);
        self.selected = Some(id);
        self.screen = Screen::Chat;
    }

    /// `Enter`: opens the agent the rail points at.
    pub fn open_selected(&mut self) {
        if let Some(id) = self.selected {
            self.open(id);
        }
    }

    /// `↑` / `↓`: moves the rail's pointer by `delta` rows, stopping at either end.
    pub fn move_selection(&mut self, delta: isize) {
        let ids: Vec<AgentId> = self.rail().iter().map(|agent| agent.id).collect();
        let Some(last) = ids.len().checked_sub(1) else {
            return;
        };
        let at = self
            .selected
            .and_then(|id| ids.iter().position(|other| *other == id))
            .unwrap_or(0);
        let next = at.saturating_add_signed(delta).min(last);
        self.selected = ids.get(next).copied();
    }

    /// `Esc`: closes the peek.
    pub fn close_peek(&mut self) {
        self.peek = None;
        self.draft.clear();
    }

    /// `Ctrl ⇧ A`: toggles the overview board.
    pub fn toggle_board(&mut self) {
        self.show(match self.screen {
            Screen::Chat => Screen::Board,
            Screen::Board => Screen::Chat,
        });
    }

    /// Shows `screen` (a nav pill).
    pub fn show(&mut self, screen: Screen) {
        self.screen = screen;
    }

    /// Types `text` into the composer.
    pub fn type_text(&mut self, text: &str) {
        if self.peeked().is_some_and(answerable) {
            self.draft.push_str(text);
        }
    }

    /// Deletes the last character of the composer.
    pub fn backspace(&mut self) {
        self.draft.pop();
    }

    /// `Enter` in the composer: sends the draft to the peeked agent. For an approval the
    /// draft is a note that denies it.
    pub fn send(&mut self, control: &mut dyn AgentControl, source: &dyn AgentSource) {
        let Some(agent) = self.peeked().filter(|agent| answerable(agent)) else {
            return;
        };
        let id = agent.id;
        let text = self.draft.trim().to_owned();
        let delivered = match &agent.state {
            AgentState::WaitingForYou(Ask::Approval(_)) => control.decide(id, Decision::Deny, &text),
            _ if text.is_empty() => return,
            _ => control.answer(id, &text),
        };
        self.delivered(delivered);
        self.draft.clear();
        self.reload(source);
    }

    /// `Ctrl J` from the composer: sends, then opens the next agent waiting, or closes the
    /// peek when none is left.
    pub fn send_and_next(&mut self, control: &mut dyn AgentControl, source: &dyn AgentSource) {
        let sent_from = self.peek;
        self.send(control, source);
        self.advance_from(sent_from);
    }

    /// A suggested answer (its button, or its number key): answers with that choice and
    /// moves on to the next agent waiting.
    pub fn choose(&mut self, index: usize, control: &mut dyn AgentControl, source: &dyn AgentSource) {
        let Some(agent) = self.peeked() else {
            return;
        };
        let AgentState::WaitingForYou(Ask::Question(question)) = &agent.state else {
            return;
        };
        let Some(choice) = question.choices.get(index).cloned() else {
            return;
        };
        let id = agent.id;
        let delivered = control.answer(id, &choice);
        self.delivered(delivered);
        self.draft.clear();
        self.reload(source);
        self.advance_from(Some(id));
    }

    /// `Alt A` / `Alt D` / "Always allow": settles the peeked agent's approval and moves on.
    pub fn decide(&mut self, decision: Decision, control: &mut dyn AgentControl, source: &dyn AgentSource) {
        let Some(id) = self.waiting_approval(self.peek) else {
            return;
        };
        self.decide_for(id, decision, control, source);
    }

    /// A board card's Allow or Deny: settles `id`'s approval without opening it.
    pub fn decide_for(
        &mut self,
        id: AgentId,
        decision: Decision,
        control: &mut dyn AgentControl,
        source: &dyn AgentSource,
    ) {
        if self.waiting_approval(Some(id)).is_none() {
            return;
        }
        let note = if self.peek == Some(id) {
            self.draft.trim().to_owned()
        } else {
            String::new()
        };
        let delivered = control.decide(id, decision, &note);
        self.delivered(delivered);
        if self.peek == Some(id) {
            self.draft.clear();
        }
        self.reload(source);
        if self.peek == Some(id) {
            self.advance_from(Some(id));
        }
    }

    /// An answer from elsewhere (a paired phone) to `id`, which must still wait on the person
    /// for that kind of answer; `None` when it no longer does. The peek moves on when it showed
    /// `id`, and no notice is raised here: the sender reports the outcome itself.
    pub fn reply(&mut self, id: AgentId, reply: &Reply, control: &mut dyn AgentControl, source: &dyn AgentSource) -> Option<Delivered> {
        let agent = self.agent(id).filter(|agent| answerable(agent))?;
        let delivered = match (&agent.state, reply) {
            (AgentState::WaitingForYou(Ask::Approval(_)), Reply::Decide(decision, note)) => control.decide(id, *decision, note),
            (AgentState::WaitingForYou(Ask::Question(_)), Reply::Text(text)) => control.answer(id, text),
            _ => return None,
        };
        let peeked = self.peek == Some(id);
        if peeked {
            self.draft.clear();
        }
        self.reload(source);
        if peeked {
            self.advance_from(Some(id));
        }
        Some(delivered)
    }

    /// A board card's Stop.
    pub fn stop(&mut self, id: AgentId, control: &mut dyn AgentControl, source: &dyn AgentSource) {
        if self.agent(id).is_some_and(|agent| steerable(agent) && agent.state == AgentState::Working) {
            control.stop(id);
            self.reload(source);
        }
    }

    /// A board card's "Retry on Auto".
    pub fn retry(&mut self, id: AgentId, control: &mut dyn AgentControl, source: &dyn AgentSource) {
        let stopped = |agent: &Agent| matches!(agent.state, AgentState::Stopped { .. });
        if self.agent(id).is_some_and(|agent| steerable(agent) && stopped(agent)) {
            control.retry_on_auto(id);
            self.reload(source);
        }
    }

    fn waiting_approval(&self, id: Option<AgentId>) -> Option<AgentId> {
        let agent = self.agent(id?)?;
        let waits = matches!(agent.state, AgentState::WaitingForYou(Ask::Approval(_)));
        (waits && answerable(agent)).then_some(agent.id)
    }

    /// After answering `answered`: the next one waiting, or the peek closes.
    fn advance_from(&mut self, answered: Option<AgentId>) {
        match board::next_waiting(&self.agents, answered) {
            Some(id) => self.open(id),
            None => self.close_peek(),
        }
    }
}

/// Whether `agent` can be stopped, retried and written to from here: only the chats
/// Flashboard runs.
pub fn steerable(agent: &Agent) -> bool {
    agent.origin == Origin::Desktop
}

/// Whether the person can answer `agent` from here: a desktop chat, or a terminal agent while
/// it waits on them (it asks in its terminal too, and the first answer wins).
pub fn answerable(agent: &Agent) -> bool {
    steerable(agent) || agent.state.is_waiting()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::fixture::{DesignFixture, FIX_FULLSCREEN, REVIEW_PRS, UNINSTALL};

    fn monitor() -> (Monitor, DesignFixture) {
        let fixture = DesignFixture::new();
        (Monitor::new(fixture.agents()), fixture)
    }

    #[test]
    fn peeking_the_chat_open_here_is_peeking_the_current_one() {
        let (mut monitor, _) = monitor();
        let here = monitor.current().map(|a| a.id).expect("the fixture has a chat open here");
        monitor.open(FIX_FULLSCREEN);
        assert_eq!(monitor.peeking_current(), FIX_FULLSCREEN == here);
        monitor.open(here);
        assert!(monitor.peeking_current());
        monitor.close_peek();
        assert!(!monitor.peeking_current());
    }

    #[test]
    fn ctrl_j_opens_the_oldest_wait_then_the_next() {
        let (mut monitor, _) = monitor();
        monitor.open_next_waiting();
        assert_eq!(monitor.peeked().map(|a| a.id), Some(FIX_FULLSCREEN));
        monitor.open_next_waiting();
        assert_eq!(monitor.peeked().map(|a| a.id), Some(UNINSTALL));
        assert_eq!(monitor.more_waiting(), 1);
    }

    #[test]
    fn send_and_next_answers_then_moves_on_and_closes_at_the_end() {
        let (mut monitor, mut fixture) = monitor();
        monitor.open(UNINSTALL);
        monitor.type_text("Commit it, release tomorrow");
        let source = fixture.clone();
        monitor.send_and_next(&mut fixture, &source);
        assert_eq!(monitor.peeked().map(|a| a.id), Some(FIX_FULLSCREEN));
        assert_eq!(monitor.draft(), "");
        let source = fixture.clone();
        monitor.decide(Decision::AllowOnce, &mut fixture, &source);
        assert!(monitor.peeked().is_none());
        assert_eq!(monitor.counts().waiting, 0);
    }

    #[test]
    fn a_reply_from_a_phone_fits_the_ask_and_moves_the_peek_on() {
        let (mut monitor, mut fixture) = monitor();
        monitor.open(UNINSTALL);
        let source = fixture.clone();
        assert_eq!(monitor.reply(UNINSTALL, &Reply::Decide(Decision::AllowOnce, String::new()), &mut fixture, &source), None);
        assert_eq!(monitor.reply(UNINSTALL, &Reply::Text("Release 1.41.0 now".into()), &mut fixture, &source), Some(Delivered::Sent));
        assert_eq!(monitor.peeked().map(|a| a.id), Some(FIX_FULLSCREEN));
        let source = fixture.clone();
        assert_eq!(monitor.reply(UNINSTALL, &Reply::Text("again".into()), &mut fixture, &source), None);
        assert_eq!(monitor.reply(FIX_FULLSCREEN, &Reply::Decide(Decision::Deny, "no".into()), &mut fixture, &source), Some(Delivered::Sent));
        assert_eq!(monitor.counts().waiting, 0);
        assert!(monitor.take_notice().is_none());
    }

    #[test]
    fn terminal_agents_are_watch_only() {
        let (mut monitor, _) = monitor();
        monitor.open(REVIEW_PRS);
        monitor.type_text("hello");
        assert_eq!(monitor.draft(), "");
    }

    /// A control whose answers always arrive too late, saying `delivered`.
    struct TooLate(Delivered);

    impl AgentControl for TooLate {
        fn answer(&mut self, _: AgentId, _: &str) -> Delivered {
            self.0
        }
        fn decide(&mut self, _: AgentId, _: Decision, _: &str) -> Delivered {
            self.0
        }
        fn stop(&mut self, _: AgentId) {}
        fn retry_on_auto(&mut self, _: AgentId) {}
    }

    fn terminal_waiting(fixture: &DesignFixture) -> Vec<Agent> {
        let mut agents = fixture.agents();
        let ask = agents.iter().find(|a| a.id == FIX_FULLSCREEN).map(|a| a.state.clone()).unwrap();
        let turn = agents.iter_mut().find(|a| a.id == REVIEW_PRS).unwrap();
        turn.state = ask;
        agents
    }

    #[test]
    fn a_terminal_agent_waiting_on_you_can_be_answered_and_a_late_answer_says_why() {
        let fixture = DesignFixture::new();
        let mut monitor = Monitor::new(terminal_waiting(&fixture));
        monitor.open(REVIEW_PRS);
        monitor.type_text("move it to /tmp");
        assert_eq!(monitor.draft(), "move it to /tmp", "a waiting terminal agent takes an answer");
        monitor.send(&mut TooLate(Delivered::AlreadyAnswered { in_terminal: true }), &fixture);
        assert_eq!(monitor.take_notice(), Some(Notice::AnsweredInTerminal));
        assert_eq!(monitor.take_notice(), None, "said once");
        monitor.open(FIX_FULLSCREEN);
        monitor.decide(Decision::AllowOnce, &mut TooLate(Delivered::TurnEnded), &fixture);
        assert_eq!(monitor.take_notice().map(Notice::words), Some("The turn ended before your answer arrived."));
        monitor.open(UNINSTALL);
        monitor.type_text("ok");
        monitor.send(&mut TooLate(Delivered::Sent), &fixture);
        assert_eq!(monitor.take_notice(), None);
    }

    #[test]
    fn a_working_terminal_agent_still_cannot_be_stopped_or_written_to() {
        let (mut monitor, mut fixture) = monitor();
        let agent = monitor.agent(REVIEW_PRS).unwrap();
        assert!(!answerable(agent) && !steerable(agent));
        let source = fixture.clone();
        monitor.stop(REVIEW_PRS, &mut fixture, &source);
        assert_eq!(monitor.agent(REVIEW_PRS).map(|a| a.state.clone()), Some(AgentState::Working));
    }

    #[test]
    fn arrows_move_through_the_rail_and_stop_at_the_ends() {
        let (mut monitor, _) = monitor();
        let first = monitor.selected();
        monitor.move_selection(-1);
        assert_eq!(monitor.selected(), first);
        monitor.move_selection(1);
        assert_eq!(monitor.selected(), Some(UNINSTALL));
        monitor.move_selection(99);
        let last = monitor.rail().last().map(|a| a.id);
        assert_eq!(monitor.selected(), last);
        monitor.open_selected();
        assert_eq!(monitor.peeked().map(|a| a.id), last);
    }

    #[test]
    fn the_board_toggles_and_opening_returns_to_chat() {
        let (mut monitor, _) = monitor();
        monitor.toggle_board();
        assert_eq!(monitor.screen(), Screen::Board);
        monitor.open(UNINSTALL);
        assert_eq!(monitor.screen(), Screen::Chat);
    }

    #[test]
    fn open_as_main_swaps_the_peeked_agent_in() {
        let (mut monitor, _) = monitor();
        assert_eq!(monitor.current().map(|a| a.id), Some(crate::infrastructure::fixture::REVIEW_NEXT));
        monitor.open(UNINSTALL);
        monitor.open_as_main();
        assert_eq!(monitor.current().map(|a| a.id), Some(UNINSTALL));
        assert!(monitor.peeked().is_none());
    }
}
