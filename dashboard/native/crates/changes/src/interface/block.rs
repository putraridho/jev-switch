//! The Branch block of Chat's rail, below "Working in": the branch, what is staged, not staged
//! and not pushed, and "Review changes" with the branch's +/−. A folder with no repository
//! shows a hatched card that says so.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, App, Div, SharedString, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, Look};
use waffle::hatch::hatch;
use waffle::text::{mono, tracked};
use waffle::theme::face;
use waffle::Waffle;

use super::parts::counts;
use super::pullline::{self, OnAct, PrView};
use crate::domain::branch::{BlockLine, BlockState, Branch};
use crate::domain::words;

/// What pressing "Review changes" does.
pub type OnOpen = Rc<dyn Fn(&mut Window, &mut App)>;

/// A caps label as the rail writes them: 12 px muted, tracked 0.6.
fn caps(text: &str, t: &Waffle) -> Div {
    tracked(text, 12.0, 0.6, t.muted).line_height(px(18.0))
}

/// What publishing adds to the block: GitHub's answer and what a press does.
pub type Publish<'a> = Option<(PrView<'a>, OnAct)>;

/// The Branch block for `state`; `open` is what "Review changes" does, `publish` adds Commit…,
/// Push and the pull request. Nothing while git is still being read, so the rail does not jump.
pub fn branch_block(state: &BlockState, open: OnOpen, publish: Publish, t: &Waffle) -> Option<AnyElement> {
    match state {
        BlockState::Reading => None,
        BlockState::Missing => Some(unavailable(words::GIT_MISSING, words::GIT_MISSING_LINE, t).into_any_element()),
        BlockState::Failed(why) => Some(unavailable(words::GIT_FAILED, why, t).into_any_element()),
        BlockState::Branch(branch) => Some(branch_card(branch, open, publish, t).into_any_element()),
        BlockState::NotGit { folder } => Some(not_git(folder, t).into_any_element()),
    }
}

fn branch_card(branch: &Branch, open: OnOpen, publish: Publish, t: &Waffle) -> Div {
    let line = match branch.line() {
        BlockLine::Counts(counts) => div().flex().gap(px(14.0)).children(counts.into_iter().map(|count| {
            // One run of text, so a narrow rail wraps each count inside itself ("1 commit not / pushed").
            let n = count.n.to_string();
            let words = format!("{n} {}", count.what);
            let ink = gpui::HighlightStyle { color: Some(t.ink), ..Default::default() };
            div().flex_shrink(1.0).min_w_0().child(gpui::StyledText::new(words).with_highlights([(0..n.len(), ink)]))
        })),
        BlockLine::Text(text) => div().child(text),
    };
    let review = button("review-changes", "Review changes", None, Look::Default, t)
        .w_full()
        .justify_between()
        .mt(px(2.0))
        .child(counts(branch.totals.added, branch.totals.removed, t))
        .on_click(move |_, window, cx| open(window, cx));
    let review = if branch.has_changes() { review } else { review.opacity(0.55) };
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(div().flex().justify_between().items_baseline().child(caps("Branch", t)).child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.faint).child(SharedString::from(branch.from_base()))))
        .child(mono(SharedString::from(branch.name.clone()), 13.0, t.ink).line_height(px(19.5)).overflow_hidden().whitespace_nowrap().text_ellipsis())
        .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).child(line))
        .child(review)
        .children(publish.into_iter().flat_map(|(view, on)| pullline::section(branch, &view, &on, t)))
}

/// Git can't answer: a plain card with the reason, no hatch (that is for "Not a git folder").
fn unavailable(title: &str, line: &str, t: &Waffle) -> Div {
    div().flex().flex_col().gap(px(8.0)).child(caps("Branch", t)).child(
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .py(px(8.0))
            .px(px(12.0))
            .rounded(px(6.0))
            .border_w(1.0)
            .border_color(t.rule)
            .child(div().text_size(px(13.0)).line_height(px(19.0)).text_color(t.muted).child(SharedString::from(title.to_owned())))
            .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.faint).child(SharedString::from(line.to_owned()))),
    )
}

/// "Not a git folder": a hatched card, since there is nothing to review here.
fn not_git(folder: &str, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(caps("Branch", t))
        .child(
            div()
                .relative()
                .rounded(px(6.0))
                .border_w(1.0)
                .border_color(t.rule)
                .overflow_hidden()
                .child(hatch(t.rule).absolute().inset_0())
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .py(px(8.0))
                        .px(px(12.0))
                        .child(div().text_size(px(13.0)).line_height(px(19.0)).text_color(t.muted).child(BlockState::NOT_GIT))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .line_height(px(18.0))
                                .text_color(t.faint)
                                .child(not_git_words(folder)),
                        ),
                ),
        )
}

/// "~/notes has no repository, ...": the folder in mono.
fn not_git_words(folder: &str) -> gpui::StyledText {
    let sentence = BlockState::not_git_line(folder);
    let mono_len = folder.len();
    let runs = vec![
        gpui::TextRun { len: mono_len, font: gpui::font(face::MONO_96), color: gpui::Hsla::default(), background_color: None, underline: None, strikethrough: None },
        gpui::TextRun { len: sentence.len() - mono_len, font: gpui::font(face::SANS), color: gpui::Hsla::default(), background_color: None, underline: None, strikethrough: None },
    ];
    gpui::StyledText::new(sentence).with_runs(runs)
}
