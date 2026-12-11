//! The sheet's comments: the cursor on a line, the editor, saving, sending and the bar that
//! says how many drafts wait. The domain (`domain::comments`) holds the rules; this module is
//! the sheet answering the person.

use std::collections::HashSet;
use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, Div, Focusable, KeyDownEvent, SharedString, Window};
use waffle::button::{button, Look};
use waffle::field::area::TextArea;
use waffle::field::FieldEvent;
use waffle::keytext::{hint, is_mac};
use waffle::zoom::Borders;
use waffle::{px, Waffle};

use super::{ChangesSheet, Phase, SheetEvent};
use crate::domain::comments::{Anchor, Comments};
use crate::interface::diffview::{Cursor, Inline, Marks, Remarked, What};
use crate::interface::parts::bubble;

/// The words of the bar and the editor.
mod words {
    /// "3 comments on 2 files, not sent".
    pub fn bar(count: usize, files: usize) -> String {
        format!("{count} comment{} on {files} file{}, not sent", if count == 1 { "" } else { "s" }, if files == 1 { "" } else { "s" })
    }
}

/// The comment being written: a new one, or an edit of draft `id`.
pub(super) struct Editing {
    id: Option<u64>,
    anchor: Anchor,
    at: (u32, u32, u32),
    area: gpui::Entity<TextArea>,
}

/// The session's comments and where the person is in them.
#[derive(Default)]
pub(super) struct Remarks {
    pub(super) comments: Comments,
    pub(super) cursor: Option<Cursor>,
    editing: Option<Editing>,
}

impl Remarks {
    /// The editor is open: the sheet's single keys leave the keyboard to it.
    pub(in crate::interface) fn is_editing(&self) -> bool {
        self.editing.is_some()
    }
}

/// Comments to draw the design's states with: set by the app's `--comments` flag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeedComments {
    /// Two drafts, a third being written (the design's sheet).
    Drafting,
    /// The same, after they were sent and a turn touched the file.
    Sent,
}

impl gpui::Global for SeedComments {}

fn now() -> String {
    chrono::Local::now().format("%-I:%M %p").to_string()
}

impl ChangesSheet {
    /// What the diff column draws of comments: the cards, the editor, each file's count.
    pub(in crate::interface) fn remarked(&self) -> Remarked {
        let mut inlines = Vec::new();
        for (file_ix, (_, file)) in self.changes.files().enumerate() {
            for comment in self.remarks.comments.all().iter().filter(|c| c.anchor.path == file.path) {
                let Some((hunk, line)) = comment.anchor.locate(file) else { continue };
                if self.remarks.editing.as_ref().is_some_and(|e| e.id == Some(comment.id)) {
                    continue;
                }
                inlines.push(Inline { file: file_ix as u32, hunk: hunk as u32, line: line as u32, what: What::Saved { outdated: comment.anchor.is_outdated(file), comment: comment.clone() } });
            }
        }
        if let Some(editing) = &self.remarks.editing {
            let (file, hunk, line) = editing.at;
            inlines.push(Inline { file, hunk, line, what: What::Editor { label: editing.anchor.label(), new: editing.id.is_none(), area: editing.area.clone() } });
        }
        let counts = self.changes.files().map(|(_, file)| self.remarks.comments.open_on(&file.path)).collect();
        Remarked { inlines, counts }
    }

    /// The cursor, and the lines with a comment under them, for the rows.
    pub(in crate::interface) fn marks(&self, cx: &gpui::App) -> Marks {
        Marks { cursor: self.remarks.cursor, dots: Rc::clone(&self.dots), mac: is_mac(cx) }
    }

    /// The lines with a comment: recomputed when comments change.
    fn refresh_dots(&mut self) {
        let mut dots = HashSet::new();
        for (file_ix, (_, file)) in self.changes.files().enumerate() {
            for comment in self.remarks.comments.all().iter().filter(|c| c.anchor.path == file.path) {
                if let Some((hunk, line)) = comment.anchor.locate(file) {
                    dots.insert((file_ix as u32, hunk as u32, line as u32));
                }
            }
        }
        self.dots = Rc::new(dots);
    }

    /// Builds the rows again where the comments changed, keeping the place in the column.
    fn rebuild_in_place(&mut self, cx: &mut Context<Self>) {
        let top = self.diff_list.logical_scroll_top();
        self.refresh_dots();
        self.rebuild(false);
        if top.item_ix < self.diff.len() {
            self.diff_list.scroll_to(top);
        }
        cx.notify();
    }

    /// Puts the cursor on a line (the pointer is there), or extends the run to it (Shift-click).
    pub(in crate::interface) fn point_at(&mut self, mut at: Cursor, extend: bool, cx: &mut Context<Self>) {
        if self.remarks.is_editing() {
            return;
        }
        if extend {
            if let Some(held) = self.remarks.cursor.filter(|c| c.file == at.file && c.hunk == at.hunk) {
                at.anchor = held.anchor;
            }
        }
        if self.remarks.cursor != Some(at) {
            self.remarks.cursor = Some(at);
            cx.notify();
        }
    }

    /// Shift+↓: the run reaches one line further, inside its hunk.
    pub(in crate::interface) fn extend_comment(&mut self, cx: &mut Context<Self>) {
        let Some(mut cursor) = self.remarks.cursor else { return };
        let lines = self.changes.get(cursor.file as usize).and_then(|(_, file)| file.hunks.get(cursor.hunk as usize)).map_or(0, |hunk| hunk.lines.len() as u32);
        if cursor.at + 1 < lines && !self.remarks.is_editing() {
            cursor.at += 1;
            self.remarks.cursor = Some(cursor);
            cx.notify();
        }
    }

    /// C: opens the editor on the cursor's run, or on the selected file's first changed line.
    pub(in crate::interface) fn comment_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.remarks.is_editing() {
            return;
        }
        let cursor = self.remarks.cursor.or_else(|| {
            let file = self.changes.get(self.selected)?.1;
            let (hunk, line) = file.hunks.iter().enumerate().find_map(|(h, hunk)| hunk.lines.iter().position(|l| l.kind != crate::domain::diff::LineKind::Context).map(|l| (h, l)))?;
            Some(Cursor { file: self.selected as u32, hunk: hunk as u32, anchor: line as u32, at: line as u32 })
        });
        if let Some(cursor) = cursor {
            self.open_editor(cursor, None, "", window, cx);
        }
    }

    fn open_editor(&mut self, cursor: Cursor, id: Option<u64>, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, file)) = self.changes.get(cursor.file as usize) else { return };
        let Some(hunk) = file.hunks.get(cursor.hunk as usize) else { return };
        let (from, to) = cursor.span();
        let Some(anchor) = Anchor::of(&file.path, hunk, from as usize, (to as usize).min(hunk.lines.len().saturating_sub(1))) else { return };
        let area = cx.new(|cx| TextArea::new("Say what to change", None, cx));
        area.update(cx, |area, cx| area.set_text(text, window, cx));
        cx.subscribe_in(&area, window, |_, area, event: &FieldEvent, window, cx| match event {
            // Enter writes a new line; ⌘↵ saves.
            FieldEvent::Submit => area.update(cx, |area, cx| area.insert("\n", window, cx)),
            FieldEvent::Escape => {}
            FieldEvent::Changed => cx.notify(),
        })
        .detach();
        window.focus(&area.focus_handle(cx), cx);
        self.remarks.cursor = Some(cursor);
        self.remarks.editing = Some(Editing { id, anchor, at: (cursor.file, cursor.hunk, to), area });
        self.rebuild_in_place(cx);
    }

    /// Edit on a draft: its words come back into the editor.
    pub(in crate::interface) fn edit_comment(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.remarks.is_editing() {
            return;
        }
        let Some(comment) = self.remarks.comments.get(id).cloned() else { return };
        let Some((file_ix, (_, file))) = self.changes.files().enumerate().find(|(_, (_, f))| f.path == comment.anchor.path) else { return };
        let Some((hunk, line)) = comment.anchor.locate(file) else { return };
        let span = comment.anchor.quoted.len().saturating_sub(1) as u32;
        let cursor = Cursor { file: file_ix as u32, hunk: hunk as u32, anchor: (line as u32).saturating_sub(span), at: line as u32 };
        self.open_editor(cursor, Some(id), &comment.body, window, cx);
    }

    /// Add comment (⌘↵): keeps the words as a draft; an empty comment is dropped.
    pub(in crate::interface) fn save_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = self.remarks.editing.take() else { return };
        let body = editing.area.read(cx).text().trim().to_owned();
        if !body.is_empty() {
            match editing.id {
                Some(id) => self.remarks.comments.edit(id, &body),
                None => {
                    self.remarks.comments.add(editing.anchor, &body, &now());
                }
            }
        }
        window.focus(&self.focus, cx);
        self.rebuild_in_place(cx);
    }

    /// Cancel (Esc): the editor closes and nothing is kept.
    pub(in crate::interface) fn cancel_comment(&mut self, cx: &mut Context<Self>) {
        if self.remarks.editing.take().is_some() {
            self.rebuild_in_place(cx);
        }
    }

    /// Delete on a draft.
    pub(in crate::interface) fn delete_comment(&mut self, id: u64, cx: &mut Context<Self>) {
        self.remarks.comments.delete(id);
        self.rebuild_in_place(cx);
    }

    /// Resolve on a comment the agent addressed.
    pub(in crate::interface) fn resolve_comment(&mut self, id: u64, cx: &mut Context<Self>) {
        self.remarks.comments.resolve(id);
        self.rebuild_in_place(cx);
    }

    /// Discard all: every draft goes.
    pub(in crate::interface) fn discard_comments(&mut self, cx: &mut Context<Self>) {
        self.remarks.comments.discard_drafts();
        self.rebuild_in_place(cx);
    }

    /// Send comments (⌘⇧↵): the drafts leave as one message and stay on their lines as sent.
    pub(in crate::interface) fn send_comments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.remarks.is_editing() {
            self.save_comment(window, cx);
        }
        if self.remarks.comments.draft_count() == 0 {
            return;
        }
        let message = self.remarks.comments.message();
        let prints: std::collections::HashMap<String, u64> = self.changes.files().map(|(_, file)| (file.path.clone(), file.fingerprint())).collect();
        self.remarks.comments.mark_sent(&now(), |path| prints.get(path).copied().unwrap_or(0));
        self.rebuild_in_place(cx);
        cx.emit(SheetEvent::SendComments(message));
    }

    /// After a read: a sent comment whose file now reads differently was addressed.
    pub(in crate::interface) fn settle_comments(&mut self) {
        let prints: std::collections::HashMap<String, u64> = self.changes.files().map(|(_, file)| (file.path.clone(), file.fingerprint())).collect();
        self.remarks.comments.settle(|path| prints.get(path).copied());
        self.refresh_dots();
    }

    /// Keys while the editor is open: Esc cancels, ⌘↵ saves, ⌘⇧↵ saves and sends.
    pub(in crate::interface) fn on_comment_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.remarks.is_editing() {
            return;
        }
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" {
            self.cancel_comment(cx);
            window.focus(&self.focus, cx);
            cx.stop_propagation();
        } else if keystroke.key == "enter" && keystroke.modifiers.secondary(cx) {
            if keystroke.modifiers.shift {
                self.send_comments(window, cx);
            } else {
                self.save_comment(window, cx);
            }
            cx.stop_propagation();
        }
    }

    /// The design's states: seeds comments on the sample sheet.
    pub(in crate::interface) fn seed_comments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(seed) = cx.try_global::<SeedComments>().copied() else { return };
        if !self.remarks.comments.all().is_empty() || self.remarks.is_editing() {
            return;
        }
        let add = |this: &mut Self, path_end: &str, first: u32, last: u32, body: &str, at: &str| {
            let Some((file_ix, (_, file))) = this.changes.files().enumerate().find(|(_, (_, f))| f.path.ends_with(path_end)) else { return };
            for hunk in &file.hunks {
                let find = |n: u32| hunk.lines.iter().position(|l| l.new == Some(n));
                if let (Some(a), Some(b)) = (find(first), find(last)) {
                    if let Some(anchor) = Anchor::of(&file.path, hunk, a, b) {
                        this.remarks.comments.add(anchor, body, at);
                        let _ = file_ix;
                    }
                }
            }
        };
        add(self, "permission_rule.rs", 71, 71, "Calling specs() twice walks the rules twice. Fine at this size, but say so in a comment or collect once.", "2:41 PM");
        add(self, "prompt.rs", 112, 112, "Keep the old wording for Deny.", "2:42 PM");
        match seed {
            SeedComments::Drafting => {
                let found = self.changes.files().enumerate().find(|(_, (_, f))| f.path.ends_with("permission_rule.rs")).and_then(|(file, (_, f))| {
                    f.hunks.iter().enumerate().find_map(|(h, hunk)| Some((file as u32, h as u32, hunk.lines.iter().position(|l| l.new == Some(73))? as u32, hunk.lines.iter().position(|l| l.new == Some(75))? as u32)))
                });
                if let Some((file, hunk, a, b)) = found {
                    self.refresh_dots();
                    self.open_editor(Cursor { file, hunk, anchor: a, at: b }, None, "An empty rule list now returns false, so a Bash call with no rules is denied. Was allow intended? Add a test either way.", window, cx);
                }
            }
            SeedComments::Sent => {
                add(self, "permission_rule.rs", 73, 75, "An empty rule list now returns false, so a Bash call with no rules is denied. Was allow intended? Add a test either way.", "2:43 PM");
                let prints: std::collections::HashMap<String, u64> = self.changes.files().map(|(_, file)| (file.path.clone(), file.fingerprint())).collect();
                self.remarks.comments.mark_sent("2:44 PM", |path| prints.get(path).copied().unwrap_or(0));
                self.remarks.comments.settle(|_| None);
                self.rebuild_in_place(cx);
            }
        }
        self.rebuild_in_place(cx);
    }

    /// The diff column with the bar of waiting comments under it.
    pub(in crate::interface) fn diff_with_bar(&self, cx: &mut Context<Self>) -> Div {
        let comments = &self.remarks.comments;
        let drafts = comments.draft_count();
        div().flex().flex_col().flex_1().min_w_0().min_h_0().child(self.diff_column(cx)).children((drafts > 0 && matches!(self.phase, Phase::Ready)).then(|| self.bar(drafts, cx)))
    }

    fn bar(&self, drafts: usize, cx: &mut Context<Self>) -> AnyElement {
        let t: &Waffle = &self.t;
        let comments = &self.remarks.comments;
        let send = button("comments-send", "Send comments", Some(&hint(&["Mod", "Shift", "Enter"], cx)), Look::Primary, t).on_click(cx.listener(|sheet, _, window, cx| sheet.send_comments(window, cx)));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .mt(px(12.0))
            .pt(px(12.0))
            .pb(px(14.0))
            .pl(px(24.0))
            .pr(px(40.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .child(bubble(drafts, t))
            .child(SharedString::from(words::bar(drafts, comments.draft_files())))
            .child(div().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(format!("sent with their lines, {}", comments.cost()))))
            .child(div().flex_1())
            .child(div().id("comments-discard").mr(px(4.0)).cursor_pointer().text_color(t.muted).child("Discard all").on_click(cx.listener(|sheet, _, _, cx| sheet.discard_comments(cx))))
            .child(send)
            .into_any_element()
    }

    /// The toolbar's "3 comments" count, when any are open.
    pub(in crate::interface) fn comment_count(&self) -> usize {
        self.remarks.comments.open_count()
    }
}
