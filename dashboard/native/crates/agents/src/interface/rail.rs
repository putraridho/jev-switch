//! The agents rail: every agent, grouped waiting, working and stopped, on the Chat page.

use gpui::{div, font, prelude::*, Context, Div, FontWeight, SharedString, StyledText, TextRun};
use waffle::zoom::Borders;
use waffle::px;

use waffle::button::{button, Look};
use waffle::text::{key_hint, mono, tracked};
use waffle::{face, Caps, KeyTone, Waffle};

use super::screen::{AgentsScreen, StartSession};
use super::widgets::{state_glyph, state_mark};
use crate::application::monitor::Monitor;
use crate::domain::agent::{Agent, Origin};
use crate::domain::board::{self, Group};

/// The agents rail: 300 wide, a rule on the right, groups in order, a footer.
pub fn rail(monitor: &Monitor, t: &Waffle, cx: &mut Context<AgentsScreen>) -> Div {
    let counts = monitor.counts();
    let rail = monitor.rail();
    let mut column = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(300.0))
        .h_full()
        .overflow_hidden()
        .border_r_w(1.0)
        .border_color(t.rule)
        .child(
            div()
                .flex()
                .items_center()
                .pt(px(20.0))
                .pr(px(16.0))
                .pb(px(12.0))
                .pl(px(24.0))
                .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child("Agents"))
                .child(
                    button("new", "New", command::hint(cx, command::catalog::id::NEW_SESSION).as_deref(), Look::Default, t)
                        .ml_auto()
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(StartSession))),
                ),
        );
    for group in Group::ALL {
        let members: Vec<&Agent> = rail.iter().copied().filter(|agent| Group::of(&agent.state) == group).collect();
        if members.is_empty() {
            continue;
        }
        column = column.child(group_label(group, counts.in_group(group), command::hint(cx, command::catalog::id::NEXT_WAITING).as_deref(), t));
        for agent in members {
            let selected = monitor.selected() == Some(agent.id);
            column = column.child(rail_row(agent, selected, t, cx));
        }
    }
    column.child(
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .mt_auto()
            .py(px(12.0))
            .px(px(24.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .text_size(px(13.0))
            .text_color(t.muted)
            .child("Go to")
            .children(command::hint(cx, command::catalog::id::GO_TO).map(|hint| key_hint(&hint, Caps::on(t))))
            .child(div().ml_auto().child(format!("{} live", counts.live()))),
    )
}

/// The elapsed time's least width: the title ends 8 px before it.
const ELAPSED_MIN: f32 = 28.0;

fn group_label(group: Group, count: usize, next: Option<&str>, t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .pt(px(16.0))
        .px(px(24.0))
        .pb(px(6.0))
        .child(tracked(group.label(), 11.0, 1.1, t.faint))
        .child(mono(count.to_string(), 11.0, t.faint))
        .when(group == Group::WaitingForYou, |row| row.children(next.map(|hint| key_hint(hint, Caps::on(t).tone(KeyTone::Decide)).ml_auto())))
}

/// "Codex · lunagraph · here": sans with the repo in mono, on one line.
fn who_line(agent: &Agent, t: &Waffle) -> StyledText {
    let lead = format!("{} · ", agent.provider);
    let tail = if agent.here { " · here" } else { "" };
    let text = format!("{lead}{}{tail}", agent.repo);
    let run = |len: usize, family: &'static str| TextRun {
        len,
        font: font(family),
        color: t.muted,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let mut runs = vec![run(lead.len(), face::SANS), run(agent.repo.len(), face::MONO_96)];
    if !tail.is_empty() {
        runs.push(run(tail.len(), face::SANS));
    }
    StyledText::new(text).with_runs(runs)
}

fn rail_row(agent: &Agent, selected: bool, t: &Waffle, cx: &mut Context<AgentsScreen>) -> impl IntoElement {
    let (_, mark_color) = state_mark(&agent.state, t);
    let elapsed = if agent.state.is_waiting() { agent.waiting_secs } else { agent.elapsed_secs };
    let activity_color = super::widgets::state_tone(&agent.state, t);
    let prefix = if agent.origin == Origin::Terminal { "▸_ " } else { "" };
    let id = agent.id;
    let line = |height: f32| div().h(px(height)).overflow_hidden().whitespace_nowrap();
    div()
        .id(SharedString::from(format!("agent-{}", agent.id.0)))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .mr(px(16.0))
        .pt(px(9.0))
        .pr(px(16.0))
        .pb(px(9.0))
        .pl(px(22.0))
        .border_l_w(2.0)
        .border_color(if selected { t.ink } else { gpui::transparent_black() })
        .rounded_r(px(6.0))
        .when(selected, |row| row.bg(t.chip))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.monitor.open(id);
            cx.notify();
        }))
        .child(
            line(20.0)
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(16.0)).flex_none().flex().justify_center().text_size(px(12.0)).text_color(mark_color).child(state_glyph(&agent.state, t)))
                .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().child(agent.title.clone()))
                .child(mono(board::short_elapsed(elapsed), 11.5, t.faint).flex_none().min_w(px(ELAPSED_MIN)).text_right()),
        )
        .child(line(18.0).ml(px(24.0)).text_size(px(12.5)).line_height(px(18.0)).child(who_line(agent, t)))
        .child(
            line(18.0)
                .ml(px(24.0))
                .font_family(face::MONO)
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(activity_color)
                .text_ellipsis()
                .child(format!("{prefix}{}", board::activity(agent))),
        )
}
