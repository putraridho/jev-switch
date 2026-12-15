//! GPUI rendering of `ComposerDock`, `TurnoutWorkersPanel`, `TurnoutComposer`, queues, attachments, approvals and AI questions.

use std::path::PathBuf;

use gpui::{div, img, prelude::*, px, AnyElement, Div, FontWeight, ObjectFit, SharedString};
use turnout_kit::interface::parts::{
    brand_mark, button, diff_counts, icon_button, model_trigger, segmented, status_dot, switch_pill, tooltip,
    turnout_icon, usage_ring,
};
use turnout_kit::{ButtonVariant, IconName, Palette, Status, MONO, SANS};

use crate::domain::{
    AttachKind, AttachmentPillSpec, ChoiceSpec, ComposerAttachment, ComposerSpec, ComposerTop, MediaKind,
    QueuedItemSpec, SessionBarSpec, WorkersPanelSpec,
};

/// Renders the bottom `ComposerDock` (`WorkersPanel`, `TurnoutComposer`, and optional `SessionBar`).
pub fn render_composer_dock(
    workers: Option<&WorkersPanelSpec>,
    composer: &ComposerSpec,
    session_bar: Option<&SessionBarSpec>,
    p: &Palette,
) -> Div {
    let mut dock = div().flex().flex_col().px(px(24.0)).pb(px(16.0));
    if let Some(panel) = workers {
        dock = dock.child(render_workers_panel(panel, p));
    }
    dock = dock.child(render_composer(composer, p));
    if let Some(bar) = session_bar {
        dock = dock.child(render_session_bar(bar, p));
    }
    dock
}

fn render_workers_panel(panel: &WorkersPanelSpec, p: &Palette) -> Div {
    let mut rows = div().flex().flex_col().py(px(4.0));
    for r in &panel.rows {
        let failed = r.status == Status::Failed;
        let mark: AnyElement = if r.status == Status::Done {
            turnout_icon(IconName::Done, 12.0, p.muted).into_any_element()
        } else {
            status_dot(r.status, p).into_any_element()
        };
        let mut part_el = div()
            .w(px(64.0))
            .text_color(if failed { p.muted } else { p.text })
            .child(SharedString::from(r.part.clone()));
        let mut model_el = div()
            .w(px(100.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_color(if failed { p.muted } else { p.text2 })
            .children(r.provider.map(|m| brand_mark(m, 13.0, if failed { p.muted } else { p.text2 })))
            .child(SharedString::from(r.model.clone()));
        if failed {
            part_el = part_el.line_through();
            model_el = model_el.line_through();
        }
        let text_color = if failed {
            p.failed
        } else if r.status == Status::Done {
            p.text2
        } else {
            p.text
        };
        rows = rows.child(
            div()
                .h(px(32.0))
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .child(div().w(px(16.0)).flex().justify_center().child(mark))
                .child(part_el)
                .child(model_el)
                .child(div().flex_1().min_w_0().truncate().text_color(text_color).child(SharedString::from(r.text.clone())))
                .child(diff_counts(r.add, r.del, p))
                .child(
                    div()
                        .w(px(40.0))
                        .flex()
                        .justify_end()
                        .font_family(MONO)
                        .text_size(px(12.0))
                        .text_color(if r.status == Status::Working { p.text2 } else { p.muted })
                        .child(SharedString::from(r.time.clone())),
                )
                .child(turnout_icon(IconName::ChevronRight, 13.0, p.faint)),
        );
    }
    div()
        .mx(px(12.0))
        .rounded_tl(px(10.0))
        .rounded_tr(px(10.0))
        .border_t_1()
        .border_l_1()
        .border_r_1()
        .border_color(p.line)
        .bg(p.chrome)
        .text_size(px(13.0))
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(36.0))
                .px(px(12.0))
                .border_b_1()
                .border_color(p.line)
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(turnout_icon(IconName::Workers, 13.0, p.muted))
                .child(div().text_color(p.text).font_weight(FontWeight::MEDIUM).child(SharedString::from(panel.label.clone())))
                .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(panel.summary.clone())))
                .child(div().flex_1())
                .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(panel.note.clone()))),
        )
        .child(rows)
}

/// Renders a standalone `TurnoutComposer` box.
pub fn render_composer(spec: &ComposerSpec, p: &Palette) -> Div {
    let border = if spec.approval.is_some() {
        Palette::rgba_hex(0xD9A441, 0.40)
    } else {
        p.line_strong
    };
    let mut box_el = div()
        .w_full()
        .rounded(px(14.0))
        .border_1()
        .border_color(border)
        .bg(p.surface)
        .overflow_hidden()
        .font_family(SANS)
        .flex()
        .flex_col();

    if let Some((who, command)) = &spec.approval {
        box_el = box_el.child(render_approval_bar(who, command, p));
    }

    if let Some(top_el) = render_composer_top(&spec.top, p) {
        box_el = box_el.child(div().pt(px(12.0)).px(px(12.0)).flex().flex_wrap().gap(px(8.0)).child(top_el));
    }

    let has_text = !spec.text.is_empty();
    let shown = if has_text { spec.text.clone() } else { spec.placeholder.clone() };
    box_el = box_el.child(
        div()
            .pt(px(12.0))
            .px(px(16.0))
            .pb(px(4.0))
            .min_h(px(44.0))
            .text_size(px(13.0))
            .line_height(px(20.0))
            .text_color(if has_text { p.text } else { p.muted })
            .child(SharedString::from(shown)),
    );

    let mut controls = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .pt(px(4.0))
        .px(px(8.0))
        .pb(px(8.0))
        .child(icon_button(IconName::Plus, false, None, p))
        .child(segmented(&["Ask", "Edit", "Plan", "Auto"], &spec.mode, p))
        .child(model_trigger(spec.provider, spec.model.clone(), p))
        .child(div().flex_1())
        .child(usage_ring(spec.percent, p))
        .child(div().w(px(8.0)));

    if spec.running {
        let queue_label = if spec.queued > 0 {
            format!("Queue · {}", spec.queued)
        } else {
            "Queue".to_owned()
        };
        controls = controls
            .child(button("Stop", ButtonVariant::Secondary, Some(IconName::Stop), Some("Esc"), p))
            .child(div().w(px(4.0)))
            .child(button(queue_label, ButtonVariant::Primary, Some(IconName::ArrowRight), None, p));
    } else {
        controls = controls.child(
            div()
                .size(px(28.0))
                .rounded(px(8.0))
                .bg(p.text)
                .flex()
                .items_center()
                .justify_center()
                .child(turnout_icon(IconName::ArrowRight, 13.0, p.bg)),
        );
    }

    box_el.child(controls)
}

fn render_approval_bar(who: &str, command: &str, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .py(px(10.0))
        .pl(px(16.0))
        .pr(px(12.0))
        .bg(Palette::rgba_hex(0xD9A441, 0.10))
        .border_b_1()
        .border_color(Palette::rgba_hex(0xD9A441, 0.28))
        .text_size(px(13.0))
        .text_color(p.text)
        .child(status_dot(Status::Needs, p))
        .child(
            div()
                .flex_1()
                .flex()
                .items_baseline()
                .gap(px(6.0))
                .child(format!("{who} wants to run"))
                .child(div().font_family(MONO).text_size(px(12.0)).child(SharedString::from(command.to_owned()))),
        )
        .child(button("Not now", ButtonVariant::Ghost, None, None, p))
        .child(button("Run", ButtonVariant::Attention, None, Some("⌘↵"), p))
}

fn render_composer_top(top: &ComposerTop, p: &Palette) -> Option<AnyElement> {
    match top {
        ComposerTop::None => None,
        ComposerTop::Attachments(list) => {
            let mut row = div().flex().flex_wrap().gap(px(8.0));
            for item in list {
                row = row.child(render_composer_attachment(item, p));
            }
            Some(row.into_any_element())
        }
        ComposerTop::AttachmentRow { label, pills, scroll, thumb, tip, tip_x } => {
            Some(render_attachment_scroll_row(label, pills, *scroll, *thumb, tip, *tip_x, p).into_any_element())
        }
        ComposerTop::Queue { who, count, items } => Some(render_queue_list(who, *count, items, p).into_any_element()),
        ComposerTop::ApprovalDetail { command, where_note, why, always, note } => {
            Some(render_approval_detail(command, where_note, why, always, note, p).into_any_element())
        }
        ComposerTop::ApprovalCard { who, command, note, allow, always, deny } => {
            Some(render_approval_card(who, command, note, allow, always, deny, p).into_any_element())
        }
        ComposerTop::QuestionCard { who, question, hint, step, total, note, choices } => {
            Some(render_question_card(who, question, hint, *step, *total, note, choices, p).into_any_element())
        }
    }
}

/// Renders a two-line attachment card (`TurnoutAttachment`).
pub fn render_composer_attachment(att: &ComposerAttachment, p: &Palette) -> Div {
    let failed = att.kind == AttachKind::Failed;
    let mono = att.kind.uses_mono_name();
    let border = if failed { Palette::rgba_hex(0xE56E52, 0.45) } else { p.line_strong };
    let mut card = div()
        .relative()
        .max_w(px(240.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .py(px(5.0))
        .pl(px(5.0))
        .pr(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(border)
        .bg(p.bg)
        .flex_none()
        .overflow_hidden()
        .child(render_kind_tile(att.kind, false, att.path.as_deref(), p))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .font_family(if mono { MONO } else { SANS })
                        .text_size(px(if mono { 12.0 } else { 13.0 }))
                        .line_height(px(18.0))
                        .text_color(p.text)
                        .truncate()
                        .child(SharedString::from(att.name.clone())),
                )
                .child(
                    div()
                        .font_family(if att.kind == AttachKind::Paste { MONO } else { SANS })
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(if failed { p.failed } else { p.muted })
                        .truncate()
                        .child(SharedString::from(att.meta.clone())),
                ),
        )
        .child(turnout_icon(IconName::Close, 12.0, p.muted));
    if att.kind == AttachKind::Adding {
        let pct = f32::from(att.progress.min(100)) / 100.0;
        card = card.child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(2.0))
                .bg(p.line)
                .child(div().h(px(2.0)).w(gpui::relative(pct)).bg(p.text2)),
        );
    }
    card
}

/// Renders a compact one-line attachment pill (`TurnoutAttachmentPill`).
#[allow(clippy::too_many_arguments)]
pub fn render_attachment_pill(
    kind: AttachKind,
    name: &str,
    meta: &str,
    removable: bool,
    max_width: Option<f32>,
    full: &str,
    hovered: bool,
    p: &Palette,
) -> Div {
    render_attachment_pill_with_path(kind, name, meta, None, removable, max_width, full, hovered, p)
}

/// Renders a compact one-line attachment pill (`TurnoutAttachmentPill`) with an optional real image thumbnail path.
#[allow(clippy::too_many_arguments)]
pub fn render_attachment_pill_with_path(
    kind: AttachKind,
    name: &str,
    meta: &str,
    path: Option<&str>,
    removable: bool,
    max_width: Option<f32>,
    full: &str,
    hovered: bool,
    p: &Palette,
) -> Div {
    let mono = kind.uses_mono_name();
    let mut pill = div()
        .relative()
        .h(px(28.0))
        .px(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if hovered { p.line_strong } else { p.line })
        .bg(if hovered { p.hover } else { p.bg })
        .flex()
        .items_center()
        .gap(px(8.0))
        .flex_none();
    if let Some(mw) = max_width {
        pill = pill.max_w(px(mw));
    }
    let mut label = div()
        .font_family(if mono { MONO } else { SANS })
        .text_size(px(if mono { 12.0 } else { 13.0 }))
        .text_color(p.text)
        .min_w_0();
    if max_width.is_some() {
        label = label.truncate();
    } else {
        label = label.whitespace_nowrap();
    }
    pill = pill
        .child(render_kind_tile(kind, true, path, p))
        .child(label.child(SharedString::from(name.to_owned())));
    if !meta.is_empty() {
        pill = pill.child(div().text_size(px(12.0)).text_color(p.muted).flex_none().child(SharedString::from(meta.to_owned())));
    }
    if removable {
        pill = pill.child(turnout_icon(IconName::Close, 12.0, p.muted));
    }
    if hovered && !full.is_empty() {
        pill = pill.child(
            div()
                .absolute()
                .left_0()
                .bottom(px(34.0))
                .whitespace_nowrap()
                .child(tooltip(full.to_owned(), p)),
        );
    }
    pill
}

fn render_kind_tile(kind: AttachKind, small: bool, path: Option<&str>, p: &Palette) -> AnyElement {
    if matches!(kind, AttachKind::Image | AttachKind::Adding) {
        if let Some(path) = path.filter(|s| !s.is_empty()) {
            let (tw, th, rad) = if small { (20.0, 14.0, 3.0) } else { (40.0, 30.0, 6.0) };
            let mut box_el = div()
                .w(px(tw))
                .h(px(th))
                .rounded(px(rad))
                .bg(p.chrome)
                .border_1()
                .border_color(p.line)
                .overflow_hidden()
                .flex_none()
                .child(img(PathBuf::from(path)).size_full().object_fit(ObjectFit::Cover));
            if kind == AttachKind::Adding {
                box_el = box_el.opacity(0.4);
            }
            return box_el.into_any_element();
        }
        return render_thumb(!small, kind == AttachKind::Adding, p).into_any_element();
    }
    let color = if kind == AttachKind::Failed {
        p.failed
    } else if !small && kind == AttachKind::Video {
        p.text
    } else {
        p.text2
    };
    if small {
        return turnout_icon(kind.icon(), 12.0, color).into_any_element();
    }
    let w = if kind == AttachKind::Video { 40.0 } else { 30.0 };
    let mut box_el = div()
        .w(px(w))
        .h(px(30.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .bg(if kind == AttachKind::Video { p.chrome } else { p.raised });
    if kind == AttachKind::Video {
        box_el = box_el.border_1().border_color(p.line);
    }
    box_el.child(turnout_icon(kind.icon(), 13.0, color)).into_any_element()
}

fn render_thumb(chip: bool, faded: bool, p: &Palette) -> Div {
    let (tw, th, pad_y, pad_x, gap, rad) = if chip {
        (40.0, 30.0, 5.0, 5.0, 3.0, 6.0)
    } else {
        (20.0, 14.0, 3.0, 4.0, 2.0, 3.0)
    };
    let widths: &[f32] = if chip { &[22.0, 26.0, 16.0, 20.0] } else { &[10.0, 12.0] };
    let mut box_el = div()
        .w(px(tw))
        .h(px(th))
        .py(px(pad_y))
        .px(px(pad_x))
        .rounded(px(rad))
        .bg(p.chrome)
        .border_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(gap))
        .flex_none();
    if faded {
        box_el = box_el.opacity(0.4);
    }
    for (i, &lw) in widths.iter().enumerate() {
        box_el = box_el.child(
            div()
                .w(px(lw))
                .h(px(2.0))
                .rounded(px(1.0))
                .flex_none()
                .bg(if i == 1 { p.failed } else { p.faint }),
        );
    }
    box_el
}

/// Renders an overflow `+N more` pill (`TurnoutMoreChip`).
pub fn render_more_chip(label: &str, open: bool, p: &Palette) -> Div {
    div()
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .bg(p.raised)
        .flex()
        .items_center()
        .gap(px(4.0))
        .text_size(px(12.0))
        .text_color(p.text)
        .flex_none()
        .child(SharedString::from(label.to_owned()))
        .children(open.then(|| turnout_icon(IconName::ChevronDown, 12.0, p.text2)))
}

/// Renders a media thumbnail tile (`TurnoutMediaTile`) inside a sent user message.
pub fn render_media_tile(kind: MediaKind, width: f32, height: f32, duration: &str, p: &Palette) -> Div {
    render_media_tile_with_path(kind, width, height, duration, None, p)
}

/// Renders a media thumbnail tile (`TurnoutMediaTile`) with an optional local image path.
pub fn render_media_tile_with_path(
    kind: MediaKind,
    width: f32,
    height: f32,
    duration: &str,
    path: Option<&str>,
    p: &Palette,
) -> Div {
    let mut tile = div()
        .w(px(width))
        .h(px(height))
        .relative()
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line_strong)
        .bg(p.chrome)
        .flex_none()
        .overflow_hidden()
        .flex();
    match kind {
        MediaKind::Image => {
            if let Some(path) = path.filter(|s| !s.is_empty()) {
                tile = tile.child(img(PathBuf::from(path)).size_full().object_fit(ObjectFit::Cover));
            } else {
                let mut inner = div().flex().flex_col().gap(px(4.0)).p(px(10.0));
                for (i, f) in [0.45_f32, 0.70, 0.55, 0.30].into_iter().enumerate() {
                    inner = inner.child(
                        div()
                            .w(px(((width - 20.0) * f).round()))
                            .h(px(2.0))
                            .rounded(px(1.0))
                            .bg(if i == 1 { p.failed } else { p.faint }),
                    );
                }
                tile = tile.child(inner);
            }
        }
        MediaKind::Video => {
            tile = tile.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(28.0))
                            .rounded(px(14.0))
                            .bg(p.hover)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(turnout_icon(IconName::Video, 12.0, p.text)),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(px(6.0))
                            .bottom(px(4.0))
                            .font_family(MONO)
                            .text_size(px(12.0))
                            .text_color(p.text2)
                            .child(SharedString::from(duration.to_owned())),
                    ),
            );
        }
        MediaKind::Chart => {
            let mut bars = div().flex_1().flex().items_end().gap(px(4.0)).pt(px(10.0)).px(px(10.0));
            for (i, f) in [0.35_f32, 0.70, 0.50, 0.95].into_iter().enumerate() {
                bars = bars.child(
                    div()
                        .flex_1()
                        .h(px(((height - 12.0) * f).round()))
                        .rounded_tl(px(2.0))
                        .rounded_tr(px(2.0))
                        .bg(if i == 3 { p.text2 } else { p.faint }),
                );
            }
            tile = tile.child(bars);
        }
    }
    tile
}

fn render_attachment_scroll_row(
    label: &str,
    pills: &[AttachmentPillSpec],
    scroll: f32,
    thumb: f32,
    tip: &str,
    tip_x: f32,
    p: &Palette,
) -> Div {
    let mut wrap = div().relative().w_full().min_w_0().flex().flex_col().gap(px(6.0));
    if !tip.is_empty() {
        wrap = wrap.child(
            div()
                .absolute()
                .left(px(tip_x))
                .top(px(if !label.is_empty() { -8.0 } else { -32.0 }))
                .whitespace_nowrap()
                .child(tooltip(tip.to_owned(), p)),
        );
    }
    if !label.is_empty() {
        wrap = wrap.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(label.to_owned())));
    }
    let mut strip = div().flex().gap(px(8.0)).overflow_hidden().w_full().items_center();
    for pill in pills {
        strip = strip.child(render_attachment_pill(
            pill.kind,
            &pill.name,
            &pill.meta,
            pill.removable,
            pill.max_width,
            &pill.full,
            pill.hovered,
            p,
        ));
    }
    wrap = wrap.child(strip);
    if thumb > 0.0 {
        let left_frac = (scroll * (1.0 - thumb)).clamp(0.0, 1.0);
        wrap = wrap.child(
            div()
                .h(px(3.0))
                .w_full()
                .rounded(px(2.0))
                .bg(p.line)
                .flex()
                .child(div().w(gpui::relative(left_frac)).h(px(3.0)))
                .child(div().w(gpui::relative(thumb.clamp(0.0, 1.0))).h(px(3.0)).rounded(px(2.0)).bg(p.faint)),
        );
    }
    wrap
}

fn render_queue_list(who: &str, count: u32, items: &[QueuedItemSpec], p: &Palette) -> Div {
    let mut col = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .p(px(4.0))
        .rounded(px(8.0))
        .bg(p.well)
        .border_1()
        .border_color(p.line)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .py(px(4.0))
                .px(px(8.0))
                .text_size(px(12.0))
                .child(div().text_color(p.text2).font_weight(FontWeight::MEDIUM).child("Queued"))
                .child(div().text_color(p.faint).child(format!("{count}")))
                .child(div().flex_1())
                .child(div().text_color(p.muted).child(format!("{who} reads these in order when this turn ends"))),
        );
    for item in items {
        let mut r = div()
            .h(px(32.0))
            .pl(px(8.0))
            .pr(px(4.0))
            .rounded(px(6.0))
            .bg(if item.active { p.raised } else { gpui::transparent_black() })
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(13.0))
            .child(
                div()
                    .w(px(16.0))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .font_family(MONO)
                    .text_size(px(12.0))
                    .text_color(p.faint)
                    .child(format!("{}", item.n)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(if item.active { p.text } else { p.text2 })
                    .child(SharedString::from(item.text.clone())),
            );
        if item.active {
            r = r
                .child(icon_button(IconName::Edit, false, None, p))
                .child(icon_button(IconName::Close, false, None, p));
        }
        col = col.child(r);
    }
    col
}

fn render_approval_detail(command: &str, where_note: &str, why: &str, always: &str, note: &str, p: &Palette) -> Div {
    let mut actions = div().flex().items_center().gap(px(8.0));
    if !always.is_empty() {
        actions = actions.child(button(always.to_owned(), ButtonVariant::Secondary, None, None, p));
    }
    actions = actions.child(div().flex_1());
    if !note.is_empty() {
        actions = actions.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.to_owned())));
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .px(px(4.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .py(px(10.0))
                .px(px(12.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.line)
                .bg(p.well)
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .font_family(MONO)
                        .text_size(px(12.0))
                        .text_color(p.text)
                        .child(div().text_color(p.muted).child("$"))
                        .child(SharedString::from(command.to_owned())),
                )
                .children((!where_note.is_empty()).then(|| {
                    div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(where_note.to_owned()))
                })),
        )
        .children((!why.is_empty()).then(|| {
            div().text_size(px(13.0)).line_height(px(20.0)).text_color(p.text2).child(SharedString::from(why.to_owned()))
        }))
        .child(actions)
}

fn render_approval_card(who: &str, command: &str, note: &str, allow: &str, always: &str, deny: &str, p: &Palette) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(Palette::rgba_hex(0xD9A441, 0.08))
        .border_1()
        .border_color(Palette::rgba_hex(0xD9A441, 0.28))
        .text_size(px(13.0))
        .text_color(p.text)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(status_dot(Status::Needs, p))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("{who} wants to run a command"))),
        )
        .child(
            div()
                .py(px(6.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .bg(p.chrome)
                .font_family(MONO)
                .text_size(px(12.0))
                .child(format!("$ {command}")),
        )
        .children((!note.is_empty()).then(|| {
            div().text_size(px(12.0)).text_color(p.text2).child(SharedString::from(note.to_owned()))
        }))
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .flex_wrap()
                .child(button(allow.to_owned(), ButtonVariant::Attention, None, None, p))
                .child(button(always.to_owned(), ButtonVariant::Secondary, None, None, p))
                .child(button(deny.to_owned(), ButtonVariant::Ghost, None, None, p)),
        )
}

#[allow(clippy::too_many_arguments)]
fn render_question_card(
    who: &str,
    question: &str,
    hint: &str,
    step: u32,
    total: u32,
    note: &str,
    choices: &[ChoiceSpec],
    p: &Palette,
) -> Div {
    let mut head = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(13.0))
        .child(status_dot(Status::Needs, p))
        .child(div().flex_1().text_color(p.text).font_weight(FontWeight::SEMIBOLD).child(format!("{who} has a question")));
    if total > 1 {
        let mut bars = div().flex().gap(px(4.0));
        for i in 1..=total {
            bars = bars.child(
                div()
                    .w(px(16.0))
                    .h(px(3.0))
                    .rounded(px(2.0))
                    .bg(if i <= step { p.text2 } else { p.line_strong }),
            );
        }
        head = head
            .child(bars)
            .child(div().text_size(px(12.0)).text_color(p.muted).child(format!("{step} of {total}")));
    }
    let mut choice_col = div().flex().flex_col().gap(px(6.0));
    for c in choices {
        let border_col = if c.checked {
            p.text2
        } else if c.other {
            p.line_strong
        } else {
            p.line
        };
        let mut row = div()
            .h(px(36.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(border_col)
            .bg(if c.checked { p.raised } else { gpui::transparent_black() })
            .flex()
            .items_center()
            .gap(px(10.0))
            .text_size(px(13.0));
        if c.other {
            row = row.border_dashed();
        }
        let mut check_box = div()
            .size(px(16.0))
            .rounded(px(4.0))
            .flex()
            .items_center()
            .justify_center()
            .flex_none();
        if c.checked {
            check_box = check_box.bg(p.text).child(turnout_icon(IconName::Done, 12.0, p.bg));
        } else {
            check_box = check_box.border_1().border_color(p.faint);
        }
        let fg = if c.checked {
            p.text
        } else if c.other {
            p.muted
        } else {
            p.text2
        };
        row = row
            .child(check_box)
            .child(div().flex_1().text_color(fg).child(SharedString::from(c.label.clone())));
        if !c.hint.is_empty() {
            row = row.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(c.hint.clone())));
        }
        choice_col = choice_col.child(row);
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .px(px(4.0))
        .child(head)
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.0))
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(p.text)
                .font_weight(FontWeight::MEDIUM)
                .child(SharedString::from(question.to_owned()))
                .children((!hint.is_empty()).then(|| {
                    div().text_size(px(12.0)).text_color(p.muted).font_weight(FontWeight::NORMAL).child(SharedString::from(hint.to_owned()))
                })),
        )
        .child(choice_col)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_1().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.to_owned())))
                .child(button("Skip", ButtonVariant::Ghost, None, None, p))
                .child(button(
                    if step < total { "Next" } else { "Send" },
                    ButtonVariant::Attention,
                    None,
                    Some("⌘↵"),
                    p,
                )),
        )
}

fn render_session_bar(bar: &SessionBarSpec, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .pt(px(8.0))
        .px(px(4.0))
        .text_size(px(12.0))
        .text_color(p.text2)
        .child(
            div()
                .h(px(24.0))
                .px(px(8.0))
                .rounded(px(6.0))
                .bg(p.raised)
                .text_color(p.text)
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(turnout_icon(IconName::Effort, 12.0, p.text2))
                .child(format!("Effort {}", bar.effort)),
        )
        .child(
            div()
                .h(px(24.0))
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(turnout_icon(IconName::Orchestrate, 12.0, p.muted))
                .child("Orchestrate")
                .child(switch_pill(bar.orchestrate, false, p)),
        )
}
