//! Approval cards in the conversation: what sits where the composer is while a turn waits for
//! you. A tool call to approve (a command, an edit with its diff, a long command outside the
//! folder) on the Waffle approval card, and a question from an MCP server (elicitation) on
//! paper. Each takes its own view model; `screen` places it and answers through the callback.
//!
//! Keys: ↵ allows once and Esc denies; on a question ↵ takes the focused button (Decline by
//! default) and Esc cancels. Keys pressed in the first ¼ s after a card appears are ignored, so
//! a message typed ahead can't answer it.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    div, font, linear_color_stop, linear_gradient, prelude::*, Context, Div, FocusHandle, Font, FontWeight,
    Hsla, SharedString, Stateful, StyledText, TextRun, Window,
};
use waffle::zoom::Borders;
use waffle::px;

use waffle::approval::{self, Action, CardColors, HeadType, Surface};

use crate::domain::permission::{Call, Waiting};
use waffle::button::{button, Look};
use waffle::menu::select_field;
use waffle::{face, Waffle};

// ---------- view model ----------

/// How long a new card ignores keys.
pub const ARM_DELAY: Duration = Duration::from_millis(250);

/// A tool call waiting for approval.
#[derive(Clone, Debug, PartialEq)]
pub struct ApprovalCard {
    /// The provider asking ("Claude").
    pub provider: SharedString,
    /// What it wants to do.
    pub request: Request,
    /// Why it had to ask, on the right of the head ("Ask mode").
    pub mode: SharedString,
    /// What "Always allow" would remember ("pnpm test", "edits in src/"), when it can.
    pub always: Option<SharedString>,
    /// Where the call reaches outside the working folder, when it does: it can't be
    /// remembered, and focus starts on Deny.
    pub outside: Option<Outside>,
    /// Whether the card says where focus starts (the coverage frames) or not (the first
    /// design).
    pub explain_focus: bool,
    /// When the card appeared.
    pub shown: Instant,
}

/// What a tool call wants to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Run a short command.
    Command {
        /// The whole command.
        command: SharedString,
        /// The part it starts with that destroys or overwrites something.
        destructive: Option<SharedString>,
    },
    /// Edit a file.
    Edit(EditPreview),
    /// Run a command too long for one line: its first lines and how many there are.
    LongCommand {
        /// The first lines, `$ ` on the first.
        lines: Vec<SharedString>,
        /// Every line of it.
        total: u32,
    },
}

/// The preview of an edit: the file, its counts and the first lines of its diff.
#[derive(Clone, Debug, PartialEq)]
pub struct EditPreview {
    /// The file's path.
    pub path: SharedString,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
    /// The hunk header ("@@ 236,6 @@ Appearance").
    pub hunk: SharedString,
    /// The first lines of the diff.
    pub lines: Vec<DiffLine>,
    /// Lines of the change not shown.
    pub more: u32,
}

/// One line of a diff.
#[derive(Clone, Debug, PartialEq)]
pub struct DiffLine {
    /// Kept, added or removed.
    pub kind: LineKind,
    /// The line, without its marker.
    pub text: SharedString,
}

/// Whether a diff line is kept, added or removed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineKind {
    /// Unchanged context.
    Context,
    /// Added.
    Added,
    /// Removed.
    Removed,
}

/// Where a call reaches outside the working folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Outside {
    /// The place it reaches and what makes it risky ("/etc/hosts.d · uses sudo").
    pub reach: SharedString,
}

/// Your answer to a tool call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Answer {
    /// Run it this once.
    AllowOnce,
    /// Run it and remember the rule.
    AllowAlways,
    /// Don't run it.
    Deny,
}

/// Where keyboard focus starts on a card.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Focus {
    /// On the heading: nothing is chosen until you choose.
    Heading,
    /// On Deny, the safe answer.
    Deny,
}

/// How many lines of an edit's diff the card shows.
const DIFF_LINES: usize = 5;

impl ApprovalCard {
    /// The card for the tool call `waiting` that `provider` made, asking in `mode`.
    pub fn for_waiting(waiting: &Waiting, provider: SharedString, mode: SharedString, shown: Instant) -> Self {
        let request = match &waiting.call {
            Call::Command(text) => {
                let lines: Vec<&str> = text.lines().collect();
                if lines.len() > 1 {
                    let first = format!("$ {}", lines[0]);
                    let rest = lines.iter().skip(1).map(|line| SharedString::from(line.to_string()));
                    Request::LongCommand {
                        lines: std::iter::once(SharedString::from(first)).chain(rest).collect(),
                        total: u32::try_from(lines.len()).unwrap_or(u32::MAX),
                    }
                } else {
                    Request::Command { command: text.to_string().into(), destructive: None }
                }
            }
            Call::Tool { name, summary } => Request::Command { command: format!("{name} {summary}").into(), destructive: None },
            Call::Edit(change) => {
                let (added, removed) = change.counts();
                let shown_lines = change.removed.iter().map(|l| (LineKind::Removed, l)).chain(change.added.iter().map(|l| (LineKind::Added, l)));
                let lines: Vec<DiffLine> = shown_lines.take(DIFF_LINES).map(|(kind, text)| DiffLine { kind, text: text.to_string().into() }).collect();
                let more = (added + removed).saturating_sub(u32::try_from(lines.len()).unwrap_or(u32::MAX));
                Request::Edit(EditPreview { path: change.path.to_string().into(), added, removed, hunk: SharedString::default(), lines, more })
            }
        };
        Self {
            provider,
            request,
            mode,
            always: waiting.always.as_ref().map(|rule| rule.to_string().into()),
            outside: waiting.outside.as_ref().map(|reach| Outside { reach: reach.to_string().into() }),
            explain_focus: false,
            shown,
        }
    }

    /// What the provider wants, after its name.
    pub fn wants(&self) -> &'static str {
        match self.request {
            Request::Edit(_) => "wants to edit a file",
            Request::Command { .. } | Request::LongCommand { .. } => "wants to run a command",
        }
    }

    /// The "Always allow" label, when the call can be remembered: never for one outside the
    /// folder.
    pub fn always_label(&self) -> Option<String> {
        match (&self.always, &self.outside) {
            (Some(rule), None) => Some(format!("Always allow {rule}")),
            _ => None,
        }
    }

    /// Where focus starts: on Deny when the call reaches outside the folder.
    pub fn focus(&self) -> Focus {
        if self.outside.is_some() {
            Focus::Deny
        } else {
            Focus::Heading
        }
    }

    /// The line under the actions saying where focus starts and why.
    pub fn focus_note(&self) -> &'static str {
        match self.focus() {
            Focus::Deny => "Focus starts on Deny when the call reaches outside the folder. Keys pressed in the first ¼ s are ignored.",
            Focus::Heading => "Focus starts on the heading; ↵ answers only after ¼ s, so a message typed ahead can't approve it.",
        }
    }

    /// Whether keys answer the card yet.
    pub fn armed(&self, now: Instant) -> bool {
        armed(self.shown, now)
    }
}

/// Whether a card shown at `shown` takes keys at `now`.
pub fn armed(shown: Instant, now: Instant) -> bool {
    now.saturating_duration_since(shown) >= ARM_DELAY
}

/// The warning under a command outside the folder: the bold lead, then the rest.
pub fn outside_warning(outside: &Outside) -> (&'static str, String) {
    ("✗ Outside your working folder:", format!(" {} This can't be remembered, so only once or no.", sentence(&outside.reach)))
}

/// `text` ending with a full stop.
fn sentence(text: &str) -> String {
    if text.ends_with('.') {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

/// "42 lines · scroll or PgDn to read all".
pub fn lines_note(total: u32) -> String {
    format!("{total} lines · scroll or PgDn to read all")
}

/// "12 more lines · Show the whole change ↓".
pub fn more_note(more: u32) -> String {
    let lines = if more == 1 { "line" } else { "lines" };
    format!("{more} more {lines} · Show the whole change ↓")
}

/// A question from an MCP server (elicitation), answered in place of the composer.
#[derive(Clone, Debug, PartialEq)]
pub struct McpQuestion {
    /// The server asking ("linear").
    pub server: SharedString,
    /// The question.
    pub text: SharedString,
    /// The answers it asks for.
    pub fields: Vec<QuestionField>,
    /// How long it has waited, in seconds.
    pub waiting_secs: u64,
    /// When the card appeared.
    pub shown: Instant,
}

/// One answer a question asks for: a choice.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestionField {
    /// The name ("Team").
    pub label: SharedString,
    /// The value chosen so far.
    pub value: SharedString,
    /// Whether the question can't be sent without it.
    pub required: bool,
}

impl QuestionField {
    /// The label as shown: "Team (required)".
    pub fn caption(&self) -> String {
        if self.required {
            format!("{} (required)", self.label)
        } else {
            self.label.to_string()
        }
    }
}

/// Your answer to an MCP question.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reply {
    /// Send the fields.
    Send,
    /// Tell the server no (the default).
    Decline,
    /// Put the question away without answering.
    Cancel,
}

impl McpQuestion {
    /// "◆ Waiting for you · 0:14".
    pub fn waiting(&self) -> String {
        waiting_label(self.waiting_secs)
    }

    /// Whether every required field has a value, so Send can go.
    pub fn complete(&self) -> bool {
        self.fields.iter().all(|field| !field.required || !field.value.trim().is_empty())
    }

    /// Whether keys answer the card yet.
    pub fn armed(&self, now: Instant) -> bool {
        armed(self.shown, now)
    }
}

/// "◆ Waiting for you · 0:14" for a question that has waited `secs`.
pub fn waiting_label(secs: u64) -> String {
    format!("◆ Waiting for you · {}:{:02}", secs / 60, secs % 60)
}

/// The line under a question's actions.
pub const QUESTION_NOTE: &str = "Permission rules and Auto mode never answer this for you. Your draft and queue are kept.";

// ---------- keys ----------

#[allow(clippy::disallowed_types, missing_docs)]
mod keys {
    use gpui::actions;

    actions!(chat_approval, [AllowOnce, Deny, Decline, Cancel]);
}
pub use keys::{AllowOnce, Cancel, Decline, Deny};

/// The key context of an approval card.
pub const APPROVAL_CONTEXT: &str = "ChatApproval";
/// The key context of an MCP question.
pub const QUESTION_CONTEXT: &str = "ChatQuestion";

// The cards' keys (↵ allows once, Esc denies; on a question ↵ declines and Esc cancels, and
// the digits) are bound by the keymap in `flashboard-command`, which names these actions.

// ---------- views ----------

/// Called with your answer to a tool call.
pub type OnAnswer<V> = Rc<dyn Fn(&mut V, Answer, &mut Window, &mut Context<V>)>;
/// Called with your reply to an MCP question.
pub type OnReply<V> = Rc<dyn Fn(&mut V, Reply, &mut Window, &mut Context<V>)>;

/// The card's head: the provider in serif 22, a space, what it wants.
const HEAD: HeadType = HeadType { name: 22.0, gap: 4.0, words_drop: 2.0, note_drop: 3.0 };

/// The head's line: the serif name's natural line (22 × 1.5).
const HEAD_LINE: f32 = 33.0;
/// A one-line command's line in its well.
const WELL_LINE: f32 = 19.0;

/// A key hint in Chat's cards: 11 px sans, regular weight (Waffle's `key_hint` is mono).
pub(super) fn kbd(text: &str, color: Hsla) -> Div {
    div().text_size(px(11.0)).font_weight(FontWeight::NORMAL).text_color(color).child(text.to_owned())
}

/// Sans text at `weight`.
pub(super) fn sans(weight: FontWeight) -> Font {
    Font { weight, ..font(face::SANS) }
}

/// A text run of `len` bytes.
pub(super) fn text_run(len: usize, font: Font, color: Hsla) -> TextRun {
    TextRun { len, font, color, background_color: None, underline: None, strikethrough: None }
}

/// A 2 px ring 2 px outside `child`, in `ring` over a `gap` moat: the focused button.
pub(super) fn focus_ring(child: Stateful<Div>, gap: Hsla, ring: Hsla, full: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .m(px(-4.0))
        .p(px(2.0))
        .rounded(px(10.0))
        .border_w(2.0)
        .border_color(ring)
        .when(full, |ring| ring.w_full())
        .child(div().flex().flex_1().rounded(px(6.0)).bg(gap).child(child))
}

/// Sizes a card's button: h 32 in a row, h 40 full width when stacked; medium weight.
pub(super) fn fit(button: Stateful<Div>, stacked: bool) -> Stateful<Div> {
    let button = button.font_weight(FontWeight::MEDIUM).justify_center();
    if stacked {
        button.h(px(40.0)).w_full()
    } else {
        button
    }
}

/// The row of actions: side by side with the last pushed right, or stacked full width.
pub(super) fn actions_row(stacked: bool) -> Div {
    let row = div().flex().gap(px(8.0));
    if stacked {
        row.flex_col()
    } else {
        row.flex_row().items_center()
    }
}

/// A tool call to approve, in the Waffle approval card: r 8, pad 16 (14 when `compact`).
/// `focus`, when given, takes the card's keys.
pub fn approval_card<V: 'static>(
    card: &ApprovalCard,
    compact: bool,
    focus: Option<&FocusHandle>,
    on_answer: OnAnswer<V>,
    t: &Waffle,
    cx: &mut Context<V>,
) -> Div {
    let c = CardColors::new(Surface::Panel, t);
    let answer = |what: Answer| {
        let on_answer = on_answer.clone();
        cx.listener(move |this: &mut V, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<V>| on_answer(this, what, window, cx))
    };
    let act = |id: &'static str, label: &str, hint: Option<&str>, kind: Action| {
        fit(approval::action(id, label, kind, &c, t), compact).children(hint.map(|hint| kbd(hint, c.hint(kind))))
    };
    let (allow_key, deny_key) = (command::hint(cx, command::catalog::id::CHAT_ALLOW_ONCE), command::hint(cx, command::catalog::id::CHAT_DENY));
    let allow = act("approval-allow-once", "Allow once", allow_key.as_deref(), Action::Primary).on_click(answer(Answer::AllowOnce));
    let always = card
        .always_label()
        .map(|label| act("approval-allow-always", &label, None, Action::Ghost).on_click(answer(Answer::AllowAlways)));
    let deny = act("approval-deny", "Deny", deny_key.as_deref(), Action::Ghost).on_click(answer(Answer::Deny));
    let deny: Div = match card.focus() {
        Focus::Deny => focus_ring(deny, c.fill, c.text, compact),
        Focus::Heading => div().flex().when(compact, |d| d.w_full()).child(deny),
    };
    let actions = actions_row(compact)
        .child(allow)
        .children(always)
        .when(!compact, |row| row.child(div().flex_1()))
        .child(deny);
    let mut body = approval::card(&c)
        .flex_none()
        .rounded(px(8.0))
        .p(px(if compact { 14.0 } else { 16.0 }))
        .child(approval::head(card.provider.clone(), card.wants(), card.mode.clone(), HEAD, &c).justify_between().line_height(px(HEAD_LINE)));
    body = match &card.request {
        Request::Command { command, destructive } => body.child(approval::command_well(command, destructive.as_deref(), &c).line_height(px(WELL_LINE))),
        Request::Edit(edit) => body.child(edit_well(edit, compact, &c)),
        Request::LongCommand { lines, total } => body.child(long_well(lines, compact, &c)).child(
            div()
                .flex()
                .justify_between()
                .text_size(px(12.0))
                .text_color(c.muted)
                .child(lines_note(*total))
                .child("Show all"),
        ),
    };
    if let Some(outside) = &card.outside {
        let (lead, rest) = outside_warning(outside);
        let runs = vec![text_run(lead.len(), sans(FontWeight::BOLD), c.removed), text_run(rest.len(), sans(FontWeight::NORMAL), c.removed)];
        body = body.child(div().text_size(px(13.0)).child(StyledText::new(format!("{lead}{rest}")).with_runs(runs)));
    }
    body = body.child(actions);
    if card.explain_focus {
        body = body.child(div().text_size(px(11.0)).line_height(px(16.5)).text_color(c.muted).child(card.focus_note()));
    }
    match focus {
        Some(handle) => {
            let (allow_key, deny_key) = (on_answer.clone(), on_answer);
            let shown = card.shown;
            body.track_focus(handle)
                .key_context(APPROVAL_CONTEXT)
                .on_action(cx.listener(move |this: &mut V, _: &AllowOnce, window, cx| {
                    if armed(shown, Instant::now()) {
                        allow_key(this, Answer::AllowOnce, window, cx);
                    }
                }))
                .on_action(cx.listener(move |this: &mut V, _: &Deny, window, cx| {
                    if armed(shown, Instant::now()) {
                        deny_key(this, Answer::Deny, window, cx);
                    }
                }))
        }
        None => body,
    }
}

/// The edit's well: the file and its counts over a rule, the hunk, the first lines, and how
/// many more there are.
fn edit_well(edit: &EditPreview, compact: bool, c: &CardColors) -> Div {
    let tint = |color: Hsla| Hsla { a: 0x22 as f32 / 255.0, ..color };
    let line = |marker: Option<(&'static str, Hsla)>, text: &SharedString, fill: Option<Hsla>| {
        let row = div().px(px(12.0)).overflow_hidden().whitespace_nowrap().text_ellipsis();
        let row = match fill {
            Some(fill) => row.bg(fill),
            None => row,
        };
        match marker {
            Some((mark, color)) => {
                let runs = vec![approval::run(mark.len(), color), approval::run(text.len(), c.well_text)];
                row.child(StyledText::new(format!("{mark}{text}")).with_runs(runs))
            }
            None => row.child(text.clone()),
        }
    };
    let rule = Hsla { a: 0x33 as f32 / 255.0, ..c.muted };
    let path = div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .italic()
        .underline()
        .child(edit.path.clone());
    let counts = div()
        .flex()
        .flex_none()
        .gap(px(8.0))
        .child(div().text_color(c.added).child(format!("+{}", edit.added)))
        .child(div().text_color(c.removed).child(format!("−{}", edit.removed)));
    let rows = edit.lines.iter().map(|diff| match diff.kind {
        LineKind::Context => line(None, &diff.text, None),
        LineKind::Added => line(Some(("+ ", c.added)), &diff.text, Some(tint(c.added))),
        LineKind::Removed => line(Some(("− ", c.removed)), &diff.text, Some(tint(c.removed))),
    });
    approval::well(c)
        .p_0()
        .overflow_hidden()
        .when(compact, |well| well.text_size(px(12.0)))
        .child(div().flex().justify_between().gap(px(8.0)).py(px(6.0)).px(px(12.0)).border_b_w(1.0).border_color(rule).child(path).child(counts))
        .child(
            div()
                .flex()
                .flex_col()
                .py(px(6.0))
                .when(!edit.hunk.is_empty(), |body| body.child(div().px(px(12.0)).text_color(c.muted).child(edit.hunk.clone())))
                .children(rows)
                .when(edit.more > 0, |body| {
                    body.child(
                        div()
                            .pt(px(2.0))
                            .px(px(12.0))
                            .font_family(face::SANS)
                            .text_size(px(12.0))
                            .text_color(c.muted)
                            .child(more_note(edit.more)),
                    )
                }),
        )
}

/// The long command's well: at most eight lines, cut off with a fade into the well; wrapped
/// when `compact`, else each line on one line.
fn long_well(lines: &[SharedString], compact: bool, c: &CardColors) -> Div {
    const SHOWN: usize = 8;
    let clear = Hsla { a: 0.0, ..c.well };
    approval::well(c)
        .relative()
        .max_h(px(SHOWN as f32 * 20.0 + 20.0))
        .overflow_hidden()
        .when(compact, |well| well.text_size(px(12.0)))
        .children(lines.iter().take(SHOWN).map(|line| {
            let row = div().child(line.clone());
            if compact {
                row
            } else {
                row.whitespace_nowrap()
            }
        }))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(28.0))
                .bg(linear_gradient(180.0, linear_color_stop(clear, 0.0), linear_color_stop(c.well, 1.0))),
        )
}

/// A question from an MCP server, on paper with a faint border: r 8, pad 16 (14 when
/// `compact`). `focus`, when given, takes the card's keys.
pub fn question_card<V: 'static>(
    question: &McpQuestion,
    compact: bool,
    focus: Option<&FocusHandle>,
    on_reply: OnReply<V>,
    t: &Waffle,
    cx: &mut Context<V>,
) -> Div {
    let reply = |what: Reply| {
        let on_reply = on_reply.clone();
        cx.listener(move |this: &mut V, _: &gpui::ClickEvent, window: &mut Window, cx: &mut Context<V>| on_reply(this, what, window, cx))
    };
    let asks = " asks ";
    let server = question.server.as_ref();
    let tail = "(MCP server)";
    let head_runs = vec![
        text_run(server.len(), sans(FontWeight::BOLD), t.ink),
        text_run(asks.len(), sans(FontWeight::NORMAL), t.ink),
        text_run(tail.len(), sans(FontWeight::NORMAL), t.muted),
    ];
    let head = div()
        .flex()
        .items_baseline()
        .justify_between()
        .gap(px(8.0))
        .child(div().text_size(px(15.0)).child(StyledText::new(format!("{server}{asks}{tail}")).with_runs(head_runs)))
        .child(div().text_size(px(12.0)).text_color(t.stale).whitespace_nowrap().child(question.waiting()));
    let fields = question.fields.iter().enumerate().map(|(index, field)| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .flex_1()
            .min_w_0()
            .child(div().text_size(px(12.0)).text_color(t.muted).child(field.caption()))
            .child(
                select_field(SharedString::from(format!("question-field-{index}")), &field.value, 0.0, t)
                    .w_full()
                    .h(px(36.0))
                    .px(px(10.0))
                    .border_color(t.rule)
                    .text_size(px(14.0))
                    .bg(t.paper),
            )
    });
    let grid = div().flex().gap(px(10.0)).when(compact, |grid| grid.flex_col()).children(fields);
    let send = fit(button("question-send", "Send answer", None, Look::Primary, t), compact).on_click(reply(Reply::Send));
    let decline = fit(button("question-decline", "Decline", None, Look::Default, t), compact)
        .border_color(t.faint)
        .on_click(reply(Reply::Decline));
    let cancel = fit(button("question-cancel", "Cancel", None, Look::Default, t), compact).children(command::hint(cx, command::catalog::id::CHAT_CANCEL).map(|key| kbd(&key, t.faint))).on_click(reply(Reply::Cancel));
    let actions = actions_row(compact)
        .child(send)
        .child(focus_ring(decline, t.paper, t.ink, compact))
        .when(!compact, |row| row.child(div().flex_1()))
        .child(cancel);
    let body = div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(12.0))
        .p(px(if compact { 14.0 } else { 16.0 }))
        .rounded(px(8.0))
        .border_w(1.0)
        .border_color(t.faint)
        .bg(t.paper)
        .text_color(t.ink)
        .child(head)
        .child(div().text_size(px(14.0)).child(question.text.clone()))
        .child(grid)
        .child(actions)
        .child(div().text_size(px(12.0)).text_color(t.muted).child(QUESTION_NOTE));
    match focus {
        Some(handle) => {
            let (decline_key, cancel_key) = (on_reply.clone(), on_reply);
            let shown = question.shown;
            body.track_focus(handle)
                .key_context(QUESTION_CONTEXT)
                .on_action(cx.listener(move |this: &mut V, _: &Decline, window, cx| {
                    if armed(shown, Instant::now()) {
                        decline_key(this, Reply::Decline, window, cx);
                    }
                }))
                .on_action(cx.listener(move |this: &mut V, _: &Cancel, window, cx| {
                    if armed(shown, Instant::now()) {
                        cancel_key(this, Reply::Cancel, window, cx);
                    }
                }))
        }
        None => body,
    }
}

// ---------- the design's samples ----------

/// The design's samples, for `--sample` and the tests.
pub mod samples {
    use std::time::Instant;

    use super::{ApprovalCard, DiffLine, EditPreview, LineKind, McpQuestion, Outside, QuestionField, Request};

    /// "Approval · compact, wide": Claude wants to run the settings tests.
    pub fn command(shown: Instant) -> ApprovalCard {
        ApprovalCard {
            provider: "Claude".into(),
            request: Request::Command { command: "pnpm test --filter settings".into(), destructive: None },
            mode: "Ask mode".into(),
            always: Some("pnpm test".into()),
            outside: None,
            explain_focus: false,
            shown,
        }
    }

    /// "Approval edit": Claude wants to edit Settings.svelte.
    pub fn edit(shown: Instant) -> ApprovalCard {
        let line = |kind, text: &str| DiffLine { kind, text: text.to_owned().into() };
        ApprovalCard {
            provider: "Claude".into(),
            request: Request::Edit(EditPreview {
                path: "src/screens/Settings.svelte".into(),
                added: 14,
                removed: 2,
                hunk: "@@ 236,6 @@ Appearance".into(),
                lines: vec![
                    line(LineKind::Removed, "<SelectField label=\"Theme\" disabled />"),
                    line(LineKind::Context, "<ThemeSelect value={settings.theme} />"),
                    line(LineKind::Context, "<SwitchRow label=\"Start at login\" />"),
                    line(LineKind::Added, "<ThemeSelect"),
                    line(LineKind::Added, "options={[\"system\", \"light\", \"dark\"]}"),
                ],
                more: 12,
            }),
            mode: "Ask mode".into(),
            always: Some("edits in src/".into()),
            outside: None,
            explain_focus: true,
            shown,
        }
    }

    /// "Approval long command": a heredoc into /etc with sudo.
    pub fn long_command(shown: Instant) -> ApprovalCard {
        let lines = [
            "$ cat > /etc/hosts.d/flashboard.conf <<'EOF'",
            "# Flashboard local gateway",
            "127.0.0.1   gateway.jev.local",
            "127.0.0.1   usage.jev.local",
            "::1         gateway.jev.local",
            "EOF",
            "sudo systemctl reload systemd-resolved && \\",
            "  resolvectl flush-caches && resolvectl query gateway.jev.local",
        ];
        ApprovalCard {
            provider: "Claude".into(),
            request: Request::LongCommand { lines: lines.iter().map(|line| (*line).into()).collect(), total: 42 },
            mode: "Edit mode".into(),
            always: Some("this command".into()),
            outside: Some(Outside { reach: "/etc/hosts.d · uses sudo".into() }),
            explain_focus: true,
            shown,
        }
    }

    /// "MCP question": linear asks for a team and a priority.
    pub fn mcp_question(shown: Instant) -> McpQuestion {
        McpQuestion {
            server: "linear".into(),
            text: "Which team and priority should the new issue get?".into(),
            fields: vec![
                QuestionField { label: "Team".into(), value: "Flashboard".into(), required: true },
                QuestionField { label: "Priority".into(), value: "High".into(), required: false },
            ],
            waiting_secs: 14,
            shown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_outside_the_folder_cannot_be_remembered_and_focuses_deny() {
        let now = Instant::now();
        let long = samples::long_command(now);
        assert_eq!(long.always_label(), None);
        assert_eq!(long.focus(), Focus::Deny);
        assert!(long.focus_note().starts_with("Focus starts on Deny"));
        let command = samples::command(now);
        assert_eq!(command.always_label().as_deref(), Some("Always allow pnpm test"));
        assert_eq!(command.focus(), Focus::Heading);
    }

    #[test]
    fn a_waiting_call_becomes_its_card() {
        use crate::domain::permission::Change;
        let now = Instant::now();
        let waiting = |call| Waiting { request_id: "p".into(), call, always: Some("cargo test".into()), outside: None };
        let card = ApprovalCard::for_waiting(&waiting(Call::Command("cargo test".into())), "Claude".into(), "Ask mode".into(), now);
        assert!(matches!(card.request, Request::Command { .. }));
        assert_eq!(card.always_label().as_deref(), Some("Always allow cargo test"));
        let long = ApprovalCard::for_waiting(&waiting(Call::Command("cat > a <<'EOF'\nx\nEOF".into())), "Claude".into(), "Ask mode".into(), now);
        assert!(matches!(&long.request, Request::LongCommand { total: 3, lines } if lines[0].starts_with("$ cat")));
        let change = Change { path: "a.rs".into(), removed: vec!["x".into()], added: (0..9).map(|i| format!("l{i}").into()).collect() };
        let edit = ApprovalCard::for_waiting(&waiting(Call::Edit(change)), "Claude".into(), "Edit mode".into(), now);
        assert!(matches!(&edit.request, Request::Edit(e) if e.added == 9 && e.removed == 1 && e.lines.len() == 5 && e.more == 5));
        let outside = Waiting { outside: Some("/etc/hosts".into()), ..waiting(Call::Command("ls".into())) };
        assert_eq!(ApprovalCard::for_waiting(&outside, "Claude".into(), "".into(), now).always_label(), None);
    }

    #[test]
    fn keys_wait_a_quarter_second() {
        let shown = Instant::now();
        assert!(!armed(shown, shown));
        assert!(!armed(shown, shown + Duration::from_millis(249)));
        assert!(armed(shown, shown + ARM_DELAY));
        // A clock read before the card appeared never arms it.
        assert!(!samples::command(shown + ARM_DELAY).armed(shown));
    }

    #[test]
    fn the_head_says_what_it_wants() {
        let now = Instant::now();
        assert_eq!(samples::edit(now).wants(), "wants to edit a file");
        assert_eq!(samples::command(now).wants(), "wants to run a command");
    }

    #[test]
    fn notes_read_as_sentences() {
        assert_eq!(lines_note(42), "42 lines · scroll or PgDn to read all");
        assert_eq!(more_note(12), "12 more lines · Show the whole change ↓");
        assert_eq!(more_note(1), "1 more line · Show the whole change ↓");
        let (lead, rest) = outside_warning(&Outside { reach: "/etc/hosts.d · uses sudo".into() });
        assert_eq!(
            format!("{lead}{rest}"),
            "✗ Outside your working folder: /etc/hosts.d · uses sudo. This can't be remembered, so only once or no."
        );
    }

    #[test]
    fn a_question_waits_and_marks_its_required_fields() {
        let mut question = samples::mcp_question(Instant::now());
        assert_eq!(question.waiting(), "◆ Waiting for you · 0:14");
        assert_eq!(question.fields[0].caption(), "Team (required)");
        assert_eq!(question.fields[1].caption(), "Priority");
        assert!(question.complete());
        question.fields[0].value = " ".into();
        assert!(!question.complete());
        question.waiting_secs = 75;
        assert_eq!(question.waiting(), "◆ Waiting for you · 1:15");
    }
}
