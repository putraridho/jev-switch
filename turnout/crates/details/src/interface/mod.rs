//! GPUI views for `DetailsPane` (`Usage`, `Workers`, `Files`) and `6.1 · Review changes`.

use gpui::{div, prelude::*, px, AnyElement, Div, FontWeight, SharedString};
use turnout_kit::interface::parts::{
    brand_mark, button, diff_counts, icon_button, pane_header, section_header, segmented, turnout_icon,
};
use turnout_kit::{ButtonVariant, IconName, Palette, MONO, SANS, SERIF};

use crate::domain::{
    DetailsSidebar, DiffFile, DiffItem, DiffLineKind, FileStatus, ReviewChangesModel, UsageEntry, UsageWindowBar,
};

/// Renders the `296 px` right `DetailsPane` rail.
pub fn render_details_pane(model: &DetailsSidebar, p: &Palette) -> Div {
    render_details_pane_sized(model, 296.0, p)
}

/// Renders the right `DetailsPane` rail at an explicit logical `width`.
pub fn render_details_pane_sized(model: &DetailsSidebar, width: f32, p: &Palette) -> Div {
    let mut pane = div()
        .w(px(width))
        .h_full()
        .flex()
        .flex_col()
        .bg(p.chrome)
        .border_l_1()
        .border_color(p.line)
        .flex_none()
        .child(pane_header("Details", "", false, p))
        .child(section_header(model.usage_title.clone(), model.usage_open, &model.usage_meta, p));

    if model.usage_open {
        let mut body = div().flex().flex_col().gap(px(12.0)).pt(px(4.0)).px(px(14.0)).pb(px(14.0));
        for entry in &model.usage {
            match entry {
                UsageEntry::Meter { provider, label, note, percent, sub_note } => {
                    let pct = (*percent).min(100);
                    let tone = p.usage_tone(pct);
                    body = body.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .text_size(px(13.0))
                            .text_color(p.text)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(brand_mark(*provider, 13.0, p.text2))
                                    .child(div().flex_1().child(SharedString::from(label.clone())))
                                    .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.clone())))
                                    .child(div().font_family(MONO).text_size(px(12.0)).text_color(tone).child(format!("{pct}%"))),
                            )
                            .child(
                                div()
                                    .h(px(3.0))
                                    .rounded(px(2.0))
                                    .bg(p.line)
                                    .child(div().h(px(3.0)).rounded(px(2.0)).w(gpui::relative(f32::from(pct) / 100.0)).bg(tone)),
                            ),
                    );
                    if let Some(sub) = sub_note {
                        body = body.child(
                            div()
                                .mt(px(-6.0))
                                .pl(px(24.0))
                                .text_size(px(12.0))
                                .line_height(px(18.0))
                                .text_color(p.text2)
                                .child(SharedString::from(sub.clone())),
                        );
                    }
                }
                UsageEntry::Row { label, note, percent, value, action } => {
                    let off = !action.is_empty();
                    let mut top = div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().w(px(16.0)).flex_none())
                        .child(div().flex_1().child(SharedString::from(label.clone())));
                    if !note.is_empty() {
                        top = top.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.clone())));
                    }
                    if let Some(pct) = percent {
                        let clamped = (*pct).min(100);
                        let tone = p.usage_tone(clamped);
                        top = top.child(div().font_family(MONO).text_size(px(12.0)).text_color(tone).child(format!("{clamped}%")));
                    }
                    if !value.is_empty() {
                        let bal_tone = if value.starts_with("$-") || value.starts_with("-$") || value == "$0.00" {
                            p.failed
                        } else {
                            p.text
                        };
                        top = top.child(div().font_family(MONO).text_size(px(12.0)).text_color(bal_tone).child(SharedString::from(value.clone())));
                    }
                    if !action.is_empty() {
                        top = top.child(div().text_size(px(12.0)).text_color(p.text2).child(SharedString::from(action.clone())));
                    }
                    let mut item = div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .text_size(px(13.0))
                        .text_color(if off { p.muted } else { p.text })
                        .child(top);
                    if let Some(pct) = percent {
                        let clamped = (*pct).min(100);
                        let tone = p.usage_tone(clamped);
                        item = item.child(
                            div()
                                .h(px(3.0))
                                .rounded(px(2.0))
                                .bg(p.line)
                                .child(div().h(px(3.0)).rounded(px(2.0)).w(gpui::relative(f32::from(clamped) / 100.0)).bg(tone)),
                        );
                    }
                    body = body.child(item);
                }
                UsageEntry::Provider { provider, label, note, windows, value, action } => {
                    body = body.child(render_provider_usage(*provider, label, note, windows, value, action, p));
                }
            }
        }
        pane = pane.child(body);
    }
    if let Some(meta) = &model.workers_meta {
        pane = pane.child(section_header("Workers", false, meta, p));
    }
    if let Some(meta) = &model.files_meta {
        pane = pane.child(section_header("Files", false, meta, p));
    }
    pane
}

/// Renders one branded live provider usage card with `80%` threshold ticks and separate `5h` / `7d`
/// (or named) window bars.
pub fn render_provider_usage(
    provider: turnout_kit::ProviderMark,
    label: &str,
    note: &str,
    windows: &[UsageWindowBar],
    value: &str,
    action: &str,
    p: &Palette,
) -> Div {
    let off = !action.is_empty();
    let single_window = if windows.len() == 1 { windows.first() } else { None };
    let mut name_row = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_baseline()
        .gap(px(5.0))
        .child(div().text_size(px(12.5)).truncate().child(SharedString::from(label.to_owned())));
    if !note.is_empty() {
        name_row = name_row.child(
            div()
                .text_size(px(12.0))
                .text_color(p.muted)
                .truncate()
                .child(SharedString::from(note.to_owned())),
        );
    }

    let mut head = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(brand_mark(provider, 14.0, if off { p.muted } else { p.text }))
        .child(name_row);

    if let Some(win) = single_window {
        let pct = win.percent.min(100);
        let tone = p.usage_tone(pct);
        head = head.child(
            div()
                .font_family(MONO)
                .text_size(px(12.5))
                .text_color(tone)
                .child(format!("{pct}%")),
        );
    }
    if !value.is_empty() {
        let bal_tone = if value.starts_with("$-") || value.starts_with("-$") || value == "$0.00" {
            p.failed
        } else {
            p.text
        };
        head = head.child(
            div()
                .font_family(MONO)
                .text_size(px(12.5))
                .text_color(bal_tone)
                .child(SharedString::from(value.to_owned())),
        );
    }
    if !action.is_empty() {
        head = head.child(
            div()
                .text_size(px(12.5))
                .text_color(p.text2)
                .underline()
                .child(SharedString::from(action.to_owned())),
        );
    }

    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .text_size(px(12.5))
        .text_color(if off { p.muted } else { p.text })
        .child(head);

    let bar_with_tick = |pct: u8, tone: gpui::Hsla| {
        div()
            .relative()
            .flex_1()
            .h(px(3.0))
            .rounded(px(2.0))
            .bg(p.hover)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .rounded(px(2.0))
                    .w(gpui::relative(f32::from(pct) / 100.0))
                    .bg(tone),
            )
            .child(
                div()
                    .absolute()
                    .top(px(-3.0))
                    .left(gpui::relative(0.80))
                    .w(px(1.0))
                    .h(px(9.0))
                    .bg(if pct >= 80 { p.muted } else { p.faint }),
            )
    };

    if let Some(win) = single_window {
        let pct = win.percent.min(100);
        let tone = p.usage_tone(pct);
        card = card.child(div().flex().w_full().py(px(2.0)).child(bar_with_tick(pct, tone)));
    } else {
        for win in windows {
            let pct = win.percent.min(100);
            let tone = p.usage_tone(pct);
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .py(px(1.0))
                    .child(
                        div()
                            .min_w(px(24.0))
                            .max_w(px(64.0))
                            .truncate()
                            .font_family(MONO)
                            .text_size(px(11.0))
                            .text_color(p.muted)
                            .child(SharedString::from(win.window.clone())),
                    )
                    .child(bar_with_tick(pct, tone))
                    .child(
                        div()
                            .w(px(34.0))
                            .flex()
                            .justify_end()
                            .font_family(MONO)
                            .text_size(px(11.5))
                            .text_color(tone)
                            .child(format!("{pct}%")),
                    ),
            );
        }
    }
    card
}

/// Renders the center diff review column of screen `6.1 · Review changes`.
pub fn render_review_changes_center(model: &ReviewChangesModel, p: &Palette) -> Div {
    let header = div()
        .h(px(64.0))
        .pl(px(24.0))
        .pr(px(20.0))
        .border_b_1()
        .border_color(p.line)
        .flex()
        .items_center()
        .gap(px(12.0))
        .flex_none()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .font_family(SERIF)
                        .text_size(px(26.0))
                        .line_height(px(30.0))
                        .text_color(p.text)
                        .child(SharedString::from(model.title.clone())),
                )
                .children((!model.sub.is_empty()).then(|| {
                    div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.sub.clone()))
                })),
        )
        .child(div().flex_1())
        .child(segmented(&["Unified", "Side by side"], &model.view_mode, p))
        .child(button("Undo all", ButtonVariant::Secondary, None, None, p))
        .child(button(model.commit_label.clone(), ButtonVariant::Primary, None, None, p));

    let mut list = div()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .py(px(20.0))
        .px(px(24.0));
    for file in &model.files {
        list = list.child(render_diff_file(file, p));
    }

    div().flex_1().min_w_0().h_full().flex().flex_col().child(header).child(list)
}

fn render_diff_file(file: &DiffFile, p: &Palette) -> Div {
    let mut head = div()
        .h(px(40.0))
        .px(px(12.0))
        .bg(p.surface)
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(12.0))
        .child(turnout_icon(
            if file.open { IconName::ChevronDown } else { IconName::ChevronRight },
            12.0,
            p.text2,
        ))
        .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(file.path.clone())));
    if file.open {
        head = head.border_b_1().border_color(p.line);
    }
    if file.is_new {
        head = head.child(
            div()
                .px(px(6.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(Palette::rgba_hex(0x9CCB8A, 0.40))
                .text_color(p.added)
                .line_height(px(16.0))
                .child("new"),
        );
    }
    head = head
        .child(diff_counts(file.add, file.del, p))
        .child(div().flex_1())
        .child(div().text_color(p.text2).child("Undo file"))
        .child(div().ml(px(8.0)).text_color(p.text2).child("Open in editor"));

    let mut card = div()
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line)
        .bg(p.well)
        .overflow_hidden()
        .flex_none()
        .child(head);

    if file.open {
        let mut body = div()
            .flex()
            .flex_col()
            .py(px(6.0))
            .font_family(MONO)
            .text_size(px(12.0))
            .line_height(px(22.0));
        for item in &file.items {
            let row_el: AnyElement = match item {
                DiffItem::Hunk(text) => div()
                    .flex()
                    .text_color(p.faint)
                    .child(div().w(px(92.0)).pr(px(12.0)).flex().justify_end().flex_none().child("···"))
                    .child(SharedString::from(text.clone()))
                    .into_any_element(),
                DiffItem::Line { kind, old_no, new_no, text, marked } => {
                    let bg = match kind {
                        DiffLineKind::Add => Palette::rgba_hex(0x9CCB8A, 0.10),
                        DiffLineKind::Del => Palette::rgba_hex(0xE56E52, 0.10),
                        DiffLineKind::Context => gpui::transparent_black(),
                    };
                    let (sign, sign_color, fg) = match kind {
                        DiffLineKind::Add => ("+", p.added, p.text),
                        DiffLineKind::Del => ("−", p.failed, p.text),
                        DiffLineKind::Context => ("", p.text2, p.text2),
                    };
                    let mut line_div = div()
                        .relative()
                        .flex()
                        .bg(bg)
                        .child(div().w(px(40.0)).flex().justify_end().text_color(p.faint).flex_none().child(SharedString::from(old_no.clone())))
                        .child(div().w(px(40.0)).flex().justify_end().text_color(p.faint).flex_none().child(SharedString::from(new_no.clone())))
                        .child(div().w(px(22.0)).flex().justify_center().text_color(sign_color).flex_none().child(sign))
                        .child(div().text_color(fg).child(SharedString::from(text.clone())));
                    if *marked {
                        line_div = line_div.child(div().absolute().left_0().top_0().bottom_0().w(px(2.0)).bg(p.text));
                    }
                    line_div.into_any_element()
                }
                DiffItem::LineNote { title, text, action } => div()
                    .mt(px(6.0))
                    .mr(px(16.0))
                    .mb(px(8.0))
                    .ml(px(102.0))
                    .py(px(10.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(p.surface)
                    .font_family(SANS)
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(p.text)
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(title.clone())))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(div().flex_1().child(SharedString::from(text.clone())))
                            .child(div().text_size(px(13.0)).text_color(p.text2).child("Cancel"))
                            .child(button(action.clone(), ButtonVariant::Primary, None, None, p)),
                    )
                    .into_any_element(),
                DiffItem::More(text) => div()
                    .pt(px(4.0))
                    .pb(px(2.0))
                    .pl(px(102.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .font_family(SANS)
                    .text_size(px(12.0))
                    .text_color(p.muted)
                    .child(turnout_icon(IconName::ChevronDown, 12.0, p.muted))
                    .child(SharedString::from(text.clone()))
                    .into_any_element(),
            };
            body = body.child(row_el);
        }
        card = card.child(body);
    }
    card
}

/// Renders the `280 px` right-hand `Files` side pane of screen `6.1 · Review changes`.
pub fn render_review_changes_side(model: &ReviewChangesModel, p: &Palette) -> Div {
    let mut files = div().flex().flex_col().gap(px(1.0));
    for f in &model.side_files {
        let code_color = match f.status {
            FileStatus::Added => p.added,
            FileStatus::Deleted => p.failed,
            FileStatus::Modified => p.text2,
        };
        files = files.child(
            div()
                .mx(px(8.0))
                .py(px(6.0))
                .px(px(8.0))
                .rounded(px(8.0))
                .bg(if f.selected { p.raised } else { gpui::transparent_black() })
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(p.text)
                .child(div().w(px(12.0)).font_family(MONO).text_size(px(12.0)).text_color(code_color).child(f.status.code()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().line_height(px(20.0)).truncate().child(SharedString::from(f.name.clone())))
                        .child(div().font_family(MONO).text_size(px(12.0)).line_height(px(18.0)).text_color(p.muted).truncate().child(SharedString::from(f.dir.clone()))),
                )
                .child(diff_counts(f.add, f.del, p)),
        );
    }

    let mut pane = div()
        .w(px(280.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(p.chrome)
        .border_l_1()
        .border_color(p.line)
        .flex_none()
        .child(
            div()
                .h(px(44.0))
                .pl(px(16.0))
                .pr(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .flex_none()
                .text_color(p.text)
                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Files"))
                .children((!model.side_meta.is_empty()).then(|| {
                    div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.side_meta.clone()))
                }))
                .child(div().flex_1())
                .child(icon_button(IconName::ChevronsRight, false, Some(p.muted), p)),
        )
        .child(files);

    if let Some(ts) = &model.test_summary {
        let tone = if ts.passed { p.added } else { p.failed };
        pane = pane.child(
            div()
                .mt(px(16.0))
                .mx(px(16.0))
                .pt(px(12.0))
                .border_t_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(p.text)
                .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(ts.label.clone())))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().size(px(6.0)).rounded(px(3.0)).bg(tone).flex_none())
                        .child(div().flex_1().font_family(MONO).text_size(px(12.0)).child(SharedString::from(ts.command.clone())))
                        .child(div().text_size(px(12.0)).text_color(tone).child(SharedString::from(ts.result.clone()))),
                )
                .children((!ts.note.is_empty()).then(|| {
                    div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(ts.note.clone()))
                })),
        );
    }

    pane.child(div().flex_1()).children((!model.side_note.is_empty()).then(|| {
        div()
            .pt(px(12.0))
            .px(px(16.0))
            .pb(px(16.0))
            .text_size(px(12.0))
            .line_height(px(18.0))
            .text_color(p.muted)
            .child(SharedString::from(model.side_note.clone()))
    }))
}
