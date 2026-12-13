//! Turnout's own settings (the text size), in a small JSON file beside jev-code's config, and
//! the Settings screen. Mode, models and always-allow rules are jev-code's and live there.

use std::path::PathBuf;

use gpui::{div, prelude::*, px, Context, FontWeight};

use crate::theme::{face, Palette, TextSize, Type};
use crate::ui::{Button, Kind};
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

/// The saved text size, else the default.
pub fn load() -> TextSize {
    file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| parse(&t)).unwrap_or_default()
}

/// Saves the text size. A failure only means it isn't remembered next time.
pub fn save(size: TextSize) {
    if let Some(f) = file() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, serde_json::json!({ "text_size": size.label() }).to_string());
    }
}

impl Workspace {
    pub(crate) fn settings_view(&self, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        let current = t.size;
        let mut sizes = div().flex().gap(t.len(6.0));
        for size in TextSize::ALL {
            let kind = if size == current { Kind::Primary } else { Kind::Secondary };
            sizes = sizes.child(
                Button::new(SharedId::size(size), size.label())
                    .kind(kind)
                    .render(t)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_text_size(size, cx))),
            );
        }
        div()
            .id("settings")
            .flex()
            .flex_col()
            .flex_1()
            .overflow_y_scroll()
            .px(t.len(32.0))
            .py(t.len(28.0))
            .gap(t.len(20.0))
            .child(div().font_family(face::SERIF).text_size(t.headline()).child("Settings"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(t.len(10.0))
                    .p(t.len(16.0))
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(Palette::line())
                    .bg(Palette::surface())
                    .child(div().font_weight(FontWeight::MEDIUM).child("Text size"))
                    .child(div().text_size(t.small()).text_color(Palette::text2()).child("Every word and icon in Turnout follows it."))
                    .child(sizes),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(t.len(6.0))
                    .p(t.len(16.0))
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(Palette::line())
                    .bg(Palette::surface())
                    .child(div().font_weight(FontWeight::MEDIUM).child("Shared with jev-code"))
                    .child(div().text_size(t.small()).text_color(Palette::text2()).child(
                        "Sessions, your mode, model pins and always-allow rules are jev-code's own, so the terminal and this window see the same ones.",
                    )),
            )
            .child(
                div()
                    .text_size(t.small())
                    .text_color(Palette::muted())
                    .child(format!("Turnout {}", env!("CARGO_PKG_VERSION"))),
            )
    }
}

struct SharedId;

impl SharedId {
    fn size(size: TextSize) -> gpui::ElementId {
        gpui::ElementId::Name(format!("text-size-{}", size.label()).into())
    }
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
