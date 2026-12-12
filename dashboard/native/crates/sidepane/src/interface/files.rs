//! The Files tab: Go to file, the files changed in this session, the folder's tree, and the
//! editor beside them. The folder is read off the UI thread; it is looked at again every two
//! seconds only while the tab is on screen and the app is shown, and a file open in a tab that
//! changed on disk goes to the editor (which reloads it, or offers the merge).

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use gpui::{div, prelude::*, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Window};
use waffle::field::{FieldEvent, TextField};
use waffle::text::line_counts;
use waffle::theme::face;
use waffle::{px, Borders, Mode, Waffle};

use super::editor::{EditorEvent, EditorView};
use super::keys::{GoToFile, FILES};
use super::parts::{caps, dot, key};
use crate::application::ports::{Files, Folder, FolderError};
use crate::domain::tree::{find, name_of, parent_of, reveal, rows, Changed, Entry};
use crate::domain::words;

/// How often the folder is looked at while the tab shows.
const POLL: Duration = Duration::from_secs(2);
/// The tree's width.
const TREE_W: f32 = 210.0;
/// The most files Go to file lists.
const HITS: usize = 8;

/// The Files tab of one session.
pub struct FilesView {
    folder: Arc<dyn Folder>,
    entries: Vec<Entry>,
    changed: Vec<Changed>,
    open: BTreeSet<String>,
    error: Option<String>,
    search: Entity<TextField>,
    hits: Vec<String>,
    hit: usize,
    editor: Entity<EditorView>,
    stamp: Option<u64>,
    visible: bool,
    focus: FocusHandle,
    mode: Option<Mode>,
}

impl EventEmitter<EditorEvent> for FilesView {}

impl Focusable for FilesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// What a look at the folder found.
struct Reading {
    entries: Result<Vec<Entry>, FolderError>,
    changed: Vec<Changed>,
    stamp: u64,
    /// The text on disk of each file open in a tab.
    open: Vec<(String, Option<String>)>,
}

impl FilesView {
    /// The tab over `folder`; it reads the folder at once.
    pub fn new(folder: Arc<dyn Folder>, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let files: Arc<dyn Files> = folder.clone();
        let editor = cx.new(|cx| EditorView::new(files, mode, window, cx));
        cx.subscribe(&editor, |_, _, event: &EditorEvent, cx| cx.emit(event.clone())).detach();
        let search = cx.new(|cx| TextField::new(words::GO_TO_FILE, mode, cx));
        cx.subscribe_in(&search, window, Self::on_search).detach();
        cx.spawn_in(window, async move |this, cx| loop {
            waffle::presence::until_shown(cx).await;
            let Ok(visible) = this.update(cx, |view, _| view.visible || view.stamp.is_none()) else { return };
            if visible && this.update_in(cx, |view, window, cx| view.look(window, cx)).is_err() {
                return;
            }
            cx.background_executor().timer(POLL).await;
        })
        .detach();
        Self { folder, entries: Vec::new(), changed: Vec::new(), open: BTreeSet::new(), error: None, search, hits: Vec::new(), hit: 0, editor, stamp: None, visible: false, focus: cx.focus_handle(), mode }
    }

    /// The editor, for what the app tells it (a turn writing a file, a send saving first).
    pub fn editor(&self) -> &Entity<EditorView> {
        &self.editor
    }

    /// The tab is on screen or not: the folder is looked at only while it is.
    pub fn set_visible(&mut self, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.visible != visible {
            self.visible = visible;
            if visible {
                self.look(window, cx);
            }
        }
    }

    /// Reads the folder off the UI thread when its stamp moved.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = Arc::clone(&self.folder);
        let last = self.stamp;
        let open = self.editor.read(cx).open_paths();
        cx.spawn_in(window, async move |this, cx| {
            let reading = cx
                .background_executor()
                .spawn(async move {
                    let stamp = folder.stamp();
                    if last == Some(stamp) {
                        return None;
                    }
                    let entries = folder.entries();
                    // The stamp reads the files listed, so it is taken again after listing.
                    let stamp = folder.stamp();
                    let open = open.into_iter().map(|p| {
                        let text = folder.read(&p).ok().and_then(|l| l.text);
                        (p, text)
                    });
                    Some(Reading { entries, changed: folder.changed(), stamp, open: open.collect() })
                })
                .await;
            let Some(reading) = reading else { return };
            let _ = this.update_in(cx, |view, window, cx| view.read(reading, window, cx));
        })
        .detach();
    }

    fn read(&mut self, reading: Reading, window: &mut Window, cx: &mut Context<Self>) {
        self.stamp = Some(reading.stamp);
        match reading.entries {
            Ok(entries) => {
                self.entries = entries;
                self.error = None;
            }
            Err(error) => self.error = Some(words::folder_unreadable(&format!("{error:?}"))),
        }
        self.changed = reading.changed;
        if self.open.is_empty() {
            // The first look opens the folders down to each changed file.
            self.open = self.changed.iter().flat_map(|c| reveal(&c.path)).collect();
        }
        for (path, text) in reading.open {
            if let Some(text) = text {
                self.editor.update(cx, |editor, cx| editor.disk_changed(&path, &text, window, cx));
            }
        }
        self.refind(cx);
        cx.notify();
    }

    /// Opens `path` in a tab and shows it in the tree.
    pub fn open_file(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open.extend(reveal(path));
        let folder = Arc::clone(&self.folder);
        let path = path.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            let reading = path.clone();
            let (loaded, claude) = cx.background_executor().spawn(async move { (folder.read(&reading), folder.changed_lines(&reading)) }).await;
            let _ = this.update_in(cx, |view, window, cx| match loaded {
                Ok(loaded) => {
                    view.editor.update(cx, |editor, cx| editor.open(&path, loaded, claude, window, cx));
                    let focus = view.editor.focus_handle(cx);
                    window.focus(&focus, cx);
                }
                Err(error) => {
                    view.error = Some(words::folder_unreadable(&format!("{error:?}")));
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Opens `path` reading it on this thread: for a folder in memory (the design's frames),
    /// where reading costs nothing and the frame wants the file at once.
    pub fn open_now(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open.extend(reveal(path));
        if let Ok(loaded) = self.folder.read(path) {
            let claude = self.folder.changed_lines(path);
            self.editor.update(cx, |editor, cx| editor.open(path, loaded, claude, window, cx));
        }
        cx.notify();
    }

    fn on_search(&mut self, _: &Entity<TextField>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed => self.refind(cx),
            FieldEvent::Submit => {
                if let Some(path) = self.hits.get(self.hit).or_else(|| self.hits.first()).cloned() {
                    self.clear_search(window, cx);
                    self.open_file(&path, window, cx);
                }
            }
            FieldEvent::Escape => {
                self.clear_search(window, cx);
                window.focus(&self.focus, cx);
            }
        }
    }

    fn on_key(&mut self, event: &gpui::KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.hits.is_empty() || event.keystroke.modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "up" => {
                self.hit = if self.hit == 0 { self.hits.len() - 1 } else { self.hit - 1 };
                cx.notify();
                cx.stop_propagation();
            }
            "down" => {
                self.hit = (self.hit + 1) % self.hits.len();
                cx.notify();
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |field, cx| field.set_text("", window, cx));
        self.hits.clear();
        self.hit = 0;
        cx.notify();
    }

    fn refind(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text().to_owned();
        self.hits = if query.trim().is_empty() { Vec::new() } else { find(&query, &self.entries, &self.changed, HITS) };
        self.hit = self.hit.min(self.hits.len().saturating_sub(1));
        cx.notify();
    }

    fn toggle_dir(&mut self, path: &str, cx: &mut Context<Self>) {
        if !self.open.remove(path) {
            self.open.insert(path.to_owned());
        }
        cx.notify();
    }

    // ---- drawing ----

    fn search_box(&self, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let field = self.search.clone();
        let target = field.clone();
        field.update(cx, |f, _| f.set_mode(Some(t.mode)));
        let focused = field.focus_handle(cx).is_focused(window);
        let empty = field.read(cx).text().is_empty();
        div()
            .id("files-search-box")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .h(px(28.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .border_w(1.0)
            .border_color(if focused { t.faint } else { t.rule })
            .text_size(px(12.0))
            .line_height(px(16.0))
            .cursor_text()
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| window.focus(&target.focus_handle(cx), cx))
            .when(!empty, |b| b.font_family(face::MONO))
            .child(div().flex_1().min_w_0().overflow_hidden().child(field))
            .children(empty.then(|| key(&["Mod", "O"], t, cx)))
    }

    fn hits_list(&self, current: Option<&str>, t: &Waffle, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        div().id("files-hits").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().px(px(4.0)).pb(px(8.0)).children(self.hits.iter().enumerate().map(|(i, path)| {
            let changed = self.changed.iter().any(|c| &c.path == path);
            let open = path.clone();
            div()
                .id(("files-hit", i))
                .flex()
                .flex_none()
                .flex_col()
                .justify_center()
                .h(px(38.0))
                .px(px(10.0))
                .rounded(px(5.0))
                .cursor_pointer()
                .when(i == self.hit, |r| r.bg(t.chip))
                .hover(|r| r.bg(t.hover))
                .child(div().flex().items_center().gap(px(6.0)).font_family(face::MONO).text_size(px(12.0)).child(SharedString::from(name_of(path).to_owned())).children(changed.then(|| dot(true, 6.0, t))))
                .child(div().font_family(face::MONO).text_size(px(11.0)).text_color(t.faint).overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(format!("{}/", parent_of(path)))))
                .when(current == Some(path.as_str()), |r| r.border_l_w(2.0).border_color(t.ink))
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.clear_search(window, cx);
                    view.open_file(&open, window, cx);
                }))
        }))
    }

    fn tree(&self, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let current = self.editor.read(cx).current_path().map(str::to_owned);
        let searching = !self.search.read(cx).text().trim().is_empty();
        let search = self.search_box(window, t, cx);
        let column = div().flex().flex_col().flex_none().w(px(TREE_W)).min_h_0().border_r_w(1.0).border_color(t.rule).child(div().px(px(10.0)).pt(px(10.0)).pb(px(6.0)).child(search));
        if searching {
            if self.hits.is_empty() {
                return column.child(div().px(px(14.0)).py(px(10.0)).text_size(px(12.0)).text_color(t.muted).child("No matching files"));
            }
            return column.child(self.hits_list(current.as_deref(), t, cx));
        }
        let changed = self.changed.iter().enumerate().map(|(i, c)| {
            let path = c.path.clone();
            div()
                .id(("files-changed", i))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .h(px(26.0))
                .px(px(10.0))
                .rounded(px(5.0))
                .font_family(face::MONO)
                .text_size(px(12.0))
                .cursor_pointer()
                .hover(|r| r.bg(t.hover))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(name_of(&c.path).to_owned())))
                .child(line_counts(c.added, c.removed, t))
                .on_click(cx.listener(move |view, _, window, cx| view.open_file(&path, window, cx)))
        });
        let heading = div()
            .flex()
            .flex_none()
            .justify_between()
            .px(px(10.0))
            .pb(px(4.0))
            .child(caps(&self.folder.name(), t))
            .children(self.folder.is_worktree().then(|| div().text_size(px(11.0)).text_color(t.faint).child(words::WORKTREE)));
        let tree = rows(&self.entries, &self.open, &self.changed).into_iter().enumerate().map(|(i, row)| {
            let path = row.entry.path.clone();
            let selected = current.as_deref() == Some(row.entry.path.as_str());
            let dir = row.entry.dir;
            div()
                .id(("files-row", i))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.0))
                .h(px(24.0))
                .pl(px(10.0 + row.depth as f32 * 12.0))
                .pr(px(10.0))
                .rounded(px(5.0))
                .font_family(face::MONO)
                .text_size(px(12.0))
                .text_color(if dir { t.muted } else { t.ink })
                .cursor_pointer()
                .hover(|r| r.bg(t.hover))
                .when(selected, |r| r.bg(t.chip).border_l_w(2.0).border_color(t.ink))
                .child(div().w(px(8.0)).text_size(px(9.0)).text_color(t.faint).child(if dir { if row.open { "▾" } else { "▸" } } else { "" }))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(format!("{}{}", row.entry.name(), if dir { "/" } else { "" }))))
                .children((row.changed && !dir).then(|| dot(true, 6.0, t)))
                .on_click(cx.listener(move |view, _, window, cx| {
                    if dir {
                        view.toggle_dir(&path, cx);
                    } else {
                        view.open_file(&path, window, cx);
                    }
                }))
        });
        column.child(
            div()
                .id("files-tree")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(4.0))
                .pb(px(8.0))
                .when(!self.changed.is_empty(), |c| {
                    c.child(div().flex_none().px(px(10.0)).pt(px(6.0)).pb(px(4.0)).child(caps(words::CHANGED_IN_SESSION, t)))
                        .children(changed)
                        .child(div().flex_none().h(px(1.0)).mx(px(10.0)).my(px(8.0)).bg(t.rule))
                })
                .child(heading)
                .children(self.error.clone().map(|e| div().px(px(10.0)).py(px(6.0)).text_size(px(12.0)).text_color(t.alert).child(SharedString::from(e))))
                .children(tree),
        )
    }
}

impl Render for FilesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let tree = self.tree(window, &t, cx);
        div()
            .key_context(FILES)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(|view, _: &GoToFile, window, cx| {
                let focus = view.search.focus_handle(cx);
                window.focus(&focus, cx);
                cx.stop_propagation();
            }))
            .flex()
            .size_full()
            .min_h_0()
            .bg(t.paper)
            .text_color(t.ink)
            .child(tree)
            .child(self.editor.clone())
    }
}
