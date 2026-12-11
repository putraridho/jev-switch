//! The turn outline ("Turn outline" spec): one tick per turn in a rail beside a long chat, and
//! the card of every message you sent that opens from it. Pure: the transcript in, what the
//! ticks and the card say out.
//!
//! The current turn is the one whose message sits nearest the top of the view; its tick is the
//! long one. A tick's colour carries a state only together with a word in the card.

use std::time::Duration;

use super::transcript::{Outcome, ReplyState, Text, Transcript, Turn};

/// A session needs this many turns to have an outline.
pub const MIN_TURNS: usize = 3;
/// The rail shows from this conversation width up (wide and wide+); below it the title chip
/// opens the list as a sheet.
pub const RAIL_FROM_WIDTH: f32 = 900.0;
/// The rail's hit area: hovering it opens the card.
pub const HIT_WIDTH: f32 = 32.0;
/// A tick is this high.
pub const TICK_HEIGHT: f32 = 2.0;
/// The current tick's length.
pub const TICK_CURRENT: f32 = 18.0;
/// Any other tick's length.
pub const TICK_OTHER: f32 = 10.0;
/// Ticks sit on this pitch (top to top) up to [`DENSE_PAST`] turns.
pub const PITCH: f32 = 8.0;
/// Past this many turns the pitch drops to [`PITCH_DENSE`].
pub const DENSE_PAST: usize = 40;
/// The pitch of a long session.
pub const PITCH_DENSE: f32 = 4.0;
/// Past this many turns only every nth tick is drawn.
pub const THIN_PAST: usize = 80;
/// The card's width.
pub const CARD_WIDTH: f32 = 340.0;
/// Over this many turns the card scrolls inside its maximum height.
pub const CARD_SCROLLS_OVER: usize = 14;
/// The card's maximum height, as a share of the transcript's.
pub const CARD_MAX_SHARE: f32 = 0.7;
/// The pointer rests on the rail this long before the card opens.
pub const OPEN_AFTER: Duration = Duration::from_millis(120);
/// The card closes this long after the pointer leaves it.
pub const CLOSE_AFTER: Duration = Duration::from_millis(300);
/// How long the transcript takes to scroll to a turn.
pub const SCROLL_TAKES: Duration = Duration::from_millis(240);

/// Where a turn is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// Answered, stopped or refused: nothing to say.
    Done,
    /// A command failed or the provider failed: "Failed".
    Failed,
    /// A command waits for your approval: "Waiting".
    Waiting,
    /// The reply is streaming: "Running".
    Running,
}

impl Status {
    /// What the card says in place of the time, if anything.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Self::Done => None,
            Self::Failed => Some("Failed"),
            Self::Waiting => Some("Waiting"),
            Self::Running => Some("Running"),
        }
    }

    /// Whether the rail always draws this turn's tick, whatever the thinning.
    fn always_drawn(self) -> bool {
        matches!(self, Self::Failed | Self::Waiting)
    }

    fn of(turn: &Turn) -> Self {
        let Some(reply) = &turn.reply else { return Self::Running };
        if reply.waiting_command().is_some() {
            return Self::Waiting;
        }
        match &reply.state {
            ReplyState::Streaming { .. } => Self::Running,
            ReplyState::Done(Outcome::Failed { .. }) => Self::Failed,
            ReplyState::Done(_) if reply.any_failed() => Self::Failed,
            ReplyState::Done(_) => Self::Done,
        }
    }
}

/// One turn in the card.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// Its number, from 1.
    pub number: usize,
    /// The first line of your message.
    pub title: Text,
    /// When you sent it: "2:58 PM".
    pub time: String,
    /// Where it is.
    pub status: Status,
}

impl Entry {
    /// What closes the row: the state in words, else the time.
    pub fn trailing(&self) -> &str {
        self.status.word().unwrap_or(&self.time)
    }
}

/// One tick of the rail.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tick {
    /// The turn it stands for, from 0.
    pub turn: usize,
    /// Its state.
    pub status: Status,
    /// Whether it is the current turn's.
    pub current: bool,
}

impl Tick {
    /// How long it is drawn.
    pub fn length(&self) -> f32 {
        if self.current {
            TICK_CURRENT
        } else {
            TICK_OTHER
        }
    }
}

/// The turns of a session as the outline shows them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Outline {
    entries: Vec<Entry>,
}

impl Outline {
    /// The outline of `transcript`, on a 24-hour clock or not; `None` under [`MIN_TURNS`].
    pub fn of(transcript: &Transcript, h24: bool) -> Option<Self> {
        let turns = transcript.turns();
        (turns.len() >= MIN_TURNS).then(|| Self {
            entries: turns
                .iter()
                .enumerate()
                .map(|(at, turn)| Entry {
                    number: at + 1,
                    title: first_line(&turn.ask.text),
                    time: turn.ask.at.label(h24),
                    status: Status::of(turn),
                })
                .collect(),
        })
    }

    /// The turns, oldest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// How many turns.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Never empty: an outline has at least [`MIN_TURNS`] turns.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The distance between ticks' tops.
    pub fn pitch(&self) -> f32 {
        if self.len() > DENSE_PAST {
            PITCH_DENSE
        } else {
            PITCH
        }
    }

    /// Every nth tick is drawn: 1 up to [`THIN_PAST`] turns.
    pub fn thinning(&self) -> usize {
        self.len().div_ceil(THIN_PAST)
    }

    /// The ticks to draw with `current` the current turn. Past [`THIN_PAST`] turns only every
    /// nth is drawn; the current, failed and waiting ticks always are.
    pub fn ticks(&self, current: usize) -> Vec<Tick> {
        let every = self.thinning();
        self.entries
            .iter()
            .enumerate()
            .filter(|(at, entry)| at % every == 0 || *at == current || entry.status.always_drawn())
            .map(|(at, entry)| Tick { turn: at, status: entry.status, current: at == current })
            .collect()
    }

    /// The turn `[` (back) or `]` (forward) moves to from `current`; it stops at the ends.
    pub fn step(&self, current: usize, forward: bool) -> usize {
        let last = self.len().saturating_sub(1);
        if forward {
            (current + 1).min(last)
        } else {
            current.saturating_sub(1).min(last)
        }
    }

    /// "6 of 8", the card's count.
    pub fn count_words(&self, current: usize) -> String {
        format!("{} of {}", current + 1, self.len())
    }

    /// "6/8", beside the compact title.
    pub fn chip(&self, current: usize) -> String {
        format!("{}/{}", current + 1, self.len())
    }

    /// "Turn 6 of 8", under the medium title.
    pub fn title_line(&self, current: usize) -> String {
        format!("Turn {} of {}", current + 1, self.len())
    }
}

/// Whether the rail (not the title chip) shows at a conversation `width`.
pub fn rail_shows(width: f32) -> bool {
    width >= RAIL_FROM_WIDTH
}

/// The first line of a message, markers left in.
fn first_line(text: &str) -> Text {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("").into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::transcript::{ClockTime, Message, Reply, SessionHead, SessionId, TurnId};

    fn turn(n: u64, waiting_or_failed: Option<Status>) -> Turn {
        let at = ClockTime::new(14, 18).unwrap_or_default();
        let ask = Message { text: format!("Turn {n}\nsecond line").into(), at };
        let mut reply = Reply {
            provider: "Claude".into(),
            model: "Sonnet 5.5".into(),
            at,
            steps: Vec::new(),
            body: String::new(),
            state: ReplyState::Done(Outcome::Answered { worked: Duration::from_secs(5), plan: None, thoughts: 0 }),
            suggestions: Vec::new(),
            thoughts: Vec::new(),
        };
        if waiting_or_failed == Some(Status::Failed) {
            reply.state = ReplyState::Done(Outcome::Failed { reason: "x".into(), worked: Duration::ZERO });
        }
        Turn { id: TurnId(n), ask, reply: Some(reply) }
    }

    fn transcript(count: u64, failed_at: Option<u64>) -> Transcript {
        let head = SessionHead { id: SessionId(1), title: Some("t".into()), started: None, folder: "~".into() };
        Transcript::with_turns(head, (1..=count).map(|n| turn(n, (Some(n) == failed_at).then_some(Status::Failed))).collect())
    }

    #[test]
    fn a_session_needs_three_turns() {
        assert!(Outline::of(&transcript(2, None), false).is_none());
        let outline = Outline::of(&transcript(3, None), false);
        assert_eq!(outline.map(|o| o.len()), Some(3));
    }

    #[test]
    fn a_row_says_its_first_line_and_its_time_or_its_state() {
        let outline = Outline::of(&transcript(3, Some(2)), false).unwrap_or_else(|| panic!("an outline"));
        assert_eq!(&*outline.entries()[0].title, "Turn 1");
        assert_eq!(outline.entries()[0].trailing(), "2:18 PM");
        assert_eq!(outline.entries()[1].trailing(), "Failed");
    }

    #[test]
    fn the_pitch_drops_past_forty_turns() {
        let few = Outline::of(&transcript(40, None), false).unwrap_or_else(|| panic!("an outline"));
        let many = Outline::of(&transcript(41, None), false).unwrap_or_else(|| panic!("an outline"));
        assert_eq!((few.pitch(), many.pitch()), (8.0, 4.0));
    }

    #[test]
    fn past_eighty_turns_every_nth_tick_is_drawn_and_the_special_ones_always() {
        let outline = Outline::of(&transcript(161, Some(8)), false).unwrap_or_else(|| panic!("an outline"));
        assert_eq!(outline.thinning(), 3);
        let ticks = outline.ticks(5);
        let shown: Vec<usize> = ticks.iter().map(|t| t.turn).collect();
        assert!(shown.contains(&0) && shown.contains(&3) && shown.contains(&5) && shown.contains(&7), "{shown:?}");
        assert!(!shown.contains(&4) && !shown.contains(&8));
        assert!(ticks.iter().find(|t| t.turn == 5).is_some_and(|t| t.current && t.length() == TICK_CURRENT));
        let all = Outline::of(&transcript(80, None), false).unwrap_or_else(|| panic!("an outline"));
        assert_eq!(all.ticks(0).len(), 80);
    }

    #[test]
    fn the_keys_stop_at_the_ends() {
        let outline = Outline::of(&transcript(8, None), false).unwrap_or_else(|| panic!("an outline"));
        assert_eq!((outline.step(5, true), outline.step(5, false)), (6, 4));
        assert_eq!((outline.step(7, true), outline.step(0, false)), (7, 0));
    }

    #[test]
    fn the_words_count_from_one() {
        let outline = Outline::of(&transcript(8, None), false).unwrap_or_else(|| panic!("an outline"));
        assert_eq!((outline.chip(5).as_str(), outline.title_line(5).as_str(), outline.count_words(5).as_str()), ("6/8", "Turn 6 of 8", "6 of 8"));
    }

    #[test]
    fn the_rail_shows_from_900() {
        assert!(rail_shows(900.0) && !rail_shows(899.0));
    }
}
