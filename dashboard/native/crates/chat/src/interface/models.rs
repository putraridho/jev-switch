//! The model picker (the composer's Model chip): Auto, then each provider with its models,
//! the way the design's pickers frame draws it. At wide widths it is a popover rising from
//! the chip; at compact it is a sheet that also holds the mode and Orchestrate (the toolbar's
//! ⋯ opens it). Arrows move over the rows that can be chosen, Enter picks, Esc closes.
//!
//! The view holds the rows it was given ([`crate::domain::pick::Catalog::rows`]) and tells
//! the screen what was chosen through [`ModelEvent`]s; the screen keeps the pin.

use gpui::{
    div, point, prelude::*, relative, AnyElement, BoxShadow, ClickEvent, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent,
    MouseButton, SharedString, Stateful, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::hatch::hatch;
use waffle::sheet::sheet;
use waffle::switch::switch;
use waffle::text::tracked;
use waffle::theme::face;
use waffle::{Mode as Theme, Waffle};

use crate::application::ports::Mode;
use crate::domain::composer::ORCHESTRATE;
use crate::domain::pick::{self, Kind, Pin, Row, CAPTION, SET_UP};

/// A row of the picker sheet: the design draws it 47 px tall (name over help, 4 px above and below).
const SHEET_ROW: f32 = 47.0;

/// The line the design's rows inherit where they set none.
const NORMAL_LINE: f32 = 1.5;
/// The popover's width.
const WIDTH: f32 = 320.0;

/// The Orchestrate row's help.
const ORCHESTRATE_HELP: &str = "A planner may split big tasks across workers";
/// The sheet's caption over the modes.
const MODE_CAPTION: &str = "Mode";

/// How the menu is framed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chrome {
    /// A popover whose bottom-right corner sits `right` px from the window's right edge and
    /// `bottom` px from its bottom edge (just above the Model chip).
    Popover {
        /// Distance from the window's right edge.
        right: f32,
        /// Distance from the window's bottom edge.
        bottom: f32,
    },
    /// A bottom sheet over a scrim, with the mode and Orchestrate as well.
    Sheet,
}

/// What the menu tells the screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModelEvent {
    /// A row was chosen.
    Pick(Pin),
    /// A mode was chosen (the sheet).
    Mode(Mode),
    /// Orchestrate was switched (the sheet and the popover).
    Orchestrate(bool),
    /// "Set up" on a provider that is not ready.
    SetUp,
    /// Close it (Esc, the scrim, a choice).
    Close,
}

/// Asks the window to open where providers are set up (Settings › Providers); the screen
/// emits it for "Set up".
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OpenSetup;

/// The model picker.
pub struct ModelMenu {
    rows: Vec<Row>,
    mode: Mode,
    orchestrate: bool,
    chrome: Chrome,
    highlight: Option<usize>,
    focus: FocusHandle,
    theme: Option<Theme>,
}

impl EventEmitter<ModelEvent> for ModelMenu {}

impl Focusable for ModelMenu {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ModelMenu {
    /// The menu over `rows`, with the mode and Orchestrate as they are now.
    pub fn new(rows: Vec<Row>, mode: Mode, orchestrate: bool, chrome: Chrome, theme: Option<Theme>, cx: &mut Context<Self>) -> Self {
        let highlight = rows.iter().position(|row| row.selected);
        Self { rows, mode, orchestrate, chrome, highlight, focus: cx.focus_handle(), theme }
    }

    /// The rows it shows.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Shows `rows` (the pin changed).
    pub fn set_rows(&mut self, rows: Vec<Row>, cx: &mut Context<Self>) {
        if self.rows != rows {
            self.rows = rows;
            cx.notify();
        }
    }

    /// Whether it is the sheet (compact), which covers the window.
    pub fn on_sheet(&self) -> bool {
        matches!(self.chrome, Chrome::Sheet)
    }

    /// Frames it.
    pub fn set_chrome(&mut self, chrome: Chrome, cx: &mut Context<Self>) {
        if self.chrome != chrome {
            self.chrome = chrome;
            cx.notify();
        }
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index).filter(|row| row.ready) else { return };
        cx.emit(ModelEvent::Pick(row.pin.clone()));
        cx.emit(ModelEvent::Close);
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        match key {
            "escape" => cx.emit(ModelEvent::Close),
            "enter" | "space" => {
                if let Some(at) = self.highlight {
                    self.pick(at, cx);
                }
            }
            other => {
                let Some(next) = pick::step(&self.rows, self.highlight, other) else { return };
                self.highlight = Some(next);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// One row: name over help (a model: its id in mono), the ✓ on the pin, "Set up" and the
    /// hatch where it cannot be chosen.
    fn row(&self, index: usize, sheet: bool, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        let row = &self.rows[index];
        let (hover, chip) = (t.hover, t.chip);
        let model = row.kind == Kind::Model;
        let lit = row.selected || self.highlight == Some(index);
        let name = div()
            .min_w_0()
            .truncate()
            .when(model, |d| d.font_family(face::MONO).text_size(px(12.0)).line_height(px(18.0)))
            .when(!model, |d| d.text_size(px(14.0)).line_height(px(20.0)))
            .font_weight(if row.selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
            .text_color(if row.ready { t.ink } else { t.muted })
            .child(SharedString::from(row.title.to_string()));
        let help = (!row.help.is_empty()).then(|| div().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child(SharedString::from(row.help.to_string())));
        let setup = (!row.ready).then(|| {
            div()
                .id(("model-setup", index))
                .flex_none()
                .text_size(px(12.0))
                .text_color(t.ink)
                .underline()
                .cursor_pointer()
                .child(SET_UP)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                    cx.emit(ModelEvent::SetUp);
                    cx.emit(ModelEvent::Close);
                    cx.stop_propagation();
                }))
        });
        div()
            .id(("model-row", index))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .min_h(px(if sheet { SHEET_ROW } else if model { 28.0 } else { 36.0 }))
            .px(px(10.0))
            .when(model, |d| d.pl(px(26.0)))
            .py(px(4.0))
            .rounded(px(6.0))
            .when(lit, move |d| d.bg(chip))
            .when(row.ready, move |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
            .when(!row.ready, |d| d.child(hatch(t.rule).absolute().inset_0()))
            .child(div().flex().flex_col().flex_1().min_w_0().child(name).children(help))
            .when(row.selected, |d| d.child(div().flex_none().text_size(px(14.0)).line_height(px(20.0)).text_color(t.ink).child("✓")))
            .children(setup)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| view.pick(index, cx)))
    }

    /// The Orchestrate row: its switch, name and help.
    fn orchestrate_row(&self, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.orchestrate;
        div()
            .id("model-orchestrate")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .min_h(px(44.0))
            .px(px(10.0))
            .mt(px(4.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .cursor_pointer()
            .child(switch("model-orchestrate-switch", on, t))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(14.0)).line_height(px(20.0)).child(ORCHESTRATE))
                    .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child(ORCHESTRATE_HELP)),
            )
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                view.orchestrate = !on;
                cx.emit(ModelEvent::Orchestrate(!on));
                cx.notify();
            }))
    }

    /// The mode rows (the sheet): the four modes with their help.
    fn modes(&self, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let (hover, chip) = (t.hover, t.chip);
        div().flex().flex_col().children(Mode::ALL.into_iter().enumerate().map(|(i, mode)| {
            let on = mode == self.mode;
            div()
                .id(("model-mode", i))
                .flex()
                .items_center()
                .gap(px(12.0))
                .min_h(px(SHEET_ROW))
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .when(on, move |d| d.bg(chip))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).child(mode.label()))
                        .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child(mode.help())),
                )
                .when(on, |d| d.child(div().flex_none().text_size(px(14.0)).line_height(px(20.0)).child("✓")))
                .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                    view.mode = mode;
                    cx.emit(ModelEvent::Mode(mode));
                    cx.notify();
                }))
        }))
    }

    fn caption(text: &str, sheet: bool, t: &Waffle) -> Div {
        // The popover indents it with the rows; the sheet's caption sits at the sheet's edge.
        div().when(!sheet, |d| d.px(px(10.0)).py(px(4.0))).child(tracked(text, 12.0, 0.6, t.faint))
    }

    /// The rows, from Auto to the last model.
    fn list(&self, sheet: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        // The sheet lists providers only (the design's compact frame): a model is pinned from
        // the popover.
        let shown = (0..self.rows.len()).filter(|&i| !sheet || self.rows[i].kind != Kind::Model);
        div().flex().flex_col().children(shown.map(|i| self.row(i, sheet, t, cx)))
    }
}

impl Render for ModelMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.theme, window);
        let height = f32::from(waffle::viewport(window).height);
        let body = |view: &Self, sheet: bool, cx: &mut Context<Self>| -> Div {
            div()
                .flex()
                .flex_col()
                .gap(px(if sheet { 6.0 } else { 4.0 }))
                // The sheet panel pads 8 and 16; the design's picker sheet 16 and 20.
                .when(sheet, |d| d.px(px(8.0)).pb(px(4.0)))
                .when(sheet, |d| d.child(Self::caption(MODE_CAPTION, true, &t)).child(view.modes(&t, cx)))
                .child(Self::caption(CAPTION, sheet, &t).mt(px(if sheet { 8.0 } else { 0.0 })))
                .child(view.list(sheet, &t, cx))
                .child(view.orchestrate_row(&t, cx))
        };
        let inner: AnyElement = match self.chrome {
            Chrome::Popover { right, bottom } => {
                let shadow = vec![BoxShadow { color: t.sheet, offset: point(px(0.0), px(8.0)), blur_radius: px(32.0), spread_radius: px(0.0), inset: false }];
                div()
                    .id("model-scrim")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ModelEvent::Close)))
                    .child(
                        div()
                            .id("model-popover")
                            .absolute()
                            .right(px(right))
                            .bottom(px(bottom))
                            .w(px(WIDTH))
                            .max_h(px(height * 0.8))
                            .overflow_y_scroll()
                            .py(px(12.0))
                            .px(px(8.0))
                            .bg(t.paper)
                            .border_w(1.0)
                            .border_color(t.rule)
                            .rounded(px(8.0))
                            .shadow(shadow)
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(body(self, false, cx)),
                    )
                    .into_any_element()
            }
            Chrome::Sheet => {
                let this = cx.entity().downgrade();
                let on_scrim: waffle::dialog::OnScrim = Box::new(move |_, cx| {
                    let _ = this.update(cx, |_, cx| cx.emit(ModelEvent::Close));
                });
                sheet("model-sheet", [div().id("model-sheet-body").flex().flex_col().max_h(px(height * 0.88)).overflow_y_scroll().child(body(self, true, cx)).into_any_element()], Some(on_scrim), &t)
                    .into_any_element()
            }
        };
        div()
            .id("model-menu")
            .track_focus(&self.focus)
            .key_context("ModelMenu")
            .absolute()
            .inset_0()
            .text_color(t.ink)
            .line_height(relative(NORMAL_LINE))
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, _, cx| view.key(event, cx)))
            .child(inner)
    }
}
