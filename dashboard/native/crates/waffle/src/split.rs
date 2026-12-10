//! The splitter (spec: "Splitters"): a focusable handle on the edge between two panels that
//! resizes the side panel. Drag it, drag 48 px past the minimum to fold the panel away,
//! double-click to go back to the design's width, ← / → move it 16 px (Shift 64), Home and
//! End go to the limits, Enter folds and brings back. A folded panel leaves a 16 px tab on its
//! edge; a click or Enter brings the panel back.
//!
//! The rules are plain arithmetic ([`Limits`], [`Stored`]), tested without a window. The
//! [`Splitter`] view only draws the handle in its state and turns the pointer and the keys into
//! [`SplitEvent`]s: the screen that owns the panel keeps its remembered width ([`Stored`]),
//! lays the panels out and places the handle with [`place`].

use std::time::Duration;

use gpui::{
    canvas, div, prelude::*, App, Context, CursorStyle, Div, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString, Task, Window,
};
use crate::zoom::Borders;
use crate::zoom::px;

use crate::theme::Waffle;

/// The handle's hit area, straddling the panel's edge (half on each side).
pub const HIT: f32 = 8.0;
/// A folded panel's tab: its width, its height and how far down the edge it sits.
pub const TAB: (f32, f32, f32) = (16.0, 40.0, 24.0);
/// The grip drawn in the middle of the handle on hover, focus and drag.
pub const GRIP: (f32, f32) = (4.0, 32.0);
/// ← / → move the handle by this much.
pub const KEY_STEP: f32 = 16.0;
/// Shift + ← / → move it by this much.
pub const KEY_STEP_BIG: f32 = 64.0;
/// How far past the minimum a drag goes before the panel folds away.
pub const FOLD_PAST: f32 = 48.0;
/// A press moves this far before it counts as a drag (so a click never nudges the width).
pub const DRAG_SLOP: f32 = 3.0;
/// The hover look waits this long, so passing the pointer over the edge never flashes it.
pub const HOVER_DELAY: Duration = Duration::from_millis(120);
/// How long after the last change a remembered width is worth writing (one write for a burst
/// of keys or a drag).
pub const PERSIST_DELAY: Duration = Duration::from_millis(250);

/// A resizable panel's limits in px, and whether dragging past the minimum folds it away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// The narrowest it gets while shown.
    pub min: f32,
    /// The widest it gets, room allowing.
    pub max: f32,
    /// Dragging 48 px past `min` (or Enter) folds it away.
    pub folds: bool,
}

/// Which side of its handle the panel lies on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Edge {
    /// The panel is left of the handle: moving the handle right grows it.
    Start,
    /// The panel is right of the handle: moving the handle left grows it.
    End,
}

/// The panel as its handle sees it: a width, or folded away (keeping the width it comes back
/// to).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    /// The width in px.
    pub width: f32,
    /// Folded away.
    pub folded: bool,
}

/// A key the handle answers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    /// ←.
    Left,
    /// →.
    Right,
    /// Home: the minimum.
    Home,
    /// End: the widest it may be now.
    End,
    /// Enter: folds and brings back.
    Enter,
}

impl Key {
    /// The key GPUI names `key` ("left", "home", …), if the handle answers it.
    pub fn parse(key: &str) -> Option<Self> {
        match key {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "home" => Some(Self::Home),
            "end" => Some(Self::End),
            "enter" => Some(Self::Enter),
            _ => None,
        }
    }
}

/// `value` inside `[min, max]` in whole px (a `max` below `min` gives `min`).
pub fn clamp_width(value: f32, min: f32, max: f32) -> f32 {
    value.min(max).max(min).round()
}

impl Limits {
    /// The widest the panel may be now: its own max, and no more than the `room` it has.
    pub fn max_now(&self, room: f32) -> f32 {
        self.min.max(self.max.min(room.floor()))
    }

    /// The panel while its handle is dragged `delta` px (rightwards positive) from where the
    /// drag began at `start`, with `max` the widest it may be. A drag that began folded
    /// starts from zero.
    pub fn drag(&self, start: Split, delta: f32, edge: Edge, max: f32) -> Split {
        let from = if start.folded { 0.0 } else { start.width };
        let raw = from + if edge == Edge::Start { delta } else { -delta };
        if self.folds && raw < self.min - FOLD_PAST {
            return Split { width: start.width, folded: true };
        }
        Split { width: clamp_width(raw, self.min, max), folded: false }
    }

    /// The panel after `key` (with Shift when `shift`) on its handle, or `None` when the key
    /// changes nothing the handle owns.
    pub fn key(&self, state: Split, key: Key, shift: bool, edge: Edge, max: f32) -> Option<Split> {
        let step = if shift { KEY_STEP_BIG } else { KEY_STEP };
        match key {
            Key::Left | Key::Right => {
                let grow = (key == Key::Right) == (edge == Edge::Start);
                if state.folded {
                    return Some(if grow { Split { width: self.min, folded: false } } else { state });
                }
                let next = state.width + if grow { step } else { -step };
                Some(Split { width: clamp_width(next, self.min, max), folded: false })
            }
            Key::Home => Some(Split { width: self.min, folded: false }),
            Key::End => Some(Split { width: clamp_width(max, self.min, max), folded: false }),
            Key::Enter => self.folds.then_some(Split { width: state.width, folded: !state.folded }),
        }
    }

    /// The width the panel shows: its remembered width brought inside its limits and the
    /// `room` it has now, else `default` (the design's fluid width).
    pub fn shown(&self, stored: Stored, default: f32, room: f32) -> f32 {
        stored.width.map_or(default, |width| clamp_width(width, self.min, self.max_now(room)))
    }
}

/// A panel's remembered size: what the user chose, kept across window sizes and restarts.
/// `width: None` is the design's default; a narrower window shows less without forgetting
/// the width, so a wider one gets it back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stored {
    /// The chosen width, or `None` for the design's.
    pub width: Option<f32>,
    /// Folded away.
    pub folded: bool,
}

impl Stored {
    /// What to remember after the handle moved to `next` from a panel showing `shown` px.
    /// Folding away and bringing back keep the remembered width (a default stays the
    /// default); only a new width replaces it.
    pub fn next(self, shown: f32, next: Split) -> Self {
        let width = if !next.folded && next.width != shown { Some(next.width) } else { self.width };
        Self { width, folded: next.folded }
    }

    /// Back to the design's width, shown (double-click).
    pub fn reset() -> Self {
        Self::default()
    }
}

/// What the handle looks like.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Look {
    /// Invisible: the panel's own 1 px rule shows the edge.
    Rest,
    /// A 2 px rule line and a faint 4 × 32 grip, after the hover delay.
    Hover,
    /// Line and grip in ink: focused from the keyboard, or dragging.
    Active,
    /// The panel is folded away: the tab on its edge.
    Folded,
}

impl Look {
    /// The look for a handle in these states.
    pub fn of(folded: bool, dragging: bool, focus_visible: bool, hover_shown: bool) -> Self {
        match (folded, dragging || focus_visible, hover_shown) {
            (true, _, _) => Self::Folded,
            (false, true, _) => Self::Active,
            (false, false, true) => Self::Hover,
            (false, false, false) => Self::Rest,
        }
    }
}

/// What the handle asks of the screen that owns the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitEvent {
    /// Show the panel at `split`; `done` is false while a drag is still moving (remember the
    /// width, but write it only once done).
    Changed {
        /// The panel's new state.
        split: Split,
        /// The change is finished (a key, a click on the tab, the end of a drag).
        done: bool,
    },
    /// Double-click: back to the design's width.
    Reset,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    x: f32,
    start: Split,
    moved: bool,
    last: Split,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Hover {
    Out,
    Waiting,
    Shown,
}

/// The handle on one panel's edge. The owner tells it each layout what the panel shows
/// ([`Splitter::set_frame`]) and listens for [`SplitEvent`]s.
pub struct Splitter {
    limits: Limits,
    edge: Edge,
    label: SharedString,
    frame: Split,
    max: f32,
    tokens: Waffle,
    focus: FocusHandle,
    drag: Option<Drag>,
    hover: Hover,
    hover_timer: Option<Task<()>>,
    pinned: Option<Look>,
}

impl EventEmitter<SplitEvent> for Splitter {}

impl Focusable for Splitter {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Splitter {
    /// A handle for the panel named `label` ("Sessions column"), lying on `edge` of it.
    pub fn new(limits: Limits, edge: Edge, label: impl Into<SharedString>, tokens: Waffle, cx: &mut Context<Self>) -> Self {
        Self {
            limits,
            edge,
            label: label.into(),
            frame: Split { width: limits.min, folded: false },
            max: limits.max,
            tokens,
            focus: cx.focus_handle().tab_stop(true),
            drag: None,
            hover: Hover::Out,
            hover_timer: None,
            pinned: None,
        }
    }

    /// What the panel shows now and the widest it may be (its room), with the tokens to draw
    /// in. Changes nothing on screen until the owner draws again.
    pub fn set_frame(&mut self, frame: Split, max: f32, tokens: Waffle) {
        self.frame = frame;
        self.max = max;
        self.tokens = tokens;
    }

    /// The name a screen reader reads: "Resize sessions column".
    pub fn name(&self) -> String {
        let mut chars = self.label.chars();
        let first: String = chars.next().map(|c| c.to_lowercase().collect()).unwrap_or_default();
        format!("Resize {first}{}", chars.as_str())
    }

    /// Draws the handle in `look` whatever the pointer and focus do (`None` goes back to
    /// following them): for the design's state sheet and previews.
    pub fn pin(&mut self, look: Option<Look>) {
        self.pinned = look;
    }

    /// Dragging now.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    fn look(&self, window: &Window) -> Look {
        if let Some(look) = self.pinned {
            return look;
        }
        let focus_visible = self.focus.is_focused(window) && window.last_input_was_keyboard();
        Look::of(self.frame.folded, self.drag.is_some(), focus_visible, self.hover == Hover::Shown)
    }

    fn hovered(&mut self, over: bool, cx: &mut Context<Self>) {
        if !over {
            self.hover = Hover::Out;
            self.hover_timer = None;
            cx.notify();
            return;
        }
        if self.hover != Hover::Out {
            return;
        }
        self.hover = Hover::Waiting;
        self.hover_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOVER_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                if this.hover == Hover::Waiting {
                    this.hover = Hover::Shown;
                    cx.notify();
                }
            });
        }));
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if event.click_count == 2 && !self.frame.folded {
            self.drag = None;
            cx.emit(SplitEvent::Reset);
            return;
        }
        let x = crate::zoom::unzoomed(f32::from(event.position.x));
        self.drag = Some(Drag { x, start: self.frame, moved: false, last: self.frame });
        cx.notify();
    }

    fn moved(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.as_mut() else { return };
        let delta = x - drag.x;
        if !drag.moved && delta.abs() < DRAG_SLOP {
            return;
        }
        drag.moved = true;
        drag.last = self.limits.drag(drag.start, delta, self.edge, self.max);
        let split = drag.last;
        cx.emit(SplitEvent::Changed { split, done: false });
    }

    fn released(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        if drag.moved {
            cx.emit(SplitEvent::Changed { split: drag.last, done: true });
        } else if self.frame.folded {
            cx.emit(SplitEvent::Changed { split: Split { width: self.frame.width, folded: false }, done: true });
        }
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.control || keys.modifiers.alt || keys.modifiers.platform {
            return;
        }
        let Some(key) = Key::parse(&keys.key) else { return };
        if let Some(split) = self.limits.key(self.frame, key, keys.modifiers.shift, self.edge, self.max) {
            cx.stop_propagation();
            cx.emit(SplitEvent::Changed { split, done: true });
            cx.notify();
        }
    }

    /// While dragging, follows the pointer over the whole window, not only the 8 px handle.
    fn follow(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.drag?;
        let this = cx.entity().downgrade();
        Some(
            canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    window.set_window_cursor_style(CursorStyle::ResizeColumn);
                    let moving = this.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase.bubble() {
                            let x = crate::zoom::unzoomed(f32::from(event.position.x));
                            let _ = moving.update(cx, |this, cx| this.moved(x, cx));
                        }
                    });
                    let ending = this.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase.bubble() && event.button == MouseButton::Left {
                            let _ = ending.update(cx, |this, cx| this.released(cx));
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        )
    }
}

impl Render for Splitter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.tokens;
        let look = self.look(window);
        let follow = self.follow(cx);
        let area = div()
            .id(SharedString::from(self.name()))
            .track_focus(&self.focus)
            .relative()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .on_hover(cx.listener(|this, over: &bool, _, cx| this.hovered(*over, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_key_down(cx.listener(Self::key_down))
            .children(follow);
        if look == Look::Folded {
            return tab(area, self.edge, self.focus.is_focused(window) && window.last_input_was_keyboard(), &t);
        }
        let (line, grip) = match look {
            Look::Rest | Look::Folded => (None, None),
            Look::Hover => (Some(t.rule), Some(t.faint)),
            Look::Active => (Some(t.ink), Some(t.ink)),
        };
        area.w(px(HIT))
            .justify_center()
            .cursor(CursorStyle::ResizeColumn)
            .children(line.map(|c| div().absolute().top_0().bottom_0().left(px(HIT / 2.0 - 1.0)).w(px(2.0)).bg(c)))
            .children(grip.map(|c| div().relative().w(px(GRIP.0)).h(px(GRIP.1)).rounded(px(14.0)).bg(c)))
            .into_any_element()
    }
}

/// The folded panel's tab: paper, a rule border open on the panel's side, a muted chevron
/// pointing the way the panel comes back.
fn tab(area: gpui::Stateful<Div>, edge: Edge, focus_visible: bool, t: &Waffle) -> gpui::AnyElement {
    let (w, h, top) = TAB;
    let border = if focus_visible { t.ink } else { t.rule };
    let chip = div()
        .group("split-tab")
        .w(px(w))
        .h(px(h))
        .flex()
        .items_center()
        .justify_center()
        .bg(t.paper)
        .border_w(1.0)
        .border_color(border)
        .text_size(px(12.0))
        .text_color(if focus_visible { t.ink } else { t.muted })
        .hover(|s| s.bg(t.hover).text_color(t.ink));
    let chip = match edge {
        Edge::Start => chip.border_l_0().rounded_r(px(4.0)).child("›"),
        Edge::End => chip.border_r_0().rounded_l(px(4.0)).child("‹"),
    };
    area.w(px(w)).pt(px(top)).cursor_pointer().child(chip).into_any_element()
}

/// The handle placed on a panel edge `x` px from the left of the panels' row: its hit area
/// straddles the edge, or, folded, its tab lies outside the folded panel. Draw it after the
/// panels so it sits on top of them.
pub fn place(handle: impl IntoElement, x: f32, folded: bool, edge: Edge) -> Div {
    let left = match (folded, edge) {
        (false, _) => x - HIT / 2.0,
        (true, Edge::Start) => x,
        (true, Edge::End) => x - TAB.0,
    };
    div().absolute().top_0().bottom_0().left(px(left)).child(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSIONS: Limits = Limits { min: 200.0, max: 420.0, folds: true };
    const DETAIL: Limits = Limits { min: 300.0, max: 640.0, folds: false };

    fn at(width: f32) -> Split {
        Split { width, folded: false }
    }

    #[test]
    fn widths_round_and_stay_in_their_limits() {
        assert_eq!(clamp_width(250.4, 200.0, 420.0), 250.0);
        assert_eq!(clamp_width(90.0, 200.0, 420.0), 200.0);
        assert_eq!(clamp_width(900.0, 200.0, 420.0), 420.0);
        assert_eq!(clamp_width(300.0, 200.0, 150.0), 200.0, "a max under the min gives the min");
        assert_eq!(SESSIONS.max_now(310.7), 310.0);
        assert_eq!(SESSIONS.max_now(9000.0), 420.0);
        assert_eq!(SESSIONS.max_now(50.0), 200.0);
    }

    #[test]
    fn a_drag_follows_the_pointer_and_folds_past_the_minimum() {
        assert_eq!(SESSIONS.drag(at(300.0), 40.0, Edge::Start, 420.0), at(340.0));
        assert_eq!(SESSIONS.drag(at(300.0), 40.0, Edge::End, 420.0), at(260.0));
        assert_eq!(SESSIONS.drag(at(300.0), 400.0, Edge::Start, 380.0), at(380.0));
        assert_eq!(SESSIONS.drag(at(300.0), -140.0, Edge::Start, 420.0), at(200.0), "47 px past still holds the minimum");
        assert_eq!(SESSIONS.drag(at(300.0), -149.0, Edge::Start, 420.0), Split { width: 300.0, folded: true });
        assert_eq!(DETAIL.drag(at(320.0), -300.0, Edge::Start, 640.0), at(300.0), "a panel that doesn't fold stops at its min");
        let folded = Split { width: 300.0, folded: true };
        assert_eq!(SESSIONS.drag(folded, 230.0, Edge::Start, 420.0), at(230.0), "a drag from folded starts at zero");
    }

    #[test]
    fn keys_step_jump_and_fold() {
        let max = 420.0;
        assert_eq!(SESSIONS.key(at(300.0), Key::Right, false, Edge::Start, max), Some(at(316.0)));
        assert_eq!(SESSIONS.key(at(300.0), Key::Right, true, Edge::Start, max), Some(at(364.0)));
        assert_eq!(SESSIONS.key(at(300.0), Key::Right, false, Edge::End, max), Some(at(284.0)), "the rail grows leftwards");
        assert_eq!(SESSIONS.key(at(410.0), Key::Right, true, Edge::Start, max), Some(at(420.0)));
        assert_eq!(SESSIONS.key(at(300.0), Key::Home, false, Edge::Start, max), Some(at(200.0)));
        assert_eq!(SESSIONS.key(at(300.0), Key::End, false, Edge::Start, 380.0), Some(at(380.0)));
        let folded = Split { width: 300.0, folded: true };
        assert_eq!(SESSIONS.key(at(300.0), Key::Enter, false, Edge::Start, max), Some(folded));
        assert_eq!(SESSIONS.key(folded, Key::Enter, false, Edge::Start, max), Some(at(300.0)));
        assert_eq!(SESSIONS.key(folded, Key::Right, false, Edge::Start, max), Some(at(200.0)), "growing a folded panel shows it at its min");
        assert_eq!(SESSIONS.key(folded, Key::Left, false, Edge::Start, max), Some(folded));
        assert_eq!(DETAIL.key(at(320.0), Key::Enter, false, Edge::Start, 640.0), None);
    }

    #[test]
    fn gpui_key_names_map_to_the_handle_keys() {
        assert_eq!(["left", "right", "home", "end", "enter", "tab"].map(Key::parse), [Some(Key::Left), Some(Key::Right), Some(Key::Home), Some(Key::End), Some(Key::Enter), None]);
    }

    #[test]
    fn a_remembered_width_survives_a_narrow_window_and_a_fold() {
        let stored = Stored { width: Some(400.0), folded: false };
        assert_eq!(SESSIONS.shown(stored, 267.0, 330.0), 330.0, "a narrow window shows less");
        assert_eq!(SESSIONS.shown(stored, 267.0, 2000.0), 400.0, "a wide one gets it back");
        assert_eq!(SESSIONS.shown(Stored::default(), 267.0, 100.0), 267.0, "the default is the design's");
        let folded = stored.next(330.0, Split { width: 330.0, folded: true });
        assert_eq!(folded, Stored { width: Some(400.0), folded: true }, "folding keeps the width");
        assert_eq!(folded.next(330.0, at(330.0)), stored, "bringing back keeps it too");
        assert_eq!(stored.next(400.0, at(352.0)), Stored { width: Some(352.0), folded: false });
        assert_eq!(Stored::default().next(267.0, at(267.0)), Stored::default(), "a default stays the default");
        assert_eq!(Stored::reset(), Stored::default());
    }

    #[test]
    fn the_look_follows_the_state() {
        assert_eq!(Look::of(false, false, false, false), Look::Rest);
        assert_eq!(Look::of(false, false, false, true), Look::Hover);
        assert_eq!(Look::of(false, true, false, true), Look::Active);
        assert_eq!(Look::of(false, false, true, false), Look::Active);
        assert_eq!(Look::of(true, true, true, true), Look::Folded);
    }
}
