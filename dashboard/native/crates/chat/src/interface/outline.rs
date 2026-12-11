//! The turn outline's views: the rail of ticks beside a long chat, the card that opens from it
//! (or, under 900 px, from the title chip as a sheet), and [`OutlineView`], which holds what is
//! open and keeps the timings: the card opens after the pointer rests on the rail for 120 ms
//! and closes 300 ms after it leaves the card.
//!
//! Numbers follow `ChatFluid.tsx` (`OutlineTicks`, `OutlineCard`).

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, AnyElement, App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, KeyDownEvent, MouseButton, ScrollHandle,
    SharedString, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::text::tracked;
use waffle::theme::face;
use waffle::{Mode, Waffle};

use crate::domain::outline::{Entry, Outline, Status, CARD_MAX_SHARE, CARD_SCROLLS_OVER, CARD_WIDTH, CLOSE_AFTER, HIT_WIDTH, OPEN_AFTER, TICK_HEIGHT, TICK_CURRENT, TICK_OTHER};

/// What the outline asks of the screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutlineEvent {
    /// Scroll the transcript to turn `n` (from 0).
    Jump(usize),
    /// Rewind the chat to before turn `n` (from 0): Z on the focused row.
    Rewind(usize),
    /// Fork a session from before turn `n`: F on the focused row.
    Fork(usize),
    /// The card or sheet closed itself (Esc): focus goes back to the transcript.
    Closed,
}

/// Where the outline is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Presentation {
    /// Ticks beside the transcript, the card opening over them.
    Rail,
    /// The card alone, filling the sheet under the top bar.
    Sheet,
}

/// What a tick's colour says: the state's colour, else ink for the current turn, else faint.
fn tick_color(status: Status, current: bool, t: &Waffle) -> Hsla {
    match status {
        Status::Failed => t.alert,
        Status::Waiting => t.stale,
        Status::Done | Status::Running if current => t.ink,
        Status::Done | Status::Running => t.faint,
    }
}

/// The current tick's change of length: the turn that stopped being current, and how far the
/// change has gone (0 to 1) since the current turn moved.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moving {
    from: usize,
    progress: f32,
}

/// A tick's length while the current turn moves: the one that stopped being current shrinks
/// and the new current grows, the others stay.
fn tick_length(tick: &crate::domain::outline::Tick, moving: Option<Moving>) -> f32 {
    match moving {
        Some(m) if tick.current => TICK_OTHER + (TICK_CURRENT - TICK_OTHER) * m.progress,
        Some(m) if tick.turn == m.from => TICK_CURRENT - (TICK_CURRENT - TICK_OTHER) * m.progress,
        _ => tick.length(),
    }
}

/// The rail at rest: a 32 px wide hit area, ticks 2 px high with a 10 px tail, the current one 18.
fn ticks(outline: &Outline, current: usize, moving: Option<Moving>, t: &Waffle) -> Div {
    let gap = outline.pitch() - TICK_HEIGHT;
    div().flex().flex_col().flex_none().w(px(HIT_WIDTH)).py(px(6.0)).gap(px(gap)).rounded(px(6.0)).children(outline.ticks(current).into_iter().map(|tick| {
        // The tick that stopped being current keeps the ink while it shrinks.
        let ink = tick.current || moving.is_some_and(|m| m.tick_was(tick.turn));
        div().flex_none().ml(px(6.0)).h(px(TICK_HEIGHT)).w(px(tick_length(&tick, moving))).rounded(px(1.0)).bg(tick_color(tick.status, ink, t))
    }))
}

impl Moving {
    /// Whether turn `turn` is the one that was current.
    fn tick_was(&self, turn: usize) -> bool {
        self.from == turn && self.progress < 0.5
    }
}

/// One row of the card.
fn row(entry: &Entry, current: bool, hovered: bool, sheet: bool, acts: Option<&Acts>, t: &Waffle) -> gpui::Stateful<Div> {
    let at = entry.number - 1;
    let state = entry.status;
    let trailing = div()
        .flex_none()
        .whitespace_nowrap()
        .text_size(px(12.0))
        .text_color(if state == Status::Done { t.faint } else { tick_color(state, false, t) })
        .when(state == Status::Failed, |d| d.font_weight(FontWeight::SEMIBOLD))
        .child(SharedString::from(entry.trailing().to_owned()));
    let hover = t.hover;
    div()
        .id(("outline-row", at))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.0))
        .h(px(if sheet { 44.0 } else { 32.0 }))
        .px(px(10.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .when(current, |r| r.bg(t.chip))
        .when(!current && hovered, |r| r.bg(t.hover))
        .when(!current, |r| r.hover(move |s| s.bg(hover)))
        .child(div().flex_none().w(px(14.0)).text_size(px(12.0)).text_color(t.faint).child(SharedString::from(entry.number.to_string())))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(13.0))
                .text_color(t.ink)
                .when(current, |d| d.font_weight(FontWeight::MEDIUM))
                .child(SharedString::from(entry.title.to_string())),
        )
        .child(match acts.filter(|_| hovered) {
            Some(acts) => div().flex().flex_none().gap(px(10.0)).text_size(px(12.0)).whitespace_nowrap().child(acts.word("Rewind", &acts.rewind, t)).child(acts.word("Fork", &acts.fork, t)),
            None => trailing,
        })
        // The current row's 2 px ink bar, as in the Sessions list.
        .when(current, |r| r.relative().child(div().absolute().left_0().top_0().bottom_0().w(px(2.0)).bg(t.ink)))
}

/// The keys a row offers while rewinding is possible: "Rewind Z", "Fork F".
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Acts {
    /// The key for "Rewind to here".
    pub rewind: SharedString,
    /// The key for "Fork from here".
    pub fork: SharedString,
}

impl Acts {
    fn word(&self, what: &'static str, key: &SharedString, t: &Waffle) -> Div {
        div().flex().gap(px(4.0)).child(what).child(div().font_family(face::MONO).text_size(px(11.0)).text_color(t.faint).child(key.clone()))
    }
}

/// The card's keys footer: "[ ] previous, next turn" and "↵ jump", or with rewinding "↵ jump",
/// "Z rewind to here" and "F fork from here".
fn footer(acts: Option<&Acts>, t: &Waffle) -> Div {
    let key = |keys: SharedString, what: &'static str| div().flex().gap(px(4.0)).child(div().font_family(face::MONO).text_color(t.muted).child(keys)).child(what);
    div()
        .flex()
        .flex_none()
        .gap(px(14.0))
        .pt(px(8.0))
        .px(px(10.0))
        .pb(px(4.0))
        .mt(px(4.0))
        .border_t_w(1.0)
        .border_color(t.rule)
        .text_size(px(12.0))
        .text_color(t.faint)
        .when(acts.is_none(), |f| f.child(key("[ ]".into(), "previous, next turn")))
        .child(key("↵".into(), "jump"))
        .children(acts.map(|acts| key(acts.rewind.clone(), "rewind to here")))
        .children(acts.map(|acts| key(acts.fork.clone(), "fork from here")))
}

/// The sheet under the top bar (medium and compact): a scrim from `top` down and the list in a
/// paper panel with rounded bottom corners. A press on the scrim calls `close`.
pub fn sheet(list: impl IntoElement, top: f32, close: super::split::Close, t: &Waffle) -> AnyElement {
    div()
        .id("outline-sheet")
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .top(px(top))
        .flex()
        .flex_col()
        .bg(t.scrim)
        .on_click(move |_, window, cx| close(window, cx))
        .child(
            div()
                .id("outline-sheet-panel")
                .occlude()
                .flex_none()
                .bg(t.paper)
                .border_b_w(1.0)
                .border_color(t.rule)
                .rounded_b(px(12.0))
                .pt(px(4.0))
                .px(px(6.0))
                .pb(px(10.0))
                .shadow(t.card_shadow())
                .child(list),
        )
        .into_any_element()
}

/// The outline: model, what is open, the timers.
pub struct OutlineView {
    outline: Option<Rc<Outline>>,
    current: usize,
    mode: Option<Mode>,
    presentation: Presentation,
    open: bool,
    /// The row the pointer rests on in a frame that holds it there.
    held: Option<usize>,
    /// The row the keys are on while the card has focus.
    cursor: usize,
    /// The card was opened by keyboard focus: it stays until Esc, whatever the pointer does.
    by_keys: bool,
    /// The card was closed while the rail kept focus: it does not open again until focus leaves.
    dismissed: bool,
    epoch: u64,
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// The card scrolls to the current row when it opens.
    reveal: bool,
    /// The turn that was current before the last move, and when the tick's length began to change.
    moved: Option<(usize, Instant)>,
    /// The keys for rewinding and forking from a row, when the session can.
    acts: Option<Acts>,
}

impl EventEmitter<OutlineEvent> for OutlineView {}

impl Focusable for OutlineView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl OutlineView {
    /// An outline with no turns yet, drawn in `mode`'s tokens (else the system's).
    pub fn new(mode: Option<Mode>, presentation: Presentation, cx: &mut Context<Self>) -> Self {
        Self { outline: None, current: 0, mode, presentation, open: presentation == Presentation::Sheet, held: None, cursor: 0, by_keys: false, dismissed: false, epoch: 0, focus: cx.focus_handle(), scroll: ScrollHandle::new(), reveal: true, moved: None, acts: None }
    }

    /// The turns and the current one; the view repaints only when they changed.
    pub fn set(&mut self, outline: Option<Rc<Outline>>, current: usize, cx: &mut Context<Self>) {
        let same = match (&self.outline, &outline) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if self.current != current || !same {
            if self.current != current && same {
                self.moved = Some((self.current, Instant::now()));
            }
            self.outline = outline;
            self.current = current;
            cx.notify();
        }
    }

    /// Shows "Rewind" and "Fork" with their keys on the focused row (or hides them with `None`).
    pub fn set_acts(&mut self, acts: Option<Acts>, cx: &mut Context<Self>) {
        if self.acts != acts {
            self.acts = acts;
            cx.notify();
        }
    }

    /// The turn the keys are on while the card holds focus.
    pub fn focused_turn(&self, window: &Window) -> Option<usize> {
        (self.open && self.focus.is_focused(window)).then_some(self.cursor)
    }

    /// Whether there is anything to show (three turns or more).
    pub fn has_turns(&self) -> bool {
        self.outline.is_some()
    }

    /// Opens the card now, with the pointer on `hover` when a frame holds it there.
    pub fn show(&mut self, hover: Option<usize>, cx: &mut Context<Self>) {
        self.open = true;
        self.held = hover;
        self.reveal = true;
        cx.notify();
    }

    /// Whether the card is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the card.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.epoch += 1;
        self.by_keys = false;
        self.dismissed = true;
        if self.presentation == Presentation::Rail {
            self.open = false;
        }
        self.held = None;
        cx.notify();
    }

    /// After `wait`, sets the card open or closed, unless something else happened meanwhile.
    fn later(&mut self, wait: Duration, open: bool, cx: &mut Context<Self>) {
        self.epoch += 1;
        let epoch = self.epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |view, cx| {
                if view.epoch == epoch && view.open != open {
                    view.open = open;
                    view.by_keys = false;
                    view.dismissed = !open;
                    view.reveal = open;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(outline) = self.outline.clone() else { return };
        let last = outline.len().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "down" => self.cursor = (self.cursor + 1).min(last),
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "home" => self.cursor = 0,
            "end" => self.cursor = last,
            "enter" => cx.emit(OutlineEvent::Jump(self.cursor)),
            "escape" => {
                self.close(cx);
                window.blur(cx);
                cx.emit(OutlineEvent::Closed);
            }
            _ => return,
        }
        self.held = Some(self.cursor);
        cx.stop_propagation();
        cx.notify();
    }

    /// The card: `width` wide, or the sheet's full width.
    fn card(&self, outline: &Rc<Outline>, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let sheet = self.presentation == Presentation::Sheet;
        let scrolls = outline.len() > CARD_SCROLLS_OVER;
        let rows = outline.entries().iter().enumerate().map(|(at, entry)| {
            row(entry, at == self.current, self.held == Some(at), sheet, self.acts.as_ref(), t).on_click(cx.listener(move |_, _, _, cx| cx.emit(OutlineEvent::Jump(at))))
        });
        let head = div()
            .flex()
            .flex_none()
            .justify_between()
            .items_baseline()
            .py(px(6.0))
            .px(px(10.0))
            .child(tracked("Turns", 12.0, 0.6, t.muted).line_height(px(18.0)))
            .child(div().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(outline.count_words(self.current))));
        let list = div().id("outline-rows").flex().flex_col().gap(px(1.0)).when(scrolls, |l| l.overflow_y_scroll().track_scroll(&self.scroll)).children(rows);
        let card = div()
            .id("outline-card")
            .track_focus(&self.focus)
            .key_context("TurnOutline")
            .on_key_down(cx.listener(|view, event, window, cx| view.on_key(event, window, cx)))
            .flex()
            .flex_col()
            .gap(px(1.0))
            .p(px(6.0))
            .child(head)
            .child(list)
            .when(!sheet, |card| card.child(footer(self.acts.as_ref(), t)));
        if sheet {
            return card.w_full().into_any_element();
        }
        card.w(px(CARD_WIDTH))
            .max_h(gpui::relative(CARD_MAX_SHARE))
            .bg(t.paper)
            .border_w(1.0)
            .border_color(t.faint)
            .rounded(px(8.0))
            .occlude()
            .on_hover(cx.listener(|view, hovered: &bool, _, cx| {
                if *hovered {
                    view.epoch += 1;
                } else if !view.by_keys {
                    view.later(CLOSE_AFTER, false, cx);
                }
            }))
            .into_any_element()
    }
}

impl Render for OutlineView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let Some(outline) = self.outline.clone() else { return div().into_any_element() };
        if !self.focus.is_focused(window) {
            self.dismissed = false;
        }
        if self.presentation == Presentation::Rail && self.focus.is_focused(window) && !self.open && !self.dismissed {
            self.open = true;
            self.by_keys = true;
            self.reveal = true;
            self.cursor = self.current;
        }
        if self.open && self.reveal {
            self.reveal = false;
            if outline.len() > CARD_SCROLLS_OVER {
                self.scroll.scroll_to_item(self.current);
            }
        }
        if self.open {
            return self.card(&outline, &t, cx);
        }
        // The current tick's length changes over 120 ms; with reduced motion it just changes.
        let moving = self.moved.and_then(|(from, since)| {
            let progress = (since.elapsed().as_secs_f32() / waffle::motion::FAST.as_secs_f32()).min(1.0);
            (progress < 1.0 && !cx.reduce_motion()).then(|| {
                window.request_animation_frame();
                Moving { from, progress: waffle::motion::ease(progress) }
            })
        });
        div()
            .id("outline-rail")
            .track_focus(&self.focus)
            .tab_stop(true)
            .cursor_pointer()
            .child(ticks(&outline, self.current, moving, &t))
            .on_hover(cx.listener(|view, hovered: &bool, _, cx| {
                if *hovered {
                    view.later(OPEN_AFTER, true, cx);
                } else {
                    view.epoch += 1;
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|view, _, _, cx| view.show(None, cx)))
            .into_any_element()
    }
}

/// Where the rail floats in the conversation: 8 px from its left edge (12 while the card is
/// open), centred between the top and 120 px above the bottom.
pub fn rail_frame(view: &gpui::Entity<OutlineView>, open: bool) -> Div {
    div().absolute().left(px(if open { 12.0 } else { 8.0 })).top_0().bottom(px(120.0)).flex().items_center().child(view.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::outline::Tick;

    fn tick(turn: usize, current: bool) -> Tick {
        Tick { turn, status: Status::Done, current }
    }

    #[test]
    fn the_current_tick_changes_length_over_the_move() {
        let moving = |progress| Some(Moving { from: 2, progress });
        assert_eq!(tick_length(&tick(3, true), moving(0.0)), TICK_OTHER);
        assert_eq!(tick_length(&tick(3, true), moving(1.0)), TICK_CURRENT);
        assert_eq!(tick_length(&tick(2, false), moving(0.0)), TICK_CURRENT);
        assert_eq!(tick_length(&tick(2, false), moving(1.0)), TICK_OTHER);
        assert_eq!(tick_length(&tick(5, false), moving(0.5)), TICK_OTHER);
        assert_eq!(tick_length(&tick(3, true), None), TICK_CURRENT);
    }
}
