//! The zoom: one process-wide factor (Settings › Appearance, Mod +, Mod −, Mod 0) every size the
//! app draws is multiplied by, like a browser's page zoom. GPUI 0.3 has no content scale, so
//! every size goes through [`px`] instead of `gpui::px`, and every layout class is decided on
//! [`viewport`], the window's size in zoomed ("CSS") pixels: 200 % on a 1440 px window lays out
//! as 720.

use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{Pixels, Size, Styled, Window};

/// The factor's bits (`1.0` until the app sets it); an atomic so every `px` call reads it cheaply.
static FACTOR: AtomicU32 = AtomicU32::new(0x3F80_0000);

/// The zoom factor now: 1.0 at 100 %.
pub fn zoom() -> f32 {
    f32::from_bits(FACTOR.load(Ordering::Relaxed))
}

/// Sets the zoom factor; anything not a positive finite number leaves it as it is. Windows must
/// be refreshed after (`App::refresh_windows`) to draw with it.
pub fn set_zoom(factor: f32) {
    if factor.is_finite() && factor > 0.0 {
        FACTOR.store(factor.to_bits(), Ordering::Relaxed);
    }
}

/// The factor for a saved zoom in percent (125 gives 1.25).
pub fn factor_of(percent: u16) -> f32 {
    f32::from(percent) / 100.0
}

/// `n` design pixels at the current zoom: the size every view uses in place of `gpui::px`.
pub fn px(n: f32) -> Pixels {
    gpui::px(n * zoom())
}

/// `n` design pixels of a hairline (a border or rule): zoomed like [`px`], never thinner than
/// one device pixel (or `n` itself when that is thinner, as at a hand-drawn half pixel).
pub fn hairline(n: f32) -> Pixels {
    gpui::px((n * zoom()).max(n.min(1.0)))
}

/// Borders that follow the zoom. GPUI's `border_1()` and friends are fixed device pixels; these
/// take design pixels and zoom them like [`hairline`].
pub trait Borders: Styled + Sized {
    /// A border of `n` design pixels on every side.
    fn border_w(mut self, n: f32) -> Self {
        let w = hairline(n).into();
        let widths = &mut self.style().border_widths;
        (widths.top, widths.right, widths.bottom, widths.left) = (Some(w), Some(w), Some(w), Some(w));
        self
    }
    /// A top border of `n` design pixels.
    fn border_t_w(mut self, n: f32) -> Self {
        self.style().border_widths.top = Some(hairline(n).into());
        self
    }
    /// A bottom border of `n` design pixels.
    fn border_b_w(mut self, n: f32) -> Self {
        self.style().border_widths.bottom = Some(hairline(n).into());
        self
    }
    /// A left border of `n` design pixels.
    fn border_l_w(mut self, n: f32) -> Self {
        self.style().border_widths.left = Some(hairline(n).into());
        self
    }
    /// A right border of `n` design pixels.
    fn border_r_w(mut self, n: f32) -> Self {
        self.style().border_widths.right = Some(hairline(n).into());
        self
    }
}

impl<T: Styled + Sized> Borders for T {}

/// A size in device pixels back to design pixels (what a layout class or a clamp compares).
pub fn unzoomed(device: f32) -> f32 {
    device / zoom()
}

/// The window's viewport in design pixels: its size divided by the zoom, like a browser's CSS
/// viewport, less the width the window's sidebar takes ([`set_sidebar`]). Every page decides
/// its layout class and fluid sizes on this, the room it is drawn in, never on
/// `Window::viewport_size`.
pub fn viewport(window: &Window) -> Size<Pixels> {
    let whole = window_viewport(window);
    let side = sidebar(window);
    Size { width: gpui::px((f32::from(whole.width) - side).max(0.0)), height: whole.height }
}

/// The whole window's viewport in design pixels, the sidebar included: what the window's own
/// chrome is laid out on.
pub fn window_viewport(window: &Window) -> Size<Pixels> {
    let size = window.viewport_size();
    let z = zoom();
    Size { width: gpui::px(f32::from(size.width) / z), height: gpui::px(f32::from(size.height) / z) }
}

thread_local! {
    /// The width each window's sidebar takes, in design pixels, by window.
    static SIDEBARS: std::cell::RefCell<std::collections::HashMap<gpui::WindowId, f32>> = std::cell::RefCell::default();
}

/// Says that `window`'s sidebar takes `width` design pixels at its left, so [`viewport`] gives
/// the pages the room beside it. The window's root sets this as it draws, before its pages.
pub fn set_sidebar(window: &Window, width: f32) {
    let id = window.window_handle().window_id();
    SIDEBARS.with(|map| {
        map.borrow_mut().insert(id, width.max(0.0));
    });
}

/// The width `window`'s sidebar takes, 0 for a window with none.
pub fn sidebar(window: &Window) -> f32 {
    let id = window.window_handle().window_id();
    SIDEBARS.with(|map| map.borrow().get(&id).copied().unwrap_or(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The factor is process-wide, so the tests that change it take turns.
    static TURN: Mutex<()> = Mutex::new(());

    fn with_zoom(factor: f32, check: impl FnOnce()) {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        set_zoom(factor);
        check();
        set_zoom(1.0);
    }

    #[test]
    fn at_100_percent_sizes_are_unchanged() {
        with_zoom(1.0, || {
            assert_eq!(px(13.5), gpui::px(13.5));
            assert_eq!(hairline(1.0), gpui::px(1.0));
            assert_eq!(hairline(0.5), gpui::px(0.5));
        });
    }

    #[test]
    fn sizes_follow_the_factor() {
        with_zoom(factor_of(150), || {
            assert_eq!(px(10.0), gpui::px(15.0));
            assert_eq!(unzoomed(300.0), 200.0);
        });
    }

    #[test]
    fn a_hairline_never_drops_under_a_device_pixel() {
        with_zoom(0.5, || {
            assert_eq!(hairline(1.0), gpui::px(1.0));
            assert_eq!(hairline(0.5), gpui::px(0.5));
        });
        with_zoom(2.0, || assert_eq!(hairline(1.0), gpui::px(2.0)));
    }

    #[test]
    fn nonsense_factors_are_ignored() {
        with_zoom(1.25, || {
            set_zoom(0.0);
            set_zoom(f32::NAN);
            assert_eq!(zoom(), 1.25);
        });
    }

    #[test]
    fn layout_classes_are_decided_on_the_unzoomed_width() {
        use crate::fluid::Class;
        with_zoom(2.0, || assert_eq!(Class::of(unzoomed(1440.0)), Class::Medium));
        with_zoom(1.0, || assert_eq!(Class::of(unzoomed(1440.0)), Class::WidePlus));
    }
}
