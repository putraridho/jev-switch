//! The first-run screen: the heading, one row per provider, Start at login and Continue, in
//! a centred column; at compact Continue is a full-width footer that stays in view.

use gpui::{div, prelude::*, AnyElement, App, ClickEvent, Div, FontWeight, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, Look};
use waffle::icon::Icon;
use waffle::switch::switch;
use waffle::text::serif;
use waffle::Waffle;

use crate::domain::first_run::{self, Row, Standing};
use crate::domain::sizes::FirstRunSizes;

/// A press: on the switch, or on Continue.
pub type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What the screen shows besides its rows.
pub struct Parts<'a> {
    /// The providers.
    pub rows: &'a [Row],
    /// Start at login is on.
    pub autostart: bool,
    /// A setting that could not be saved, said under the switch.
    pub problem: Option<&'static str>,
    /// Flips Start at login.
    pub toggle: Press,
    /// Passes the screen.
    pub proceed: Press,
}

/// The design leaves the names and the switch's words at the font's normal line height,
/// which is 1.5 of the size in DM Sans.
const NAME_LINE: f32 = 21.0;
const HINT_LINE: f32 = 19.5;

/// The screen.
pub fn screen(parts: Parts<'_>, sizes: &FirstRunSizes, t: &Waffle) -> AnyElement {
    let Parts { rows, autostart, problem, toggle, proceed } = parts;
    let header = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(serif(first_run::TITLE, sizes.title, sizes.title_line).text_color(t.ink))
        .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(first_run::LEAD));
    let last = rows.len().saturating_sub(1);
    let providers = div()
        .flex()
        .flex_col()
        .pt(px(sizes.providers_top))
        .border_t_w(1.0)
        .border_color(t.rule)
        .child(div().py(px(4.0)).text_size(px(14.0)).line_height(px(NAME_LINE)).font_weight(FontWeight::SEMIBOLD).child(first_run::PROVIDERS))
        .children(rows.iter().enumerate().map(|(index, row)| provider_row(row, index < last, t)));
    let login = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .pt(px(sizes.login_top))
        .border_t_w(1.0)
        .border_color(t.rule)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .min_w_0()
                .child(div().text_size(px(14.0)).line_height(px(NAME_LINE)).child(first_run::START_AT_LOGIN))
                .child(div().text_size(px(13.0)).line_height(px(HINT_LINE)).text_color(t.muted).child(first_run::start_at_login_hint(sizes.compact))),
        )
        .child(switch("first-run-autostart", autostart, t).on_click(toggle));
    let problem = problem.map(|text| div().mt(px(8.0 - sizes.gap)).text_size(px(13.0)).line_height(px(20.0)).text_color(t.alert).child(text));
    let go = button("first-run-continue", first_run::CONTINUE, None, Look::Primary, t).on_click(proceed);
    let column = div()
        .flex()
        .flex_col()
        .gap(px(sizes.gap))
        .w_full()
        .max_w(px(FirstRunSizes::COLUMN + 2.0 * sizes.pad))
        .mx_auto()
        .px(px(sizes.pad))
        .pt(px(sizes.top))
        .child(header)
        .child(providers)
        .child(login)
        .children(problem);
    if sizes.compact {
        let footer = div()
            .flex()
            .flex_none()
            .pt(px(12.0))
            .pb(px(16.0))
            .px(px(sizes.pad))
            .border_t_w(1.0)
            .border_color(t.rule)
            .bg(t.paper)
            .child(go.flex_1().justify_center());
        return div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(div().id("first-run").flex_1().min_h_0().overflow_y_scroll().child(column.pb(px(sizes.gap))))
            .child(footer)
            .into_any_element();
    }
    div()
        .id("first-run")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(column.pb(px(48.0)).child(div().flex().justify_end().child(go)))
        .into_any_element()
}

/// The mark before a row: a check once found, dots while asking, a dash before setup, a
/// warning when something is in the way.
fn mark(standing: Standing, t: &Waffle) -> AnyElement {
    let (icon, color) = match standing {
        Standing::Found => (Icon::Check, t.ink),
        Standing::Checking => (Icon::Dots, t.faint),
        Standing::NotSetUp => (Icon::Dash, t.faint),
        Standing::Problem => (Icon::Warn, t.stale),
    };
    icon.draw(16.0, color).into_any_element()
}

fn provider_row(row: &Row, rule_below: bool, t: &Waffle) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(12.0))
        .py(px(12.0))
        .when(rule_below, |r| r.border_b_w(1.0).border_color(t.rule))
        .child(div().flex_none().pt(px(2.0)).child(mark(row.standing, t)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        // The width of the space before "·" in the design's one line of text.
                        .gap(px(3.0))
                        .text_size(px(14.0))
                        .line_height(px(NAME_LINE))
                        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(t.ink).child(row.name))
                        .child(div().text_color(t.muted).child(format!("· {}", row.status))),
                )
                .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(row.next.clone())),
        )
}
