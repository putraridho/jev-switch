//! The session open in the terminal too: who typed a turn, the turn running there with the
//! step it is on, and one line on how the two places share the session.

use gpui::{div, prelude::*, px, Div};
use turnout_core::domain::elsewhere::{Place, RunningThere};

use crate::icon::Icon;
use crate::theme::{face, Palette, Type};

/// "Typed in the terminal · 6:52 PM", above a message typed there.
pub fn typed_label(place: Place, asked_ms: u64, t: Type) -> Div {
    let when = crate::attachments::wall_clock(asked_ms);
    div()
        .flex()
        .items_center()
        .gap(t.len(6.0))
        .text_size(t.small())
        .text_color(Palette::faint())
        .child(Icon::Terminal.view(t.icon(), Palette::faint()))
        .child(if when.is_empty() {
            format!("Typed {}", place.phrase())
        } else {
            format!("Typed {} · {when}", place.phrase())
        })
}

/// The turn running in the other program: what was sent there, and what it is doing now.
pub fn running_there(there: &RunningThere, t: Type) -> Div {
    let (verb, object) = there.activity();
    let mut now = div()
        .flex()
        .items_center()
        .gap(t.len(8.0))
        .text_color(Palette::text2())
        .child(div().size(t.len(6.0)).rounded_full().bg(Palette::text()))
        .child(format!("{} is {verb}", there.who()));
    if !object.is_empty() {
        now = now.child(
            div()
                .min_w_0()
                .truncate()
                .font_family(face::MONO)
                .text_size(t.mono())
                .text_color(Palette::text())
                .child(object.to_owned()),
        );
    }
    let mut col = div().flex().flex_col().gap(t.len(12.0));
    if !there.prompt.is_empty() {
        col = col.child(
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap(t.len(6.0))
                .child(typed_label(there.place, there.started_ms, t))
                .child(
                    div()
                        .max_w(gpui::relative(0.8))
                        .px(t.len(14.0))
                        .py(t.len(8.0))
                        .rounded(px(14.0))
                        .bg(Palette::surface())
                        .child(there.prompt.clone()),
                ),
        );
    }
    col.child(now)
}

/// One line on how the session is shared with the other program.
pub fn two_places(place: Place, t: Type) -> Div {
    div()
        .flex()
        .items_center()
        .gap(t.len(10.0))
        .px(t.len(16.0))
        .py(t.len(12.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Palette::line())
        .text_size(t.small())
        .child(Icon::Terminal.view(t.icon(), Palette::muted()))
        .child(
            div()
                .flex_none()
                .text_color(Palette::text2())
                .child("One session, two places"),
        )
        .child(
            div()
                .min_w_0()
                .text_color(Palette::muted())
                .truncate()
                .child(format!(
                    "Turns show here and {}. A message waits while the other runs a turn.",
                    match place {
                        Place::Terminal => "in the terminal",
                        Place::Turnout => "in the other window",
                    }
                )),
        )
}
