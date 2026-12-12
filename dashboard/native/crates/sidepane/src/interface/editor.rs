//! The editor half of Files: tabs of open files, a gutter that marks Claude's lines (added bar)
//! and your unsaved lines (ink bar), the text, and a footer. Selecting lines offers "Add lines
//! … to the message". While a turn writes a file its tab is read-only and hatched; when Claude
//! wrote a file you had unsaved edits in, a banner offers the merge. Lines never wrap, so the
//! gutter and the text keep step; long lines scroll sideways.

use std::collections::BTreeSet;
use std::sync::Arc;

use gpui::{div, prelude::*, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, ScrollHandle, SharedString, Window};
use waffle::button::{button, Look};
use waffle::field::area::{Height, TextArea};
use waffle::field::FieldEvent;
use waffle::theme::face;
use waffle::{px, Borders, Mode, Waffle};

use super::keys::{AddLines, CloseTab, Save};
use super::parts::{added_bar, dot, key};
use crate::application::ports::{Files, FolderError, Loaded};
use crate::domain::buffer::{line_col, lines_of, lines_ref, Buffer, Lock, Mark, Resolve, Wrote};
use crate::domain::kind::{classify, is_program, FileKind};
use crate::domain::tree::name_of;
use crate::domain::words;

/// A row of text.
const ROW: f32 = 20.0;
/// The text's padding above the first row.
const TOP: f32 = 8.0;
/// Wide enough that no line wraps (about 330 columns of DM Mono 12).
const NO_WRAP: f32 = 2400.0;

/// What the editor asks of the app.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EditorEvent {
    /// Put this mention (`path:14-15`) into the message.
    AddToMessage(String),
    /// Open this file in the default app (a binary or media file).
    OpenDefault(String),
}

/// A file open in a tab.
struct Doc {
    buffer: Buffer,
    kind: FileKind,
    bytes: u64,
    /// Opening it in the default app would run it.
    program: bool,
}

/// The editor of one session's Files tab.
pub struct EditorView {
    files: Arc<dyn Files>,
    docs: Vec<Doc>,
    current: usize,
    area: Entity<TextArea>,
    /// Showing Claude's version while a merge waits.
    comparing: bool,
    /// The last save's failure, in words.
    notice: Option<String>,
    /// The text area is being set from the buffer: its change is not an edit.
    syncing: bool,
    scroll: ScrollHandle,
    focus: FocusHandle,
    mode: Option<Mode>,
}

impl EventEmitter<EditorEvent> for EditorView {}

impl Focusable for EditorView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EditorView {
    /// An editor with no file open, reading and writing through `files`.
    pub fn new(files: Arc<dyn Files>, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = cx.new(|cx| {
            let mut area = TextArea::new("", mode, cx);
            area.set_height(Height { min: px(0.0), max_rows: usize::MAX / 2 }, cx);
            area
        });
        cx.subscribe_in(&area, window, Self::on_area).detach();
        cx.observe(&area, |_, _, cx| cx.notify()).detach();
        Self { files, docs: Vec::new(), current: 0, area, comparing: false, notice: None, syncing: false, scroll: ScrollHandle::new(), focus: cx.focus_handle(), mode }
    }

    fn doc(&self) -> Option<&Doc> {
        self.docs.get(self.current)
    }

    fn doc_mut(&mut self) -> Option<&mut Doc> {
        self.docs.get_mut(self.current)
    }

    /// The paths open, in tab order.
    pub fn open_paths(&self) -> Vec<String> {
        self.docs.iter().map(|d| d.buffer.path().to_owned()).collect()
    }

    /// The file on show, when one is.
    pub fn current_path(&self) -> Option<&str> {
        self.doc().map(|d| d.buffer.path())
    }

    /// Opens `path` as `loaded` in a tab (or shows its tab), `claude` the lines Claude changed
    /// in it this session.
    pub fn open(&mut self, path: &str, loaded: Loaded, claude: BTreeSet<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(at) = self.docs.iter().position(|d| d.buffer.path() == path) {
            self.show(at, window, cx);
            return;
        }
        let kind = classify(name_of(path), loaded.bytes, loaded.lines, loaded.text.is_some());
        let program = is_program(name_of(path), loaded.executable);
        let text = loaded.text.unwrap_or_default();
        let buffer = Buffer::open(path, &text, claude, kind == FileKind::TooBig);
        self.docs.push(Doc { buffer, kind, bytes: loaded.bytes, program });
        self.show(self.docs.len() - 1, window, cx);
    }

    /// Shows tab `at`.
    pub fn show(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.current = at.min(self.docs.len().saturating_sub(1));
        self.comparing = false;
        self.notice = None;
        self.sync(window, cx);
    }

    /// Closes tab `at`. Unsaved lines go with it (the tab's dot said so).
    pub fn close(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if at < self.docs.len() {
            self.docs.remove(at);
            let current = if self.current > at || self.current >= self.docs.len() { self.current.saturating_sub(1) } else { self.current };
            self.show(current, window, cx);
        }
    }

    /// Puts the buffer on show into the text area, and the area's lock with it.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (text, disabled) = match self.doc() {
            Some(doc) => (doc.buffer.text(), doc.buffer.lock() != Lock::Free || doc.buffer.in_conflict()),
            None => (String::new(), true),
        };
        let text = text.replace("\r\n", "\n");
        self.syncing = true;
        self.area.update(cx, |area, cx| {
            if area.text() != text {
                area.set_text(&text, window, cx);
            }
            area.set_disabled(disabled, cx);
        });
        self.syncing = false;
        cx.notify();
    }

    fn on_area(&mut self, _: &Entity<TextArea>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed if !self.syncing => {
                let text = self.area.read(cx).text().to_owned();
                let refused = self.doc_mut().map(|doc| doc.buffer.edit(&text).is_err()).unwrap_or(true);
                if refused {
                    self.sync(window, cx);
                }
                cx.notify();
            }
            // Enter starts a new line here; nothing is sent.
            FieldEvent::Submit => {
                let caret = self.area.read(cx).selection();
                self.area.update(cx, |area, cx| area.replace_range(caret, "\n", window, cx));
            }
            FieldEvent::Escape => window.focus(&self.focus, cx),
            FieldEvent::Changed => {}
        }
    }

    /// The tab at `i`'s path and text when it can be saved: it has unsaved lines, Claude isn't
    /// writing it and it isn't waiting for a merge.
    fn saveable(&self, i: usize) -> Option<(String, String)> {
        let doc = self.docs.get(i).filter(|d| d.buffer.is_dirty() && d.buffer.lock() == Lock::Free && !d.buffer.in_conflict())?;
        Some((doc.buffer.path().to_owned(), doc.buffer.text()))
    }

    /// A write of `text` to `path` finished: the tab is saved if it still holds that text
    /// (typing since stays unsaved), or the footer says why not.
    fn wrote(&mut self, path: &str, text: &str, result: Result<(), FolderError>) {
        match result {
            Ok(()) => {
                if let Some(doc) = self.docs.iter_mut().find(|d| d.buffer.path() == path && d.buffer.text() == text) {
                    doc.buffer.saved();
                }
                self.notice = None;
            }
            Err(error) => self.notice = Some(words::not_saved(&format!("{error:?}"))),
        }
    }

    /// Writes the file on show, off the window's thread. Nothing happens when nothing is unsaved.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let Some((path, text)) = self.saveable(self.current) else { return };
        let files = Arc::clone(&self.files);
        cx.spawn(async move |this, cx| {
            let (saving, written) = (path.clone(), text.clone());
            let result = cx.background_executor().spawn(async move { files.write(&saving, &written) }).await;
            let _ = this.update(cx, |view, cx| {
                view.wrote(&path, &text, result);
                cx.notify();
            });
        })
        .detach();
    }

    /// Saves every file with unsaved lines now, before a message is sent, so the turn reads
    /// what you see. Waits for the writes (open files are small); how many were saved.
    pub fn save_all(&mut self, cx: &mut Context<Self>) -> usize {
        let mut saved = 0;
        for i in 0..self.docs.len() {
            let Some((path, text)) = self.saveable(i) else { continue };
            let result = self.files.write(&path, &text);
            saved += usize::from(result.is_ok());
            self.wrote(&path, &text, result);
        }
        if saved > 0 || self.notice.is_some() {
            cx.notify();
        }
        saved
    }

    /// The file at `path` changed on disk (Claude wrote it): a clean tab shows the new text, a
    /// tab with unsaved lines waits for a merge.
    pub fn disk_changed(&mut self, path: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.docs.iter_mut().find(|d| d.buffer.path() == path) else { return };
        if doc.buffer.claude_wrote(text) != Wrote::Same {
            self.sync(window, cx);
        }
    }

    /// A turn started or stopped writing `path`.
    pub fn claude_writing(&mut self, path: &str, writing: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(doc) = self.docs.iter_mut().find(|d| d.buffer.path() == path) {
            doc.buffer.claude_writing(writing);
            self.sync(window, cx);
        }
    }

    /// Types `text` over line `line` (from 0) of the file on show, as you would (a design frame).
    pub fn type_line(&mut self, line: usize, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let mut lines = doc.buffer.lines().to_vec();
        if let Some(slot) = lines.get_mut(line) {
            text.clone_into(slot);
        }
        let joined = format!("{}\n", lines.join("\n"));
        let _ = doc.buffer.edit(&joined);
        self.sync(window, cx);
    }

    /// Selects lines `first` to `last` (from 0) of the file on show (a design frame).
    pub fn select_lines(&mut self, first: usize, last: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.area.read(cx).text().to_owned();
        let start: usize = text.split('\n').take(first).map(|l| l.len() + 1).sum();
        let end: usize = text.split('\n').take(last + 1).map(|l| l.len() + 1).sum::<usize>().saturating_sub(1);
        self.area.update(cx, |area, cx| area.select_range(start..end, window, cx));
    }

    /// The selected lines (from 0), when the selection spans text.
    fn selected_lines(&self, cx: &App) -> Option<(usize, usize)> {
        let area = self.area.read(cx);
        let range = area.selection();
        (!range.is_empty()).then(|| lines_of(area.text(), range))
    }

    fn add_lines(&mut self, cx: &mut Context<Self>) {
        let Some((first, last)) = self.selected_lines(cx) else { return };
        let Some(path) = self.current_path().map(str::to_owned) else { return };
        cx.emit(EditorEvent::AddToMessage(lines_ref(&path, first + 1, last + 1)));
    }

    fn resolve(&mut self, how: Resolve, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.buffer.resolve(how);
        }
        self.comparing = false;
        self.sync(window, cx);
    }

    // ---- drawing ----

    fn tabs(&self, t: &Waffle, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        div()
            .id("editor-tabs")
            .flex()
            .flex_none()
            .items_end()
            .gap(px(2.0))
            .h(px(36.0))
            .px(px(8.0))
            .border_b_w(1.0)
            .border_color(t.rule)
            .overflow_x_scroll()
            .children(self.docs.iter().enumerate().map(|(i, doc)| {
                let on = i == self.current;
                let close = |id: (&'static str, usize)| {
                    div()
                        .id(id)
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(16.0))
                        .rounded(px(3.0))
                        .text_size(px(13.0))
                        .text_color(t.faint)
                        .hover(|s| s.bg(t.hover).text_color(t.ink))
                        .child("×")
                        .on_click(cx.listener(move |view, _, window, cx| {
                            cx.stop_propagation();
                            view.close(i, window, cx);
                        }))
                };
                let end = if doc.buffer.lock() == Lock::ClaudeWriting {
                    div().font_family(face::SANS).text_size(px(11.0)).text_color(t.faint).child(words::CLAUDE).into_any_element()
                } else if doc.buffer.is_dirty() {
                    div().flex().items_center().gap(px(4.0)).child(dot(true, 7.0, t)).child(close(("editor-close", i))).into_any_element()
                } else {
                    close(("editor-close", i)).into_any_element()
                };
                div()
                    .id(("editor-tab", i))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded_t(px(6.0))
                    .font_family(face::MONO)
                    .text_size(px(12.0))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .text_color(if on { t.ink } else { t.muted })
                    .when(on, |tab| tab.bg(t.chip).border_b_w(2.0).border_color(t.ink))
                    .child(SharedString::from(name_of(doc.buffer.path()).to_owned()))
                    .child(end)
                    .on_click(cx.listener(move |view, _, window, cx| view.show(i, window, cx)))
            }))
    }

    fn banner(&self, doc: &Doc, t: &Waffle, cx: &mut Context<Self>) -> Option<Div> {
        if doc.buffer.lock() == Lock::ClaudeWriting {
            return Some(
                div()
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(40.0))
                    .px(px(14.0))
                    .border_b_w(1.0)
                    .border_color(t.rule)
                    .text_size(px(13.0))
                    .child(waffle::hatch::hatch(t.rule).absolute().inset_0())
                    .child(div().relative().flex().gap(px(4.0)).px(px(6.0)).py(px(2.0)).rounded(px(4.0)).bg(t.paper).whitespace_nowrap().child(div().font_weight(FontWeight::SEMIBOLD).child(words::CLAUDE_EDITING)).child(div().text_color(t.muted).child(words::READ_ONLY_UNTIL))),
            );
        }
        if doc.buffer.in_conflict() {
            let (yours, _) = doc.buffer.counts();
            let unsaved = yours.max(1);
            let compare_label = if self.comparing { words::BACK_TO_YOURS } else { words::COMPARE };
            return Some(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(10.0))
                    .px(px(14.0))
                    .py(px(12.0))
                    .border_b_w(1.0)
                    .border_color(t.rule)
                    .bg(t.chip)
                    .child(div().text_size(px(13.0)).line_height(px(20.0)).child(div().font_weight(FontWeight::SEMIBOLD).child(SharedString::from(words::claude_changed(name_of(doc.buffer.path()))))).child(SharedString::from(words::kept(unsaved, false))))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(button("editor-keep-both", words::KEEP_BOTH, None, Look::Primary, t).h(px(28.0)).on_click(cx.listener(|view, _, window, cx| view.resolve(Resolve::KeepBoth, window, cx))))
                            .child(button("editor-compare", compare_label, None, Look::Default, t).h(px(28.0)).on_click(cx.listener(|view, _, _, cx| {
                                view.comparing = !view.comparing;
                                cx.notify();
                            })))
                            .child(button("editor-take-claudes", words::TAKE_CLAUDES, None, Look::Default, t).h(px(28.0)).on_click(cx.listener(|view, _, window, cx| view.resolve(Resolve::TakeClaudes, window, cx)))),
                    ),
            );
        }
        if doc.kind == FileKind::TooBig {
            return Some(div().relative().flex().flex_none().items_center().h(px(36.0)).px(px(14.0)).border_b_w(1.0).border_color(t.rule).text_size(px(13.0)).child(waffle::hatch::hatch(t.rule).absolute().inset_0()).child(div().relative().px(px(6.0)).py(px(2.0)).rounded(px(4.0)).bg(t.paper).child(words::TOO_BIG)));
        }
        None
    }

    /// The gutter: a 4 px bar for each marked line, then its number.
    fn gutter(&self, marks: &[Option<Mark>], rows: usize, selected: Option<(usize, usize)>, caret_line: usize, t: &Waffle) -> Div {
        div().flex().flex_col().flex_none().pt(px(TOP)).font_family(face::MONO).text_size(px(12.0)).line_height(px(ROW)).children((0..rows.max(1)).map(|i| {
            let bar = match marks.get(i).copied().flatten() {
                Some(Mark::Claude) => Some(t.added),
                Some(Mark::Unsaved) => Some(t.ink),
                None => None,
            };
            let lit = i == caret_line || selected.is_some_and(|(a, b)| (a..=b).contains(&i));
            div()
                .flex()
                .h(px(ROW))
                .child(div().w(px(4.0)).h_full().when_some(bar, |b, c| b.bg(c).when(c == t.added, |b| b.opacity(0.8))))
                .child(div().w(px(36.0)).pr(px(12.0)).text_right().text_color(if lit { t.ink } else { t.faint }).child(SharedString::from((i + 1).to_string())))
        }))
    }

    /// Claude's version while comparing: read-only rows, its lines marked.
    fn claudes_rows(lines: &[String], t: &Waffle) -> Div {
        div().flex().flex_col().pt(px(TOP)).font_family(face::MONO).text_size(px(12.0)).line_height(px(ROW)).text_color(t.ink).children(lines.iter().map(|l| div().h(px(ROW)).whitespace_nowrap().child(SharedString::from(if l.is_empty() { " ".to_owned() } else { l.clone() }))))
    }

    fn footer(&self, doc: &Doc, caret: (usize, usize), t: &Waffle, cx: &App) -> Div {
        let foot = div().flex().flex_none().items_center().gap(px(14.0)).h(px(30.0)).px(px(12.0)).border_t_w(1.0).border_color(t.rule).text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().overflow_hidden();
        if let Some(notice) = &self.notice {
            return foot.child(div().text_color(t.alert).child(SharedString::from(notice.clone())));
        }
        if doc.buffer.lock() == Lock::ClaudeWriting {
            return foot.child(words::READ_ONLY_WHILE);
        }
        if self.comparing {
            return foot.child(words::CLAUDES_VERSION);
        }
        let (unsaved, claude) = doc.buffer.counts();
        foot.when(unsaved > 0, |f| f.child(div().flex().gap(px(6.0)).items_center().text_color(t.ink).child(SharedString::from(words::unsaved(unsaved))).child(key(&["Mod", "S"], t, cx)).child(words::SAVES)))
            .when(claude > 0, |f| f.child(div().flex().gap(px(6.0)).items_center().child(added_bar(t)).child(SharedString::from(words::by_claude(claude)))))
            .child(div().flex_1())
            .child(SharedString::from(words::position(caret.0, caret.1)))
    }

    /// A file the editor doesn't show: its size, and where it opens.
    fn not_text(&self, doc: &Doc, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let path = doc.buffer.path().to_owned();
        let line = if doc.program {
            words::PROGRAM.to_owned()
        } else if doc.kind == FileKind::Media {
            words::MEDIA.to_owned()
        } else {
            words::binary(doc.bytes)
        };
        let open = (!doc.program).then(|| button("editor-open-default", words::OPEN_DEFAULT, None, Look::Default, t).on_click(cx.listener(move |_, _, _, cx| cx.emit(EditorEvent::OpenDefault(path.clone())))));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .text_size(px(13.0))
            .text_color(t.muted)
            .max_w(px(360.0))
            .text_center()
            .mx_auto()
            .child(SharedString::from(line))
            .children(open)
    }
}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        self.area.update(cx, |a, _| a.set_mode(Some(t.mode)));
        let root = div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|view, _: &Save, _, cx| view.save(cx)))
            .on_action(cx.listener(|view, _: &AddLines, _, cx| view.add_lines(cx)))
            .on_action(cx.listener(|view, _: &CloseTab, window, cx| {
                let at = view.current;
                view.close(at, window, cx);
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(t.paper)
            .text_color(t.ink);
        if self.docs.is_empty() {
            return root.child(div().m_auto().text_size(px(13.0)).text_color(t.muted).child(words::NO_FILE));
        }
        let tabs = self.tabs(&t, cx);
        let Some(doc) = self.docs.get(self.current) else { return root };
        let banner = self.banner(doc, &t, cx);
        if matches!(doc.kind, FileKind::Media | FileKind::Binary) {
            let body = self.not_text(doc, &t, cx);
            return root.child(tabs).child(body);
        }
        let area = self.area.read(cx);
        let text = area.text().to_owned();
        let caret = line_col(&text, area.caret());
        let selected = self.selected_lines(cx);
        let marks = doc.buffer.marks();
        let claudes = self.comparing.then(|| doc.buffer.claudes_version().map(<[String]>::to_vec)).flatten();
        let rows = claudes.as_ref().map_or_else(|| doc.buffer.lines().len(), Vec::len);
        let gutter = self.gutter(if claudes.is_some() { &[] } else { &marks }, rows, selected, caret.0 - 1, &t);
        let pill = selected.filter(|_| claudes.is_none() && doc.buffer.lock() == Lock::Free).map(|(first, last)| {
            div()
                .id("editor-add-lines")
                .absolute()
                .left(px(96.0))
                .top(px(TOP + (last as f32 + 1.0) * ROW - 2.0 + 4.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(24.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .border_w(1.0)
                .border_color(t.rule)
                .bg(t.paper)
                .font_family(face::SANS)
                .text_size(px(12.0))
                .whitespace_nowrap()
                .cursor_pointer()
                .child(SharedString::from(words::add_lines(first + 1, last + 1)))
                .child(key(&["Mod", "Shift", "L"], &t, cx))
                .on_click(cx.listener(|view, _, _, cx| view.add_lines(cx)))
        });
        let text_column = match &claudes {
            Some(lines) => Self::claudes_rows(lines, &t).into_any_element(),
            None => div().flex_none().pt(px(TOP)).w(px(NO_WRAP)).font_family(face::MONO).text_size(px(12.0)).line_height(px(ROW)).child(self.area.clone()).into_any_element(),
        };
        let editable = claudes.is_none() && doc.buffer.lock() == Lock::Free && !doc.buffer.in_conflict();
        let target = self.area.clone();
        let body = div()
            .id("editor-body")
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_scroll()
            .track_scroll(&self.scroll)
            .when(editable, |d| {
                d.cursor_text().on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                    window.focus(&target.focus_handle(cx), cx);
                })
            })
            .child(div().relative().flex().pb(px(TOP)).child(gutter).child(text_column).children(pill));
        let footer = self.footer(doc, caret, &t, cx);
        root.child(tabs).children(banner).child(body).child(footer)
    }
}
