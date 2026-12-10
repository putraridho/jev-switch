//! The current chat (the middle column) and the peek (the wide pane on the right).

use gpui::{div, font, prelude::*, px, Context, Div, SharedString, StyledText, TextRun};

use waffle::button::{button, Look};
use waffle::text::{serif, tracked};
use waffle::{face, Waffle};

use super::screen::AgentsScreen;
use super::widgets::{state_mark, turn_blocks};
use crate::application::monitor::{steerable, Monitor};
use crate::application::ports::Decision;
use crate::domain::agent::{Agent, AgentState, Approval, Ask, Question};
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
        .border_1()
        .border_color(t.rule)
        .rounded(px(10.0))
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
        return column.child(div().text_color(t.faint).child("No chat open. New chat: Ctrl N."));
    };
    let status = match &agent.state {
        AgentState::Working => format!("working {}", board::short_elapsed(agent.elapsed_secs)),
        AgentState::WaitingForYou(_) => format!("waiting {}", board::short_elapsed(agent.waiting_secs)),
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
                .child(serif(agent.title.clone(), 34.0, 38.0))
                .child(div().text_size(px(12.5)).child(meta)),
        )
        .child(div().flex_1())
        .child(speaker(agent, &agent.model, t))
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
pub fn peek(monitor: &Monitor, agent: &Agent, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let (mark, mark_color) = state_mark(&agent.state, t);
    let status = match &agent.state {
        AgentState::WaitingForYou(Ask::Question(_)) => {
            format!("Asked {} ago", board::short_elapsed(agent.waiting_secs))
        }
        AgentState::WaitingForYou(Ask::Approval(_)) => {
            format!("Wants to run a command · {}", board::short_elapsed(agent.waiting_secs))
        }
        AgentState::Working => format!("Working · {}", board::short_elapsed(agent.elapsed_secs)),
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
                .child(button("peek-next", "Next", Some("Ctrl J"), Look::Default, t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.monitor.open_next_waiting();
                        cx.notify();
                    },
                )))
                .child(button("peek-main", "Open as main", Some("Ctrl ↵"), Look::Default, t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.monitor.open_as_main();
                        cx.notify();
                    },
                )))
                .child(button("peek-close", "Close", Some("Esc"), Look::Default, t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.monitor.close_peek();
                        cx.notify();
                    },
                ))),
        );
    let title = div().pt(px(12.0)).px(px(32.0)).child(
        serif(agent.title.clone(), 34.0, 38.0)
            .h(px(38.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis(),
    );
    let meta = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pt(px(6.0))
        .px(px(32.0))
        .pb(px(16.0))
        .border_b_1()
        .border_color(t.rule)
        .text_size(px(13.0))
        .text_color(t.muted)
        .child(format!("{} · ", agent.provider_model()))
        .child(div().font_family(face::MONO).child(agent.repo.clone()))
        .child(format!(" · {progress} · {}", board::long_elapsed(agent.elapsed_secs)))
        .child(div().ml_auto().text_color(t.ink).underline().child("Whole turn"));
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
        AgentState::WaitingForYou(Ask::Approval(approval)) => body = body.child(approval_card(agent, approval, t, cx)),
        AgentState::Working | AgentState::Stopped { .. } => {}
    }
    let column = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(760.0))
        .h_full()
        .overflow_hidden()
        .border_l_1()
        .border_color(t.rule)
        .child(bar)
        .child(title)
        .child(meta)
        .child(body);
    if steerable(agent) {
        column.child(footer(monitor, agent, t, cx))
    } else {
        column
    }
}

fn card(t: &Waffle) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .pt(px(16.0))
        .px(px(16.0))
        .pb(px(14.0))
        .rounded(px(10.0))
        .bg(t.ink)
        .text_color(t.paper)
}

fn card_head(agent: &Agent, words: &str, note: &str, t: &Waffle) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(px(8.0))
        .text_size(px(15.0))
        .child(div().font_family(face::SERIF).text_size(px(21.0)).child(agent.provider.clone()))
        .child(words.to_owned())
        .child(div().ml_auto().text_size(px(12.0)).text_color(t.on_ink_muted).child(note.to_owned()))
}

fn question_card(agent: &Agent, question: &Question, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    card(t)
        .child(card_head(agent, "asks you", &question.note, t))
        .child(div().text_size(px(15.0)).line_height(px(23.0)).child(question.text.clone()))
        .child(div().flex().items_center().gap(px(8.0)).children(question.choices.iter().enumerate().map(
            |(index, choice)| {
                let look = if index == 0 { Look::CardPrimary } else { Look::CardDefault };
                let number = (index + 1).to_string();
                button(SharedString::from(format!("choice-{index}")), choice, Some(&number), look, t).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.choose(index);
                        cx.notify();
                    }),
                )
            },
        )))
}

/// The command in its well: "$ " muted, the destructive part in well alert, the rest in
/// well text.
fn command_well(approval: &Approval, t: &Waffle) -> Div {
    let prompt = "$ ";
    let (destructive, rest) = match approval.destructive.as_deref() {
        Some(part) if approval.command.starts_with(part) => (part, &approval.command[part.len()..]),
        _ => ("", approval.command.as_str()),
    };
    let run = |len: usize, color| TextRun {
        len,
        font: font(face::MONO),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let runs = [
        run(prompt.len(), t.on_ink_muted),
        run(destructive.len(), t.well_alert),
        run(rest.len(), t.well_text),
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect();
    div()
        .py(px(10.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .bg(t.well)
        .text_size(px(13.0))
        .line_height(px(20.0))
        .child(StyledText::new(format!("{prompt}{destructive}{rest}")).with_runs(runs))
}

fn approval_card(agent: &Agent, approval: &Approval, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let decide = |decision: Decision| {
        cx.listener(move |this: &mut AgentsScreen, _: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut Context<AgentsScreen>| {
            this.decide(decision);
            cx.notify();
        })
    };
    card(t)
        .child(card_head(agent, "wants to run a command", &approval.policy, t))
        .child(command_well(approval, t))
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(18.0))
                .text_color(t.on_ink_muted)
                .child(approval.explanation.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(button("allow-once", "Allow once", Some("Alt A"), Look::CardPrimary, t).on_click(decide(Decision::AllowOnce)))
                .when(approval.can_always, |row| {
                    row.child(
                        button("allow-always", "Always allow this command", None, Look::CardDefault, t)
                            .on_click(decide(Decision::AllowAlways)),
                    )
                })
                .child(button("deny", "Deny", Some("Alt D"), Look::CardDefault, t).ml_auto().on_click(decide(Decision::Deny))),
        )
}

/// The footer: the composer and a hint line.
fn footer(monitor: &Monitor, agent: &Agent, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let approval = matches!(agent.state, AgentState::WaitingForYou(Ask::Approval(_)));
    let draft = monitor.draft();
    let (placeholder, action, look, hint) = match &agent.state {
        AgentState::WaitingForYou(Ask::Approval(_)) => (
            "Deny with a note, like \"move it to /tmp instead\"".to_owned(),
            "Deny + next",
            Look::Default,
            "Alt A allows · Alt D denies · Ctrl J moves to the next one waiting",
        ),
        AgentState::WaitingForYou(Ask::Question(_)) => (
            "Write an answer, or pick one above".to_owned(),
            "Send + next",
            Look::Primary,
            "Enter sends · Ctrl J sends and opens the next one waiting",
        ),
        AgentState::Working | AgentState::Stopped { .. } => (
            format!("{} is working. You can write the next message.", agent.provider),
            "Send",
            Look::Primary,
            "Enter sends",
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
    let send_hint = if approval || agent.state.is_waiting() { Some("Ctrl J") } else { None };
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .pt(px(14.0))
        .px(px(32.0))
        .pb(px(18.0))
        .border_t_1()
        .border_color(t.rule)
        .child(composer_box(t).child(text).child(button("send", action, send_hint, look, t).on_click(cx.listener(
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
