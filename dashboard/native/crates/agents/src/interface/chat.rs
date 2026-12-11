//! The current chat (the middle column) and the peek (the wide pane on the right).

use command::catalog::id;
use gpui::{div, font, prelude::*, Context, Div, FocusHandle, SharedString, StyledText, TextRun};
use waffle::zoom::Borders;
use waffle::px;

use waffle::approval::{self, Action, CardColors, HeadType, Surface};
use waffle::button::{button, Look};
use waffle::text::{button_hint, serif, tracked};
use waffle::focus::Ring;
use waffle::{face, Waffle};

use super::screen::AgentsScreen;
use super::widgets::{state_mark, turn_blocks};
use crate::application::monitor::{answerable, Monitor};
use crate::application::ports::Decision;
use crate::domain::agent::{Agent, AgentState, Approval, Ask, Origin, Question, Verb};
use crate::domain::wording;
use crate::domain::board;

/// The speaker line: the provider in serif 26/30, then the model and time as a small tag.
fn speaker(agent: &Agent, tag: &str, t: &Waffle) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(px(8.0))
        .child(serif(agent.provider.clone(), 26.0, 30.0))
        .child(tracked(tag, 11.0, 0.88, t.faint))
}

/// GPUI sets Instrument Serif a pixel lower in its line than the design's browser does.
const SERIF_RISE: f32 = 1.0;

/// A composer box: 1px rule, r 10, pad 12 12 12 14, gap 10.
fn composer_box(t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .pt(px(12.0))
        .pr(px(12.0))
        .pb(px(12.0))
        .pl(px(14.0))
        .border_w(1.0)
        .border_color(t.rule)
        .rounded(px(10.0))
}

/// The peek's focus targets: where focus lands when an agent that waits on you opens.
pub struct Handles<'a> {
    /// The reply box.
    pub reply: &'a FocusHandle,
    /// The approval card.
    pub card: &'a FocusHandle,
    /// Whether the card has focus now (its default choice then shows the ring).
    pub card_focused: bool,
}

/// The middle column: the chat open here, its title on top and its latest turn at the bottom.
pub fn current_chat(monitor: &Monitor, t: &Waffle) -> Div {
    let column = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .gap(px(14.0))
        .py(px(32.0))
        .px(px(40.0))
        .overflow_hidden();
    let Some(agent) = monitor.current() else {
        return column.child(div().text_color(t.faint).child("No chat open."));
    };
    let status = match &agent.state {
        AgentState::Working => format!("working {}", board::short_elapsed(agent.elapsed_secs)),
        AgentState::WaitingForYou(_) => format!("waiting {}", board::short_elapsed(agent.waiting_secs)),
        AgentState::Stopped { .. } if agent.state.is_done() => "done".to_owned(),
        AgentState::Stopped { .. } => "stopped".to_owned(),
    };
    let meta_lead = format!("{} · {} · ", agent.provider, agent.model);
    let meta_tail = format!(" · {status}");
    let run = |len: usize, family: &'static str| TextRun {
        len,
        font: font(family),
        color: t.muted,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let meta = StyledText::new(format!("{meta_lead}{}{meta_tail}", agent.repo)).with_runs(vec![
        run(meta_lead.len(), face::SANS),
        run(agent.repo.len(), face::MONO),
        run(meta_tail.len(), face::SANS),
    ]);
    column
        .child(
            div()
                .child(serif(agent.title.clone(), 34.0, 38.0).relative().top(px(-SERIF_RISE)))
                .child(div().text_size(px(12.5)).child(meta)),
        )
        .child(div().flex_1())
        .child(speaker(agent, &agent.model, t).relative().top(px(SERIF_RISE)))
        .children(turn_blocks(&agent.turn, (14.5, 23.0), t))
        .child(
            composer_box(t)
                .mt(px(6.0))
                .child(div().flex_1().min_w_0().text_color(t.faint).child(format!(
                    "{} is working. You can write the next message.",
                    agent.provider
                ))),
        )
}

/// The peek: 760 wide, a rule on the left. Bar, title, meta, body, and a footer for
/// agents that can be steered.
pub fn peek(monitor: &Monitor, agent: &Agent, branch: Option<&changes::domain::branch::Branch>, handles: &Handles, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let (mark, mark_color) = state_mark(&agent.state, t);
    let status = match &agent.state {
        AgentState::WaitingForYou(Ask::Question(_)) => {
            format!("Asked {} ago", board::short_elapsed(agent.waiting_secs))
        }
        AgentState::WaitingForYou(Ask::Approval(approval)) => {
            format!("{} · {}", board::capitalized(approval.verb.wants()), board::short_elapsed(agent.waiting_secs))
        }
        AgentState::Working => format!("Working · {}", board::short_elapsed(agent.elapsed_secs)),
        AgentState::Stopped { .. } if agent.state.is_done() => "Done".to_owned(),
        AgentState::Stopped { reason } => format!("Stopped · {reason}"),
    };
    let progress = match &agent.state {
        AgentState::WaitingForYou(Ask::Approval(_)) => format!("step {}", agent.step_count),
        _ => format!("{} steps", agent.step_count),
    };
    let bar = div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .pt(px(16.0))
        .px(px(32.0))
        .text_size(px(13.0))
        .child(div().text_color(mark_color).child(format!("{mark} {status}")))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .ml_auto()
                .child(button("peek-next", "Next", command::hint(cx, id::NEXT_WAITING).as_deref(), Look::Default, t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.monitor.open_next_waiting();
                        cx.notify();
                    },
                )))
                .child(button("peek-main", "Open as main", command::hint(cx, id::OPEN_AS_MAIN).as_deref(), Look::Default, t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.monitor.open_as_main();
                        cx.notify();
                    },
                )))
                .child(button("peek-close", "Close", command::hint(cx, id::CLOSE_PEEK).as_deref(), Look::Default, t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.monitor.close_peek();
                        cx.notify();
                    },
                ))),
        );
    let title = div().pt(px(12.0)).px(px(32.0)).child(
        serif(agent.title.clone(), 34.0, 38.0)
            .relative()
            .top(px(-SERIF_RISE))
            .h(px(38.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis(),
    );
    let id = agent.id;
    let meta = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pt(px(6.0))
        .px(px(32.0))
        .pb(px(16.0))
        .border_b_w(1.0)
        .border_color(t.rule)
        .text_size(px(13.0))
        .text_color(t.muted)
        .child(format!("{} · ", agent.provider_model()))
        .child(div().font_family(face::MONO).child(agent.repo.clone()))
        .children(branch.map(|branch| {
            div().flex().items_center().gap(px(6.0)).child(" · ").child(changes::interface::peek::branch_span(branch, t))
        }))
        .child(format!(" · {progress}"))
        .children(branch.map(|_| {
            changes::interface::peek::changes_link("peek-changes", t)
                .ml_auto()
                .mr(px(12.0))
                .on_click(cx.listener(move |this, _, _, cx| this.open_changes(id, cx)))
        }))
        .child(div().when(branch.is_none(), |d| d.ml_auto()).text_color(t.ink).underline().child("Whole turn"));
    let tag = format!("{} · {}", agent.model, board::long_elapsed(agent.elapsed_secs));
    let mut body = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap(px(14.0))
        .py(px(20.0))
        .px(px(32.0))
        .overflow_hidden()
        .child(speaker(agent, &tag, t))
        .children(turn_blocks(&agent.turn, (15.0, 24.0), t));
    match &agent.state {
        AgentState::WaitingForYou(Ask::Question(question)) => body = body.child(question_card(agent, question, t, cx)),
        AgentState::WaitingForYou(Ask::Approval(approval)) => {
            body = body.child(
                approval_card(agent, approval, handles.card_focused, t, cx)
                    .mt(px(1.0))
                    .id("approval-card")
                    .key_context(command::catalog::APPROVAL_CARD)
                    .track_focus(handles.card),
            )
        }
        AgentState::Working | AgentState::Stopped { .. } => {}
    }
    if agent.origin == Origin::Terminal && agent.state.is_waiting() {
        body = body.child(
            div()
                .flex()
                .gap(px(8.0))
                .text_size(px(12.5))
                .text_color(t.muted)
                .child(div().font_family(face::MONO).text_color(t.faint).child("\u{25b8}_"))
                .child(wording::also_asked_in_terminal(&agent.repo)),
        );
    }
    let column = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(760.0))
        .h_full()
        .overflow_hidden()
        .border_l_w(1.0)
        .border_color(t.rule)
        .child(bar)
        .child(title)
        .child(meta)
        .child(body);
    if answerable(agent) {
        column.child(footer(monitor, agent, handles.reply, t, cx))
    } else {
        column
    }
}

/// The agents monitor's approval card: an inverse Waffle approval card, r 10, pad 16 16 14.
fn card(t: &Waffle) -> (Div, CardColors) {
    let colors = CardColors::new(Surface::Inverse, t);
    (approval::card(&colors).pt(px(16.0)).px(px(16.0)).pb(px(14.0)).rounded(px(10.0)), colors)
}

/// The card's head: the provider in serif 21, 8 px before what it wants.
const HEAD: HeadType = HeadType { name: 21.0, gap: 8.0, words_drop: 0.0, note_drop: 0.0 };

/// The head's line box is taller than its glyphs: the design's baseline-aligned row of a 21 px
/// serif and 15 px words stands 2 px higher than GPUI's.
const HEAD_EXTRA: f32 = 2.0;

/// The question's 15 px text sits on 23 px lines, and the design's block is 1 px taller.
const QUESTION_EXTRA: f32 = 1.0;

fn question_card(agent: &Agent, question: &Question, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let (card, colors) = card(t);
    card.child(approval::head(agent.provider.clone(), "asks you", question.note.clone(), HEAD, &colors).pb(px(HEAD_EXTRA)))
        .child(div().text_size(px(15.0)).line_height(px(23.0)).pb(px(QUESTION_EXTRA)).child(question.text.clone()))
        .child(div().flex().items_center().gap(px(8.0)).children(question.choices.iter().enumerate().map(
            |(index, choice)| {
                let look = if index == 0 { Look::CardPrimary } else { Look::CardDefault };
                let number = (index + 1).to_string();
                button(SharedString::from(format!("choice-{index}")), choice, Some(&number), look, t)
                    .on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.choose(index);
                        cx.notify();
                    }),
                )
            },
        )))
}

fn approval_card(agent: &Agent, approval: &Approval, card_focused: bool, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let decide = |decision: Decision| {
        cx.listener(move |this: &mut AgentsScreen, _: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut Context<AgentsScreen>| {
            this.decide(decision);
            cx.notify();
        })
    };
    let (card, colors) = card(t);
    let act = |id: &'static str, label: &str, hint: Option<&str>, kind: Action| {
        approval::action(id, label, kind, &colors, t).children(hint.map(|hint| button_hint(hint, colors.hint(kind))))
    };
    // The choice Enter presses shows the ring while the card has focus (a call outside the
    // folder starts on Deny).
    let ring = Ring::on(colors.fill, colors.text).shadows();
    let deny_first = approval.destructive.is_some();
    let (allow_hint, always_hint, deny_hint) =
        (command::hints(cx, id::ALLOW), command::hints(cx, id::ALLOW_ALWAYS), command::hints(cx, id::DENY));
    card.child(approval::head(agent.provider.clone(), approval.verb.wants(), approval.policy.clone(), HEAD, &colors).pb(px(HEAD_EXTRA + 1.0)))
        .child(if approval.verb == Verb::Run {
            approval::command_well(&approval.command, approval.destructive.as_deref(), &colors)
        } else {
            approval::well(&colors).child(approval.command.clone())
        })
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(18.0))
                .text_color(colors.muted)
                .child(approval.explanation.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    act("allow-once", "Allow once", allow_hint.as_deref(), Action::Primary)
                        .when(card_focused && !deny_first, |button| button.shadow(ring.clone()))
                        .on_click(decide(Decision::AllowOnce)),
                )
                .when(approval.can_always, |row| {
                    row.child(
                        act("allow-always", approval.verb.always(), always_hint.as_deref(), Action::Ghost)
                            .on_click(decide(Decision::AllowAlways)),
                    )
                })
                .child(
                    act("deny", "Deny", deny_hint.as_deref(), Action::Ghost)
                        .ml_auto()
                        .when(card_focused && deny_first, |button| button.shadow(ring.clone()))
                        .on_click(decide(Decision::Deny)),
                ),
        )
}

/// The footer: the composer and a hint line.
fn footer(monitor: &Monitor, agent: &Agent, reply: &FocusHandle, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let approval = matches!(agent.state, AgentState::WaitingForYou(Ask::Approval(_)));
    let draft = monitor.draft();
    let next = command::hint(cx, id::NEXT_WAITING).unwrap_or_default();
    let (placeholder, action, look, hint) = match &agent.state {
        AgentState::WaitingForYou(Ask::Approval(_)) => (
            "Deny with a note, like \"move it to /tmp instead\"".to_owned(),
            "Deny + next",
            Look::Default,
            format!(
                "{} allows · {} denies · {next} moves to the next one waiting",
                command::hint(cx, id::ALLOW).unwrap_or_default(),
                command::hint(cx, id::DENY).unwrap_or_default()
            ),
        ),
        AgentState::WaitingForYou(Ask::Question(_)) => (
            "Write an answer, or pick one above".to_owned(),
            "Send + next",
            Look::Primary,
            format!("Enter sends · {next} sends and opens the next one waiting"),
        ),
        AgentState::Working | AgentState::Stopped { .. } => (
            format!("{} is working. You can write the next message.", agent.provider),
            "Send",
            Look::Primary,
            "Enter sends".to_owned(),
        ),
    };
    let text = if draft.is_empty() {
        div().flex_1().min_w_0().text_color(t.faint).child(placeholder)
    } else {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .child(draft.to_owned())
            .child(div().w(px(1.5)).h(px(17.0)).bg(t.ink))
    };
    let more = monitor.more_waiting();
    let send_hint = (approval || agent.state.is_waiting()).then(|| next.clone());
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .pt(px(14.0))
        .px(px(32.0))
        .pb(px(18.0))
        .border_t_w(1.0)
        .border_color(t.rule)
        .child(
            composer_box(t)
                .id("reply")
                .key_context("ReplyBox")
                .track_focus(reply)
                .on_key_down(cx.listener(AgentsScreen::on_reply_key))
                .child(text)
                .child(button("send", action, send_hint.as_deref(), look, t).on_click(cx.listener(
            |this, _, _, cx| {
                this.send_and_next();
                cx.notify();
            },
        ))))
        .child(
            div()
                .flex()
                .text_size(px(12.0))
                .text_color(t.faint)
                .child(hint)
                .when(more > 0, |row| row.child(div().ml_auto().child(format!("{more} more waiting")))),
        )
}
