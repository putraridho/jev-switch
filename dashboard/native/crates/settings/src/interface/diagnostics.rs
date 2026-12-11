//! Diagnostics: the version, where each number comes from, and whether this system has a tray.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight};
use waffle::px;
use waffle::button::{button, small_button, Look};
use waffle::theme::face;
use waffle::Waffle;

use super::parts::{glyph, panel, status, Head, Row};
use super::screen::SettingsScreen;
use crate::domain::layout::Layout;
use crate::domain::page::Page;
use crate::domain::search::Entry;
use crate::domain::providers::{source, source_status};

/// The title when the app's status can't be read.
const LOST_TITLE: &str = "Diagnostics aren't available right now";
/// What that means and what to do.
const LOST_HELP: &str = "Flashboard couldn't read its own status. Your settings and usage are unaffected. Try again; if it keeps failing, restart Flashboard from the tray.";

impl SettingsScreen {
    /// The page when the app's status can't be read: what happened, that nothing else is
    /// affected, and Retry (listens to the service again and asks for fresh numbers).
    fn diagnostics_lost(&self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let retry = button("diagnostics-retry", "↻ Retry", None, Look::Outline, t).on_click(cx.listener(|screen, _, _, cx| {
            screen.actions.refresh_all();
            Self::watch(screen.feed.changed(), cx);
        }));
        let body = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(10.0))
            .py(px(36.0))
            .max_w(px(420.0))
            .child(glyph(Page::Diagnostics.glyph(), 28.0, t.alert, t))
            .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(LOST_TITLE))
            .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(LOST_HELP))
            .child(retry);
        panel(Head::default(), body, l, t).into_any_element()
    }

    pub(super) fn diagnostics_page(&mut self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.status_lost {
            return vec![self.diagnostics_lost(l, t, cx)];
        }
        let rows = self.provider_rows();
        let (clock, _) = self.clock();
        let last = rows.len().saturating_sub(1);
        let width = if l.compact() { 150.0 } else { 280.0 };
        let sources = div().flex().flex_col().children(rows.iter().enumerate().map(|(i, row)| {
            Row::new(row.name)
                .help(div().font_family(face::MONO).text_size(px(12.0)).child(source(row.key)))
                .control(div().flex().justify_end().max_w(px(width)).child(status(row.health, source_status(row, &clock), t)))
                .min_h(52.0)
                .last(i == last)
                .render(l, t)
        }));
        let actions = std::rc::Rc::clone(&self.actions);
        let refresh = small_button("sources-refresh", "↻ Refresh", Look::Outline, t).on_click(move |_, _, _| actions.refresh_all());
        vec![
            panel(
                Head::titled("Flashboard"),
                div()
                    .child(self.entry_row(Entry::Version, "", l, t, cx).min_h(48.0).render(l, t))
                    .child(self.entry_row(Entry::Updates, "", l, t, cx).render(l, t))
                    .child(self.entry_row(Entry::AutoUpdate, "", l, t, cx).render(l, t))
                    .child(self.entry_row(Entry::History, "", l, t, cx).last(true).render(l, t)),
                l,
                t,
            )
            .into_any_element(),
            panel(Head::titled("Sources").purpose("Where each number comes from, and when it was last read.").right(refresh), sources, l, t).into_any_element(),
            panel(
                Head::titled("This system"),
                div().child(self.entry_row(Entry::Tray, "", l, t, cx).last(true).render(l, t)),
                l,
                t,
            )
            .into_any_element(),
        ]
    }
}
