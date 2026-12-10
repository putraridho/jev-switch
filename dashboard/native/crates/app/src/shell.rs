//! The window's root view: the header, then the page on screen.

use flashboard_agents::application::monitor::Screen;
use flashboard_agents::interface::screen::{AgentsScreen, NextWaiting, ToggleBoard};
use flashboard_usage::interface::page::UsagePage;
use gpui::{div, prelude::*, px, Context, Entity, FocusHandle, Focusable, FontWeight, Window};
use waffle::fluid::{header_height, is_short, page_padding, Class};
use waffle::hit::{hit_area, Axis};
use waffle::button::outline_icon_button;
use waffle::icon::Icon;
use waffle::text::{key_hint, serif, tracked};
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

    /// The header at the window's class ("Header · compact / medium / wide"): the wordmark,
    /// what is waiting, the Usage page's legend and freshness, and the pages. On Usage it
    /// shares the content's edges; the full-width pages keep 24.
    fn header(&self, t: &Waffle, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        let class = Class::of(width);
        let monitor = &self.agents.read(cx).monitor;
        let waiting = monitor.counts().waiting;
        let active = self.section.active(monitor.screen() == Screen::Board);
        let usage_page = self.section == Section::Usage;
        let pad = if usage_page { page_padding(width) } else { 24.0 };
        // A compact provider page puts back and the provider's name where the wordmark was.
        let open_provider = (usage_page && class == Class::Compact).then(|| self.usage.read(cx).open_provider(cx)).flatten();
        let provider_page = open_provider.is_some();
        let lead = match open_provider {
            Some(p) => div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .min_w_0()
                .child(outline_icon_button("header-back", Icon::Back, t).on_click(cx.listener(|this, _, _, cx| {
                    this.usage.update(cx, |usage, cx| usage.close(cx));
                })))
                .child(serif(p.name, 24.0, 28.0).whitespace_nowrap())
                .children(p.plan.map(|plan| tracked(&plan, 11.0, 0.44, t.muted).font_weight(FontWeight::MEDIUM)))
                .into_any_element(),
            None => div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child("Flashboard").into_any_element(),
        };
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(header_height(class, is_short(height))))
            .px(px(pad))
            .border_b_1()
            .border_color(t.rule)
            .child(lead);
        // Under wide the count goes short ("◆ 2"); a compact provider page leaves it out.
        let waiting_line = (waiting > 0 && !provider_page).then(|| {
            div()
                .id("waiting")
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(t.decide)
                .whitespace_nowrap()
                .cursor_pointer()
                .child("◆")
                .child(if class < Class::Wide { waiting.to_string() } else { format!("{waiting} waiting for you") })
                .when(class >= Class::Wide, |line| line.child(key_hint("Ctrl J", t.faint)))
                .on_click(cx.listener(|this, _, window, cx| this.next_waiting(window, cx)))
        });
        if class == Class::Compact {
            // A segmented control on a chip; the freshness moves into the page.
            let tight = width < 360.0;
            let segments = Page::ALL.map(|page| {
                let on = page == active;
                let hover = t.ink;
                div()
                    .id(page.label())
                    .flex()
                    .items_center()
                    .h(px(28.0))
                    .px(px(if tight { 8.0 } else { 12.0 }))
                    .rounded(px(14.0))
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .when(on, |s| s.bg(t.ink).text_color(t.paper))
                    .when(!on, |s| s.text_color(t.muted).hover(move |style| style.text_color(hover)))
                    .child(page.label())
                    .on_click(cx.listener(move |this, _, window, cx| this.open(page, window, cx)))
            });
            return header
                .gap(px(12.0))
                .children(waiting_line)
                .child(div().ml_auto().flex().flex_none().p(px(2.0)).rounded(px(16.0)).bg(t.chip).children(segments));
        }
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
        let usage = self.usage.read(cx);
        let wide = class >= Class::Wide;
        header
            .gap(px(if wide { 24.0 } else { 12.0 }))
            .children(waiting_line)
            // The legend sits 32 from what comes before it.
            .when(usage_page, |header| header.child(if wide { usage.header_legend(t).ml(px(8.0)) } else { usage.header_mark(t) }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(if wide { 24.0 } else { 12.0 }))
                    .ml_auto()
                    .when(usage_page, |right| right.child(usage.header_freshness(t)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(if wide { 8.0 } else { 12.0 }))
                            .when(usage_page, |row| row.child(usage.header_refresh(t)))
                            // Each pill's hit area reaches half the gap, so the row of pills sets none.
                            .child(div().flex().mr(px(-PILL_GAP / 2.0)).children(pills)),
                    ),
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
        let header = self.header(&t, window, cx);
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
