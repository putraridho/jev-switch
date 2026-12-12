//! The confirm dialog ("Confirm dialog · compact 360", "Dialog & menu · wide 1024"): a scrim
//! over the page and a paper card with a serif title, the body and its actions. Wide, the card
//! is 400 px with the actions on the right; compact, it spans the window less 8 px a side and
//! its actions stack full width, the action above Cancel. It fades in and settles on
//! `spring-firm` while the scrim fades (see [`crate::motion`]).
//!
//! [`overlay`] is the scrim layer the dialog, the bottom sheet and the compact menu share.

use gpui::{
    deferred, div, prelude::*, AnimationExt, AnyElement, BoxShadow, Div, FontWeight, SharedString, Stateful,
};
use crate::zoom::{px, Borders as _};

use crate::button::{icon_label_button, Look};
use crate::motion::Enter;
use crate::text::serif;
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

/// The raised shadow of a card over the scrim: `0 12px 32px rgba(0,0,0,.16)` (a shadow is a
/// shade of black, not a palette colour, so it is not a token).
pub fn raised_shadow() -> Vec<BoxShadow> {
    shadow(12.0, 32.0, 0.16)
}

/// A drop shadow `0 {y}px {blur}px rgba(0,0,0,{alpha})`. CSS blur is twice GPUI's radius.
pub(crate) fn shadow(y: f32, blur: f32, alpha: f32) -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.0), px(y), gpui::black().opacity(alpha)).blur_radius(px(blur / 2.0))]
}

/// The wide card's metrics: what differs between the design's dialogs.
#[derive(Clone, Copy, Debug)]
pub struct Card {
    /// The card's width.
    pub width: f32,
    /// The corner radius.
    pub radius: f32,
    /// The gap between title, body and actions.
    pub gap: f32,
    /// The title's line height.
    pub title_line: f32,
    /// The body's line height.
    pub body_line: f32,
    /// The space above the actions, besides the gap.
    pub actions_top: f32,
    /// A 1 px rule around the card instead of the raised shadow.
    pub ruled: bool,
}

impl Card {
    /// "Dialog & menu · wide 1024": 400 wide, raised on a shadow.
    pub const STANDARD: Self = Self { width: 400.0, radius: 8.0, gap: 8.0, title_line: 32.0, body_line: 20.0, actions_top: 16.0, ruled: false };
    /// Settings' dialogs (SettingsV3 `Dialog`): 420 wide, ruled, no shadow.
    pub const SETTINGS: Self = Self { width: 420.0, radius: 10.0, gap: 12.0, title_line: 30.0, body_line: 21.0, actions_top: 8.0, ruled: true };
}

/// `dialog` over the element it is a child of (which must be `relative`), dismissed by
/// pressing the scrim when `on_scrim` is given.
pub fn dialog(dialog: Dialog, compact: bool, on_scrim: Option<OnScrim>, t: &Waffle) -> impl IntoElement {
    dialog_as(Card::STANDARD, dialog, compact, on_scrim, t)
}

/// [`dialog`] with the metrics of `card` (wide only; compact is the same for every dialog).
pub fn dialog_as(card: Card, dialog: Dialog, compact: bool, on_scrim: Option<OnScrim>, t: &Waffle) -> impl IntoElement {
    let Dialog { title, body, actions } = dialog;
    let wide = !compact;
    let card_view = div()
        .id("dialog-card")
        .flex()
        .flex_col()
        .gap(px(if wide { card.gap } else { 8.0 }))
        .when(compact, |c| c.flex_1().min_w_0().p(px(16.0)))
        .when(wide, |c| c.flex_none().w(px(card.width)).max_w_full().p(px(24.0)))
        .rounded(px(if wide { card.radius } else { 8.0 }))
        .bg(t.paper)
        .text_color(t.ink)
        .when(!(wide && card.ruled), |c| c.shadow(raised_shadow()))
        .when(wide && card.ruled, |c| c.border_w(1.0).border_color(t.rule))
        .child(if compact { serif(title, 20.0, 28.0) } else { serif(title, 24.0, card.title_line) })
        .child(div().flex().flex_col().gap(px(10.0)).text_size(px(14.0)).line_height(px(if wide { card.body_line } else { 20.0 })).text_color(t.muted).child(body))
        .child(actions_row(actions, compact, if wide { card.actions_top } else { 16.0 }));
    let card = keeps_presses(card_view);
    let card = crate::motion::Arrive::arrive(card, "dialog-enter", Enter::Dialog);
    let place = div().size_full().flex().items_center().justify_center().when(compact, |place| place.px(px(8.0))).child(card);
    overlay("dialog", place, on_scrim, 10, t)
}

/// `card` keeps the presses on it: they reach neither the scrim behind it, which closes the
/// layer on a press, nor what lies under it. Every card on a scrim needs it, or a press on one
/// of its buttons closes the layer before the button sees the click.
pub fn keeps_presses<E: InteractiveElement>(card: E) -> E {
    card.occlude().on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// The scrim layer over the element it is a child of (which must be `relative`), drawn after
/// the page at `priority` among the deferred layers. See [`scrim_layer`].
pub fn overlay(
    id: &'static str,
    content: impl IntoElement,
    on_scrim: Option<OnScrim>,
    priority: usize,
    t: &Waffle,
) -> impl IntoElement {
    deferred(scrim_layer(id, content, on_scrim, t)).with_priority(priority)
}

/// The scrim and what sits on it, not yet deferred (for a caller that is already in a
/// deferred layer): the scrim fades in over `base`, `content` (laid out over the whole of it)
/// sits on top, and pressing the scrim calls `on_scrim`.
pub fn scrim_layer(id: &'static str, content: impl IntoElement, on_scrim: Option<OnScrim>, t: &Waffle) -> Stateful<Div> {
    let scrim = fading_scrim(id, t);
    div()
        .id(SharedString::from(format!("{id}-overlay")))
        .absolute()
        .inset_0()
        .occlude()
        .when_some(on_scrim, |s, f| s.on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| f(window, cx)))
        .child(scrim)
        .child(div().absolute().inset_0().child(content))
}

/// The scrim itself, laid over the whole of the element it is a child of: it fades in over
/// `base`. A layer that draws its own panel puts this first, the panel after it.
pub fn fading_scrim(id: &str, t: &Waffle) -> gpui::AnimationElement<Div> {
    div().absolute().inset_0().bg(t.scrim).with_animation(SharedString::from(format!("{id}-scrim")), Enter::Scrim.animation(), |scrim, p| scrim.opacity(Enter::Scrim.opacity(p)))
}

/// `content` laid over the element it is a child of and `above` px higher, so a scrim in it
/// also covers what sits over that element (the window's header).
pub fn lifted(above: f32, content: impl IntoElement) -> Div {
    div().absolute().top(px(-above)).left_0().right_0().bottom_0().child(content)
}

/// A dialog's button as the frames draw it: wide, h 32, pad 0 14, 13 px medium; compact,
/// h 40, 14 px, the full width. [`Look::Default`] is the Cancel: a 1.5 px faint border, no
/// fill. The other looks keep their fill ([`Look::Primary`] ink, [`Look::DangerFill`] alert).
pub fn action(id: impl Into<SharedString>, label: &str, look: Look, compact: bool, t: &Waffle) -> Stateful<Div> {
    let button = icon_label_button(id, None, label, None, look, t).font_weight(FontWeight::MEDIUM);
    let button = match look {
        Look::Default => button.border(px(1.5)).border_color(t.faint).bg(gpui::transparent_black()),
        _ => button,
    };
    if compact {
        button.w_full().h(px(40.0)).justify_center().text_size(px(14.0))
    } else {
        button.px(px(14.0))
    }
}

fn actions_row(actions: Vec<AnyElement>, compact: bool, top: f32) -> Div {
    let row = div().flex().gap(px(8.0)).mt(px(top));
    if compact {
        row.flex_col_reverse().children(actions)
    } else {
        row.justify_end().children(actions)
    }
}
