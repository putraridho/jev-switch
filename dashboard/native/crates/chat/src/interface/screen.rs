//! The Chat screen: composes the conversation, composer, sessions and routing scene.
//!
//! [`ChatScreen`] owns the ports and the derived models; it maps the domain onto each
//! component's own view model (the conversation's, the composer's, the sessions list's, the
//! approval card's, the usage summary's) once per change, and lays them out per
//! `ChatFluid.tsx`: a compact top bar under 520, the sessions column (or icons, or a drawer),
//! the reading column with its head, turns and composer, and the usage rail (or strip, or
//! sheet). The window's header and nav are the shell's.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

mod media;

use flashboard_usage::domain::waffle::{Waffle as Meter, SIDE};
use flashboard_usage::interface::meter::waffle as waffle_meter;
use gpui::{
    div, prelude::*, AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, ListAlignment, ListState,
    SharedString, Window, WindowId,
};
use gpui::FollowMode;
use waffle::zoom::Borders;
use waffle::px;
use jev_usage_core::ipc::ProviderKey;
use waffle::text::serif;
use waffle::{Mode, Waffle};

use changes::application::ports::ChangesPorts;
use changes::interface::publishing::{PublishEvent, Publishing};
use changes::interface::sheet::{OpenChanges, Opening};
use changes::interface::watch::BranchWatch;
use super::outline::{rail_frame, sheet as outline_sheet, OutlineEvent, OutlineView, Presentation};
use crate::domain::context::Compacted;
use crate::domain::outline::Outline;
use super::approval::{approval_card, Answer, ApprovalCard, Request};
use super::attach::{accept_files, drop_veil};
use super::composer::{Composer, ComposerEvent, ComposerModel};
use super::conversation::{self, ConversationModel, Row};
use super::rewinding::Marks;
use super::frames;
use super::constellation;
use super::routing::{self, Look, RoutingModel};
use super::models::{self, ModelEvent, ModelMenu, OpenSetup};
use super::notices::{self, queue_list, QueueAction};
use super::question::{QuestionEvent, QuestionView};
use super::sessions::{Chrome, FolderChrome, FolderEvent, FolderPickerView, SessionsEvent, SessionsPanel};
use super::split::{usage_sections, usage_sheet, ChangedFile, Work, PanelSplit, UsageRow, UsageSummary};
use crate::application::modes::Modes;
use crate::application::ports::{ChatPorts, Decision, Mode as TurnMode, Preview};
use crate::domain::attachment::{Bytes, Incoming, Limits, Source};
use crate::domain::composer::Activity;
use crate::domain::permission::Waiting;
use crate::domain::pick::Pin;
use crate::domain::sessions::FolderEffect;
use crate::domain::follow::Unseen;
use crate::domain::outcomes::{self, queue_title, Banner, NoRoute};
use crate::domain::thoughts::Unfolded;
use crate::domain::question::Question;
use crate::domain::constellation::TurnShape;
use crate::domain::layout::{ChatLayout, PanelSizes, Rail, Sessions, Viewport};
use crate::domain::room::{self, Footprint, ProviderRoom};
use crate::domain::sessions::{drawer_width, RowAction, SessionId};
use crate::domain::transcript::{Outcome, Reply, ReplyState, Transcript};

/// The column width under which steps shorten ("ran 1", no command time, no route reason).
const NARROW_UNDER: f32 = 400.0;

/// The level at which a meter turns critical, as Usage draws it.
const CRITICAL_AT: u8 = 95;

mod repos;
mod rail_slot;
mod worktrees;

pub use rail_slot::RailSlot;

/// What is open over the screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Overlay {
    /// The sessions drawer (compact, medium).
    Sessions,
    /// The session search: a full-height sheet at compact, else the drawer.
    Search,
    /// The usage sheet (compact) or the rail over the conversation (medium).
    Usage,
    /// The turn outline as a sheet under the top bar (medium, compact).
    Turns,
}

/// The conversation model and what it was built for.
struct Built {
    transcript: Arc<Transcript>,
    narrow: bool,
    marks: Marks,
    compacted: Option<(Compacted, bool)>,
    model: Rc<ConversationModel>,
    rows: Rc<[Row]>,
}

/// The parts that live in a window (their text fields subscribe through it): made on the
/// first frame in a window and again in the next window, the draft carried over.
struct Parts {
    window: WindowId,
    composer: Entity<Composer>,
    sessions: Entity<SessionsPanel>,
}

/// Saves unsaved work in a folder before a message is sent from it.
type SaveFirst = Rc<dyn Fn(&mut App)>;

/// The Chat screen.
pub struct ChatScreen {
    ports: ChatPorts,
    transcript: Arc<Transcript>,
    providers: Vec<ProviderRoom>,
    warn_at: u8,
    footprint: Footprint,
    built: Option<Built>,
    list: ListState,
    /// Something arrived while the reader was up the page.
    unseen: Unseen,
    /// The draft of the session just opened, for the box to take on the next frame.
    opened_draft: Option<String>,
    /// The pending attachments of the session just opened, for the tray to take on the next frame.
    opened_attachments: Option<Vec<Source>>,
    /// Pending tray attachments kept per session while you switch away.
    pending_attachments: HashMap<SessionId, Vec<Source>>,
    /// The keyboard goes to the box on the next frame: the app opened, or a session was
    /// started or opened ([`crate::domain::composer::keys_to_box`]).
    keys_to_box: bool,
    /// A session is opening or starting and has not shown yet: what the box held and was given
    /// ([`crate::domain::drafts::Switch`]), and since when.
    switching: Option<(crate::domain::drafts::Switch, std::time::Instant)>,
    /// A message sent while a session was opening, for the session once it shows.
    held_send: Option<crate::application::ports::Draft>,
    /// Escape closes the Branch block's ⋯ menu, wherever the keyboard is (the box's own Escape
    /// binding would take it first).
    _menu_keys: gpui::Subscription,
    /// The provider at its limit, as the banner above the box words it.
    limit: Option<Banner>,
    /// The last message could not be sent: the alert above the box, until it is sent again.
    send_error: Option<Banner>,
    /// The turns whose thoughts are open.
    unfolded: Rc<Unfolded>,
    /// When each part of the open conversation arrived, so what arrives rises in once.
    arrivals: Rc<std::cell::RefCell<super::arrivals::Arrivals>>,
    summary: Rc<UsageSummary>,
    routing: RoutingModel,
    turn: Option<TurnShape>,
    parts: Option<Parts>,
    split: PanelSplit,
    overlay: Option<Overlay>,
    /// The overlay drawn last, so one that closes fades out rather than vanishing.
    leaving: std::cell::Cell<waffle::motion::Leave<Overlay>>,
    /// The space above every row but the first ([`conversation::row_gap`]): a turn scrolled to
    /// the top skips it.
    row_gap: f32,
    /// The window draws the drawers and sheets itself, above its header ([`Self::lifted`]).
    lifted: bool,
    /// The sessions list sits in a column (wide+): searching focuses it instead of opening it.
    sessions_in_column: bool,
    /// Each session's permission mode.
    modes: Modes,
    /// What the Model chip is pinned to; the adapter keeps it between runs.
    pin: Pin,
    /// The Orchestrate switch.
    orchestrate: bool,
    /// The model picker, while it is open.
    models: Option<Entity<ModelMenu>>,
    h24: bool,
    mode: Option<Mode>,
    focus: FocusHandle,
    /// The preview overlay.
    media: media::MediaSlot,
    /// The state the frames open in, until the first window applies it.
    preview: Preview,
    /// How the rail's 3D scenes are shown: moving, still, or left out (no GPU path).
    look: Look,
    /// A session is opening: the conversation shows the placeholder instead of its turns.
    loading: bool,
    /// A card the transcript does not hold (the samples' edit and long command).
    preview_card: Option<ApprovalCard>,
    /// When the waiting command appeared: keys answer its card a quarter second later.
    waiting_since: Option<std::time::Instant>,
    /// The approval card's keys' focus.
    approval_focus: FocusHandle,
    /// Focus went to the card already.
    card_focused: bool,
    /// The drag over the window is a sample's and stays until the screen is told otherwise.
    drag_held: bool,
    /// The working-folder picker, while it is open.
    folder: Option<Entity<FolderPickerView>>,
    /// Focus went to the open drawer's search.
    drawer_focused: bool,
    /// The tool call waiting for you, when the adapter says what it would do.
    waiting: Option<Waiting>,
    /// The MCP question waiting for you.
    asked: Option<Question>,
    /// The card for it, made in the window on the first frame it is waiting.
    question: Option<Entity<QuestionView>>,
    /// Focus went to the question card already.
    question_focused: bool,
    /// The session's folder as git sees it, once the app says where to read it.
    /// The turn outline's rail (wide) and sheet (medium, compact), and the outline they show.
    outline: Entity<OutlineView>,
    outline_sheet: Entity<OutlineView>,
    turn_outline: Option<Rc<Outline>>,
    /// A turn to scroll to when the rows are built (a frame opened scrolled).
    scroll_to_turn: Option<usize>,
    branch: Option<(ChangesPorts, Entity<BranchWatch>, changes::interface::block::OnOpen)>,
    /// The working folder the Branch block was last pointed at.
    branch_folder: std::path::PathBuf,
    /// Commit, push and the pull request of the Branch block, when the session's ports have them.
    publishing: Option<Entity<Publishing>>,
    /// A message the Branch block asked to send ("Fix failing check"), sent on the next frame.
    publish_send: Option<String>,
    /// What saves unsaved work in a folder (the side pane's open files) before a message from a
    /// session in that folder is sent, by folder.
    before_send: Vec<(std::path::PathBuf, SaveFirst)>,
    /// The session's worktree, rewind and fork.
    wt: worktrees::State,
    /// The terminal panel under the conversation (a sheet over it when narrow), when shown.
    dock: Option<gpui::AnyView>,
    /// What fills the rail's place (the usage rail, the side chat, a pane).
    rail_slot: rail_slot::State,
    /// The row under the sessions heading another screen puts there (Scheduled tasks).
    entry: Option<gpui::AnyView>,
    /// A page shown in place of the conversation and the rail (Scheduled tasks), until a
    /// session is opened.
    side_page: Option<gpui::AnyView>,
}

impl EventEmitter<OpenChanges> for ChatScreen {}
impl EventEmitter<OpenSetup> for ChatScreen {}

impl ChatScreen {
    /// The screen over `ports`, in `mode` (else the system's). It is made once and kept
    /// across windows.
    pub fn new(ports: ChatPorts, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        let preview = ports.preview;
        let t = Waffle::new(mode.unwrap_or(Mode::Light));
        let transcript = ports.feed.transcript();
        let providers = ports.room.providers();
        let warn_at = ports.room.warn_at();
        let footprint = ports.room.footprint();
        let standing = ports.choices.standing();
        // The worktree frames are drawn with a 300 px list and a 368 px rail.
        let sizes = if matches!(preview, Preview::Worktree(_)) {
            PanelSizes { sessions: waffle::split::Stored { width: Some(300.0), folded: false }, rail: waffle::split::Stored { width: Some(368.0), folded: false } }
        } else {
            PanelSizes::default()
        };
        let split = PanelSplit::new(sizes, t, cx, |screen: &mut Self| &mut screen.split);
        Self::watch(&ports, cx);
        let this = cx.weak_entity();
        let menu_keys = cx.intercept_keystrokes(move |event, _, cx| {
            let key = event.keystroke.key.as_str();
            let plain = !event.keystroke.modifiers.modified();
            if plain && matches!(key, "escape" | "up" | "down" | "enter") && this.update(cx, |screen, cx| screen.menu_key(key, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        let mut screen = Self {
            ports,
            transcript,
            providers,
            warn_at,
            footprint,
            built: None,
            list: ListState::new(0, ListAlignment::Bottom, px(800.0)).measure_all(),
            unseen: Unseen::default(),
            limit: None,
            send_error: None,
            opened_draft: None,
            opened_attachments: None,
            pending_attachments: HashMap::new(),
            keys_to_box: true,
            switching: None,
            held_send: None,
            _menu_keys: menu_keys,
            unfolded: Rc::default(),
            arrivals: Rc::default(),
            summary: Rc::new(UsageSummary {
                folder: SharedString::default(),
                warning: SharedString::default(),
                providers: Vec::new(),
                changed: Vec::new(),
                tokens: SharedString::default(),
            }),
            routing: RoutingModel::default(),
            turn: None,
            parts: None,
            split,
            overlay: None,
            leaving: Default::default(),
            row_gap: 0.0,
            lifted: false,
            sessions_in_column: false,
            modes: Modes::new(standing.mode),
            pin: standing.pin,
            orchestrate: standing.orchestrate,
            models: None,
            h24: false,
            mode,
            focus: cx.focus_handle(),
            media: media::MediaSlot::default(),
            preview,
            look: if preview == Preview::NoScene { Look::Off } else { Look::Moving },
            loading: preview == Preview::Loading,
            preview_card: None,
            waiting_since: None,
            approval_focus: cx.focus_handle(),
            card_focused: false,
            drag_held: false,
            folder: None,
            drawer_focused: false,
            waiting: None,
            asked: None,
            question: None,
            question_focused: false,
            branch: None,
            branch_folder: std::path::PathBuf::new(),
            publishing: None,
            publish_send: None,
            before_send: Vec::new(),
            wt: worktrees::State { me: Some(cx.entity().downgrade()), ..Default::default() },
            rail_slot: rail_slot::State::default(),
            dock: None,
            entry: None,
            side_page: None,
            outline: cx.new(|cx| OutlineView::new(mode, Presentation::Rail, cx)),
            outline_sheet: cx.new(|cx| OutlineView::new(mode, Presentation::Sheet, cx)),
            turn_outline: None,
            scroll_to_turn: None,
        };
        cx.subscribe(&screen.outline.clone(), Self::on_outline).detach();
        cx.subscribe(&screen.outline_sheet.clone(), Self::on_outline).detach();
        if let Preview::Media(_) = preview {
            screen.media.sample();
        }
        // The transcript follows new output while it shows its end, and lets go when you scroll up.
        screen.list.set_follow_mode(FollowMode::Tail);
        screen.waiting = screen.ports.approve.waiting();
        screen.asked = screen.ports.ask.question();
        screen.track_waiting();
        screen.limit = screen.ports.room.limit();
        screen.summary = Rc::new(screen.usage_summary());
        screen.routing = screen.routing_model();
        screen.turn = screen.ports.room.turn_shape();
        screen
    }

    /// Shows the Branch block in the rail, over the folder `ports` reads, and lets its
    /// "Review changes" ask the window for the Changes sheet.
    pub fn set_changes(&mut self, ports: ChangesPorts, cx: &mut Context<Self>) {
        let shown = self.transcript.head().folder.to_string();
        let watch = cx.new(|cx| BranchWatch::new(ports.clone(), shown, cx));
        cx.observe(&watch, |_, _, cx| cx.notify()).detach();
        let this = cx.entity().downgrade();
        let open: changes::interface::block::OnOpen = Rc::new(move |_, cx| {
            let _ = this.update(cx, |screen, cx| screen.open_changes(cx));
        });
        self.publishing = ports.publish.clone().map(|publish| {
            let publishing = cx.new(|cx| Publishing::new(ports.clone(), publish, watch.clone(), self.mode, cx));
            cx.subscribe(&publishing, Self::on_publishing).detach();
            cx.observe(&publishing, |_, _, cx| cx.notify()).detach();
            publishing
        });
        // The folder these ports read, which need not be the session's yet (the app hands
        // over the folder it was launched in): they move to the session's folder at once.
        self.branch_folder = ports.folder.clone();
        self.branch = Some((ports, watch, open));
        self.follow_folder(cx);
        cx.notify();
    }

    /// Points the Branch block and the Changes sheet at the folder the session works in now,
    /// when it moved (a folder was chosen, or another session was opened).
    fn follow_folder(&mut self, cx: &mut Context<Self>) {
        let path = self.ports.folder.path();
        if path == self.branch_folder {
            return;
        }
        let Some((ports, ..)) = &self.branch else { return };
        // The same git, session, clock and Commit/Push/PR actions, over the new folder, with
        // no viewed marks from the old one.
        let mut moved = ChangesPorts::new(Arc::clone(&ports.git), path, ports.session.clone(), Arc::clone(&ports.clock));
        moved.publish = ports.publish.clone();
        self.set_changes(moved, cx);
    }

    /// Where the session works: the Branch block, or the Working in block of several
    /// repositories in place of the folder line.
    fn work(&self, t: &Waffle, cx: &App) -> Work {
        let on_changed_file: Option<super::split::OnChangedFile> = self.wt.me.clone().map(|this| {
            Rc::new(move |path: &str, _: &mut gpui::Window, cx: &mut App| {
                let path = path.to_owned();
                let _ = this.update(cx, |screen, cx| {
                    screen.show(None, cx);
                    screen.open_changes_file(path, cx);
                });
            }) as super::split::OnChangedFile
        });
        if let Some(block) = self.repos_block(t, cx) {
            return Work { branch: Some(block), replaces_folder: true, add: None, change: None, on_folder: None, on_changed_file };
        }
        let folder = self.ports.folder.path();
        let on_folder: Option<super::split::OnFolder> = Some(Rc::new(move |_, cx: &mut App| {
            cx.reveal_path(&folder);
        }));
        Work {
            branch: self.branch_block(t, cx),
            replaces_folder: false,
            add: self.add_repository_link(t),
            change: self.change_folder_link(t),
            on_folder,
            on_changed_file,
        }
    }

    /// "Change" beside the session's folder: closes the usage sheet and opens the picker.
    fn change_folder_link(&self, t: &Waffle) -> Option<AnyElement> {
        let this = self.wt.me.clone()?;
        let link = div().id("chat-change-folder").flex_none().cursor_pointer().text_size(px(13.0)).line_height(px(19.5)).text_color(t.muted).child("Change");
        Some(
            link.on_click(move |_, window, cx| {
                cx.stop_propagation();
                let _ = this.update(cx, |screen, cx| {
                    screen.show(None, cx);
                    screen.open_folder(window, cx);
                });
            })
            .into_any_element(),
        )
    }

    /// The Branch block, when the folder's git has been read.
    fn branch_block(&self, t: &Waffle, cx: &App) -> Option<AnyElement> {
        if let Some(block) = self.worktree_block(t, cx) {
            return Some(block);
        }
        let (_, watch, open) = self.branch.as_ref()?;
        let state = watch.read(cx).state();
        match &self.publishing {
            Some(publishing) => Publishing::rail_block(publishing, state, Rc::clone(open), t, cx),
            None => changes::interface::block::branch_block(state, Rc::clone(open), None, t),
        }
    }

    /// Shows `dock` under the conversation, or takes the panel away.
    pub fn set_dock(&mut self, dock: Option<gpui::AnyView>, cx: &mut Context<Self>) {
        self.dock = dock;
        cx.notify();
    }

    /// Puts `entry` under the sessions heading, in the column and the drawer.
    pub fn set_sessions_entry(&mut self, entry: Option<gpui::AnyView>, cx: &mut Context<Self>) {
        self.entry = entry.clone();
        if let Some(parts) = &self.parts {
            parts.sessions.update(cx, |panel, cx| panel.set_entry(entry, cx));
        }
    }

    /// Shows `page` in place of the conversation and the rail, or the session again with
    /// `None`. Opening or starting a session also takes the page away.
    pub fn set_side_page(&mut self, page: Option<gpui::AnyView>, cx: &mut Context<Self>) {
        self.side_page = page;
        self.overlay = None;
        cx.notify();
    }

    /// Whether a page is shown in place of the conversation.
    pub fn has_side_page(&self) -> bool {
        self.side_page.is_some()
    }

    /// Restores the remembered sidebar and rail sizes (from Settings).
    pub fn set_panel_sizes(&mut self, sizes: PanelSizes, cx: &mut Context<Self>) {
        self.split.set_sizes(sizes);
        cx.notify();
    }

    /// Saves sidebar and rail sizes whenever a drag or fold settles.
    pub fn on_panel_sizes(&mut self, remember: super::split::Remember) {
        self.split.set_remember(remember);
    }

    /// Opens the session saved at `path` (a scheduled run's), when the adapter can.
    pub fn open_session_at(&mut self, path: &str, cx: &mut Context<Self>) -> bool {
        let opened = self.ports.sessions.open_path(path);
        if opened {
            self.side_page = None;
            self.overlay = None;
            self.refresh(cx);
        }
        opened
    }

    /// Whether a panel is shown under the conversation.
    pub fn has_dock(&self) -> bool {
        self.dock.is_some()
    }

    /// The folder the session works in, as the rail writes it, and the branch it is on.
    pub fn session_folder(&self, cx: &App) -> (std::path::PathBuf, String, Option<String>) {
        let branch = self.branch.as_ref().and_then(|(_, watch, _)| match watch.read(cx).state() {
            changes::domain::branch::BlockState::Branch(branch) => Some(branch.name.clone()),
            _ => None,
        });
        (self.ports.folder.path(), self.transcript.head().folder.to_string(), branch)
    }

    /// Runs `save` before each message sent from a session in `folder`, so the turn reads what
    /// was typed but not yet saved there (the side pane's open files). One per folder.
    pub fn save_before_send(&mut self, folder: std::path::PathBuf, save: impl Fn(&mut App) + 'static) {
        self.before_send.retain(|(at, _)| *at != folder);
        self.before_send.push((folder, Rc::new(save)));
    }

    /// Sends `text` as its own message; what is typed in the box stays.
    pub fn send_message(&mut self, text: &str, cx: &mut Context<Self>) {
        self.publish_send = Some(text.to_owned());
        cx.notify();
    }

    /// Adds `text` (selected terminal output) to the message box as a quoted block.
    pub fn append_to_message(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(parts) = &self.parts else { return };
        let typed = parts.composer.read(cx).draft(cx).to_owned();
        let sep = if typed.is_empty() { "" } else if typed.ends_with('\n') { "\n" } else { "\n\n" };
        let joined = format!("{typed}{sep}```\n{}\n```\n", text.trim_end());
        parts.composer.update(cx, |composer, cx| composer.set_draft(&joined, window, cx));
        window.focus(&parts.composer.focus_handle(cx), cx);
    }

    /// Puts a mention (`src/a.svelte:14-15`, from the side pane) into the message at its end,
    /// as `@…`, and moves the keyboard there.
    pub fn mention_in_message(&mut self, mention: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(parts) = &self.parts else { return };
        let typed = parts.composer.read(cx).draft(cx).to_owned();
        let sep = if typed.is_empty() || typed.ends_with(char::is_whitespace) { "" } else { " " };
        let joined = format!("{typed}{sep}@{mention} ");
        parts.composer.update(cx, |composer, cx| composer.set_draft(&joined, window, cx));
        window.focus(&parts.composer.focus_handle(cx), cx);
    }

    /// What the Branch block asks of the screen: send a message, open a page.
    fn on_publishing(&mut self, _: Entity<Publishing>, event: &PublishEvent, cx: &mut Context<Self>) {
        match event {
            PublishEvent::Open(url) => cx.open_url(url),
            PublishEvent::Send(text) => {
                self.publish_send = Some(text.clone());
                cx.notify();
            }
            PublishEvent::SignIn => cx.open_url("https://cli.github.com/manual/gh_auth_login"),
        }
    }

    /// "Review changes": asks the window for the sheet over the session's folder.
    fn open_changes(&mut self, cx: &mut Context<Self>) {
        if let Some((ports, ..)) = &self.branch {
            cx.emit(OpenChanges { ports: ports.clone(), opening: Opening::default() });
        }
    }

    /// "Review changes" for a specific repository folder (used by multi-repo badges).
    pub(super) fn open_changes_at(&mut self, folder: std::path::PathBuf, cx: &mut Context<Self>) {
        if let Some((ports, ..)) = &self.branch {
            let mut target = ChangesPorts::new(Arc::clone(&ports.git), folder, ports.session.clone(), Arc::clone(&ports.clock));
            target.publish = ports.publish.clone();
            cx.emit(OpenChanges { ports: target, opening: Opening::default() });
        }
    }

    /// Opens the Changes sheet focused on a specific file path from "Changed in this session".
    pub(super) fn open_changes_file(&mut self, path: String, cx: &mut Context<Self>) {
        if let Some((ports, ..)) = &self.branch {
            cx.emit(OpenChanges { ports: ports.clone(), opening: Opening { file: Some(path), ..Opening::default() } });
        }
    }

    /// The composer and the sessions list for `window`, made when it is a new one.
    fn parts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (Entity<Composer>, Entity<SessionsPanel>) {
        let id = window.window_handle().window_id();
        if let Some(parts) = self.parts.as_ref().filter(|parts| parts.window == id) {
            return (parts.composer.clone(), parts.sessions.clone());
        }
        let draft = self.parts.as_ref().map(|parts| parts.composer.read(cx).draft(cx).to_owned());
        let attachments = self
            .parts
            .as_ref()
            .map(|parts| parts.composer.read(cx).snapshot_attachments(cx))
            .filter(|s| !s.is_empty())
            .or_else(|| self.pending_attachments.get(&self.transcript.head().id).cloned())
            .unwrap_or_default();
        let mode = self.mode;
        let composer = cx.new(|cx| Composer::new(ComposerModel::default(), mode, window, cx));
        let (composing, folder) = (self.ports.composing.clone(), Rc::clone(&self.ports.folder));
        composer.update(cx, |composer, cx| composer.set_composing(composing, folder, window, cx));
        // A turn that failed puts its message back in the box.
        let draft = draft
            .filter(|d| !d.is_empty())
            .or_else(|| self.transcript.restored_draft().map(str::to_owned))
            .or_else(|| self.ports.drafts.load(self.transcript.head().id));
        if let Some(draft) = draft {
            composer.update(cx, |composer, cx| composer.set_draft(&draft, window, cx));
        }
        if !attachments.is_empty() {
            composer.update(cx, |composer, cx| composer.restore_attachments(&attachments, cx));
        }
        cx.subscribe_in(&composer, window, Self::on_composer).detach();
        // What held the keyboard went away (a card answered, a sheet or menu closed): the box
        // takes it back when the chat next draws.
        cx.on_focus_lost(window, |screen, _, cx| {
            screen.keys_to_box = true;
            cx.notify();
        })
        .detach();
        let (list, today) = (self.ports.sessions.list(), self.ports.sessions.today());
        let chrome = Chrome::Column { width: 0.0, short: false };
        let loading = self.loading;
        let sessions = cx.new(|cx| if loading { SessionsPanel::loading(chrome, mode, window, cx) } else { SessionsPanel::new(list, today, chrome, mode, window, cx) });
        let open = self.transcript.head().id;
        let unsupported: Vec<RowAction> = RowAction::ALL.into_iter().filter(|action| !self.ports.sessions.supports(*action)).collect();
        sessions.update(cx, |panel, cx| {
            panel.open(open, cx);
            panel.set_unsupported(unsupported, cx);
        });
        cx.subscribe_in(&sessions, window, Self::on_sessions).detach();
        let entry = self.entry.clone();
        sessions.update(cx, |panel, cx| panel.set_entry(entry, cx));
        self.parts = Some(Parts { window: id, composer: composer.clone(), sessions: sessions.clone() });
        self.open_preview(&composer, &sessions, window, cx);
        let opening = std::mem::take(&mut self.ports.composing.opening);
        if opening == crate::application::composing::Opening::SideChat {
            self.btw(crate::infrastructure::side_chat_sample::QUESTION, window, cx);
        } else {
            composer.update(cx, |composer, cx| composer.open(opening, window, cx));
        }
        (composer, sessions)
    }

    /// Opens the state the sample's frame shows, once.
    fn open_preview(&mut self, composer: &Entity<Composer>, sessions: &Entity<SessionsPanel>, window: &mut Window, cx: &mut Context<Self>) {
        let preview = std::mem::take(&mut self.preview);
        if preview == Preview::Live {
            return;
        }
        if let Preview::Media(frame) = preview {
            if let Some(opening) = crate::infrastructure::media_sample::opening(frame) {
                self.media.open(opening, crate::infrastructure::media_sample::services());
            }
        }
        if matches!(preview, Preview::Approval | Preview::ApprovalEdit | Preview::ApprovalLong) {
            self.modes = Modes::new(TurnMode::Ask);
        }
        let opened = frames::open(preview, composer, sessions, window, cx);
        self.preview_card = opened.approval;
        self.send_error = opened.send_error.map(outcomes::send_error);
        self.overlay = if opened.search {
            Some(Overlay::Search)
        } else if opened.sessions {
            Some(Overlay::Sessions)
        } else if opened.usage {
            Some(Overlay::Usage)
        } else {
            self.overlay
        };
        if opened.folder {
            self.open_folder(window, cx);
        }
        if let Preview::Worktree(frame) = preview {
            if matches!(frame, crate::application::worktree::Frame::Done | crate::application::worktree::Frame::Fork) {
                composer.update(cx, |c, cx| c.set_draft("The toggle flickers on launch before the theme loads. Can you fix it?", window, cx));
            }
            self.open_worktree_frame(frame, window, cx);
        }
        match preview {
            Preview::Turns | Preview::TurnsOpen | Preview::TurnsHover | Preview::TurnsSheet => self.scroll_to_turn = Some(5),
            _ => {}
        }
        match preview {
            Preview::TurnsOpen => self.outline.update(cx, |outline, cx| outline.show(None, cx)),
            Preview::TurnsHover => self.outline.update(cx, |outline, cx| outline.show(Some(2), cx)),
            Preview::TurnsSheet => self.overlay = Some(Overlay::Turns),
            _ => {}
        }
        if preview == Preview::Pickers {
            // The popover rises from the Model chip, whose place is known after the first paint.
            // The frames show Orchestrate on.
            self.orchestrate = true;
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
                this.update_in(cx, |screen, window, cx| screen.open_models(window, cx)).ok();
            })
            .detach();
        }
        if preview == Preview::AttachDropping {
            self.drag_held = true;
            composer.update(cx, |c, cx| c.show_incoming(Incoming { files: 3, size: Some(Bytes(4_100_000)) }, cx));
        }
    }

    // ---------- the turn outline ----------

    /// The row of turn `turn`'s message.
    fn ask_row(&self, turn: usize) -> Option<usize> {
        self.built.as_ref()?.rows.iter().position(|row| *row == Row::Ask(turn))
    }

    /// The current turn: the one whose message is nearest the top of the view.
    fn current_turn(&self) -> usize {
        let Some(built) = &self.built else { return 0 };
        let ix = self.list.logical_scroll_top().item_ix.min(built.rows.len().saturating_sub(1));
        built.rows.get(..=ix).and_then(|rows| rows.iter().rev().find_map(|row| if let Row::Ask(n) = row { Some(*n) } else { None })).unwrap_or(0)
    }

    /// Where row `ix` starts: its top, below the gap the rows leave above them.
    fn row_start(&self, ix: usize) -> gpui::ListOffset {
        gpui::ListOffset { item_ix: ix, offset_in_item: if ix == 0 { px(0.0) } else { px(self.row_gap) } }
    }

    /// Scrolls the transcript so turn `turn`'s message sits at the top: 240 ms ease-out, at once
    /// with reduced motion.
    fn jump(&mut self, turn: usize, cx: &mut Context<Self>) {
        let Some(ix) = self.ask_row(turn) else { return };
        let target = self.row_start(ix);
        let from = self.list.logical_scroll_top();
        let before = self.list.scroll_px_offset_for_scrollbar().y;
        self.list.scroll_to(target);
        let after = self.list.scroll_px_offset_for_scrollbar().y;
        if cx.reduce_motion() || before == after {
            cx.notify();
            return;
        }
        // Back to where it was, then there in steps.
        self.list.scroll_to(from);
        let (list, distance) = (self.list.clone(), f32::from(before - after));
        cx.spawn(async move |this, cx| {
            let (started, mut done) = (std::time::Instant::now(), 0.0);
            while started.elapsed() < crate::domain::outline::SCROLL_TAKES {
                cx.background_executor().timer(std::time::Duration::from_millis(8)).await;
                let at = waffle::motion::ease((started.elapsed().as_secs_f32() / crate::domain::outline::SCROLL_TAKES.as_secs_f32()).min(1.0));
                list.scroll_by(px(distance * (at - done)));
                done = at;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
            list.scroll_to(target);
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    fn on_outline(&mut self, _: Entity<OutlineView>, event: &OutlineEvent, cx: &mut Context<Self>) {
        match *event {
            OutlineEvent::Jump(turn) => {
                self.jump(turn, cx);
                if self.overlay == Some(Overlay::Turns) {
                    self.overlay = None;
                }
            }
            OutlineEvent::Rewind(turn) => self.begin_rewind(turn, cx),
            OutlineEvent::Fork(turn) => self.fork_from(Some(turn), cx),
            OutlineEvent::Closed => {
                self.overlay = self.overlay.filter(|overlay| *overlay != Overlay::Turns);
                cx.notify();
            }
        }
    }

    /// Opens `turn`'s thoughts, or folds them.
    fn toggle_thoughts(&mut self, turn: crate::domain::transcript::TurnId, cx: &mut Context<Self>) {
        Rc::make_mut(&mut self.unfolded).toggle(turn);
        // The reply's row changed height: only it is measured again.
        let at = self.built.as_ref().and_then(|built| built.model.turns.iter().position(|t| t.id == turn)).and_then(|n| self.reply_row(n));
        if let Some(ix) = at {
            self.list.remeasure_items(ix..ix + 1);
        }
        cx.notify();
    }

    /// The row of turn `turn`'s reply.
    fn reply_row(&self, turn: usize) -> Option<usize> {
        self.built.as_ref()?.rows.iter().position(|row| *row == Row::Reply(turn))
    }

    /// The button back to the latest output, floating over the end of the turns: a mark on it
    /// when something arrived meanwhile.
    fn jump_button(&self, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let unseen = self.unseen.is_set();
        let button = waffle::button::outline_icon_button("chat-jump-latest", waffle::icon::Icon::Chev, t)
            .bg(t.paper)
            .shadow_md()
            .when(unseen, |b| b.border_color(t.ink))
            .on_click(cx.listener(|screen, _, _, cx| {
                screen.list.set_follow_mode(FollowMode::Tail);
                screen.unseen.reset();
                cx.notify();
            }));
        let dot = unseen.then(|| div().absolute().top(px(-2.0)).right(px(-2.0)).size(px(8.0)).rounded(px(4.0)).bg(t.ink).border_2().border_color(t.paper));
        // The text under it fades out, as at the list's top, so the button never sits on a line.
        let fade = gpui::linear_gradient(0.0, gpui::linear_color_stop(t.paper, 0.45), gpui::linear_color_stop(t.paper.opacity(0.0), 1.0));
        div().absolute().left_0().right_0().bottom_0().h(px(56.0)).bg(fade).flex().items_end().justify_center().pb(px(8.0))
            .child(div().relative().child(button).children(dot))
    }

    /// `[` and `]`: the previous and next turn.
    fn step_turn(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(outline) = self.turn_outline.clone() {
            let next = outline.step(self.current_turn(), forward);
            self.jump(next, cx);
        }
    }

    /// Opens the working-folder picker on the session's folder: a popover under the rail's
    /// Change at wide widths, a sheet at compact. Esc, Close and the scrim close it.
    pub fn open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let compact = f32::from(waffle::viewport(window).width) < 520.0;
        let chrome = if compact { FolderChrome::Sheet { top: 56.0 } } else { FolderChrome::Popover { top: 140.0, right: 24.0 } };
        let (path, lister, home, mode) = (self.ports.folder.path(), self.ports.folder.lister(), self.ports.folder.home(), self.mode);
        // Say what choosing does before it does it: a folder that is gone lets the conversation
        // carry on; otherwise a conversation already begun is left behind for a new one.
        let effect = if !path.is_dir() {
            FolderEffect::CarriesOn
        } else if self.transcript.turns().is_empty() {
            FolderEffect::Switch
        } else {
            FolderEffect::StartsNew
        };
        let picker = cx.new(|cx| FolderPickerView::new(path, lister, home, chrome, mode, window, cx));
        picker.update(cx, |picker, cx| picker.set_effect(effect, cx));
        cx.subscribe_in(&picker, window, |screen: &mut Self, _, event: &FolderEvent, window, cx| {
            if let FolderEvent::Use(path) = event {
                screen.ports.folder.change(path.clone());
                screen.send_error = None;
                // The samples change at once; the live service tells through the feed.
                screen.refresh(cx);
            }
            screen.close_folder(window, cx);
        })
        .detach();
        window.focus(&picker.focus_handle(cx), cx);
        self.folder = Some(picker);
        cx.notify();
    }

    /// Closes the folder picker and returns focus to the composer.
    fn close_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folder = None;
        if let Some(parts) = &self.parts {
            window.focus(&parts.composer.focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// ↑ in an empty box: your last message goes back into it, to edit and send again.
    pub fn recall_last(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.transcript.turns().last().map(|turn| turn.ask.text.clone()) else { return };
        if let Some(parts) = &self.parts {
            parts.composer.update(cx, |composer, cx| composer.set_draft(&text, window, cx));
        }
    }

    /// Mod U: the file dialog, to attach files.
    pub fn attach_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parts) = &self.parts {
            parts.composer.update(cx, |composer, cx| composer.choose(crate::domain::attachment::MenuChoice::Upload, window, cx));
        }
    }

    /// Ctrl C with the box not focused: stops the live turn.
    pub fn stop_turn(&mut self, cx: &mut Context<Self>) {
        if self.busy_key().is_some() {
            self.ports.stop.stop(self.transcript.head().id);
            self.refresh(cx);
        }
    }

    /// Opens the model picker: a popover rising from the Model chip, or the sheet where the
    /// toolbar has no chip (compact) with the mode and Orchestrate as well.
    pub fn open_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.models.is_some() {
            return;
        }
        let chip = self.parts.as_ref().and_then(|parts| parts.composer.read(cx).model_chip());
        let size = waffle::viewport(window);
        let chrome = match chip {
            Some(chip) if f32::from(size.width) >= 520.0 => models::Chrome::Popover { right: self.layout_in(window).model_popover_right(), bottom: f32::from(size.height) - waffle::unzoomed(f32::from(chip.top())) + 8.0 },
            _ => models::Chrome::Sheet,
        };
        let (rows, mode, orchestrate, theme) = (self.model_rows(), self.turn_mode(), self.orchestrate, self.mode);
        let menu = cx.new(|cx| ModelMenu::new(rows, mode, orchestrate, chrome, theme, cx));
        cx.subscribe_in(&menu, window, Self::on_models).detach();
        window.focus(&menu.focus_handle(cx), cx);
        self.models = Some(menu);
        cx.notify();
    }

    /// The picker's rows for the pin and providers now.
    fn model_rows(&self) -> Vec<crate::domain::pick::Row> {
        self.ports.choices.catalog().rows(&self.providers)
    }

    fn on_models(&mut self, _: &Entity<ModelMenu>, event: &ModelEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ModelEvent::Pick(pin) => {
                self.ports.choices.pick(pin.clone());
                self.pin = pin.clone();
            }
            ModelEvent::Mode(mode) => {
                self.modes.choose(self.transcript.head().id, *mode);
                if let Some(parts) = &self.parts {
                    parts.composer.update(cx, |composer, cx| composer.set_mode(*mode, cx));
                }
            }
            ModelEvent::Orchestrate(on) => self.orchestrate = *on,
            ModelEvent::SetUp => cx.emit(OpenSetup),
            ModelEvent::Close => {
                self.models = None;
                if let Some(parts) = &self.parts {
                    window.focus(&parts.composer.focus_handle(cx), cx);
                }
            }
        }
        cx.notify();
    }

    /// Notes when a command started waiting for you.
    fn track_waiting(&mut self) {
        let waiting = self.waiting.is_some() || self.transcript.live().and_then(|turn| turn.reply.as_ref()).and_then(Reply::waiting_command).is_some();
        match (waiting, self.waiting_since) {
            (true, None) => self.waiting_since = Some(std::time::Instant::now()),
            (false, Some(_)) => self.waiting_since = None,
            _ => {}
        }
    }

    /// Follows the feed and the sessions list: each change swaps in the new state and redraws.
    fn watch(ports: &ChatPorts, cx: &mut Context<Self>) {
        let changes = ports.feed.changed();
        cx.spawn(async move |this, cx| {
            let mut next = changes;
            while next.await {
                let Ok(fresh) = this.update(cx, |screen, cx| {
                    screen.refresh(cx);
                    screen.ports.feed.changed()
                }) else {
                    break;
                };
                next = fresh;
            }
        })
        .detach();
        // The usage readings change without the chat feed: read the providers again every few
        // seconds, so the rail and the routing scene do not keep what they saw at launch. Not
        // while the app is hidden: nobody sees the rail, and the process sleeps in the tray.
        cx.spawn(async move |this, cx| loop {
            waffle::presence::until_shown(cx).await;
            cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
            let Ok(()) = this.update(cx, |screen, cx| screen.refresh_room(cx)) else { break };
        })
        .detach();
        let listed = ports.sessions.changed();
        cx.spawn(async move |this, cx| {
            let mut next = listed;
            while next.await {
                let Ok(fresh) = this.update(cx, |screen, cx| {
                    let (list, today) = (screen.ports.sessions.list(), screen.ports.sessions.today());
                    let activity = screen.ports.sessions.activity();
                    let open = screen.transcript.head().id;
                    if let Some(parts) = &screen.parts {
                        parts.sessions.update(cx, |panel, cx| {
                            panel.set_sessions(list, today, cx);
                            panel.set_activity(activity, cx);
                            panel.open(open, cx);
                        });
                    }
                    screen.ports.sessions.changed()
                }) else {
                    break;
                };
                next = fresh;
            }
        })
        .detach();
        let worktree = ports.worktree.changed();
        cx.spawn(async move |this, cx| {
            let mut next = worktree;
            while next.await {
                let Ok(fresh) = this.update(cx, |screen, cx| {
                    cx.notify();
                    screen.ports.worktree.changed()
                }) else {
                    break;
                };
                next = fresh;
            }
        })
        .detach();
    }

    /// Reads the providers' usage again; redraws only when it changed.
    fn refresh_room(&mut self, cx: &mut Context<Self>) {
        let (providers, limit) = (self.ports.room.providers(), self.ports.room.limit());
        if providers == self.providers && limit == self.limit {
            return;
        }
        self.providers = providers;
        self.limit = limit;
        self.summary = Rc::new(self.usage_summary());
        self.routing = self.routing_model();
        cx.notify();
    }

    /// Reads the feed again (after a change, or an action on the samples).
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let (before, shown) = (Arc::clone(&self.transcript), self.transcript.head().id);
        self.transcript = self.ports.feed.transcript();
        if self.transcript.head().id != shown {
            // The box keeps what you typed here, and shows what you left in the other one.
            let typed = self.parts.as_ref().map(|parts| parts.composer.read(cx).draft(cx).to_owned());
            let opened = self.transcript.head().id;
            let saved_same = before.saved_as(&self.transcript);
            if saved_same {
                self.modes.renamed(shown, opened);
                if let Some(saved) = self.pending_attachments.remove(&shown) {
                    self.pending_attachments.insert(opened, saved);
                }
                self.rename_side_chat(shown, opened, cx);
            }
            let switching = self.switching.take();
            if switching.is_none() && !saved_same {
                if let Some(parts) = &self.parts {
                    let left = parts.composer.read(cx).snapshot_attachments(cx);
                    if left.is_empty() {
                        self.pending_attachments.remove(&shown);
                    } else {
                        self.pending_attachments.insert(shown, left);
                    }
                }
                self.opened_attachments = Some(self.pending_attachments.get(&opened).cloned().unwrap_or_default());
            }
            let target = self.ports.drafts.load(opened).or_else(|| self.transcript.restored_draft().map(str::to_owned)).unwrap_or_default();
            self.opened_draft = Some(match (switching, typed) {
                // Kept when you left; what you typed since goes with you.
                (Some((switch, _)), Some(typed)) => switch.draft(self.opened_draft.is_none(), &typed, &target),
                (None, Some(typed)) => {
                    self.ports.drafts.keep(shown, &typed);
                    target
                }
                (_, None) => target,
            });
            // Another session opens at its latest turn, its thoughts folded.
            self.list.set_follow_mode(FollowMode::Tail);
            self.unfolded = Rc::default();
            self.unseen.reset();
            self.send_error = None;
        } else {
            self.unseen.note(self.list.is_following_tail(), !Arc::ptr_eq(&before, &self.transcript));
        }
        self.providers = self.ports.room.providers();
        self.footprint = self.ports.room.footprint();
        // The list marks the session the feed shows (another one opened, or a first turn saved it).
        if let Some(parts) = &self.parts {
            let open = self.transcript.head().id;
            parts.sessions.update(cx, |panel, cx| {
                if panel.list().open_id() != Some(open) && !panel.open(open, cx) {
                    // Not in the list: a new session, which has no row until its first turn.
                    panel.start_new(cx);
                }
            });
        }
        self.follow_folder(cx);
        self.pin = self.ports.choices.catalog().pin;
        if let Some(menu) = &self.models {
            let rows = self.model_rows();
            menu.update(cx, |menu, cx| menu.set_rows(rows, cx));
        }
        self.waiting = self.ports.approve.waiting();
        self.asked = self.ports.ask.question();
        self.track_waiting();
        self.limit = self.ports.room.limit();
        self.summary = Rc::new(self.usage_summary());
        self.routing = self.routing_model();
        self.turn = self.ports.room.turn_shape();
        self.sync_side(cx);
        cx.notify();
    }

    /// The open session's transcript.
    pub fn transcript(&self) -> &Transcript {
        &self.transcript
    }

    /// The sessions that are not archived, newest first, for the command palette: the id,
    /// the title and the line after it.
    pub fn session_places(&self) -> Vec<(SessionId, String, String)> {
        let today = self.ports.sessions.today();
        let mut sessions: Vec<_> = self.ports.sessions.list().into_iter().filter(|s| !s.archived).collect();
        sessions.sort_by_key(|s| std::cmp::Reverse(s.last_active));
        sessions.iter().map(|s| (s.id, s.display_title().into_owned(), s.place_meta(today))).collect()
    }

    /// The longest a switch is waited for: one that never lands (the session was already open)
    /// gives the box back to the open session.
    const SWITCH_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

    /// Whether a session is still opening or starting.
    fn switch_pending(&mut self) -> bool {
        if self.switching.as_ref().is_some_and(|(_, since)| since.elapsed() > Self::SWITCH_WAIT) {
            self.switching = None;
        }
        self.switching.is_some()
    }

    /// Leaving the open session for one whose draft is `shown`: its draft and pending
    /// attachments are kept now and the box shows the target's on the next frame, so what you
    /// type or attach next belongs to where you went.
    fn leave_for(&mut self, shown: String, target: Option<SessionId>, cx: &mut Context<Self>) {
        let Some(parts) = &self.parts else { return };
        let current = self.transcript.head().id;
        let left = parts.composer.read(cx).draft(cx).to_owned();
        let left_attachments = parts.composer.read(cx).snapshot_attachments(cx);
        self.ports.drafts.keep(current, &left);
        if left_attachments.is_empty() {
            self.pending_attachments.remove(&current);
        } else {
            self.pending_attachments.insert(current, left_attachments);
        }
        let target_attachments = target
            .and_then(|id| self.pending_attachments.get(&id).cloned())
            .unwrap_or_default();
        self.opened_draft = Some(shown.clone());
        self.opened_attachments = Some(target_attachments);
        self.switching = Some((crate::domain::drafts::Switch { left, shown }, std::time::Instant::now()));
    }

    /// Starts a new session and shows it.
    pub fn new_session(&mut self, cx: &mut Context<Self>) {
        self.leave_for(String::new(), None, cx);
        self.ports.sessions.create();
        self.overlay = None;
        self.side_page = None;
        self.keys_to_box = true;
        self.refresh(cx);
    }

    /// Opens `session` (chosen in the command palette).
    pub fn open_session(&mut self, session: SessionId, cx: &mut Context<Self>) {
        if session != self.transcript.head().id {
            let shown = self.ports.drafts.load(session).unwrap_or_default();
            self.leave_for(shown, Some(session), cx);
        }
        self.ports.sessions.open(session);
        self.overlay = None;
        self.side_page = None;
        self.keys_to_box = true;
        self.refresh(cx);
    }

    /// Mod P: the session search. A column has its field focused; a drawer or sheet opens with
    /// the field focused.
    pub fn search_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sessions_in_column {
            if let Some(panel) = self.parts.as_ref().map(|parts| parts.sessions.clone()) {
                panel.update(cx, |panel, cx| panel.focus_search(window, cx));
            }
        } else {
            self.show(Some(Overlay::Search), cx);
        }
    }

    /// Mod B: folds the sessions column away or brings it back where it can be resized (wide+);
    /// elsewhere opens or closes the sessions drawer.
    pub fn toggle_side_list(&mut self, window: &Window, cx: &mut Context<Self>) {
        let size = waffle::viewport(window);
        let layout = self.split.layout(Viewport::new(f32::from(size.width), f32::from(size.height)));
        if layout.handles[0].is_some() {
            self.split.toggle_fold(crate::domain::layout::Panel::Sessions, cx);
            cx.notify();
        } else {
            self.show(if self.overlay == Some(Overlay::Sessions) { None } else { Some(Overlay::Sessions) }, cx);
        }
    }

    /// Opens `overlay` (or closes it with `None`).
    pub fn show(&mut self, overlay: Option<Overlay>, cx: &mut Context<Self>) {
        self.overlay = overlay;
        cx.notify();
    }

    /// Sends `draft` in `session`; a message that could not be sent goes back into the box.
    fn send_draft(&mut self, session: SessionId, draft: crate::application::ports::Draft, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.ports.folder.path();
        if let Some(save) = self.before_send.iter().find(|(at, _)| *at == folder).map(|(_, save)| Rc::clone(save)) {
            save(cx);
        }
        self.ports.composing.compaction.sent();
        let text = draft.text.clone();
        let restore_sources: Vec<Source> = draft
            .attachments
            .iter()
            .filter_map(|o| match o.source.as_ref()? {
                s @ (Source::File(_) | Source::Pasted(_)) => Some(s.clone()),
                Source::Reference(_) => None,
            })
            .collect();
        let answer = self.ports.send.send(session, draft);
        cx.spawn_in(window, async move |this, cx| {
            let sent = answer.await;
            let _ = this.update_in(cx, |screen, window, cx| {
                screen.send_error = sent.as_ref().err().copied().map(outcomes::send_error);
                if sent.is_err() {
                    // Nothing changed: the message and its attachments go back into the box.
                    if let Some(parts) = &screen.parts {
                        parts.composer.update(cx, |composer, cx| {
                            composer.set_draft(&text, window, cx);
                            composer.restore_attachments(&restore_sources, cx);
                        });
                    }
                }
                screen.refresh(cx);
            });
        })
        .detach();
    }

    fn on_composer(&mut self, _: &Entity<Composer>, event: &ComposerEvent, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.transcript.head().id;
        match event {
            ComposerEvent::Send(draft) if self.switch_pending() => self.held_send = Some(draft.clone()),
            ComposerEvent::Send(draft) => self.send_draft(session, draft.clone(), window, cx),
            ComposerEvent::Mode(mode) => {
                self.modes.choose(session, *mode);
                self.keys_to_box = true;
            }
            ComposerEvent::Orchestrate(on) => {
                self.orchestrate = *on;
                self.keys_to_box = true;
            }
            ComposerEvent::Stop => {
                self.ports.stop.stop(session);
                self.refresh(cx);
            }
            ComposerEvent::PickModel | ComposerEvent::More => self.open_models(window, cx),
            ComposerEvent::Recall => self.recall_last(window, cx),
            // Until the session you went to shows, the box is already its own.
            ComposerEvent::Changed if self.switch_pending() => {}
            ComposerEvent::Changed => {
                let typed = self.parts.as_ref().map(|parts| parts.composer.read(cx).draft(cx).to_owned()).unwrap_or_default();
                self.ports.drafts.keep(session, &typed);
                let attachments = self.parts.as_ref().map(|parts| parts.composer.read(cx).snapshot_attachments(cx)).unwrap_or_default();
                if attachments.is_empty() {
                    self.pending_attachments.remove(&session);
                } else {
                    self.pending_attachments.insert(session, attachments);
                }
            }
            ComposerEvent::Attach => {}
            ComposerEvent::Run(run) => match run {
                crate::domain::mentions::Run::Model => self.open_models(window, cx),
                crate::domain::mentions::Run::NewSession | crate::domain::mentions::Run::Clear => self.new_session(cx),
                crate::domain::mentions::Run::Compact | crate::domain::mentions::Run::Context | crate::domain::mentions::Run::SideChat | crate::domain::mentions::Run::Help => {}
            },
            ComposerEvent::Compacted => cx.notify(),
            ComposerEvent::SideChat(rest) => self.btw(rest, window, cx),
            ComposerEvent::Preview { items, index } => self.open_media(items.clone(), *index, cx),
        }
    }

    fn on_sessions(&mut self, panel: &Entity<SessionsPanel>, event: &SessionsEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            SessionsEvent::Action(id, RowAction::Pin) => {
                // The list flipped the pin already; the port keeps what it now says.
                let pinned = panel.read(cx).list().get(*id).is_some_and(|session| session.pinned);
                self.ports.sessions.pin(*id, pinned);
                return;
            }
            SessionsEvent::Tagged(id, tag) => {
                self.ports.sessions.tag(*id, tag);
                return;
            }
            _ => {}
        }
        match *event {
            SessionsEvent::Open(id) => self.open_session(id, cx),
            SessionsEvent::New => self.new_session(cx),
            SessionsEvent::Close => self.show(None, cx),
            SessionsEvent::Action(id, action @ (RowAction::Archive | RowAction::Unarchive)) => {
                // The list moved the row already; the port keeps it, and the list is read again.
                self.ports.sessions.archive(id, action == RowAction::Archive);
                self.refresh(cx);
            }
            SessionsEvent::Action(..) | SessionsEvent::ShowArchived | SessionsEvent::Tagged(..) => {}
        }
    }

    /// Makes the question's card when one is waiting (and drops it once it is gone), and sizes it
    /// for the window. The card is a view in the window, so it is made on a frame.
    fn sync_question(&mut self, compact: bool, window: &mut Window, cx: &mut Context<Self>) {
        let waiting = self.asked.clone();
        let current = self.question.as_ref().map(|view| view.read(cx).question().request_id.clone());
        match (waiting, current) {
            (Some(asked), current) if current.as_ref() != Some(&asked.request_id) => {
                let mode = self.mode;
                let view = cx.new(|cx| QuestionView::new(asked, mode, window, cx));
                cx.subscribe_in(&view, window, Self::on_question).detach();
                self.question = Some(view);
                self.question_focused = false;
            }
            (None, Some(_)) => {
                self.question = None;
                self.question_focused = false;
                if let Some(parts) = &self.parts {
                    window.focus(&parts.composer.focus_handle(cx), cx);
                }
            }
            _ => {}
        }
        if let Some(view) = &self.question {
            view.update(cx, |view, cx| view.set_compact(compact, cx));
            if !self.question_focused {
                window.focus(&view.focus_handle(cx), cx);
                self.question_focused = true;
            }
        }
    }

    /// Sends your answer to the question and tells the card how it went; a refusal keeps the
    /// form up with the reason.
    fn on_question(&mut self, view: &Entity<QuestionView>, event: &QuestionEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            // The link comes from an MCP server: only a web address opens, never another scheme.
            QuestionEvent::OpenLink(url) => match jev_usage_io::weblink::web_address(url) {
                Ok(url) => cx.open_url(url),
                Err(why) => view.update(cx, |card, cx| card.link_refused(why, cx)),
            },
            QuestionEvent::Reply(reply) => {
                let question = view.read(cx).question().clone();
                let answer = self.ports.ask.answer(&question, reply.clone());
                let view = view.clone();
                cx.spawn_in(window, async move |this, cx| {
                    let sent = answer.await.is_ok();
                    let _ = this.update_in(cx, |screen, _, cx| {
                        if !sent {
                            view.update(cx, |view, cx| view.refuse(cx));
                        }
                        screen.refresh(cx);
                    });
                })
                .detach();
            }
        }
    }

    /// Takes the queued message at `position` back; for Edit it goes into the box.
    fn take_back(&mut self, position: usize, edit: bool, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.transcript.queued().nth(position - 1).map(|message| message.text.clone());
        // Its files go back into the tray with its text, so editing it loses nothing.
        let files: Vec<std::path::PathBuf> = self.transcript.queued_files(position).iter().map(|f| f.path.to_path_buf()).collect();
        if !self.ports.send.unqueue(position) {
            return;
        }
        if let (true, Some(text), Some(parts)) = (edit, text, &self.parts) {
            parts.composer.update(cx, |composer, cx| {
                composer.set_draft(&text, window, cx);
                if !files.is_empty() {
                    composer.add_paths(&files, cx);
                }
            });
        }
        self.refresh(cx);
    }

    fn decide(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        self.card_focused = false;
        if let Some(parts) = &self.parts {
            window.focus(&parts.composer.focus_handle(cx), cx);
        }
        if self.preview_card.take().is_some() {
            cx.notify();
            return;
        }
        let decision = match answer {
            Answer::AllowOnce => Decision::AllowOnce,
            Answer::AllowAlways => Decision::AlwaysAllow,
            Answer::Deny => Decision::Deny,
        };
        self.ports.approve.decide(self.transcript.head().id, decision);
        self.refresh(cx);
    }

    // ---------- the domain, mapped onto each component's model ----------

    /// The alert's Retry: sends the message that is back in the box again.
    fn retry_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send_error = None;
        if let Some(parts) = &self.parts {
            parts.composer.update(cx, |composer, cx| composer.send(window, cx));
        }
        cx.notify();
    }

    /// The card for the newest turn when no provider could take it, as the providers stand now.
    fn refused_card(&self) -> Option<NoRoute> {
        let reply = self.transcript.turns().last().and_then(|turn| turn.reply.as_ref())?;
        matches!(reply.state, ReplyState::Done(Outcome::NoRoute { .. })).then(|| self.ports.room.no_route()).flatten()
    }

    /// The conversation's model for a column that is `narrow` or not, rebuilt only when the
    /// transcript or the width class changed.
    fn conversation_model(&mut self, narrow: bool, marks: &Marks, cx: &App) -> (Rc<ConversationModel>, Rc<[Row]>) {
        let compacted = self.ports.composing.compaction.done().map(|done| (done, self.ports.composing.compaction.undoable()));
        let ready = room::ready(&self.providers);
        if let Some(built) = &self.built {
            // A provider signing in or out changes a failed turn's status line, so it words again.
            if Arc::ptr_eq(&built.transcript, &self.transcript) && built.narrow == narrow && built.marks == *marks && built.compacted == compacted && built.model.worded_as(narrow, self.h24, &ready) {
                return (Rc::clone(&built.model), Rc::clone(&built.rows));
            }
        }
        let no_route = self.refused_card();
        // The same session at the same width and marks: keep the turns that did not change, and
        // the heights the list measured for their rows. (The model itself refuses to keep turns
        // worded for another clock or other ready providers.)
        let earlier = self.built.as_ref().filter(|built| built.narrow == narrow && built.marks == *marks && built.compacted == compacted && built.transcript.head().id == self.transcript.head().id);
        let (mut model, kept) = ConversationModel::rebuild(earlier.map(|built| (&*built.transcript, &*built.model)), &self.transcript, narrow, self.h24, &ready, no_route.as_ref());
        model.compacted = compacted.clone();
        self.media.attach(&mut model);
        self.arrivals.borrow_mut().note(&model, earlier.is_none(), cx.reduce_motion(), std::time::Instant::now());
        let model = Rc::new(model);
        let rows: Rc<[Row]> = model.rows_with(marks).into();
        match earlier.map(|built| conversation::list_patch(&built.rows, &rows, &kept)) {
            // Rows whose identity stayed at the same place are remeasured in place so scrolling
            // inside a long reply keeps its offset; only structural changes splice.
            Some(patch) => {
                if !patch.remeasure_head.is_empty() {
                    self.list.remeasure_items(patch.remeasure_head);
                }
                if !patch.splice.0.is_empty() || patch.splice.1 > 0 {
                    self.list.splice(patch.splice.0, patch.splice.1);
                }
                if !patch.remeasure_tail.is_empty() {
                    self.list.remeasure_items(patch.remeasure_tail);
                }
            }
            None => {
                // Every row may have changed: the list measures them again, still held to the
                // bottom while it follows the end, and where the reader left it when they scrolled up.
                let (following, reading) = (self.list.is_following_tail(), self.list.logical_scroll_top());
                self.list.reset(rows.len());
                if !following {
                    self.list.scroll_to(reading);
                }
            }
        }
        self.turn_outline = Outline::of(&self.transcript, self.h24).map(Rc::new);
        self.built = Some(Built { transcript: Arc::clone(&self.transcript), narrow, marks: marks.clone(), compacted, model: Rc::clone(&model), rows: Rc::clone(&rows) });
        (model, rows)
    }

    /// The compacting divider's controls: Undo puts the turns back; the summary has no page yet.
    fn on_compacted(cx: &mut Context<Self>) -> conversation::OnCompacted {
        let this = cx.entity().downgrade();
        Rc::new(move |undo, _, cx| {
            let _ = this.update(cx, |screen, cx| {
                if undo {
                    screen.ports.composing.compaction.undo();
                }
                cx.notify();
            });
        })
    }

    /// A starting point on the welcome: its words go in the box, with the keyboard, to edit or
    /// send.
    fn on_suggestion(cx: &mut Context<Self>) -> conversation::OnSuggestion {
        let this = cx.entity().downgrade();
        Rc::new(move |suggestion, window, cx| {
            let _ = this.update(cx, |screen, cx| {
                let Some(composer) = screen.parts.as_ref().map(|parts| parts.composer.clone()) else { return };
                let draft = crate::domain::welcome::with_suggestion(composer.read(cx).draft(cx), suggestion);
                composer.update(cx, |composer, cx| composer.set_draft(&draft, window, cx));
                window.focus(&composer.focus_handle(cx), cx);
            });
        })
    }

    /// The provider answering the live turn, as Usage keys it.
    fn busy_key(&self) -> Option<ProviderKey> {
        let name = self.transcript.busy_provider()?;
        ProviderKey::ALL.into_iter().find(|key| jev_usage_core::text::provider_name(*key).eq_ignore_ascii_case(name))
    }

    /// The mode the open session runs in.
    fn turn_mode(&self) -> TurnMode {
        self.modes.of(self.transcript.head().id)
    }

    fn composer_model(&self, layout: &ChatLayout) -> ComposerModel {
        let activity = match self.busy_key() {
            _ if self.loading => Activity::Starting,
            Some(key) => Activity::Working(key),
            None => Activity::Ready,
        };
        ComposerModel {
            activity,
            mode: self.turn_mode(),
            pin: self.pin.clone(),
            orchestrate: self.orchestrate,
            toolbar: layout.toolbar,
            short: layout.short,
            body: layout.body,
            folder: folder_name(&self.transcript.head().folder).into(),
            ..ComposerModel::default()
        }
    }

    fn approval(&self) -> Option<ApprovalCard> {
        if let Some(card) = &self.preview_card {
            return Some(card.clone());
        }
        let mode: SharedString = format!("{} mode", self.turn_mode().label()).into();
        if let Some(waiting) = &self.waiting {
            let provider = self.transcript.busy_provider().map_or("The agent", |name| &**name);
            return Some(ApprovalCard::for_waiting(waiting, provider.to_owned().into(), mode, self.waiting_since?));
        }
        let reply = self.transcript.live()?.reply.as_ref()?;
        let command = reply.waiting_command()?;
        Some(ApprovalCard {
            provider: reply.provider.to_string().into(),
            request: Request::Command { command: command.line.to_string().into(), destructive: None },
            mode,
            always: command.always_rule().map(Into::into),
            outside: None,
            explain_focus: false,
            shown: self.waiting_since?,
        })
    }

    /// The routing scene's model: the providers, where the last turns went, who answers now.
    fn routing_model(&self) -> RoutingModel {
        RoutingModel::from_rooms(&self.providers, &self.ports.room.recent_turns(), self.transcript.busy_provider().map(|p| &**p))
    }

    /// The rail's routing block; `short` for the short-window height.
    fn routing_block(&self, short: bool, id: &'static str, t: &Waffle, window: &mut Window, cx: &mut App) -> AnyElement {
        routing::routing(id, &self.routing, self.look, if short { 150.0 } else { 250.0 }, t, window, cx)
    }

    /// The rail's "This turn" block, when the session has a turn to draw.
    fn turn_block(&self, short: bool, t: &Waffle, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let shape = self.turn.as_ref()?;
        Some(constellation::this_turn("rail-turn", shape, if short { 120.0 } else { 170.0 }, self.look, t, window, cx))
    }

    fn meter(&self, used: u8) -> Meter {
        Meter { used, raised: used >= self.warn_at, stale: false, pending: false, warn_at: self.warn_at, critical_at: CRITICAL_AT }
    }

    fn usage_summary(&self) -> UsageSummary {
        let busy = self.transcript.busy_provider();
        UsageSummary {
            folder: self.transcript.head().folder.to_string().into(),
            warning: format!("▸ {}% warning mark", self.warn_at).into(),
            providers: self
                .providers
                .iter()
                .map(|p| UsageRow {
                    name: p.name.to_string().into(),
                    line: p.line.to_string().into(),
                    meter: p.used.map(|used| self.meter(used)),
                    ready: p.ready(),
                    answering: busy.is_some_and(|b| *b == p.name),
                })
                .collect(),
            changed: self
                .footprint
                .changes
                .iter()
                .map(|c| ChangedFile { path: c.path.to_string().into(), added: c.added, removed: c.removed })
                .collect(),
            tokens: self.footprint.tokens_line().into(),
        }
    }

    /// The provider the usage button's mini waffle shows: the one answering this session.
    fn session_meter(&self) -> Option<Meter> {
        let last = self.transcript.turns().last().and_then(|turn| turn.reply.as_ref()).map(|r: &Reply| &r.provider);
        let provider = last.and_then(|name| self.providers.iter().find(|p| p.name == *name)).or_else(|| self.providers.iter().find(|p| p.ready()))?;
        provider.used.map(|used| self.meter(used))
    }

    // ---------- drawing ----------

    /// A Waffle meter `size` px square.
    fn mini_waffle(meter: Meter, size: f32, t: &Waffle) -> Div {
        div().size(px(size)).flex_none().overflow_hidden().child(waffle_meter(meter, size / SIDE as f32, false, t))
    }

    /// The sessions glyph: a 14 × 12 window with a rule 3 px in.
    fn sessions_glyph(t: &Waffle) -> Div {
        div().relative().flex_none().w(px(14.0)).h(px(12.0)).border(px(1.5)).border_color(t.ink).rounded(px(2.0))
            .child(div().absolute().left(px(1.5)).top_0().bottom_0().w(px(1.5)).bg(t.ink))
    }

    /// A 36 px square button with a rule border.
    fn icon_box(id: &'static str, child: impl IntoElement, t: &Waffle) -> gpui::Stateful<Div> {
        div().id(id).flex().flex_none().items_center().justify_center().size(px(36.0)).border_w(1.0).border_color(t.rule).rounded(px(6.0)).cursor_pointer().child(child)
    }

    fn sessions_button(&self, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        Self::icon_box("chat-sessions", Self::sessions_glyph(t), t)
            .on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Sessions), cx)))
    }

    /// The compact top bar: Sessions, the title on one line, Usage; as tall as the header.
    fn top_bar(&self, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let usage = Self::icon_box("chat-usage", div().children(self.session_meter().map(|m| Self::mini_waffle(m, 16.0, t))), t)
            .on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Usage), cx)));
        div().flex().flex_none().items_center().gap(px(12.0)).h(px(layout.header)).px(px(12.0)).border_b_w(1.0).border_color(t.rule)
            .child(self.sessions_button(t, cx))
            .child(
                div().id("chat-title").flex().flex_1().min_w_0().justify_center().items_baseline().gap(px(6.0))
                    .child(div().min_w_0().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).truncate().child(SharedString::from(self.transcript.title().to_owned())))
                    .children(self.turn_outline.as_ref().map(|outline| {
                        let open = self.overlay == Some(Overlay::Turns);
                        div().flex_none().text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().child(SharedString::from(format!("{} {}", outline.chip(self.current_turn()), if open { "▴" } else { "▾" })))
                    }))
                    .when(self.turn_outline.is_some(), |title| {
                        title.cursor_pointer().on_click(cx.listener(|screen, _, _, cx| screen.show(if screen.overlay == Some(Overlay::Turns) { None } else { Some(Overlay::Turns) }, cx)))
                    }),
            )
            .child(usage)
    }

    /// The head over the turns: the title in serif (two lines at most), then "Started … · n
    /// turns" at wide and up; at medium the Sessions button before it.
    fn head(&self, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let meta = (!layout.short && layout.class >= waffle::fluid::Class::Wide).then(|| self.transcript.meta(self.h24)).flatten();
        let meta = meta.map(|meta| if self.ports.worktree.view().is_some_and(|view| !matches!(view.phase, changes::domain::worktree::Phase::Folder { .. } | changes::domain::worktree::Phase::NoGit)) { format!("{meta} · own worktree") } else { meta });
        let size = layout.title;
        div().flex().flex_none().items_center().gap(px(12.0)).when(layout.short, |h| h.pb(px(8.0)))
            .when(layout.class == waffle::fluid::Class::Medium, |h| h.child(self.sessions_button(t, cx)))
            .child(
                div().flex().flex_col().flex_1().min_w_0().gap(px(4.0))
                    .child(serif(SharedString::from(self.transcript.title().to_owned()), size, (size * 1.1).round()).line_clamp(2))
                    .children(meta.map(|meta| div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child(meta)))
                    .children(self.turn_outline.as_ref().filter(|_| layout.class == waffle::fluid::Class::Medium).map(|outline| {
                        div().id("chat-turns").text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).cursor_pointer().child(SharedString::from(format!("{} ▾", outline.title_line(self.current_turn()))))
                            .on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Turns), cx)))
                    })),
            )
    }

    /// What sits at the bottom of the column: the agent's suggested replies, then the approval
    /// card while a command waits, else the composer.
    fn bottom(&self, composer: &Entity<Composer>, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let suggestions = self.transcript.suggestions().iter().enumerate().map(|(i, s)| {
            div().id(("chat-suggestion", i)).flex().flex_none().self_start().items_center().h(px(28.0)).px(px(12.0)).rounded(px(14.0)).border_w(1.0).border_color(t.rule).text_size(px(13.0)).text_color(t.muted).cursor_pointer().child(SharedString::from(s.to_string()))
        });
        let queued: Vec<notices::Queued> = self
            .transcript
            .queued()
            .enumerate()
            .map(|(i, m)| notices::Queued::with_files(m.text.to_string(), self.transcript.queued_files(i + 1).iter().map(|f| &*f.name)))
            .collect();
        let queue = (!queued.is_empty()).then(|| {
            let press = |position: usize, what: QueueAction| -> super::notices::OnPress {
                Box::new(cx.listener(move |screen, _: &gpui::ClickEvent, window, cx| screen.take_back(position + 1, what == QueueAction::Edit, window, cx)))
            };
            queue_list(queue_title(queued.len()), &queued, layout.compact(), t, &press)
        });
        // At its limit: the banner over the box, unless the turn's own card says so already.
        let no_room = self.transcript.turns().last().and_then(|turn| turn.reply.as_ref()).is_some_and(|reply| matches!(reply.state, ReplyState::Done(Outcome::LimitHit { .. })));
        let limit = self.limit.as_ref().filter(|_| !no_room).map(|banner| {
            notices::banner("limit-banner", banner, t).id("chat-limit").cursor_pointer().on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Usage), cx)))
        });
        let send_error = self.send_error.as_ref().map(|banner| {
            notices::banner("send-error", banner, t).id("chat-send-error").cursor_pointer().on_click(cx.listener(|screen, _, window, cx| {
                if screen.send_error.as_ref().and_then(|b| b.action.as_ref()).is_some_and(|a| a.act == outcomes::Act::ChooseFolder) {
                    screen.open_folder(window, cx);
                } else {
                    screen.retry_send(window, cx);
                }
            }))
        });
        let gone = self.ports.worktree.gone().map(|text| notices::banner("worktree-gone", &Banner { mark: "■", tone: outcomes::Tone::Quiet, text, action: None }, t));
        let error = self.wt.error.of(self.transcript.head().id).map(|banner| notices::banner("worktree-error", banner, t));
        let action: AnyElement = if let Some(bar) = self.rewind_bar(layout.compact(), t, cx) {
            bar
        } else if let Some(question) = self.question.as_ref().filter(|_| self.asked.is_some()) {
            question.clone().into_any_element()
        } else {
            match self.approval() {
                Some(card) => {
                    let on_answer: super::approval::OnAnswer<Self> = Rc::new(|screen, answer, window, cx| screen.decide(answer, window, cx));
                    // It unrolls up out of the box (Motion: the approval panel on spring-heavy).
                    let card = approval_card(&card, layout.compact(), Some(&self.approval_focus), on_answer, t, cx);
                    waffle::motion::Arrive::arrive(card, "approval-enter", waffle::motion::Enter::Panel).into_any_element()
                }
                None => match self.publishing.as_ref().filter(|p| p.read(cx).has_card()) {
                    Some(card) => card.clone().into_any_element(),
                    None => composer.clone().into_any_element(),
                },
            }
        };
        // A notice over the box rises into place, as a menu above it does.
        fn rise<E: gpui::Styled + IntoElement + 'static>(notice: E, id: &'static str) -> gpui::AnimationElement<E> {
            waffle::motion::Arrive::arrive(notice, id, waffle::motion::Enter::Menu { from_above: false })
        }
        let limit = limit.map(|notice| rise(notice, "chat-limit-enter"));
        let send_error = send_error.map(|notice| rise(notice, "chat-send-error-enter"));
        let gone = gone.map(|notice| rise(notice, "worktree-gone-enter"));
        let error = error.map(|notice| rise(notice, "worktree-error-enter"));
        div().flex().flex_col().flex_none().gap(px(10.0)).when(layout.compact(), |b| b.px(px(12.0)).pb(px(12.0))).children(suggestions).children(queue).children(limit).children(send_error).children(gone).children(error).child(action)
    }

    /// The conversation: head, turns and bottom in the reading column, centred.
    fn conversation(&mut self, composer: &Entity<Composer>, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        self.row_gap = conversation::row_gap(layout);
        let marks = self.wt_marks(cx);
        let (model, rows) = self.conversation_model(layout.measure < NARROW_UNDER, &marks, cx);
        if let Some(turn) = self.scroll_to_turn.take() {
            let cut = self.built.as_ref().and_then(|built| built.rows.iter().position(|row| *row == Row::Cut(turn)));
            if let Some(ix) = cut.or_else(|| self.ask_row(turn)) {
                // The turn before the rewind point stays in view above it.
                let ix = if cut.is_some() { ix.saturating_sub(1) } else { ix };
                self.list.scroll_to(gpui::ListOffset { item_ix: ix, offset_in_item: px(if cut.is_some() { 38.0 } else if self.wt.tools.is_some() { 0.0 } else { self.row_gap }) });
            }
        }
        let following = self.list.is_following_tail();
        self.unseen.note(following, false);
        self.load_looks(&model, cx);
        let this = cx.entity().downgrade();
        let aside = cx.entity().downgrade();
        let view = conversation::View {
            media: self.media_ctx(cx),
            unfolded: Rc::clone(&self.unfolded),
            arrivals: Rc::clone(&self.arrivals),
            on_thoughts: Rc::new(move |turn, _, cx| {
                let _ = this.update(cx, |screen, cx| screen.toggle_thoughts(turn, cx));
            }),
            asides: Rc::clone(&self.wt.asides),
            on_aside: Rc::new(move |turn, _, cx| {
                let _ = aside.update(cx, |screen, cx| screen.toggle_aside(turn, cx));
            }),
            on_offer: Self::on_offer(cx),
            on_turn: Self::on_turn(cx),
            on_status: Self::on_status(cx),
            marks: Rc::new(marks),
            on_compacted: Self::on_compacted(cx),
            on_suggestion: Self::on_suggestion(cx),
        };
        let jump = (!following && !self.transcript.is_empty()).then(|| self.jump_button(t, cx));
        let mut turns = conversation::turns(&model, &rows, &self.list, &view, layout, t).children(jump);
        if self.loading {
            let opening = super::notices::opening(crate::domain::outcomes::opening(LOADING_TITLE), crate::domain::outcomes::reading(LOADING_TURNS), t);
            turns = div().flex().flex_col().justify_end().flex_1().min_h_0().when(layout.compact(), |c| c.px(px(16.0))).child(opening);
        }
        let empty = self.transcript.is_empty();
        let (outline, current) = (self.turn_outline.clone(), self.current_turn());
        self.outline.update(cx, |view, cx| view.set(outline.clone(), current, cx));
        self.outline_sheet.update(cx, |view, cx| view.set(outline, current, cx));
        let acts = self.outline_acts(cx);
        self.outline.update(cx, |view, cx| view.set_acts(acts.clone(), cx));
        self.outline_sheet.update(cx, |view, cx| view.set_acts(acts, cx));
        let rail = (layout.class >= waffle::fluid::Class::Wide && self.turn_outline.is_some()).then(|| rail_frame(&self.outline, self.outline.read(cx).is_open()));
        if layout.compact() {
            return div().flex().flex_col().flex_1().min_h_0().w_full().child(turns).child(self.bottom(composer, layout, t, cx));
        }
        let (top, bottom) = match (layout.short, layout.class) {
            (true, _) => (12.0, 8.0),
            (false, waffle::fluid::Class::Medium) => (20.0, 16.0),
            _ => (28.0, 16.0),
        };
        div().flex().flex_col().items_center().flex_1().min_h_0().w_full().pt(px(top)).pb(px(bottom)).px(px(layout.pad)).child(
            div().flex().flex_col().flex_1().min_h_0().w_full().max_w(px(crate::domain::layout::READING_MAX))
                .when(!empty || self.loading, |c| c.child(self.head(layout, t, cx)))
                .child(turns.mt(px(12.0)))
                .child(self.bottom(composer, layout, t, cx)),
        ).children(rail)
    }

    /// The wide icon column: Sessions, New, Search.
    fn icon_column(&self, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let slot = |id: &'static str| div().id(id).flex().items_center().justify_center().size(px(32.0)).rounded(px(6.0)).cursor_pointer();
        div().flex().flex_col().items_center().gap(px(8.0)).pt(px(if layout.short { 10.0 } else { 20.0 }))
            .child(slot("chat-icon-sessions").child(Self::sessions_glyph(t)).on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Sessions), cx))))
            .child(
                slot("chat-icon-new").border_w(1.0).border_color(t.faint).text_size(px(20.0)).font_weight(FontWeight::LIGHT).child("+")
                    .on_click(cx.listener(|screen, _, _, cx| screen.new_session(cx))),
            )
            .child(slot("chat-icon-search").child(search_glyph(t)).on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Search), cx))))
    }

    /// The rail's column: padding 28 24 (14 short), its sections 28 apart (16 short).
    /// `first` goes above the sections (the side chat's line while it is closed).
    /// The rail scrolls on its own, so the providers under the fold can be reached.
    fn rail(&self, layout: &ChatLayout, first: Option<AnyElement>, t: &Waffle, window: &mut Window, cx: &mut App) -> gpui::Stateful<Div> {
        let short = layout.short;
        let column = div().flex().flex_col().py(px(if short { 14.0 } else { 28.0 })).px(px(24.0)).gap(px(if short { 16.0 } else { 28.0 }))
            .children(first)
            .children(usage_sections(&self.summary, layout.rail_waffle(), Some(self.routing_block(short, "rail-routing", t, window, cx)), self.work(t, cx), self.turn_block(short, t, window, cx), t));
        div().id("chat-rail").size_full().overflow_y_scroll().child(column)
    }

    /// The medium strip: the first three providers' mini waffles with their share and name;
    /// pressing it opens the rail over the conversation.
    fn strip(&self, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let shown: Vec<&ProviderRoom> = self.providers.iter().filter(|p| p.used.is_some()).take(3).collect();
        let more = self.providers.len().saturating_sub(shown.len());
        let short = layout.short;
        div().id("chat-strip").flex().flex_col().items_center().size_full().overflow_hidden().gap(px(if short { 10.0 } else { 16.0 })).pt(px(if short { 12.0 } else { 20.0 })).cursor_pointer()
            .on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Usage), cx)))
            .children(shown.into_iter().map(|p| {
                let used = p.used.unwrap_or(0);
                div().flex().flex_col().items_center().gap(px(3.0))
                    .child(Self::mini_waffle(self.meter(used), 32.0, t))
                    .child(div().text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(format!("{used}%")))
                    .when(!short, |c| c.child(div().text_size(px(10.0)).line_height(px(13.0)).text_color(t.muted).child(room::strip_name(&p.name))))
            }))
            .when(more > 0, |s| s.child(div().text_size(px(10.0)).line_height(px(13.0)).text_color(t.faint).child(format!("+{more}"))))
    }

    /// The window draws the screen's drawers and sheets above its own header, from
    /// [`Self::lifted`]; until it says so the screen draws them over itself.
    pub fn lift(&mut self) {
        self.lifted = true;
    }

    /// The screen's layout at the window's size.
    fn layout_in(&self, window: &Window) -> ChatLayout {
        let size = waffle::viewport(window);
        self.with_pane(self.split.layout(Viewport::new(f32::from(size.width), f32::from(size.height))))
    }

    /// Whether the open drawer or sheet goes to the window's layer: under the wide classes they
    /// cover the window's header, as the design draws them.
    fn lifts_overlay(&self, layout: &ChatLayout) -> bool {
        self.lifted && matches!(self.overlay, Some(Overlay::Sessions | Overlay::Search | Overlay::Usage)) && layout.class < waffle::fluid::Class::Wide
    }

    /// What the screen asks the window to draw above its header: the open drawer or sheet (the
    /// sessions drawer, the usage sheet or rail overlay), then the folder picker and model
    /// picker when they are sheets. Each draws itself full window; the window only stacks them.
    pub fn lifted(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut layer = Vec::new();
        if !self.lifted {
            return layer;
        }
        let layout = self.layout_in(window);
        let t = Waffle::for_window(self.mode, window);
        if self.lifts_overlay(&layout) {
            if let Some(sessions) = self.parts.as_ref().map(|parts| parts.sessions.clone()) {
                layer.extend(self.overlay(&sessions, &layout, &t, window, cx));
            }
        }
        layer.extend(self.folder.iter().filter(|folder| folder.read(cx).on_sheet()).map(|folder| folder.clone().into_any_element()));
        layer.extend(self.models.iter().filter(|menu| menu.read(cx).on_sheet()).map(|menu| menu.clone().into_any_element()));
        layer.extend(self.rail_slot_sheet(&layout, &t, window, cx));
        layer.extend(self.media_layer(true, window, cx));
        layer
    }

    /// What is open over the screen, if anything.
    fn overlay(&self, sessions: &Entity<SessionsPanel>, layout: &ChatLayout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut leave = self.leaving.get();
        let drawn = leave.frame(self.overlay, std::time::Instant::now(), cx.reduce_motion());
        self.leaving.set(leave);
        let (overlay, leaving) = drawn?;
        let drawn = self.overlay_of(overlay, sessions, layout, t, window, cx)?;
        Some(match leaving {
            None => drawn,
            Some(p) => {
                window.request_animation_frame();
                div().absolute().inset_0().opacity(waffle::motion::exit_opacity(p)).child(drawn).into_any_element()
            }
        })
    }

    /// `overlay` drawn over the screen.
    fn overlay_of(&self, overlay: Overlay, sessions: &Entity<SessionsPanel>, layout: &ChatLayout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let close: super::split::Close = {
            let this = cx.entity().downgrade();
            Rc::new(move |_, cx: &mut App| {
                let _ = this.update(cx, |screen, cx| screen.show(None, cx));
            })
        };
        match overlay {
            Overlay::Sessions | Overlay::Search => Some(sessions.clone().into_any_element()),
            Overlay::Turns => Some(outline_sheet(self.outline_sheet.clone(), if layout.compact() { layout.header } else { 0.0 }, Rc::clone(&close), t)),
            Overlay::Usage if layout.compact() => Some(usage_sheet(&self.summary, Some(self.routing_block(layout.short, "sheet-routing", t, window, cx)), self.work(t, cx), layout, close, t).into_any_element()),
            Overlay::Usage => {
                let body = div().flex().flex_col().gap(px(24.0)).children(usage_sections(&self.summary, layout.overlay_waffle(), Some(self.routing_block(layout.short, "overlay-routing", t, window, cx)), self.work(t, cx), self.turn_block(layout.short, t, window, cx), t));
                let sheet = super::notices::overlay_sheet("This session", (layout.width - 56.0).min(340.0), body, Some(close), t);
                Some(div().id("chat-rail-overlay").absolute().inset_0().child(sheet).into_any_element())
            }
        }
    }
}

/// The session the "Loading" frames are opening.
const LOADING_TITLE: &str = "Fix flaky watch test on macOS";

/// How many turns it reads.
const LOADING_TURNS: usize = 18;

/// The last part of a folder path ("jev-switch" for "~/src/jev-switch").
fn folder_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

/// The search glyph: a 9 px ring and its handle.
fn search_glyph(t: &Waffle) -> Div {
    div().relative().flex_none().size(px(14.0))
        .child(div().absolute().left_0().top_0().size(px(9.0)).border(px(1.5)).border_color(t.ink).rounded(px(6.0)))
        .child(div().absolute().left(px(8.0)).top(px(10.0)).w(px(5.0)).h(px(1.5)).bg(t.ink))
}

impl Focusable for ChatScreen {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ChatScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let layout = self.layout_in(window);
        // Each component hears about a change of its own model only.
        let (composer, sessions) = self.parts(window, cx);
        if let Some(text) = self.opened_draft.take() {
            composer.update(cx, |composer, cx| composer.set_draft(&text, window, cx));
        }
        if let Some(sources) = self.opened_attachments.take() {
            composer.update(cx, |composer, cx| {
                composer.clear_attachments(cx);
                composer.restore_attachments(&sources, cx);
            });
        }
        if !self.switch_pending() {
            if let Some(draft) = self.held_send.take() {
                self.send_draft(self.transcript.head().id, draft, window, cx);
            }
        }
        if let Some(publishing) = self.publishing.clone().filter(|p| p.read(cx).wants_begin()) {
            publishing.update(cx, |publishing, cx| publishing.begin(window, cx));
        }
        if let Some(text) = self.publish_send.take() {
            // Sent as its own message without disturbing pending attachments or draft in the box
            // (unless the box holds that exact failed message being retried).
            let typed = composer.read(cx).draft(cx).to_owned();
            if typed.trim() == text.trim() {
                composer.update(cx, |composer, cx| composer.set_draft("", window, cx));
            }
            let draft = crate::application::ports::Draft {
                text: crate::domain::transcript::Text::from(text.trim_end()),
                mode: self.turn_mode(),
                pin: self.pin.clone(),
                orchestrate: self.orchestrate,
                attachments: Vec::new(),
            };
            self.send_draft(self.transcript.head().id, draft, window, cx);
        }
        let model = self.composer_model(&layout);
        if *composer.read(cx).model() != model {
            composer.update(cx, |c, cx| c.set_model(model, cx));
        }
        let chrome = match (layout.sessions, self.overlay) {
            (Sessions::Column(width), _) => Chrome::Column { width, short: layout.short },
            (_, Some(Overlay::Search)) if layout.compact() => Chrome::Sheet,
            _ => Chrome::Drawer { width: drawer_width(layout.width, layout.compact()) },
        };
        sessions.update(cx, |panel, cx| panel.set_chrome(chrome, cx));
        self.sessions_in_column = matches!(layout.sessions, Sessions::Column(_));

        // Files hovering: the drop target in the box and the veil over the turns; both go
        // when the drag ends. A sample's drag stays.
        if composer.read(cx).incoming().is_some() && !self.drag_held && !cx.has_active_drag() {
            composer.update(cx, |c, cx| c.end_drag(cx));
        }
        let dragging = composer.read(cx).incoming().is_some();
        self.sync_question(layout.compact(), window, cx);
        if self.question.is_none() && self.approval().is_some() {
            if !self.card_focused {
                window.focus(&self.approval_focus, cx);
                self.card_focused = true;
            }
        } else {
            self.card_focused = false;
        }
        // The merge sheet and the rewind bar answer keys of their own: the screen holds focus.
        if (self.merging() || self.wt.rewinding.is_some()) && !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        // An open drawer takes typing into its search; a closed one gives focus back.
        match (self.overlay, self.drawer_focused) {
            (Some(Overlay::Sessions | Overlay::Search), false) => {
                window.focus(&sessions.focus_handle(cx), cx);
                self.drawer_focused = true;
            }
            (Some(Overlay::Sessions | Overlay::Search), true) => {}
            (_, true) => {
                self.drawer_focused = false;
                window.focus(&composer.focus_handle(cx), cx);
            }
            _ => {}
        }
        if let Some(folder) = &self.folder {
            let folder_chrome = if layout.compact() { FolderChrome::Sheet { top: 56.0 } } else { FolderChrome::Popover { top: 140.0, right: 24.0 } };
            folder.update(cx, |picker, cx| picker.set_chrome(folder_chrome, cx));
        }
        // Focus left on the screen or the window behind it (a card answered, a sheet or a
        // menu closed) belongs in the box too.
        let stray = window.focused(cx).is_none_or(|f| f == self.focus || f.contains(&self.focus, window));
        let held_elsewhere = self.merging()
            || self.wt.rewinding.is_some()
            || self.wt.removing.is_some()
            || self.overlay.is_some()
            || self.question.is_some()
            || self.approval().is_some()
            || self.models.is_some()
            || self.folder.is_some()
            || self.media.is_open()
            || self.publishing.as_ref().is_some_and(|p| p.read(cx).has_card() || p.read(cx).has_confirm())
            || (self.slot_open(cx) && !stray)
            || (self.dock.is_some() && !stray);
        if crate::domain::composer::keys_to_box(self.keys_to_box || stray, held_elsewhere) {
            self.keys_to_box = false;
            if !composer.focus_handle(cx).contains_focused(window, cx) {
                window.focus(&composer.focus_handle(cx), cx);
            }
        } else if held_elsewhere {
            self.keys_to_box = false;
        }
        let veil = dragging.then(|| div().absolute().top_0().left_0().right_0().bottom(px(if layout.compact() { 120.0 } else { 144.0 })).child(drop_veil(&Limits::DEFAULT, &t)));
        let conversation = self.conversation(&composer, &layout, &t, cx).relative().children(veil).into_any_element();
        // A turn, a step or a line that just arrived is still rising: draw the next frame.
        if self.arrivals.borrow().moving(std::time::Instant::now()) {
            window.request_animation_frame();
        }
        let conversation = match self.dock.clone() {
            // Medium and compact: a sheet over the conversation. Wider: docked under it.
            Some(dock) if layout.class < waffle::fluid::Class::Wide => div().relative().flex().flex_col().flex_1().min_h_0().w_full().child(conversation).child(div().absolute().inset_0().child(dock)).into_any_element(),
            Some(dock) => div().flex().flex_col().flex_1().min_h_0().w_full().child(div().flex().flex_col().flex_1().min_h_0().child(conversation)).child(dock).into_any_element(),
            None => conversation,
        };
        let overlay = if self.lifts_overlay(&layout) { None } else { self.overlay(&sessions, &layout, &t, window, cx) };
        let media = self.media_layer(false, window, cx);
        let sessions = match layout.sessions {
            // Cached: it draws again only when it changes, not on every key typed in the box,
            // so a long list of sessions costs nothing while you type.
            Sessions::Column(_) => Some(sessions.cached(gpui::StyleRefinement::default().size_full()).into_any_element()),
            Sessions::Icons => Some(self.icon_column(&layout, &t, cx).into_any_element()),
            Sessions::Drawer(_) => None,
        };
        let slot = self.rail_slot_column(&layout, window, cx);
        let side_line = self.side_rail_line(&t, cx);
        let rail = match layout.rail {
            _ if self.side_page.is_some() => None,
            _ if slot.is_some() => slot,
            Rail::Column(_) => Some(self.rail(&layout, side_line, &t, window, cx).into_any_element()),
            Rail::Strip => Some(self.strip(&layout, &t, cx).into_any_element()),
            Rail::Folded | Rail::Sheet | Rail::Side(_) => None,
        };
        let conversation = match self.side_page.clone() {
            Some(page) => div().flex().flex_col().flex_1().min_h_0().min_w_0().size_full().child(page).into_any_element(),
            None => conversation,
        };
        let row = self.split.row(&layout, sessions, conversation, rail, &t, cx);
        let (over, dropped) = (composer.clone(), composer.clone());
        let (screen_over, screen_drop) = (cx.entity().downgrade(), cx.entity().downgrade());
        accept_files(
            div().key_context(self.key_contexts().as_str()),
            move |paths, _, cx| {
                if over.update(cx, |c, cx| c.drag_over(paths, cx)) {
                    let _ = screen_over.update(cx, |_, cx| cx.notify());
                }
            },
            move |paths, window, cx| {
                dropped.update(cx, |c, cx| {
                    c.end_drag(cx);
                    c.add_paths(paths, cx);
                });
                window.focus(&dropped.focus_handle(cx), cx);
                let _ = screen_drop.update(cx, |_, cx| cx.notify());
            },
        )
            .track_focus(&self.focus)
            .capture_any_mouse_down(cx.listener(|screen, _, _, _| screen.wt.menu_press.began()))
            .on_action(cx.listener(|screen, _: &super::keys::AttachFiles, window, cx| screen.attach_files(window, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::ChooseModel, window, cx| screen.open_models(window, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::StopTurn, _, cx| screen.stop_turn(cx)))
            .on_action(cx.listener(|screen, _: &super::keys::transcript::PreviousTurn, _, cx| screen.step_turn(false, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::transcript::NextTurn, _, cx| screen.step_turn(true, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::side::ToggleSideChat, window, cx| screen.toggle_side_chat(window, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::Dictate, window, cx| {
                if let Some(composer) = screen.parts.as_ref().map(|parts| parts.composer.clone()) {
                    composer.update(cx, |composer, cx| composer.toggle_dictation(window, cx));
                }
            }))
            .on_action(cx.listener(|screen, _: &super::keys::EditLast, window, cx| {
                // Only from the message box: elsewhere ↑ belongs to whatever has focus.
                let in_box = screen.parts.as_ref().is_some_and(|parts| parts.composer.focus_handle(cx).contains_focused(window, cx));
                let empty = screen.parts.as_ref().is_some_and(|parts| parts.composer.read(cx).draft(cx).is_empty());
                if in_box && empty {
                    screen.recall_last(window, cx);
                }
            }))
            .on_action(cx.listener(|screen, _: &super::keys::worktree::ReviewChanges, _, cx| screen.open_changes(cx)))
            .on_action(cx.listener(|screen, _: &super::keys::worktree::ForkSession, _, cx| screen.fork_from(None, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::worktree::MergeIntoBase, window, cx| screen.open_merge(window, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::worktree::UpdateFromBase, _, cx| screen.update_from_base(cx)))
            .on_action(cx.listener(|screen, _: &super::keys::worktree::RemoveWorktree, _, cx| screen.menu_item(changes::domain::worktree::MenuAction::RemoveWorktree, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::worktree::OpenWorktree, _, cx| screen.menu_item(changes::domain::worktree::MenuAction::OpenInFiles, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::worktree::CopyWorktreePath, _, cx| screen.menu_item(changes::domain::worktree::MenuAction::CopyPath, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::worktree::RenameBranch, _, cx| screen.menu_item(changes::domain::worktree::MenuAction::RenameBranch, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::turns::RewindHere, window, cx| {
                let turn = screen.key_turn(window, cx);
                screen.begin_rewind(turn, cx);
            }))
            .on_action(cx.listener(|screen, _: &super::keys::turns::ForkHere, window, cx| {
                let turn = screen.key_turn(window, cx);
                screen.fork_from(Some(turn), cx);
            }))
            .on_action(cx.listener(|screen, _: &super::keys::turns::UndoEdits, _, cx| screen.undo_edits(cx)))
            .on_action(cx.listener(|screen, _: &super::keys::turns::RestoreTurns, _, cx| screen.restore_turns(cx)))
            .on_action(cx.listener(|screen, _: &super::keys::merge::PickMerge, _, cx| screen.merge_act(changes::interface::merge_sheet::Act::Pick(changes::domain::worktree::MergeChoice::Merge), cx)))
            .on_action(cx.listener(|screen, _: &super::keys::merge::PickChanges, _, cx| screen.merge_act(changes::interface::merge_sheet::Act::Pick(changes::domain::worktree::MergeChoice::ChangesOnly), cx)))
            .on_action(cx.listener(|screen, _: &super::keys::merge::PickPullRequest, _, cx| screen.merge_act(changes::interface::merge_sheet::Act::Pick(changes::domain::worktree::MergeChoice::PullRequest), cx)))
            .on_action(cx.listener(|screen, _: &super::keys::merge::ToggleRemove, _, cx| screen.merge_act(changes::interface::merge_sheet::Act::Remove, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::merge::Run, _, cx| screen.merge_run(cx)))
            .on_action(cx.listener(|screen, _: &super::keys::merge::Cancel, _, cx| screen.merge_act(changes::interface::merge_sheet::Act::Cancel, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::rewind::Go, window, cx| screen.rewind_now(window, cx)))
            .on_action(cx.listener(|screen, _: &super::keys::rewind::Fork, _, cx| screen.fork_open_bar(cx)))
            .on_action(cx.listener(|screen, _: &super::keys::rewind::Cancel, window, cx| screen.cancel_bar(window, cx)))
            .on_key_down(cx.listener(|screen, event: &KeyDownEvent, window, cx| {
                if super::composer::is_paste_shortcut(&event.keystroke, cx)
                    && screen.folder.is_none()
                    && screen.models.is_none()
                    && screen.question.is_none()
                    && screen.overlay.is_none()
                    && !screen.media.is_open()
                {
                    if let Some((composer, sessions)) = screen.parts.as_ref().map(|p| (p.composer.clone(), p.sessions.clone())) {
                        let in_box = composer.focus_handle(cx).contains_focused(window, cx);
                        let in_sessions = sessions.focus_handle(cx).contains_focused(window, cx);
                        if !in_box && !in_sessions && composer.update(cx, |c, cx| c.paste_from_shortcut(cx)) {
                            window.focus(&composer.focus_handle(cx), cx);
                            cx.stop_propagation();
                            return;
                        }
                    }
                }
                if event.keystroke.key == "o" && event.keystroke.modifiers.secondary(cx) && screen.folder.is_none() {
                    screen.open_folder(window, cx);
                    cx.stop_propagation();
                }
                if event.keystroke.key == "escape" && screen.wt.removing.is_some() {
                    screen.cancel_remove(cx);
                    cx.stop_propagation();
                    return;
                }
                // Escape closes the folder picker wherever the focus went inside it.
                if event.keystroke.key == "escape" && screen.folder.is_some() {
                    screen.close_folder(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if event.keystroke.key == "escape" && screen.overlay.is_some() {
                    screen.show(None, cx);
                    cx.stop_propagation();
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(t.paper)
            .text_color(t.ink)
            .when(layout.compact(), |s| s.child(self.top_bar(&layout, &t, cx)))
            .child(row)
            .children(overlay)
            .children(if self.lifted { None } else { self.rail_slot_sheet(&layout, &t, window, cx) })
            .children(self.merge_overlay(&layout, &t, cx))
            .children(self.removal_overlay(layout.compact(), &t, cx))
            .children(self.publishing.as_ref().and_then(|p| Publishing::merge_dialog(p, layout.compact(), &t, cx)))
            .children(self.folder.clone().filter(|folder| !(self.lifted && folder.read(cx).on_sheet())))
            .children(self.models.clone().filter(|menu| !(self.lifted && menu.read(cx).on_sheet())))
            .children(media)
    }
}
