//! Buttons: h 32, r 6, 13 px, with an optional icon before the label and an optional key
//! hint after it; and the bare icon button.

use gpui::{div, prelude::*, Div, FontWeight, Hsla, SharedString, Stateful};
use crate::zoom::Borders;
use crate::zoom::px;

use crate::focus::{focusable, Ring, Tints};
use crate::icon::Icon;
use crate::text::button_hint;
use crate::keycap::Caps;
use crate::theme::{KeyTone, Waffle};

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
    let paint = Paint::of(look, t);
    let tints = Tints::of(t);
    let ink_fill = matches!(look, Look::Primary);
    let (hover_fill, pressed_fill) = match look {
        Look::Primary => (Some(tints.ink_hover), Some(tints.ink_pressed)),
        Look::Default | Look::Outline | Look::Text | Look::Danger => (Some(tints.hover), Some(tints.pressed)),
        Look::CardPrimary | Look::CardDefault | Look::DangerFill => (None, None),
    };
    // The outline button's border darkens to ink under the pointer (the Dashboard's buttons).
    let hover_border = match look {
        Look::Outline => Some(t.ink),
        _ if ink_fill => hover_fill,
        _ => None,
    };
    let pressed_border = if ink_fill { pressed_fill } else { None };
    let ring = match look {
        Look::CardPrimary | Look::CardDefault => Ring::on(t.ink, t.paper),
        _ => Ring::on_paper(t),
    };
    focusable(frame(id, icon, label, hint, look, paint), ring)
        .cursor_pointer()
        .hover(move |style| {
            let style = match hover_fill {
                Some(fill) => style.bg(fill),
                None => style,
            };
            match hover_border {
                Some(border) => style.border_color(border),
                None => style,
            }
        })
        .active(move |style| {
            let style = sinks(style);
            let style = match pressed_fill {
                Some(fill) => style.bg(fill),
                None => style,
            };
            match pressed_border {
                Some(border) => style.border_color(border),
                None => style,
            }
        })
}

/// A pressed button sinks 1 px while it is held (Motion › Press: GPUI draws no scale, so the
/// spec's 0.96 shows as the drop alone). The button is `relative`, so the drop moves nothing
/// around it.
fn sinks(style: gpui::StyleRefinement) -> gpui::StyleRefinement {
    style.top(px(1.0))
}

/// A button that can't be pressed now: faint text, and a quiet fill where the look has one
/// (the sheet's "Disabled" column). It takes no pointer or keyboard focus; the caller adds no
/// click.
pub fn disabled_button(id: impl Into<SharedString>, icon: Option<Icon>, label: &str, look: Look, t: &Waffle) -> Stateful<Div> {
    let filled = matches!(look, Look::Primary | Look::CardPrimary | Look::DangerFill);
    let paint = Paint {
        fill: filled.then_some(t.selected),
        border: match look {
            _ if filled => t.selected,
            Look::Text => gpui::transparent_black(),
            _ => t.rule,
        },
        text: t.faint,
        hint: Caps::on(t).tone(KeyTone::Dim),
    };
    frame(id, icon, label, None, look, paint)
}

/// A button's colours at rest.
#[derive(Clone, Copy)]
struct Paint {
    fill: Option<Hsla>,
    border: Hsla,
    text: Hsla,
    hint: Caps,
}

impl Paint {
    fn of(look: Look, t: &Waffle) -> Self {
        let (fill, border, text) = match look {
            Look::Default => (Some(t.paper), t.rule, t.ink),
            Look::Primary => (Some(t.ink), t.ink, t.paper),
            Look::CardPrimary => (Some(t.paper), t.paper, t.ink),
            Look::CardDefault => (None, t.on_ink_muted, t.paper),
            Look::Outline => (None, t.faint, t.ink),
            Look::Text => (None, gpui::transparent_black(), t.ink),
            Look::Danger => (None, t.alert, t.alert),
            Look::DangerFill => (Some(t.alert), t.alert, gpui::white()),
        };
        // A key sits on the button's own fill, else on what is under the button: the ink card
        // for the card's buttons, the page for the rest.
        let under = if look == Look::CardDefault { t.ink } else { t.paper };
        let hint = Caps::over(fill.unwrap_or(under));
        Self { fill, border, text, hint }
    }
}

/// The button's box and contents in `paint`, without its states.
fn frame(id: impl Into<SharedString>, icon: Option<Icon>, label: &str, hint: Option<&str>, look: Look, paint: Paint) -> Stateful<Div> {
    let outline = matches!(look, Look::Outline | Look::Text);
    let medium = outline || matches!(look, Look::Danger | Look::DangerFill);
    let base = div()
        .id(id.into())
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .h(px(32.0))
        .px(px(if outline { 16.0 } else { 12.0 }))
        .rounded(px(6.0))
        .border_w(1.0)
        .border_color(paint.border)
        .text_size(px(13.0))
        .text_color(paint.text)
        .whitespace_nowrap()
        .when(medium, |b| b.font_weight(FontWeight::MEDIUM))
        .children(icon.map(|icon| icon.draw(16.0, paint.text)))
        .child(label.to_owned());
    let base = match paint.fill {
        Some(fill) => base.bg(fill),
        None => base,
    };
    match hint {
        Some(hint) => base.child(button_hint(hint, paint.hint)),
        None => base,
    }
}

/// A small button (h 28, pad 0 12), as the design's notices and failure cards use.
pub fn small_button(id: impl Into<SharedString>, label: &str, look: Look, t: &Waffle) -> Stateful<Div> {
    icon_label_button(id, None, label, None, look, t).h(px(28.0)).px(px(12.0))
}

/// An icon-only button: 28 × 28, r 6, no border; the icon in ink, a chip fill under the
/// pointer and the pressed tint while held.
pub fn icon_button(id: impl Into<SharedString>, icon: Icon, t: &Waffle) -> Stateful<Div> {
    let hover = t.chip;
    let pressed = Tints::of(t).pressed;
    focusable(div().id(id.into()), Ring::on_paper(t))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .relative()
        .hover(move |style| style.bg(hover))
        .active(move |style| sinks(style).bg(pressed))
        .child(icon.draw(16.0, t.ink))
}

/// An icon button that can't be pressed now (Refresh while a refresh runs): the icon faint,
/// no fill under the pointer, not a tab stop.
pub fn disabled_icon_button(id: impl Into<SharedString>, icon: Icon, t: &Waffle) -> Stateful<Div> {
    div().id(id.into()).flex().flex_none().items_center().justify_center().size(px(28.0)).rounded(px(6.0)).child(icon.draw(16.0, t.faint))
}

/// A choice in a row of pills (the history's range): h 28, pad 0 12, r 14, 13 px medium; the
/// current one ink with paper text, the others muted until hovered.
pub fn pill(id: impl Into<SharedString>, label: &str, current: bool, t: &Waffle) -> Stateful<Div> {
    let hover = t.ink;
    let tints = Tints::of(t);
    focusable(div().id(id.into()), Ring::on_paper(t))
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
        .relative()
        .when(current, |p| p.bg(t.ink).text_color(t.paper).active(move |style| sinks(style).bg(tints.ink_pressed)))
        .when(!current, |p| {
            p.text_color(t.muted).hover(move |style| style.text_color(hover)).active(move |style| sinks(style).text_color(hover).bg(tints.pressed))
        })
        .child(label.to_owned())
}

/// A small icon button with a faint border (the detail page's back): 28 × 28, r 6.
pub fn outline_icon_button(id: impl Into<SharedString>, icon: Icon, t: &Waffle) -> Stateful<Div> {
    let hover = t.hover;
    let pressed = Tints::of(t).pressed;
    focusable(div().id(id.into()), Ring::on_paper(t))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(6.0))
        .border_w(1.0)
        .border_color(t.faint)
        .cursor_pointer()
        .relative()
        .hover(move |style| style.bg(hover))
        .active(move |style| sinks(style).bg(pressed))
        .child(icon.draw(16.0, t.ink))
}
