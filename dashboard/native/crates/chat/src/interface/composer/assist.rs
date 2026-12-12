//! What the composer adds beyond typing and sending: the slash and @ menus above the box, the
//! context meter in its toolbar, the context card, and compacting. The state lives in
//! [`Assisting`]; `composer.rs` calls the hooks below (after an edit, on a key, on render, on
//! send) and draws what they return. The words are `domain::mentions` and `domain::context`;
//! the lists come from the `Composing` ports.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{deferred, div, prelude::*, AnyElement, Context, Entity, Focusable, Keystroke, SharedString, Subscription, Window};
use waffle::field::{FieldEvent, TextField};
use waffle::Waffle;

use super::Composer;
use super::ComposerEvent;
use crate::application::composing::{Composing, Opening};
use crate::application::ports::WorkingFolder;
use crate::domain::attachment::Outgoing;
use crate::domain::context::{CompactError, Meter};
use crate::domain::mentions::{self, Check, Help, Inserted, Item, Mentions, NoMatch, Reference, Run, Slash};
use crate::domain::transcript::Text;
use crate::interface::context::{self as view, CardView, OnPress};
use crate::interface::mentions::{self as menus, caps_of, OnPick};

/// The menu above the box, if one is open.
pub(super) enum Panel {
    /// Nothing is open.
    Closed,
    /// "/…": commands and skills.
    Slash(Slash),
    /// "/rewnd": nothing matches.
    NoMatch(NoMatch),
    /// "@…": files, folders, sessions and agents; `at..end` is what the insert replaces.
    Mention {
        menu: Mentions,
        at: usize,
        end: usize,
    },
}

/// The folder's files, walked once off the UI thread.
enum Walk {
    /// Not asked for yet.
    Unread,
    /// Being walked.
    Walking(PathBuf),
    /// Walked.
    Ready { root: PathBuf, files: Arc<[Reference]> },
}

/// Everything the composer's menus, meter and card keep.
pub(super) struct Assisting {
    ports: Option<Composing>,
    folder: Option<Rc<dyn WorkingFolder>>,
    pub(super) panel: Panel,
    /// The draft Esc closed the menu for: it opens again once the text changes.
    dismissed: Option<String>,
    /// The draft starts with a slash word nothing answers to: it is never sent.
    pub(super) unknown: bool,
    files: Walk,
    changed: Vec<Text>,
    inserted: Vec<Inserted>,
    card: bool,
    /// What /help shows above the box, until Esc or the next thing typed.
    help: Option<Help>,
    compacting: bool,
    failure: Option<String>,
    /// A command that needs an idle session, waiting for the running turn to end.
    pending: Option<Run>,
    keep: Option<Entity<TextField>>,
    _keep_events: Option<Subscription>,
}

impl Default for Assisting {
    fn default() -> Self {
        Self {
            ports: None,
            folder: None,
            panel: Panel::Closed,
            dismissed: None,
            unknown: false,
            files: Walk::Unread,
            changed: Vec::new(),
            inserted: Vec::new(),
            card: false,
            help: None,
            compacting: false,
            failure: None,
            pending: None,
            keep: None,
            _keep_events: None,
        }
    }
}

impl Composer {
    /// Gives the composer the lists its menus and its meter read; `folder` says where the
    /// session works (what an @ walks).
    pub fn set_composing(&mut self, composing: Composing, folder: Rc<dyn WorkingFolder>, window: &mut Window, cx: &mut Context<Self>) {
        let mode = self.theme;
        let keep = cx.new(|cx| TextField::new(crate::domain::context::KEEP_PLACEHOLDER, mode, cx));
        let events = cx.subscribe_in(&keep, window, |composer: &mut Self, _, event, _, cx| match event {
            FieldEvent::Submit => composer.compact_now(cx),
            FieldEvent::Escape => composer.close_card(cx),
            FieldEvent::Changed => {}
        });
        self.assist.keep = Some(keep);
        self.assist._keep_events = Some(events);
        self.set_speech(Rc::clone(&composing.speech));
        self.assist.ports = Some(composing);
        self.assist.folder = Some(folder);
        self.refresh(cx);
    }

    /// The files this session has changed, which an @ lists first.
    pub fn set_changed(&mut self, paths: Vec<Text>, cx: &mut Context<Self>) {
        if self.assist.changed != paths {
            self.assist.changed = paths;
            if let Walk::Ready { root, files } = &self.assist.files {
                let marked = mark_changed(files, &self.assist.changed);
                self.assist.files = Walk::Ready { root: root.clone(), files: marked };
            }
        }
        cx.notify();
    }

    /// The working folder path, when composing ports have been wired.
    pub(super) fn folder_path(&self) -> Option<PathBuf> {
        self.assist.folder.as_ref().map(|folder| folder.path())
    }

    /// Whether the context card is open.
    pub fn card_open(&self) -> bool {
        self.assist.card
    }

    /// Opens the context card, or closes it.
    pub fn toggle_card(&mut self, cx: &mut Context<Self>) {
        self.pressing_trigger = false;
        self.assist.card = !self.assist.card && self.assist.ports.as_ref().is_some_and(|p| p.context.reading().is_some());
        if self.assist.card {
            self.menu = None;
        }
        self.assist.failure = None;
        cx.notify();
    }

    pub(super) fn close_card(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.assist.card) {
            cx.notify();
        }
    }

    /// Puts the composer in a state the design's frames open it in.
    pub fn open(&mut self, opening: Opening, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.area.focus_handle(cx);
        match opening {
            Opening::Nothing | Opening::SideChat => return,
            Opening::Dictating | Opening::DictationOffer => self.toggle_dictation(window, cx),
            Opening::Slash => self.set_draft("/re", window, cx),
            Opening::SlashHint => self.set_draft("/review ", window, cx),
            Opening::SlashNoMatch => self.set_draft("/rewnd", window, cx),
            Opening::SlashRunning => self.set_draft("/compact", window, cx),
            Opening::Mention => {
                let file = Reference::file("components/SettingsRow.svelte", Some(900), false);
                self.assist.inserted.push(Inserted { token: file.token(), reference: file });
                self.set_draft("Use the row style from @SettingsRow.svelte for the empty state in @set", window, cx);
            }
            Opening::MentionTooBig => self.set_draft("@backend", window, cx),
            Opening::Card => self.toggle_card(cx),
            Opening::Compacting => self.assist.compacting = true,
            Opening::CompactFailed => {
                self.toggle_card(cx);
                self.assist.failure = Some(CompactError::NoSummary("Claude".into()).words());
            }
        }
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The meter, the menus and the card follow the ports now.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.edited(cx);
    }

    /// The draft changed: which menu it opens, which tokens are still in it, whether its slash
    /// word names anything, and the argument hint after the caret.
    pub(super) fn edited(&mut self, cx: &mut Context<Self>) {
        let Some(ports) = self.assist.ports.clone() else { return };
        let text = self.area.read(cx).text().to_owned();
        if !text.is_empty() {
            self.assist.help = None;
        }
        self.assist.inserted.retain(|i| text.contains(&i.token));
        let (marks, caret) = (mentions::token_spans(&self.assist.inserted, &text), self.area.read(cx).caret());
        let items: Arc<[Item]> = ports.commands.items();
        self.assist.unknown = mentions::blocks_send(&text, &items);
        let ghost = self.dictation_ghost().or_else(|| mentions::argument_hint(&text, &items).map(|h| SharedString::from(h.to_owned())));
        self.area.update(cx, |area, cx| {
            area.set_marks(marks, cx);
            area.set_ghost(ghost, cx);
        });
        if self.assist.dismissed.as_deref() == Some(text.as_str()) {
            return;
        }
        self.assist.dismissed = None;
        let selected = match &self.assist.panel {
            Panel::Slash(menu) => menu.selected,
            Panel::Mention { menu, .. } => menu.selected,
            _ => 0,
        };
        self.assist.panel = if let Some(query) = mentions::slash_query(&text) {
            let menu = Slash::of(&items, query, selected);
            match NoMatch::of(&text, &items) {
                Some(miss) if menu.rows.is_empty() => Panel::NoMatch(miss),
                _ => Panel::Slash(menu),
            }
        } else if let Some(typing) = mentions::mention_query(&text, caret) {
            self.ensure_walk(cx);
            let used = ports.context.reading().and_then(|r| r.used);
            let room = mentions::room_left(ports.context.smallest_window(), used);
            let sessions = ports.references.references();
            let files: &[Reference] = match &self.assist.files {
                Walk::Ready { files, .. } => files,
                _ => &[],
            };
            Panel::Mention { menu: Mentions::of(files.iter().chain(sessions.iter()), typing.query, room, selected), at: typing.at, end: caret }
        } else {
            Panel::Closed
        };
        cx.notify();
    }

    /// Starts walking the working folder the first time an @ asks (and again for another folder).
    fn ensure_walk(&mut self, cx: &mut Context<Self>) {
        let (Some(ports), Some(folder)) = (self.assist.ports.clone(), self.assist.folder.clone()) else { return };
        let root = folder.path();
        match &self.assist.files {
            Walk::Ready { root: have, .. } | Walk::Walking(have) if *have == root => return,
            _ => {}
        }
        self.assist.files = Walk::Walking(root.clone());
        let files = Arc::clone(&ports.files);
        let walk_root = root.clone();
        let walked = cx.background_spawn(async move { files.walk(walk_root) });
        cx.spawn(async move |this, cx| {
            let found = walked.await;
            let _ = this.update(cx, |composer, cx| {
                if matches!(&composer.assist.files, Walk::Walking(r) if *r == root) {
                    let files = mark_changed(&found, &composer.assist.changed);
                    composer.assist.files = Walk::Ready { root, files };
                    composer.edited(cx);
                }
            });
        })
        .detach();
    }

    /// A key while the box has focus: the menu's, the card's, or Backspace over a token.
    /// True when it was taken.
    pub(super) fn assist_key(&mut self, ks: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use command::catalog::id;
        if self.assist.ports.is_none() {
            return false;
        }
        let pressed = |action: &str| crate::interface::keys::pressed(cx, action, ks);
        if self.assist.help.is_some() && pressed(id::MENU_DISMISS) {
            self.assist.help = None;
            cx.notify();
            return true;
        }
        if self.assist.card {
            if pressed(id::CHAT_COMPACT) {
                self.compact_now(cx);
                return true;
            }
            if pressed(id::MENU_DISMISS) {
                self.close_card(cx);
                return true;
            }
        }
        if ks.key == "backspace" && !ks.modifiers.modified() && !self.area.read(cx).has_selection() {
            let (text, caret) = (self.area.read(cx).text().to_owned(), self.area.read(cx).caret());
            if let Some(range) = mentions::token_before(&self.assist.inserted, &text, caret) {
                self.area.update(cx, |area, cx| area.replace_range(range, "", window, cx));
                return true;
            }
        }
        let (next, previous, choose, dismiss, complete, folder) = (
            pressed(id::MENU_NEXT),
            pressed(id::MENU_PREVIOUS),
            pressed(id::MENU_CHOOSE),
            pressed(id::MENU_DISMISS),
            pressed(id::CHAT_COMPLETE),
            pressed(id::CHAT_INSERT_FOLDER),
        );
        let step = if next { 1 } else if previous { -1 } else { 0 };
        let taken = match &mut self.assist.panel {
            Panel::Closed => return false,
            Panel::Slash(menu) if step != 0 => {
                menu.selected = menu.moved(step);
                true
            }
            Panel::Mention { menu, .. } if step != 0 => {
                menu.selected = menu.moved(step);
                true
            }
            _ if dismiss => {
                self.assist.dismissed = Some(self.area.read(cx).text().to_owned());
                self.assist.panel = Panel::Closed;
                true
            }
            Panel::Slash(_) if complete => return self.complete_slash(window, cx),
            Panel::Slash(_) if choose => return self.run_selected(window, cx),
            Panel::NoMatch(miss) if complete => {
                if let Some(name) = miss.suggestion.clone() {
                    self.set_draft(&format!("{name} "), window, cx);
                }
                true
            }
            Panel::Mention { .. } if complete || choose => return self.insert_selected(false, window, cx),
            Panel::Mention { .. } if folder => return self.insert_selected(true, window, cx),
            _ => false,
        };
        if taken {
            cx.notify();
        }
        taken
    }

    /// Tab on a command or skill: its name and a space.
    fn complete_slash(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Panel::Slash(menu) = &self.assist.panel else { return false };
        if let Some(item) = menu.chosen().filter(|i| i.unavailable.is_none()) {
            let text = mentions::complete(item);
            self.set_draft(&text, window, cx);
        }
        true
    }

    /// Enter on a command or skill: runs it with no argument.
    fn run_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Panel::Slash(menu) = &self.assist.panel else { return false };
        let Some(item) = menu.chosen() else { return true };
        if item.unavailable.is_some() {
            return true;
        }
        let name = item.name.to_string();
        if self.area.read(cx).text() != name {
            self.set_draft(&name, window, cx);
        }
        self.send(window, cx);
        true
    }

    /// Tab or Enter on a mention: its token in the text, in place of what was typed.
    fn insert_selected(&mut self, whole_folder: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Panel::Mention { menu, at, end } = &self.assist.panel else { return false };
        let Some(row) = menu.chosen() else { return true };
        if row.too_big {
            return true;
        }
        let reference = if whole_folder { row.reference.folder_of().unwrap_or_else(|| row.reference.clone()) } else { row.reference.clone() };
        let (at, end, token) = (*at, *end, reference.token());
        let text = format!("{token} ");
        self.assist.inserted.push(Inserted { token, reference });
        self.area.update(cx, |area, cx| area.replace_range(at..end, &text, window, cx));
        true
    }

    /// A row of a menu was pressed.
    fn pick(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.assist.panel {
            Panel::Slash(menu) => menu.selected = index.min(menu.rows.len().saturating_sub(1)),
            Panel::Mention { menu, .. } => menu.selected = index.min(menu.rows.len().saturating_sub(1)),
            _ => return,
        }
        if matches!(self.assist.panel, Panel::Slash(_)) {
            self.complete_slash(window, cx);
        } else {
            self.insert_selected(false, window, cx);
        }
        window.focus(&self.area.focus_handle(cx), cx);
    }

    /// Enter sent `text`: when it is a command the app runs, run it (a command that needs an
    /// idle session waits for the turn to end) and send nothing. True when it was run.
    pub(super) fn ran(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(ports) = self.assist.ports.clone() else { return false };
        let items = ports.commands.items();
        let Check::Known(item) = mentions::check(text.trim_start(), &items) else { return false };
        let Some(run) = Run::of(&item.name) else { return false };
        let focus = text.trim_start().strip_prefix(&*item.name).unwrap_or("").trim().to_owned();
        if run.needs_idle() && self.model.activity.busy() {
            self.assist.pending = Some(run);
        } else {
            self.run(run, &focus, cx);
        }
        true
    }

    fn run(&mut self, run: Run, focus: &str, cx: &mut Context<Self>) {
        match run {
            Run::Compact => self.compact(focus.to_owned(), cx),
            Run::Context => self.toggle_card(cx),
            Run::Model | Run::NewSession | Run::Clear => cx.emit(ComposerEvent::Run(run)),
            Run::Help => {
                self.assist.help = self.assist.ports.as_ref().map(|ports| Help::of(&ports.commands.items()));
                cx.notify();
            }
            Run::SideChat => cx.emit(ComposerEvent::SideChat(focus.to_owned())),
        }
    }

    /// A turn ended: a command that waited for it runs now.
    pub(super) fn turn_ended(&mut self, cx: &mut Context<Self>) {
        if let Some(run) = self.assist.pending.take() {
            self.run(run, "", cx);
        }
    }

    /// What goes with the message besides the tray: each inserted file and folder still in
    /// `text`, as a reference to its path. Forgets the tokens: they were sent.
    pub(super) fn mention_attachments(&mut self, text: &str) -> Vec<Outgoing> {
        let sent = mentions::outgoing(&self.assist.inserted, text);
        self.assist.inserted.clear();
        sent
    }

    /// Compact, with what the card's field says to keep.
    fn compact_now(&mut self, cx: &mut Context<Self>) {
        let focus = self.assist.keep.as_ref().map(|k| k.read(cx).text().trim().to_owned()).unwrap_or_default();
        self.compact(focus, cx);
    }

    fn compact(&mut self, focus: String, cx: &mut Context<Self>) {
        let Some(ports) = self.assist.ports.clone() else { return };
        if self.assist.compacting {
            return;
        }
        self.assist.compacting = true;
        self.assist.failure = None;
        let answer = ports.compaction.compact(&focus);
        cx.spawn(async move |this, cx| {
            let result = answer.await;
            let _ = this.update(cx, |composer, cx| {
                composer.assist.compacting = false;
                match result {
                    Ok(_) => composer.assist.card = false,
                    Err(error) => composer.assist.failure = Some(error.words()),
                }
                cx.emit(ComposerEvent::Compacted);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// What the meter says now, `None` where this session shows none.
    fn meter(&self) -> Option<Meter> {
        let reading = self.assist.ports.as_ref()?.context.reading()?;
        Some(Meter::of(reading, self.assist.compacting))
    }

    /// The empty box's words: the menus take the drop hint's place when they are on.
    pub(super) fn placeholder_text(&self) -> String {
        let (activity, toolbar) = (self.model.activity, self.model.toolbar);
        if self.assist.ports.is_some() && self.meter().is_some() {
            crate::domain::composer::placeholder_menus(activity, toolbar).into_owned()
        } else {
            crate::domain::composer::placeholder(activity, toolbar).into_owned()
        }
    }

    /// The meter for the toolbar (in the mode help's place), when there is one.
    pub(super) fn meter_view(&self, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        let meter = self.meter()?;
        Some(
            view::meter(&meter, self.assist.card, t)
                .capture_any_mouse_down(cx.listener(|c, _, _, _| {
                    if c.menu.is_some() || c.assist.card {
                        c.pressing_trigger = true;
                    }
                }))
                .on_click(cx.listener(|c, _, _, cx| {
                    c.pressing_trigger = false;
                    c.toggle_card(cx);
                }))
                .into_any_element(),
        )
    }

    /// Whether the meter takes the mode help's place.
    pub(super) fn has_meter(&self) -> bool {
        self.meter().is_some()
    }

    /// The menu or the card, floating above the box.
    pub(super) fn assist_layers(&mut self, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let platform = command::keymap(cx).platform();
        let this = cx.entity().downgrade();
        let on_pick: OnPick = Rc::new(move |index, window, cx| {
            let _ = this.update(cx, |composer, cx| composer.pick(index, window, cx));
        });
        let above = |panel: gpui::Div, right_only: bool| {
            let slot = div().absolute().bottom_full().mb(waffle::px(9.0)).when(right_only, |d| d.right(waffle::px(-1.0))).when(!right_only, |d| d.left(waffle::px(-1.0)).right(waffle::px(-1.0)));
            deferred(slot.child(waffle::motion::Arrive::arrive(panel, "assist-panel-enter", waffle::motion::Enter::Menu { from_above: false }))).with_priority(1).into_any_element()
        };
        let mut layers = Vec::new();
        match &self.assist.panel {
            Panel::Closed => {}
            Panel::Slash(menu) => layers.push(above(menus::slash_menu(menu, platform, &on_pick, t), false)),
            Panel::NoMatch(miss) => layers.push(above(menus::no_match(miss, t), false)),
            Panel::Mention { menu, .. } => {
                let provider = self.assist.ports.as_ref().and_then(|p| p.context.card()).map(|c| c.provider.to_string()).filter(|p| !p.is_empty()).unwrap_or_else(|| "the agent".to_owned());
                layers.push(above(menus::mention_menu(menu, &provider, platform, &on_pick, t), false));
            }
        }
        if let Some(help) = &self.assist.help {
            layers.push(above(menus::help_panel(help, cx, t), false));
        }
        if let (true, Some(ports), Some(keep)) = (self.assist.card, self.assist.ports.clone(), self.assist.keep.clone()) {
            if let Some(card) = ports.context.card() {
                let this = cx.entity().downgrade();
                let press = |act: fn(&mut Composer, &mut Context<Composer>)| -> OnPress {
                    let this = this.clone();
                    Rc::new(move |_, cx| {
                        let _ = this.update(cx, act);
                    })
                };
                let compaction = Rc::clone(&ports.compaction);
                let on = card.auto == Some(true);
                let auto: OnPress = {
                    let this = this.clone();
                    Rc::new(move |_, cx| {
                        compaction.set_auto(!on);
                        let _ = this.update(cx, |_, cx| cx.notify());
                    })
                };
                let chord = caps_of("secondary-enter", platform).join(" ");
                let card_view = CardView {
                    keep: keep.into_any_element(),
                    chord,
                    on_compact: press(Composer::compact_now),
                    on_auto: auto,
                    failure: self.assist.failure.clone(),
                    compacting: self.assist.compacting,
                    on_retry: press(Composer::compact_now),
                };
                // A click anywhere else closes the card, as every popover does.
                let card = view::card(&card, card_view, t).on_mouse_down_out(cx.listener(|c, _, _, cx| {
                    if !std::mem::take(&mut c.pressing_trigger) {
                        c.close_card(cx);
                    }
                }));
                layers.push(above(card, true));
            }
        }
        layers
    }
}

/// `files` with the ones in `changed` marked.
fn mark_changed(files: &[Reference], changed: &[Text]) -> Arc<[Reference]> {
    files.iter().map(|r| if !r.changed && changed.iter().any(|c| **c == *r.label) { Reference { changed: true, ..r.clone() } } else { r.clone() }).collect()
}
