//! Buttons: h 32, r 6, 13 px, with an optional icon before the label and an optional key
//! hint after it; and the bare icon button.

use gpui::{div, prelude::*, px, Div, FontWeight, SharedString, Stateful};

use crate::icon::Icon;
use crate::text::key_hint;
use crate::theme::Waffle;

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
    /// The Usage and Settings pages' outline button: a faint border, pad 0 16, medium weight.
    Outline,
    /// No border, no fill: ink text, medium weight ("Copy details").
    Text,
    /// A destructive action offered: an alert border and alert text ("Reset to defaults…").
    Danger,
    /// A destructive action confirmed: an alert fill, white text ("Reset limits & alerts").
    DangerFill,
}

/// A button: h 32, pad 0 12 (0 16 for [`Look::Outline`]), r 6, 13 px, with an optional key
/// hint after the label.
pub fn button(id: impl Into<SharedString>, label: &str, hint: Option<&str>, look: Look, t: &Waffle) -> Stateful<Div> {
    icon_label_button(id, None, label, hint, look, t)
}

/// A button with `icon` before the label ("Copy").
pub fn icon_label_button(
    id: impl Into<SharedString>,
    icon: Option<Icon>,
    label: &str,
    hint: Option<&str>,
    look: Look,
    t: &Waffle,
) -> Stateful<Div> {
    let (fill, border, text, hint_color) = match look {
        Look::Default => (Some(t.paper), t.rule, t.ink, t.faint),
        Look::Primary => (Some(t.ink), t.ink, t.paper, t.on_ink_muted),
        Look::CardPrimary => (Some(t.paper), t.paper, t.ink, t.faint),
        Look::CardDefault => (None, t.on_ink_muted, t.paper, t.on_ink_muted),
        Look::Outline => (None, t.faint, t.ink, t.faint),
        Look::Text => (None, gpui::transparent_black(), t.ink, t.faint),
        Look::Danger => (None, t.alert, t.alert, t.alert),
        Look::DangerFill => (Some(t.alert), t.alert, gpui::white(), gpui::white()),
    };
    let outline = matches!(look, Look::Outline | Look::Text);
    let medium = outline || matches!(look, Look::Danger | Look::DangerFill);
    let base = div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .h(px(32.0))
        .px(px(if outline { 16.0 } else { 12.0 }))
        .rounded(px(6.0))
        .border_1()
        .border_color(border)
        .text_size(px(13.0))
        .text_color(text)
        .whitespace_nowrap()
        .cursor_pointer()
        .when(medium, |b| b.font_weight(FontWeight::MEDIUM))
        .children(icon.map(|icon| icon.draw(16.0, text)))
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

/// A small button (h 28, pad 0 12), as the design's notices and failure cards use.
pub fn small_button(id: impl Into<SharedString>, label: &str, look: Look, t: &Waffle) -> Stateful<Div> {
    icon_label_button(id, None, label, None, look, t).h(px(28.0)).px(px(12.0))
}

/// An icon-only button: 28 × 28, r 6, no border; the icon in ink, muted until hovered.
pub fn icon_button(id: impl Into<SharedString>, icon: Icon, t: &Waffle) -> Stateful<Div> {
    let hover = t.chip;
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icon.draw(16.0, t.ink))
}

/// A choice in a row of pills (the history's range): h 28, pad 0 12, r 14, 13 px medium; the
/// current one ink with paper text, the others muted until hovered.
pub fn pill(id: impl Into<SharedString>, label: &str, current: bool, t: &Waffle) -> Stateful<Div> {
    let hover = t.ink;
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .h(px(28.0))
        .px(px(12.0))
        .rounded(px(14.0))
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .when(current, |p| p.bg(t.ink).text_color(t.paper))
        .when(!current, |p| p.text_color(t.muted).hover(move |style| style.text_color(hover)))
        .child(label.to_owned())
}

/// A small icon button with a faint border (the detail page's back): 28 × 28, r 6.
pub fn outline_icon_button(id: impl Into<SharedString>, icon: Icon, t: &Waffle) -> Stateful<Div> {
    let hover = t.hover;
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(t.faint)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icon.draw(16.0, t.ink))
}
