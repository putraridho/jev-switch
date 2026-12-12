//! Finding a page at each width: the left nav (wide and up), the page picker (medium), and
//! at compact the index with a summary per page and the back bar over a drilled-in page.

use gpui::{deferred, div, prelude::*, AnyElement, Context, Div, FontWeight, SharedString, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::text::serif;
use waffle::theme::face;
use waffle::focus::FocusRing as _;
use waffle::Waffle;

use super::parts::{glyph, saved, scope_line, status_glyph, tone};
use super::screen::{SettingsEvent, SettingsScreen};
use crate::domain::layout::{Layout, NAV_WIDTH};
use crate::domain::page::{Group, Page};
use crate::domain::search::Entry;
use crate::domain::status::Health;
use crate::domain::summary::summary;

/// The nav's scope line is as tall as DM Mono's normal line at 12 px.
const SCOPE_LINE: f32 = 18.0;

impl SettingsScreen {
    /// What sits at the right of a page's nav item: a status mark or a count.
    fn meta(&self, page: Page, t: &Waffle) -> Option<AnyElement> {
        match page {
            Page::Providers => {
                let rows = self.provider_rows();
                let worst = rows.iter().filter(|r| r.shown).map(|r| r.health).find(|h| !matches!(h, Health::Ok | Health::None))?;
                Some(status_glyph(worst.glyph(), tone(worst.tone(), t)).into_any_element())
            }
            Page::Diagnostics => Some(div().font_family(face::MONO).child(self.system.version()).into_any_element()),
            Page::Mcp | Page::Skills | Page::Permissions => self.workspace_meta(page, t),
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
        let folder = self.system.folder();
        for group in Group::ALL {
            let scope = folder.as_deref().filter(|_| group.scoped()).map(|f| scope_line("nav-scope-change", f, true, t, cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::ChangeFolder))).line_height(px(SCOPE_LINE)));
            let mut block = div().flex().flex_col().gap(px(1.0)).child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .px(px(10.0))
                    .pb(px(6.0))
                    .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(group.name()))
                    .children(scope),
            );
            for &page in group.pages() {
                let chosen = page == self.page && !searching;
                let meta = if searching { self.hit_chip(page, hits, t) } else { self.meta(page, t) };
                let dim = searching && meta.is_none();
                block = block.child(
                    div()
                        .id(SharedString::from(format!("nav-{page:?}")))
                        .focus_ring(waffle::focus::Ring::inside(t))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .h(px(34.0))
                        .px(px(10.0))
                        .rounded(px(7.0))
                        .text_size(px(14.0))
                        .cursor_pointer()
                        .when(chosen, |item| item.bg(t.paper).shadow(vec![waffle::focus::hairline(t.rule)]).font_weight(FontWeight::SEMIBOLD))
                        .when(!chosen, |item| item.hover(|item| item.bg(t.hover)))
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
            .focus_ring(waffle::focus::Ring::inside(t))
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(36.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .bg(t.paper)
            .border_w(1.0)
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
            let folder = self.system.folder();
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
                .border_w(1.0)
                .border_color(t.rule)
                .shadow_lg()
                .occlude();
            for group in Group::ALL {
                let mut block = div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .px(px(8.0))
                            .pt(px(2.0))
                            .pb(px(4.0))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.muted)
                            .child(group.name())
                            .children(folder.as_deref().filter(|_| group.scoped()).map(|f| {
                                div().min_w_0().truncate().font_family(face::MONO).font_weight(FontWeight::NORMAL).child(SharedString::from(f.to_owned()))
                            })),
                    );
                for &item in group.pages() {
                    let chosen = item == page;
                    block = block.child(
                        div()
                            .id(SharedString::from(format!("picker-{item:?}")))
                            .focus_ring(waffle::focus::Ring::inside(t))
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
            deferred(waffle::motion::Arrive::arrive(menu, "settings-picker-enter", waffle::motion::Enter::Menu { from_above: true })).with_priority(5)
        });
        let search = div().flex_none().w(px(if l.width < 640.0 { 160.0 } else { 220.0 })).child(self.search_box(32.0, false, window, t, cx));
        div().relative().flex().items_center().gap(px(12.0)).pb(px(20.0)).child(trigger).child(div().flex_1()).child(search).children(menu)
    }

    /// The compact index: "Settings", then each group as a card of its pages with a summary.
    pub(super) fn index(&self, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let settings = self.current();
        let rows = self.provider_rows();
        let version = self.system.version();
        let folder = self.system.folder();
        let mut index = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(18.0))
            .child(div().flex().flex_col().gap(px(12.0)).pt(px(16.0)).child(serif("Settings", 32.0, 35.0)).child(self.search_box(40.0, false, window, t, cx)));
        for group in Group::ALL {
            let mut card = div().flex().flex_col().bg(t.paper).border_w(1.0).border_color(t.rule).rounded(px(10.0)).overflow_hidden();
            for (i, &page) in group.pages().iter().enumerate() {
                let line = summary(page, &settings, &rows, &version).or_else(|| self.workspace_summary(page)).map(|s| {
                    div()
                        .flex()
                        .gap(px(4.0))
                        .min_w_0()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .relative()
                        .top(px(1.5))
                        .text_color(t.muted)
                        .children(s.mark.map(|m| status_glyph(m.glyph(), tone(m.tone(), t))))
                        .child(div().min_w_0().truncate().child(s.text))
                });
                card = card.child(
                    div()
                        .id(SharedString::from(format!("index-{page:?}")))
                        .focus_ring(waffle::focus::Ring::inside(t))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .pt(px(8.0))
                        .pb(px(if i == 0 { 8.0 } else { 9.0 }))
                        .px(px(14.0))
                        .cursor_pointer()
                        .hover(|row| row.bg(t.hover))
                        .when(i > 0, |row| row.border_t_w(1.0).border_color(t.rule))
                        .child(glyph(page.glyph(), 18.0, t.ink, t))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(div().text_size(px(15.0)).line_height(px(22.5)).font_weight(FontWeight::MEDIUM).child(page.title()))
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
                    // The design's groups are 17 px apart under a header 18 px away.
                    .when(group != Group::ALL[0], |block| block.mt(px(-1.0)))
                    .gap(px(7.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.0))
                            .min_w_0()
                            .px(px(4.0))
                            .child(div().flex_none().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(group.name()))
                            .children(folder.as_deref().filter(|_| group.scoped()).map(|f| scope_line("index-scope-change", f, true, t, cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::ChangeFolder))))),
                    )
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
            .flex_none()
            .h(px(44.0))
            .px(px(l.pad))
            .bg(t.desk)
            .child(
                div()
                    .id("settings-back")
                    .focus_ring(waffle::focus::Ring::inside(t))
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
                    .on_click(cx.listener(|screen, _, window, cx| {
                        screen.clear_search(window, cx);
                        screen.drilled = false;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .when(self.just_saved(), |bar| bar.child(saved(t)))
    }
}
