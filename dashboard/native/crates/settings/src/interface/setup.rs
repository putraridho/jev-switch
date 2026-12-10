//! The provider setup sheet (Provider setup · v1) over Settings: a paper card on the scrim
//! with the strip of steps, the step's words, the command to copy, the live line and two
//! buttons. The rows' fix links open it; Escape, ×, Cancel or the scrim close it.
//!
//! The card itself ([`card`]) takes the sheet and draws it, so another screen can host it.

use waffle::focus::FocusRing as _;
use std::rc::Rc;
use std::time::Duration;

use gpui::{deferred, div, prelude::*, px, AnyElement, App, Context, Div, FontWeight, SharedString, Stateful, Window};
use jev_usage_core::ipc::{ProviderKey, ReadingView, UsageView};
use waffle::button::{button, Look};
use waffle::text::{mono, serif, tracked};
use waffle::Waffle;

use flashboard_usage::interface::parts::copy_button;

use super::screen::{SettingsEvent, SettingsScreen};
use crate::domain::setup::{self, Action, Mark, Need, Phase, Sheet, Standing, Step};

/// How often a check looks at the service again, and how many times before it settles.
const CHECK_EVERY: Duration = Duration::from_millis(300);
const CHECK_TRIES: u32 = 10;

/// The card's width.
const WIDTH: f32 = 332.0;

/// What the card's buttons do, handed to [`card`] by its host.
pub type OnAction = Rc<dyn Fn(Action, &mut Window, &mut App)>;

/// The setup card for `sheet`; `reading` is the provider's reading once it is ready.
pub fn card(sheet: &Sheet, reading: Option<&ReadingView>, on: &OnAction, t: &Waffle) -> Stateful<Div> {
    let plan = reading.and_then(|r| r.plan.as_ref()).map(|label| jev_usage_core::text::plan_name(label.as_str()));
    let close = Rc::clone(on);
    let head = div()
        .flex()
        .items_center()
        .justify_between()
        .child(tracked(&sheet.kicker(), 12.0, 0.0, t.muted))
        .child(
            div()
                .id("setup-close")
                .focus_ring(waffle::focus::Ring::inside(t))
                .text_size(px(16.0))
                .line_height(px(20.0))
                .text_color(t.faint)
                .cursor_pointer()
                .child("×")
                .on_click(move |_, window, cx| close(Action::Cancel, window, cx)),
        );
    let steps = sheet.steps();
    let strip = (!steps.is_empty()).then(|| div().flex().gap(px(14.0)).children(steps.iter().map(|step| strip_step(*step, sheet.mark(*step), t))));
    let mut body = div()
        .id("setup-card")
        .flex()
        .flex_col()
        .gap(px(18.0))
        .w(px(WIDTH))
        .max_w_full()
        .p(px(24.0))
        .rounded(px(12.0))
        .bg(t.paper)
        .border_1()
        .border_color(t.rule)
        .text_color(t.ink)
        .text_size(px(14.0))
        .line_height(px(20.0))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(head)
        .children(strip)
        .child(serif(sheet.title(), 28.0, 32.0))
        .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(sheet.body(plan.as_deref())));
    body = match sheet.step {
        Step::Install => body.children(sheet.command().map(|c| command_box(c, t))).child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .text_size(px(12.0))
                .line_height(px(20.0))
                .font_family(waffle::theme::face::MONO)
                .children(sheet.found().map(|found| div().text_color(t.muted).child(found)))
                .children(sheet.progress().map(|line| div().child(format!("● {line}")))),
        ),
        Step::SignIn => body
            .children(sheet.command().map(|c| command_box(c, t)))
            .children(sheet.progress().map(|line| live(line, t)))
            .children(sheet.fallback().map(|(question, command)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .pt(px(12.0))
                    .border_t_1()
                    .border_color(t.rule)
                    .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(question))
                    .child(command_box(command, t))
            })),
        Step::Key => body.child(key_field(sheet, t)).children(sheet.key_note().map(|note| div().text_size(px(12.0)).line_height(px(20.0)).text_color(t.muted).child(note))),
        Step::Ready => body.child(ready_card(sheet.provider, reading, t)),
    };
    body.child(div().flex().items_center().gap(px(8.0)).children(sheet.actions().into_iter().map(|(action, filled)| {
        let on = Rc::clone(on);
        let label = sheet.label(action);
        let look = if filled { Look::Primary } else { Look::Default };
        button(SharedString::from(format!("setup-{action:?}")), &label, None, look, t)
            .h(px(36.0))
            .px(px(16.0))
            .text_size(px(14.0))
            .font_weight(FontWeight::MEDIUM)
            .justify_center()
            .on_click(move |_, window, cx| on(action, window, cx))
    })))
}

/// One step on the strip: its dot and its name.
fn strip_step(step: Step, mark: Mark, t: &Waffle) -> Div {
    let dot = div().flex_none().size(px(8.0)).rounded(px(4.0));
    let dot = match mark {
        Mark::Done | Mark::Current => dot.bg(t.ink),
        Mark::Ahead => dot.border(px(1.25)).border_color(t.faint),
    };
    let (color, weight) = match mark {
        Mark::Done => (t.muted, FontWeight::NORMAL),
        Mark::Current => (t.ink, FontWeight::SEMIBOLD),
        Mark::Ahead => (t.faint, FontWeight::NORMAL),
    };
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(dot)
        .child(div().text_size(px(12.0)).line_height(px(20.0)).text_color(color).font_weight(weight).child(step.name()))
}

/// A command in a mono box on the chip tone, with Copy on the right (puts it on the clipboard).
fn command_box(command: &'static str, t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(6.0))
        .bg(t.chip)
        .child(mono(command, 13.0, t.ink).line_height(px(20.0)).min_w_0().truncate())
        .child(copy_link(command, t))
}

/// "Copy", which puts `text` on the clipboard.
fn copy_link(text: &'static str, t: &Waffle) -> Stateful<Div> {
    let hover = t.ink;
    copy_button(
        div()
            .id(SharedString::from(format!("copy-{text}")))
            .flex_none()
            .text_size(px(12.0))
            .line_height(px(20.0))
            .text_color(t.muted)
            .cursor_pointer()
            .hover(move |s| s.text_color(hover))
            .child("Copy"),
        text.to_owned(),
    )
}

/// The live line: a dot and what the step waits on (13 px, ink).
fn live(line: String, t: &Waffle) -> Div {
    // The dot is drawn, 6 px in an 8 px slot, as the design's 13 px "●" sits.
    let dot = div().flex_none().w(px(8.0)).pl(px(1.0)).child(div().size(px(6.0)).rounded(px(3.0)).bg(t.ink));
    div().flex().items_center().gap(px(8.0)).text_size(px(13.0)).line_height(px(20.0)).text_color(t.ink).child(dot).child(line)
}

/// The key step: its label, the line to add (in an ink-ruled box, with Copy), and the refusal
/// or the live line under it.
fn key_field(sheet: &Sheet, t: &Waffle) -> Div {
    let line = sheet.command().unwrap_or_default();
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child(Step::Key.name()))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .h(px(40.0))
                .px(px(12.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(t.ink)
                .child(mono(format!("{line}sk-…"), 13.0, t.ink))
                .child(copy_link(line, t)),
        )
        .children(sheet.refusal().map(|refusal| div().text_size(px(12.0)).line_height(px(20.0)).text_color(t.alert).child(refusal)))
        .children(sheet.progress().map(|line| live(line, t)))
}

/// The ready step's card: the 5 × 5 meter glyph, the plan and its first meter.
fn ready_card(provider: ProviderKey, reading: Option<&ReadingView>, t: &Waffle) -> Div {
    let (title, line, used_bp) = setup::ready_card(provider, reading);
    let full = setup::full_dots(used_bp);
    // Five cells and four 2 px gaps fill the 30 px glyph.
    const CELL: f32 = 4.4;
    let mut grid = div().flex().flex_col().flex_none().gap(px(2.0)).size(px(30.0));
    for y in 0..5 {
        let mut row = div().flex().gap(px(2.0)).h(px(CELL));
        for x in 0..5 {
            let dot = div().flex_none().size(px(4.0)).rounded(px(2.0));
            let dot = if y * 5 + x < full { dot.bg(t.ink) } else { dot.border_1().border_color(t.faint) };
            row = row.child(div().flex_none().size(px(CELL)).child(dot));
        }
        grid = grid.child(row);
    }
    div()
        .flex()
        .items_center()
        .gap(px(14.0))
        .p(px(12.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(t.rule)
        .child(grid)
        .child(
            div()
                .flex()
                .flex_col()
                .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child(title))
                .child(div().text_size(px(12.0)).line_height(px(20.0)).text_color(t.muted).child(line)),
        )
}

/// `card` centred on the scrim over the element it is a child of (which must be `relative`);
/// pressing the scrim does `on_scrim`.
pub fn overlay(card: Stateful<Div>, on_scrim: OnAction, t: &Waffle) -> impl IntoElement {
    deferred(
        div()
            .id("setup-scrim")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.0))
            .bg(t.scrim)
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| on_scrim(Action::Cancel, window, cx))
            .child(card),
    )
    .with_priority(10)
}

impl SettingsScreen {
    /// Opens the setup sheet for `provider` at the step it's missing.
    pub fn open_setup(&mut self, provider: ProviderKey, cx: &mut Context<Self>) {
        self.setup = Some(Sheet::open(provider, self.standing(provider)));
        cx.notify();
    }

    /// What `provider` is missing, for its row's fix link.
    pub(super) fn setup_need(&self, provider: ProviderKey) -> Option<Need> {
        match self.standing(provider) {
            Standing::Needs(need) => Some(need),
            Standing::Ready | Standing::Unknown => None,
        }
    }

    /// The row's fix link ("Install", "Sign in", "Add key"), when the provider needs one.
    pub(super) fn setup_link(&self, provider: ProviderKey, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        let need = self.setup_need(provider)?;
        Some(
            div()
                .id(SharedString::from(format!("setup-{provider:?}")))
                .focus_ring(waffle::focus::Ring::inside(t))
                .flex_none()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.ink)
                .whitespace_nowrap()
                .underline()
                .cursor_pointer()
                .child(need.fix())
                .on_click(cx.listener(move |screen, _, _, cx| screen.open_setup(provider, cx)))
                .into_any_element(),
        )
    }

    fn usage_of(&self, provider: ProviderKey) -> Option<UsageView> {
        self.feed.snapshot()?.providers.into_iter().find(|p| p.provider == provider).map(|p| p.usage)
    }

    fn standing(&self, provider: ProviderKey) -> Standing {
        self.usage_of(provider).map_or(Standing::Unknown, |usage| setup::standing(provider, &usage))
    }

    /// The sheet over the page, following the service while it isn't checking.
    pub(super) fn setup_sheet(&mut self, t: &Waffle, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let sheet = self.setup?;
        let usage = self.usage_of(sheet.provider);
        let design = self.system.design_moment();
        let sheet = match (&usage, sheet.phase) {
            _ if design => sheet,
            (_, Phase::Checking) | (None, _) => sheet,
            (Some(usage), _) => sheet.observe(setup::standing(sheet.provider, usage)),
        };
        self.setup = Some(sheet);
        let reading = match &usage {
            Some(UsageView::Known { reading } | UsageView::Stale { reading, .. }) => Some(reading),
            _ => None,
        };
        let this = cx.entity().downgrade();
        let on: OnAction = Rc::new(move |action, _, cx| {
            let _ = this.update(cx, |screen, cx| screen.on_setup(action, cx));
        });
        Some(overlay(card(&sheet, reading, &on, t), on, t))
    }

    fn on_setup(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(sheet) = self.setup else { return };
        match action {
            Action::Cancel | Action::Done => self.setup = None,
            Action::ShowOnUsage => {
                self.setup = None;
                cx.emit(SettingsEvent::OpenProvider(sheet.provider));
            }
            Action::CheckAgain if sheet.phase != Phase::Checking => self.check_setup(sheet, cx),
            Action::CheckAgain => {}
        }
        cx.notify();
    }

    /// Asks the service to look at the provider again, then follows its answer for a few
    /// seconds; if nothing changes the sheet says so.
    fn check_setup(&mut self, sheet: Sheet, cx: &mut Context<Self>) {
        let provider = sheet.provider;
        let before = self.standing(provider);
        self.setup = Some(sheet.check());
        self.actions.retry(provider);
        cx.spawn(async move |this, cx| {
            for _ in 0..CHECK_TRIES {
                cx.background_executor().timer(CHECK_EVERY).await;
                let moved = this.update(cx, |screen, _| screen.standing(provider) != before).unwrap_or(true);
                if moved {
                    break;
                }
            }
            let _ = this.update(cx, |screen, cx| {
                let now = screen.standing(provider);
                screen.setup = screen.setup.map(|s| if s.provider == provider && s.phase == Phase::Checking { s.settle(now) } else { s });
                cx.notify();
            });
        })
        .detach();
    }
}
