//! GPUI interface layer for Turnout's center column, composer, menus, attachment preview and spec sheet.

pub mod composer;
pub mod markdown;
pub mod overlays;
pub mod turns;

use gpui::{div, prelude::*, Div};
use turnout_kit::Palette;

use crate::domain::CenterColumnModel;

/// Renders the complete `Center` column (`Conversation` + `ComposerDock`).
pub fn render_center_column(model: &CenterColumnModel, p: &Palette) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .child(turns::render_conversation(&model.items, p))
        .child(composer::render_composer_dock(
            model.workers.as_ref(),
            &model.composer,
            model.session_bar.as_ref(),
            p,
        ))
}
