//! The composer: the message box (a Waffle text area that grows with the draft), its
//! placeholder, attach, the mode, the model chip, Orchestrate, and Send — Stop, or Stop and
//! Queue, while a turn runs. It takes a [`ComposerModel`] and tells the screen what was asked
//! through [`ComposerEvent`]s. The attachments tray is a slot ([`Composer::set_tray`]) the
//! attach view fills; the banners and the queue above the box are the notices' (`notices`).
//!
//! Sizes are the design's (`ChatFluid.tsx` · `Composer`): r 8, a rule border (faint once there
//! is a draft), the text 12 14 4 on 24 px lines and at least 52 tall (24 when short), the
//! toolbar's buttons 32 tall.

use std::rc::Rc;

use gpui::{
    canvas, div, point, prelude::*, px, PathBuilder, AnyView, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, SharedString,
    Stateful, Subscription, Window,
};
use waffle::button::{button, Look};
use waffle::field::area::{Height, TextArea};
use waffle::field::FieldEvent;
use waffle::{Mode as Theme, Waffle};

use crate::application::ports::{Draft, Mode};
use crate::domain::composer::{self, Action, Activity};
use crate::domain::layout::Toolbar;
use crate::domain::transcript::Text;

/// The text's line height.
const LINE: f32 = 24.0;
/// The most rows the box grows to before it scrolls (three when the window is short).
const MAX_ROWS: usize = 8;
const MAX_ROWS_SHORT: usize = 3;
/// The ▾'s width beside 13 px text.
const TRIANGLE: f32 = 6.5;
/// The toolbar's round buttons and its main buttons.
const BUTTON: f32 = 32.0;

/// What the composer shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ComposerModel {
    /// What the agent is doing.
    pub activity: Activity,
    /// The mode the next turn runs in.
    pub mode: Mode,
    /// The provider you picked for the model chip; `None`: Auto.
    pub provider: Option<Text>,
    /// The turn may split into workers.
    pub orchestrate: bool,
    /// The toolbar for the composer's width (`ChatLayout::toolbar`).
    pub toolbar: Toolbar,
    /// The window is short: a one-row box, tighter padding.
    pub short: bool,
    /// The body text size (`ChatLayout::body`).
    pub body: f32,
    /// The tray holds something to send.
    pub attachments: bool,
    /// An attachment blocks sending until it is removed.
    pub blocked: bool,
    /// A line under the text in stale ("Images narrow Auto to Claude, Codex, Antigravity").
    pub note: Option<SharedString>,
}

impl Default for ComposerModel {
    fn default() -> Self {
        Self {
            activity: Activity::Ready,
            mode: Mode::default(),
            provider: None,
            orchestrate: false,
            toolbar: Toolbar::Full,
            short: false,
            body: 16.0,
            attachments: false,
            blocked: false,
            note: None,
        }
    }
}

/// What the composer asks the screen to do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ComposerEvent {
    /// Send (or, while a turn runs, queue) this message; the box is already empty. If it fails,
    /// put the text back with [`Composer::set_draft`].
    Send(Draft),
    /// Stop the running turn (Stop, or Esc while a turn runs).
    Stop,
    /// Open the attach menu (+).
    Attach,
    /// The mode changed.
    Mode(Mode),
    /// Open the model picker (the chip).
    PickModel,
    /// Orchestrate turned on or off.
    Orchestrate(bool),
    /// Open the compact toolbar's menu (⋯: Model, Orchestrate).
    More,
    /// The draft changed (to keep it with the session).
    Changed,
}

/// The composer.
pub struct Composer {
    area: Entity<TextArea>,
    model: ComposerModel,
    tray: Option<AnyView>,
    theme: Option<Theme>,
    _area_events: Subscription,
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Focusable for Composer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.area.focus_handle(cx)
    }
}

impl Composer {
    /// A composer showing `model`, in `theme` (else the window's).
    pub fn new(model: ComposerModel, theme: Option<Theme>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = composer::placeholder(model.activity, model.toolbar).into_owned();
        let area = cx.new(|cx| {
            let mut area = TextArea::new(placeholder, theme, cx);
            area.set_height(height(&model), cx);
            area.set_disabled(model.activity == Activity::Starting, cx);
            area
        });
        let events = cx.subscribe_in(&area, window, |composer: &mut Self, _, event, window, cx| match event {
            FieldEvent::Changed => {
                cx.emit(ComposerEvent::Changed);
                cx.notify();
            }
            FieldEvent::Submit => composer.submit(window, cx),
            FieldEvent::Escape => {
                if composer.model.activity.busy() {
                    cx.emit(ComposerEvent::Stop);
                }
            }
        });
        Self { area, model, tray: None, theme, _area_events: events }
    }

    /// What it shows now.
    pub fn model(&self) -> &ComposerModel {
        &self.model
    }

    /// Shows `model`.
    pub fn set_model(&mut self, model: ComposerModel, cx: &mut Context<Self>) {
        if model == self.model {
            return;
        }
        let placeholder = composer::placeholder(model.activity, model.toolbar).into_owned();
        let starting = model.activity == Activity::Starting;
        let height = height(&model);
        self.area.update(cx, |area, cx| {
            area.set_placeholder(placeholder, cx);
            area.set_height(height, cx);
            area.set_disabled(starting, cx);
        });
        self.model = model;
        cx.notify();
    }

    /// Puts the attachments tray (the attach view) above the text, or takes it away.
    pub fn set_tray(&mut self, tray: Option<AnyView>, cx: &mut Context<Self>) {
        self.tray = tray;
        cx.notify();
    }

    /// The draft.
    pub fn draft<'a>(&self, cx: &'a App) -> &'a str {
        self.area.read(cx).text()
    }

    /// Replaces the draft (a message that failed to send comes back; a session's draft).
    pub fn set_draft(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.area.update(cx, |area, cx| area.set_text(text, window, cx));
    }

    /// The light or dark it draws in (`None`: the window's).
    pub fn set_theme(&mut self, theme: Option<Theme>, cx: &mut Context<Self>) {
        self.theme = theme;
        self.area.update(cx, |area, _| area.set_mode(theme));
        cx.notify();
    }

    /// The main button now.
    fn action(&self, cx: &App) -> Action {
        let message = !self.area.read(cx).is_blank() || self.model.attachments;
        Action::of(self.model.activity, message, self.model.blocked)
    }

    /// Enter or the main button: sends (or queues) the draft when it can, emptying the box.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.action(cx).enter_sends() {
            return;
        }
        let text = self.area.update(cx, |area, cx| area.take(window, cx));
        let draft = Draft {
            text: Text::from(text.trim_end()),
            mode: self.model.mode,
            provider: self.model.provider.clone(),
            orchestrate: self.model.orchestrate,
        };
        cx.emit(ComposerEvent::Send(draft));
    }

    fn choose_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if mode != self.model.mode {
            self.model.mode = mode;
            cx.emit(ComposerEvent::Mode(mode));
            cx.notify();
        }
    }

    fn toggle_orchestrate(&mut self, cx: &mut Context<Self>) {
        self.model.orchestrate = !self.model.orchestrate;
        cx.emit(ComposerEvent::Orchestrate(self.model.orchestrate));
        cx.notify();
    }
}

/// How tall the box's text may be: 36 (52 less its padding) or 28 at compact, one row when
/// short; it grows to [`MAX_ROWS`].
fn height(model: &ComposerModel) -> Height {
    let (min, max_rows) = match (model.short, model.toolbar) {
        (true, _) => (LINE, MAX_ROWS_SHORT),
        (false, Toolbar::Menu) => (28.0, MAX_ROWS),
        (false, _) => (36.0, MAX_ROWS),
    };
    Height { min: px(min), max_rows }
}

/// The ▾ after a choice's value, `width` px across (6.5 beside 13 px text) and 4 px after it,
/// painted: DM Sans has no ▾, and the marks face draws a smaller one than the design's.
fn down(width: f32, color: gpui::Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let mut path = PathBuilder::fill();
            path.move_to(b.origin);
            path.line_to(point(b.right(), b.top()));
            path.line_to(point(b.left() + b.size.width / 2.0, b.bottom()));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .ml(px(width * 0.6))
    .w(px(width))
    .h(px(width * 12.0 / 13.0))
}

/// A key hint inside a button: 11 px, regular weight.
fn kbd(text: &'static str, color: gpui::Hsla) -> Div {
    div().text_size(px(11.0)).font_weight(FontWeight::NORMAL).text_color(color).child(text)
}

/// A round toolbar button: 32 across, a rule ring.
fn round(id: &'static str, t: &Waffle) -> Stateful<Div> {
    let hover = t.hover;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(BUTTON))
        .rounded(px(BUTTON / 2.0))
        .border_1()
        .border_color(t.rule)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
}

/// Orchestrate's small switch: 28 × 16, a 1.5 px ring; a 9 px knob, faint at the left when
/// off, paper on an ink track at the right when on.
fn small_switch(on: bool, t: &Waffle) -> Div {
    let (track, ring, knob) = if on { (t.ink, t.ink, t.paper) } else { (gpui::transparent_black(), t.faint, t.faint) };
    div()
        .flex()
        .flex_none()
        .items_center()
        .when(on, |s| s.justify_end())
        .w(px(28.0))
        .h(px(16.0))
        .px(px(2.0))
        .rounded(px(8.0))
        .border(px(1.5))
        .border_color(ring)
        .bg(track)
        .child(div().size(px(9.0)).rounded(px(4.5)).bg(knob))
}

impl Composer {
    /// The main button(s).
    fn main_button(&self, action: Action, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let stop = |compact: bool, t: &Waffle, cx: &mut Context<Self>| {
            let on_click = cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::Stop));
            if compact {
                // Just the square where room is tight; its name says Stop (Esc).
                div()
                    .id("composer-stop")
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(BUTTON))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(t.faint)
                    .cursor_pointer()
                    .on_click(on_click)
                    .child(div().size(px(10.0)).rounded(px(1.0)).bg(t.ink))
                    .into_any_element()
            } else {
                button("composer-stop", composer::STOP, None, Look::Outline, t)
                    .px(px(12.0))
                    .child(kbd(composer::ESC, t.faint))
                    .on_click(on_click)
                    .into_any_element()
            }
        };
        let ink = |id: &'static str, label: &'static str, t: &Waffle, cx: &mut Context<Self>| {
            // ↵ comes from the marks face, a pixel wider than the design's: 7 px before it, its
            // last pixel under the padding.
            button(id, label, None, Look::Primary, t)
                .border_0()
                .gap(px(7.0))
                .font_weight(FontWeight::MEDIUM)
                .child(kbd(composer::ENTER, t.on_ink_muted).mr(px(-1.0)))
                .on_click(cx.listener(|c, _, w, cx| c.submit(w, cx)))
        };
        let row = div().flex().flex_none().items_center();
        match action {
            Action::Send { ready: true } => row.child(ink("composer-send", composer::SEND, t, cx)),
            Action::Send { ready: false } => row.child(
                button("composer-send", composer::SEND, None, Look::Default, t)
                    .border_0()
                    .bg(t.selected)
                    .text_color(t.faint)
                    .text_size(px(14.0))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_default(),
            ),
            Action::Stop => row.child(stop(false, t, cx)),
            Action::Queue => {
                let compact = self.model.toolbar == Toolbar::Menu;
                row.gap(px(6.0)).child(stop(compact, t, cx)).child(ink("composer-queue", composer::QUEUE, t, cx))
            }
        }
    }

    /// The four modes on a chip track: h 28 segments, r 14; the chosen one on paper.
    fn modes(&self, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let chosen = self.model.mode;
        div().flex().flex_none().p(px(2.0)).rounded(px(16.0)).bg(t.chip).children(Mode::ALL.into_iter().map(|mode| {
            let on = mode == chosen;
            let hover = t.ink;
            div()
                .id(SharedString::new_static(mode.label()))
                .flex()
                .items_center()
                .h(px(28.0))
                .px(px(11.0))
                .rounded(px(14.0))
                .text_size(px(13.0))
                .whitespace_nowrap()
                .cursor_pointer()
                .when(on, |s| s.bg(t.paper).text_color(t.ink).font_weight(FontWeight::MEDIUM))
                .when(!on, |s| s.text_color(t.muted).hover(move |s| s.text_color(hover)))
                .on_click(cx.listener(move |c, _, _, cx| c.choose_mode(mode, cx)))
                .child(mode.label())
        }))
    }

    /// The compact mode select: the mode on a chip pill with a ▾.
    fn mode_select(&self, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("composer-mode")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.0))
            .h(px(BUTTON))
            .pl(px(12.0))
            .pr(px(10.0))
            .rounded(px(16.0))
            .bg(t.chip)
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .on_click(cx.listener(|c, _, _, cx| {
                let next = Mode::ALL.iter().cycle().skip_while(|m| **m != c.model.mode).nth(1).copied().unwrap_or_default();
                c.choose_mode(next, cx);
            }))
            .child(self.model.mode.label())
            .child(down(TRIANGLE * 10.0 / 13.0, t.muted))
    }

    /// Model · Auto ▾, then Orchestrate's switch.
    fn model_and_orchestrate(&self, t: &Waffle, cx: &mut Context<Self>) -> [Stateful<Div>; 2] {
        let value = composer::model_value(self.model.provider.as_deref()).to_owned();
        [
            div()
                .id("composer-model")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.0))
                .text_size(px(13.0))
                .cursor_pointer()
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::PickModel)))
                .child(div().text_color(t.muted).child(composer::MODEL))
                .child(div().flex().items_center().font_weight(FontWeight::MEDIUM).child(value).child(down(TRIANGLE, t.ink))),
            div()
                .id("composer-orchestrate")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .cursor_pointer()
                .on_click(cx.listener(|c, _, _, cx| c.toggle_orchestrate(cx)))
                .child(small_switch(self.model.orchestrate, t))
                .child(composer::ORCHESTRATE),
        ]
    }

    /// + : attach.
    fn plus(&self, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        round("composer-attach", t)
            .text_size(px(20.0))
            .line_height(px(20.0))
            .font_weight(FontWeight::LIGHT)
            .text_color(t.ink)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::Attach)))
            .child("+")
    }

    /// The toolbar for the composer's width.
    fn toolbar(&self, action: Action, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let short = self.model.short;
        let spacer = || div().flex_1();
        match self.model.toolbar {
            Toolbar::Menu => div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(8.0))
                .pt(px(if short { 4.0 } else { 6.0 }))
                .pb(px(if short { 6.0 } else { 8.0 }))
                .child(self.plus(t, cx))
                .child(self.mode_select(t, cx))
                .child(
                    round("composer-more", t)
                        .text_color(t.muted)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::More)))
                        .child("⋯"),
                )
                .child(spacer())
                .child(self.main_button(action, t, cx)),
            Toolbar::Wrap => {
                let [model, orchestrate] = self.model_and_orchestrate(t, cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .px(px(8.0))
                    .pt(px(if short { 4.0 } else { 8.0 }))
                    .pb(px(if short { 6.0 } else { 8.0 }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(self.plus(t, cx))
                            .child(self.modes(t, cx))
                            .child(spacer())
                            .child(self.main_button(action, t, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(16.0))
                            .pl(px(4.0))
                            .child(model)
                            .child(orchestrate)
                            .child(spacer())
                            .child(div().text_size(px(12.0)).text_color(t.faint).child(composer::DROP_HINT)),
                    )
            }
            Toolbar::Full | Toolbar::Inline => {
                let [model, orchestrate] = self.model_and_orchestrate(t, cx);
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(8.0))
                    .pt(px(if short { 4.0 } else { 8.0 }))
                    .pb(px(if short { 6.0 } else { 8.0 }))
                    .child(self.plus(t, cx))
                    .child(self.modes(t, cx))
                    .when(self.model.toolbar == Toolbar::Full, |row| {
                        row.child(div().text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().child(self.model.mode.help()))
                    })
                    .child(spacer())
                    .child(model)
                    .child(orchestrate)
                    .child(self.main_button(action, t, cx))
            }
        }
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.theme, window);
        let action = self.action(cx);
        let draft = !self.area.read(cx).text().is_empty() || self.model.attachments;
        let short = self.model.short;
        let area = self.area.clone();
        let focus: Rc<FocusHandle> = Rc::new(area.focus_handle(cx));
        div()
            .id("composer")
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .border_1()
            .border_color(if draft { t.faint } else { t.rule })
            .rounded(px(8.0))
            .bg(t.paper)
            .text_color(t.ink)
            .when(self.model.activity == Activity::Starting, |c| c.opacity(0.6))
            .children(self.tray.clone())
            .child(
                div()
                    .id("composer-text")
                    .flex()
                    .px(px(14.0))
                    .pt(px(if short { 8.0 } else { 12.0 }))
                    .pb(px(if short { 0.0 } else { 4.0 }))
                    .text_size(px(self.model.body))
                    .line_height(px(LINE))
                    .on_click(move |_, window, cx| window.focus(&focus, cx))
                    .child(area),
            )
            .children(self.model.note.clone().map(|note| div().px(px(14.0)).text_size(px(12.0)).text_color(t.stale).child(note)))
            .child(self.toolbar(action, &t, cx))
    }
}
