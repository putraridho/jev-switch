//! The Changes sheet: everything a session's branch changed against its base, to review before
//! the pull request. It fills the window under the app header (no scrim, no shadow): a header
//! with the actions, a toolbar with the branch, the scope and the viewed dots, then a 320 px
//! column of files and commits beside the diffs.
//!
//! Flashboard only reads: nothing here stages, unstages or commits.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    div, list, prelude::*, AnyElement, ClipboardItem, Context, Div, EventEmitter, FocusHandle, Focusable, ListAlignment, ListOffset,
    ListState, SharedString, Stateful, WeakEntity, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, disabled_button, Look};
use waffle::text::{mono, serif};
use waffle::theme::face;
use waffle::Waffle;

use super::diffview::DiffView;

mod remarks;
pub use remarks::SeedComments;
use super::keys::{Close, CommentLine, CycleScope, ExtendComment, Merge, MarkViewed, SendComments, NextCommit, NextFile, NextUnviewed, PreviousCommit, PreviousFile, ToggleFile, CONTEXT};
use super::watch::Pulse;
use super::parts::{bubble, caps, counts, dot};
use crate::application::ports::{ChangesPorts, GitError, History};
use crate::application::review::{self, Review};
use crate::domain::branch::BlockState;
use crate::domain::changes::{ChangeSet, Staging, Totals};
use crate::domain::commit::Commit;
use crate::domain::scope::Scope;
use crate::domain::viewed::{self, Viewed};
use crate::domain::words;

/// What the sheet tells its host.
pub enum SheetEvent {
    /// The sheet was closed (Esc, or the Close button).
    Close,
    /// The person sent their comments: one message for the session's agent.
    SendComments(String),
    /// M: the host closes the sheet and opens the merge sheet for the session's worktree.
    Merge,
}

/// Asked of the window by a view that has a "Review changes" button or a "Changes" link: open the
/// sheet over `ports`' folder.
#[derive(Clone)]
pub struct OpenChanges {
    /// What the sheet reads.
    pub ports: ChangesPorts,
    /// Where it opens.
    pub opening: Opening,
}

/// Where the sheet opens.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Opening {
    /// What it looks at.
    pub scope: Scope,
    /// The file to open at, by path.
    pub file: Option<String>,
}

impl Default for Opening {
    fn default() -> Self {
        Self { scope: Scope::Everything, file: None }
    }
}

enum Phase {
    Reading,
    NotGit,
    Missing,
    Failed(String),
    Ready,
}

/// One row of the files column.
#[derive(Clone, Debug)]
enum FileRow {
    /// "STAGED 2".
    Heading(Staging, usize),
    /// A file, by its index in list order.
    File(usize),
}

/// The Changes sheet.
pub struct ChangesSheet {
    ports: ChangesPorts,
    t: Waffle,
    focus: FocusHandle,
    focused: bool,
    phase: Phase,
    history: Option<History>,
    compare_url: Option<String>,
    scope: Scope,
    changes: Arc<ChangeSet>,
    selected: usize,
    wanted: Option<String>,
    overrides: HashMap<String, bool>,
    viewed: Viewed,
    diff: Rc<DiffView>,
    diff_list: ListState,
    rows: Rc<Vec<FileRow>>,
    files_list: ListState,
    flags: Rc<Vec<bool>>,
    generation: u64,
    /// Where the diff column was before a refresh the person didn't ask for.
    keep_scroll: Option<ListOffset>,
    /// When this load began, for `JEV_TIMING`.
    load_started: std::time::Instant,
    copied: bool,
    compact_file: bool,
    remarks: remarks::Remarks,
    dots: Rc<HashSet<(u32, u32, u32)>>,
    seeded: bool,
}

impl EventEmitter<SheetEvent> for ChangesSheet {}

impl Focusable for ChangesSheet {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ChangesSheet {
    /// The sheet over `ports`, opening at `opening`; git is read in the background.
    pub fn new(ports: ChangesPorts, opening: Opening, t: Waffle, cx: &mut Context<Self>) -> Self {
        let viewed = ports.marks.lock().map(|marks| marks.clone()).unwrap_or_default();
        let mut sheet = Self {
            ports,
            t,
            focus: cx.focus_handle(),
            focused: false,
            phase: Phase::Reading,
            history: None,
            compare_url: None,
            scope: opening.scope.clone(),
            changes: Arc::new(ChangeSet::default()),
            selected: 0,
            wanted: opening.file,
            overrides: HashMap::new(),
            viewed,
            diff: Rc::new(DiffView::build(Arc::new(ChangeSet::default()), Vec::new(), Vec::new())),
            diff_list: ListState::new(0, ListAlignment::Top, px(600.0)),
            rows: Rc::new(Vec::new()),
            files_list: ListState::new(0, ListAlignment::Top, px(300.0)),
            flags: Rc::new(Vec::new()),
            generation: 0,
            keep_scroll: None,
            load_started: std::time::Instant::now(),
            copied: false,
            compact_file: false,
            remarks: remarks::Remarks::default(),
            dots: Rc::new(HashSet::new()),
            seeded: false,
        };
        sheet.load(opening.scope, true, cx);
        sheet.follow_repository(cx);
        sheet
    }

    /// Reads git again, quietly, whenever the repository moves while the sheet is open (a turn
    /// writes files, a commit lands), keeping the file and the place in the diff.
    fn follow_repository(&self, cx: &mut Context<Self>) {
        let (git, folder) = (Arc::clone(&self.ports.git), self.ports.folder.clone());
        cx.spawn(async move |this, cx| {
            let mut pulse = Pulse::new(git, folder, cx).await;
            loop {
                pulse.next(cx).await;
                if this.update(cx, |sheet, cx| sheet.refresh_quiet(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn refresh_quiet(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.phase, Phase::Ready) {
            return;
        }
        self.keep_scroll = Some(self.diff_list.logical_scroll_top());
        self.refresh(cx);
    }

    /// The theme changed.
    pub fn set_theme(&mut self, t: Waffle, cx: &mut Context<Self>) {
        self.t = t;
        cx.notify();
    }

    /// Reads git again (the branch moved while the sheet is open).
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.wanted = self.changes.get(self.selected).map(|(_, file)| file.path.clone());
        let scope = self.scope.clone();
        self.load(scope, true, cx);
    }

    /// What it is looking at.
    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    /// The path of the file selected.
    pub fn selected_path(&self) -> Option<&str> {
        self.changes.get(self.selected).map(|(_, file)| file.path.as_str())
    }

    fn load(&mut self, scope: Scope, full: bool, cx: &mut Context<Self>) {
        self.generation += 1;
        self.load_started = std::time::Instant::now();
        let generation = self.generation;
        self.scope = scope.clone();
        let (git, folder) = (Arc::clone(&self.ports.git), self.ports.folder.clone());
        let task = cx.background_spawn({
            let scope = scope.clone();
            async move {
                if full {
                    review::review(&*git, &folder, &scope).map(|loaded| (Some(loaded.history), loaded.compare_url, loaded.changes))
                } else {
                    review::rescope(&*git, &folder, &scope).map(|changes| (None, None, changes))
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |sheet, cx| sheet.loaded(generation, result, cx));
        })
        .detach();
        cx.notify();
    }

    fn loaded(&mut self, generation: u64, result: Result<(Option<History>, Option<String>, ChangeSet), GitError>, cx: &mut Context<Self>) {
        if generation != self.generation {
            return;
        }
        match result {
            Ok((history, url, changes)) => {
                if matches!(self.phase, Phase::Ready) && self.keep_scroll.is_some() && *self.changes == changes && history.as_ref().is_none_or(|h| self.history.as_ref() == Some(h)) {
                    // Nothing the sheet shows has moved.
                    self.keep_scroll = None;
                    self.wanted = None;
                    return;
                }
                if let Some(history) = history {
                    self.history = Some(history);
                    self.compare_url = url;
                }
                self.changes = Arc::new(changes);
                self.phase = Phase::Ready;
                self.settle_comments();
                self.selected = self.wanted.take().and_then(|path| self.changes.files().position(|(_, file)| file.path == path)).unwrap_or(0);
                let read = self.load_started.elapsed();
                let built = std::time::Instant::now();
                match self.keep_scroll.take() {
                    Some(top) => {
                        self.rebuild(false);
                        if top.item_ix < self.diff.len() {
                            self.diff_list.scroll_to(top);
                        }
                    }
                    None => self.rebuild(true),
                }
                if std::env::var_os("JEV_TIMING").is_some() {
                    eprintln!("flashboard: ChangesReady files={} rows={} read_ms={} build_ms={}", self.changes.len(), self.diff.len(), read.as_millis(), built.elapsed().as_millis());
                }
            }
            Err(GitError::NotARepository) => self.phase = Phase::NotGit,
            Err(GitError::Missing) => self.phase = Phase::Missing,
            Err(GitError::Failed(why)) => self.phase = Phase::Failed(why),
        }
        cx.notify();
    }

    fn is_open(&self, file: &crate::domain::diff::FileDiff) -> bool {
        use crate::domain::diff::FileChange;
        let default = !self.viewed.is_viewed(file) && !file.is_large() && file.binary.is_none() && !file.hunks.is_empty() && file.change != FileChange::Deleted;
        self.overrides.get(&file.path).copied().unwrap_or(default)
    }

    /// Builds the rows again from the changes, the marks and which files are open.
    fn rebuild(&mut self, scroll: bool) {
        let count = self.changes.len();
        let (mut open, mut flags) = (Vec::with_capacity(count), Vec::with_capacity(count));
        for (_, file) in self.changes.files() {
            open.push(self.is_open(file));
            flags.push(self.viewed.is_viewed(file));
        }
        self.flags = Rc::new(flags.clone());
        self.diff = Rc::new(DiffView::build_with(Arc::clone(&self.changes), open, flags, self.remarked()));
        self.diff_list.reset(self.diff.len());
        let mut rows = Vec::with_capacity(count + 2);
        for (group, files) in self.changes.groups.iter().scan(0usize, |at, group| {
            let start = *at;
            *at += group.files.len();
            Some((group, start..*at))
        }) {
            if let Some(staging) = group.staging {
                rows.push(FileRow::Heading(staging, group.files.len()));
            }
            rows.extend(files.map(FileRow::File));
        }
        self.files_list.reset(rows.len());
        self.rows = Rc::new(rows);
        if scroll {
            self.reveal(self.selected);
        }
    }

    /// Scrolls the diff column to file `file`, and the files column to its row.
    fn reveal(&self, file: usize) {
        // The file before it, when it is a viewed (collapsed) header, stays in sight above.
        let show = if file > 0 && self.flags.get(file - 1).copied().unwrap_or(false) { file - 1 } else { file };
        self.diff_list.scroll_to(ListOffset { item_ix: self.diff.start_of(show), offset_in_item: px(0.0) });
        if let Some(row) = self.rows.iter().position(|row| matches!(row, FileRow::File(at) if *at == file)) {
            self.files_list.scroll_to_reveal_item(row);
        }
    }

    pub(super) fn toggle_open(&mut self, file: usize, _: &mut Window, cx: &mut Context<Self>) {
        let Some((_, diff)) = self.changes.get(file) else { return };
        let now = self.diff.is_open(file);
        self.overrides.insert(diff.path.clone(), !now);
        self.selected = file;
        self.rebuild(false);
        self.diff_list.scroll_to(ListOffset { item_ix: self.diff.start_of(file), offset_in_item: px(0.0) });
        cx.notify();
    }

    pub(super) fn toggle_viewed(&mut self, file: usize, _: &mut Window, cx: &mut Context<Self>) {
        let Some((_, diff)) = self.changes.get(file) else { return };
        let diff = diff.clone();
        self.viewed.toggle(&diff);
        // A viewed file collapses; one marked unread opens again.
        self.overrides.remove(&diff.path);
        if let Ok(mut marks) = self.ports.marks.lock() {
            *marks = self.viewed.clone();
        }
        self.selected = file;
        self.rebuild(false);
        self.diff_list.scroll_to(ListOffset { item_ix: self.diff.start_of(file), offset_in_item: px(0.0) });
        cx.notify();
    }

    pub(super) fn copy_path(&mut self, file: usize, cx: &mut Context<Self>) {
        if let Some((_, diff)) = self.changes.get(file) {
            cx.write_to_clipboard(ClipboardItem::new_string(diff.path.clone()));
        }
    }

    /// Selects file `file`: the diff column scrolls to it.
    pub fn select(&mut self, file: usize, cx: &mut Context<Self>) {
        if file < self.changes.len() {
            self.selected = file;
            self.reveal(file);
            cx.notify();
        }
    }

    fn step_file(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.changes.len();
        if count == 0 {
            return;
        }
        let next = if forward { (self.selected + 1).min(count - 1) } else { self.selected.saturating_sub(1) };
        self.select(next, cx);
    }

    fn next_unviewed(&mut self, cx: &mut Context<Self>) {
        let count = self.changes.len();
        let found = (1..=count).map(|offset| (self.selected + offset) % count.max(1)).find(|at| !self.flags.get(*at).copied().unwrap_or(true));
        if let Some(at) = found {
            self.select(at, cx);
        }
    }

    /// Looks at another scope.
    pub fn set_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if scope != self.scope {
            self.selected = 0;
            self.keep_scroll = None;
            self.compact_file = false;
            self.load(scope, false, cx);
        }
    }

    fn commits(&self) -> &[Commit] {
        self.history.as_ref().map_or(&[], |history| &history.commits)
    }

    fn step_commit(&mut self, forward: bool, cx: &mut Context<Self>) {
        let next = self.scope.step(self.commits(), forward);
        self.set_scope(next, cx);
    }

    /// V: marks the selected file viewed, or not viewed again (a binary file has nothing to read).
    fn mark_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let file = self.selected;
        if self.changes.get(file).is_some_and(|(_, diff)| diff.binary.is_none()) {
            self.toggle_viewed(file, window, cx);
        }
    }

    fn copy_branch(&mut self, cx: &mut Context<Self>) {
        let Some(history) = &self.history else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(history.branch.name.clone()));
        self.copied = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1500)).await;
            let _ = this.update(cx, |sheet, cx| {
                sheet.copied = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn weak(cx: &mut Context<Self>) -> WeakEntity<Self> {
        cx.entity().downgrade()
    }
}

// ---- drawing ----

impl ChangesSheet {
    fn header(&self, cx: &mut Context<Self>) -> Div {
        let t = &self.t;
        let sub = div()
            .flex()
            .items_baseline()
            .text_color(t.muted)
            .child(SharedString::from(format!("{} · {} · ", self.ports.session.title, self.ports.session.provider)))
            .child(mono(SharedString::from(self.ports.folder_name()), 12.0, t.muted));
        let copy = button("copy-branch", if self.copied { "Copied" } else { "Copy branch" }, None, Look::Default, t).on_click(cx.listener(|sheet, _, _, cx| sheet.copy_branch(cx)));
        let create = match self.compare_url.clone() {
            Some(url) => button("create-pr", "Create PR", None, Look::Primary, t).on_click(move |_, _, cx| cx.open_url(&url)).into_any_element(),
            None => disabled_button("create-pr", None, "Create PR", Look::Primary, t).into_any_element(),
        };
        let close = button("changes-close", "Close", Some("Esc"), Look::Default, t).on_click(cx.listener(|_, _, _, cx| cx.emit(SheetEvent::Close)));
        div()
            .flex()
            .flex_none()
            .items_end()
            .gap(px(24.0))
            .pt(px(24.0))
            .px(px(40.0))
            .pb(px(20.0))
            .child(div().flex().flex_col().flex_1().min_w_0().gap(px(4.0)).child(serif("Changes", 36.0, 40.0)).child(sub))
            .child(div().flex().items_center().gap(px(8.0)).child(copy).child(create).child(close))
    }

    fn scope_pill(&self, cx: &mut Context<Self>) -> Div {
        let t = &self.t;
        let chosen = self.scope.pill();
        div().flex().flex_none().gap(px(2.0)).p(px(2.0)).border_w(1.0).border_color(t.rule).rounded_full().text_size(px(12.0)).line_height(px(18.0)).children(Scope::PILLS.into_iter().enumerate().map(|(at, scope)| {
            let on = chosen == Some(at);
            let target = scope.clone();
            div()
                .id(SharedString::from(format!("scope-{at}")))
                .px(px(12.0))
                .py(px(3.0))
                .rounded_full()
                .cursor_pointer()
                .whitespace_nowrap()
                .when(on, |s| s.bg(t.chip).text_color(t.ink))
                .when(!on, |s| s.text_color(t.muted).hover(|s| s.text_color(t.ink)))
                .on_click(cx.listener(move |sheet, _, _, cx| sheet.set_scope(target.clone(), cx)))
                .child(scope.label())
        }))
    }

    fn commit_pill(&self, commit: &Commit, cx: &mut Context<Self>) -> Div {
        let t = &self.t;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .pl(px(12.0))
            .pr(px(4.0))
            .py(px(4.0))
            .border_w(1.0)
            .border_color(t.rule)
            .rounded_full()
            .text_size(px(12.0))
            .line_height(px(18.0))
            .child(mono(SharedString::from(commit.short().to_owned()), 12.0, t.muted))
            .child(SharedString::from(commit.title.to_string()))
            .when(!commit.pushed, |p| p.child(div().text_color(t.faint).child("not pushed")))
            .child(
                div()
                    .id("all-changes-chip")
                    .px(px(10.0))
                    .py(px(2.0))
                    .rounded_full()
                    .bg(t.chip)
                    .text_color(t.muted)
                    .cursor_pointer()
                    .on_click(cx.listener(|sheet, _, _, cx| sheet.set_scope(Scope::Everything, cx)))
                    .child("All changes ×"),
            )
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let t = &self.t;
        let (branch, base) = self.history.as_ref().map_or(("", ""), |history| (history.branch.name.as_str(), history.branch.base.as_str()));
        let total = self.changes.len();
        let viewed = self.flags.iter().filter(|flag| **flag).count();
        let (drawn, filled) = viewed::dots(viewed, total);
        let totals = self.changes.totals();
        let scope = match self.scope.commit().and_then(|sha| self.commits().iter().find(|c| &*c.sha == sha)) {
            Some(commit) => self.commit_pill(&commit.clone(), cx),
            None => self.scope_pill(cx),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(20.0))
            .px(px(40.0))
            .pb(px(14.0))
            .border_b_w(1.0)
            .border_color(t.rule)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .font_family(face::MONO)
                    .text_size(px(12.0))
                    .child(div().text_color(t.muted).child(SharedString::from(base.to_owned())))
                    .child(div().text_color(t.faint).child("←"))
                    .child(div().child(SharedString::from(branch.to_owned())))
                    .child(div().text_color(t.faint).child("▾")),
            )
            .child(scope)
            .child(div().flex_1())
            .children((self.comment_count() > 0).then(|| div().flex().items_center().gap(px(6.0)).text_size(px(12.0)).text_color(t.muted).child(bubble(self.comment_count(), t)).child("comments")))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(6.0))
                    .font_family(face::MONO)
                    .text_size(px(12.0))
                    .child(div().text_color(t.muted).child(SharedString::from(words::files(total))))
                    .child(div().text_color(t.added).child(SharedString::from(words::plus(totals.added))))
                    .child(div().text_color(t.alert).child(SharedString::from(words::minus(totals.removed)))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(t.muted)
                    .child(div().flex().gap(px(3.0)).children((0..drawn).map(|at| dot(at < filled, 7.0, t))))
                    .child(SharedString::from(words::viewed(viewed, total))),
            )
    }

    /// Sentences under the toolbar: an open merge, a detached head, no base, a cut diff.
    fn notices(&self) -> Option<Stateful<Div>> {
        let t = &self.t;
        let mut lines = self.history.as_ref().map(|history| history.branch.notices()).unwrap_or_default();
        if self.changes.cut {
            lines.push(words::CUT_NOTICE.to_owned());
        }
        (!lines.is_empty()).then(|| {
            div()
                .id("changes-notices")
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(2.0))
                .px(px(40.0))
                .py(px(8.0))
                .border_b_w(1.0)
                .border_color(t.rule)
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(t.muted)
                .children(lines.into_iter().map(SharedString::from))
        })
    }

    fn file_row(&self, at: usize, cx: &mut gpui::App, sheet: &WeakEntity<Self>) -> AnyElement {
        let t = self.t;
        let Some((_, file)) = self.changes.get(at) else { return div().into_any_element() };
        let viewed = self.flags.get(at).copied().unwrap_or(false);
        let tag = words::list_tag(file);
        let _ = cx;
        let sheet = sheet.clone();
        let selected = at == self.selected;
        div()
            .id(SharedString::from(format!("row-{at}")))
            // As wide as the column: a long folder ends in "…" and the counts stay in view.
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(8.0))
            .py(px(5.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .when(selected, |r| r.bg(t.chip))
            .when(!selected, |r| r.hover(|r| r.bg(t.hover)))
            .on_click(move |_, _, cx| {
                let _ = sheet.update(cx, |sheet, cx| sheet.select(at, cx));
            })
            .child(dot(viewed, 8.0, &t))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_baseline()
                    .child(div().flex_none().child(SharedString::from(file.name().to_owned())))
                    .child(div().min_w_0().ml(px(6.0)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(file.short_dir()))),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_baseline()
                    .gap(px(6.0))
                    .when(self.remarks.comments.open_on(&file.path) > 0, |c| c.child(bubble(self.remarks.comments.open_on(&file.path), &t)))
                    .when(file.binary.is_none(), |c| c.child(counts(file.added, file.removed, &t)))
                    .when(!tag.is_empty(), |c| c.child(div().text_size(px(12.0)).text_color(t.faint).child(tag))),
            )
            .into_any_element()
    }

    fn files_column(&self, cx: &mut Context<Self>) -> Div {
        let t = self.t;
        let sheet = Self::weak(cx);
        let this = cx.entity();
        let (rows, state) = (Rc::clone(&self.rows), self.files_list.clone());
        let flat = !self.scope.groups_by_staging();
        let body = list(state, move |ix, _, cx| match rows.get(ix) {
            Some(FileRow::Heading(staging, n)) => div()
                .px(px(8.0))
                .pt(px(if ix == 0 { 0.0 } else { 14.0 }))
                .pb(px(6.0))
                .child(caps(&format!("{} {n}", staging.heading()), &t))
                .into_any_element(),
            Some(FileRow::File(at)) => this.update(cx, |s, cx| s.file_row(*at, cx, &sheet)),
            None => div().into_any_element(),
        })
        .flex_1();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .when(flat, |c| {
                c.child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_between()
                        .px(px(8.0))
                        .pb(px(6.0))
                        .child(caps(&words::files_heading(self.changes.len()), &t))
                        .child(div().text_size(px(12.0)).text_color(t.faint).child("Tree · List")),
                )
            })
            .child(body)
    }

    fn commit_row(&self, id: impl Into<gpui::ElementId>, title: SharedString, meta: SharedString, selected: bool, scope: Scope, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = &self.t;
        div()
            .id(id)
            .flex()
            .flex_col()
            .flex_none()
            .px(px(8.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .when(selected, |r| r.bg(t.chip))
            .when(!selected, |r| r.hover(|r| r.bg(t.hover)))
            .on_click(cx.listener(move |sheet, _, _, cx| sheet.set_scope(scope.clone(), cx)))
            .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().child(title))
            .child(div().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.0)).line_height(px(18.0)).text_color(t.faint).child(meta))
    }

    fn commits_column(&self, cx: &mut Context<Self>) -> Div {
        let t = self.t;
        let commits = self.commits().to_vec();
        let now = self.ports.clock.now();
        let (staged, not_staged, uncommitted) = self.history.as_ref().map_or((0, 0, 0), |h| (h.branch.staged, h.branch.not_staged, h.branch.staged + h.branch.not_staged));
        let not_pushed = commits.iter().filter(|c| !c.pushed).count();
        let mut rows: Vec<AnyElement> = Vec::with_capacity(commits.len() + 2);
        rows.push(
            self.commit_row("scope-all", "All changes".into(), words::all_changes_meta(commits.len(), uncommitted).into(), matches!(self.scope, Scope::Everything | Scope::Pushed | Scope::NotPushed), Scope::Everything, cx).into_any_element(),
        );
        rows.push(self.commit_row("scope-open", "Not committed".into(), words::uncommitted_meta(staged, not_staged).into(), self.scope == Scope::NotCommitted, Scope::NotCommitted, cx).into_any_element());
        for (at, commit) in commits.iter().enumerate() {
            let selected = self.scope.commit() == Some(&*commit.sha);
            rows.push(self.commit_row(("commit", at), SharedString::from(commit.title.to_string()), words::commit_meta(commit, now).into(), selected, Scope::Commit(Arc::clone(&commit.sha)), cx).into_any_element());
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .max_h(gpui::relative(0.6))
            .border_t_w(1.0)
            .border_color(t.rule)
            .pt(px(14.0))
            .pb(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_between()
                    .px(px(8.0))
                    .pb(px(6.0))
                    .child(caps(&format!("Commits {}", commits.len()), &t))
                    .child(div().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(words::not_pushed_note(not_pushed)))),
            )
            .child(div().id("commit-rows").flex().flex_col().overflow_y_scroll().children(rows))
    }

    fn diff_column(&self, cx: &mut Context<Self>) -> Div {
        let (diff, sheet, t, marks) = (Rc::clone(&self.diff), Self::weak(cx), self.t, self.marks(cx));
        let items = list(self.diff_list.clone(), move |ix, _, _| diff.render(ix, &sheet, &marks, &t)).size_full();
        div().flex().flex_col().flex_1().min_w_0().overflow_hidden().pt(px(5.0)).pl(px(24.0)).pr(px(40.0)).child(items)
    }

    /// A message in the middle of the body.
    fn centered(&self, title: Option<&str>, line: AnyElement) -> Div {
        let t = &self.t;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .text_color(t.muted)
            .children(title.map(|title| serif(title.to_owned(), 28.0, 32.0).text_color(t.ink)))
            .child(line)
    }

    fn empty_body(&self) -> Div {
        let t = &self.t;
        let branch = self.history.as_ref().map_or(("", ""), |h| (h.branch.name.as_str(), h.branch.base.as_str()));
        match (&self.phase, self.changes.is_empty()) {
            (Phase::Reading, _) => self.centered(
                None,
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(16.0))
                    .child(div().flex().gap(px(4.0)).children((0..6).map(|at| dot(at < 3, 9.0, t))))
                    .child(words::READING)
                    .into_any_element(),
            ),
            (Phase::NotGit, _) => self.centered(Some(BlockState::NOT_GIT), div().child(SharedString::from(BlockState::not_git_line(&self.ports.shown_folder()))).into_any_element()),
            (Phase::Missing, _) => self.centered(Some(words::GIT_MISSING), div().child(words::GIT_MISSING_LINE).into_any_element()),
            (Phase::Failed(why), _) => self.centered(Some(words::GIT_FAILED), div().child(SharedString::from(why.clone())).into_any_element()),
            _ if self.scope == Scope::Everything || self.history.is_none() => self.centered(
                Some(words::NOTHING_CHANGED),
                div().flex().gap(px(4.0)).items_baseline().child(mono(SharedString::from(branch.0.to_owned()), 12.0, t.muted)).child(SharedString::from(format!("matches {}.", branch.1))).into_any_element(),
            ),
            _ => self.centered(Some(words::NOTHING_CHANGED), div().child(SharedString::from(words::nothing_in_scope(self.scope.label()))).into_any_element()),
        }
    }
}

impl Render for ChangesSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focused {
            self.focused = true;
            window.focus(&self.focus, cx);
        }
        let t = self.t;
        let ready = matches!(self.phase, Phase::Ready) && !self.changes.is_empty();
        if ready && !self.seeded {
            self.seeded = true;
            self.seed_comments(window, cx);
        }
        let body = if ready {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .w(px(320.0))
                        .gap(px(20.0))
                        .pt(px(16.0))
                        .px(px(16.0))
                        .overflow_hidden()
                        .border_r_w(1.0)
                        .border_color(t.rule)
                        .child(self.files_column(cx))
                        .child(self.commits_column(cx)),
                )
                .child(self.diff_with_bar(cx))
        } else if matches!(self.phase, Phase::Ready) && self.history.as_ref().is_some_and(|history| !history.commits.is_empty()) {
            // The scope is empty but the branch isn't: the commits stay to choose from.
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(div().flex().flex_col().flex_none().w(px(320.0)).justify_end().px(px(16.0)).overflow_hidden().border_r_w(1.0).border_color(t.rule).child(self.commits_column(cx)))
                .child(self.empty_body())
        } else {
            self.empty_body()
        };
        div()
            .id("changes-sheet")
            .key_context(if self.remarks.is_editing() { "ChangesComment" } else { CONTEXT })
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|sheet, event, window, cx| sheet.on_comment_key(event, window, cx)))
            .on_action(cx.listener(|sheet, _: &CommentLine, window, cx| sheet.comment_line(window, cx)))
            .on_action(cx.listener(|sheet, _: &ExtendComment, _, cx| sheet.extend_comment(cx)))
            .on_action(cx.listener(|sheet, _: &SendComments, window, cx| sheet.send_comments(window, cx)))
            .on_action(cx.listener(|sheet, _: &NextFile, _, cx| sheet.step_file(true, cx)))
            .on_action(cx.listener(|sheet, _: &PreviousFile, _, cx| sheet.step_file(false, cx)))
            .on_action(cx.listener(|sheet, _: &MarkViewed, window, cx| sheet.mark_selected(window, cx)))
            .on_action(cx.listener(|sheet, _: &NextUnviewed, _, cx| sheet.next_unviewed(cx)))
            .on_action(cx.listener(|sheet, _: &PreviousCommit, _, cx| sheet.step_commit(false, cx)))
            .on_action(cx.listener(|sheet, _: &NextCommit, _, cx| sheet.step_commit(true, cx)))
            .on_action(cx.listener(|sheet, _: &CycleScope, _, cx| sheet.set_scope(sheet.scope.cycle(), cx)))
            .on_action(cx.listener(|sheet, _: &ToggleFile, window, cx| sheet.toggle_open(sheet.selected, window, cx)))
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(SheetEvent::Close)))
            .on_action(cx.listener(|_, _: &Merge, _, cx| cx.emit(SheetEvent::Merge)))
            .occlude()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .text_size(px(13.0))
            .line_height(px(20.0))
            .child(self.header(cx))
            .children(matches!(self.phase, Phase::Ready).then(|| self.toolbar(cx)))
            .children(self.notices())
            .child(body)
    }
}

/// What the files of a set add up to, for hosts that show it.
pub fn totals(changes: &ChangeSet) -> Totals {
    changes.totals()
}

/// A review with nothing in it, for hosts that build a sheet's model by hand.
pub fn empty_review(history: History) -> Review {
    Review { history, changes: ChangeSet::default(), compare_url: None }
}
