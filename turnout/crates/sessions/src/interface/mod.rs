//! GPUI views for `SessionsPane`, `TurnoutSessionSwitcher` and `TurnoutTerminalPresence`.

use gpui::{div, prelude::*, px, Div, FontWeight, SharedString};
use turnout_kit::interface::parts::{pane_header, status_dot, turnout_icon};
use turnout_kit::{IconName, Palette, Status, MONO};

use crate::domain::{NarrowSwitcher, SessionsSidebar};

/// Renders the `256 px` left `SessionsPane` rail.
pub fn render_sessions_pane(model: &SessionsSidebar, p: &Palette) -> Div {
    let mut list = div().flex().flex_col().gap(px(1.0)).px(px(8.0));
    for group in &model.groups {
        if let Some(label) = &group.label {
            list = list.child(
                div()
                    .pt(px(12.0))
                    .pb(px(4.0))
                    .pl(px(22.0))
                    .pr(px(8.0))
                    .text_size(px(12.0))
                    .text_color(p.faint)
                    .child(SharedString::from(label.clone())),
            );
        }
        for row in &group.rows {
            let note_color = match row.status {
                Status::Failed => p.failed,
                Status::Needs => p.needs,
                _ => p.muted,
            };
            let mut text_col = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .line_height(px(20.0))
                                .font_weight(if row.selected { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                                .child(SharedString::from(row.title.clone())),
                        )
                        .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(row.time.clone()))),
                );
            if !row.note.is_empty() {
                text_col = text_col.child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(note_color)
                        .truncate()
                        .child(SharedString::from(row.note.clone())),
                );
            }
            list = list.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.0))
                    .py(px(6.0))
                    .px(px(8.0))
                    .rounded(px(8.0))
                    .bg(if row.selected { p.raised } else { gpui::transparent_black() })
                    .text_size(px(13.0))
                    .text_color(p.text)
                    .child(div().mt(px(7.0)).flex().child(status_dot(row.status, p)))
                    .child(text_col),
            );
        }
    }
    let folder_switch = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .py(px(8.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line)
        .text_size(px(13.0))
        .text_color(p.text)
        .child(turnout_icon(IconName::Folder, 13.0, p.muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().line_height(px(20.0)).truncate().child(SharedString::from(model.folder.name.clone())))
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(p.muted)
                        .truncate()
                        .child(SharedString::from(model.folder.path.clone())),
                ),
        )
        .child(turnout_icon(IconName::ChevronsUpDown, 13.0, p.muted));

    div()
        .w(px(256.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(p.chrome)
        .border_r_1()
        .border_color(p.line)
        .flex_none()
        .child(pane_header("Sessions", &model.meta, true, p))
        .child(list)
        .child(div().flex_1())
        .child(div().px(px(8.0)).pb(px(8.0)).child(folder_switch))
}

/// Renders the compact titlebar session switcher (`TurnoutSessionSwitcher` for narrow `720 px` windows).
pub fn render_narrow_switcher(sw: &NarrowSwitcher, p: &Palette) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .text_size(px(13.0))
        .child(
            div()
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .bg(p.raised)
                .text_color(p.text)
                .font_weight(FontWeight::MEDIUM)
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(status_dot(sw.status, p))
                .child(SharedString::from(sw.title.clone()))
                .child(turnout_icon(IconName::ChevronDown, 13.0, p.muted)),
        );
    if !sw.count.is_empty() {
        row = row.child(div().text_size(px(12.0)).text_color(p.needs).child(SharedString::from(sw.count.clone())));
    }
    row
}

/// Renders the titlebar `Also open in terminal` co-presence chip (`TurnoutTerminalPresence`).
pub fn render_terminal_presence(label: &str, p: &Palette) -> Div {
    div()
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line)
        .bg(p.chrome)
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(12.0))
        .text_color(p.text2)
        .flex_none()
        .child(status_dot(Status::Working, p))
        .child(turnout_icon(IconName::Terminal, 12.0, p.muted))
        .child(SharedString::from(label.to_owned()))
}
