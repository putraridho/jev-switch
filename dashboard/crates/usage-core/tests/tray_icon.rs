//! The menu bar icon both shells show: a flat outline glyph of the mark, sized like the
//! system's own menu bar icons.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]

use jev_usage_core::tray_icon::{render, SIZE};

const N: usize = SIZE as usize;

fn alpha(buf: &[u8], x: usize, y: usize) -> u8 {
    buf[(y * N + x) * 4 + 3]
}

#[test]
fn render_is_deterministic_and_sized() {
    assert_eq!(render(SIZE), render(SIZE));
    assert_eq!(render(SIZE).len(), N * N * 4);
    assert_eq!(render(18).len(), 18 * 18 * 4);
}

#[test]
fn only_alpha_carries_the_shape() {
    // Every drawn pixel is white: a template image.
    assert!(render(SIZE).chunks(4).all(|p| p[3] == 0 || p[..3] == [255, 255, 255]));
}

#[test]
fn the_mark_fills_13_of_the_18_pt_slot_on_whole_pixels() {
    let buf = render(SIZE);
    // At 2x the mark spans pixels 5..31 (26 px = 13 pt); its edges are crisp.
    assert_eq!(alpha(&buf, 4, 18), 0, "left margin");
    assert_eq!(alpha(&buf, 5, 18), 255, "left edge");
    assert_eq!(alpha(&buf, 30, 18), 255, "right edge");
    assert_eq!(alpha(&buf, 31, 18), 0, "right margin");
    assert_eq!(alpha(&buf, 18, 4), 0, "top margin");
    assert_eq!(alpha(&buf, 18, 31), 0, "bottom margin");
}

#[test]
fn the_outline_keeps_the_marks_two_gaps() {
    let buf = render(SIZE);
    // Points on the diagonal x = y, inside the outline.
    assert_eq!(alpha(&buf, 7, 7), 255, "corner triangle");
    assert_eq!(alpha(&buf, 9, 9), 0, "first gap");
    assert_eq!(alpha(&buf, 13, 13), 255, "band");
    assert_eq!(alpha(&buf, 16, 16), 0, "second gap");
    assert_eq!(alpha(&buf, 24, 24), 255, "far half");
    // Above the first gap the outline runs unbroken: a glyph, not a filled square.
    assert_eq!(alpha(&buf, 11, 8), 0, "gap inside the outline");
    assert_eq!(alpha(&buf, 11, 6), 255, "outline above the gap");
}
