//! The diff column: every file as a card, flattened into rows so only the ones on screen are
//! built. The Waffle diff keeps rows on paper: a changed line carries a 2 px bar and a sign in
//! added or alert, removed code is muted, context comments faint, and unchanged runs fold into
//! one chip row with the enclosing signature.

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{div, prelude::*, transparent_black, AnyElement, Div, Entity, FontWeight, SharedString, Stateful, WeakEntity};
use waffle::button::{button, Look};
use waffle::field::area::TextArea;
use waffle::keytext::chord;
use waffle::zoom::Borders;
use waffle::px;
use waffle::text::key_hint;
use waffle::theme::face;
use waffle::{Caps, Waffle};

use super::parts::{bubble, counts, dot};
use crate::domain::comments::{Comment, Status};
use super::sheet::ChangesSheet;
use crate::domain::changes::{ChangeSet, Staging};
use crate::domain::diff::{DiffLine, FileChange, FileDiff, LineKind};
use crate::domain::words;

/// What one row of the column is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// The file's header.
    Header,
    /// Unchanged lines left out before a hunk.
    Fold {
        /// The hunk it precedes.
        hunk: u32,
        /// How many lines.
        lines: u32,
    },
    /// A line of a hunk.
    Line {
        /// Which hunk.
        hunk: u32,
        /// Which line of it.
        line: u32,
    },
    /// A sentence under the header: nothing to show, or the diff was cut.
    Note,
    /// A comment or the comment editor, under the line it is about (an index into the inlines).
    Inline(u32),
}

/// The line the pointer or the keyboard is on, and the run it extends over.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cursor {
    /// Which file (in list order).
    pub file: u32,
    /// Which hunk.
    pub hunk: u32,
    /// The line where the run began.
    pub anchor: u32,
    /// The line the run reaches (where it moves with Shift+Down).
    pub at: u32,
}

impl Cursor {
    /// The run's first and last line, in order.
    pub fn span(&self) -> (u32, u32) {
        (self.anchor.min(self.at), self.anchor.max(self.at))
    }

    fn covers(&self, file: u32, hunk: u32, line: u32) -> bool {
        let (from, to) = self.span();
        self.file == file && self.hunk == hunk && (from..=to).contains(&line)
    }
}

/// What stands under a line.
pub enum What {
    /// A comment that is written.
    Saved {
        /// The comment.
        comment: Comment,
        /// Its lines changed since.
        outdated: bool,
    },
    /// The comment being written or edited.
    Editor {
        /// "lines 73–75".
        label: String,
        /// Whether it is a new comment (not an edit).
        new: bool,
        /// Where the words go.
        area: Entity<TextArea>,
    },
}

/// A comment or the editor, with the line it stands under.
pub struct Inline {
    /// Which file (in list order).
    pub file: u32,
    /// Which hunk.
    pub hunk: u32,
    /// The line it stands under.
    pub line: u32,
    /// What it is.
    pub what: What,
}

/// What the column shows of the person's comments: the rows under lines, and each file's count.
#[derive(Default)]
pub struct Remarked {
    /// The comments and the editor, in place.
    pub inlines: Vec<Inline>,
    /// Per file (list order): how many comments are open on it.
    pub counts: Vec<usize>,
}

/// What changes without the rows changing: where the cursor is and which lines carry a comment.
#[derive(Clone, Default)]
pub struct Marks {
    /// The cursor.
    pub cursor: Option<Cursor>,
    /// The lines (file, hunk, line) with a comment under them.
    pub dots: Rc<HashSet<(u32, u32, u32)>>,
    /// The keys are drawn for a Mac.
    pub mac: bool,
}

/// One row of the column.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Item {
    /// Which file (in list order).
    pub file: u32,
    /// What the row is.
    pub kind: Kind,
    /// The last row of its card: it closes the border.
    pub last: bool,
}

/// The column's rows and the facts they are drawn from.
pub struct DiffView {
    changes: Arc<ChangeSet>,
    items: Vec<Item>,
    starts: Vec<usize>,
    open: Vec<bool>,
    viewed: Vec<bool>,
    remarked: Remarked,
}

impl DiffView {
    /// Flattens `changes`: `open[i]` says whether file `i` shows its lines, `viewed[i]` whether
    /// it is marked.
    pub fn build(changes: Arc<ChangeSet>, open: Vec<bool>, viewed: Vec<bool>) -> Self {
        Self::build_with(changes, open, viewed, Remarked::default())
    }

    /// Like `build`, with the comments of the session in place.
    pub fn build_with(changes: Arc<ChangeSet>, open: Vec<bool>, viewed: Vec<bool>, remarked: Remarked) -> Self {
        let mut items = Vec::new();
        let mut starts = Vec::with_capacity(open.len());
        for (at, is_open) in open.iter().enumerate() {
            let Some((_, file)) = changes.get(at) else { break };
            starts.push(items.len());
            let file_ix = at as u32;
            items.push(Item { file: file_ix, kind: Kind::Header, last: !*is_open });
            if !*is_open {
                continue;
            }
            let folds = file.folds();
            for (h, hunk) in file.hunks.iter().enumerate() {
                if folds[h] > 0 {
                    items.push(Item { file: file_ix, kind: Kind::Fold { hunk: h as u32, lines: folds[h] }, last: false });
                }
                for line in 0..hunk.lines.len() {
                    items.push(Item { file: file_ix, kind: Kind::Line { hunk: h as u32, line: line as u32 }, last: false });
                    for n in (0..remarked.inlines.len()).filter(|n| remarked.inlines[*n].file == file_ix && remarked.inlines[*n].hunk == h as u32 && remarked.inlines[*n].line == line as u32) {
                        items.push(Item { file: file_ix, kind: Kind::Inline(n as u32), last: false });
                    }
                }
            }
            if file.hunks.is_empty() || file.cut {
                items.push(Item { file: file_ix, kind: Kind::Note, last: false });
            }
            if let Some(end) = items.last_mut() {
                end.last = true;
            }
        }
        Self { changes, items, starts, open, viewed, remarked }
    }

    /// How many rows.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// There are no rows.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The row where file `file` starts.
    pub fn start_of(&self, file: usize) -> usize {
        self.starts.get(file).copied().unwrap_or(0)
    }

    /// Whether file `file` shows its lines.
    pub fn is_open(&self, file: usize) -> bool {
        self.open.get(file).copied().unwrap_or(false)
    }

    /// Draws row `ix`.
    pub fn render(&self, ix: usize, sheet: &WeakEntity<ChangesSheet>, marks: &Marks, t: &Waffle) -> AnyElement {
        let Some(item) = self.items.get(ix).copied() else { return div().into_any_element() };
        let Some((staging, file)) = self.changes.get(item.file as usize) else { return div().into_any_element() };
        let first = item.kind == Kind::Header;
        // Cards stand 8 px apart.
        let gap = if first && item.file > 0 { 8.0 } else { 0.0 };
        let body = match item.kind {
            Kind::Header => header(item.file as usize, file, staging, self.remarked.counts.get(item.file as usize).copied().unwrap_or(0), self.is_open(item.file as usize), self.viewed.get(item.file as usize).copied().unwrap_or(false), item.last, sheet, t).into_any_element(),
            Kind::Fold { hunk, lines } => fold(lines, file.hunks.get(hunk as usize).map_or("", |h| &h.signature), t).into_any_element(),
            Kind::Line { hunk, line } => match file.hunks.get(hunk as usize).and_then(|h| h.lines.get(line as usize)) {
                Some(row) => {
                    let after = self.items.get(ix + 1).is_some_and(|next| matches!(next.kind, Kind::Line { .. }) && next.file == item.file);
                    let before = ix > 0 && matches!(self.items[ix - 1].kind, Kind::Line { .. });
                    let at = (item.file, hunk, line);
                    let cursor = marks.cursor.filter(|c| c.covers(at.0, at.1, at.2));
                    let state = LineState { selected: cursor.is_some(), hover: marks.cursor.is_some_and(|c| c.file == at.0 && c.hunk == at.1 && c.at == at.2), dotted: marks.dots.contains(&at), at, ix };
                    code(row, !before, !after, state, sheet, t).into_any_element()
                }
                None => div().into_any_element(),
            },
            Kind::Note => note(file, t).into_any_element(),
            Kind::Inline(n) => match self.remarked.inlines.get(n as usize) {
                Some(inline) => inline_row(inline, sheet, marks, t),
                None => div().into_any_element(),
            },
        };
        div().pt(px(gap)).child(shell(body, first, item.last, t)).into_any_element()
    }
}

/// One row of a card: the card's side borders, its top on the first row and its bottom on the last.
fn shell(content: AnyElement, first: bool, last: bool, t: &Waffle) -> Div {
    let row = div().border_l_w(1.0).border_r_w(1.0).border_color(t.rule).overflow_hidden().child(content);
    let row = if first { row.border_t_w(1.0).rounded_t(px(8.0)) } else { row };
    if last {
        row.border_b_w(1.0).rounded_b(px(8.0))
    } else {
        row
    }
}

#[allow(clippy::too_many_arguments)]
fn header(file_ix: usize, file: &FileDiff, staging: Option<Staging>, comments: usize, open: bool, viewed: bool, last: bool, sheet: &WeakEntity<ChangesSheet>, t: &Waffle) -> Stateful<Div> {
    let toggle = sheet.clone();
    let name: Div = match &file.change {
        FileChange::Renamed(from) => div()
            .flex()
            .flex_none()
            .gap(px(8.0))
            .font_family(face::MONO)
            .child(div().text_color(t.muted).child(SharedString::from(from.rsplit('/').next().unwrap_or(from).to_owned())))
            .child(div().text_color(t.faint).child("→"))
            .child(div().child(SharedString::from(file.name().to_owned()))),
        FileChange::Deleted => div().flex_none().font_family(face::MONO).text_color(t.muted).line_through().child(SharedString::from(file.name().to_owned())),
        _ => div().flex_none().font_family(face::MONO).child(SharedString::from(file.name().to_owned())),
    };
    let meta = if file.is_large() { words::large_meta(file) } else { words::header_meta(file, staging.map(Staging::word)) };
    let show_diff = file.is_large() && !open;
    let right = if file.binary.is_some() {
        div().text_color(t.faint).child(words::change_tag(file)).into_any_element()
    } else {
        counts(file.added, file.removed, t).into_any_element()
    };
    let sheet_for_view = sheet.clone();
    let sheet_for_more = sheet.clone();
    let sheet_for_diff = sheet.clone();
    let viewed_control = div()
        .id(SharedString::from(format!("viewed-{file_ix}")))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.0))
        .cursor_pointer()
        .text_color(t.muted)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            let _ = sheet_for_view.update(cx, |sheet, cx| sheet.toggle_viewed(file_ix, window, cx));
        })
        .child(dot(viewed, 8.0, t))
        .child(if viewed { div().child("Viewed") } else { div().flex().gap(px(3.2)).child("Mark viewed").child(key_hint("V", Caps::on(t))) });
    div()
        .id(SharedString::from(format!("file-{file_ix}")))
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(12.0))
        .py(px(8.0))
        .text_size(px(12.0))
        .line_height(px(20.0))
        .cursor_pointer()
        .when(!last, |h| h.border_b_w(1.0).border_color(t.rule))
        .on_click(move |_, window, cx| {
            let _ = toggle.update(cx, |sheet, cx| sheet.toggle_open(file_ix, window, cx));
        })
        .child(div().w(px(12.0)).flex_none().text_color(t.faint).child(if open { "▾" } else { "▸" }))
        .child(name)
        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(t.faint).child(SharedString::from(meta)))
        .child(div().flex_1())
        .when(comments > 0, |h| h.child(bubble(comments, t)))
        .when(show_diff, |h| {
            h.child(
                div()
                    .id(SharedString::from(format!("show-{file_ix}")))
                    .flex_none()
                    .text_color(t.ink)
                    .underline()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let _ = sheet_for_diff.update(cx, |sheet, cx| sheet.toggle_open(file_ix, window, cx));
                    })
                    .child(words::SHOW_DIFF),
            )
        })
        .child(right)
        .when(file.binary.is_none() && !matches!(file.change, FileChange::Deleted), |h| h.child(viewed_control))
        .child(
            div()
                .id(SharedString::from(format!("more-{file_ix}")))
                .flex_none()
                .text_color(t.faint)
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = sheet_for_more.update(cx, |sheet, cx| sheet.copy_path(file_ix, cx));
                })
                .child("⋯"),
        )
}

/// "↕ 67 unchanged lines  pub fn allowed_by(…)".
fn fold(lines: u32, signature: &str, t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(12.0))
        .py(px(4.0))
        .bg(t.chip)
        .text_size(px(12.0))
        .line_height(px(20.0))
        .text_color(t.faint)
        .child("↕")
        .child(words::unchanged(lines))
        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(face::MONO).text_color(t.muted).child(SharedString::from(signature.to_owned())))
}

/// What a comment link does to the sheet.
type Act = Box<dyn Fn(&mut ChangesSheet, &mut gpui::Window, &mut gpui::Context<ChangesSheet>)>;

/// What a line is to the comments: in the run, under the cursor, with a comment under it.
#[derive(Clone, Copy)]
struct LineState {
    selected: bool,
    hover: bool,
    dotted: bool,
    at: (u32, u32, u32),
    ix: usize,
}

/// A line: the gutter (a `+` under the cursor, a dot where a comment stands), both numbers in
/// faint, the bar and sign, then the code. Rows stay on paper; a line in the run takes the hover tint.
fn code(line: &DiffLine, first: bool, last: bool, state: LineState, sheet: &WeakEntity<ChangesSheet>, t: &Waffle) -> Stateful<Div> {
    let (sign, color, text_color) = match line.kind {
        LineKind::Added => ("+", t.added, t.ink),
        LineKind::Removed => ("−", t.alert, t.muted),
        LineKind::Context => ("", transparent_black(), if line.is_comment() { t.faint } else { t.ink }),
    };
    let number = |width: f32, n: Option<u32>| div().w(px(width)).flex_none().text_right().text_color(t.faint).child(n.map_or_else(SharedString::default, |n| SharedString::from(n.to_string())));
    let text: SharedString = if line.text.contains('\t') { line.text.replace('\t', "    ").into() } else { SharedString::from(line.text.clone()) };
    let (file, hunk, at) = state.at;
    let on_hover = sheet.clone();
    let on_click = sheet.clone();
    let on_plus = sheet.clone();
    let cursor = Cursor { file, hunk, anchor: at, at };
    let gutter = div()
        .id(("comment-plus", state.ix))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(18.0))
        .child(if state.hover {
            div()
                .size(px(16.0))
                .rounded(px(4.0))
                .bg(t.ink)
                .text_color(t.paper)
                .text_size(px(13.0))
                .line_height(px(16.0))
                .text_center()
                .font_family(face::SANS)
                .cursor_pointer()
                .child("+")
                .into_any_element()
        } else if state.dotted {
            div().size(px(6.0)).rounded_full().bg(t.ink).into_any_element()
        } else {
            div().into_any_element()
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            let _ = on_plus.update(cx, |sheet, cx| {
                sheet.point_at(cursor, false, cx);
                sheet.comment_line(window, cx);
            });
        });
    div()
        .id(("line", state.ix))
        .flex()
        .h(px(20.0 + if first { 4.0 } else { 0.0 } + if last { 4.0 } else { 0.0 }))
        .pt(px(if first { 4.0 } else { 0.0 }))
        .pb(px(if last { 4.0 } else { 0.0 }))
        .font_family(face::MONO)
        .text_size(px(12.0))
        .line_height(px(20.0))
        .when(state.selected, |row| row.bg(t.hover))
        .on_hover(move |hovered, _, cx| {
            if *hovered {
                let _ = on_hover.update(cx, |sheet, cx| sheet.point_at(cursor, false, cx));
            }
        })
        .on_click(move |event, _, cx| {
            let extend = event.modifiers().shift;
            let _ = on_click.update(cx, |sheet, cx| sheet.point_at(cursor, extend, cx));
        })
        .child(gutter)
        .child(number(40.0, line.old))
        .child(number(44.0, line.new))
        .child(div().w(px(28.0)).ml(px(8.0)).flex_none().text_center().border_l_w(2.0).border_color(color).text_color(color).child(sign))
        .child(div().whitespace_nowrap().text_color(text_color).child(text))
}

/// A comment card under its line, or the editor.
fn inline_row(inline: &Inline, sheet: &WeakEntity<ChangesSheet>, marks: &Marks, t: &Waffle) -> AnyElement {
    let card = div().flex().flex_col().mx(px(16.0)).my(px(6.0)).ml(px(138.0)).rounded(px(8.0)).bg(t.paper).font_family(face::SANS).text_size(px(13.0)).line_height(px(20.0)).text_color(t.ink);
    match &inline.what {
        What::Saved { comment, outdated } => {
            let (edit, delete) = (sheet.clone(), sheet.clone());
            let id = comment.id;
            let when = match &comment.status {
                Status::Draft => format!("{} not sent yet", comment.at),
                Status::Sent { at, .. } => format!("sent {at}"),
                Status::Addressed { at } => format!("sent {at}"),
            };
            let said = if *outdated { format!("{} · outdated, the line changed since", comment.anchor.label()) } else { format!("{} · {when}", comment.anchor.label()) };
            let link = |name: &'static str, on: Act, owner: WeakEntity<ChangesSheet>| {
                div().id(name).cursor_pointer().on_click(move |_, window, cx| {
                    let _ = owner.update(cx, |sheet, cx| on(sheet, window, cx));
                })
            };
            let draft = comment.is_draft();
            let addressed = matches!(comment.status, Status::Addressed { .. });
            let resolve = sheet.clone();
            card.border_w(1.0)
                .border_color(t.rule)
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(8.0))
                        .px(px(12.0))
                        .pt(px(8.0))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("You"))
                        .child(div().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(said)))
                        .child(div().flex_1())
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .text_size(px(12.0))
                                .text_color(t.muted)
                                .when(draft, |row| row.child(link("comment-edit", Box::new(move |s, w, cx| s.edit_comment(id, w, cx)), edit).child("Edit")).child("·").child(link("comment-delete", Box::new(move |s, _, cx| s.delete_comment(id, cx)), delete).child("Delete")))
                                .when(!draft && !addressed, |row| row.child(link("comment-resolve", Box::new(move |s, _, cx| s.resolve_comment(id, cx)), resolve.clone()).child("Resolve"))),
                        ),
                )
                .child(div().px(px(12.0)).pt(px(4.0)).pb(px(if addressed { 4.0 } else { 10.0 })).when(*outdated || addressed, |b| b.text_color(t.muted)).child(SharedString::from(comment.body.clone())))
                .when(addressed, |card| {
                    card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(12.0))
                            .pb(px(8.0))
                            .child(div().flex().gap(px(4.0)).text_size(px(12.0)).text_color(t.added).child(div().font_family(face::MARKS).child("✓")).child("addressed"))
                            .child(div().flex_1())
                            .child(button("comment-resolve-btn", "Resolve", None, Look::Default, t).on_click(move |_, _, cx| {
                                let _ = resolve.update(cx, |sheet, cx| sheet.resolve_comment(id, cx));
                            })),
                    )
                })
                .into_any_element()
        }
        What::Editor { label, new, area } => {
            let (save, cancel) = (sheet.clone(), sheet.clone());
            let said = if *new { format!("{label} · new comment") } else { format!("{label} · editing") };
            card.border_w(1.0)
                .border_color(t.faint)
                .child(div().flex().items_baseline().gap(px(8.0)).px(px(12.0)).pt(px(8.0)).child(div().font_weight(FontWeight::SEMIBOLD).child("You")).child(div().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(said))))
                .child(div().mx(px(8.0)).mt(px(6.0)).px(px(12.0)).py(px(6.0)).rounded(px(6.0)).border_w(2.0).border_color(t.ink).child(area.clone()))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .p(px(8.0))
                        .child(button("comment-save", "Add comment", Some(&chord(&["Mod", "Enter"], marks.mac)), Look::Primary, t).on_click(move |_, window, cx| {
                            let _ = save.update(cx, |sheet, cx| sheet.save_comment(window, cx));
                        }))
                        .child(button("comment-cancel", "Cancel", Some("Esc"), Look::Default, t).on_click(move |_, _, cx| {
                            let _ = cancel.update(cx, |sheet, cx| sheet.cancel_comment(cx));
                        })),
                )
                .into_any_element()
        }
    }
}

/// What stands where there are no lines to show.
fn note(file: &FileDiff, t: &Waffle) -> Div {
    let text = if file.cut { words::FILE_TOO_BIG } else { words::NO_LINES };
    div().px(px(12.0)).py(px(8.0)).text_size(px(12.0)).line_height(px(20.0)).text_color(t.faint).font_weight(FontWeight::NORMAL).child(text)
}
