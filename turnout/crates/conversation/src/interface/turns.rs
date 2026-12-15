//! GPUI rendering of conversation items, turns, step bars, logs, failover details and fail cards.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnimationExt, AnyElement, App, Div, FontWeight, MouseButton, ScrollHandle, SharedString, Window};
use turnout_kit::interface::parts::{
    bottom_pin_scroll, brand_mark, button, code_span, enter_animation, file_chip, icon_button, pulse_animation,
    pulsing_status_dot, status_dot, turnout_icon, vertical_scrollbar,
};
use turnout_kit::{IconName, Palette, Status, MONO, SERIF};

use crate::domain::{
    ConversationItem, FailCardSpec, InlineSpan, LogBlockSpec, LogStatus, SentItem, StepBarSpec,
    StepListEntry, StepState, SwitchDetailsSpec, TurnActionsSpec, TurnBlock, TurnHeaderKind,
};
use crate::interface::composer::{render_attachment_pill, render_media_tile_with_path, render_more_chip};
use crate::interface::markdown::{render_markdown_blocks, render_markdown_blocks_keyed};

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

fn arrive_row<E: gpui::Styled + IntoElement + 'static>(id: SharedString, rise: f32, el: E) -> AnyElement {
    el.with_animation(id, enter_animation(), move |el, t| {
        el.opacity(t).relative().top(px(rise * (1.0 - t)))
    })
    .into_any_element()
}

/// Scroll tracking for expanded step lists so every step container scrolls independently of the
/// outer transcript and the active streaming step list stays pinned to its bottom while running.
#[derive(Clone)]
pub struct LiveStepScroll {
    /// Scroll handle bound to the active step bar's scrollable list.
    pub handle: ScrollHandle,
    /// Per-step-bar scroll handles for finished/historical step bars, created on demand.
    pub handles: Rc<RefCell<HashMap<usize, ScrollHandle>>>,
    /// Keeps the active step list pinned to its bottom while new steps arrive.
    pub pin_to_bottom: bool,
    /// Snaps immediately instead of easing when reduced motion is enabled.
    pub reduce_motion: bool,
}

fn should_consume_nested_scroll(dy: f32, cur_y: f32, max_y: f32) -> bool {
    if max_y <= 1.0 || dy == 0.0 {
        return false;
    }
    let old_y = cur_y - dy;
    (dy > 0.0 && old_y < -0.5) || (dy < 0.0 && old_y > -(max_y - 0.5))
}

/// Callbacks for interactive live conversation turns.
pub struct TurnActionHandlers<F, C, O, R, H, S, P> {
    /// Toggles a `StepBar` open/closed by index.
    pub on_toggle_step: F,
    /// Copies text to the clipboard under a feedback key.
    pub on_copy: C,
    /// Opens a clicked file diff chip in the changes view.
    pub on_open_file: O,
    /// Requests putting changed files back to before a turn (`turn_idx`, `files`).
    pub on_rewind: R,
    /// Tracks hover state over a turn's rewind button (`Some(turn_idx)` or `None`).
    pub on_hover_rewind: H,
    /// Updates whether the active step list stays pinned to its bottom on scroll.
    pub on_step_pin: S,
    /// Opens the attachment preview lightbox for `(user_msg_idx, row_idx, item_idx)`.
    pub on_preview_attachment: P,
}

/// Renders an unbounded live conversation flow (for use inside an `overflow_y_scroll` viewport) with
/// interactive expand/collapse toggles on every `StepBar`, scaled prose, copy feedback, and clickable file chips.
#[allow(clippy::too_many_arguments)]
pub fn render_conversation_interactive<F, C, O>(
    items: &[ConversationItem],
    step_overrides: &HashMap<usize, bool>,
    body_px: f32,
    copied_key: Option<&str>,
    on_toggle_step: F,
    on_copy: C,
    on_open_file: O,
    p: &Palette,
) -> Div
where
    F: Fn(usize, bool, &mut Window, &mut App) + Clone + 'static,
    C: Fn(SharedString, String, &mut Window, &mut App) + Clone + 'static,
    O: Fn(String, &mut Window, &mut App) + Clone + 'static,
{
    render_conversation_interactive_for_chat(
        0,
        items,
        step_overrides,
        body_px,
        copied_key,
        None,
        None,
        TurnActionHandlers {
            on_toggle_step,
            on_copy,
            on_open_file,
            on_rewind: |_: usize, _: Vec<String>, _: &mut Window, _: &mut App| {},
            on_hover_rewind: |_: Option<usize>, _: &mut Window, _: &mut App| {},
            on_step_pin: |_: bool, _: &mut Window, _: &mut App| {},
            on_preview_attachment: |_: usize, _: usize, _: usize, _: &mut Window, _: &mut App| {},
        },
        p,
    )
}

/// [`render_conversation_interactive`] with per-part entrance animations scoped to `chat_id`,
/// per-turn rewind action chips, hover tooltips, and timestamps.
#[allow(clippy::too_many_arguments)]
pub fn render_conversation_interactive_for_chat<F, C, O, R, H, S, P>(
    chat_id: u32,
    items: &[ConversationItem],
    step_overrides: &HashMap<usize, bool>,
    body_px: f32,
    copied_key: Option<&str>,
    hovered_rewind: Option<usize>,
    live_step_scroll: Option<&LiveStepScroll>,
    handlers: TurnActionHandlers<F, C, O, R, H, S, P>,
    p: &Palette,
) -> Div
where
    F: Fn(usize, bool, &mut Window, &mut App) + Clone + 'static,
    C: Fn(SharedString, String, &mut Window, &mut App) + Clone + 'static,
    O: Fn(String, &mut Window, &mut App) + Clone + 'static,
    R: Fn(usize, Vec<String>, &mut Window, &mut App) + Clone + 'static,
    H: Fn(Option<usize>, &mut Window, &mut App) + Clone + 'static,
    S: Fn(bool, &mut Window, &mut App) + Clone + 'static,
    P: Fn(usize, usize, usize, &mut Window, &mut App) + Clone + 'static,
{
    let TurnActionHandlers {
        on_toggle_step,
        on_copy,
        on_open_file,
        on_rewind,
        on_hover_rewind,
        on_step_pin,
        on_preview_attachment,
    } = handlers;
    let mut col = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .pt(px(32.0))
        .px(px(24.0))
        .pb(px(36.0));
    let mut step_bar_idx = 0_usize;
    let mut turn_idx = 0_usize;
    let mut user_idx = 0_usize;
    let mut route_idx = 0_usize;
    let mut term_idx = 0_usize;
    for item in items {
        match item {
            ConversationItem::Turn(blocks) => {
                let mut turn = div().w_full().min_w_0().flex().flex_col().gap(px(12.0));
                let mut is_streaming = false;
                let mut plain_parts: Vec<String> = Vec::new();
                let mut turn_files: Vec<String> = Vec::new();
                let mut turn_actions: Option<&TurnActionsSpec> = None;
                let turn_key = format!("c{chat_id}-turn-{turn_idx}");
                for (block_idx, block) in blocks.iter().enumerate() {
                    match block {
                        TurnBlock::StepBar(bar) => {
                            let idx = step_bar_idx;
                            step_bar_idx += 1;
                            let mut toggled = bar.clone();
                            toggled.open = step_overrides.get(&idx).copied().unwrap_or(bar.open);
                            let cb = on_toggle_step.clone();
                            let is_live = matches!(toggled.state, Status::Working | Status::Needs);
                            let sb_el = render_step_bar_interactive_keyed(
                                chat_id,
                                &toggled,
                                idx,
                                is_live,
                                Some(cb),
                                live_step_scroll,
                                Some(on_step_pin.clone()),
                                p,
                            );
                            turn = turn.child(arrive_row(
                                SharedString::from(format!("{turn_key}-sb-{idx}")),
                                4.0,
                                div().w_full().min_w_0().child(sb_el),
                            ));
                        }
                        TurnBlock::Markdown { blocks: md, streaming } => {
                            is_streaming |= *streaming;
                            plain_parts.push(markdown_plain_text(md));
                            turn = turn.child(render_markdown_blocks_keyed(
                                md,
                                *streaming,
                                body_px,
                                copied_key,
                                Some(&turn_key),
                                on_copy.clone(),
                                p,
                            ));
                        }
                        TurnBlock::Prose { spans, streaming } => {
                            is_streaming |= *streaming;
                            let joined: String = spans
                                .iter()
                                .map(|s| match s {
                                    InlineSpan::Text(t) | InlineSpan::Code(t) => t.as_str(),
                                })
                                .collect();
                            plain_parts.push(joined);
                            turn = turn.child(arrive_row(
                                SharedString::from(format!("{turn_key}-prose-{block_idx}")),
                                4.0,
                                div().w_full().min_w_0().child(render_turn_block(block, p)),
                            ));
                        }
                        TurnBlock::Thinking(text) => {
                            is_streaming = true;
                            turn = turn.child(arrive_row(
                                SharedString::from(format!("{turn_key}-think")),
                                3.0,
                                div().w_full().min_w_0().child(render_thinking_line(text, body_px, p)),
                            ));
                        }
                        TurnBlock::Files(files) => {
                            let hover_bg = p.hover;
                            let mut row = div().flex().flex_wrap().gap(px(8.0));
                            for (file_idx, f) in files.iter().enumerate() {
                                turn_files.push(f.path.clone());
                                let chip_id = SharedString::from(format!("turn-file-{turn_idx}-{file_idx}"));
                                let path_for_cb = f.path.clone();
                                let cb = on_open_file.clone();
                                row = row.child(
                                    file_chip(f.path.clone(), f.add, f.del, IconName::File, false, p)
                                        .id(chip_id)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover_bg))
                                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                            cx.stop_propagation();
                                            cb(path_for_cb.clone(), window, cx);
                                        }),
                                );
                            }
                            turn = turn.child(arrive_row(
                                SharedString::from(format!("{turn_key}-files")),
                                3.0,
                                row,
                            ));
                        }
                        TurnBlock::SwitchNote { text, open } => {
                            let has_details = matches!(
                                blocks.get(block_idx + 1),
                                Some(TurnBlock::SwitchDetails(_))
                            );
                            let mut row = div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .py(px(8.0))
                                .border_t_1()
                                .border_color(p.line)
                                .text_size(px(12.5))
                                .text_color(p.muted);
                            if !*open {
                                row = row.border_b_1();
                            }
                            row = row
                                .child(turnout_icon(IconName::Failed, 12.0, p.failed))
                                .child(div().flex_1().min_w_0().child(SharedString::from(text.clone())));
                            if has_details {
                                row = row.child(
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
                                );
                            }
                            turn = turn.child(arrive_row(
                                SharedString::from(format!("{turn_key}-switch-{block_idx}")),
                                3.0,
                                row,
                            ));
                        }
                        TurnBlock::TurnActions(actions) => {
                            turn_actions = Some(actions);
                        }
                        _ => {
                            turn = turn.child(arrive_row(
                                SharedString::from(format!("{turn_key}-blk-{block_idx}")),
                                3.0,
                                div().w_full().min_w_0().child(render_turn_block(block, p)),
                            ));
                        }
                    }
                }
                let copy_text = plain_parts.join("\n\n");
                let has_copy = !copy_text.trim().is_empty();
                let has_rewind = !turn_files.is_empty();
                let turn_time = turn_actions.map(|a| a.time.as_str()).unwrap_or("");
                let rewind_tip = turn_actions.map(|a| a.tip.as_str()).unwrap_or("");
                if !is_streaming && (has_copy || has_rewind || !turn_time.is_empty()) {
                    let mut action_row = div()
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .ml(px(-8.0));
                    if has_copy {
                        let hover_bg = p.raised;
                        let id = SharedString::from(format!("turn-copy-{turn_idx}"));
                        let is_copied = copied_key == Some(id.as_ref());
                        let cb = on_copy.clone();
                        let key_for_cb = id.clone();
                        action_row = action_row.child(
                            div()
                                .id(id)
                                .h(px(24.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .hover(move |s| s.bg(hover_bg))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(12.0))
                                .text_color(if is_copied { p.text } else { p.text2 })
                                .flex_none()
                                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                    cx.stop_propagation();
                                    cb(key_for_cb.clone(), copy_text.clone(), window, cx);
                                })
                                .child(turnout_icon(
                                    if is_copied { IconName::Done } else { IconName::Copy },
                                    12.0,
                                    if is_copied { p.text } else { p.text2 },
                                ))
                                .child(if is_copied { "Copied" } else { "Copy" }),
                        );
                    }
                    if has_rewind {
                        let is_hovered = hovered_rewind == Some(turn_idx);
                        let fg = if is_hovered { p.text } else { p.text2 };
                        let hover_bg = p.raised;
                        let rewind_id = SharedString::from(format!("turn-rewind-{turn_idx}"));
                        let files_for_cb = turn_files.clone();
                        let cb_rewind = on_rewind.clone();
                        let cb_hover = on_hover_rewind.clone();
                        let this_turn = turn_idx;
                        action_row = action_row.child(
                            div()
                                .id(rewind_id)
                                .h(px(24.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .bg(if is_hovered { p.raised } else { gpui::transparent_black() })
                                .hover(move |s| s.bg(hover_bg))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(12.0))
                                .text_color(fg)
                                .flex_none()
                                .on_hover(move |over, window, cx| {
                                    cb_hover(if *over { Some(this_turn) } else { None }, window, cx);
                                })
                                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                    cx.stop_propagation();
                                    cb_rewind(this_turn, files_for_cb.clone(), window, cx);
                                })
                                .child(turnout_icon(IconName::Rewind, 12.0, fg))
                                .child("Put files back to before this turn"),
                        );
                    }
                    if !turn_time.is_empty() {
                        action_row = action_row.child(
                            div()
                                .ml(px(8.0))
                                .text_size(px(12.0))
                                .text_color(p.faint)
                                .child(SharedString::from(turn_time.to_owned())),
                        );
                    }
                    if has_rewind && hovered_rewind == Some(turn_idx) && !rewind_tip.is_empty() {
                        action_row = action_row.child(
                            div()
                                .absolute()
                                .top(px(32.0))
                                .left(px(if has_copy { 68.0 } else { 0.0 }))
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
                                .shadow_md()
                                .child(SharedString::from(rewind_tip.to_owned())),
                        );
                    }
                    turn = turn.child(arrive_row(
                        SharedString::from(format!("{turn_key}-actions")),
                        3.0,
                        action_row,
                    ));
                }
                turn_idx += 1;
                col = col.child(turn);
            }
            ConversationItem::UserMessage(_) => {
                let anim_id = SharedString::from(format!("c{chat_id}-user-{user_idx}"));
                user_idx += 1;
                col = col.child(arrive_row(
                    anim_id,
                    4.0,
                    div().w_full().min_w_0().flex().flex_col().child(render_conversation_item(item, p)),
                ));
            }
            ConversationItem::SentMessage { rows, text, meta } => {
                let msg_user_idx = user_idx;
                let anim_id = SharedString::from(format!("c{chat_id}-user-{user_idx}"));
                user_idx += 1;
                let mut wrap = div().self_end().max_w(px(680.0)).flex().flex_col().items_end().gap(px(6.0));
                for (row_idx, row) in rows.iter().enumerate() {
                    let mut r = div().flex().flex_wrap().gap(px(6.0)).items_end().justify_end();
                    for (item_idx, sent) in row.iter().enumerate() {
                        let cb = on_preview_attachment.clone();
                        let el: Div = match sent {
                            SentItem::MediaTile { kind, width, height, duration, path } => {
                                render_media_tile_with_path(*kind, *width, *height, duration, path.as_deref(), p)
                            }
                            SentItem::Pill { kind, name, meta, full, hovered } => render_attachment_pill(
                                *kind,
                                name,
                                meta,
                                false,
                                Some(180.0),
                                full,
                                *hovered,
                                p,
                            ),
                            SentItem::MoreChip { label, open } => render_more_chip(label, *open, p),
                        };
                        r = r.child(
                            el.id(SharedString::from(format!("c{chat_id}-sent-{msg_user_idx}-{row_idx}-{item_idx}")))
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                    cx.stop_propagation();
                                    cb(msg_user_idx, row_idx, item_idx, window, cx);
                                }),
                        );
                    }
                    wrap = wrap.child(r);
                }
                if !text.is_empty() {
                    wrap = wrap.child(user_bubble(text, p));
                }
                if !meta.is_empty() {
                    wrap = wrap.child(div().text_size(px(12.0)).text_color(p.faint).child(SharedString::from(meta.clone())));
                }
                col = col.child(arrive_row(
                    anim_id,
                    4.0,
                    div().w_full().min_w_0().flex().flex_col().child(wrap),
                ));
            }
            ConversationItem::RoutingNote { .. } => {
                let anim_id = SharedString::from(format!("c{chat_id}-route-{route_idx}"));
                route_idx += 1;
                col = col.child(arrive_row(
                    anim_id,
                    3.0,
                    div().w_full().min_w_0().child(render_conversation_item(item, p)),
                ));
            }
            ConversationItem::FromTerminal { .. } => {
                let anim_id = SharedString::from(format!("c{chat_id}-term-{term_idx}"));
                term_idx += 1;
                col = col.child(arrive_row(
                    anim_id,
                    3.0,
                    div().w_full().min_w_0().flex().flex_col().child(render_conversation_item(item, p)),
                ));
            }
            other => col = col.child(render_conversation_item(other, p)),
        }
    }
    col
}

fn render_thinking_line(text: &str, body_px: f32, p: &Palette) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .text_size(px(body_px))
        .line_height(px((body_px * 1.6).round()))
        .italic()
        .text_color(p.text2)
        .child(SharedString::from(text.to_owned()))
        .with_animation("turn-thinking-breath", pulse_animation(), |el, t| {
            let breath = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
            el.opacity(0.50 + 0.50 * breath)
        })
        .into_any_element()
}

fn markdown_plain_text(blocks: &[crate::domain::markdown::MarkdownBlock]) -> String {
    use crate::domain::markdown::MarkdownBlock;
    let mut out = Vec::new();
    for b in blocks {
        match b {
            MarkdownBlock::Heading { spans, .. }
            | MarkdownBlock::Paragraph(spans)
            | MarkdownBlock::Quote(spans) => {
                let line: String = spans.iter().map(|s| s.text.as_str()).collect();
                out.push(line);
            }
            MarkdownBlock::ListItem { marker, spans, .. } => {
                let prefix = marker.as_deref().unwrap_or("-");
                let line: String = spans.iter().map(|s| s.text.as_str()).collect();
                out.push(format!("{prefix} {line}"));
            }
            MarkdownBlock::CodeBlock { lang, code } => {
                out.push(format!("```{lang}\n{code}\n```"));
            }
            MarkdownBlock::Rule => out.push("---".to_owned()),
        }
    }
    out.join("\n\n")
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
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(12.0))
            .text_color(p.muted)
            .child(brand_mark(*mark, 12.0, p.muted))
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(text.clone())))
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
                        SentItem::MediaTile { kind, width, height, duration, path } => {
                            render_media_tile_with_path(*kind, *width, *height, duration, path.as_deref(), p)
                                .into_any_element()
                        }
                        SentItem::Pill { kind, name, meta, full, hovered } => render_attachment_pill(
                            *kind,
                            name,
                            meta,
                            false,
                            Some(180.0),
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
            if !text.is_empty() {
                wrap = wrap.child(user_bubble(text, p));
            }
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
            .w_full()
            .min_w_0()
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
            .child(div().flex_1().min_w_0().child(SharedString::from(text.clone())))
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
        TurnBlock::Thinking(text) => render_thinking_line(text, 13.0, p),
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
                .child(div().flex_1().min_w_0().child(SharedString::from(text.clone())))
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
                            .child(pulsing_status_dot(format!("turn-dot-{name}"), *st, p))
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
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(4.0))
        .text_size(px(13.0))
        .text_color(p.text)
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(p.muted)
                .child(format!("Step {step_shown} of {} ·", bar.total)),
        )
        .child(div().min_w_0().truncate().child(SharedString::from(bar.label.clone())));
    if let Some(t) = tail {
        title_line = title_line.child(div().flex_none().whitespace_nowrap().text_color(cur_color).child(t));
    }
    if !bar.detail.is_empty() {
        title_line = title_line.child(
            div()
                .ml(px(6.0))
                .max_w(px(220.0))
                .truncate()
                .font_family(MONO)
                .text_size(px(12.0))
                .text_color(p.muted)
                .child(SharedString::from(bar.detail.clone())),
        );
    }
    let header_row = div()
        .w_full()
        .min_w_0()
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
        .w_full()
        .min_w_0()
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
        let mut list = div()
            .id(SharedString::from(format!(
                "step-list-{step_shown}-{}-{}-{}",
                bar.total,
                bar.items.len(),
                bar.label.len()
            )))
            .max_h(px(220.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .pt(px(8.0))
            .border_t_1()
            .border_color(p.line);
        for item in &bar.items {
            list = list.child(match item {
                StepListEntry::Summary { text, done } => div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .py(px(4.0))
                    .text_size(px(13.0))
                    .text_color(p.muted)
                    .child(
                        div()
                            .w(px(16.0))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .children(done.then(|| turnout_icon(IconName::Done, 12.0, p.muted))),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(text.clone())))
                    .child(div().flex_none().text_size(px(12.0)).text_color(p.text2).child("Show")),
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
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .py(px(4.0))
                        .text_size(px(12.5))
                        .text_color(ink)
                        .child(div().w(px(16.0)).flex_none().flex().justify_center().child(mark))
                        .child(div().w(px(24.0)).flex_none().font_family(MONO).text_size(px(11.5)).text_color(num_color).child(format!("{n}")))
                        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(label.clone())));
                    if !time.is_empty() {
                        r = r.child(div().flex_none().font_family(MONO).text_size(px(11.5)).text_color(p.muted).child(SharedString::from(time.clone())));
                    }
                    r
                }
            });
        }
        card = card.child(list);
    }
    card
}

#[allow(clippy::too_many_arguments)]
fn render_step_bar_interactive_keyed<F, S>(
    chat_id: u32,
    bar: &StepBarSpec,
    idx: usize,
    is_live: bool,
    on_toggle: Option<F>,
    live_scroll: Option<&LiveStepScroll>,
    on_step_pin: Option<S>,
    p: &Palette,
) -> AnyElement
where
    F: Fn(usize, bool, &mut Window, &mut App) + 'static,
    S: Fn(bool, &mut Window, &mut App) + Clone + 'static,
{
    let done = if bar.state == Status::Done { bar.total } else { bar.step.saturating_sub(1) };
    let cur = u32::from(bar.state != Status::Done);
    let rem = bar.total.saturating_sub(done + cur);
    let show_rem = bar.state != Status::Done;
    let effective_rem = if show_rem && rem == 0 { 1 } else { rem };
    let sum = (done + cur + effective_rem).max(1) as f32;
    let done_f = done as f32;
    let cur_f = cur as f32;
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
        track = track.child(
            div()
                .h(px(3.0))
                .min_w(px(4.0))
                .rounded(px(2.0))
                .bg(cur_color)
                .w(gpui::relative(cur_f / sum)),
        );
    }
    if show_rem && effective_rem > 0 {
        track = track.child(div().h(px(3.0)).rounded(px(2.0)).bg(p.window_border).flex_1());
    }
    let step_shown = if bar.state == Status::Done { bar.total } else { bar.step };
    let tail = match bar.state {
        Status::Failed => Some(" · failed"),
        Status::Needs => Some(" · needs you"),
        _ => None,
    };
    let mut title_line = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(4.0))
        .text_size(px(13.0))
        .text_color(p.text)
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(p.muted)
                .child(format!("Step {step_shown} of {} ·", bar.total)),
        )
        .child(div().min_w_0().truncate().child(SharedString::from(bar.label.clone())));
    if let Some(t) = tail {
        title_line = title_line.child(div().flex_none().whitespace_nowrap().text_color(cur_color).child(t));
    }
    if !bar.detail.is_empty() {
        title_line = title_line.child(
            div()
                .ml(px(6.0))
                .max_w(px(220.0))
                .truncate()
                .font_family(MONO)
                .text_size(px(12.0))
                .text_color(p.muted)
                .child(SharedString::from(bar.detail.clone())),
        );
    }
    let hover_bg = p.text.opacity(0.06);
    let header_btn = div()
        .id(SharedString::from(format!("step-bar-toggle-{idx}")))
        .w_full()
        .min_w_0()
        .rounded(px(6.0))
        .hover(move |s| s.bg(hover_bg))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(8.0))
        .when_some(on_toggle, |el, cb| {
            let next_open = !bar.open;
            el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                cb(idx, next_open, window, cx);
            })
        })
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
        .w_full()
        .min_w_0()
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
        .child(header_btn);
    if bar.open && !bar.items.is_empty() {
        let mut list = div()
            .id(SharedString::from(format!("c{chat_id}-step-bar-list-{idx}")))
            .max_h(px(220.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .pr(px(12.0));
        let bound_handle = live_scroll.map(|scroll_cfg| {
            if is_live {
                scroll_cfg.handle.clone()
            } else {
                scroll_cfg.handles.borrow_mut().entry(idx).or_default().clone()
            }
        });
        if let Some(scroll_handle) = &bound_handle {
            let scroll = scroll_handle.clone();
            let cb_pin = is_live.then(|| on_step_pin.clone()).flatten();
            list = list.track_scroll(scroll_handle).on_scroll(move |ev: &gpui::ScrollEvent, window, cx| {
                let dy = f32::from(ev.delta.pixel_delta(px(20.0)).y);
                let max_y = f32::from(scroll.max_offset().y);
                let cur_y = f32::from(scroll.offset().y);
                if should_consume_nested_scroll(dy, cur_y, max_y) {
                    cx.stop_propagation();
                }
                if let Some(cb) = &cb_pin {
                    if dy > 0.0 {
                        cb(false, window, cx);
                    } else if dy < 0.0 {
                        let scrolled = (-cur_y).max(0.0);
                        if max_y <= 1.0 || scrolled + 16.0 >= max_y {
                            cb(true, window, cx);
                        }
                    }
                }
            });
        }
        for (row_idx, item) in bar.items.iter().enumerate() {
            let row_el: AnyElement = match item {
                StepListEntry::Summary { text, done } => div()
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .py(px(4.0))
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child(
                        div()
                            .w(px(16.0))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .children(done.then(|| turnout_icon(IconName::Done, 12.0, p.muted))),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(text.clone())))
                    .into_any_element(),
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
                        StepState::Current => {
                            pulsing_status_dot(format!("c{chat_id}-sb-{idx}-dot-{n}"), Status::Working, p)
                        }
                        StepState::Failed => status_dot(Status::Failed, p).into_any_element(),
                        StepState::Needs => status_dot(Status::Needs, p).into_any_element(),
                    };
                    let num_color = if *state == StepState::Current { p.muted } else { p.faint };
                    let mut r = div()
                        .w_full()
                        .min_w_0()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .py(px(4.0))
                        .text_size(px(12.5))
                        .text_color(ink)
                        .child(div().w(px(16.0)).flex_none().flex().justify_center().child(mark))
                        .child(div().w(px(24.0)).flex_none().font_family(MONO).text_size(px(11.5)).text_color(num_color).child(format!("{n}")))
                        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(label.clone())));
                    if !time.is_empty() {
                        r = r.child(div().flex_none().font_family(MONO).text_size(px(11.5)).text_color(p.muted).child(SharedString::from(time.clone())));
                    }
                    arrive_row(SharedString::from(format!("c{chat_id}-sb-{idx}-row-{n}-{row_idx}")), 3.0, r)
                }
            };
            list = list.child(row_el);
        }
        if let Some(scroll_handle) = &bound_handle {
            let pin_el = live_scroll
                .filter(|cfg| is_live && cfg.pin_to_bottom)
                .map(|cfg| bottom_pin_scroll(scroll_handle, cfg.reduce_motion));
            card = card.child(
                div()
                    .relative()
                    .w_full()
                    .min_w_0()
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(p.line)
                    .child(list)
                    .children(pin_el)
                    .child(vertical_scrollbar(scroll_handle, p)),
            );
        } else {
            card = card.child(
                div()
                    .w_full()
                    .min_w_0()
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(p.line)
                    .child(list),
            );
        }
    }
    card.into_any_element()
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
                .child(div().flex_1().min_w_0().font_family(MONO).child(SharedString::from(log.title.clone())))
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
            let mut desc = div().flex_1().min_w_0().flex().items_baseline().flex_wrap().text_color(p.text2).child(SharedString::from(row.text.clone()));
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
            .child(div().flex_1().min_w_0().child(SharedString::from(details.footer.clone())));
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
                        .min_w_0()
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

#[cfg(test)]
mod tests {
    use super::should_consume_nested_scroll;

    #[test]
    fn nested_scroll_consumes_only_when_container_can_scroll_in_direction() {
        assert!(!should_consume_nested_scroll(-12.0, -12.0, 0.0));
        assert!(!should_consume_nested_scroll(0.0, -40.0, 120.0));
        // Middle of list: consumes both up and down.
        assert!(should_consume_nested_scroll(10.0, -40.0, 120.0));
        assert!(should_consume_nested_scroll(-10.0, -60.0, 120.0));
        // Already at top (old_y = 0): scrolling up chains to outer transcript, down consumes.
        assert!(!should_consume_nested_scroll(10.0, 10.0, 120.0));
        assert!(should_consume_nested_scroll(-10.0, -10.0, 120.0));
        // Already at bottom (old_y = -120): scrolling down chains to outer transcript, up consumes.
        assert!(!should_consume_nested_scroll(-10.0, -130.0, 120.0));
        assert!(should_consume_nested_scroll(10.0, -110.0, 120.0));
    }
}
