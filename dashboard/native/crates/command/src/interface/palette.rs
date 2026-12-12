//! The command palette (Mod K) and "Go to" (Mod P): one filter field over commands, agents,
//! sessions and settings, with the key each has beside it. Focus stays in the field; the
//! highlighted row is a fill, not a ring. Enter runs the row and closes; Mod Enter opens an
//! agent as the main chat; Esc closes and gives focus back to where it was.

use std::rc::Rc;

use gpui::{
    deferred, div, prelude::*, App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, HighlightStyle, ScrollHandle, SharedString,
    StyledText, UnderlineStyle, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::field::{FieldEvent, TextField};
use waffle::menu::Highlight;
use waffle::theme::face;
use waffle::{Mode as Theme, Waffle};

use super::caps::{cap, caps, Look};
use super::live;
use crate::application::palette::{search, Entry, Goal, Mode, Results, Row};
use crate::domain::stroke::Stroke;

#[allow(clippy::disallowed_types, missing_docs)]
mod keys {
    use gpui::actions;

    actions!(command, [OpenPalette, GoTo, Recent, Cheatsheet]);
    actions!(command_palette, [Next, Previous, First, Last, Choose, ChooseMain, Close]);
}
pub use keys::{Cheatsheet, GoTo, OpenPalette, Recent};
use keys::{Choose, ChooseMain, Close, First, Last, Next, Previous};

/// The key context of the open palette.
pub const CONTEXT: &str = "CommandPalette";

/// The palette's own keys (not remappable, like a text field's): the arrows, Enter and Esc.
pub fn bind_keys(cx: &mut App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        gpui::KeyBinding::new("down", Next, c),
        gpui::KeyBinding::new("up", Previous, c),
        gpui::KeyBinding::new("pagedown", Last, c),
        gpui::KeyBinding::new("pageup", First, c),
        gpui::KeyBinding::new(waffle::secondary!("enter"), ChooseMain, c),
        gpui::KeyBinding::new("escape", Close, c),
        gpui::KeyBinding::new("enter", Choose, c),
    ]);
}

/// What the palette tells the window that shows it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaletteEvent {
    /// It is done (something was chosen, or Esc): drop it. Focus has already gone back.
    Done,
}

/// The palette.
pub struct Palette {
    entries: Rc<Vec<Entry>>,
    start: Mode,
    field: gpui::Entity<TextField>,
    results: Results,
    highlight: Highlight,
    scroll: ScrollHandle,
    /// What had focus when it opened.
    restore: Option<FocusHandle>,
    theme: Option<Theme>,
}

impl EventEmitter<PaletteEvent> for Palette {}

impl Focusable for Palette {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.read(cx).focus_handle(cx)
    }
}

impl Palette {
    /// A palette over `entries`, starting in `start` (Mod P starts on places), and focused.
    pub fn open(entries: Vec<Entry>, start: Mode, theme: Option<Theme>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new("Type a command, agent, session or setting", theme, cx));
        cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            FieldEvent::Changed => this.refilter(cx),
            FieldEvent::Submit => this.choose(false, window, cx),
            FieldEvent::Escape => this.close(window, cx),
        })
        .detach();
        let restore = window.focused(cx);
        let focus = field.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        let entries = Rc::new(entries);
        let results = search(&entries, start, "");
        Self {
            highlight: Highlight::first_of(results.entries.len()),
            entries,
            start,
            field,
            results,
            scroll: ScrollHandle::new(),
            restore,
            theme,
        }
    }

    /// Types `query` into the filter, as if the person had (for the design frames).
    pub fn set_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_text(query, window, cx));
    }

    /// Moves the highlight to the `n`th entry (the Recent group's second, for Mod Tab).
    pub fn select(&mut self, n: usize, cx: &mut Context<Self>) {
        self.highlight = self.highlight.with(n);
        self.reveal();
        cx.notify();
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        self.results = search(&self.entries, self.start, self.field.read(cx).text());
        self.highlight = Highlight::first_of(self.results.entries.len());
        self.reveal();
        cx.notify();
    }

    fn move_to(&mut self, highlight: Highlight, cx: &mut Context<Self>) {
        self.highlight = highlight;
        self.reveal();
        cx.notify();
    }

    /// Scrolls the list so the highlighted row is in view.
    fn reveal(&self) {
        let Some(entry) = self.highlight.current().and_then(|n| self.results.entries.get(n)) else {
            return;
        };
        if let Some(row) = self.results.rows.iter().position(|r| matches!(r, Row::Item { entry: e, .. } if e == entry)) {
            self.scroll.scroll_to_item(row);
        }
    }

    fn choose(&mut self, main: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.highlight.current().and_then(|n| self.results.entries.get(n)).and_then(|&i| self.entries.get(i)) else {
            return;
        };
        let goal = match (&entry.main, main) {
            (Some(goal), true) => goal.clone(),
            _ => entry.goal.clone(),
        };
        self.leave(window, cx);
        // After the palette is gone and focus is back, so the command lands where the
        // person was.
        window.defer(cx, move |window, cx| match goal {
            Goal::Action(name) => match cx.build_action(name, None) {
                Ok(action) => window.dispatch_action(action, cx),
                Err(error) => eprintln!("flashboard: {name}: {error}"),
            },
            Goal::Open(open) => open(window, cx),
        });
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(window, cx);
    }

    /// Gives focus back to what had it and tells the window to drop the palette.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(restore) = self.restore.take() {
            window.focus(&restore, cx);
        }
        cx.emit(PaletteEvent::Done);
    }

    fn title(&self, title: &str, matched: Option<std::ops::Range<usize>>, t: &Waffle) -> gpui::AnyElement {
        match matched {
            Some(range) => {
                let style = HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    underline: Some(UnderlineStyle { thickness: px(1.0), color: Some(t.ink), wavy: false }),
                    ..Default::default()
                };
                StyledText::new(SharedString::from(title.to_owned())).with_highlights([(range, style)]).into_any_element()
            }
            None => div().child(title.to_owned()).into_any_element(),
        }
    }

    fn row(&self, ix: usize, entry_ix: usize, matched: Option<std::ops::Range<usize>>, t: &Waffle, platform: crate::domain::platform::Platform, cx: &mut Context<Self>) -> gpui::AnyElement {
        let entry = &self.entries[entry_ix];
        let on = self.highlight.current() == Some(ix);
        let right = match (&entry.keys, on) {
            (strokes, _) if !strokes.is_empty() => Some(div().flex().gap(px(6.0)).children(strokes.iter().map(|s| caps(s, platform, Look::Normal, t))).into_any_element()),
            (_, true) => Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .text_color(t.muted)
                    .child("Open")
                    .child(cap("↵", Look::OnRow, t))
                    .into_any_element(),
            ),
            _ => None,
        };
        div()
            .id(("palette-row", entry_ix))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .h(px(40.0))
            .px(px(12.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .when(on, |row| row.bg(t.selected))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.highlight.current() != Some(ix) {
                    this.move_to(this.highlight.with(ix), cx);
                }
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.highlight = this.highlight.with(ix);
                this.choose(false, window, cx);
            }))
            .child(div().w(px(16.0)).flex_none().text_center().text_size(px(12.0)).text_color(if entry.urgent { t.decide } else { t.muted }).child(entry.section.glyph()))
            // A long title (a session named by its first message) ends in "…" and leaves its
            // note in view, instead of running past the panel's edge.
            .child(div().flex_initial().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(self.title(&entry.title, matched, t)))
            .child(
                div()
                    .flex_none()
                    .max_w(px(220.0))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(px(12.5))
                    .text_color(t.muted)
                    .when(entry.meta.starts_with('/'), |meta| meta.font_family(face::MONO))
                    .child(entry.meta.clone()),
            )
            .child(div().flex_1())
            .children(right)
            .into_any_element()
    }

    fn footer(&self, count_words: SharedString, platform: crate::domain::platform::Platform, t: &Waffle) -> gpui::Div {
        let item = |keys: gpui::AnyElement, words: &'static str| div().flex().items_center().gap(px(6.0)).child(keys).child(words);
        let main = Stroke::parse("secondary-enter").map(|s| caps(&s, platform, Look::Normal, t).into_any_element()).unwrap_or_else(|_| div().into_any_element());
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(14.0))
            .px(px(16.0))
            .py(px(10.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .text_size(px(12.0))
            .text_color(t.muted)
            .whitespace_nowrap()
            // The hints give way (clipped at the right) before the count does.
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .items_center()
                    .gap(px(14.0))
                    .child(item(div().flex().gap(px(6.0)).child(cap("↑", Look::Normal, t)).child(cap("↓", Look::Normal, t)).into_any_element(), "move"))
                    .child(item(cap("↵", Look::Normal, t).into_any_element(), "open"))
                    .child(item(main, "open as main"))
                    .child(item(cap(">", Look::Normal, t).into_any_element(), "commands only"))
                    .child(item(cap("@", Look::Normal, t).into_any_element(), "agents and sessions")),
            )
            .child(div().flex_none().text_color(t.faint).child(count_words))
    }
}

impl Render for Palette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.theme, window);
        let platform = live::platform(cx);
        let query_empty = self.field.read(cx).text().is_empty();
        let count: SharedString = if query_empty {
            "Recent".into()
        } else {
            match self.results.entries.len() {
                0 => "No results".into(),
                1 => "1 result".into(),
                n => format!("{n} results").into(),
            }
        };
        let mut n = 0;
        let rows: Vec<gpui::AnyElement> = self
            .results
            .rows
            .clone()
            .into_iter()
            .map(|row| match row {
                Row::Heading(section) => div()
                    .flex_none()
                    .pt(px(10.0))
                    .pb(px(4.0))
                    .px(px(12.0))
                    .child(waffle::text::tracked(section.title(), 11.0, 1.1, t.faint))
                    .into_any_element(),
                Row::Item { entry, matched } => {
                    let ix = n;
                    n += 1;
                    self.row(ix, entry, matched, &t, platform, cx)
                }
            })
            .collect();
        let nothing = rows.is_empty().then(|| div().px(px(12.0)).py(px(16.0)).text_size(px(13.0)).text_color(t.muted).child("Nothing matches. Try fewer letters."));
        let card = div()
            .id("palette-card")
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Next, _, cx| this.move_to(this.highlight.next(), cx)))
            .on_action(cx.listener(|this, _: &Previous, _, cx| this.move_to(this.highlight.previous(), cx)))
            .on_action(cx.listener(|this, _: &First, _, cx| this.move_to(this.highlight.first(), cx)))
            .on_action(cx.listener(|this, _: &Last, _, cx| this.move_to(this.highlight.last(), cx)))
            .on_action(cx.listener(|this, _: &Choose, window, cx| this.choose(false, window, cx)))
            .on_action(cx.listener(|this, _: &ChooseMain, window, cx| this.choose(true, window, cx)))
            .on_action(cx.listener(|this, _: &Close, window, cx| this.close(window, cx)))
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .w(px(680.0))
            .max_w_full()
            .max_h(px(f32::from(waffle::viewport(window).height) - 104.0 - 24.0))
            .overflow_hidden()
            .bg(t.paper)
            .text_color(t.ink)
            .border_w(1.0)
            .border_color(t.rule)
            .rounded(px(12.0))
            .shadow(waffle::dialog::raised_shadow())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(56.0))
                    .pl(px(20.0))
                    .pr(px(16.0))
                    .border_b_w(1.0)
                    .border_color(t.rule)
                    .child(div().text_size(px(16.0)).text_color(t.faint).child("⌕"))
                    .child(div().flex_1().min_w_0().text_size(px(16.0)).line_height(px(20.0)).child(self.field.clone()))
                    .child(cap("Esc", Look::Normal, &t)),
            )
            .child(
                div()
                    .id("palette-list")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(8.0))
                    .pt(px(6.0))
                    .pb(px(8.0))
                    .children(rows)
                    .children(nothing),
            )
            .child(self.footer(count, platform, &t));
        // Over the whole window: a scrim that closes it when pressed, the card 104 px down.
        let scrim = waffle::dialog::scrim_layer(
            "palette",
            div().size_full().flex().items_start().justify_center().pt(px(104.0)).child(waffle::motion::Arrive::arrive(card, "palette-enter", waffle::motion::Enter::Dialog)),
            Some(Box::new({
                let this = cx.entity().downgrade();
                move |window, cx| {
                    let _ = this.update(cx, |this, cx| this.close(window, cx));
                }
            })),
            &t,
        );
        deferred(scrim).with_priority(20)
    }
}
