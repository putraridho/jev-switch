//! Interactive live GPUI rendering, keyboard/IME input and click handlers for Turnout.

use std::ops::Range;
use std::time::Duration;

use gpui::{
    actions, canvas, div, point, prelude::*, px, AnyElement, App, Bounds, ClipboardItem, Context, CursorStyle, Div,
    ElementInputHandler, EntityInputHandler, FocusHandle, Focusable, FontWeight, KeyBinding, MouseButton,
    PathPromptOptions, Pixels, Point, SharedString, UTF16Selection, Window,
};
use jev_chat_core::ipc::{ChatAttachment, ChatDecision, ChatMode, ChatPin, ChatRole, ChatSessionState};
use jev_usage_core::ipc::ProviderKey;
use turnout_conversation::domain::{CommandMenuEntry, CommandMenuModel, ComposerSpec, ConversationItem};
use turnout_conversation::infrastructure::center_from_session_state;
use turnout_conversation::interface::composer::render_composer_attachment;
use turnout_conversation::interface::turns::render_conversation;
use turnout_details::domain::{DetailsSidebar, DiffFile, DiffItem, DiffLineKind, FileStatus, ReviewChangesModel};
use turnout_details::render_details_pane;
use turnout_kit::interface::parts::{
    brand_mark, button, code_span, diff_counts, icon_button, kbd, menu_box, menu_divider, menu_item,
    model_trigger, overlay, status_dot, switch_pill, turnout_icon, usage_ring, MenuRowSpec,
};
use turnout_kit::{ButtonVariant, IconName, Palette, ProviderMark, Spacing, Status, TextSize, ThemeMode, MONO, SANS, SERIF};
use turnout_sessions::domain::SessionsSidebar;
use turnout_settings::domain::{ReleaseEntry, SettingsSection, SettingsWindowModel};
use turnout_settings::infrastructure::live_changelog_releases;

use crate::domain::ScreenSlug;
use crate::infrastructure::{LiveHandle, WorkspaceDiff};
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
            Delete,
            SelectAll,
            Paste,
            Newline,
            Submit,
            ApproveAllow,
            Escape,
            MenuUp,
            MenuDown
        ]
    );
}

use keys::{
    ApproveAllow, Backspace, Delete, Escape, MenuDown, MenuUp, NewSession, Newline, OpenChanges, OpenCommands,
    OpenSettings, Paste, Quit, SelectAll, Submit, ToggleLeft, ToggleRight,
};

/// Key context tag for Turnout's main live shell.
pub const KEY_CONTEXT: &str = "TurnoutShell";

/// Registers macOS and cross-platform keyboard shortcuts for the interactive Turnout window.
pub fn bind_keys(cx: &mut App) {
    let ctx = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("cmd-b", ToggleLeft, None),
        KeyBinding::new("ctrl-b", ToggleLeft, None),
        KeyBinding::new("cmd-j", ToggleRight, None),
        KeyBinding::new("ctrl-j", ToggleRight, None),
        KeyBinding::new("cmd-n", NewSession, None),
        KeyBinding::new("ctrl-n", NewSession, None),
        KeyBinding::new("cmd-k", OpenCommands, None),
        KeyBinding::new("ctrl-k", OpenCommands, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("cmd-d", OpenChanges, None),
        KeyBinding::new("ctrl-d", OpenChanges, None),
        KeyBinding::new("cmd-enter", ApproveAllow, None),
        KeyBinding::new("ctrl-enter", ApproveAllow, None),
        KeyBinding::new("backspace", Backspace, ctx),
        KeyBinding::new("shift-backspace", Backspace, ctx),
        KeyBinding::new("delete", Delete, ctx),
        KeyBinding::new("cmd-a", SelectAll, ctx),
        KeyBinding::new("ctrl-a", SelectAll, ctx),
        KeyBinding::new("cmd-v", Paste, ctx),
        KeyBinding::new("ctrl-v", Paste, ctx),
        KeyBinding::new("shift-enter", Newline, ctx),
        KeyBinding::new("alt-enter", Newline, ctx),
        KeyBinding::new("enter", Submit, ctx),
        KeyBinding::new("escape", Escape, None),
        KeyBinding::new("up", MenuUp, ctx),
        KeyBinding::new("down", MenuDown, ctx),
    ]);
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
    /// `2.2 · Model, effort and orchestrate` picker.
    Models,
    /// `6.2 · Session actions` overflow menu (`⋯`).
    SessionActions,
}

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
    /// Optional IME marked UTF-8 byte range inside `draft`.
    pub marked: Option<Range<usize>>,
    /// True when `⌘A` selected the whole draft so the next edit replaces it.
    pub all_selected: bool,
    /// Files staged in the composer for the next turn.
    pub staged: Vec<ChatAttachment>,
    /// Currently displayed surface (`Chat`, `Changes`, `Settings`, or `Preview`).
    pub surface: ActiveSurface,
    /// Currently open popup menu, if any.
    pub popup: Option<OpenPopup>,
    /// Selected index inside the `Commands` menu.
    pub command_index: usize,
    /// Whether the `Usage` section in `Details` is expanded.
    pub usage_open: bool,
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
}

impl LiveUiState {
    /// Initializes live UI state from a started [`LiveHandle`] and subscribes to live background feeds.
    pub fn new(handle: LiveHandle, window: &mut Window, cx: &mut Context<TurnoutShell>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let chat = handle.chat_state();
        let diff = handle.read_workspace_diff(&chat.workspace);
        let sidebar = handle.load_sidebar(&chat);
        let details = handle.load_details(true, diff.file_count);
        let releases = live_changelog_releases();

        Self::spawn_chat_listener(&handle, cx);
        Self::spawn_usage_listener(&handle, cx);

        Self {
            handle,
            focus,
            chat,
            sidebar,
            details,
            diff,
            draft: String::new(),
            marked: None,
            all_selected: false,
            staged: Vec::new(),
            surface: ActiveSurface::Chat,
            popup: None,
            command_index: 0,
            usage_open: true,
            steps_open: true,
            settings_section: SettingsSection::Appearance,
            text_size: TextSize::Default,
            spacing: Spacing::Comfortable,
            releases,
        }
    }

    fn spawn_chat_listener(handle: &LiveHandle, cx: &mut Context<TurnoutShell>) {
        let mut rx = handle.subscribe_chat();
        let h = handle.clone();
        cx.spawn(async move |weak, cx| {
            loop {
                let recv = cx.background_executor().spawn(async move {
                    let ok = rx.recv().await.is_ok();
                    (ok, rx)
                });
                let (ok, next_rx) = recv.await;
                rx = next_rx;
                if !ok {
                    cx.background_executor().timer(Duration::from_millis(80)).await;
                }
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let chat = h.chat_state();
                let diff = h.read_workspace_diff(&chat.workspace);
                let sidebar = h.load_sidebar(&chat);
                let alive = weak
                    .update(cx, |shell, cx| {
                        if let Some(live) = &mut shell.live {
                            let usage_open = live.usage_open;
                            live.details = live.handle.load_details(usage_open, diff.file_count);
                            live.chat = chat;
                            live.diff = diff;
                            live.sidebar = sidebar;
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
                let alive = weak
                    .update(cx, |shell, cx| {
                        if let Some(live) = &mut shell.live {
                            live.details = h.load_details(live.usage_open, live.diff.file_count);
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
        let end = live.draft.encode_utf16().count();
        let range = if live.all_selected { 0..end } else { end..end };
        Some(UTF16Selection { range, reversed: false })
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
        } else if live.all_selected {
            live.draft = cleaned;
        } else if let Some(m) = live.marked.take() {
            let start = m.start.min(live.draft.len());
            let end = m.end.min(live.draft.len()).max(start);
            live.draft.replace_range(start..end, &cleaned);
        } else {
            live.draft.push_str(&cleaned);
        }
        live.all_selected = false;
        live.marked = None;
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
            let s = live.draft.len();
            live.draft.push_str(&cleaned);
            s
        };
        live.all_selected = false;
        live.marked = (!cleaned.is_empty()).then_some(start..(start + cleaned.len()));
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
            live.draft.clear();
            live.all_selected = false;
            live.marked = None;
            live.popup = None;
            live.handle.send_prompt(text, paths);
            cx.notify();
        }
    }

    fn execute_slash(live: &mut LiveUiState, raw_cmd: &str, cx: &mut Context<Self>) -> bool {
        let trimmed = raw_cmd.trim();
        live.draft.clear();
        live.all_selected = false;
        live.marked = None;
        live.popup = None;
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

    fn prompt_attach_files(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach to Turnout".into()),
        });
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = weak.update(cx, |shell, cx| {
                if let Some(live) = &mut shell.live {
                    let added = live.handle.check_attachments(&paths);
                    for att in added {
                        if !live.staged.iter().any(|e| e.path == att.path) {
                            live.staged.push(att);
                        }
                    }
                    cx.notify();
                }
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
                    if live.all_selected {
                        live.draft.clear();
                        live.all_selected = false;
                    } else {
                        live.draft.pop();
                    }
                    live.marked = None;
                    Self::sync_slash_popup(live);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.all_selected {
                        live.draft.clear();
                        live.all_selected = false;
                        Self::sync_slash_popup(live);
                        cx.notify();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                if let Some(live) = &mut this.live {
                    live.all_selected = !live.draft.is_empty();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    if let Some(live) = &mut this.live {
                        let cleaned = text.replace('\r', "");
                        if live.all_selected {
                            live.draft = cleaned;
                            live.all_selected = false;
                        } else {
                            live.draft.push_str(&cleaned);
                        }
                        Self::sync_slash_popup(live);
                        cx.notify();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &Newline, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.all_selected {
                        live.draft.clear();
                        live.all_selected = false;
                    }
                    live.draft.push('\n');
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Submit, _, cx| {
                this.submit_live(cx);
            }))
            .on_action(cx.listener(|this, _: &MenuUp, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.popup == Some(OpenPopup::Commands) {
                        let len = filtered_slash_commands(&live.draft).len();
                        if len > 0 {
                            live.command_index = if live.command_index == 0 { len - 1 } else { live.command_index - 1 };
                            cx.notify();
                        }
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &MenuDown, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.popup == Some(OpenPopup::Commands) {
                        let len = filtered_slash_commands(&live.draft).len();
                        if len > 0 {
                            live.command_index = (live.command_index + 1) % len;
                            cx.notify();
                        }
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &Escape, _, cx| {
                if let Some(live) = &mut this.live {
                    if live.popup.take().is_some() {
                        if live.draft == "/" {
                            live.draft.clear();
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

        match surface {
            ActiveSurface::Preview(slug) => {
                let preview = render_design_screen(slug, width, height, p);
                let exit_pill = div()
                    .h(px(28.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .bg(p.text)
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
                    .into_any_element()
            }
            ActiveSurface::Settings => root.child(self.render_live_settings(p, cx)).into_any_element(),
            ActiveSurface::Changes => root.child(self.render_live_changes(width, p, cx)).into_any_element(),
            ActiveSurface::Chat => root.child(self.render_live_chat(width, height, p, window, cx)).into_any_element(),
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

        let left_btn = icon_button(IconName::PanelLeft, show_left, None, p)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.left_open = !this.left_open;
                    cx.notify();
                }),
            );

        let right_btn = icon_button(IconName::PanelRight, show_right, None, p)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.right_open = !this.right_open;
                    cx.notify();
                }),
            );

        let settings_btn = icon_button(IconName::Settings, on_settings, None, p)
            .cursor_pointer()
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

        let commands_btn = div()
            .h(px(28.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(12.0))
            .text_color(p.text2)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if let Some(l) = &mut this.live {
                        l.surface = ActiveSurface::Chat;
                        l.popup = if l.popup == Some(OpenPopup::Commands) {
                            None
                        } else {
                            l.command_index = 0;
                            Some(OpenPopup::Commands)
                        };
                        window.focus(&l.focus, cx);
                        cx.notify();
                    }
                }),
            )
            .child(turnout_icon(IconName::Search, 12.0, p.muted))
            .child("Commands")
            .child(kbd("⌘K", false, p));

        let mut bar = div()
            .h(px(44.0))
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.0))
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
            .child(div().ml(px(4.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Turnout"))
            .child(div().flex_1())
            .child(commands_btn);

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
                    .h(px(28.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(if on_changes { p.line_strong } else { p.line })
                    .bg(if on_changes { p.raised } else { gpui::transparent_black() })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(if on_changes { p.text } else { p.text2 })
                    .cursor_pointer()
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
                    .child(turnout_icon(IconName::Changes, 12.0, p.muted))
                    .child(label)
                    .child(diff_counts(add, del, p)),
            );
        }

        bar.child(settings_btn).child(right_btn)
    }

    fn render_live_sessions(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let model = &live.sidebar;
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
            .children((!model.meta.is_empty()).then(|| {
                div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.meta.clone()))
            }))
            .child(div().flex_1())
            .child(
                icon_button(IconName::Search, false, None, p)
                    .cursor_pointer()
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
                icon_button(IconName::Plus, false, None, p)
                    .cursor_pointer()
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
                icon_button(IconName::ChevronsLeft, false, Some(p.muted), p)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.left_open = false;
                            cx.notify();
                        }),
                    ),
            );

        let mut list = div()
            .id("turnout-sessions-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .px(px(8.0));

        for group in &model.groups {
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
            for row in &group.rows {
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
                list = list.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.0))
                        .py(px(6.0))
                        .px(px(8.0))
                        .rounded(px(8.0))
                        .bg(if row.selected { p.raised } else { gpui::transparent_black() })
                        .text_size(px(13.0))
                        .text_color(p.text)
                        .cursor_pointer()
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
                        .child(div().mt(px(7.0)).flex().child(status_dot(row.status, p)))
                        .child(text_col),
                );
            }
        }

        let folder_switch = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .py(px(8.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .text_size(px(13.0))
            .text_color(p.text)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.prompt_switch_folder(cx);
                }),
            )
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
            .w(px(256.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.chrome)
            .border_r_1()
            .border_color(p.line)
            .flex_none()
            .child(header)
            .child(list)
            .child(div().px(px(8.0)).pt(px(6.0)).pb(px(8.0)).child(folder_switch))
    }

    fn render_live_details(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let base = render_details_pane(&live.details, p);
        let collapse_hit = div()
            .absolute()
            .right(px(8.0))
            .top(px(8.0))
            .size(px(28.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.right_open = false;
                    cx.notify();
                }),
            );
        let usage_toggle_hit = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(44.0))
            .h(px(36.0))
            .cursor_pointer()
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
        div().relative().h_full().flex_none().child(base).child(collapse_hit).child(usage_toggle_hit)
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
        let center_model = center_from_session_state(
            &live.chat,
            &folder_title,
            &live.draft,
            &live.staged,
            live.popup == Some(OpenPopup::SessionActions),
            live.steps_open,
        );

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
                    let menu = self.render_interactive_command_menu(p, cx);
                    let x = if show_left { 280.0 } else { 24.0 };
                    let y = (height - 690.0).clamp(56.0, 220.0);
                    root = root.child(overlay(x, y, menu));
                }
                OpenPopup::Models => {
                    let menu = self.render_interactive_model_menu(p, cx);
                    let x = if show_left { 456.0 } else { 200.0 };
                    let y = (height - 340.0).max(56.0);
                    root = root.child(overlay(x, y, menu));
                }
                OpenPopup::SessionActions => {
                    let menu = self.render_interactive_session_menu(p, cx);
                    let right_pad = if show_right { 330.0 } else { 36.0 };
                    let x = (width - right_pad - 280.0).max(24.0);
                    root = root.child(overlay(x, 112.0, menu));
                }
            }
        }
        root
    }

    fn render_scrollable_transcript(&self, items: &[ConversationItem], p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut inner = render_conversation(items, p);
        if let Some(ConversationItem::Heading { .. }) = items.first() {
            let more_hit = div()
                .absolute()
                .top(px(32.0))
                .right(px(24.0))
                .size(px(28.0))
                .rounded(px(8.0))
                .cursor_pointer()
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
                );
            inner = inner.relative().child(more_hit);
        }
        div()
            .id("turnout-transcript-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(inner.w_full().min_w_0().flex_none())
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
        let border = if spec.approval.is_some() {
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
                    button(
                        perm.always_label.clone().unwrap_or_else(|| "Always allow".into()),
                        ButtonVariant::Secondary,
                        None,
                        None,
                        p,
                    )
                    .cursor_pointer()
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
                    button("Not now", ButtonVariant::Ghost, None, None, p)
                        .cursor_pointer()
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
                    button("Run", ButtonVariant::Attention, None, Some("⌘↵"), p)
                        .cursor_pointer()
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
            for (idx, q) in live.chat.queued.iter().enumerate() {
                let qid = q.id;
                q_col = q_col.child(
                    div()
                        .h(px(30.0))
                        .pl(px(8.0))
                        .pr(px(4.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(13.0))
                        .child(div().w(px(16.0)).font_family(MONO).text_size(px(12.0)).text_color(p.faint).child(format!("{}", idx + 1)))
                        .child(div().flex_1().min_w_0().truncate().text_color(p.text).child(SharedString::from(q.prompt.clone())))
                        .child(
                            icon_button(IconName::Close, false, None, p)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(l) = &mut this.live {
                                            l.handle.unqueue(qid);
                                            cx.notify();
                                        }
                                    }),
                                ),
                        ),
                );
            }
            box_el = box_el.child(q_col);
        }

        if let turnout_conversation::domain::ComposerTop::Attachments(chips) = &spec.top {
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
        let mut text_inner = div()
            .relative()
            .pt(px(12.0))
            .px(px(16.0))
            .pb(px(4.0))
            .min_h(px(44.0))
            .text_size(px(f32::from(live.text_size.px())))
            .line_height(px(20.0))
            .cursor(CursorStyle::IBeam)
            .text_color(if has_text { p.text } else { p.muted })
            .child(ime_canvas);

        if has_text {
            let caret_suffix = if focused { "▏" } else { "" };
            let display = format!("{}{caret_suffix}", spec.text);
            text_inner = text_inner.child(
                div()
                    .bg(if live.all_selected { p.hover } else { gpui::transparent_black() })
                    .rounded(px(4.0))
                    .child(SharedString::from(display)),
            );
        } else {
            let ph = if focused {
                format!("▏{}", spec.placeholder)
            } else {
                spec.placeholder.clone()
            };
            text_inner = text_inner.child(SharedString::from(ph));
        }
        box_el = box_el.child(text_inner);

        let attach_btn = icon_button(IconName::Plus, false, None, p)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.prompt_attach_files(cx);
                }),
            );

        let mode_bar = self.render_mode_segmented(&spec.mode, p, cx);

        let model_btn = model_trigger(spec.provider, spec.model.clone(), p)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = if l.popup == Some(OpenPopup::Models) {
                            None
                        } else {
                            Some(OpenPopup::Models)
                        };
                        cx.notify();
                    }
                }),
            );

        let mut controls = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .pt(px(4.0))
            .px(px(8.0))
            .pb(px(8.0))
            .child(attach_btn)
            .child(mode_bar)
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
                    button("Stop", ButtonVariant::Secondary, Some(IconName::Stop), Some("Esc"), p)
                        .cursor_pointer()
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
                    button(queue_label, ButtonVariant::Primary, Some(IconName::ArrowRight), None, p)
                        .cursor_pointer()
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
            controls = controls.child(
                div()
                    .size(px(28.0))
                    .rounded(px(8.0))
                    .bg(if ready { p.text } else { p.raised })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.submit_live(cx);
                        }),
                    )
                    .child(turnout_icon(IconName::ArrowRight, 13.0, if ready { p.bg } else { p.muted })),
            );
        }
        box_el = box_el.child(controls);

        let mut dock = div().flex().flex_col().px(px(24.0)).pb(px(16.0)).flex_none().child(box_el);
        if live.chat.orchestrate {
            dock = dock.child(
                div()
                    .pt(px(8.0))
                    .px(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(p.muted)
                    .child(turnout_icon(IconName::Orchestrate, 12.0, p.text2))
                    .child("Orchestrate on · separate parts delegate to worker models"),
            );
        }
        dock
    }

    fn render_mode_segmented(&self, current: &str, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut bar = div()
            .flex()
            .items_center()
            .p(px(2.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .bg(p.bg)
            .flex_none();
        for (label, mode) in [
            ("Ask", ChatMode::Ask),
            ("Edit", ChatMode::Edit),
            ("Plan", ChatMode::Plan),
            ("Auto", ChatMode::Auto),
        ] {
            let on = label == current;
            bar = bar.child(
                div()
                    .py(px(3.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(if on { p.text } else { p.text2 })
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.chat.mode = mode;
                                l.handle.set_mode(mode);
                                cx.notify();
                            }
                        }),
                    )
                    .child(label),
            );
        }
        bar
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
                    list = list.child(
                        div()
                            .h(px(28.0))
                            .px(px(8.0))
                            .rounded(px(6.0))
                            .bg(if active { p.hover } else { gpui::transparent_black() })
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .text_color(p.text)
                            .flex_none()
                            .cursor_pointer()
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
            .child(list)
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
            menu_item(
                &MenuRowSpec {
                    label: "Auto".into(),
                    icon: Some(IconName::Auto),
                    checked: is_auto,
                    active: is_auto,
                    ..MenuRowSpec::default()
                },
                p,
            )
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.chat.pin = ChatPin::Auto;
                        l.handle.set_pin(ChatPin::Auto);
                        l.popup = None;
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
            let checked = matches!(pin, ChatPin::Provider { provider } | ChatPin::Model { provider, .. } if *provider == key);
            rows.push(
                div()
                    .h(px(28.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .bg(if checked { p.hover } else { gpui::transparent_black() })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(13.0))
                    .text_color(p.text)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                let next = ChatPin::Provider { provider: key };
                                l.chat.pin = next.clone();
                                l.handle.set_pin(next);
                                l.popup = None;
                                cx.notify();
                            }
                        }),
                    )
                    .child(brand_mark(mark, 13.0, p.text2))
                    .child(div().flex_1().child(label))
                    .children(checked.then(|| turnout_icon(IconName::Done, 13.0, p.text)))
                    .into_any_element(),
            );
        }

        rows.push(menu_divider(p).into_any_element());
        let orch = live.chat.orchestrate;
        rows.push(
            div()
                .min_h(px(28.0))
                .px(px(8.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(p.text)
                .cursor_pointer()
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
                .child(turnout_icon(IconName::Orchestrate, 13.0, p.text2))
                .child(div().flex_1().child("Orchestrate"))
                .child(switch_pill(orch, true, p))
                .into_any_element(),
        );

        menu_box(224.0, rows, p).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    fn render_interactive_session_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let items: Vec<AnyElement> = vec![
            menu_item(
                &MenuRowSpec {
                    label: "Start a new session".into(),
                    icon: Some(IconName::Plus),
                    shortcut: "⌘N".into(),
                    ..MenuRowSpec::default()
                },
                p,
            )
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.staged.clear();
                        l.handle.new_session();
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
            menu_item(
                &MenuRowSpec {
                    label: "Review workspace changes".into(),
                    icon: Some(IconName::Changes),
                    shortcut: "⌘D".into(),
                    ..MenuRowSpec::default()
                },
                p,
            )
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.diff = l.handle.read_workspace_diff(&l.chat.workspace);
                        l.surface = ActiveSurface::Changes;
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
            menu_divider(p).into_any_element(),
            menu_item(
                &MenuRowSpec {
                    label: "Copy the last answer".into(),
                    icon: Some(IconName::Copy),
                    ..MenuRowSpec::default()
                },
                p,
            )
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        let _ = Self::execute_slash(l, "/copy", cx);
                        cx.notify();
                    }
                }),
            )
            .into_any_element(),
            menu_item(
                &MenuRowSpec {
                    label: "Switch working folder…".into(),
                    icon: Some(IconName::Folder),
                    ..MenuRowSpec::default()
                },
                p,
            )
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                    }
                    this.prompt_switch_folder(cx);
                }),
            )
            .into_any_element(),
        ];
        menu_box(264.0, items, p).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    fn render_live_changes(&self, width: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let root = div().size_full().flex().flex_col();
        let Some(live) = &self.live else {
            return root;
        };
        let show_left = self.left_open && width >= 860.0;
        let show_right = self.right_open && width >= 1040.0;
        let model: &ReviewChangesModel = &live.diff.review;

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
                    .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.sub.clone()))),
            )
            .child(div().flex_1())
            .child(
                button("Refresh diff", ButtonVariant::Secondary, None, None, p)
                    .cursor_pointer()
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
                button("Back to chat", ButtonVariant::Primary, None, Some("Esc"), p)
                    .cursor_pointer()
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

        let center = div().flex_1().min_w_0().h_full().flex().flex_col().child(header).child(list);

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
        let mut head = div()
            .h(px(40.0))
            .px(px(12.0))
            .bg(p.surface)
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
                    DiffItem::Line { kind, old_no, new_no, text, .. } => {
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
                                .flex()
                                .bg(bg)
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
        let mut files = div().id("turnout-diff-side").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(1.0));
        for (idx, f) in model.side_files.iter().enumerate() {
            let code_color = match f.status {
                FileStatus::Added => p.added,
                FileStatus::Deleted => p.failed,
                FileStatus::Modified => p.text2,
            };
            files = files.child(
                div()
                    .mx(px(8.0))
                    .py(px(6.0))
                    .px(px(8.0))
                    .rounded(px(8.0))
                    .bg(if f.selected { p.raised } else { gpui::transparent_black() })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(13.0))
                    .text_color(p.text)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                for (i, sf) in l.diff.review.side_files.iter_mut().enumerate() {
                                    sf.selected = i == idx;
                                }
                                if let Some(df) = l.diff.review.files.get_mut(idx) {
                                    df.open = true;
                                }
                                cx.notify();
                            }
                        }),
                    )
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
            );
        }
        div()
            .w(px(280.0))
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
            .child(files)
            .child(div().p(px(16.0)).text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.side_note.clone())))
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
                button("Done", ButtonVariant::Secondary, None, Some("Esc"), p)
                    .cursor_pointer()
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
            .w(px(210.0))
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
            nav = nav.child(
                div()
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(if selected { p.raised } else { gpui::transparent_black() })
                    .flex()
                    .items_center()
                    .text_size(px(13.0))
                    .text_color(if selected { p.text } else { p.text2 })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.settings_section = sec;
                                cx.notify();
                            }
                        }),
                    )
                    .child(sec.label()),
            );
        }

        let page: AnyElement = match model.section {
            SettingsSection::WhatsNew => self.render_settings_whats_new(&model, p),
            SettingsSection::Shortcuts => self.render_settings_shortcuts(p).into_any_element(),
            _ => self.render_settings_appearance(&model, p, cx),
        };

        root.child(header).child(div().flex_1().min_h_0().flex().child(nav).child(page))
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
            picker_strip = picker_strip.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.text_size = s;
                                cx.notify();
                            }
                        }),
                    )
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
            theme_seg = theme_seg.child(
                div()
                    .py(px(3.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(if on { p.text } else { p.text2 })
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.mode = tm;
                            cx.notify();
                        }),
                    )
                    .child(lbl),
            );
        }

        let mut spacing_seg = div().flex().items_center().p(px(2.0)).rounded(px(8.0)).border_1().border_color(p.line).bg(p.bg).flex_none();
        for (lbl, sp) in [("Compact", Spacing::Compact), ("Comfortable", Spacing::Comfortable)] {
            let on = sp == model.spacing;
            spacing_seg = spacing_seg.child(
                div()
                    .py(px(3.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(if on { p.text } else { p.text2 })
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.spacing = sp;
                                cx.notify();
                            }
                        }),
                    )
                    .child(lbl),
            );
        }

        div()
            .id("turnout-settings-scroll")
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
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
            .id("turnout-whats-new-scroll")
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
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
}
