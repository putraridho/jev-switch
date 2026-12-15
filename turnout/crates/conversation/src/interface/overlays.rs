//! GPUI floating menus (`2.1`, `2.2`, `6.2`), attachment lightbox (`3.2`), and attachment types spec sheet (`2.4`).

use gpui::{div, prelude::*, px, AnyElement, Div, FontWeight, SharedString};
use turnout_kit::interface::parts::{
    brand_mark, button, icon_button, kbd, menu_box, menu_divider, menu_item, menu_label, switch_pill,
    turnout_icon, MenuRowSpec,
};
use turnout_kit::{ButtonVariant, IconName, Palette, ProviderMark, MONO, SANS, SERIF};

use crate::domain::{
    AttachKind, AttachmentPreviewModel, CommandMenuEntry, CommandMenuModel, ComposerAttachment,
    ComposerSpec, ComposerTop, MediaKind, TermTone,
};
use crate::infrastructure::overflow_row_pills;
use crate::interface::composer::{
    render_attachment_pill, render_composer, render_composer_attachment, render_media_tile,
    render_more_chip,
};

/// Renders the floating slash-command menu (`2.1 · Command menu`).
pub fn render_command_menu(model: &CommandMenuModel, p: &Palette) -> Div {
    let mut keys_row = div().flex().items_center().gap(px(8.0));
    for key_tok in model.keys.split_whitespace() {
        keys_row = keys_row.child(kbd(key_tok, false, p));
    }
    let mut list = div().flex_1().min_h_0().overflow_hidden().flex().flex_col().gap(px(1.0)).p(px(4.0));
    for entry in &model.entries {
        list = list.child(match entry {
            CommandMenuEntry::Group(title) => menu_label(title.clone(), p),
            CommandMenuEntry::Command { label, hint, command, active } => div()
                .h(px(28.0))
                .px(px(8.0))
                .rounded(px(6.0))
                .bg(if *active { p.hover } else { gpui::transparent_black() })
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(p.text)
                .flex_none()
                .child(div().whitespace_nowrap().child(SharedString::from(label.clone())))
                .children((!hint.is_empty()).then(|| {
                    div().text_size(px(12.0)).text_color(p.muted).whitespace_nowrap().child(SharedString::from(hint.clone()))
                }))
                .child(div().flex_1())
                .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.muted).child(SharedString::from(command.clone()))),
        });
    }
    div()
        .w(px(model.width))
        .h(px(model.height))
        .rounded(px(10.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.line_strong)
        .overflow_hidden()
        .font_family(SANS)
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(40.0))
                .px(px(12.0))
                .border_b_1()
                .border_color(p.line)
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .flex_none()
                .child(div().text_color(p.text).font_weight(FontWeight::MEDIUM).child(SharedString::from(model.title.clone())))
                .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.hint.clone())))
                .child(div().flex_1())
                .child(keys_row),
        )
        .child(list)
        .child(
            div()
                .h(px(36.0))
                .px(px(12.0))
                .border_t_1()
                .border_color(p.line)
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(12.0))
                .text_color(p.muted)
                .flex_none()
                .child(SharedString::from(model.footer.clone()))
                .child(div().flex_1())
                .child(SharedString::from(model.footer_label.clone()))
                .child(kbd(&model.footer_keys, false, p)),
        )
}

fn provider_menu_row(mark: ProviderMark, label: &str, hint: &str, active: bool, setup: bool, p: &Palette) -> Div {
    div()
        .h(px(28.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .bg(if active { p.hover } else { gpui::transparent_black() })
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(13.0))
        .text_color(if setup { p.muted } else { p.text })
        .child(brand_mark(mark, 13.0, if setup { p.faint } else { p.text2 }))
        .child(div().flex_1().whitespace_nowrap().child(SharedString::from(label.to_owned())))
        .children((!hint.is_empty()).then(|| {
            div().text_size(px(12.0)).text_color(p.text2).whitespace_nowrap().child(SharedString::from(hint.to_owned()))
        }))
        .child(if setup {
            div().text_size(px(12.0)).text_color(p.text2).child("Set up").into_any_element()
        } else {
            turnout_icon(IconName::ChevronRight, 13.0, p.muted).into_any_element()
        })
}

/// Renders the primary model/effort/orchestrate menu and its Codex submenu (`2.2`).
pub fn render_model_menus(p: &Palette) -> (Div, Div) {
    let main_items: Vec<AnyElement> = vec![
        menu_item(
            &MenuRowSpec { label: "Auto".into(), icon: Some(IconName::Auto), ..MenuRowSpec::default() },
            p,
        )
        .into_any_element(),
        provider_menu_row(ProviderMark::Claude, "Claude", "", false, false, p).into_any_element(),
        provider_menu_row(ProviderMark::Codex, "Codex", "GPT-6.1 Sol", true, false, p).into_any_element(),
        provider_menu_row(ProviderMark::Antigravity, "Antigravity", "", false, false, p).into_any_element(),
        provider_menu_row(ProviderMark::DeepSeek, "DeepSeek", "", false, false, p).into_any_element(),
        provider_menu_row(ProviderMark::Grok, "Grok", "", false, true, p).into_any_element(),
        menu_divider(p).into_any_element(),
        menu_item(
            &MenuRowSpec {
                label: "Effort".into(),
                icon: Some(IconName::Effort),
                hint: "High".into(),
                submenu: true,
                ..MenuRowSpec::default()
            },
            p,
        )
        .into_any_element(),
        div()
            .min_h(px(28.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(13.0))
            .text_color(p.text)
            .child(turnout_icon(IconName::Orchestrate, 13.0, p.text2))
            .child(div().flex_1().child("Orchestrate"))
            .child(switch_pill(true, true, p))
            .into_any_element(),
    ];
    let sub_items: Vec<AnyElement> = vec![
        menu_item(&MenuRowSpec { label: "GPT-6.3 Astra".into(), ..MenuRowSpec::default() }, p).into_any_element(),
        menu_item(&MenuRowSpec { label: "GPT-6.2 Sol".into(), ..MenuRowSpec::default() }, p).into_any_element(),
        menu_item(
            &MenuRowSpec { label: "GPT-6.1 Sol".into(), active: true, checked: true, ..MenuRowSpec::default() },
            p,
        )
        .into_any_element(),
    ];
    (menu_box(224.0, main_items, p), menu_box(180.0, sub_items, p))
}

/// Renders the `300 px` session overflow menu (`6.2 · Message and session actions`).
pub fn render_session_actions_menu(p: &Palette) -> Div {
    let row = |icon: IconName, label: &str| {
        menu_item(
            &MenuRowSpec { label: label.to_owned().into(), icon: Some(icon), ..MenuRowSpec::default() },
            p,
        )
        .into_any_element()
    };
    let compact_meter = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .pt(px(6.0))
        .px(px(8.0))
        .pb(px(8.0))
        .rounded(px(6.0))
        .bg(p.hover)
        .text_size(px(13.0))
        .text_color(p.text)
        .child(
            div()
                .h(px(16.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(turnout_icon(IconName::Layers, 13.0, p.text))
                .child(div().flex_1().child("Compact the chat"))
                .child(div().text_size(px(12.0)).text_color(p.text2).child("62% full")),
        )
        .child(
            div()
                .ml(px(24.0))
                .h(px(3.0))
                .rounded(px(2.0))
                .bg(p.line_strong)
                .child(div().h(px(3.0)).w(gpui::relative(0.62)).rounded(px(2.0)).bg(p.text2)),
        )
        .child(
            div()
                .ml(px(24.0))
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(p.muted)
                .child("Sums up the chat so far and carries on in a fresh one with more room"),
        )
        .into_any_element();
    let reasoning_switch = div()
        .h(px(28.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(13.0))
        .text_color(p.text)
        .child(turnout_icon(IconName::Brain, 13.0, p.text2))
        .child(div().flex_1().child("Show the model's reasoning"))
        .child(switch_pill(false, false, p))
        .into_any_element();
    let check_changes = div()
        .py(px(6.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(turnout_icon(IconName::Plan, 13.0, p.text2))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(div().text_size(px(13.0)).text_color(p.text).child("Check each turn's changes"))
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(px(15.0))
                        .text_color(p.muted)
                        .child("Auto: runs cargo check after edits"),
                ),
        )
        .child(turnout_icon(IconName::ChevronRight, 13.0, p.muted))
        .into_any_element();
    let items: Vec<AnyElement> = vec![
        row(IconName::Edit, "Rename"),
        row(IconName::Pin, "Pin to the top"),
        row(IconName::Tag, "Add a tag"),
        menu_divider(p).into_any_element(),
        compact_meter,
        reasoning_switch,
        check_changes,
        menu_divider(p).into_any_element(),
        row(IconName::Copy, "Copy the last answer"),
        row(IconName::Download, "Save as Markdown"),
        row(IconName::Terminal, "Open in the terminal"),
        row(IconName::Archive, "Archive"),
    ];
    menu_box(300.0, items, p)
}

/// Renders the full-size attachment preview lightbox (`3.2 · Attachment preview`).
pub fn render_attachment_preview(model: &AttachmentPreviewModel, p: &Palette) -> Div {
    let arrow = |icon: IconName, enabled: bool| {
        div()
            .size(px(36.0))
            .rounded(px(18.0))
            .border_1()
            .border_color(p.line_strong)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .opacity(if enabled { 1.0 } else { 0.35 })
            .child(turnout_icon(icon, 13.0, p.text))
    };
    let mut shot = div()
        .w(px(model.shot_width))
        .h(px(model.shot_height))
        .py(px(22.0))
        .px(px(26.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line_strong)
        .bg(p.chrome)
        .flex()
        .flex_col()
        .gap(px(6.0))
        .flex_none();
    for line in &model.lines {
        let fg = match line.tone {
            TermTone::Plain => p.text,
            TermTone::Dim => p.muted,
            TermTone::Faint => p.faint,
            TermTone::Failed => p.failed,
        };
        let mut r = div()
            .flex()
            .items_center()
            .font_family(MONO)
            .text_size(px(12.0))
            .line_height(px(20.0))
            .text_color(fg)
            .child(SharedString::from(line.text.clone()));
        if line.cursor {
            r = r.child(div().ml(px(2.0)).w(px(7.0)).h(px(14.0)).bg(p.text2));
        }
        shot = shot.child(r);
    }
    let mut strip = div().flex().justify_center().gap(px(8.0)).pb(px(24.0)).flex_none();
    for th in &model.thumbs {
        let mut thumb = div()
            .w(px(64.0))
            .h(px(44.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(if th.selected { p.text } else { p.line_strong })
            .bg(if th.kind == AttachKind::Image { p.chrome } else { p.surface })
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(2.0))
            .flex_none()
            .opacity(if th.selected { 1.0 } else { 0.75 });
        if th.kind == AttachKind::Image {
            thumb = thumb
                .items_start()
                .p(px(8.0))
                .child(div().w(px(26.0)).h(px(2.0)).rounded(px(1.0)).mb(px(2.0)).bg(p.faint))
                .child(div().w(px(40.0)).h(px(2.0)).rounded(px(1.0)).mb(px(2.0)).bg(p.failed))
                .child(div().w(px(20.0)).h(px(2.0)).rounded(px(1.0)).bg(p.faint));
        } else {
            thumb = thumb
                .items_center()
                .child(turnout_icon(th.kind.icon(), 13.0, p.text2))
                .child(div().font_family(MONO).text_size(px(12.0)).line_height(px(14.0)).text_color(p.text2).child(SharedString::from(th.label.clone())));
        }
        strip = strip.child(thumb);
    }
    div()
        .w(px(model.width))
        .h(px(model.height))
        .flex()
        .flex_col()
        .bg(Palette::rgba_hex(0x0E0E10, 0.90))
        .font_family(SANS)
        .rounded_bl(px(11.0))
        .rounded_br(px(11.0))
        .overflow_hidden()
        .child(
            div()
                .h(px(52.0))
                .pl(px(20.0))
                .pr(px(12.0))
                .bg(p.bg)
                .border_b_1()
                .border_color(p.line)
                .flex()
                .items_center()
                .gap(px(12.0))
                .flex_none()
                .child(turnout_icon(model.kind.icon(), 13.0, p.text2))
                .child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(SharedString::from(model.name.clone())))
                .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.meta.clone())))
                .child(div().flex_1())
                .child(button("Copy", ButtonVariant::Secondary, Some(IconName::Copy), None, p))
                .child(button("Open in Finder", ButtonVariant::Secondary, Some(IconName::Open), None, p))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .child(icon_button(IconName::Close, false, None, p))
                        .child(kbd("Esc", false, p)),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(28.0))
                .py(px(24.0))
                .px(px(32.0))
                .child(arrow(IconName::ChevronLeft, model.has_prev))
                .child(shot)
                .child(arrow(IconName::ChevronRight, model.has_next)),
        )
        .child(strip)
}

/// Renders the `TurnoutSheet` spec view (`2.4 · Attachment types and overflow`).
pub fn render_attachment_types_sheet(width: f32, p: &Palette) -> Div {
    let cell = |term: &str, text: &str, child: Option<Div>| {
        let mut c = div().flex_1().min_w_0().flex().flex_col().gap(px(8.0)).items_start();
        if let Some(el) = child {
            c = c.child(el);
        }
        let caption = if text.is_empty() {
            div().text_size(px(12.0)).line_height(px(18.0)).text_color(p.text).child(SharedString::from(term.to_owned()))
        } else {
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(p.text2)
                .child(div().text_color(p.text).child(SharedString::from(term.to_owned())))
                .child(SharedString::from(text.to_owned()))
        };
        c.child(caption)
    };
    let att = |kind: AttachKind, name: &str, meta: &str, progress: u8| {
        Some(render_composer_attachment(
            &ComposerAttachment { kind, name: name.into(), meta: meta.into(), progress, path: None },
            p,
        ))
    };
    let grid_row1 = div()
        .flex()
        .gap(px(20.0))
        .child(cell("Image.", "Claude and Codex see the picture. Antigravity and Grok get its path.", att(AttachKind::Image, "Screenshot 4.38 PM", "Image · 214 KB", 100)))
        .child(cell("Video.", "The turn goes to a model that can watch video.", att(AttachKind::Video, "bug-repro.mov", "Video · 0:42 · 18 MB", 100)))
        .child(cell("PDF or document.", "Sent as a path for the AI to open.", att(AttachKind::Doc, "api-spec.pdf", "PDF · 12 pages", 100)))
        .child(cell("Code file", "dropped from outside the folder. Sent as a path.", att(AttachKind::Code, "bench/main.rs", "Rust · 214 lines", 100)));
    let grid_row2 = div()
        .flex()
        .gap(px(20.0))
        .child(cell("Log or text file.", "Sent as a path. The preview shows it as text.", att(AttachKind::Log, "test-run.log", "Text · 2.1 KB", 100)))
        .child(cell("Folder.", "Sent as one path, not 12 chips.", att(AttachKind::Folder, "fixtures/", "Folder · 12 files", 100)))
        .child(cell("Long paste.", "Turns into a chip so the box stays short. Sent as text.", att(AttachKind::Paste, "Pasted text", "error[E0425]: cannot fi… · 48 lines", 100)))
        .child(cell("@ file.", "Picked from the @ menu. The AI reads it from the folder.", att(AttachKind::Mention, "src/lexer.rs", "File in this folder", 100)));
    let grid_row3 = div()
        .flex()
        .gap(px(20.0))
        .child(cell("Still adding.", "Send waits until it's ready.", att(AttachKind::Adding, "design-v2.png", "Adding… 3.4 MB", 45)))
        .child(cell("Failed.", "Shown in red. Remove it to send the rest.", att(AttachKind::Failed, "notes.pages", "Couldn't read this file", 0)))
        .child(div().flex_1())
        .child(div().flex_1());

    let comp_left = render_composer(
        &ComposerSpec {
            text: "Compare these runs and tell me which change made it slower".into(),
            top: ComposerTop::AttachmentRow {
                label: "14 attachments · 41 MB".into(),
                pills: overflow_row_pills(false),
                scroll: 0.0,
                thumb: 0.4,
                tip: String::new(),
                tip_x: 0.0,
            },
            ..ComposerSpec::default()
        },
        p,
    );
    let comp_right = render_composer(
        &ComposerSpec {
            text: "Compare these runs and tell me which change made it slower".into(),
            top: ComposerTop::AttachmentRow {
                label: "14 attachments · 41 MB".into(),
                pills: overflow_row_pills(true),
                scroll: 0.55,
                thumb: 0.4,
                tip: "bench-before-lexer-rewrite-2026-12-13-run3.txt".into(),
                tip_x: 120.0,
            },
            ..ComposerSpec::default()
        },
        p,
    );

    let sent_well = div()
        .p(px(24.0))
        .rounded(px(8.0))
        .bg(p.well)
        .border_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .items_end()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .justify_end()
                .child(render_media_tile(MediaKind::Image, 104.0, 72.0, "", p))
                .child(render_media_tile(MediaKind::Video, 104.0, 72.0, "0:42", p))
                .child(render_media_tile(MediaKind::Chart, 104.0, 72.0, "", p)),
        )
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .justify_end()
                .child(render_attachment_pill(AttachKind::Log, "test-run.log", "", false, None, "", false, p))
                .child(render_attachment_pill(AttachKind::Mention, "src/lexer.rs", "", false, None, "", false, p))
                .child(render_attachment_pill(AttachKind::Folder, "fixtures/", "", false, None, "", false, p))
                .child(render_more_chip("+8 more", false, p)),
        )
        .child(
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
                .child("Compare these runs and tell me which change made it slower"),
        )
        .child(div().text_size(px(12.0)).text_color(p.faint).child("14 attachments · 5:02 PM"));

    let section_head = |title: &str, note: &str| {
        div()
            .flex()
            .items_baseline()
            .gap(px(12.0))
            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(title.to_owned())))
            .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.to_owned())))
    };

    div()
        .w(px(width))
        .pt(px(48.0))
        .px(px(56.0))
        .pb(px(56.0))
        .bg(p.bg)
        .rounded(px(14.0))
        .border_1()
        .border_color(p.window_border)
        .font_family(SANS)
        .text_color(p.text)
        .flex()
        .flex_col()
        .gap(px(40.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).child("Attachments"))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(p.text2)
                        .child("Every type in the message box and in a sent message, and what happens when there are too many to fit."),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(section_head("1. Every type, in the message box", "Each chip has × to remove. Click a chip to preview it."))
                .child(div().flex().flex_col().gap(px(24.0)).child(grid_row1).child(grid_row2).child(grid_row3)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(section_head(
                    "2. Lots of attachments, in the message box",
                    "Past 6, chips go to one line each and stay in one row that scrolls sideways. The box doesn't grow.",
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(24.0))
                        .items_start()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(div().text_size(px(12.0)).text_color(p.text2).child("At rest: one row, the rest scrolls"))
                                .child(comp_left),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(div().text_size(px(12.0)).text_color(p.text2).child("Scrolled, pointer on a cut name"))
                                .child(comp_right),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(section_head(
                    "3. Lots of attachments, in a sent message",
                    "Pictures first, then files. Two rows at most, then a count that opens the preview with all 14.",
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(24.0))
                        .items_start()
                        .child(div().flex_1().min_w_0().child(sent_well))
                        .child(
                            div()
                                .w(px(380.0))
                                .flex_none()
                                .flex()
                                .flex_col()
                                .gap(px(12.0))
                                .child(cell("Pictures and videos", "show as tiles, so you can tell them apart at a glance.", None))
                                .child(cell("Other files", "show as one-line chips. A name that gets cut shows in full on hover.", None))
                                .child(cell("+8 more", "opens the preview with all 14 in the strip at the bottom.", None))
                                .child(cell("Code and logs", "open in the same preview as text, with line numbers.", None)),
                        ),
                ),
        )
}
