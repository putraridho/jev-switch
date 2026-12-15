//! Interactive live GPUI rendering, keyboard/IME input and click handlers for Turnout.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{
    actions, canvas, div, point, prelude::*, px, AnimationExt, AnyElement, App, Bounds, ClipboardItem, Context,
    CursorStyle, Div, ElementInputHandler, EntityInputHandler, ExternalPaths, FocusHandle, Focusable, FontWeight,
    KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Pixels, Point,
    ScrollHandle, SharedString, UTF16Selection, Window,
};
use jev_chat_core::ipc::{ChatAttachment, ChatDecision, ChatMode, ChatPin, ChatRole, ChatSessionState};
use jev_usage_core::ipc::ProviderKey;
use turnout_conversation::domain::{
    format_session_markdown, is_long_paste, CommandMenuEntry, CommandMenuModel, ComposerSpec, ConversationItem,
    TurnBlock, VerifyMode, MAX_ATTACHMENTS,
};
use turnout_conversation::infrastructure::{center_from_session_state_revealed, composer_attachments_from_staged};
use turnout_conversation::interface::composer::render_composer_attachment;
use turnout_conversation::interface::turns::{render_conversation_interactive_for_chat, TurnActionHandlers};
use turnout_details::domain::{DetailsSidebar, DiffFile, DiffItem, DiffLineKind, FileStatus, ReviewChangesModel, UsageEntry};
use turnout_details::render_provider_usage;
use turnout_kit::interface::parts::{
    brand_mark, button, code_span, diff_counts, enter_animation, icon_button, kbd, menu_box, menu_divider, menu_item,
    overlay, pulsing_status_dot, section_header, smooth_transition, status_dot, switch_pill, turnout_icon, usage_ring,
    vertical_scrollbar, MenuRowSpec,
};
use turnout_kit::{ButtonVariant, IconName, Palette, ProviderMark, Spacing, Status, TextSize, ThemeMode, MONO, SANS, SERIF};
use turnout_sessions::domain::SessionsSidebar;
use turnout_settings::domain::{ReleaseEntry, SettingsSection, SettingsWindowModel};
use turnout_settings::infrastructure::live_changelog_releases;

use crate::domain::cursor::{
    line_end_at, line_start_at, move_line_down, move_line_up, next_char_boundary, next_paragraph_boundary,
    next_word_boundary, prev_char_boundary, prev_paragraph_boundary, prev_word_boundary,
};
use crate::domain::ScreenSlug;
use crate::infrastructure::clipboard::{
    classify_clipboard_item, normalize_clipboard_image, read_os_file_clipboard, ClipboardPaste,
};
use crate::infrastructure::{
    load_prefs, open_in_terminal, restore_files_to_head, save_prefs, write_markdown_file, LiveHandle, TurnoutPrefs,
    WorkspaceDiff,
};
use crate::interface::{render_design_screen, TurnoutShell};

#[allow(missing_docs)]
mod keys {
    use super::actions;
    actions!(
        turnout,
        [
            Quit,
            ToggleLeft,
            ToggleRight,
            NewSession,
            OpenCommands,
            OpenSettings,
            OpenChanges,
            Backspace,
            DeleteWordBack,
            DeleteWordForward,
            DeleteLineBack,
            DeleteLineForward,
            Delete,
            MoveLeft,
            MoveRight,
            MoveWordLeft,
            MoveWordRight,
            MoveLineStart,
            MoveLineEnd,
            MoveDocStart,
            MoveDocEnd,
            MoveParagraphStart,
            MoveParagraphEnd,
            MoveUp,
            MoveDown,
            SelectLeft,
            SelectRight,
            SelectWordLeft,
            SelectWordRight,
            SelectLineStart,
            SelectLineEnd,
            SelectDocStart,
            SelectDocEnd,
            SelectParagraphStart,
            SelectParagraphEnd,
            SelectUp,
            SelectDown,
            SelectAll,
            Copy,
            Cut,
            Paste,
            Newline,
            Submit,
            ApproveAllow,
            Escape
        ]
    );
}

use keys::{
    ApproveAllow, Backspace, Copy, Cut, Delete, DeleteLineBack, DeleteLineForward, DeleteWordBack, DeleteWordForward,
    Escape, MoveDocEnd, MoveDocStart, MoveDown, MoveLeft, MoveLineEnd, MoveLineStart, MoveParagraphEnd,
    MoveParagraphStart, MoveRight, MoveUp, MoveWordLeft, MoveWordRight, NewSession, Newline, OpenChanges, OpenCommands,
    OpenSettings, Paste, Quit, SelectAll, SelectDocEnd, SelectDocStart, SelectDown, SelectLeft, SelectLineEnd,
    SelectLineStart, SelectParagraphEnd, SelectParagraphStart, SelectRight, SelectUp, SelectWordLeft, SelectWordRight,
    Submit, ToggleLeft, ToggleRight,
};

/// Key context tag for Turnout's main live shell.
pub const KEY_CONTEXT: &str = "TurnoutShell";

/// Registers macOS and cross-platform keyboard shortcuts for the interactive Turnout window.
pub fn bind_keys(cx: &mut App) {
    let ctx = Some(KEY_CONTEXT);
    let mut bindings = vec![
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("cmd-b", ToggleLeft, None),
        KeyBinding::new("ctrl-b", ToggleLeft, None),
        KeyBinding::new("cmd-j", ToggleRight, None),
        KeyBinding::new("ctrl-j", ToggleRight, None),
        KeyBinding::new("cmd-n", NewSession, None),
        KeyBinding::new("ctrl-n", NewSession, None),
        KeyBinding::new("cmd-k", OpenCommands, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("cmd-d", OpenChanges, None),
        KeyBinding::new("ctrl-d", OpenChanges, None),
        KeyBinding::new("cmd-enter", ApproveAllow, None),
        KeyBinding::new("ctrl-enter", ApproveAllow, None),
        KeyBinding::new("backspace", Backspace, ctx),
        KeyBinding::new("shift-backspace", Backspace, ctx),
        KeyBinding::new("alt-backspace", DeleteWordBack, ctx),
        KeyBinding::new("ctrl-backspace", DeleteWordBack, ctx),
        KeyBinding::new("alt-delete", DeleteWordForward, ctx),
        KeyBinding::new("ctrl-delete", DeleteWordForward, ctx),
        KeyBinding::new("cmd-backspace", DeleteLineBack, ctx),
        KeyBinding::new("delete", Delete, ctx),
        KeyBinding::new("left", MoveLeft, ctx),
        KeyBinding::new("right", MoveRight, ctx),
        KeyBinding::new("up", MoveUp, ctx),
        KeyBinding::new("down", MoveDown, ctx),
        KeyBinding::new("shift-left", SelectLeft, ctx),
        KeyBinding::new("shift-right", SelectRight, ctx),
        KeyBinding::new("shift-up", SelectUp, ctx),
        KeyBinding::new("shift-down", SelectDown, ctx),
        KeyBinding::new("alt-left", MoveWordLeft, ctx),
        KeyBinding::new("alt-right", MoveWordRight, ctx),
        KeyBinding::new("alt-shift-left", SelectWordLeft, ctx),
        KeyBinding::new("alt-shift-right", SelectWordRight, ctx),
        KeyBinding::new("ctrl-left", MoveWordLeft, ctx),
        KeyBinding::new("ctrl-right", MoveWordRight, ctx),
        KeyBinding::new("ctrl-shift-left", SelectWordLeft, ctx),
        KeyBinding::new("ctrl-shift-right", SelectWordRight, ctx),
        KeyBinding::new("alt-up", MoveParagraphStart, ctx),
        KeyBinding::new("alt-down", MoveParagraphEnd, ctx),
        KeyBinding::new("alt-shift-up", SelectParagraphStart, ctx),
        KeyBinding::new("alt-shift-down", SelectParagraphEnd, ctx),
        KeyBinding::new("home", MoveLineStart, ctx),
        KeyBinding::new("cmd-left", MoveLineStart, ctx),
        KeyBinding::new("end", MoveLineEnd, ctx),
        KeyBinding::new("cmd-right", MoveLineEnd, ctx),
        KeyBinding::new("shift-home", SelectLineStart, ctx),
        KeyBinding::new("cmd-shift-left", SelectLineStart, ctx),
        KeyBinding::new("shift-end", SelectLineEnd, ctx),
        KeyBinding::new("cmd-shift-right", SelectLineEnd, ctx),
        KeyBinding::new("cmd-up", MoveDocStart, ctx),
        KeyBinding::new("ctrl-home", MoveDocStart, ctx),
        KeyBinding::new("cmd-down", MoveDocEnd, ctx),
        KeyBinding::new("ctrl-end", MoveDocEnd, ctx),
        KeyBinding::new("cmd-shift-up", SelectDocStart, ctx),
        KeyBinding::new("ctrl-shift-home", SelectDocStart, ctx),
        KeyBinding::new("cmd-shift-down", SelectDocEnd, ctx),
        KeyBinding::new("ctrl-shift-end", SelectDocEnd, ctx),
        KeyBinding::new("cmd-a", SelectAll, ctx),
        KeyBinding::new("cmd-c", Copy, ctx),
        KeyBinding::new("ctrl-c", Copy, ctx),
        KeyBinding::new("cmd-x", Cut, ctx),
        KeyBinding::new("ctrl-x", Cut, ctx),
        KeyBinding::new("cmd-v", Paste, ctx),
        KeyBinding::new("ctrl-v", Paste, ctx),
        KeyBinding::new("shift-enter", Newline, ctx),
        KeyBinding::new("alt-enter", Newline, ctx),
        KeyBinding::new("enter", Submit, ctx),
        KeyBinding::new("escape", Escape, None),
    ];
    #[cfg(target_os = "macos")]
    bindings.extend([
        KeyBinding::new("ctrl-a", MoveLineStart, ctx),
        KeyBinding::new("ctrl-e", MoveLineEnd, ctx),
        KeyBinding::new("ctrl-k", DeleteLineForward, ctx),
    ]);
    #[cfg(not(target_os = "macos"))]
    bindings.extend([
        KeyBinding::new("ctrl-a", SelectAll, ctx),
        KeyBinding::new("ctrl-k", OpenCommands, None),
    ]);
    cx.bind_keys(bindings);
}

/// Active sub-view inside the live Turnout window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActiveSurface {
    /// Main three-column coding-agent chat view.
    #[default]
    Chat,
    /// `6.1 · Review changes` unified diff view over the active workspace.
    Changes,
    /// `7.1 / 7.2 · Settings` view (`Appearance` and `What's new`).
    Settings,
    /// Interactive preview of one of the 23 canonical Lunagraph design screens.
    Preview(ScreenSlug),
}

/// Floating popup menu currently open above the live shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenPopup {
    /// `2.1 · Commands` palette (`/` or `⌘K`).
    Commands,
    /// Permission mode picker (`Ask`, `Edit`, `Plan`, `Auto`).
    Mode,
    /// `2.2 · Model, effort and orchestrate` picker.
    Models,
    /// `6.2 · Session actions` overflow menu (`⋯`).
    SessionActions,
}

/// Filter tab at the top of the `Sessions` rail (`Turnout · Effort and orchestrate · 1440`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionFilter {
    /// Every session.
    #[default]
    All,
    /// Sessions currently needing approval or attention.
    NeedsYou,
    /// Sessions belonging to the active folder.
    ThisFolder,
}

/// Active right-hand submenu opened beside the Model picker (`2.2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelSubmenu {
    /// Lists catalog models for the hovered/selected provider.
    Provider(ProviderKey),
    /// Reasoning effort selector (`Low`, `Medium`, `High`, `Max`).
    Effort,
}

/// Active submenu opened beside the Session actions overflow menu (`6.2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionSubmenu {
    /// Post-turn verification policy (`Auto`, `Always`, `Off`).
    Verify,
    /// Tag picker for the active session.
    Tag,
}

/// Which side panel edge is being dragged to resize.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeTarget {
    /// Left `Sessions` rail.
    Left,
    /// Right `Details` or `Changes › Files` rail.
    Right,
    /// Left `Settings` navigation rail.
    SettingsNav,
}

/// Active pointer drag state for resizing a panel.
#[derive(Clone, Copy, Debug)]
pub struct DragResize {
    /// Panel being resized.
    pub target: ResizeTarget,
    /// Pointer x position at drag start.
    pub start_x: f32,
    /// Panel width at drag start.
    pub start_width: f32,
}

const DEFAULT_LEFT_WIDTH: f32 = 256.0;
const DEFAULT_RIGHT_WIDTH: f32 = 296.0;
const DEFAULT_SETTINGS_NAV_WIDTH: f32 = 210.0;

/// Interactive mutable state owned by [`TurnoutShell`] when running in live mode.
pub struct LiveUiState {
    /// Runtime bridge to `jev-chat-io`, `jev-usage-io` and git.
    pub handle: LiveHandle,
    /// Focus handle for the composer and keyboard shortcuts.
    pub focus: FocusHandle,
    /// Latest chat session snapshot.
    pub chat: ChatSessionState,
    /// Latest sessions sidebar model.
    pub sidebar: SessionsSidebar,
    /// Latest details sidebar model.
    pub details: DetailsSidebar,
    /// Latest workspace git diff snapshot.
    pub diff: WorkspaceDiff,
    /// Current composer draft text.
    pub draft: String,
    /// Current caret UTF-8 byte offset inside `draft`.
    pub cursor: usize,
    /// Selection anchor UTF-8 byte offset inside `draft` (equals `cursor` when no selection).
    pub anchor: usize,
    /// Optional IME marked UTF-8 byte range inside `draft`.
    pub marked: Option<Range<usize>>,
    /// Files staged in the composer for the next turn.
    pub staged: Vec<ChatAttachment>,
    /// Whether external files are currently being dragged over the window.
    pub drag_over_files: bool,
    /// Currently displayed surface (`Chat`, `Changes`, `Settings`, or `Preview`).
    pub surface: ActiveSurface,
    /// Currently open popup menu, if any.
    pub popup: Option<OpenPopup>,
    /// Active submenu beside the Model menu, if any.
    pub model_submenu: Option<ModelSubmenu>,
    /// Active submenu beside the Session actions menu, if any.
    pub session_submenu: Option<SessionSubmenu>,
    /// Selected reasoning effort label in the Model menu (`Default`, `Auto`, `Low`, `Medium`, `High`).
    pub effort: &'static str,
    /// Persistent long-running Codex mode (`Work for hours` toggle in Effort submenu).
    pub work_for_hours: bool,
    /// Whether the model's reasoning is shown (`Show the model's reasoning` toggle in Session actions).
    pub show_reasoning: bool,
    /// Post-turn verification policy (`Check each turn's changes` in Session actions).
    pub verify_mode: VerifyMode,
    /// User-renamed session titles keyed by session key.
    pub custom_titles: HashMap<String, String>,
    /// Pinned session keys (`Pin to the top`).
    pub pinned_sessions: HashSet<String>,
    /// User-assigned session tags (`Add a tag`) keyed by session key.
    pub session_tags: HashMap<String, String>,
    /// Archived session keys (`Archive`).
    pub archived_sessions: HashSet<String>,
    /// Turn index whose `Put files back to before this turn` chip is currently hovered.
    pub hovered_rewind: Option<usize>,
    /// Files awaiting confirmation before restoring (`Put files back to before this turn`).
    pub pending_rewind: Option<Vec<String>>,
    /// Brief toast message shown after a session/turn action completes.
    pub toast: Option<SharedString>,
    /// Active filter tab in the left `Sessions` rail.
    pub session_filter: SessionFilter,
    /// Selected index inside the `Commands` menu.
    pub command_index: usize,
    /// Whether the `Usage` section in `Details` is expanded.
    pub usage_open: bool,
    /// Whether the `Workers` section in `Details` is expanded.
    pub workers_open: bool,
    /// Whether the `Files` section in `Details` is expanded.
    pub files_open: bool,
    /// Whether the streaming step bar list is expanded.
    pub steps_open: bool,
    /// Selected section in `Settings`.
    pub settings_section: SettingsSection,
    /// Selected text size in `Settings › Appearance`.
    pub text_size: TextSize,
    /// Selected spacing in `Settings › Appearance`.
    pub spacing: Spacing,
    /// Cached changelog releases for `Settings › What's new`.
    pub releases: Vec<ReleaseEntry>,
    /// Resizable width of the left `Sessions` rail.
    pub left_width: f32,
    /// Resizable width of the right `Details` / `Files` rail.
    pub right_width: f32,
    /// Resizable width of the `Settings` navigation rail.
    pub settings_nav_width: f32,
    /// Currently active panel drag resize, if any.
    pub dragging: Option<DragResize>,
    /// Identifier of the currently hovered interactive control for smooth hover fade-in.
    pub hovered: Option<SharedString>,
    /// Scroll handle for the `Sessions` sidebar list.
    pub sessions_scroll: ScrollHandle,
    /// Scroll handle for the `Details` sidebar.
    pub details_scroll: ScrollHandle,
    /// Scroll handle for the conversation transcript.
    pub transcript_scroll: ScrollHandle,
    /// Scroll handle for the `Commands` palette.
    pub commands_scroll: ScrollHandle,
    /// Scroll handle for the model picker submenu.
    pub model_submenu_scroll: ScrollHandle,
    /// Scroll handle for the `Changes` diff pane.
    pub changes_scroll: ScrollHandle,
    /// Scroll handle for the `Changes › Files` rail.
    pub changes_files_scroll: ScrollHandle,
    /// Scroll handle for `Settings` pages.
    pub settings_scroll: ScrollHandle,
    /// Explicit user expand/collapse overrides per step-bar index (`None` follows each bar's default).
    pub step_overrides: HashMap<usize, bool>,
    /// Keeps the transcript pinned to the post-layout bottom while streaming or after sending.
    pub pin_to_bottom: bool,
    /// Recently copied element key (flashes `Copied ✓` for 1.5 s).
    pub copied_key: Option<SharedString>,
    /// Timestamp when the current in-flight turn began (drives the live elapsed timer).
    pub turn_started_at: Option<Instant>,
    /// Revealed UTF-8 byte length of `chat.streaming_text` for smooth 60 fps streaming interpolation.
    pub revealed_bytes: Cell<usize>,
    /// Timestamp of the last streaming reveal frame step.
    pub last_reveal_at: Cell<Instant>,
}

impl LiveUiState {
    /// Initializes live UI state from a started [`LiveHandle`] and subscribes to live background feeds.
    pub fn new(handle: LiveHandle, window: &mut Window, cx: &mut Context<TurnoutShell>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let prefs = load_prefs();
        let chat = handle.chat_state();
        let initially_busy = chat.busy;
        let diff = handle.read_workspace_diff(&chat.workspace);
        let sidebar = handle.load_sidebar(&chat);
        let details = handle.load_details(true, diff.file_count);
        let releases = live_changelog_releases();

        Self::spawn_chat_listener(&handle, cx);
        Self::spawn_usage_listener(&handle, cx);
        Self::spawn_busy_ticker(cx);

        Self {
            handle,
            focus,
            chat,
            sidebar,
            details,
            diff,
            draft: String::new(),
            cursor: 0,
            anchor: 0,
            marked: None,
            staged: Vec::new(),
            drag_over_files: false,
            surface: ActiveSurface::Chat,
            popup: None,
            model_submenu: None,
            session_submenu: None,
            effort: prefs.effort,
            work_for_hours: prefs.work_for_hours,
            show_reasoning: prefs.show_reasoning,
            verify_mode: prefs.verify_mode,
            custom_titles: HashMap::new(),
            pinned_sessions: HashSet::new(),
            session_tags: HashMap::new(),
            archived_sessions: HashSet::new(),
            hovered_rewind: None,
            pending_rewind: None,
            toast: None,
            session_filter: SessionFilter::All,
            command_index: 0,
            usage_open: true,
            workers_open: false,
            files_open: false,
            steps_open: true,
            settings_section: SettingsSection::Appearance,
            text_size: prefs.text_size,
            spacing: prefs.spacing,
            releases,
            left_width: prefs.left_width,
            right_width: prefs.right_width,
            settings_nav_width: DEFAULT_SETTINGS_NAV_WIDTH,
            dragging: None,
            hovered: None,
            sessions_scroll: ScrollHandle::new(),
            details_scroll: ScrollHandle::new(),
            transcript_scroll: ScrollHandle::new(),
            commands_scroll: ScrollHandle::new(),
            model_submenu_scroll: ScrollHandle::new(),
            changes_scroll: ScrollHandle::new(),
            changes_files_scroll: ScrollHandle::new(),
            settings_scroll: ScrollHandle::new(),
            step_overrides: HashMap::new(),
            pin_to_bottom: true,
            copied_key: None,
            turn_started_at: initially_busy.then(Instant::now),
            revealed_bytes: Cell::new(0),
            last_reveal_at: Cell::new(Instant::now()),
        }
    }

    fn spawn_chat_listener(handle: &LiveHandle, cx: &mut Context<TurnoutShell>) {
        let mut rx = handle.subscribe_chat();
        let h = handle.clone();
        cx.spawn(async move |weak, cx| {
            let mut last_meta: Option<(u32, bool, usize, String)> = None;
            loop {
                let recv = cx.background_executor().spawn(async move {
                    let res = rx.recv().await;
                    (res, rx)
                });
                let (res, next_rx) = recv.await;
                rx = next_rx;
                match res {
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
                cx.background_executor().timer(Duration::from_millis(12)).await;
                let h_bg = h.clone();
                let chat = cx.background_executor().spawn(async move { h_bg.chat_state() }).await;
                let cur_meta = (
                    chat.chat_id,
                    chat.busy,
                    chat.messages.len(),
                    chat.workspace.clone(),
                );
                let need_heavy = last_meta.as_ref() != Some(&cur_meta);
                last_meta = Some(cur_meta);
                if need_heavy {
                    let h_heavy = h.clone();
                    let workspace = chat.workspace.clone();
                    let chat_snapshot = chat.clone();
                    let weak_heavy = weak.clone();
                    cx.spawn(async move |cx| {
                        let heavy = cx
                            .background_executor()
                            .spawn(async move {
                                let diff = h_heavy.read_workspace_diff(&workspace);
                                let sidebar = h_heavy.load_sidebar(&chat_snapshot);
                                let details = h_heavy.load_details(true, diff.file_count);
                                (diff, sidebar, details)
                            })
                            .await;
                        let (diff, sidebar, mut details) = heavy;
                        let _ = weak_heavy.update(cx, |shell, cx| {
                            if let Some(live) = &mut shell.live {
                                details.usage_open = live.usage_open;
                                live.details = details;
                                live.diff = diff;
                                live.sidebar = sidebar;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
                let alive = weak
                    .update(cx, |shell, cx| {
                        if let Some(live) = &mut shell.live {
                            let was_busy = live.chat.busy;
                            let switched_chat = live.chat.chat_id != chat.chat_id;
                            let grew = chat.messages.len() != live.chat.messages.len()
                                || chat.streaming_text.len() != live.chat.streaming_text.len()
                                || chat.streaming_tools.len() != live.chat.streaming_tools.len()
                                || chat.streaming_thinking.len() != live.chat.streaming_thinking.len();
                            let max_y = f32::from(live.transcript_scroll.max_offset().y);
                            let scrolled = (-f32::from(live.transcript_scroll.offset().y)).max(0.0);
                            let near_bottom = max_y <= 1.0 || scrolled + 100.0 >= max_y;
                            if !was_busy && chat.busy {
                                live.turn_started_at = Some(Instant::now());
                            } else if !chat.busy {
                                live.turn_started_at = None;
                            }
                            if switched_chat || !chat.busy || chat.streaming_text.len() < live.revealed_bytes.get() {
                                live.revealed_bytes.set(chat.streaming_text.len());
                                live.last_reveal_at.set(Instant::now());
                            }
                            live.chat = chat;
                            if switched_chat {
                                live.step_overrides.clear();
                                live.pin_to_bottom = true;
                                live.transcript_scroll.scroll_to_bottom();
                            } else if (grew || (was_busy && !live.chat.busy)) && (near_bottom || live.pin_to_bottom) {
                                live.pin_to_bottom = true;
                            }
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    fn spawn_busy_ticker(cx: &mut Context<TurnoutShell>) {
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = weak
                    .update(cx, |shell, cx| {
                        if shell.live.as_ref().is_some_and(|l| l.chat.busy) {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    fn spawn_usage_listener(handle: &LiveHandle, cx: &mut Context<TurnoutShell>) {
        let Some(mut rx) = handle.subscribe_usage() else {
            return;
        };
        let h = handle.clone();
        cx.spawn(async move |weak, cx| {
            loop {
                let wait = cx.background_executor().spawn(async move {
                    let ok = rx.changed().await.is_ok();
                    (ok, rx)
                });
                let (ok, next_rx) = wait.await;
                rx = next_rx;
                if !ok {
                    break;
                }
                let h_bg = h.clone();
                let mut details = cx.background_executor().spawn(async move { h_bg.load_details(true, 0) }).await;
                let alive = weak
                    .update(cx, |shell, cx| {
                        if let Some(live) = &mut shell.live {
                            details.usage_open = live.usage_open;
                            details.files_meta = Some(format!("{} changed", live.diff.file_count));
                            live.details = details;
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    /// Synchronously refreshes chat, history, usage and git diff snapshots after a local UI action.
    pub fn refresh_now(&mut self) {
        self.chat = self.handle.chat_state();
        self.diff = self.handle.read_workspace_diff(&self.chat.workspace);
        self.sidebar = self.handle.load_sidebar(&self.chat);
        self.details = self.handle.load_details(self.usage_open, self.diff.file_count);
    }

    /// Returns the ordered selected byte range inside `draft`.
    pub fn selection_range(&self) -> Range<usize> {
        let len = self.draft.len();
        let a = self.anchor.min(len);
        let c = self.cursor.min(len);
        a.min(c)..a.max(c)
    }

    /// Inserts `text` at the current caret, replacing any active selection.
    pub fn insert_text(&mut self, text: &str) {
        let cleaned = text.replace('\r', "");
        let range = self.selection_range();
        self.draft.replace_range(range.clone(), &cleaned);
        let pos = range.start + cleaned.len();
        self.cursor = pos;
        self.anchor = pos;
        self.marked = None;
    }

    /// Deletes the active selection, or one Unicode scalar before the caret.
    pub fn backspace(&mut self) {
        let range = self.selection_range();
        if !range.is_empty() {
            self.draft.replace_range(range.clone(), "");
            self.cursor = range.start;
            self.anchor = range.start;
        } else if self.cursor > 0 {
            let prev = prev_char_boundary(&self.draft, self.cursor);
            self.draft.replace_range(prev..self.cursor, "");
            self.cursor = prev;
            self.anchor = prev;
        }
        self.marked = None;
    }

    /// Deletes the active selection, or one Unicode scalar after the caret.
    pub fn delete_forward(&mut self) {
        let range = self.selection_range();
        if !range.is_empty() {
            self.draft.replace_range(range.clone(), "");
            self.cursor = range.start;
            self.anchor = range.start;
        } else if self.cursor < self.draft.len() {
            let next = next_char_boundary(&self.draft, self.cursor);
            self.draft.replace_range(self.cursor..next, "");
        }
        self.marked = None;
    }

    /// Moves the caret to `pos`, collapsing the selection unless `extend_selection` is true.
    pub fn move_cursor_to(&mut self, pos: usize, extend_selection: bool) {
        let clamped = pos.min(self.draft.len());
        self.cursor = clamped;
        if !extend_selection {
            self.anchor = clamped;
        }
        self.marked = None;
    }

    /// Deletes the previous word before the caret (`Option+Backspace` / `Ctrl+Backspace`).
    pub fn delete_word_back(&mut self) {
        let range = self.selection_range();
        if !range.is_empty() {
            self.backspace();
            return;
        }
        let pos = prev_word_boundary(&self.draft, self.cursor);
        let cur = self.cursor.min(self.draft.len());
        self.draft.replace_range(pos..cur, "");
        self.cursor = pos;
        self.anchor = pos;
        self.marked = None;
    }

    /// Deletes the next word after the caret (`Option+Delete` / `Ctrl+Delete`).
    pub fn delete_word_forward(&mut self) {
        let range = self.selection_range();
        if !range.is_empty() {
            self.backspace();
            return;
        }
        let cur = self.cursor.min(self.draft.len());
        let next = next_word_boundary(&self.draft, cur);
        self.draft.replace_range(cur..next, "");
        self.cursor = cur;
        self.anchor = cur;
        self.marked = None;
    }

    /// Deletes from the start of the current line to the caret (`Cmd+Backspace`).
    pub fn delete_line_back(&mut self) {
        let range = self.selection_range();
        if !range.is_empty() {
            self.backspace();
            return;
        }
        let cur = self.cursor.min(self.draft.len());
        let line_start = line_start_at(&self.draft, cur);
        self.draft.replace_range(line_start..cur, "");
        self.cursor = line_start;
        self.anchor = line_start;
        self.marked = None;
    }

    /// Deletes from the caret to the end of the current line (`Ctrl+K` on macOS).
    pub fn delete_line_forward(&mut self) {
        let range = self.selection_range();
        if !range.is_empty() {
            self.backspace();
            return;
        }
        let cur = self.cursor.min(self.draft.len());
        let line_end = line_end_at(&self.draft, cur);
        let end = if line_end == cur && cur < self.draft.len() {
            next_char_boundary(&self.draft, cur)
        } else {
            line_end
        };
        self.draft.replace_range(cur..end, "");
        self.cursor = cur;
        self.anchor = cur;
        self.marked = None;
    }

    /// Replaces the draft with `prompt` and appends `attachments` into `staged` (used when taking
    /// back a queued message for editing).
    pub fn load_for_edit(&mut self, prompt: String, attachments: Vec<ChatAttachment>) {
        self.draft = prompt;
        let end = self.draft.len();
        self.cursor = end;
        self.anchor = end;
        self.marked = None;
        for att in attachments {
            if self.staged.len() >= MAX_ATTACHMENTS {
                break;
            }
            if !self.staged.iter().any(|e| e.path == att.path) {
                self.staged.push(att);
            }
        }
    }

    /// Clears the draft and resets caret/selection to 0.
    pub fn clear_draft(&mut self) {
        self.draft.clear();
        self.cursor = 0;
        self.anchor = 0;
        self.marked = None;
    }

    /// Stable key identifying the active session for rename/pin/tag/archive metadata.
    #[must_use]
    pub fn current_session_key(&self) -> String {
        self.chat
            .session_path
            .clone()
            .unwrap_or_else(|| format!("chat-{}", self.chat.chat_id))
    }

    /// Selects changed file `idx`, expands only it so its diff is immediately visible, and scrolls to top.
    pub fn select_diff_file(&mut self, idx: usize) {
        for (i, sf) in self.diff.review.side_files.iter_mut().enumerate() {
            sf.selected = i == idx;
        }
        for (i, df) in self.diff.review.files.iter_mut().enumerate() {
            df.open = i == idx;
        }
        self.changes_scroll.set_offset(point(px(0.0), px(0.0)));
    }
}

struct SlashSpec {
    group: &'static str,
    label: &'static str,
    hint: &'static str,
    command: &'static str,
}

const SLASH_COMMANDS: &[SlashSpec] = &[
    SlashSpec { group: "This chat", label: "Start a new session", hint: "Fresh chat in this folder", command: "/new" },
    SlashSpec { group: "This chat", label: "Copy the last answer", hint: "To your clipboard", command: "/copy" },
    SlashSpec { group: "This chat", label: "Clear draft & attachments", hint: "", command: "/clear" },
    SlashSpec { group: "Model", label: "Pin a model or toggle Auto", hint: "Opens model menu", command: "/model" },
    SlashSpec { group: "Model", label: "Toggle Orchestrate", hint: "Delegate separate parts to workers", command: "/orchestrate" },
    SlashSpec { group: "Changes", label: "Review what changed", hint: "Live git diff in this folder", command: "/diff" },
    SlashSpec { group: "App", label: "Appearance & What's new", hint: "Theme, text size, changelog", command: "/settings" },
    SlashSpec { group: "App", label: "Switch dark / light theme", hint: "", command: "/theme" },
    SlashSpec { group: "Design gallery", label: "Preview: First run setup", hint: "1.1", command: "/preview first-run" },
    SlashSpec { group: "Design gallery", label: "Preview: Shared with terminal", hint: "1.2", command: "/preview shared-terminal" },
    SlashSpec { group: "Design gallery", label: "Preview: AI working on its turn", hint: "3.3", command: "/preview working" },
    SlashSpec { group: "Design gallery", label: "Preview: Messages queued", hint: "3.4", command: "/preview queued" },
    SlashSpec { group: "Design gallery", label: "Preview: Orchestrating helpers", hint: "3.5", command: "/preview orchestrating" },
    SlashSpec { group: "Design gallery", label: "Preview: Approve a command", hint: "4.1", command: "/preview approve-command" },
    SlashSpec { group: "Design gallery", label: "Preview: AI asks a question", hint: "4.2", command: "/preview ai-question" },
    SlashSpec { group: "Design gallery", label: "Preview: Model switched mid-turn", hint: "5.1", command: "/preview model-switched" },
    SlashSpec { group: "Design gallery", label: "Preview: Model switch details", hint: "5.2", command: "/preview model-switch-details" },
    SlashSpec { group: "Design gallery", label: "Preview: Step failed", hint: "5.3", command: "/preview step-failed" },
    SlashSpec { group: "Design gallery", label: "Preview: No model could finish", hint: "5.4", command: "/preview no-model-finished" },
    SlashSpec { group: "Design gallery", label: "Preview: Review changes fixture", hint: "6.1", command: "/preview review-changes" },
];

fn filtered_slash_commands(draft: &str) -> Vec<&'static SlashSpec> {
    let query = draft.trim().strip_prefix('/').unwrap_or("").trim().to_ascii_lowercase();
    SLASH_COMMANDS
        .iter()
        .filter(|s| {
            query.is_empty()
                || s.command.to_ascii_lowercase().contains(&query)
                || s.label.to_ascii_lowercase().contains(&query)
        })
        .collect()
}

impl Focusable for TurnoutShell {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.live {
            Some(l) => l.focus.clone(),
            None => cx.focus_handle(),
        }
    }
}

fn utf16_to_byte(text: &str, utf16_idx: usize) -> usize {
    let mut u16_pos = 0;
    for (byte_pos, ch) in text.char_indices() {
        if u16_pos >= utf16_idx {
            return byte_pos;
        }
        u16_pos += ch.len_utf16();
    }
    text.len()
}

fn byte_to_utf16(text: &str, byte_idx: usize) -> usize {
    let clamped = byte_idx.min(text.len());
    text[..clamped].encode_utf16().count()
}

impl EntityInputHandler for TurnoutShell {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let live = self.live.as_ref()?;
        let start = utf16_to_byte(&live.draft, range_utf16.start);
        let end = utf16_to_byte(&live.draft, range_utf16.end).max(start);
        actual_range.replace(byte_to_utf16(&live.draft, start)..byte_to_utf16(&live.draft, end));
        Some(live.draft[start..end].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let live = self.live.as_ref()?;
        let sel = live.selection_range();
        let range = byte_to_utf16(&live.draft, sel.start)..byte_to_utf16(&live.draft, sel.end);
        Some(UTF16Selection {
            range,
            reversed: live.cursor < live.anchor,
        })
    }

    fn marked_text_range(&self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Range<usize>> {
        let live = self.live.as_ref()?;
        let m = live.marked.as_ref()?;
        Some(byte_to_utf16(&live.draft, m.start)..byte_to_utf16(&live.draft, m.end))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(live) = &mut self.live {
            live.marked = None;
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = &mut self.live else {
            return;
        };
        if live.surface != ActiveSurface::Chat {
            return;
        }
        let cleaned = new_text.replace('\r', "");
        if let Some(r) = range_utf16 {
            let start = utf16_to_byte(&live.draft, r.start);
            let end = utf16_to_byte(&live.draft, r.end).max(start);
            live.draft.replace_range(start..end, &cleaned);
            let pos = start + cleaned.len();
            live.cursor = pos;
            live.anchor = pos;
            live.marked = None;
        } else if let Some(m) = live.marked.take() {
            let start = m.start.min(live.draft.len());
            let end = m.end.min(live.draft.len()).max(start);
            live.draft.replace_range(start..end, &cleaned);
            let pos = start + cleaned.len();
            live.cursor = pos;
            live.anchor = pos;
        } else {
            live.insert_text(&cleaned);
        }
        Self::sync_slash_popup(live);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = &mut self.live else {
            return;
        };
        if live.surface != ActiveSurface::Chat {
            return;
        }
        let cleaned = new_text.replace('\r', "");
        let start = if let Some(r) = range_utf16 {
            let s = utf16_to_byte(&live.draft, r.start);
            let e = utf16_to_byte(&live.draft, r.end).max(s);
            live.draft.replace_range(s..e, &cleaned);
            s
        } else if let Some(m) = live.marked.take() {
            let s = m.start.min(live.draft.len());
            let e = m.end.min(live.draft.len()).max(s);
            live.draft.replace_range(s..e, &cleaned);
            s
        } else {
            let sel = live.selection_range();
            live.draft.replace_range(sel.clone(), &cleaned);
            sel.start
        };
        let pos = start + cleaned.len();
        live.cursor = pos;
        live.anchor = pos;
        live.marked = (!cleaned.is_empty()).then_some(start..pos);
        Self::sync_slash_popup(live);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(Bounds::from_corners(
            element_bounds.origin,
            point(element_bounds.origin.x + px(2.0), element_bounds.origin.y + px(20.0)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let live = self.live.as_ref()?;
        Some(live.draft.encode_utf16().count())
    }
}

impl TurnoutShell {
    fn sync_slash_popup(live: &mut LiveUiState) {
        if live.draft.starts_with('/') {
            live.popup = Some(OpenPopup::Commands);
            let count = filtered_slash_commands(&live.draft).len();
            if count == 0 {
                live.command_index = 0;
            } else if live.command_index >= count {
                live.command_index = count - 1;
            }
        } else if live.popup == Some(OpenPopup::Commands) && live.draft.is_empty() {
            live.popup = None;
        }
    }

    fn submit_live(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = &mut self.live {
            if live.popup == Some(OpenPopup::Commands) {
                let items = filtered_slash_commands(&live.draft);
                if let Some(chosen) = items.get(live.command_index).copied() {
                    let toggle_theme = Self::execute_slash(live, chosen.command, cx);
                    if toggle_theme {
                        self.mode = match self.mode {
                            ThemeMode::Dark | ThemeMode::System => ThemeMode::Light,
                            ThemeMode::Light => ThemeMode::Dark,
                        };
                    }
                    cx.notify();
                    return;
                }
            }
            let text = live.draft.trim().to_owned();
            if text.starts_with('/') {
                let toggle_theme = Self::execute_slash(live, &text, cx);
                if toggle_theme {
                    self.mode = match self.mode {
                        ThemeMode::Dark | ThemeMode::System => ThemeMode::Light,
                        ThemeMode::Light => ThemeMode::Dark,
                    };
                }
                cx.notify();
                return;
            }
            if text.is_empty() && live.staged.is_empty() {
                return;
            }
            let paths: Vec<String> = live.staged.drain(..).map(|a| a.path).collect();
            live.clear_draft();
            live.popup = None;
            live.pin_to_bottom = true;
            live.turn_started_at = Some(Instant::now());
            live.handle.send_prompt(text, paths);
            live.transcript_scroll.scroll_to_bottom();
            cx.notify();
        }
    }

    fn execute_slash(live: &mut LiveUiState, raw_cmd: &str, cx: &mut Context<Self>) -> bool {
        let trimmed = raw_cmd.trim();
        live.clear_draft();
        live.popup = None;
        if let Some(new_title) = trimmed.strip_prefix("/rename") {
            let name = new_title.trim();
            if !name.is_empty() {
                let key = live.current_session_key();
                live.custom_titles.insert(key, name.to_owned());
            }
            return false;
        }
        if let Some(slug_raw) = trimmed.strip_prefix("/preview") {
            let target = slug_raw.trim();
            if let Some(slug) = ScreenSlug::parse(target) {
                live.surface = ActiveSurface::Preview(slug);
            } else {
                live.surface = ActiveSurface::Preview(ScreenSlug::Working);
            }
            return false;
        }
        match trimmed {
            "/new" => {
                live.staged.clear();
                live.handle.new_session();
                live.surface = ActiveSurface::Chat;
            }
            "/clear" => {
                live.staged.clear();
            }
            "/diff" => {
                live.diff = live.handle.read_workspace_diff(&live.chat.workspace);
                live.surface = if live.surface == ActiveSurface::Changes {
                    ActiveSurface::Chat
                } else {
                    ActiveSurface::Changes
                };
            }
            "/model" => {
                live.popup = Some(OpenPopup::Models);
            }
            "/orchestrate" => {
                let next = !live.chat.orchestrate;
                live.chat.orchestrate = next;
                live.handle.set_orchestrate(next);
            }
            "/copy" => {
                if let Some(last) = live
                    .chat
                    .messages
                    .iter()
                    .rev()
                    .find(|m| m.role == ChatRole::Assistant && !m.content.is_empty())
                {
                    cx.write_to_clipboard(ClipboardItem::new_string(last.content.clone()));
                }
            }
            "/settings" => {
                live.surface = if live.surface == ActiveSurface::Settings {
                    ActiveSurface::Chat
                } else {
                    ActiveSurface::Settings
                };
            }
            "/theme" => {
                return true;
            }
            other => {
                let paths: Vec<String> = live.staged.drain(..).map(|a| a.path).collect();
                live.handle.send_prompt(other.to_owned(), paths);
            }
        }
        false
    }

    fn stage_attachments(&mut self, added: Vec<ChatAttachment>, cx: &mut Context<Self>) {
        if let Some(live) = &mut self.live {
            let mut changed = false;
            for att in added {
                if live.staged.len() >= MAX_ATTACHMENTS {
                    break;
                }
                if !live.staged.iter().any(|e| e.path == att.path) {
                    live.staged.push(att);
                    changed = true;
                }
            }
            if changed {
                cx.notify();
            }
        }
    }

    fn attach_paths_async(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let Some(handle) = self.live.as_ref().map(|l| l.handle.clone()) else {
            return;
        };
        cx.spawn(async move |weak, cx| {
            let added = cx.background_spawn(async move { handle.check_attachments(&paths) }).await;
            let _ = weak.update(cx, |shell, cx| {
                shell.stage_attachments(added, cx);
            });
        })
        .detach();
    }

    fn attach_clipboard_image(&mut self, image: gpui::Image, cx: &mut Context<Self>) {
        let Some(handle) = self.live.as_ref().map(|l| l.handle.clone()) else {
            return;
        };
        let svg = cx.svg_renderer();
        cx.spawn(async move |weak, cx| {
            let added = cx
                .background_spawn(async move {
                    let (name, bytes) = normalize_clipboard_image(&image, svg)?;
                    handle.stage_bytes(name, &bytes)
                })
                .await;
            if let Some(att) = added {
                let _ = weak.update(cx, |shell, cx| {
                    shell.stage_attachments(vec![att], cx);
                });
            }
        })
        .detach();
    }

    fn attach_pasted_text_async(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(handle) = self.live.as_ref().map(|l| l.handle.clone()) else {
            return;
        };
        let fallback = text.clone();
        cx.spawn(async move |weak, cx| {
            let added = cx.background_spawn(async move { handle.stage_text(&text) }).await;
            let _ = weak.update(cx, |shell, cx| {
                if let Some(att) = added {
                    shell.stage_attachments(vec![att], cx);
                } else if let Some(live) = &mut shell.live {
                    live.insert_text(&fallback);
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(live) = &self.live else {
            return;
        };
        if live.surface != ActiveSurface::Chat {
            return;
        }
        let Some(item) = cx.read_from_clipboard() else {
            cx.spawn(async move |weak, cx| {
                let paths = cx.background_spawn(async move { read_os_file_clipboard() }).await;
                if let Some(paths) = paths {
                    let _ = weak.update(cx, |shell, cx| {
                        shell.attach_paths_async(paths, cx);
                    });
                }
            })
            .detach();
            return;
        };
        let draft_empty = self
            .live
            .as_ref()
            .is_none_or(|l| l.draft.trim().is_empty());
        match classify_clipboard_item(&item, draft_empty) {
            Some(ClipboardPaste::Paths(paths)) => self.attach_paths_async(paths, cx),
            Some(ClipboardPaste::Images(images)) => {
                for image in images {
                    self.attach_clipboard_image(image, cx);
                }
            }
            Some(ClipboardPaste::Text(text)) => {
                let can_stage_text = self
                    .live
                    .as_ref()
                    .is_some_and(|l| l.staged.len() < MAX_ATTACHMENTS);
                if is_long_paste(&text) && can_stage_text {
                    self.attach_pasted_text_async(text, cx);
                } else if let Some(live) = &mut self.live {
                    live.insert_text(&text);
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            }
            None => {}
        }
    }

    fn edit_queued_message(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(live) = &mut self.live else {
            return;
        };
        let Some(pos) = live.chat.queued.iter().position(|q| q.id == id) else {
            return;
        };
        if !live.handle.unqueue(id) {
            return;
        }
        let queued = live.chat.queued.remove(pos);
        live.load_for_edit(queued.prompt, queued.attachments);
        Self::sync_slash_popup(live);
        window.focus(&live.focus, cx);
        cx.notify();
    }

    fn prompt_attach_files(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some("Attach to Turnout".into()),
        });
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = weak.update(cx, |shell, cx| {
                shell.attach_paths_async(paths, cx);
            });
        })
        .detach();
    }

    fn prompt_switch_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open folder".into()),
        });
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(chosen) = paths.into_iter().next() else {
                return;
            };
            let _ = weak.update(cx, |shell, cx| {
                if let Some(live) = &mut shell.live {
                    live.staged.clear();
                    live.handle.set_workspace(chosen);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn set_hovered(&mut self, id: SharedString, on: bool, cx: &mut Context<Self>) {
        if let Some(live) = &mut self.live {
            if on {
                if live.hovered.as_ref() != Some(&id) {
                    live.hovered = Some(id);
                    cx.notify();
                }
            } else if live.hovered.as_ref() == Some(&id) {
                live.hovered = None;
                cx.notify();
            }
        }
    }

    fn is_hovered(&self, id: &str) -> bool {
        self.live
            .as_ref()
            .and_then(|l| l.hovered.as_ref())
            .is_some_and(|cur| cur.as_ref() == id)
    }

    fn hover_sheen(&self, id: &str, radius: f32, color: gpui::Hsla) -> Option<AnyElement> {
        if !self.is_hovered(id) {
            return None;
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .bg(color)
                .with_animation(SharedString::from(format!("sheen-{id}")), smooth_transition(), |el, t| {
                    el.opacity(t)
                })
                .into_any_element(),
        )
    }

    fn cta_wrap(
        &self,
        id: impl Into<SharedString>,
        radius: f32,
        hover_bg: gpui::Hsla,
        child: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        self.cta_wrap_submenu(id, radius, hover_bg, None, child, cx)
    }

    fn cta_wrap_submenu(
        &self,
        id: impl Into<SharedString>,
        radius: f32,
        hover_bg: gpui::Hsla,
        submenu_on_hover: Option<Option<ModelSubmenu>>,
        child: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let key: SharedString = id.into();
        let hover_key = key.clone();
        let sheen = self.hover_sheen(key.as_ref(), radius, hover_bg);
        div()
            .id(key)
            .relative()
            .rounded(px(radius))
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .active(|s| s.top(px(1.0)))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                this.set_hovered(hover_key.clone(), *over, cx);
                if *over {
                    if let Some(target) = submenu_on_hover {
                        if let Some(l) = &mut this.live {
                            if l.model_submenu != target {
                                l.model_submenu = target;
                                cx.notify();
                            }
                        }
                    }
                }
            }))
            .children(sheen)
            .child(child)
    }

    fn render_drag_tracker(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let drag = self.live.as_ref()?.dragging?;
        let weak = cx.entity().downgrade();
        Some(
            canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    window.set_window_cursor_style(CursorStyle::ResizeColumn);
                    let moving = weak.clone();
                    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx| {
                        if phase.bubble() {
                            let x = f32::from(ev.position.x);
                            let _ = moving.update(cx, |this, cx| {
                                if let Some(l) = &mut this.live {
                                    let dx = x - drag.start_x;
                                    match drag.target {
                                        ResizeTarget::Left => {
                                            l.left_width = (drag.start_width + dx).clamp(180.0, 440.0);
                                        }
                                        ResizeTarget::Right => {
                                            l.right_width = (drag.start_width - dx).clamp(220.0, 520.0);
                                        }
                                        ResizeTarget::SettingsNav => {
                                            l.settings_nav_width = (drag.start_width + dx).clamp(160.0, 340.0);
                                        }
                                    }
                                    cx.notify();
                                }
                            });
                        }
                    });
                    let ending = weak.clone();
                    window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, cx| {
                        if phase.bubble() && ev.button == MouseButton::Left {
                            let _ = ending.update(cx, |this, cx| {
                                if let Some(l) = &mut this.live {
                                    l.dragging = None;
                                }
                                this.persist_prefs();
                                cx.notify();
                            });
                        }
                    });
                },
            )
            .absolute()
            .size_0()
            .into_any_element(),
        )
    }

    fn render_resize_handle(&self, target: ResizeTarget, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let id: &'static str = match target {
            ResizeTarget::Left => "resize-left",
            ResizeTarget::Right => "resize-right",
            ResizeTarget::SettingsNav => "resize-settings-nav",
        };
        let active = self
            .live
            .as_ref()
            .and_then(|l| l.dragging)
            .is_some_and(|d| d.target == target);
        let hovered = self.is_hovered(id);
        let line_color = if active { p.text2 } else { p.line_strong };
        let mut handle = div()
            .id(id)
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(8.0))
            .cursor(CursorStyle::ResizeColumn)
            .flex()
            .items_center()
            .justify_center()
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                this.set_hovered(SharedString::from(id), *over, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        if ev.click_count >= 2 {
                            match target {
                                ResizeTarget::Left => l.left_width = DEFAULT_LEFT_WIDTH,
                                ResizeTarget::Right => l.right_width = DEFAULT_RIGHT_WIDTH,
                                ResizeTarget::SettingsNav => l.settings_nav_width = DEFAULT_SETTINGS_NAV_WIDTH,
                            }
                            l.dragging = None;
                        } else {
                            let start_width = match target {
                                ResizeTarget::Left => l.left_width,
                                ResizeTarget::Right => l.right_width,
                                ResizeTarget::SettingsNav => l.settings_nav_width,
                            };
                            l.dragging = Some(DragResize {
                                target,
                                start_x: f32::from(ev.position.x),
                                start_width,
                            });
                        }
                        cx.notify();
                    }
                }),
            );
        handle = match target {
            ResizeTarget::Left | ResizeTarget::SettingsNav => handle.right(px(-4.0)),
            ResizeTarget::Right => handle.left(px(-4.0)),
        };
        if active || hovered {
            let line = div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(3.0))
                .w(px(2.0))
                .bg(line_color)
                .with_animation(SharedString::from(format!("bar-{id}")), smooth_transition(), |el, t| {
                    el.opacity(t)
                });
            let grip = div()
                .relative()
                .w(px(4.0))
                .h(px(28.0))
                .rounded(px(2.0))
                .bg(if active { p.text } else { p.text2 })
                .with_animation(SharedString::from(format!("grip-{id}")), smooth_transition(), |el, t| {
                    el.opacity(t)
                });
            handle = handle.child(line).child(grip);
        }
        handle.into_any_element()
    }

    /// Renders the interactive live Turnout window on macOS / Linux / Windows.
    pub fn render_interactive(
        &mut self,
        width: f32,
        height: f32,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let root = div()
            .id("turnout-live-root")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle(cx))
            .w(px(width))
            .h(px(height))
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(p.bg)
            .font_family(SANS)
            .text_size(px(13.0))
            .text_color(p.text)
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .on_action(cx.listener(|this, _: &ToggleLeft, _, cx| {
                this.left_open = !this.left_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleRight, _, cx| {
                this.right_open = !this.right_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NewSession, window, cx| {
                if let Some(live) = &mut this.live {
                    live.staged.clear();
                    live.popup = None;
                    live.surface = ActiveSurface::Chat;
                    live.handle.new_session();
                    window.focus(&live.focus, cx);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &OpenCommands, window, cx| {
                if let Some(live) = &mut this.live {
                    live.surface = ActiveSurface::Chat;
                    live.popup = if live.popup == Some(OpenPopup::Commands) {
                        None
                    } else {
                        live.command_index = 0;
                        Some(OpenPopup::Commands)
                    };
                    window.focus(&live.focus, cx);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                if let Some(live) = &mut this.live {
                    live.popup = None;
                    live.surface = if live.surface == ActiveSurface::Settings {
                        ActiveSurface::Chat
                    } else {
                        ActiveSurface::Settings
                    };
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &OpenChanges, _, cx| {
                if let Some(live) = &mut this.live {
                    live.popup = None;
                    live.diff = live.handle.read_workspace_diff(&live.chat.workspace);
                    live.surface = if live.surface == ActiveSurface::Changes {
                        ActiveSurface::Chat
                    } else {
                        ActiveSurface::Changes
                    };
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &ApproveAllow, _, cx| {
                if let Some(live) = &mut this.live {
                    if let Some(perm) = &live.chat.pending_permission {
                        live.handle.answer_permission(perm.request_id.clone(), ChatDecision::Allow);
                        cx.notify();
                    } else {
                        this.submit_live(cx);
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                if let Some(live) = &mut this.live {
                    live.backspace();
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &DeleteWordBack, _, cx| {
                if let Some(live) = &mut this.live {
                    live.delete_word_back();
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &DeleteWordForward, _, cx| {
                if let Some(live) = &mut this.live {
                    live.delete_word_forward();
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &DeleteLineBack, _, cx| {
                if let Some(live) = &mut this.live {
                    live.delete_line_back();
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &DeleteLineForward, _, cx| {
                if let Some(live) = &mut this.live {
                    live.delete_line_forward();
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                if let Some(live) = &mut this.live {
                    live.delete_forward();
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| {
                if let Some(live) = &mut this.live {
                    let sel = live.selection_range();
                    let next = if !sel.is_empty() {
                        sel.start
                    } else if live.cursor > 0 {
                        prev_char_boundary(&live.draft, live.cursor)
                    } else {
                        0
                    };
                    live.move_cursor_to(next, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| {
                if let Some(live) = &mut this.live {
                    let sel = live.selection_range();
                    let next = if !sel.is_empty() {
                        sel.end
                    } else if live.cursor < live.draft.len() {
                        next_char_boundary(&live.draft, live.cursor)
                    } else {
                        live.draft.len()
                    };
                    live.move_cursor_to(next, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveWordLeft, _, cx| {
                if let Some(live) = &mut this.live {
                    let sel = live.selection_range();
                    let from = if !sel.is_empty() { sel.start } else { live.cursor };
                    let next = prev_word_boundary(&live.draft, from);
                    live.move_cursor_to(next, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveWordRight, _, cx| {
                if let Some(live) = &mut this.live {
                    let sel = live.selection_range();
                    let from = if !sel.is_empty() { sel.end } else { live.cursor };
                    let next = next_word_boundary(&live.draft, from);
                    live.move_cursor_to(next, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.cursor > 0 {
                        let next = prev_char_boundary(&live.draft, live.cursor);
                        live.move_cursor_to(next, true);
                        cx.notify();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.cursor < live.draft.len() {
                        let next = next_char_boundary(&live.draft, live.cursor);
                        live.move_cursor_to(next, true);
                        cx.notify();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &SelectWordLeft, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = prev_word_boundary(&live.draft, live.cursor);
                    live.move_cursor_to(next, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = next_word_boundary(&live.draft, live.cursor);
                    live.move_cursor_to(next, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveLineStart, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = line_start_at(&live.draft, live.cursor);
                    live.move_cursor_to(next, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveLineEnd, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = line_end_at(&live.draft, live.cursor);
                    live.move_cursor_to(next, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectLineStart, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = line_start_at(&live.draft, live.cursor);
                    live.move_cursor_to(next, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectLineEnd, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = line_end_at(&live.draft, live.cursor);
                    live.move_cursor_to(next, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveDocStart, _, cx| {
                if let Some(live) = &mut this.live {
                    live.move_cursor_to(0, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveDocEnd, _, cx| {
                if let Some(live) = &mut this.live {
                    let end = live.draft.len();
                    live.move_cursor_to(end, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectDocStart, _, cx| {
                if let Some(live) = &mut this.live {
                    live.move_cursor_to(0, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectDocEnd, _, cx| {
                if let Some(live) = &mut this.live {
                    let end = live.draft.len();
                    live.move_cursor_to(end, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveParagraphStart, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = prev_paragraph_boundary(&live.draft, live.cursor);
                    live.move_cursor_to(next, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &MoveParagraphEnd, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = next_paragraph_boundary(&live.draft, live.cursor);
                    live.move_cursor_to(next, false);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectParagraphStart, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = prev_paragraph_boundary(&live.draft, live.cursor);
                    live.move_cursor_to(next, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectParagraphEnd, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = next_paragraph_boundary(&live.draft, live.cursor);
                    live.move_cursor_to(next, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectUp, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = move_line_up(&live.draft, live.cursor);
                    live.move_cursor_to(next, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectDown, _, cx| {
                if let Some(live) = &mut this.live {
                    let next = move_line_down(&live.draft, live.cursor);
                    live.move_cursor_to(next, true);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                if let Some(live) = &mut this.live {
                    live.anchor = 0;
                    live.cursor = live.draft.len();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Copy, _, cx| {
                if let Some(live) = &this.live {
                    let sel = live.selection_range();
                    let text = if !sel.is_empty() {
                        live.draft[sel].to_owned()
                    } else {
                        live.draft.clone()
                    };
                    if !text.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &Cut, _, cx| {
                if let Some(live) = &mut this.live {
                    let sel = live.selection_range();
                    if !sel.is_empty() {
                        let text = live.draft[sel].to_owned();
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        live.backspace();
                        Self::sync_slash_popup(live);
                        cx.notify();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                this.paste_from_clipboard(cx);
            }))
            .on_drag_move::<ExternalPaths>(cx.listener(|this, _event, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.surface == ActiveSurface::Chat && !live.drag_over_files {
                        live.drag_over_files = true;
                        cx.notify();
                    }
                }
            }))
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let mut should_attach = false;
                if let Some(live) = &mut this.live {
                    live.drag_over_files = false;
                    should_attach = live.surface == ActiveSurface::Chat;
                    cx.notify();
                }
                if should_attach {
                    this.attach_paths_async(paths.paths().to_vec(), cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Newline, _, cx| {
                if let Some(live) = &mut this.live {
                    live.insert_text("\n");
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Submit, _, cx| {
                this.submit_live(cx);
            }))
            .on_action(cx.listener(|this, _: &MoveUp, window, cx| {
                let queued_last = this.live.as_ref().and_then(|live| {
                    (live.popup != Some(OpenPopup::Commands)
                        && live.draft.is_empty()
                        && live.staged.is_empty())
                    .then(|| live.chat.queued.last().map(|q| q.id))
                    .flatten()
                });
                if let Some(qid) = queued_last {
                    this.edit_queued_message(qid, window, cx);
                    return;
                }
                if let Some(live) = &mut this.live {
                    if live.popup == Some(OpenPopup::Commands) {
                        let len = filtered_slash_commands(&live.draft).len();
                        if len > 0 {
                            live.command_index = if live.command_index == 0 { len - 1 } else { live.command_index - 1 };
                            cx.notify();
                        }
                    } else {
                        let sel = live.selection_range();
                        let from = if !sel.is_empty() { sel.start } else { live.cursor };
                        let next = move_line_up(&live.draft, from);
                        live.move_cursor_to(next, false);
                        cx.notify();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.popup == Some(OpenPopup::Commands) {
                        let len = filtered_slash_commands(&live.draft).len();
                        if len > 0 {
                            live.command_index = (live.command_index + 1) % len;
                            cx.notify();
                        }
                    } else {
                        let sel = live.selection_range();
                        let from = if !sel.is_empty() { sel.end } else { live.cursor };
                        let next = move_line_down(&live.draft, from);
                        live.move_cursor_to(next, false);
                        cx.notify();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &Escape, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.pending_rewind.take().is_some() {
                        cx.notify();
                        return;
                    }
                    if live.popup.take().is_some() {
                        live.model_submenu = None;
                        live.session_submenu = None;
                        if live.draft == "/" {
                            live.clear_draft();
                        }
                        cx.notify();
                        return;
                    }
                    if live.surface != ActiveSurface::Chat {
                        live.surface = ActiveSurface::Chat;
                        cx.notify();
                        return;
                    }
                    if live.chat.busy {
                        live.handle.cancel_turn();
                        cx.notify();
                    }
                }
            }));

        let Some(surface) = self.live.as_ref().map(|l| l.surface) else {
            return root.into_any_element();
        };
        let drag_tracker = self.render_drag_tracker(cx);

        match surface {
            ActiveSurface::Preview(slug) => {
                let preview = render_design_screen(slug, width, height, p);
                let hover_bg = p.text.opacity(0.86);
                let exit_pill = div()
                    .h(px(28.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .bg(p.text)
                    .hover(move |s| s.bg(hover_bg))
                    .text_color(p.bg)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if let Some(live) = &mut this.live {
                                live.surface = ActiveSurface::Chat;
                                cx.notify();
                            }
                        }),
                    )
                    .child(format!("Previewing {} · Back to live chat", slug.slug()))
                    .child(kbd("Esc", true, p));
                root.child(preview)
                    .child(overlay((width - 340.0).max(80.0), 8.0, exit_pill))
                    .children(drag_tracker)
                    .into_any_element()
            }
            ActiveSurface::Settings => root
                .child(
                    self.render_live_settings(p, cx)
                        .with_animation("surface-settings", enter_animation(), |el, t| el.opacity(0.85 + 0.15 * t)),
                )
                .children(drag_tracker)
                .into_any_element(),
            ActiveSurface::Changes => root
                .child(
                    self.render_live_changes(width, p, cx)
                        .with_animation("surface-changes", enter_animation(), |el, t| el.opacity(0.85 + 0.15 * t)),
                )
                .children(drag_tracker)
                .into_any_element(),
            ActiveSurface::Chat => root
                .child(self.render_live_chat(width, height, p, window, cx))
                .children(drag_tracker)
                .into_any_element(),
        }
    }

    fn render_live_title_bar(&self, width: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let show_left = self.left_open && width >= 860.0;
        let show_right = self.right_open && width >= 1040.0;
        let on_changes = live.surface == ActiveSurface::Changes;
        let on_settings = live.surface == ActiveSurface::Settings;
        let (files, add, del) = (live.diff.file_count, live.diff.added, live.diff.deleted);

        let left_btn = self
            .cta_wrap(
                "title-left-toggle",
                8.0,
                p.text.opacity(0.10),
                icon_button(IconName::PanelLeft, show_left, None, p),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.left_open = !this.left_open;
                    cx.notify();
                }),
            );

        let right_btn = self
            .cta_wrap(
                "title-right-toggle",
                8.0,
                p.text.opacity(0.10),
                icon_button(IconName::PanelRight, show_right, None, p),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.right_open = !this.right_open;
                    cx.notify();
                }),
            );

        let settings_btn = self
            .cta_wrap(
                "title-settings",
                8.0,
                p.text.opacity(0.10),
                icon_button(IconName::Settings, on_settings, None, p),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.surface = if l.surface == ActiveSurface::Settings {
                            ActiveSurface::Chat
                        } else {
                            ActiveSurface::Settings
                        };
                        cx.notify();
                    }
                }),
            );

        let hover_bg = p.text.opacity(0.10);
        let active_bg = p.raised;
        let hover_border = p.line_strong;
        let hover_text = p.text;

        let mut bar = div()
            .h(px(46.0))
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.0))
            .pl(px(16.0))
            .pr(px(12.0))
            .bg(p.chrome)
            .border_b_1()
            .border_color(p.line)
            .flex_none()
            .font_family(SANS)
            .text_color(p.text)
            .child(div().w(px(60.0)).flex_none())
            .child(left_btn)
            .child(div().ml(px(6.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Turnout"))
            .child(div().flex_1());

        if files > 0 || on_changes {
            let label = if files == 0 {
                "Clean".to_owned()
            } else if files == 1 {
                "1 file".to_owned()
            } else {
                format!("{files} files")
            };
            bar = bar.child(
                div()
                    .id("title-changes")
                    .relative()
                    .h(px(28.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(if on_changes { p.raised } else { gpui::transparent_black() })
                    .hover(move |s| s.bg(hover_bg).border_color(hover_border).text_color(hover_text))
                    .active(move |s| s.bg(active_bg))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(if on_changes { p.text } else { p.text2 })
                    .cursor_pointer()
                    .on_hover(cx.listener(|this, over: &bool, _, cx| {
                        this.set_hovered(SharedString::from("title-changes"), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.popup = None;
                                l.diff = l.handle.read_workspace_diff(&l.chat.workspace);
                                l.surface = if l.surface == ActiveSurface::Changes {
                                    ActiveSurface::Chat
                                } else {
                                    ActiveSurface::Changes
                                };
                                cx.notify();
                            }
                        }),
                    )
                    .children(self.hover_sheen("title-changes", 8.0, p.hover.opacity(0.65)))
                    .child(turnout_icon(IconName::Changes, 12.0, p.muted))
                    .child(label)
                    .children((add > 0 || del > 0).then(|| diff_counts(add, del, p))),
            );
        }

        bar.child(settings_btn).child(right_btn)
    }

    fn render_live_sessions(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let model = &live.sidebar;
        let active_count: usize = model
            .groups
            .iter()
            .flat_map(|g| g.rows.iter())
            .filter(|r| matches!(r.status, Status::Working | Status::Needs | Status::Failed))
            .count();
        let meta_label = if active_count > 0 {
            format!("{active_count} active")
        } else {
            model.meta.clone()
        };
        let header = div()
            .h(px(44.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .pl(px(16.0))
            .pr(px(8.0))
            .flex_none()
            .text_color(p.text)
            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Sessions"))
            .children((!meta_label.is_empty()).then(|| {
                div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(meta_label))
            }))
            .child(div().flex_1())
            .child(
                self.cta_wrap(
                    "sessions-search",
                    8.0,
                    p.text.opacity(0.10),
                    icon_button(IconName::Search, false, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        if let Some(l) = &mut this.live {
                            l.surface = ActiveSurface::Chat;
                            l.popup = Some(OpenPopup::Commands);
                            window.focus(&l.focus, cx);
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                self.cta_wrap(
                    "sessions-new",
                    8.0,
                    p.text.opacity(0.10),
                    icon_button(IconName::Plus, false, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        if let Some(l) = &mut this.live {
                            l.staged.clear();
                            l.popup = None;
                            l.surface = ActiveSurface::Chat;
                            l.handle.new_session();
                            window.focus(&l.focus, cx);
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                self.cta_wrap(
                    "sessions-collapse",
                    8.0,
                    p.text.opacity(0.10),
                    icon_button(IconName::ChevronsLeft, false, Some(p.muted), p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.left_open = false;
                        cx.notify();
                    }),
                ),
            );

        let needs_count: usize = model
            .groups
            .iter()
            .flat_map(|g| g.rows.iter())
            .filter(|r| matches!(r.status, Status::Needs | Status::Failed))
            .count();
        let needs_label = if needs_count > 0 {
            format!("Needs you {needs_count}")
        } else {
            "Needs you".to_owned()
        };
        let mut filter_bar = div().flex().items_center().gap(px(2.0)).px(px(8.0)).pb(px(10.0)).flex_none();
        for (filter, lbl, id) in [
            (SessionFilter::All, "All".to_owned(), "sessions-filter-all"),
            (SessionFilter::NeedsYou, needs_label, "sessions-filter-needs"),
            (SessionFilter::ThisFolder, "This folder".to_owned(), "sessions-filter-folder"),
        ] {
            let on = live.session_filter == filter;
            filter_bar = filter_bar.child(
                self.cta_wrap(
                    id,
                    6.0,
                    p.text.opacity(0.08),
                    div()
                        .py(px(4.0))
                        .px(px(8.0))
                        .rounded(px(6.0))
                        .bg(if on { p.raised } else { gpui::transparent_black() })
                        .text_size(px(12.0))
                        .whitespace_nowrap()
                        .text_color(if on { p.text } else { p.text2 })
                        .child(SharedString::from(lbl)),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.session_filter = filter;
                            cx.notify();
                        }
                    }),
                ),
            );
        }

        let mut list = div()
            .id("turnout-sessions-scroll")
            .track_scroll(&live.sessions_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .px(px(8.0));

        for group in &model.groups {
            let visible_rows: Vec<_> = group
                .rows
                .iter()
                .filter(|r| match live.session_filter {
                    SessionFilter::All => true,
                    SessionFilter::NeedsYou => matches!(r.status, Status::Needs | Status::Failed) || r.selected,
                    SessionFilter::ThisFolder => r.in_folder,
                })
                .collect();
            if visible_rows.is_empty() {
                continue;
            }
            if let Some(label) = &group.label {
                list = list.child(
                    div()
                        .pt(px(12.0))
                        .pb(px(4.0))
                        .pl(px(22.0))
                        .pr(px(8.0))
                        .text_size(px(12.0))
                        .text_color(p.faint)
                        .child(SharedString::from(label.clone())),
                );
            }
            for row in visible_rows {
                let row_id = row.id.clone();
                let note_color = match row.status {
                    Status::Failed => p.failed,
                    Status::Needs => p.needs,
                    _ => p.muted,
                };
                let mut text_col = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .line_height(px(20.0))
                                    .font_weight(if row.selected { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                                    .child(SharedString::from(row.title.clone())),
                            )
                            .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(row.time.clone()))),
                    );
                if !row.note.is_empty() {
                    text_col = text_col.child(
                        div()
                            .text_size(px(12.0))
                            .line_height(px(18.0))
                            .text_color(note_color)
                            .truncate()
                            .child(SharedString::from(row.note.clone())),
                    );
                }
                let hover_bg = p.text.opacity(0.08);
                let is_selected = row.selected;
                let row_key = SharedString::from(format!("session-row-{}", row.id));
                let row_hover_key = row_key.clone();
                let sheen = self.hover_sheen(row_key.as_ref(), 8.0, hover_bg);
                list = list.child(
                    div()
                        .id(row_key)
                        .relative()
                        .flex()
                        .items_start()
                        .gap(px(8.0))
                        .py(px(match live.spacing {
                            Spacing::Compact => 4.0,
                            Spacing::Comfortable => 6.0,
                        }))
                        .px(px(8.0))
                        .rounded(px(8.0))
                        .bg(if is_selected { p.raised } else { gpui::transparent_black() })
                        .hover(move |s| s.bg(hover_bg))
                        .active(|s| s.top(px(1.0)))
                        .text_size(px(13.0))
                        .text_color(p.text)
                        .cursor_pointer()
                        .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                            this.set_hovered(row_hover_key.clone(), *over, cx);
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                if let Some(l) = &mut this.live {
                                    l.popup = None;
                                    l.surface = ActiveSurface::Chat;
                                    l.handle.open_session(row_id.clone());
                                    window.focus(&l.focus, cx);
                                    cx.notify();
                                }
                            }),
                        )
                        .children(sheen)
                        .child(div().mt(px(7.0)).flex().child(pulsing_status_dot(format!("side-dot-{}", row.id), row.status, p)))
                        .child(text_col),
                );
            }
        }

        let folder_hover_bg = p.hover;
        let folder_hover_border = p.line_strong;
        let folder_active_bg = p.raised;
        let folder_switch = div()
            .id("folder-switch")
            .relative()
            .flex()
            .items_center()
            .gap(px(8.0))
            .py(px(8.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .hover(move |s| s.bg(folder_hover_bg).border_color(folder_hover_border))
            .active(move |s| s.bg(folder_active_bg))
            .text_size(px(13.0))
            .text_color(p.text)
            .cursor_pointer()
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                this.set_hovered(SharedString::from("folder-switch"), *over, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.prompt_switch_folder(cx);
                }),
            )
            .children(self.hover_sheen("folder-switch", 8.0, p.hover.opacity(0.65)))
            .child(turnout_icon(IconName::Folder, 13.0, p.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().line_height(px(20.0)).truncate().child(SharedString::from(model.folder.name.clone())))
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(px(12.0))
                            .line_height(px(18.0))
                            .text_color(p.muted)
                            .truncate()
                            .child(SharedString::from(model.folder.path.clone())),
                    ),
            )
            .child(turnout_icon(IconName::ChevronsUpDown, 13.0, p.muted));

        div()
            .relative()
            .w(px(live.left_width))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.chrome)
            .border_r_1()
            .border_color(p.line)
            .flex_none()
            .child(header)
            .child(filter_bar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .child(vertical_scrollbar(&live.sessions_scroll, p)),
            )
            .child(div().px(px(8.0)).pt(px(6.0)).pb(px(8.0)).child(folder_switch))
            .child(self.render_resize_handle(ResizeTarget::Left, p, cx))
    }

    fn render_live_details(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let model = &live.details;

        let header = div()
            .h(px(44.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .pl(px(16.0))
            .pr(px(8.0))
            .flex_none()
            .text_color(p.text)
            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Details"))
            .child(div().flex_1())
            .child(
                self.cta_wrap(
                    "details-collapse",
                    8.0,
                    p.text.opacity(0.10),
                    icon_button(IconName::ChevronsRight, false, Some(p.muted), p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.right_open = false;
                        cx.notify();
                    }),
                ),
            );

        let usage_header = self
            .cta_wrap(
                "details-sec-usage",
                0.0,
                p.text.opacity(0.06),
                section_header(model.usage_title.clone(), live.usage_open, &model.usage_meta, p),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        l.usage_open = !l.usage_open;
                        l.details = l.handle.load_details(l.usage_open, l.diff.file_count);
                        cx.notify();
                    }
                }),
            );

        let mut scroll_body = div().flex().flex_col().child(usage_header);

        if live.usage_open {
            let mut body = div().flex().flex_col().gap(px(12.0)).pt(px(4.0)).px(px(14.0)).pb(px(14.0));
            for entry in &model.usage {
                match entry {
                    UsageEntry::Meter { provider, label, note, percent, sub_note } => {
                        let pct = (*percent).min(100);
                        let tone = p.usage_tone(pct);
                        body = body.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .text_size(px(13.0))
                                .text_color(p.text)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(brand_mark(*provider, 13.0, p.text2))
                                        .child(div().flex_1().child(SharedString::from(label.clone())))
                                        .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.clone())))
                                        .child(div().font_family(MONO).text_size(px(12.0)).text_color(tone).child(format!("{pct}%"))),
                                )
                                .child(
                                    div()
                                        .h(px(3.0))
                                        .rounded(px(2.0))
                                        .bg(p.line)
                                        .child(div().h(px(3.0)).rounded(px(2.0)).w(gpui::relative(f32::from(pct) / 100.0)).bg(tone)),
                                ),
                        );
                        if let Some(sub) = sub_note {
                            body = body.child(
                                div()
                                    .mt(px(-6.0))
                                    .pl(px(24.0))
                                    .text_size(px(12.0))
                                    .line_height(px(18.0))
                                    .text_color(p.text2)
                                    .child(SharedString::from(sub.clone())),
                            );
                        }
                    }
                    UsageEntry::Row { label, note, percent, value, action } => {
                        let off = !action.is_empty();
                        let mut top = div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().w(px(16.0)).flex_none())
                            .child(div().flex_1().child(SharedString::from(label.clone())));
                        if !note.is_empty() {
                            top = top.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.clone())));
                        }
                        if let Some(pct) = percent {
                            let clamped = (*pct).min(100);
                            let tone = p.usage_tone(clamped);
                            top = top.child(div().font_family(MONO).text_size(px(12.0)).text_color(tone).child(format!("{clamped}%")));
                        }
                        if !value.is_empty() {
                            let bal_tone = if value.starts_with("$-") || value.starts_with("-$") || value == "$0.00" {
                                p.failed
                            } else {
                                p.text
                            };
                            top = top.child(div().font_family(MONO).text_size(px(12.0)).text_color(bal_tone).child(SharedString::from(value.clone())));
                        }
                        if !action.is_empty() {
                            top = top.child(div().text_size(px(12.0)).text_color(p.text2).child(SharedString::from(action.clone())));
                        }
                        let mut item = div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .text_size(px(13.0))
                            .text_color(if off { p.muted } else { p.text })
                            .child(top);
                        if let Some(pct) = percent {
                            let clamped = (*pct).min(100);
                            let tone = p.usage_tone(clamped);
                            item = item.child(
                                div()
                                    .h(px(3.0))
                                    .rounded(px(2.0))
                                    .bg(p.line)
                                    .child(div().h(px(3.0)).rounded(px(2.0)).w(gpui::relative(f32::from(clamped) / 100.0)).bg(tone)),
                            );
                        }
                        body = body.child(item);
                    }
                    UsageEntry::Provider { provider, label, note, windows, value, action } => {
                        let card = render_provider_usage(*provider, label, note, windows, value, action, p);
                        if !action.is_empty() {
                            body = body.child(
                                self.cta_wrap(
                                    SharedString::from(format!("details-setup-{label}")),
                                    6.0,
                                    p.text.opacity(0.08),
                                    card,
                                    cx,
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        if let Some(l) = &mut this.live {
                                            l.settings_section = SettingsSection::ModelsAndRouting;
                                            l.surface = ActiveSurface::Settings;
                                            cx.notify();
                                        }
                                    }),
                                ),
                            );
                        } else {
                            body = body.child(card);
                        }
                    }
                }
            }
            scroll_body = scroll_body.child(body);
        }

        let session_open = live.files_open || live.workers_open;
        let turns_count = live.chat.messages.iter().filter(|m| m.role == ChatRole::User).count();
        let (add_total, del_total) = live
            .diff
            .review
            .side_files
            .iter()
            .fold((0_u32, 0_u32), |(a, d), f| (a + f.add, d + f.del));
        let session_header = div()
            .border_t_1()
            .border_color(p.line)
            .py(px(9.0))
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(turnout_icon(
                if session_open { IconName::ChevronDown } else { IconName::ChevronRight },
                14.0,
                if session_open { p.text2 } else { p.muted },
            ))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .child("This session"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(11.5))
                    .text_color(p.text2)
                    .child(format!(
                        "{turns_count} {} ·",
                        if turns_count == 1 { "turn" } else { "turns" }
                    ))
                    .child(diff_counts(add_total, del_total, p)),
            );
        scroll_body = scroll_body.child(
            self.cta_wrap("details-sec-session", 0.0, p.text.opacity(0.06), session_header, cx).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        let next = !(l.files_open || l.workers_open);
                        l.files_open = next;
                        l.workers_open = next;
                        if next {
                            l.diff = l.handle.read_workspace_diff(&l.chat.workspace);
                        }
                        cx.notify();
                    }
                }),
            ),
        );

        if session_open {
            let mut s_body = div().flex().flex_col().gap(px(10.0)).pt(px(4.0)).px(px(12.0)).pb(px(14.0));
            if !live.chat.background.is_empty() {
                s_body = s_body.child(div().px(px(2.0)).text_size(px(11.0)).text_color(p.muted).child("Workers"));
                for bg in &live.chat.background {
                    let bg_id = format!("bg-{}", bg.chat_id);
                    let st = if bg.waiting {
                        Status::Needs
                    } else if bg.busy {
                        Status::Working
                    } else {
                        Status::Done
                    };
                    s_body = s_body.child(
                        self.cta_wrap(
                            SharedString::from(format!("details-worker-{}", bg.chat_id)),
                            8.0,
                            p.text.opacity(0.08),
                            div()
                                .py(px(5.0))
                                .px(px(8.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .text_color(p.text)
                                .child(status_dot(st, p))
                                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(bg.title.clone()))),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(l) = &mut this.live {
                                    l.handle.open_session(bg_id.clone());
                                    l.surface = ActiveSurface::Chat;
                                    cx.notify();
                                }
                            }),
                        ),
                    );
                }
            }
            if live.diff.review.side_files.is_empty() {
                s_body = s_body.child(
                    div()
                        .px(px(2.0))
                        .text_size(px(12.0))
                        .text_color(p.muted)
                        .child("Working tree clean."),
                );
            } else {
                for (idx, f) in live.diff.review.side_files.iter().enumerate() {
                    let code_color = match f.status {
                        FileStatus::Added => p.added,
                        FileStatus::Deleted => p.failed,
                        FileStatus::Modified => p.text2,
                    };
                    s_body = s_body.child(
                        self.cta_wrap(
                            SharedString::from(format!("details-file-{idx}")),
                            8.0,
                            p.text.opacity(0.08),
                            div()
                                .py(px(5.0))
                                .px(px(8.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .text_color(p.text)
                                .child(div().w(px(12.0)).font_family(MONO).text_color(code_color).child(f.status.code()))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(div().truncate().child(SharedString::from(f.name.clone())))
                                        .children((!f.dir.is_empty()).then(|| {
                                            div()
                                                .font_family(MONO)
                                                .text_size(px(11.0))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(SharedString::from(f.dir.clone()))
                                        })),
                                )
                                .child(diff_counts(f.add, f.del, p)),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(l) = &mut this.live {
                                    l.select_diff_file(idx);
                                    l.surface = ActiveSurface::Changes;
                                    cx.notify();
                                }
                            }),
                        ),
                    );
                }
                s_body = s_body.child(
                    div().pt(px(2.0)).child(
                        self.cta_wrap(
                            "details-review-all",
                            8.0,
                            p.text.opacity(0.10),
                            button("Review all changes", ButtonVariant::Secondary, Some(IconName::Changes), None, p),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if let Some(l) = &mut this.live {
                                    l.diff = l.handle.read_workspace_diff(&l.chat.workspace);
                                    l.surface = ActiveSurface::Changes;
                                    cx.notify();
                                }
                            }),
                        ),
                    ),
                );
            }
            scroll_body = scroll_body.child(s_body);
        }

        div()
            .relative()
            .w(px(live.right_width))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.chrome)
            .border_l_1()
            .border_color(p.line)
            .flex_none()
            .child(header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("details-scroll")
                            .track_scroll(&live.details_scroll)
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(scroll_body),
                    )
                    .child(vertical_scrollbar(&live.details_scroll, p)),
            )
            .child(self.render_resize_handle(ResizeTarget::Right, p, cx))
    }

    fn render_live_chat(
        &self,
        width: f32,
        height: f32,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut root = div().size_full().relative().flex().flex_col();
        let Some(live) = &self.live else {
            return root;
        };
        let show_left = self.left_open && width >= 860.0;
        let show_right = self.right_open && width >= 1040.0;
        let folder_title = live.sidebar.folder.name.clone();
        let elapsed_secs = live.turn_started_at.map(|t| t.elapsed().as_secs());
        let total_stream = live.chat.streaming_text.len();
        let revealed = if !live.chat.busy || cx.reduce_motion() {
            live.revealed_bytes.set(total_stream);
            total_stream
        } else {
            let cur = live.revealed_bytes.get().min(total_stream);
            if cur < total_stream {
                let now = Instant::now();
                let dt = now.saturating_duration_since(live.last_reveal_at.get()).as_secs_f32().clamp(0.001, 0.05);
                live.last_reveal_at.set(now);
                let remaining = total_stream - cur;
                let rate = (remaining as f32 * 14.0).max(90.0);
                let step = ((rate * dt).round() as usize).max(1).min(remaining);
                let mut next = (cur + step).min(total_stream);
                while next < total_stream && !live.chat.streaming_text.is_char_boundary(next) {
                    next += 1;
                }
                live.revealed_bytes.set(next);
                if next < total_stream {
                    window.request_animation_frame();
                }
                next
            } else {
                live.last_reveal_at.set(Instant::now());
                cur
            }
        };
        let mut center_model = center_from_session_state_revealed(
            &live.chat,
            &folder_title,
            &live.draft,
            &live.staged,
            live.popup == Some(OpenPopup::SessionActions),
            live.steps_open,
            elapsed_secs,
            Some(revealed),
        );
        enrich_file_chips(&mut center_model.items, &live.diff.review.files, &live.chat.workspace);
        let session_key = live.current_session_key();
        if let Some(custom) = live.custom_titles.get(&session_key) {
            if let Some(ConversationItem::Heading { title, .. }) = center_model.items.first_mut() {
                *title = custom.clone();
            }
        }
        let context_percent = center_model.composer.percent;

        let transcript = self.render_scrollable_transcript(&center_model.items, p, cx);
        let composer_dock = self.render_interactive_composer(&center_model.composer, window, p, cx);

        let center_col = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        if l.popup.take().is_some() {
                            cx.notify();
                        }
                    }
                }),
            )
            .child(transcript)
            .child(composer_dock);

        let mut body = div().flex_1().min_h_0().flex();
        if show_left {
            body = body.child(self.render_live_sessions(p, cx));
        }
        body = body.child(center_col);
        if show_right {
            body = body.child(self.render_live_details(p, cx));
        }

        root = root.child(self.render_live_title_bar(width, p, cx)).child(body);

        if let Some(popup) = live.popup {
            match popup {
                OpenPopup::Commands => {
                    let menu = self
                        .render_interactive_command_menu(p, cx)
                        .with_animation("popup-commands", smooth_transition(), |el, t| {
                            el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                        });
                    let x = if show_left { live.left_width + 24.0 } else { 24.0 };
                    let y = (height - 690.0).clamp(56.0, 220.0);
                    root = root.child(overlay(x, y, menu));
                }
                OpenPopup::Mode => {
                    let menu = self
                        .render_interactive_mode_menu(p, cx)
                        .with_animation("popup-mode", smooth_transition(), |el, t| {
                            el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                        });
                    let x = if show_left { live.left_width + 70.0 } else { 70.0 };
                    root = root.child(
                        div()
                            .absolute()
                            .left(px(x))
                            .bottom(px(62.0))
                            .flex()
                            .flex_col()
                            .child(menu),
                    );
                }
                OpenPopup::Models => {
                    let menu = self
                        .render_interactive_model_menu(p, cx)
                        .with_animation("popup-models", smooth_transition(), |el, t| {
                            el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                        });
                    let x = if show_left { live.left_width + 132.0 } else { 132.0 };
                    root = root.child(
                        div()
                            .absolute()
                            .left(px(x))
                            .bottom(px(62.0))
                            .flex()
                            .flex_col()
                            .child(menu),
                    );
                }
                OpenPopup::SessionActions => {
                    let menu = self
                        .render_interactive_session_menu(context_percent, p, cx)
                        .with_animation("popup-session", smooth_transition(), |el, t| {
                            el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                        });
                    let right_pad = if show_right { live.right_width + 34.0 } else { 36.0 };
                    let x = (width - right_pad - 300.0).max(24.0);
                    root = root.child(overlay(x, 112.0, menu));
                    if let Some(sub) = live.session_submenu {
                        let sub_el = self
                            .render_interactive_session_submenu(sub, p, cx)
                            .with_animation("popup-session-sub", smooth_transition(), |el, t| {
                                el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                            });
                        let sub_w = 210.0;
                        let sub_x = if x - sub_w - 8.0 >= 16.0 {
                            x - sub_w - 8.0
                        } else {
                            x + 308.0
                        };
                        let sub_y = match sub {
                            SessionSubmenu::Tag => 176.0,
                            SessionSubmenu::Verify => 328.0,
                        };
                        root = root.child(overlay(sub_x, sub_y, sub_el));
                    }
                }
            }
        }
        if let Some(files) = &live.pending_rewind {
            root = root.child(self.render_rewind_confirm_modal(files, p, cx));
        }
        if let Some(msg) = &live.toast {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(20.0))
                    .right(px(if show_right { live.right_width + 20.0 } else { 20.0 }))
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.line_strong)
                    .shadow_md()
                    .font_family(SANS)
                    .text_size(px(12.0))
                    .text_color(p.text)
                    .child(msg.clone()),
            );
        }
        root
    }

    fn render_scrollable_transcript(&self, items: &[ConversationItem], p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let empty_map = HashMap::new();
        let (chat_id, overrides, body_px, copied_key, hovered_rewind) = match &self.live {
            Some(l) => (
                l.chat.chat_id,
                &l.step_overrides,
                f32::from(l.text_size.px()),
                l.copied_key.as_deref(),
                l.hovered_rewind,
            ),
            None => (0, &empty_map, 13.0, None, None),
        };
        let entity_step = cx.entity().downgrade();
        let entity_copy = cx.entity().downgrade();
        let entity_file = cx.entity().downgrade();
        let entity_rewind = cx.entity().downgrade();
        let entity_hover = cx.entity().downgrade();
        let mut inner = render_conversation_interactive_for_chat(
            chat_id,
            items,
            overrides,
            body_px,
            copied_key,
            hovered_rewind,
            TurnActionHandlers {
                on_toggle_step: move |idx: usize, next_open: bool, _: &mut Window, cx: &mut App| {
                    let _ = entity_step.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            l.step_overrides.insert(idx, next_open);
                            cx.notify();
                        }
                    });
                },
                on_copy: move |key: SharedString, text: String, _: &mut Window, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    let _ = entity_copy.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            let expected = key.clone();
                            l.copied_key = Some(key);
                            cx.notify();
                            cx.spawn(async move |weak, cx| {
                                cx.background_executor().timer(Duration::from_millis(1500)).await;
                                let _ = weak.update(cx, |shell, cx| {
                                    if let Some(l) = &mut shell.live {
                                        if l.copied_key.as_ref() == Some(&expected) {
                                            l.copied_key = None;
                                            cx.notify();
                                        }
                                    }
                                });
                            })
                            .detach();
                        }
                    });
                },
                on_open_file: move |path: String, _: &mut Window, cx: &mut App| {
                    let _ = entity_file.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            l.popup = None;
                            l.session_submenu = None;
                            l.diff = l.handle.read_workspace_diff(&l.chat.workspace);
                            if let Some(idx) = find_diff_file_index(&path, &l.diff.review.files, &l.chat.workspace) {
                                l.select_diff_file(idx);
                            }
                            l.surface = ActiveSurface::Changes;
                            cx.notify();
                        }
                    });
                },
                on_rewind: move |_turn_idx: usize, files: Vec<String>, _: &mut Window, cx: &mut App| {
                    let _ = entity_rewind.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            l.popup = None;
                            l.session_submenu = None;
                            l.hovered_rewind = None;
                            l.pending_rewind = Some(files);
                            cx.notify();
                        }
                    });
                },
                on_hover_rewind: move |idx: Option<usize>, _: &mut Window, cx: &mut App| {
                    let _ = entity_hover.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            if l.hovered_rewind != idx {
                                l.hovered_rewind = idx;
                                cx.notify();
                            }
                        }
                    });
                },
            },
            p,
        );
        if let Some(ConversationItem::Heading { .. }) = items.first() {
            let hover_bg = p.text.opacity(0.10);
            let more_hit = div()
                .id("session-more-btn")
                .absolute()
                .top(px(32.0))
                .right(px(24.0))
                .size(px(28.0))
                .rounded(px(8.0))
                .hover(move |s| s.bg(hover_bg))
                .cursor_pointer()
                .on_hover(cx.listener(|this, over: &bool, _, cx| {
                    this.set_hovered(SharedString::from("session-more-btn"), *over, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(l) = &mut this.live {
                            l.popup = if l.popup == Some(OpenPopup::SessionActions) {
                                None
                            } else {
                                Some(OpenPopup::SessionActions)
                            };
                            cx.notify();
                        }
                    }),
                )
                .children(self.hover_sheen("session-more-btn", 8.0, hover_bg));
            inner = inner.relative().child(more_hit);
        }
        let pin_hook = self.live.as_ref().filter(|l| l.pin_to_bottom).map(|l| {
            let scroll = l.transcript_scroll.clone();
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    let max_y = f32::from(scroll.max_offset().y);
                    let scrolled = (-f32::from(scroll.offset().y)).max(0.0);
                    let gap = max_y - scrolled;
                    if max_y > 0.5 && gap > 0.5 {
                        if gap <= 1.5 {
                            scroll.set_offset(point(px(0.0), px(-max_y)));
                        } else {
                            let step = (gap * 0.28).max(1.5).min(gap);
                            scroll.set_offset(point(px(0.0), px(-(scrolled + step))));
                            window.request_animation_frame();
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .into_any_element()
        });
        let scroll_el = div()
            .id("turnout-transcript-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .when_some(self.live.as_ref(), |el, l| el.track_scroll(&l.transcript_scroll))
            .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, _| {
                if ev.delta.pixel_delta(px(20.0)).y > px(0.0) {
                    if let Some(l) = &mut this.live {
                        l.pin_to_bottom = false;
                    }
                }
            }))
            .child(inner.w_full().min_w_0());
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(scroll_el)
            .children(pin_hook)
            .children(self.live.as_ref().map(|l| vertical_scrollbar(&l.transcript_scroll, p)))
            .into_any_element()
    }

    fn render_interactive_composer(
        &self,
        spec: &ComposerSpec,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let focused = live.focus.is_focused(window);
        let drag_active = live.drag_over_files && cx.has_active_drag();
        let border = if drag_active {
            p.text
        } else if spec.approval.is_some() {
            Palette::rgba_hex(0xD9A441, 0.40)
        } else if focused {
            p.text2
        } else {
            p.line_strong
        };

        let mut box_el = div()
            .w_full()
            .rounded(px(14.0))
            .border_1()
            .border_color(border)
            .bg(p.surface)
            .overflow_hidden()
            .font_family(SANS)
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if let Some(l) = &this.live {
                        window.focus(&l.focus, cx);
                    }
                }),
            );

        if let Some(perm) = &live.chat.pending_permission {
            let req_allow = perm.request_id.clone();
            let req_deny = perm.request_id.clone();
            let req_always = perm.request_id.clone();
            let bar = div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .py(px(10.0))
                .pl(px(16.0))
                .pr(px(12.0))
                .bg(Palette::rgba_hex(0xD9A441, 0.10))
                .border_b_1()
                .border_color(Palette::rgba_hex(0xD9A441, 0.28))
                .text_size(px(13.0))
                .text_color(p.text)
                .child(status_dot(Status::Needs, p))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_baseline()
                        .gap(px(6.0))
                        .min_w_0()
                        .child(format!("{} wants to run", perm.tool))
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(px(12.0))
                                .truncate()
                                .child(SharedString::from(perm.summary.clone())),
                        ),
                )
                .children(perm.can_always.then(|| {
                    self.cta_wrap(
                        "approval-always",
                        8.0,
                        p.text.opacity(0.10),
                        button(
                            perm.always_label.clone().unwrap_or_else(|| "Always allow".into()),
                            ButtonVariant::Secondary,
                            None,
                            None,
                            p,
                        ),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.handle.answer_permission(req_always.clone(), ChatDecision::AllowAlways);
                                cx.notify();
                            }
                        }),
                    )
                }))
                .child(
                    self.cta_wrap(
                        "approval-deny",
                        8.0,
                        p.text.opacity(0.10),
                        button("Not now", ButtonVariant::Ghost, None, None, p),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.handle.answer_permission(req_deny.clone(), ChatDecision::Deny);
                                cx.notify();
                            }
                        }),
                    ),
                )
                .child(
                    self.cta_wrap(
                        "approval-run",
                        8.0,
                        p.bg.opacity(0.14),
                        button("Run", ButtonVariant::Attention, None, Some("⌘↵"), p),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.handle.answer_permission(req_allow.clone(), ChatDecision::Allow);
                                cx.notify();
                            }
                        }),
                    ),
                );
            box_el = box_el.child(bar);
        }

        if !live.chat.queued.is_empty() {
            let mut q_col = div()
                .mx(px(12.0))
                .mt(px(10.0))
                .p(px(4.0))
                .rounded(px(8.0))
                .bg(p.well)
                .border_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .py(px(4.0))
                        .px(px(8.0))
                        .text_size(px(12.0))
                        .child(div().text_color(p.text2).font_weight(FontWeight::MEDIUM).child("Queued"))
                        .child(div().text_color(p.faint).child(format!("{}", live.chat.queued.len()))),
                );
            let row_hover = p.raised;
            for (idx, q) in live.chat.queued.iter().enumerate() {
                let qid = q.id;
                let summary = match (q.prompt.trim().is_empty(), q.attachments.len()) {
                    (true, 0) => String::new(),
                    (true, 1) => q.attachments[0].name.clone(),
                    (true, n) => format!("{} + {} more", q.attachments[0].name, n - 1),
                    (false, 0) => q.prompt.clone(),
                    (false, 1) => format!("{} · {}", q.prompt, q.attachments[0].name),
                    (false, n) => format!("{} · {n} files", q.prompt),
                };
                q_col = q_col.child(
                    div()
                        .id(SharedString::from(format!("queued-row-{qid}")))
                        .h(px(32.0))
                        .pl(px(8.0))
                        .pr(px(4.0))
                        .rounded(px(6.0))
                        .hover(move |s| s.bg(row_hover))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(13.0))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.edit_queued_message(qid, window, cx);
                            }),
                        )
                        .child(div().w(px(16.0)).font_family(MONO).text_size(px(12.0)).text_color(p.faint).child(format!("{}", idx + 1)))
                        .child(div().flex_1().min_w_0().truncate().text_color(p.text).child(SharedString::from(summary)))
                        .child(
                            icon_button(IconName::Edit, false, None, p)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.edit_queued_message(qid, window, cx);
                                    }),
                                ),
                        )
                        .child(
                            icon_button(IconName::Close, false, None, p)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(l) = &mut this.live {
                                            if l.handle.unqueue(qid) {
                                                l.chat.queued.retain(|m| m.id != qid);
                                                cx.notify();
                                            }
                                        }
                                    }),
                                ),
                        ),
                );
            }
            box_el = box_el.child(q_col);
        }

        if !live.staged.is_empty() {
            let chips = composer_attachments_from_staged(&live.staged);
            let mut row = div().pt(px(12.0)).px(px(12.0)).flex().flex_wrap().gap(px(8.0));
            for (idx, chip) in chips.iter().enumerate() {
                row = row.child(
                    render_composer_attachment(chip, p)
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(l) = &mut this.live {
                                    if idx < l.staged.len() {
                                        l.staged.remove(idx);
                                        cx.notify();
                                    }
                                }
                            }),
                        ),
                );
            }
            box_el = box_el.child(row);
        }

        let focus = live.focus.clone();
        let entity = cx.entity();
        let ime_canvas = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, entity.clone()), cx);
            },
        )
        .absolute()
        .inset_0();

        let has_text = !spec.text.is_empty();
        let text_size = f32::from(live.text_size.px());
        let line_h = text_size + 7.0;
        let mut text_inner = div()
            .id("composer-text-area")
            .relative()
            .pt(px(12.0))
            .px(px(16.0))
            .pb(px(4.0))
            .min_h(px(44.0))
            .max_h(px(160.0))
            .overflow_y_scroll()
            .text_size(px(text_size))
            .line_height(px(line_h))
            .cursor(CursorStyle::IBeam)
            .text_color(if has_text { p.text } else { p.muted })
            .child(ime_canvas);

        let caret_bar = || {
            div()
                .w(px(1.5))
                .h(px(text_size + 3.0))
                .rounded(px(1.0))
                .bg(p.text)
                .flex_none()
        };

        if has_text {
            let sel = live.selection_range();
            let caret = live.cursor.min(live.draft.len());
            let mut lines_col = div().w_full().min_w_0().flex().flex_col();
            let mut offset = 0_usize;
            for line_str in live.draft.split('\n') {
                let line_start = offset;
                let line_end = line_start + line_str.len();
                let mut line_row = div().w_full().min_w_0().min_h(px(line_h)).flex().flex_wrap().items_center();

                if !sel.is_empty() && sel.start < line_end && sel.end > line_start {
                    let s0 = sel.start.max(line_start) - line_start;
                    let s1 = sel.end.min(line_end) - line_start;
                    if s0 > 0 {
                        line_row = line_row.child(SharedString::from(line_str[..s0].to_owned()));
                    }
                    line_row = line_row.child(
                        div()
                            .bg(p.text.opacity(0.22))
                            .rounded(px(3.0))
                            .child(SharedString::from(line_str[s0..s1].to_owned())),
                    );
                    if s1 < line_str.len() {
                        line_row = line_row.child(SharedString::from(line_str[s1..].to_owned()));
                    }
                } else if focused && sel.is_empty() && caret >= line_start && caret <= line_end {
                    let rel = caret - line_start;
                    if rel > 0 {
                        line_row = line_row.child(SharedString::from(line_str[..rel].to_owned()));
                    }
                    line_row = line_row.child(caret_bar());
                    if rel < line_str.len() {
                        line_row = line_row.child(SharedString::from(line_str[rel..].to_owned()));
                    }
                } else if line_str.is_empty() {
                    line_row = line_row.child(" ");
                } else {
                    line_row = line_row.child(SharedString::from(line_str.to_owned()));
                }
                lines_col = lines_col.child(line_row);
                offset = line_end + 1;
            }
            text_inner = text_inner.child(lines_col);
        } else {
            let mut ph_row = div().flex().items_center().gap(px(2.0));
            if focused {
                ph_row = ph_row.child(caret_bar());
            }
            ph_row = ph_row.child(SharedString::from(spec.placeholder.clone()));
            text_inner = text_inner.child(ph_row);
        }
        box_el = box_el.child(text_inner);

        let attach_btn = self
            .cta_wrap(
                "composer-attach",
                8.0,
                p.text.opacity(0.10),
                div()
                    .size(px(30.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .child(turnout_icon(IconName::Attach, 15.0, p.text2)),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.prompt_attach_files(cx);
                }),
            );

        let mode_btn = self.render_compact_mode_button(&spec.mode, p, cx);

        let model_pill = div()
            .py(px(5.0))
            .px(px(9.0))
            .rounded(px(7.0))
            .bg(p.hover)
            .flex()
            .items_center()
            .gap(px(7.0))
            .text_size(px(12.0))
            .text_color(p.text)
            .flex_none()
            .child(brand_mark(spec.provider, 14.0, p.text))
            .child(SharedString::from(base_model_id(&spec.model).to_owned()))
            .child(div().text_color(p.muted).child(if live.work_for_hours {
                "Work for hours"
            } else {
                live.effort
            }))
            .children(live.chat.orchestrate.then(|| turnout_icon(IconName::Orchestrate, 12.0, p.muted)));

        let model_btn = self
            .cta_wrap("composer-model", 7.0, p.text.opacity(0.10), model_pill, cx)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        if l.popup == Some(OpenPopup::Models) {
                            l.popup = None;
                            l.model_submenu = None;
                        } else {
                            l.popup = Some(OpenPopup::Models);
                            l.model_submenu = match &l.chat.pin {
                                ChatPin::Provider { provider } | ChatPin::Model { provider, .. } => {
                                    Some(ModelSubmenu::Provider(*provider))
                                }
                                ChatPin::Auto => None,
                            };
                        }
                        cx.notify();
                    }
                }),
            );

        let mut controls = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .pt(px(6.0))
            .px(px(10.0))
            .pb(px(10.0))
            .child(attach_btn)
            .child(mode_btn)
            .child(model_btn)
            .child(div().flex_1())
            .child(usage_ring(spec.percent, p))
            .child(div().w(px(8.0)));

        if spec.running {
            let queue_label = if spec.queued > 0 {
                format!("Queue · {}", spec.queued)
            } else {
                "Queue".to_owned()
            };
            controls = controls
                .child(
                    self.cta_wrap(
                        "composer-stop",
                        8.0,
                        p.text.opacity(0.10),
                        button("Stop", ButtonVariant::Secondary, Some(IconName::Stop), Some("Esc"), p),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.handle.cancel_turn();
                                cx.notify();
                            }
                        }),
                    ),
                )
                .child(div().w(px(4.0)))
                .child(
                    self.cta_wrap(
                        "composer-queue",
                        8.0,
                        p.bg.opacity(0.14),
                        button(queue_label, ButtonVariant::Primary, Some(IconName::ArrowRight), None, p),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.submit_live(cx);
                        }),
                    ),
                );
        } else {
            let ready = has_text || !live.staged.is_empty();
            let send_hover = if ready { p.bg.opacity(0.16) } else { p.text.opacity(0.12) };
            controls = controls.child(
                self.cta_wrap(
                    "composer-send",
                    8.0,
                    send_hover,
                    div()
                        .size(px(30.0))
                        .rounded(px(8.0))
                        .bg(if ready { p.text } else { p.raised })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(turnout_icon(IconName::ArrowRight, 15.0, if ready { p.bg } else { p.muted })),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.submit_live(cx);
                    }),
                ),
            );
        }
        box_el = box_el.child(controls);
        div().flex().flex_col().px(px(24.0)).pb(px(16.0)).flex_none().child(box_el)
    }

    fn render_compact_mode_button(&self, current: &str, p: &Palette, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let open = self.live.as_ref().is_some_and(|l| l.popup == Some(OpenPopup::Mode));
        let icon = match current {
            "Ask" => IconName::Ask,
            "Edit" => IconName::Edit,
            "Plan" => IconName::Plan,
            _ => IconName::AutoMode,
        };
        let pill = div()
            .py(px(4.0))
            .px(px(8.0))
            .rounded(px(7.0))
            .bg(if open { p.hover } else { gpui::transparent_black() })
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(12.0))
            .text_color(if open { p.text } else { p.text2 })
            .flex_none()
            .child(turnout_icon(icon, 13.0, if open { p.text } else { p.muted }))
            .child(SharedString::from(current.to_owned()));
        self.cta_wrap("composer-mode", 7.0, p.text.opacity(0.10), pill, cx)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.model_submenu = None;
                        l.popup = if l.popup == Some(OpenPopup::Mode) {
                            None
                        } else {
                            Some(OpenPopup::Mode)
                        };
                        cx.notify();
                    }
                }),
            )
    }

    fn render_interactive_mode_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let current = self.live.as_ref().map_or(ChatMode::Auto, |l| l.chat.mode);
        let mut items: Vec<AnyElement> = Vec::new();
        for (label, hint, mode) in [
            ("Ask", "Ask before edits & commands", ChatMode::Ask),
            ("Edit", "Allow edits, ask commands", ChatMode::Edit),
            ("Plan", "Read & plan only", ChatMode::Plan),
            ("Auto", "Run edits & commands freely", ChatMode::Auto),
        ] {
            let on = mode == current;
            items.push(
                self.cta_wrap(
                    SharedString::from(format!("mode-opt-{label}")),
                    6.0,
                    p.text.opacity(0.08),
                    menu_item(
                        &MenuRowSpec {
                            label: label.into(),
                            hint: hint.into(),
                            checked: on,
                            active: on,
                            ..MenuRowSpec::default()
                        },
                        p,
                    ),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(l) = &mut this.live {
                            l.chat.mode = mode;
                            l.handle.set_mode(mode);
                            l.popup = None;
                            cx.notify();
                        }
                    }),
                )
                .into_any_element(),
            );
        }
        menu_box(276.0, items, p).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    fn render_interactive_command_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let filtered = filtered_slash_commands(&live.draft);
        let mut entries = Vec::new();
        let mut last_group = "";
        for (idx, spec) in filtered.iter().enumerate() {
            if spec.group != last_group {
                last_group = spec.group;
                entries.push(CommandMenuEntry::Group(spec.group.into()));
            }
            entries.push(CommandMenuEntry::Command {
                label: spec.label.into(),
                hint: spec.hint.into(),
                command: spec.command.into(),
                active: idx == live.command_index,
            });
        }
        let model = CommandMenuModel {
            width: 540.0,
            height: 540.0,
            title: "Commands".into(),
            hint: if live.draft.starts_with('/') {
                format!("Filtering '{}'", live.draft)
            } else {
                "Type / in the box to filter".into()
            },
            keys: "↑↓ Enter Esc".into(),
            footer: "Click any command or use arrow keys + Enter".into(),
            footer_label: "Shortcut".into(),
            footer_keys: "⌘K".into(),
            entries: Vec::new(),
        };

        let mut list = div()
            .id("turnout-commands-scroll")
            .track_scroll(&live.commands_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .p(px(4.0));

        let mut cmd_idx = 0_usize;
        for entry in entries {
            match entry {
                CommandMenuEntry::Group(title) => {
                    list = list.child(
                        div()
                            .pt(px(6.0))
                            .pb(px(2.0))
                            .px(px(8.0))
                            .text_size(px(12.0))
                            .text_color(p.faint)
                            .child(SharedString::from(title)),
                    );
                }
                CommandMenuEntry::Command { label, hint, command, active } => {
                    let this_idx = cmd_idx;
                    let cmd_str = command.clone();
                    cmd_idx += 1;
                    let hover_bg = p.text.opacity(0.08);
                    let row_key = SharedString::from(format!("cmd-row-{this_idx}"));
                    let hover_key = row_key.clone();
                    let sheen = self.hover_sheen(row_key.as_ref(), 6.0, hover_bg);
                    list = list.child(
                        div()
                            .id(row_key)
                            .relative()
                            .h(px(28.0))
                            .px(px(8.0))
                            .rounded(px(6.0))
                            .bg(if active { p.hover } else { gpui::transparent_black() })
                            .hover(move |s| s.bg(hover_bg))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .text_color(p.text)
                            .flex_none()
                            .cursor_pointer()
                            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                                this.set_hovered(hover_key.clone(), *over, cx);
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(l) = &mut this.live {
                                        l.command_index = this_idx;
                                        let flip = Self::execute_slash(l, &cmd_str, cx);
                                        if flip {
                                            this.mode = match this.mode {
                                                ThemeMode::Dark | ThemeMode::System => ThemeMode::Light,
                                                ThemeMode::Light => ThemeMode::Dark,
                                            };
                                        }
                                        cx.notify();
                                    }
                                }),
                            )
                            .children(sheen)
                            .child(div().whitespace_nowrap().child(SharedString::from(label)))
                            .children((!hint.is_empty()).then(|| {
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.muted)
                                    .truncate()
                                    .child(SharedString::from(hint))
                            }))
                            .child(div().flex_1())
                            .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.muted).child(SharedString::from(command))),
                    );
                }
            }
        }

        div()
            .w(px(model.width))
            .h(px(model.height))
            .rounded(px(10.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.line_strong)
            .overflow_hidden()
            .font_family(SANS)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(40.0))
                    .px(px(12.0))
                    .border_b_1()
                    .border_color(p.line)
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(13.0))
                    .flex_none()
                    .child(div().text_color(p.text).font_weight(FontWeight::MEDIUM).child(model.title))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child(model.hint))
                    .child(div().flex_1())
                    .child(kbd("↑↓", false, p))
                    .child(kbd("Enter", false, p))
                    .child(kbd("Esc", false, p)),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .child(vertical_scrollbar(&live.commands_scroll, p)),
            )
            .child(
                div()
                    .h(px(36.0))
                    .px(px(12.0))
                    .border_t_1()
                    .border_color(p.line)
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(p.muted)
                    .flex_none()
                    .child(model.footer)
                    .child(div().flex_1())
                    .child(model.footer_label)
                    .child(kbd(&model.footer_keys, false, p)),
            )
    }

    fn render_interactive_model_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let pin = &live.chat.pin;
        let is_auto = matches!(pin, ChatPin::Auto);

        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(
            self.cta_wrap_submenu(
                "model-opt-auto",
                5.0,
                p.text.opacity(0.08),
                Some(None),
                div()
                    .py(px(5.0))
                    .px(px(8.0))
                    .rounded(px(5.0))
                    .bg(if is_auto { p.hover } else { gpui::transparent_black() })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(p.text)
                    .child(turnout_icon(IconName::Auto, 14.0, p.text2))
                    .child(div().flex_1().child("Auto"))
                    .children(is_auto.then(|| turnout_icon(IconName::Done, 12.0, p.text))),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.chat.pin = ChatPin::Auto;
                        l.handle.set_pin(ChatPin::Auto);
                        l.popup = None;
                        l.model_submenu = None;
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
        );

        for (key, mark, label) in [
            (ProviderKey::Claude, ProviderMark::Claude, "Claude"),
            (ProviderKey::Codex, ProviderMark::Codex, "Codex"),
            (ProviderKey::Antigravity, ProviderMark::Antigravity, "Antigravity"),
            (ProviderKey::DeepSeek, ProviderMark::DeepSeek, "DeepSeek"),
            (ProviderKey::Grok, ProviderMark::Grok, "Grok"),
        ] {
            let submenu_open = live.model_submenu == Some(ModelSubmenu::Provider(key));
            let pinned_model = match pin {
                ChatPin::Model { provider, model } if *provider == key => Some(base_model_id(model).to_owned()),
                ChatPin::Provider { provider } if *provider == key => Some("Auto".to_owned()),
                _ => None,
            };
            let is_ready = live
                .chat
                .providers
                .iter()
                .find(|s| s.provider == key)
                .is_none_or(|s| s.ready);
            let opt_id = SharedString::from(format!("model-opt-{label}"));
            let active_row = submenu_open || pinned_model.is_some();
            rows.push(
                self.cta_wrap_submenu(
                    opt_id,
                    5.0,
                    p.text.opacity(0.08),
                    is_ready.then_some(Some(ModelSubmenu::Provider(key))),
                    div()
                        .py(px(5.0))
                        .px(px(8.0))
                        .rounded(px(5.0))
                        .bg(if active_row && is_ready { p.hover } else { gpui::transparent_black() })
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(12.0))
                        .text_color(if is_ready { p.text } else { p.muted })
                        .child(brand_mark(mark, 14.0, if is_ready { p.text } else { p.muted }))
                        .child(div().flex_1().whitespace_nowrap().child(label))
                        .children(pinned_model.map(|hint| {
                            div()
                                .max_w(px(84.0))
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(p.text2)
                                .child(SharedString::from(hint))
                        }))
                        .child(if is_ready {
                            turnout_icon(IconName::ChevronRight, 14.0, if active_row { p.muted } else { p.faint }).into_any_element()
                        } else {
                            div().text_size(px(11.0)).text_color(p.text2).underline().child("Set up").into_any_element()
                        }),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(l) = &mut this.live {
                            if is_ready {
                                l.model_submenu = Some(ModelSubmenu::Provider(key));
                            } else {
                                l.popup = None;
                                l.model_submenu = None;
                                l.settings_section = SettingsSection::ModelsAndRouting;
                                l.surface = ActiveSurface::Settings;
                            }
                            cx.notify();
                        }
                    }),
                )
                .into_any_element(),
            );
        }

        rows.push(div().h(px(1.0)).my(px(3.0)).mx(px(4.0)).bg(p.line_strong).flex_none().into_any_element());
        let effort_open = live.model_submenu == Some(ModelSubmenu::Effort);
        rows.push(
            self.cta_wrap_submenu(
                "model-opt-effort",
                5.0,
                p.text.opacity(0.08),
                Some(Some(ModelSubmenu::Effort)),
                div()
                    .py(px(5.0))
                    .px(px(8.0))
                    .rounded(px(5.0))
                    .bg(if effort_open { p.hover } else { gpui::transparent_black() })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(p.text)
                    .child(turnout_icon(IconName::Effort, 14.0, p.text2))
                    .child(div().flex_1().child("Effort"))
                    .child(div().text_color(p.text2).child(if live.work_for_hours { "Hours" } else { live.effort }))
                    .child(turnout_icon(IconName::ChevronRight, 14.0, p.muted)),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.model_submenu = Some(ModelSubmenu::Effort);
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
        );

        let orch = live.chat.orchestrate;
        let compact_switch = div()
            .w(px(22.0))
            .h(px(13.0))
            .rounded(px(8.0))
            .p(px(2.0))
            .bg(if orch { p.text } else { p.line_strong })
            .flex()
            .items_center()
            .justify_end()
            .when(!orch, |el| el.justify_start())
            .flex_none()
            .child(
                div()
                    .size(px(9.0))
                    .rounded(px(6.0))
                    .bg(if orch { p.bg } else { p.muted }),
            );
        rows.push(
            self.cta_wrap(
                "model-opt-orchestrate",
                5.0,
                p.text.opacity(0.08),
                div()
                    .py(px(5.0))
                    .px(px(8.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(p.text)
                    .child(turnout_icon(IconName::Orchestrate, 14.0, p.text2))
                    .child(div().flex_1().child("Orchestrate"))
                    .child(compact_switch),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        let next = !l.chat.orchestrate;
                        l.chat.orchestrate = next;
                        l.handle.set_orchestrate(next);
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
        );

        let primary = div()
            .w(px(208.0))
            .p(px(4.0))
            .rounded(px(9.0))
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .shadow_lg()
            .font_family(SANS)
            .flex()
            .flex_col()
            .gap(px(1.0))
            .children(rows);
        let mut wrap = div()
            .flex()
            .items_end()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(primary);

        if let Some(sub) = live.model_submenu {
            let bottom_pad = match sub {
                ModelSubmenu::Effort | ModelSubmenu::Provider(ProviderKey::Grok) => 0.0,
                ModelSubmenu::Provider(ProviderKey::Claude) => 104.0,
                ModelSubmenu::Provider(ProviderKey::Codex) => 78.0,
                ModelSubmenu::Provider(ProviderKey::Antigravity) => 52.0,
                ModelSubmenu::Provider(ProviderKey::DeepSeek) => 26.0,
            };
            wrap = wrap.child(div().pl(px(6.0)).pb(px(bottom_pad)).child(self.render_model_submenu(sub, p, cx)));
        }
        wrap
    }

    fn render_model_submenu(&self, sub: ModelSubmenu, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let mut items: Vec<AnyElement> = Vec::new();
        match sub {
            ModelSubmenu::Provider(provider) => {
                let is_provider_auto = matches!(&live.chat.pin, ChatPin::Provider { provider: k } if *k == provider);
                items.push(
                    self.cta_wrap(
                        SharedString::from(format!("sub-auto-{provider:?}")),
                        5.0,
                        p.text.opacity(0.08),
                        div()
                            .py(px(5.0))
                            .px(px(8.0))
                            .rounded(px(5.0))
                            .bg(if is_provider_auto { p.hover } else { gpui::transparent_black() })
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(12.0))
                            .text_color(p.text)
                            .child(div().flex_1().truncate().child("Auto"))
                            .children(is_provider_auto.then(|| turnout_icon(IconName::Done, 12.0, p.text))),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                let next = ChatPin::Provider { provider };
                                l.chat.pin = next.clone();
                                l.handle.set_pin(next);
                                l.popup = None;
                                l.model_submenu = None;
                                cx.notify();
                            }
                        }),
                    )
                    .into_any_element(),
                );
                let groups = grouped_provider_models(&live.chat.models, provider);
                if !groups.is_empty() {
                    items.push(div().h(px(1.0)).my(px(3.0)).mx(px(4.0)).bg(p.line_strong).flex_none().into_any_element());
                }
                for (base, variants) in groups {
                    let is_checked = matches!(
                        &live.chat.pin,
                        ChatPin::Model { provider: k, model } if *k == provider && base_model_id(model) == base
                    );
                    let resolved = resolve_model_for_effort(&base, &variants, live.effort);
                    items.push(
                        self.cta_wrap(
                            SharedString::from(format!("sub-model-{base}")),
                            5.0,
                            p.text.opacity(0.08),
                            div()
                                .py(px(5.0))
                                .px(px(8.0))
                                .rounded(px(5.0))
                                .bg(if is_checked { p.hover } else { gpui::transparent_black() })
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .text_color(p.text)
                                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(base)))
                                .children(is_checked.then(|| turnout_icon(IconName::Done, 12.0, p.text))),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(l) = &mut this.live {
                                    let next = ChatPin::Model {
                                        provider,
                                        model: resolved.clone(),
                                    };
                                    l.chat.pin = next.clone();
                                    l.handle.set_pin(next);
                                    l.popup = None;
                                    l.model_submenu = None;
                                    cx.notify();
                                }
                            }),
                        )
                        .into_any_element(),
                    );
                }
                div()
                    .relative()
                    .w(px(210.0))
                    .p(px(4.0))
                    .rounded(px(9.0))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.line_strong)
                    .shadow_lg()
                    .font_family(SANS)
                    .child(
                        div()
                            .id("model-submenu-scroll")
                            .track_scroll(&live.model_submenu_scroll)
                            .max_h(px(260.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .children(items),
                    )
                    .child(vertical_scrollbar(&live.model_submenu_scroll, p))
            }
            ModelSubmenu::Effort => {
                for (level, hint) in [
                    ("Default", "Model decides"),
                    ("Auto", "Follows the model"),
                ] {
                    let checked = !live.work_for_hours && live.effort == level;
                    items.push(
                        self.cta_wrap(
                            SharedString::from(format!("sub-effort-{level}")),
                            6.0,
                            p.text.opacity(0.08),
                            menu_item(
                                &MenuRowSpec {
                                    label: level.into(),
                                    hint: hint.into(),
                                    checked,
                                    active: checked,
                                    ..MenuRowSpec::default()
                                },
                                p,
                            ),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(l) = &mut this.live {
                                    l.work_for_hours = false;
                                    l.effort = level;
                                    sync_pinned_model_effort(l);
                                    l.popup = None;
                                    l.model_submenu = None;
                                }
                                this.persist_prefs();
                                cx.notify();
                            }),
                        )
                        .into_any_element(),
                    );
                }
                items.push(menu_divider(p).into_any_element());
                for level in ["Low", "Medium", "High"] {
                    let checked = !live.work_for_hours && live.effort == level;
                    items.push(
                        self.cta_wrap(
                            SharedString::from(format!("sub-effort-{level}")),
                            6.0,
                            p.text.opacity(0.08),
                            menu_item(
                                &MenuRowSpec {
                                    label: level.into(),
                                    checked,
                                    active: checked,
                                    ..MenuRowSpec::default()
                                },
                                p,
                            ),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(l) = &mut this.live {
                                    l.work_for_hours = false;
                                    l.effort = level;
                                    sync_pinned_model_effort(l);
                                    l.popup = None;
                                    l.model_submenu = None;
                                }
                                this.persist_prefs();
                                cx.notify();
                            }),
                        )
                        .into_any_element(),
                    );
                }
                items.push(menu_divider(p).into_any_element());
                let wfh = live.work_for_hours;
                let wfh_switch = div()
                    .w(px(22.0))
                    .h(px(13.0))
                    .rounded(px(8.0))
                    .p(px(2.0))
                    .bg(if wfh { p.text } else { p.line_strong })
                    .flex()
                    .items_center()
                    .justify_end()
                    .when(!wfh, |el| el.justify_start())
                    .flex_none()
                    .child(div().size(px(9.0)).rounded(px(6.0)).bg(if wfh { p.bg } else { p.muted }));
                items.push(
                    self.cta_wrap(
                        "sub-effort-work-for-hours",
                        6.0,
                        p.text.opacity(0.08),
                        div()
                            .min_h(px(28.0))
                            .px(px(8.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .text_color(p.text)
                            .child(div().flex_1().child("Work for hours"))
                            .child(wfh_switch),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.work_for_hours = !l.work_for_hours;
                            }
                            this.persist_prefs();
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
                );
                items.push(
                    div()
                        .px(px(8.0))
                        .pt(px(2.0))
                        .pb(px(4.0))
                        .text_size(px(11.5))
                        .text_color(p.muted)
                        .child("Codex only. Replaces the effort level.")
                        .into_any_element(),
                );
                div()
                    .w(px(250.0))
                    .p(px(6.0))
                    .rounded(px(12.0))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.line_strong)
                    .shadow_lg()
                    .font_family(SANS)
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .children(items)
            }
        }
    }

    fn render_interactive_session_menu(
        &self,
        context_percent: u8,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(live) = &self.live else {
            return menu_box(300.0, Vec::new(), p);
        };
        let session_key = live.current_session_key();
        let is_pinned = live.pinned_sessions.contains(&session_key);
        let current_tag = live.session_tags.get(&session_key).cloned().unwrap_or_default();
        let show_reasoning = live.show_reasoning;
        let verify_mode = live.verify_mode;
        let active_sub = live.session_submenu;
        let pct = context_percent.min(100);
        let pct_label = SharedString::from(format!("{pct}% full"));
        let bar_ratio = f32::from(pct) / 100.0;
        let hover_bg = p.hover;

        let compact_meter = self
            .cta_wrap(
                "session-act-compact",
                6.0,
                p.text.opacity(0.06),
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .pt(px(6.0))
                    .px(px(8.0))
                    .pb(px(8.0))
                    .rounded(px(6.0))
                    .bg(p.hover)
                    .text_size(px(13.0))
                    .text_color(p.text)
                    .child(
                        div()
                            .h(px(16.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(turnout_icon(IconName::Layers, 13.0, p.text))
                            .child(div().flex_1().child("Compact the chat"))
                            .child(div().text_size(px(12.0)).text_color(p.text2).child(pct_label)),
                    )
                    .child(
                        div()
                            .ml(px(24.0))
                            .h(px(3.0))
                            .rounded(px(2.0))
                            .bg(p.line_strong)
                            .child(div().h(px(3.0)).w(gpui::relative(bar_ratio)).rounded(px(2.0)).bg(p.text2)),
                    )
                    .child(
                        div()
                            .ml(px(24.0))
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .text_color(p.muted)
                            .child("Sums up the chat so far and carries on in a fresh one with more room"),
                    ),
                cx,
            )
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                if *over {
                    if let Some(l) = &mut this.live {
                        if l.session_submenu.take().is_some() {
                            cx.notify();
                        }
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.session_submenu = None;
                        let _ = Self::execute_slash(l, "/compact", cx);
                        cx.notify();
                    }
                }),
            )
            .into_any_element();

        let reasoning_switch = self
            .cta_wrap(
                "session-act-reasoning",
                6.0,
                p.text.opacity(0.08),
                div()
                    .h(px(28.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .hover(move |s| s.bg(hover_bg))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(13.0))
                    .text_color(p.text)
                    .child(turnout_icon(IconName::Brain, 13.0, p.text2))
                    .child(div().flex_1().child("Show the model's reasoning"))
                    .child(switch_pill(show_reasoning, false, p)),
                cx,
            )
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                if *over {
                    if let Some(l) = &mut this.live {
                        if l.session_submenu.take().is_some() {
                            cx.notify();
                        }
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.show_reasoning = !l.show_reasoning;
                    }
                    this.persist_prefs();
                    cx.notify();
                }),
            )
            .into_any_element();

        let check_changes = self
            .cta_wrap(
                "session-act-verify",
                6.0,
                p.text.opacity(0.08),
                div()
                    .py(px(6.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .bg(if active_sub == Some(SessionSubmenu::Verify) {
                        p.hover
                    } else {
                        gpui::transparent_black()
                    })
                    .hover(move |s| s.bg(hover_bg))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(turnout_icon(IconName::Plan, 13.0, p.text2))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(div().text_size(px(13.0)).text_color(p.text).child("Check each turn's changes"))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(15.0))
                                    .text_color(p.muted)
                                    .child(verify_mode.subtitle()),
                            ),
                    )
                    .child(turnout_icon(IconName::ChevronRight, 13.0, p.muted)),
                cx,
            )
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                if *over {
                    if let Some(l) = &mut this.live {
                        if l.session_submenu != Some(SessionSubmenu::Verify) {
                            l.session_submenu = Some(SessionSubmenu::Verify);
                            cx.notify();
                        }
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.session_submenu = if l.session_submenu == Some(SessionSubmenu::Verify) {
                            None
                        } else {
                            Some(SessionSubmenu::Verify)
                        };
                        cx.notify();
                    }
                }),
            )
            .into_any_element();

        let items: Vec<AnyElement> = vec![
            self.cta_wrap(
                "session-act-rename",
                6.0,
                p.text.opacity(0.08),
                menu_item(
                    &MenuRowSpec {
                        label: "Rename".into(),
                        icon: Some(IconName::Edit),
                        ..MenuRowSpec::default()
                    },
                    p,
                ),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.session_submenu = None;
                        let current = l
                            .custom_titles
                            .get(&l.current_session_key())
                            .cloned()
                            .or_else(|| l.chat.title.clone())
                            .unwrap_or_default();
                        let next_draft = if current.is_empty() {
                            "/rename ".to_owned()
                        } else {
                            format!("/rename {current}")
                        };
                        let end = next_draft.len();
                        l.draft = next_draft;
                        l.cursor = end;
                        l.anchor = "/rename ".len();
                        window.focus(&l.focus, cx);
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
            self.cta_wrap(
                "session-act-pin",
                6.0,
                p.text.opacity(0.08),
                menu_item(
                    &MenuRowSpec {
                        label: if is_pinned { "Unpin from top".into() } else { "Pin to the top".into() },
                        icon: Some(IconName::Pin),
                        checked: is_pinned,
                        ..MenuRowSpec::default()
                    },
                    p,
                ),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    let msg = if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.session_submenu = None;
                        let key = l.current_session_key();
                        if l.pinned_sessions.remove(&key) {
                            "Unpinned session"
                        } else {
                            l.pinned_sessions.insert(key);
                            "Pinned to the top"
                        }
                    } else {
                        return;
                    };
                    this.show_toast(msg, cx);
                }),
            )
            .into_any_element(),
            self.cta_wrap(
                "session-act-tag",
                6.0,
                p.text.opacity(0.08),
                menu_item(
                    &MenuRowSpec {
                        label: "Add a tag".into(),
                        icon: Some(IconName::Tag),
                        hint: if current_tag.is_empty() {
                            SharedString::default()
                        } else {
                            SharedString::from(format!("#{current_tag}"))
                        },
                        active: active_sub == Some(SessionSubmenu::Tag),
                        ..MenuRowSpec::default()
                    },
                    p,
                ),
                cx,
            )
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                if *over {
                    if let Some(l) = &mut this.live {
                        if l.session_submenu != Some(SessionSubmenu::Tag) {
                            l.session_submenu = Some(SessionSubmenu::Tag);
                            cx.notify();
                        }
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.session_submenu = if l.session_submenu == Some(SessionSubmenu::Tag) {
                            None
                        } else {
                            Some(SessionSubmenu::Tag)
                        };
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
            menu_divider(p).into_any_element(),
            compact_meter,
            reasoning_switch,
            check_changes,
            menu_divider(p).into_any_element(),
            self.cta_wrap(
                "session-act-copy",
                6.0,
                p.text.opacity(0.08),
                menu_item(
                    &MenuRowSpec {
                        label: "Copy the last answer".into(),
                        icon: Some(IconName::Copy),
                        ..MenuRowSpec::default()
                    },
                    p,
                ),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.session_submenu = None;
                        let _ = Self::execute_slash(l, "/copy", cx);
                    }
                    this.show_toast("Copied last answer", cx);
                }),
            )
            .into_any_element(),
            self.cta_wrap(
                "session-act-markdown",
                6.0,
                p.text.opacity(0.08),
                menu_item(
                    &MenuRowSpec {
                        label: "Save as Markdown".into(),
                        icon: Some(IconName::Download),
                        ..MenuRowSpec::default()
                    },
                    p,
                ),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.session_submenu = None;
                    }
                    this.prompt_save_markdown(cx);
                }),
            )
            .into_any_element(),
            self.cta_wrap(
                "session-act-terminal",
                6.0,
                p.text.opacity(0.08),
                menu_item(
                    &MenuRowSpec {
                        label: "Open in the terminal".into(),
                        icon: Some(IconName::Terminal),
                        ..MenuRowSpec::default()
                    },
                    p,
                ),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.session_submenu = None;
                        open_in_terminal(&l.chat.workspace);
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
            self.cta_wrap(
                "session-act-archive",
                6.0,
                p.text.opacity(0.08),
                menu_item(
                    &MenuRowSpec {
                        label: "Archive".into(),
                        icon: Some(IconName::Archive),
                        ..MenuRowSpec::default()
                    },
                    p,
                ),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.session_submenu = None;
                        let key = l.current_session_key();
                        l.archived_sessions.insert(key);
                        l.staged.clear();
                        l.handle.new_session();
                    }
                    this.show_toast("Session archived", cx);
                }),
            )
            .into_any_element(),
        ];
        menu_box(300.0, items, p).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    fn render_interactive_session_submenu(
        &self,
        sub: SessionSubmenu,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(live) = &self.live else {
            return menu_box(210.0, Vec::new(), p);
        };
        let items: Vec<AnyElement> = match sub {
            SessionSubmenu::Verify => VerifyMode::ALL
                .into_iter()
                .map(|mode| {
                    let active = live.verify_mode == mode;
                    let id = SharedString::from(format!("session-verify-{}", mode.as_str()));
                    self.cta_wrap(
                        id,
                        6.0,
                        p.text.opacity(0.08),
                        menu_item(
                            &MenuRowSpec {
                                label: mode.label().into(),
                                checked: active,
                                active,
                                ..MenuRowSpec::default()
                            },
                            p,
                        ),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.verify_mode = mode;
                                l.session_submenu = None;
                            }
                            this.persist_prefs();
                            cx.notify();
                        }),
                    )
                    .into_any_element()
                })
                .collect(),
            SessionSubmenu::Tag => {
                let key = live.current_session_key();
                let current = live.session_tags.get(&key).map(String::as_str);
                let mut rows: Vec<AnyElement> = ["bug", "feature", "review", "refactor", "docs"]
                    .into_iter()
                    .map(|tag| {
                        let active = current == Some(tag);
                        let id = SharedString::from(format!("session-tag-{tag}"));
                        self.cta_wrap(
                            id,
                            6.0,
                            p.text.opacity(0.08),
                            menu_item(
                                &MenuRowSpec {
                                    label: format!("#{tag}").into(),
                                    checked: active,
                                    active,
                                    ..MenuRowSpec::default()
                                },
                                p,
                            ),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(l) = &mut this.live {
                                    let k = l.current_session_key();
                                    l.session_tags.insert(k, tag.to_owned());
                                    l.popup = None;
                                    l.session_submenu = None;
                                }
                                this.show_toast(format!("Tagged #{tag}"), cx);
                            }),
                        )
                        .into_any_element()
                    })
                    .collect();
                if current.is_some() {
                    rows.push(menu_divider(p).into_any_element());
                    rows.push(
                        self.cta_wrap(
                            "session-tag-clear",
                            6.0,
                            p.text.opacity(0.08),
                            menu_item(
                                &MenuRowSpec {
                                    label: "Remove tag".into(),
                                    danger: true,
                                    ..MenuRowSpec::default()
                                },
                                p,
                            ),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(l) = &mut this.live {
                                    let k = l.current_session_key();
                                    l.session_tags.remove(&k);
                                    l.popup = None;
                                    l.session_submenu = None;
                                }
                                this.show_toast("Tag removed", cx);
                            }),
                        )
                        .into_any_element(),
                    );
                }
                rows
            }
        };
        menu_box(210.0, items, p).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    fn render_rewind_confirm_modal(
        &self,
        files: &[String],
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let files_list = files.join(", ");
        let files_to_restore = files.to_vec();
        div()
            .absolute()
            .inset_0()
            .bg(p.bg.opacity(0.65))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.pending_rewind = None;
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .w(px(400.0))
                    .p(px(18.0))
                    .rounded(px(12.0))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.line_strong)
                    .shadow_lg()
                    .font_family(SANS)
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child("Put files back to before this turn?"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(19.0))
                            .text_color(p.text2)
                            .child(format!(
                                "Restores {files_list} to HEAD. Your conversation history stays intact."
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.0))
                            .pt(px(4.0))
                            .child(
                                self.cta_wrap(
                                    "rewind-cancel",
                                    6.0,
                                    p.text.opacity(0.08),
                                    button("Cancel", ButtonVariant::Ghost, None, None, p),
                                    cx,
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(l) = &mut this.live {
                                            l.pending_rewind = None;
                                            cx.notify();
                                        }
                                    }),
                                ),
                            )
                            .child(
                                self.cta_wrap(
                                    "rewind-confirm",
                                    6.0,
                                    p.text.opacity(0.12),
                                    button("Put files back", ButtonVariant::Primary, Some(IconName::Rewind), None, p),
                                    cx,
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        let restored = if let Some(l) = &mut this.live {
                                            l.pending_rewind = None;
                                            let ok = restore_files_to_head(&l.chat.workspace, &files_to_restore);
                                            if ok {
                                                l.diff = l.handle.read_workspace_diff(&l.chat.workspace);
                                            }
                                            ok
                                        } else {
                                            false
                                        };
                                        let count = files_to_restore.len();
                                        let msg = if restored {
                                            format!(
                                                "Restored {count} {}",
                                                if count == 1 { "file" } else { "files" }
                                            )
                                        } else {
                                            "Could not restore files".to_owned()
                                        };
                                        this.show_toast(msg, cx);
                                    }),
                                ),
                            ),
                    ),
            )
    }

    fn show_toast(&mut self, msg: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text: SharedString = msg.into();
        if let Some(l) = &mut self.live {
            l.toast = Some(text.clone());
            cx.notify();
            cx.spawn(async move |weak, cx| {
                cx.background_executor().timer(Duration::from_millis(2500)).await;
                let _ = weak.update(cx, |shell, cx| {
                    if let Some(l) = &mut shell.live {
                        if l.toast.as_ref() == Some(&text) {
                            l.toast = None;
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
    }

    fn prompt_save_markdown(&mut self, cx: &mut Context<Self>) {
        let Some(live) = &self.live else {
            return;
        };
        let key = live.current_session_key();
        let title = live
            .custom_titles
            .get(&key)
            .cloned()
            .or_else(|| live.chat.title.clone())
            .unwrap_or_else(|| live.sidebar.folder.name.clone());
        let entries: Vec<(bool, String, String)> = live
            .chat
            .messages
            .iter()
            .filter(|m| matches!(m.role, ChatRole::User | ChatRole::Assistant))
            .map(|m| {
                let is_user = m.role == ChatRole::User;
                let author = m.model.clone().unwrap_or_else(|| "Assistant".into());
                (is_user, author, m.content.clone())
            })
            .collect();
        let refs: Vec<(bool, &str, &str)> = entries
            .iter()
            .map(|(u, a, b)| (*u, a.as_str(), b.as_str()))
            .collect();
        let markdown = format_session_markdown(&title, &refs);
        let dir = PathBuf::from(&live.chat.workspace);
        let slug: String = title
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_owned();
        let filename = if slug.is_empty() {
            "turnout-session.md".to_owned()
        } else {
            format!("{slug}.md")
        };
        let rx = cx.prompt_for_new_path(&dir, Some(&filename));
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(path))) = rx.await else {
                return;
            };
            let write_res = cx
                .background_spawn(async move {
                    let res = write_markdown_file(&path, &markdown);
                    (path, res)
                })
                .await;
            let _ = weak.update(cx, |shell, cx| match write_res {
                (path, Ok(())) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "session.md".into());
                    shell.show_toast(format!("Saved {name}"), cx);
                }
                (_, Err(_)) => shell.show_toast("Failed to save Markdown", cx),
            });
        })
        .detach();
    }

    fn render_live_changes(&self, width: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let root = div().size_full().flex().flex_col();
        let Some(live) = &self.live else {
            return root;
        };
        let show_left = self.left_open && width >= 860.0;
        let show_right = self.right_open && width >= 1040.0;
        let model: &ReviewChangesModel = &live.diff.review;

        let any_closed = model.files.iter().any(|f| !f.open);
        let header = div()
            .h(px(64.0))
            .pl(px(24.0))
            .pr(px(20.0))
            .border_b_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .gap(px(12.0))
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(30.0)).text_color(p.text).child(SharedString::from(model.title.clone())))
                    .children((!model.sub.is_empty()).then(|| {
                        div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.sub.clone()))
                    })),
            )
            .child(div().flex_1())
            .children(any_closed.then(|| {
                self.cta_wrap(
                    "changes-expand-all",
                    8.0,
                    p.text.opacity(0.10),
                    button("Expand all", ButtonVariant::Secondary, None, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            for df in &mut l.diff.review.files {
                                df.open = true;
                            }
                            cx.notify();
                        }
                    }),
                )
            }))
            .child(
                self.cta_wrap(
                    "changes-refresh",
                    8.0,
                    p.text.opacity(0.10),
                    button("Refresh diff", ButtonVariant::Secondary, None, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.refresh_now();
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                self.cta_wrap(
                    "changes-back",
                    8.0,
                    p.bg.opacity(0.14),
                    button("Back to chat", ButtonVariant::Primary, None, Some("Esc"), p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.surface = ActiveSurface::Chat;
                            cx.notify();
                        }
                    }),
                ),
            );

        let mut list = div()
            .id("turnout-changes-scroll")
            .track_scroll(&live.changes_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .py(px(20.0))
            .px(px(24.0));

        if model.files.is_empty() {
            list = list.child(
                div()
                    .py(px(24.0))
                    .px(px(20.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_color(p.text2).child("No uncommitted git changes in this workspace right now."))
                    .child(
                        button("Preview 6.1 design fixture", ButtonVariant::Secondary, None, None, p)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    if let Some(l) = &mut this.live {
                                        l.surface = ActiveSurface::Preview(ScreenSlug::ReviewChanges);
                                        cx.notify();
                                    }
                                }),
                            ),
                    ),
            );
        } else {
            for (idx, file) in model.files.iter().enumerate() {
                list = list.child(self.render_live_diff_card(idx, file, p, cx));
            }
        }

        let center = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .child(vertical_scrollbar(&live.changes_scroll, p)),
            );

        let mut body = div().flex_1().min_h_0().flex();
        if show_left {
            body = body.child(self.render_live_sessions(p, cx));
        }
        body = body.child(center);
        if show_right {
            body = body.child(self.render_live_changes_side(model, p, cx));
        }
        root.child(self.render_live_title_bar(width, p, cx)).child(body)
    }

    fn render_live_diff_card(&self, idx: usize, file: &DiffFile, p: &Palette, cx: &mut Context<Self>) -> Div {
        let hover_bg = p.hover;
        let mut head = div()
            .h(px(40.0))
            .px(px(12.0))
            .bg(p.surface)
            .hover(move |s| s.bg(hover_bg))
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        if let Some(f) = l.diff.review.files.get_mut(idx) {
                            f.open = !f.open;
                            cx.notify();
                        }
                    }
                }),
            )
            .child(turnout_icon(
                if file.open { IconName::ChevronDown } else { IconName::ChevronRight },
                12.0,
                p.text2,
            ))
            .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(file.path.clone())));
        if file.open {
            head = head.border_b_1().border_color(p.line);
        }
        if file.is_new {
            head = head.child(
                div()
                    .px(px(6.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(Palette::rgba_hex(0x9CCB8A, 0.40))
                    .text_color(p.added)
                    .line_height(px(16.0))
                    .child("new"),
            );
        }
        head = head.child(diff_counts(file.add, file.del, p)).child(div().flex_1());

        let mut card = div()
            .flex()
            .flex_col()
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .bg(p.well)
            .overflow_hidden()
            .flex_none()
            .child(head);

        if file.open {
            let mut body = div().flex().flex_col().py(px(6.0)).font_family(MONO).text_size(px(12.0)).line_height(px(22.0));
            for item in &file.items {
                match item {
                    DiffItem::Hunk(t) => {
                        body = body.child(
                            div()
                                .flex()
                                .text_color(p.faint)
                                .child(div().w(px(92.0)).pr(px(12.0)).flex().justify_end().flex_none().child("···"))
                                .child(SharedString::from(t.clone())),
                        );
                    }
                    DiffItem::Line { kind, old_no, new_no, text, marked } => {
                        let bg = match kind {
                            DiffLineKind::Add => Palette::rgba_hex(0x9CCB8A, 0.10),
                            DiffLineKind::Del => Palette::rgba_hex(0xE56E52, 0.10),
                            DiffLineKind::Context => gpui::transparent_black(),
                        };
                        let (sign, sign_color, fg) = match kind {
                            DiffLineKind::Add => ("+", p.added, p.text),
                            DiffLineKind::Del => ("−", p.failed, p.text),
                            DiffLineKind::Context => ("", p.text2, p.text2),
                        };
                        body = body.child(
                            div()
                                .relative()
                                .flex()
                                .bg(bg)
                                .children(marked.then(|| {
                                    div().absolute().left_0().top_0().bottom_0().w(px(2.0)).bg(p.text)
                                }))
                                .child(div().w(px(40.0)).flex().justify_end().text_color(p.faint).flex_none().child(SharedString::from(old_no.clone())))
                                .child(div().w(px(40.0)).flex().justify_end().text_color(p.faint).flex_none().child(SharedString::from(new_no.clone())))
                                .child(div().w(px(22.0)).flex().justify_center().text_color(sign_color).flex_none().child(sign))
                                .child(div().text_color(fg).child(SharedString::from(text.clone()))),
                        );
                    }
                    DiffItem::More(t) => {
                        body = body.child(div().pl(px(102.0)).py(px(4.0)).font_family(SANS).text_color(p.muted).child(SharedString::from(t.clone())));
                    }
                    DiffItem::LineNote { .. } => {}
                }
            }
            card = card.child(body);
        }
        card
    }

    fn render_live_changes_side(&self, model: &ReviewChangesModel, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut files = div()
            .id("turnout-diff-side")
            .when_some(self.live.as_ref(), |el, l| el.track_scroll(&l.changes_files_scroll))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.0));
        for (idx, f) in model.side_files.iter().enumerate() {
            let code_color = match f.status {
                FileStatus::Added => p.added,
                FileStatus::Deleted => p.failed,
                FileStatus::Modified => p.text2,
            };
            let is_sel = f.selected;
            files = files.child(
                div().mx(px(8.0)).child(
                    self.cta_wrap(
                        SharedString::from(format!("changes-side-file-{idx}")),
                        8.0,
                        p.text.opacity(0.08),
                        div()
                            .py(px(6.0))
                            .px(px(8.0))
                            .rounded(px(8.0))
                            .bg(if is_sel { p.raised } else { gpui::transparent_black() })
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .text_color(p.text)
                            .child(div().w(px(12.0)).font_family(MONO).text_size(px(12.0)).text_color(code_color).child(f.status.code()))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().line_height(px(20.0)).truncate().child(SharedString::from(f.name.clone())))
                                    .child(div().font_family(MONO).text_size(px(12.0)).line_height(px(18.0)).text_color(p.muted).truncate().child(SharedString::from(f.dir.clone()))),
                            )
                            .child(diff_counts(f.add, f.del, p)),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.select_diff_file(idx);
                                cx.notify();
                            }
                        }),
                    ),
                ),
            );
        }
        let right_w = self.live.as_ref().map_or(DEFAULT_RIGHT_WIDTH, |l| l.right_width);
        div()
            .relative()
            .w(px(right_w))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.chrome)
            .border_l_1()
            .border_color(p.line)
            .flex_none()
            .child(
                div()
                    .h(px(44.0))
                    .pl(px(16.0))
                    .pr(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .flex_none()
                    .text_color(p.text)
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Files"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.side_meta.clone())))
                    .child(div().flex_1())
                    .child(
                        icon_button(IconName::ChevronsRight, false, Some(p.muted), p)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.right_open = false;
                                    cx.notify();
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(files)
                    .children(self.live.as_ref().map(|l| vertical_scrollbar(&l.changes_files_scroll, p))),
            )
            .child(div().p(px(16.0)).text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.side_note.clone())))
            .child(self.render_resize_handle(ResizeTarget::Right, p, cx))
    }

    fn render_live_settings(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let root = div().size_full().flex().flex_col();
        let Some(live) = &self.live else {
            return root;
        };
        let model = SettingsWindowModel {
            section: live.settings_section,
            whats_new_dot: false,
            text_size: live.text_size,
            code_size_label: "Same as text".into(),
            mode: self.mode,
            spacing: live.spacing,
            releases: live.releases.clone(),
        };

        let header = div()
            .h(px(44.0))
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(16.0))
            .bg(p.chrome)
            .border_b_1()
            .border_color(p.line)
            .flex_none()
            .font_family(SANS)
            .text_color(p.text)
            .child(div().w(px(72.0)).flex_none())
            .child(div().flex_1().flex().justify_center().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Settings"))
            .child(
                self.cta_wrap(
                    "settings-done",
                    8.0,
                    p.text.opacity(0.10),
                    button("Done", ButtonVariant::Secondary, None, Some("Esc"), p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.surface = ActiveSurface::Chat;
                            cx.notify();
                        }
                    }),
                ),
            );

        let mut nav = div()
            .relative()
            .w(px(live.settings_nav_width))
            .h_full()
            .py(px(12.0))
            .px(px(8.0))
            .bg(p.chrome)
            .border_r_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .flex_none();
        for sec in SettingsSection::ALL {
            let selected = sec == model.section;
            let key = SharedString::from(format!("settings-nav-{}", sec.label()));
            let hover_key = key.clone();
            let hover_bg = p.text.opacity(0.08);
            let hover_fg = p.text;
            let sheen = self.hover_sheen(key.as_ref(), 8.0, hover_bg);
            nav = nav.child(
                div()
                    .id(key)
                    .relative()
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(if selected { p.raised } else { gpui::transparent_black() })
                    .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                    .active(|s| s.top(px(1.0)))
                    .flex()
                    .items_center()
                    .text_size(px(13.0))
                    .text_color(if selected { p.text } else { p.text2 })
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.set_hovered(hover_key.clone(), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.settings_section = sec;
                                cx.notify();
                            }
                        }),
                    )
                    .children(sheen)
                    .child(sec.label()),
            );
        }
        nav = nav.child(self.render_resize_handle(ResizeTarget::SettingsNav, p, cx));

        let page: AnyElement = match model.section {
            SettingsSection::Appearance => self.render_settings_appearance(&model, p, cx),
            SettingsSection::ModelsAndRouting => self.render_settings_models(p, cx),
            SettingsSection::Approvals => self.render_settings_approvals(p, cx),
            SettingsSection::Folders => self.render_settings_folders(p, cx),
            SettingsSection::WhatsNew => self.render_settings_whats_new(&model, p),
            SettingsSection::Shortcuts => self.render_settings_shortcuts(p).into_any_element(),
            SettingsSection::About => self.render_settings_about(p, cx),
        };

        let scrolled_page = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("turnout-settings-body-scroll")
                    .track_scroll(&live.settings_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(page),
            )
            .child(vertical_scrollbar(&live.settings_scroll, p));

        root.child(header).child(div().flex_1().min_h_0().flex().child(nav).child(scrolled_page))
    }

    fn render_settings_appearance(&self, model: &SettingsWindowModel, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut picker_strip = div()
            .flex()
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .bg(p.chrome);
        for s in TextSize::ALL {
            let on = s == model.text_size;
            let key = SharedString::from(format!("text-size-{}", s.name()));
            let hover_key = key.clone();
            let hover_bg = p.text.opacity(0.08);
            let sheen = self.hover_sheen(key.as_ref(), 6.0, hover_bg);
            picker_strip = picker_strip.child(
                div()
                    .id(key)
                    .relative()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .hover(move |st| st.bg(hover_bg))
                    .active(|st| st.top(px(1.0)))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.set_hovered(hover_key.clone(), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.text_size = s;
                            }
                            this.persist_prefs();
                            cx.notify();
                        }),
                    )
                    .children(sheen)
                    .child(div().text_size(px(f32::from(s.px()))).line_height(px(24.0)).text_color(if on { p.text } else { p.text2 }).child("Aa"))
                    .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(if on { p.text } else { p.muted }).child(format!("{} · {}", s.name(), s.px()))),
            );
        }

        let mut theme_seg = div().flex().items_center().p(px(2.0)).rounded(px(8.0)).border_1().border_color(p.line).bg(p.bg).flex_none();
        for (lbl, tm) in [
            ("Light", ThemeMode::Light),
            ("Dark", ThemeMode::Dark),
            ("System", ThemeMode::System),
        ] {
            let on = tm == model.mode;
            let key = SharedString::from(format!("theme-{lbl}"));
            let hover_key = key.clone();
            let hover_bg = p.text.opacity(0.10);
            let hover_fg = p.text;
            let sheen = self.hover_sheen(key.as_ref(), 6.0, hover_bg);
            theme_seg = theme_seg.child(
                div()
                    .id(key)
                    .relative()
                    .py(px(3.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(if on { p.text } else { p.text2 })
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .hover(move |st| st.bg(hover_bg).text_color(hover_fg))
                    .active(|st| st.top(px(1.0)))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.set_hovered(hover_key.clone(), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.mode = tm;
                            this.persist_prefs();
                            cx.notify();
                        }),
                    )
                    .children(sheen)
                    .child(lbl),
            );
        }

        let mut spacing_seg = div().flex().items_center().p(px(2.0)).rounded(px(8.0)).border_1().border_color(p.line).bg(p.bg).flex_none();
        for (lbl, sp) in [("Compact", Spacing::Compact), ("Comfortable", Spacing::Comfortable)] {
            let on = sp == model.spacing;
            let key = SharedString::from(format!("spacing-{lbl}"));
            let hover_key = key.clone();
            let hover_bg = p.text.opacity(0.10);
            let hover_fg = p.text;
            let sheen = self.hover_sheen(key.as_ref(), 6.0, hover_bg);
            spacing_seg = spacing_seg.child(
                div()
                    .id(key)
                    .relative()
                    .py(px(3.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(if on { p.text } else { p.text2 })
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .hover(move |st| st.bg(hover_bg).text_color(hover_fg))
                    .active(|st| st.top(px(1.0)))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.set_hovered(hover_key.clone(), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.spacing = sp;
                            }
                            this.persist_prefs();
                            cx.notify();
                        }),
                    )
                    .children(sheen)
                    .child(lbl),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child(model.section.label()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Text size"))
                    .child(picker_strip),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .py(px(12.0))
                    .px(px(16.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface)
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Preview"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .text_size(px(f32::from(model.text_size.px())))
                            .line_height(px(21.0))
                            .text_color(p.text)
                            .child("Blank input now returns ")
                            .child(code_span("ParseError::EmptyInput", p))
                            .child(" instead of panicking."),
                    ),
            )
            .child(div().h(px(1.0)).bg(p.line).flex_none())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Theme"))
                            .child(div().text_size(px(12.0)).text_color(p.muted).child("Waffle dark or light")),
                    )
                    .child(theme_seg),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Spacing"))
                            .child(div().text_size(px(12.0)).text_color(p.muted).child("How tightly lists and the conversation pack")),
                    )
                    .child(spacing_seg),
            )
            .into_any_element()
    }

    fn render_settings_whats_new(&self, model: &SettingsWindowModel, p: &Palette) -> AnyElement {
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("What's new"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Read directly from jev-code's CHANGELOG.md.")),
            );
        for (idx, rel) in model.releases.iter().enumerate() {
            if idx > 0 {
                page = page.child(div().h(px(1.0)).bg(p.line).flex_none());
            }
            let mut block = div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(10.0))
                        .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(rel.version.clone())))
                        .children((!rel.meta.is_empty()).then(|| {
                            div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(rel.meta.clone()))
                        })),
                );
            for line in &rel.lines {
                block = block.child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(p.text2).child(SharedString::from(line.clone())));
            }
            page = page.child(block);
        }
        page.into_any_element()
    }

    fn render_settings_shortcuts(&self, p: &Palette) -> Div {
        let mut page = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(640.0))
            .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("Shortcuts"));
        for (label, key_str) in [
            ("Open Commands menu", "⌘K"),
            ("Start a new session", "⌘N"),
            ("Toggle Sessions sidebar", "⌘B"),
            ("Toggle Details sidebar", "⌘J"),
            ("Review workspace changes", "⌘D"),
            ("Open Settings", "⌘,"),
            ("Approve waiting command", "⌘↵"),
            ("Stop turn or close menu", "Esc"),
            ("Quit Turnout", "⌘Q"),
        ] {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py(px(6.0))
                    .border_b_1()
                    .border_color(p.line)
                    .child(div().text_color(p.text).child(label))
                    .child(kbd(key_str, false, p)),
            );
        }
        page
    }

    fn persist_prefs(&self) {
        if let Some(live) = &self.live {
            save_prefs(&TurnoutPrefs {
                theme: self.mode,
                text_size: live.text_size,
                spacing: live.spacing,
                effort: live.effort,
                work_for_hours: live.work_for_hours,
                show_reasoning: live.show_reasoning,
                verify_mode: live.verify_mode,
                left_width: live.left_width,
                right_width: live.right_width,
            });
        }
    }

    fn render_settings_models(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(live) = &self.live else {
            return div().into_any_element();
        };
        let orch = live.chat.orchestrate;
        let orch_switch = div()
            .w(px(28.0))
            .h(px(16.0))
            .rounded(px(8.0))
            .p(px(2.0))
            .bg(if orch { p.text } else { p.line_strong })
            .flex()
            .items_center()
            .justify_end()
            .when(!orch, |el| el.justify_start())
            .flex_none()
            .child(div().size(px(12.0)).rounded(px(6.0)).bg(if orch { p.bg } else { p.muted }));

        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("Models & routing"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Connected provider CLIs and live routing defaults.")),
            );

        let mut prov_card = div()
            .rounded(px(10.0))
            .border_1()
            .border_color(p.line)
            .bg(p.surface)
            .flex()
            .flex_col();
        for (idx, (key, mark, label)) in [
            (ProviderKey::Claude, ProviderMark::Claude, "Claude"),
            (ProviderKey::Codex, ProviderMark::Codex, "Codex"),
            (ProviderKey::Antigravity, ProviderMark::Antigravity, "Antigravity"),
            (ProviderKey::DeepSeek, ProviderMark::DeepSeek, "DeepSeek"),
            (ProviderKey::Grok, ProviderMark::Grok, "Grok"),
        ]
        .into_iter()
        .enumerate()
        {
            let status = live.chat.providers.iter().find(|s| s.provider == key);
            let ready = status.is_some_and(|s| s.ready);
            let detail = status
                .map(|s| s.detail.as_str())
                .filter(|d| !d.is_empty())
                .unwrap_or(if ready { "Ready" } else { "Not configured" });
            let model_count = grouped_provider_models(&live.chat.models, key).len();
            let mut row = div()
                .py(px(10.0))
                .px(px(14.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(13.0));
            if idx > 0 {
                row = row.border_t_1().border_color(p.line);
            }
            prov_card = prov_card.child(
                row.child(brand_mark(mark, 15.0, if ready { p.text } else { p.muted }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_color(if ready { p.text } else { p.muted }).child(label))
                            .child(div().text_size(px(11.5)).text_color(p.muted).truncate().child(SharedString::from(detail.to_owned()))),
                    )
                    .children((model_count > 0).then(|| {
                        div().text_size(px(11.5)).text_color(p.muted).child(format!("{model_count} models"))
                    }))
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .bg(if ready { p.hover } else { gpui::transparent_black() })
                            .border_1()
                            .border_color(if ready { p.line_strong } else { p.line })
                            .text_size(px(11.0))
                            .text_color(if ready { p.text } else { p.muted })
                            .child(if ready { "Connected" } else { "Set up in CLI" }),
                    ),
            );
        }

        page = page
            .child(prov_card)
            .child(div().h(px(1.0)).bg(p.line).flex_none())
            .child(
                self.cta_wrap(
                    "settings-orchestrate-toggle",
                    8.0,
                    p.text.opacity(0.06),
                    div()
                        .py(px(8.0))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("Orchestrate"))
                                .child(div().text_size(px(12.0)).text_color(p.muted).child("Delegate multi-part turns across worker models automatically")),
                        )
                        .child(orch_switch),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            let next = !l.chat.orchestrate;
                            l.chat.orchestrate = next;
                            l.handle.set_orchestrate(next);
                            cx.notify();
                        }
                    }),
                ),
            );
        page.into_any_element()
    }

    fn render_settings_approvals(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(live) = &self.live else {
            return div().into_any_element();
        };
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("Approvals"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Choose when models ask before editing files or running shell commands.")),
            );

        for (mode, label, desc, icon) in [
            (ChatMode::Ask, "Ask", "Ask before every file edit and shell command.", IconName::Ask),
            (ChatMode::Edit, "Edit", "Allow file edits automatically, ask before shell commands.", IconName::Edit),
            (ChatMode::Plan, "Plan", "Read-only exploration and planning; never writes files or runs commands.", IconName::Plan),
            (ChatMode::Auto, "Auto", "Run edits and safe shell commands without pausing.", IconName::AutoMode),
        ] {
            let active = live.chat.mode == mode;
            page = page.child(
                self.cta_wrap(
                    SharedString::from(format!("settings-mode-{label}")),
                    10.0,
                    p.text.opacity(0.06),
                    div()
                        .py(px(12.0))
                        .px(px(14.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(if active { p.text } else { p.line })
                        .bg(if active { p.raised } else { p.surface })
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(turnout_icon(icon, 15.0, if active { p.text } else { p.muted }))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(label))
                                .child(div().text_size(px(12.0)).text_color(p.muted).child(desc)),
                        )
                        .children(active.then(|| turnout_icon(IconName::Done, 14.0, p.text))),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.chat.mode = mode;
                            l.handle.set_mode(mode);
                            cx.notify();
                        }
                    }),
                ),
            );
        }
        page.into_any_element()
    }

    fn render_settings_folders(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(live) = &self.live else {
            return div().into_any_element();
        };
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("Folders"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Active working directory for live turns and git diffs.")),
            )
            .child(
                div()
                    .py(px(12.0))
                    .px(px(14.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(turnout_icon(IconName::Folder, 15.0, p.text2))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("Active workspace"))
                            .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.muted).truncate().child(SharedString::from(live.chat.workspace.clone()))),
                    )
                    .child(
                        self.cta_wrap(
                            "settings-switch-folder",
                            8.0,
                            p.text.opacity(0.10),
                            button("Change…", ButtonVariant::Secondary, None, None, p),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.prompt_switch_folder(cx);
                            }),
                        ),
                    ),
            );

        if !live.chat.other_folders.is_empty() {
            let mut extra = div().flex().flex_col().gap(px(6.0)).child(
                div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text2).child("Additional session folders"),
            );
            for folder in &live.chat.other_folders {
                extra = extra.child(
                    div()
                        .py(px(8.0))
                        .px(px(12.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(p.line)
                        .font_family(MONO)
                        .text_size(px(12.0))
                        .text_color(p.text2)
                        .child(SharedString::from(folder.clone())),
                );
            }
            page = page.child(extra);
        }
        page.into_any_element()
    }

    fn render_settings_about(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let ready_count = self
            .live
            .as_ref()
            .map_or(0, |l| l.chat.providers.iter().filter(|s| s.ready).count());
        let rows = [
            ("Version", format!("Turnout {}", env!("CARGO_PKG_VERSION"))),
            ("State directory", "~/.local/state/jev-router".to_owned()),
            ("Connected providers", format!("{ready_count}")),
            ("Preferences", "~/.local/state/jev-router/turnout-prefs.conf".to_owned()),
        ];
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(640.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("About Turnout"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Native GPUI desktop shell for jev-code.")),
            );
        for (k, v) in rows {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(p.line)
                    .child(div().text_size(px(13.0)).text_color(p.text2).child(k))
                    .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(v))),
            );
        }
        page = page.child(
            div().pt(px(4.0)).child(
                self.cta_wrap(
                    "settings-about-changelog",
                    8.0,
                    p.text.opacity(0.10),
                    button("View What's new", ButtonVariant::Secondary, None, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.settings_section = SettingsSection::WhatsNew;
                            cx.notify();
                        }
                    }),
                ),
            ),
        );
        page.into_any_element()
    }
}

fn base_model_id(id: &str) -> &str {
    for suffix in ["-minimal", "-low", "-medium", "-high", "-max"] {
        if let Some(stem) = id.strip_suffix(suffix) {
            if !stem.is_empty() {
                return stem;
            }
        }
    }
    id
}

fn grouped_provider_models(
    models: &[jev_chat_core::ipc::ChatCatalogModel],
    provider: ProviderKey,
) -> Vec<(String, Vec<String>)> {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for m in models.iter().filter(|m| m.provider == provider) {
        let base = base_model_id(&m.id).to_owned();
        if let Some((_, variants)) = groups.iter_mut().find(|(b, _)| b == &base) {
            if !variants.contains(&m.id) {
                variants.push(m.id.clone());
            }
        } else {
            groups.push((base, vec![m.id.clone()]));
        }
    }
    groups
}

fn resolve_model_for_effort(base: &str, variants: &[String], effort: &str) -> String {
    let wanted_suffix = match effort {
        "Low" => Some("-low"),
        "Medium" => Some("-medium"),
        "High" => Some("-high"),
        _ => None,
    };
    if let Some(suffix) = wanted_suffix {
        let candidate = format!("{base}{suffix}");
        if variants.iter().any(|v| v == &candidate) {
            return candidate;
        }
    }
    if variants.iter().any(|v| v == base) {
        return base.to_owned();
    }
    for fallback in ["-high", "-medium", "-low"] {
        let candidate = format!("{base}{fallback}");
        if variants.iter().any(|v| v == &candidate) {
            return candidate;
        }
    }
    variants.first().cloned().unwrap_or_else(|| base.to_owned())
}

fn sync_pinned_model_effort(live: &mut LiveUiState) {
    let ChatPin::Model { provider, model } = &live.chat.pin else {
        return;
    };
    let provider = *provider;
    let base = base_model_id(model).to_owned();
    let groups = grouped_provider_models(&live.chat.models, provider);
    let Some((_, variants)) = groups.into_iter().find(|(b, _)| b == &base) else {
        return;
    };
    let resolved = resolve_model_for_effort(&base, &variants, live.effort);
    if resolved != *model {
        let next = ChatPin::Model { provider, model: resolved };
        live.chat.pin = next.clone();
        live.handle.set_pin(next);
    }
}

fn normalize_rel_path<'a>(path: &'a str, workspace: &str) -> &'a str {
    let trimmed = path.trim();
    let stripped = if !workspace.is_empty() {
        let ws = workspace.trim_end_matches('/');
        trimmed
            .strip_prefix(ws)
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(trimmed)
    } else {
        trimmed
    };
    stripped.strip_prefix("./").unwrap_or(stripped)
}

fn find_diff_file_index(path: &str, diff_files: &[DiffFile], workspace: &str) -> Option<usize> {
    let target = normalize_rel_path(path, workspace);
    if target.is_empty() {
        return None;
    }
    if let Some(idx) = diff_files
        .iter()
        .position(|f| normalize_rel_path(&f.path, workspace) == target)
    {
        return Some(idx);
    }
    let suffix = format!("/{target}");
    diff_files.iter().position(|f| {
        let df = normalize_rel_path(&f.path, workspace);
        df.ends_with(&suffix) || target.ends_with(&format!("/{df}"))
    })
}

fn enrich_file_chips(items: &mut [ConversationItem], diff_files: &[DiffFile], workspace: &str) {
    if diff_files.is_empty() {
        return;
    }
    for item in items {
        if let ConversationItem::Turn(blocks) = item {
            for block in blocks {
                if let TurnBlock::Files(chips) = block {
                    for chip in chips {
                        if chip.add == 0 && chip.del == 0 {
                            if let Some(idx) = find_diff_file_index(&chip.path, diff_files, workspace) {
                                chip.add = diff_files[idx].add;
                                chip.del = diff_files[idx].del;
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod file_chip_diff_tests {
    use super::*;
    use turnout_conversation::domain::FileChipSpec;

    fn sample_diff(path: &str, add: u32, del: u32) -> DiffFile {
        DiffFile { path: path.into(), add, del, is_new: false, open: true, items: Vec::new() }
    }

    #[test]
    fn enrich_file_chips_populates_add_and_del_from_workspace_diff() {
        let diffs = vec![
            sample_diff("turnout/crates/conversation/src/domain/mod.rs", 12, 3),
            sample_diff("turnout/crates/conversation/src/interface/turns.rs", 25, 0),
        ];
        let mut items = vec![ConversationItem::Turn(vec![TurnBlock::Files(vec![
            FileChipSpec { path: "turnout/crates/conversation/src/domain/mod.rs".into(), add: 0, del: 0 },
            FileChipSpec { path: "/repo/turnout/crates/conversation/src/interface/turns.rs".into(), add: 0, del: 0 },
            FileChipSpec { path: "unrelated/other.rs".into(), add: 0, del: 0 },
        ])])];
        enrich_file_chips(&mut items, &diffs, "/repo");
        let ConversationItem::Turn(blocks) = &items[0] else {
            panic!("expected turn");
        };
        let TurnBlock::Files(chips) = &blocks[0] else {
            panic!("expected files block");
        };
        assert_eq!((chips[0].add, chips[0].del), (12, 3));
        assert_eq!((chips[1].add, chips[1].del), (25, 0));
        assert_eq!((chips[2].add, chips[2].del), (0, 0));
    }

    #[test]
    fn navigation_keybindings_parse_with_expected_modifiers() {
        let opt_left = gpui::Keystroke::parse("alt-left").expect("alt-left");
        assert!(opt_left.modifiers.alt && !opt_left.modifiers.shift && !opt_left.modifiers.platform);
        assert_eq!(opt_left.key, "left");

        let opt_shift_right = gpui::Keystroke::parse("alt-shift-right").expect("alt-shift-right");
        assert!(opt_shift_right.modifiers.alt && opt_shift_right.modifiers.shift && !opt_shift_right.modifiers.platform);
        assert_eq!(opt_shift_right.key, "right");

        let cmd_left = gpui::Keystroke::parse("cmd-left").expect("cmd-left");
        assert!(cmd_left.modifiers.platform && !cmd_left.modifiers.shift && !cmd_left.modifiers.alt);
        assert_eq!(cmd_left.key, "left");

        let cmd_shift_up = gpui::Keystroke::parse("cmd-shift-up").expect("cmd-shift-up");
        assert!(cmd_shift_up.modifiers.platform && cmd_shift_up.modifiers.shift);
        assert_eq!(cmd_shift_up.key, "up");
    }
}
