//! Keycaps and inline hints, drawn from strokes in the platform's own words, as Waffle keycaps.

use gpui::{div, prelude::*, Div, SharedString};
use waffle::keycap::{keycap, keycaps, CAP};
use waffle::px;
use waffle::{Caps, KeyTone, Waffle};

use crate::domain::platform::Platform;
use crate::domain::stroke::Stroke;

/// How a cap is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Look {
    /// Ink on paper.
    Normal,
    /// Faint: a single key while the switch is off.
    Dim,
    /// On a selected row: no edge, a grey wash.
    OnRow,
    /// Keys taken by another command: a clash in Settings › Keyboard.
    Clash,
}

impl Look {
    fn caps(self, t: &Waffle) -> Caps {
        Caps::on(t).tone(match self {
            Look::Normal => KeyTone::Plain,
            Look::Dim => KeyTone::Dim,
            Look::OnRow => KeyTone::Row,
            Look::Clash => KeyTone::Alert,
        })
    }
}

/// One cap: a Waffle keycap at [`CAP`] size (22 px, a 2 px lip).
pub fn cap(label: impl Into<SharedString>, look: Look, t: &Waffle) -> Div {
    keycap(label, CAP, look.caps(t))
}

/// A stroke as a row of caps.
pub fn caps(stroke: &Stroke, platform: Platform, look: Look, t: &Waffle) -> Div {
    keycaps(stroke.caps(platform), CAP, look.caps(t))
}

/// The keys of one command: the strokes, then "or" and the single keys.
pub fn keys(strokes: &[Stroke], singles: &[Stroke], singles_on: bool, platform: Platform, t: &Waffle) -> Div {
    let alt = if singles_on { Look::Normal } else { Look::Dim };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_end()
        .gap(px(6.0))
        .children(strokes.iter().map(|s| caps(s, platform, Look::Normal, t)))
        .when(!strokes.is_empty() && !singles.is_empty(), |row| row.child(div().text_size(px(11.0)).text_color(t.faint).child("or")))
        .children(singles.iter().map(|s| caps(s, platform, alt, t)))
}
