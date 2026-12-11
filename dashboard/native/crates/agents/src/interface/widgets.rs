//! The agents monitor's own pieces: state marks, step dots, step rows, shell boxes, prose and
//! tables. The Waffle pieces every screen shares (text, buttons) come from `waffle`.

use gpui::{
    div, AnyElement, font, prelude::*, Div, FontWeight, Hsla, StyledText, TextRun,
};
use waffle::zoom::Borders;
use waffle::px;

use waffle::text::{line_counts, mono, tracked};
use waffle::{face, Waffle};
use crate::domain::agent::{AgentState, Block, Detail, Shell, Span, Step, StepResult};
use crate::domain::board::Dot;

/// The mark and its colour for an agent in `state`.
pub fn state_mark(state: &AgentState, t: &Waffle) -> (&'static str, Hsla) {
    match state {
        AgentState::WaitingForYou(_) => ("◆", t.decide),
        AgentState::Working => ("●", t.ink),
        AgentState::Stopped { .. } if state.is_done() => ("✓", t.added),
        AgentState::Stopped { .. } => ("✗", t.alert),
    }
}

/// The state mark as an element: the glyph for waiting and stopped, and for a working agent a
/// drawn 6 px dot (the design's dot is smaller than the marks face's ●).
pub fn state_glyph(state: &AgentState, t: &Waffle) -> AnyElement {
    let (mark, color) = state_mark(state, t);
    match state {
        AgentState::Working => div().size(px(WORKING_DOT)).flex_none().rounded_full().bg(color).into_any_element(),
        AgentState::WaitingForYou(_) | AgentState::Stopped { .. } => mark.into_any_element(),
    }
}

/// The working dot's diameter.
const WORKING_DOT: f32 = 6.0;

/// How much taller a prose line is for the code inside it.
const CODE_LINE_EXTRA: f32 = 1.0;

/// The colour that tells an agent's state in words (the waiting and stopped status lines).
pub fn state_tone(state: &AgentState, t: &Waffle) -> Hsla {
    match state {
        AgentState::WaitingForYou(_) => t.decide,
        AgentState::Working => t.muted,
        AgentState::Stopped { .. } if state.is_done() => t.muted,
        AgentState::Stopped { .. } => t.alert,
    }
}

/// The result mark at the end of a step row.
pub fn result_mark(result: StepResult, t: &Waffle) -> (&'static str, Hsla) {
    match result {
        StepResult::Done => ("✓", t.added),
        StepResult::Failed => ("✗", t.alert),
        StepResult::Running => ("…", t.faint),
        StepResult::Waiting => ("◆", t.decide),
    }
}

/// Step dots: 6 × 6, gap 3. Ink done, decide waiting, alert failed, a hollow ring not reached.
pub fn dots(dots: &[Dot], t: &Waffle) -> Div {
    div().flex().flex_none().gap(px(3.0)).h(px(6.0)).overflow_hidden().children(dots.iter().map(|dot| {
        let base = div().size(px(6.0)).flex_none().rounded_full();
        match dot {
            Dot::Done => base.bg(t.ink),
            Dot::Waiting => base.bg(t.decide),
            Dot::Failed => base.bg(t.alert),
            Dot::NotReached => base.border_w(1.0).border_color(t.empty_dot),
        }
    }))
}

/// A step row: grid 20 | 64 | 1fr | auto, 13.5/22. "→", the verb in medium, the detail, then
/// the line counts of an edit or the result mark.
pub fn step_row(step: &Step, t: &Waffle) -> Div {
    let detail = match step.kind {
        Detail::Plain => div().text_color(t.muted).child(step.detail.clone()),
        Detail::Link => div().text_color(t.muted).italic().underline().child(step.detail.clone()),
        Detail::Code => mono(step.detail.clone(), 12.5, t.ink),
    };
    let end = match step.lines {
        Some((added, removed)) => line_counts(added, removed, t),
        None => {
            let (mark, color) = result_mark(step.result, t);
            div().flex_none().text_color(color).child(mark)
        }
    };
    div()
        .flex()
        .items_center()
        .h(px(22.0))
        .text_size(px(13.5))
        .line_height(px(22.0))
        .child(div().w(px(20.0)).flex_none().text_color(t.faint).child("→"))
        .child(div().w(px(64.0)).flex_none().font_weight(FontWeight::MEDIUM).child(step.verb.label()))
        .child(detail.flex_1().min_w_0().h(px(22.0)).overflow_hidden().whitespace_nowrap())
        .child(end)
}

/// A shell box: chip fill, r 6, pad 7 12, gap 10, DM Mono 13. The outcome sits right.
pub fn shell_row(shell: &Shell, t: &Waffle) -> Div {
    let outcome = if shell.passed { t.added } else { t.muted };
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .py(px(7.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .bg(t.chip)
        .font_family(face::MONO)
        .text_size(px(13.0))
        .whitespace_nowrap()
        .child(div().text_color(t.faint).child("$"))
        .child(div().child(shell.command.clone()))
        .child(div().ml_auto().text_size(px(12.0)).text_color(outcome).child(shell.outcome.clone()))
}

/// Prose with literal spans in mono, at the parent's size.
pub fn prose(spans: &[Span], color: Hsla) -> StyledText {
    let text: String = spans.iter().map(|span| span.text.as_str()).collect();
    let runs = spans
        .iter()
        .filter(|span| !span.text.is_empty())
        .map(|span| TextRun {
            len: span.text.len(),
            font: font(if span.literal { face::MONO_90 } else { face::SANS }),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        })
        .collect();
    StyledText::new(text).with_runs(runs)
}

/// A table: headers 11 px uppercase faint, rows 13 px with 7 px padding and a rule; the
/// first column in mono.
pub fn table(headers: &[String], rows: &[Vec<String>], t: &Waffle) -> Div {
    let columns = headers.len().max(1);
    let widths = column_widths(columns);
    let cell = |index: usize| {
        let width = widths.get(index).copied().unwrap_or(1.0);
        div().flex_none().w(gpui::relative(width)).pr(px(12.0))
    };
    let header = div()
        .flex()
        .border_b_w(1.0)
        .border_color(t.rule)
        .pb(px(6.0))
        .children(headers.iter().enumerate().map(|(index, label)| cell(index).child(tracked(label, 11.0, 1.1, t.faint))));
    div()
        .flex()
        .flex_col()
        .text_size(px(13.0))
        .child(header)
        .children(rows.iter().map(|row| {
            div()
                .flex()
                .border_b_w(1.0)
                .border_color(t.rule)
                .py(px(7.0))
                .children(row.iter().enumerate().map(|(index, text)| {
                    let content = if index == 0 {
                        mono(text.clone(), 12.5, t.ink)
                    } else {
                        div().child(text.clone())
                    };
                    cell(index).child(content)
                }))
        }))
}

/// Column shares for a table of `columns`, matching the design's installer table.
fn column_widths(columns: usize) -> Vec<f32> {
    match columns {
        3 => vec![0.296, 0.420, 0.284],
        _ => vec![1.0 / columns as f32; columns],
    }
}

/// The blocks of a turn, 14 px apart: steps, shell boxes, prose 15/24 (or `prose_size`) and
/// tables.
pub fn turn_blocks(blocks: &[Block], prose_size: (f32, f32), t: &Waffle) -> Vec<Div> {
    blocks
        .iter()
        .map(|block| match block {
            Block::Steps(steps) => div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .children(steps.iter().map(|step| step_row(step, t))),
            Block::Shell(shell) => shell_row(shell, t),
            Block::Prose(spans) => div()
                .text_size(px(prose_size.0))
                .line_height(px(prose_size.1))
                // A line with inline code stands a pixel taller than its plain neighbours.
                .when(spans.iter().any(|span| span.literal), |block| block.pb(px(CODE_LINE_EXTRA)))
                .child(prose(spans, t.ink)),
            Block::Table { headers, rows } => table(headers, rows, t),
        })
        .collect()
}
