//! The cheatsheet (Mod / or ?): the keys of this screen first, then the ones that work
//! everywhere, in the platform's words and the person's own bindings, with a filter field.

use gpui::{deferred, div, prelude::*, App, Context, EventEmitter, FocusHandle, Focusable, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::field::{FieldEvent, TextField};
use waffle::text::serif;
use waffle::{Caps, Mode as Theme, Waffle};

use super::caps::{self, cap, Look};
use super::live;
use crate::application::sheet::{blocks, Block, Line};
use crate::domain::catalog::id;
use crate::domain::stroke::Stroke;

/// What the cheatsheet tells the window that shows it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheatsheetEvent {
    /// Drop it; focus has gone back.
    Done,
    /// The "Settings › Keyboard" link was pressed: drop it and open that page.
    OpenSettings,
}

/// The cheatsheet.
pub struct Cheatsheet {
    screen: String,
    active: Vec<&'static str>,
    filter: gpui::Entity<TextField>,
    restore: Option<FocusHandle>,
    theme: Option<Theme>,
}

impl EventEmitter<CheatsheetEvent> for Cheatsheet {}

impl Focusable for Cheatsheet {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.filter.read(cx).focus_handle(cx)
    }
}

/// How many columns the lines are spread over.
const COLUMNS: usize = 3;

/// Spreads `blocks` over [`COLUMNS`] columns, in order, so each holds about a third of the
/// lines; a block is never split.
fn columns(blocks: Vec<Block>) -> Vec<Vec<Block>> {
    let weight = |b: &Block| b.lines.len() + 2;
    let share = blocks.iter().map(weight).sum::<usize>().div_ceil(COLUMNS);
    let mut columns: Vec<Vec<Block>> = vec![Vec::new(); COLUMNS];
    let (mut at, mut filled) = (0, 0);
    for block in blocks {
        if filled > 0 && filled + weight(&block) / 2 > share && at + 1 < COLUMNS {
            at += 1;
            filled = 0;
        }
        filled += weight(&block);
        columns[at].push(block);
    }
    columns
}

impl Cheatsheet {
    /// The cheatsheet for `screen`, whose key contexts are `active`, focused on its filter.
    pub fn open(screen: impl Into<String>, active: Vec<&'static str>, theme: Option<Theme>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| TextField::new("Filter shortcuts", theme, cx));
        cx.subscribe_in(&filter, window, |this, _, event, window, cx| match event {
            FieldEvent::Changed => cx.notify(),
            FieldEvent::Escape | FieldEvent::Submit => this.leave(CheatsheetEvent::Done, window, cx),
        })
        .detach();
        let restore = window.focused(cx);
        let focus = filter.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        Self { screen: screen.into(), active, filter, restore, theme }
    }

    fn leave(&mut self, event: CheatsheetEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(restore) = self.restore.take() {
            window.focus(&restore, cx);
        }
        cx.emit(event);
    }

    fn line(line: &Line, singles_on: bool, platform: crate::domain::platform::Platform, t: &Waffle) -> impl IntoElement {
        let dim = !line.singles.is_empty() && line.keys.is_empty() && !singles_on;
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .min_h(px(34.0))
            .py(px(5.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .child(div().flex_1().min_w_0().text_size(px(13.0)).line_height(px(18.0)).text_color(if dim { t.faint } else { t.ink }).child(line.title))
            .child(match line.word {
                Some(word) => div().text_size(px(12.0)).text_color(t.muted).child(word).into_any_element(),
                None => caps::keys(&line.keys, &line.singles, singles_on, platform, t).into_any_element(),
            })
    }
}

impl Render for Cheatsheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.theme, window);
        let keymap = live::keymap(cx);
        let platform = keymap.platform();
        let singles_on = live::singles(cx);
        let filter = self.filter.read(cx).text().to_owned();
        let found = blocks(keymap, &self.active, &self.screen, &filter);
        let columns = columns(found).into_iter().map(|column| {
            div().flex().flex_col().gap(px(22.0)).min_w_0().children(column.into_iter().map(|block| {
                div()
                    .flex()
                    .flex_col()
                    .child(div().pb(px(6.0)).child(waffle::text::tracked(&block.title, 11.0, 1.1, t.faint)))
                    .children(block.lines.iter().map(|line| Self::line(line, singles_on, platform, &t)))
            }))
        });
        let settings = Stroke::parse("secondary-,").ok();
        let palette = keymap.hint(id::PALETTE);
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.0))
            .px(px(24.0))
            .pt(px(20.0))
            .pb(px(16.0))
            .border_b_w(1.0)
            .border_color(t.rule)
            .child(serif("Keyboard shortcuts", 30.0, 36.0))
            .child(div().text_size(px(12.5)).text_color(t.muted).child(format!("{} keys · {} first", platform.name(), self.screen)))
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .w(px(240.0))
                    .h(px(32.0))
                    .px(px(10.0))
                    .border_w(1.0)
                    .border_color(t.rule)
                    .rounded(px(6.0))
                    .text_size(px(13.0))
                    .child(div().text_color(t.faint).child("⌕"))
                    .child(div().flex_1().min_w_0().child(self.filter.clone())),
            )
            .child(cap("Esc", Look::Normal, &t));
        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .px(px(24.0))
            .py(px(12.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .text_size(px(12.5))
            .text_color(t.muted)
            .child(format!("Single keys (J, K, G, H, L, ?, digits) are {}. Change any shortcut in", if singles_on { "on" } else { "off" }))
            .child(
                div()
                    .id("cheatsheet-settings")
                    .text_color(t.ink)
                    .underline()
                    .cursor_pointer()
                    .child("Settings › Keyboard")
                    .on_click(cx.listener(|this, _, window, cx| this.leave(CheatsheetEvent::OpenSettings, window, cx))),
            )
            .children(settings.and_then(|s| keymap.of(id::SETTINGS).next().map(|b| waffle::text::key_hint(&b.stroke.inline(platform), Caps::on(&t))).or_else(|| Some(waffle::text::key_hint(&s.inline(platform), Caps::on(&t))))))
            .children(palette.map(|hint| div().ml_auto().flex().gap(px(8.0)).child("All shortcuts are in the palette too").child(waffle::text::key_hint(&hint, Caps::on(&t)))));
        let card = div()
            .id("cheatsheet-card")
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .w(px(1120.0))
            .max_w_full()
            .h(px((f32::from(waffle::viewport(window).height) - 144.0).clamp(240.0, 756.0)))
            .overflow_hidden()
            .bg(t.paper)
            .text_color(t.ink)
            .border_w(1.0)
            .border_color(t.rule)
            .rounded(px(12.0))
            .shadow(waffle::dialog::raised_shadow())
            .child(header)
            .child(div().flex_1().min_h_0().overflow_hidden().grid().grid_cols(3).gap(px(40.0)).px(px(24.0)).py(px(20.0)).children(columns))
            .child(footer);
        let scrim = waffle::dialog::scrim_layer(
            "cheatsheet",
            div().size_full().flex().items_start().justify_center().pt(px(72.0)).child(waffle::motion::Arrive::arrive(card, "cheatsheet-enter", waffle::motion::Enter::Dialog)),
            Some(Box::new({
                let this = cx.entity().downgrade();
                move |window, cx| {
                    let _ = this.update(cx, |this, cx| this.leave(CheatsheetEvent::Done, window, cx));
                }
            })),
            &t,
        );
        deferred(scrim).with_priority(20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(title: &str, lines: usize) -> Block {
        Block { title: title.to_owned(), lines: (0..lines).map(|_| Line { title: "x", keys: Vec::new(), singles: Vec::new(), word: None }).collect() }
    }

    #[test]
    fn blocks_fill_the_columns_in_order_without_splitting() {
        let cols = columns(vec![block("a", 7), block("b", 4), block("c", 15)]);
        assert_eq!(cols.iter().map(|c| c.iter().map(|b| b.title.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec!["a"], vec!["b"], vec!["c"]]);
    }

    #[test]
    fn a_single_block_stays_in_the_first_column() {
        let cols = columns(vec![block("a", 3)]);
        assert_eq!(cols[0].len(), 1);
        assert!(cols[1].is_empty() && cols[2].is_empty());
    }
}
