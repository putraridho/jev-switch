//! The overview board: every agent as a card, 3 × 2, cells sharing the height.

use gpui::{div, prelude::*, Context, Div, SharedString};
use waffle::px;

use waffle::button::{button, Look};
use waffle::notch::notched_card;
use waffle::text::{mono, serif};
use waffle::{face, Waffle};

use super::screen::{AgentsScreen, StartSession};
use super::widgets::{dots, result_mark, state_glyph, state_mark, state_tone};
use crate::application::monitor::{answerable, Monitor};
use crate::application::ports::Decision;
use crate::domain::agent::{Agent, AgentState, Ask, Origin, StepResult};
use crate::domain::board::{self, step_dots};
use crate::domain::wording;

/// Cards per row.
const COLUMNS: usize = 3;

/// The board: pad 24 32 28, gap 20. A head with the counts, then the grid.
pub fn board(monitor: &Monitor, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let counts = monitor.counts();
    let head = div()
        .flex()
        .items_end()
        .gap(px(16.0))
        .child(serif("Agents", 44.0, 48.0))
        .child(div().pb(px(6.0)).text_color(t.muted).child(counts.words()))
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .pb(px(4.0))
                .ml_auto()
                .child(
                    button("new", "New session", command::hint(cx, command::catalog::id::NEW_SESSION).as_deref(), Look::Default, t)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(StartSession))),
                )
                .child(button("back", "Back to chat", command::hint(cx, command::catalog::id::CHAT).as_deref(), Look::Default, t).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.monitor.toggle_board();
                        cx.notify();
                    },
                ))),
        );
    let agents = monitor.board();
    if agents.is_empty() {
        return frame(head).child(empty(t, cx));
    }
    let rows = agents.chunks(COLUMNS).map(|row| {
        let mut cells: Vec<Div> = row.iter().map(|agent| card(agent, t, cx)).collect();
        while cells.len() < COLUMNS {
            cells.push(div());
        }
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(16.0))
            .children(cells.into_iter().map(|cell| cell.flex_1().flex_basis(px(0.0)).min_w_0()))
    });
    frame(head).child(div().flex().flex_col().flex_1().min_h_0().gap(px(16.0)).children(rows))
}

/// The board's frame (pad 24 32 28, gap 20) with its head.
fn frame(head: Div) -> Div {
    div().flex().flex_col().flex_1().min_h_0().gap(px(20.0)).pt(px(24.0)).px(px(32.0)).pb(px(28.0)).overflow_hidden().child(head)
}

/// What the board shows before any session runs: what it is for, how to fill it, and a
/// button that starts the first session.
fn empty(t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .pt(px(48.0))
        .max_w(px(560.0))
        .child(serif(wording::BOARD_EMPTY_TITLE, 28.0, 32.0))
        .child(div().text_size(px(14.0)).line_height(px(22.0)).text_color(t.muted).child(wording::BOARD_EMPTY_BODY))
        .child(
            div().flex().pt(px(12.0)).child(
                button("start", wording::BOARD_EMPTY_START, command::hint(cx, command::catalog::id::NEW_SESSION).as_deref(), Look::Primary, t)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(StartSession))),
            ),
        )
}

fn card(agent: &Agent, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let (_, mark_color) = state_mark(&agent.state, t);
    let (status, since) = match &agent.state {
        AgentState::WaitingForYou(_) => (board::status_words(&agent.state), agent.waiting_secs),
        _ => (board::status_words(&agent.state), agent.elapsed_secs),
    };
    let terminal = if agent.origin == Origin::Terminal { " · terminal" } else { "" };
    // The mark sits in the notch, so this line starts past it.
    let top = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .pl(px(10.0))
        .text_size(px(12.5))
        .text_color(t.muted)
        .child(
            div()
                .flex()
                .child(format!("{} · ", agent.provider))
                .child(div().font_family(face::MONO).child(agent.repo.clone()))
                .child(terminal),
        )
        .child(
            div()
                .ml_auto()
                .text_color(state_tone(&agent.state, t))
                .child(format!("{status} · {}", board::short_elapsed(since))),
        );
    let progress = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .text_size(px(12.0))
        .text_color(t.faint)
        .child(dots(&step_dots(agent.step_count, &agent.state), t))
        .child(div().flex_none().ml_auto().child(format!("{} steps", agent.step_count)));
    let rows = div().flex().flex_col().gap(px(4.0)).children(board::card_rows(agent).into_iter().map(|row| {
        let tone = match row.result {
            StepResult::Waiting => t.decide,
            StepResult::Failed => t.alert,
            StepResult::Done | StepResult::Running => t.ink,
        };
        let (end, end_color) = result_mark(row.result, t);
        div()
            .flex()
            .items_center()
            .h(px(20.0))
            .text_size(px(12.5))
            .child(div().w(px(20.0)).flex_none().text_color(t.faint).child("→"))
            .child(mono(row.text, 12.0, tone).flex_1().min_w_0().h(px(20.0)).overflow_hidden().whitespace_nowrap())
            .child(div().flex_none().text_color(end_color).child(end))
    }));
    let border = if agent.state.is_waiting() { t.decide } else { t.rule };
    notched_card(state_glyph(&agent.state, t), mark_color, border)
        .flex()
        .flex_col()
        .gap(px(10.0))
        .pt(px(16.0))
        .px(px(18.0))
        .pb(px(16.0))
        .overflow_hidden()
        .child(top)
        .child(serif(agent.title.clone(), 24.0, 28.0).h(px(28.0)).flex_none().overflow_hidden().whitespace_nowrap().text_ellipsis())
        .child(progress)
        .child(div().h(px(40.0)).flex_none().overflow_hidden().relative().top(px(-1.0)).text_size(px(13.5)).line_height(px(20.0)).child(agent.summary.clone()))
        .child(rows)
        .child(card_footer(agent, t, cx))
}

fn card_footer(agent: &Agent, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let id = agent.id;
    let key = |name: &str| SharedString::from(format!("{name}-{}", id.0));
    let peek = button(key("peek"), "Peek", Some("Space"), Look::Default, t)
        .ml_auto()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.monitor.open(id);
            cx.notify();
        }));
    let footer = div().flex().items_center().gap(px(6.0)).mt_auto();
    if !answerable(agent) {
        return footer.child(mono("Watch only · terminal", 11.0, t.faint)).child(peek);
    }
    let also_asked = (agent.origin == Origin::Terminal).then(|| mono(wording::ALSO_IN_TERMINAL, 11.0, t.faint).ml(px(4.0)));
    let decide = |decision: Decision| {
        cx.listener(move |this: &mut AgentsScreen, _: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut Context<AgentsScreen>| {
            this.decide_for(id, decision);
            cx.notify();
        })
    };
    let footer = match &agent.state {
        AgentState::WaitingForYou(Ask::Approval(_)) => footer
            .child(button(key("allow"), "Allow", None, Look::Primary, t).on_click(decide(Decision::AllowOnce)))
            .child(button(key("deny"), "Deny", None, Look::Default, t).on_click(decide(Decision::Deny))),
        AgentState::WaitingForYou(Ask::Question(_)) => footer.child(
            button(key("answer"), "Answer", Some("Space"), Look::Primary, t).on_click(cx.listener(move |this, _, _, cx| {
                this.monitor.open(id);
                cx.notify();
            })),
        ),
        AgentState::Working => footer.child(button(key("stop"), "Stop", None, Look::Default, t).on_click(cx.listener(
            move |this, _, _, cx| {
                this.stop(id);
                cx.notify();
            },
        ))),
        // A finished turn has nothing to retry: Peek (or the chat) carries on from it.
        AgentState::Stopped { .. } if agent.state.is_done() => footer,
        AgentState::Stopped { .. } => footer.child(button(key("retry"), "Retry on Auto", None, Look::Default, t).on_click(
            cx.listener(move |this, _, _, cx| {
                this.retry(id);
                cx.notify();
            }),
        )),
    };
    footer.children(also_asked).child(peek)
}
