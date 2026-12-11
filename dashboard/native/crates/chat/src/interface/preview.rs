//! The preview overlay: one overlay for every kind of file, opened from a chip, a sent
//! attachment or a picture in a reply ("Media & attachments" P1 to P18).
//!
//! It covers the window below the header (48 px in from the sides, 24 from the top and bottom)
//! over the scrim: a bar (name, kind and size, "2 of 6", Copy, Open in default app, Reveal,
//! Close), the body (the file, on the desk, or in paper for text), and a foot (← and →, the
//! strip of the set, the kind's own controls). The aggregate is [`Preview`]; reading happens
//! through [`Services`] on the background executor, never on the UI thread.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    div, img, prelude::*, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, FontStyle, FontWeight, Image, ImageFormat, ImageSource, MouseButton,
    MouseDownEvent, MouseMoveEvent, ObjectFit, Pixels, Point, SharedString, StyledText, TextRun, Window,
};
use waffle::button::{button, Look};
use waffle::seg::{seg, SegLook};
use waffle::theme::{face, Mode};
use waffle::zoom::Borders;
use waffle::{px, Waffle};

use super::media_parts::{play_button, play_mark, scrubber, share_at, tag, Track};
use super::rich::{reading, RichModel};
use crate::application::media::{self, Body, Loaded, Picture, PictureFormat, Services};
use crate::domain::media::{timecode, tones, Item, Kind, MarkdownView, Platform, Preview, SpaceDoes, Tone, Zoom, SEEK};
use crate::domain::rich::Document;

#[allow(clippy::disallowed_types, missing_docs)]
mod actions {
    use gpui::actions;

    actions!(chat_preview, [Open, Close, Previous, Next, PlayPause, SeekBack, SeekForward, ZoomIn, ZoomOut, ZoomFit, OpenDefault, Reveal, Copy]);
}
pub use actions::*;

/// What the overlay tells the screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviewEvent {
    /// It was closed (Esc, Close, or a click on the scrim).
    Closed,
}

/// The bar's height, the foot's, and the gaps round the panel.
const BAR: f32 = 56.0;
const FOOT: f32 = 52.0;
const SIDE: f32 = 48.0;
const BOTTOM: f32 = 24.0;
/// A picture's room round it in the body.
const MARGIN: f32 = 28.0;
/// A PDF page's width at Fit, and the text column's.
const PAGE: f32 = 600.0;
/// The most pages of a PDF drawn.
const MAX_PAGES: u32 = 60;
/// A text line's height, and the gutter's width.
const LINE: f32 = 21.0;
const GUTTER: f32 = 56.0;
/// A video frame's width while playing (faster to decode than the poster's).
const PLAY_WIDTH: u32 = 960;

/// A text file as drawn: its lines, the note about a cut, and its Markdown when it is one.
struct TextShown {
    lines: Rc<[SharedString]>,
    note: Option<SharedString>,
    markdown: Option<Rc<RichModel>>,
}

/// What a file of the set shows, once read.
enum Shown {
    Loading,
    Image,
    Frame(Arc<Image>),
    Text(TextShown),
    Pages(Vec<Option<Arc<Image>>>),
    Wave(Rc<[f32]>),
    Fallback,
}

fn picture(p: &Picture) -> Arc<Image> {
    Arc::new(Image::from_bytes(
        match p.format {
            PictureFormat::Png => ImageFormat::Png,
            PictureFormat::Bmp => ImageFormat::Bmp,
        },
        p.bytes.clone(),
    ))
}

/// The pointer drag that pans a zoomed picture.
#[derive(Clone, Copy)]
struct Drag {
    from: Point<Pixels>,
    pan: (f32, f32),
}

/// The overlay as a view.
pub struct PreviewOverlay {
    preview: Preview,
    services: Services,
    platform: Platform,
    mode: Option<Mode>,
    lifted: bool,
    focus: FocusHandle,
    opener: Option<FocusHandle>,
    shown: Vec<Shown>,
    requested: Vec<bool>,
    pan: (f32, f32),
    drag: Option<Drag>,
    track: Track,
    /// Bumped by every play and seek so a stale frame is dropped.
    clock: u64,
    focused: bool,
    /// A short line under the bar's actions: "Copied", or why an action did nothing.
    said: Option<SharedString>,
}

impl EventEmitter<PreviewEvent> for PreviewOverlay {}

impl Focusable for PreviewOverlay {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PreviewOverlay {
    /// A preview of `preview`, reading through `services`. `lifted`: the window draws it above
    /// its header (the panel starts 72 px down), else the screen does (24).
    pub fn new(preview: Preview, services: Services, platform: Platform, mode: Option<Mode>, lifted: bool, window: &Window, cx: &mut Context<Self>) -> Self {
        let n = preview.items().len();
        let mut overlay = Self {
            preview,
            services,
            platform,
            mode,
            lifted,
            focus: cx.focus_handle(),
            opener: window.focused(cx),
            shown: (0..n).map(|_| Shown::Loading).collect(),
            requested: vec![false; n],
            pan: (0.0, 0.0),
            drag: None,
            track: Rc::new(Cell::new(gpui::Bounds::default())),
            clock: 0,
            focused: false,
            said: None,
        };
        overlay.read(overlay.preview.index(), cx);
        for i in 0..n {
            // The strip's tiles are pictures: a video's poster is its first frame.
            if overlay.preview.items().get(i).is_some_and(|it| it.kind == Kind::Video) {
                overlay.read(i, cx);
            }
        }
        overlay
    }

    /// Starts video or audio at `seconds`.
    pub fn start_at(&mut self, seconds: f32) {
        self.preview.at = seconds;
    }

    /// The set and the place in it.
    pub fn preview(&self) -> &Preview {
        &self.preview
    }

    /// Sets where the overlay is drawn: above the window's header, or in the screen.
    pub fn set_lifted(&mut self, lifted: bool) {
        self.lifted = lifted;
    }

    /// Reads file `index` on the background executor, once.
    fn read(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.requested.get(index).copied().unwrap_or(true) {
            return;
        }
        self.requested[index] = true;
        let Some(item) = self.preview.items().get(index).cloned() else { return };
        let services = self.services.clone();
        cx.spawn(async move |this, cx| {
            let loaded = cx.background_spawn(async move { media::load(&services, &item) }).await;
            let _ = this.update(cx, |this, cx| this.loaded(index, loaded, cx));
        })
        .detach();
    }

    /// File `index` was read: what it is, and what to draw.
    fn loaded(&mut self, index: usize, loaded: Loaded, cx: &mut Context<Self>) {
        let Loaded { kind, facts, body, broken, .. } = loaded;
        self.preview.learned(index, facts, kind, broken.map(Arc::from));
        // A frame that opens part way in (a video at 0:02) shows the frame there.
        if index == self.preview.index() && kind == Kind::Video && self.preview.at > 0.0 {
            self.seek(self.preview.at, cx);
        }
        let shown = match body {
            Body::Loading | Body::Fallback => Shown::Fallback,
            Body::Image => Shown::Image,
            Body::Frame(frame) => Shown::Frame(picture(&frame)),
            Body::Wave(peaks) => Shown::Wave(peaks.into()),
            Body::Text { text, note } => {
                let markdown = (kind == Kind::Markdown && text.len() < 200_000).then(|| Rc::new(RichModel::new(&Document::parse(&text))));
                Shown::Text(TextShown { lines: text.lines().map(|l| SharedString::from(l.to_owned())).collect(), note: note.map(SharedString::from), markdown })
            }
            Body::Pages { count, first } => {
                let mut pages = vec![None; count.min(MAX_PAGES) as usize];
                if let Some(slot) = pages.first_mut() {
                    *slot = Some(picture(&first));
                }
                self.render_pages(index, count.min(MAX_PAGES), cx);
                Shown::Pages(pages)
            }
        };
        if let Some(slot) = self.shown.get_mut(index) {
            *slot = shown;
        }
        cx.notify();
    }

    /// Renders pages 2 on of the PDF at `index`, one at a time, each shown as it arrives.
    fn render_pages(&mut self, index: usize, count: u32, cx: &mut Context<Self>) {
        let Some(path) = self.preview.items().get(index).map(|i| i.path.clone()) else { return };
        let pages = Arc::clone(&self.services.pages);
        cx.spawn(async move |this, cx| {
            for page in 1..count {
                let (pages, path) = (Arc::clone(&pages), path.clone());
                let rendered = cx.background_spawn(async move { pages.render(&path, page, media::PAGE_WIDTH) }).await;
                let Ok(rendered) = rendered else { break };
                let done = this.update(cx, |this, cx| {
                    if let Some(Shown::Pages(slots)) = this.shown.get_mut(index) {
                        if let Some(slot) = slots.get_mut(page as usize) {
                            *slot = Some(picture(&rendered));
                        }
                    }
                    cx.notify();
                });
                if done.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clock += 1;
        self.preview.playing = false;
        if let Some(opener) = self.opener.take() {
            window.focus(&opener, cx);
        }
        cx.emit(PreviewEvent::Closed);
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.preview.step(by) {
            self.clock += 1;
            self.pan = (0.0, 0.0);
            self.said = None;
            self.read(self.preview.index(), cx);
            cx.notify();
        }
    }

    fn go(&mut self, index: usize, cx: &mut Context<Self>) {
        let by = isize::try_from(index).unwrap_or(0) - isize::try_from(self.preview.index()).unwrap_or(0);
        self.step(by, cx);
    }

    fn play_pause(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.preview.space() {
            SpaceDoes::Close => self.close(window, cx),
            SpaceDoes::Play if self.preview.current().kind == Kind::Audio => {
                // There is no sound out of Flashboard: the system's player does it.
                self.open_default(cx);
            }
            SpaceDoes::Play => {
                self.preview.toggle_play();
                if self.preview.playing {
                    self.play(cx);
                } else {
                    self.clock += 1;
                }
                cx.notify();
            }
        }
    }

    /// Plays: decodes the frame at the position, shows it, moves on by the time it took.
    fn play(&mut self, cx: &mut Context<Self>) {
        let Some(player) = self.services.player.clone() else { return };
        self.clock += 1;
        let (clock, index) = (self.clock, self.preview.index());
        let path = self.preview.current().path.clone();
        cx.spawn(async move |this, cx| {
            let mut last = Instant::now();
            loop {
                let at = this.update(cx, |this, _| (this.clock == clock && this.preview.playing).then_some(this.preview.at)).ok().flatten();
                let Some(at) = at else { break };
                let (player, path) = (Arc::clone(&player), path.clone());
                let frame = cx.background_spawn(async move { player.frame_at(&path, at, PLAY_WIDTH) }).await;
                let spent = last.elapsed();
                last = Instant::now();
                let go_on = this.update(cx, |this, cx| {
                    if this.clock != clock {
                        return false;
                    }
                    if let (Ok(frame), Some(slot)) = (frame, this.shown.get_mut(index)) {
                        *slot = Shown::Frame(picture(&frame));
                    }
                    this.preview.seek_by(spent.as_secs_f32());
                    cx.notify();
                    this.preview.playing
                });
                if !go_on.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Moves the playing position and shows the frame there.
    fn seek(&mut self, seconds: f32, cx: &mut Context<Self>) {
        self.preview.seek_to(seconds);
        if self.preview.playing {
            cx.notify();
            return;
        }
        let Some(player) = self.services.player.clone() else { return };
        self.clock += 1;
        let (clock, index, at) = (self.clock, self.preview.index(), self.preview.at);
        let path = self.preview.current().path.clone();
        cx.spawn(async move |this, cx| {
            let frame = cx.background_spawn(async move { player.frame_at(&path, at, PLAY_WIDTH) }).await;
            let _ = this.update(cx, |this, cx| {
                if this.clock == clock {
                    if let (Ok(frame), Some(slot)) = (frame, this.shown.get_mut(index)) {
                        *slot = Shown::Frame(picture(&frame));
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn zoom(&mut self, to: Zoom, cx: &mut Context<Self>) {
        if matches!(self.preview.current().kind, Kind::Image | Kind::Pdf) {
            self.preview.zoom = to;
            if to == Zoom::Fit {
                self.pan = (0.0, 0.0);
            }
            cx.notify();
        }
    }

    fn open_default(&mut self, cx: &mut Context<Self>) {
        let item = self.preview.current().clone();
        let desktop = Arc::clone(&self.services.desktop);
        cx.background_spawn(async move {
            let _ = media::open(desktop.as_ref(), &item);
        })
        .detach();
    }

    fn reveal(&mut self, cx: &mut Context<Self>) {
        let path = self.preview.current().path.clone();
        let desktop = Arc::clone(&self.services.desktop);
        cx.background_spawn(async move {
            let _ = desktop.reveal(&path);
        })
        .detach();
    }

    /// Copy puts the image or the text on the clipboard, never a file.
    fn copy(&mut self, cx: &mut Context<Self>) {
        let item = self.preview.current().clone();
        if !item.kind.copies() {
            return;
        }
        match (&self.shown.get(self.preview.index()), item.kind) {
            (Some(Shown::Text(text)), _) => {
                let all: String = text.lines.iter().map(|l| format!("{l}\n")).collect();
                cx.write_to_clipboard(ClipboardItem::new_string(all));
                self.said = Some("Copied".into());
            }
            (_, Kind::Image) => {
                let path = item.path.clone();
                cx.spawn(async move |this, cx| {
                    let read = cx.background_spawn(async move { std::fs::read(&path).map(|bytes| (bytes, format_of(&item.name))) }).await;
                    let _ = this.update(cx, |this, cx| {
                        if let Ok((bytes, Some(format))) = read {
                            cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(format, bytes)));
                            this.said = Some("Copied".into());
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            (_, Kind::Pdf) => {
                let (pages, path) = (Arc::clone(&self.services.pages), item.path.clone());
                cx.spawn(async move |this, cx| {
                    let text = cx.background_spawn(async move { pages.text(&path) }).await;
                    let _ = this.update(cx, |this, cx| {
                        if let Ok(text) = text {
                            cx.write_to_clipboard(ClipboardItem::new_string(text));
                            this.said = Some("Copied".into());
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            _ => {}
        }
        cx.notify();
    }
}

/// The clipboard's format for a picture named `name`.
fn format_of(name: &str) -> Option<ImageFormat> {
    match crate::domain::media::extension(name)?.as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "gif" => Some(ImageFormat::Gif),
        "webp" => Some(ImageFormat::Webp),
        "svg" => Some(ImageFormat::Svg),
        _ => None,
    }
}

/// A run of `len` bytes in one tone of code.
fn code_run(tone: Tone, len: usize, t: &Waffle) -> TextRun {
    let mut font = gpui::font(face::MONO);
    let color = match tone {
        Tone::Name => t.ink,
        Tone::Value => t.muted,
        Tone::Punct => t.faint,
        Tone::Comment => {
            font.style = FontStyle::Italic;
            t.faint
        }
        Tone::Strong => {
            font.weight = FontWeight::SEMIBOLD;
            t.ink
        }
    };
    TextRun { len, font, color, background_color: None, underline: None, strikethrough: None }
}

impl Render for PreviewOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focused {
            window.focus(&self.focus, cx);
            self.focused = true;
        }
        let t = Waffle::for_window(self.mode, window);
        let item = self.preview.current().clone();
        let view = cx.entity();
        let panel = div()
            .absolute()
            .left(px(SIDE))
            .right(px(SIDE))
            .top(px(if self.lifted { 72.0 } else { BOTTOM }))
            .bottom(px(BOTTOM))
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(t.paper)
            .border_w(1.0)
            .border_color(t.rule)
            .rounded(px(12.0))
            .text_color(t.ink)
            .font_family(face::SANS)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.bar(&item, &t, cx))
            .child(self.body(&item, window, &t, cx))
            .child(self.foot(&item, &t, cx));
        let _ = view;
        div()
            .id("chat-preview")
            .key_context(command::domain::catalog::CHAT_PREVIEW)
            .track_focus(&self.focus)
            .absolute()
            .inset_0()
            .occlude()
            .bg(t.scrim)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, _: &Close, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, _: &Previous, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &Next, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &PlayPause, window, cx| this.play_pause(window, cx)))
            .on_action(cx.listener(|this, _: &SeekBack, _, cx| {
                if matches!(this.preview.current().kind, Kind::Video | Kind::Audio) {
                    let to = this.preview.at - SEEK;
                    this.seek(to, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SeekForward, _, cx| {
                if matches!(this.preview.current().kind, Kind::Video | Kind::Audio) {
                    let to = this.preview.at + SEEK;
                    this.seek(to, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom(this.preview.zoom.in_(), cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom(this.preview.zoom.out(), cx)))
            .on_action(cx.listener(|this, _: &ZoomFit, _, cx| this.zoom(Zoom::Fit, cx)))
            .on_action(cx.listener(|this, _: &OpenDefault, _, cx| this.open_default(cx)))
            .on_action(cx.listener(|this, _: &Reveal, _, cx| this.reveal(cx)))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy(cx)))
            .child(panel)
    }
}

impl PreviewOverlay {
    /// The bar: name, meta, "2 of 6", then the actions.
    fn bar(&self, item: &Item, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.platform;
        let hint = |keys: &[&str]| p.keys(keys);
        let copy = item.kind.copies() && !item.kind.is_fallback();
        let fallback = item.kind.is_fallback();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .h(px(BAR))
            .pl(px(20.0))
            .pr(px(12.0))
            .border_b_w(1.0)
            .border_color(t.rule)
            .child(div().font_family(face::MONO).text_size(px(14.0)).whitespace_nowrap().child(item.name.to_string()))
            .child(div().text_size(px(12.5)).text_color(t.muted).whitespace_nowrap().child(item.meta()))
            .children(self.preview.place().map(|place| div().text_size(px(12.5)).text_color(t.faint).whitespace_nowrap().child(place)))
            .child(div().flex_1())
            .children(self.said.clone().map(|said| div().text_size(px(12.5)).text_color(t.muted).child(said)))
            .when(copy, |bar| bar.child(button("pv-copy", "Copy", Some(&hint(&["Mod", "C"])), Look::Text, t).on_click(cx.listener(|this, _, _, cx| this.copy(cx)))))
            .when(!fallback && item.can_open(), |bar| bar.child(button("pv-open", "Open in default app", Some(&hint(&["Mod", "Enter"])), Look::Default, t).on_click(cx.listener(|this, _, _, cx| this.open_default(cx)))))
            .when(!fallback, |bar| bar.child(button("pv-reveal", p.reveal(), Some(&hint(&["Mod", "Shift", "R"])), Look::Default, t).on_click(cx.listener(|this, _, _, cx| this.reveal(cx)))))
            .child(button("pv-close", "Close", Some("Esc"), Look::Default, t).on_click(cx.listener(|this, _, window, cx| this.close(window, cx))))
    }

    /// The body: the file on the desk (in paper for text), by kind.
    fn body(&self, item: &Item, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.get(self.preview.index());
        let content = match (item.kind, shown) {
            (_, Some(Shown::Loading) | None) => div().into_any_element(),
            (Kind::Image, _) => self.image(item, window, t, cx),
            (Kind::Video, Some(Shown::Frame(frame))) => self.video(item, frame, t, cx),
            (Kind::Audio, Some(Shown::Wave(peaks))) => self.audio(item, peaks, t, cx),
            (Kind::Pdf, Some(Shown::Pages(pages))) => self.pdf(pages, t),
            (Kind::Code | Kind::Markdown, Some(Shown::Text(text))) => self.text(item, text, window, t, cx),
            _ => self.fallback(item, t, cx),
        };
        div().flex().flex_1().min_h_0().items_center().justify_center().overflow_hidden().bg(if item.kind.fills() { t.paper } else { t.desk }).child(content)
    }

    /// An image: fit to the body (never past 100% unless zoomed), drag pans when zoomed.
    fn image(&self, item: &Item, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let vp = waffle::viewport(window);
        let (bw, bh) = (f32::from(vp.width) - 2.0 * SIDE - 2.0 - 2.0 * MARGIN, f32::from(vp.height) - if self.lifted { 72.0 } else { BOTTOM } - BOTTOM - BAR - FOOT - 2.0 - 2.0 * MARGIN);
        let (w, h) = item.facts.dimensions.map_or((bw, bh), |(w, h)| (w as f32, h as f32));
        let fit = (bw / w).min(bh / h).min(1.0);
        let scale = match self.preview.zoom {
            Zoom::Fit => fit,
            Zoom::Percent(p) => f32::from(p) / 100.0,
        };
        let (dw, dh) = (w * scale, h * scale);
        let source: ImageSource = Arc::<Path>::clone(&item.path).into();
        let panning = self.preview.zoom != Zoom::Fit;
        div()
            .id("pv-image")
            .relative()
            .size_full()
            .overflow_hidden()
            .when(panning, |d| d.cursor_grab())
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                if this.preview.zoom != Zoom::Fit {
                    this.drag = Some(Drag { from: e.position, pan: this.pan });
                    cx.stop_propagation();
                }
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if let (Some(d), true) = (this.drag, e.dragging()) {
                    let z = waffle::zoom::zoom();
                    this.pan = (d.pan.0 + f32::from(e.position.x - d.from.x) / z, d.pan.1 + f32::from(e.position.y - d.from.y) / z);
                    cx.notify();
                } else {
                    this.drag = None;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.drag = None))
            .child(
                div()
                    .absolute()
                    .left(px((bw + 2.0 * MARGIN - dw) / 2.0 + self.pan.0))
                    .top(px((bh + 2.0 * MARGIN - dh) / 2.0 + self.pan.1))
                    .w(px(dw))
                    .h(px(dh))
                    .overflow_hidden()
                    .rounded(px(6.0))
                    .border_w(1.0)
                    .border_color(t.rule)
                    .child(img(source).size_full().object_fit(ObjectFit::Contain)),
            )
            .into_any_element()
    }

    /// A video: the frame, with the control row under it.
    fn video(&self, item: &Item, frame: &Arc<Image>, t: &Waffle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let ratio = item.facts.dimensions.map_or(1.6, |(w, h)| w as f32 / h.max(1) as f32);
        let width = 960.0;
        let (at, len) = (self.preview.at, item.facts.seconds.unwrap_or(0.0));
        let track = Rc::clone(&self.track);
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .w(px(width))
            .child(
                div()
                    .relative()
                    .w(px(width))
                    .h(px(width / ratio))
                    .overflow_hidden()
                    .rounded(px(6.0))
                    .border_w(1.0)
                    .border_color(t.rule)
                    .child(img(ImageSource::Image(Arc::clone(frame))).size_full().object_fit(ObjectFit::Contain))
                    .when(!self.preview.playing && at <= 0.0, |d| d.child(play_mark(48.0))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(play_button(self.preview.playing, 32.0, true, t).id("pv-play").cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.play_pause(window, cx))))
                    .child(div().font_family(face::MONO).text_size(px(12.5)).child(timecode(at)))
                    .child(
                        div()
                            .id("pv-scrub")
                            .flex()
                            .flex_1()
                            .items_center()
                            .h(px(24.0))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                let share = share_at(&this.track, e.position.x);
                                let len = this.preview.current().facts.seconds.unwrap_or(0.0);
                                this.seek(share * len, cx);
                            }))
                            .child(scrubber(self.preview.progress(), &track, t)),
                    )
                    .child(div().font_family(face::MONO).text_size(px(12.5)).text_color(t.muted).child(timecode(len)))
                    .child(div().text_size(px(12.5)).text_color(t.muted).child("1×"))
                    .child(div().text_size(px(12.5)).text_color(t.muted).child("Sound off")),
            )
            .into_any_element()
    }

    /// Audio: the waveform as waffle dots (6 px, ink played, faint rings to come).
    fn audio(&self, item: &Item, peaks: &Rc<[f32]>, t: &Waffle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let played = self.preview.progress();
        let columns = peaks.len().max(1) as f32;
        let (at, len) = (self.preview.at, item.facts.seconds.unwrap_or(0.0));
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(28.0))
            .child(div().flex().items_center().gap(px(5.0)).h(px(140.0)).children(peaks.iter().enumerate().map(|(i, peak)| {
                let dots = 1 + (peak * 12.0).round() as usize;
                let on = (i as f32 / columns) < played;
                div().flex().flex_col().gap(px(4.0)).children((0..dots).map(move |_| {
                    let dot = div().size(px(6.0)).rounded_full().flex_none();
                    if on {
                        dot.bg(t.ink)
                    } else {
                        dot.border_w(1.0).border_color(t.faint)
                    }
                }))
            })))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(play_button(false, 44.0, true, t).id("pv-play").cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.play_pause(window, cx))))
                    .child(div().font_family(face::MONO).text_size(px(13.0)).child(timecode(at)))
                    .child(div().font_family(face::MONO).text_size(px(13.0)).text_color(t.muted).child(format!("/ {}", timecode(len))))
                    .child(div().text_size(px(13.0)).text_color(t.muted).child("1×")),
            )
            .into_any_element()
    }

    /// A PDF: its pages on the desk, fit to width, scrolling.
    fn pdf(&self, pages: &[Option<Arc<Image>>], t: &Waffle) -> gpui::AnyElement {
        let scale = match self.preview.zoom {
            Zoom::Fit => 1.0,
            Zoom::Percent(p) => f32::from(p) / 100.0,
        };
        let width = PAGE * scale;
        div()
            .id("pv-pages")
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(16.0))
                    .py(px(24.0))
                    .children(pages.iter().map(|page| {
                        let sheet = div().flex_none().w(px(width)).min_h(px(width * 1.4)).bg(gpui::white()).border_w(1.0).border_color(t.rule);
                        match page {
                            Some(image) => sheet.child(img(ImageSource::Image(Arc::clone(image))).w(px(width - 2.0))),
                            None => sheet,
                        }
                    })),
            )
            .into_any_element()
    }

    /// Text and code: mono 13/21 with line numbers; Markdown rendered in the reading column.
    fn text(&self, item: &Item, text: &TextShown, window: &Window, t: &Waffle, _cx: &mut Context<Self>) -> gpui::AnyElement {
        if let (Some(model), MarkdownView::Rendered) = (&text.markdown, self.preview.markdown) {
            return div()
                .id("pv-markdown")
                .size_full()
                .overflow_y_scroll()
                .child(div().flex().justify_center().child(div().w(px(680.0)).py(px(40.0)).child(reading(&SharedString::from("pv-md"), model, window, t))))
                .into_any_element();
        }
        let lines = Rc::clone(&text.lines);
        let (ink, rule) = (*t, t.faint);
        let wrap = self.preview.wrap;
        let row = move |n: usize, line: &SharedString| {
            let spans = tones(line);
            let mut shown = String::with_capacity(line.len());
            let runs: Vec<TextRun> = spans
                .iter()
                .map(|(tone, s)| {
                    shown.push_str(s);
                    code_run(*tone, s.len(), &ink)
                })
                .collect();
            div()
                .flex()
                .min_h(px(LINE))
                .font_family(face::MONO)
                .text_size(px(13.0))
                .line_height(px(LINE))
                .child(div().flex_none().w(px(GUTTER)).pr(px(16.0)).text_right().text_color(rule).child((n + 1).to_string()))
                .child(div().when(!wrap, |d| d.whitespace_nowrap()).child(if shown.is_empty() { StyledText::new(" ") } else { StyledText::new(shown).with_runs(runs) }))
        };
        let note = text.note.clone();
        let body = if wrap {
            div().id("pv-code").size_full().overflow_y_scroll().child(div().py(px(20.0)).children(lines.iter().enumerate().map(|(n, l)| row(n, l))))
        } else {
            let list_lines = Rc::clone(&lines);
            div().id("pv-code").size_full().py(px(20.0)).child(gpui::uniform_list("pv-lines", list_lines.len(), move |range, _, _| range.map(|n| row(n, &list_lines[n])).collect::<Vec<_>>()).size_full())
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_1().min_h_0().child(body))
            .children(note.map(|note| div().flex_none().px(px(20.0)).py(px(8.0)).border_t_w(1.0).border_color(t.rule).text_size(px(12.5)).text_color(t.muted).child(note)))
            .when(item.name.is_empty(), |d| d)
            .into_any_element()
    }

    /// The fallback: the tag, the name, why there is no preview, the facts, then the actions.
    fn fallback(&self, item: &Item, t: &Waffle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let broken = item.broken.is_some();
        let program = item.kind == Kind::Program;
        let p = self.platform;
        let rows = fallback_rows(item);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(18.0))
            .w(px(560.0))
            .text_center()
            .child(tag(&item.tag(), 80.0, broken, t))
            .child(div().font_family(face::SERIF).text_size(px(34.0)).line_height(px(38.0)).child(item.name.to_string()))
            .child(div().max_w(px(460.0)).text_size(px(14.0)).text_color(if broken { t.alert } else { t.muted }).child(item.why_not()))
            .child(
                div().w_full().mt(px(6.0)).flex().flex_col().border_t_w(1.0).border_color(t.rule).text_left().children(rows.into_iter().map(|(k, v)| {
                    let mono = k == "Location";
                    div()
                        .flex()
                        .gap(px(16.0))
                        .py(px(9.0))
                        .border_b_w(1.0)
                        .border_color(t.rule)
                        .text_size(px(13.0))
                        .line_height(px(18.0))
                        .child(div().flex_none().w(px(72.0)).text_color(t.faint).child(k))
                        .child(div().flex_1().min_w_0().when(mono, |d| d.font_family(face::MONO).text_size(px(12.0))).child(v))
                })),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .mt(px(8.0))
                    .when(!program, |row| row.child(button("pv-fb-open", "Open in default app", Some(&p.keys(&["Mod", "Enter"])), Look::Primary, t).on_click(cx.listener(|this, _, _, cx| this.open_default(cx)))))
                    .child(button("pv-fb-reveal", p.reveal(), Some(&p.keys(&["Mod", "Shift", "R"])), if program { Look::Primary } else { Look::Outline }, t).on_click(cx.listener(|this, _, _, cx| this.reveal(cx)))),
            )
            .into_any_element()
    }

    /// The foot: ← and →, the strip of the set, the kind's own controls.
    fn foot(&self, item: &Item, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let many = self.preview.items().len() > 1;
        let index = self.preview.index();
        let prev = button("pv-prev", "←", None, Look::Default, t).w(px(32.0)).px(px(0.0)).justify_center().on_click(cx.listener(|this, _, _, cx| this.step(-1, cx)));
        let next = button("pv-next", "→", None, Look::Default, t).w(px(32.0)).px(px(0.0)).justify_center().on_click(cx.listener(|this, _, _, cx| this.step(1, cx)));
        let strip = div().flex().items_center().gap(px(6.0)).children(self.preview.items().iter().enumerate().map(|(i, it)| {
            let on = i == index;
            let tile = div()
                .id(SharedString::from(format!("pv-tile-{i}")))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .w(px(44.0))
                .h(px(30.0))
                .rounded(px(4.0))
                .bg(t.paper)
                .border_w(if on { 2.0 } else { 1.0 })
                .border_color(if on { t.ink } else { t.rule })
                .font_family(face::MONO)
                .text_size(px(9.0))
                .text_color(if on { t.ink } else { t.muted })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.go(i, cx)));
            match (it.kind, self.shown.get(i)) {
                (Kind::Image, _) => tile.child(img(Arc::<Path>::clone(&it.path)).size_full().object_fit(ObjectFit::Cover)),
                (Kind::Video, Some(Shown::Frame(frame))) => tile.child(img(ImageSource::Image(Arc::clone(frame))).size_full().object_fit(ObjectFit::Cover)),
                _ => tile.child(it.tag()),
            }
        }));
        let controls = match item.kind {
            Kind::Image => Some(self.zoom_controls("Fit", &["−", "Fit", "100%", "+"], cx, t)),
            Kind::Pdf => Some(self.zoom_controls("Fit width", &["−", "Fit width", "+"], cx, t)),
            _ => None,
        };
        let page = (item.kind == Kind::Pdf).then(|| item.facts.pages.map(|n| format!("Page 1 of {n}"))).flatten();
        let wrap = (item.kind == Kind::Code).then(|| {
            let chosen = usize::from(self.preview.wrap);
            seg("pv-wrap", &["No wrap", "Wrap"], chosen, SegLook::default(), Rc::new(|_, _, _| {}), t)
        });
        let md = (item.kind == Kind::Markdown).then(|| {
            let chosen = usize::from(self.preview.markdown == MarkdownView::Source);
            let view = cx.entity().downgrade();
            seg("pv-md", &["Rendered", "Source"], chosen, SegLook::default(), Rc::new(move |i, _, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.preview.markdown = if i == 0 { MarkdownView::Rendered } else { MarkdownView::Source };
                    cx.notify();
                });
            }), t)
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .h(px(FOOT))
            .px(px(16.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .child(div().flex().items_center().gap(px(12.0)).when(many, |d| d.child(prev).child(strip).child(next).child(hint("← → step", t))).when(!many, |d| d.child(div().text_size(px(12.5)).text_color(t.faint).child("Only file in this message"))))
            .child(div().flex_1())
            .children(self.preview.hint(self.platform).filter(|_| matches!(item.kind, Kind::Video | Kind::Audio | Kind::Code | Kind::Image)).map(|h| hint(&h, t)))
            .children(page.map(|p| div().text_size(px(12.5)).text_color(t.muted).child(p)))
            .when(item.kind == Kind::Code, |d| d.child(div().text_size(px(12.5)).text_color(t.muted).child("UTF-8 · LF")))
            .children(controls)
            .children(wrap)
            .children(md)
    }

    fn zoom_controls(&self, fit: &'static str, items: &[&'static str], cx: &mut Context<Self>, t: &Waffle) -> gpui::Div {
        let chosen = match self.preview.zoom {
            Zoom::Fit => items.iter().position(|i| *i == fit).unwrap_or(0),
            Zoom::Percent(100) => items.iter().position(|i| *i == "100%").unwrap_or(0),
            Zoom::Percent(_) => usize::MAX,
        };
        let view = cx.entity().downgrade();
        let labels: Vec<&'static str> = items.to_vec();
        seg("pv-zoom", items, chosen, SegLook::default(), Rc::new(move |i, _, cx| {
            let label = labels.get(i).copied().unwrap_or("");
            let _ = view.update(cx, |this, cx| {
                let to = match label {
                    "−" => this.preview.zoom.out(),
                    "+" => this.preview.zoom.in_(),
                    "100%" => Zoom::Percent(100),
                    _ => Zoom::Fit,
                };
                this.zoom(to, cx);
            });
        }), t)
    }
}

/// A faint mono hint in the foot.
fn hint(text: &str, t: &Waffle) -> gpui::Div {
    div().font_family(face::MONO).text_size(px(11.0)).text_color(t.faint).whitespace_nowrap().child(text.to_owned())
}

/// The fallback's facts: kind, size, added, location, sent.
fn fallback_rows(item: &Item) -> Vec<(&'static str, SharedString)> {
    let mut rows: Vec<(&'static str, SharedString)> = vec![("Kind", kind_name(item).into())];
    if let Some(size) = item.facts.size {
        rows.push(("Size", size.to_string().into()));
    }
    if let Some(added) = &item.facts.added {
        rows.push(("Added", added.to_string().into()));
    }
    rows.push(("Location", item.facts.location.as_deref().map_or_else(|| item.path.to_string_lossy().into_owned(), str::to_owned).into()));
    if let Some(sent) = &item.sent {
        rows.push(("Sent", sent.to_string().into()));
    }
    rows
}

/// The kind's name in the facts: "PDF document", "Figma file", "Windows program".
fn kind_name(item: &Item) -> String {
    match (item.kind, item.facts.format.as_deref()) {
        (Kind::Pdf, _) => "PDF document".to_owned(),
        (Kind::Program | Kind::Other, Some(format)) if format.contains(' ') => format.to_owned(),
        (_, Some(format)) => format!("{format} file"),
        (kind, None) => kind.label().to_owned(),
    }
}
