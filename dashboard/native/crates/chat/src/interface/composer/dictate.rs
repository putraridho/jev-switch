//! Dictation in the composer: the mic beside +, the listening pill that takes its place, and
//! the cards above the box (first use, no permission, a failure). A take is driven here: the
//! speech port is polled while a window is on screen, the settled words go into the box at the
//! caret and the tail shows faint after them; Stop or Enter keeps the words and never sends;
//! Esc throws the take away. The words and rules are `domain::dictation`.

use std::rc::Rc;
use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, Context, Div, FontWeight, SharedString, Stateful, Task, Window};
use waffle::px;
use waffle::button::{button, Look};
use waffle::Waffle;

use super::Composer;
use crate::application::dictation::{Listening, Speech};
use crate::domain::dictation::{self as words, Availability, Blocked, Heard, Phase, System, Take};

/// How often a take is read.
const POLL: Duration = Duration::from_millis(50);

/// A card above the box.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Card {
    /// First use: the model must be fetched (megabytes).
    Offer(u32),
    /// The model is being fetched.
    Fetching,
    /// The mic can't be used right now.
    Blocked(Blocked),
    /// The engine stopped; why.
    Failed(String),
}

/// A take in progress: what it heard, where its words go, the engine's side and the poller.
struct Live {
    take: Take,
    listening: Box<dyn Listening>,
    /// The draft before the take, and the caret the words go in at.
    base: String,
    caret: usize,
    _poll: Task<()>,
}

/// Everything dictation keeps.
#[derive(Default)]
pub(super) struct Dictating {
    speech: Option<Rc<dyn Speech>>,
    live: Option<Live>,
    card: Option<Card>,
    /// The last take heard nothing: the muted line shows until the next edit.
    pub(super) unheard: bool,
}

/// The system the permission card names.
fn system() -> System {
    if cfg!(target_os = "macos") {
        System::Mac
    } else if cfg!(target_os = "windows") {
        System::Windows
    } else {
        System::Linux
    }
}

impl Composer {
    /// Gives the composer its speech engine (from `Composing`).
    pub(super) fn set_speech(&mut self, speech: Rc<dyn Speech>) {
        self.dictating.speech = Some(speech);
    }

    /// Whether the mic is drawn: the engine exists in this build.
    fn mic_shown(&self) -> bool {
        self.dictating.speech.as_ref().is_some_and(|speech| speech.availability() != Availability::Off)
    }

    /// Whether a take is listening or finishing.
    pub(super) fn dictating(&self) -> bool {
        self.dictating.live.is_some()
    }

    /// The tail to show faint after the text while a take runs.
    pub(super) fn dictation_ghost(&self) -> Option<SharedString> {
        let live = self.dictating.live.as_ref()?;
        (!live.take.tail.is_empty() && live.caret >= live.base.len()).then(|| SharedString::from(format!(" {}", live.take.tail)))
    }

    /// The mic or its key: starts a take, or stops the one listening.
    pub fn toggle_dictation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(live) = self.dictating.live.as_mut() {
            if live.take.phase == Phase::Listening {
                live.take.stop();
                live.listening.stop();
                cx.notify();
            }
            return;
        }
        let Some(speech) = self.dictating.speech.clone() else { return };
        self.dictating.unheard = false;
        match speech.availability() {
            Availability::Off => {}
            Availability::NeedsModel(megabytes) => self.dictating.card = Some(Card::Offer(megabytes)),
            Availability::Blocked(blocked) => self.dictating.card = Some(Card::Blocked(blocked)),
            Availability::Ready => self.start_take(&speech, window, cx),
        }
        cx.notify();
    }

    fn start_take(&mut self, speech: &Rc<dyn Speech>, window: &mut Window, cx: &mut Context<Self>) {
        match speech.start() {
            Ok(listening) => {
                self.dictating.card = None;
                let (base, caret) = {
                    let area = self.area.read(cx);
                    (area.text().to_owned(), area.caret())
                };
                let poll = cx.spawn_in(window, async move |this, cx| loop {
                    waffle::presence::until_shown(cx).await;
                    cx.background_executor().timer(POLL).await;
                    let alive = this.update_in(cx, |composer, window, cx| composer.poll_take(window, cx)).unwrap_or(false);
                    if !alive {
                        break;
                    }
                });
                self.dictating.live = Some(Live { take: Take::new(), listening, base, caret, _poll: poll });
            }
            Err(why) => self.dictating.card = Some(Card::Failed(why)),
        }
    }

    /// Reads what the engine heard: the words into the box, the take ended or stopped by itself.
    /// False once there is no take any more (the poller ends).
    fn poll_take(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(live) = self.dictating.live.as_mut() else { return false };
        let mut over = false;
        let mut failed = None;
        for heard in live.listening.heard() {
            if let Heard::Failed(why) = &heard {
                failed = Some(why.clone());
            }
            over |= live.take.hear(heard);
        }
        if live.take.tick(POLL) {
            live.take.stop();
            live.listening.stop();
        }
        let (text, _) = words::insert(&live.base, live.caret, &live.take.settled);
        self.area.update(cx, |area, cx| area.set_text(&text, window, cx));
        if over {
            let heard_nothing = live.take.words().trim().is_empty() && failed.is_none();
            self.dictating.live = None;
            self.dictating.unheard = heard_nothing;
            if let Some(why) = failed {
                self.dictating.card = Some(Card::Failed(why));
            }
        }
        let ghost = self.dictation_ghost();
        self.area.update(cx, |area, cx| area.set_ghost(ghost, cx));
        cx.notify();
        !over
    }

    /// Esc while listening: throws the take away; the box is as it was before it.
    pub(super) fn cancel_dictation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut live) = self.dictating.live.take() else { return };
        live.listening.cancel();
        self.area.update(cx, |area, cx| {
            area.set_text(&live.base, window, cx);
            area.set_ghost(None, cx);
        });
        cx.notify();
    }

    /// Fetches the model after you agreed; listening starts by itself once it is here.
    fn fetch_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(speech) = self.dictating.speech.clone() else { return };
        self.dictating.card = Some(Card::Fetching);
        let fetch = speech.fetch();
        cx.spawn_in(window, async move |this, cx| {
            // The progress line counts up while the model arrives.
            let ticking = this.clone();
            let mut ticks = cx.spawn(async move |cx| loop {
                waffle::presence::until_shown(cx).await;
                cx.background_executor().timer(Duration::from_millis(500)).await;
                if ticking.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            });
            let result = fetch.await;
            drop(std::mem::replace(&mut ticks, Task::ready(())));
            let _ = this.update_in(cx, |composer, window, cx| {
                composer.dictating.card = None;
                match result {
                    Ok(()) => composer.toggle_dictation(window, cx),
                    Err(why) => composer.dictating.card = Some(Card::Failed(why)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn close_dictation_card(&mut self, cx: &mut Context<Self>) {
        self.dictating.card = None;
        cx.notify();
    }

    /// The mic, or the listening pill in its place; `None` when this build has no engine.
    pub(super) fn mic(&self, narrow: bool, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.mic_shown() {
            return None;
        }
        if let Some(live) = &self.dictating.live {
            return Some(pill(&live.take, if narrow { words::LEVEL_DOTS_NARROW } else { words::LEVEL_DOTS }, t).on_click(cx.listener(|c, _, w, cx| c.toggle_dictation(w, cx))).into_any_element());
        }
        let blocked = matches!(self.dictating.speech.as_ref().map(|s| s.availability()), Some(Availability::Blocked(_)));
        Some(mic_button("composer-mic", blocked, t).on_click(cx.listener(|c, _, w, cx| c.toggle_dictation(w, cx))).into_any_element())
    }

    /// "Esc discards" while a take listens, in the toolbar's free room.
    pub(super) fn dictation_hint(&self, t: &Waffle) -> Option<Div> {
        self.dictating.live.as_ref().map(|_| div().flex().flex_none().gap(px(4.0)).text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().child(div().text_color(t.faint).child(crate::domain::composer::ESC)).child(words::DISCARDS))
    }

    /// The card above the box, or the "didn't hear anything" line.
    pub(super) fn dictation_layer(&self, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.dictating.unheard {
            return Some(div().absolute().bottom_full().left_0().mb(px(8.0)).text_size(px(12.0)).text_color(t.muted).child(words::UNHEARD).into_any_element());
        }
        let card = self.dictating.card.clone()?;
        let (title, body, alert): (String, Option<String>, bool) = match &card {
            Card::Offer(megabytes) => (words::OFFER_TITLE.into(), Some(words::offer_body(*megabytes)), false),
            Card::Fetching => {
                let got = self.dictating.speech.as_ref().and_then(|s| s.fetching());
                (got.map_or_else(|| words::fetching(0, 0), |(got, total)| words::fetching(got, total)), None, false)
            }
            Card::Blocked(blocked) => (blocked.title().into(), blocked.fix(system()), false),
            Card::Failed(why) => (words::FAILED_TITLE.into(), Some(why.clone()), true),
        };
        let actions = match card {
            Card::Offer(_) => vec![
                button("dictation-yes", words::OFFER_YES, None, Look::Primary, t).on_click(cx.listener(|c, _, w, cx| c.fetch_model(w, cx))).into_any_element(),
                button("dictation-no", words::OFFER_NO, None, Look::Outline, t).on_click(cx.listener(|c, _, _, cx| c.close_dictation_card(cx))).into_any_element(),
            ],
            Card::Failed(_) => vec![
                button("dictation-retry", words::TRY_AGAIN, None, Look::Outline, t).on_click(cx.listener(|c, _, w, cx| {
                    c.dictating.card = None;
                    c.toggle_dictation(w, cx);
                })).into_any_element(),
                button("dictation-close", "Close", None, Look::Outline, t).on_click(cx.listener(|c, _, _, cx| c.close_dictation_card(cx))).into_any_element(),
            ],
            Card::Blocked(_) | Card::Fetching => vec![button("dictation-close", "Close", None, Look::Outline, t).on_click(cx.listener(|c, _, _, cx| c.close_dictation_card(cx))).into_any_element()],
        };
        let card = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .px(px(16.0))
            .py(px(14.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(if alert { t.alert } else { t.rule })
            .bg(t.paper)
            .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).text_color(if alert { t.alert } else { t.ink }).child(title))
            .children(body.map(|body| div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(body)))
            .child(div().flex().gap(px(8.0)).mt(px(2.0)).children(actions));
        Some(div().absolute().bottom_full().left_0().right_0().mb(px(8.0)).child(card).into_any_element())
    }
}

/// The microphone: a capsule over a cup on a stand, 12 × 16, in `color`.
pub(crate) fn mic_glyph(color: gpui::Hsla) -> Div {
    div()
        .relative()
        .flex_none()
        .w(px(12.0))
        .h(px(16.0))
        .child(div().absolute().left(px(3.5)).top_0().w(px(5.0)).h(px(9.0)).rounded(px(3.0)).border(px(1.5)).border_color(color))
        .child(div().absolute().left(px(0.5)).top(px(4.0)).w(px(11.0)).h(px(8.0)).rounded_b(px(6.0)).border_l(px(1.5)).border_r(px(1.5)).border_b(px(1.5)).border_color(color))
        .child(div().absolute().left(px(5.25)).top(px(12.0)).w(px(1.5)).h(px(3.0)).bg(color))
}

/// The round mic button beside +: a rule ring, hatched when the mic can't be used right now.
pub(crate) fn mic_button(id: &'static str, blocked: bool, t: &Waffle) -> Stateful<Div> {
    let hover = t.hover;
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .rounded(px(16.0))
        .overflow_hidden()
        .border_1()
        .border_color(t.rule)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .when(blocked, |b| b.child(div().absolute().inset_0().child(waffle::hatch::hatch(t.rule).size_full())))
        .child(mic_glyph(if blocked { t.faint } else { t.ink }))
}

/// The listening pill: ink, the mic, the level dots (solid = heard), the timer and Stop; after
/// Stop, "Writing it down…" while the last words settle.
pub(crate) fn pill(take: &Take, dots: usize, t: &Waffle) -> Stateful<Div> {
    let finishing = take.phase == Phase::Finishing;
    let solid = take.dots(dots);
    const SHAPE: [f32; 9] = [4.0, 6.0, 8.0, 6.0, 5.0, 7.0, 9.0, 7.0, 5.0];
    let level = div().flex().items_center().gap(px(2.0)).h(px(14.0)).children((0..dots).map(|i| {
        let on = i < solid;
        let h = if on { SHAPE.get(i % SHAPE.len()).copied().unwrap_or(4.0) } else { 4.0 };
        let dot = div().w(px(4.0)).h(px(h)).rounded(px(2.0));
        if on { dot.bg(t.paper) } else { dot.border_1().border_color(t.on_ink_muted) }
    }));
    div()
        .id("composer-listening")
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.0))
        .h(px(32.0))
        .pl(px(10.0))
        .pr(px(6.0))
        .rounded(px(16.0))
        .bg(t.ink)
        .text_color(t.paper)
        .cursor_pointer()
        .child(mic_glyph(t.paper))
        .child(if finishing { div().text_size(px(13.0)).child(words::FINISHING) } else { level })
        .child(div().text_size(px(12.0)).font_family(waffle::face::MONO).text_color(t.on_ink_muted).child(take.timer()))
        .when(!finishing, |p| {
            p.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(24.0))
                    .px(px(10.0))
                    .rounded(px(12.0))
                    .bg(t.paper)
                    .text_color(t.ink)
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .child(div().size(px(8.0)).rounded(px(1.5)).bg(t.ink))
                    .child(words::STOP),
            )
        })
}
