//! The confirm dialog: a scrim over the page and a paper card with a title, the body and its
//! actions on the right (stacked full width when compact).

use gpui::{deferred, div, prelude::*, px, AnyElement, Div, FontWeight, SharedString};

use crate::theme::Waffle;

/// A dialog's words and buttons.
pub struct Dialog {
    /// The question ("Reset limits & alerts?").
    pub title: SharedString,
    /// What happens.
    pub body: AnyElement,
    /// Cancel first, the action last.
    pub actions: Vec<AnyElement>,
}

/// What pressing the scrim does.
pub type OnScrim = Box<dyn Fn(&mut gpui::Window, &mut gpui::App)>;

/// `dialog` over the element it is a child of (which must be `relative`), dismissed by
/// pressing the scrim when `on_scrim` is given.
pub fn dialog(dialog: Dialog, compact: bool, on_scrim: Option<OnScrim>, t: &Waffle) -> impl IntoElement {
    let Dialog { title, body, actions } = dialog;
    let card = div()
        .id("dialog-card")
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w(px(if compact { 320.0 } else { 440.0 }))
        .max_w_full()
        .p(px(20.0))
        .rounded(px(12.0))
        .bg(t.paper)
        .border_1()
        .border_color(t.rule)
        .shadow_lg()
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().text_size(px(17.0)).line_height(px(24.0)).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(div().flex().flex_col().gap(px(10.0)).text_size(px(14.0)).line_height(px(21.0)).text_color(t.muted).child(body))
        .child(actions_row(actions, compact));
    let scrim = div()
        .id("dialog-scrim")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .p(px(16.0))
        .bg(t.scrim)
        .occlude()
        .when_some(on_scrim, |s, f| s.on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| f(window, cx)))
        .child(card);
    deferred(scrim).with_priority(10)
}

fn actions_row(actions: Vec<AnyElement>, compact: bool) -> Div {
    let row = div().flex().gap(px(8.0)).pt(px(8.0));
    if compact {
        row.flex_col_reverse().children(actions)
    } else {
        row.justify_end().children(actions)
    }
}
