//! Attaching: the + menu, the tray of pending attachments above the prompt,
//! the drop target and veil while files are dragged over the window, and the attachments a
//! sent message carries. Each piece takes its own view model; the Chat screen composes them.
//!
//! Drawn from the design's `ChatFluid.tsx` (the tray's chips) and
//! `ChatAttach.tsx` (the menu, the drop target, the veil, sent attachments). The menu is a
//! local panel: `waffle::menu` is a select's list (one line a row, a tick), while this menu's
//! rows carry a second line and a key hint.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    anchored, canvas, deferred, div, img, point, prelude::*, Anchor, AnchoredPositionMode, Animation, AnimationExt, AnyElement, App, Bounds, Context,
    Div, EventEmitter, ExternalPaths, FontWeight, Hsla, ObjectFit, PathBuilder, Pixels, SharedString, Stateful, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::theme::{face, Mode};
use waffle::Waffle;

pub use crate::domain::attachment::{Outgoing, Source};
use crate::domain::attachment::{Attachment, AttachmentId, Bytes, Content, Incoming, Limits, MenuChoice, Probe, ReadError, Reader, State, Tray};
use crate::domain::media::{Facts, Item as MediaItem, Kind as MediaKind};
use crate::infrastructure::attachments::{clipboard_image_name, stage_clipboard_image, stage_pasted_preview};

/// A chip's measures: the tray's (ChatFluid: h 56, a 48 px picture, 248 wide) or a sent
/// message's (ChatAttach: h 48, a 32 px tag, as wide as its name).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipSize {
    /// Height.
    pub height: f32,
    /// The picture or tag box.
    pub thumb: f32,
    /// The tag's text size.
    pub tag_text: f32,
    /// The tag in medium weight (the small tag), else regular.
    pub tag_medium: bool,
    /// The name's size and line.
    pub name: (f32, f32),
    /// The meta line's size and line.
    pub meta: (f32, f32),
    /// Padding left and right (the picture's side, the far side).
    pub pad: (f32, f32),
    /// Corner radius.
    pub radius: f32,
    /// A fixed width, or as wide as the content.
    pub width: Option<f32>,
    /// The space between the name and the meta line.
    pub gap: f32,
    /// A 1 px border in the layout (transparent unless refused), as the tray's chips have;
    /// without it a refused chip's outline is drawn over its edge, taking no room.
    pub border: bool,
    /// The picture of an image, width and height (a file's tag stays `thumb` square).
    pub image: (f32, f32),
    /// The remove button is a small ink badge on the chip's top-right corner, shown on hover
    /// (always on a refused chip, which blocks sending), not a × inside the chip.
    pub badge: bool,
}

impl ChipSize {
    /// In the composer's tray.
    pub const TRAY: Self = Self { height: 56.0, thumb: 48.0, tag_text: 11.0, tag_medium: false, name: (13.0, 22.0), meta: (12.0, 18.0), pad: (4.0, 8.0), radius: 6.0, width: Some(248.0), gap: 2.0, border: true, image: (48.0, 48.0), badge: false };
    /// Under a sent prompt.
    pub const SENT: Self = Self { height: 48.0, thumb: 32.0, tag_text: 9.0, tag_medium: true, name: (12.0, 16.0), meta: (11.0, 16.0), pad: (8.0, 12.0), radius: 8.0, width: None, gap: 0.0, border: false, image: (32.0, 32.0), badge: false };
    /// In the composer's tray at the wide classes (ChatAttach's `AttachChip`): 48 tall, a 64 × 48
    /// picture, as wide as the name up to 260.
    pub const WIDE: Self = Self { height: 48.0, thumb: 32.0, tag_text: 9.0, tag_medium: true, name: (12.0, 16.0), meta: (11.0, 16.0), pad: (8.0, 12.0), radius: 8.0, width: None, gap: 0.0, border: false, image: (64.0, 48.0), badge: true };
}

/// How an image attachment's picture is drawn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Thumb {
    /// The design's stand-in screenshot (a small dark Settings page), for the samples.
    Sample,
    /// The image file itself; GPUI decodes it off the UI thread and caches it.
    File(Arc<Path>),
    /// A tag drawn in place of a thumbnail (a video with no poster frame, or a missing/reading image).
    Fallback(SharedString),
}

/// One attachment, ready to draw: built once when the tray changes, not per frame.
#[derive(Clone, Debug)]
pub struct ChipModel {
    /// Its identity in the tray.
    pub id: AttachmentId,
    /// The file name.
    pub name: SharedString,
    /// The second line: size, "Reading · 2.4 MB", or the refusal.
    pub meta: SharedString,
    /// The type tag ("PDF", "¶"); none for an image, which shows `thumb`.
    pub tag: Option<SharedString>,
    /// An image's picture.
    pub thumb: Thumb,
    /// Refused: drawn in the alert colour with an alert outline.
    pub refused: bool,
    /// A sent image's caption ("settings-dark.png · 1.2 MB").
    pub caption: SharedString,
    /// Still being read: the wide chip shows its row of dots.
    pub reading: bool,
}

impl ChipModel {
    /// The chip for `attachment`, its picture from `thumb`.
    pub fn of(attachment: &Attachment, thumb: Thumb) -> Self {
        Self {
            id: attachment.id,
            name: attachment.name.to_string().into(),
            meta: attachment.meta().into(),
            tag: attachment.tag().map(SharedString::from),
            thumb,
            refused: attachment.refused(),
            caption: attachment.caption().into(),
            reading: attachment.state == State::Reading,
        }
    }

    fn image(&self) -> bool {
        self.tag.is_none()
    }

    fn shows_picture(&self) -> bool {
        self.tag.is_none() && !matches!(self.thumb, Thumb::Fallback(_))
    }
}

/// The tray above the prompt.
#[derive(Clone, Debug, Default)]
pub struct TrayModel {
    /// The chips, in order.
    pub chips: Rc<[ChipModel]>,
    /// The compact class: chips fill the width, one a row.
    pub compact: bool,
}

impl TrayModel {
    /// The model of `tray`; `thumb` gives each image its picture.
    pub fn of(tray: &Tray, thumb: impl Fn(AttachmentId) -> Thumb, compact: bool) -> Self {
        Self { chips: tray.items().iter().map(|a| ChipModel::of(a, thumb(a.id))).collect(), compact }
    }
}

/// Called with the attachment to take out of the tray.
pub type OnRemove = Rc<dyn Fn(AttachmentId, &mut Window, &mut App)>;

/// Called when a chip in the tray is clicked to preview it.
pub type OnPreview = Rc<dyn Fn(AttachmentId, &mut Window, &mut App)>;

/// Called with the menu row chosen.
pub type OnChoose = Rc<dyn Fn(MenuChoice, &mut Window, &mut App)>;

/// The tray: the chips in a wrap, 8 px apart, padded 8 8 0 inside the composer's border.
/// Draws nothing when the tray is empty.
pub fn tray(model: &TrayModel, on_remove: OnRemove, t: &Waffle) -> Option<Div> {
    tray_with_preview(model, on_remove, None, t)
}

/// [`tray`], with an optional preview callback when a ready chip is clicked.
pub fn tray_with_preview(model: &TrayModel, on_remove: OnRemove, on_preview: Option<OnPreview>, t: &Waffle) -> Option<Div> {
    if model.chips.is_empty() {
        return None;
    }
    let compact = model.compact;
    let tray = div().flex().flex_wrap();
    Some(if compact {
        tray.gap(px(8.0)).pt(px(8.0)).px(px(8.0)).children(model.chips.iter().map(|c| arriving(c, chip_interactive(c, ChipSize::TRAY, true, Some(on_remove.clone()), on_preview.clone(), t))))
    } else {
        // ChatAttach: chips 10 apart, padded 14 16 2, their badges reaching past the edge.
        tray.items_start().gap(px(10.0)).pt(px(14.0)).px(px(16.0)).pb(px(2.0)).children(model.chips.iter().map(|c| arriving(c, chip_interactive(c, ChipSize::WIDE, false, Some(on_remove.clone()), on_preview.clone(), t))))
    })
}

/// A chip landing in the tray: it rises in once, when it first shows (ChatAttach `ca-in`).
fn arriving(model: &ChipModel, chip: Stateful<Div>) -> gpui::AnimationElement<Stateful<Div>> {
    waffle::motion::Arrive::arrive(chip, SharedString::from(format!("chip-enter-{}", model.id.0)), waffle::motion::Enter::Row)
}

/// One attachment: the picture or type tag, the name over the meta line, and × when it can
/// be removed. A refused one has no fill and an alert outline. `full` fills the width (the
/// compact tray).
pub fn chip(model: &ChipModel, size: ChipSize, full: bool, on_remove: Option<OnRemove>, t: &Waffle) -> Stateful<Div> {
    chip_interactive(model, size, full, on_remove, None, t)
}

fn chip_interactive(model: &ChipModel, size: ChipSize, full: bool, on_remove: Option<OnRemove>, on_preview: Option<OnPreview>, t: &Waffle) -> Stateful<Div> {
    let ink = if model.refused { t.alert } else { t.ink };
    let muted = if model.refused { t.alert } else { t.muted };
    let picture = match (&model.tag, &model.thumb) {
        (Some(tag), _) | (None, Thumb::Fallback(tag)) => tag_box(tag.clone(), size, model.refused, t).into_any_element(),
        (None, thumb) => thumbnail(thumb, size.image.0, size.image.1, if size.badge { 6.0 } else { 4.0 }, t).into_any_element(),
    };
    let text = div()
        .flex()
        .flex_col()
        .min_w_0()
        .when(size.width.is_some() || full, |d| d.flex_1())
        .gap(px(size.gap))
        .child(
            div()
                .font_family(face::MONO)
                .text_size(px(size.name.0))
                .line_height(px(size.name.1))
                .text_color(ink)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(model.name.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(size.meta.0))
                .line_height(px(size.meta.1))
                .text_color(muted)
                .when(model.reading && size.badge, |d| d.child(reading_dots(6, t)))
                .child(model.meta.clone()),
        );
    let id = model.id;
    let can_preview = !model.refused && !model.reading;
    let base = div()
        .id(("attachment", model.id.0 as usize))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.0))
        .h(px(size.height))
        .pl(px(if size.badge && model.shows_picture() { 0.0 } else { size.pad.0 }))
        .pr(px(size.pad.1))
        .relative()
        .group("attachment-chip")
        .when(size.badge, |c| c.max_w(px(260.0)))
        .rounded(px(size.radius))
        .when(full, |c| c.w_full())
        .when_some(size.width.filter(|_| !full), |c, w| c.w(px(w)))
        .when(!model.refused, |c| c.bg(t.chip))
        .when(model.refused && size.badge, |c| c.bg(t.alert.opacity(0.05)))
        .when(size.border, |c| c.border_w(1.0).border_color(if model.refused { t.alert } else { gpui::transparent_black() }))
        .when_some(on_preview.filter(|_| can_preview), |c, preview| {
            c.cursor_pointer().on_click(move |_, window, cx| preview(id, window, cx))
        })
        .child(picture)
        .child(text)
        .when(model.refused && !size.border, |c| c.child(outline(size.radius, if size.badge { t.alert.opacity(0.3) } else { t.alert })));
    match on_remove {
        Some(on_remove) => {
            if size.badge {
                base.child(remove_badge(id, model.refused, on_remove, t))
            } else {
                base.child(remove_button(id, on_remove, t))
            }
        }
        None => base,
    }
}

/// A 1 px outline over its parent's edge that takes no room (the design's inset shadow).
fn outline(radius: f32, color: Hsla) -> Div {
    div().absolute().inset_0().rounded(px(radius)).border_w(1.0).border_color(color)
}

/// Reading's progress: ten 4 px dots, the first `done` filled, the rest rings.
fn reading_dots(done: usize, t: &Waffle) -> Div {
    div().flex().flex_none().gap(px(2.0)).children((0..10).map(move |i| {
        let dot = div().size(px(4.0)).rounded(px(2.0));
        if i < done {
            dot.bg(t.ink)
        } else {
            dot.border(px(0.8)).border_color(t.faint)
        }
    }))
}

/// The chip's ×: 28 wide, 16 px, muted until hovered.
fn remove_button(id: AttachmentId, on_remove: OnRemove, t: &Waffle) -> Stateful<Div> {
    let hover = t.ink;
    div()
        .id(("attachment-remove", id.0 as usize))
        .flex()
        .flex_none()
        .justify_center()
        .w(px(28.0))
        .text_size(px(16.0))
        .text_color(t.muted)
        .cursor_pointer()
        .hover(move |s| s.text_color(hover))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_remove(id, window, cx);
        })
        .child("×")
}

/// The wide chip's remove badge: a 20 px ink circle with a paper ×, 6 px out past the top-right
/// corner; it shows when the chip is hovered, and stays on a refused chip.
fn remove_badge(id: AttachmentId, always: bool, on_remove: OnRemove, t: &Waffle) -> Stateful<Div> {
    div()
        .id(("attachment-remove", id.0 as usize))
        .absolute()
        .top(px(-6.0))
        .right(px(-6.0))
        .flex()
        .items_center()
        .justify_center()
        .size(px(20.0))
        .rounded(px(10.0))
        .bg(t.ink)
        .text_color(t.paper)
        .text_size(px(14.0))
        .line_height(px(14.0))
        .cursor_pointer()
        .when(!always, |b| b.opacity(0.0).group_hover("attachment-chip", |s| s.opacity(1.0)).hover(|s| s.opacity(1.0)))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_remove(id, window, cx);
        })
        .child("×")
}

/// A type tag in a box: paper, a rule outline (alert when refused), DM Mono in muted.
fn tag_box(tag: SharedString, size: ChipSize, refused: bool, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size.thumb))
        .rounded(px(4.0))
        .border_w(1.0)
        .border_color(if refused { t.alert } else { t.rule })
        .bg(t.paper)
        .font_family(face::MONO)
        .text_size(px(size.tag_text))
        .when(size.tag_medium, |d| d.font_weight(FontWeight::MEDIUM))
        .text_color(if refused { t.alert } else { t.muted })
        .child(tag)
}

/// An image's picture, `w` × `h` with radius `r`: the file itself, or the stand-in.
fn thumbnail(thumb: &Thumb, w: f32, h: f32, r: f32, t: &Waffle) -> AnyElement {
    match thumb {
        Thumb::File(path) => img(path.clone()).w(px(w)).h(px(h)).rounded(px(r)).object_fit(ObjectFit::Cover).flex_none().into_any_element(),
        Thumb::Sample | Thumb::Fallback(_) => stand_in(w, h, r, t).into_any_element(),
    }
}

/// The design's stand-in screenshot: a dark Settings page in miniature (a title bar of text,
/// two lines, a button and the accent dot), drawn in the dark theme's own tokens so it reads
/// as a picture of the app in either theme. Placed by fractions of its size, as the design's.
fn stand_in(w: f32, h: f32, r: f32, t: &Waffle) -> Div {
    let dark = Waffle::new(Mode::Dark);
    let backdrop = Waffle::new(Mode::Light).ink;
    let bar = |x: f32, y: f32, bw: f32, bh: f32, color: Hsla| div().absolute().left(px(x)).top(px(y)).w(px(bw)).h(px(bh)).rounded(px(2.0)).bg(color);
    // The tray's 48 px chip draws the compact version (three bars and two buttons, as
    // ChatFluid); the larger pictures (the sent message, the veil) add the title strip.
    let base = div().relative().flex_none().overflow_hidden().w(px(w)).h(px(h)).rounded(px(r));
    if w <= ChipSize::TRAY.thumb {
        return base
            .bg(backdrop)
            .child(bar(6.0, 10.0, 26.0, 3.0, dark.ink))
            .child(bar(6.0, 18.0, 34.0, 3.0, dark.faint))
            .child(bar(6.0, 34.0, 18.0, 6.0, dark.ink))
            .child(bar(28.0, 34.0, 12.0, 6.0, dark.crit));
    }
    base.bg(dark.paper)
        .child(div().absolute().left_0().top_0().w(px(w)).h(px(h * 0.16)).bg(dark.chip))
        .child(bar(w * 0.1, h * 0.3, w * 0.45, 3.0, dark.ink))
        .child(bar(w * 0.1, h * 0.48, w * 0.7, 2.0, dark.faint))
        .child(bar(w * 0.1, h * 0.6, w * 0.6, 2.0, dark.faint))
        .child(bar(w * 0.1, h * 0.74, w * 0.3, h * 0.12, dark.ink))
        .child(div().absolute().right(px(w * 0.1)).top(px(h * 0.72)).w(px(w * 0.2)).h(px(h * 0.16)).rounded(px(8.0)).bg(Waffle::new(Mode::Light).crit))
        .child(outline(r, t.rule))
}

/// The + menu.
#[derive(Clone, Debug)]
pub struct MenuModel {
    /// The working folder's name, in "Reference a file in jev-switch…".
    pub folder: SharedString,
    /// The row under the keyboard (and first open): 0, 1 or 2.
    pub highlight: usize,
    /// macOS key hints (⌘U) or the others' (Ctrl U).
    pub mac: bool,
    /// The limits the upload row states.
    pub limits: Limits,
}

impl MenuModel {
    /// The menu over `folder`, the first row highlighted.
    pub fn new(folder: impl Into<SharedString>) -> Self {
        Self { folder: folder.into(), highlight: 0, mac: cfg!(target_os = "macos"), limits: Limits::DEFAULT }
    }

    /// The row highlighted after moving `by` rows (wrapping), as the arrow keys do.
    pub fn moved(&self, by: isize) -> usize {
        let n = MenuChoice::ALL.len() as isize;
        (self.highlight as isize + by).rem_euclid(n) as usize
    }

    /// The highlighted choice, for Enter.
    pub fn chosen(&self) -> MenuChoice {
        MenuChoice::ALL[self.highlight.min(MenuChoice::ALL.len() - 1)]
    }
}

/// The + menu's panel: 340 wide, pad 6, r 10, a faint outline on paper; each row a title, a
/// second line and its key hint. Place it with [`menu_above`].
pub fn attach_menu(model: &MenuModel, on_choose: OnChoose, t: &Waffle) -> Div {
    let hover = t.hover;
    div()
        .flex()
        .flex_col()
        .w(px(340.0))
        .p(px(6.0))
        .rounded(px(10.0))
        .border_w(1.0)
        .border_color(t.faint)
        .bg(t.paper)
        .children(MenuChoice::ALL.iter().enumerate().map(|(i, &choice)| {
            let on_choose = on_choose.clone();
            div()
                .id(("attach-menu", i))
                .flex()
                .items_center()
                .gap(px(12.0))
                .py(px(8.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .cursor_pointer()
                .when(i == model.highlight, |row| row.bg(hover))
                .hover(move |s| s.bg(hover))
                .on_click(move |_, window, cx| on_choose(choice, window, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_size(px(13.0)).line_height(px(20.0)).font_weight(FontWeight::MEDIUM).text_color(t.ink).child(choice.title(&model.folder)))
                        .child(div().text_size(px(11.0)).line_height(px(16.0)).text_color(t.muted).child(choice.detail(&model.limits))),
                )
                .child(div().font_family(face::MONO).text_size(px(11.0)).line_height(px(16.0)).text_color(t.faint).child(choice.key(model.mac)))
        }))
}

/// Puts `panel` above its parent's top-left corner, 8 px clear of it, over everything else:
/// put it in a relative box at the composer's top-left.
pub fn menu_above(panel: Div) -> impl IntoElement {
    deferred(anchored().position_mode(AnchoredPositionMode::Local).anchor(Anchor::BottomLeft).position(point(px(0.0), px(-8.0))).child(waffle::motion::Arrive::arrive(panel, "attach-menu-enter", waffle::motion::Enter::Menu { from_above: false }))).with_priority(1)
}

/// The drop target over the composer while files are dragged over the window: paper, the
/// composer's edge turned into a run of ink dots that march slowly round its corners, and the
/// count inside ("3 files · 4.1 MB", "join this message"). It fills its parent from 1 px
/// outside, so it covers the composer's border; the parent must be `relative()`. Without
/// `motion` (reduced motion) the dots stand still.
pub fn drop_target(incoming: &Incoming, motion: bool, t: &Waffle) -> Div {
    let ink = t.ink;
    let dots = move |phase: f32| canvas(|_, _, _| (), move |bounds, (), window, _| paint_dots(bounds, phase, ink, window)).absolute().inset_0();
    let edge = if motion {
        div().absolute().inset_0().with_animation("attach-drop-march", Animation::new(Duration::from_millis(1200)).repeat(), move |d, phase| d.child(dots(phase))).into_any_element()
    } else {
        dots(0.0).into_any_element()
    };
    div()
        .absolute()
        .top(px(-1.0))
        .left(px(-1.0))
        .right(px(-1.0))
        .bottom(px(-1.0))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .rounded(px(10.0))
        .bg(t.paper)
        .text_color(t.ink)
        .child(edge)
        .child(clip(18.0, t.ink))
        .child(div().text_size(px(15.0)).line_height(px(22.0)).font_weight(FontWeight::MEDIUM).child(incoming.headline()))
        .child(div().text_size(px(12.0)).text_color(t.muted).child(Incoming::DETAIL))
}

/// The dots' spacing along the edge and their diameter (the design's 0 9 dash, 2.6 px
/// round cap).
const DOT_STEP: f32 = 9.0;
const DOT: f32 = 2.6;
/// The drop target's corner radius.
const DROP_RADIUS: f32 = 10.0;

/// Ink dots every [`DOT_STEP`] px along the rounded edge, shifted by two steps over a cycle.
fn paint_dots(bounds: Bounds<Pixels>, phase: f32, ink: Hsla, window: &mut Window) {
    // The box is in device pixels, the dots in design pixels.
    let (w, h) = (waffle::unzoomed(f32::from(bounds.size.width)), waffle::unzoomed(f32::from(bounds.size.height)));
    let mut path = PathBuilder::fill();
    for (x, y) in edge_dots(w, h, DROP_RADIUS, DOT_STEP, phase * 2.0 * DOT_STEP) {
        let r = DOT / 2.0;
        let c = point(bounds.origin.x + px(x), bounds.origin.y + px(y));
        path.move_to(point(c.x + px(r), c.y));
        path.arc_to(point(px(r), px(r)), px(0.0), false, true, point(c.x - px(r), c.y));
        path.arc_to(point(px(r), px(r)), px(0.0), false, true, point(c.x + px(r), c.y));
        path.close();
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}

/// Points every `step` px along a `w` × `h` rounded rectangle's outline (radius `r`),
/// clockwise from where the top edge leaves the top-left corner, shifted `offset` px along.
fn edge_dots(w: f32, h: f32, r: f32, step: f32, offset: f32) -> Vec<(f32, f32)> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let (sx, sy) = ((w - 2.0 * r).max(0.0), (h - 2.0 * r).max(0.0));
    let arc = std::f32::consts::FRAC_PI_2 * r;
    let total = 2.0 * (sx + sy) + 4.0 * arc;
    if total <= 0.0 || step <= 0.0 {
        return Vec::new();
    }
    // A dot every `step` from the start, as an SVG dash of "0 step" does: where the run
    // closes, the last gap is shorter.
    let start = offset.rem_euclid(step);
    let n = ((total - start) / step).ceil().max(0.0) as usize;
    let gap = step;
    let corner = |cx: f32, cy: f32, from: f32, along: f32| {
        let a = from + along / r.max(f32::EPSILON);
        (cx + r * a.cos(), cy + r * a.sin())
    };
    use std::f32::consts::{FRAC_PI_2, PI};
    (0..n)
        .map(|i| {
            let mut s = start + i as f32 * gap;
            // Top edge, then each corner and edge clockwise.
            if s < sx {
                return (r + s, 0.0);
            }
            s -= sx;
            if s < arc {
                return corner(w - r, r, -FRAC_PI_2, s);
            }
            s -= arc;
            if s < sy {
                return (w, r + s);
            }
            s -= sy;
            if s < arc {
                return corner(w - r, h - r, 0.0, s);
            }
            s -= arc;
            if s < sx {
                return (w - r - s, h);
            }
            s -= sx;
            if s < arc {
                return corner(r, h - r, FRAC_PI_2, s);
            }
            s -= arc;
            if s < sy {
                return (0.0, h - r - s);
            }
            s -= sy;
            corner(r, r, PI, s.min(arc))
        })
        .collect()
}

/// The paperclip, drawn at `size` (the design's 16 px glyph, scaled), stroke 1.4.
pub(crate) fn clip(size: f32, color: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, (), window, _| {
        let k = size / 16.0;
        let o = bounds.origin;
        let at = |x: f32, y: f32| point(o.x + px(x * k), o.y + px(y * k));
        let rad = |r: f32| point(px(r * k), px(r * k));
        let mut p = PathBuilder::stroke(px(1.4 * k));
        // M10.5 4.5 5.6 9.4 a1.5 1.5 0 0 0 2.1 2.1 l5-5 a3 3 0 0 0-4.2-4.2 l-5 5
        // a4.5 4.5 0 0 0 6.4 6.4 L14 9.6
        p.move_to(at(10.5, 4.5));
        p.line_to(at(5.6, 9.4));
        p.arc_to(rad(1.5), px(0.0), false, false, at(7.7, 11.5));
        p.line_to(at(12.7, 6.5));
        p.arc_to(rad(3.0), px(0.0), false, false, at(8.5, 2.3));
        p.line_to(at(3.5, 7.3));
        p.arc_to(rad(4.5), px(0.0), false, false, at(9.9, 13.7));
        p.line_to(at(14.0, 9.6));
        if let Ok(path) = p.build() {
            window.paint_path(path, color);
        }
    })
    .flex_none()
    .size(px(size))
}

/// The veil over the conversation while files are dragged over the window: the column dims to
/// paper at 82% and says what it takes ("Drop to attach", the limits). A drop anywhere on
/// the column lands in the composer. Fills its parent; the parent must be `relative()`.
pub fn drop_veil(limits: &Limits, t: &Waffle) -> Div {
    let tag = |ext: &'static str| tag_box(ext.into(), ChipSize::SENT, false, t);
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .px(px(24.0))
        .bg(t.paper.opacity(0.82))
        .child(div().flex().gap(px(10.0)).mb(px(6.0)).child(stand_in(72.0, 52.0, 6.0, t)).child(tag("CSS")).child(tag("PDF")))
        .child(div().font_family(face::SERIF).text_size(px(40.0)).line_height(px(44.0)).text_color(t.ink).child(Incoming::TITLE))
        .child(div().text_size(px(13.0)).line_height(px(17.0)).text_color(t.muted).text_center().child(limits.describe()))
}

/// What a sent message carries, under its prompt.
#[derive(Clone, Debug, Default)]
pub struct SentModel {
    /// The attachments, in order.
    pub items: Rc<[ChipModel]>,
}

impl SentModel {
    /// The model of `sent`; `thumb` gives each image its picture.
    pub fn of(sent: &[Attachment], thumb: impl Fn(AttachmentId) -> Thumb) -> Self {
        Self { items: sent.iter().map(|a| ChipModel::of(a, thumb(a.id))).collect() }
    }
}

/// Sent attachments in a wrap, 10 px apart: images as 160 × 104 pictures over their caption,
/// everything else as a chip without its ×.
pub fn sent(model: &SentModel, t: &Waffle) -> Div {
    div().flex().flex_wrap().items_start().gap(px(10.0)).children(model.items.iter().map(|c| {
        if c.image() {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(thumbnail(&c.thumb, 160.0, 104.0, 6.0, t))
                .child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(t.muted).child(c.caption.clone()))
                .into_any_element()
        } else {
            chip(c, ChipSize::SENT, false, None, t).into_any_element()
        }
    }))
}

/// Makes `element` take files dragged in from outside the app: `on_over` runs as they move
/// over it (with their paths; it fires on every move, so keep it cheap and only notify when
/// the count changes), `on_drop` when they are let go.
pub fn accept_files<E: InteractiveElement>(
    element: E,
    on_over: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static,
    on_drop: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static,
) -> E {
    element
        .on_drag_move::<ExternalPaths>(move |event, window, cx| {
            let paths = event.drag(cx).paths().to_vec();
            on_over(&paths, window, cx);
        })
        .on_drop::<ExternalPaths>(move |paths, window, cx| on_drop(paths.paths(), window, cx))
}

/// Whether a drag is still going on over the window: GPUI ends it when the files leave the
/// window or are dropped, so the screen hides the veil when this turns false.
pub fn dragging(cx: &App) -> bool {
    cx.has_active_drag()
}

/// What [`AttachTray::take_for_send`] hands over: the attachments, and what the sent
/// message shows of them.
#[derive(Clone, Debug)]
pub struct Sending {
    /// The attachments, in order.
    pub attachments: Vec<Outgoing>,
    /// The sent message's attachments, ready to draw with [`sent`].
    pub shown: SentModel,
}

/// What the attach view tells the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum TrayEvent {
    /// The tray changed: the composer's `attachments` and `note` follow it
    /// ([`AttachTray::tray`]).
    Changed,
    /// A ready chip was clicked: open the preview overlay on `items` at `index`.
    Preview {
        /// The previewable files in the tray, in order.
        items: Vec<MediaItem>,
        /// Which item in `items` was clicked.
        index: usize,
    },
}

/// The tray of pending attachments as a view, for the composer's tray slot: it owns the
/// [`Tray`], reads each file on the background executor through its [`Reader`], keeps where
/// each attachment's content is, and draws the chips. Its model is rebuilt when the tray
/// changes, never per frame.
pub struct AttachTray {
    tray: Tray,
    sources: Vec<(AttachmentId, Source)>,
    pending_images: Vec<(AttachmentId, gpui::Image)>,
    model: TrayModel,
    reader: Arc<dyn Reader<Location = PathBuf>>,
    theme: Option<Mode>,
}

impl EventEmitter<TrayEvent> for AttachTray {}

impl AttachTray {
    /// A view of `tray` that reads files through `reader`. Images already in `tray` (the
    /// samples) draw the design's stand-in picture.
    pub fn new(tray: Tray, reader: Arc<dyn Reader<Location = PathBuf>>) -> Self {
        let mut view = Self {
            tray,
            sources: Vec::new(),
            pending_images: Vec::new(),
            model: TrayModel::default(),
            reader,
            theme: None,
        };
        view.rebuild();
        view
    }

    /// Swaps in `tray` whole (the design's samples); nothing of the old one is kept.
    pub fn replace(&mut self, tray: Tray, cx: &mut Context<Self>) {
        self.tray = tray;
        self.sources.clear();
        self.pending_images.clear();
        self.changed(cx);
    }

    /// Empties the tray without sending.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if self.tray.is_empty() && self.sources.is_empty() && self.pending_images.is_empty() {
            return;
        }
        self.tray = Tray::new(*self.tray.limits());
        self.sources.clear();
        self.pending_images.clear();
        self.changed(cx);
    }

    /// The sources of attachments currently in the tray, in order (for keeping pending
    /// attachments across session switches and window reopens).
    pub fn snapshot(&self) -> Vec<Source> {
        self.tray
            .items()
            .iter()
            .filter_map(|att| self.sources.iter().find(|(id, _)| *id == att.id).map(|(_, src)| src.clone()))
            .collect()
    }

    /// Restores previously snapshotted sources into the tray.
    pub fn restore(&mut self, sources: &[Source], cx: &mut Context<Self>) {
        let mut paths = Vec::new();
        for source in sources {
            match source {
                Source::File(path) => paths.push(path.to_path_buf()),
                Source::Pasted(text) => {
                    if !paths.is_empty() {
                        self.add_paths(&paths, cx);
                        paths.clear();
                    }
                    self.paste(text, cx);
                }
                Source::Reference(path) => {
                    if !paths.is_empty() {
                        self.add_paths(&paths, cx);
                        paths.clear();
                    }
                    self.reference(path, cx);
                }
            }
        }
        if !paths.is_empty() {
            self.add_paths(&paths, cx);
        }
    }

    /// The tray, for the composer's model and for sending.
    pub fn tray(&self) -> &Tray {
        &self.tray
    }

    /// One chip a row at full width (the compact class), or 248 px chips in a wrap.
    pub fn set_compact(&mut self, compact: bool, cx: &mut Context<Self>) {
        if self.model.compact != compact {
            self.model.compact = compact;
            cx.notify();
        }
    }

    /// The light or dark it draws in (`None`: the window's).
    pub fn set_theme(&mut self, theme: Option<Mode>, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// Adds the files at `paths` (dropped, picked by Upload, or pasted) and reads each in the
    /// background; nothing touches the disk on the UI thread. Already-attached paths are skipped.
    pub fn add_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let mut added = false;
        for path in paths {
            if self.sources.iter().any(|(_, src)| matches!(src, Source::File(existing) if existing.as_ref() == path.as_path())) {
                continue;
            }
            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
            let id = self.tray.begin(name);
            self.sources.push((id, Source::File(Arc::from(path.as_path()))));
            if self.tray.items().iter().any(|a| a.id == id && a.state == State::Reading) {
                self.probe_path(id, path.clone(), cx);
            }
            added = true;
        }
        if added {
            self.changed(cx);
        }
    }

    /// Adds a clipboard image (a screenshot or copied picture), staging it to disk off the UI
    /// thread and converting unsupported formats (such as TIFF or BMP) to PNG.
    pub fn add_image(&mut self, image: gpui::Image, cx: &mut Context<Self>) {
        let name = clipboard_image_name(image.format());
        let size = Bytes(u64::try_from(image.bytes().len()).unwrap_or(u64::MAX));
        let id = self.tray.begin_image(name, size);
        if self.tray.items().iter().any(|a| a.id == id && a.state == State::Reading) {
            self.stage_image(id, image, cx);
        } else {
            self.pending_images.push((id, image));
        }
        self.changed(cx);
    }

    /// Adds `text` pasted from the clipboard.
    pub fn paste(&mut self, text: &str, cx: &mut Context<Self>) {
        let lines = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
        let id = self.tray.paste(lines, Bytes(text.len() as u64));
        self.sources.push((id, Source::Pasted(Arc::from(text))));
        self.changed(cx);
    }

    /// Adds a reference to `path` in the working folder.
    pub fn reference(&mut self, path: &str, cx: &mut Context<Self>) {
        let id = self.tray.reference(path);
        self.sources.push((id, Source::Reference(Arc::from(path))));
        self.changed(cx);
    }

    /// Takes `id` out of the tray, and starts reading any waiting attachments admitted into
    /// the newly freed slot.
    pub fn remove(&mut self, id: AttachmentId, cx: &mut Context<Self>) {
        let (removed, admitted) = self.tray.remove_admitting(id);
        if !removed {
            return;
        }
        self.sources.retain(|(s, _)| *s != id);
        self.pending_images.retain(|(s, _)| *s != id);
        for admitted_id in admitted {
            if let Some(pos) = self.pending_images.iter().position(|(s, _)| *s == admitted_id) {
                let (_, image) = self.pending_images.swap_remove(pos);
                self.stage_image(admitted_id, image, cx);
            } else if let Some((_, Source::File(path))) = self.sources.iter().find(|(s, _)| *s == admitted_id) {
                self.probe_path(admitted_id, path.to_path_buf(), cx);
            }
        }
        self.changed(cx);
    }

    /// Empties the tray into the message being sent, when it may be sent: each attachment
    /// with where its content is, and the model of what the sent message shows.
    pub fn take_for_send(&mut self, has_draft: bool, cx: &mut Context<Self>) -> Option<Sending> {
        let sent = self.tray.take_for_send(has_draft)?;
        let shown = SentModel::of(&sent, |id| sent.iter().find(|a| a.id == id).map_or(Thumb::Sample, |a| self.thumb_for(a)));
        let mut sources = std::mem::take(&mut self.sources);
        self.pending_images.clear();
        let attachments = sent
            .into_iter()
            .map(|attachment| {
                let source = sources.iter().position(|(id, _)| *id == attachment.id).map(|i| sources.swap_remove(i).1);
                Outgoing { attachment, source }
            })
            .collect();
        self.changed(cx);
        Some(Sending { attachments, shown })
    }

    fn probe_path(&self, id: AttachmentId, path: PathBuf, cx: &mut Context<Self>) {
        let reader = self.reader.clone();
        cx.spawn(async move |this, cx| {
            let result: Result<Probe, ReadError> = cx.background_spawn(async move { reader.probe(&path) }).await;
            let _ = this.update(cx, |view, cx| {
                if view.tray.probed(id, result) {
                    view.changed(cx);
                }
            });
        })
        .detach();
    }

    fn stage_image(&self, id: AttachmentId, image: gpui::Image, cx: &mut Context<Self>) {
        let svg = cx.svg_renderer();
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { stage_clipboard_image(&image, svg) }).await;
            let _ = this.update(cx, |view, cx| match result {
                Ok((path, probe)) => {
                    if view.tray.probed(id, Ok(probe)) {
                        view.sources.retain(|(s, _)| *s != id);
                        view.sources.push((id, Source::File(Arc::from(path.as_path()))));
                        view.changed(cx);
                    }
                }
                Err(error) => {
                    if view.tray.probed(id, Err(error)) {
                        view.changed(cx);
                    }
                }
            });
        })
        .detach();
    }

    /// Opens the preview overlay for the clicked ready chip.
    fn preview(&mut self, id: AttachmentId, cx: &mut Context<Self>) {
        let Some(clicked) = self.tray.items().iter().find(|a| a.id == id && a.state == State::Ready) else {
            return;
        };
        let Some((_, source)) = self.sources.iter().find(|(s, _)| *s == id).cloned() else {
            return;
        };
        match source {
            Source::File(_) => {
                let mut items = Vec::new();
                let mut index = None;
                for att in self.tray.items().iter().filter(|a| a.state == State::Ready) {
                    let Some((_, Source::File(path))) = self.sources.iter().find(|(s, _)| *s == att.id) else {
                        continue;
                    };
                    if att.id == id {
                        index = Some(items.len());
                    }
                    let mut item = MediaItem::new(Arc::clone(path), None);
                    item.name = Arc::clone(&att.name);
                    item.facts.size = att.size;
                    items.push(item);
                }
                if let Some(index) = index {
                    cx.emit(TrayEvent::Preview { items, index });
                }
            }
            Source::Pasted(text) => {
                let name = Arc::clone(&clicked.name);
                let size = clicked.size;
                let lines = match clicked.content {
                    Content::Pasted { lines } => Some(lines),
                    _ => None,
                };
                cx.spawn(async move |this, cx| {
                    let staged = cx.background_spawn(async move { stage_pasted_preview(&text) }).await;
                    if let Some(path) = staged {
                        let item = MediaItem {
                            name,
                            path: Arc::from(path.as_path()),
                            kind: MediaKind::Code,
                            facts: Facts { size, lines, ..Facts::default() },
                            broken: None,
                            sent: None,
                        };
                        let _ = this.update(cx, |_, cx| {
                            cx.emit(TrayEvent::Preview { items: vec![item], index: 0 });
                        });
                    }
                })
                .detach();
            }
            Source::Reference(_) => {}
        }
    }

    /// An attachment's picture: its file when ready and an image, the stand-in for a sample, or
    /// its extension tag when a thumbnail cannot be drawn (refused images, videos without posters).
    fn thumb_for(&self, attachment: &Attachment) -> Thumb {
        if self.sources.is_empty() && self.pending_images.is_empty() {
            return Thumb::Sample;
        }
        if attachment.content == Content::Image && attachment.state == State::Ready {
            if let Some((_, Source::File(path))) = self.sources.iter().find(|(s, _)| *s == attachment.id) {
                return Thumb::File(path.clone());
            }
        }
        Thumb::Fallback(attachment.fallback_tag().into())
    }

    fn rebuild(&mut self) {
        let compact = self.model.compact;
        self.model = TrayModel::of(
            &self.tray,
            |id| self.tray.items().iter().find(|a| a.id == id).map_or(Thumb::Sample, |a| self.thumb_for(a)),
            compact,
        );
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.rebuild();
        cx.emit(TrayEvent::Changed);
        cx.notify();
    }
}

impl Render for AttachTray {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.theme, window);
        let remove_this = cx.entity().downgrade();
        let on_remove: OnRemove = Rc::new(move |id, _, cx| {
            let _ = remove_this.update(cx, |view, cx| view.remove(id, cx));
        });
        let preview_this = cx.entity().downgrade();
        let on_preview: OnPreview = Rc::new(move |id, _, cx| {
            let _ = preview_this.update(cx, |view, cx| view.preview(id, cx));
        });
        tray_with_preview(&self.model, on_remove, Some(on_preview), &t).unwrap_or_else(div)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_run_round_the_edge_evenly() {
        let dots = edge_dots(100.0, 50.0, 10.0, 9.0, 0.0);
        let perimeter = 2.0 * (80.0 + 30.0) + 2.0 * std::f32::consts::PI * 10.0;
        assert_eq!(dots.len(), (perimeter / 9.0).ceil() as usize);
        assert_eq!(dots[1], (19.0, 0.0), "a dot every 9 px");
        for &(x, y) in &dots {
            assert!((-0.01..=100.01).contains(&x) && (-0.01..=50.01).contains(&y), "({x}, {y}) inside the box");
        }
        assert_eq!(dots[0], (10.0, 0.0), "starts where the top edge leaves the corner");
        assert!(edge_dots(0.0, 0.0, 10.0, 9.0, 0.0).is_empty());
    }

    #[test]
    fn marching_wraps_round() {
        let a = edge_dots(100.0, 50.0, 10.0, 9.0, 0.0);
        let b = edge_dots(100.0, 50.0, 10.0, 9.0, 18.0);
        assert!((a[0].0 - b[0].0).abs() < 0.01 && (a[0].1 - b[0].1).abs() < 0.01, "two steps on lands on the same dots");
        let c = edge_dots(100.0, 50.0, 10.0, 9.0, 4.5);
        assert_eq!(c[0], (14.5, 0.0), "half a step on, half a step along");
    }

    #[test]
    fn the_menu_wraps_with_the_arrows() {
        let menu = MenuModel::new("jev-switch");
        assert_eq!(menu.moved(-1), 2);
        assert_eq!(menu.moved(1), 1);
        assert_eq!(MenuModel { highlight: 2, ..menu.clone() }.moved(1), 0);
        assert_eq!(menu.chosen(), MenuChoice::Upload);
    }
}
