//! Finding a page at each width: the left nav (wide and up), the page picker (medium), and
//! at compact the index with a summary per page and the back bar over a drilled-in page.

use gpui::{deferred, div, prelude::*, px, AnyElement, Context, Div, FontWeight, SharedString, Window};
use waffle::text::serif;
use waffle::theme::face;
use waffle::Waffle;

use super::parts::{glyph, saved, tone};
use super::screen::SettingsScreen;
use crate::domain::layout::{Layout, NAV_WIDTH};
use crate::domain::page::{Group, Page};
use crate::domain::search::Entry;
use crate::domain::status::Health;
use crate::domain::summary::summary;

impl SettingsScreen {
    /// What sits at the right of a page's nav item: a status mark or a count.
    fn meta(&self, page: Page, t: &Waffle) -> Option<AnyElement> {
        match page {
            Page::Providers => {
                let rows = self.provider_rows();
                let worst = rows.iter().filter(|r| r.shown).map(|r| r.health).find(|h| !matches!(h, Health::Ok | Health::None))?;
                Some(div().font_weight(FontWeight::BOLD).text_color(tone(worst.tone(), t)).child(worst.glyph()).into_any_element())
            }
            Page::Diagnostics => Some(div().font_family(face::MONO).child(self.system.version()).into_any_element()),
            _ => None,
        }
    }

    fn open_listener(&self, page: Page, cx: &mut Context<Self>) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static + use<> {
        let this = cx.entity().downgrade();
        move |_, _, cx| {
            this.update(cx, |screen, cx| screen.open(page, cx)).ok();
        }
    }

    /// The left nav: each group's heading, then its pages; the open one on paper.
    pub(super) fn nav(&self, hits: &[(Page, Vec<Entry>)], searching: bool, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let mut nav = div().flex().flex_col().flex_none().w(px(NAV_WIDTH)).gap(px(18.0)).child(self.search_box(32.0, true, window, t, cx));
        for group in Group::ALL {
            let mut block = div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(div().px(px(10.0)).pb(px(6.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(group.name()));
            for &page in group.pages() {
                let chosen = page == self.page && !searching;
                let meta = if searching { self.hit_chip(page, hits, t) } else { self.meta(page, t) };
                let dim = searching && meta.is_none();
                block = block.child(
                    div()
                        .id(SharedString::from(format!("nav-{page:?}")))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .h(px(34.0))
                        .px(px(10.0))
                        .rounded(px(7.0))
                        .text_size(px(14.0))
                        .cursor_pointer()
                        .when(chosen, |item| item.bg(t.paper).border_1().border_color(t.rule).font_weight(FontWeight::SEMIBOLD))
                        .when(!chosen, |item| item.border_1().border_color(gpui::transparent_black()).hover(|item| item.bg(t.hover)))
                        .when(dim, |item| item.text_color(t.faint).opacity(0.6))
                        .child(glyph(page.glyph(), 16.0, if chosen { t.ink } else { t.muted }, t))
                        .child(div().flex_1().min_w_0().truncate().child(page.title()))
                        .children(meta.map(|m| div().flex().gap(px(5.0)).text_size(px(12.0)).font_weight(FontWeight::NORMAL).text_color(t.muted).child(m)))
                        .on_click(self.open_listener(page, cx)),
                );
            }
            nav = nav.child(block);
        }
        nav
    }

    /// The page picker (medium): the open page's group and title; its menu lists them all.
    pub(super) fn picker(&self, l: &Layout, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let page = self.page;
        let open = self.picker_open;
        let trigger = div()
            .id("settings-picker")
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(36.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .bg(t.paper)
            .border_1()
            .border_color(if open { t.ink } else { t.rule })
            .text_size(px(14.0))
            .min_w_0()
            .cursor_pointer()
            .child(glyph(page.glyph(), 16.0, t.ink, t))
            .child(div().flex_none().text_color(t.muted).child(page.group().name()))
            .child(div().text_color(t.faint).child("/"))
            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(page.title()))
            .child(div().ml(px(4.0)).text_size(px(11.0)).text_color(t.muted).child(if open { "▴" } else { "▾" }))
            .on_click(cx.listener(|screen, _, _, cx| {
                screen.picker_open = !screen.picker_open;
                cx.notify();
            }));
        let menu = open.then(|| {
            let mut menu = div()
                .id("settings-picker-menu")
                .absolute()
                .top(px(42.0))
                .left_0()
                .w(px(300.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .p(px(8.0))
                .rounded(px(10.0))
                .bg(t.paper)
                .border_1()
                .border_color(t.rule)
                .shadow_lg()
                .occlude();
            for group in Group::ALL {
                let mut block = div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(div().px(px(8.0)).pt(px(2.0)).pb(px(4.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(group.name()));
                for &item in group.pages() {
                    let chosen = item == page;
                    block = block.child(
                        div()
                            .id(SharedString::from(format!("picker-{item:?}")))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .h(px(32.0))
                            .px(px(8.0))
                            .rounded(px(6.0))
                            .text_size(px(14.0))
                            .cursor_pointer()
                            .when(chosen, |row| row.bg(t.selected).font_weight(FontWeight::SEMIBOLD))
                            .when(!chosen, |row| row.hover(|row| row.bg(t.hover)))
                            .child(glyph(item.glyph(), 16.0, t.muted, t))
                            .child(div().flex_1().child(item.title()))
                            .children(self.meta(item, t).map(|m| div().text_size(px(12.0)).text_color(t.muted).child(m)))
                            .on_click(self.open_listener(item, cx)),
                    );
                }
                menu = menu.child(block);
            }
            deferred(menu).with_priority(5)
        });
        let search = div().flex_none().w(px(if l.width < 640.0 { 160.0 } else { 220.0 })).child(self.search_box(32.0, false, window, t, cx));
        div().relative().flex().items_center().gap(px(12.0)).pb(px(20.0)).child(trigger).child(div().flex_1()).child(search).children(menu)
    }

    /// The compact index: "Settings", then each group as a card of its pages with a summary.
    pub(super) fn index(&self, l: &Layout, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let settings = self.current();
        let rows = self.provider_rows();
        let version = self.system.version();
        let mut index = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(18.0))
            .child(div().flex().flex_col().gap(px(12.0)).pt(px(16.0)).child(serif("Settings", 32.0, 35.0)).child(self.search_box(40.0, false, window, t, cx)));
        let query = self.query(cx);
        if !query.is_empty() {
            let hits = self.hits(&query);
            return index.child(div().flex().flex_col().child(self.results_head(&query, &hits, l, t)).child(div().flex().flex_col().gap(px(16.0)).children(self.results(&query, &hits, l, t, cx))));
        }
        for group in Group::ALL {
            let mut card = div().flex().flex_col().bg(t.paper).border_1().border_color(t.rule).rounded(px(10.0)).overflow_hidden();
            for (i, &page) in group.pages().iter().enumerate() {
                let line = summary(page, &settings, &rows, &version).map(|s| {
                    div()
                        .flex()
                        .gap(px(4.0))
                        .min_w_0()
                        .text_size(px(12.0))
                        .text_color(t.muted)
                        .children(s.mark.map(|m| div().flex_none().font_weight(FontWeight::BOLD).text_color(tone(m.tone(), t)).child(m.glyph())))
                        .child(div().min_w_0().truncate().child(s.text))
                });
                card = card.child(
                    div()
                        .id(SharedString::from(format!("index-{page:?}")))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .min_h(px(58.0))
                        .py(px(8.0))
                        .px(px(14.0))
                        .cursor_pointer()
                        .hover(|row| row.bg(t.hover))
                        .when(i > 0, |row| row.border_t_1().border_color(t.rule))
                        .child(glyph(page.glyph(), 18.0, t.ink, t))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(div().text_size(px(15.0)).font_weight(FontWeight::MEDIUM).child(page.title()))
                                .children(line),
                        )
                        .child(div().text_size(px(18.0)).text_color(t.faint).child("›"))
                        .on_click(self.open_listener(page, cx)),
                );
            }
            index = index.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(div().px(px(4.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(group.name()))
                    .child(card),
            );
        }
        index
    }

    /// The compact bar over a drilled-in page: "‹ Settings", and "Saved" on the right.
    pub(super) fn back_bar(&self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(44.0))
            .mx(px(-l.pad))
            .px(px(l.pad))
            .bg(t.desk)
            .child(
                div()
                    .id("settings-back")
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .ml(px(-4.0))
                    .py(px(6.0))
                    .px(px(4.0))
                    .text_size(px(14.0))
                    .cursor_pointer()
                    .child(div().text_size(px(20.0)).text_color(t.muted).child("‹"))
                    .child("Settings")
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.drilled = false;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .when(self.just_saved(), |bar| bar.child(saved(t)))
    }
}
