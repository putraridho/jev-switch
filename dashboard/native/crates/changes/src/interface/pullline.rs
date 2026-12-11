//! The Branch block's second half: Commit… and Push, the pull request's line, a dot per check,
//! the first failing check, "Fix failing check" with its switch, and the hatch when GitHub
//! can't be asked. Every sentence is built in `domain::pull`; this only places them.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, App, Div, FontWeight, SharedString, Stateful, Window};
use waffle::button::{button, Look};
use waffle::hatch::hatch;
use waffle::text::mono;
use waffle::zoom::Borders;
use waffle::{px, Waffle};

use crate::domain::branch::Branch;
use crate::domain::pull::{self, Check, CheckState, Fix, Pull, Stage, Standing};

/// What a press in the block asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Act {
    /// Commit… (opens the commit card).
    Commit,
    /// Push.
    Push,
    /// Create PR… (opens the card).
    CreatePr,
    /// Merge… (opens the confirm dialog).
    Merge,
    /// Fix failing check.
    Fix,
    /// Stop the try that runs.
    StopFix,
    /// Flip "Fix failing checks by itself".
    ToggleAuto,
    /// Open a page (the pull request, a check's log).
    Open(String),
    /// Sign in to GitHub.
    SignIn,
}

/// What a press does.
pub type OnAct = Rc<dyn Fn(Act, &mut Window, &mut App)>;

/// What the block draws below "Review changes".
pub struct PrView<'a> {
    /// What GitHub said.
    pub standing: &'a Standing,
    /// "Fix failing check" at work.
    pub fix: Fix,
    /// A commit, push or merge that is running ("Pushing…"); the buttons wait.
    pub busy: Option<&'a str>,
    /// Why the last one failed.
    pub error: Option<&'a str>,
    /// How many characters of failing output "Fix failing check" sends, once read.
    pub output: Option<usize>,
}

fn line(t: &Waffle) -> Div {
    div().flex().items_center().gap(px(8.0)).text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted)
}

/// A hollow ring or a solid dot, 7 px, for a check.
fn dot(state: CheckState, t: &Waffle) -> Div {
    match state {
        CheckState::Passed => div().flex_none().size(px(7.0)).rounded_full().bg(t.ink),
        CheckState::Running => div().flex_none().size(px(7.0)).rounded_full().border_w(1.0).border_color(t.empty_dot),
        CheckState::Failed => cross(10.0, t),
    }
}

/// The failed mark, in alert.
fn cross(size: f32, t: &Waffle) -> Div {
    div().flex_none().font_family(waffle::face::MARKS).text_size(px(size)).line_height(px(size)).font_weight(FontWeight::BOLD).text_color(t.alert).child("✗")
}

fn dots(pull: &Pull, t: &Waffle) -> Div {
    div().flex().flex_none().items_center().gap(px(3.0)).children(pull.dots().into_iter().map(|state| dot(state, t)))
}

/// A small underlined word that does something ("Log", "Stop").
fn link(id: impl Into<SharedString>, text: &'static str, t: &Waffle) -> Stateful<Div> {
    div().id(id.into()).flex_none().text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).underline().cursor_pointer().child(text)
}

/// The design's 28 × 16 switch beside the auto-fix words.
fn mini_switch(id: &'static str, on: bool, t: &Waffle) -> Stateful<Div> {
    let track = div().id(id).relative().flex_none().w(px(28.0)).h(px(16.0)).rounded(px(8.0)).border_w(1.5).border_color(if on { t.ink } else { t.faint }).cursor_pointer();
    let knob = div().absolute().top(px(2.0)).left(px(if on { 14.0 } else { 2.0 })).size(px(9.0)).rounded(px(5.0)).bg(if on { t.paper } else { t.faint });
    if on { track.bg(t.ink).child(knob) } else { track.child(knob) }
}

fn press(act: Act, on: &OnAct) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let on = Rc::clone(on);
    move |_, window, cx| on(act.clone(), window, cx)
}

/// The block's rows below "Review changes" for `branch`: nothing when there is nothing to
/// publish and no pull request to show.
pub fn section(branch: &Branch, view: &PrView, on: &OnAct, t: &Waffle) -> Vec<AnyElement> {
    let mut rows: Vec<AnyElement> = Vec::new();
    let waiting = view.busy.is_some();
    let uncommitted = branch.staged + branch.not_staged;
    if uncommitted > 0 || branch.not_pushed > 0 {
        let commit = (uncommitted > 0).then(|| {
            let b = button("block-commit", "Commit…", None, Look::Default, t).flex_1().justify_center();
            if waiting { b.opacity(0.55) } else { b.on_click(press(Act::Commit, on)) }
        });
        let push = (branch.not_pushed > 0).then(|| {
            let label = if view.busy == Some("Pushing…") { "Pushing…".to_owned() } else { format!("Push {}", branch.not_pushed) };
            let b = button("block-push", &label, None, Look::Default, t).flex_1().justify_center();
            if waiting { b.opacity(0.55) } else { b.on_click(press(Act::Push, on)) }
        });
        rows.push(div().flex().gap(px(8.0)).children(commit).children(push).into_any_element());
    }
    match view.standing {
        Standing::Reading | Standing::NoRemote => {}
        Standing::Missing => rows.extend(hatched(pull::GH_MISSING, None, on, t)),
        Standing::SignedOut => rows.extend(hatched(pull::SIGNED_OUT, Some("Sign in to GitHub…"), on, t)),
        Standing::Ready(None) => {
            if branch.ahead_of_base > 0 && uncommitted == 0 && branch.not_pushed == 0 {
                rows.push(button("block-create-pr", "Create PR…", None, Look::Primary, t).w_full().justify_center().on_click(press(Act::CreatePr, on)).into_any_element());
            }
        }
        Standing::Ready(Some(pull)) => rows.extend(pull_rows(pull, view, on, t)),
    }
    if let Some(error) = view.error {
        rows.push(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.alert).child(SharedString::from(error.to_owned())).into_any_element());
    }
    rows
}

/// "PR and checks need GitHub…" on the hatch (the program's name `gh` in ink), with the way
/// out when there is one.
fn hatched(words: &'static str, sign_in: Option<&'static str>, on: &OnAct, t: &Waffle) -> Vec<AnyElement> {
    let ink = gpui::HighlightStyle { color: Some(t.ink), ..Default::default() };
    let marks: Vec<_> = words.find(" gh ").map(|at| (at + 1..at + 3, ink)).into_iter().collect();
    let mut rows = vec![div()
        .relative()
        .overflow_hidden()
        .rounded(px(6.0))
        .child(hatch(t.rule).absolute().inset_0())
        .child(div().relative().py(px(8.0)).px(px(10.0)).text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).child(gpui::StyledText::new(words).with_highlights(marks)))
        .into_any_element()];
    if let Some(label) = sign_in {
        rows.push(button("block-sign-in", label, None, Look::Default, t).w_full().justify_center().on_click(press(Act::SignIn, on)).into_any_element());
    }
    rows
}

/// The pull request: its line, its checks, and what the stage offers.
fn pull_rows(pull: &Pull, view: &PrView, on: &OnAct, t: &Waffle) -> Vec<AnyElement> {
    let stage = pull.stage(&view.fix);
    let request = &pull.request;
    let mut rows: Vec<AnyElement> = Vec::new();
    let head = div()
        .flex()
        .items_baseline()
        .gap(px(8.0))
        .mt(px(4.0))
        .text_size(px(13.0))
        .line_height(px(19.5))
        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(format!("PR #{}", request.number)))
        .child(div().text_color(t.muted).child(SharedString::from(request.status())))
        .child(div().flex_1())
        .child(
            div()
                .id("block-open-pr")
                .flex_none()
                .text_size(px(12.0))
                .text_color(t.muted)
                .cursor_pointer()
                .child("GitHub ↗")
                .on_click(press(Act::Open(request.url.clone()), on)),
        );
    rows.push(head.into_any_element());
    match stage {
        Stage::Merged => {
            rows.push(line(t).child(SharedString::from(request.merged.as_ref().map_or_else(|| "Merged".to_owned(), |ago| format!("Merged · {ago}")))).into_any_element());
        }
        Stage::Conflict => {
            let conflicts = match request.conflicts {
                Some(n) if n > 0 => format!("Conflicts with the base in {}", crate::domain::words::files(n)),
                _ => "Conflicts with the base".to_owned(),
            };
            rows.push(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.alert).child(SharedString::from(conflicts)).into_any_element());
        }
        Stage::Running => {
            rows.push(line(t).child(dots(pull, t)).child(SharedString::from(pull.running_line())).into_any_element());
        }
        Stage::Passed => {
            let summary = pull.summary().into_iter().map(|(text, _)| text).collect::<Vec<_>>().join(" · ");
            rows.push(line(t).child(dots(pull, t)).child(SharedString::from(summary)).into_any_element());
            if request.state == pull::PrState::Open && !request.draft {
                rows.push(button("block-merge", "Merge…", None, Look::Default, t).w_full().justify_center().on_click(press(Act::Merge, on)).into_any_element());
            }
        }
        Stage::Failing | Stage::Fixing(_) => rows.extend(failing_rows(pull, stage, view, on, t)),
        Stage::NoPr => {}
    }
    rows
}

/// A failing check: the summary, the first failed check with its log, and Fix (or its try).
fn failing_rows(pull: &Pull, stage: Stage, view: &PrView, on: &OnAct, t: &Waffle) -> Vec<AnyElement> {
    let mut rows: Vec<AnyElement> = Vec::new();
    let Some(check) = pull.first_failed() else { return rows };
    let summary = |full: bool| {
        let parts = pull.summary();
        let mut row = line(t);
        row = row.child(dots(pull, t));
        if full {
            let mut words = div().flex().gap(px(4.0));
            for (i, (text, state)) in parts.iter().enumerate() {
                let sep = if i == 0 { String::new() } else { " · ".to_owned() };
                let part = div().child(SharedString::from(text.clone())).when(*state == CheckState::Failed, |d| d.text_color(t.alert).font_weight(FontWeight::SEMIBOLD));
                words = words.child(div().flex().child(SharedString::from(sep)).child(part));
            }
            row.child(words)
        } else {
            row.child(div().text_color(t.alert).child(SharedString::from(format!("{} failed", pull.count(CheckState::Failed)))))
        }
    };
    rows.push(summary(matches!(stage, Stage::Failing)).into_any_element());
    match stage {
        Stage::Fixing(n) => {
            let tries = (0..3).map(|i| div().size(px(5.0)).rounded_full().bg(t.ink).opacity(if i < 2 { 1.0 } else { 0.45 }));
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(13.0))
                    .line_height(px(19.5))
                    .child(div().flex().gap(px(3.0)).children(tries))
                    .child(SharedString::from(pull::fixing_line(&check.name, n)))
                    .child(div().flex_1())
                    .child(link("block-stop-fix", "Stop", t).on_click(press(Act::StopFix, on)))
                    .into_any_element(),
            );
        }
        _ => {
            rows.push(check_row(check, on, t).into_any_element());
            let sends = view.output.map(pull::sends);
            let mut fix = button("block-fix", "Fix failing check", None, Look::Primary, t).w_full().justify_between().on_click(press(Act::Fix, on));
            if let Some(sends) = sends {
                fix = fix.child(mono(SharedString::from(sends), 11.0, t.paper).opacity(0.7));
            }
            rows.push(fix.into_any_element());
            rows.push(
                line(t)
                    .child(mini_switch("block-auto-fix", view.fix.auto, t).on_click(press(Act::ToggleAuto, on)))
                    .child(SharedString::from(format!("Fix failing checks by itself, {} tries", pull::MAX_TRIES)))
                    .into_any_element(),
            );
        }
    }
    rows
}

/// "✗ engine-tests  2 tests failed · 4m  Log".
fn check_row(check: &Check, on: &OnAct, t: &Waffle) -> Div {
    let row = div()
        .flex()
        .items_baseline()
        .gap(px(6.0))
        .text_size(px(13.0))
        .line_height(px(19.5))
        .child(cross(12.0, t))
        .child(mono(SharedString::from(check.name.clone()), 12.0, t.ink).flex_none())
        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.0)).text_color(t.muted).child(SharedString::from(check.note.clone())))
        .child(div().flex_1());
    match &check.log {
        Some(url) => row.child(link("block-log", "Log", t).on_click(press(Act::Open(url.clone()), on))),
        None => row,
    }
}
