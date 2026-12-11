//! The context meter, the context card and the divider after compacting. The meter is ten
//! 5 px dots and a share in the composer's toolbar; the card opens above it with what the
//! session holds, who can still take the next turn, and Compact; the divider marks a
//! compacting in the transcript. Drawn from the design's `Workbench.tsx` (`Meter`,
//! `ContextCard`, `CompactDivider`); every word and number comes from `domain::context`.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, App, Div, FontWeight, SharedString, Stateful, Window};
use waffle::button::{button, Look};
use waffle::hatch::hatch;
use waffle::text::{button_hint, tracked};
use waffle::theme::face;
use waffle::zoom::Borders;
use waffle::px;
use waffle::{Caps, Waffle};

use crate::domain::context::{self, Card, Compacted, Fit, Level, Meter, Span, DOTS};

/// What a press on a card or divider control does.
pub type OnPress = Rc<dyn Fn(&mut Window, &mut App)>;

/// One dot of the meter or of the card's bar: solid in `fill` when on, else a hollow ring.
fn dot(on: bool, size: f32, fill: gpui::Hsla, t: &Waffle, opacity: f32) -> Div {
    div().flex_none().size(px(size)).rounded(px(size / 2.0)).opacity(opacity).when(on, |d| d.bg(fill)).when(!on, |d| d.border_w(1.0).border_color(t.empty_dot))
}

/// The meter: ten dots and the share, with Compact from 70%; a chip pill while its card is
/// open. A press opens or closes the card.
pub fn meter(model: &Meter, open: bool, t: &Waffle) -> Stateful<Div> {
    let fill = if model.level == Level::Full { t.alert } else { t.ink };
    let text = match model.level {
        Level::Full => t.alert,
        Level::Soon => t.ink,
        _ => t.muted,
    };
    let dots = (0..DOTS).map(|i| {
        let on = i < model.dots;
        let opacity = if model.compacting && on { 0.35 + (i % 3) as f32 * 0.2 } else { 1.0 };
        dot(on, 5.0, fill, t, opacity)
    });
    let hover = t.hover;
    div()
        .id("composer-context")
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(16.0))
        .border_w(1.0)
        .border_color(if open { t.faint } else { gpui::transparent_black() })
        .when(open, |m| m.bg(t.chip))
        .when(!open, |m| m.hover(move |s| s.bg(hover)))
        .cursor_pointer()
        .child(div().flex().items_center().gap(px(2.0)).children(dots))
        .child(
            div()
                .font_family(face::MONO)
                .text_size(px(12.0))
                .text_color(text)
                .whitespace_nowrap()
                .when(model.level == Level::Full && !model.compacting, |l| l.font_weight(FontWeight::SEMIBOLD))
                .child(SharedString::from(model.label.to_string())),
        )
        .when(model.offers_compact, |m| m.child(div().text_size(px(12.0)).text_color(text).underline().child(context::COMPACT)))
}

/// Text made of plain and bold stretches.
fn sentence(spans: &[Span]) -> Div {
    div().flex().flex_wrap().children(spans.iter().flat_map(|s| {
        s.text
            .split_inclusive(' ')
            .map(|word| div().when(s.bold, |d| d.font_weight(FontWeight::BOLD)).child(SharedString::from(word.to_owned())))
            .collect::<Vec<_>>()
    }))
}

fn fit_row(fit: &Fit, t: &Waffle) -> Div {
    let ok = fit.fits();
    div()
        .relative()
        .flex()
        .items_center()
        .gap(px(10.0))
        .min_h(px(28.0))
        .py(px(3.0))
        .px(px(8.0))
        .mx(px(-8.0))
        .rounded(px(6.0))
        .when(!ok, |r| r.child(div().absolute().inset_0().child(hatch(t.rule))))
        .child(div().flex_none().w(px(52.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(if ok { t.ink } else { t.faint }).child(SharedString::from(fit.provider.to_string())))
        .child(div().flex_none().font_family(face::MONO).text_size(px(12.0)).text_color(if ok { t.muted } else { t.faint }).whitespace_nowrap().child(SharedString::from(fit.model.to_string())))
        .child(div().flex_1())
        .child(match fit.reason() {
            Some(reason) => div().flex_none().text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().child(SharedString::from(reason)),
            None => div().flex_none().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(fit.note.to_string())),
        })
        .child(div().flex_none().font_family(face::MONO).text_size(px(12.0)).text_color(if ok { t.ink } else { t.muted }).whitespace_nowrap().child(SharedString::from(fit.percent.map(|p| format!("{p}%")).unwrap_or_default())))
}

/// What the card needs besides its numbers.
pub struct CardView {
    /// The field for what to keep.
    pub keep: AnyElement,
    /// Compact's key, as the caps would say it ("Ctrl ↵").
    pub chord: String,
    /// What Compact does.
    pub on_compact: OnPress,
    /// What the switch does.
    pub on_auto: OnPress,
    /// A compacting that did not happen, as the line under the button.
    pub failure: Option<String>,
    /// The call is running: Compact waits.
    pub compacting: bool,
    /// What "Try again" does after a failure.
    pub on_retry: OnPress,
}

/// The card, 440 wide: what the session holds, who can take the next turn, what each turn
/// reads, and Compact.
pub fn card(card: &Card, view: CardView, t: &Waffle) -> Div {
    let rule = |d: Div| d.border_t_w(1.0).border_color(t.rule).pt(px(12.0));
    let bar = {
        let filled = card.bar(20);
        div().flex().gap(px(3.0)).children((0..20).map(move |i| dot(i < filled, 7.0, t.ink, t, 1.0)))
    };
    let parts = card.parts.iter().filter(|(_, n)| *n > 0).map(|(name, n)| {
        div()
            .flex()
            .justify_between()
            .child(div().text_color(t.muted).child(SharedString::from(name.to_string())))
            .child(div().font_family(face::MONO).text_size(px(12.0)).child(SharedString::from(context::tokens(*n))))
    });
    let CardView { keep, chord, on_compact, on_auto, failure, compacting, on_retry } = view;
    let on = card.auto == Some(true);
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .w(px(440.0))
        .p(px(16.0))
        .overflow_hidden()
        .rounded(px(8.0))
        .border_w(1.0)
        .border_color(t.rule)
        .bg(t.paper)
        .text_size(px(13.0))
        .child(
            div()
                .flex()
                .justify_between()
                .items_baseline()
                .child(tracked(context::CARD_TITLE, 12.0, 0.6, t.muted).line_height(px(18.0)))
                .child(div().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(card.measured()))),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(10.0))
                .child(div().font_family(face::SERIF).text_size(px(44.0)).line_height(px(44.0)).child(SharedString::from(card.headline())))
                .child(div().text_size(px(13.0)).text_color(t.muted).child(SharedString::from(card.of_line()))),
        )
        .child(bar)
        .when(!card.parts.is_empty(), |c| c.child(div().flex().flex_col().gap(px(4.0)).children(parts)))
        .when(!card.fits.is_empty(), |c| {
            c.child(rule(div().flex().flex_col().gap(px(2.0))).child(
                div()
                    .flex()
                    .justify_between()
                    .items_baseline()
                    .mb(px(4.0))
                    .child(tracked(context::FITS_HEADING, 11.0, 0.6, t.faint).line_height(px(16.5)))
                    .child(tracked(context::FITS_AUTO, 11.0, 0.6, t.faint).line_height(px(16.5))),
            )
            .children(card.fits.iter().map(|f| fit_row(f, t))))
        })
        .children(card.reads().map(|spans| rule(div()).text_size(px(13.0)).line_height(px(20.0)).child(sentence(&spans))))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(div().flex().items_center().h(px(34.0)).px(px(10.0)).rounded(px(6.0)).border_w(1.0).border_color(t.rule).text_size(px(13.0)).child(keep))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            button("card-compact", &card.compact_label(), None, Look::Primary, t)
                                .border_0()
                                .when(compacting, |b| b.opacity(0.5))
                                .child(button_hint(&chord, Caps::over(t.ink)))
                                .on_click(move |_, window, cx| on_compact(window, cx)),
                        )
                        .child(div().text_size(px(12.0)).text_color(t.muted).child(SharedString::from(card.cost_line()))),
                )
                .children(failure.map(|why| {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(4.0))
                        .text_size(px(13.0))
                        .text_color(t.alert)
                        .child(SharedString::from(why))
                        .child(div().id("card-retry").text_color(t.ink).underline().cursor_pointer().on_click(move |_, window, cx| on_retry(window, cx)).child("Try again"))
                })),
        )
        .when(card.auto.is_some(), |c| {
            c.child(
                rule(div())
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(div().id("card-auto").cursor_pointer().on_click(move |_, window, cx| on_auto(window, cx)).child(super::composer::small_switch(on, t)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(context::AUTO_LABEL)
                            .child(div().text_size(px(12.0)).text_color(t.faint).child(context::AUTO_DETAIL)),
                    ),
            )
        })
}

/// "Compacted 18 turns · 296k → 22k · 3:11 PM  Read the summary  Undo", between rules; Undo
/// only until the next message is sent.
pub fn divider(done: &Compacted, undoable: bool, on_summary: OnPress, on_undo: OnPress, t: &Waffle) -> Div {
    let line = || div().flex_1().h(px(1.0)).bg(t.rule);
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .text_size(px(12.0))
        .text_color(t.muted)
        .child(line())
        .child(SharedString::from(done.line()))
        .child(div().id("compact-summary").text_color(t.ink).underline().cursor_pointer().on_click(move |_, window, cx| on_summary(window, cx)).child("Read the summary"))
        .when(undoable, |d| d.child(div().id("compact-undo").underline().cursor_pointer().on_click(move |_, window, cx| on_undo(window, cx)).child("Undo")))
        .child(line())
}
