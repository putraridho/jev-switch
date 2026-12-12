//! The composer: the message box (a Waffle text area that grows with the draft), its
//! placeholder, attach, the mode, the model chip, Orchestrate, and Send — Stop, or Stop and
//! Queue, while a turn runs. It takes a [`ComposerModel`] and tells the screen what was asked
//! through [`ComposerEvent`]s. The attachments tray is a slot ([`Composer::set_tray`]) the
//! attach view fills; the banners and the queue above the box are the notices' (`notices`).
//!
//! Sizes are the design's (`ChatFluid.tsx` · `Composer`): r 8, a rule border (faint once there
//! is a draft), the text 12 14 4 on 24 px lines and at least 52 tall (24 when short), the
//! toolbar's buttons 32 tall.

mod assist;
mod dictate;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    canvas, div, point, prelude::*, App, ClipboardEntry, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    PathBuilder, PathPromptOptions, SharedString, Stateful, Subscription, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::tooltip::Tipped as _;
use waffle::button::{button, Look};
use waffle::field::area::{Height, TextArea};
use waffle::field::FieldEvent;
use waffle::text::key_hint;
use waffle::{Caps, Mode as Theme, Waffle};

use crate::application::ports::{Draft, Mode};
use super::attach::{attach_menu, drop_target, menu_above, AttachTray, MenuModel, OnChoose, SentModel, TrayEvent};
use crate::domain::attachment::{
    is_long_paste, parse_file_uri_list, Bytes, Incoming, Limits, MenuChoice, Outgoing, Source, Tray,
};
use crate::domain::composer::{self, Action, Activity};
use crate::domain::layout::Toolbar;
use crate::domain::media::Item as MediaItem;
use crate::domain::pick::Pin;
use crate::domain::transcript::Text;
use crate::infrastructure::attachments::{existing_paths, read_linux_file_clipboard, DiskReader, IMAGE_READERS};

/// The text's line height.
const LINE: f32 = 24.0;
/// The most rows the box grows to before it scrolls (three when the window is short).
const MAX_ROWS: usize = 8;
const MAX_ROWS_SHORT: usize = 3;
/// The ▾'s width beside 13 px text.
const TRIANGLE: f32 = 6.5;
/// The toolbar's round buttons and its main buttons.
const BUTTON: f32 = 32.0;

/// What the composer shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ComposerModel {
    /// What the agent is doing.
    pub activity: Activity,
    /// The mode the next turn runs in.
    pub mode: Mode,
    /// What the model chip is pinned to.
    pub pin: Pin,
    /// The turn may split into workers.
    pub orchestrate: bool,
    /// The toolbar for the composer's width (`ChatLayout::toolbar`).
    pub toolbar: Toolbar,
    /// The window is short: a one-row box, tighter padding.
    pub short: bool,
    /// The body text size (`ChatLayout::body`).
    pub body: f32,
    /// The tray holds something to send.
    pub attachments: bool,
    /// A line under the text in stale ("Images narrow Auto to Claude, Codex, Antigravity").
    pub note: Option<SharedString>,
    /// The working folder's name, in the attach menu's "Reference a file in …".
    pub folder: SharedString,
}

impl Default for ComposerModel {
    fn default() -> Self {
        Self {
            activity: Activity::Ready,
            mode: Mode::default(),
            pin: Pin::Auto,
            orchestrate: false,
            toolbar: Toolbar::Full,
            short: false,
            body: 16.0,
            attachments: false,
            note: None,
            folder: SharedString::default(),
        }
    }
}

/// What the composer asks the screen to do.
#[derive(Clone, Debug, PartialEq)]
pub enum ComposerEvent {
    /// Send (or, while a turn runs, queue) this message; the box is already empty. If it fails,
    /// put the text back with [`Composer::set_draft`].
    Send(Draft),
    /// Stop the running turn (Stop, or Esc while a turn runs).
    Stop,
    /// Open the attach menu (+).
    Attach,
    /// The mode changed.
    Mode(Mode),
    /// Open the model picker (the chip).
    PickModel,
    /// Orchestrate turned on or off.
    Orchestrate(bool),
    /// Open the compact toolbar's menu (⋯: Model, Orchestrate).
    More,
    /// ↑ in an empty box: bring the last message back to edit.
    Recall,
    /// The draft changed (to keep it with the session).
    Changed,
    /// A command the app runs itself (`/model`, `/new`) was sent.
    Run(crate::domain::mentions::Run),
    /// Compacting ended, done or failed: the transcript's divider may have changed.
    Compacted,
    /// `/btw` was sent: open the side chat, asking what followed it (empty: just open).
    SideChat(String),
    /// A ready chip in the attachment tray was clicked: open the preview overlay.
    Preview {
        /// The previewable files in the tray, in order.
        items: Vec<MediaItem>,
        /// Which item in `items` was clicked.
        index: usize,
    },
}

/// The composer.
pub struct Composer {
    area: Entity<TextArea>,
    model: ComposerModel,
    tray: Entity<AttachTray>,
    menu: Option<MenuModel>,
    /// A press began on the + or the context meter: the click that follows toggles its
    /// popover, so the press must not also close it as a click outside.
    pressing_trigger: bool,
    incoming: Option<Incoming>,
    incoming_paths: Vec<PathBuf>,
    sent: Option<SentModel>,
    theme: Option<Theme>,
    /// Where the Model chip was last drawn, for the picker that rises from it.
    chip: Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    /// The slash and @ menus, the context meter and card.
    assist: assist::Assisting,
    /// The mic, a take in progress and its cards.
    dictating: dictate::Dictating,
    _area_events: Subscription,
    _keys: Subscription,
    _tray_events: Subscription,
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Focusable for Composer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.area.focus_handle(cx)
    }
}

impl Composer {
    /// A composer showing `model`, in `theme` (else the window's).
    pub fn new(model: ComposerModel, theme: Option<Theme>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = composer::placeholder(model.activity, model.toolbar).into_owned();
        let area = cx.new(|cx| {
            let mut area = TextArea::new(placeholder, theme, cx);
            area.set_height(height(&model), cx);
            area.set_disabled(model.activity == Activity::Starting, cx);
            area
        });
        let events = cx.subscribe_in(&area, window, |composer: &mut Self, _, event, window, cx| match event {
            FieldEvent::Changed => {
                composer.edited(cx);
                cx.emit(ComposerEvent::Changed);
                cx.notify();
            }
            // While a take listens, Enter stops it (keeping the words) and Esc throws it away.
            FieldEvent::Submit if composer.dictating() => composer.toggle_dictation(window, cx),
            FieldEvent::Submit => composer.submit(window, cx),
            FieldEvent::Escape if composer.dictating() => composer.cancel_dictation(window, cx),
            FieldEvent::Escape => {
                if composer.model.activity.busy() {
                    cx.emit(ComposerEvent::Stop);
                }
            }
        });
        let tray = cx.new(|cx| {
            let mut tray = AttachTray::new(Tray::new(Limits::DEFAULT), Arc::new(DiskReader));
            tray.set_compact(model.toolbar.narrow(), cx);
            tray.set_theme(theme, cx);
            tray
        });
        let tray_events = cx.subscribe(&tray, |composer: &mut Self, _, event, cx| match event {
            TrayEvent::Changed => composer.tray_changed(cx),
            TrayEvent::Preview { items, index } => {
                cx.emit(ComposerEvent::Preview { items: items.clone(), index: *index });
            }
        });
        let this = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let taken = this.update(cx, |composer, cx| composer.intercepted(&event.keystroke, window, cx));
            if taken.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        Self {
            area,
            model,
            tray,
            menu: None,
            pressing_trigger: false,
            incoming: None,
            incoming_paths: Vec::new(),
            sent: None,
            theme,
            chip: Rc::default(),
            assist: assist::Assisting::default(),
            dictating: dictate::Dictating::default(),
            _area_events: events,
            _tray_events: tray_events,
            _keys: keys,
        }
    }

    /// Where the Model chip is in the window, once it has been drawn (it is not at the
    /// narrowest toolbar).
    pub fn model_chip(&self) -> Option<gpui::Bounds<gpui::Pixels>> {
        self.chip.get()
    }

    /// The mode the next turn runs in, as the screen chose it elsewhere.
    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.model.mode != mode {
            self.model.mode = mode;
            cx.notify();
        }
    }

    /// What it shows now.
    pub fn model(&self) -> &ComposerModel {
        &self.model
    }

    /// Shows `model`.
    pub fn set_model(&mut self, model: ComposerModel, cx: &mut Context<Self>) {
        if model == self.model {
            return;
        }
        // What the tray decides is not the screen's to set.
        let model = ComposerModel { attachments: self.model.attachments, note: self.model.note.clone(), ..model };
        if model == self.model {
            return;
        }
        let placeholder = composer::placeholder(model.activity, model.toolbar).into_owned();
        let starting = model.activity == Activity::Starting;
        let height = height(&model);
        let compact = model.toolbar.narrow();
        self.tray.update(cx, |tray, cx| tray.set_compact(compact, cx));
        self.area.update(cx, |area, cx| {
            area.set_placeholder(placeholder, cx);
            area.set_height(height, cx);
            area.set_disabled(starting, cx);
        });
        let ended = self.model.activity.busy() && !model.activity.busy();
        self.model = model;
        if ended {
            self.turn_ended(cx);
        }
        cx.notify();
    }

    /// What the tray changed: the box's border, Send, the stale note follow it.
    fn tray_changed(&mut self, cx: &mut Context<Self>) {
        let (attachments, note) = {
            let tray = self.tray.read(cx).tray();
            // Refused files come first: the message still goes, without them.
            (!tray.is_empty(), tray.left_out_line().or_else(|| tray.routing_note(&IMAGE_READERS)).map(SharedString::from))
        };
        self.model.attachments = attachments;
        self.model.note = note;
        let height = height(&self.model);
        self.area.update(cx, |area, cx| area.set_height(height, cx));
        cx.emit(ComposerEvent::Changed);
        cx.notify();
    }

    /// Whether the + menu is open.
    pub fn menu_open(&self) -> bool {
        self.menu.is_some()
    }

    /// Opens the + menu over the box, or closes it.
    pub fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        self.pressing_trigger = false;
        self.menu = match self.menu {
            Some(_) => None,
            None => Some(MenuModel::new(self.model.folder.clone())),
        };
        // One popover at a time: the + menu and the context card share the space above the box.
        if self.menu.is_some() {
            self.close_card(cx);
        }
        cx.notify();
    }

    /// Does what a menu row says: Upload opens the system's file dialog (the files are
    /// read in the background), Reference starts an @ mention, Paste takes the clipboard.
    pub fn choose(&mut self, choice: MenuChoice, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.pressing_trigger = false;
        match choice {
            MenuChoice::Upload => {
                let picked = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: cx.can_select_mixed_files_and_dirs(),
                    multiple: true,
                    prompt: None,
                });
                cx.spawn_in(window, async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = picked.await {
                        let _ = this.update_in(cx, |composer, window, cx| {
                            composer.add_paths(&paths, cx);
                            window.focus(&composer.area.focus_handle(cx), cx);
                        });
                    }
                })
                .detach();
            }
            MenuChoice::Reference => {
                self.area.update(cx, |area, cx| area.insert("@", window, cx));
                window.focus(&self.area.focus_handle(cx), cx);
            }
            MenuChoice::Paste => {
                self.paste_clipboard(cx);
                window.focus(&self.area.focus_handle(cx), cx);
            }
        }
        cx.notify();
    }

    /// Takes the clipboard into the tray (from the + menu): files, images, `file://` URI
    /// lists, or non-whitespace text.
    pub fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        match cx.read_from_clipboard() {
            Some(item) => {
                self.paste_item(&item, false, cx);
            }
            None => self.try_linux_file_clipboard(cx),
        }
    }

    /// Handles Cmd+V / Ctrl+V: attaches clipboard files, images, `file://` URI lists, or
    /// long pasted text blocks into the tray. Returns `true` when the paste was attached
    /// (so the text box should not also insert it), `false` to let normal inline text paste run.
    pub fn paste_from_shortcut(&mut self, cx: &mut Context<Self>) -> bool {
        if self.model.activity == Activity::Starting {
            return false;
        }
        match cx.read_from_clipboard() {
            Some(item) => self.paste_item(&item, true, cx),
            None => {
                self.try_linux_file_clipboard(cx);
                false
            }
        }
    }

    fn paste_item(&mut self, item: &ClipboardItem, long_text_only: bool, cx: &mut Context<Self>) -> bool {
        let paths: Vec<PathBuf> = item
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
                _ => None,
            })
            .flatten()
            .collect();
        if !paths.is_empty() {
            self.add_paths(&paths, cx);
            return true;
        }
        let images: Vec<gpui::Image> = item
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                ClipboardEntry::Image(image) => Some(image.clone()),
                _ => None,
            })
            .collect();
        if !images.is_empty() {
            for image in images {
                self.add_image(image, cx);
            }
            return true;
        }
        let Some(text) = item.entries().iter().find_map(|entry| match entry {
            ClipboardEntry::String(s) => Some(s.text.as_str()),
            _ => None,
        }) else {
            return false;
        };
        if let Some(paths) = parse_file_uri_list(text).and_then(|candidates| existing_paths(&candidates)) {
            self.add_paths(&paths, cx);
            return true;
        }
        if long_text_only {
            if is_long_paste(text) && !self.tray.read(cx).tray().is_full() {
                self.tray.update(cx, |tray, cx| tray.paste(text, cx));
                return true;
            }
            return false;
        }
        if !text.trim().is_empty() {
            self.tray.update(cx, |tray, cx| tray.paste(text, cx));
            return true;
        }
        false
    }

    fn try_linux_file_clipboard(&self, cx: &mut Context<Self>) {
        if !cfg!(target_os = "linux") {
            return;
        }
        cx.spawn(async move |this, cx| {
            let paths = cx.background_spawn(async move { read_linux_file_clipboard() }).await;
            if let Some(paths) = paths {
                let _ = this.update(cx, |composer, cx| composer.add_paths(&paths, cx));
            }
        })
        .detach();
    }

    /// Adds files (picked, dropped or pasted); each is read in the background.
    pub fn add_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.tray.update(cx, |tray, cx| tray.add_paths(paths, cx));
    }

    /// Adds a clipboard image (screenshot or copied picture); staged in the background.
    pub fn add_image(&mut self, image: gpui::Image, cx: &mut Context<Self>) {
        self.tray.update(cx, |tray, cx| tray.add_image(image, cx));
    }

    /// The pending attachment sources currently in the tray, in order.
    pub fn snapshot_attachments(&self, cx: &App) -> Vec<Source> {
        self.tray.read(cx).snapshot()
    }

    /// Restores previously snapshotted attachment sources into the tray.
    pub fn restore_attachments(&mut self, sources: &[Source], cx: &mut Context<Self>) {
        if !sources.is_empty() {
            self.tray.update(cx, |tray, cx| tray.restore(sources, cx));
        }
    }

    /// Clears all pending attachments from the tray without sending.
    pub fn clear_attachments(&mut self, cx: &mut Context<Self>) {
        self.tray.update(cx, |tray, cx| tray.clear(cx));
    }

    /// Files are being dragged over the window: the box turns into the drop target. Cheap
    /// to call on every move; the sizes are added up in the background when the paths change.
    /// Returns whether the drop target state changed.
    pub fn drag_over(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) -> bool {
        if self.incoming.is_some() && self.incoming_paths == paths {
            return false;
        }
        self.incoming_paths = paths.to_vec();
        self.incoming = Some(Incoming { files: paths.len(), size: None });
        let paths = paths.to_vec();
        let expected = paths.clone();
        let total = cx.background_spawn(async move {
            paths.iter().filter_map(|p| std::fs::metadata(p).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum::<u64>()
        });
        cx.spawn(async move |this, cx| {
            let size = total.await;
            let _ = this.update(cx, |composer, cx| {
                if composer.incoming_paths == expected {
                    if let Some(incoming) = composer.incoming.as_mut() {
                        incoming.size = Some(Bytes(size));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
        true
    }

    /// Shows the drop target for `incoming` as is (the design's frame of a drag in progress).
    pub fn show_incoming(&mut self, incoming: Incoming, cx: &mut Context<Self>) {
        self.incoming = Some(incoming);
        self.incoming_paths.clear();
        cx.notify();
    }

    /// The drag ended (dropped, or the files left the window).
    pub fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.incoming_paths.clear();
        if self.incoming.take().is_some() {
            cx.notify();
        }
    }

    /// The files being dragged over, while they are.
    pub fn incoming(&self) -> Option<&Incoming> {
        self.incoming.as_ref()
    }

    /// The attachments the last sent message carried, as the conversation draws them under
    /// the prompt; taken once.
    pub fn take_sent(&mut self) -> Option<SentModel> {
        self.sent.take()
    }

    /// Shows `tray` as the pending attachments (the design's samples).
    pub fn load_tray(&mut self, tray: Tray, cx: &mut Context<Self>) {
        self.tray.update(cx, |view, cx| view.replace(tray, cx));
    }

    /// The tray, for tests.
    pub fn tray(&self) -> &Entity<AttachTray> {
        &self.tray
    }

    /// The keys the box answers before its text area's own bindings (the area binds ↑, ↓,
    /// Enter, Esc, Paste and Ctrl C itself, and a binding is dispatched before any key
    /// listener, so these come from the app's keystroke interceptor). True when the key was taken.
    fn intercepted(&mut self, keystroke: &gpui::Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.menu.is_some() {
            return self.handle_menu_key(keystroke, window, cx);
        }
        if !self.area.focus_handle(cx).is_focused(window) {
            return false;
        }
        if self.assist_key(keystroke, window, cx) {
            return true;
        }
        if is_paste_shortcut(keystroke, cx) {
            return self.paste_from_shortcut(cx);
        }
        if super::keys::pressed(cx, command::catalog::id::CHAT_EDIT_LAST, keystroke) && composer::recalls(self.area.read(cx).is_blank(), self.model.attachments) {
            cx.emit(ComposerEvent::Recall);
        } else if super::keys::pressed(cx, command::catalog::id::CHAT_STOP_TURN, keystroke) && composer::ctrl_c_stops(self.model.activity, self.area.read(cx).has_selection()) {
            cx.emit(ComposerEvent::Stop);
        } else if super::keys::pressed(cx, command::catalog::id::CHAT_CYCLE_MODE, keystroke) {
            self.choose_mode(self.model.mode.next(), cx);
        } else {
            return false;
        }
        true
    }

    /// The + menu's keys while it is open: arrows move, Enter chooses, Esc closes.
    fn handle_menu_key(&mut self, keystroke: &gpui::Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if keystroke.modifiers.modified() {
            return false;
        }
        let Some(menu) = self.menu.as_mut() else { return false };
        match keystroke.key.as_str() {
            "down" => menu.highlight = menu.moved(1),
            "up" => menu.highlight = menu.moved(-1),
            "enter" => {
                let choice = menu.chosen();
                self.choose(choice, window, cx);
                return true;
            }
            "escape" => self.menu = None,
            _ => return false,
        }
        cx.notify();
        true
    }

    /// The draft.
    pub fn draft<'a>(&self, cx: &'a App) -> &'a str {
        self.area.read(cx).text()
    }

    /// Replaces the draft (a message that failed to send comes back; a session's draft).
    pub fn set_draft(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.area.update(cx, |area, cx| area.set_text(text, window, cx));
    }

    /// The light or dark it draws in (`None`: the window's).
    pub fn set_theme(&mut self, theme: Option<Theme>, cx: &mut Context<Self>) {
        self.theme = theme;
        self.area.update(cx, |area, _| area.set_mode(theme));
        cx.notify();
    }

    /// The main button now.
    fn action(&self, cx: &App) -> Action {
        let tray = self.tray.read(cx).tray();
        let message = !self.area.read(cx).is_blank() || tray.has_sendable();
        Action::of(self.model.activity, message, self.assist.unknown || tray.reading())
    }

    /// Sends the draft as Enter does (the alert's Retry).
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.submit(window, cx);
    }

    /// Enter or the main button: sends (or queues) the draft when it can, emptying the box.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.action(cx).enter_sends() {
            return;
        }
        let has_text = !self.area.read(cx).is_blank();
        if !self.tray.read(cx).tray().can_send(has_text) {
            return;
        }
        let text = self.area.update(cx, |area, cx| area.take(window, cx));
        if self.ran(&text, cx) {
            return;
        }
        let has_text = !text.trim().is_empty();
        let sending = self.tray.update(cx, |tray, cx| tray.take_for_send(has_text, cx));
        let tray_attachments = match sending {
            Some(sending) => {
                self.sent = Some(sending.shown);
                sending.attachments
            }
            None => Vec::new(),
        };
        let mentions = self.mention_attachments(&text);
        let folder = self.folder_path();
        let attachments = merge_attachments(tray_attachments, mentions, folder.as_deref(), Limits::DEFAULT.max_count);
        let draft = Draft {
            text: Text::from(text.trim_end()),
            mode: self.model.mode,
            pin: self.model.pin.clone(),
            orchestrate: self.model.orchestrate,
            attachments,
        };
        cx.emit(ComposerEvent::Send(draft));
    }

    fn choose_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if mode != self.model.mode {
            self.model.mode = mode;
            cx.emit(ComposerEvent::Mode(mode));
            cx.notify();
        }
    }

    fn toggle_orchestrate(&mut self, cx: &mut Context<Self>) {
        self.model.orchestrate = !self.model.orchestrate;
        cx.emit(ComposerEvent::Orchestrate(self.model.orchestrate));
        cx.notify();
    }
}

/// How tall the box's text may be: 36 (52 less its padding) or 28 at compact, one row when
/// short; it grows to [`MAX_ROWS`].
/// A mode's hover text, with the key that moves to the next one.
fn mode_tip(mode: Mode, window: &mut Window, cx: &mut App) -> gpui::AnyView {
    let key = command::hint(cx, command::catalog::id::CHAT_CYCLE_MODE).map(|key| format!(" ({key} for the next mode)")).unwrap_or_default();
    waffle::tooltip::text(format!("{}{key}", mode.tip()), window, cx)
}

fn height(model: &ComposerModel) -> Height {
    let (min, max_rows) = match (model.short, model.toolbar) {
        (true, _) => (LINE, MAX_ROWS_SHORT),
        (false, Toolbar::Menu) => (28.0, MAX_ROWS),
        // Under a wide tray the text has two rows to itself (ChatAttach's textarea).
        (false, _) if model.attachments => (52.0, MAX_ROWS),
        (false, _) => (36.0, MAX_ROWS),
    };
    Height { min: px(min), max_rows }
}

/// The ▾ after a choice's value, `width` px across (6.5 beside 13 px text) and 4 px after it,
/// painted: DM Sans has no ▾, and the marks face draws a smaller one than the design's.
fn down(width: f32, color: gpui::Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let mut path = PathBuilder::fill();
            path.move_to(b.origin);
            path.line_to(point(b.right(), b.top()));
            path.line_to(point(b.left() + b.size.width / 2.0, b.bottom()));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .ml(px(width * 0.6))
    .w(px(width))
    .h(px(width * 12.0 / 13.0))
}

/// A round toolbar button: 32 across, a rule ring.
fn round(id: &'static str, t: &Waffle) -> Stateful<Div> {
    round_over(id, t.hover, t)
}

/// A round toolbar button that fills with `hover` under the pointer.
fn round_over(id: &'static str, hover: gpui::Hsla, t: &Waffle) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(BUTTON))
        .rounded(px(BUTTON / 2.0))
        .border_w(1.0)
        .border_color(t.rule)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
}

/// Orchestrate's small switch: 28 × 16, a 1.5 px ring; a 9 px knob, faint at the left when
/// off, paper on an ink track at the right when on.
pub(super) fn small_switch(on: bool, t: &Waffle) -> Div {
    let (track, ring, knob) = if on { (t.ink, t.ink, t.paper) } else { (gpui::transparent_black(), t.faint, t.faint) };
    div()
        .flex()
        .flex_none()
        .items_center()
        .when(on, |s| s.justify_end())
        .w(px(28.0))
        .h(px(16.0))
        .px(px(2.0))
        .rounded(px(8.0))
        .border(px(1.5))
        .border_color(ring)
        .bg(track)
        .child(div().size(px(9.0)).rounded(px(4.5)).bg(knob))
}

impl Composer {
    /// The main button(s).
    fn main_button(&self, action: Action, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let stop = |compact: bool, t: &Waffle, cx: &mut Context<Self>| {
            let on_click = cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::Stop));
            if compact {
                // Just the square where room is tight; its name says Stop (Esc).
                div()
                    .id("composer-stop")
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(BUTTON))
                    .rounded(px(6.0))
                    .border_w(1.0)
                    .border_color(t.faint)
                    .cursor_pointer()
                    .on_click(on_click)
                    .child(div().size(px(10.0)).rounded(px(1.0)).bg(t.ink))
                    .into_any_element()
            } else {
                button("composer-stop", composer::STOP, None, Look::Outline, t)
                    .px(px(12.0))
                    .child(key_hint(composer::ESC, Caps::on(t)))
                    .on_click(on_click)
                    .into_any_element()
            }
        };
        let ink = |id: &'static str, label: &'static str, t: &Waffle, cx: &mut Context<Self>| {
            button(id, label, None, Look::Primary, t)
                .border_0()
                .gap(px(7.0))
                .font_weight(FontWeight::MEDIUM)
                .child(key_hint(composer::ENTER, Caps::over(t.ink)))
                .on_click(cx.listener(|c, _, w, cx| c.submit(w, cx)))
        };
        let row = div().flex().flex_none().items_center();
        match action {
            Action::Send { ready: true } => row.child(ink("composer-send", composer::SEND, t, cx)),
            Action::Send { ready: false } => row.child(
                button("composer-send", composer::SEND, None, Look::Default, t)
                    .border_0()
                    .bg(t.selected)
                    .text_color(t.faint)
                    .text_size(px(14.0))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_default(),
            ),
            Action::Stop => row.child(stop(false, t, cx)),
            Action::Queue => {
                // Stop and Queue side by side don't fit the row at any width with Stop's keycap,
                // so Stop is its square here; the queue's own line above says what Esc does.
                row.gap(px(6.0)).child(stop(true, t, cx)).child(ink("composer-queue", composer::QUEUE, t, cx))
            }
        }
    }

    /// The four modes on a chip track: h 28 segments, r 14; the chosen one on paper.
    fn modes(&self, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let chosen = self.model.mode;
        div().flex().flex_none().p(px(2.0)).rounded(px(16.0)).bg(t.chip).children(Mode::ALL.into_iter().map(|mode| {
            let on = mode == chosen;
            let hover = t.ink;
            div()
                .id(SharedString::new_static(mode.label()))
                .flex()
                .items_center()
                .h(px(28.0))
                .px(px(11.0))
                .rounded(px(14.0))
                .text_size(px(13.0))
                .whitespace_nowrap()
                .cursor_pointer()
                .when(on, |s| s.bg(t.paper).text_color(t.ink).font_weight(FontWeight::MEDIUM))
                .when(!on, |s| s.text_color(t.muted).hover(move |s| s.text_color(hover)))
                .on_click(cx.listener(move |c, _, _, cx| c.choose_mode(mode, cx)))
                .tip_with(move |window, cx| mode_tip(mode, window, cx))
                .child(mode.label())
        }))
    }

    /// The compact mode select: the mode on a chip pill with a ▾.
    fn mode_select(&self, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("composer-mode")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.0))
            .h(px(BUTTON))
            .pl(px(12.0))
            .pr(px(10.0))
            .rounded(px(16.0))
            .bg(t.chip)
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .on_click(cx.listener(|c, _, _, cx| c.choose_mode(c.model.mode.next(), cx)))
            .tip_with({
                let mode = self.model.mode;
                move |window, cx| mode_tip(mode, window, cx)
            })
            .child(self.model.mode.label())
            .child(down(TRIANGLE * 10.0 / 13.0, t.muted))
    }

    /// Model · Auto ▾, then Orchestrate's switch.
    fn model_and_orchestrate(&self, t: &Waffle, cx: &mut Context<Self>) -> [Stateful<Div>; 2] {
        let value = self.model.pin.label();
        let chip = Rc::clone(&self.chip);
        [
            div()
                .id("composer-model")
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.0))
                .text_size(px(13.0))
                .cursor_pointer()
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::PickModel)))
                .child(canvas(move |bounds, _, _| chip.set(Some(bounds)), |_, (), _, _| ()).absolute().size_full())
                .child(div().text_color(t.muted).child(composer::MODEL))
                .child(div().flex().items_center().font_weight(FontWeight::MEDIUM).child(value).child(down(TRIANGLE, t.ink))),
            div()
                .id("composer-orchestrate")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .cursor_pointer()
                .on_click(cx.listener(|c, _, _, cx| c.toggle_orchestrate(cx)))
                .child(small_switch(self.model.orchestrate, t))
                .child(composer::ORCHESTRATE),
        ]
    }

    /// + : attach.
    fn plus(&self, t: &Waffle, cx: &mut Context<Self>) -> Stateful<Div> {
        let open = self.menu.is_some();
        round_over("composer-attach", if open { t.ink } else { t.hover }, t)
            .text_size(px(20.0))
            .line_height(px(20.0))
            .font_weight(FontWeight::LIGHT)
            .text_color(if open { t.paper } else { t.ink })
            .when(open, |b| b.bg(t.ink).border_color(t.ink))
            .capture_any_mouse_down(cx.listener(|c, _, _, _| {
                if c.menu.is_some() || c.card_open() {
                    c.pressing_trigger = true;
                }
            }))
            .on_click(cx.listener(|c, _, _, cx| {
                c.pressing_trigger = false;
                c.toggle_menu(cx);
                cx.emit(ComposerEvent::Attach);
            }))
            .child(if open { "×" } else { "+" })
    }

    /// The toolbar for the composer's width.
    fn toolbar(&self, action: Action, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let short = self.model.short;
        let spacer = || div().flex_1();
        match self.model.toolbar {
            Toolbar::Menu | Toolbar::Modes => div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(8.0))
                .pt(px(if short { 4.0 } else { 6.0 }))
                .pb(px(if short { 6.0 } else { 8.0 }))
                .child(self.plus(t, cx))
                .children(self.mic(true, t, cx))
                .when(self.model.toolbar == Toolbar::Menu, |row| row.child(self.mode_select(t, cx)))
                .when(self.model.toolbar == Toolbar::Modes, |row| row.child(self.modes(t, cx)))
                .child(
                    round("composer-more", t)
                        .text_color(t.muted)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::More)))
                        .child("⋯"),
                )
                .child(spacer())
                .child(self.main_button(action, t, cx)),
            Toolbar::Wrap => {
                let [model, orchestrate] = self.model_and_orchestrate(t, cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .px(px(8.0))
                    .pt(px(if short { 4.0 } else { 8.0 }))
                    .pb(px(if short { 6.0 } else { 8.0 }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(self.plus(t, cx))
                            .children(self.mic(false, t, cx))
                            .when(!self.dictating(), |row| row.child(self.modes(t, cx)))
                            .child(spacer())
                            .child(self.main_button(action, t, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(16.0))
                            .pl(px(4.0))
                            .child(model)
                            .child(orchestrate)
                            .child(spacer())
                            .child(div().text_size(px(12.0)).text_color(t.faint).child(composer::DROP_HINT)),
                    )
            }
            Toolbar::Full | Toolbar::Inline => {
                let [model, orchestrate] = self.model_and_orchestrate(t, cx);
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(8.0))
                    .pt(px(if short { 4.0 } else { 8.0 }))
                    .pb(px(if short { 6.0 } else { 8.0 }))
                    .child(self.plus(t, cx))
                    .children(self.mic(false, t, cx))
                    .when(!self.dictating(), |row| row.child(self.modes(t, cx)))
                    .when(self.model.toolbar == Toolbar::Full && !self.dictating() && !(self.has_meter() && self.model.note.is_none()), |row| {
                        // A stale note takes the mode's help line's place (ChatAttach).
                        let (line, color) = match &self.model.note {
                            Some(note) => (note.clone(), t.stale),
                            None => (SharedString::new_static(self.model.mode.help()), t.muted),
                        };
                        row.child(div().min_w_0().overflow_hidden().text_ellipsis().text_size(px(12.0)).text_color(color).whitespace_nowrap().child(line))
                    })
                    .child(spacer())
                    // Should the row still run short, this group gives way (clipped at its
                    // left), so the main button always stays inside the box.
                    .child(
                        div()
                            .flex()
                            .flex_shrink(1.0)
                            .min_w_0()
                            .overflow_hidden()
                            .justify_end()
                            .items_center()
                            .gap(px(10.0))
                            .children(self.dictation_hint(t))
                            .when(!self.dictating(), |row| row.children(self.meter_view(t, cx)))
                            .child(model)
                            .child(orchestrate),
                    )
                    .child(self.main_button(action, t, cx))
            }
        }
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.theme, window);
        let action = self.action(cx);
        let draft = !self.area.read(cx).text().is_empty() || self.model.attachments;
        let short = self.model.short;
        let wide_tray = self.model.attachments && !self.model.toolbar.narrow();
        let placeholder = self.placeholder_text();
        self.area.update(cx, |area, cx| area.set_placeholder(placeholder, cx));
        let layers = self.assist_layers(&t, cx);
        let area = self.area.clone();
        let focus: Rc<FocusHandle> = Rc::new(area.focus_handle(cx));
        let menu = self.menu.clone().map(|model| {
            let this = cx.entity().downgrade();
            let on_choose: OnChoose = Rc::new(move |choice, window, cx| {
                let _ = this.update(cx, |composer, cx| composer.choose(choice, window, cx));
            });
            // A click anywhere else closes the menu, as every popover does.
            menu_above(attach_menu(&model, on_choose, &t).on_mouse_down_out(cx.listener(|c, _, _, cx| {
                if !std::mem::take(&mut c.pressing_trigger) && c.menu.take().is_some() {
                    cx.notify();
                }
            })))
        });
        let motion = !cx.reduce_motion();
        let incoming = self.incoming.map(|incoming| drop_target(&incoming, motion, &t));
        div()
            .id("composer")
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .border_w(1.0)
            .border_color(if wide_tray || self.dictating() { t.ink } else if draft { t.faint } else { t.rule })
            .rounded(px(8.0))
            .bg(t.paper)
            .text_color(t.ink)
            .when(self.model.activity == Activity::Starting, |c| c.opacity(0.6))
            .when(self.model.attachments, |c| c.child(self.tray.clone()))
            .child(
                div()
                    .id("composer-text")
                    .flex()
                    .px(px(if wide_tray { 16.0 } else { 14.0 }))
                    .pt(px(if wide_tray { 10.0 } else if short { 8.0 } else { 12.0 }))
                    .pb(px(if short { 0.0 } else { 4.0 }))
                    .text_size(px(self.model.body))
                    .line_height(px(LINE))
                    .on_click(move |_, window, cx| window.focus(&focus, cx))
                    .child(area),
            )
            .children(self.model.note.clone().filter(|_| self.model.toolbar != Toolbar::Full).map(|note| div().px(px(14.0)).text_size(px(12.0)).text_color(t.stale).child(note)))
            .child(self.toolbar(action, &t, cx))
            .children(menu)
            .children(self.dictation_layer(&t, cx))
            .children(layers)
            .children(incoming)
    }
}

/// Whether `keystroke` is the platform's paste shortcut (Cmd+V on macOS, Ctrl+V elsewhere).
pub(super) fn is_paste_shortcut(keystroke: &gpui::Keystroke, cx: &App) -> bool {
    keystroke.key.eq_ignore_ascii_case("v")
        && keystroke.modifiers.secondary(cx)
        && !keystroke.modifiers.alt
        && !keystroke.modifiers.shift
        && !keystroke.modifiers.function
}

/// Combines tray attachments with `@`-mention references, deduplicating matching file paths
/// and capping the total at `limit` so the backend never rejects a send.
fn merge_attachments(
    tray: Vec<Outgoing>,
    mentions: Vec<Outgoing>,
    folder: Option<&std::path::Path>,
    limit: usize,
) -> Vec<Outgoing> {
    let mut out = Vec::with_capacity((tray.len() + mentions.len()).min(limit));
    let mut seen_paths: Vec<PathBuf> = Vec::new();
    let resolve = |source: Option<&Source>| -> Option<PathBuf> {
        match source? {
            Source::File(p) => Some(p.to_path_buf()),
            Source::Reference(rel) => Some(match folder {
                Some(root) => root.join(rel.as_ref()),
                None => PathBuf::from(rel.as_ref()),
            }),
            Source::Pasted(_) => None,
        }
    };
    for item in tray.into_iter().chain(mentions) {
        if out.len() >= limit {
            break;
        }
        if let Some(path) = resolve(item.source.as_ref()) {
            if seen_paths.contains(&path) {
                continue;
            }
            seen_paths.push(path);
        }
        out.push(item);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::attachment::{Attachment, AttachmentId, Content, Delivery, State};

    fn dummy(id: u32, name: &str, source: Source) -> Outgoing {
        Outgoing {
            attachment: Attachment {
                id: AttachmentId(id),
                name: Arc::from(name),
                content: Content::Text,
                size: None,
                delivery: Delivery::Read,
                state: State::Ready,
            },
            source: Some(source),
        }
    }

    #[test]
    fn merge_attachments_deduplicates_tray_and_mentions_and_caps_total() {
        let root = std::path::Path::new("/repo");
        let tray = vec![
            dummy(1, "lib.rs", Source::File(Arc::from(std::path::Path::new("/repo/src/lib.rs")))),
            dummy(2, "Pasted text", Source::Pasted(Arc::from("line1\nline2"))),
        ];
        let mentions = vec![
            dummy(3, "src/lib.rs", Source::Reference(Arc::from("src/lib.rs"))),
            dummy(4, "src/main.rs", Source::Reference(Arc::from("src/main.rs"))),
            dummy(5, "src/extra.rs", Source::Reference(Arc::from("src/extra.rs"))),
        ];
        let merged = merge_attachments(tray, mentions, Some(root), 3);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].attachment.name.as_ref(), "lib.rs");
        assert_eq!(merged[1].attachment.name.as_ref(), "Pasted text");
        assert_eq!(merged[2].attachment.name.as_ref(), "src/main.rs");
    }
}
