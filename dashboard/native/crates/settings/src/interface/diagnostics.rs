//! Diagnostics: the version, where each number comes from, and whether this system has a tray.

use gpui::{div, prelude::*, px, AnyElement, Context};
use waffle::button::{small_button, Look};
use waffle::theme::face;
use waffle::Waffle;

use super::parts::{panel, status, Head, Row};
use super::screen::SettingsScreen;
use crate::domain::layout::Layout;
use crate::domain::search::Entry;
use crate::domain::providers::{source, source_status};

impl SettingsScreen {
    pub(super) fn diagnostics_page(&mut self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
                div().child(self.entry_row(Entry::Version, "", l, t, cx).min_h(48.0).last(true).render(l, t)),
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
