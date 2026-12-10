//! Toasts ("Toasts and inline errors"): the result of something you did elsewhere on screen,
//! or a failure that would otherwise only reach the live region. Ink, paper text, r 8, 13 px,
//! an optional mark (✓ ✗ ·) in the opposite theme's colour, an optional action ("Undo",
//! "Retry") and a close ×.
//!
//! A toast stays 5 s, an error until it is closed; the timer pauses while the pointer is on
//! it. Up to 3 stack, the newest at the bottom. Compact: the full width less 8 px a side;
//! medium and up: bottom-left 24 px, 420 wide. It rises 8 px and fades in on `spring-firm`
//! and fades out in 100 ms (reduced motion: it appears and leaves in place).
//!
//! The queue ([`Queue`]) is plain data with time passed in; [`Toasts`] is the view that owns
//! one and its timer.

use std::time::{Duration, Instant};

use gpui::{div, prelude::*, AnimationExt, App, Context, EventEmitter, FontWeight, SharedString, Task, Window};
use crate::zoom::px;

use crate::fluid::Class;
use crate::motion::{self, Enter};
use crate::theme::{face, Mode, Waffle};

/// How long a toast stays when nothing holds it.
pub const STAY: Duration = Duration::from_secs(5);
/// How many stack at once; a new one pushes the oldest out.
pub const MOST: usize = 3;

/// What a toast reports, which sets its mark and whether it waits to be closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// A plain result ("Saved"): a dot.
    Info,
    /// It worked ("Signed in to linear"): a ✓.
    Ok,
    /// It failed ("Refresh failed"): a ✗, and it stays until closed.
    Fail,
}

impl Tone {
    /// The mark before the text.
    pub fn mark(self) -> &'static str {
        match self {
            Self::Info => "·",
            Self::Ok => "✓",
            Self::Fail => "✗",
        }
    }
}

/// A toast's identity, for its action and its closing.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub struct ToastId(pub u64);

/// What a toast says.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    /// The sentence.
    pub text: SharedString,
    /// Its mark, if any (an Undo toast has none).
    pub tone: Option<Tone>,
    /// The action on the right ("Undo", "Retry").
    pub action: Option<SharedString>,
}

impl Toast {
    /// A toast saying `text`, with no mark and no action.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), tone: None, action: None }
    }

    /// With `tone`'s mark.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// With an action ("Undo").
    pub fn action(mut self, action: impl Into<SharedString>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Whether it waits to be closed (an error).
    pub fn sticky(&self) -> bool {
        self.tone == Some(Tone::Fail)
    }
}

/// A toast on screen and its clock.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    id: ToastId,
    toast: Toast,
    /// Time left before it goes (none: it stays until closed).
    left: Option<Duration>,
    /// Since when its clock runs (none while held).
    running_since: Option<Instant>,
}

impl Shown {
    fn deadline(&self) -> Option<Instant> {
        Some(self.running_since? + self.left?)
    }
}

/// The toasts on screen, oldest first, and their timers. Pure: every change takes the time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Queue {
    shown: Vec<Shown>,
    next: u64,
}

impl Queue {
    /// Shows `toast` at `now`; returns its id and the toast it pushed out, if any.
    pub fn push(&mut self, toast: Toast, now: Instant) -> (ToastId, Option<ToastId>) {
        let id = ToastId(self.next);
        self.next += 1;
        let left = (!toast.sticky()).then_some(STAY);
        self.shown.push(Shown { id, toast, left, running_since: Some(now) });
        let evicted = (self.shown.len() > MOST).then(|| self.shown.remove(0).id);
        (id, evicted)
    }

    /// Takes `id` away; false when it was not shown.
    pub fn remove(&mut self, id: ToastId) -> bool {
        let before = self.shown.len();
        self.shown.retain(|s| s.id != id);
        self.shown.len() != before
    }

    /// Stops `id`'s clock (the pointer is on it).
    pub fn hold(&mut self, id: ToastId, now: Instant) {
        if let Some(s) = self.shown.iter_mut().find(|s| s.id == id) {
            if let (Some(since), Some(left)) = (s.running_since.take(), s.left) {
                s.left = Some(left.saturating_sub(now.saturating_duration_since(since)));
            }
        }
    }

    /// Starts `id`'s clock again.
    pub fn release(&mut self, id: ToastId, now: Instant) {
        if let Some(s) = self.shown.iter_mut().find(|s| s.id == id) {
            s.running_since.get_or_insert(now);
        }
    }

    /// Takes away the toasts whose time is up at `now`, and returns them.
    pub fn expire(&mut self, now: Instant) -> Vec<ToastId> {
        let gone: Vec<ToastId> = self.shown.iter().filter(|s| s.deadline().is_some_and(|d| d <= now)).map(|s| s.id).collect();
        self.shown.retain(|s| !gone.contains(&s.id));
        gone
    }

    /// When the next toast's time is up.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.shown.iter().filter_map(Shown::deadline).min()
    }

    /// The toasts on screen, oldest first.
    pub fn toasts(&self) -> impl Iterator<Item = (ToastId, &Toast)> {
        self.shown.iter().map(|s| (s.id, &s.toast))
    }

    /// Nothing is shown.
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }
}

/// What [`Toasts`] tells its owner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToastEvent {
    /// The toast's action ("Undo") was pressed; the toast has gone.
    Action(ToastId),
}

/// The toast stack of a window: render it as the last child of the page's root (which must be
/// `relative`); it takes no room. [`Toasts::push`] shows one.
pub struct Toasts {
    queue: Queue,
    /// Toasts fading out, drawn until their exit ends.
    leaving: Vec<(ToastId, Toast)>,
    mode: Option<Mode>,
    /// Space kept free under the stack at compact (the composer).
    above: f32,
    timer: Option<Task<()>>,
}

impl EventEmitter<ToastEvent> for Toasts {}

impl Toasts {
    /// An empty stack drawn in `mode` (else the system's).
    pub fn new(mode: Option<Mode>) -> Self {
        Self { queue: Queue::default(), leaving: Vec::new(), mode, above: 0.0, timer: None }
    }

    /// Keeps `px` free under the stack at compact (a composer's height).
    pub fn keep_above(&mut self, px: f32, cx: &mut Context<Self>) {
        self.above = px;
        cx.notify();
    }

    /// Shows `toast`.
    pub fn push(&mut self, toast: Toast, cx: &mut Context<Self>) -> ToastId {
        let (id, evicted) = self.queue.push(toast, Instant::now());
        if let Some(gone) = evicted {
            self.leave(gone, None, cx);
        }
        self.schedule(cx);
        cx.notify();
        id
    }

    /// Closes `id` (it fades out).
    pub fn dismiss(&mut self, id: ToastId, cx: &mut Context<Self>) {
        let toast = self.queue.toasts().find(|(i, _)| *i == id).map(|(_, t)| t.clone());
        if self.queue.remove(id) {
            self.leave(id, toast, cx);
            self.schedule(cx);
            cx.notify();
        }
    }

    /// Starts `id`'s exit (with its words, so it can still be drawn while it fades).
    fn leave(&mut self, id: ToastId, toast: Option<Toast>, cx: &mut Context<Self>) {
        let Some(toast) = toast else { return };
        if cx.reduce_motion() {
            return;
        }
        self.leaving.push((id, toast));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion::EXIT).await;
            let _ = this.update(cx, |this, cx| {
                this.leaving.retain(|(i, _)| *i != id);
                cx.notify();
            });
        })
        .detach();
    }

    /// Wakes when the next toast's time is up.
    fn schedule(&mut self, cx: &mut Context<Self>) {
        self.timer = self.queue.next_deadline().map(|deadline| {
            cx.spawn(async move |this, cx| {
                let wait = deadline.saturating_duration_since(Instant::now());
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| this.tick(cx));
            })
        });
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let shown: Vec<(ToastId, Toast)> = self.queue.toasts().map(|(i, t)| (i, t.clone())).collect();
        for id in self.queue.expire(Instant::now()) {
            let toast = shown.iter().find(|(i, _)| *i == id).map(|(_, t)| t.clone());
            self.leave(id, toast, cx);
        }
        self.schedule(cx);
        cx.notify();
    }

    fn hover(&mut self, id: ToastId, on: bool, cx: &mut Context<Self>) {
        if on {
            self.queue.hold(id, Instant::now());
        } else {
            self.queue.release(id, Instant::now());
        }
        self.schedule(cx);
    }
}

/// One toast as drawn, without its action and close (the caller adds them, live or fading).
pub fn toast_card(toast: &Toast, t: &Waffle) -> gpui::Div {
    // On the ink surface the marks take the opposite theme's colours, so they keep 4.5:1.
    let opposite = Waffle::new(match t.mode {
        Mode::Light => Mode::Dark,
        Mode::Dark => Mode::Light,
    });
    let mark = toast.tone.map(|tone| {
        let color = match tone {
            Tone::Info => t.paper,
            Tone::Ok => opposite.added,
            Tone::Fail => opposite.alert,
        };
        div().flex_none().font_weight(FontWeight::BOLD).text_color(color).child(tone.mark())
    });
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .pt(px(10.0))
        .pb(px(10.0))
        .pl(px(14.0))
        .pr(px(12.0))
        .rounded(px(8.0))
        .bg(t.ink)
        .text_color(t.paper)
        .text_size(px(13.0))
        .line_height(px(20.0))
        .shadow(crate::dialog::shadow(8.0, 24.0, 0.18))
        .children(mark)
        .child(div().flex_1().min_w_0().child(toast.text.clone()))
}

impl Render for Toasts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let compact = Class::of(f32::from(crate::zoom::viewport(window).width)) == Class::Compact;
        let leaving = self.leaving.iter().map(|(id, toast)| {
            toast_card(toast, &t)
                .when(compact, |c| c.w_full())
                .when(!compact, |c| c.w(px(420.0)).max_w_full())
                .children(toast.action.clone().map(action_label))
                .child(close_mark())
                .with_animation(("toast-exit", id.0), motion::exit(), |card, p| card.opacity(1.0 - p))
                .into_any_element()
        });
        let shown = self.queue.toasts().map(|(id, toast)| {
            let enter = Enter::Toast;
            let card = toast_card(toast, &t)
                .when(compact, |c| c.w_full())
                .when(!compact, |c| c.w(px(420.0)).max_w_full())
                .id(("toast", id.0))
                .on_hover(cx.listener(move |this, on: &bool, _, cx| this.hover(id, *on, cx)))
                .children(toast.action.clone().map(|a| {
                    div()
                        .id(("toast-action", id.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.emit(ToastEvent::Action(id));
                            this.dismiss(id, cx);
                        }))
                        .child(action_label(a))
                }))
                .child(
                    div()
                        .id(("toast-close", id.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.dismiss(id, cx)))
                        .child(close_mark()),
                );
            card.with_animation(("toast-enter", id.0), enter.animation(), move |card, p| {
                card.opacity(enter.opacity(p)).relative().top(px(enter.offset(p, 0.0)))
            })
            .into_any_element()
        });
        let stack = div()
            .absolute()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .when(compact, |s| s.left(px(8.0)).right(px(8.0)).bottom(px(8.0 + self.above)))
            .when(!compact, |s| s.left(px(24.0)).bottom(px(24.0)).max_w(px(420.0)))
            .children(leaving.collect::<Vec<_>>())
            .children(shown.collect::<Vec<_>>());
        gpui::deferred(stack).with_priority(5)
    }
}

/// The action's label: 600, underlined.
fn action_label(label: SharedString) -> gpui::Div {
    div().flex_none().whitespace_nowrap().font_weight(FontWeight::SEMIBOLD).underline().child(label)
}

/// The close ×, at 60%.
fn close_mark() -> gpui::Div {
    div().flex_none().opacity(0.6).font_family(face::SANS).child("×")
}

/// Makes a toast stack for a window.
pub fn stack(mode: Option<Mode>, cx: &mut App) -> gpui::Entity<Toasts> {
    cx.new(|_| Toasts::new(mode))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toast_goes_after_five_seconds() {
        let start = Instant::now();
        let mut q = Queue::default();
        let (id, _) = q.push(Toast::new("Saved").tone(Tone::Info), start);
        assert!(q.expire(start + Duration::from_millis(4999)).is_empty());
        assert_eq!(q.next_deadline(), Some(start + STAY));
        assert_eq!(q.expire(start + STAY), vec![id]);
        assert!(q.is_empty());
    }

    #[test]
    fn an_error_stays_until_closed() {
        let start = Instant::now();
        let mut q = Queue::default();
        let (id, _) = q.push(Toast::new("Refresh failed.").tone(Tone::Fail).action("Retry"), start);
        assert!(q.expire(start + Duration::from_secs(600)).is_empty());
        assert_eq!(q.next_deadline(), None);
        assert!(q.remove(id));
        assert!(!q.remove(id));
    }

    #[test]
    fn holding_pauses_the_clock() {
        let start = Instant::now();
        let mut q = Queue::default();
        let (id, _) = q.push(Toast::new("Removed.").action("Undo"), start);
        q.hold(id, start + Duration::from_secs(2));
        assert!(q.expire(start + Duration::from_secs(60)).is_empty());
        assert_eq!(q.next_deadline(), None);
        let back = start + Duration::from_secs(60);
        q.release(id, back);
        // Three seconds were left.
        assert_eq!(q.next_deadline(), Some(back + Duration::from_secs(3)));
        assert_eq!(q.expire(back + Duration::from_secs(3)), vec![id]);
    }

    #[test]
    fn a_fourth_pushes_the_oldest_out() {
        let now = Instant::now();
        let mut q = Queue::default();
        let (first, _) = q.push(Toast::new("1"), now);
        q.push(Toast::new("2"), now);
        q.push(Toast::new("3"), now);
        let (_, evicted) = q.push(Toast::new("4"), now);
        assert_eq!(evicted, Some(first));
        let texts: Vec<&str> = q.toasts().map(|(_, t)| t.text.as_ref()).collect();
        assert_eq!(texts, ["2", "3", "4"]);
    }

    #[test]
    fn marks_follow_the_tone() {
        assert_eq!(Tone::Fail.mark(), "✗");
        assert_eq!(Tone::Ok.mark(), "✓");
        assert!(Toast::new("x").tone(Tone::Fail).sticky());
        assert!(!Toast::new("x").tone(Tone::Ok).sticky());
    }
}
