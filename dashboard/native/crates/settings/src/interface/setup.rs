//! The provider setup sheet (Provider setup · v1) over Settings: a paper card on the scrim
//! with the strip of steps, the step's words, the command to copy, the live line and two
//! buttons. The rows' fix links open it; Escape, ×, Cancel or the scrim close it.
//!
//! The card itself ([`card`]) takes the sheet and draws it, so another screen can host it.

use waffle::focus::FocusRing as _;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{deferred, Focusable as _, div, prelude::*, AnyElement, App, Context, Div, Entity, FontWeight, SharedString, Stateful, Window};
use waffle::zoom::Borders;
use waffle::px;
use jev_usage_core::ipc::{ProviderKey, ReadingView, UsageView};
use waffle::button::{button, Look};
use waffle::field::{FieldEvent, TextField};
use waffle::text::{mono, serif, tracked};
use waffle::Waffle;

use flashboard_usage::interface::parts::copy_button;

use super::screen::{SettingsEvent, SettingsScreen};
use crate::application::setup::{Failure, Run};
use crate::domain::envfile;
use crate::domain::setup::{self, Action, Live, Mark, Need, Phase, Sheet, Standing, Step};

/// How often a check looks at the service again, and how many times before it settles.
const CHECK_EVERY: Duration = Duration::from_millis(300);
const CHECK_TRIES: u32 = 10;

/// How often the running line's clock is redrawn.
const TICK: Duration = Duration::from_millis(500);

/// How long a pasted key is given to be accepted or refused by the provider.
const KEY_TRIES: u32 = 40;

/// A job the sheet started, followed until it ends.
pub(super) struct SetupJob {
    run: Arc<Run>,
    started: Instant,
}

/// The card's width.
const WIDTH: f32 = 332.0;

/// What the card's buttons do, handed to [`card`] by its host.
pub type OnAction = Rc<dyn Fn(Action, &mut Window, &mut App)>;

/// The setup card for `sheet`; `reading` is the provider's reading once it is ready.
pub fn card(sheet: &Sheet, live: &Live, reading: Option<&ReadingView>, key: Option<&Entity<TextField>>, on: &OnAction, t: &Waffle) -> Stateful<Div> {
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
        .border_w(1.0)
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
                .children(sheet.found(live).map(|found| div().text_color(t.muted).child(found)))
                .children(sheet.progress(live).map(|line| div().child(format!("\u{25cf} {line}")))),
        ),
        Step::SignIn => body
            // Flashboard runs the login itself; the command is only shown where it can't.
            .children(sheet.command().filter(|_| !sheet.runs()).map(|c| command_box(c, t)))
            .children(sheet.progress(live).map(|line| live_line(line, t)))
            .children(sheet.fallback().map(|(question, command)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .pt(px(12.0))
                    .border_t_w(1.0)
                    .border_color(t.rule)
                    .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(question))
                    .child(command_box(command, t))
            })),
        Step::Key => body.children(key.map(|key| key_field(sheet, live, key, t))).children(sheet.key_note().map(|note| div().text_size(px(12.0)).line_height(px(20.0)).text_color(t.muted).child(note))),
        Step::Ready => body.child(ready_card(sheet.provider, reading, t)),
    };
    body.child(div().flex().items_center().gap(px(8.0)).children(sheet.actions().into_iter().map(|(action, filled)| {
        let on = Rc::clone(on);
        let label = sheet.label(action);
        let look = if filled { Look::Primary } else { Look::Default };
        let enabled = sheet.enabled(action);
        button(SharedString::from(format!("setup-{action:?}")), &label, None, look, t)
            .h(px(36.0))
            .px(px(16.0))
            .text_size(px(14.0))
            .font_weight(FontWeight::MEDIUM)
            .justify_center()
            .when(enabled, |b| b.on_click(move |_, window, cx| on(action, window, cx)))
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
fn live_line(line: String, t: &Waffle) -> Div {
    // The dot is drawn, 6 px in an 8 px slot, as the design's 13 px "●" sits.
    let dot = div().flex_none().w(px(8.0)).pl(px(1.0)).child(div().size(px(6.0)).rounded(px(3.0)).bg(t.ink));
    div().flex().items_center().gap(px(8.0)).text_size(px(13.0)).line_height(px(20.0)).text_color(t.ink).child(dot).child(line)
}

/// The key step: its label, the masked field in an ink-ruled box, and the refusal (or why the
/// key couldn't be saved) or the live line under it.
fn key_field(sheet: &Sheet, live: &Live, field: &Entity<TextField>, t: &Waffle) -> Div {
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
                .h(px(40.0))
                .px(px(12.0))
                .rounded(px(6.0))
                .border_w(1.0)
                .border_color(t.ink)
                .font_family(waffle::theme::face::MONO)
                .text_size(px(13.0))
                .child(field.clone()),
        )
        .children(sheet.refusal(live).map(|refusal| div().text_size(px(12.0)).line_height(px(20.0)).text_color(t.alert).child(refusal)))
        .children(sheet.progress(live).map(|line| live_line(line, t)))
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
            let dot = if y * 5 + x < full { dot.bg(t.ink) } else { dot.border_w(1.0).border_color(t.faint) };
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
        .border_w(1.0)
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
            .child(waffle::motion::Arrive::arrive(card, "setup-card-enter", waffle::motion::Enter::Dialog)),
    )
    .with_priority(10)
}

impl SettingsScreen {
    /// Opens the setup sheet for `provider` at the step it's missing, and starts that step's
    /// job when Flashboard runs it.
    pub fn open_setup(&mut self, provider: ProviderKey, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_job();
        self.setup_live = Live::default();
        self.setup = Some(Sheet::open(provider, self.standing(provider)));
        self.begin_step(Some(window), cx);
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
                .on_click(cx.listener(move |screen, _, window, cx| screen.open_setup(provider, window, cx)))
                .into_any_element(),
        )
    }

    fn usage_of(&self, provider: ProviderKey) -> Option<UsageView> {
        self.feed.snapshot()?.providers.into_iter().find(|p| p.provider == provider).map(|p| p.usage)
    }

    fn standing(&self, provider: ProviderKey) -> Standing {
        self.usage_of(provider).map_or(Standing::Unknown, |usage| setup::standing(provider, &usage))
    }

    /// What the job says now: the clock and the last line while it runs, what it ended with after.
    fn live(&self) -> Live {
        match &self.setup_job {
            Some(job) => Live { elapsed: job.started.elapsed().as_secs(), last: job.run.last(), failure: None },
            None => self.setup_live.clone(),
        }
    }

    /// The sheet over the page, following the service while it isn't checking or running a key.
    pub(super) fn setup_sheet(&mut self, t: &Waffle, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let before = self.setup?;
        let usage = self.usage_of(before.provider);
        let design = self.system.design_moment();
        let sheet = match (&usage, before.phase) {
            _ if design => before,
            (_, Phase::Checking) | (None, _) => before,
            (_, Phase::Running) if before.step == Step::Key => before,
            (Some(usage), _) => before.observe(setup::standing(before.provider, usage)),
        };
        self.setup = Some(sheet);
        if sheet.step != before.step {
            // The service saw the step done (or undone): the old step's job is over.
            self.stop_job();
            self.begin_step(None, cx);
        }
        let sheet = self.setup.unwrap_or(sheet);
        let live = self.live();
        let reading = match &usage {
            Some(UsageView::Known { reading } | UsageView::Stale { reading, .. }) => Some(reading),
            _ => None,
        };
        let this = cx.entity().downgrade();
        let on: OnAction = Rc::new(move |action, window, cx| {
            let _ = this.update(cx, |screen, cx| screen.on_setup(action, window, cx));
        });
        let key = (sheet.step == Step::Key).then_some(&self.setup_key);
        Some(overlay(card(&sheet, &live, reading, key, &on, t), on, t))
    }

    /// The card alone, as the design's frames draw it (`--settings providers-card-<step>`).
    pub(super) fn setup_card_alone(&mut self, t: &Waffle) -> Option<Stateful<Div>> {
        let sheet = self.setup?;
        let live = self.live();
        let on: OnAction = Rc::new(|_, _, _| {});
        let key = (sheet.step == Step::Key).then_some(&self.setup_key);
        let usage = self.usage_of(sheet.provider);
        let reading = match &usage {
            Some(UsageView::Known { reading } | UsageView::Stale { reading, .. }) => Some(reading),
            _ => None,
        };
        Some(card(&sheet, &live, reading, key, &on, t).w_full().h_full())
    }

    fn on_setup(&mut self, action: Action, _: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.setup else { return };
        match action {
            Action::Cancel | Action::Done => self.close_setup(),
            Action::UseInChat => {
                self.close_setup();
                cx.emit(SettingsEvent::UseInChat(sheet.provider));
            }
            Action::Install | Action::OpenBrowser if !self.system.design_moment() => self.start_job(cx),
            Action::Install | Action::OpenBrowser => {}
            Action::SaveKey if sheet.phase != Phase::Running => self.save_key(sheet, cx),
            Action::SaveKey => {}
            Action::CheckAgain if sheet.phase != Phase::Checking => self.check_setup(sheet, cx),
            Action::CheckAgain => {}
        }
        cx.notify();
    }

    /// Closes the sheet: stops its job and forgets what was typed.
    fn close_setup(&mut self) {
        self.stop_job();
        self.setup = None;
        self.setup_live = Live::default();
        self.setup_forget_key = true;
    }

    /// Asks the running job to stop and lets go of it.
    fn stop_job(&mut self) {
        if let Some(job) = self.setup_job.take() {
            job.run.cancel();
        }
    }

    /// Starts what the step open does by itself: the install, the sign-in, or a look at the
    /// key field. Not in the design's frames, which stand still.
    fn begin_step(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let Some(sheet) = self.setup else { return };
        if self.system.design_moment() {
            return;
        }
        if sheet.step == Step::Key {
            if let Some(window) = window {
                window.focus(&self.setup_key.focus_handle(cx), cx);
            }
        } else if sheet.runs() {
            self.start_job(cx);
        }
    }

    /// Runs the open step's command (the install, or the provider's sign-in, which opens the
    /// browser) off the UI thread, following its output; a run already going is stopped first.
    fn start_job(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.setup else { return };
        let Some(command) = sheet.command().filter(|_| sheet.runs()) else { return };
        self.stop_job();
        let run = Run::new();
        self.setup_job = Some(SetupJob { run: Arc::clone(&run), started: Instant::now() });
        self.setup_live = Live::default();
        self.setup = Some(sheet.running());
        let commands = Arc::clone(&self.setup_ports.commands);
        let job = cx.background_spawn({
            let run = Arc::clone(&run);
            async move { commands.run(command, &run) }
        });
        // The clock and the last line, redrawn while this run is the one going.
        let ticking = Arc::clone(&run);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let going = this.update(cx, |screen, cx| {
                    let going = screen.setup_job.as_ref().is_some_and(|job| Arc::ptr_eq(&job.run, &ticking));
                    if going {
                        cx.notify();
                    }
                    going
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let outcome = job.await;
            let _ = this.update(cx, |screen, cx| screen.job_ended(&run, outcome, cx));
        })
        .detach();
        cx.notify();
    }

    /// A job ended. Finished: ask the service to look (it moves the sheet on). Failed: say so.
    /// Stopped by the user: nothing to say.
    fn job_ended(&mut self, run: &Arc<Run>, outcome: Result<(), Failure>, cx: &mut Context<Self>) {
        if !self.setup_job.as_ref().is_some_and(|job| Arc::ptr_eq(&job.run, run)) {
            return;
        }
        let last = run.last();
        self.setup_job = None;
        let Some(sheet) = self.setup else { return };
        match outcome {
            Ok(()) => {
                self.setup_live = Live { last, ..Live::default() };
                self.setup = Some(sheet.ended(false));
                self.check_setup(sheet.ended(false), cx);
            }
            Err(Failure::Cancelled) => self.setup = Some(sheet.ended(false)),
            Err(Failure::Failed(why)) => {
                self.setup_live = Live { last: Some(why.clone()), failure: Some(why), elapsed: 0 };
                self.setup = Some(sheet.ended(true));
            }
        }
        cx.notify();
    }

    /// Check and save: keeps the pasted key in the env file, asks the service to read it, and
    /// follows the answer; a refused key is taken out again (the old one put back).
    fn save_key(&mut self, sheet: Sheet, cx: &mut Context<Self>) {
        let provider = sheet.provider;
        let typed = self.setup_key.read(cx).text().to_owned();
        let key = match envfile::clean_key(&typed) {
            Ok(key) => key,
            Err(problem) => {
                self.setup_live = Live { failure: Some(problem.words().to_owned()), ..Live::default() };
                self.setup = Some(sheet.ended(true));
                return;
            }
        };
        let keys = Arc::clone(&self.setup_ports.keys);
        let before = self.standing(provider);
        self.setup_live = Live::default();
        self.setup = Some(sheet.running());
        let saved = cx.background_spawn(async move { keys.save(provider, &key) });
        cx.spawn(async move |this, cx| {
            let previous = match saved.await {
                Ok(previous) => previous,
                Err(failure) => {
                    let why = match failure {
                        Failure::Failed(why) => why,
                        Failure::Cancelled => "Couldn't save the key.".to_owned(),
                    };
                    let _ = this.update(cx, |screen, cx| {
                        screen.setup_live = Live { failure: Some(why), ..Live::default() };
                        screen.setup = screen.setup.map(|s| s.ended(true));
                        cx.notify();
                    });
                    return;
                }
            };
            let _ = this.update(cx, |screen, _| screen.actions.retry(provider));
            let mut standing = before;
            for _ in 0..KEY_TRIES {
                cx.background_executor().timer(CHECK_EVERY).await;
                let Ok(now) = this.update(cx, |screen, _| screen.standing(provider)) else { return };
                standing = now;
                let fresh_refusal = now == Standing::Needs(Need::KeyRefused) && before != now;
                if now == Standing::Ready || fresh_refusal {
                    break;
                }
            }
            let accepted = standing == Standing::Ready;
            let unknown = standing == Standing::Unknown;
            if !accepted && !unknown {
                // Refused: the key it had before goes back.
                let keys = this.update(cx, |screen, _| Arc::clone(&screen.setup_ports.keys));
                if let Ok(keys) = keys {
                    cx.background_spawn(async move { keys.restore(provider, previous) }).await.ok();
                }
            }
            let _ = this.update(cx, |screen, cx| {
                screen.setup_live = Live {
                    failure: unknown.then(|| format!("Couldn't reach {} to check the key. It is saved; check again later.", flashboard_usage::domain::copy::name(provider))),
                    ..Live::default()
                };
                screen.setup = screen.setup.map(|s| match (accepted, unknown) {
                    (true, _) => s.observe(Standing::Ready),
                    (false, true) => s.ended(true),
                    (false, false) => s.refused(),
                });
                if accepted {
                    screen.setup_forget_key = true;
                }
                cx.notify();
            });
        })
        .detach();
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
                let was = screen.setup;
                screen.setup = was.map(|s| if s.provider == provider && s.phase == Phase::Checking { s.settle(now) } else { s });
                // The next step starts by itself (Install done: sign in).
                if let (Some(was), Some(now)) = (was, screen.setup) {
                    if was.step != now.step && now.provider == provider {
                        screen.begin_step(None, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Puts the key field right with the sheet (the field needs the window, so it is done from
    /// the render): empties it once the sheet is done with what was typed, and fills the
    /// design's sample for its frame.
    pub(super) fn sync_key_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = match (std::mem::take(&mut self.setup_forget_key), self.setup_prefill.take()) {
            (_, Some(sample)) => sample,
            (true, None) => "",
            (false, None) => return,
        };
        self.setup_key.update(cx, |field, cx| field.set_text(text, window, cx));
    }

    /// The key field's events: Enter saves.
    pub(super) fn on_key_field(&mut self, event: &FieldEvent, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Submit => {
                if let Some(sheet) = self.setup.filter(|s| s.step == Step::Key && s.phase != Phase::Running) {
                    self.save_key(sheet, cx);
                }
            }
            FieldEvent::Escape => self.close_setup(),
            FieldEvent::Changed => {
                // Typing again clears a refusal or a failure (the design's frame keeps its refusal).
                let typing = !self.system.design_moment();
                if let Some(sheet) = self.setup.filter(|s| typing && s.step == Step::Key && matches!(s.phase, Phase::Refused | Phase::Failed)) {
                    self.setup = Some(Sheet { phase: Phase::Waiting, ..sheet });
                }
            }
        }
        cx.notify();
    }
}
