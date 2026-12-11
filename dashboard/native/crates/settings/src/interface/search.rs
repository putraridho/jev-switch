//! Search: the field (in the nav, beside the picker, atop the compact index), and the results
//! page that shows each matching row live, grouped by page.

use waffle::focus::FocusRing as _;
use gpui::{div, prelude::*, AnyElement, Context, Div, Entity, Focusable, FontWeight, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, small_button, Look};
use waffle::field::{FieldEvent, TextField};
use waffle::tag::chip;
use waffle::text::serif;
use waffle::Waffle;

use super::parts::{glyph, panel, Head};
use super::screen::SettingsScreen;
use crate::domain::layout::Layout;
use crate::domain::page::Page;
use crate::domain::search::{self, Entry, NOTHING_HELP};

/// The search field and what it asked for.
pub struct Search {
    /// The field.
    pub field: Entity<TextField>,
    /// Escape in an empty field: hand the keyboard back to the screen.
    pub(super) leave: bool,
}

impl Search {
    /// An empty search; the screen hears the field's events.
    pub fn new(cx: &mut Context<SettingsScreen>) -> Self {
        let field = cx.new(|cx| TextField::new("Search settings", None, cx));
        cx.subscribe(&field, |screen, _, event, cx| {
            match event {
                FieldEvent::Changed | FieldEvent::Submit => {}
                FieldEvent::Escape => screen.search.leave = true,
            }
            cx.notify();
        })
        .detach();
        Self { field, leave: false }
    }
}

impl SettingsScreen {
    /// What is typed, trimmed.
    pub(super) fn query(&self, cx: &gpui::App) -> String {
        self.search.field.read(cx).text().trim().to_owned()
    }

    /// The matches, grouped by page; empty while nothing is typed.
    pub(super) fn hits(&self, query: &str) -> Vec<(Page, Vec<Entry>)> {
        if query.is_empty() {
            return Vec::new();
        }
        let settings = self.current();
        search::results(query, self.facts(&settings))
    }

    /// Ctrl F: into the field (at compact, from the index).
    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drilled = false;
        self.picker_open = false;
        window.focus(&self.search.field.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.field.update(cx, |field, cx| field.set_text("", window, cx));
    }

    /// The field in its box, `height` tall; `hint` shows "Ctrl F" while it is empty.
    pub(super) fn search_box(&self, height: f32, hint: bool, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let field = self.search.field.clone();
        let focused = field.focus_handle(cx).is_focused(window);
        let empty = field.read(cx).text().is_empty();
        field.update(cx, |f, _| f.set_mode(Some(t.mode)));
        let suffix = if !empty {
            Some(
                div()
                    .id("search-clear")
                    .focus_ring(waffle::focus::Ring::inside(t))
                    .px(px(2.0))
                    .text_size(px(12.0))
                    .text_color(t.muted)
                    .cursor_pointer()
                    .child("✕")
                    .on_click(cx.listener(|screen, _, window, cx| screen.clear_search(window, cx)))
                    .into_any_element(),
            )
        } else if hint {
            Some(div().text_size(px(12.0)).text_color(t.muted).child(command::hint(cx, command::catalog::id::SEARCH_SETTINGS).unwrap_or_default()).into_any_element())
        } else {
            None
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(height))
            .px(px(10.0))
            .rounded(px(6.0))
            .bg(t.paper)
            .border_w(1.0)
            .border_color(if focused || !empty { t.ink } else { t.faint })
            .when(focused, |b| b.border_w(2.0).px(px(9.0)))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .child(div().text_size(px(12.0)).text_color(t.faint).child("⌕"))
            .child(field)
            .children(suffix)
    }

    /// The results page's head: "3 settings match “tray”" and where they are.
    pub(super) fn results_head(&self, query: &str, hits: &[(Page, Vec<Entry>)], l: &Layout, t: &Waffle) -> Div {
        let count = hits.iter().map(|(_, list)| list.len()).sum();
        let size = if l.compact() { 28.0 } else { 34.0 };
        div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap(px(10.0))
            .pb(px(16.0))
            .child(serif(search::title(count, query), size, (size * 1.1).round()))
            .when(count > 0, |h| h.child(div().text_size(px(13.0)).text_color(t.muted).child(search::where_line(hits.len()))))
    }

    /// The results: a panel per page with its matching rows, live; or why nothing matched.
    pub(super) fn results(&self, query: &str, hits: &[(Page, Vec<Entry>)], l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if hits.is_empty() {
            let clear = button("search-clear-all", "Clear search", None, Look::Outline, t).on_click(cx.listener(|screen, _, window, cx| screen.clear_search(window, cx)));
            let body = div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(10.0))
                .py(px(40.0))
                .max_w(px(440.0))
                .child(serif(search::nothing(query), 30.0, 33.0))
                .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(NOTHING_HELP))
                .child(clear);
            return vec![panel(Head::default(), body, l, t).into_any_element()];
        }
        hits.iter()
            .map(|(page, entries)| {
                let page = *page;
                let open = small_button(gpui::SharedString::from(format!("search-open-{page:?}")), "Open ›", Look::Text, t).on_click(cx.listener(move |screen, _, window, cx| {
                    screen.clear_search(window, cx);
                    screen.open(page, cx);
                }));
                let last = entries.len().saturating_sub(1);
                let rows = div()
                    .flex()
                    .flex_col()
                    .mt(px(10.0))
                    .border_t_w(1.0)
                    .border_color(t.rule)
                    .children(entries.iter().enumerate().map(|(i, entry)| self.entry_row(*entry, query, l, t, cx).last(i == last).render(l, t)));
                let head = Head::titled(page.title()).mark(glyph(page.glyph(), 16.0, t.ink, t)).right(open);
                panel(head, rows, l, t).into_any_element()
            })
            .collect()
    }

    /// The nav item's right side while searching: how many rows match there.
    pub(super) fn hit_chip(&self, page: Page, hits: &[(Page, Vec<Entry>)], t: &Waffle) -> Option<AnyElement> {
        hits.iter().find(|(p, _)| *p == page).map(|(_, list)| chip(list.len().to_string(), t.muted, t).font_weight(FontWeight::NORMAL).into_any_element())
    }
}
