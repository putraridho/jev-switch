//! The sessions drawer, session search and the folder picker.
//!
//! [`SessionsPanel`] is the session list with its search field, drawn as the wide+ column,
//! the drawer over the conversation (compact, medium) or the full-height sheet; the Chat
//! screen picks the [`Chrome`] and listens for [`SessionsEvent`]s. [`FolderPickerView`] is
//! the working-folder picker, as the wide popover or the compact sheet; it lists folders
//! through a [`FolderLister`] off the UI thread and tells the screen [`FolderEvent::Use`].
//!
//! Both cache what a frame draws (the rows' text as `SharedString`s, the grouped list) and
//! rebuild it only when the sessions or the query change, so a frame allocates little.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, relative, Anchor, AnyElement, App, BoxShadow, ClickEvent, Context, Div, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, HighlightStyle, MouseButton, PathBuilder, SharedString, Stateful, StyledText, Task, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::tooltip::Tipped as _;
use waffle::button::{button, Look};
use waffle::field::{FieldEvent, TextField};
use waffle::text::{key_hint, serif, tracked};
use waffle::theme::face;
use waffle::{Caps, Mode, Waffle};

use crate::domain::sessions::{
    expand_tilde, hold_order, parse_tag, tilde, Activity, Day, FolderLister, FolderPicker, Group, ListView, Query, RowAction, Session, TagError,
    SessionId, SessionList, Ticket, CLEAR_SEARCH, FolderEffect, FOLDER_TITLE, NO_FOLDERS, NO_MATCH, SEARCH_PLACEHOLDER,
    UP_ONE,
};

/// The line height the design's rows inherit where they set none (the canvas page's 1.5).
const NORMAL_LINE: f32 = 1.5;

/// The tag field's placeholder, and its help line.
const TAG_PLACEHOLDER: &str = "One word";
const TAG_HELP: &str = "Enter to tag · Esc to cancel";

/// The width of the drawer's and the sheet's row menu.
const MENU_W: f32 = 176.0;

/// The skeleton rows while the sessions load: each title's share of the row's width.
const SKELETON: [f32; 6] = [0.8, 0.6, 0.9, 0.5, 0.7, 0.65];

/// The keys the live keymap gives `action` ("Ctrl P", "⌘P"), empty when it has none.
/// A row's mark for what its session is doing: a dot while it works, a diamond while it
/// waits on you, a check when it finished out of sight. Hovering it says so in words.
fn activity_mark(id: SessionId, activity: Activity, t: &Waffle) -> AnyElement {
    let (glyph, color) = match activity {
        Activity::Working => ("●", t.ink),
        Activity::Waiting => ("◆", t.decide),
        Activity::Finished => ("✓", t.added),
    };
    let words = activity.words();
    div()
        .id(SharedString::from(format!("activity-{}", id.0)))
        .flex_none()
        .text_size(px(11.0))
        .text_color(color)
        .child(glyph)
        .tip(words)
        .into_any_element()
}

fn command_hint(cx: &App, action: &str) -> SharedString {
    command::hint(cx, action).unwrap_or_default()
}

/// The search glyph: a 9 px ring and its handle at 45°, 1.5 px strokes, in a 14 px box.
fn search_glyph(color: gpui::Hsla) -> Div {
    let handle = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
            let mut path = PathBuilder::stroke(px(1.5));
            path.move_to(at(9.73, 9.98));
            path.line_to(at(13.27, 13.52));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .inset_0();
    div()
        .relative()
        .flex_none()
        .size(px(14.0))
        .child(div().absolute().top_0().left_0().size(px(9.0)).rounded(px(6.0)).border(px(1.5)).border_color(color))
        .child(handle)
}

/// A click handler that tells the view's listeners `event`.
fn emit<V: EventEmitter<E>, E: Clone + 'static>(event: E, cx: &mut Context<V>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let view = cx.weak_entity();
    move |_, _, cx| {
        // A view that is gone has no one to tell.
        let _ = view.update(cx, |_, cx| cx.emit(event.clone()));
    }
}

/// A raised surface's soft shadow (the drawer, the popover), in the sheet token.
fn raised(t: &Waffle, y: f32, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color: t.sheet, offset: point(px(0.0), px(y)), blur_radius: px(blur), spread_radius: px(0.0), inset: false }]
}

/// The open row's mark: a 2 px ink bar inside its left edge.
fn open_bar(t: &Waffle) -> Vec<BoxShadow> {
    vec![BoxShadow { color: t.ink, offset: point(px(2.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(0.0), inset: true }]
}

/// A text button: h 32, pad 0 12, 13 px medium, no border ("Close").
fn text_button(id: &'static str, label: &str, t: &Waffle) -> Stateful<Div> {
    button(id, label, None, Look::Text, t).px(px(12.0))
}

/// The "×" that closes a drawer: 32 × 32, 18 px, muted.
fn close_x(id: &'static str, t: &Waffle) -> Stateful<Div> {
    let hover = t.hover;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .rounded(px(6.0))
        .text_size(px(18.0))
        .text_color(t.muted)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child("×")
}

// ---------- the session list ----------

/// How the list is framed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chrome {
    /// The wide+ column, `width` px, beside the conversation; `short` windows pad less.
    Column {
        /// Its width.
        width: f32,
        /// The window is 560 px tall or less.
        short: bool,
    },
    /// The drawer over the conversation from the left, `width` px
    /// ([`crate::domain::sessions::drawer_width`]), on a scrim.
    Drawer {
        /// Its width.
        width: f32,
    },
    /// A full-height sheet with its own top bar (Sessions, New, Close).
    Sheet,
}

/// What the list tells the screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SessionsEvent {
    /// A session was chosen; it is open in the list already.
    Open(SessionId),
    /// New session.
    New,
    /// Close the drawer or the sheet (×, the scrim, Escape in an empty field).
    Close,
    /// A row's menu: Pin, Archive and Unarchive are applied to the list already; the screen
    /// stores them and carries out the others.
    Action(SessionId, RowAction),
    /// "Archived · 14" or "Back to sessions" was pressed: the list switched itself.
    ShowArchived,
    /// A tag was typed for a session and is on it in the list already; the screen stores it.
    Tagged(SessionId, Arc<str>),
}

/// A row's words, made once per change of the sessions.
#[derive(Clone, Debug)]
struct RowText {
    title: SharedString,
    who: SharedString,
    folder: SharedString,
}

impl RowText {
    fn of(session: &Session) -> Self {
        let who = format!("{} · ", session.who());
        let folder = format!("{}{}", session.folder, session.origin());
        Self { title: session.display_title().into_owned().into(), who: who.into(), folder: folder.into() }
    }
}

/// Whether the sessions are known yet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Load {
    Loading,
    Ready,
}

/// The session list with its search: the column, the drawer or the sheet.
pub struct SessionsPanel {
    list: SessionList,
    today: Day,
    load: Load,
    chrome: Chrome,
    mode: Option<Mode>,
    field: Entity<TextField>,
    query: Query,
    view: ListView,
    rows: Vec<RowText>,
    menu: Option<SessionId>,
    /// Which row menu the current press closed, so its own ⋯ does not open it again.
    menu_press: waffle::menu::OutsidePress<SessionId>,
    /// Escape closes the open row menu, wherever the keyboard is.
    _menu_keys: gpui::Subscription,
    /// The actions the row menu leaves out (the adapter can't do them).
    unsupported: Vec<RowAction>,
    /// The field a tag is typed in.
    prompt: Entity<TextField>,
    /// The session being tagged, and what is wrong with what was typed.
    tagging: Option<(SessionId, Option<TagError>)>,
    /// A row another screen puts under the heading (Scheduled tasks), drawn as it is.
    entry: Option<gpui::AnyView>,
    /// What each open session is doing, for its row's mark.
    activity: Vec<(SessionId, Activity)>,
    /// The pointer is over the list: rows keep their places until it leaves.
    hovered: bool,
    /// The sessions that arrived while the pointer held the order, to sort once it leaves.
    held: Option<(Vec<Session>, Day)>,
}

impl EventEmitter<SessionsEvent> for SessionsPanel {}

impl Focusable for SessionsPanel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl SessionsPanel {
    /// The list of `sessions` as seen on `today`, framed by `chrome`, in `mode` (else the
    /// window's).
    pub fn new(
        sessions: Vec<Session>,
        today: Day,
        chrome: Chrome,
        mode: Option<Mode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| TextField::new(SEARCH_PLACEHOLDER, mode, cx));
        cx.subscribe_in(&field, window, Self::on_field).detach();
        let prompt = cx.new(|cx| TextField::new(TAG_PLACEHOLDER, mode, cx));
        cx.subscribe_in(&prompt, window, Self::on_prompt).detach();
        let this = cx.weak_entity();
        let menu_keys = cx.intercept_keystrokes(move |event, _, cx| {
            let closed = this.update(cx, |panel, cx| panel.escape_menu(&event.keystroke, cx));
            if closed.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        let mut panel = Self {
            list: SessionList::new(sessions),
            today,
            load: Load::Ready,
            chrome,
            mode,
            field,
            query: Query::default(),
            view: ListView::default(),
            rows: Vec::new(),
            menu: None,
            menu_press: waffle::menu::OutsidePress::default(),
            _menu_keys: menu_keys,
            unsupported: Vec::new(),
            prompt,
            tagging: None,
            entry: None,
            activity: Vec::new(),
            hovered: false,
            held: None,
        };
        panel.rebuild(true);
        panel
    }

    /// Puts `entry` under the heading, above the search (or takes it away).
    pub fn set_entry(&mut self, entry: Option<gpui::AnyView>, cx: &mut Context<Self>) {
        self.entry = entry;
        cx.notify();
    }

    /// The panel while the sessions are still being read: skeleton rows.
    pub fn loading(chrome: Chrome, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut panel = Self::new(Vec::new(), 0, chrome, mode, window, cx);
        panel.load = Load::Loading;
        panel
    }

    /// The sessions arrived or changed (`today` moves at midnight). While the pointer is over
    /// the list, the rows it shows keep their places (a new one comes in at the top), so a
    /// click lands on the row it was aimed at; they take their order when the pointer leaves.
    pub fn set_sessions(&mut self, sessions: Vec<Session>, today: Day, cx: &mut Context<Self>) {
        let sessions = if self.hovered {
            self.held = Some((sessions.clone(), today));
            hold_order(self.list.sessions(), sessions)
        } else {
            sessions
        };
        let (open, archive) = (self.list.open_id(), self.list.archived_shown());
        self.list = SessionList::new(sessions);
        self.list.set_show_archived(archive);
        if let Some(id) = open {
            self.list.open(id);
        }
        self.today = today;
        self.load = Load::Ready;
        self.rebuild(true);
        cx.notify();
    }

    /// What the open sessions are doing now.
    pub fn set_activity(&mut self, activity: Vec<(SessionId, Activity)>, cx: &mut Context<Self>) {
        if self.activity != activity {
            self.activity = activity;
            cx.notify();
        }
    }

    /// The pointer came over the list or left it; leaving lets held rows take their order.
    fn hover_list(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.hovered = hovered;
        if !hovered {
            if let Some((sessions, today)) = self.held.take() {
                self.set_sessions(sessions, today, cx);
            }
        }
    }

    /// Leaves `actions` out of the row menu: the adapter can't carry them out.
    pub fn set_unsupported(&mut self, actions: Vec<RowAction>, cx: &mut Context<Self>) {
        if self.unsupported != actions {
            self.unsupported = actions;
            cx.notify();
        }
    }

    /// Frames the list (the screen's layout changed class).
    pub fn set_chrome(&mut self, chrome: Chrome, cx: &mut Context<Self>) {
        if self.chrome != chrome {
            self.chrome = chrome;
            cx.notify();
        }
    }

    /// Marks `id` as the open session (the screen opened it some other way).
    pub fn open(&mut self, id: SessionId, cx: &mut Context<Self>) -> bool {
        let opened = self.list.open(id);
        if opened {
            cx.notify();
        }
        opened
    }

    /// No saved session is open: a new one has not had its first turn yet.
    pub fn start_new(&mut self, cx: &mut Context<Self>) {
        if self.list.open_id().is_some() {
            self.list.start_new();
            cx.notify();
        }
    }

    /// The list, for the screen to read the open session from.
    pub fn list(&self) -> &SessionList {
        &self.list
    }

    /// Mod P: into the search field.
    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.field.focus_handle(cx), cx);
    }

    /// Types `text` into the search (the design's states, and tests).
    pub fn search(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_text(text, window, cx));
    }

    /// Recomputes the grouped list; `texts` also remakes every row's words.
    fn rebuild(&mut self, texts: bool) {
        if texts {
            self.rows = self.list.sessions().iter().map(RowText::of).collect();
        }
        self.view = self.list.view(&self.query, self.today);
    }

    fn on_field(&mut self, field: &Entity<TextField>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed => {
                let query = Query::new(field.read(cx).text());
                if query != self.query {
                    self.query = query;
                    self.rebuild(false);
                    cx.notify();
                }
            }
            FieldEvent::Submit => {
                // Enter opens the best hit.
                let best = self.view.groups.first().and_then(|(_, rows)| rows.first()).map(|r| self.list.sessions()[r.index].id);
                if let Some(id) = best.filter(|_| self.view.searching) {
                    self.choose(id, cx);
                }
            }
            FieldEvent::Escape => {
                // Escape clears, then closes (drawer, sheet) or lets go (column).
                if !field.read(cx).text().is_empty() {
                    field.update(cx, |f, cx| f.set_text("", window, cx));
                } else if matches!(self.chrome, Chrome::Column { .. }) {
                    window.blur(cx);
                } else {
                    cx.emit(SessionsEvent::Close);
                }
                cx.notify();
            }
        }
    }

    /// Enter tags the session; Esc and an empty Esc give up; typing clears a complaint.
    fn on_prompt(&mut self, field: &Entity<TextField>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, _)) = self.tagging else { return };
        match event {
            FieldEvent::Changed => {
                self.tagging = Some((id, None));
                cx.notify();
            }
            FieldEvent::Submit => match parse_tag(field.read(cx).text()) {
                Ok(tag) => {
                    self.list.tag(id, &tag);
                    self.tagging = None;
                    self.rebuild(true);
                    window.focus(&self.field.focus_handle(cx), cx);
                    cx.emit(SessionsEvent::Tagged(id, Arc::from(tag)));
                    cx.notify();
                }
                Err(error) => {
                    self.tagging = Some((id, Some(error)));
                    cx.notify();
                }
            },
            FieldEvent::Escape => {
                self.tagging = None;
                window.focus(&self.field.focus_handle(cx), cx);
                cx.notify();
            }
        }
    }

    /// Escape with a row menu open closes it. True when the key was taken.
    fn escape_menu(&mut self, keystroke: &gpui::Keystroke, cx: &mut Context<Self>) -> bool {
        if self.menu.is_none() || keystroke.key != "escape" || keystroke.modifiers.modified() {
            return false;
        }
        self.menu = None;
        cx.notify();
        true
    }

    fn choose(&mut self, id: SessionId, cx: &mut Context<Self>) {
        if self.list.open(id) {
            self.menu = None;
            cx.emit(SessionsEvent::Open(id));
            cx.notify();
        }
    }

    fn act(&mut self, id: SessionId, action: RowAction, window: &mut Window, cx: &mut Context<Self>) {
        let changed = match action {
            RowAction::Pin => self.list.toggle_pin(id),
            RowAction::Archive => self.list.archive(id),
            RowAction::Unarchive => self.list.unarchive(id),
            RowAction::Tag => {
                self.tagging = Some((id, None));
                self.prompt.update(cx, |field, cx| field.set_text("", window, cx));
                window.focus(&self.prompt.focus_handle(cx), cx);
                false
            }
            RowAction::Rename | RowAction::Export => false,
        };
        if changed {
            self.rebuild(false);
        }
        self.menu = None;
        cx.emit(SessionsEvent::Action(id, action));
        cx.notify();
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_text("", window, cx));
    }

    fn t(&self, window: &Window) -> Waffle {
        Waffle::for_window(self.mode, window)
    }

    /// The search box: h 32, r 6; a rule border at rest, ink once focused or typed in; the
    /// hint at rest, ✕ once typed in.
    fn search_box(&self, pad_x: f32, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        if let Some((id, error)) = self.tagging {
            return self.tag_box(id, error, pad_x, t, cx);
        }
        let field = self.field.clone();
        let focused = field.focus_handle(cx).is_focused(window);
        let empty = field.read(cx).text().is_empty();
        field.update(cx, |f, _| f.set_mode(Some(t.mode)));
        let end = if empty {
            key_hint(&command_hint(cx, command::catalog::id::GO_TO), Caps::on(t)).into_any_element()
        } else {
            div()
                .id("sessions-search-clear")
                .text_size(px(12.0))
                .text_color(t.muted)
                .cursor_pointer()
                .child("✕")
                .on_click(cx.listener(|panel, _: &ClickEvent, window, cx| panel.clear(window, cx)))
                .into_any_element()
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .h(px(32.0))
            .px(px(pad_x))
            .rounded(px(6.0))
            .border_w(1.0)
            .border_color(if focused || !empty { t.ink } else { t.rule })
            .text_size(px(13.0))
            .line_height(px(18.0))
            .child(search_glyph(if empty { t.faint } else { t.muted }))
            .child(field)
            .child(end)
    }

    /// The box a tag is typed in, in the search box's place: its title over it, what is wrong
    /// under it.
    fn tag_box(&self, id: SessionId, error: Option<TagError>, pad_x: f32, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let field = self.prompt.clone();
        field.update(cx, |f, _| f.set_mode(Some(t.mode)));
        let title = self.list.get(id).map(|s| s.display_title().into_owned()).unwrap_or_default();
        let note = error.map_or(TAG_HELP, TagError::message);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(4.0))
            .child(div().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child(SharedString::from(format!("Tag “{title}”"))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(32.0))
                    .px(px(pad_x))
                    .rounded(px(6.0))
                    .border_w(1.0)
                    .border_color(if error.is_some() { t.alert } else { t.ink })
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .child(div().flex_none().text_color(t.muted).child("#"))
                    .child(field),
            )
            .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(if error.is_some() { t.alert } else { t.faint }).child(note))
    }

    /// A group's heading: 12 px caps, tracked, faint.
    fn heading(group: Group, first: bool, t: &Waffle) -> Div {
        div().pt(px(if first { 4.0 } else { 14.0 })).pb(px(4.0)).px(px(8.0)).child(tracked(group.label(), 12.0, 0.6, t.faint))
    }

    /// One session's row: its title (matches marked), who answered and the folder; the open
    /// one on the chip with an ink bar; ⋯ on hover for its menu.
    fn row(&self, index: usize, marks: &[std::ops::Range<usize>], t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let session = &self.list.sessions()[index];
        let text = &self.rows[index];
        let id = session.id;
        let open = self.list.open_id() == Some(id);
        let menu_open = self.menu == Some(id);
        let group = SharedString::from(format!("session-row-{}", id.0));
        let highlight = HighlightStyle { background_color: Some(t.mark), ..HighlightStyle::default() };
        let title = StyledText::new(text.title.clone()).with_highlights(marks.iter().map(|r| (r.clone(), highlight)));
        let hover = t.hover;
        let more = div()
            .id(SharedString::from(format!("session-more-{}", id.0)))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded(px(4.0))
            .border_w(1.0)
            .border_color(t.rule)
            .bg(t.paper)
            .text_size(px(13.0))
            .text_color(t.ink)
            .cursor_pointer()
            .when(!menu_open, |m| m.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0)))
            .child("⋯")
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |panel, _: &ClickEvent, _, cx| {
                let open = panel.menu == Some(id);
                panel.menu = panel.menu_press.opens(id, open).then_some(id);
                cx.stop_propagation();
                cx.notify();
            }));
        let row = div()
            .id(SharedString::from(format!("session-{}", id.0)))
            .group(group)
            .flex()
            .items_center()
            .gap(px(6.0))
            .py(px(8.0))
            .pl(px(12.0))
            .pr(px(8.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .relative()
            .when(open, |r| r.bg(t.chip).shadow(open_bar(t)))
            .when(!open && menu_open, |r| r.bg(hover))
            .when(!open, |r| r.hover(move |s| s.bg(hover)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .line_height(px(14.0 * NORMAL_LINE))
                            .when(open, |d| d.font_weight(FontWeight::MEDIUM))
                            .text_color(if session.unanswered() { t.muted } else { t.ink })
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .flex()
                            .min_w_0()
                            .text_size(px(12.0))
                            .line_height(px(12.0 * NORMAL_LINE))
                            .text_color(t.muted)
                            .whitespace_nowrap()
                            .child(div().flex_none().child(text.who.clone()))
                            .child(div().min_w_0().truncate().font_family(face::MONO).child(text.folder.clone())),
                    ),
            )
            .children(self.activity.iter().find(|(of, _)| *of == id).map(|(_, activity)| activity_mark(id, *activity, t)))
            .when(session.pinned, |r| r.child(div().flex_none().text_size(px(11.0)).text_color(t.muted).child("◆")))
            // Over the row's right end, so it takes no room from the title while hidden.
            .child(div().absolute().top_0().bottom_0().right(px(8.0)).flex().items_center().child(more))
            .on_click(cx.listener(move |panel, _: &ClickEvent, _, cx| panel.choose(id, cx)));
        let (pinned, archived) = (session.pinned, session.archived);
        div()
            .relative()
            .child(row)
            .when(menu_open, |wrap| wrap.child(self.row_menu(id, pinned, archived, t, cx)))
            .into_any_element()
    }

    /// A row's menu: Pin, Rename…, Tag…, Export as Markdown, Archive, with their keys.
    fn row_menu(&self, id: SessionId, pinned: bool, archived: bool, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let hover = t.chip;
        let rows = RowAction::menu(archived).iter().filter(|action| !self.unsupported.contains(action)).map(|&action| {
            div()
                .id(SharedString::from(format!("session-menu-{action:?}")))
                .flex()
                .items_center()
                .justify_between()
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(4.0))
                .text_size(px(13.0))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(action.label(pinned))
                .on_click(cx.listener(move |panel, _: &ClickEvent, window, cx| panel.act(id, action, window, cx)))
                .into_any_element()
        });
        let card = div()
            .id("session-menu")
            .w(px(MENU_W))
            .flex()
            .flex_col()
            .p(px(4.0))
            .bg(t.paper)
            .border_w(1.0)
            .border_color(t.rule)
            .rounded(px(8.0))
            .shadow(raised(t, 8.0, 24.0))
            .occlude()
            // A press anywhere else closes it (the menu is drawn over the window, so the panel's
            // own bounds do not tell outside from in).
            .on_mouse_down_out(cx.listener(move |panel, _, _, cx| {
                if panel.menu.take().is_some() {
                    panel.menu_press.closed(id);
                    cx.notify();
                }
            }))
            .children(rows);
        // Its top-right corner under the row's, 4 px in, above every row after it.
        div()
            .absolute()
            .top_full()
            .right(px(4.0))
            .child(deferred(anchored().anchor(Anchor::TopRight).snap_to_window_with_margin(px(8.0)).child(waffle::motion::Arrive::arrive(card, "session-menu-enter", waffle::motion::Enter::Menu { from_above: true }))).with_priority(1))
    }

    /// The rows, by group; or the skeleton while loading; or why nothing matched.
    /// The list in its own scrolling box, which takes the room the panel has left, so the
    /// sessions under the fold (and "Show older") can be reached.
    fn body(&self, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        div().id("sessions-body").flex_1().min_h_0().overflow_y_scroll().child(self.items(t, cx))
    }

    fn items(&self, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let list = div().flex().flex_col().gap(px(2.0));
        if self.load == Load::Loading {
            return div().flex().flex_col().gap(px(10.0)).py(px(4.0)).px(px(8.0)).children(SKELETON.iter().map(|w| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(div().h(px(12.0)).w(relative(*w)).rounded(px(4.0)).bg(t.chip))
                    .child(div().h(px(10.0)).w(relative(0.4)).rounded(px(4.0)).bg(t.chip))
            }));
        }
        if self.view.searching && self.view.is_empty() {
            return list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .text_size(px(13.0))
                    .child(NO_MATCH)
                    .child(
                        div()
                            .id("sessions-clear-search")
                            .text_color(t.muted)
                            .underline()
                            .cursor_pointer()
                            .child(CLEAR_SEARCH)
                            .on_click(cx.listener(|panel, _: &ClickEvent, window, cx| panel.clear(window, cx))),
                    ),
            );
        }
        let mut list = list.id("sessions-rows").on_hover(cx.listener(|panel, hovered: &bool, _, cx| panel.hover_list(*hovered, cx)));
        for (i, (group, rows)) in self.view.groups.iter().enumerate() {
            list = list.child(Self::heading(*group, i == 0, t));
            for row in rows {
                list = list.child(self.row(row.index, &row.marks, t, cx));
            }
        }
        let foot = |id: &'static str, text: String, size: f32, h: f32, underline: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .h(px(h))
                .px(px(12.0))
                .text_size(px(size))
                .text_color(t.muted)
                .cursor_pointer()
                .when(underline, |d| d.underline())
                .child(text)
        };
        if let Some(older) = self.view.older_line() {
            list = list.child(foot("sessions-older", older, 13.0, 32.0, true).on_click(cx.listener(|panel, _: &ClickEvent, _, cx| {
                panel.list.show_older();
                panel.rebuild(false);
                cx.notify();
            })));
        }
        if let Some(archived) = self.view.archived_line() {
            list = list.child(
                foot("sessions-archived", archived, 12.0, 28.0, false)
                    .on_click(cx.listener(|panel, _: &ClickEvent, _, cx| {
                        let show = !panel.list.archived_shown();
                        panel.list.set_show_archived(show);
                        panel.rebuild(false);
                        cx.emit(SessionsEvent::ShowArchived);
                        cx.notify();
                    })),
            );
        }
        div().flex().flex_col().child(list)
    }

    /// "3 sessions" over a search's result.
    fn count(&self, pad_x: f32, t: &Waffle) -> Option<Div> {
        self.view.count_line().map(|line| div().px(px(pad_x)).text_size(px(12.0)).text_color(t.faint).child(line))
    }


    fn column(&self, width: f32, short: bool, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let new = button("sessions-new", "New", None, Look::Outline, t)
            .h(px(28.0))
            .px(px(12.0))
            .child(key_hint(&command_hint(cx, command::catalog::id::NEW_SESSION), Caps::on(t)))
            .on_click(emit(SessionsEvent::New, cx));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(width))
            .h_full()
            .gap(px(12.0))
            .py(px(if short { 12.0 } else { 20.0 }))
            .px(px(16.0))
            .border_r_w(1.0)
            .border_color(t.rule)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(8.0))
                    .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child("Sessions"))
                    .child(new),
            )
            .children(self.entry.clone())
            .child(self.search_box(10.0, window, t, cx))
            .children(self.count(4.0, t))
            .child(self.body(t, cx))
    }

    fn drawer(&self, width: f32, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        let new = button("sessions-new", "New session", None, Look::Primary, t)
            .child(key_hint(&command_hint(cx, command::catalog::id::NEW_SESSION), Caps::over(t.ink)))
            .w_full()
            .h(px(36.0))
            .justify_center()
            .font_weight(FontWeight::MEDIUM)
            .on_click(emit(SessionsEvent::New, cx));
        let panel = div()
            .id("sessions-drawer")
            .flex()
            .flex_col()
            .w(px(width))
            .h_full()
            .gap(px(12.0))
            .py(px(14.0))
            .px(px(12.0))
            .bg(t.paper)
            .border_r_w(1.0)
            .border_color(t.rule)
            .shadow(raised(t, 8.0, 32.0))
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(8.0))
                    .child(serif("Sessions", 28.0, 30.0))
                    .child(close_x("sessions-close", t).on_click(emit(SessionsEvent::Close, cx))),
            )
            .children(self.entry.clone())
            .child(self.search_box(10.0, window, t, cx))
            .child(new)
            .children(self.count(8.0, t))
            .child(self.body(t, cx));
        // The drawer slides in from the left over a fading scrim (Motion: drawers on spring-firm).
        div()
            .id("sessions-scrim")
            .absolute()
            .inset_0()
            .flex()
            .on_click(emit(SessionsEvent::Close, cx))
            .child(waffle::dialog::fading_scrim("sessions-drawer", t))
            .child(waffle::motion::Arrive::arrive_over(panel, "sessions-drawer-enter", waffle::motion::Enter::Drawer { from_right: false }, width))
    }

    fn sheet(&self, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let new = button("sessions-new", "New", None, Look::Outline, t).px(px(12.0)).on_click(emit(SessionsEvent::New, cx));
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .bg(t.paper)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(44.0))
                    .pl(px(16.0))
                    .pr(px(8.0))
                    .border_b_w(1.0)
                    .border_color(t.rule)
                    .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child("Sessions"))
                    .child(div().flex_1())
                    .child(new)
                    .child(text_button("sessions-close", "Close", t).on_click(emit(SessionsEvent::Close, cx))),
            )
            .child(div().pt(px(12.0)).pb(px(8.0)).px(px(16.0)).child(self.search_box(10.0, window, t, cx)))
            .children(self.count(16.0, t).map(|c| c.pb(px(4.0))))
            .child(self.body(t, cx).px(px(8.0)))
    }
}

impl Render for SessionsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.t(window);
        let inner = match self.chrome {
            Chrome::Column { width, short } => self.column(width, short, window, &t, cx).into_any_element(),
            Chrome::Drawer { width } => self.drawer(width, window, &t, cx).into_any_element(),
            Chrome::Sheet => self.sheet(window, &t, cx).into_any_element(),
        };
        div()
            .size_full()
            .when(!matches!(self.chrome, Chrome::Column { .. }), |d| d.absolute().inset_0())
            .text_color(t.ink)
            .line_height(relative(NORMAL_LINE))
            .capture_any_mouse_down(cx.listener(|panel, _, _, _| panel.menu_press.began()))
            .child(inner)
    }
}

// ---------- the folder picker ----------

/// How the picker is framed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FolderChrome {
    /// The wide popover, 400 px, its top-right corner `top` px down and `right` px in from
    /// the window's (under the rail's Change).
    Popover {
        /// From the window's top.
        top: f32,
        /// From the window's right edge.
        right: f32,
    },
    /// The compact sheet on a scrim, `top` px from the window's top, rows 40 px.
    Sheet {
        /// From the window's top.
        top: f32,
    },
}

/// What the picker tells the screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FolderEvent {
    /// Use this folder (it listed).
    Use(PathBuf),
    /// Close without changing (Close, the scrim, Escape).
    Close,
}

/// The working-folder picker: the path field, Up one folder, the folders inside.
pub struct FolderPickerView {
    picker: FolderPicker,
    lister: Arc<dyn FolderLister>,
    home: Option<PathBuf>,
    chrome: FolderChrome,
    mode: Option<Mode>,
    field: Entity<TextField>,
    names: Vec<SharedString>,
    /// Keyboard-highlighted row: `0` is "Up one folder", `1..=names.len()` are child folders.
    selected: Option<usize>,
    use_when_listed: bool,
    listing: Option<Task<()>>,
    effect: FolderEffect,
}

impl EventEmitter<FolderEvent> for FolderPickerView {}

impl Focusable for FolderPickerView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl FolderPickerView {
    /// The picker open on `path`, listing it at once through `lister` off the UI thread;
    /// `home` turns into `~` in the field.
    pub fn new(
        path: PathBuf,
        lister: Arc<dyn FolderLister>,
        home: Option<PathBuf>,
        chrome: FolderChrome,
        mode: Option<Mode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| TextField::new("", mode, cx));
        cx.subscribe_in(&field, window, Self::on_field).detach();
        let (picker, ticket) = FolderPicker::new(path);
        let mut view = Self { picker, lister, home, chrome, mode, field, names: Vec::new(), selected: None, use_when_listed: false, listing: None, effect: FolderEffect::default() };
        view.show_path(window, cx);
        view.request(ticket, cx);
        view
    }

    /// Says what choosing a folder does to the conversation, on the button and under the list.
    pub fn set_effect(&mut self, effect: FolderEffect, cx: &mut Context<Self>) {
        if self.effect != effect {
            self.effect = effect;
            cx.notify();
        }
    }

    /// Whether it is the sheet (compact), which covers the window.
    pub fn on_sheet(&self) -> bool {
        matches!(self.chrome, FolderChrome::Sheet { .. })
    }

    /// Frames the picker.
    pub fn set_chrome(&mut self, chrome: FolderChrome, cx: &mut Context<Self>) {
        if self.chrome != chrome {
            self.chrome = chrome;
            cx.notify();
        }
    }

    /// Types `text` into the path field and goes there, as Enter would.
    pub fn type_path(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = None;
        self.field.update(cx, |field, cx| field.set_text(text, window, cx));
        self.go_typed(cx);
    }

    /// The picker's state, for the screen and tests.
    pub fn picker(&self) -> &FolderPicker {
        &self.picker
    }

    /// Lists the folder `ticket` asks for off the UI thread; a newer request drops this one.
    fn request(&mut self, ticket: Ticket, cx: &mut Context<Self>) {
        let lister = self.lister.clone();
        let path = self.picker.path().to_path_buf();
        let listing = cx.background_spawn(async move { lister.list(&path) });
        self.listing = Some(cx.spawn(async move |this, cx| {
            let result = listing.await;
            let _ = this.update(cx, |view, cx| {
                if view.picker.listed(ticket, result) {
                    view.names = view.picker.folders().iter().map(|n| SharedString::from(n.clone())).collect();
                    view.selected = None;
                    if std::mem::take(&mut view.use_when_listed) && view.picker.usable() {
                        cx.emit(FolderEvent::Use(view.picker.path().to_path_buf()));
                    }
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn show_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = tilde(self.picker.path(), self.home.as_deref());
        self.field.update(cx, |field, cx| field.set_text(&text, window, cx));
    }

    fn go_typed(&mut self, cx: &mut Context<Self>) -> bool {
        let typed = expand_tilde(self.field.read(cx).text(), self.home.as_deref());
        if typed == self.picker.path() {
            return false;
        }
        let ticket = self.picker.go(typed);
        self.request(ticket, cx);
        true
    }

    fn move_selection(&mut self, down: bool, cx: &mut Context<Self>) {
        let min = usize::from(!self.picker.can_go_up());
        let max = self.names.len();
        if min > max {
            self.selected = None;
            return;
        }
        let next = match (self.selected, down) {
            (None, true) => min,
            (None, false) => max,
            (Some(i), true) => if i >= max { min } else { i + 1 },
            (Some(i), false) => if i <= min { max } else { i - 1 },
        };
        self.selected = Some(next);
        cx.notify();
    }

    fn on_key(&mut self, event: &gpui::KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "up" => {
                self.move_selection(false, cx);
                cx.stop_propagation();
            }
            "down" => {
                self.move_selection(true, cx);
                cx.stop_propagation();
            }
            "escape" => {
                cx.emit(FolderEvent::Close);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn on_field(&mut self, _: &Entity<TextField>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed => {
                if self.selected.take().is_some() {
                    cx.notify();
                }
            }
            FieldEvent::Submit => {
                if let Some(row) = self.selected.take() {
                    if row == 0 {
                        self.up(window, cx);
                    } else if let Some(name) = self.names.get(row - 1).cloned() {
                        self.enter(name, window, cx);
                    }
                    return;
                }
                if !self.go_typed(cx) && self.picker.usable() {
                    cx.emit(FolderEvent::Use(self.picker.path().to_path_buf()));
                }
            }
            FieldEvent::Escape => cx.emit(FolderEvent::Close),
        }
    }

    fn use_folder(&mut self, cx: &mut Context<Self>) {
        if self.go_typed(cx) || self.picker.loading() {
            self.use_when_listed = true;
        } else if self.picker.usable() {
            cx.emit(FolderEvent::Use(self.picker.path().to_path_buf()));
        }
    }

    fn enter(&mut self, name: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = None;
        let ticket = self.picker.enter(&name);
        self.show_path(window, cx);
        // Keep the keys (Escape, typing a path) with the picker after a click on a row.
        window.focus(&self.field.focus_handle(cx), cx);
        self.request(ticket, cx);
    }

    fn up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ticket) = self.picker.up() {
            self.selected = None;
            self.show_path(window, cx);
            window.focus(&self.field.focus_handle(cx), cx);
            self.request(ticket, cx);
        }
    }

    /// The path field and Use folder.
    fn path_row(&self, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let field = self.field.clone();
        let target = field.clone();
        field.update(cx, |f, _| f.set_mode(Some(t.mode)));
        let _ = window;
        div()
            .flex()
            .gap(px(8.0))
            .child(
                div()
                    .id("folder-path-box")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .border_w(1.0)
                    .border_color(t.ink)
                    .font_family(face::MONO)
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&target.focus_handle(cx), cx))
                    .child(field),
            )
            .child(
                button("folder-use", self.effect.button(), None, Look::Primary, t)
                    .font_weight(FontWeight::MEDIUM)
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.use_folder(cx))),
            )
    }

    /// Up one folder and the folders inside, `row` px each; `ruled` puts a rule between rows.
    fn folders(&self, row: f32, ruled: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let hover = t.hover;
        let up = div()
            .id("folder-up")
            .flex()
            .flex_none()
            .items_center()
            .h(px(row))
            .px(px(8.0))
            .rounded(px(4.0))
            .text_color(if self.picker.can_go_up() { t.muted } else { t.faint })
            .font_family(face::SANS)
            .when(self.selected == Some(0), |s| s.bg(hover))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(UP_ONE)
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| view.up(window, cx)));
        let empty = !self.picker.loading() && self.names.is_empty();
        div()
            .flex()
            .flex_col()
            .font_family(face::MONO)
            .text_size(px(13.0))
            .when(self.picker.loading(), |d| d.opacity(0.6))
            .child(up)
            .children(self.names.iter().enumerate().map(|(i, name)| {
                let enter = name.clone();
                let picked = self.selected == Some(i + 1);
                div()
                    .id(("folder", i))
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(row))
                    .px(px(8.0))
                    .rounded(px(4.0))
                    .when(ruled, |d| d.border_t_w(1.0).border_color(t.rule))
                    .when(picked, |s| s.bg(hover))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(div().min_w_0().truncate().child(name.clone()))
                    .child(div().flex_none().child("/"))
                    .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| view.enter(enter.clone(), window, cx)))
            }))
            .when(empty, |d| d.child(div().flex().items_center().h(px(row)).px(px(8.0)).font_family(face::SANS).text_color(t.muted).child(NO_FOLDERS)))
    }

    fn error(&self, t: &Waffle) -> Option<Div> {
        self.picker.error().map(|e| div().text_size(px(13.0)).text_color(t.alert).child(e.message()))
    }


    fn popover(&self, top: f32, right: f32, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("folder-popover")
            .absolute()
            .top(px(top))
            .right(px(right))
            .w(px(400.0))
            .flex()
            .flex_col()
            .bg(t.paper)
            .border_w(1.0)
            .border_color(t.rule)
            .rounded(px(8.0))
            .shadow(raised(t, 8.0, 24.0))
            .occlude()
            // A click anywhere else closes it, as the scrim does for the sheet.
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(FolderEvent::Close)))
            .child(div().flex().flex_col().gap(px(8.0)).p(px(16.0)).child(self.path_row(window, t, cx)).children(self.error(t)))
            .child(
                div()
                    .id("folder-list")
                    .max_h(px(260.0))
                    .overflow_y_scroll()
                    .px(px(8.0))
                    .pb(px(8.0))
                    .child(self.folders(32.0, false, t, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .py(px(8.0))
                    .pr(px(8.0))
                    .pl(px(16.0))
                    .border_t_w(1.0)
                    .border_color(t.rule)
                    .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child(self.effect.note()))
                    .child(text_button("folder-close", "Close", t).font_weight(FontWeight::MEDIUM).on_click(emit(FolderEvent::Close, cx))),
            )
    }

    fn sheet(&self, top: f32, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        let sheet = div()
            .id("folder-sheet")
            .absolute()
            .top(px(top))
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .flex_col()
            .bg(t.paper)
            .rounded_t(px(8.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().flex_none().self_center().w(px(32.0)).h(px(4.0)).mt(px(8.0)).mb(px(4.0)).rounded(px(2.0)).bg(t.rule))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(4.0))
                    .pr(px(8.0))
                    .pb(px(8.0))
                    .pl(px(16.0))
                    .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(FOLDER_TITLE))
                    .child(text_button("folder-close", "Close", t).font_weight(FontWeight::MEDIUM).on_click(emit(FolderEvent::Close, cx))),
            )
            .child(div().px(px(16.0)).child(self.path_row(window, t, cx)))
            .children(self.error(t).map(|e| e.pt(px(8.0)).px(px(16.0))))
            .child(div().id("folder-list").flex_1().min_h_0().overflow_y_scroll().p(px(8.0)).child(self.folders(40.0, true, t, cx)))
            .child(
                div()
                    .flex_none()
                    .pt(px(12.0))
                    .px(px(16.0))
                    .pb(px(16.0))
                    .border_t_w(1.0)
                    .border_color(t.rule)
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(t.muted)
                    .child(self.effect.note()),
            );
        div().id("folder-scrim").absolute().inset_0().bg(t.scrim).on_click(emit(FolderEvent::Close, cx)).child(sheet)
    }
}

impl Render for FolderPickerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let inner = match self.chrome {
            FolderChrome::Popover { top, right } => self.popover(top, right, window, &t, cx).into_any_element(),
            FolderChrome::Sheet { top } => self.sheet(top, window, &t, cx).into_any_element(),
        };
        div()
            .absolute()
            .inset_0()
            .text_color(t.ink)
            .line_height(relative(NORMAL_LINE))
            .on_key_down(cx.listener(Self::on_key))
            .child(inner)
    }
}

/// A window that shows one of these views alone, in the design's states, for comparing with
/// the frames: `PREVIEW=<state> cargo test -p flashboard-chat sessions::preview -- --ignored`
/// on a display. States: `column`, `column-search`, `column-loading`, `column-many`,
/// `drawer-360`, `drawer-720`, `drawer-many`, `sheet-search`, `folder-sheet`, `folder-popover`.
#[cfg(test)]
mod preview {
    use std::collections::HashMap;
    use std::path::Path;

    use gpui::{size, AnyView, Bounds, WindowBounds, WindowOptions};

    use super::*;
    use crate::domain::sessions::{drawer_width, FolderError};

    const TODAY: Day = 20_000;
    const HOME: &str = "/home/r";

    fn session(id: u64, title: Option<&str>, who: &[&str], folder: &str, ago: Day) -> Session {
        Session {
            id: SessionId(id),
            title: title.map(Arc::from),
            first_message: "can you look at the flaky watch test on macOS".into(),
            providers: who.iter().map(|p| Arc::from(*p)).collect(),
            folder: folder.into(),
            last_active: TODAY - ago,
            pinned: false,
            archived: false,
            from_terminal: false,
            tags: Vec::new(),
        }
    }

    /// ChatFluid's SESSIONS.
    fn fluid() -> Vec<Session> {
        vec![
            session(1, Some("Strict review of PR 2598"), &["Codex"], "jitera-frontend-core", 0),
            session(2, Some("Dark-mode toggle in Settings"), &["Claude"], "jev-switch", 0),
            session(3, Some("Why is Antigravity cold-starting?"), &["Antigravity"], "jev-switch", 0),
            session(4, Some("Router weights for refactors"), &["Codex"], "jev-switch", 1),
            session(5, Some("Fix flaky watch test on macOS"), &["Claude"], "jev-switch", 1),
            session(6, Some("Explain the usage-io crate"), &["DeepSeek"], "usage-io", 3),
            session(7, Some("Release notes for 1.15"), &["Claude"], "jev-switch", 4),
            session(8, Some("Port the gateway to axum 0.9"), &["Codex"], "gateway", 12),
        ]
    }

    /// ChatStates' MANY: pinned, today, yesterday, the week, 188 older, 14 archived.
    fn many() -> Vec<Session> {
        let mut list = vec![
            session(1, Some("Release checklist for every Flashboard build, with the screenshots and the notarisation steps"), &["Claude"], "jev-switch", 1),
            session(2, Some("Router weights for refactors"), &["Codex"], "jev-switch", 2),
            session(3, Some("Strict review of PR 2598"), &["Codex"], "jitera-frontend-core", 0),
            session(4, Some("Dark-mode toggle in Settings"), &["Claude"], "jev-switch", 0),
            session(5, Some("Why is Antigravity cold-starting?"), &["Antigravity"], "jev-switch", 0),
            session(6, None, &[], "jev-switch", 0),
            session(7, Some("Fix flaky watch test on macOS"), &["Claude", "Codex"], "jev-switch", 1),
            session(8, Some("Explain the usage-io crate"), &["DeepSeek"], "usage-io", 1),
            session(9, Some("Gateway: retry budget per provider when the upstream returns 529"), &["Codex"], "gateway", 1),
            session(10, Some("Release notes for 1.15"), &["Claude"], "jev-switch", 3),
            session(11, Some("Port the gateway to axum 0.9"), &["Codex"], "gateway", 4),
            session(12, Some("Terminal: Shift-Enter in foot"), &["Claude"], "jev-switch", 5),
        ];
        list[0].pinned = true;
        list[1].pinned = true;
        list[11].from_terminal = true;
        list.extend((0..188).map(|i| session(100 + i, Some("Older"), &["Claude"], "jev-switch", 40 + i as Day)));
        list.extend((0..14).map(|i| {
            let mut s = session(400 + i, Some("Archived"), &["Claude"], "jev-switch", 2);
            s.archived = true;
            s
        }));
        list
    }

    /// The search frames' sessions.
    fn searchable() -> Vec<Session> {
        vec![
            session(1, Some("Add a dark mode toggle to the settings page"), &["Claude", "Codex"], "dashboard", 0),
            session(2, Some("Fix contrast of the dark mode waffle"), &["Claude"], "dashboard", 0),
            session(3, Some("Router weights for refactors"), &["Codex"], "jev-switch", 0),
            session(4, Some("Theme tokens: dark mode palette review"), &[], "jev-switch", 6),
        ]
    }

    struct Folders(HashMap<&'static str, Vec<&'static str>>);

    impl FolderLister for Folders {
        fn list(&self, path: &Path) -> Result<Vec<String>, FolderError> {
            let key = path.to_str().ok_or(FolderError::Unreadable)?;
            self.0.get(key).map(|names| names.iter().map(|n| (*n).to_owned()).collect()).ok_or(FolderError::NotFound)
        }
    }

    /// The popover's folder lists; the sheet's also has a long name, and no `dashboard` (so
    /// typing it fails under the last good listing, as the frame shows).
    fn folders(sheet: bool) -> Arc<dyn FolderLister> {
        let mut dirs = vec!["e2e", "scripts", "src", "src-tauri", "static", ".git"];
        if sheet {
            dirs.push("a-very-long-folder-name-that-would-overflow-the-row");
            return Arc::new(Folders(HashMap::from([("/home/r/src/jev-switch", dirs)])));
        }
        Arc::new(Folders(HashMap::from([("/home/r/src/jev-switch/dashboard", dirs)])))
    }

    /// Paper, and the view placed as the frame places it.
    struct Stage {
        view: AnyView,
        column: bool,
    }

    impl Render for Stage {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let t = Waffle::new(Mode::Light);
            let _ = window;
            div()
                .size_full()
                .relative()
                .flex()
                .bg(t.paper)
                .font(waffle::root_font())
                .text_color(t.ink)
                .when(self.column, |d| d.child(self.view.clone()))
                .when(!self.column, |d| d.child(div().absolute().inset_0().child(self.view.clone())))
        }
    }

    #[test]
    #[ignore = "opens a window: run by hand on a display"]
    fn preview() {
        let state = std::env::var("PREVIEW").unwrap_or_else(|_| "drawer-360".to_owned());
        gpui_platform::application().run(move |cx: &mut App| {
            if waffle::fonts::load(cx).is_err() {
                cx.quit();
                return;
            }
            waffle::field::bind_keys(cx);
            let (w, h) = match state.as_str() {
                "column" | "column-search" => (248.0, 592.0),
                "column-loading" | "column-many" => (267.0, 852.0),
                "drawer-360" => (360.0, 760.0),
                "drawer-many" => (360.0, 800.0),
                "drawer-720" => (720.0, 800.0),
                "sheet-search" => (360.0, 640.0),
                "folder-sheet" => (360.0, 640.0),
                _ => (400.0, 315.0),
            };
            let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("flashboard-preview".to_owned()),
                ..Default::default()
            };
            cx.open_window(options, move |window, cx| {
                let mode = Some(Mode::Light);
                let panel = |sessions: Vec<Session>, chrome: Chrome, window: &mut Window, cx: &mut App| {
                    cx.new(|cx| SessionsPanel::new(sessions, TODAY, chrome, mode, window, cx))
                };
                let (view, column): (AnyView, bool) = match state.as_str() {
                    "column" | "column-search" => {
                        let p = panel(searchable(), Chrome::Column { width: 248.0, short: false }, window, cx);
                        p.update(cx, |p, cx| {
                            p.open(SessionId(1), cx);
                            if state == "column-search" {
                                p.search("dark mode", window, cx);
                            }
                        });
                        (p.into(), true)
                    }
                    "column-loading" => {
                        let p = cx.new(|cx| SessionsPanel::loading(Chrome::Column { width: 267.0, short: false }, mode, window, cx));
                        (p.into(), true)
                    }
                    "column-many" | "drawer-many" => {
                        let chrome = if state == "column-many" { Chrome::Column { width: 267.0, short: false } } else { Chrome::Drawer { width: drawer_width(360.0, true) } };
                        let p = panel(many(), chrome, window, cx);
                        p.update(cx, |p, cx| {
                            p.open(SessionId(4), cx);
                            p.menu = Some(SessionId(5));
                        });
                        (p.into(), state == "column-many")
                    }
                    "drawer-360" | "drawer-720" => {
                        let width = drawer_width(w, state == "drawer-360");
                        let p = panel(fluid(), Chrome::Drawer { width }, window, cx);
                        p.update(cx, |p, cx| {
                            p.open(SessionId(2), cx);
                        });
                        (p.into(), false)
                    }
                    "sheet-search" => {
                        let p = panel(searchable(), Chrome::Sheet, window, cx);
                        p.update(cx, |p, cx| {
                            p.open(SessionId(1), cx);
                            p.search("dark mode", window, cx);
                        });
                        (p.into(), false)
                    }
                    other => {
                        let chrome = if other == "folder-sheet" { FolderChrome::Sheet { top: 56.0 } } else { FolderChrome::Popover { top: 0.0, right: 0.0 } };
                        let start = if other == "folder-sheet" { "/home/r/src/jev-switch" } else { "/home/r/src/jev-switch/dashboard" };
                        let sheet = other == "folder-sheet";
                        let v = cx.new(|cx| FolderPickerView::new(PathBuf::from(start), folders(sheet), Some(PathBuf::from(HOME)), chrome, mode, window, cx));
                        if sheet {
                            v.update(cx, |_, cx| {
                                cx.spawn_in(window, async move |this, cx| {
                                    cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
                                    let _ = this.update_in(cx, |v, window, cx| v.type_path("~/src/jev-switch/dashboard", window, cx));
                                })
                                .detach();
                            });
                        }
                        (v.into(), false)
                    }
                };
                cx.new(|_| Stage { view, column })
            })
            .detach();
        });
    }
}
