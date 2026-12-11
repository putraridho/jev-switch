//! The terminal panel: tabs over a grid of the shell's output, docked under the conversation
//! (320 px, resizable) or, at medium and compact widths, a sheet over it. Output is read on a
//! thread of its own and the panel repaints at most once a frame; the grid is mono 12/20 in
//! the palette's tones.

use std::cell::Cell as StdCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    canvas, div, prelude::*, AnyElement, App, Bounds, ClipboardItem, Context, CursorStyle, Div, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, SharedString, StyledText, TextRun, Window,
};
use waffle::fluid::Class;
use waffle::keytext::{hint, is_mac};
use waffle::text::tracked;
use waffle::theme::face;
use waffle::zoom::Borders;
use waffle::{px, Mode, Waffle};

use super::keys::{AddToMessage, Copy, NewTab, NextTab, Paste, PreviousTab, CONTEXT};
use crate::application::ports::{Process, Spawn, SpawnError, Spawner};
use crate::domain::input::{self, Mods};
use crate::domain::screen::{Cell, Row, Selection, Snapshot};
use crate::domain::tabs::{Life, Tab, TabId, Tabs};
use crate::domain::tone::Tone;
use crate::domain::words;
use crate::infrastructure::pty::{login_shell, tab_name};

/// The panel's default height.
pub const HEIGHT: f32 = 320.0;
/// How short and how tall the person can drag it.
const LIMITS: (f32, f32) = (140.0, 720.0);
/// The header's height, the body's padding and a grid row.
const HEADER: f32 = 38.0;
const PAD: (f32, f32) = (16.0, 10.0);
const ROW: f32 = 20.0;
/// A burst of output repaints once in this long.
const FRAME: Duration = Duration::from_millis(16);

/// What the panel asks of the app.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DockEvent {
    /// Hide the panel and give the page the keyboard back.
    Hide,
    /// Put this text (selected output) into the message box.
    AddToMessage(String),
}

/// How the panel sits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Presentation {
    /// Docked under the conversation.
    Dock,
    /// A full-height sheet over it (medium and compact widths).
    Sheet,
}

/// One tab's process, or why it has none.
struct Slot {
    process: Result<Arc<dyn Process>, SpawnError>,
    /// The line the tab's process was started with (what Enter runs again).
    command: String,
    shot: Arc<Snapshot>,
    /// When it ended, as the panel says it.
    ended_at: Option<String>,
}

/// The measures of the grid as last painted.
#[derive(Clone, Copy, Default)]
struct Measure {
    bounds: Bounds<Pixels>,
}

/// The terminal panel of one session.
pub struct Dock {
    spawner: Arc<dyn Spawner>,
    folder: std::path::PathBuf,
    /// Where to open instead when the folder is gone.
    fallback: Option<std::path::PathBuf>,
    shown: String,
    branch: Option<String>,
    mode: Option<Mode>,
    tabs: Tabs,
    slots: HashMap<TabId, Slot>,
    height: f32,
    focus: FocusHandle,
    selection: Option<Selection>,
    pressed: bool,
    /// The grid's rows and columns the processes were last told.
    grid: (u16, u16),
    measure: Rc<StdCell<Measure>>,
    cell_width: Option<f32>,
    drag: Option<(f32, f32)>,
    wake: tokio::sync::mpsc::UnboundedSender<()>,
    presentation: Option<Presentation>,
}

impl EventEmitter<DockEvent> for Dock {}

impl Focusable for Dock {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Dock {
    /// A panel for the session working in `folder` on `branch`; the first tab opens with
    /// [`Dock::open_tab`]. `fallback` is where "Open a terminal in …" goes when the folder is gone.
    pub fn new(spawner: Arc<dyn Spawner>, folder: std::path::PathBuf, shown: String, branch: Option<String>, fallback: Option<std::path::PathBuf>, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        let (wake, mut woke) = tokio::sync::mpsc::unbounded_channel::<()>();
        cx.spawn(async move |this, cx| {
            while woke.recv().await.is_some() {
                // One repaint for a burst of output: the rest of the burst is dropped.
                while woke.try_recv().is_ok() {}
                if this.update(cx, |dock, cx| dock.woke(cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(FRAME).await;
            }
        })
        .detach();
        Self {
            spawner,
            folder,
            fallback,
            shown,
            branch,
            mode,
            tabs: Tabs::default(),
            slots: HashMap::new(),
            height: HEIGHT,
            focus: cx.focus_handle(),
            selection: None,
            pressed: false,
            grid: (14, 120),
            measure: Rc::new(StdCell::new(Measure::default())),
            cell_width: None,
            drag: None,
            wake,
            presentation: None,
        }
    }

    /// Whether any tab is open.
    pub fn has_tabs(&self) -> bool {
        !self.tabs.is_empty()
    }

    /// The folder this panel's shells open in.
    pub fn folder(&self) -> &std::path::Path {
        &self.folder
    }

    /// Opens a new tab running the login shell and shows it.
    pub fn open_tab(&mut self, cx: &mut Context<Self>) {
        let (program, args) = login_shell();
        let command = tab_name(&program);
        let folder = self.folder.clone();
        self.start(Spawn { program, args, folder, rows: self.grid.0, cols: self.grid.1 }, command, cx);
    }

    /// Opens a tab running `program` with `args` (a command the person or Claude started),
    /// called by its command line.
    pub fn open_command(&mut self, program: &str, args: &[&str], started_by: Option<&str>, cx: &mut Context<Self>) {
        let name = std::iter::once(program).chain(args.iter().copied()).collect::<Vec<_>>().join(" ");
        let spec = Spawn { program: program.to_owned(), args: args.iter().map(|a| (*a).to_owned()).collect(), folder: self.folder.clone(), rows: self.grid.0, cols: self.grid.1 };
        self.start(spec, name, cx);
        if let Some(tab) = self.tabs.current().map(|tab| tab.id) {
            if let Some(tab) = self.tabs.get_mut(tab) {
                tab.started_by = started_by.map(str::to_owned);
            }
        }
    }

    /// Marks tab `nth` as one whose last command failed (a design frame's ✗).
    pub fn mark_failed(&mut self, nth: usize, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.all().get(nth).map(|tab| tab.id) {
            if let Some(tab) = self.tabs.get_mut(id) {
                tab.failed = true;
            }
        }
        cx.notify();
    }

    /// Shows tab `nth`.
    pub fn show_tab(&mut self, nth: usize, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.all().get(nth).map(|tab| tab.id) {
            self.tabs.show(id);
            cx.notify();
        }
    }

    /// Starts `spec` in a new tab called `name`.
    fn start(&mut self, spec: Spawn, name: String, cx: &mut Context<Self>) {
        let id = self.tabs.open(name.clone());
        self.spawn_into(id, &spec, name, cx);
        self.selection = None;
        cx.notify();
    }

    fn spawn_into(&mut self, id: TabId, spec: &Spawn, command: String, _: &mut Context<Self>) {
        let wake = self.wake.clone();
        let process = self.spawner.spawn(spec, Arc::new(move || {
            let _ = wake.send(());
        }));
        let shot = process.as_ref().map(|p| p.snapshot()).unwrap_or_default();
        if let Err(error) = &process {
            if let Some(tab) = self.tabs.get_mut(id) {
                tab.end(1);
                let _ = error;
            }
        }
        self.slots.insert(id, Slot { process, command, shot, ended_at: None });
    }

    /// The tab on show's process, when it runs.
    fn current(&self) -> Option<(&Tab, &Slot)> {
        let tab = self.tabs.current()?;
        Some((tab, self.slots.get(&tab.id)?))
    }

    /// Output came in or a process ended: read what changed, once.
    fn woke(&mut self, cx: &mut Context<Self>) {
        for tab in self.tabs.all().to_vec() {
            let Some(slot) = self.slots.get_mut(&tab.id) else { continue };
            let Ok(process) = &slot.process else { continue };
            slot.shot = process.snapshot();
            if tab.life == Life::Running {
                if let Some(code) = process.exit() {
                    slot.ended_at = Some(chrono::Local::now().format("%-I:%M %p").to_string());
                    if let Some(tab) = self.tabs.get_mut(tab.id) {
                        tab.end(code);
                    }
                }
            }
        }
        cx.notify();
    }

    /// The grid is `rows` by `cols`: every process is told.
    fn fit(&mut self, rows: u16, cols: u16, cx: &mut Context<Self>) {
        if self.grid == (rows, cols) || rows == 0 || cols == 0 {
            return;
        }
        self.grid = (rows, cols);
        for slot in self.slots.values() {
            if let Ok(process) = &slot.process {
                process.resize(rows, cols);
            }
        }
        cx.notify();
    }

    fn write(&self, bytes: &[u8]) {
        if let Some((_, Slot { process: Ok(process), .. })) = self.current() {
            process.write(bytes);
        }
    }

    /// Closes a tab: its shell ends with it.
    pub fn close_tab(&mut self, id: TabId, cx: &mut Context<Self>) {
        self.tabs.close(id);
        self.slots.remove(&id);
        self.selection = None;
        if self.tabs.is_empty() {
            cx.emit(DockEvent::Hide);
        }
        cx.notify();
    }

    /// Runs the tab's command again after it ended.
    fn restart(&mut self, cx: &mut Context<Self>) {
        let Some((tab, slot)) = self.current() else { return };
        let (id, command) = (tab.id, slot.command.clone());
        let (program, args) = login_shell();
        let spec = Spawn { program, args, folder: self.folder.clone(), rows: self.grid.0, cols: self.grid.1 };
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.life = Life::Running;
            tab.failed = false;
        }
        self.spawn_into(id, &spec, command, cx);
        cx.notify();
    }

    /// The selected output as text.
    fn selected_text(&self) -> Option<String> {
        let selection = self.selection.filter(|s| !s.is_empty())?;
        let (_, Slot { process: Ok(process), .. }) = self.current()? else { return None };
        let (from, to) = selection.ordered();
        let text = process.text(from, to);
        (!text.trim().is_empty()).then_some(text)
    }

    /// Selects `rows` of the grid, as a design frame shows it.
    pub fn select_rows(&mut self, first: u16, last: u16, cx: &mut Context<Self>) {
        let cols = self.grid.1;
        self.selection = Some(Selection { from: Cell { row: first, col: 0 }, to: Cell { row: last, col: cols.saturating_sub(1) } });
        cx.notify();
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else { return };
        let bracketed = matches!(self.current(), Some((_, Slot { process: Ok(p), .. })) if p.bracketed_paste());
        self.write(&input::paste(&text, bracketed));
    }

    fn add_to_message(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            self.selection = None;
            cx.emit(DockEvent::AddToMessage(text));
            cx.notify();
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let mods = Mods { control: keystroke.modifiers.control, alt: keystroke.modifiers.alt, shift: keystroke.modifiers.shift, platform: keystroke.modifiers.platform };
        // The chords the panel keeps run their action (bound in the catalog); the rest is the shell's.
        if input::keeps(&keystroke.key, mods, is_mac(cx)).is_some() {
            return;
        }
        let ended = matches!(self.current(), Some((tab, _)) if matches!(tab.life, Life::Ended(_)));
        if ended && keystroke.key == "enter" {
            self.restart(cx);
            cx.stop_propagation();
            return;
        }
        let app_cursor = matches!(self.current(), Some((_, Slot { process: Ok(p), .. })) if p.app_cursor());
        if let Some(bytes) = input::encode(&keystroke.key, keystroke.key_char.as_deref(), mods, app_cursor) {
            self.write(&bytes);
            self.selection = None;
            cx.stop_propagation();
        }
    }

    // ---- drawing ----

    fn tone(t: &Waffle, tone: Tone) -> Hsla {
        match tone {
            Tone::Ink => t.ink,
            Tone::Muted => t.muted,
            Tone::Added => t.added,
            Tone::Alert => t.alert,
        }
    }

    /// One row of the grid: its runs in their tones, the selected rows on the selection fill.
    fn row(&self, index: usize, row: &Row, cursor_col: Option<u16>, t: &Waffle, width: f32) -> Div {
        let selected = self.selection.is_some_and(|s| s.touches(index as u16));
        let line = div().relative().flex_none().h(px(ROW)).mx(px(-4.0)).px(px(4.0)).whitespace_nowrap().text_color(t.ink).when(selected, |l| l.bg(t.selected));
        let text: String = row.text();
        let body: AnyElement = if text.is_empty() {
            div().child(" ").into_any_element()
        } else {
            let runs: Vec<TextRun> = row
                .runs
                .iter()
                .map(|run| {
                    let mut font = gpui::font(face::MONO);
                    if run.bold {
                        font.weight = FontWeight::SEMIBOLD;
                    }
                    TextRun { len: run.text.len(), font, color: if run.inverse { t.paper } else { Self::tone(t, run.tone) }, background_color: run.inverse.then(|| Self::tone(t, run.tone)), underline: None, strikethrough: None }
                })
                .collect();
            StyledText::new(SharedString::from(text)).with_runs(runs).into_any_element()
        };
        line.child(body).children(cursor_col.map(|col| div().absolute().top(px(2.5)).left(px(4.0 + f32::from(col) * width)).w(px(width.max(7.0))).h(px(15.0)).bg(t.ink)))
    }

    fn tab_view(&self, tab: &Tab, shown: bool, narrow: bool, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let id = tab.id;
        let mark = if tab.failed {
            div().flex_none().font_family(face::MARKS).text_size(px(10.0)).font_weight(FontWeight::BOLD).text_color(t.alert).child("✗")
        } else {
            div().flex_none().size(px(7.0)).rounded_full().bg(t.ink)
        };
        div()
            .id(("terminal-tab", id.0 as usize))
            .group("terminal-tab")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(7.0))
            .h(px(28.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .text_size(px(13.0))
            .whitespace_nowrap()
            .cursor_pointer()
            .when(shown, |tab| tab.bg(t.chip).border_b_w(2.0).border_color(t.ink))
            .child(mark)
            .child(div().font_family(face::MONO).text_size(px(12.0)).child(SharedString::from(tab.name.clone())))
            .children(tab.started_by.clone().map(|who| div().text_size(px(11.0)).text_color(t.faint).child(SharedString::from(who))))
            .when(shown && !narrow, |tab| {
                tab.child(div().id(("terminal-close", id.0 as usize)).text_size(px(14.0)).text_color(t.faint).hover(|s| s.text_color(t.ink)).child("×").on_click(cx.listener(move |dock, _, _, cx| {
                    cx.stop_propagation();
                    dock.close_tab(id, cx);
                })))
            })
            .on_click(cx.listener(move |dock, _, _, cx| {
                dock.tabs.show(id);
                dock.selection = None;
                cx.notify();
            }))
    }

    fn header(&self, narrow: bool, focused: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let tabs = self.tabs.all();
        let at = self.tabs.position();
        let shown: Vec<(usize, &Tab)> = if narrow { tabs.get(at).map(|tab| (at, tab)).into_iter().collect() } else { tabs.iter().enumerate().collect() };
        let plus = div()
            .id("terminal-new")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .text_size(px(18.0))
            .font_weight(FontWeight::LIGHT)
            .text_color(t.muted)
            .cursor_pointer()
            .child("+")
            .on_click(cx.listener(|dock, _, _, cx| dock.open_tab(cx)));
        let hide = div()
            .id("terminal-hide")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .text_color(t.muted)
            .whitespace_nowrap()
            .cursor_pointer()
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DockEvent::Hide)));
        let hide = if narrow {
            hide.text_size(px(18.0)).child("×")
        } else {
            hide.child(words::HIDE).child(div().font_family(face::MONO).text_size(px(11.0)).text_color(t.faint).child(SharedString::from(hint(&["Ctrl", "`"], cx))))
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.0))
            .h(px(HEADER))
            .pl(px(PAD.0))
            .pr(px(12.0))
            .border_b_w(1.0)
            .border_color(t.rule)
            .children((!narrow).then(|| tracked(words::TITLE, 11.0, 0.6, t.faint).mr(px(8.0))))
            .children(shown.into_iter().map(|(i, tab)| self.tab_view(tab, i == at, narrow, t, cx).into_any_element()))
            .children((narrow && tabs.len() > 1).then(|| div().text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().child(SharedString::from(words::more_tabs(tabs.len() - 1)))))
            .child(plus)
            .child(div().flex_1())
            .children(focused.then(|| div().mr(px(16.0)).text_size(px(12.0)).text_color(t.faint).whitespace_nowrap().child(words::ESC_GOES_TO_SHELL)))
            .child(hide)
    }

    /// The grid under the header: the folder line, the rows, the ended line, the floating actions.
    fn body(&mut self, focused: bool, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let width = *self.cell_width.get_or_insert_with(|| {
            let font = window.text_system().resolve_font(&gpui::font(face::MONO));
            window.text_system().advance(font, px(12.0), 'm').map_or(7.2, |size| waffle::zoom::unzoomed(f32::from(size.width)))
        });
        let measure = Rc::clone(&self.measure);
        let this = cx.entity().downgrade();
        // The grid's size is read as it is painted; a new size is told to the shells.
        let probe = canvas(
            |bounds, _, _| bounds,
            move |bounds, _, _, cx| {
                measure.set(Measure { bounds });
                let cols = ((waffle::zoom::unzoomed(f32::from(bounds.size.width)) - 2.0 * PAD.0) / width).floor();
                let rows = ((waffle::zoom::unzoomed(f32::from(bounds.size.height)) - 2.0 * PAD.1 - ROW) / ROW).floor();
                if cols >= 10.0 && rows >= 1.0 {
                    let _ = this.update(cx, |dock, cx| dock.fit(rows as u16, cols as u16, cx));
                }
            },
        )
        .absolute()
        .size_full();
        let mut body = div()
            .id("terminal-body")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .px(px(PAD.0))
            .py(px(PAD.1))
            .font_family(face::MONO)
            .text_size(px(12.0))
            .line_height(px(ROW))
            .rounded(px(2.0))
            .cursor(CursorStyle::IBeam)
            .child(probe)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_move(cx.listener(Self::drag_select))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release));
        let Some((tab, slot)) = self.current() else { return body };
        let (folder, branch) = words::opened_in(&self.shown, self.branch.as_deref());
        body = body.child(
            div().flex_none().h(px(ROW)).whitespace_nowrap().text_color(t.faint).child(SharedString::from(folder)).children(branch.map(|on| div().ml(px(8.0)).text_color(t.muted).child(SharedString::from(on)))).flex().flex_row(),
        );
        match &slot.process {
            Err(SpawnError::FolderGone(gone)) => {
                let shown = self.shown_of(gone);
                let (before, after) = words::folder_gone(&shown, self.fallback.as_ref().map_or("the project folder", |_| "the project folder"));
                let card = div()
                    .relative()
                    .overflow_hidden()
                    .rounded(px(6.0))
                    .mt(px(8.0))
                    .font_family(face::SANS)
                    .text_size(px(13.0))
                    .line_height(px(19.5))
                    .child(waffle::hatch::hatch(t.rule).absolute().inset_0())
                    .child(div().relative().py(px(14.0)).px(px(12.0)).text_color(t.muted).child(before).child(div().id("terminal-fallback").text_color(t.ink).underline().cursor_pointer().child(SharedString::from(after)).on_click(cx.listener(|dock, _, _, cx| dock.open_in_fallback(cx)))));
                return body.child(card);
            }
            Err(SpawnError::Failed(why)) => return body.child(div().text_color(t.alert).child(SharedString::from(why.clone()))),
            Ok(_) => {}
        }
        let cursor = (focused && matches!(tab.life, Life::Running)).then_some(slot.shot.cursor).flatten();
        let used = slot.shot.used_rows().max(cursor.map_or(0, |(r, _)| usize::from(r) + 1));
        let rows = self.grid.0 as usize;
        // Output past the grid's height scrolls: the last rows show.
        let start = used.saturating_sub(rows);
        for (i, row) in slot.shot.rows.iter().enumerate().skip(start).take(used - start) {
            let cursor_col = cursor.filter(|(r, _)| usize::from(*r) == i).map(|(_, c)| c);
            body = body.child(self.row(i, row, cursor_col, t, width));
        }
        if let Life::Ended(code) = tab.life {
            let at = slot.ended_at.clone().unwrap_or_default();
            body = body.child(
                div()
                    .flex()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_color(t.muted)
                    .child(SharedString::from(words::ended(code, &at)))
                    .child(div().mx(px(8.0)).child("·"))
                    .child(div().text_color(t.ink).child("Enter"))
                    .child(div().ml(px(8.0)).child(SharedString::from(words::restart(&slot.command)))),
            );
        }
        if let Some(selection) = self.selection.filter(|s| !s.is_empty()) {
            let (first, _) = selection.ordered();
            let top = (f32::from(first.row.saturating_sub(start as u16)) + 1.0) * ROW + PAD.1 - 2.0;
            body = body.child(self.actions(top, t, cx));
        }
        body.child(div().absolute().inset_0().rounded(px(2.0)).when(focused, |ring| ring.border_2().border_color(t.ink)))
    }

    fn shown_of(&self, gone: &std::path::Path) -> String {
        let text = gone.to_string_lossy();
        match std::env::var("HOME") {
            Ok(home) if !home.is_empty() && text.starts_with(&home) => format!("~{}", &text[home.len()..]),
            _ => text.into_owned(),
        }
    }

    fn open_in_fallback(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = self.fallback.take() {
            self.folder = folder;
            if let Some(id) = self.tabs.current().map(|tab| tab.id) {
                self.close_tab(id, cx);
            }
            self.open_tab(cx);
        }
    }

    /// "Add to message ⌘⇧L | Copy ⌘C", beside the selection.
    fn actions(&self, top: f32, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let key = |keys: &[&str], cx: &App| div().font_family(face::MONO).text_size(px(11.0)).text_color(t.faint).child(SharedString::from(hint(keys, cx)));
        let copy_keys: &[&str] = if is_mac(cx) { &["Mod", "C"] } else { &["Ctrl", "Shift", "C"] };
        div()
            .absolute()
            .top(px(top))
            .right(px(PAD.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(28.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .border_w(1.0)
            .border_color(t.rule)
            .bg(t.paper)
            .font_family(face::SANS)
            .text_size(px(12.0))
            .text_color(t.ink)
            .child(div().id("terminal-add").flex().items_center().gap(px(8.0)).cursor_pointer().child(words::ADD_TO_MESSAGE).child(key(&["Mod", "Shift", "L"], cx)).on_click(cx.listener(|dock, _, _, cx| dock.add_to_message(cx))))
            .child(div().text_color(t.rule).child("|"))
            .child(div().id("terminal-copy").flex().items_center().gap(px(8.0)).cursor_pointer().child(words::COPY).child(key(copy_keys, cx)).on_click(cx.listener(|dock, _, _, cx| dock.copy(cx))))
    }

    // ---- the pointer ----

    fn cell_at(&self, position: gpui::Point<Pixels>) -> Cell {
        let bounds = self.measure.get().bounds;
        let width = self.cell_width.unwrap_or(7.2);
        let x = waffle::zoom::unzoomed(f32::from(position.x - bounds.origin.x)) - PAD.0;
        let y = waffle::zoom::unzoomed(f32::from(position.y - bounds.origin.y)) - PAD.1 - ROW;
        let (rows, cols) = self.grid;
        let used = self.current().map_or(0, |(_, slot)| slot.shot.used_rows());
        let start = used.saturating_sub(usize::from(rows)) as u16;
        Cell { row: start + (y / ROW).floor().clamp(0.0, f32::from(rows) - 1.0) as u16, col: (x / width).floor().clamp(0.0, f32::from(cols) - 1.0) as u16 }
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let cell = self.cell_at(event.position);
        self.selection = Some(Selection { from: cell, to: cell });
        self.pressed = true;
        cx.notify();
    }

    fn drag_select(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.pressed {
            return;
        }
        let cell = self.cell_at(event.position);
        if let Some(selection) = &mut self.selection {
            if selection.to != cell {
                selection.to = cell;
                cx.notify();
            }
        }
    }

    fn release(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pressed = false;
        cx.notify();
    }

    /// While the grip is held, follows the pointer over the whole window.
    fn follow(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.drag?;
        let this = cx.entity().downgrade();
        Some(
            canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    window.set_window_cursor_style(CursorStyle::ResizeUpDown);
                    let moving = this.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase.bubble() {
                            let y = waffle::zoom::unzoomed(f32::from(event.position.y));
                            let _ = moving.update(cx, |dock, cx| dock.dragged(y, cx));
                        }
                    });
                    let ending = this.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase.bubble() && event.button == MouseButton::Left {
                            let _ = ending.update(cx, |dock, cx| {
                                dock.drag = None;
                                cx.notify();
                            });
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        )
    }

    fn dragged(&mut self, y: f32, cx: &mut Context<Self>) {
        if let Some((from, height)) = self.drag {
            self.height = (height + (from - y)).clamp(LIMITS.0, LIMITS.1);
            cx.notify();
        }
    }

    /// The panel's height, as dragged.
    pub fn height(&self) -> f32 {
        self.height
    }
}

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let narrow = Class::of(f32::from(waffle::viewport(window).width)) < Class::Wide;
        self.presentation = Some(if narrow { Presentation::Sheet } else { Presentation::Dock });
        let focused = self.focus.contains_focused(window, cx);
        let header = self.header(narrow, focused, &t, cx);
        let body = self.body(focused, &t, window, cx);
        let follow = self.follow(cx);
        let grip = div()
            .id("terminal-grip")
            .absolute()
            .top(px(-6.0))
            .left_0()
            .right_0()
            .h(px(12.0))
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeUpDown)
            .when(!narrow, |grip| grip.on_mouse_down(MouseButton::Left, cx.listener(|dock, event: &MouseDownEvent, _, cx| {
                dock.drag = Some((waffle::zoom::unzoomed(f32::from(event.position.y)), dock.height));
                cx.notify();
            })))
            .child(div().mt(px(3.0)).w(px(32.0)).h(px(4.0)).rounded(px(2.0)).bg(t.rule));
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_action(cx.listener(|dock, _: &Copy, _, cx| dock.copy(cx)))
            .on_action(cx.listener(|dock, _: &Paste, _, cx| dock.paste(cx)))
            .on_action(cx.listener(|dock, _: &AddToMessage, _, cx| dock.add_to_message(cx)))
            .on_action(cx.listener(|dock, _: &NewTab, _, cx| dock.open_tab(cx)))
            .on_action(cx.listener(|dock, _: &PreviousTab, _, cx| {
                dock.tabs.step(false);
                cx.notify();
            }))
            .on_action(cx.listener(|dock, _: &NextTab, _, cx| {
                dock.tabs.step(true);
                cx.notify();
            }))
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .when(narrow, |panel| panel.size_full())
            .when(!narrow, |panel| panel.h(px(self.height)).border_t_w(1.0).border_color(t.rule))
            .bg(t.paper)
            .text_color(t.ink)
            .child(grip)
            .children(follow)
            .child(header)
            .child(body)
    }
}
