//! Small pieces every screen shares: text in a face, buttons, key hints, marks, step dots,
//! step rows, shell boxes, prose and tables. Each takes the tokens it draws with.

use gpui::{
    div, font, prelude::*, px, Div, FontWeight, Hsla, SharedString, Stateful, StyledText, TextRun,
};

use super::theme::{face, Waffle};
use crate::domain::agent::{AgentState, Block, Detail, Shell, Span, Step, StepResult};
use crate::domain::board::Dot;

/// Text in DM Mono at `size`.
pub fn mono(text: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    div().font_family(face::MONO).text_size(px(size)).text_color(color).child(text.into())
}

/// Text in Instrument Serif at `size` on `line` px.
pub fn serif(text: impl Into<SharedString>, size: f32, line: f32) -> Div {
    div()
        .font_family(face::SERIF)
        .text_size(px(size))
        .line_height(px(line))
        .child(text.into())
}

/// A key hint ("Ctrl J"): DM Mono 11.
pub fn key_hint(text: &str, color: Hsla) -> Div {
    mono(text.to_owned(), 11.0, color)
}

/// An uppercase label with letter spacing (`tracking` px after each letter), which GPUI
/// text has no setting for, so each letter is its own box.
pub fn tracked(text: &str, size: f32, tracking: f32, color: Hsla) -> Div {
    div()
        .flex()
        .flex_none()
        .text_size(px(size))
        .text_color(color)
        .children(text.to_uppercase().chars().map(move |letter| {
            let glyph = if letter == ' ' { '\u{00a0}' } else { letter };
            div().mr(px(tracking)).child(SharedString::from(glyph.to_string()))
        }))
}

/// How a button is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Look {
    /// A rule border on paper.
    Default,
    /// Ink fill, paper text.
    Primary,
    /// On the ink card: paper fill, ink text.
    CardPrimary,
    /// On the ink card: an on-ink muted border, paper text.
    CardDefault,
}

/// A button: h 32, pad 0 12, r 6, 13 px, with an optional key hint after the label.
pub fn button(id: impl Into<SharedString>, label: &str, hint: Option<&str>, look: Look, t: &Waffle) -> Stateful<Div> {
    let (fill, border, text, hint_color) = match look {
        Look::Default => (Some(t.paper), t.rule, t.ink, t.faint),
        Look::Primary => (Some(t.ink), t.ink, t.paper, t.on_ink_muted),
        Look::CardPrimary => (Some(t.paper), t.paper, t.ink, t.faint),
        Look::CardDefault => (None, t.on_ink_muted, t.paper, t.on_ink_muted),
    };
    let base = div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .h(px(32.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(border)
        .text_size(px(13.0))
        .text_color(text)
        .whitespace_nowrap()
        .cursor_pointer()
        .child(label.to_owned());
    let base = match fill {
        Some(fill) => base.bg(fill),
        None => base,
    };
    match hint {
        Some(hint) => base.child(key_hint(hint, hint_color)),
        None => base,
    }
}

/// The mark and its colour for an agent in `state`.
pub fn state_mark(state: &AgentState, t: &Waffle) -> (&'static str, Hsla) {
    match state {
        AgentState::WaitingForYou(_) => ("◆", t.decide),
        AgentState::Working => ("●", t.ink),
        AgentState::Stopped { .. } => ("✗", t.alert),
    }
}

/// The colour that tells an agent's state in words (the waiting and stopped status lines).
pub fn state_tone(state: &AgentState, t: &Waffle) -> Hsla {
    match state {
        AgentState::WaitingForYou(_) => t.decide,
        AgentState::Working => t.muted,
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
            Dot::NotReached => base.border_1().border_color(t.empty_dot),
        }
    }))
}

/// "+31 −2", added and removed lines 6 px apart, DM Mono 12.
pub fn line_counts(added: u32, removed: u32, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(6.0))
        .child(mono(format!("+{added}"), 12.0, t.added))
        .child(mono(format!("−{removed}"), 12.0, t.alert))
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
        .border_b_1()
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
                .border_b_1()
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
                .child(prose(spans, t.ink)),
            Block::Table { headers, rows } => table(headers, rows, t),
        })
        .collect()
}
