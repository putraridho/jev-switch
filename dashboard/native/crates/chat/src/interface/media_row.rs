//! Media in the transcript: the pictures and videos a reply shows (a Markdown image, or a path
//! to a picture or recording the turn wrote or read) and the files a You turn carries.
//!
//! A reply's media is found in its text ([`mentions`]) and drawn after the reply's blocks: one
//! picture at the column's width up to 560 px and at most 360 tall; two or more in a row at one
//! height (150 px from a 600 px column, else 120), wrapping, the sixth tile saying "+n". A
//! picture is content: it keeps its own colours, with only a rule hairline, radius 8 and a mono
//! caption round it. What each file looks like (its poster, its shape, whether it is gone) is
//! read on the background executor by the screen ([`Looks`]); until then a tile is a quiet box.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{div, img, prelude::*, App, Div, Image, ImageSource, ObjectFit, SharedString, Window};
use waffle::focus::{focusable, Ring};
use waffle::theme::face;
use waffle::zoom::Borders;
use waffle::{px, Waffle};

use super::media_parts::{duration_badge, mark_size, play_button, play_mark, scrubber, tag, Track};
use crate::domain::media::{mentions, overflow, timecode, Item, Kind, ROW_TILES};

/// The widest a single picture is, and the tallest.
const SINGLE_WIDTH: f32 = 560.0;
const SINGLE_HEIGHT: f32 = 360.0;

/// What pressing a picture or chip does: open the preview on the set at the index.
pub type OnOpen = Rc<dyn Fn(Vec<Item>, usize, &mut Window, &mut App)>;

/// What the transcript's media needs of the screen.
#[derive(Clone)]
pub struct MediaCtx {
    /// Opens the preview.
    pub on_open: OnOpen,
    /// What each file looks like.
    pub looks: Looks,
}

/// What a file looks like, once read.
#[derive(Clone)]
pub enum Look {
    /// Being read.
    Pending,
    /// There: its shape, its poster (a video's first frame) and length.
    Ready {
        /// Width over height.
        ratio: f32,
        /// A video's first frame.
        poster: Option<Arc<Image>>,
        /// A video's length.
        seconds: Option<f32>,
    },
    /// Moved or deleted since the turn.
    Gone,
}

/// What each file in the transcript looks like, by path. The screen fills it off the UI thread;
/// the rows only read it.
#[derive(Clone, Default)]
pub struct Looks(Rc<RefCell<HashMap<Arc<Path>, Look>>>);

impl Looks {
    /// What `path` looks like so far.
    pub fn of(&self, path: &Arc<Path>) -> Look {
        self.0.borrow().get(path).cloned().unwrap_or(Look::Pending)
    }

    /// Records what `path` looks like.
    pub fn set(&self, path: Arc<Path>, look: Look) {
        self.0.borrow_mut().insert(path, look);
    }

    /// Whether `path` has been asked about already.
    pub fn known(&self, path: &Arc<Path>) -> bool {
        self.0.borrow().contains_key(path)
    }

    /// Marks `items` not yet asked about as pending, and returns them: the ones to read.
    pub fn wanted(&self, items: &[Item]) -> Vec<Item> {
        let mut map = self.0.borrow_mut();
        let mut wanted = Vec::new();
        for item in items.iter().filter(|it| matches!(it.kind, Kind::Image | Kind::Video)) {
            if !map.contains_key(&item.path) {
                map.insert(Arc::clone(&item.path), Look::Pending);
                wanted.push(item.clone());
            }
        }
        wanted
    }
}

/// The media a reply mentions, resolved to files: a path as written, `~/…` from the home
/// folder, anything else from the working folder `folder`. Web addresses are left out (they are
/// not fetched until Load image).
pub fn reply_media(text: &str, folder: &Path, home: Option<&Path>) -> Vec<Item> {
    mentions(text)
        .into_iter()
        .filter(|m| !m.is_web())
        .map(|m| {
            let path = if let Some(rest) = m.target.strip_prefix("~/") {
                home.map_or_else(|| PathBuf::from(&m.target), |h| h.join(rest))
            } else if Path::new(&m.target).is_absolute() {
                PathBuf::from(&m.target)
            } else {
                folder.join(m.target.trim_start_matches("./"))
            };
            Item::new(Arc::<Path>::from(path), None)
        })
        .collect()
}

/// The person's home folder, from the environment.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

/// The working folder a session's head names ("~/src/jev-switch") as a path.
pub fn working_folder(folder: &str) -> PathBuf {
    match (folder.strip_prefix("~/"), home()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(folder),
    }
}

/// The media a reply's `body` mentions, as files, for the turn's model.
pub fn reply_items(body: &str, folder: &Path) -> Rc<[Item]> {
    reply_media(body, folder, home().as_deref()).into()
}

/// A picture's room in its row, and its caption.
struct Tile<'a> {
    item: &'a Item,
    look: Look,
}

/// A tile's picture: the file itself for an image, the poster for a video.
fn picture(tile: &Tile<'_>) -> gpui::AnyElement {
    match (tile.item.kind, &tile.look) {
        (Kind::Image, Look::Ready { .. }) => img(Arc::<Path>::clone(&tile.item.path)).size_full().object_fit(ObjectFit::Cover).into_any_element(),
        (Kind::Video, Look::Ready { poster: Some(frame), .. }) => img(ImageSource::Image(Arc::clone(frame))).size_full().object_fit(ObjectFit::Cover).into_any_element(),
        _ => div().size_full().into_any_element(),
    }
}

/// The mono caption: the name, then the meta line faint.
fn caption(name: &str, meta: &str, small: bool, t: &Waffle) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(px(6.0))
        .min_w_0()
        .text_size(px(if small { 11.0 } else { 12.0 }))
        .line_height(px(if small { 14.0 } else { 16.0 }))
        .child(div().font_family(face::MONO).text_color(t.ink).whitespace_nowrap().overflow_hidden().text_ellipsis().min_w_0().child(name.to_owned()))
        .child(div().text_color(t.faint).whitespace_nowrap().child(meta.to_owned()))
}

/// One picture. Alone (`h` none): the column's width up to 560 at its own shape, at most 360
/// tall. In a row (`h`): one height, the width following the shape. Pressing it, or Space or
/// Enter on it, opens the preview.
fn figure(set: &Rc<[Item]>, index: usize, h: Option<f32>, colw: f32, ctx: &MediaCtx, id: &SharedString, t: &Waffle) -> Div {
    let item = &set[index];
    let tile = Tile { item, look: ctx.looks.of(&item.path) };
    let video = item.kind == Kind::Video;
    let (name, meta) = (item.name.to_string(), tile_meta(item, &tile.look));
    if let Look::Gone = tile.look {
        return gone(&name, h, colw, t);
    }
    let ratio = match &tile.look {
        Look::Ready { ratio, .. } => *ratio,
        _ => 1.6,
    };
    let (w, hh) = match h {
        Some(h) => (h * ratio, h),
        None => {
            let w = colw.min(SINGLE_WIDTH);
            let hh = w / ratio;
            if hh > SINGLE_HEIGHT {
                (SINGLE_HEIGHT * ratio, SINGLE_HEIGHT)
            } else {
                (w, hh)
            }
        }
    };
    let seconds = match &tile.look {
        Look::Ready { seconds, .. } => *seconds,
        _ => None,
    };
    let (open, items) = (Rc::clone(&ctx.on_open), Rc::clone(set));
    let open_at = move |window: &mut Window, cx: &mut App| open(items.to_vec(), index, window, cx);
    let open_key = open_at.clone();
    let small = h.is_some_and(|h| h < 60.0);
    let picture_box = div()
        .id(SharedString::from(format!("{id}-{index}")))
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(hh))
        .overflow_hidden()
        .rounded(px(if small { 6.0 } else { 8.0 }))
        .border_w(1.0)
        .border_color(t.rule)
        .cursor_pointer()
        .child(picture(&tile))
        .when(video, |d| d.child(play_mark(mark_size(h))))
        .when(video && h.is_some_and(|h| h >= 60.0), |d| d.children(seconds.map(|s| duration_badge(&timecode(s)))))
        .on_click(move |_, window, cx| open_at(window, cx))
        .key_context(command::domain::catalog::CHAT_MEDIA)
        .on_action(move |_: &super::preview::Open, window, cx| open_key(window, cx));
    let picture_box = focusable(picture_box, Ring::on_paper(t));
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(if small { 4.0 } else { 6.0 }))
        .w(px(w))
        .child(picture_box)
        .when(video && h.is_none(), |d| d.child(video_controls(seconds.unwrap_or(0.0), t)))
        .when(!small, |d| d.child(caption(&name, &meta, h.is_some(), t)))
}

/// A video alone: its control row under the frame (play, time, scrubber, "Sound off"). Pressing
/// the frame opens the preview, where it plays.
fn video_controls(seconds: f32, t: &Waffle) -> Div {
    let track: Track = Rc::default();
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(play_button(false, 28.0, false, t))
        .child(div().font_family(face::MONO).text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().child(format!("0:00 / {}", timecode(seconds))))
        .child(scrubber(0.0, &track, t))
        .child(div().text_size(px(12.0)).text_color(t.faint).whitespace_nowrap().child("Sound off"))
}

/// What a tile's caption says besides the name: "1440 × 900", "1.1 MB".
fn tile_meta(item: &Item, look: &Look) -> String {
    let f = &item.facts;
    match (item.kind, look) {
        (Kind::Image, _) => f.dimensions.map(|(w, h)| format!("{w} × {h}")).or_else(|| f.size.map(|s| s.to_string())).unwrap_or_default(),
        (_, Look::Ready { seconds: Some(s), .. }) if item.kind == Kind::Video => f.size.map_or_else(|| timecode(*s), |size| size.to_string()),
        _ => f.size.map(|s| s.to_string()).unwrap_or_default(),
    }
}

/// A picture that is gone: a dashed box, "Moved or deleted since this turn."
fn gone(name: &str, h: Option<f32>, colw: f32, t: &Waffle) -> Div {
    let w = h.map_or(colw.min(SINGLE_WIDTH), |h| h * 1.6);
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .w(px(w))
        .h(px(h.unwrap_or(w / 1.6)))
        .rounded(px(8.0))
        .border_w(1.0)
        .border_color(t.faint)
        .child(div().font_family(face::MONO).text_size(px(12.0)).child(name.to_owned()))
        .child(div().text_size(px(12.0)).text_color(t.muted).child("Moved or deleted since this turn."))
}

/// A reply's media: nothing, one picture, or a row. `set` is the reply's media (the preview's
/// set); `colw` is the reading column's width; `id` names the reply.
pub fn replies_media(set: &Rc<[Item]>, colw: f32, ctx: &MediaCtx, id: &SharedString, t: &Waffle) -> Option<Div> {
    match set.len() {
        0 => None,
        1 => Some(figure(set, 0, None, colw, ctx, id, t)),
        n => {
            let row_h = if colw >= 600.0 { 150.0 } else { 120.0 };
            let shown = n.min(ROW_TILES);
            let more = overflow(n);
            Some(div().flex().flex_wrap().items_start().gap(px(12.0)).children((0..shown).map(|i| match &more {
                Some((at, text)) if i == *at - 1 => {
                    let (open, items) = (Rc::clone(&ctx.on_open), Rc::clone(set));
                    let to = *at;
                    div()
                        .id(SharedString::from(format!("{id}-more")))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .w(px(row_h * 1.6))
                        .h(px(row_h))
                        .rounded(px(8.0))
                        .border_w(1.0)
                        .border_color(t.rule)
                        .text_size(px(20.0))
                        .text_color(t.muted)
                        .cursor_pointer()
                        .on_click(move |_, window, cx| open(items.to_vec(), to, window, cx))
                        .child(text.clone())
                        .into_any_element()
                }
                _ => figure(set, i, Some(row_h), colw, ctx, id, t).into_any_element(),
            })))
        }
    }
}

/// A sent attachment as a chip: 48 tall, the tag or picture, the name over the meta line, on
/// paper (the You turn is on the chip fill). Pressing it opens the preview.
fn file_chip(set: &Rc<[Item]>, index: usize, ctx: &MediaCtx, id: &SharedString, t: &Waffle) -> gpui::AnyElement {
    let item = &set[index];
    let (open, items) = (Rc::clone(&ctx.on_open), Rc::clone(set));
    let open_at = move |window: &mut Window, cx: &mut App| open(items.to_vec(), index, window, cx);
    let open_key = open_at.clone();
    let chip = div()
        .id(SharedString::from(format!("{id}-sent-{index}")))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.0))
        .h(px(48.0))
        .pl(px(8.0))
        .pr(px(12.0))
        .max_w(px(260.0))
        .rounded(px(8.0))
        .bg(t.paper)
        .border_w(1.0)
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .child(div().flex().flex_none().items_center().justify_center().child(tag(&item.tag(), 32.0, false, t)))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(div().font_family(face::MONO).text_size(px(12.0)).line_height(px(16.0)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(item.name.to_string()))
                .child(div().text_size(px(11.0)).line_height(px(16.0)).text_color(t.muted).whitespace_nowrap().child(item.chip_meta())),
        )
        .on_click(move |_, window, cx| open_at(window, cx))
        .key_context(command::domain::catalog::CHAT_MEDIA)
        .on_action(move |_: &super::preview::Open, window, cx| open_key(window, cx));
    focusable(chip, Ring::on(t.chip, t.ink)).into_any_element()
}

/// What a You turn carries: a video or picture as a small picture (48 tall) and everything else
/// as chips, in one wrapping row, 8 apart.
pub fn sent_row(set: &Rc<[Item]>, ctx: &MediaCtx, id: &SharedString, t: &Waffle) -> Option<Div> {
    if set.is_empty() {
        return None;
    }
    Some(div().flex().flex_wrap().items_start().gap(px(8.0)).children((0..set.len()).map(|i| match set[i].kind {
        Kind::Image | Kind::Video => figure(set, i, Some(48.0), 0.0, ctx, id, t).into_any_element(),
        _ => file_chip(set, i, ctx, id, t),
    })))
}
