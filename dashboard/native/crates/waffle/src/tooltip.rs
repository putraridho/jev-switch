//! A tooltip: a few words in a small inverse box near the pointer, for a mark or a choice
//! whose meaning its glyph or label does not say.

use gpui::{div, prelude::*, AnimationExt, AnyView, App, SharedString, Window};

use crate::motion::{Enter, TOOLTIP};
use crate::px;
use crate::theme::Waffle;

/// The tooltip's view: its words, drawn in the window's theme.
pub struct Tip {
    words: SharedString,
}

impl Render for Tip {
    fn render(&mut self, window: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(None, window);
        // The design's tip: pad 6 12, r 6, 12/16; it rises 3 px into place on spring-firm.
        div()
            .py(px(6.0))
            .px(px(12.0))
            .rounded(px(6.0))
            .bg(t.ink)
            .text_color(t.paper)
            .text_size(px(12.0))
            .line_height(px(16.0))
            .max_w(px(280.0))
            .child(self.words.clone())
            .with_animation("tip-enter", Enter::Row.animation(), |tip, p| tip.opacity(Enter::Row.opacity(p)).relative().top(px(3.0 * (1.0 - crate::motion::SPRING_FIRM.at(p)))))
    }
}

/// A tooltip of `words`, for an element's `.tooltip(…)`.
pub fn text(words: impl Into<SharedString>, _: &mut Window, cx: &mut App) -> AnyView {
    let words = words.into();
    cx.new(|_| Tip { words }).into()
}

/// An element that shows a tooltip after the design's 300 ms (GPUI waits 500 by default).
pub trait Tipped: StatefulInteractiveElement + Sized {
    /// `words` as this element's tooltip.
    fn tip(self, words: impl Into<SharedString>) -> Self {
        let words = words.into();
        self.tooltip(move |window, cx| text(words.clone(), window, cx)).tooltip_show_delay(TOOLTIP)
    }

    /// The tooltip `build` draws, after the design's 300 ms.
    fn tip_with(self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.tooltip(build).tooltip_show_delay(TOOLTIP)
    }
}

impl<E: StatefulInteractiveElement> Tipped for E {}
