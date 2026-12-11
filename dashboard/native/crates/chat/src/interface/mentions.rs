//! The composer's menus: the slash menu (commands, then skills), the @ menu (files and folders,
//! then sessions and agents), and the line that says nothing matches. They float above the box
//! at its full width: paper with a 1 px rule border, a chip fill and a 2 px ink bar on the
//! selected row, the match underlined in bold, and a footer of keys. Drawn from the design's
//! `Workbench.tsx` (`SlashMenu`, `MentionMenu`); every word comes from `domain::mentions`.

use std::ops::Range;
use std::rc::Rc;

use command::{Platform, Stroke};
use gpui::{div, prelude::*, App, Div, FontWeight, Hsla, SharedString, Stateful, StyledText, TextRun, UnderlineStyle, Window};
use waffle::hatch::hatch;
use waffle::text::tracked;
use waffle::theme::{face, root_font};
use waffle::zoom::Borders;
use waffle::px;
use waffle::Waffle;

use crate::domain::context::tokens;
use crate::domain::mentions::{self, Help, ItemKind, Kind, MentionRow, Mentions, NoMatch, Slash, SlashRow};

/// What a click on row `n` does.
pub type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The floating panel: paper, a 1 px rule border, r 8.
fn floating(t: &Waffle) -> Div {
    div().flex().flex_col().w_full().overflow_hidden().rounded(px(8.0)).border_w(1.0).border_color(t.rule).bg(t.paper)
}

/// A section's head: a tracked label, and optionally a note at the right.
fn head(label: &str, right: Option<&str>, t: &Waffle) -> Div {
    div()
        .flex()
        .justify_between()
        .items_baseline()
        .pt(px(10.0))
        .pb(px(4.0))
        .px(px(12.0))
        .child(tracked(label, 11.0, 0.6, t.faint).line_height(px(16.5)))
        .children(right.map(|r| tracked(r, 11.0, 0.6, t.faint).line_height(px(16.5))))
}

/// A row: h 34, a chip fill and a 2 px ink bar when selected.
fn row(id: impl Into<gpui::ElementId>, selected: bool, t: &Waffle) -> Stateful<Div> {
    let hover = t.hover;
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.0))
        .h(px(34.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .when(selected, |r| r.bg(t.chip).child(div().absolute().left_0().top_0().bottom_0().w(px(2.0)).bg(t.ink)))
        .when(!selected, |r| r.hover(move |s| s.bg(hover)))
}

/// A mono name with its match underlined in bold.
fn matched(text: &str, hit: Option<Range<usize>>, mono: bool, size: f32, color: Hsla) -> Div {
    let base = if mono { gpui::font(face::MONO) } else { root_font() };
    let run = |len: usize, bold: bool| TextRun {
        len,
        font: if bold { gpui::Font { weight: FontWeight::BOLD, ..base.clone() } } else { base.clone() },
        color,
        background_color: None,
        underline: bold.then_some(UnderlineStyle { thickness: px(1.0), color: Some(color), wavy: false }),
        strikethrough: None,
    };
    let runs: Vec<TextRun> = match hit {
        Some(range) if range.end <= text.len() => [run(range.start, false), run(range.len(), true), run(text.len() - range.end, false)].into_iter().filter(|r| r.len > 0).collect(),
        _ => vec![run(text.len(), false)],
    };
    div().flex_none().text_size(px(size)).child(StyledText::new(SharedString::from(text.to_owned())).with_runs(runs))
}

/// One key cap: min 20 × 20, mono 11, a 2 px bottom edge.
fn cap(label: String, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(20.0))
        .h(px(20.0))
        .px(px(5.0))
        .rounded(px(5.0))
        .border_w(1.0)
        .border_b_w(2.0)
        .border_color(t.rule)
        .font_family(face::MONO)
        .text_size(px(11.0))
        .text_color(t.ink)
        .whitespace_nowrap()
        .child(label)
}

/// The caps of a stroke written as the keymap writes it ("secondary-enter") for `platform`.
pub fn caps_of(stroke: &str, platform: Platform) -> Vec<String> {
    Stroke::parse(stroke).map_or_else(|_| vec![stroke.to_owned()], |s| s.caps(platform))
}

/// The footer: caps and what they do, a note at the right.
fn foot(keys: &[(&[&str], &str)], right: &str, platform: Platform, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(14.0))
        .px(px(12.0))
        .py(px(8.0))
        .border_t_w(1.0)
        .border_color(t.rule)
        .text_size(px(12.0))
        .line_height(px(18.0))
        .text_color(t.muted)
        .children(keys.iter().map(|(strokes, what)| {
            let caps = strokes.iter().flat_map(|s| caps_of(s, platform)).map(|c| cap(c, t));
            div().flex().flex_none().items_center().gap(px(6.0)).child(div().flex().gap(px(3.0)).children(caps)).child(SharedString::from((*what).to_owned()))
        }))
        .child(div().flex_1())
        .child(div().text_color(t.faint).whitespace_nowrap().child(SharedString::from(right.to_owned())))
}

/// The text of a name, ellipsised on one line.
fn about(text: &str, size: f32, color: Hsla) -> Div {
    div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(px(size)).text_color(color).child(SharedString::from(text.to_owned()))
}

/// The slash menu: commands, then skills, `menu.selected` highlighted.
pub fn slash_menu(menu: &Slash, platform: Platform, on_pick: &OnPick, t: &Waffle) -> Div {
    let section = |label: &str, right: Option<&str>, skills: bool| {
        let rows: Vec<(usize, &SlashRow)> = menu.rows.iter().enumerate().filter(|(_, r)| matches!(r.item.kind, ItemKind::Skill { .. }) == skills).collect();
        (!rows.is_empty()).then(|| {
            div().flex().flex_col().child(head(label, right, t)).children(rows.into_iter().map(|(i, r)| slash_row(i, r, i == menu.selected, on_pick, t)))
        })
    };
    floating(t)
        .child(
            div()
                .flex()
                .flex_col()
                .px(px(4.0))
                .pt(px(2.0))
                .pb(px(4.0))
                .children(section(mentions::COMMANDS, None, false))
                .children(section(mentions::SKILLS, Some(mentions::SKILLS_NOTE), true))
                .when(menu.rows.is_empty(), |c| c.child(div().px(px(12.0)).py(px(10.0)).text_size(px(13.0)).text_color(t.muted).child("Nothing matches"))),
        )
        .child(foot(
            &[(&["up", "down"], "move"), (&["tab"], "complete"), (&["enter"], "run"), (&["escape"], "close")],
            &menu.count_line(),
            platform,
            t,
        ))
}

fn slash_row(index: usize, entry: &SlashRow, selected: bool, on_pick: &OnPick, t: &Waffle) -> Stateful<Div> {
    let item = &entry.item;
    let blocked = item.unavailable.is_some();
    let pick = Rc::clone(on_pick);
    let name = matched(&item.name, entry.hit.clone(), true, 13.0, if blocked { t.faint } else { t.ink }).w(px(168.0));
    let r = row(("slash-row", index), selected, t)
        .when(!blocked, |r| r.on_click(move |_, window, cx| pick(index, window, cx)))
        .when(blocked, |r| r.cursor_default().child(div().absolute().inset_0().child(hatch(t.rule))))
        .child(name);
    match (&item.unavailable, &item.kind) {
        (Some(why), _) => r
            .child(about(&why.why, 12.0, t.muted).flex_none())
            .child(div().flex_1())
            .child(div().text_size(px(12.0)).text_color(t.muted).underline().child(SharedString::from(why.fix.to_string()))),
        (None, ItemKind::Command { note }) => r
            .child(about(&item.about, 13.0, t.muted))
            .when(!note.is_empty(), |r| r.child(div().flex_none().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(note.to_string()))))
            .when(selected, |r| r.child(cap("Tab".to_owned(), t))),
        (None, ItemKind::Skill { source, tokens: cost }) => r
            .child(about(&item.about, 13.0, t.muted))
            .child(div().flex_none().text_size(px(12.0)).text_color(t.faint).child(source.label()))
            .child(div().flex_none().w(px(104.0)).flex().justify_end().font_family(face::MONO).text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().child(SharedString::from(format!("+{} tokens", tokens(*cost))))),
    }
}

/// The @ menu: files and folders, then sessions and agents. `provider` names who would search
/// a folder that is too big (the line under it).
pub fn mention_menu(menu: &Mentions, provider: &str, platform: Platform, on_pick: &OnPick, t: &Waffle) -> Div {
    let split = menu.others_start();
    let section = |label: &str, right: Option<&str>, range: Range<usize>| {
        (!range.is_empty()).then(|| {
            div().flex().flex_col().child(head(label, right, t)).children(range.map(|i| mention_row(i, &menu.rows[i], i == menu.selected, provider, on_pick, t)))
        })
    };
    floating(t)
        .child(
            div()
                .flex()
                .flex_col()
                .px(px(4.0))
                .pt(px(2.0))
                .pb(px(4.0))
                .children(section(mentions::FILES, Some(mentions::TOKENS), 0..split))
                .children(section(mentions::SESSIONS, None, split..menu.rows.len()))
                .when(menu.rows.is_empty(), |c| c.child(div().px(px(12.0)).py(px(10.0)).text_size(px(13.0)).text_color(t.muted).child("Nothing matches"))),
        )
        .child(foot(
            &[
                (&["up", "down"], "move"),
                (&["tab"], "insert"),
                (&["secondary-enter"], "insert the folder, not one file"),
                (&["escape"], "close"),
            ],
            mentions::READ_WHEN_SENT,
            platform,
            t,
        ))
}

fn mention_row(index: usize, entry: &MentionRow, selected: bool, provider: &str, on_pick: &OnPick, t: &Waffle) -> Div {
    let reference = &entry.reference;
    let pick = Rc::clone(on_pick);
    let note = reference.note();
    let is_path = matches!(reference.kind, Kind::File | Kind::Folder { .. });
    let cost = mentions::cost(reference);
    let (dir, name) = reference.split();
    let cost_color = match (entry.too_big, reference.kind) {
        (true, _) => t.alert,
        (false, Kind::Folder { .. }) => t.ink,
        _ => t.muted,
    };
    let hit = entry.hit.clone().map(|r| r.start.saturating_sub(dir.len())..r.end.saturating_sub(dir.len()));
    let mut r = row(("mention-row", index), selected, t).on_click(move |_, window, cx| pick(index, window, cx));
    r = if is_path {
        r.child(div().flex().flex_none().font_family(face::MONO).text_size(px(13.0)).child(div().text_color(t.faint).child(SharedString::from(dir.to_owned()))).child(matched(name, hit, true, 13.0, t.ink)))
    } else {
        if let Kind::Agent { waiting: true } = reference.kind {
            r = r.child(div().flex_none().text_size(px(11.0)).text_color(t.decide).font_family(face::MARKS).child("◆"));
        }
        let waiting = matches!(reference.kind, Kind::Agent { waiting: true });
        let label = matched(&reference.label, entry.hit.clone(), false, 13.0, t.ink).when(waiting, |l| l.ml(px(-4.0)));
        r.child(label)
    };
    let note_color = if matches!(reference.kind, Kind::Agent { waiting: true }) { t.decide } else { t.muted };
    let r = r.child(about(&note, 12.0, note_color)).child(div().flex_none().w(px(48.0)).flex().justify_end().font_family(face::MONO).text_size(px(12.0)).text_color(cost_color).when(entry.too_big, |c| c.font_weight(FontWeight::SEMIBOLD)).child(SharedString::from(cost)));
    // Too big: the reason under the row, in alert.
    let r = r.into_any_element();
    div().flex().flex_col().child(r).when(entry.too_big, |c| c.child(div().px(px(12.0)).pt(px(4.0)).pb(px(8.0)).text_size(px(12.0)).text_color(t.alert).child(SharedString::from(mentions::too_big_line(provider)))))
}

/// A key /help lists: a fixed key of the box, or a command's binding (the person's own).
#[derive(Clone, Copy)]
enum HelpKey {
    /// A key of the box itself.
    Stroke(&'static str),
    /// A command, drawn with its first binding.
    Action(&'static str),
}

/// The keys /help lists, with what each does.
const HELP_KEYS: [(HelpKey, &str); 8] = [
    (HelpKey::Stroke("enter"), "Send"),
    (HelpKey::Stroke("shift-enter"), "New line"),
    (HelpKey::Action("chat_composer::EditLast"), "Edit your last message (empty box)"),
    (HelpKey::Action("chat_composer::StopTurn"), "Stop the turn"),
    (HelpKey::Action(command::catalog::id::NEW_SESSION), "New session"),
    (HelpKey::Action("chat_side::ToggleSideChat"), "Ask on the side"),
    (HelpKey::Action("chat_composer::ChooseModel"), "Choose the model"),
    (HelpKey::Action(command::catalog::id::CHEATSHEET), "Every keyboard shortcut"),
];

/// The keys' head in /help.
const HELP_KEYS_HEAD: &str = "Keys";

/// /help, above the box: the commands with what each does, the skills line, then the keys of
/// the box and the chat in the person's own bindings (an unbound command is left out).
pub fn help_panel(help: &Help, cx: &App, t: &Waffle) -> Div {
    let keymap = command::keymap(cx);
    let platform = keymap.platform();
    let line = || div().flex().items_center().gap(px(12.0)).h(px(30.0)).px(px(12.0));
    let commands = help.commands.iter().map(|(name, what)| {
        line()
            .child(div().w(px(168.0)).flex_none().font_family(face::MONO).text_size(px(13.0)).text_color(t.ink).child(SharedString::from(name.to_string())))
            .child(about(what, 13.0, t.muted))
    });
    let keys = HELP_KEYS.iter().filter_map(|(key, what)| {
        let caps = match key {
            HelpKey::Stroke(stroke) => caps_of(stroke, platform),
            HelpKey::Action(action) => keymap.of(action).next()?.stroke.caps(platform),
        };
        Some(line().child(div().w(px(168.0)).flex_none().flex().gap(px(3.0)).children(caps.into_iter().map(|c| cap(c, t)))).child(about(what, 13.0, t.muted)))
    });
    floating(t)
        .child(
            div().id("help-panel").flex().flex_col().max_h(px(420.0)).overflow_y_scroll().px(px(4.0)).pt(px(2.0)).pb(px(4.0))
                .child(head(mentions::COMMANDS, None, t))
                .children(commands)
                .children(help.skills_line().map(|text| div().px(px(12.0)).py(px(6.0)).text_size(px(13.0)).text_color(t.muted).child(text)))
                .child(head(HELP_KEYS_HEAD, None, t))
                .children(keys),
        )
        .child(foot(&[(&["escape"], "close")], "", platform, t))
}

/// "No command or skill matches /rewnd. Did you mean /rewind? Tab takes it."
pub fn no_match(miss: &NoMatch, t: &Waffle) -> Div {
    let mono = |text: &str| div().font_family(face::MONO).child(SharedString::from(text.to_owned()));
    floating(t)
        .flex_row()
        .flex_wrap()
        .items_baseline()
        .gap(px(4.0))
        .px(px(16.0))
        .py(px(12.0))
        .text_size(px(13.0))
        .line_height(px(20.0))
        .child("No command or skill matches")
        .child(mono(&miss.typed))
        .child(".")
        .children(miss.suggestion.as_ref().map(|name| {
            div()
                .flex()
                .items_baseline()
                .gap(px(4.0))
                .child("Did you mean")
                .child(mono(name).underline())
                .child("?")
                .child(div().text_color(t.faint).child("Tab takes it."))
        }))
}
