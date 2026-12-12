//! The Branch block of a session that works in its own worktree (or in your folder, or in no
//! git folder): the rail's block grown by one row, "Merge into main…" with the ⋯ menu, and a
//! line or two for each phase of the worktree's life. Numbers follow `WorktreesRewind.tsx`
//! (`BranchBlock`, `BranchMenu`, `WhereBlock`).

use std::rc::Rc;

use gpui::{deferred, div, prelude::*, relative, AnyElement, App, Div, FontWeight, SharedString, Window};
use waffle::button::{button, disabled_button, Look};
use waffle::hatch::hatch;
use waffle::text::{mono, tracked};
use waffle::theme::face;
use waffle::zoom::Borders;
use waffle::{px, Waffle};

use super::parts::counts;
use crate::domain::worktree::{Count, MenuAction, Note, Phase, Span, Tone, WorktreeView, Where, NOTHING_TO_MERGE};

/// What the block asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    /// "Review changes": the Changes sheet over this worktree.
    Review,
    /// "Merge into main…": the merge sheet.
    Merge,
    /// "Update from main": a turn in the worktree that brings the base in.
    UpdateFromBase,
    /// "Recreate the worktree".
    Recreate,
    /// "Remove worktree" (the merged state's button).
    Remove,
    /// The ⋯ button: opens or closes the menu.
    ToggleMenu,
    /// A press outside the open menu: it closes.
    CloseMenu,
    /// An item of the menu.
    Menu(MenuAction),
    /// The new-session choice changed.
    Choose(Where),
    /// "Bring my N uncommitted files along" was toggled.
    Bring,
}

/// What pressing something in the block does.
pub type OnAct = Rc<dyn Fn(Act, &mut Window, &mut App)>;

/// What the block needs from the app to word itself: the keys it shows and the file manager's
/// name on this system.
#[derive(Clone, Debug)]
pub struct Hints {
    /// "Ctrl Shift D".
    pub review: SharedString,
    /// "Finder", "Explorer" or "Files".
    pub files: &'static str,
    /// Menu items the session's adapter cannot do; the menu leaves them out.
    pub unsupported: Vec<MenuAction>,
}

/// The menu while it is open: which item the keys are on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuAt(pub usize);

/// A caps label as the rail writes them: 12 px muted, tracked 0.6.
pub(super) fn caps(text: &str, t: &Waffle) -> Div {
    tracked(text, 12.0, 0.6, t.muted).line_height(px(18.0))
}

fn caps_row(right: &str, t: &Waffle) -> Div {
    div().flex().justify_between().items_baseline().gap(px(8.0)).child(caps("Branch", t)).child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.faint).whitespace_nowrap().child(SharedString::from(right.to_owned())))
}

pub(super) fn name(text: &str, dim: bool, t: &Waffle) -> Div {
    mono(SharedString::from(text.to_owned()), 13.0, if dim { t.muted } else { t.ink }).line_height(px(19.5)).overflow_hidden().whitespace_nowrap().text_ellipsis()
}

pub(super) fn count_line(items: &[Count], t: &Waffle) -> Div {
    div().flex().flex_wrap().gap(px(14.0)).text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).children(items.iter().map(|count| {
        let words = format!("{} {}", count.n, count.what);
        let ink = gpui::HighlightStyle { color: Some(t.ink), ..Default::default() };
        div().flex_shrink(1.0).min_w_0().child(gpui::StyledText::new(words).with_highlights([(0..count.n.len(), ink)]))
    }))
}

/// A note: spans of plain text and mono, in the tone's colour.
pub(super) fn note(note: &Note, t: &Waffle) -> Div {
    let color = match note.tone {
        Tone::Plain => t.muted,
        Tone::Ok => t.added,
        Tone::Faint => t.faint,
    };
    let text: String = note.spans.iter().map(|span| span.text.as_str()).collect();
    let mut at = 0;
    let runs: Vec<gpui::TextRun> = note
        .spans
        .iter()
        .map(|span| {
            at += span.text.len();
            gpui::TextRun {
                len: span.text.len(),
                font: if span.mono { gpui::font(face::MONO) } else { waffle::root_font() },
                color: if span.mono { t.ink } else { color },
                background_color: None,
                underline: None,
                strikethrough: None,
            }
        })
        .collect();
    let _ = at;
    div().text_size(px(12.0)).line_height(px(18.0)).child(gpui::StyledText::new(text).with_runs(runs))
}

/// The ⋯ button: 32 square, a rule border (faint and chip while open).
fn more(open: bool, act: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    let act = Rc::clone(act);
    more_button(open, move |window, cx| act(Act::ToggleMenu, window, cx), t)
}

/// The ⋯ button that calls `toggle`.
pub(super) fn more_button(open: bool, toggle: impl Fn(&mut Window, &mut App) + 'static, t: &Waffle) -> gpui::Stateful<Div> {
    div()
        .id("worktree-more")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .rounded(px(6.0))
        .border_w(1.0)
        .border_color(if open { t.faint } else { t.rule })
        .when(open, |b| b.bg(t.chip))
        .text_color(t.muted)
        .cursor_pointer()
        .child("⋯")
        .on_click(move |_, window, cx| toggle(window, cx))
}

fn full_button(id: &'static str, label: &str, look: Look, act: Act, on: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    let on = Rc::clone(on);
    button(id, label, None, look, t).flex_1().justify_center().on_click(move |_, window, cx| on(act, window, cx))
}

/// "Review changes  Ctrl Shift D   +20 −2".
fn review(view: &WorktreeView, hints: &Hints, act: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    let on = Rc::clone(act);
    button("review-worktree", "Review changes", Some(&hints.review), Look::Default, t)
        .w_full()
        .justify_between()
        .mt(px(2.0))
        .child(counts(view.added, view.removed, t))
        .on_click(move |_, window, cx| on(Act::Review, window, cx))
}

/// The block for `view`. `menu` is the open ⋯ menu's place.
pub fn worktree_block(view: &WorktreeView, menu: Option<MenuAt>, hints: &Hints, act: &OnAct, t: &Waffle) -> AnyElement {
    worktree_block_with_publish(view, menu, hints, act, Vec::new(), t)
}

/// The block for `view`, with optional publishing rows (Commit…, Push, Create PR…, PR checks)
/// below the worktree controls.
pub fn worktree_block_with_publish(
    view: &WorktreeView,
    menu: Option<MenuAt>,
    hints: &Hints,
    act: &OnAct,
    publish: Vec<AnyElement>,
    t: &Waffle,
) -> AnyElement {
    let column = div().relative().flex().flex_col().gap(px(8.0));
    let open = menu.is_some();
    match &view.phase {
        Phase::Creating { .. } => {
            let dots = div().flex().flex_none().gap(px(3.0)).children((0..5).map(|i| {
                let on = i < 2;
                div().size(px(5.0)).rounded(px(3.0)).when(on, |d| d.bg(t.ink)).when(!on, |d| d.border_1().border_color(t.faint))
            }));
            let mut notes = view.notes().into_iter();
            let first = notes.next();
            column
                .child(caps_row(&view.caps(), t))
                .child(name(&view.branch, false, t))
                .child(div().flex().items_center().gap(px(10.0)).child(dots).children(first.map(|first| note(&first, t))))
                .children(notes.map(|rest| note(&rest, t)))
                .into_any_element()
        }
        Phase::Working { .. } | Phase::Behind { .. } => {
            let behind = matches!(view.phase, Phase::Behind { .. });
            let primary = if behind {
                full_button("worktree-update", "Update from main", Look::Primary, Act::UpdateFromBase, act, t).border_color(t.ink)
            } else if view.mergeable() {
                full_button("worktree-merge", "Merge into main…", Look::Default, Act::Merge, act, t).justify_start()
            } else {
                disabled_button("worktree-merge", None, NOTHING_TO_MERGE, Look::Default, t).flex_1().justify_start()
            };
            column
                .child(caps_row(&view.caps(), t))
                .child(name(&view.branch, false, t))
                .child(count_line(&view.counts(), t))
                .child(review(view, hints, act, t))
                .children(view.notes().iter().map(|n| note(n, t)))
                .child(div().flex().gap(px(8.0)).child(primary).child(more(open, act, t)))
                .children(publish)
                .children(menu.map(|at| branch_menu(view, at, hints, act, t)))
                .into_any_element()
        }
        Phase::PullRequest { number, state, checks, .. } => {
            let line = div().flex().items_baseline().gap(px(8.0)).text_size(px(13.0)).mt(px(4.0))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("PR #{number}")))
                .child(div().text_color(t.muted).child(SharedString::from(state.clone())))
                .child(div().flex_1())
                .child(div().text_size(px(12.0)).text_color(t.muted).child("GitHub ↗"));
            let dots = div().flex().flex_none().gap(px(3.0)).children((0..*checks.min(&9)).map(|_| div().size(px(5.0)).rounded(px(3.0)).bg(t.ink)));
            column
                .child(caps_row(&view.caps(), t))
                .child(name(&view.branch, false, t))
                .child(count_line(&view.counts(), t))
                .child(review(view, hints, act, t))
                .child(line)
                .child(div().flex().items_center().gap(px(8.0)).text_size(px(12.0)).text_color(t.muted).child(dots).child(format!("{checks} checks passed")))
                .child(div().flex().gap(px(8.0)).child(full_button("worktree-merge", "Merge…", Look::Default, Act::Merge, act, t)).child(more(open, act, t)))
                .children(menu.map(|at| branch_menu(view, at, hints, act, t)))
                .into_any_element()
        }
        Phase::Merged { .. } => column
            .child(caps_row(&view.caps(), t))
            .child(name(&view.branch, false, t))
            .child(note(&view.notes()[0], t))
            .child(div().flex().gap(px(8.0)).child(full_button("worktree-remove", "Remove worktree", Look::Default, Act::Remove, act, t)).child(more(open, act, t)))
            .children(view.notes().get(1).map(|n| note(n, t)))
            .children(menu.map(|at| branch_menu(view, at, hints, act, t)))
            .into_any_element(),
        Phase::Removed { .. } => column
            .child(caps_row(&view.caps(), t))
            .child(name(&view.branch, true, t))
            .children(view.notes().iter().map(|n| note(n, t)))
            .child(full_button("worktree-recreate", "Recreate the worktree", Look::Default, Act::Recreate, act, t).w_full().flex_none())
            .into_any_element(),
        Phase::Gone { .. } => {
            let card = div()
                .relative()
                .rounded(px(6.0))
                .overflow_hidden()
                .child(hatch(t.rule).absolute().inset_0())
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .py(px(10.0))
                        .px(px(12.0))
                        .child(div().text_size(px(13.0)).line_height(px(19.5)).child("The worktree folder was deleted outside Flashboard."))
                        .children(view.notes().iter().map(|n| note(n, t)))
                        .child(full_button("worktree-recreate", "Recreate the worktree", Look::Primary, Act::Recreate, act, t).w_full().flex_none().border_color(t.faint).bg(t.paper).text_color(t.ink)),
                );
            column.child(caps_row(&view.caps(), t)).child(name(&view.branch, true, t)).child(card).into_any_element()
        }
        Phase::Folder { .. } | Phase::Forked { .. } => column
            .child(caps_row(&view.caps(), t))
            .child(name(&view.branch, false, t))
            .children((!view.counts().is_empty()).then(|| count_line(&view.counts(), t)))
            .child(review(view, hints, act, t))
            .children(view.notes().iter().map(|n| note(n, t)))
            .children(publish)
            .into_any_element(),
        Phase::NoGit => column
            .child(caps_row("", t))
            .child(
                div()
                    .relative()
                    .rounded(px(6.0))
                    .overflow_hidden()
                    .child(hatch(t.rule).absolute().inset_0())
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .py(px(10.0))
                            .px(px(12.0))
                            .child(div().text_size(px(13.0)).line_height(px(19.5)).text_color(t.muted).child("Not a git folder"))
                            .children(view.notes().iter().map(|n| note(n, t))),
                    ),
            )
            .into_any_element(),
    }
}

/// The ⋯ menu: a plain list on paper with a 1 px faint line, no shadow; the worktree's folder
/// below a rule.
fn branch_menu(view: &WorktreeView, at: MenuAt, hints: &Hints, act: &OnAct, t: &Waffle) -> AnyElement {
    let items: Vec<MenuAction> = view.menu().into_iter().filter(|item| !hints.unsupported.contains(item)).collect();
    let mut list = div()
        .id("worktree-menu")
        .absolute()
        .right_0()
        .top(relative(1.0))
        .mt(px(6.0))
        .w(px(248.0))
        .flex()
        .flex_col()
        .gap(px(1.0))
        .p(px(4.0))
        .bg(t.paper)
        .border_w(1.0)
        .border_color(t.faint)
        .rounded(px(8.0))
        .occlude()
        .on_mouse_down_out({
            let on = Rc::clone(act);
            move |_, window, cx| on(Act::CloseMenu, window, cx)
        });
    for (i, item) in items.iter().enumerate() {
        if item.separated() {
            list = list.child(div().flex_none().h(px(1.0)).mx(px(6.0)).my(px(4.0)).bg(t.rule));
        }
        let (item, on) = (*item, Rc::clone(act));
        let current = at.0 == i;
        list = list.child(
            div()
                .id(("worktree-menu-item", i))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .h(px(30.0))
                .px(px(10.0))
                .rounded(px(5.0))
                .text_size(px(13.0))
                .when(current, |row| row.bg(t.hover).child(div().absolute().inset_0().rounded(px(5.0)).border(px(2.0)).border_color(t.ink)))
                .hover(|row| row.bg(t.hover))
                .cursor_pointer()
                .child(SharedString::from(item.label(hints.files)))
                .on_click(move |_, window, cx| on(Act::Menu(item), window, cx)),
        );
    }
    let path = div()
        .mt(px(4.0))
        .pt(px(6.0))
        .px(px(10.0))
        .pb(px(4.0))
        .border_t_1()
        .border_color(t.rule)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(mono(SharedString::from(view.path.clone()), 11.0, t.faint));
    deferred(waffle::motion::Arrive::arrive(list.child(path), "worktree-menu-enter", waffle::motion::Enter::Menu { from_above: true })).with_priority(2).into_any_element()
}

/// What picking a side of the segment does.
pub(super) type OnPick = Rc<dyn Fn(Where, &mut Window, &mut App)>;

/// The segment of "This session works in": `label` words each side, `pick` is called with it.
pub(super) fn where_segment(choice: Where, label: fn(Where) -> &'static str, pick: OnPick, t: &Waffle) -> Div {
    div().flex().p(px(2.0)).rounded(px(16.0)).bg(t.chip).children(Where::ALL.map(|which| {
        let on = choice == which;
        let pick = Rc::clone(&pick);
        div()
            .id(("where", which as usize))
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .h(px(28.0))
            .rounded(px(14.0))
            .text_size(px(13.0))
            .cursor_pointer()
            .when(on, |s| s.bg(t.paper).border_1().border_color(t.rule).font_weight(FontWeight::MEDIUM).text_color(t.ink))
            .when(!on, |s| s.text_color(t.muted))
            .child(label(which))
            .on_click(move |_, window, cx| pick(which, window, cx))
    }))
}

/// "Bring my N uncommitted files along", ticked or not, with `under` below it.
pub(super) fn bring_row(files: u32, on: bool, under: String, toggle: impl Fn(&mut Window, &mut App) + 'static, t: &Waffle) -> gpui::Stateful<Div> {
    div()
        .id("where-bring")
        .flex()
        .items_start()
        .gap(px(10.0))
        .text_size(px(13.0))
        .line_height(px(18.0))
        .cursor_pointer()
        .child(
            div().flex().flex_none().items_center().justify_center().mt(px(1.0)).size(px(16.0)).rounded(px(4.0)).border(px(1.5)).border_color(if on { t.ink } else { t.faint }).when(on, |b| b.bg(t.ink).text_color(t.paper).text_size(px(11.0)).child("✓")),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(format!("Bring my {files} uncommitted file{} along", if files == 1 { "" } else { "s" }))
                .child(div().text_size(px(12.0)).text_color(t.muted).child(under)),
        )
        .on_click(move |_, window, cx| toggle(window, cx))
}

/// The rail's "This session works in" choice, before the first send: its own worktree or your
/// folder, and bringing your uncommitted files along.
pub fn where_block(choice: Where, dirty: Option<(u32, bool)>, base: &str, act: &OnAct, t: &Waffle) -> AnyElement {
    let pick: OnPick = {
        let act = Rc::clone(act);
        Rc::new(move |which, window, cx| act(Act::Choose(which), window, cx))
    };
    let seg = where_segment(choice, Where::label, pick, t);
    let line = match choice {
        Where::Worktree => Note {
            tone: Tone::Plain,
            spans: vec![
                Span { text: "A new branch from ".to_owned(), mono: false },
                Span { text: base.to_owned(), mono: true },
                Span { text: " when you send, named after the session. Your folder stays as it is.".to_owned(), mono: false },
            ],
        },
        Where::Folder => Note { tone: Tone::Plain, spans: vec![Span { text: "Edits land in your folder, shared with any other session working there.".to_owned(), mono: false }] },
    };
    let bring = dirty.filter(|_| choice == Where::Worktree).map(|(files, on)| {
        let act = Rc::clone(act);
        bring_row(files, on, "Left off, they stay in your folder only.".to_owned(), move |window, cx| act(Act::Bring, window, cx), t)
    });
    div().flex().flex_col().gap(px(10.0)).child(caps("This session works in", t)).child(seg).child(note(&line, t)).children(bring).into_any_element()
}
