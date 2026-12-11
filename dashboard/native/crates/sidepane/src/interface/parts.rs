//! Small pieces both tabs draw: a key hint, a glyph button, the server marks, a small-caps
//! heading.

use gpui::{div, prelude::*, App, Div, FontWeight, SharedString, Stateful};
use waffle::keytext::{hint, is_mac};
use waffle::text::tracked;
use waffle::theme::face;
use waffle::{px, Borders, Waffle};

/// A chord in DM Mono, faint: "⌘S" or "Ctrl S".
pub fn key(keys: &[&str], t: &Waffle, cx: &App) -> Div {
    div().flex_none().font_family(face::MONO).text_size(px(11.0)).text_color(t.faint).whitespace_nowrap().child(SharedString::from(hint(keys, cx)))
}

/// The keys of a chord with Alt, in the order each system writes them: ⌥⌘P, Ctrl Alt P.
pub fn alt_chord(letter: &'static str, cx: &App) -> [&'static str; 3] {
    if is_mac(cx) {
        ["Alt", "Mod", letter]
    } else {
        ["Mod", "Alt", letter]
    }
}

/// A 28 px glyph button (‹ › ↻ ⋯), faint when it can't be used.
pub fn glyph(id: impl Into<gpui::ElementId>, glyph: &'static str, enabled: bool, t: &Waffle) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(6.0))
        .text_size(px(15.0))
        .text_color(if enabled { t.ink } else { t.faint })
        .when(enabled, |g| g.cursor_pointer().hover(|s| s.bg(t.hover)))
        .child(glyph)
}

/// A dot: solid for running or edited, hollow for starting.
pub fn dot(solid: bool, size: f32, t: &Waffle) -> Div {
    let d = div().flex_none().size(px(size)).rounded_full();
    if solid {
        d.bg(t.ink)
    } else {
        d.border_w(1.5).border_color(t.ink)
    }
}

/// The ✗ of something that stopped or failed, in alert.
pub fn fail(size: f32, t: &Waffle) -> Div {
    div().flex_none().font_family(face::MARKS).text_size(px(size)).font_weight(FontWeight::BOLD).text_color(t.alert).child("✗")
}

/// A small-caps heading, faint.
pub fn caps(text: &str, t: &Waffle) -> Div {
    tracked(text, 11.0, 0.6, t.faint)
}

/// The 4 × 12 bar that stands for Claude's lines in the footer.
pub fn added_bar(t: &Waffle) -> Div {
    div().flex_none().w(px(4.0)).h(px(12.0)).bg(t.added).opacity(0.8)
}
