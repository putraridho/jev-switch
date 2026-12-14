//! GPUI views for `1.1 · First run`, `7.1 · Settings · Appearance` and `7.2 · Settings · What's new`.

use gpui::{div, prelude::*, px, AnyElement, Div, FontWeight, SharedString};
use turnout_kit::interface::parts::{
    button, code_span, kbd, plain_title_bar, segmented, turnout_icon, window_shell,
};
use turnout_kit::{ButtonVariant, IconName, Palette, TextSize, MONO, SERIF};

use crate::domain::{FirstRunModel, SettingsSection, SettingsWindowModel};

fn select_control(label: &str, p: &Palette) -> Div {
    div()
        .h(px(28.0))
        .pl(px(10.0))
        .pr(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line_strong)
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(12.0))
        .text_color(p.text)
        .flex_none()
        .child(SharedString::from(label.to_owned()))
        .child(turnout_icon(IconName::ChevronDown, 12.0, p.text2))
}

fn zoom_keys(before: &str, after: &str, p: &Palette) -> Div {
    let mut row = div().flex().items_center().gap(px(6.0)).text_size(px(12.0)).text_color(p.muted);
    if !before.is_empty() {
        row = row.child(SharedString::from(before.to_owned()));
    }
    row = row.child(kbd("⌘=", false, p)).child("and").child(kbd("⌘−", false, p));
    if !after.is_empty() {
        row = row.child(SharedString::from(after.to_owned()));
    }
    row
}

fn setup_step(n: u32, title: &str, meta: &str, note: &str, content: Div, p: &Palette) -> Div {
    let mut head = div()
        .flex()
        .items_baseline()
        .gap(px(10.0))
        .child(div().text_size(px(13.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(SharedString::from(title.to_owned())));
    if !meta.is_empty() {
        head = head.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(meta.to_owned())));
    }
    let mut right = div().flex_1().min_w_0().flex().flex_col().gap(px(10.0)).child(head).child(content);
    if !note.is_empty() {
        right = right.child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(p.muted).child(SharedString::from(note.to_owned())));
    }
    div()
        .flex()
        .gap(px(16.0))
        .child(
            div()
                .w(px(20.0))
                .flex_none()
                .font_family(SERIF)
                .text_size(px(26.0))
                .line_height(px(24.0))
                .text_color(p.muted)
                .child(format!("{n}")),
        )
        .child(right)
}

/// Renders the `1.1 · First run` setup window (`TurnoutPlainWindow`).
pub fn render_first_run_window(model: &FirstRunModel, width: f32, height: f32, p: &Palette) -> Div {
    let mut models_list = div()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .rounded(px(8.0))
        .overflow_hidden()
        .border_1()
        .border_color(p.line)
        .bg(p.line);
    for m in &model.models {
        let lead: AnyElement = if m.connected {
            turnout_icon(IconName::Done, 13.0, p.text).into_any_element()
        } else {
            div().size(px(10.0)).rounded(px(5.0)).border_1().border_color(p.faint).into_any_element()
        };
        let mut row = div()
            .min_h(px(44.0))
            .py(px(8.0))
            .pl(px(14.0))
            .pr(px(12.0))
            .bg(p.bg)
            .flex()
            .items_center()
            .gap(px(10.0))
            .text_size(px(13.0))
            .text_color(p.text)
            .child(div().w(px(16.0)).flex().justify_center().flex_none().child(lead))
            .child(div().flex_1().line_height(px(20.0)).child(SharedString::from(m.label.clone())));
        if !m.detail.is_empty() {
            row = row.child(div().text_size(px(12.0)).text_color(p.text2).child(SharedString::from(m.detail.clone())));
        }
        if let Some(act) = &m.action {
            row = row.child(button(act.clone(), ButtonVariant::Secondary, None, None, p));
        }
        models_list = models_list.child(row);
    }

    let folder_list = div()
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .overflow_hidden()
        .border_1()
        .border_color(p.line)
        .bg(p.line)
        .child(
            div()
                .min_h(px(44.0))
                .py(px(8.0))
                .pl(px(14.0))
                .pr(px(12.0))
                .bg(p.bg)
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(13.0))
                .text_color(p.text)
                .child(div().w(px(16.0)).flex().justify_center().flex_none().child(turnout_icon(IconName::Folder, 13.0, p.muted)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().line_height(px(20.0)).child(SharedString::from(model.folder_name.clone())))
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(px(12.0))
                                .line_height(px(18.0))
                                .text_color(p.muted)
                                .child(SharedString::from(model.folder_path.clone())),
                        ),
                )
                .child(div().text_size(px(12.0)).text_color(p.text2).child(SharedString::from(model.folder_detail.clone())))
                .child(button("Choose…", ButtonVariant::Secondary, None, None, p)),
        );

    let mut choices = div().flex().gap(px(8.0));
    for c in &model.approvals {
        let radio = if c.selected {
            div()
                .size(px(12.0))
                .rounded(px(6.0))
                .bg(p.text)
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .child(div().size(px(4.0)).rounded(px(2.0)).bg(p.surface))
        } else {
            div().size(px(12.0)).rounded(px(6.0)).border_1().border_color(p.faint).flex_none()
        };
        choices = choices.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .py(px(10.0))
                .px(px(14.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(if c.selected { p.text2 } else { p.line })
                .bg(if c.selected { p.surface } else { gpui::transparent_black() })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(p.text)
                        .child(radio)
                        .child(SharedString::from(c.label.clone())),
                )
                .child(
                    div()
                        .pl(px(20.0))
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(p.muted)
                        .child(SharedString::from(c.hint.clone())),
                ),
        );
    }

    let footer = div()
        .ml(px(36.0))
        .pt(px(20.0))
        .border_t_1()
        .border_color(p.line)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(12.0))
                .text_color(p.text2)
                .child("Text size")
                .child(select_control(&model.text_size_value, p))
                .child(zoom_keys("", "anytime", p)),
        )
        .child(button(
            model.open_label.clone(),
            ButtonVariant::Primary,
            Some(IconName::ArrowRight),
            None,
            p,
        ));

    let column = div()
        .flex_1()
        .flex()
        .justify_center()
        .pt(px(44.0))
        .overflow_hidden()
        .child(
            div()
                .w(px(640.0))
                .flex()
                .flex_col()
                .gap(px(28.0))
                .flex_none()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .font_family(SERIF)
                                .text_size(px(26.0))
                                .line_height(px(32.0))
                                .text_color(p.text)
                                .child(SharedString::from(model.intro_title.clone())),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .line_height(px(20.0))
                                .text_color(p.text2)
                                .child(SharedString::from(model.intro_text.clone())),
                        ),
                )
                .child(setup_step(1, "Models", &model.models_meta, &model.models_note, models_list, p))
                .child(setup_step(2, "Folder", "", "", folder_list, p))
                .child(setup_step(
                    3,
                    "When the AI wants to do something",
                    &model.approvals_meta,
                    &model.approvals_note,
                    choices,
                    p,
                ))
                .child(footer),
        );

    window_shell(
        width,
        height,
        plain_title_bar(model.window_title.clone(), p).into_any_element(),
        column,
        Vec::new(),
        p,
    )
}

/// Renders the `Settings` window (`7.1 · Settings · Appearance` and `7.2 · Settings · What's new`).
pub fn render_settings_window(model: &SettingsWindowModel, width: f32, height: f32, p: &Palette) -> Div {
    let mut nav = div()
        .w(px(200.0))
        .h_full()
        .py(px(12.0))
        .px(px(8.0))
        .bg(p.chrome)
        .border_r_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(2.0))
        .flex_none();
    for sec in SettingsSection::ALL {
        let selected = sec == model.section;
        let show_dot = sec == SettingsSection::WhatsNew && model.whats_new_dot;
        nav = nav.child(
            div()
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .bg(if selected { p.raised } else { gpui::transparent_black() })
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(if selected { p.text } else { p.text2 })
                .child(div().flex_1().child(sec.label()))
                .children(show_dot.then(|| div().size(px(6.0)).rounded(px(3.0)).bg(p.text2).flex_none())),
        );
    }

    let page = match model.section {
        SettingsSection::WhatsNew => render_whats_new_page(model, p),
        _ => render_appearance_page(model, p),
    };

    let body = div().child(nav).child(page);
    window_shell(
        width,
        height,
        plain_title_bar("Settings", p).into_any_element(),
        body,
        Vec::new(),
        p,
    )
}

fn render_appearance_page(model: &SettingsWindowModel, p: &Palette) -> Div {
    let mut picker_strip = div()
        .flex()
        .p(px(2.0))
        .gap(px(2.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line)
        .bg(p.chrome);
    for s in TextSize::ALL {
        let on = s == model.text_size;
        picker_strip = picker_strip.child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .py(px(8.0))
                .rounded(px(6.0))
                .bg(if on { p.hover } else { gpui::transparent_black() })
                .child(
                    div()
                        .text_size(px(f32::from(s.px())))
                        .line_height(px(24.0))
                        .text_color(if on { p.text } else { p.text2 })
                        .child("Aa"),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(if on { p.text } else { p.muted })
                        .child(format!("{} · {}", s.name(), s.px())),
                ),
        );
    }

    let row = |label: &str, hint: &str, control: Div| {
        div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(SharedString::from(label.to_owned())),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .line_height(px(18.0))
                            .text_color(p.muted)
                            .child(SharedString::from(hint.to_owned())),
                    ),
            )
            .child(control)
    };

    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .py(px(24.0))
        .px(px(32.0))
        .child(
            div()
                .font_family(SERIF)
                .text_size(px(26.0))
                .line_height(px(32.0))
                .text_color(p.text)
                .child(model.section.label()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.0))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(13.0))
                                .line_height(px(20.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child("Text size"),
                        )
                        .child(zoom_keys("Also", "anywhere", p)),
                )
                .child(picker_strip),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .py(px(12.0))
                .px(px(16.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.line)
                .bg(p.surface)
                .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(p.muted).child("Preview"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .text_size(px(f32::from(model.text_size.px())))
                        .line_height(px(21.0))
                        .text_color(p.text)
                        .child("Blank input now returns ")
                        .child(code_span("ParseError::EmptyInput", p))
                        .child(" instead of panicking."),
                ),
        )
        .child(div().h(px(1.0)).bg(p.line).flex_none())
        .child(row(
            "Code and command text",
            "Follows text size, or set it on its own",
            select_control(&model.code_size_label, p),
        ))
        .child(row(
            "Theme",
            "Waffle dark or light",
            segmented(&["Light", "Dark", "System"], model.mode.label(), p),
        ))
        .child(row(
            "Spacing",
            "How tightly lists and the conversation pack",
            segmented(&["Compact", "Comfortable"], model.spacing.label(), p),
        ))
}

fn render_whats_new_page(model: &SettingsWindowModel, p: &Palette) -> Div {
    let mut page = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .py(px(24.0))
        .px(px(32.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .font_family(SERIF)
                        .text_size(px(26.0))
                        .line_height(px(32.0))
                        .text_color(p.text)
                        .child("What's new"),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(p.muted)
                        .child("Read from jev-code's changelog, so there's nothing to keep up by hand."),
                ),
        );

    for (idx, rel) in model.releases.iter().enumerate() {
        if idx > 0 {
            page = page.child(div().h(px(1.0)).bg(p.line).flex_none());
        }
        let mut head = div()
            .flex()
            .items_baseline()
            .gap(px(10.0))
            .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(rel.version.clone())));
        if !rel.meta.is_empty() {
            head = head.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(rel.meta.clone())));
        }
        let mut block = div().flex().flex_col().gap(px(6.0)).child(head);
        for line in &rel.lines {
            block = block.child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(p.text2)
                    .child(SharedString::from(line.clone())),
            );
        }
        page = page.child(block);
    }
    page
}
