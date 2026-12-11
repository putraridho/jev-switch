//! The reroute note among a turn's steps: one quiet row (a faint ↷, the cause in a few words,
//! who took over), the set-aside answer behind "What Codex said ›", and the way forward under
//! an answer that stands. No alert colour: nothing failed that you need to fix. Numbers follow
//! `WorktreesRewind.tsx` (`Reroute`).

use std::rc::Rc;

use gpui::{div, prelude::*, App, Div, SharedString, Window};
use waffle::button::{small_button, Look};
use waffle::text::tracked;
use waffle::{px, Waffle};

use super::conversation::Inline;
use crate::domain::reroute::{Offer, Reroute};
use crate::domain::transcript::TurnId;

/// A reroute note, worded.
#[derive(Clone, Debug)]
pub struct NoteModel {
    /// The sentence.
    pub note: SharedString,
    /// "What Codex said", when the set-aside answer was kept.
    pub more: Option<SharedString>,
    /// The set-aside answer: its label and its text.
    pub aside: Option<(SharedString, Inline)>,
}

impl NoteModel {
    /// Words `reroute`.
    pub fn of(reroute: &Reroute) -> Self {
        Self {
            note: reroute.note().into(),
            more: reroute.more().map(Into::into),
            aside: reroute.aside.as_ref().map(|aside| (aside.label.clone().into(), Inline::parse(&aside.text))),
        }
    }
}

/// What the buttons under a standing answer do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OfferAction {
    /// Send the turn again, pinned to this provider.
    Retry(String),
    /// Copy this command.
    Copy(String),
}

/// What pressing an offer's button does.
pub type OnOffer = Rc<dyn Fn(OfferAction, &mut Window, &mut App)>;

/// The note row; `open` shows the set-aside answer under it, and `toggle` opens or closes it.
pub fn note_row(model: &NoteModel, turn: TurnId, open: bool, toggle: super::conversation::OnThoughts, t: &Waffle) -> Div {
    let more = model.more.as_ref().map(|more| {
        div()
            .id(("reroute-more", turn.0 as usize))
            .flex_none()
            .whitespace_nowrap()
            .text_color(t.muted)
            .underline()
            .cursor_pointer()
            .child(SharedString::from(format!("{more} {}", if open { "▴" } else { "›" })))
            .on_click(move |_, window, cx| toggle(turn, window, cx))
    });
    let row = div()
        .flex()
        .items_baseline()
        .gap(px(10.0))
        .text_size(px(13.0))
        .line_height(px(22.0))
        .child(div().w(px(10.0)).flex_none().text_color(t.faint).child("↷"))
        .child(div().flex_1().min_w_0().text_color(t.muted).child(model.note.clone()))
        .children(more);
    let quote = model.aside.as_ref().filter(|_| open).map(|(label, text)| {
        div()
            .ml(px(20.0))
            .py(px(2.0))
            .pl(px(12.0))
            .border_l(px(2.0))
            .border_color(t.rule)
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(tracked(label, 11.0, 0.6, t.faint).line_height(px(16.0)).flex_wrap())
            .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(text.styled(t.muted, t)))
    });
    div().flex().flex_col().gap(px(6.0)).child(row).children(quote)
}

/// "Try this turn on Claude" and "Copy the command", under the answer that stands.
pub fn offer(offer: &Offer, on: &OnOffer, t: &Waffle) -> Div {
    let retry = {
        let (on, provider) = (Rc::clone(on), offer.provider.clone());
        small_button("reroute-retry", &format!("Try this turn on {}", offer.provider), Look::Default, t).on_click(move |_, window, cx| on(OfferAction::Retry(provider.clone()), window, cx))
    };
    let copy = offer.command.clone().map(|command| {
        let on = Rc::clone(on);
        small_button("reroute-copy", "Copy the command", Look::Text, t).border_color(gpui::transparent_black()).text_color(t.muted).on_click(move |_, window, cx| on(OfferAction::Copy(command.clone()), window, cx))
    });
    div().flex().flex_wrap().gap(px(8.0)).child(retry).children(copy)
}
