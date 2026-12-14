//! GPUI rendering of conversation items, turns, step bars, logs, failover details and fail cards.

use gpui::{div, prelude::*, px, AnyElement, Div, FontWeight, SharedString};
use turnout_kit::interface::parts::{brand_mark, button, code_span, file_chip, icon_button, status_dot, turnout_icon};
use turnout_kit::{IconName, Palette, Status, MONO, SERIF};

use crate::domain::{
    ConversationItem, FailCardSpec, InlineSpan, LogBlockSpec, LogStatus, SentItem, StepBarSpec,
    StepListEntry, StepState, SwitchDetailsSpec, TurnActionsSpec, TurnBlock, TurnHeaderKind,
};
use crate::interface::composer::{render_attachment_pill, render_media_tile, render_more_chip};
use crate::interface::markdown::render_markdown_blocks;

/// Renders the scrolling/flex conversation area (`Conversation`: `flex_1`, `gap(20)`, `padding: 32 24 16`).
pub fn render_conversation(items: &[ConversationItem], p: &Palette) -> Div {
    let mut col = div()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .pt(px(32.0))
        .px(px(24.0))
        .pb(px(16.0));
    for item in items {
        col = col.child(render_conversation_item(item, p));
    }
    col
}

fn render_conversation_item(item: &ConversationItem, p: &Palette) -> AnyElement {
    match item {
        ConversationItem::Heading { title, started, menu_open } => {
            let heading = div()
                .flex()
                .items_baseline()
                .justify_between()
                .gap(px(16.0))
                .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child(SharedString::from(title.clone())))
                .children((!started.is_empty()).then(|| {
                    div().text_size(px(12.0)).text_color(p.muted).flex_none().child(SharedString::from(started.clone()))
                }));
            if let Some(open) = menu_open {
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(div().flex_1().min_w_0().child(heading))
                    .child(icon_button(IconName::More, *open, None, p))
                    .into_any_element()
            } else {
                heading.into_any_element()
            }
        }
        ConversationItem::RoutingNote { mark, text } => div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(12.0))
            .text_color(p.muted)
            .child(brand_mark(*mark, 12.0, p.muted))
            .child(SharedString::from(text.clone()))
            .into_any_element(),
        ConversationItem::FromTerminal { time } => div()
            .self_end()
            .flex()
            .items_center()
            .gap(px(6.0))
            .mb(px(-14.0))
            .text_size(px(12.0))
            .text_color(p.muted)
            .child(turnout_icon(IconName::Terminal, 12.0, p.muted))
            .child(format!("Typed in the terminal · {time}"))
            .into_any_element(),
        ConversationItem::UserMessage(text) => user_bubble(text, p).self_end().into_any_element(),
        ConversationItem::SentMessage { rows, text, meta } => {
            let mut wrap = div().self_end().max_w(px(680.0)).flex().flex_col().items_end().gap(px(6.0));
            for row in rows {
                let mut r = div().flex().flex_wrap().gap(px(6.0)).items_end().justify_end();
                for sent in row {
                    let el: AnyElement = match sent {
                        SentItem::MediaTile { kind, width, height, duration } => {
                            render_media_tile(*kind, *width, *height, duration, p).into_any_element()
                        }
                        SentItem::Pill { kind, name, meta, full, hovered } => render_attachment_pill(
                            *kind,
                            name,
                            meta,
                            false,
                            None,
                            full,
                            *hovered,
                            p,
                        )
                        .into_any_element(),
                        SentItem::MoreChip { label, open } => render_more_chip(label, *open, p).into_any_element(),
                    };
                    r = r.child(el);
                }
                wrap = wrap.child(r);
            }
            wrap = wrap.child(user_bubble(text, p));
            if !meta.is_empty() {
                wrap = wrap.child(div().text_size(px(12.0)).text_color(p.faint).child(SharedString::from(meta.clone())));
            }
            wrap.into_any_element()
        }
        ConversationItem::Turn(blocks) => {
            let mut turn = div().w_full().min_w_0().flex().flex_col().gap(px(12.0));
            for block in blocks {
                turn = turn.child(render_turn_block(block, p));
            }
            turn.into_any_element()
        }
        ConversationItem::WorkingLine { text, code } => {
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(p.text2)
                .child(status_dot(Status::Working, p))
                .child(SharedString::from(text.clone()));
            if !code.is_empty() {
                row = row.child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(code.clone())));
            }
            row.into_any_element()
        }
        ConversationItem::InfoNote { icon, title, text } => div()
            .flex()
            .items_start()
            .gap(px(12.0))
            .py(px(10.0))
            .px(px(14.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .bg(p.chrome)
            .text_size(px(12.0))
            .line_height(px(18.0))
            .text_color(p.muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .flex_none()
                    .text_color(p.text2)
                    .child(turnout_icon(*icon, 12.0, p.muted))
                    .child(SharedString::from(title.clone())),
            )
            .child(div().flex_1().child(SharedString::from(text.clone())))
            .into_any_element(),
    }
}

fn user_bubble(text: &str, p: &Palette) -> Div {
    div()
        .max_w(px(520.0))
        .py(px(8.0))
        .px(px(12.0))
        .rounded_tl(px(14.0))
        .rounded_tr(px(14.0))
        .rounded_bl(px(14.0))
        .rounded_br(px(4.0))
        .bg(p.raised)
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(p.text)
        .child(SharedString::from(text.to_owned()))
}

fn render_turn_block(block: &TurnBlock, p: &Palette) -> AnyElement {
    match block {
        TurnBlock::Header(header) => render_turn_header(header, p),
        TurnBlock::StepBar(bar) => render_step_bar(bar, p).into_any_element(),
        TurnBlock::Prose { spans, streaming } => render_assistant_prose(spans, *streaming, p).into_any_element(),
        TurnBlock::Markdown { blocks, streaming } => render_markdown_blocks(blocks, *streaming, p).into_any_element(),
        TurnBlock::Log(log) => render_log_block(log, p).into_any_element(),
        TurnBlock::TerminalEvent { text, command, after, result, time } => {
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .py(px(8.0))
                .px(px(12.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.line)
                .text_size(px(13.0))
                .text_color(p.text2)
                .child(turnout_icon(IconName::Terminal, 13.0, p.muted))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .flex_wrap()
                        .child(SharedString::from(text.clone()))
                        .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(command.clone())))
                        .child(SharedString::from(after.clone())),
                );
            if !result.is_empty() {
                row = row.child(div().text_size(px(12.0)).text_color(p.added).child(SharedString::from(result.clone())));
            }
            if !time.is_empty() {
                row = row.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(time.clone())));
            }
            row.into_any_element()
        }
        TurnBlock::ReplyActions { dimmed, buttons } => {
            let mut row = div().flex().items_center().gap(px(8.0)).flex_wrap();
            if *dimmed {
                row = row.opacity(0.45);
            }
            for b in buttons {
                row = row.child(button(b.label.clone(), b.variant, None, None, p));
            }
            row.into_any_element()
        }
        TurnBlock::Files(files) => {
            let mut row = div().flex().flex_wrap().gap(px(8.0));
            for f in files {
                row = row.child(file_chip(f.path.clone(), f.add, f.del, IconName::File, false, p));
            }
            row.into_any_element()
        }
        TurnBlock::SwitchNote { text, open } => {
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .py(px(8.0))
                .border_t_1()
                .border_color(p.line)
                .text_size(px(13.0))
                .text_color(p.muted);
            if !*open {
                row = row.border_b_1();
            }
            row.child(turnout_icon(IconName::Failed, 12.0, p.failed))
                .child(div().flex_1().child(SharedString::from(text.clone())))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(12.0))
                        .text_color(p.text2)
                        .flex_none()
                        .child(if *open { "Hide" } else { "Details" })
                        .child(turnout_icon(
                            if *open { IconName::ChevronUp } else { IconName::ChevronDown },
                            12.0,
                            p.text2,
                        )),
                )
                .into_any_element()
        }
        TurnBlock::SwitchDetails(details) => render_switch_details(details, p).into_any_element(),
        TurnBlock::FailCard(card) => render_fail_card(card, p).into_any_element(),
        TurnBlock::TurnActions(actions) => render_turn_actions(actions, p).into_any_element(),
    }
}

fn render_turn_header(header: &TurnHeaderKind, p: &Palette) -> AnyElement {
    match header {
        TurnHeaderKind::Model { mark, name, time, state } => {
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(p.text2)
                .child(brand_mark(*mark, 13.0, p.text))
                .child(div().text_color(p.text).font_weight(FontWeight::MEDIUM).child(SharedString::from(name.clone())));
            if !time.is_empty() {
                row = row
                    .child("·")
                    .child(div().font_family(MONO).text_size(px(12.0)).child(SharedString::from(time.clone())));
            }
            if let Some(st) = state {
                let label = st.turn_label();
                if !label.is_empty() {
                    let color = match st {
                        Status::Working => p.text2,
                        Status::Needs => p.needs,
                        Status::Failed => p.failed,
                        Status::Done | Status::Idle => p.muted,
                    };
                    row = row.child(
                        div()
                            .ml(px(4.0))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .text_color(color)
                            .child(status_dot(*st, p))
                            .child(label),
                    );
                }
            }
            row.into_any_element()
        }
        TurnHeaderKind::Lead { name, role, time, label, note } => {
            let top = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(p.text2)
                .child(turnout_icon(IconName::Orchestrate, 13.0, p.text))
                .child(div().text_color(p.text).font_weight(FontWeight::MEDIUM).child(SharedString::from(name.clone())))
                .child(SharedString::from(role.clone()))
                .child("·")
                .child(div().font_family(MONO).text_size(px(12.0)).child(SharedString::from(time.clone())))
                .child(
                    div()
                        .ml(px(4.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.0))
                        .child(status_dot(Status::Working, p))
                        .child(SharedString::from(label.clone())),
                );
            let mut col = div().flex().flex_col().gap(px(4.0)).child(top);
            if !note.is_empty() {
                col = col.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.clone())));
            }
            col.into_any_element()
        }
    }
}

fn render_step_bar(bar: &StepBarSpec, p: &Palette) -> Div {
    let total_f = (bar.total.max(1)) as f32;
    let done_f = if bar.state == Status::Done {
        total_f
    } else {
        (bar.step.saturating_sub(1).min(bar.total)) as f32
    };
    let cur_f = if bar.state == Status::Done { 0.0 } else { (total_f / 40.0).max(0.12) };
    let rem_f = if bar.state == Status::Done {
        0.0
    } else {
        ((bar.total.saturating_sub(bar.step)) as f32).max(0.01)
    };
    let sum = (done_f + cur_f + rem_f).max(0.01);
    let cur_color = match bar.state {
        Status::Working => p.text2,
        Status::Needs => p.needs,
        Status::Failed => p.failed,
        Status::Done | Status::Idle => p.text,
    };
    let mut track = div().flex().gap(px(2.0)).h(px(3.0)).w_full();
    if done_f > 0.0 {
        track = track.child(div().h(px(3.0)).rounded(px(2.0)).bg(p.text).w(gpui::relative(done_f / sum)));
    }
    if cur_f > 0.0 {
        track = track.child(div().h(px(3.0)).rounded(px(2.0)).bg(cur_color).w(gpui::relative(cur_f / sum)));
    }
    if rem_f > 0.0 && bar.state != Status::Done {
        track = track.child(
            div()
                .h(px(3.0))
                .rounded(px(2.0))
                .bg(p.window_border)
                .flex_1(),
        );
    }
    let step_shown = if bar.state == Status::Done { bar.total } else { bar.step };
    let tail = match bar.state {
        Status::Failed => Some(" · failed"),
        Status::Needs => Some(" · needs you"),
        _ => None,
    };
    let mut title_line = div()
        .flex_1()
        .flex()
        .items_baseline()
        .flex_wrap()
        .text_size(px(13.0))
        .text_color(p.text)
        .child(div().text_color(p.muted).child(format!("Step {step_shown} of {} · ", bar.total)))
        .child(SharedString::from(bar.label.clone()));
    if let Some(t) = tail {
        title_line = title_line.child(div().text_color(cur_color).child(t));
    }
    if !bar.detail.is_empty() {
        title_line = title_line.child(
            div()
                .ml(px(8.0))
                .font_family(MONO)
                .text_size(px(12.0))
                .text_color(p.muted)
                .child(SharedString::from(bar.detail.clone())),
        );
    }
    let header_row = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(title_line)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .text_size(px(12.0))
                .text_color(p.text2)
                .flex_none()
                .child(if bar.open { "Hide steps" } else { "All steps" })
                .child(turnout_icon(
                    if bar.open { IconName::ChevronUp } else { IconName::ChevronDown },
                    12.0,
                    p.text2,
                )),
        );
    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .py(px(12.0))
        .px(px(16.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line)
        .bg(p.surface)
        .child(track)
        .child(header_row);
    if bar.open && !bar.items.is_empty() {
        let mut list = div().flex().flex_col().gap(px(2.0)).pt(px(8.0)).border_t_1().border_color(p.line);
        for item in &bar.items {
            list = list.child(match item {
                StepListEntry::Summary { text, done } => div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .py(px(4.0))
                    .text_size(px(13.0))
                    .text_color(p.muted)
                    .child(
                        div()
                            .w(px(16.0))
                            .flex()
                            .justify_center()
                            .children(done.then(|| turnout_icon(IconName::Done, 12.0, p.muted))),
                    )
                    .child(div().flex_1().child(SharedString::from(text.clone())))
                    .child(div().text_size(px(12.0)).text_color(p.text2).child("Show")),
                StepListEntry::Row { n, label, state, time } => {
                    let ink = match state {
                        StepState::Done => p.text2,
                        StepState::Current => p.text,
                        StepState::Failed => p.failed,
                        StepState::Needs => p.needs,
                        StepState::Next => p.muted,
                    };
                    let mark: AnyElement = match state {
                        StepState::Done => turnout_icon(IconName::Done, 12.0, p.muted).into_any_element(),
                        StepState::Next => div()
                            .size(px(6.0))
                            .rounded(px(3.0))
                            .border_1()
                            .border_color(p.faint)
                            .into_any_element(),
                        StepState::Current => status_dot(Status::Working, p).into_any_element(),
                        StepState::Failed => status_dot(Status::Failed, p).into_any_element(),
                        StepState::Needs => status_dot(Status::Needs, p).into_any_element(),
                    };
                    let num_color = if *state == StepState::Current { p.muted } else { p.faint };
                    let mut r = div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .py(px(4.0))
                        .text_size(px(13.0))
                        .text_color(ink)
                        .child(div().w(px(16.0)).flex().justify_center().child(mark))
                        .child(div().w(px(28.0)).font_family(MONO).text_size(px(12.0)).text_color(num_color).child(format!("{n}")))
                        .child(div().flex_1().child(SharedString::from(label.clone())));
                    if !time.is_empty() {
                        r = r.child(div().font_family(MONO).text_size(px(12.0)).text_color(p.muted).child(SharedString::from(time.clone())));
                    }
                    r
                }
            });
        }
        card = card.child(list);
    }
    card
}

/// Renders assistant prose (`AssistantText`) with inline monospace `TurnoutCode` chips and optional streaming cursor.
pub fn render_assistant_prose(spans: &[InlineSpan], streaming: bool, p: &Palette) -> Div {
    let mut row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .text_size(px(13.0))
        .line_height(px(21.0))
        .text_color(p.text);
    if spans.len() == 1 && !streaming {
        if let InlineSpan::Text(t) = &spans[0] {
            return div().text_size(px(13.0)).line_height(px(21.0)).text_color(p.text).child(SharedString::from(t.clone()));
        }
    }
    for span in spans {
        match span {
            InlineSpan::Text(t) => {
                for (idx, word) in t.split_inclusive(' ').enumerate() {
                    let _ = idx;
                    row = row.child(SharedString::from(word.to_owned()));
                }
            }
            InlineSpan::Code(code) => {
                row = row.child(code_span(code.clone(), p));
            }
        }
    }
    if streaming {
        row = row.child(div().ml(px(3.0)).w(px(7.0)).h(px(14.0)).rounded(px(1.0)).bg(p.text2));
    }
    row
}

fn render_log_block(log: &LogBlockSpec, p: &Palette) -> Div {
    let border = if log.failed { Palette::rgba_hex(0xE56E52, 0.35) } else { p.line };
    let mut card = div()
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .overflow_hidden()
        .bg(p.well)
        .border_1()
        .border_color(border);
    if !log.title.is_empty() {
        let lead: AnyElement = if log.failed {
            status_dot(Status::Failed, p).into_any_element()
        } else {
            turnout_icon(IconName::Terminal, 12.0, p.muted).into_any_element()
        };
        card = card.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .py(px(8.0))
                .px(px(12.0))
                .border_b_1()
                .border_color(p.line)
                .text_size(px(12.0))
                .text_color(p.text)
                .child(lead)
                .child(div().flex_1().font_family(MONO).child(SharedString::from(log.title.clone())))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_color(p.text2)
                        .child("Full log")
                        .child(turnout_icon(IconName::Open, 12.0, p.text2)),
                ),
        );
    }
    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .py(px(8.0))
        .px(px(12.0))
        .font_family(MONO)
        .text_size(px(12.0))
        .line_height(px(18.0));
    for line in &log.lines {
        body = body.child(match line.status {
            LogStatus::Note => div().pl(px(40.0)).text_color(p.text2).child(SharedString::from(line.text.clone())),
            LogStatus::More => div()
                .flex()
                .gap(px(12.0))
                .child(div().text_color(p.text2).child("…"))
                .child(div().text_color(p.text2).child(SharedString::from(line.text.clone()))),
            LogStatus::Ok => div()
                .flex()
                .gap(px(12.0))
                .child(div().w(px(28.0)).text_color(p.added).child("ok"))
                .child(div().text_color(p.muted).child(SharedString::from(line.text.clone()))),
            LogStatus::Fail => div()
                .flex()
                .gap(px(12.0))
                .child(div().w(px(28.0)).text_color(p.failed).child("fail"))
                .child(div().text_color(p.muted).child(SharedString::from(line.text.clone()))),
        });
    }
    card.child(body)
}

fn render_switch_details(details: &SwitchDetailsSpec, p: &Palette) -> Div {
    let mut box_el = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .py(px(12.0))
        .px(px(16.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line)
        .bg(p.well)
        .text_size(px(13.0));
    for (idx, sec) in details.sections.iter().enumerate() {
        let mut s = div().flex().flex_col().gap(px(6.0));
        if idx > 0 {
            s = s.pt(px(12.0)).border_t_1().border_color(p.line);
        }
        s = s.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(sec.title.clone())));
        for row in &sec.rows {
            let mut r = div().flex().items_baseline().gap(px(12.0)).text_size(px(13.0)).line_height(px(20.0));
            let has_time = !row.time.is_empty();
            if has_time {
                r = r.child(
                    div()
                        .w(px(36.0))
                        .flex_none()
                        .font_family(MONO)
                        .text_size(px(12.0))
                        .text_color(p.faint)
                        .child(SharedString::from(row.time.clone())),
                );
            }
            let has_name = !row.name.is_empty();
            if has_name {
                r = r.child(
                    div()
                        .w(px(if has_time { 72.0 } else { 120.0 }))
                        .flex_none()
                        .text_color(p.text)
                        .child(SharedString::from(row.name.clone())),
                );
            }
            let mut desc = div().flex_1().flex().items_baseline().flex_wrap().text_color(p.text2).child(SharedString::from(row.text.clone()));
            if !row.code.is_empty() {
                desc = desc.child(
                    div()
                        .ml(px(6.0))
                        .font_family(MONO)
                        .text_size(px(12.0))
                        .text_color(if has_name { p.muted } else { p.text })
                        .child(SharedString::from(row.code.clone())),
                );
            }
            r = r.child(desc);
            if !row.action.is_empty() {
                r = r.child(div().text_size(px(12.0)).text_color(p.text2).flex_none().child(SharedString::from(row.action.clone())));
            }
            s = s.child(r);
        }
        box_el = box_el.child(s);
    }
    if !details.footer.is_empty() {
        let mut foot = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .pt(px(10.0))
            .border_t_1()
            .border_color(p.line)
            .text_size(px(12.0))
            .text_color(p.muted)
            .child(div().flex_1().child(SharedString::from(details.footer.clone())));
        if !details.action.is_empty() {
            foot = foot.child(div().text_color(p.text2).child(SharedString::from(details.action.clone())));
        }
        box_el = box_el.child(foot);
    }
    box_el
}

fn render_fail_card(card: &FailCardSpec, p: &Palette) -> Div {
    let mut attempts = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .py(px(6.0))
        .px(px(12.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line)
        .bg(p.well);
    for a in &card.attempts {
        let mark: AnyElement = if a.skipped {
            div().w(px(6.0)).h(px(1.0)).bg(p.faint).into_any_element()
        } else {
            turnout_icon(IconName::Failed, 12.0, p.failed).into_any_element()
        };
        attempts = attempts.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .py(px(4.0))
                .text_size(px(13.0))
                .child(div().w(px(16.0)).flex().justify_center().child(mark))
                .child(
                    div()
                        .w(px(110.0))
                        .flex_none()
                        .text_color(if a.skipped { p.text2 } else { p.text })
                        .child(SharedString::from(a.name.clone())),
                )
                .child(
                    div()
                        .flex_1()
                        .text_color(if a.skipped { p.muted } else { p.text2 })
                        .child(SharedString::from(a.reason.clone())),
                ),
        );
    }
    let mut actions = div().flex().items_center().gap(px(8.0));
    for b in &card.actions {
        actions = actions.child(button(b.label.clone(), b.variant, None, None, p));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .py(px(12.0))
        .px(px(16.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Palette::rgba_hex(0xE56E52, 0.35))
        .bg(Palette::rgba_hex(0xE56E52, 0.06))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(p.text)
                .font_weight(FontWeight::MEDIUM)
                .child(status_dot(Status::Failed, p))
                .child(SharedString::from(card.title.clone())),
        )
        .children((!card.text.is_empty()).then(|| {
            div().text_size(px(13.0)).line_height(px(20.0)).text_color(p.text2).child(SharedString::from(card.text.clone()))
        }))
        .child(attempts)
        .child(actions)
}

fn render_turn_actions(actions: &TurnActionsSpec, p: &Palette) -> Div {
    let mut row = div().relative().flex().items_center().gap(px(2.0)).ml(px(-8.0));
    for chip in &actions.chips {
        let fg = if chip.active { p.text } else { p.text2 };
        row = row.child(
            div()
                .h(px(24.0))
                .px(px(8.0))
                .rounded(px(6.0))
                .bg(if chip.active { p.raised } else { gpui::transparent_black() })
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(12.0))
                .text_color(fg)
                .flex_none()
                .child(turnout_icon(chip.icon, 12.0, fg))
                .child(SharedString::from(chip.label.clone())),
        );
    }
    if !actions.time.is_empty() {
        row = row.child(div().ml(px(8.0)).text_size(px(12.0)).text_color(p.faint).child(SharedString::from(actions.time.clone())));
    }
    if !actions.tip.is_empty() {
        row = row.child(
            div()
                .absolute()
                .top(px(32.0))
                .left(px(actions.tip_left))
                .w(px(320.0))
                .py(px(8.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .bg(p.hover)
                .border_1()
                .border_color(p.line_strong)
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(p.text2)
                .child(SharedString::from(actions.tip.clone())),
        );
    }
    row
}
