//! The window's root view: the header, then the page on screen.

use flashboard_agents::application::monitor::Screen;
use flashboard_agents::interface::screen::{AgentsScreen, NextWaiting, ToggleBoard};
use flashboard_usage::interface::page::UsagePage;
use gpui::{div, prelude::*, px, Context, Entity, FocusHandle, Focusable, FontWeight, Window};
use waffle::hit::{hit_area, Axis};
use waffle::text::{key_hint, serif};
use waffle::{root_font, Mode, Waffle};

use crate::nav::{Page, Section};

/// The gap between the nav pills.
const PILL_GAP: f32 = 4.0;

/// The root view.
pub struct Shell {
    section: Section,
    agents: Entity<AgentsScreen>,
    usage: Entity<UsagePage>,
    mode: Option<Mode>,
    focus: FocusHandle,
}

impl Shell {
    /// A shell showing `section`, around the agents monitor and the Usage page.
    pub fn new(
        section: Section,
        agents: Entity<AgentsScreen>,
        usage: Entity<UsagePage>,
        mode: Option<Mode>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self { section, agents, usage, mode, focus: cx.focus_handle() }
    }

    /// Shows `page` and moves the keyboard focus into it.
    pub fn open(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.section = Section::of(page);
        if self.section == Section::Monitor {
            let screen = if page == Page::Agents { Screen::Board } else { Screen::Chat };
            self.agents.update(cx, |agents, _| agents.monitor.show(screen));
            window.focus(&self.agents.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn next_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(Page::Chat, window, cx);
        self.agents.update(cx, |agents, cx| {
            agents.next_waiting();
            cx.notify();
        });
    }

    fn header(&self, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let monitor = &self.agents.read(cx).monitor;
        let waiting = monitor.counts().waiting;
        let active = self.section.active(monitor.screen() == Screen::Board);
        let usage_page = self.section == Section::Usage;
        let pills = Page::ALL.map(|page| {
            let pill = div().py(px(6.0)).px(px(13.0)).rounded_full().child(page.label());
            let pill = if page == active {
                pill.bg(t.ink).text_color(t.paper)
            } else {
                let hover = t.ink;
                pill.text_color(t.muted).group_hover("pill", move |style| style.text_color(hover))
            };
            hit_area(page.label(), "pill", PILL_GAP, Axis::Horizontal)
                .child(pill)
                .on_click(cx.listener(move |this, _, window, cx| this.open(page, window, cx)))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(24.0))
            .h(px(48.0))
            .px(px(24.0))
            .border_b_1()
            .border_color(t.rule)
            .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child("Flashboard"))
            .when(waiting > 0, |header| {
                header.child(
                    div()
                        .id("waiting")
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(13.0))
                        .text_color(t.decide)
                        .cursor_pointer()
                        .child("◆")
                        .child(format!("{waiting} waiting for you"))
                        .child(key_hint("Ctrl J", t.faint))
                        .on_click(cx.listener(|this, _, window, cx| this.next_waiting(window, cx))),
                )
            })
            .when(usage_page, |header| header.child(self.usage.read(cx).header_legend(t).ml(px(8.0))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .ml_auto()
                    .when(usage_page, |right| right.child(self.usage.read(cx).header_status(t)))
                    // Each pill's hit area reaches half the gap, so the row of pills sets none.
                    .child(div().flex().mr(px(-PILL_GAP / 2.0)).children(pills)),
            )
    }
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A page that has not moved to the native app yet.
fn not_here_yet(page: Page, t: &Waffle) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(px(8.0))
        .pt(px(24.0))
        .px(px(32.0))
        .child(serif(page.label(), 44.0, 48.0))
        .child(div().text_color(t.muted).child("This page is still in the web app."))
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let header = self.header(&t, cx);
        let body = match self.section {
            Section::Monitor => self.agents.clone().into_any_element(),
            Section::Usage => self.usage.clone().into_any_element(),
            Section::Settings => not_here_yet(Page::Settings, &t).into_any_element(),
        };
        div()
            .key_context("Flashboard")
            .track_focus(&self.focus)
            // `Ctrl J` and `Ctrl ⇧ A` from a page the monitor is not on.
            .on_action(cx.listener(|this, _: &NextWaiting, window, cx| this.next_waiting(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleBoard, window, cx| this.open(Page::Agents, window, cx)))
            .flex()
            .flex_col()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .font(root_font())
            .text_size(px(14.0))
            .line_height(px(20.0))
            .child(header)
            .child(body)
    }
}
