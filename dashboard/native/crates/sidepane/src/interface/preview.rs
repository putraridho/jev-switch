//! The Preview tab: the address bar with the server's mark and the width switch, the strip that
//! says who uses the page, the page drawn on the desk colour (scaled down to fit, never up), and
//! "What happened" under it. The browser runs on its own threads; frames repaint at most 30
//! times a second, only while the tab is on screen and the app is shown.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    canvas, div, img, prelude::*, App, Bounds, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Image, ImageFormat, ImageSource, KeyDownEvent,
    MouseButton, MouseDownEvent, ObjectFit, Pixels, ScrollEvent, SharedString, Window,
};
use waffle::button::{button, Look};
use waffle::field::{FieldEvent, TextField};
use waffle::seg::{seg, SegLook};
use waffle::theme::face;
use waffle::{px, Borders, Mode, Waffle};

use super::keys::{FocusAddress, HandBack, Reload, PREVIEW};
use super::parts::{caps, dot, fail, glyph, key};
use crate::application::ports::{Browser, Encoding, Frame, Page, PageError};
use crate::domain::address::{normalise, shown};
use crate::domain::preview::{Action, Actor, Preview, Server, Stage, Verb, Width};
use crate::domain::words;

/// Frames repaint at most this often (30 a second).
const FRAME: Duration = Duration::from_millis(33);
/// The most log rows shown; older ones scroll out.
const LOG_ROWS: usize = 6;
/// The desk's padding around the page.
const DESK_PAD: f32 = 14.0;

/// What the tab asks of the app.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PreviewEvent {
    /// Run the dev command in a terminal tab of this session.
    Start(String),
}

/// The Preview tab of one session.
pub struct PreviewView {
    browser: Arc<dyn Browser>,
    page: Option<Result<Arc<dyn Page>, PageError>>,
    model: Preview,
    address: Entity<TextField>,
    /// The page's picture, decoded once per frame.
    picture: Option<(u64, (u32, u32), Arc<Image>)>,
    /// Screenshots in the log, by the index their row carries.
    shots: Vec<Arc<Image>>,
    /// The desk as last laid out, where clicks land.
    desk: Rc<Cell<Bounds<Pixels>>>,
    wake: tokio::sync::mpsc::UnboundedSender<()>,
    visible: bool,
    /// Generation counter for background browser launches so stale opens close cleanly.
    open_gen: u64,
    opening: bool,
    focus: FocusHandle,
    mode: Option<Mode>,
}

impl EventEmitter<PreviewEvent> for PreviewView {}

impl Focusable for PreviewView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A key's DOM name ("Enter", "ArrowLeft", "a") from GPUI's ("enter", "left", "a").
fn dom_key(key: &str) -> String {
    match key {
        "enter" => "Enter",
        "backspace" => "Backspace",
        "tab" => "Tab",
        "escape" => "Escape",
        "delete" => "Delete",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "space" => " ",
        other => other,
    }
    .to_owned()
}

fn image_of(frame: &Frame) -> Arc<Image> {
    let format = match frame.encoding {
        Encoding::Png => ImageFormat::Png,
        Encoding::Jpeg => ImageFormat::Jpeg,
    };
    Arc::new(Image::from_bytes(format, frame.bytes.as_ref().clone()))
}

impl PreviewView {
    /// The tab for a session whose page is `model` (its address, dev command and log so far);
    /// the browser starts the first time the tab shows.
    pub fn new(browser: Arc<dyn Browser>, model: Preview, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let address = cx.new(|cx| TextField::new("localhost:5173", mode, cx));
        cx.subscribe_in(&address, window, Self::on_address).detach();
        let shown_url = shown(&model.url);
        address.update(cx, |field, cx| field.set_text(&shown_url, window, cx));
        let (wake, mut woke) = tokio::sync::mpsc::unbounded_channel::<()>();
        cx.spawn_in(window, async move |this, cx| {
            while woke.recv().await.is_some() {
                while woke.try_recv().is_ok() {}
                waffle::presence::until_shown(cx).await;
                if this.update_in(cx, |view, window, cx| view.woke(window, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(FRAME).await;
            }
        })
        .detach();
        // Quitting ends the browser: nothing it started outlives the app.
        cx.on_app_quit(|view: &mut Self, _| {
            if let Some(page) = view.live() {
                page.close();
            }
            async {}
        })
        .detach();
        Self { browser, page: None, model, address, picture: None, shots: Vec::new(), desk: Rc::new(Cell::new(Bounds::default())), wake, visible: false, open_gen: 0, opening: false, focus: cx.focus_handle(), mode }
    }

    /// The page's model (its log, who drives).
    pub fn model(&self) -> &Preview {
        &self.model
    }

    /// The pictures of the log's screenshot rows, by their index.
    pub fn set_shots(&mut self, shots: &[Arc<Frame>], cx: &mut Context<Self>) {
        self.shots = shots.iter().map(|frame| image_of(frame)).collect();
        cx.notify();
    }

    /// Starts the browser for `self.model.url` on a background thread so opening Preview never
    /// blocks the UI thread.
    fn start_open(&mut self, cx: &mut Context<Self>) {
        if self.opening || self.model.url.is_empty() {
            return;
        }
        self.opening = true;
        self.open_gen = self.open_gen.wrapping_add(1);
        let gen = self.open_gen;
        let browser = Arc::clone(&self.browser);
        let url = self.model.url.clone();
        let wake = self.wake.clone();
        let launch = cx.background_spawn(async move {
            browser.open(&url, Arc::new(move || {
                let _ = wake.send(());
            }))
        });
        cx.spawn(async move |this, cx| {
            let mut result = Some(launch.await);
            let _ = this.update(cx, |view, cx| {
                if view.open_gen != gen {
                    return;
                }
                view.opening = false;
                if let Some(Ok(old)) = view.page.replace(result.take().expect("just set")) {
                    old.close();
                }
                let fit = view.fit_size();
                if let Some(page) = view.live().cloned() {
                    if view.model.width != Width::Fit || (fit.0 > 1 && fit.1 > 1) {
                        page.resize(view.model.width, fit);
                    }
                    page.set_watching(view.visible);
                }
                let _ = view.wake.send(());
                cx.notify();
            });
            if let Some(Ok(page)) = result {
                page.close();
            }
        })
        .detach();
    }

    /// The tab is on screen (`true`) or not: the browser starts on the first show, and sends
    /// frames only while shown.
    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.visible == visible {
            return;
        }
        self.visible = visible;
        if visible && self.page.is_none() && !self.model.url.is_empty() {
            self.start_open(cx);
        }
        if let Some(Ok(page)) = &self.page {
            page.set_watching(visible);
        }
        cx.notify();
    }

    fn live(&self) -> Option<&Arc<dyn Page>> {
        self.page.as_ref().and_then(|page| page.as_ref().ok())
    }

    /// A frame or a state came in: read it once.
    fn woke(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.live().cloned() else { return };
        self.model.server = page.server();
        self.model.console = page.console();
        let url = page.url();
        if !url.is_empty() && url != self.model.url {
            self.model.url = url;
            if !self.address.focus_handle(cx).is_focused(window) {
                let text = shown(&self.model.url);
                self.address.update(cx, |field, cx| field.set_text(&text, window, cx));
            }
        }
        if let Some(frame) = page.frame() {
            if self.picture.as_ref().is_none_or(|(seq, ..)| *seq != frame.sequence) {
                self.picture = Some((frame.sequence, (frame.width, frame.height), image_of(&frame)));
            }
        }
        cx.notify();
    }

    fn on_address(&mut self, _: &Entity<TextField>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Submit => {
                let typed = self.address.read(cx).text().to_owned();
                if typed.trim().is_empty() {
                    return;
                }
                let url = normalise(&typed);
                self.model.url.clone_from(&url);
                let display = shown(&url);
                self.address.update(cx, |field, cx| field.set_text(&display, window, cx));
                // You typed it: you have the page, and the address needs no asking.
                self.model.take_over();
                let _ = self.model.record(Actor::You, Verb::Open, &display, None);
                match self.live() {
                    Some(page) => page.go(&url),
                    None => {
                        self.page = None;
                        self.opening = false;
                        if self.visible {
                            self.start_open(cx);
                        }
                    }
                }
                window.focus(&self.focus, cx);
                cx.notify();
            }
            FieldEvent::Escape => window.focus(&self.focus, cx),
            FieldEvent::Changed => {}
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.live() {
            page.reload();
        } else if !self.model.url.is_empty() {
            self.page = None;
            self.opening = false;
            self.start_open(cx);
        }
        cx.notify();
    }

    fn hand_back(&mut self, cx: &mut Context<Self>) {
        if self.model.hand_back() {
            cx.notify();
        }
    }

    fn take_over(&mut self, cx: &mut Context<Self>) {
        if self.model.take_over() {
            cx.notify();
        }
    }

    fn set_width(&mut self, width: Width, cx: &mut Context<Self>) {
        self.model.width = width;
        let fit = self.fit_size();
        if let Some(page) = self.live() {
            page.resize(width, fit);
        }
        cx.notify();
    }

    /// The desk changed size: a page that fits the pane is drawn at the new size.
    fn desk_resized(&self) {
        if self.model.width != Width::Fit {
            return;
        }
        let fit = self.fit_size();
        if let Some(page) = self.live() {
            page.resize(Width::Fit, fit);
        }
    }

    /// The desk's room in CSS pixels, for a page that fits the pane.
    fn fit_size(&self) -> (u32, u32) {
        let desk = self.desk.get();
        let w = waffle::unzoomed(f32::from(desk.size.width)) - 2.0 * DESK_PAD;
        let h = waffle::unzoomed(f32::from(desk.size.height)) - 2.0 * DESK_PAD;
        (w.max(1.0) as u32, h.max(1.0) as u32)
    }

    /// Where the picture sits on the desk: its size scaled down to fit, never up, centred at
    /// the top. In design pixels from the desk's corner.
    fn placed(&self, size: (u32, u32)) -> (f32, f32, f32, f32) {
        let (room_w, room_h) = self.fit_size();
        let (w, h) = (size.0 as f32, size.1 as f32);
        let scale = (room_w as f32 / w).min(room_h as f32 / h).min(1.0);
        let (pw, ph) = (w * scale, h * scale);
        (DESK_PAD + (room_w as f32 - pw) / 2.0, DESK_PAD, pw, ph)
    }

    /// Where `position` lands on the page, in fractions of it; `None` off the page.
    fn on_page(&self, position: gpui::Point<Pixels>) -> Option<(f32, f32, (u32, u32))> {
        let (_, size, _) = self.picture.as_ref()?;
        let desk = self.desk.get();
        let (left, top, w, h) = self.placed(*size);
        let x = (waffle::unzoomed(f32::from(position.x - desk.origin.x)) - left) / w;
        let y = (waffle::unzoomed(f32::from(position.y - desk.origin.y)) - top) / h;
        ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some((x, y, *size))
    }

    /// A click on the page: you take over, and the click goes to the page where it landed.
    fn press_page(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some((x, y, size)) = self.on_page(event.position) else { return };
        self.take_over(cx);
        if let Some(page) = self.live() {
            page.click(x, y);
        }
        let css = (x * size.0 as f32, y * size.1 as f32);
        let _ = self.model.record(Actor::You, Verb::Click, &words::at_point(css.0 as u32, css.1 as u32), None);
        cx.notify();
    }

    /// The wheel over the page scrolls it (taking over if Claude was driving).
    fn scroll_page(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((x, y, _)) = self.on_page(event.position) else { return };
        if self.model.driver() != Actor::You {
            self.take_over(cx);
        }
        let dy = -waffle::unzoomed(f32::from(event.delta.pixel_delta(window.line_height()).y));
        if let Some(page) = self.live() {
            page.scroll(x, y, dy);
        }
        cx.stop_propagation();
    }

    /// A key while the page has focus and you have it goes to the page, unless it is a
    /// shortcut (with ⌘ or Ctrl), which stays the app's.
    fn key_page(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if self.model.driver() != Actor::You || !self.focus.is_focused(window) || modifiers.platform || modifiers.control {
            return;
        }
        let Some(page) = self.live() else { return };
        let key = dom_key(&event.keystroke.key);
        page.key(&key, event.keystroke.key_char.as_deref());
        cx.stop_propagation();
    }

    // ---- drawing ----

    fn url_bar(&self, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let field = self.address.clone();
        let target = field.clone();
        field.update(cx, |f, _| f.set_mode(Some(t.mode)));
        let focused = field.focus_handle(cx).is_focused(window);
        let mark = match self.model.server {
            Server::Up => Some(dot(true, 7.0, t)),
            Server::Starting => Some(dot(false, 7.0, t)),
            Server::Down => Some(fail(10.0, t)),
            Server::None => None,
        };
        let this = cx.entity().downgrade();
        let widths: Vec<&str> = Width::ALL.iter().map(|w| words::width(*w)).collect();
        let choose = Rc::new(move |index: usize, _: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |view, cx| view.set_width(Width::ALL[index.min(2)], cx));
        });
        let back = glyph("preview-back", "‹", self.live().is_some(), t).on_click(cx.listener(|view, _, _, cx| {
            if let Some(page) = view.live() {
                page.back();
            }
            cx.notify();
        }));
        let forward = glyph("preview-forward", "›", self.live().is_some(), t).on_click(cx.listener(|view, _, _, cx| {
            if let Some(page) = view.live() {
                page.forward();
            }
            cx.notify();
        }));
        let reload = glyph("preview-reload", "↻", true, t).on_click(cx.listener(|view, _, _, cx| view.reload(cx)));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.0))
            .h(px(44.0))
            .px(px(10.0))
            .border_b_w(1.0)
            .border_color(t.rule)
            .child(back)
            .child(forward)
            .child(reload)
            .child(
                div()
                    .id("preview-url-box")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(30.0))
                    .mx(px(6.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .border_w(1.0)
                    .border_color(if focused { t.faint } else { t.rule })
                    .font_family(face::MONO)
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&target.focus_handle(cx), cx))
                    .children(mark)
                    .child(div().flex_1().min_w_0().overflow_hidden().child(field))
                    .children((self.model.server == Server::Up).then(|| self.model.command.clone()).flatten().map(|c| div().flex_none().text_size(px(11.0)).text_color(t.faint).whitespace_nowrap().child(SharedString::from(c)))),
            )
            .child(seg("preview-width", &widths, self.model.width.index(), SegLook { height: Some(28.0), mono: false, full: false }, choose, t).text_size(px(12.0)))
    }

    fn driver(&self, t: &Waffle, cx: &mut Context<Self>) -> Option<Div> {
        let you = self.model.driver() == Actor::You;
        let current = self.model.current();
        if !you && current.is_none() {
            return None;
        }
        let pips = div().flex().gap(px(3.0)).children([1.0, 1.0, 0.45].map(|o| div().size(px(5.0)).rounded_full().bg(if you { t.ink } else { t.paper }).opacity(if you { 1.0 } else { o })));
        let strip = div().flex().flex_none().items_center().gap(px(10.0)).h(px(40.0)).pl(px(14.0)).pr(px(10.0)).text_size(px(13.0)).whitespace_nowrap().child(pips);
        if you {
            let hand_back = button("preview-hand-back", words::HAND_BACK, None, Look::Primary, t).h(px(28.0)).child(key(&["Mod", "Enter"], t, cx).text_color(t.on_ink_muted)).on_click(cx.listener(|view, _, _, cx| view.hand_back(cx)));
            return Some(
                strip
                    .bg(t.chip)
                    .text_color(t.ink)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(words::YOU_USING))
                    .child(div().text_color(t.muted).child(words::CLAUDE_WAITS))
                    .child(div().flex_1())
                    .child(hand_back),
            );
        }
        let action = current?;
        let take_over = div()
            .id("preview-take-over")
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(28.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .border_w(1.0)
            .border_color(t.on_ink_muted)
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .child(words::TAKE_OVER)
            .child(div().font_family(face::MONO).text_size(px(11.0)).opacity(0.7).child(words::CLICK_THE_PAGE))
            .on_click(cx.listener(|view, _, _, cx| view.take_over(cx)));
        Some(
            strip
                .bg(t.ink)
                .text_color(t.paper)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(words::CLAUDE_USING))
                .child(div().min_w_0().overflow_hidden().text_ellipsis().opacity(0.7).child(SharedString::from(words::claude_step(&words::did(action.verb, &action.what), action.step))))
                .child(div().flex_1())
                .child(take_over),
        )
    }

    /// The page on the desk, or what stands in for it.
    fn desk(&self, t: &Waffle, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let probe = {
            let desk = Rc::clone(&self.desk);
            let this = cx.entity().downgrade();
            canvas(
                |bounds, _, _| bounds,
                move |bounds, _, _, cx| {
                    if desk.get() != bounds {
                        let resized = desk.get().size != bounds.size;
                        desk.set(bounds);
                        let _ = this.update(cx, |view, cx| {
                            if resized {
                                view.desk_resized();
                            }
                            cx.notify();
                        });
                    }
                },
            )
            .absolute()
            .size_full()
        };
        let base = div().id("preview-desk").relative().flex().flex_col().flex_1().min_h_0().overflow_hidden().bg(t.desk).child(probe);
        let note = |title: &str, body: Option<String>| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .m_auto()
                .max_w(px(360.0))
                .text_center()
                .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(title.to_owned())))
                .children(body.map(|b| div().text_size(px(13.0)).line_height(px(19.5)).text_color(t.muted).child(SharedString::from(b))))
        };
        match &self.page {
            Some(Err(PageError::NoBrowser)) => return base.child(note(words::NOTHING_RUNNING, Some(words::NO_BROWSER.to_owned()))),
            Some(Err(PageError::Failed(why))) => return base.child(note(words::NOTHING_RUNNING, Some(why.clone()))),
            _ => {}
        }
        if self.model.url.is_empty() || (self.model.server == Server::None && self.picture.is_none()) {
            let start = self.model.command.clone().map(|command| {
                let event = PreviewEvent::Start(command.clone());
                button("preview-start", &words::start(&command), None, Look::Primary, t).on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
            });
            let body = if start.is_some() { words::NOTHING_RUNNING_NOTE } else { words::NO_COMMAND };
            return base.child(note(words::NOTHING_RUNNING, Some(body.to_owned())).children(start));
        }
        let Some((_, size, picture)) = &self.picture else {
            return base.child(note(words::STARTING, None));
        };
        let (left, top, w, h) = self.placed(*size);
        let down = self.model.server == Server::Down;
        let ring = self.model.click.filter(|_| self.model.driver() == Actor::Claude).map(|(fx, fy, step)| {
            let (x, y) = (fx * w, fy * h);
            div()
                .absolute()
                .left(px(x - 18.0))
                .top(px(y - 18.0))
                .size(px(36.0))
                .child(div().absolute().inset_0().rounded_full().border_w(4.0).border_color(t.paper))
                .child(div().absolute().inset(px(2.0)).rounded_full().border_w(2.0).border_color(t.ink))
                .child(div().absolute().left(px(32.0)).top(px(-14.0)).h(px(18.0)).min_w(px(18.0)).px(px(5.0)).rounded(px(9.0)).bg(t.ink).text_color(t.paper).font_family(face::MONO).text_size(px(11.0)).line_height(px(18.0)).text_center().child(SharedString::from(step.to_string())))
        });
        let page = div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(w))
            .h(px(h))
            .rounded(px(if self.model.width == Width::Phone { 14.0 } else { 4.0 }))
            .border_w(1.0)
            .border_color(t.rule)
            .overflow_hidden()
            .child(img(ImageSource::Image(Arc::clone(picture))).size_full().object_fit(ObjectFit::Fill))
            .children(down.then(|| div().absolute().inset_0().child(waffle::hatch::hatch(t.rule).absolute().inset_0()).child(div().absolute().top(px(12.0)).left(px(12.0)).px(px(6.0)).py(px(2.0)).rounded(px(4.0)).bg(t.paper).text_size(px(13.0)).flex().gap(px(6.0)).items_center().child(fail(10.0, t)).child(words::STOPPED))))
            .children(ring);
        base.cursor_pointer().on_mouse_down(MouseButton::Left, cx.listener(Self::press_page)).on_scroll(cx.listener(Self::scroll_page)).child(page)
    }

    fn log_row(&self, action: &Action, t: &Waffle) -> Div {
        let now = action.stage == Stage::Now;
        let mono = matches!(action.verb, Verb::Shot | Verb::Open);
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(30.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .text_size(px(13.0))
            .when(now, |r| r.bg(t.chip).border_l_w(2.0).border_color(t.ink))
            .when(action.stage == Stage::Planned, |r| r.opacity(0.5))
            .child(div().flex_none().w(px(14.0)).text_right().font_family(face::MONO).text_size(px(11.0)).text_color(t.faint).child(SharedString::from(action.step.to_string())))
            .child(div().flex_none().w(px(42.0)).font_weight(FontWeight::SEMIBOLD).child(words::verb(action.verb)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .when(mono, |d| d.font_family(face::MONO).text_size(px(12.0)))
                    .text_color(if action.failed { t.alert } else { t.ink })
                    .child(SharedString::from(action.what.clone())),
            )
            .children(action.shot.and_then(|i| self.shots.get(i)).map(|shot| div().flex_none().w(px(38.0)).h(px(24.0)).rounded(px(3.0)).overflow_hidden().border_w(1.0).border_color(t.rule).child(img(ImageSource::Image(Arc::clone(shot))).size_full().object_fit(ObjectFit::Cover))))
            .children(action.meta.clone().map(|m| div().flex_none().text_size(px(12.0)).whitespace_nowrap().text_color(if action.failed { t.alert } else { t.faint }).child(SharedString::from(m))))
            .children((action.by == Actor::You).then(|| div().flex_none().text_size(px(11.0)).text_color(t.faint).child(words::BY_YOU)))
    }

    fn log(&self, t: &Waffle) -> Option<Div> {
        let log = self.model.log();
        if log.is_empty() {
            return None;
        }
        let from = log.len().saturating_sub(LOG_ROWS);
        let console = self.model.console;
        Some(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .border_t_w(1.0)
                .border_color(t.rule)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .h(px(34.0))
                        .px(px(14.0))
                        .child(caps(words::WHAT_HAPPENED, t))
                        .child(div().flex_1())
                        .child(div().text_size(px(12.0)).text_color(if console.errors > 0 { t.alert } else { t.muted }).child(SharedString::from(words::console(console.errors, console.requests)))),
                )
                .child(div().flex().flex_col().px(px(6.0)).pb(px(8.0)).children(log[from..].iter().map(|a| self.log_row(a, t)))),
        )
    }
}

impl Render for PreviewView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let bar = self.url_bar(window, &t, cx);
        let driver = self.driver(&t, cx);
        let desk = self.desk(&t, cx);
        let log = self.log(&t);
        div()
            .key_context(PREVIEW)
            .track_focus(&self.focus)
            .on_action(cx.listener(|view, _: &FocusAddress, window, cx| {
                let focus = view.address.focus_handle(cx);
                window.focus(&focus, cx);
            }))
            .on_action(cx.listener(|view, _: &Reload, _, cx| view.reload(cx)))
            .on_action(cx.listener(|view, _: &HandBack, _, cx| view.hand_back(cx)))
            .on_key_down(cx.listener(Self::key_page))
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(t.paper)
            .text_color(t.ink)
            .child(bar)
            .children(driver)
            .child(desk)
            .children(log)
    }
}

#[cfg(test)]
mod tests {
    use super::dom_key;

    #[test]
    fn keys_take_their_dom_names() {
        assert_eq!(dom_key("enter"), "Enter");
        assert_eq!(dom_key("left"), "ArrowLeft");
        assert_eq!(dom_key("space"), " ");
        assert_eq!(dom_key("q"), "q");
    }
}
