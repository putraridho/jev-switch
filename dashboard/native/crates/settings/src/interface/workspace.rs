//! The Workspace pages (MCP servers, Skills, Permissions): one list + detail pattern drawn
//! for all three. A toolbar (the filter field and its segments), the items grouped by where
//! they live, and an item's details beside the list at wide+, in a drawer below it, and as a
//! page drilled into at compact. Reading and changing go through the Workspace ports on the
//! background executor; the page shows what was read last.

use waffle::focus::FocusRing as _;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    deferred, div, prelude::*, AnyElement, App, ClickEvent, Context, Div, Entity, Focusable, FontWeight, Hsla, SharedString, Stateful,
    StyledText, TextRun, WeakEntity, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, small_button, Look};
use waffle::field::{FieldEvent, TextField};
use waffle::seg::{seg, SegLook};
use waffle::tag::chip;
use waffle::text::serif;
use waffle::fluid::Class;
use waffle::theme::face;
use waffle::Waffle;

use super::parts::{glyph, panel, scope_line, tone, Head};
use super::screen::SettingsScreen;
use crate::application::workspace::{Change, Refused, WorkspaceEditor, WorkspacePorts, WorkspaceSource};
use crate::domain::layout::{Layout, CONTENT_MAX};
use crate::domain::mcp::State;
use crate::domain::page::Page;
use crate::domain::permissions::Rule;
use crate::domain::skills::{FrontMatter, Reloaded};
use crate::domain::status::Health;
use crate::domain::summary::Summary;
use crate::domain::workspace::{add_title, needle, selected, Catalog, ListState, Placement, Places, Shown, Side};

/// Between the list's column and the details beside it (wide+).
const SIDE_GAP: f32 = 24.0;
/// A row's name line and second line, as tall as the design draws them.
const NAME_LINE: f32 = 21.0;
const SUB_LINE: f32 = 18.0;
/// The "Applies to" line under a Workspace page's title.
const SCOPE_ROW: f32 = 20.0;
/// How long the "Removed" toast stays.
const TOAST_FOR: Duration = Duration::from_secs(6);

/// A Workspace page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum WsPage {
    /// MCP servers.
    Mcp,
    /// Skills.
    Skills,
    /// Permissions.
    Perms,
}

impl WsPage {
    const ALL: [Self; 3] = [Self::Mcp, Self::Skills, Self::Perms];

    fn of(page: Page) -> Option<Self> {
        match page {
            Page::Mcp => Some(Self::Mcp),
            Page::Skills => Some(Self::Skills),
            Page::Permissions => Some(Self::Perms),
            _ => None,
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn page(self) -> Page {
        match self {
            Self::Mcp => Page::Mcp,
            Self::Skills => Page::Skills,
            Self::Perms => Page::Permissions,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Mcp => "Filter servers",
            Self::Skills => "Filter skills",
            Self::Perms => "Filter rules",
        }
    }

    fn add_label(self, compact: bool) -> &'static str {
        match (self, compact) {
            (_, true) => "+ Add",
            (Self::Mcp, false) => "+ Add server",
            (Self::Skills, false) => "+ Add skill",
            (Self::Perms, false) => "+ Add rule",
        }
    }

    /// Its list reloads as a whole (Permissions are read with the rest).
    fn reloads(self) -> bool {
        self != Self::Perms
    }
}

/// A removal waiting for the user's answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Removal {
    /// That server.
    Server(Arc<str>),
    /// That skill.
    Skill(Arc<str>),
}

/// "Removed …" at the foot of the page, with Undo.
pub(super) struct Toast {
    pub(super) text: SharedString,
    pub(super) undo: Option<Rule>,
    id: u64,
}

/// The add forms' fields and choices.
pub(super) struct Forms {
    pub(super) server_target: Entity<TextField>,
    pub(super) server_name: Entity<TextField>,
    pub(super) server_env: Entity<TextField>,
    pub(super) server_to: usize,
    /// The name last filled in from the target, so typing a name of one's own stops it.
    pub(super) suggested: String,
    pub(super) skill_from: usize,
    pub(super) skill_path: Entity<TextField>,
    pub(super) skill_to: usize,
    /// The path last read, and what its `SKILL.md` holds.
    pub(super) skill_read: Option<(String, Option<FrontMatter>)>,
    pub(super) rule_kind: usize,
    pub(super) rule_text: Entity<TextField>,
    pub(super) rule_any: bool,
}

/// The Workspace pages' state.
pub struct Workspace {
    source: Arc<dyn WorkspaceSource>,
    pub(super) editor: Arc<dyn WorkspaceEditor>,
    pub(super) places: Places,
    /// What was read last; `None` until the first read.
    pub(super) catalog: Option<Catalog>,
    pub(super) reloading: bool,
    /// What the last skills reload found, for its banner.
    pub(super) reloaded: Option<Reloaded>,
    lists: [ListState; 3],
    filters: [Entity<TextField>; 3],
    pub(super) confirm: Option<Removal>,
    pub(super) toast: Option<Toast>,
    /// The row whose ⋯ menu is open.
    pub(super) menu: Option<Arc<str>>,
    /// A read or change that was refused.
    pub(super) problem: Option<String>,
    pub(super) forms: Forms,
    next_toast: u64,
    /// The width class the page was last drawn at, for listeners that close the details.
    pub(super) class: Class,
    pub(super) this: WeakEntity<SettingsScreen>,
}

impl Workspace {
    /// The pages over `ports`; the first read starts now, off the UI thread.
    pub fn new(ports: WorkspacePorts, cx: &mut Context<SettingsScreen>) -> Self {
        let WorkspacePorts { source, editor } = ports;
        let places = source.places();
        let field = |cx: &mut Context<SettingsScreen>, placeholder: &str| {
            let field = cx.new(|cx| TextField::new(placeholder.to_owned(), None, cx));
            cx.subscribe(&field, |screen, _, event, cx| {
                if *event == FieldEvent::Escape {
                    if let Some(ws) = WsPage::of(screen.page) {
                        screen.workspace.close(ws, Placement::Drawer);
                    }
                }
                cx.notify();
            })
            .detach();
            field
        };
        let filters = WsPage::ALL.map(|ws| field(cx, ws.placeholder()));
        let forms = Forms {
            server_target: field(cx, "https://… or a command, such as uvx mcp-server-fetch"),
            server_name: field(cx, "fetch"),
            server_env: field(cx, "NOTES_ROOT=~/notes"),
            server_to: 0,
            suggested: String::new(),
            skill_from: 0,
            skill_path: field(cx, "~/Downloads/strict-review"),
            skill_to: 0,
            skill_read: None,
            rule_kind: 0,
            rule_text: field(cx, "npm test"),
            rule_any: true,
        };
        let me = Self {
            source,
            editor,
            places,
            catalog: None,
            reloading: false,
            reloaded: None,
            lists: Default::default(),
            filters,
            confirm: None,
            toast: None,
            menu: None,
            problem: None,
            forms,
            next_toast: 0,
            class: Class::WidePlus,
            this: cx.weak_entity(),
        };
        me.read(false, cx);
        me
    }

    /// Reads everything again off the UI thread; `reload` marks it a user's reload.
    fn read(&self, reload: bool, cx: &mut Context<SettingsScreen>) {
        let source = Arc::clone(&self.source);
        cx.spawn(async move |this, cx| {
            let read = cx.background_spawn(async move { source.load() }).await;
            let _ = this.update(cx, |screen, cx| {
                screen.workspace.loaded(read, reload);
                cx.notify();
            });
        })
        .detach();
    }

    fn loaded(&mut self, read: Result<Catalog, Refused>, reload: bool) {
        self.reloading = false;
        match read {
            Ok(fresh) => {
                if reload {
                    let before = self.catalog.as_ref().map(|c| c.skills.as_slice()).unwrap_or_default();
                    self.reloaded = Some(Reloaded::between(before, &fresh.skills));
                }
                self.catalog = Some(fresh);
                self.problem = None;
            }
            Err(refused) => {
                self.problem = Some(refused.words());
                self.catalog.get_or_insert_with(Catalog::default);
            }
        }
    }

    pub(super) fn list(&self, ws: WsPage) -> &ListState {
        &self.lists[ws.index()]
    }

    pub(super) fn list_mut(&mut self, ws: WsPage) -> &mut ListState {
        &mut self.lists[ws.index()]
    }

    /// The design's open details on `page`: github, svelte-a11y, the first rule.
    pub(super) fn show_design_detail(&mut self, page: Page) {
        let Some(ws) = WsPage::of(page) else { return };
        let side = match ws {
            WsPage::Mcp => Side::Item("github".into()),
            WsPage::Skills => Side::Item("svelte-a11y".into()),
            WsPage::Perms => Side::First,
        };
        self.list_mut(ws).show(side);
    }

    /// One of the design's other states of `page`: its add form, a server's sign-in, the
    /// question before a removal, or the empty list (`add`, `signin`, `remove`, `empty`).
    pub(super) fn show_design_state(&mut self, page: Page, state: &str) {
        let Some(ws) = WsPage::of(page) else { return };
        match (state, ws) {
            ("add", _) => self.list_mut(ws).show(Side::Add),
            ("signin", WsPage::Mcp) => self.list_mut(ws).show(Side::SignIn("linear".into())),
            // The design removes the failing Codex server, whose row the list shows selected.
            ("remove", WsPage::Mcp) => {
                const NAME: &str = "postgres-staging-read-replica-eu-west";
                self.list_mut(ws).show(Side::Item(NAME.into()));
                self.confirm = Some(Removal::Server(NAME.into()));
            }
            ("remove", WsPage::Skills) => {
                self.show_design_detail(page);
                self.confirm = Some(Removal::Skill("svelte-a11y".into()));
            }
            ("empty", _) => self.catalog = Some(Catalog::default()),
            _ => self.show_design_detail(page),
        }
    }

    /// Closes `ws`'s details.
    pub(super) fn close(&mut self, ws: WsPage, placement: Placement) {
        self.list_mut(ws).close(placement);
        self.menu = None;
    }

    /// Closes `ws`'s details where they show at the width last drawn.
    pub(super) fn close_side(&mut self, ws: WsPage) {
        self.close(ws, Placement::at(self.class));
    }

    /// Escape: closes the removal question, the ⋯ menu, then the open drawer or page.
    pub fn back(&mut self, page: Page) -> bool {
        if self.confirm.take().is_some() || self.menu.take().is_some() {
            return true;
        }
        match WsPage::of(page) {
            Some(ws) if self.list(ws).open => {
                self.list_mut(ws).close(Placement::Drawer);
                true
            }
            _ => false,
        }
    }

    /// A click listener that runs `f` on the screen.
    pub(super) fn act(
        &self,
        f: impl Fn(&mut SettingsScreen, &mut Window, &mut Context<SettingsScreen>) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let this = self.this.clone();
        move |_, window, cx| {
            let _ = this.update(cx, |screen, cx| {
                f(screen, window, cx);
                cx.notify();
            });
        }
    }

    /// A segment chooser that runs `f` with the index on the screen.
    pub(super) fn choose(&self, f: impl Fn(&mut SettingsScreen, usize) + 'static) -> waffle::seg::Choose {
        let this = self.this.clone();
        Rc::new(move |index, _, cx| {
            let _ = this.update(cx, |screen, cx| {
                f(screen, index);
                cx.notify();
            });
        })
    }

    /// The filter field's text, as items match it.
    fn needle(&self, ws: WsPage, cx: &App) -> Option<String> {
        needle(self.filters[ws.index()].read(cx).text())
    }
}

/// A group of rows, as the shared pattern draws it.
pub(super) struct GroupView {
    pub(super) title: &'static str,
    /// A tag after the title ("Read only").
    pub(super) tag: Option<&'static str>,
    pub(super) file: Option<&'static str>,
    pub(super) purpose: Option<&'static str>,
    pub(super) rows: Vec<RowView>,
}

/// A row, as the shared pattern draws it.
pub(super) struct RowView {
    pub(super) key: Arc<str>,
    pub(super) mark: Option<AnyElement>,
    pub(super) name: SharedString,
    pub(super) chips: Vec<AnyElement>,
    pub(super) sub: AnyElement,
    /// Before the ⋯ (a Sign in button, a switch).
    pub(super) actions: Vec<AnyElement>,
    /// It has a ⋯ menu.
    pub(super) menu: bool,
    pub(super) dim: bool,
}

/// An item's details, the add form or a sign-in, as the shared shell draws it.
pub(super) struct DetailView {
    pub(super) title: SharedString,
    pub(super) mono: bool,
    pub(super) body: Vec<AnyElement>,
    /// The footer's buttons; with `push_first`, the first sits apart at the left.
    pub(super) footer: Vec<Stateful<Div>>,
    pub(super) push_first: bool,
}

/// A ⋯ menu's item.
pub(super) struct MenuItem {
    pub(super) label: &'static str,
    pub(super) danger: bool,
    pub(super) act: Listener,
}

/// A click listener, boxed.
pub(super) type Listener = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How a run of a sentence is set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Run {
    /// In the sentence's face.
    Plain,
    /// In DM Mono (a path, a command).
    Code,
    /// Semibold.
    Bold,
}

/// A sentence that wraps as one paragraph, with runs in mono or bold, in `color`.
pub(super) fn prose(runs: &[(Run, &str)], color: Hsla) -> StyledText {
    let text: String = runs.iter().map(|(_, part)| *part).collect();
    let runs = runs
        .iter()
        .filter(|(_, part)| !part.is_empty())
        .map(|(run, part)| {
            let mut font = gpui::font(if *run == Run::Code { face::MONO } else { face::SANS });
            if *run == Run::Bold {
                font.weight = FontWeight::SEMIBOLD;
            }
            TextRun { len: part.len(), font, color, background_color: None, underline: None, strikethrough: None }
        })
        .collect();
    StyledText::new(text).with_runs(runs)
}

/// The three-dot spinner.
pub(super) fn spin(t: &Waffle) -> Div {
    div().flex().items_center().gap(px(2.0)).children([1.0, 0.55, 0.25].map(|o| div().size(px(4.0)).rounded(px(2.0)).bg(t.ink).opacity(o)))
}

/// A row's status mark (the list writes "not checked" as a bold –).
pub(super) fn mark(health: Health, t: &Waffle) -> AnyElement {
    let (glyph, bold) = match health {
        Health::Checking => return spin(t).into_any_element(),
        Health::Unknown => ("–", true),
        Health::Off | Health::Missing => (health.glyph(), false),
        _ => (health.glyph(), true),
    };
    if health == Health::NeedsYou {
        return super::parts::status_glyph(glyph, tone(health.tone(), t)).into_any_element();
    }
    div().text_size(px(13.0)).text_color(tone(health.tone(), t)).when(bold, |d| d.font_weight(FontWeight::BOLD)).child(glyph).into_any_element()
}

/// Mono text at `size`.
pub(super) fn code(text: impl Into<SharedString>, size: f32) -> Div {
    div().font_family(face::MONO).text_size(px(size)).child(text.into())
}

/// A chip in DM Mono.
pub(super) fn mono_chip(text: impl Into<SharedString>, t: &Waffle) -> Div {
    chip(text, t.muted, t).font_family(face::MONO)
}

/// A button the design's footers use: 13 px medium.
pub(super) fn action(id: impl Into<SharedString>, label: &str, look: Look, t: &Waffle) -> Stateful<Div> {
    button(id, label, None, look, t).font_weight(FontWeight::MEDIUM)
}

/// A banner over a list: a 3 px bar of `bar` at the left, the words, and an action.
pub(super) fn banner(words: impl IntoElement, bar: Hsla, action: Option<AnyElement>, t: &Waffle) -> Div {
    div()
        .relative()
        .flex()
        .items_start()
        .gap(px(10.0))
        .py(px(10.0))
        .px(px(14.0))
        .rounded(px(8.0))
        .bg(t.paper)
        .border_w(1.0)
        .border_color(t.rule)
        .overflow_hidden()
        .text_size(px(13.0))
        .line_height(px(19.0))
        .child(div().absolute().left_0().top_0().bottom_0().w(px(3.0)).bg(bar))
        .child(div().flex_1().text_color(t.ink).child(words))
        .children(action)
}

/// A labelled field of a form: the label, the control, and the line under it.
pub(super) fn form_field(label: &'static str, control: impl IntoElement, help: Option<AnyElement>, t: &Waffle) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(label))
        .child(control)
        .children(help.map(|help| div().text_size(px(12.0)).line_height(px(17.0)).text_color(t.muted).child(help)))
        .into_any_element()
}

/// Radio choices in a ruled box: each a name and a line in mono; pressing one calls `pick`.
pub(super) fn radios(id: &str, items: &[(&str, String)], chosen: usize, pick: waffle::seg::Choose, t: &Waffle) -> Div {
    div().flex().flex_col().border_w(1.0).border_color(t.rule).rounded(px(8.0)).overflow_hidden().children(items.iter().enumerate().map(|(i, (name, line))| {
        let on = i == chosen;
        let pick = Rc::clone(&pick);
        div()
            .id(SharedString::from(format!("{id}-{i}")))
            .flex()
            .items_start()
            .gap(px(10.0))
            .py(px(10.0))
            .px(px(12.0))
            .cursor_pointer()
            .when(i > 0, |r| r.border_t_w(1.0).border_color(t.rule))
            .when(on, |r| r.bg(t.hover))
            .on_click(move |_, window, cx| pick(i, window, cx))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .mt(px(2.0))
                    .size(px(16.0))
                    .rounded(px(8.0))
                    .border(px(1.5))
                    .border_color(if on { t.ink } else { t.faint })
                    .when(on, |c| c.child(div().size(px(8.0)).rounded(px(4.0)).bg(t.ink))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .min_w_0()
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child(name.to_string()))
                    .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(t.muted).font_family(face::MONO).child(line.clone())),
            )
    }))
}

/// A definition list: a 96 px label column and the values (stacked at compact).
pub(super) fn dl(rows: Vec<(&'static str, AnyElement)>, l: &Layout, t: &Waffle) -> AnyElement {
    let compact = l.compact();
    div()
        .flex()
        .flex_col()
        .gap(px(if compact { 4.0 } else { 12.0 }))
        .children(rows.into_iter().enumerate().map(|(i, (label, value))| {
            let label = div().flex_none().pt(px(1.0)).text_size(px(12.0)).text_color(t.muted).child(label);
            let value = div().flex_1().min_w_0().text_size(px(13.0)).line_height(px(19.0)).child(value);
            if compact {
                div().flex().flex_col().gap(px(4.0)).when(i > 0, |r| r.mt(px(8.0))).child(label).child(value)
            } else {
                div().flex().gap(px(16.0)).child(label.w(px(96.0))).child(value)
            }
        }))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
/// A text field in the design's box: `height` tall, a faint border (ink when focused).
pub(super) fn field_box(field: &Entity<TextField>, height: f32, icon: bool, mono: bool, suffix: Option<AnyElement>, window: &Window, t: &Waffle, cx: &mut App) -> Div {
    let focused = field.focus_handle(cx).is_focused(window);
    field.update(cx, |f, _| f.set_mode(Some(t.mode)));
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(height))
        .min_w_0()
        .px(px(10.0))
        .rounded(px(6.0))
        .bg(t.paper)
        .border_w(1.0)
        .border_color(if focused { t.ink } else { t.faint })
        .when(focused, |b| b.border_w(2.0).px(px(9.0)))
        .text_size(px(13.0))
        .line_height(px(18.0))
        .when(mono, |b| b.font_family(face::MONO))
        .when(icon, |b| b.child(div().text_size(px(12.0)).text_color(t.faint).font_family(face::SANS).child("⌕")))
        .child(div().flex_1().min_w_0().child(field.clone()))
        .children(suffix)
}

impl SettingsScreen {
    fn ws(&self) -> Option<WsPage> {
        WsPage::of(self.page)
    }

    fn placement(l: &Layout) -> Placement {
        Placement::at(l.class)
    }

    /// The first item the page lists, as filtered.
    fn first_key(&self, ws: WsPage, l: &Layout, cx: &App) -> Option<Arc<str>> {
        let catalog = self.workspace.catalog.as_ref()?;
        let needle = self.workspace.needle(ws, cx);
        let filter = self.workspace.list(ws).filter;
        match ws {
            WsPage::Mcp => super::mcp::visible(catalog, filter, needle.as_deref(), l).first().and_then(|(_, r)| r.first()).map(|s| Arc::clone(&s.name)),
            WsPage::Skills => super::skills::visible(catalog, filter, needle.as_deref()).first().and_then(|(_, r)| r.first()).map(|s| Arc::clone(&s.name)),
            WsPage::Perms => super::permissions::visible(catalog, filter, needle.as_deref()).first().and_then(|(_, r)| r.first()).map(|r| Arc::clone(&r.text)),
        }
    }

    /// What `ws`'s details show at this width.
    fn shown(&self, ws: WsPage, l: &Layout, cx: &App) -> Option<Shown> {
        let catalog = self.workspace.catalog.as_ref()?;
        let first = self.first_key(ws, l, cx);
        let exists = |key: &str| match ws {
            WsPage::Mcp => catalog.servers.iter().any(|s| &*s.name == key),
            WsPage::Skills => catalog.skills.iter().any(|s| &*s.name == key),
            WsPage::Perms => catalog.rules.iter().any(|r| &*r.text == key),
        };
        self.workspace.list(ws).shown(Self::placement(l), first.as_ref(), exists)
    }

    /// The port that reads Chat's folder.
    pub(super) fn workspace_source(&self) -> Arc<dyn WorkspaceSource> {
        Arc::clone(&self.workspace.source)
    }

    /// The page's column is as wide as the room left beside the details (wide+), else
    /// [`CONTENT_MAX`].
    pub(super) fn column_max(&self, l: &Layout, cx: &App) -> f32 {
        match self.ws() {
            Some(ws) if Self::placement(l) == Placement::Inline && self.shown(ws, l, cx).is_some() => l.room - l.detail - SIDE_GAP,
            _ => CONTENT_MAX,
        }
    }

    /// Under a Workspace page's title: "Applies to ~/src/jev-switch Change".
    pub(super) fn workspace_scope(&self, t: &Waffle, cx: &mut Context<Self>) -> Option<Div> {
        self.ws()?;
        let folder = self.workspace.places.folder_line();
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .mt(px(4.0))
                .min_h(px(SCOPE_ROW))
                .min_w_0()
                .child(div().text_size(px(13.0)).text_color(t.muted).child("Applies to"))
                .child(scope_line("page-scope-change", &folder, false, t, cx.listener(|_, _, _, cx| cx.emit(super::screen::SettingsEvent::ChangeFolder)))),
        )
    }

    /// The head's buttons on a Workspace page: Reload all and Add.
    pub(super) fn workspace_actions(&self, l: &Layout, t: &Waffle) -> Option<Div> {
        let ws = self.ws()?;
        let w = &self.workspace;
        if l.compact() && w.list(ws).open {
            return None;
        }
        let adding = w.list(ws).side == Side::Add && (w.list(ws).open || Self::placement(l) == Placement::Inline);
        let reload = (ws.reloads() && !l.compact()).then(|| {
            let reload = if w.reloading {
                // The spinner goes before the words: an empty label, then both.
                action("ws-reload", "", Look::Default, t).gap(px(6.0)).pl(px(6.0)).child(spin(t)).child("Reloading…")
            } else {
                action("ws-reload", "↻ Reload all", Look::Default, t)
            };
            reload.on_click(w.act(|screen, _, cx| screen.reload(cx)))
        });
        let add = if adding {
            action("ws-add", ws.add_label(l.compact()), Look::Default, t).bg(t.selected).border_color(t.selected).text_color(t.faint)
        } else {
            action("ws-add", ws.add_label(l.compact()), Look::Primary, t).on_click(w.act(move |screen, window, cx| screen.open_add(ws, window, cx)))
        };
        Some(div().flex().flex_none().items_center().gap(px(8.0)).children(reload).child(add))
    }

    /// When Chat has moved to another folder, the Workspace pages follow it: the new folder's
    /// paths, and its lists read again.
    pub(super) fn follow_folder(&mut self, cx: &mut Context<Self>) {
        let places = self.workspace.source.places();
        if places != self.workspace.places {
            self.workspace.places = places;
            self.workspace.read(false, cx);
        }
    }

    /// Reads everything again (Reload all).
    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        if self.workspace.reloading {
            return;
        }
        self.workspace.reloading = true;
        self.workspace.reloaded = None;
        self.workspace.read(true, cx);
    }

    fn open_add(&mut self, ws: WsPage, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace.list_mut(ws).show(Side::Add);
        let f = &self.workspace.forms;
        let first = match ws {
            WsPage::Mcp => &f.server_target,
            WsPage::Skills => &f.skill_path,
            WsPage::Perms => &f.rule_text,
        };
        window.focus(&first.focus_handle(cx), cx);
    }

    /// Applies `change` off the UI thread; `done` runs on the screen once it is applied.
    pub(super) fn apply(&mut self, change: Change, done: impl FnOnce(&mut Self, Result<(), Refused>, &mut Context<Self>) + 'static, cx: &mut Context<Self>) {
        let editor = Arc::clone(&self.workspace.editor);
        cx.spawn(async move |this, cx| {
            let answer = cx.background_spawn(async move { editor.apply(change) }).await;
            let _ = this.update(cx, |screen, cx| {
                if let Err(refused) = &answer {
                    screen.workspace.problem = Some(refused.words());
                }
                done(screen, answer, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Checks a server again off the UI thread, showing it as being checked meanwhile.
    pub(super) fn check(&mut self, name: Arc<str>, cx: &mut Context<Self>) {
        let Some(catalog) = self.workspace.catalog.as_mut() else { return };
        let Some(server) = catalog.servers.iter_mut().find(|s| s.name == name) else { return };
        let before = std::mem::replace(&mut server.state, State::Checking);
        let editor = Arc::clone(&self.workspace.editor);
        cx.spawn(async move |this, cx| {
            let key = Arc::clone(&name);
            let answer = cx.background_spawn(async move { editor.check(&key) }).await;
            let _ = this.update(cx, |screen, cx| {
                let state = answer.unwrap_or_else(|refused| {
                    screen.workspace.problem = Some(refused.words());
                    before
                });
                if let Some(server) = screen.workspace.catalog.as_mut().and_then(|c| c.servers.iter_mut().find(|s| s.name == name)) {
                    server.state = state;
                    server.checked_mins = Some(0);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Starts the provider's sign-in for the server (it opens the browser); the panel it opened
    /// waits for the person.
    pub(super) fn start_sign_in(&mut self, name: &Arc<str>, cx: &mut Context<Self>) {
        let Some(source) = self.workspace.catalog.as_ref().and_then(|c| c.servers.iter().find(|s| s.name == *name)).map(|s| s.source) else { return };
        self.apply(Change::SignIn { name: Arc::clone(name), source }, |_, _, _| {}, cx);
    }

    /// Shows the toast; it goes after [`TOAST_FOR`].
    pub(super) fn toast(&mut self, text: String, undo: Option<Rule>, cx: &mut Context<Self>) {
        let id = self.workspace.next_toast;
        self.workspace.next_toast += 1;
        self.workspace.toast = Some(Toast { text: text.into(), undo, id });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOAST_FOR).await;
            let _ = this.update(cx, |screen, cx| {
                if screen.workspace.toast.as_ref().is_some_and(|toast| toast.id == id) {
                    screen.workspace.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The page's panels: the toolbar, a banner, and the groups (or why there are none).
    pub(super) fn workspace_page(&mut self, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(ws) = self.ws() else { return Vec::new() };
        self.workspace.class = l.class;
        let Some(catalog) = self.workspace.catalog.as_ref() else {
            let reading = div().flex().items_center().gap(px(10.0)).py(px(24.0)).text_size(px(13.0)).text_color(t.muted).child(spin(t)).child("Reading this folder…");
            return vec![panel(Head::default(), reading, l, t).into_any_element()];
        };
        if ws == WsPage::Mcp && catalog.servers.is_empty() && !self.workspace.reloading {
            return vec![self.mcp_empty(l, t).into_any_element()];
        }
        let needle = self.workspace.needle(ws, cx);
        let shown = self.shown(ws, l, cx);
        let selected = selected(shown.as_ref());
        let (segments, groups, banner) = match ws {
            WsPage::Mcp => (self.mcp_segments(catalog, l), self.mcp_groups(catalog, needle.as_deref(), l, t), self.mcp_banner(t)),
            WsPage::Skills => (self.skills_segments(catalog), self.skills_groups(catalog, needle.as_deref(), l, t), self.skills_banner(t)),
            WsPage::Perms => (self.perms_segments(catalog), self.perms_groups(catalog, needle.as_deref(), l, t), None),
        };
        let mut out = vec![self.toolbar(ws, &segments, l, t, window, cx).into_any_element()];
        out.extend(banner.map(IntoElement::into_any_element));
        if groups.is_empty() {
            let words = match &needle {
                Some(_) => "Nothing here matches the filter.",
                None => "Nothing here in this view.",
            };
            out.push(panel(Head::default(), div().py(px(24.0)).text_size(px(13.0)).text_color(t.muted).child(words), l, t).into_any_element());
        }
        let menu = self.workspace.menu.clone();
        for group in groups {
            out.push(self.group_panel(ws, group, selected, menu.as_deref(), l, t).into_any_element());
        }
        out
    }

    fn toolbar(&self, ws: WsPage, segments: &[String], l: &Layout, t: &Waffle, window: &Window, cx: &mut Context<Self>) -> Div {
        let field = field_box(&self.workspace.filters[ws.index()], 32.0, true, false, None, window, t, cx);
        let labels: Vec<&str> = segments.iter().map(String::as_str).collect();
        let chosen = self.workspace.list(ws).filter.min(labels.len().saturating_sub(1));
        let choose = self.workspace.choose(move |screen, i| {
            screen.workspace.list_mut(ws).filter = i;
        });
        let compact = l.compact();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .pb(px(14.0))
            .child(div().flex_1().min_w(px(180.0)).when(compact, |f| f.w_full()).when(!compact, |f| f.max_w(px(280.0))).child(field))
            .child(div().max_w_full().overflow_hidden().child(seg(&format!("ws-filter-{}", ws.index()), &labels, chosen, SegLook { height: Some(32.0), mono: false, full: false }, choose, t)))
    }

    /// A group's panel: its title and file, the line under it, then its rows.
    fn group_panel(&self, ws: WsPage, group: GroupView, selected: Option<&str>, menu: Option<&str>, l: &Layout, t: &Waffle) -> Div {
        let x = l.panel_pad();
        // The title row: the title, a tag, and the file in mono after it.
        let title = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .min_w_0()
            .child(div().flex_none().child(group.title))
            .children(group.tag.map(|tag| chip(tag, t.muted, t)))
            .children(group.file.map(|file| div().min_w_0().truncate().font_family(face::MONO).text_size(px(12.0)).font_weight(FontWeight::NORMAL).text_color(t.muted).child(file)));
        let mut head = Head::titled("").mark(title);
        if let Some(purpose) = group.purpose.filter(|_| !l.compact()) {
            head = head.purpose(purpose);
        }
        let last = group.rows.len().saturating_sub(1);
        let rows = div()
            .flex()
            .flex_col()
            .mt(px(10.0))
            // The panel pads its body; the rows run to its edges.
            .mx(px(-x))
            .border_t_w(1.0)
            .border_color(t.rule)
            .children(group.rows.into_iter().enumerate().map(|(i, row)| {
                let chosen = selected == Some(&*row.key);
                let open = menu == Some(&*row.key);
                self.list_row(ws, row, chosen, open, i == last, l, t)
            }));
        panel(head, div().child(rows), l, t)
    }

    /// A row: its mark, the name in mono, the chips and second line; actions and ⋯ at the
    /// right (a chevron at compact). Pressing it opens its details.
    #[allow(clippy::too_many_arguments)]
    fn list_row(&self, ws: WsPage, row: RowView, chosen: bool, menu_open: bool, last: bool, l: &Layout, t: &Waffle) -> Stateful<Div> {
        let compact = l.compact();
        let key = Arc::clone(&row.key);
        let group = SharedString::from(format!("ws-row-{}", row.key));
        let open = self.workspace.act(move |screen, _, _| {
            screen.workspace.menu = None;
            screen.workspace.list_mut(ws).show(Side::Item(Arc::clone(&key)));
        });
        let right = div().flex().flex_none().items_center().gap(px(6.0)).children(row.actions).map(|r| {
            if compact {
                r.child(div().text_size(px(18.0)).text_color(t.faint).child("›"))
            } else if row.menu {
                r.child(self.overflow(ws, &row.key, &group, chosen || menu_open, menu_open, t))
            } else {
                r
            }
        });
        div()
            .id(SharedString::from(format!("ws-row-{}-{}", ws.index(), row.key)))
            .focus_ring(waffle::focus::Ring::inside(t))
            .group(group)
            .relative()
            .flex()
            .items_center()
            .gap(px(12.0))
            .min_h(px(if compact { 60.0 } else { 56.0 }))
            .py(px(10.0))
            .px(px(l.panel_pad()))
            .cursor_pointer()
            .when(!last, |r| r.border_b_w(1.0).border_color(t.rule))
            .when(chosen, |r| r.bg(t.selected).child(div().absolute().left_0().top_0().bottom_0().w(px(3.0)).bg(t.ink)))
            .when(!chosen, |r| r.hover(|r| r.bg(t.hover)))
            .when(row.dim, |r| r.opacity(0.55))
            .on_click(open)
            .children(row.mark.map(|m| div().flex().flex_none().justify_center().w(px(14.0)).child(m)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.0))
                    .child(div().min_w_0().truncate().font_family(face::MONO).text_size(px(14.0)).line_height(px(NAME_LINE)).font_weight(FontWeight::MEDIUM).child(row.name))
                    .child(div().flex().items_center().gap(px(8.0)).min_w_0().min_h(px(SUB_LINE)).text_size(px(12.0)).text_color(t.muted).children(row.chips).child(div().flex_1().min_w_0().truncate().child(row.sub))),
            )
            .child(right)
    }

    /// The ⋯ button, and its menu when open.
    fn overflow(&self, ws: WsPage, key: &Arc<str>, group: &SharedString, shown: bool, open: bool, t: &Waffle) -> Div {
        let toggle = {
            let key = Arc::clone(key);
            self.workspace.act(move |screen, _, _| {
                let same = screen.workspace.menu.as_deref() == Some(&*key);
                screen.workspace.menu = (!same).then(|| Arc::clone(&key));
            })
        };
        let dots = div()
            .id(SharedString::from(format!("ws-more-{}-{key}", ws.index())))
            .focus_ring(waffle::focus::Ring::inside(t))
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded(px(6.0))
            .text_size(px(16.0))
            .text_color(t.muted)
            .cursor_pointer()
            .when(!shown, |d| d.opacity(0.55).group_hover(group.clone(), |d| d.opacity(1.0)))
            .hover(|d| d.bg(t.chip))
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                toggle(event, window, cx);
            })
            .child("⋯");
        let menu = open.then(|| {
            let items = match ws {
                WsPage::Mcp => self.mcp_menu(key),
                WsPage::Skills => self.skills_menu(key),
                WsPage::Perms => self.perms_menu(key),
            };
            let close = self.workspace.this.clone();
            deferred(waffle::motion::Arrive::arrive(
                div()
                    .id("ws-menu")
                    .absolute()
                    .top(px(30.0))
                    .right_0()
                    .w(px(200.0))
                    .flex()
                    .flex_col()
                    .p(px(6.0))
                    .rounded(px(10.0))
                    .bg(t.paper)
                    .border_w(1.0)
                    .border_color(t.rule)
                    .shadow_lg()
                    .occlude()
                    .on_mouse_down_out(move |_, _, cx| {
                        let _ = close.update(cx, |screen, cx| {
                            screen.workspace.menu = None;
                            cx.notify();
                        });
                    })
                    .children(items.into_iter().enumerate().map(|(i, item)| {
                        let MenuItem { label, danger, act } = item;
                        div()
                            .id(SharedString::from(format!("ws-menu-{i}")))
                            .focus_ring(waffle::focus::Ring::inside(t))
                            .flex()
                            .items_center()
                            .h(px(32.0))
                            .px(px(8.0))
                            .rounded(px(6.0))
                            .text_size(px(13.0))
                            .text_color(if danger { t.alert } else { t.ink })
                            .cursor_pointer()
                            .hover(|r| r.bg(t.hover))
                            .on_click(move |event, window, cx| {
                                cx.stop_propagation();
                                act(event, window, cx);
                            })
                            .child(label)
                    })), "ws-menu-enter", waffle::motion::Enter::Menu { from_above: true })
            )
            .with_priority(6)
        });
        div().relative().child(dots).children(menu)
    }

    /// The details container: a paper panel with the title and ✕, the body, and the footer.
    fn detail_shell(&self, ws: WsPage, view: DetailView, l: &Layout, t: &Waffle) -> Div {
        let compact = l.compact();
        let placement = Self::placement(l);
        let close = self.workspace.act(move |screen, _, _| screen.workspace.close(ws, placement));
        let head = (!compact).then(|| {
            let title = if view.mono {
                div().font_family(face::MONO).text_size(px(17.0)).font_weight(FontWeight::MEDIUM)
            } else {
                div().text_size(px(18.0)).font_weight(FontWeight::SEMIBOLD)
            };
            div()
                .flex()
                .items_start()
                .gap(px(10.0))
                .child(title.flex_1().min_w_0().line_height(px(24.0)).child(view.title.clone()))
                .child(
                    div()
                        .id("ws-detail-close")
                        .focus_ring(waffle::focus::Ring::inside(t))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(28.0))
                        .rounded(px(6.0))
                        .text_size(px(16.0))
                        .text_color(t.muted)
                        .cursor_pointer()
                        .hover(|c| c.bg(t.chip))
                        .on_click(close)
                        .child("✕"),
                )
        });
        let body = div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(18.0))
            .when(compact, |b| b.pt(px(4.0)))
            .when(!compact, |b| b.pt(px(18.0)).px(px(20.0)).pb(px(20.0)))
            .children(head)
            .children(view.body);
        let push = view.push_first && !compact;
        let footer = (!view.footer.is_empty()).then(|| {
            div()
                .flex()
                .gap(px(8.0))
                .when(compact, |f| f.flex_col_reverse().pt(px(16.0)))
                .when(!compact, |f| f.justify_end().py(px(14.0)).px(px(20.0)).border_t_w(1.0).border_color(t.rule))
                .children(view.footer.into_iter().enumerate().map(|(i, b)| {
                    let b = if compact { b.w_full().justify_center() } else { b };
                    if push && i == 0 {
                        b.mr_auto()
                    } else {
                        b
                    }
                }))
        });
        if compact {
            let card = div().flex().flex_col().bg(t.paper).border_w(1.0).border_color(t.rule).rounded(px(10.0)).pt(px(14.0)).pb(px(16.0)).px(px(14.0)).child(body);
            return div().flex().flex_col().gap(px(16.0)).child(card).children(footer);
        }
        div().flex().flex_col().w_full().min_w_0().bg(t.paper).border_w(1.0).border_color(t.rule).rounded(px(10.0)).child(body).children(footer)
    }

    /// What `ws`'s side holds now, drawn; `None` when it shows nothing.
    fn detail(&mut self, ws: WsPage, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Option<(Shown, Div)> {
        let shown = self.shown(ws, l, cx)?;
        let view = match (&shown, ws) {
            (Shown::Add, WsPage::Mcp) => Some(self.mcp_add(l, t, window, cx)),
            (Shown::Add, WsPage::Skills) => Some(self.skills_add(l, t, window, cx)),
            (Shown::Add, WsPage::Perms) => Some(self.perms_add(l, t, window, cx)),
            (Shown::SignIn(key), WsPage::Mcp) => self.mcp_sign_in(key, l, t),
            (Shown::Item(key), WsPage::Mcp) => self.mcp_detail(key, l, t),
            (Shown::Item(key), WsPage::Skills) => self.skills_detail(key, l, t),
            (Shown::Item(key), WsPage::Perms) => self.perms_detail(key, l, t),
            (Shown::SignIn(_), _) => None,
        }?;
        Some((shown, self.detail_shell(ws, view, l, t)))
    }

    /// Wide+: the details beside the list, as wide as [`Layout::detail`].
    pub(super) fn workspace_side(&mut self, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let ws = self.ws()?;
        if Self::placement(l) != Placement::Inline || self.search_active(cx) {
            return None;
        }
        let (_, detail) = self.detail(ws, l, t, window, cx)?;
        Some(div().flex_none().w(px(l.detail)).ml(px(SIDE_GAP)).child(detail))
    }

    fn search_active(&self, cx: &App) -> bool {
        !self.query(cx).is_empty()
    }

    /// Over the page: the drawer (medium, wide) or the drilled-in page (compact), the removal
    /// question, and the toast.
    pub(super) fn workspace_overlay(&mut self, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let Some(ws) = self.ws() else { return out };
        if self.search_active(cx) || (l.compact() && !self.drilled) {
            return out;
        }
        match Self::placement(l) {
            Placement::Drawer => {
                if let Some((_, detail)) = self.detail(ws, l, t, window, cx) {
                    let close = self.workspace.act(move |screen, _, _| screen.workspace.close(ws, Placement::Drawer));
                    let width = (l.width - 48.0).min(420.0);
                    out.push(
                        deferred(
                            div()
                                .id("ws-drawer-scrim")
                                .absolute()
                                .inset_0()
                                .flex()
                                .justify_end()
                                .bg(t.scrim)
                                .occlude()
                                .on_click(close)
                                .child(
                                    div()
                                        .id("ws-drawer")
                                        .flex()
                                        .flex_col()
                                        .h_full()
                                        .w(px(width))
                                        .p(px(12.0))
                                        .bg(t.desk)
                                        .overflow_y_scroll()
                                        .on_click(|_, _, cx| cx.stop_propagation())
                                        .child(detail.flex_1()),
                                ),
                        )
                        .with_priority(4)
                        .into_any_element(),
                    );
                }
            }
            Placement::Page => {
                if let Some((shown, detail)) = self.detail(ws, l, t, window, cx) {
                    out.push(self.drill_page(ws, &shown, detail, l, t).into_any_element());
                }
            }
            Placement::Inline => {}
        }
        out.extend(self.removal_dialog(l, t).map(IntoElement::into_any_element));
        out.extend(self.toast_view(t).map(IntoElement::into_any_element));
        out
    }

    /// Compact: the details as a page over the list, "‹ MCP servers" above its title.
    fn drill_page(&self, ws: WsPage, shown: &Shown, detail: Div, l: &Layout, t: &Waffle) -> impl IntoElement {
        let back = self.workspace.act(move |screen, _, _| screen.workspace.close(ws, Placement::Page));
        let (title, mono) = match shown {
            Shown::Item(key) | Shown::SignIn(key) => (SharedString::from(key.to_string()), true),
            Shown::Add => (SharedString::from(add_title(ws.page(), true)), false),
        };
        let heading = if mono { code(title, 20.0).font_weight(FontWeight::MEDIUM).line_height(px(24.0)) } else { serif(title, 28.0, 34.0) };
        deferred(
            div()
                .id("ws-page")
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .bg(t.desk)
                .occlude()
                .overflow_y_scroll()
                .px(px(l.pad))
                .pt(px(l.top()))
                .pb(px(l.bottom()))
                .child(
                    div().flex().items_center().h(px(44.0)).child(
                        div()
                            .id("ws-page-back")
                            .focus_ring(waffle::focus::Ring::inside(t))
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .ml(px(-4.0))
                            .py(px(6.0))
                            .px(px(4.0))
                            .text_size(px(14.0))
                            .cursor_pointer()
                            .on_click(back)
                            .child(div().text_size(px(20.0)).text_color(t.muted).child("‹"))
                            .child(ws.page().title()),
                    ),
                )
                .child(div().pb(px(14.0)).child(heading))
                .child(detail),
        )
        .with_priority(4)
    }

    /// The question before a server or a skill is removed.
    fn removal_dialog(&self, l: &Layout, t: &Waffle) -> Option<impl IntoElement> {
        let removal = self.workspace.confirm.clone()?;
        let (title, body, label) = match &removal {
            Removal::Server(name) => self.mcp_removal(name, t)?,
            Removal::Skill(name) => self.skills_removal(name, t)?,
        };
        let compact = l.compact();
        let full = |b: Stateful<Div>| if compact { b.w_full().justify_center() } else { b };
        let cancel = full(action("ws-remove-cancel", "Cancel", Look::Default, t)).on_click(self.workspace.act(|screen, _, _| screen.workspace.confirm = None));
        let yes = full(action("ws-remove-yes", label, Look::DangerFill, t)).on_click(self.workspace.act(|screen, _, cx| screen.remove_confirmed(cx)));
        let dismiss = self.workspace.this.clone();
        Some(waffle::dialog::lifted(
            waffle::fluid::header_height(l.class, l.short),
            waffle::dialog::dialog_as(
                waffle::dialog::Card::SETTINGS,
                waffle::dialog::Dialog { title: title.into(), body, actions: vec![cancel.into_any_element(), yes.into_any_element()] },
                compact,
                Some(Box::new(move |_, cx: &mut App| {
                    let _ = dismiss.update(cx, |screen, cx| {
                        screen.workspace.confirm = None;
                        cx.notify();
                    });
                })),
                t,
            ),
        ))
    }

    fn remove_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(removal) = self.workspace.confirm.take() else { return };
        let Some(catalog) = self.workspace.catalog.as_ref() else { return };
        let change = match &removal {
            Removal::Server(name) => match catalog.servers.iter().find(|s| s.name == *name) {
                Some(server) => Change::RemoveServer { name: Arc::clone(name), source: server.source },
                None => return,
            },
            Removal::Skill(name) => Change::RemoveSkill(Arc::clone(name)),
        };
        self.apply(
            change,
            move |screen, answer, _| {
                if answer.is_ok() {
                    if let Some(c) = screen.workspace.catalog.as_mut() {
                        match &removal {
                            Removal::Server(name) => c.servers.retain(|s| s.name != *name),
                            Removal::Skill(name) => c.skills.retain(|s| s.name != *name),
                        }
                    }
                }
            },
            cx,
        );
    }

    fn toast_view(&self, t: &Waffle) -> Option<impl IntoElement> {
        let toast = self.workspace.toast.as_ref()?;
        let undo = toast.undo.clone().map(|rule| {
            div()
                .id("ws-toast-undo")
                .focus_ring(waffle::focus::Ring::inside(t))
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .underline()
                .cursor_pointer()
                .on_click(self.workspace.act(move |screen, _, cx| screen.restore_rule(rule.clone(), cx)))
                .child("Undo")
        });
        Some(
            deferred(
                div().absolute().left_0().right_0().bottom(px(20.0)).flex().justify_center().px(px(12.0)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .py(px(10.0))
                        .px(px(14.0))
                        .rounded(px(8.0))
                        .bg(t.ink)
                        .text_color(t.paper)
                        .text_size(px(13.0))
                        .child(div().min_w_0().child(toast.text.clone()))
                        .children(undo),
                ),
            )
            .with_priority(3),
        )
    }

    /// The nav item's right side on a Workspace page: a mark and the count.
    pub(super) fn workspace_meta(&self, page: Page, t: &Waffle) -> Option<AnyElement> {
        let meta = self.workspace.catalog.as_ref()?.nav_meta(page)?;
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .children(meta.mark.map(|m| super::parts::status_glyph(m.glyph(), tone(m.tone(), t))))
                .child(meta.count.to_string())
                .into_any_element(),
        )
    }

    /// The compact index's summary of a Workspace page.
    pub(super) fn workspace_summary(&self, page: Page) -> Option<Summary> {
        self.workspace.catalog.as_ref()?.summary(page)
    }

    /// The empty MCP page.
    fn mcp_empty(&self, l: &Layout, t: &Waffle) -> Div {
        use crate::domain::mcp::{EMPTY_TEXT, EMPTY_TITLE};
        let add = action("ws-empty-add", "+ Add server", Look::Primary, t).on_click(self.workspace.act(|screen, window, cx| screen.open_add(WsPage::Mcp, window, cx)));
        let reload = action("ws-empty-reload", "↻ Reload", Look::Default, t).on_click(self.workspace.act(|screen, _, cx| screen.reload(cx)));
        let body = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.0))
            .pt(px(40.0))
            .pb(px(44.0))
            .max_w(px(460.0))
            .child(glyph(Page::Mcp.glyph(), 32.0, t.ink, t))
            .child(div().text_size(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(EMPTY_TITLE))
            .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(EMPTY_TEXT))
            .child(div().flex().gap(px(8.0)).child(add).child(reload));
        panel(Head::default(), body, l, t)
    }

    /// A small button on a row ("Sign in", "↻ Retry"): h 28, a faint border.
    pub(super) fn row_button(&self, id: String, label: &str, t: &Waffle) -> Stateful<Div> {
        small_button(id, label, Look::Outline, t).px(px(10.0)).bg(t.paper)
    }
}
