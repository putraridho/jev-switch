//! The rail's Working in block of a session across two or more repositories: one branch name,
//! a row per repository with its counts and its own diff, "+ Add a repository", "Review
//! changes", the main button and the ⋯ menu. Before the first send, the repository list and
//! the choice of worktrees. It replaces both Working in and the Branch block; with one
//! repository those stay as they are. Numbers follow `MultiRepo.tsx` (`WorkBlock`,
//! `WhereMulti`, `RepoListEdit`).

use std::rc::Rc;

use gpui::{deferred, div, prelude::*, relative, AnyElement, App, Div, FontWeight, SharedString, Window};
use waffle::button::{button, Look};
use waffle::hatch::hatch;
use waffle::text::mono;
use waffle::{px, Waffle};

use super::parts::counts;
use super::worktree_block::{bring_row, OnPick, caps, count_line, more_button, name, note, where_segment};
use crate::domain::repos::{MultiChoosing, MultiItem, MultiView, Primary, RepoRow, RowPhase};
use crate::domain::worktree::{Note, Tone, Where};

/// What the block asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    /// "Review changes": the Changes sheet.
    Review,
    /// A row's diff: the Changes sheet on that repository.
    ReviewRepo(usize),
    /// "Merge into main…": the merge sheet over every repository.
    Merge,
    /// "Update jev-sync from main": a turn that brings the base into row `i`.
    Update(usize),
    /// "Recreate jev-sync's worktree".
    Recreate(usize),
    /// "+ Add a repository".
    Add,
    /// The × of a repository before the first send.
    Remove(usize),
    /// The ⋯ button.
    ToggleMenu,
    /// A press outside the open menu: it closes.
    CloseMenu,
    /// An item of the menu.
    Menu(MultiItem),
    /// The new-session choice changed.
    Choose(Where),
    /// "Bring my N uncommitted files along" was toggled.
    Bring,
}

/// What pressing something in the block does.
pub type OnAct = Rc<dyn Fn(Act, &mut Window, &mut App)>;

fn press(act: &OnAct, what: Act) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let act = Rc::clone(act);
    move |_, window, cx| act(what, window, cx)
}

fn head(right: &str, t: &Waffle) -> Div {
    div().flex().justify_between().items_baseline().gap(px(8.0)).child(caps("Working in", t)).child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.faint).whitespace_nowrap().child(SharedString::from(right.to_owned())))
}

fn repo_name(text: &str, dim: bool, t: &Waffle) -> Div {
    div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).text_color(if dim { t.muted } else { t.ink }).whitespace_nowrap().child(SharedString::from(text.to_owned()))
}

fn add_link(act: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    div().id("repos-add").text_size(px(13.0)).line_height(px(19.5)).text_color(t.muted).cursor_pointer().hover(|s| s.text_color(t.ink)).child("+ Add a repository").on_click(press(act, Act::Add))
}

/// A repository's row: its name, its diff (opens Changes on it), and its counts or its note.
fn row(i: usize, row: &RepoRow, base: &str, act: &OnAct, t: &Waffle) -> Div {
    let diff = div().id(("repo-diff", i)).cursor_pointer().child(counts(row.added, row.removed, t)).on_click(press(act, Act::ReviewRepo(i)));
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .pl(px(10.0))
        .border_l_2()
        .border_color(t.faint)
        .child(div().flex().items_baseline().gap(px(8.0)).child(repo_name(&row.name, false, t)).child(div().flex_1()).child(diff))
        .child(match row.note(base) {
            Some(line) => note(&line, t),
            None => count_line(&row.counts(), t),
        })
}

/// A row that has no worktree to work in: hatched, with its way forward.
fn hatched(i: usize, row: &RepoRow, base: &str, act: &OnAct, t: &Waffle) -> Div {
    let gone = row.phase == RowPhase::Gone;
    let inner = div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(if gone { 8.0 } else { 2.0 }))
        .py(px(if gone { 10.0 } else { 8.0 }))
        .px(px(if gone { 12.0 } else { 10.0 }))
        .child(div().flex().items_baseline().gap(px(8.0)).child(repo_name(&row.name, gone, t)).child(div().flex_1()).children((!gone).then(|| counts(row.added, row.removed, t))))
        .children(row.note(base).map(|line| note(&line, t)))
        .when(gone, |card| {
            let label = format!("Recreate {}'s worktree", row.name);
            card.child(button(SharedString::from(format!("repo-recreate-{i}")), &label, None, Look::Primary, t).w_full().justify_center().h(px(32.0)).border_color(t.faint).bg(t.paper).text_color(t.ink).on_click(press(act, Act::Recreate(i))))
        });
    div().relative().rounded(px(6.0)).overflow_hidden().child(hatch(t.rule).absolute().inset_0()).child(inner)
}

/// The block for `view`; `menu` is the item the keys are on while the ⋯ menu is open.
pub fn multi_block(view: &MultiView, menu: Option<usize>, review_key: &SharedString, files: &str, act: &OnAct, t: &Waffle) -> AnyElement {
    let (added, removed) = view.totals();
    let review = button("review-worktree", "Review changes", Some(review_key), Look::Default, t).w_full().justify_between().mt(px(2.0)).child(counts(added, removed, t)).on_click(press(act, Act::Review));
    let rows = view.rows.iter().enumerate().map(|(i, r)| match r.phase {
        RowPhase::Gone | RowPhase::NoGit => hatched(i, r, &view.base, act, t),
        _ => row(i, r, &view.base, act, t),
    });
    let open = menu.is_some();
    let primary = view.primary().map(|primary| {
        let (label, look, what) = match primary {
            Primary::Merge(label) => (label, Look::Default, Act::Merge),
            Primary::Update { label, repo } => {
                let i = view.rows.iter().position(|row| row.name == repo).unwrap_or(0);
                (label, Look::Primary, Act::Update(i))
            }
        };
        let toggle = Rc::clone(act);
        div()
            .flex()
            .gap(px(8.0))
            .child(button("repos-primary", &label, None, look, t).flex_1().justify_center().when(look == Look::Primary, |b| b.border_color(t.ink)).on_click(press(act, what)))
            .child(more_button(open, move |window, cx| toggle(Act::ToggleMenu, window, cx), t))
    });
    div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(head(&view.caps(), t))
        .child(name(&view.branch, false, t))
        .children(rows)
        .child(add_link(act, t))
        .when(view.gone().is_none(), |block| block.child(review))
        .children(primary)
        .children(menu.map(|at| multi_menu(view, at, files, act, t)))
        .into_any_element()
}

/// The ⋯ menu: a plain list on paper with a 1 px faint line, no shadow.
fn multi_menu(view: &MultiView, at: usize, files: &str, act: &OnAct, t: &Waffle) -> AnyElement {
    let mut list = div().id("repos-menu").absolute().right_0().top(relative(1.0)).mt(px(6.0)).w(px(260.0)).flex().flex_col().gap(px(1.0)).p(px(4.0)).bg(t.paper).border_1().border_color(t.faint).rounded(px(8.0)).occlude();
    let close = Rc::clone(act);
    list = list.on_mouse_down_out(move |_, window, cx| close(Act::CloseMenu, window, cx));
    for (i, item) in view.menu().into_iter().enumerate() {
        if item.separated() {
            list = list.child(div().flex_none().h(px(1.0)).mx(px(6.0)).my(px(4.0)).bg(t.rule));
        }
        list = list.child(
            div()
                .id(("repos-menu-item", i))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .h(px(30.0))
                .px(px(10.0))
                .rounded(px(5.0))
                .text_size(px(13.0))
                .when(at == i, |row| row.bg(t.hover).child(div().absolute().inset_0().rounded(px(5.0)).border(px(2.0)).border_color(t.ink)))
                .hover(|row| row.bg(t.hover))
                .cursor_pointer()
                .child(SharedString::from(view.label(item, files)))
                .on_click(press(act, Act::Menu(item))),
        );
    }
    deferred(waffle::motion::Arrive::arrive(list, "repos-menu-enter", waffle::motion::Enter::Menu { from_above: true })).with_priority(2).into_any_element()
}

/// The repository list a new session edits before its first send: the first is where turns
/// start, the others have ×, and "+ Add a repository".
fn repo_list(folders: &[String], act: &OnAct, t: &Waffle) -> Div {
    let count = if folders.len() == 1 { "1 repository".to_owned() } else { format!("{} repositories", folders.len()) };
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(head(&count, t))
        .children(folders.iter().enumerate().map(|(i, folder)| {
            let right: AnyElement = if i == 0 {
                div().text_size(px(12.0)).text_color(t.faint).whitespace_nowrap().child("starts here").into_any_element()
            } else {
                div().id(("repo-remove", i)).w(px(16.0)).text_size(px(15.0)).text_color(t.muted).cursor_pointer().child("×").on_click(press(act, Act::Remove(i))).into_any_element()
            };
            div().flex().items_baseline().gap(px(8.0)).child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(mono(SharedString::from(folder.clone()), 13.0, t.ink))).child(right)
        }))
        .child(add_link(act, t))
}

/// Before the first send of a session with two or more repositories: the list, then where it
/// works and bringing the first one's files along.
pub fn multi_where_block(choosing: &MultiChoosing, act: &OnAct, t: &Waffle) -> AnyElement {
    let pick: OnPick = {
        let act = Rc::clone(act);
        Rc::new(move |which, window, cx| act(Act::Choose(which), window, cx))
    };
    let line = Note { tone: Tone::Plain, spans: choosing.line() };
    let bring = choosing.bring.filter(|_| choosing.choice == Where::Worktree).map(|(files, on)| {
        let act = Rc::clone(act);
        bring_row(files, on, choosing.bring_note(), move |window, cx| act(Act::Bring, window, cx), t)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(28.0))
        .child(repo_list(&choosing.folders, act, t))
        .child(div().flex().flex_col().gap(px(10.0)).child(caps("This session works in", t)).child(where_segment(choosing.choice, MultiChoosing::label, pick, t)).child(note(&line, t)).children(bring))
        .into_any_element()
}

/// "+ Add a repository" under a one-repository session's Working in.
pub fn add_repository(act: &OnAct, t: &Waffle) -> AnyElement {
    add_link(act, t).into_any_element()
}
