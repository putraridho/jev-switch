//! Turn outcomes and notices: the status line under a failed or stopped turn, the failover
//! note in a turn's steps, the card when no provider could take a turn, the banners above the
//! box (at its limit, couldn't send), queued messages, the refusal line and the
//! loading placeholders, plus the overlay sheet the rail opens in at medium widths.
//!
//! Each view takes its own view model, built once per change by `domain::outcomes` (every
//! sentence lives there), and draws with Waffle tokens only. The Chat screen composes them.

use std::rc::Rc;

use gpui::{div, prelude::*, relative, AnyElement, App, Div, FontWeight, Hsla, SharedString, StyledText, TextRun, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{icon_label_button, Look};
use waffle::text::{line_counts, serif};
use waffle::{face, root_font, Waffle};

use crate::domain::outcomes::{
    Act, Action, Banner, Emphasis, NoRoute, StatusLine, Tone, CLOSE, OPENING_LINES, QUEUE_EDIT, QUEUE_HINT, SESSION_LINES,
};

/// The design's "normal" line height: DM Sans sets lines at 1.5 × the font size.
const NORMAL: gpui::DefiniteLength = gpui::DefiniteLength::Fraction(1.5);

/// The mark's colour for a tone (alert, stale, or `quiet`).
fn mark_color(tone: Tone, quiet: Hsla, t: &Waffle) -> Hsla {
    match tone {
        Tone::Fail => t.alert,
        Tone::Wait => t.stale,
        Tone::Quiet => quiet,
    }
}

/// A mark: bold, in its tone's colour, never shrinking.
fn mark(mark: &'static str, color: Hsla) -> Div {
    div().flex_none().font_weight(FontWeight::BOLD).text_color(color).child(mark)
}

/// A mark centred in a box one `em` wide: the design's marks fall back to a system face whose
/// ✗ and ■ are a full em wide, where Waffle's marks face draws them narrower.
fn em_mark(glyph: &'static str, color: Hsla, em: f32) -> Div {
    mark(glyph, color).w(px(em)).flex().justify_center()
}

/// Where an action sits, which sets its height and how the main one is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Place {
    /// Under a status line or in a banner: h 28 (36 when stacked), the main one outlined faint.
    Row,
    /// In a card: h 32 (40 when stacked, full width), the main one ink.
    Card,
}

/// One of the design's Chat buttons (`Btn`): 13 px medium, pad 0 12, r 6.
fn action_button(id: impl Into<SharedString>, action: &Action, place: Place, stacked: bool, t: &Waffle) -> AnyElement {
    let look = match (action.emphasis, place) {
        (Emphasis::Main, Place::Card) => Look::Primary,
        (Emphasis::Main, Place::Row) => Look::Outline,
        (Emphasis::Other, _) => Look::Default,
        (Emphasis::Quiet, _) => Look::Text,
    };
    let height = match (place, stacked) {
        (Place::Row, false) => 28.0,
        (Place::Row, true) => 36.0,
        (Place::Card, false) => 32.0,
        (Place::Card, true) => 40.0,
    };
    let button = icon_label_button(id, None, &action.label, None, look, t)
        .h(px(height))
        .px(px(12.0))
        .justify_center()
        .font_weight(FontWeight::MEDIUM)
        .when(action.emphasis == Emphasis::Quiet, |b| b.border_0().text_color(t.muted))
        .when(place == Place::Card && stacked, |b| b.w_full())
        .children(action.lines.map(|(added, removed)| line_counts(added, removed, t)));
    button.into_any_element()
}

/// What pressing a button under a status line does: its act.
pub type OnAction = Rc<dyn Fn(Act, &mut Window, &mut App)>;

/// The status line under a turn that did not finish (failed, stopped): the mark, the bold
/// headline and the muted detail on 13/20, then the buttons 18 px in. `stacked` is the
/// compact size, where buttons grow to 36. Pressing a button calls `on` with its act.
pub fn status_line(id: &str, line: &StatusLine, stacked: bool, on: &OnAction, t: &Waffle) -> Div {
    let headline_len = line.headline.len();
    let text = format!("{} {}", line.headline, line.detail);
    let base = root_font();
    let runs = vec![
        TextRun {
            len: headline_len + 1,
            font: gpui::Font { weight: FontWeight::BOLD, ..base.clone() },
            color: t.ink,
            background_color: None,
            underline: None,
            strikethrough: None,
        },
        TextRun { len: line.detail.len(), font: base, color: t.muted, background_color: None, underline: None, strikethrough: None },
    ];
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .text_size(px(13.0))
                .line_height(px(20.0))
                .child(em_mark(line.mark, mark_color(line.tone, t.muted, t), 13.0))
                .child(div().flex_1().min_w_0().child(StyledText::new(text).with_runs(runs))),
        )
        .when(!line.actions.is_empty(), |d| {
            d.child(div().flex().flex_wrap().gap(px(8.0)).pl(px(18.0)).children(
                line.actions.iter().enumerate().map(|(i, a)| {
                    let (on, act) = (Rc::clone(on), a.act);
                    div().id(SharedString::from(format!("{id}-press-{i}"))).child(action_button(format!("{id}-{i}"), a, Place::Row, stacked, t)).on_click(move |_, window, cx| on(act, window, cx))
                }),
            ))
        })
}

/// A note among a turn's steps (13/22): a 10 px mark, then one muted line that ends in an
/// ellipsis rather than wrapping ("Claude hit its 5-hour limit mid-turn · back at 4:10 PM").
pub fn note_row(text: impl Into<SharedString>, tone: Tone, t: &Waffle) -> Div {
    div()
        .flex()
        .gap(px(10.0))
        .text_size(px(13.0))
        .line_height(px(22.0))
        .child(mark("■", mark_color(tone, t.faint, t)).w(px(10.0)))
        .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().text_color(t.muted).child(text.into()))
}

/// The card shown in place of a reply when no provider could take the turn: rule border,
/// r 8, pad 16 (14 compact), each provider's reason, what happens to the message, the
/// buttons (stacked full width when compact).
pub fn no_route_card(card: &NoRoute, compact: bool, t: &Waffle) -> Div {
    div()
        .line_height(NORMAL)
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(if compact { 14.0 } else { 16.0 }))
        .border_w(1.0)
        .border_color(t.rule)
        .rounded(px(8.0))
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .items_baseline()
                .child(mark("■", t.alert).text_size(px(16.0)))
                .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(card.title)),
        )
        .child(div().flex().flex_col().gap(px(4.0)).text_size(px(13.0)).children(card.reasons.iter().map(|(who, why)| {
            div()
                .flex()
                .gap(px(12.0))
                .child(div().w(px(84.0)).flex_none().font_weight(FontWeight::MEDIUM).child(*who))
                .child(div().flex_1().min_w_0().text_color(t.muted).child(why.clone()))
        })))
        .child(div().text_size(px(13.0)).text_color(t.muted).child(card.kept.clone()))
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .flex_wrap()
                .when(compact, |d| d.flex_col())
                .children(card.actions.iter().enumerate().map(|(i, a)| action_button(format!("noroute-{i}"), a, Place::Card, compact, t))),
        )
}

/// A banner above the box (at its limit, couldn't send): pad 8 8 8 12, r 6, 13/18; a
/// failure gets an alert border, a wait a rule border. The action sits on the right.
pub fn banner(id: &str, banner: &Banner, t: &Waffle) -> Div {
    let fail = banner.tone == Tone::Fail;
    let action = banner.action.as_ref().map(|a| match a.emphasis {
        // The design's quiet link ("Usage"): 12 px muted, pad 0 6, no border.
        Emphasis::Quiet => div()
            .id(SharedString::from(format!("{id}-action")))
            .flex_none()
            .px(px(6.0))
            .text_size(px(12.0))
            .text_color(t.muted)
            .whitespace_nowrap()
            .cursor_pointer()
            .child(a.label.clone())
            .into_any_element(),
        _ => action_button(format!("{id}-action"), a, Place::Row, false, t),
    });
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .pt(px(8.0))
        .pr(px(8.0))
        .pb(px(8.0))
        .pl(px(12.0))
        .rounded(px(6.0))
        .border_w(1.0)
        .border_color(if fail { t.alert } else { t.rule })
        .text_size(px(13.0))
        .line_height(px(18.0))
        .child(em_mark(banner.mark, mark_color(banner.tone, t.muted, t), 13.0))
        .child(div().flex_1().min_w_0().child(banner.text.clone()))
        .children(action)
}

/// What a queued message's buttons do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueAction {
    /// Take it back into the box to edit.
    Edit,
    /// Drop it.
    Remove,
}

/// What pressing a queue button does.
pub type OnPress = Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App)>;

/// A queued message as its row shows it: what was typed, and the files it carries in a few
/// words ("settings-dark.png", "settings-dark.png +2"), when it carries any.
#[derive(Clone, Debug, Default)]
pub struct Queued {
    /// What was typed.
    pub text: SharedString,
    /// The files it carries, in a few words.
    pub files: Option<SharedString>,
}

impl Queued {
    /// A message of text alone.
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), files: None }
    }

    /// `text` with the files named `names`, first first.
    pub fn with_files<'a>(text: impl Into<SharedString>, mut names: impl ExactSizeIterator<Item = &'a str>) -> Self {
        let more = names.len().saturating_sub(1);
        let files = names.next().map(|first| SharedString::from(if more == 0 { first.to_owned() } else { format!("{first} +{more}") }));
        Self { text: text.into(), files }
    }
}

/// Queued messages above the box: the heading (and, wider than compact, the hint), then one
/// chip row per message (h 36, r 6): its number, the text cut with an ellipsis, the files it
/// carries (a paperclip and their names, faint), Edit and ×.
pub fn queue_list(title: impl Into<SharedString>, messages: &[Queued], compact: bool, t: &Waffle, on_press: &dyn Fn(usize, QueueAction) -> OnPress) -> Div {
    div()
        .line_height(NORMAL)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(12.0))
                .text_color(t.muted)
                .child(title.into())
                .when(!compact, |d| d.child(div().text_color(t.faint).child(QUEUE_HINT))),
        )
        .children(messages.iter().enumerate().map(|(i, message)| {
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .h(px(36.0))
                .pl(px(12.0))
                .pr(px(4.0))
                .rounded(px(6.0))
                .bg(t.chip)
                .text_size(px(14.0))
                .child(div().w(px(12.0)).flex_none().text_color(t.faint).child(SharedString::from((i + 1).to_string())))
                .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(message.text.clone()))
                .children(message.files.clone().map(|files| {
                    // The files give way before the text does, down to a few letters.
                    div()
                        .flex()
                        .flex_shrink(1.0)
                        .min_w(px(48.0))
                        .max_w(px(220.0))
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(12.0))
                        .text_color(t.faint)
                        .child(super::attach::clip(12.0, t.faint))
                        .child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().font_family(face::MONO).child(files))
                }))
                .child(
                    div()
                        .id(SharedString::from(format!("queue-edit-{i}")))
                        .px(px(6.0))
                        .text_size(px(12.0))
                        .text_color(t.muted)
                        .cursor_pointer()
                        .on_click(on_press(i, QueueAction::Edit))
                        .child(QUEUE_EDIT),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("queue-remove-{i}")))
                        .w(px(28.0))
                        .flex()
                        .justify_center()
                        .text_color(t.muted)
                        .cursor_pointer()
                        .on_click(on_press(i, QueueAction::Remove))
                        .child("×"),
                )
        }))
}

/// The line under refused chips in the box: 12 px alert, pad 8 14 0.
pub fn refusal_line(text: impl Into<SharedString>, t: &Waffle) -> Div {
    div().pt(px(8.0)).px(px(14.0)).text_size(px(12.0)).line_height(NORMAL).text_color(t.alert).child(text.into())
}

/// Three 5 px dots fading out, the loading mark, pulsing.
fn dots(t: &Waffle) -> Div {
    waffle::dots::pulsing(&[1.0, 0.6, 0.3], 5.0, 3.0, t.ink)
}

/// A placeholder bar: chip fill, r 4.
fn bar(height: f32, width: f32, t: &Waffle) -> Div {
    div().h(px(height)).w(relative(width)).rounded(px(4.0)).bg(t.chip)
}

/// The conversation while a session opens: the dots and "Opening “…”" (14 semibold), four
/// placeholder lines (h 14), then "Reading 18 turns…" in muted 12.
pub fn opening(title: impl Into<SharedString>, reading: impl Into<SharedString>, t: &Waffle) -> Div {
    div()
        .line_height(NORMAL)
        .flex()
        .flex_col()
        .gap(px(14.0))
        .pb(px(20.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(14.0))
                .child(dots(t))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into())),
        )
        .children(OPENING_LINES.map(|w| bar(14.0, w, t)))
        .child(div().text_size(px(12.0)).text_color(t.muted).child(reading.into()))
}

/// The sessions list while it loads: six title bars (h 12) each over a 40% meta bar (h 10).
pub fn sessions_loading(t: &Waffle) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .py(px(4.0))
        .px(px(8.0))
        .children(SESSION_LINES.map(|w| div().flex().flex_col().gap(px(6.0)).child(bar(12.0, w, t)).child(bar(10.0, 0.4, t))))
}

/// A sheet from the right over a scrim (the rail at medium widths): `width` wide, paper,
/// rule border on the left, pad 16 24, gap 24, the title in serif 28 with a close ×, then
/// `body`. Clicking the scrim or × calls `close`.
pub fn overlay_sheet(
    title: impl Into<SharedString>,
    width: f32,
    body: impl IntoElement,
    close: Option<super::split::Close>,
    t: &Waffle,
) -> Div {
    let on_x = close.clone();
    // It slides in from the right over a fading scrim (Motion: drawers on spring-firm).
    let panel = div()
            .id("overlay-sheet-panel")
            .w(px(width))
            .h_full()
            .bg(t.paper)
            .border_l_w(1.0)
            .border_color(t.rule)
            .shadow(vec![gpui::BoxShadow { color: t.sheet, offset: gpui::point(px(-8.0), px(0.0)), blur_radius: px(32.0), spread_radius: px(0.0), inset: false }])
            .flex()
            .flex_col()
            .gap(px(24.0))
            .py(px(16.0))
            .px(px(24.0))
            .overflow_hidden()
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .child(serif(title, 28.0, 30.0))
                    .child(
                        div()
                            .id(CLOSE)
                            .size(px(32.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .text_size(px(18.0))
                            .text_color(t.muted)
                            .hover(|s| s.bg(t.hover).text_color(t.ink))
                            .cursor_pointer()
                            .when_some(on_x, |btn, close| btn.on_click(move |_, window, cx| close(window, cx)))
                            .child("×"),
                    ),
            )
            // The body scrolls under the title, so nothing in it is cut off by a short window.
            .child(div().id("overlay-sheet-body").flex_1().min_h_0().overflow_y_scroll().child(body));
    let scrim = div()
        .id("overlay-sheet-scrim")
        .absolute()
        .inset_0()
        .when_some(close, |s, close| s.on_click(move |_, window, cx| close(window, cx)))
        .child(waffle::dialog::fading_scrim("overlay-sheet", t));
    div()
        .absolute()
        .inset_0()
        .flex()
        .justify_end()
        .child(scrim)
        .child(waffle::motion::Arrive::arrive_over(panel, "overlay-sheet-enter", waffle::motion::Enter::Drawer { from_right: true }, width))
}


#[cfg(test)]
mod tests {
    use super::Queued;

    #[test]
    fn a_queued_row_names_its_first_file_and_counts_the_rest() {
        assert_eq!(Queued::text("hi").files, None);
        assert_eq!(Queued::with_files("hi", ["a.png"].into_iter()).files.as_deref(), Some("a.png"));
        assert_eq!(Queued::with_files("", ["a.png", "b.css", "c.md"].into_iter()).files.as_deref(), Some("a.png +2"));
        assert_eq!(Queued::with_files("hi", std::iter::empty()).files, None);
    }
}
