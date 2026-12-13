//! Turnout's own settings (the text size), in a small JSON file beside jev-code's config, and
//! the Settings screen. Mode, models and always-allow rules are jev-code's and live there.

use std::path::PathBuf;

use gpui::{div, prelude::*, px, Context, Div, FontWeight};

use crate::theme::{face, Palette, TextSize, Type};
use crate::ui::{cmd, kbd};
use crate::window::Workspace;

fn file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("turnout").join("settings.json"))
}

fn parse(text: &str) -> Option<TextSize> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let name = value.get("text_size")?.as_str()?;
    TextSize::ALL.into_iter().find(|s| s.label() == name)
}

/// Whether Turnout has never been opened here: no settings file yet.
pub fn first_run() -> bool {
    file().is_some_and(|f| !f.exists())
}

/// The saved text size, else the default.
pub fn load() -> TextSize {
    file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| parse(&t))
        .unwrap_or_default()
}

/// Saves the text size. A failure only means it isn't remembered next time.
pub fn save(size: TextSize) {
    if let Some(f) = file() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(
            f,
            serde_json::json!({ "text_size": size.label() }).to_string(),
        );
    }
}

/// The sections of Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Appearance,
    Shared,
    Shortcuts,
    WhatsNew,
    About,
}

impl Page {
    const ALL: [Page; 5] = [
        Page::Appearance,
        Page::Shared,
        Page::Shortcuts,
        Page::WhatsNew,
        Page::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Appearance => "Appearance",
            Page::Shared => "Shared with jev-code",
            Page::Shortcuts => "Shortcuts",
            Page::WhatsNew => "What's new",
            Page::About => "About",
        }
    }
}

impl Workspace {
    pub(crate) fn settings_view(&self, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        let mut nav = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(t.len(220.0))
            .p(t.len(8.0))
            .gap(t.len(2.0))
            .bg(Palette::chrome())
            .border_r_1()
            .border_color(Palette::line());
        for page in Page::ALL {
            let on = page == self.settings_page;
            nav = nav.child(
                div()
                    .id(gpui::ElementId::Name(
                        format!("settings-{}", page.label()).into(),
                    ))
                    .flex()
                    .items_center()
                    .h(t.len(30.0))
                    .px(t.len(10.0))
                    .rounded(px(7.0))
                    .text_color(if on {
                        Palette::text()
                    } else {
                        Palette::text2()
                    })
                    .when(on, |d| d.bg(Palette::raised()))
                    .when(!on, |d| d.hover(|s| s.bg(Palette::hover())))
                    .cursor_pointer()
                    .child(page.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_page = page;
                        cx.notify();
                    })),
            );
        }
        let body = match self.settings_page {
            Page::Appearance => self.appearance(t, cx).into_any_element(),
            Page::Shared => shared(t).into_any_element(),
            Page::Shortcuts => shortcuts(t).into_any_element(),
            Page::WhatsNew => whats_new(t).into_any_element(),
            Page::About => about(t).into_any_element(),
        };
        div().flex().flex_1().min_h_0().child(nav).child(
            div()
                .id("settings")
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .overflow_y_scroll()
                .px(t.len(48.0))
                .py(t.len(32.0))
                .gap(t.len(20.0))
                .child(
                    div()
                        .font_family(face::SERIF)
                        .text_size(t.headline())
                        .child(self.settings_page.label()),
                )
                .child(body),
        )
    }

    fn appearance(&self, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        let current = t.size;
        let mut picker = div()
            .flex()
            .p(t.len(4.0))
            .gap(t.len(4.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(Palette::line())
            .bg(Palette::well());
        for size in TextSize::ALL {
            let on = size == current;
            let sample = px(size.body() * 1.15);
            picker = picker.child(
                div()
                    .id(gpui::ElementId::Name(
                        format!("text-size-{}", size.label()).into(),
                    ))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap(t.len(2.0))
                    .py(t.len(10.0))
                    .rounded(px(9.0))
                    .text_color(if on {
                        Palette::text()
                    } else {
                        Palette::text2()
                    })
                    .when(on, |d| d.bg(Palette::raised()))
                    .when(!on, |d| d.hover(|s| s.bg(Palette::hover())))
                    .cursor_pointer()
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .justify_center()
                            .h(t.len(26.0))
                            .text_size(sample)
                            .line_height(sample)
                            .child("Aa"),
                    )
                    .child(
                        div()
                            .text_size(t.small())
                            .text_color(if on {
                                Palette::text()
                            } else {
                                Palette::muted()
                            })
                            .child(format!("{} \u{b7} {}", size.label(), size.body() as u32)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.set_text_size(size, cx))),
            );
        }
        let hint = div()
            .flex()
            .items_center()
            .gap(t.len(4.0))
            .text_size(t.small())
            .text_color(Palette::muted())
            .child("Also")
            .child(kbd(cmd(), t))
            .child(kbd("=", t))
            .child("and")
            .child(kbd(cmd(), t))
            .child(kbd("\u{2212}", t))
            .child("anywhere");
        let preview = crate::prose::inline(
            "Blank input now returns `ParseError::EmptyInput` instead of panicking.",
        );
        div()
            .flex()
            .flex_col()
            .gap(t.len(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_weight(FontWeight::MEDIUM).child("Text size"))
                    .child(hint),
            )
            .child(picker)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(t.len(8.0))
                    .mt(t.len(8.0))
                    .p(t.len(16.0))
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(Palette::line())
                    .bg(Palette::surface())
                    .child(div().text_size(t.small()).text_color(Palette::muted()).child("Preview"))
                    .child(crate::conversation::styled(&preview, false)),
            )
            .child(
                div()
                    .text_size(t.small())
                    .text_color(Palette::muted())
                    .child("Every word, icon and control in Turnout follows it. jev-code's terminal keeps its own."),
            )
    }
}

fn heading(text: &'static str) -> Div {
    div().font_weight(FontWeight::MEDIUM).child(text)
}

fn note(text: &'static str, t: Type) -> Div {
    div()
        .text_size(t.small())
        .text_color(Palette::text2())
        .child(text)
}

fn row(title: &'static str, body: &'static str, t: Type) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(t.len(2.0))
        .child(heading(title))
        .child(note(body, t))
}

fn shared(t: Type) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(t.len(18.0))
        .child(note(
            "Turnout is jev-code in a window. These are jev-code's own settings, so the terminal and this window always agree. Change them in either place.",
            t,
        ))
        .child(row("Sessions", "Every session started here or in the terminal shows in both, within two seconds.", t))
        .child(row("Mode and model pins", "The mode menu and the model menu under the message box set the same mode and pins as jev-code.", t))
        .child(row("Always allow", "A command you always allow here is allowed in the terminal too, for the same folder.", t))
}

fn shortcuts(t: Type) -> impl IntoElement {
    let enter = crate::ui::cmd_enter();
    let rows: [(&str, Vec<String>); 6] = [
        ("New session", vec![cmd().into(), "N".into()]),
        ("Send, or reply to a question", vec!["\u{21b5}".into()]),
        ("Allow once, or the next question", vec![enter.into()]),
        ("Stop the turn, or go back", vec!["Esc".into()]),
        (
            "Larger and smaller text",
            vec![cmd().into(), "=".into(), cmd().into(), "\u{2212}".into()],
        ),
        ("Settings", vec![cmd().into(), ",".into()]),
    ];
    let mut list = div().flex().flex_col();
    for (label, keys) in rows {
        let mut caps = div().flex().items_center().gap(t.len(4.0));
        for k in &keys {
            caps = caps.child(kbd(k, t));
        }
        list = list.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .py(t.len(10.0))
                .border_b_1()
                .border_color(Palette::line())
                .child(label)
                .child(caps),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(t.len(12.0))
        .child(note("Everything here also has a button. jev-code's slash commands are menus and buttons in this window.", t))
        .child(list)
}

/// jev-code's changelog, as built into this copy.
const CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

fn whats_new(t: Type) -> impl IntoElement {
    let releases = turnout_core::domain::changelog::releases(CHANGELOG, 8);
    let mut list = div().flex().flex_col();
    for (i, r) in releases.iter().enumerate() {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .gap(t.len(6.0))
                .py(t.len(16.0))
                .when(i > 0, |d| d.border_t_1().border_color(Palette::line()))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(t.len(10.0))
                        .child(
                            div()
                                .font_family(face::MONO)
                                .text_size(t.mono())
                                .child(r.version.clone()),
                        )
                        .when(i == 0, |d| {
                            d.child(
                                div()
                                    .text_size(t.small())
                                    .text_color(Palette::muted())
                                    .child("You're on this one"),
                            )
                        }),
                )
                .child(div().text_color(Palette::text2()).child(r.summary.clone())),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(t.len(4.0))
        .mt(-t.len(14.0))
        .child(note(
            "Read from jev-code's changelog, so there's nothing to keep up by hand.",
            t,
        ))
        .child(list)
}

fn about(t: Type) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(t.len(6.0))
        .child(heading("Turnout"))
        .child(note(
            "jev-code in a window: the same engine, sessions and settings as the terminal.",
            t,
        ))
        .child(
            div()
                .text_size(t.small())
                .text_color(Palette::muted())
                .child(format!("Version {}", env!("CARGO_PKG_VERSION"))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_saved_size_and_ignores_junk() {
        assert_eq!(parse(r#"{"text_size":"Large"}"#), Some(TextSize::Large));
        assert_eq!(parse("not json"), None);
        assert_eq!(parse(r#"{"text_size":"Huge"}"#), None);
    }
}
