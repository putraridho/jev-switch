//! The Changes link of an agent's peek: the branch's name with its +/− in the meta line, and
//! the underlined "Changes" that opens the sheet.

use gpui::{div, prelude::*, px, App, Div, ElementId, SharedString, Stateful, Window};
use waffle::theme::face;
use waffle::Waffle;

use super::parts::counts;
use crate::domain::branch::Branch;

/// The branch in the meta line: its name in mono, then "+31 −2".
pub fn branch_span(branch: &Branch, t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(div().font_family(face::MONO).text_size(px(12.0)).text_color(t.muted).child(SharedString::from(branch.name.clone())))
        .child(counts(branch.totals.added, branch.totals.removed, t))
}

/// The underlined "Changes" link.
pub fn changes_link(id: impl Into<ElementId>, t: &Waffle, open: impl Fn(&mut Window, &mut App) + 'static) -> Stateful<Div> {
    div().id(id.into()).cursor_pointer().text_color(t.ink).underline().on_click(move |_, window, cx| open(window, cx)).child("Changes")
}
