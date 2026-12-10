//! Buttons: h 32, pad 0 12, r 6, 13 px, with an optional key hint after the label.

use gpui::{div, prelude::*, px, Div, SharedString, Stateful};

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
