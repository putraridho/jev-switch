//! The tray window ("Tray window · 360×480"): what a click on the tray icon opens. The
//! header (the wordmark and the pages, Usage chosen), how fresh the numbers are with a
//! refresh, each plan's windows as small waffles with big numbers, and the other providers'
//! figures. A page or a provider opens the main window there; Escape, or clicking elsewhere,
//! closes it.

use std::rc::Rc;
use std::time::Duration;

use flashboard_usage::domain::copy::Clock;
use flashboard_usage::domain::waffle::{Cell, Waffle as Meter, SIDE};
use flashboard_usage::interface::page::UsagePage;
use flashboard_usage::interface::status::{self, Freshness};
use gpui::{
    canvas, div, point, prelude::*, px, AnyElement, App, Bounds, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Hsla, PathBuilder,
    Pixels, SharedString, Window,
};
use jev_usage_core::ipc::{ProviderKey, Route};
use waffle::text::{mono, serif};
use waffle::{root_font, Mode, Waffle};

use super::glance::{glance, Gauge, Glance, Line, Plan};
use super::TrayPorts;

/// The tray window's size.
pub const SIZE: (f32, f32) = (360.0, 480.0);

/// The waffle's side: 10 dots at a 5.6 px pitch.
const WAFFLE: f32 = 56.0;
/// A used dot's radius, and a free dot's ring (its middle and its width).
const DOT: f32 = 2.2;
const RING: (f32, f32) = (1.8, 0.7);
/// The 12 px lines (DM Sans at its normal line height, 1.5).
const SMALL_LINE: f32 = 18.0;
/// How often "Updated 1 min ago" is brought up to date.
const TICK: Duration = Duration::from_secs(30);

/// The pages the header offers, and where each goes.
const PAGES: [(&str, Route); 3] = [("Usage", Route::Overview), ("Chat", Route::Chat), ("Settings", Route::Settings)];

/// Opens the main window at a route (and closes the tray window).
pub type Open = Rc<dyn Fn(Route, &mut Window, &mut App)>;

/// The tray window's view.
pub struct TrayWindow {
    ports: Rc<TrayPorts>,
    usage: Entity<UsagePage>,
    mode: Option<Mode>,
    open: Open,
    shown: Option<Glance>,
    focus: FocusHandle,
}

impl TrayWindow {
    /// A tray window over `ports`, with Usage's freshness from `usage`; `open` goes to the main
    /// window.
    pub fn new(ports: Rc<TrayPorts>, usage: Entity<UsagePage>, mode: Option<Mode>, open: Open, cx: &mut Context<Self>) -> Self {
        let mut view = Self { ports, usage, mode, open, shown: None, focus: cx.focus_handle() };
        view.rebuild();
        // Rebuilt when the service changes, and every half minute for the freshness line.
        cx.spawn(async move |this, cx| loop {
            let changed = this.read_with(cx, |view, _| view.ports.feed.changed());
            let Ok(changed) = changed else { return };
            let tick = cx.background_executor().timer(TICK);
            let more = tokio::select! {
                more = changed => more,
                () = tick => true,
            };
            let updated = this.update(cx, |view, cx| {
                view.rebuild();
                cx.notify();
            });
            if !more || updated.is_err() {
                return;
            }
        })
        .detach();
        view
    }

    fn rebuild(&mut self) {
        let settings = self.ports.feed.settings();
        let clock = Clock { now: self.ports.time.now(), local: self.ports.time.local(), hour: settings.hour_cycle };
        self.shown = glance(self.ports.feed.snapshot().as_ref(), &settings, &clock);
    }

    fn go(&self, route: Route) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let open = Rc::clone(&self.open);
        move |_, window, cx| open(route, window, cx)
    }

    /// The header: the wordmark, then the pages on a chip track, Usage chosen.
    fn header(&self, t: &Waffle) -> Div {
        let segments = PAGES.into_iter().enumerate().map(|(index, (label, route))| {
            let on = index == 0;
            let hover = t.ink;
            div()
                .id(label)
                .flex()
                .items_center()
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(14.0))
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .when(on, |s| s.bg(t.ink).text_color(t.paper))
                .when(!on, |s| s.text_color(t.muted).hover(move |style| style.text_color(hover)))
                .child(label)
                .on_click(self.go(route))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(40.0))
            .pl(px(12.0))
            .pr(px(4.0))
            .border_b_1()
            .border_color(t.rule)
            .child(div().text_size(px(15.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("Flashboard"))
            .child(div().flex().p(px(2.0)).rounded(px(16.0)).bg(t.chip).children(segments))
    }

    /// "Updated 1 min ago" and the refresh button.
    fn freshness(&self, t: &Waffle, cx: &App) -> Div {
        let actions = Rc::clone(&self.ports.actions);
        let freshness = self.usage.read(cx).freshness();
        let running = freshness == Freshness::Refreshing;
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(status::freshness(&freshness, t).text_size(px(12.0)))
            .child(div().flex().flex_none().items_center().justify_center().size(px(32.0)).child(status::refresh(move || actions.refresh_all(), running, t)))
    }

    /// The small waffle: the Usage page's dots, filled from the bottom row up (the tray
    /// window's gauge reads like a level), drawn as one canvas of four paths.
    fn waffle(meter: Meter, t: &Waffle) -> impl IntoElement {
        let colors = [t.ink, t.crit, t.faint, t.rule];
        canvas(|_, _, _| (), move |bounds, (), window, _| paint_waffle(meter, colors, bounds, window)).size(px(WAFFLE)).flex_none()
    }

    fn rule(t: &Waffle) -> Div {
        div().flex_none().h(px(1.0)).bg(t.rule)
    }

    fn gauge(gauge: &Gauge, t: &Waffle) -> Div {
        let tone = if gauge.alert { t.alert } else { t.muted };
        // Beside the waffle there are some 90 px: the window and its reset each get a line
        // ("Gemini 5-hour", "02:45"), and a line still too long ends in "…" rather than
        // running under the next waffle or past the window's edge.
        let (window, when) = gauge.caption.split_once(" · ").map_or((gauge.caption.as_str(), None), |(w, r)| (w, Some(r)));
        let small = |text: &str| div().min_w_0().truncate().text_size(px(12.0)).line_height(px(SMALL_LINE)).text_color(tone).child(SharedString::from(text.to_owned()));
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(10.0))
            .child(Self::waffle(gauge.waffle, t))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(serif(gauge.value.clone(), 40.0, 40.0).text_color(if gauge.alert { t.alert } else { t.ink }).whitespace_nowrap())
                    .child(small(window))
                    .children(when.map(small)),
            )
    }

    fn plan(&self, plan: &Plan, t: &Waffle) -> [AnyElement; 2] {
        let name = div()
            .id(SharedString::from(format!("tray-plan-{:?}", plan.key)))
            .flex()
            .items_end()
            .gap(px(8.0))
            .cursor_pointer()
            .child(serif(plan.name, 22.0, 26.0))
            // On the name's baseline: a pixel above the bottom of its line.
            .children(plan.plan.as_ref().map(|p| {
                div().mb(px(1.0)).px(px(6.0)).rounded(px(4.0)).bg(t.chip).text_color(t.muted).text_size(px(12.0)).line_height(px(SMALL_LINE)).child(p.clone())
            }))
            .on_click(self.go(Route::Provider { provider: plan.key }));
        let rows = plan.gauges.chunks(2).map(|pair| {
            div().flex().gap(px(12.0)).children(pair.iter().map(|g| Self::gauge(g, t))).when(pair.len() == 1, |row| row.child(div().flex_1()))
        });
        [name.into_any_element(), div().flex().flex_col().gap(px(10.0)).children(rows).into_any_element()]
    }

    fn line(&self, line: &Line, t: &Waffle) -> AnyElement {
        let key: ProviderKey = line.key;
        div()
            .id(SharedString::from(format!("tray-line-{key:?}")))
            .flex()
            .justify_between()
            .text_size(px(13.0))
            .line_height(px(19.5))
            .cursor_pointer()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(line.name))
            .child(mono(line.figure.clone(), 13.0, if line.alert { t.alert } else { t.ink }))
            .on_click(self.go(Route::Provider { provider: key }))
            .into_any_element()
    }

    fn body(&self, t: &Waffle, cx: &App) -> Div {
        let mut body = div().flex().flex_col().gap(px(10.0)).pt(px(8.0)).px(px(16.0)).pb(px(12.0)).child(self.freshness(t, cx));
        let Some(shown) = &self.shown else {
            return body;
        };
        for (index, plan) in shown.plans.iter().enumerate() {
            if index > 0 {
                body = body.child(Self::rule(t));
            }
            body = body.children(self.plan(plan, t));
        }
        if !shown.lines.is_empty() {
            body = body.child(Self::rule(t)).children(shown.lines.iter().map(|line| self.line(line, t)));
        }
        body
    }
}

/// Paints `meter`'s 100 dots into `bounds`, the first row of cells at the bottom.
fn paint_waffle(meter: Meter, [ink, crit, faint, rule]: [Hsla; 4], bounds: Bounds<Pixels>, window: &mut Window) {
    let pitch = WAFFLE / SIDE as f32;
    let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
    let circle = |path: &mut PathBuilder, cx: f32, cy: f32, r: f32| {
        path.move_to(at(cx + r, cy));
        path.arc_to(point(px(r), px(r)), px(0.0), false, true, at(cx - r, cy));
        path.arc_to(point(px(r), px(r)), px(0.0), false, true, at(cx + r, cy));
        path.close();
    };
    let mut groups: [(PathBuilder, Hsla); 4] = [
        (PathBuilder::fill(), ink),
        (PathBuilder::fill(), crit),
        (PathBuilder::stroke(px(RING.1)), faint),
        (PathBuilder::stroke(px(RING.1)), rule),
    ];
    for (index, cell) in meter.cells().into_iter().enumerate() {
        let (row, column) = (SIDE - 1 - index / SIDE, index % SIDE);
        let (cx, cy) = ((column as f32 + 0.5) * pitch, (row as f32 + 0.5) * pitch);
        let (slot, r) = match cell {
            Cell::Used => (0, DOT),
            Cell::Over => (1, DOT),
            Cell::Free => (2, RING.0),
            Cell::Quiet => (3, RING.0),
        };
        circle(&mut groups[slot].0, cx, cy, r);
    }
    for (path, color) in groups {
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
}

impl Focusable for TrayWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TrayWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, event: &gpui::KeyDownEvent, window, _| {
                if event.keystroke.key == "escape" {
                    window.remove_window();
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(t.paper)
            .border_1()
            .border_color(t.rule)
            .rounded(px(8.0))
            .text_color(t.ink)
            .font(root_font())
            .text_size(px(14.0))
            .line_height(px(20.0))
            .child(self.header(&t))
            // More providers than the window is tall: the list scrolls under the header.
            .child(div().id("tray-body").flex_1().min_h_0().overflow_y_scroll().child(self.body(&t, cx)))
    }
}
