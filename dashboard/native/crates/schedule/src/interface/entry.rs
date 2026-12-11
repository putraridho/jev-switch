//! The Scheduled entry under the sessions heading ("S1" on the canvas): a clock, "Scheduled",
//! and on the right the most urgent of "◆ 1 waiting", "✗ 1 failed", "● running" or the number
//! of tasks. Lit while the page is on screen.

use gpui::{div, prelude::*, Context, Entity, EventEmitter, FontWeight, Window};
use waffle::focus::{focusable, Ring};
use waffle::icon::Icon;
use waffle::px;
use waffle::zoom::Borders;
use waffle::{Mode, Waffle};

use super::page::{tone_color, ScheduledPage};
use crate::domain::run::Tone;

/// Pressing the entry: open the page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OpenScheduled;

/// The entry, drawn from the page's tasks and runs.
pub struct ScheduledEntry {
    page: Entity<ScheduledPage>,
    mode: Option<Mode>,
}

impl EventEmitter<OpenScheduled> for ScheduledEntry {}

impl ScheduledEntry {
    /// The entry for `page`; it draws again whenever the page changes.
    pub fn new(page: Entity<ScheduledPage>, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        cx.observe(&page, |_, _, cx| cx.notify()).detach();
        Self { page, mode }
    }
}

impl Render for ScheduledEntry {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let page = self.page.read(cx);
        let lit = page.shown();
        let words = page.entry().words();
        focusable(div().id("scheduled-entry"), Ring::on_paper(&t))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .h(px(36.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .when(lit, |e| e.bg(t.chip).border_l_w(2.0).border_color(t.ink))
            .when(!lit, |e| e.hover(|e| e.bg(t.hover)))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenScheduled)))
            .child(Icon::Clock.draw(14.0, t.muted))
            .child(div().flex_1().text_size(px(14.0)).font_weight(FontWeight::MEDIUM).child("Scheduled"))
            .children(words.map(|(words, tone)| {
                div()
                    .flex_none()
                    .text_size(px(12.0))
                    .text_color(tone_color(tone, &t))
                    .when(tone == Tone::Waiting, |w| w.font_weight(FontWeight::SEMIBOLD))
                    .child(words)
            }))
    }
}
