//! The Workspace pages (MCP servers, Skills, Permissions) until they are built.

use gpui::{div, prelude::*, px, Div, FontWeight};
use waffle::Waffle;

use super::parts::{panel, Head};
use crate::domain::layout::Layout;

/// Says the page isn't in this version yet.
pub fn not_yet(l: &Layout, t: &Waffle) -> Div {
    panel(
        Head::default(),
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .py(px(36.0))
            .max_w(px(420.0))
            .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child("Not in this version yet"))
            .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child("Set this up in Claude, Codex or Antigravity for now; Chat uses what they have.")),
        l,
        t,
    )
}
