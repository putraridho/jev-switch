//! The merge sheet: three ways to land a worktree's branch, a line on your folder, the box
//! "Remove the worktree after merging", and the buttons. When the base moved on in a file the
//! branch changed too, the sheet offers to bring the base in first. Numbers follow
//! `WorktreesRewind.tsx` (`MergeSheet`, `Choice`, `Check`).

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, App, Div, FontWeight, SharedString, Window};
use waffle::button::{button, disabled_button, Look};
use waffle::text::{mono, serif};
use waffle::zoom::Borders;
use waffle::{px, Waffle};

use crate::domain::repos::{MergeRow, MultiMerge};
use crate::domain::worktree::{Merge, MergeChoice};

/// What the sheet asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    /// A way to merge was picked.
    Pick(MergeChoice),
    /// "Remove the worktree after merging" was toggled.
    Remove,
    /// Run the picked way (Enter).
    Run,
    /// Close the sheet (Esc).
    Cancel,
    /// Bring the base into the branch first (the behind state's Enter).
    UpdateFromBase,
    /// Tick or untick repository `i` (the sheet for several repositories).
    Toggle(usize),
}

/// What pressing something in the sheet does.
pub type OnAct = Rc<dyn Fn(Act, &mut Window, &mut App)>;

/// The sheet's width: 600, or what the window leaves; below 400 the choices drop their tags.
pub const WIDTH: f32 = 600.0;

fn radio(on: bool, t: &Waffle) -> Div {
    div().flex().flex_none().items_center().justify_center().mt(px(2.0)).size(px(16.0)).rounded(px(8.0)).border(px(1.5)).border_color(if on { t.ink } else { t.faint }).when(on, |r| r.child(div().size(px(8.0)).rounded(px(4.0)).bg(t.ink)))
}

fn choice(merge: &Merge, which: MergeChoice, narrow: bool, act: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    choice_row(merge.choice == which, which, which.title(), merge.help(which), narrow, act, t)
}

/// A way to merge: its radio, title, tag, key and what it does.
fn choice_row(on: bool, which: MergeChoice, title: &'static str, help: String, narrow: bool, act: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    let press = Rc::clone(act);
    div()
        .id(("merge-choice", which.key() as usize))
        .flex()
        .gap(px(12.0))
        .py(px(12.0))
        .px(px(14.0))
        .rounded(px(8.0))
        .border_w(1.0)
        .border_color(if on { t.ink } else { t.rule })
        .when(on, |c| c.bg(t.chip))
        .cursor_pointer()
        .child(radio(on, t))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(8.0))
                        .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(title))
                        .children(which.tag().filter(|_| !narrow).map(|tag| div().text_size(px(12.0)).text_color(t.muted).child(tag)))
                        .child(div().flex_1())
                        .child(mono(SharedString::from(which.key().to_string()), 11.0, t.faint)),
                )
                .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(SharedString::from(help))),
        )
        .on_click(move |_, window, cx| press(Act::Pick(which), window, cx))
}

/// A tick box, ticked or not.
fn tick(on: bool, t: &Waffle) -> Div {
    div().flex().flex_none().items_center().justify_center().size(px(16.0)).rounded(px(4.0)).border(px(1.5)).border_color(if on { t.ink } else { t.faint }).when(on, |b| b.bg(t.ink).text_color(t.paper).text_size(px(11.0)).child("✓"))
}

fn check(on: bool, label: &'static str, aside: &'static str, act: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    let press = Rc::clone(act);
    div()
        .id("merge-remove")
        .flex()
        .items_center()
        .gap(px(10.0))
        .text_size(px(13.0))
        .cursor_pointer()
        .child(tick(on, t))
        .child(div().child(label).child(div().text_color(t.muted).child(aside)).flex().gap(px(4.0)))
        .on_click(move |_, window, cx| press(Act::Remove, window, cx))
}

fn action(id: &'static str, label: &str, hint: Option<&str>, look: Look, act: Act, on: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    let press = Rc::clone(on);
    button(id, label, hint, look, t).h(px(36.0)).on_click(move |_, window, cx| press(act, window, cx))
}

/// The sheet's paper: its serif title with Esc, the mono line under it, then `body`.
fn paper(title: String, subtitle: String, body: AnyElement, width: f32, t: &Waffle) -> AnyElement {
    let narrow = width < 400.0;
    let head = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(div().flex().items_baseline().justify_between().child(serif(SharedString::from(title), 32.0, 34.0)).child(div().text_size(px(12.0)).text_color(t.faint).child("Esc")))
        .child(mono(SharedString::from(subtitle), 12.0, t.muted));
    // A press on the sheet stays on it: the scrim behind closes the sheet on a press.
    waffle::dialog::keeps_presses(div())
        .w(px(width))
        .max_w_full()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .p(px(if narrow { 16.0 } else { 24.0 }))
        .rounded(px(12.0))
        .bg(t.paper)
        .text_color(t.ink)
        .border_w(1.0)
        .border_color(t.rule)
        .child(head)
        .child(body)
        .into_any_element()
}

/// The buttons under a rule: the footnote, Cancel and the main button, off while `runs` is false.
fn footer(footnote: Option<&'static str>, run: &str, runs: bool, act: &OnAct, t: &Waffle) -> Div {
    let main = if runs { action("merge-run", run, Some("↵"), Look::Primary, Act::Run, act, t) } else { disabled_button("merge-run", None, run, Look::Primary, t).h(px(36.0)) };
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .border_t_1()
        .border_color(t.rule)
        .pt(px(16.0))
        .children(footnote.map(|text| div().text_size(px(12.0)).text_color(t.faint).child(text)))
        .child(div().flex_1())
        .child(action("merge-cancel", "Cancel", None, Look::Default, Act::Cancel, act, t))
        .child(main)
}

/// The colour of the line on your folder: green when ready, alert when something stops the
/// merge, muted for a pull request.
fn folder_tone(merge: &Merge, t: &Waffle) -> gpui::Hsla {
    if merge.choice == MergeChoice::PullRequest {
        t.muted
    } else if merge.folder_clear() {
        t.added
    } else {
        t.alert
    }
}

/// The sheet, `width` px wide (the window's width less its margins, at most [`WIDTH`]).
pub fn merge_sheet(merge: &Merge, width: f32, act: &OnAct, t: &Waffle) -> AnyElement {
    let narrow = width < 400.0;
    let body: AnyElement = match merge.behind_lines() {
        Some((moved, first)) => div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(div().flex().flex_col().gap(px(6.0)).text_size(px(14.0)).line_height(px(22.0)).child(moved).child(div().text_color(t.muted).child(first)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(action("merge-update", &format!("Update from {}", merge.base), Some("↵"), Look::Primary, Act::UpdateFromBase, act, t))
                    .child(action("merge-pr", "Open a pull request instead", None, Look::Default, Act::Pick(MergeChoice::PullRequest), act, t))
                    .child(div().flex_1())
                    .child(action("merge-cancel", "Cancel", None, Look::Text, Act::Cancel, act, t).text_color(t.muted)),
            )
            .into_any_element(),
        None => div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(div().flex().flex_col().gap(px(8.0)).children(MergeChoice::ALL.map(|which| choice(merge, which, narrow, act, t))))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .pt(px(2.0))
                    .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(folder_tone(merge, t)).child(SharedString::from(merge.folder_line())))
                    .child(check(merge.remove_after, "Remove the worktree after merging ", "(the branch stays)", act, t)),
            )
            .child(footer((!narrow).then_some(Merge::FOOTNOTE), merge.choice.button(), merge.can_run(), act, t))
            .into_any_element(),
    };
    paper(merge.title(), merge.subtitle(), body, width, t)
}

/// A repository in the sheet for several: its tick, name, counts, diff and the line on its folder.
fn repo_check(i: usize, sheet: &MultiMerge, row: &MergeRow, act: &OnAct, t: &Waffle) -> gpui::Stateful<Div> {
    let (clear, line) = sheet.row_line(row);
    let press = Rc::clone(act);
    div()
        .id(("merge-repo", i))
        .flex()
        .items_start()
        .gap(px(10.0))
        .py(px(10.0))
        .px(px(12.0))
        .border_t_1()
        .border_color(t.rule)
        .cursor_pointer()
        .child(tick(row.ticked, t).mt(px(2.0)))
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
                        .items_baseline()
                        .gap(px(10.0))
                        .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(row.name.clone())))
                        .child(div().text_size(px(12.0)).text_color(t.muted).child(SharedString::from(row.counts.clone())))
                        .child(div().flex_1())
                        .child(super::parts::counts(row.added, row.removed, t)),
                )
                .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(if clear { t.added } else { t.ink }).child(SharedString::from(line))),
        )
        .on_click(move |_, window, cx| press(Act::Toggle(i), window, cx))
}

/// The merge sheet of a session across several repositories: every repository with a tick
/// (untick one to leave it for later), the three ways, and nothing merged while a ticked one
/// needs its base brought in first.
pub fn multi_merge_sheet(sheet: &MultiMerge, width: f32, act: &OnAct, t: &Waffle) -> AnyElement {
    let narrow = width < 400.0;
    let repos = div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(t.rule)
        .rounded(px(8.0))
        .overflow_hidden()
        .child(div().flex().py(px(8.0)).px(px(12.0)).text_size(px(12.0)).text_color(t.muted).child(div().flex_1().child("Repositories")).children((!narrow).then_some("Untick one to leave it for later")))
        .children(sheet.rows.iter().enumerate().map(|(i, row)| repo_check(i, sheet, row, act, t)));
    let run = sheet.button();
    let body = match sheet.blocked() {
        Some(row) => div().flex().flex_col().gap(px(18.0)).child(repos).child(div().text_size(px(14.0)).line_height(px(22.0)).text_color(t.muted).child(SharedString::from(sheet.blocked_help(row)))).child(footer(None, run.as_deref().unwrap_or_default(), true, act, t)),
        None => div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(repos)
            .child(div().flex().flex_col().gap(px(8.0)).children(MergeChoice::ALL.map(|which| choice_row(sheet.choice == which, which, MultiMerge::choice_title(which), sheet.help(which), narrow, act, t))))
            .child(check(sheet.remove_after, "Remove the worktrees after merging ", "(the branches stay)", act, t))
            .child(match run {
                Some(run) => footer((!narrow).then_some(MultiMerge::FOOTNOTE), &run, true, act, t),
                None => div().flex().justify_end().border_t_1().border_color(t.rule).pt(px(16.0)).child(action("merge-cancel", "Cancel", None, Look::Default, Act::Cancel, act, t)),
            }),
    };
    paper(sheet.title(), sheet.subtitle(), body.into_any_element(), width, t)
}
