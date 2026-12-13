//! The side panel: the app's mark, the pages, each provider's busiest number, and Settings at
//! the foot. It is open beside the page on a wide window, folds to a strip of icons, and on a
//! narrower window the strip opens it as a drawer over the page.

use flashboard_agents::application::monitor::Screen;
use flashboard_usage::domain::dashboard::PanelRow;
use gpui::{div, prelude::*, AnyElement, Context, Div, FontWeight, Hsla, SharedString, Window};
use waffle::icon::{app_mark, Icon};
use waffle::px;
use waffle::tooltip::Tipped;
use waffle::zoom::Borders;
use waffle::Waffle;

use crate::nav::{toggle_tip, waiting_count, Page, Shape, DRAWER, PANEL};
use crate::shell::Shell;

/// The height of the panel's top row, level with each page's bar.
const TOP: f32 = 52.0;
/// A page row's height.
const ROW: f32 = 28.0;
/// A provider row's height.
const PROVIDER_ROW: f32 = 26.0;

fn icon(page: Page) -> Icon {
    match page {
        Page::Usage => Icon::Usage,
        Page::Chat => Icon::Chat,
        Page::Agents => Icon::Agents,
        Page::Settings => Icon::Settings,
    }
}

impl Shell {
    /// Shows or hides the side panel: folds it to the strip on a wide window, opens or
    /// closes the drawer on a narrower one.
    pub(crate) fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let width = f32::from(waffle::zoom::window_viewport(window).width);
        self.sidebar.toggle(width);
        cx.notify();
    }

    /// The shape the side panel takes in this window.
    pub(crate) fn sidebar_shape(&self, window: &Window) -> Shape {
        self.sidebar.shape(f32::from(waffle::zoom::window_viewport(window).width))
    }

    /// The side panel at `shape`, and the drawer over the page while it is open.
    pub(crate) fn sidebar_view(&self, shape: Shape, t: &Waffle, cx: &mut Context<Self>) -> (AnyElement, Option<AnyElement>) {
        let active = self.page_on_screen(cx);
        let waiting = self.agents.read(cx).monitor.counts().waiting;
        let rows = self.usage.read(cx).panel_rows();
        let hot = rows.iter().any(|r| r.hot);
        let key = command::hint(cx, command::catalog::id::TOGGLE_SIDEBAR);
        let tip = toggle_tip(shape, key.as_deref());
        match shape {
            Shape::Open => (self.panel(PANEL, active, waiting, &rows, &tip, t, cx).into_any_element(), None),
            Shape::Strip => (self.strip(active, hot, &tip, t, cx).into_any_element(), None),
            Shape::Drawer => {
                let strip = self.strip(active, hot, &toggle_tip(Shape::Strip, key.as_deref()), t, cx).into_any_element();
                let scrim = div()
                    .id("sidebar-scrim")
                    .absolute()
                    .inset_0()
                    .bg(gpui::black().opacity(0.24))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sidebar.close_drawer();
                        cx.notify();
                    }));
                let drawer = div()
                    .absolute()
                    .inset_0()
                    .child(scrim)
                    .child(
                        self.panel(DRAWER, active, waiting, &rows, &tip, t, cx)
                            .absolute()
                            .top_0()
                            .left_0()
                            .bottom_0()
                            .shadow_lg(),
                    )
                    .into_any_element();
                (strip, Some(drawer))
            }
        }
    }

    fn page_on_screen(&self, cx: &gpui::App) -> Page {
        self.section.active(self.agents.read(cx).monitor.screen() == Screen::Board)
    }

    /// Opens `page` from the side panel, closing the drawer it was opened from.
    fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.close_drawer();
        self.open(page, window, cx);
    }

    /// The toggle: the panel glyph, its tooltip saying what it does and its key.
    fn toggle_button(&self, tip: &str, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let hover = t.chip;
        div()
            .id("sidebar-toggle")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(Icon::Panel.draw(16.0, t.muted))
            .tip(SharedString::from(tip.to_owned()))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_sidebar(window, cx)))
    }

    /// The open panel, `width` wide.
    #[allow(clippy::too_many_arguments)]
    fn panel(&self, width: f32, active: Page, waiting: usize, rows: &[PanelRow], tip: &str, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let top = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .h(px(TOP))
            .pl(px(16.0))
            .pr(px(12.0))
            .child(app_mark(16.0))
            .child(div().flex_1().min_w_0().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("Flashboard"))
            .child(self.toggle_button(tip, t, cx));
        let pages = Page::MAIN.map(|page| {
            let count = (page == Page::Agents).then(|| waiting_count(waiting)).flatten();
            self.page_row(page, active, count, t, cx)
        });
        let providers = (!rows.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .px(px(8.0))
                .child(
                    div()
                        .pt(px(20.0))
                        .pb(px(4.0))
                        .px(px(8.0))
                        .text_size(px(11.0))
                        .line_height(px(16.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.faint)
                        .child("Providers"),
                )
                .children(rows.iter().enumerate().map(|(index, row)| self.provider_row(index, row, t, cx)))
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(width))
            .h_full()
            .bg(t.desk)
            .border_r_w(1.0)
            .border_color(t.rule)
            .child(top)
            .child(div().flex().flex_col().gap(px(2.0)).px(px(8.0)).children(pages))
            .children(providers)
            .child(div().flex_1())
            .child(div().px(px(8.0)).pb(px(12.0)).child(self.page_row(Page::Settings, active, None, t, cx)))
    }

    /// A page's row: its icon and name, lit while it is on screen.
    fn page_row(&self, page: Page, active: Page, count: Option<String>, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let on = page == active;
        let (fg, hover) = (if on { t.ink } else { t.muted }, t.chip);
        div()
            .id(SharedString::from(format!("side-{}", page.label())))
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(ROW))
            .px(px(8.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .text_size(px(13.0))
            .line_height(px(20.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .when(on, |row| row.bg(t.chip))
            .when(!on, |row| row.hover(move |style| style.bg(hover)))
            .child(icon(page).draw(14.0, fg))
            .child(div().flex_1().min_w_0().child(page.label()))
            .children(count.map(|n| div().text_size(px(12.0)).text_color(t.decide).child(n)))
            .on_click(cx.listener(move |this, _, window, cx| this.go(page, window, cx)))
    }

    /// A provider's row: a dot, its name and its busiest number; it opens its Usage page.
    fn provider_row(&self, index: usize, row: &PanelRow, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let hover = t.chip;
        let dot_color: Hsla = if row.hot { t.crit } else { t.faint };
        let dot = div().size(px(6.0)).flex_none().rounded_full().when(row.off, |d| d.border_w(1.0).border_color(t.faint)).when(!row.off, |d| d.bg(dot_color));
        let key = row.key;
        div()
            .id(gpui::ElementId::NamedInteger("side-provider".into(), index as u64))
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(PROVIDER_ROW))
            .px(px(8.0))
            .rounded(px(6.0))
            .when(key.is_some(), |r| r.cursor_pointer().hover(move |style| style.bg(hover)))
            .child(dot)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(if row.off { t.faint } else { t.ink })
                    .child(row.name),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(if row.hot { t.alert } else { t.faint })
                    .child(row.value.clone()),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(key) = key {
                    this.go(Page::Usage, window, cx);
                    this.usage.update(cx, |usage, cx| usage.open(key, window, cx));
                }
            }))
    }

    /// The folded strip: the mark, the pages as icons (a red dot on Usage while a provider is
    /// past its warn mark), Settings and the toggle at the foot.
    fn strip(&self, active: Page, hot: bool, tip: &str, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let button = |page: Page, dot: bool, cx: &mut Context<Self>| {
            let on = page == active;
            let (fg, hover) = (if on { t.ink } else { t.muted }, t.chip);
            div()
                .id(SharedString::from(format!("strip-{}", page.label())))
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .w(px(36.0))
                .h(px(32.0))
                .rounded(px(6.0))
                .cursor_pointer()
                .when(on, |b| b.bg(t.chip))
                .when(!on, |b| b.hover(move |style| style.bg(hover)))
                .child(icon(page).draw(16.0, fg))
                .when(dot, |b| b.child(div().absolute().top(px(6.0)).right(px(8.0)).size(px(6.0)).rounded_full().bg(t.crit)))
                .tip(page.label())
                .on_click(cx.listener(move |this, _, window, cx| this.go(page, window, cx)))
        };
        let pages: Vec<_> = Page::MAIN.into_iter().map(|page| button(page, page == Page::Usage && hot, cx)).collect();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .w(px(Shape::Strip.width()))
            .h_full()
            .bg(t.desk)
            .border_r_w(1.0)
            .border_color(t.rule)
            .child(div().flex().flex_none().items_center().justify_center().h(px(TOP)).child(app_mark(16.0)))
            .child(div().flex().flex_col().items_center().gap(px(4.0)).children(pages))
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .pb(px(12.0))
                    .child(button(Page::Settings, false, cx))
                    .child(self.toggle_button(tip, t, cx)),
            )
    }
}
