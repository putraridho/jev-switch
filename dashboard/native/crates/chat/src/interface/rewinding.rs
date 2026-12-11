//! Rewind, undo and fork, drawn: the toolbar on your message, the rewind point, the bar that
//! replaces the box while you decide, and the notes the actions leave between turns. Numbers
//! follow `WorktreesRewind.tsx` (`TurnTools`, `Cut`, `RewindBar`, `Rewound`, `UndoneNote`,
//! the fork note). Waffle only: paper, a 1 px line, no shadow.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, App, Div, FontWeight, SharedString, Window};
use waffle::button::{button, Look};
use waffle::text::{mono, serif};
use waffle::zoom::Borders;
use waffle::{px, Waffle};

use crate::application::worktree::Notes;
use crate::domain::rewind::{Forked, Plan, Rewound, Undone};

/// What a control in the transcript asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TurnAct {
    /// Open the rewind bar for the turn.
    Rewind,
    /// The bar's Rewind button: do it.
    Go,
    /// Fork from before the turn.
    Fork,
    /// Copy your message.
    Copy,
    /// Close the rewind bar without rewinding.
    Cancel,
    /// Bring the rewound turns back.
    Restore,
    /// Fork the turns that were rewound into a session.
    ForkRewound,
    /// Undo the last turn's edits.
    Undo,
    /// Put the undone edits back.
    Redo,
    /// Go back to the session this one forked from.
    Back,
}

/// What pressing a control does, given the turn it belongs to (from 0).
pub type OnTurn = Rc<dyn Fn(TurnAct, usize, &mut Window, &mut App)>;

/// The keys the controls show.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Keys {
    /// Rewind to here.
    pub rewind: SharedString,
    /// Fork from here.
    pub fork: SharedString,
    /// Undo the last turn's edits.
    pub undo: SharedString,
    /// Back to the parent session.
    pub back: SharedString,
}

/// What the transcript adds to its turns besides the turns themselves.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Marks {
    /// The rewind point sits before this turn, with these words ("Rewind point · 2:38 PM").
    pub cut: Option<(usize, SharedString)>,
    /// Turns from this one on are dimmed (they leave).
    pub dim_from: Option<usize>,
    /// The toolbar shows on this turn's message though nothing hovers it.
    pub tools: Option<usize>,
    /// Hovering your message shows the toolbar.
    pub hover: bool,
    /// The last reply's closing line offers "Undo edits".
    pub undo: bool,
    /// What a rewind, an undo or a fork left.
    pub notes: Notes,
    /// The keys.
    pub keys: Keys,
}

impl Marks {
    /// Whether anything is drawn besides the turns (so the rows change).
    pub fn adds_rows(&self) -> bool {
        self.cut.is_some() || self.notes != Notes::default()
    }
}

fn underlined(text: impl Into<SharedString>, color: gpui::Hsla) -> Div {
    div().text_color(color).underline().child(text.into())
}

/// A pressable underlined word ("Restore").
fn link(id: &'static str, text: &'static str, color: gpui::Hsla, act: TurnAct, on: &OnTurn) -> gpui::Stateful<Div> {
    let on = Rc::clone(on);
    div().id(id).flex_none().whitespace_nowrap().cursor_pointer().text_color(color).underline().child(text).on_click(move |_, window, cx| on(act, 0, window, cx))
}

fn key(text: &SharedString, color: gpui::Hsla) -> Option<Div> {
    (!text.is_empty()).then(|| mono(text.clone(), 11.0, color))
}

/// The toolbar on the top edge of your message: Rewind to here, Fork from here, Copy.
pub fn turn_tools(turn: usize, shown: bool, keys: &Keys, on: &OnTurn, t: &Waffle) -> Div {
    let item = |id: &'static str, label: &'static str, hint: Option<&SharedString>, act: TurnAct, first: bool| {
        let on = Rc::clone(on);
        let hover = t.hover;
        div()
            .id((id, turn))
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(26.0))
            .px(px(9.0))
            .rounded(px(4.0))
            .text_size(px(12.0))
            .cursor_pointer()
            .when(first, |d| d.bg(t.hover))
            .when(!first, |d| d.hover(move |s| s.bg(hover)))
            .child(label)
            .children(hint.and_then(|h| key(h, t.faint)))
            .on_click(move |_, window, cx| on(act, turn, window, cx))
    };
    let bar = div()
        .flex()
        .items_center()
        .gap(px(1.0))
        .p(px(2.0))
        .bg(t.paper)
        .border_w(1.0)
        .border_color(t.faint)
        .rounded(px(6.0))
        .child(item("turn-rewind", "Rewind to here", Some(&keys.rewind), TurnAct::Rewind, true))
        .child(item("turn-fork", "Fork from here", Some(&keys.fork), TurnAct::Fork, false))
        .child(item("turn-copy", "Copy", None, TurnAct::Copy, false));
    div().absolute().top(px(-15.0)).right(px(12.0)).when(!shown, |d| d.opacity(0.0).group_hover(SharedString::from(format!("you-{turn}")), |s| s.opacity(1.0))).child(bar)
}

/// The rewind point: a 2 px ink rule with its words, where the transcript would end.
pub fn cut(words: &SharedString, t: &Waffle) -> Div {
    let rule = || div().flex_1().h(px(2.0)).bg(t.ink);
    div().flex().items_center().gap(px(12.0)).child(rule()).child(waffle::text::tracked(words, 12.0, 0.6, t.ink).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap()).child(rule())
}

/// A file name in the bar: DM Mono 12, struck through when you changed it since.
fn file(path: &str, kept: bool, t: &Waffle) -> Div {
    let d = mono(SharedString::from(path.to_owned()), 12.0, t.muted);
    if kept {
        d.line_through()
    } else {
        d
    }
}

/// The bar that replaces the box while you decide: the preview of what leaves and what goes
/// back, Rewind, Cancel, and fork instead. `stack` puts the buttons in a column (compact).
pub fn rewind_bar(plan: &Plan, turn: usize, time: &str, stack: bool, keys: &Keys, on: &OnTurn, t: &Waffle) -> AnyElement {
    let press = |act: TurnAct| {
        let on = Rc::clone(on);
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| on(act, turn, window, cx)
    };
    let height = if stack { 40.0 } else { 32.0 };
    let ring = waffle::focus::Ring::on_paper(t);
    let rewind = button("rewind-go", &plan.button(), Some("↵"), Look::Primary, t).h(px(height)).when(stack, |b| b.w_full().justify_center()).on_click(press(TurnAct::Go));
    let rewind = rewind.shadow(ring.shadows());
    let cancel = button("rewind-cancel", "Cancel", Some("Esc"), Look::Default, t).h(px(height)).when(stack, |b| b.w_full().justify_center()).on_click(press(TurnAct::Cancel));
    let fork = button("rewind-fork", "Fork from here instead", Some(&keys.fork), Look::Text, t)
        .h(px(height))
        .border_color(gpui::transparent_black())
        .text_color(t.muted)
        .when(stack, |b| b.w_full().justify_center())
        .on_click(press(TurnAct::Fork));
    let caution = plan.caution().map(|line| div().text_color(t.ink).child(SharedString::from(line)));
    div()
        .id("rewind-bar")
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(12.0))
        .p(px(if stack { 14.0 } else { 16.0 }))
        .border_w(1.0)
        .border_color(t.ink)
        .rounded(px(8.0))
        .bg(t.paper)
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .gap(px(8.0))
                .child(div().flex().items_baseline().gap(px(4.0)).text_size(px(15.0)).child(serif("Rewind", 22.0, 22.0)).child(SharedString::from(plan.heading())))
                .child(div().text_size(px(12.0)).text_color(t.faint).whitespace_nowrap().child(SharedString::from(time.to_owned()))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .text_size(px(13.0))
                .line_height(px(20.0))
                .child(SharedString::from(plan.leaves()))
                .child(div().flex().flex_wrap().gap_x(px(14.0)).gap_y(px(2.0)).children(plan.files.iter().map(|path| file(path, plan.kept.iter().any(|kept| kept.path == *path), t))))
                .children(caution)
                .child(div().text_color(t.muted).child(SharedString::from(plan.comes_back()))),
        )
        .child(
            div()
                .flex()
                .gap(px(8.0))
                .items_center()
                .when(stack, |d| d.flex_col())
                .child(rewind)
                .child(cancel)
                .when(!stack, |d| d.child(div().flex_1()))
                .child(fork),
        )
        .into_any_element()
}

/// What stays after a rewind: one dashed row where the turns were.
pub fn rewound(note: &Rewound, on: &OnTurn, t: &Waffle) -> Div {
    let (head, rest) = note.words();
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .py(px(8.0))
        .px(px(12.0))
        .rounded(px(8.0))
        .border_w(1.0)
        .border_dashed()
        .border_color(t.faint)
        .text_size(px(13.0))
        .child(div().text_color(t.faint).font_weight(FontWeight::BOLD).child("↶"))
        .child(div().flex_1().min_w_0().text_color(t.muted).child(div().flex().flex_wrap().child(div().text_color(t.ink).child(SharedString::from(head))).child(SharedString::from(rest))))
        .when(note.restorable, |row| row.child(link("rewound-restore", "Restore", t.ink, TurnAct::Restore, on)))
        .child(link("rewound-fork", "Fork them into a session", t.muted, TurnAct::ForkRewound, on))
}

/// The note after an undo: what came back, and Redo.
pub fn undone(note: &Undone, on: &OnTurn, t: &Waffle) -> Div {
    let (head, rest) = note.words();
    let mut text = div().flex().flex_wrap().items_baseline().child(div().text_color(t.ink).child(head)).child(SharedString::from(format!("{rest} ")));
    for (i, path) in note.files.iter().enumerate() {
        if i > 0 {
            text = text.child(" and ");
        }
        text = text.child(div().italic().underline().font_family(waffle::theme::face::MONO).child(SharedString::from(path.clone())));
    }
    text = text.child(SharedString::from(format!(" {}", note.tail())));
    div()
        .flex()
        .items_baseline()
        .gap(px(10.0))
        .text_size(px(13.0))
        .line_height(px(20.0))
        .child(div().w(px(10.0)).flex_none().text_color(t.faint).font_weight(FontWeight::BOLD).child("↶"))
        .child(div().flex_1().min_w_0().text_color(t.muted).child(text))
        .child(link("undone-redo", "Redo", t.ink, TurnAct::Redo, on))
}

/// The note at the start of a fork, with the key back to where it came from.
pub fn forked(note: &Forked, keys: &Keys, on: &OnTurn, t: &Waffle) -> Div {
    let (head, rest) = note.words();
    div()
        .flex()
        .items_baseline()
        .gap(px(10.0))
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(t.muted)
        .child(div().w(px(10.0)).flex_none().text_color(t.faint).font_weight(FontWeight::BOLD).child("⑂"))
        .child(div().flex_1().min_w_0().child(div().flex().flex_wrap().child(head).child(underlined(SharedString::from(note.from.clone()), t.ink)).child(SharedString::from(rest))))
        .child(
            div()
                .id("forked-back")
                .flex()
                .flex_none()
                .gap(px(4.0))
                .text_size(px(12.0))
                .text_color(t.faint)
                .whitespace_nowrap()
                .cursor_pointer()
                .child("Back")
                .children(key(&keys.back, t.faint))
                .on_click({
                    let on = Rc::clone(on);
                    move |_, window, cx| on(TurnAct::Back, 0, window, cx)
                }),
        )
}

/// "Undo edits" and its key, at the end of the last reply's closing line.
pub fn undo_offer(keys: &Keys, on: &OnTurn, t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child("·")
        .child(link("closing-undo", "Undo edits", t.ink, TurnAct::Undo, on))
        .children(key(&keys.undo, t.faint))
}
