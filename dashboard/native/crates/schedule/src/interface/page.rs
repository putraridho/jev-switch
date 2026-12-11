//! The Scheduled page ("S1 · List", "S3 · Waiting" on the canvas): the tasks on the left, the
//! chosen one's detail on the right (what it does, where, what it may do, its runs). It sits in
//! Chat in place of the conversation, beside the sessions list.
//!
//! The page owns the scheduler. Its timer sleeps until the next task is due and keeps running
//! while the app is hidden, since running then is the point; it wakes at most once an hour
//! when nothing is due sooner, and not at all when nothing is scheduled.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDateTime;
use gpui::{div, prelude::*, AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, KeyDownEvent, SharedString, Stateful, Task as GpuiTask, Window};
use waffle::button::{button, outline_icon_button, Look};
use waffle::dialog::{dialog, Dialog};
use waffle::icon::Icon;
use waffle::px;
use waffle::text::{mono, serif, tracked};
use waffle::zoom::Borders;
use waffle::{Mode, Waffle};

use super::sheet::{SheetEvent, TaskSheet};
use crate::application::ports::{Progress, Report};
use crate::application::scheduler::{NotStarted, SchedulePorts, Scheduler};
use crate::domain::rules::{runs_of, Entry};
use crate::domain::run::{when_title, when_words, Outcome, Run, RunId, Tone};
use crate::domain::task::{Task, TaskId};

/// The longest the timer sleeps: a clock that jumped (sleep, a time zone change) is noticed
/// within the hour.
const LONGEST_SLEEP: Duration = Duration::from_secs(60 * 60);
/// The detail pane's width beside the list.
const DETAIL: f32 = 520.0;
/// Below this width the page shows the list or the detail, not both.
const TWO_PANES: f32 = 1180.0;

/// What the page asks of the window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PageEvent {
    /// Open the run's saved session in Chat.
    OpenSession(String),
    /// Say this in a toast (a run that needs you or failed, or why Run now did nothing).
    Say(String),
}

/// Sends a runner's progress to the page, from any thread.
struct Channel(tokio::sync::mpsc::UnboundedSender<(RunId, Progress)>);

impl Report for Channel {
    fn report(&self, run: RunId, progress: Progress) {
        let _ = self.0.send((run, progress));
    }
}

/// The Scheduled page.
pub struct ScheduledPage {
    scheduler: Scheduler,
    report: Arc<dyn Report>,
    selected: Option<TaskId>,
    /// One pane only: the detail is open over the list.
    detail_open: bool,
    sheet: Option<Entity<TaskSheet>>,
    deleting: Option<TaskId>,
    /// On screen in Chat (the entry draws lit).
    shown: bool,
    /// The folder a new task starts in: the open session's.
    folder: String,
    mode: Option<Mode>,
    focus: FocusHandle,
    _timer: Option<GpuiTask<()>>,
    _reports: GpuiTask<()>,
}

impl EventEmitter<PageEvent> for ScheduledPage {}

impl Focusable for ScheduledPage {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ScheduledPage {
    /// The page over `ports`, in `mode` (else the window's). Runs what is due at once.
    pub fn new(ports: SchedulePorts, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let reports = cx.spawn(async move |this, cx| {
            while let Some((run, progress)) = rx.recv().await {
                if this.update(cx, |page, cx| page.progress(run, progress, cx)).is_err() {
                    break;
                }
            }
        });
        let scheduler = Scheduler::new(ports);
        let selected = scheduler.tasks().first().map(|t| t.id);
        let mut page = Self {
            scheduler,
            report: Arc::new(Channel(tx)),
            selected,
            detail_open: false,
            sheet: None,
            deleting: None,
            shown: false,
            folder: String::new(),
            mode,
            focus: cx.focus_handle(),
            _timer: None,
            _reports: reports,
        };
        page.wake(cx);
        page
    }

    /// What the sessions entry shows.
    pub fn entry(&self) -> Entry {
        self.scheduler.entry()
    }

    /// Whether the page is on screen.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// The page went on or off screen.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown != shown {
            self.shown = shown;
            cx.notify();
        }
    }

    /// Whether the new-task sheet is open.
    pub fn sheet_open(&self) -> bool {
        self.sheet.is_some()
    }

    /// Starts what is due and sets the timer for what comes next.
    fn wake(&mut self, cx: &mut Context<Self>) {
        let next = self.scheduler.tick(&self.report);
        self._timer = next.map(|at| {
            let wait = self.scheduler.until(at).clamp(Duration::from_secs(1), LONGEST_SLEEP);
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |page, cx| page.wake(cx));
            })
        });
        cx.notify();
    }

    fn progress(&mut self, run: RunId, progress: Progress, cx: &mut Context<Self>) {
        if let Some((task, run)) = self.scheduler.report(run, progress) {
            cx.emit(PageEvent::Say(format!("{}: {}", task.name, run.outcome.words())));
        }
        cx.notify();
    }

    /// The folder a new task starts in (the open session's, `~` for home).
    pub fn set_folder(&mut self, folder: String) {
        self.folder = folder;
    }

    /// Opens the new-task sheet.
    pub fn new_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_sheet(None, window, cx);
    }

    fn open_sheet(&mut self, task: Option<TaskId>, window: &mut Window, cx: &mut Context<Self>) {
        let (now, mode, folder) = (self.scheduler.now(), self.mode, self.folder.clone());
        let folder = folder.as_str();
        let task = task.and_then(|id| self.scheduler.task(id)).cloned();
        let sheet = cx.new(|cx| TaskSheet::new(task.as_ref(), folder, now, mode, window, cx));
        cx.subscribe_in(&sheet, window, Self::on_sheet).detach();
        self.sheet = Some(sheet);
        cx.notify();
    }

    fn on_sheet(&mut self, sheet: &Entity<TaskSheet>, event: &SheetEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SheetEvent::Cancel => self.close_sheet(window, cx),
            SheetEvent::Save { draft, editing, run_now } => {
                let saved = match editing {
                    Some(id) => self.scheduler.edit(*id, draft.clone()).map(|()| *id),
                    None => self.scheduler.add(draft.clone()),
                };
                match saved {
                    Err(error) => sheet.update(cx, |sheet, cx| sheet.refuse(error.words(), cx)),
                    Ok(id) => {
                        self.selected = Some(id);
                        self.close_sheet(window, cx);
                        if *run_now {
                            self.run_now(id, cx);
                        }
                        self.wake(cx);
                    }
                }
            }
        }
    }

    fn close_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheet = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn run_now(&mut self, id: TaskId, cx: &mut Context<Self>) {
        let refused = match self.scheduler.run_now(id, &self.report) {
            Ok(_) | Err(NotStarted::NoTask) => None,
            Err(NotStarted::Busy) => Some("Its last run is still going."),
            Err(NotStarted::FolderGone) => Some("Its folder isn't there, so the task is paused."),
        };
        if let Some(words) = refused {
            cx.emit(PageEvent::Say(words.to_owned()));
        }
        cx.notify();
    }

    fn toggle_pause(&mut self, id: TaskId, cx: &mut Context<Self>) {
        let paused = self.scheduler.task(id).is_some_and(|t| t.paused);
        self.scheduler.set_paused(id, !paused);
        self.wake(cx);
    }

    fn edit(&mut self, id: TaskId, window: &mut Window, cx: &mut Context<Self>) {
        self.open_sheet(Some(id), window, cx);
    }

    fn delete(&mut self, id: TaskId, cx: &mut Context<Self>) {
        self.scheduler.delete(id);
        self.deleting = None;
        self.selected = self.scheduler.tasks().first().map(|t| t.id);
        self.detail_open = false;
        self.wake(cx);
    }

    fn decide(&mut self, run: RunId, allow: bool, cx: &mut Context<Self>) {
        if !self.scheduler.decide(run, allow) {
            cx.emit(PageEvent::Say("That run no longer waits for an answer.".to_owned()));
        }
        cx.notify();
    }

    fn open_run(&mut self, run: &Run, cx: &mut Context<Self>) {
        match &run.session {
            Some(path) => cx.emit(PageEvent::OpenSession(path.clone())),
            None => cx.emit(PageEvent::Say("This run has no saved session.".to_owned())),
        }
    }

    fn select(&mut self, id: TaskId, cx: &mut Context<Self>) {
        self.selected = Some(id);
        self.detail_open = true;
        cx.notify();
    }

    /// Up and down move through the tasks.
    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let ids: Vec<TaskId> = self.scheduler.tasks().iter().map(|t| t.id).collect();
        let at = self.selected.and_then(|s| ids.iter().position(|id| *id == s));
        let next = match (at, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(ids.len().saturating_sub(1)),
            (Some(i), false) => i.saturating_sub(1),
        };
        if let Some(id) = ids.get(next) {
            self.selected = Some(*id);
            cx.notify();
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) || event.keystroke.modifiers.modified() {
            return;
        }
        let Some(id) = self.selected else { return };
        match event.keystroke.key.as_str() {
            "e" => self.edit(id, window, cx),
            "space" => self.toggle_pause(id, cx),
            "enter" => {
                if let Some(run) = runs_of(id, self.scheduler.runs()).first().map(|r| (*r).clone()) {
                    self.open_run(&run, cx);
                }
            }
            "up" | "k" => self.step(false, cx),
            "down" | "j" => self.step(true, cx),
            "escape" if self.detail_open => {
                self.detail_open = false;
                cx.notify();
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// What the page draws over the whole window: the sheet and the delete dialog.
    pub fn lifted(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = Waffle::for_window(self.mode, window);
        let mut layer: Vec<AnyElement> = self.sheet.iter().map(|sheet| sheet.clone().into_any_element()).collect();
        if let Some(task) = self.deleting.and_then(|id| self.scheduler.task(id)).cloned() {
            let id = task.id;
            let me = cx.entity().downgrade();
            let cancel = button("sched-delete-cancel", "Cancel", None, Look::Default, &t).on_click(cx.listener(|page, _, _, cx| {
                page.deleting = None;
                cx.notify();
            }));
            let confirm = button("sched-delete-confirm", "Delete task", None, Look::DangerFill, &t).on_click(cx.listener(move |page, _, _, cx| page.delete(id, cx)));
            let words = "Its schedule and run history go. The sessions its runs made stay in Chat.";
            layer.push(
                dialog(
                    Dialog { title: format!("Delete {}?", task.name).into(), body: div().child(words).into_any_element(), actions: vec![cancel.into_any_element(), confirm.into_any_element()] },
                    false,
                    Some(Box::new(move |_, cx| {
                        let _ = me.update(cx, |page, cx| {
                            page.deleting = None;
                            cx.notify();
                        });
                    })),
                    &t,
                )
                .into_any_element(),
            );
        }
        layer
    }

    fn head(&self, new_hint: Option<SharedString>, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let count = self.scheduler.tasks().len();
        let place = if cfg!(target_os = "macos") { "in the menu bar" } else { "in the tray" };
        let tasks = if count == 1 { "1 task".to_owned() } else { format!("{count} tasks") };
        let new = button("sched-new", "New task", new_hint.as_deref(), Look::Primary, t).on_click(cx.listener(|page, _, window, cx| page.new_task(window, cx)));
        div()
            .flex()
            .items_end()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .min_w_0()
                    .child(serif("Scheduled", 44.0, 48.0))
                    .child(div().text_size(px(12.0)).text_color(t.muted).child(format!("{tasks} · they run while Flashboard is open or {place}"))),
            )
            .child(new)
    }

    fn task_row(&self, task: &Task, now: NaiveDateTime, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let id = task.id;
        let chosen = self.selected == Some(id);
        let last = runs_of(id, self.scheduler.runs()).first().map(|r| run_line(r, now));
        let right = if task.paused { "Paused".to_owned() } else { task.next_due().map(|n| format!("Next {}", when_title(n, now))).unwrap_or_default() };
        div()
            .id(SharedString::from(format!("sched-task-{}", id.0)))
            .flex()
            .gap(px(12.0))
            .px(px(16.0))
            .py(px(14.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .when(chosen, |r| r.bg(t.chip).border_l_w(2.0).border_color(t.ink))
            .when(!chosen, |r| r.hover(|r| r.bg(t.hover)))
            .when(task.paused, |r| r.opacity(0.55))
            .on_click(cx.listener(move |page, _, _, cx| page.select(id, cx)))
            .child(div().pt(px(2.0)).child(Icon::Clock.draw(16.0, t.muted)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(px(12.0))
                            .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).truncate().child(task.name.clone()))
                            .child(div().flex_none().text_size(px(12.0)).text_color(t.faint).child(right)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .text_size(px(13.0))
                            .text_color(t.muted)
                            .child(task.when.words())
                            .child("·")
                            .child(mono(task.folder_name().to_owned(), 12.0, t.muted))
                            .child("·")
                            .child(task.may.label()),
                    )
                    .children(last.map(|(line, tone)| div().text_size(px(13.0)).text_color(tone_color(tone, t)).when(tone == Tone::Waiting, |l| l.font_weight(FontWeight::SEMIBOLD)).child(line))),
            )
            .into_any_element()
    }

    fn list(&self, new_hint: Option<SharedString>, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        let now = self.scheduler.now();
        let tasks: Vec<Task> = self.scheduler.tasks().to_vec();
        let body = if tasks.is_empty() {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .pt(px(40.0))
                .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child("No scheduled tasks yet"))
                .child(div().text_size(px(13.0)).text_color(t.muted).max_w(px(440.0)).child(
                    "A scheduled task runs a prompt on its own, like a nightly dependency bump or a morning triage. Each run is a Chat session in its own worktree.",
                ))
        } else {
            div().flex().flex_col().gap(px(4.0)).children(tasks.iter().map(|task| self.task_row(task, now, t, cx)))
        };
        div()
            .id("sched-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(20.0))
            .px(px(28.0))
            .py(px(28.0))
            .overflow_y_scroll()
            .child(self.head(new_hint, t, cx))
            .child(body)
    }

    fn waiting_card(&self, run: &Run, now: NaiveDateTime, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let Outcome::Waiting { what } = &run.outcome else { return div() };
        let id = run.id;
        let since = run.started.map(|s| when_words(s, now)).unwrap_or_default();
        let open = run.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .p(px(16.0))
            .rounded(px(8.0))
            .border_w(1.0)
            .border_color(t.decide)
            .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).text_color(t.decide).child(format!("◆ Waiting for you since {since}")))
            .child(div().text_size(px(13.0)).text_color(t.muted).child("It wants to run:"))
            .child(div().px(px(10.0)).py(px(8.0)).rounded(px(6.0)).bg(t.chip).child(mono(what.clone(), 12.0, t.ink)))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(button("sched-allow", "Allow once", None, Look::Primary, t).on_click(cx.listener(move |page, _, _, cx| page.decide(id, true, cx))))
                    .child(button("sched-deny", "Deny", None, Look::Default, t).on_click(cx.listener(move |page, _, _, cx| page.decide(id, false, cx))))
                    .child(button("sched-open-run", "Open the run", None, Look::Text, t).on_click(cx.listener(move |page, _, _, cx| page.open_run(&open, cx)))),
            )
    }

    fn fact(label: &str, value: impl IntoElement, t: &Waffle) -> Div {
        div()
            .flex()
            .gap(px(16.0))
            .py(px(10.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .text_size(px(13.0))
            .child(div().flex_none().w(px(100.0)).text_color(t.muted).child(label.to_owned()))
            .child(div().flex_1().min_w_0().child(value))
    }

    fn run_row(&self, run: &Run, now: NaiveDateTime, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let tone = run.outcome.tone();
        let mut words = run.outcome.words();
        if run.late() {
            if let Some(started) = run.started {
                words = format!("{words}. Ran late, at {}: Flashboard was closed", when_words(started, now));
            }
        }
        let meta = [run.provider.clone(), run.took()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let open = run.clone();
        div()
            .id(SharedString::from(format!("sched-run-{}", run.id.0)))
            .flex()
            .gap(px(12.0))
            .py(px(10.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .text_size(px(13.0))
            .cursor_pointer()
            .hover(|r| r.bg(t.hover))
            .on_click(cx.listener(move |page, _, _, cx| page.open_run(&open, cx)))
            .child(div().flex_none().w(px(136.0)).text_color(t.muted).child(when_title(run.due, now)))
            .child(div().flex_none().w(px(16.0)).text_color(tone_color(tone, t)).child(tone.mark()))
            .child(div().flex_1().min_w_0().text_color(if tone == Tone::Failed { t.alert } else { t.ink }).when(tone == Tone::Failed, |w| w.font_weight(FontWeight::SEMIBOLD)).child(words))
            .child(div().flex_none().text_size(px(11.0)).text_color(t.faint).child(if meta.is_empty() { "›".to_owned() } else { format!("{meta} ›") }))
            .into_any_element()
    }

    fn detail(&self, task: &Task, one_pane: bool, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        let now = self.scheduler.now();
        let id = task.id;
        let runs: Vec<Run> = runs_of(id, self.scheduler.runs()).into_iter().cloned().collect();
        let next = match task.next_due() {
            _ if task.paused => "paused".to_owned(),
            Some(n) => format!("next {}", when_words(n, now)),
            None => "never comes round".to_owned(),
        };
        let actions = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .when(one_pane, |a| {
                a.child(outline_icon_button("sched-back", Icon::Back, t).on_click(cx.listener(|page, _, _, cx| {
                    page.detail_open = false;
                    cx.notify();
                })))
            })
            .child(button("sched-run-now", "Run now", None, Look::Outline, t).on_click(cx.listener(move |page, _, _, cx| page.run_now(id, cx))))
            .child(button("sched-pause", if task.paused { "Resume" } else { "Pause" }, Some("Space"), Look::Default, t).on_click(cx.listener(move |page, _, _, cx| page.toggle_pause(id, cx))))
            .child(button("sched-edit", "Edit", Some("E"), Look::Default, t).on_click(cx.listener(move |page, _, window, cx| page.edit(id, window, cx))))
            .child(div().flex_1())
            .child(outline_icon_button("sched-more", Icon::Dots, t).on_click(cx.listener(move |page, _, _, cx| {
                page.deleting = Some(id);
                cx.notify();
            })));
        let waiting = runs.first().filter(|r| matches!(r.outcome, Outcome::Waiting { .. })).map(|r| self.waiting_card(r, now, t, cx));
        let worktree = div().flex().flex_wrap().gap(px(4.0)).child(mono(task.folder.clone(), 12.0, t.ink).underline()).child(", a new worktree for each run");
        let runs_count = if runs.len() == 1 { "1 run".to_owned() } else { format!("{} runs", runs.len()) };
        div()
            .id("sched-detail")
            .flex()
            .flex_col()
            .gap(px(16.0))
            .when(one_pane, |d| d.flex_1())
            .when(!one_pane, |d| d.flex_none().w(px(DETAIL)).border_l_w(1.0).border_color(t.rule))
            .h_full()
            .min_w_0()
            .px(px(28.0))
            .py(px(28.0))
            .overflow_y_scroll()
            .child(div().flex().flex_col().gap(px(4.0)).child(serif(task.name.clone(), 36.0, 40.0)).child(div().text_size(px(13.0)).text_color(t.muted).child(format!("{} · {next}", task.when.words()))))
            .child(actions)
            .children(waiting)
            .child(div().p(px(14.0)).rounded(px(8.0)).bg(t.chip).text_size(px(14.0)).line_height(px(22.0)).child(task.prompt.clone()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(Self::fact("Works in", worktree, t))
                    .child(Self::fact("May", task.may.words(), t))
                    .child(Self::fact("Model", "Auto, routed per turn", t))
                    .child(Self::fact("Tells you", task.tell.words(), t))
                    .child(Self::fact("If closed", if task.catch_up { "Runs once when Flashboard opens" } else { "Skips the missed run" }, t)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().flex().justify_between().pb(px(8.0)).child(tracked("Runs", 11.0, 0.44, t.muted)).child(div().text_size(px(11.0)).text_color(t.faint).child(runs_count)))
                    .children(runs.iter().map(|run| self.run_row(run, now, t, cx)))
                    .when(runs.is_empty(), |c| c.child(div().py(px(10.0)).border_t_w(1.0).border_color(t.rule).text_size(px(13.0)).text_color(t.faint).child("No runs yet."))),
            )
    }
}

/// A task's last run as its row says it: "✓ Opened PR #61 · today 2:06 AM", or "◆ Waiting for
/// you since 9:03 AM".
fn run_line(run: &Run, now: NaiveDateTime) -> (String, Tone) {
    let tone = run.outcome.tone();
    let at = when_words(run.started.unwrap_or(run.due), now);
    let line = match &run.outcome {
        Outcome::Waiting { .. } => format!("{} Waiting for you since {at}", tone.mark()),
        Outcome::Running => format!("{} Running since {at}", tone.mark()),
        outcome => format!("{} {} · {at}", tone.mark(), outcome.words()),
    };
    (line, tone)
}

/// The colour a tone is drawn in.
pub fn tone_color(tone: Tone, t: &Waffle) -> Hsla {
    match tone {
        Tone::Running => t.ink,
        Tone::Waiting => t.decide,
        Tone::Done => t.added,
        Tone::Failed => t.alert,
        Tone::Quiet => t.faint,
    }
}

impl Render for ScheduledPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let one_pane = f32::from(waffle::viewport(window).width) < TWO_PANES;
        let new_hint = command::hint(cx, command::catalog::id::NEW_SESSION);
        let task = self.selected.and_then(|id| self.scheduler.task(id)).cloned();
        let content = match (&task, one_pane) {
            (Some(task), true) if self.detail_open => self.detail(task, true, &t, cx).into_any_element(),
            (_, true) | (None, false) => self.list(new_hint, &t, cx).into_any_element(),
            (Some(task), false) => div().flex().flex_1().min_w_0().h_full().child(self.list(new_hint, &t, cx)).child(self.detail(task, false, &t, cx)).into_any_element(),
        };
        div()
            .id("scheduled-page")
            .key_context("Scheduled")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|page, _, window, cx| window.focus(&page.focus, cx)))
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .child(content)
    }
}
