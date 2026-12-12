//! The working and checking dots: a short row of dots fading out to the right, the fade
//! running through them every [`crate::motion::PULSE`] (`c2-pulse`, the checking pulse). Under
//! reduced motion the row holds still at rest.

use gpui::{div, prelude::*, AnimationExt, Div, Hsla};

use crate::motion::{pulse, wave};
use crate::px;

/// Dots of `size` px, `gap` apart, in `color` at the opacities `rest` (left to right), pulsing.
pub fn pulsing(rest: &'static [f32], size: f32, gap: f32, color: Hsla) -> Div {
    div().flex().flex_none().items_center().gap(px(gap)).children((0..rest.len()).map(move |i| {
        div().size(px(size)).rounded(px(size / 2.0 + 0.5)).bg(color.opacity(rest[i])).with_animation(("pulsing-dot", i), pulse(), move |dot, p| dot.bg(color.opacity(wave(rest, i, p))))
    }))
}
