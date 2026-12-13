//! The conversation: turns at every width, long turns, empty and streaming.
//!
//! [`ConversationModel::build`] turns the transcript into what is drawn (every string worded
//! and shared) once per change; [`turns`] and [`welcome`] draw it each frame without
//! formatting anything. Numbers follow `ChatFluid.tsx`: a turn's speaker sits in a 120 px
//! gutter when the column is 640 or wider, else above the turn; steps are 13/22, shell rows
//! DM Mono 13 on the chip, body 16/26 (15/24 compact).

use std::rc::Rc;

use gpui::{
    div, font, App, ClipboardItem, Window, ElementId, linear_color_stop, linear_gradient, prelude::*, Div, FontWeight, Hsla, SharedString, StyledText,
    TextRun, UnderlineStyle,
};
use waffle::px;
use waffle::text::{line_counts, serif, tracked};
use waffle::motion::Enter;
use waffle::{face, root_font, Waffle};

use super::arrivals::{Arrivals, Part};
use super::media_row::{self, MediaCtx};
use super::notices;
use super::reroute::{self, NoteModel, OnOffer};
use super::rewinding::{self, Marks, OnTurn};
use super::rich::{self, RichModel, RichSizes};
use waffle::select::{Scope, Selectable};
use crate::domain::rich::{direction_of, Direction, Document};
use crate::domain::layout::{ChatLayout, GUTTER};
use crate::domain::media::Item;
use crate::domain::outcomes::{self, Act, NoRoute, StatusLine};
use crate::domain::thoughts::Unfolded;
use crate::domain::transcript::{elapsed, Message, Outcome, PlanShare, Reply, ReplyState, SentFile, Step, Tone, Transcript, TurnId};
use crate::domain::welcome;

// ---------- inline text ----------

/// How a run of inline text is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mark {
    /// Body text.
    Plain,
    /// `code`: DM Mono at 90% on the chip.
    Code,
    /// A path or link: italic, underlined.
    Path,
    /// Bold.
    Bold,
}

/// A thin space (about 3 px at body size): the chip's side padding.
const CHIP_PAD: &str = "\u{2009}";

/// A line of text with its marks, parsed once: the text without its markers and the byte
/// length of each run.
#[derive(Clone, Debug)]
pub struct Inline {
    text: SharedString,
    runs: Rc<[(usize, Mark)]>,
}

impl Inline {
    /// Reads Markdown-lite: `` `code` ``, `_path_` (at word edges), `**bold**`.
    pub fn parse(source: &str) -> Self {
        let mut text = String::with_capacity(source.len());
        let mut runs: Vec<(usize, Mark)> = Vec::new();
        let mut push = |piece: &str, mark: Mark, text: &mut String| {
            if piece.is_empty() {
                return;
            }
            text.push_str(piece);
            match runs.last_mut() {
                Some((len, last)) if *last == mark => *len += piece.len(),
                _ => runs.push((piece.len(), mark)),
            }
        };
        let mut rest = source;
        while !rest.is_empty() {
            let next = [("`", "`", Mark::Code), ("**", "**", Mark::Bold), ("_", "_", Mark::Path)]
                .into_iter()
                .filter_map(|(open, close, mark)| {
                    let start = find_opening(rest, open, mark)?;
                    let body = start + open.len();
                    let end = find_closing(&rest[body..], close, mark)? + body;
                    Some((start, body, end, end + close.len(), mark))
                })
                .min_by_key(|(start, ..)| *start);
            match next {
                Some((start, body, end, after, mark)) => {
                    push(&rest[..start], Mark::Plain, &mut text);
                    if mark == Mark::Code {
                        // The design's chip pads 4 px a side: a thin space inside each edge.
                        push(CHIP_PAD, mark, &mut text);
                        push(&rest[body..end], mark, &mut text);
                        push(CHIP_PAD, mark, &mut text);
                    } else {
                        push(&rest[body..end], mark, &mut text);
                    }
                    rest = &rest[after..];
                }
                None => {
                    push(rest, Mark::Plain, &mut text);
                    rest = "";
                }
            }
        }
        Self { text: text.into(), runs: runs.into() }
    }

    /// The text without markers.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// The runs: byte length and mark.
    pub fn runs(&self) -> &[(usize, Mark)] {
        &self.runs
    }

    /// The text drawn in `color`, bold runs at `bold`.
    pub(super) fn styled(&self, color: Hsla, t: &Waffle) -> StyledText {
        let runs = self
            .runs
            .iter()
            .map(|&(len, mark)| {
                let base = root_font();
                let (font, background, underline) = match mark {
                    Mark::Plain => (base, None, None),
                    Mark::Bold => (gpui::Font { weight: FontWeight::BOLD, ..base }, None, None),
                    Mark::Code => (font(face::MONO_90), Some(t.chip), None),
                    Mark::Path => (base.italic(), None, Some(UnderlineStyle { thickness: px(1.0), color: Some(color), wavy: false })),
                };
                TextRun { len, font, color, background_color: background, underline, strikethrough: None }
            })
            .collect();
        StyledText::new(self.text.clone()).with_runs(runs)
    }
}

/// Where an opening marker starts: a path's underscore only at a word's start.
fn find_opening(text: &str, open: &str, mark: Mark) -> Option<usize> {
    let mut from = 0;
    while let Some(found) = text[from..].find(open).map(|i| i + from) {
        let before = text[..found].chars().next_back();
        if mark != Mark::Path || before.is_none_or(|c| c.is_whitespace() || c == '(') {
            return Some(found);
        }
        from = found + open.len();
    }
    None
}

/// Where a closing marker starts in `text` (after the opening): a path's underscore only at
/// a word's end.
fn find_closing(text: &str, close: &str, mark: Mark) -> Option<usize> {
    let mut from = 0;
    while let Some(found) = text[from..].find(close).map(|i| i + from) {
        let after = text[found + close.len()..].chars().next();
        if found > 0 && (mark != Mark::Path || after.is_none_or(|c| c.is_whitespace() || ".,;:)!?".contains(c))) {
            return Some(found);
        }
        from = found + close.len();
    }
    None
}

// ---------- the model ----------

/// A step row or a shell row, worded.
#[derive(Clone, Debug)]
pub enum StepModel {
    /// "→ Read  2 files · searched 1   ✓".
    Row {
        /// The verb.
        verb: &'static str,
        /// The detail.
        detail: SharedString,
        /// Whether the detail is a path.
        path: bool,
        /// Faint words after the detail (the router's reason); dropped when narrow.
        meta: Option<SharedString>,
        /// The status at the end.
        status: Option<(SharedString, Tone)>,
        /// Line counts at the end, with "›".
        lines: Option<(u32, u32)>,
    },
    /// A note among the steps: "■ Claude hit its 5-hour limit mid-turn · back at 4:10 PM".
    Note(SharedString),
    /// A reroute: "↷ Codex's sandbox has no network here, so Claude took the turn."
    Reroute(NoteModel),
    /// A command on the chip.
    Shell {
        /// The command.
        line: SharedString,
        /// Its status.
        status: SharedString,
        /// The status's tone.
        tone: Tone,
    },
}

/// A reply, worded.
#[derive(Clone, Debug)]
pub struct ReplyModel {
    /// The provider, in serif.
    pub provider: SharedString,
    /// The model, uppercase.
    pub model: SharedString,
    /// "2:18 PM".
    pub at: SharedString,
    /// "SONNET 5.5 · 2:18 PM" (the stacked speaker line).
    pub tag: SharedString,
    /// The steps.
    pub steps: Vec<StepModel>,
    /// The body's blocks.
    pub body: RichModel,
    /// The closing line and the thoughts link (folded and unfolded wording), once answered.
    pub closing: Option<(SharedString, Option<(SharedString, SharedString)>)>,
    /// What it thought, a thought each, for the link to unfold.
    pub thoughts: Vec<SharedString>,
    /// What the closing line's Copy puts on the clipboard: the answer as written (Markdown),
    /// empty while it streams or when it wrote nothing.
    pub copy: SharedString,
    /// How it ended, for the notices (failed, stopped, refused, limit).
    pub outcome: Option<Outcome>,
    /// The line under a reply that did not finish, with its buttons.
    pub status: Option<StatusLine>,
    /// The card drawn in place of the reply when no provider could take the turn.
    pub card: Option<NoRoute>,
    /// The way forward under an answer that stands after a reroute.
    pub offer: Option<crate::domain::reroute::Offer>,
    /// The pictures and videos the reply mentions, drawn after its text.
    pub media: Rc<[Item]>,
}

/// One turn, worded.
#[derive(Clone, Debug)]
pub struct TurnModel {
    /// Its identity in the session.
    pub id: TurnId,
    /// What you sent.
    pub ask: Inline,
    /// What you sent when it runs right to left: laid out like a reply's paragraphs, since
    /// plain text measures right-to-left runs backwards (UI-17).
    pub ask_rtl: Option<RichModel>,
    /// When.
    pub at: SharedString,
    /// The reply.
    pub reply: Option<ReplyModel>,
    /// The files the message carries, drawn under its text.
    pub sent: Rc<[Item]>,
}

/// The streaming row under a live turn: "Thinking", the latest thought, the time.
#[derive(Clone, Debug)]
pub struct ThinkingModel {
    /// The latest thought.
    pub thought: SharedString,
    /// "2m 32s".
    pub elapsed: SharedString,
}

/// The welcome of a new session.
#[derive(Clone, Debug)]
pub struct WelcomeModel {
    /// "Each turn goes to … are ready."
    pub line: SharedString,
}

/// One row of the conversation's list: what each list item draws.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Row {
    /// Turn `n`'s message.
    Ask(usize),
    /// Turn `n`'s reply.
    Reply(usize),
    /// The streaming row.
    Thinking,
    /// The welcome.
    Welcome,
    /// The rewind point before turn `n`.
    Cut(usize),
    /// What a rewind left: the dashed row.
    Rewound,
    /// What an undo left.
    Undone,
    /// The note at the start of a fork.
    Forked,
    /// The divider a compacting left after the last turn.
    Compacted,
}

/// What the conversation draws, built once per change of the transcript or the layout.
#[derive(Clone, Debug)]
pub struct ConversationModel {
    /// The turns, oldest first.
    pub turns: Vec<TurnModel>,
    /// The streaming row, while a turn is live.
    pub thinking: Option<ThinkingModel>,
    /// The welcome, when there are no turns.
    pub welcome: Option<WelcomeModel>,
    /// The last compacting and whether it can still be undone: its divider stands after the turns.
    pub compacted: Option<(crate::domain::context::Compacted, bool)>,
    /// What the turns were worded for: the column (narrow or not), the clock and the providers
    /// that were ready. [`Self::rebuild`] keeps a turn only when these are the same.
    worded_for: (bool, bool, Vec<String>),
}

impl ConversationModel {
    /// Words `transcript` for a column that is `narrow` or not, on a 24-hour clock or not;
    /// `ready` names the providers that can take a turn (for the welcome); `no_route` is the card
    /// for the newest turn when no provider could take it.
    pub fn build(transcript: &Transcript, narrow: bool, h24: bool, ready: &[&str], no_route: Option<&NoRoute>) -> Self {
        Self::rebuild(None, transcript, narrow, h24, ready, no_route).0
    }

    /// [`Self::build`], keeping each turn of `before` (the model `earlier` was worded into)
    /// that did not change, when it was worded for the same column, clock and ready providers: a streamed word rewords only the live
    /// turn, not the whole session. Also says, per turn, whether it was kept, which is what
    /// [`changed_rows`] needs to measure only the rows that moved.
    pub fn rebuild(
        before: Option<(&Transcript, &Self)>,
        transcript: &Transcript,
        narrow: bool,
        h24: bool,
        ready: &[&str],
        no_route: Option<&NoRoute>,
    ) -> (Self, Vec<bool>) {
        let newest = transcript.turns().len().saturating_sub(1);
        let folder = media_row::working_folder(&transcript.head().folder);
        let worded_for = (narrow, h24, ready.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>());
        let keepable = before.filter(|(earlier, model)| earlier.head() == transcript.head() && model.worded_as(narrow, h24, ready));
        let mut kept = Vec::with_capacity(transcript.turns().len());
        let turns = transcript
            .turns()
            .iter()
            .enumerate()
            .map(|(n, turn)| {
                // Only the newest turn may hold the no-route card, so keep an unchanged turn when
                // its attachments and no-route card also match.
                let expected_card = (n == newest)
                    .then_some(no_route)
                    .flatten()
                    .filter(|_| turn.reply.as_ref().is_some_and(|r| matches!(r.state, ReplyState::Done(Outcome::NoRoute { .. }))));
                let same = keepable.and_then(|(earlier, model)| {
                    if earlier.turns().get(n) != Some(turn) || earlier.files(turn.id) != transcript.files(turn.id) {
                        return None;
                    }
                    let old = model.turns.get(n)?;
                    let old_card = old.reply.as_ref().and_then(|r| r.card.as_ref());
                    (old_card == expected_card).then_some(old)
                });
                kept.push(same.is_some());
                match same {
                    Some(model) => model.clone(),
                    None => TurnModel {
                        id: turn.id,
                        ask: ask(&turn.ask),
                        ask_rtl: (direction_of(&turn.ask.text) == Direction::Rtl).then(|| RichModel::new(&Document::parse(&turn.ask.text))),
                        at: turn.ask.at.label(h24).into(),
                        reply: turn.reply.as_ref().map(|reply| ReplyModel { media: media_row::reply_items(&reply.body, &folder), ..reply_model(reply, narrow, h24, ready, no_route.filter(|_| n == newest)) }),
                        sent: transcript.files(turn.id).iter().map(sent_item).collect(),
                    },
                }
            })
            .collect();
        let thinking = transcript.live().and_then(|turn| turn.reply.as_ref()).and_then(|reply| match &reply.state {
            // A command waiting for you shows on its row; nothing is thinking.
            ReplyState::Streaming { .. } if reply.is_waiting() => None,
            ReplyState::Streaming { thought, elapsed: took } => Some(ThinkingModel {
                thought: thought.as_deref().map(|t| SharedString::from(t.to_owned())).unwrap_or_default(),
                elapsed: elapsed(*took).into(),
            }),
            ReplyState::Done(_) => None,
        });
        let welcome = transcript.is_empty().then(|| WelcomeModel { line: welcome::line(ready).into() });
        (Self { turns, thinking, welcome, compacted: None, worded_for }, kept)
    }

    /// Whether its turns were worded for this column, clock and set of ready providers.
    pub fn worded_as(&self, narrow: bool, h24: bool, ready: &[&str]) -> bool {
        let (was_narrow, was_h24, was_ready) = &self.worded_for;
        *was_narrow == narrow && *was_h24 == h24 && was_ready.iter().map(String::as_str).eq(ready.iter().copied())
    }

    /// The list's rows, top to bottom.
    pub fn rows(&self) -> Vec<Row> {
        self.rows_with(&Marks::default())
    }

    /// The rows with what rewind, undo and fork add between the turns.
    pub fn rows_with(&self, marks: &Marks) -> Vec<Row> {
        if self.welcome.is_some() {
            return vec![Row::Welcome];
        }
        let mut rows = Vec::with_capacity(self.turns.len() * 2 + 4);
        if marks.notes.forked.is_some() {
            // The note stands at the end of the copied turns, as the design draws it.
        }
        for (n, turn) in self.turns.iter().enumerate() {
            if marks.cut.as_ref().is_some_and(|(at, _)| *at == n) {
                rows.push(Row::Cut(n));
            }
            rows.push(Row::Ask(n));
            if turn.reply.is_some() {
                rows.push(Row::Reply(n));
            }
        }
        if self.compacted.is_some() {
            rows.push(Row::Compacted);
        }
        if self.thinking.is_some() {
            rows.push(Row::Thinking);
        }
        if marks.notes.undone.is_some() {
            rows.push(Row::Undone);
        }
        if marks.notes.rewound.is_some() {
            rows.push(Row::Rewound);
        }
        if marks.notes.forked.is_some() {
            rows.push(Row::Forked);
        }
        rows
    }
}

/// The rows the list must measure again when its rows go from `before` to `after`: the range
/// of `before` to replace and how many rows of `after` take its place. A row is unchanged
/// when it stands in both at the same place and draws the same thing: a turn's rows when
/// `kept` says the turn was kept, the notes and dividers always (what they draw is part of
/// the cache key), the streaming row never. Rows before the first change and after the last
/// keep their measured heights.
pub fn changed_rows(before: &[Row], after: &[Row], kept: &[bool]) -> (std::ops::Range<usize>, usize) {
    let same = |a: &Row, b: &Row| {
        a == b
            && match *a {
                Row::Ask(n) | Row::Reply(n) | Row::Cut(n) => kept.get(n).copied().unwrap_or(false),
                Row::Thinking => false,
                Row::Welcome | Row::Rewound | Row::Undone | Row::Forked | Row::Compacted => true,
            }
    };
    let head = before.iter().zip(after).take_while(|(a, b)| same(a, b)).count();
    let room = before.len().min(after.len()) - head;
    let tail = before.iter().rev().zip(after.iter().rev()).take(room).take_while(|(a, b)| same(a, b)).count();
    (head..before.len() - tail, after.len() - head - tail)
}

/// How `ListState` updates from `before` to `after` without blowing away the scroll position
/// inside rows whose identity did not change (for example, a long reply streaming while the
/// reader is scrolled up inside it).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListPatch {
    /// Existing rows at unchanged indices (before `splice`) to remeasure in place.
    pub remeasure_head: std::ops::Range<usize>,
    /// Structural replacement range in `before`, and how many rows from `after` replace it.
    pub splice: (std::ops::Range<usize>, usize),
    /// Existing rows shifted to their new indices (after `splice`) to remeasure in place.
    pub remeasure_tail: std::ops::Range<usize>,
}

/// Plans the minimal `remeasure_items` and `splice` calls for [`changed_rows`].
pub fn list_patch(before: &[Row], after: &[Row], kept: &[bool]) -> ListPatch {
    let (range, count) = changed_rows(before, after, kept);
    let (head, before_end, after_end) = (range.start, range.end, range.start + count);
    let same_head = before[head..before_end].iter().zip(&after[head..after_end]).take_while(|(a, b)| a == b).count();
    let mid_start = head + same_head;
    let same_tail = before[mid_start..before_end].iter().rev().zip(after[mid_start..after_end].iter().rev()).take_while(|(a, b)| a == b).count();
    let splice_end = before_end - same_tail;
    let splice_count = after_end - same_tail - mid_start;
    ListPatch {
        remeasure_head: head..mid_start,
        splice: (mid_start..splice_end, splice_count),
        remeasure_tail: (after_end - same_tail)..after_end,
    }
}

/// A file a message carried, as its chip or picture under the message: named as the tray named
/// it, its kind from the file itself, with the size and lines the tray knew.
fn sent_item(file: &SentFile) -> Item {
    let mut item = Item::new(std::sync::Arc::clone(&file.path), None);
    item.name = std::sync::Arc::clone(&file.name);
    item.facts.size = file.bytes.map(crate::domain::attachment::Bytes);
    item.facts.lines = file.lines;
    item
}

fn ask(message: &Message) -> Inline {
    Inline::parse(&message.text)
}

fn reply_model(reply: &Reply, narrow: bool, h24: bool, ready: &[&str], no_route: Option<&NoRoute>) -> ReplyModel {
    let steps = reply
        .steps
        .iter()
        .map(|step| match step {
            Step::Route(route) => StepModel::Row {
                verb: step.verb(),
                detail: format!("{} · {}", route.provider, route.model).into(),
                path: false,
                meta: (!narrow).then(|| route.why.to_string().into()),
                status: None,
                lines: None,
            },
            Step::Read(reading) => {
                let (status, tone) = reading.status(narrow);
                StepModel::Row {
                    verb: step.verb(),
                    detail: reading.detail(narrow).into(),
                    path: false,
                    meta: None,
                    status: Some((status.into(), tone)),
                    lines: None,
                }
            }
            Step::Edit { path, added, removed } => StepModel::Row {
                verb: step.verb(),
                detail: path.to_string().into(),
                path: true,
                meta: None,
                status: None,
                lines: Some((*added, *removed)),
            },
            Step::EditWaiting { path } => StepModel::Row {
                verb: step.verb(),
                detail: path.to_string().into(),
                path: true,
                meta: None,
                status: Some((crate::domain::transcript::WAITING_FOR_YOU.into(), Tone::Wait)),
                lines: None,
            },
            Step::ToolWaiting { call } => StepModel::Row {
                verb: step.verb(),
                detail: call.to_string().into(),
                path: false,
                meta: None,
                status: Some((crate::domain::transcript::WAITING_FOR_YOU.into(), Tone::Wait)),
                lines: None,
            },
            Step::Failover { note, .. } => StepModel::Note(note.to_string().into()),
            Step::Reroute(reroute) => StepModel::Reroute(NoteModel::of(reroute)),
            Step::Run(command) => StepModel::Shell { line: command.line.to_string().into(), status: command.status(narrow).into(), tone: command.tone() },
        })
        .collect();
    let at = reply.at.label(h24);
    let model = reply.model.to_uppercase();
    let (closing, outcome) = match &reply.state {
        ReplyState::Done(outcome) => {
            let link = outcome.thoughts_link(false).zip(outcome.thoughts_link(true)).map(|(folded, open)| (folded.into(), open.into()));
            let earlier: Vec<&PlanShare> = reply.steps.iter().filter_map(|step| if let Step::Failover { spent, .. } = step { Some(spent) } else { None }).collect();
            let split = reply.steps.iter().find_map(|step| match (step, outcome) {
                (Step::Reroute(reroute), Outcome::Answered { worked, .. }) => reroute.split(*worked),
                _ => None,
            });
            let closing = outcome.closing_after(&earlier).map(|line| match (&split, line.find(" · ")) {
                (Some(split), Some(at)) => format!("{} · {split}{}", &line[..at], &line[at..]),
                _ => line,
            });
            (closing.map(|line| (line.into(), link)), Some(outcome.clone()))
        }
        ReplyState::Streaming { .. } => (None, None),
    };
    // The card stands in for the reply when nothing could take the turn and the adapter can say why.
    let card = no_route.is_some() && matches!(reply.state, ReplyState::Done(Outcome::NoRoute { .. }));
    let text = crate::domain::media::without_media_lines(&reply.body);
    ReplyModel {
        provider: reply.provider.to_string().into(),
        tag: format!("{model} · {at}").into(),
        model: model.into(),
        at: at.into(),
        steps,
        body: RichModel::new(&Document::parse(&text)),
        closing,
        thoughts: reply.thoughts.iter().map(|thought| SharedString::from(thought.to_string())).collect(),
        copy: if matches!(reply.state, ReplyState::Done(_)) { text.trim().to_owned().into() } else { SharedString::default() },
        outcome,
        status: outcomes::status_of(reply, ready).filter(|_| !card),
        card: card.then(|| no_route.cloned()).flatten(),
        offer: reply.steps.iter().find_map(|step| match step {
            Step::Reroute(reroute) if reroute.first_answer_stands() => reroute.offer.clone(),
            _ => None,
        }),
        media: Rc::from(Vec::new()),
    }
}

// ---------- drawing ----------

fn tone_color(tone: Tone, t: &Waffle) -> Hsla {
    match tone {
        Tone::Neutral => t.muted,
        Tone::Ok => t.added,
        Tone::Fail => t.alert,
        Tone::Wait => t.stale,
    }
}

/// The conversation's pane among the selectable text.
const PANE: u32 = 1;

/// Where a turn's message reads among the selectable text: before its reply.
fn ask_scope(turn: TurnId) -> Scope {
    Scope { pane: PANE, order: turn.0.saturating_mul(2) }
}

/// Where a turn's reply reads among the selectable text.
fn reply_scope(turn: TurnId) -> Scope {
    Scope { pane: PANE, order: turn.0.saturating_mul(2).saturating_add(1) }
}

/// Body text at the layout's size.
fn body(layout: &ChatLayout) -> Div {
    div().text_size(px(layout.body)).line_height(px(layout.line))
}

/// Your message: on the chip, r 8; "You" and the time in the gutter (14/600, 12 faint), or
/// above the text (13/600 and the time flush right).
fn you(turn: &TurnModel, view: &View, layout: &ChatLayout, window: &Window, t: &Waffle) -> Div {
    // The files the message carries sit under its text (or alone when no text was sent).
    let sent = media_row::sent_row(&turn.sent, &view.media, &SharedString::from(format!("sent-{}", turn.id.0)), t);
    let text = if turn.ask.text().is_empty() && sent.is_some() {
        div().flex_1().min_w_0().flex().flex_col().children(sent)
    } else {
        let prompt = match &turn.ask_rtl {
            Some(rich) => rich::column(&SharedString::from(format!("ask-{}", turn.id.0)), Some(ask_scope(turn.id)), rich, RichSizes::of(layout), window, t).flex_1().min_w_0(),
            None => body(layout).flex_1().min_w_0().child(Selectable::new(ask_scope(turn.id).key(0, 0), turn.ask.text().clone(), turn.ask.styled(t.ink, t), rich::highlight(t))),
        };
        if sent.is_some() {
            div().flex_1().min_w_0().flex().flex_col().gap(px(12.0)).child(prompt).children(sent)
        } else {
            prompt
        }
    };
    let card = div().bg(t.chip).rounded(px(8.0));
    if layout.gutter() {
        card.flex().py(px(14.0)).px(px(16.0))
            .child(
                div().w(px(GUTTER)).flex_none().flex().flex_col().gap(px(2.0))
                    .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("You"))
                    .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.faint).child(turn.at.clone())),
            )
            .child(text)
    } else {
        card.flex().flex_col().gap(px(4.0)).pt(px(10.0)).px(px(12.0)).pb(px(12.0))
            .child(
                div().flex().justify_between().items_baseline()
                    .child(div().text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child("You"))
                    .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.faint).child(turn.at.clone())),
            )
            .child(text)
    }
}

/// A step row: "→", the verb (600, 44 wide), the detail, the meta faint (cut with "…"), the
/// status flush right. 13/22, gap 10.
fn step_row(step: &StepModel, turn: TurnId, view: &View, layout: &ChatLayout, t: &Waffle) -> Div {
    match step {
        StepModel::Row { verb, detail, path, meta, status, lines } => {
            let detail_el = if *path {
                div().italic().underline().child(detail.clone())
            } else {
                div().child(detail.clone())
            };
            div().flex().items_baseline().gap(px(10.0)).text_size(px(13.0)).line_height(px(22.0))
                .child(div().flex_none().text_color(t.faint).child("→"))
                .child(div().flex_none().w(px(44.0)).font_weight(FontWeight::SEMIBOLD).child(*verb))
                .child(
                    div().flex().flex_1().min_w_0().overflow_hidden().whitespace_nowrap()
                        // A long path shrinks to "…" before the counts do, and the reason ends with "…" rather than mid-word.
                        .child(detail_el.flex_initial().min_w_0().overflow_hidden().text_ellipsis())
                        .children(meta.clone().map(|meta| div().flex_1().min_w_0().truncate().pl(px(4.0)).text_color(t.faint).child(meta))),
                )
                .children(status.clone().map(|(status, tone)| {
                    div().flex_none().whitespace_nowrap().text_color(tone_color(tone, t)).when(tone == Tone::Fail, |s| s.font_weight(FontWeight::SEMIBOLD)).child(status)
                }))
                .children(lines.map(|(added, removed)| {
                    line_counts(added, removed, t).gap(px(4.0)).child(div().text_size(px(12.0)).text_color(t.muted).child("›"))
                }))
        }
        StepModel::Note(text) => notices::note_row(text.clone(), outcomes::Tone::Fail, t),
        StepModel::Reroute(note) => reroute::note_row(note, turn, view.asides.is_open(turn), Rc::clone(&view.on_aside), t),
        StepModel::Shell { line, status, tone } => {
            let wait = *tone == Tone::Wait;
            div().flex().items_baseline().gap(px(10.0)).mt(px(4.0)).py(px(7.0)).px(px(12.0)).rounded(px(6.0)).bg(t.chip)
                .font_family(face::MONO).text_size(px(if layout.compact() { 12.0 } else { 13.0 })).line_height(px(18.0))
                .child(div().flex_none().text_color(t.faint).child("$"))
                .child(div().flex_1().min_w_0().truncate().child(line.clone()))
                .child(
                    div().flex_none().whitespace_nowrap().text_color(tone_color(*tone, t))
                        .when(*tone == Tone::Fail, |s| s.font_weight(FontWeight::SEMIBOLD))
                        .when(wait, |s| s.font_family(face::SANS).text_size(px(12.0)))
                        .child(status.clone()),
                )
        }
    }
}

/// What pressing a "n thoughts ›" link does, given the turn.
pub type OnThoughts = Rc<dyn Fn(TurnId, &mut Window, &mut App)>;

/// What the rows answer to besides the model: which thoughts are unfolded, and what pressing
/// a "n thoughts ›" link does.
#[derive(Clone)]
pub struct View {
    /// The turns whose thoughts are open.
    pub unfolded: Rc<Unfolded>,
    /// A thoughts link was pressed.
    pub on_thoughts: OnThoughts,
    /// The turns whose reroute note is open.
    pub asides: Rc<Unfolded>,
    /// A reroute note was pressed.
    pub on_aside: OnThoughts,
    /// The way forward under a rerouted answer was pressed.
    pub on_offer: OnOffer,
    /// A control in the transcript was pressed.
    pub on_turn: OnTurn,
    /// A button under a turn's status line was pressed.
    pub on_status: OnStatus,
    /// What rewind, undo and fork add to the turns.
    pub marks: Rc<Marks>,
    /// "Read the summary" or "Undo" on the compacting divider was pressed.
    pub on_compacted: OnCompacted,
    /// A starting point on the welcome was pressed.
    pub on_suggestion: OnSuggestion,
    /// What opens the preview, and what each picture looks like.
    pub media: MediaCtx,
    /// When each part arrived, so what just arrived rises in.
    pub arrivals: Rc<std::cell::RefCell<Arrivals>>,
}

impl View {
    /// `element` part way into its rise when `part` just arrived; as it is otherwise.
    fn rising(&self, part: Part, element: Div) -> Div {
        let progress = self.arrivals.borrow().progress(part, std::time::Instant::now());
        Enter::Row.part_way(element, progress, 0.0)
    }
}

/// A button under a turn's status line was pressed: the turn, the act, and the line's words
/// (what "Copy details" copies).
pub type OnStatus = Rc<dyn Fn(TurnId, Act, SharedString, &mut Window, &mut App)>;

/// A starting point on the welcome was pressed: its words.
pub type OnSuggestion = Rc<dyn Fn(&'static str, &mut Window, &mut App)>;

/// A control on the compacting divider was pressed: whether it is Undo.
pub type OnCompacted = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The closing line: 12/16 faint, then the thoughts link muted and underlined, wrapping. The
/// link folds and unfolds the thoughts under it (a rule at their start, 13/20 italic muted).
fn closing(turn: &TurnModel, reply: &ReplyModel, view: &View, t: &Waffle) -> Option<Div> {
    let (line, link) = reply.closing.as_ref()?;
    let id = turn.id;
    let open = view.unfolded.is_open(id);
    let link = link.as_ref().map(|(folded, unfolded)| {
        let on_thoughts = Rc::clone(&view.on_thoughts);
        div().id(ElementId::Integer(id.0)).text_color(t.muted).underline().cursor_pointer().child(if open { unfolded.clone() } else { folded.clone() })
            .on_click(move |_, window, cx| on_thoughts(id, window, cx))
    });
    // Copy the whole answer, as written: the text on screen cannot be selected.
    let copy = (!reply.copy.is_empty()).then(|| {
        let text = reply.copy.clone();
        div().id(SharedString::from(format!("copy-{}", id.0))).text_color(t.muted).underline().cursor_pointer().child(rich::COPY)
            .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.to_string())))
    });
    let dot = (copy.is_some() && link.is_some()).then(|| div().child("·"));
    let list = (open && !reply.thoughts.is_empty()).then(|| {
        div().flex().flex_col().gap(px(8.0)).mt(px(8.0)).pl(px(16.0)).border_l_1().border_color(t.rule).text_size(px(13.0)).line_height(px(20.0)).italic().text_color(t.muted)
            .children(reply.thoughts.iter().map(|thought| div().child(thought.clone())))
    });
    Some(
        div().flex().flex_col()
            .child(div().flex().flex_wrap().items_center().gap(px(6.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(t.faint).child(div().min_w_0().child(line.clone())).children(link).children(dot).children(copy))
            .children(list),
    )
}

/// A reply: the speaker in the gutter (serif 28/30, the model 11 tracked, the time), or
/// above the turn; then the steps, the body and the closing line, 14 apart (10 stacked).
fn reply(turn: &TurnModel, reply: &ReplyModel, view: &View, layout: &ChatLayout, window: &Window, t: &Waffle) -> Div {
    if let Some(card) = &reply.card {
        let enter = waffle::motion::Arrive::arrive(notices::no_route_card(card, layout.compact(), t), SharedString::from(format!("no-route-enter-{}", turn.id.0)), waffle::motion::Enter::Menu { from_above: false });
        return div().child(enter);
    }
    let content = div().flex().flex_col()
        .child(div().flex().flex_col().gap(px(2.0)).children(reply.steps.iter().enumerate().map(|(n, step)| view.rising(Part::Step(turn.id, n), step_row(step, turn.id, view, layout, t)))))
        .children(rich::blocks(&SharedString::from(format!("reply-{}", turn.id.0)), Some(reply_scope(turn.id)), &reply.body, RichSizes::of(layout), window, t))
        .children(media_row::replies_media(&reply.media, media_width(layout), &view.media, &SharedString::from(format!("media-{}", turn.id.0)), t).map(|m| m.mt(px(14.0))))
        .children(closing(turn, reply, view, t).map(|line| view.rising(Part::Closing(turn.id), line)))
        .children(reply.offer.as_ref().map(|offer| reroute::offer(offer, &view.on_offer, t)))
        .children(reply.status.as_ref().map(|line| {
            let (on_status, id) = (Rc::clone(&view.on_status), turn.id);
            let words = SharedString::from(format!("{} {}", line.headline, line.detail));
            let on: notices::OnAction = Rc::new(move |act, window, cx| on_status(id, act, words.clone(), window, cx));
            view.rising(Part::Status(turn.id), notices::status_line(&format!("status-{}", turn.id.0), line, layout.compact(), &on, t))
        }));
    if layout.gutter() {
        div().flex().px(px(16.0))
            .child(
                div().w(px(GUTTER)).flex_none().flex().flex_col().gap(px(2.0))
                    .child(serif(reply.provider.clone(), 28.0, 30.0))
                    .child(model_line(&reply.model, t))
                    .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.faint).child(reply.at.clone())),
            )
            .child(content.flex_1().min_w_0().gap(px(14.0)))
    } else {
        div().flex().flex_col().gap(px(10.0)).when(!layout.compact(), |r| r.px(px(4.0)))
            .child(
                div().flex().items_baseline().gap(px(8.0))
                    .child(serif(reply.provider.clone(), 28.0, 30.0))
                    .child(tracked(&reply.tag, 11.0, 0.6, t.muted)),
            )
            // The design's 328 px measure holds a few characters more than this renderer's glyphs
            // do, so the line breaks come out the same.
            .child(content.gap(px(10.0)).when(layout.compact(), |c| c.mr(px(-4.0))))
    }
}

/// The model under the provider's name, wrapped at its hyphens so a long one stays in the
/// gutter instead of running under the steps.
fn model_line(model: &str, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_wrap()
        .w(px(GUTTER - 8.0))
        .mt(px(2.0))
        .line_height(px(14.0))
        .children(model.split_inclusive('-').map(|part| tracked(part, 11.0, 0.6, t.muted)))
}

/// The width the reply's pictures have: the column less the speaker's gutter.
fn media_width(layout: &ChatLayout) -> f32 {
    layout.measure - if layout.gutter() { GUTTER + 32.0 } else { 0.0 }
}

/// The streaming row: five dots fading out (pulsing), "Thinking" (600), the thought italic
/// and faint, the time muted. 13/20.
fn thinking(row: &ThinkingModel, layout: &ChatLayout, t: &Waffle) -> Div {
    let dots = waffle::dots::pulsing(&[1.0, 1.0, 1.0, 0.45, 0.25], 5.0, 3.0, t.ink);
    div().flex().items_center().gap(px(10.0)).text_size(px(13.0)).line_height(px(20.0)).when(layout.gutter(), |r| r.px(px(16.0)))
        .child(dots)
        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child("Thinking"))
        .child(div().flex_1().min_w_0().truncate().italic().text_color(t.faint).child(row.thought.clone()))
        .child(div().flex_none().text_color(t.muted).child(row.elapsed.clone()))
}

/// Draws `row` of `model`, `gap` px below the row before it.
fn row(model: &ConversationModel, row: Row, gap: f32, view: &View, layout: &ChatLayout, window: &Window, t: &Waffle) -> Div {
    let marks = &view.marks;
    let dim = |n: usize, d: Div| d.when(marks.dim_from.is_some_and(|from| n >= from), |d| d.opacity(0.38));
    let drawn = match row {
        Row::Ask(n) => model.turns.get(n).map(|turn| {
            let shown = marks.tools == Some(n);
            let you = you(turn, view, layout, window, t);
            let you = if marks.hover || shown {
                div().relative().group(SharedString::from(format!("you-{n}"))).child(you).child(rewinding::turn_tools(n, shown, &marks.keys, &view.on_turn, t))
            } else {
                you
            };
            view.rising(Part::Ask(turn.id), dim(n, you))
        }),
        Row::Reply(n) => model.turns.get(n).and_then(|turn| {
            turn.reply.as_ref().map(|r| {
                let last = n + 1 == model.turns.len();
                let body = reply(turn, r, view, layout, window, t);
                let body = if last && marks.undo { div().flex().flex_col().gap(px(6.0)).child(body).child(rewinding::undo_offer(&marks.keys, &view.on_turn, t)) } else { body };
                view.rising(Part::Reply(turn.id), dim(n, body))
            })
        }),
        Row::Cut(_) => marks.cut.as_ref().map(|(_, words)| rewinding::cut(words, t)),
        Row::Rewound => marks.notes.rewound.as_ref().map(|note| rewinding::rewound(note, &view.on_turn, t)),
        Row::Undone => marks.notes.undone.as_ref().map(|note| rewinding::undone(note, &view.on_turn, t)),
        Row::Forked => marks.notes.forked.as_ref().map(|note| rewinding::forked(note, &marks.keys, &view.on_turn, t)),
        Row::Compacted => model.compacted.as_ref().map(|(done, undoable)| {
            let (summary, undo) = (Rc::clone(&view.on_compacted), Rc::clone(&view.on_compacted));
            super::context::divider(done, *undoable, Rc::new(move |w, cx| summary(false, w, cx)), Rc::new(move |w, cx| undo(true, w, cx)), t)
        }),
        Row::Thinking => model.thinking.as_ref().map(|row| view.rising(Part::Thinking, thinking(row, layout, t))),
        Row::Welcome => model.welcome.as_ref().map(|w| welcome(w, &view.on_suggestion, layout, t)),
    };
    div().pt(px(gap)).children(drawn)
}

/// How far apart the turns are: 24, or 20 compact.
pub fn row_gap(layout: &ChatLayout) -> f32 {
    if layout.compact() {
        20.0
    } else {
        24.0
    }
}

/// The turns, oldest first, 24 apart (20 compact), in a virtual list held to the bottom:
/// the newest at the bottom, scrolling up through the rest under a 40 px fade. Only the rows
/// on screen are laid out. `list` is the screen's list state, reset with the model's rows.
pub fn turns(model: &Rc<ConversationModel>, rows: &Rc<[Row]>, list: &gpui::ListState, view: &View, layout: &ChatLayout, t: &Waffle) -> Div {
    let compact = layout.compact();
    let gap = row_gap(layout);
    let (model, rows, l, theme, view) = (Rc::clone(model), Rc::clone(rows), *layout, *t, view.clone());
    let items = gpui::list(list.clone(), move |ix, window, _| {
        let at = rows.get(ix).copied().unwrap_or(Row::Thinking);
        row(&model, at, if ix == 0 { 0.0 } else { gap }, &view, &l, window, &theme).into_any_element()
    })
    .size_full()
    .map(|list| if compact { list.pt(px(16.0)).px(px(16.0)).pb(px(12.0)) } else { list.pb(px(20.0)) });
    let fade = linear_gradient(180.0, linear_color_stop(t.paper, 0.0), linear_color_stop(t.paper.opacity(0.0), 1.0));
    div().relative().flex().flex_col().justify_end().flex_1().min_h_0().overflow_hidden()
        .child(items)
        .child(div().absolute().top_0().left_0().right_0().h(px(40.0)).bg(fade))
}

/// The welcome: the question in serif, who is ready, and three starting points, each of which
/// puts its words in the box when pressed.
pub fn welcome(model: &WelcomeModel, on_suggestion: &OnSuggestion, layout: &ChatLayout, t: &Waffle) -> Div {
    let size = layout.welcome_title();
    let suggestion = if layout.compact() { 14.0 } else { 15.0 };
    div().flex().flex_col().gap(px(if layout.short { 10.0 } else { 16.0 })).pb(px(20.0))
        .child(serif(welcome::TITLE, size, (size * 1.1).round()))
        .child(body(layout).max_w(px(520.0)).text_color(t.muted).child(model.line.clone()))
        .child(div().flex().flex_col().gap(px(4.0)).children(welcome::SUGGESTIONS.map(|s| {
            let on_suggestion = Rc::clone(on_suggestion);
            div().id(s).flex().gap(px(10.0)).text_size(px(suggestion)).line_height(px(28.0)).cursor_pointer()
                .hover(|row| row.text_color(t.ink))
                .child(div().text_color(t.faint).child("→"))
                .child(s)
                .on_click(move |_, window, cx| on_suggestion(s, window, cx))
        })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::fixture::{transcript, ChatScenario};
    use crate::domain::transcript::Turn;

    fn marks(inline: &Inline) -> Vec<(&str, Mark)> {
        let mut at = 0;
        inline.runs().iter().map(|&(len, mark)| {
            let piece = &inline.text()[at..at + len];
            at += len;
            (piece, mark)
        }).collect()
    }

    #[test]
    fn inline_marks_are_read() {
        let line = Inline::parse("`Spinner` stays open. _owner-team.tsx_ and **Bugs** in snake_case_name");
        assert_eq!(
            marks(&line),
            vec![
                // A code chip carries a thin space each side, its side padding.
                ("\u{2009}Spinner\u{2009}", Mark::Code),
                (" stays open. ", Mark::Plain),
                ("owner-team.tsx", Mark::Path),
                (" and ", Mark::Plain),
                ("Bugs", Mark::Bold),
                (" in snake_case_name", Mark::Plain),
            ]
        );
        assert_eq!(marks(&Inline::parse("a ` lone tick")), vec![("a ` lone tick", Mark::Plain)]);
    }

    #[test]
    fn the_long_turn_is_worded_as_drawn() {
        let model = ConversationModel::build(&transcript(ChatScenario::Long), false, false, &[], None);
        let reply = model.turns[0].reply.as_ref().map(|r| (r.tag.clone(), r.steps.len(), r.body.blocks().len(), r.closing.clone()));
        assert_eq!(
            reply,
            Some((
                "GPT-6.1-SOL · 11:27 AM".into(),
                4,
                6,
                Some(("Worked for 3m 04s · used 2% of Codex 5-hour ·".into(), Some(("8 thoughts ›".into(), "8 thoughts ▾".into()))))
            ))
        );
        assert!(model.thinking.is_none() && model.welcome.is_none());
        let copy = &model.turns[0].reply.as_ref().expect("a reply").copy;
        assert!(!copy.is_empty() && *copy == copy.trim(), "Copy takes the answer as written");
        let streaming = ConversationModel::build(&transcript(ChatScenario::Streaming), true, false, &[], None);
        let live = streaming.turns.last().and_then(|turn| turn.reply.as_ref());
        assert!(live.is_some_and(|reply| reply.copy.is_empty()), "nothing to copy while it writes");
        assert_eq!(streaming.thinking.map(|t| t.elapsed), Some("2m 32s".into()));
        let empty = ConversationModel::build(&transcript(ChatScenario::Empty), true, false, &["Claude"], None);
        assert!(empty.welcome.is_some_and(|w| w.line.ends_with("Claude is ready.")));
    }

    #[test]
    fn a_turn_nothing_could_take_shows_its_card_only_when_one_can_be_drawn() {
        let reasons = [(jev_usage_core::ipc::ProviderKey::Antigravity, outcomes::Unready::NotSignedIn)];
        let clock = flashboard_usage::domain::copy::Clock {
            now: jev_usage_core::time::UnixMillis(0),
            local: &flashboard_usage::infrastructure::fixture::Jakarta,
            hour: jev_usage_core::ipc::HourCycle::H12,
        };
        let card = outcomes::no_route(&reasons, &clock);
        let transcript = transcript(ChatScenario::NoRoute);
        let with = ConversationModel::build(&transcript, false, false, &["Codex"], Some(&card));
        let reply = with.turns[0].reply.as_ref().expect("a reply");
        assert!(reply.card.is_some() && reply.status.is_none());
        let without = ConversationModel::build(&transcript, false, false, &["Codex"], None);
        let reply = without.turns[0].reply.as_ref().expect("a reply");
        assert!(reply.card.is_none() && reply.status.is_some(), "the engine's words stand in");
    }

    #[test]
    fn a_failover_closes_with_both_providers_shares() {
        let model = ConversationModel::build(&transcript(ChatScenario::Limit), false, false, &[], None);
        let reply = model.turns[0].reply.as_ref().expect("a reply");
        assert_eq!(reply.closing.as_ref().map(|(line, _)| &**line), Some("Worked for 1m 02s · used 100% of Claude 5-hour, 2% of Codex 5-hour ·"));
        assert!(reply.steps.iter().any(|step| matches!(step, StepModel::Note(note) if note.starts_with("Claude hit its 5-hour limit mid-turn · back at"))));
    }

    #[test]
    fn a_streamed_word_rewords_only_the_live_turn() {
        let session = transcript(ChatScenario::Turns);
        let mut turns = session.turns().to_vec();
        turns.extend(transcript(ChatScenario::Streaming).turns().iter().filter(|t| t.is_live()).map(|live| Turn { id: TurnId(99), ..live.clone() }));
        let before = Transcript::with_turns(session.head().clone(), turns.clone());
        let built = ConversationModel::build(&before, false, false, &[], None);
        turns.last_mut().and_then(|t| t.reply.as_mut()).expect("a live reply").body.push_str("one more word");
        let after = Transcript::with_turns(session.head().clone(), turns);
        let (model, kept) = ConversationModel::rebuild(Some((&before, &built)), &after, false, false, &[], None);
        let newest = kept.len() - 1;
        assert!(kept[..newest].iter().all(|k| *k) && !kept[newest], "every turn but the live one is kept");
        let full = ConversationModel::build(&after, false, false, &[], None);
        let words = |m: &ConversationModel| m.turns.iter().map(|t| (t.id, t.at.clone(), t.ask.text().clone(), t.reply.as_ref().map(|r| (r.tag.clone(), r.body.blocks().len())))).collect::<Vec<_>>();
        assert_eq!(words(&model), words(&full), "the same words as a full build");
        let elsewhere = Transcript::with_turns(transcript(ChatScenario::Long).head().clone(), after.turns().to_vec());
        let (_, kept) = ConversationModel::rebuild(Some((&before, &built)), &elsewhere, false, false, &[], None);
        assert!(kept.iter().all(|k| !k), "another session keeps nothing");
        // A failed turn's status names the providers that are ready, so a change of them, the
        // column or the clock words every turn again.
        for (narrow, h24, ready) in [(false, false, &["Codex"][..]), (true, false, &[][..]), (false, true, &[][..])] {
            let (_, kept) = ConversationModel::rebuild(Some((&before, &built)), &after, narrow, h24, ready, None);
            assert!(kept.iter().all(|k| !k), "nothing kept for {narrow} {h24} {ready:?}");
        }
    }

    #[test]
    fn only_the_rows_that_moved_are_measured_again() {
        use Row::{Ask, Reply, Thinking};
        let rows = [Ask(0), Reply(0), Ask(1), Reply(1), Thinking];
        // The live turn's reply grew: its rows and the streaming row.
        assert_eq!(changed_rows(&rows, &rows, &[true, false]), (2..5, 3));
        // A new turn was sent after a finished one.
        let sent = [Ask(0), Reply(0), Ask(1), Reply(1), Ask(2), Thinking];
        assert_eq!(changed_rows(&rows[..4], &sent, &[true, true, false]), (4..4, 2));
        // Nothing kept: every row.
        assert_eq!(changed_rows(&rows, &rows, &[false, false]), (0..5, 5));
        // Nothing moved.
        assert_eq!(changed_rows(&rows[..4], &rows[..4], &[true, true]), (4..4, 0));
    }

    #[test]
    fn unchanged_newest_turn_is_kept_when_transcript_is_equal() {
        let session = transcript(ChatScenario::Turns);
        let built = ConversationModel::build(&session, false, false, &[], None);
        let same = Transcript::with_turns(session.head().clone(), session.turns().to_vec());
        let (_, kept) = ConversationModel::rebuild(Some((&session, &built)), &same, false, false, &[], None);
        assert!(kept.iter().all(|k| *k), "every unchanged turn including the newest is kept");
    }

    #[test]
    fn list_patch_remeasures_streaming_rows_in_place_without_splicing_them() {
        use Row::{Ask, Cut, Reply, Thinking};
        let rows = [Ask(0), Reply(0), Ask(1), Reply(1), Thinking];
        // Streaming inside Reply(1): remeasure Ask(1)..=Thinking in place, no splice.
        assert_eq!(
            list_patch(&rows, &rows, &[true, false]),
            ListPatch { remeasure_head: 2..5, splice: (5..5, 0), remeasure_tail: 5..5 }
        );
        // Turn finishes and Thinking disappears: remeasure Ask(1), Reply(1) in place, splice only Thinking.
        assert_eq!(
            list_patch(&rows, &rows[..4], &[true, false]),
            ListPatch { remeasure_head: 2..4, splice: (4..5, 0), remeasure_tail: 4..4 }
        );
        // Cut removed before an unkept turn: splice Cut out, then remeasure shifted Ask(1), Reply(1).
        let cut = [Ask(0), Reply(0), Cut(1), Ask(1), Reply(1)];
        assert_eq!(
            list_patch(&cut, &rows[..4], &[true, false]),
            ListPatch { remeasure_head: 2..2, splice: (2..3, 0), remeasure_tail: 2..4 }
        );
        // Nothing changed: no remeasure and no splice.
        assert_eq!(
            list_patch(&rows[..4], &rows[..4], &[true, true]),
            ListPatch { remeasure_head: 4..4, splice: (4..4, 0), remeasure_tail: 4..4 }
        );
    }
}
