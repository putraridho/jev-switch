//! The new-task sheet ("S2 · New task" on the canvas): name, what to do, when (a preset or a
//! custom interval or cron line, with the next three times), the folder, what a run may do,
//! when it tells you, and whether a run missed while Flashboard was closed runs once when it
//! opens. Esc closes it; Mod Enter schedules.

use std::rc::Rc;

use chrono::{NaiveDateTime, Weekday};
use gpui::{div, prelude::*, AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, Window};
use waffle::button::{button, Look};
use waffle::field::area::TextArea;
use waffle::field::{FieldEvent, TextField};
use waffle::focus::{focusable, Ring};
use waffle::px;
use waffle::seg::{seg, SegLook};
use waffle::text::{key_hint, serif};
use waffle::zoom::Borders;
use waffle::{Caps, Mode, Waffle};

use crate::domain::run::when_words;
use crate::domain::task::{Draft, May, Task, TaskId, TellYou};
use crate::domain::when::{At, When};

/// The sheet's width on a wide window.
pub const WIDTH: f32 = 680.0;
/// The labels' column.
const LABEL: f32 = 112.0;
/// The presets, in the order `When::preset` numbers them.
const PRESETS: [&str; 5] = ["Hourly", "Daily", "Weekdays", "Weekly", "Custom"];
/// The days a weekly task can run on, Monday first.
const DAYS: [Weekday; 7] = [Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri, Weekday::Sat, Weekday::Sun];
/// How many next times the When row lists.
const NEXT_SHOWN: usize = 3;

/// What the sheet tells the page.
#[derive(Clone, Debug)]
pub enum SheetEvent {
    /// Esc or Cancel.
    Cancel,
    /// Schedule (or Save, editing): the draft, the task it changes, and whether to run it once
    /// now as well.
    Save {
        /// What was filled in.
        draft: Draft,
        /// The task being edited, `None` for a new one.
        editing: Option<TaskId>,
        /// "Run once now" was pressed.
        run_now: bool,
    },
}

/// The sheet.
pub struct TaskSheet {
    editing: Option<TaskId>,
    name: Entity<TextField>,
    prompt: Entity<TextArea>,
    at: Entity<TextField>,
    custom: Entity<TextField>,
    folder: Entity<TextField>,
    preset: usize,
    day: Weekday,
    may: May,
    tell: TellYou,
    catch_up: bool,
    /// What is wrong with what was filled in, after a press of Schedule.
    error: Option<String>,
    now: NaiveDateTime,
    mode: Option<Mode>,
    focus: FocusHandle,
}

impl EventEmitter<SheetEvent> for TaskSheet {}

impl Focusable for TaskSheet {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.prompt.focus_handle(cx)
    }
}

impl TaskSheet {
    /// A sheet for a new task in `folder` (the open session's), or for changing `task`, as of
    /// `now` (for the next times).
    pub fn new(task: Option<&Task>, folder: &str, now: NaiveDateTime, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| TextField::new("Named after what it does", mode, cx));
        let prompt = cx.new(|cx| TextArea::new("What each run is asked, as you'd write it in Chat", mode, cx));
        let at = cx.new(|cx| TextField::new("2:00 AM", mode, cx));
        let custom = cx.new(|cx| TextField::new("30m, 6h, 2d or five cron fields", mode, cx));
        let folder_field = cx.new(|cx| TextField::new("~/src/project", mode, cx));
        for field in [&name, &at, &custom, &folder_field] {
            cx.subscribe_in(field, window, Self::on_field).detach();
        }
        cx.subscribe_in(&prompt, window, |sheet, area, event: &FieldEvent, window, cx| match event {
            // Enter writes a new line: a prompt has paragraphs.
            FieldEvent::Submit => area.update(cx, |area, cx| area.insert("\n", window, cx)),
            FieldEvent::Escape => cx.emit(SheetEvent::Cancel),
            FieldEvent::Changed => {
                sheet.error = None;
                cx.notify();
            }
        })
        .detach();
        let when = task.map_or(When::Daily(At::new(2, 0).unwrap_or_else(|| unreachable!("2:00 is a time"))), |t| t.when.clone());
        let (at_text, day) = match &when {
            When::Daily(at) | When::Weekdays(at) => (at.words(), Weekday::Mon),
            When::Weekly { day, at } => (at.words(), *day),
            When::Hourly { minute } => (At::new(0, *minute).map(At::words).unwrap_or_default(), Weekday::Mon),
            When::Every(_) | When::Cron(_) => ("2:00 AM".to_owned(), Weekday::Mon),
        };
        let custom_text = if when.preset() == 4 { when.custom_text() } else { String::new() };
        let folder_text = task.map_or(folder, |t| t.folder.as_str()).to_owned();
        name.update(cx, |f, cx| f.set_text(task.map_or("", |t| t.name.as_str()), window, cx));
        prompt.update(cx, |f, cx| f.set_text(task.map_or("", |t| t.prompt.as_str()), window, cx));
        at.update(cx, |f, cx| f.set_text(&at_text, window, cx));
        custom.update(cx, |f, cx| f.set_text(&custom_text, window, cx));
        folder_field.update(cx, |f, cx| f.set_text(&folder_text, window, cx));
        window.focus(&if task.is_some() { prompt.focus_handle(cx) } else { name.focus_handle(cx) }, cx);
        Self {
            editing: task.map(|t| t.id),
            name,
            prompt,
            at,
            custom,
            folder: folder_field,
            preset: when.preset(),
            day,
            may: task.map_or(May::Edit, |t| t.may),
            tell: task.map_or(TellYou::default(), |t| t.tell),
            catch_up: task.is_none_or(|t| t.catch_up),
            error: None,
            now,
            mode,
            focus: cx.focus_handle(),
        }
    }

    fn on_field(&mut self, _: &Entity<TextField>, event: &FieldEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Escape => cx.emit(SheetEvent::Cancel),
            FieldEvent::Submit => self.save(false, cx),
            FieldEvent::Changed => {
                self.error = None;
                cx.notify();
            }
        }
    }

    /// The schedule as filled in, or what is wrong with it.
    fn when(&self, cx: &gpui::App) -> Result<When, String> {
        let at = || At::parse(self.at.read(cx).text()).ok_or_else(|| "Write a time like 2:00 AM or 14:30.".to_owned());
        Ok(match self.preset {
            0 => When::Hourly { minute: at()?.minute() },
            1 => When::Daily(at()?),
            2 => When::Weekdays(at()?),
            3 => When::Weekly { day: self.day, at: at()? },
            _ => When::parse_custom(self.custom.read(cx).text()).map_err(|e| e.0)?,
        })
    }

    fn save(&mut self, run_now: bool, cx: &mut Context<Self>) {
        let when = match self.when(cx) {
            Ok(when) => when,
            Err(words) => {
                self.error = Some(words);
                cx.notify();
                return;
            }
        };
        let draft = Draft {
            name: self.name.read(cx).text().to_owned(),
            prompt: self.prompt.read(cx).text().to_owned(),
            when,
            folder: self.folder.read(cx).text().to_owned(),
            may: self.may,
            tell: self.tell,
            catch_up: self.catch_up,
        };
        // The page checks the rest (an empty prompt or folder) and answers with `refuse`.
        cx.emit(SheetEvent::Save { draft, editing: self.editing, run_now });
    }

    /// The page could not take the draft: say why under the fields.
    pub fn refuse(&mut self, words: &str, cx: &mut Context<Self>) {
        self.error = Some(words.to_owned());
        cx.notify();
    }

    /// The next times, or what is wrong with the schedule, under the When row.
    fn next_line(&self, cx: &gpui::App) -> (String, bool) {
        match self.when(cx) {
            Ok(when) => {
                let times: Vec<String> = when.upcoming(self.now, NEXT_SHOWN).into_iter().map(|t| when_words(t, self.now)).collect();
                if times.is_empty() {
                    ("This schedule never comes round.".to_owned(), true)
                } else {
                    (format!("{}. Next: {}", when.words(), times.join(", ")), false)
                }
            }
            Err(words) => (words, true),
        }
    }

    fn field_box(field: impl IntoElement, focused: bool, t: &Waffle) -> Div {
        div()
            .flex()
            .items_center()
            .h(px(36.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .border_w(1.0)
            .border_color(if focused { t.ink } else { t.rule })
            .text_size(px(14.0))
            .child(field)
    }

    fn row(label: &str, content: impl IntoElement) -> Div {
        div()
            .flex()
            .gap(px(16.0))
            .child(div().flex_none().w(px(LABEL)).pt(px(8.0)).text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(label.to_owned()))
            .child(div().flex().flex_col().flex_1().min_w_0().gap(px(8.0)).child(content))
    }

    fn caption(words: impl Into<gpui::SharedString>, color: gpui::Hsla) -> Div {
        div().text_size(px(12.0)).line_height(px(18.0)).text_color(color).child(words.into())
    }

    fn choose(cx: &mut Context<Self>, set: impl Fn(&mut Self, usize) + 'static) -> waffle::seg::Choose {
        let me = cx.entity().downgrade();
        let set = Rc::new(set);
        Rc::new(move |index, _, cx| {
            let set = Rc::clone(&set);
            let _ = me.update(cx, |sheet, cx| {
                set(sheet, index);
                sheet.error = None;
                cx.notify();
            });
        })
    }

    fn when_row(&self, t: &Waffle, window: &Window, cx: &mut Context<Self>) -> Div {
        let presets = seg("sched-when", &PRESETS, self.preset, SegLook::default(), Self::choose(cx, |s, i| s.preset = i), t);
        let mut column = div().flex().flex_col().gap(px(8.0)).child(presets);
        let at_box = |sheet: &Self, cx: &mut Context<Self>| {
            let focused = sheet.at.focus_handle(cx).is_focused(window);
            Self::field_box(sheet.at.clone(), focused, t).w(px(104.0))
        };
        column = match self.preset {
            0..=2 => column.child(div().flex().items_center().gap(px(8.0)).child(Self::caption("at", t.muted)).child(at_box(self, cx)).child(Self::caption("your time", t.faint))),
            3 => {
                let days: Vec<&str> = DAYS.iter().map(|d| &crate::domain::when::day_name(*d)[..3]).collect();
                let chosen = DAYS.iter().position(|d| *d == self.day).unwrap_or(0);
                column
                    .child(seg("sched-day", &days, chosen, SegLook::default(), Self::choose(cx, |s, i| s.day = DAYS[i]), t))
                    .child(div().flex().items_center().gap(px(8.0)).child(Self::caption("at", t.muted)).child(at_box(self, cx)).child(Self::caption("your time", t.faint)))
            }
            _ => {
                let focused = self.custom.focus_handle(cx).is_focused(window);
                column.child(Self::field_box(self.custom.clone(), focused, t).font_family(waffle::theme::face::MONO))
            }
        };
        let (line, wrong) = self.next_line(cx);
        column.child(Self::caption(line, if wrong { t.alert } else { t.faint }))
    }

    fn tick(&self, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.catch_up;
        let mark = div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(16.0))
            .rounded(px(4.0))
            .border_w(1.0)
            .border_color(if on { t.ink } else { t.faint })
            .when(on, |m| m.bg(t.ink).text_color(t.paper).text_size(px(11.0)).child("✓"));
        focusable(div().id("sched-catch-up"), Ring::on_paper(t))
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(4.0))
            .cursor_pointer()
            .text_size(px(14.0))
            .child(mark)
            .child("If Flashboard was closed, run once when it opens")
            .on_click(cx.listener(|sheet, _, _, cx| {
                sheet.catch_up = !sheet.catch_up;
                cx.notify();
            }))
    }

    /// The sheet's card, as the page lays it over the window.
    fn card(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = Waffle::for_window(self.mode, window);
        for field in [&self.name, &self.at, &self.custom, &self.folder] {
            field.update(cx, |f, _| f.set_mode(Some(t.mode)));
        }
        self.prompt.update(cx, |f, _| f.set_mode(Some(t.mode)));
        let focused = |handle: FocusHandle| handle.is_focused(window);
        let name = Self::field_box(self.name.clone(), focused(self.name.focus_handle(cx)), &t);
        let prompt = div()
            .min_h(px(88.0))
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(6.0))
            .border_w(1.0)
            .border_color(if focused(self.prompt.focus_handle(cx)) { t.ink } else { t.rule })
            .text_size(px(14.0))
            .line_height(px(22.0))
            .child(self.prompt.clone());
        let folder = Self::field_box(self.folder.clone(), focused(self.folder.focus_handle(cx)), &t).font_family(waffle::theme::face::MONO);
        let may_labels: Vec<&str> = May::ALL.iter().map(|m| m.label()).collect();
        let may_at = May::ALL.iter().position(|m| *m == self.may).unwrap_or(0);
        let tell_labels: Vec<&str> = TellYou::ALL.iter().map(|m| m.label()).collect();
        let tell_at = TellYou::ALL.iter().position(|m| *m == self.tell).unwrap_or(0);
        let mod_enter = if cfg!(target_os = "macos") { "⌘↵" } else { "Ctrl ↵" };
        let title = if self.editing.is_some() { "Edit scheduled task" } else { "New scheduled task" };
        let save = if self.editing.is_some() { "Save" } else { "Schedule" };
        div()
            .id("sched-sheet")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|sheet, event: &KeyDownEvent, _, cx| {
                let keys = &event.keystroke;
                if keys.key == "enter" && keys.modifiers.secondary(cx) {
                    sheet.save(false, cx);
                    cx.stop_propagation();
                } else if keys.key == "escape" {
                    cx.emit(SheetEvent::Cancel);
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .w(px(WIDTH))
            .max_w_full()
            .p(px(24.0))
            .rounded(px(10.0))
            .bg(t.paper)
            .text_color(t.ink)
            .border_w(1.0)
            .border_color(t.rule)
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().flex().items_start().justify_between().child(serif(title, 32.0, 36.0)).child(key_hint("Esc", Caps::on(&t)).pt(px(8.0))))
            .child(Self::row("Name", name))
            .child(Self::row("What to do", prompt))
            .child(Self::row("When", self.when_row(&t, window, cx)))
            .child(Self::row(
                "Works in",
                div().flex().flex_col().gap(px(8.0)).child(folder).child(Self::caption(
                    "Each run starts from the folder's branch in its own worktree, so your folder and other sessions are untouched.",
                    t.muted,
                )),
            ))
            .child(Self::row(
                "May",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(seg("sched-may", &may_labels, may_at, SegLook::default(), Self::choose(cx, |s, i| s.may = May::ALL[i]), &t))
                    .child(Self::caption("Nobody is watching. In Edit, a command that asks waits until you answer; in Auto, it runs.", t.muted)),
            ))
            .child(Self::row("Tells you", seg("sched-tell", &tell_labels, tell_at, SegLook::default(), Self::choose(cx, |s, i| s.tell = TellYou::ALL[i]), &t)))
            .children(self.error.clone().map(|words| Self::caption(words, t.alert)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .pt(px(16.0))
                    .border_t_w(1.0)
                    .border_color(t.rule)
                    .child(self.tick(&t, cx))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(button("sched-run-once", "Run once now", None, Look::Default, &t).on_click(cx.listener(|sheet, _, _, cx| sheet.save(true, cx))))
                            .child(button("sched-save", save, Some(mod_enter), Look::Primary, &t).on_click(cx.listener(|sheet, _, _, cx| sheet.save(false, cx)))),
                    ),
            )
            .into_any_element()
    }
}

impl Render for TaskSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let card = self.card(window, cx);
        let place = div().size_full().flex().items_center().justify_center().p(px(16.0)).child(card);
        let me = cx.entity().downgrade();
        waffle::dialog::scrim_layer(
            "sched-sheet",
            place,
            Some(Box::new(move |_, cx| {
                let _ = me.update(cx, |_, cx| cx.emit(SheetEvent::Cancel));
            })),
            &t,
        )
    }
}
