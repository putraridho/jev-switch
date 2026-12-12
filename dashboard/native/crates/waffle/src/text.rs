//! Text in the Waffle faces: mono, serif, key hints (as keycaps), tracked labels and line counts.

use gpui::{div, prelude::*, Div, Hsla, SharedString};
use crate::zoom::px;

use crate::keycap::{hint_caps, Caps, HINT};
use crate::theme::{face, Waffle};

/// Text in DM Mono at `size`.
pub fn mono(text: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    div().font_family(face::MONO).text_size(px(size)).text_color(color).child(text.into())
}

/// Text in Instrument Serif at `size` on `line` px.
pub fn serif(text: impl Into<SharedString>, size: f32, line: f32) -> Div {
    div()
        .font_family(face::SERIF)
        .text_size(px(size))
        .line_height(px(line))
        .child(text.into())
}

/// A key hint beside a label ("⌘J", "Ctrl J"): the keymap's own words as quiet DM Mono text,
/// not keys, so a button or a field keeps its width. Keys on their own (the palette, the
/// cheatsheet, Settings › Keyboard) stay keycaps.
pub fn key_hint(text: &str, caps: Caps) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .whitespace_nowrap()
        .font_family(face::MONO)
        .font_weight(gpui::FontWeight::NORMAL)
        .text_size(px(HINT_TEXT))
        .line_height(px(HINT_TEXT * 1.4))
        .text_color(caps.label())
        .child(SharedString::from(text.to_owned()))
}

/// The size of a key hint written as text: DM Mono 11, as the design's inline hints are.
pub const HINT_TEXT: f32 = 11.0;

/// A hint as keycaps at [`HINT`] size, where a hint has to look like keys.
pub fn key_hint_caps(text: &str, caps: Caps) -> Div {
    hint_caps(text, HINT, caps)
}

/// The space the design leaves between a button's label and its key hint, on top of the 8 px
/// gap: the label's text ends in a space (13 px DM Sans).
pub const HINT_SPACE: f32 = 3.2;

/// A key hint at the end of a button: [`key_hint`], set [`HINT_SPACE`] past the gap.
pub fn button_hint(text: &str, caps: Caps) -> Div {
    key_hint(text, caps).ml(px(HINT_SPACE))
}

/// An uppercase label with letter spacing (`tracking` px after each letter), which GPUI
/// text has no setting for, so each letter is its own box.
pub fn tracked(text: &str, size: f32, tracking: f32, color: Hsla) -> Div {
    div()
        .flex()
        .flex_none()
        .text_size(px(size))
        .text_color(color)
        .children(text.to_uppercase().chars().map(move |letter| {
            let glyph = if letter == ' ' { '\u{00a0}' } else { letter };
            div().mr(px(tracking)).child(SharedString::from(glyph.to_string()))
        }))
}

/// "+31 −2", added and removed lines 6 px apart, DM Mono 12.
pub fn line_counts(added: u32, removed: u32, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(6.0))
        .child(mono(format!("+{added}"), 12.0, t.added))
        .child(mono(format!("−{removed}"), 12.0, t.alert))
}
