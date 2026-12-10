//! Interaction states (the "Interaction states" sheet): hover adds a 4% ink tint, press an 8%
//! tint, and keyboard focus is a 2 px ink ring outside a 2 px gap of the surface under the
//! piece (inset on rows, so a list's clip can't cut it). Every focusable Waffle piece takes its
//! ring from here, and the window's root takes Tab and ⇧ Tab from [`tab_navigation`], so a
//! change to how focus looks or moves is made once.
//!
//! The ring shows only for keyboard focus (GPUI's `focus_visible`, the CSS `:focus-visible`):
//! a click focuses the piece without drawing it. Space and Enter press the focused piece: GPUI
//! turns them into the same click the pointer makes.

use gpui::{prelude::*, BoxShadow, Hsla, KeyDownEvent};
use crate::zoom::px;

use crate::theme::{Mode, Waffle};

/// The ring's width.
pub const RING: f32 = 2.0;
/// The gap between a piece and its ring.
pub const GAP: f32 = 2.0;

/// The tints a piece takes while pointed at or pressed (the sheet's "tokens.css": hover,
/// pressed, ink-hover, ink-pressed). They sit beside the colour tokens because only the
/// interaction states use them.
#[derive(Clone, Copy, Debug)]
pub struct Tints {
    /// A hovered piece on paper: 4% ink.
    pub hover: Hsla,
    /// A pressed piece on paper: 8% ink.
    pub pressed: Hsla,
    /// A hovered ink fill (the primary button, a switch that is on).
    pub ink_hover: Hsla,
    /// A pressed ink fill.
    pub ink_pressed: Hsla,
}

impl Tints {
    /// The tints of `t`'s mode.
    pub fn of(t: &Waffle) -> Self {
        let c = |hex: u32| -> Hsla { gpui::rgb(hex).into() };
        match t.mode {
            Mode::Light => Self { hover: t.hover, pressed: c(0xe9e7e4), ink_hover: c(0x3f3f45), ink_pressed: c(0x121214) },
            Mode::Dark => Self { hover: t.hover, pressed: c(0x2c2c2e), ink_hover: c(0xd6d2ca), ink_pressed: c(0xffffff) },
        }
    }
}

/// Where a piece sits, which decides how its ring is drawn.
#[derive(Clone, Copy, Debug)]
pub enum Ring {
    /// Outside the piece, `GAP` px off it: the gap in `surface` (the colour under the piece),
    /// the ring in `ink`. A piece with no fill of its own shows `surface` inside too, so
    /// `surface` must be what is really behind it.
    Outside {
        /// The colour under the piece.
        surface: Hsla,
        /// The ring's colour.
        ink: Hsla,
    },
    /// Just inside the piece's edge: rows in a list, and pieces with no colour of their own
    /// on a mixed surface.
    Inside {
        /// The ring's colour.
        ink: Hsla,
    },
}

impl Ring {
    /// The usual ring: ink outside a paper gap.
    pub fn on_paper(t: &Waffle) -> Self {
        Self::Outside { surface: t.paper, ink: t.ink }
    }

    /// A ring for a piece on `surface` (a chip track, the ink card).
    pub fn on(surface: Hsla, ink: Hsla) -> Self {
        Self::Outside { surface, ink }
    }

    /// The ring just inside the edge, in ink.
    pub fn inside(t: &Waffle) -> Self {
        Self::Inside { ink: t.ink }
    }

    /// The ring as box shadows, the gap drawn over the ring's inner half.
    pub fn shadows(self) -> Vec<BoxShadow> {
        let zero = px(0.0);
        match self {
            Self::Outside { surface, ink } => vec![
                BoxShadow::new(zero, zero, ink).spread_radius(px(GAP + RING)),
                BoxShadow::new(zero, zero, surface).spread_radius(px(GAP)),
            ],
            Self::Inside { ink } => vec![BoxShadow::new(zero, zero, ink).spread_radius(px(RING)).inset()],
        }
    }
}

/// A 1 px line drawn outside a piece's edge, as the design's `box-shadow: 0 0 0 1px` does (a
/// selected row or segment): unlike a border it takes no room from the piece.
pub fn hairline(color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.0), px(0.0), color).spread_radius(px(1.0))
}

/// Makes `element` a tab stop that draws `ring` while it has keyboard focus. The element
/// needs an id (a `Stateful` element), as GPUI keeps the focus in the element's state.
pub fn focusable<E: InteractiveElement>(element: E, ring: Ring) -> E {
    element.tab_index(0).focus_visible(move |style| style.shadow(ring.shadows()))
}

/// `.focus_ring(ring)` in a builder chain, for any element with an id.
pub trait FocusRing: InteractiveElement + Sized {
    /// Makes the element a tab stop that draws `ring` while it has keyboard focus.
    fn focus_ring(self, ring: Ring) -> Self {
        focusable(self, ring)
    }
}

impl<E: InteractiveElement> FocusRing for E {}

/// The window root's Tab handling: Tab moves focus to the next tab stop, ⇧ Tab to the one
/// before, in the order they are drawn. A piece that uses Tab itself (a text field that
/// completes) stops the key before it reaches the root.
pub fn tab_navigation<E: InteractiveElement>(root: E) -> E {
    root.on_key_down(|event: &KeyDownEvent, window, cx| {
        let Some(forward) = tab_direction(event) else {
            return;
        };
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        cx.stop_propagation();
    })
}

/// `Some(true)` for Tab, `Some(false)` for ⇧ Tab, `None` for any other key (or Tab with
/// Ctrl, Alt or the command key, which belong to the system and to shortcuts).
pub fn tab_direction(event: &KeyDownEvent) -> Option<bool> {
    let keys = &event.keystroke;
    let m = keys.modifiers;
    (keys.key == "tab" && !m.control && !m.alt && !m.platform && !m.function).then_some(!m.shift)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Keystroke;

    fn down(text: &'static str) -> KeyDownEvent {
        KeyDownEvent { keystroke: Keystroke::parse(text).expect("a keystroke"), is_held: false, prefer_character_input: false }
    }

    #[test]
    fn tab_moves_forward_and_shift_tab_back() {
        assert_eq!(tab_direction(&down("tab")), Some(true));
        assert_eq!(tab_direction(&down("shift-tab")), Some(false));
    }

    #[test]
    fn other_keys_and_chorded_tab_are_left_alone() {
        assert_eq!(tab_direction(&down("a")), None);
        assert_eq!(tab_direction(&down("ctrl-tab")), None);
        assert_eq!(tab_direction(&down("alt-tab")), None);
    }

    #[test]
    fn the_outside_ring_draws_the_gap_over_the_ring() {
        let t = Waffle::new(Mode::Light);
        let shadows = Ring::on_paper(&t).shadows();
        assert_eq!(shadows.len(), 2);
        assert_eq!(shadows[0].spread_radius, px(GAP + RING));
        assert_eq!(shadows[0].color, t.ink);
        assert_eq!(shadows[1].spread_radius, px(GAP));
        assert_eq!(shadows[1].color, t.paper);
        assert!(shadows.iter().all(|s| !s.inset && s.blur_radius == px(0.0)));
    }

    #[test]
    fn the_inside_ring_is_one_inset_shadow() {
        let t = Waffle::new(Mode::Dark);
        let shadows = Ring::inside(&t).shadows();
        assert_eq!(shadows.len(), 1);
        assert!(shadows[0].inset);
        assert_eq!(shadows[0].color, t.ink);
    }

    #[test]
    fn tints_keep_the_hover_token() {
        for mode in [Mode::Light, Mode::Dark] {
            let t = Waffle::new(mode);
            assert_eq!(Tints::of(&t).hover, t.hover);
        }
    }
}
