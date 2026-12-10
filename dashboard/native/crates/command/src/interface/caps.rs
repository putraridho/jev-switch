//! Keycaps and inline hints, drawn from strokes in the platform's own words.

use gpui::{div, prelude::*, Div, SharedString};
use waffle::zoom::Borders;
use waffle::px;
use waffle::theme::face;
use waffle::Waffle;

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
}

/// One cap: mono 11.5, at least 22 × 22, a 2 px bottom edge.
pub fn cap(label: impl Into<SharedString>, look: Look, t: &Waffle) -> Div {
    let on_row = look == Look::OnRow;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(22.0))
        .h(px(22.0))
        .px(px(6.0))
        .rounded(px(5.0))
        .border_w(1.0)
        .border_color(if on_row { gpui::transparent_black() } else { t.rule })
        .when(!on_row, |c| c.border_b_w(2.0))
        .bg(if on_row { gpui::hsla(0.0, 0.0, 0.5, 0.18) } else { t.paper })
        .font_family(face::MONO)
        .text_size(px(11.5))
        .text_color(match look {
            Look::Normal => t.ink,
            Look::Dim => t.faint,
            Look::OnRow => t.ink,
        })
        .whitespace_nowrap()
        .child(label.into())
}

/// A stroke as a row of caps, 3 px apart.
pub fn caps(stroke: &Stroke, platform: Platform, look: Look, t: &Waffle) -> Div {
    div().flex().flex_none().items_center().gap(px(3.0)).children(stroke.caps(platform).into_iter().map(|label| cap(label, look, t)))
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
