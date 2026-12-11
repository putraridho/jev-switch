//! The side chat, pure: a quick question asked beside the main chat without derailing it.
//! `/btw` (with a question or alone) or its key opens it; it reads the main chat as it stands
//! when you ask, can read files and search, and never edits, runs commands or adds to the main
//! transcript. One per session, kept until you clear it. Add to message is the only way an
//! answer reaches the main chat, and only as a quote in your box.

use super::transcript::{counted, ClockTime, Reply, Text, Transcript};

/// The command that opens it.
pub const COMMAND: &str = "/btw";
/// What `/btw` does, in the slash menu.
pub const ABOUT: &str = "Ask on the side. The answer doesn't go into this chat";
/// The argument `/btw` takes.
pub const HINT: &str = "a question, or nothing to open it";
/// The panel's head.
pub const TITLE: &str = "Side chat";
/// The line under the head.
pub const READS: &str = "Reads the main chat. Answers stay here and never go into it.";
/// The line under its box.
pub const LIMITS: &str = "Can read files and search. Can't edit, run commands or change the main chat.";
/// Its empty box.
pub const PLACEHOLDER: &str = "Ask on the side…";
/// The empty panel's heading.
pub const EMPTY: &str = "Ask without derailing the main chat.";
/// Its box's button.
pub const ASK: &str = "Ask";
/// The answer's actions.
pub const ADD_TO_MESSAGE: &str = "Add to message";
/// Copies the answer.
pub const COPY: &str = "Copy";
/// While the answer comes.
pub const ANSWERING: &str = "Answering";
/// A question no provider could take.
pub const FAILED: &str = "✗ Couldn't answer";
/// Asks the failed question again.
pub const TRY_AGAIN: &str = "Try again";
/// The rail's link while the panel is closed.
pub const OPEN: &str = "Open";
/// The most characters of the main chat a question carries (the oldest turns drop first).
pub const SNAPSHOT_CHARS: usize = 24_000;

/// The empty panel's line under the heading: who keeps working.
pub fn empty_note(working: Option<&str>) -> String {
    match working {
        Some(provider) => format!("{provider} keeps working while you ask. Nothing here reaches its context unless you add it to your message."),
        None => String::from("Nothing here reaches the main chat's context unless you add it to your message."),
    }
}

/// What `/btw …` asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Btw {
    /// Open the side chat with the cursor in its box.
    Open,
    /// Open it and ask this at once.
    Ask(String),
    /// Forget its questions.
    Clear,
}

impl Btw {
    /// What a message starting with `/btw` asks; `None` for any other message.
    pub fn of(text: &str) -> Option<Self> {
        let rest = text.trim_start().strip_prefix(COMMAND)?;
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return None;
        }
        Some(match rest.trim() {
            "" => Self::Open,
            "clear" => Self::Clear,
            question => Self::Ask(question.to_owned()),
        })
    }
}

/// What an answer cost, as the provider reported it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Cost {
    /// Tokens read fresh (the question, the snapshot, files) and written.
    pub new: u64,
    /// Tokens read from a warm cache.
    pub cached: u64,
}

impl Cost {
    /// "+0.3k new · 14.2k cached"; the cached part only when something was.
    pub fn label(self) -> String {
        if self.cached == 0 {
            format!("+{} new", short(self.new))
        } else {
            format!("+{} new · {} cached", short(self.new), short(self.cached))
        }
    }
}

/// 312 → "312", 1_840 → "1.8k", 14_200 → "14.2k", 120_000 → "120k".
fn short(tokens: u64) -> String {
    match tokens {
        0..=999 => tokens.to_string(),
        1_000..=99_999 => {
            let tenths = tokens.saturating_add(50) / 100;
            format!("{}.{}k", tenths / 10, tenths % 10)
        }
        _ => format!("{}k", tokens.saturating_add(500) / 1_000),
    }
}

/// A side answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    /// On its way.
    Waiting,
    /// Here it is.
    Answered {
        /// Who answered ("Claude").
        provider: Text,
        /// Its model ("Haiku 4.5").
        model: Text,
        /// The answer, Markdown-lite.
        text: String,
        /// What it cost.
        cost: Cost,
    },
    /// No provider could take it; why, in words.
    Failed(Text),
}

/// One question and its answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Exchange {
    /// What you asked.
    pub question: String,
    /// When you asked.
    pub at: ClockTime,
    /// The answer.
    pub answer: Answer,
}

/// Why a question was not asked; nothing changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NotAsked {
    /// Nothing to ask.
    Blank,
    /// The last question is still being answered.
    Busy,
}

/// A session's side chat. The aggregate root: everything changes through its methods.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SideChat {
    exchanges: Vec<Exchange>,
    open: bool,
}

impl SideChat {
    /// The questions and answers, oldest first.
    pub fn exchanges(&self) -> &[Exchange] {
        &self.exchanges
    }

    /// Whether the panel shows.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Shows the panel.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Hides the panel; its questions stay.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Opens it when closed, closes it when open.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Forgets every question.
    pub fn clear(&mut self) {
        self.exchanges.clear();
    }

    /// Whether an answer is on its way.
    pub fn waiting(&self) -> bool {
        self.exchanges.last().is_some_and(|exchange| exchange.answer == Answer::Waiting)
    }

    /// Asks `question` at `at`: the new exchange's index, waiting for its answer.
    pub fn ask(&mut self, question: &str, at: ClockTime) -> Result<usize, NotAsked> {
        let question = question.trim();
        if question.is_empty() {
            return Err(NotAsked::Blank);
        }
        if self.waiting() {
            return Err(NotAsked::Busy);
        }
        self.open = true;
        self.exchanges.push(Exchange { question: question.to_owned(), at, answer: Answer::Waiting });
        Ok(self.exchanges.len() - 1)
    }

    /// The answer to the question at `index` came; false (nothing changes) when there is no
    /// such question or it was answered already (a late answer after a clear).
    pub fn answered(&mut self, index: usize, answer: Answer) -> bool {
        match self.exchanges.get_mut(index) {
            Some(exchange) if exchange.answer == Answer::Waiting => {
                exchange.answer = answer;
                true
            }
            _ => false,
        }
    }

    /// Asks the failed question at `index` again: true when it waits again.
    pub fn retry(&mut self, index: usize) -> bool {
        match self.exchanges.get_mut(index) {
            Some(exchange) if matches!(exchange.answer, Answer::Failed(_)) => {
                exchange.answer = Answer::Waiting;
                true
            }
            _ => false,
        }
    }

    /// "2 questions"; empty when there are none.
    pub fn count_label(&self) -> String {
        if self.exchanges.is_empty() {
            String::new()
        } else {
            counted(u32::try_from(self.exchanges.len()).unwrap_or(u32::MAX), "question", "questions")
        }
    }

    /// The rail's first line while the panel is closed and holds questions.
    pub fn rail_line(&self) -> Option<String> {
        (!self.open && !self.exchanges.is_empty()).then(|| self.count_label())
    }
}

/// What Add to message puts in the main box: the answer as a quote, then a blank line for
/// your words.
pub fn quote(answer: &str) -> String {
    let mut out = String::from("> From the side chat:\n");
    for line in answer.trim().lines() {
        out.push_str(if line.is_empty() { ">" } else { "> " });
        out.push_str(line);
        out.push('\n');
    }
    out.push('\n');
    out
}

/// The main chat as the side question reads it: each turn's message and reply text, oldest
/// first, cut to the newest `limit` characters (whole turns, so nothing starts mid-sentence
/// unless one turn alone is longer).
pub fn snapshot(transcript: &Transcript, limit: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut used = 0usize;
    for turn in transcript.turns().iter().rev() {
        let mut part = format!("You: {}\n", turn.ask.text);
        if let Some(Reply { provider, body, .. }) = &turn.reply {
            if !body.trim().is_empty() {
                part.push_str(&format!("{provider}: {}\n", body.trim()));
            }
        }
        if used.saturating_add(part.len()) > limit {
            if parts.is_empty() {
                let cut: String = part.chars().rev().take(limit).collect::<Vec<_>>().into_iter().rev().collect();
                parts.push(format!("…{cut}"));
            }
            break;
        }
        used = used.saturating_add(part.len());
        parts.push(part);
    }
    parts.reverse();
    parts.join("\n")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::domain::transcript::{Message, Route, SessionHead, SessionId, Turn, TurnId};

    #[test]
    fn btw_opens_asks_or_clears() {
        assert_eq!(Btw::of("/btw"), Some(Btw::Open));
        assert_eq!(Btw::of("  /btw   "), Some(Btw::Open));
        assert_eq!(Btw::of("/btw what does this do?"), Some(Btw::Ask("what does this do?".into())));
        assert_eq!(Btw::of("/btw clear"), Some(Btw::Clear));
        assert_eq!(Btw::of("/btwx"), None);
        assert_eq!(Btw::of("by the way /btw"), None);
    }

    #[test]
    fn a_question_waits_one_at_a_time() {
        let mut side = SideChat::default();
        assert_eq!(side.ask("  ", ClockTime::default()), Err(NotAsked::Blank));
        assert!(!side.is_open());
        let first = side.ask("What resolves?", ClockTime::default()).unwrap();
        assert!(side.is_open() && side.waiting());
        assert_eq!(side.ask("And then?", ClockTime::default()), Err(NotAsked::Busy));
        let answer = Answer::Answered { provider: "Claude".into(), model: "Haiku 4.5".into(), text: "A boolean.".into(), cost: Cost { new: 312, cached: 14_200 } };
        assert!(side.answered(first, answer.clone()));
        assert!(!side.answered(first, answer), "an answer lands once");
        assert!(!side.waiting());
        assert_eq!(side.count_label(), "1 question");
    }

    #[test]
    fn a_failed_question_can_be_asked_again() {
        let mut side = SideChat::default();
        let at = side.ask("Why?", ClockTime::default()).unwrap();
        assert!(!side.retry(at), "only a failed one");
        side.answered(at, Answer::Failed("No provider has room until 3:10 PM.".into()));
        assert!(side.retry(at));
        assert!(side.waiting());
    }

    #[test]
    fn the_rail_line_shows_only_while_closed_with_questions() {
        let mut side = SideChat::default();
        assert_eq!(side.rail_line(), None);
        side.ask("One", ClockTime::default()).unwrap();
        assert_eq!(side.rail_line(), None, "open");
        side.close();
        assert_eq!(side.rail_line().as_deref(), Some("1 question"));
        side.clear();
        assert_eq!(side.rail_line(), None);
    }

    #[test]
    fn the_cost_says_new_and_cached() {
        assert_eq!(Cost { new: 312, cached: 14_200 }.label(), "+312 new · 14.2k cached");
        assert_eq!(Cost { new: 1_840, cached: 0 }.label(), "+1.8k new");
        assert_eq!(Cost { new: 120_000, cached: 0 }.label(), "+120k new");
    }

    #[test]
    fn an_answer_is_quoted_with_room_for_your_words() {
        assert_eq!(quote("A boolean.\n\nTrue on confirm."), "> From the side chat:\n> A boolean.\n>\n> True on confirm.\n\n");
    }

    fn transcript(bodies: &[(&str, &str)]) -> Transcript {
        let head = SessionHead { id: SessionId(1), title: None, started: None, folder: "~/src/app".into() };
        let turns = bodies
            .iter()
            .enumerate()
            .map(|(i, (ask, body))| {
                let mut reply = Reply::routed(Route { provider: "Codex".into(), model: "gpt".into(), why: "".into() }, Default::default());
                reply.body = (*body).to_owned();
                Turn { id: TurnId(i as u64 + 1), ask: Message { text: (*ask).into(), at: Default::default() }, reply: Some(reply) }
            })
            .collect();
        Transcript::with_turns(head, turns)
    }

    #[test]
    fn the_snapshot_keeps_the_newest_whole_turns() {
        let t = transcript(&[("first", "one"), ("second", "two")]);
        assert_eq!(snapshot(&t, 1_000), "You: first\nCodex: one\n\nYou: second\nCodex: two\n");
        let cut = snapshot(&t, 30);
        assert!(cut.contains("second") && !cut.contains("first"), "{cut}");
        let long = transcript(&[("x", &"y".repeat(100))]);
        assert!(snapshot(&long, 20).starts_with('…'));
    }
}
