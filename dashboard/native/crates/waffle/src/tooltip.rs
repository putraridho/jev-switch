//! A tooltip: a few words in a small inverse box near the pointer, for a mark or a choice
//! whose meaning its glyph or label does not say.

use gpui::{div, prelude::*, AnyView, App, SharedString, Window};

use crate::px;
use crate::theme::Waffle;

/// The tooltip's view: its words, drawn in the window's theme.
pub struct Tip {
    words: SharedString,
}

impl Render for Tip {
    fn render(&mut self, window: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(None, window);
        div()
            .py(px(4.0))
            .px(px(8.0))
            .rounded(px(5.0))
            .bg(t.ink)
            .text_color(t.paper)
            .text_size(px(12.0))
            .max_w(px(280.0))
            .child(self.words.clone())
    }
}

/// A tooltip of `words`, for an element's `.tooltip(…)`.
pub fn text(words: impl Into<SharedString>, _: &mut Window, cx: &mut App) -> AnyView {
    let words = words.into();
    cx.new(|_| Tip { words }).into()
}
