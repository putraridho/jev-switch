//! The side pane: a tab bar (Preview, Files, Hide) over the tab on show, in the rail's place
//! from wide up (resizable from its left edge) and a full sheet below that. One pane per
//! session; it keeps its tab, page and open files while hidden.

use std::sync::Arc;

use gpui::{canvas, div, prelude::*, App, Context, CursorStyle, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Window};
use waffle::fluid::Class;
use waffle::{px, Borders, Mode, Waffle};

use super::editor::EditorEvent;
use super::files::FilesView;
use super::keys::{OpenFiles, OpenPreview, CONTEXT};
use super::parts::{alt_chord, key};
use super::preview::{PreviewEvent, PreviewView};
use crate::application::ports::{Browser, Folder};
use crate::domain::pane::Tab;
use crate::domain::preview::Preview;
use crate::domain::words;

/// The pane's default width.
pub const WIDTH: f32 = 620.0;
/// How narrow and how wide it can be dragged (the layout also keeps it under 60% of the window).
const LIMITS: (f32, f32) = (420.0, 1200.0);

/// What the pane asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub enum PaneEvent {
    /// Hide the pane; the rail comes back and the conversation has the keyboard.
    Hide,
    /// Put this mention into the message.
    AddToMessage(String),
    /// The pane was dragged to this width.
    Resized(f32),
    /// Run the dev command in a terminal tab.
    Start(String),
    /// Open this file (by its path from the session's folder) in the default app.
    OpenDefault(String),
}

/// The side pane of one session.
pub struct Pane {
    tab: Tab,
    preview: Entity<PreviewView>,
    files: Entity<FilesView>,
    width: f32,
    drag: Option<(f32, f32)>,
    shown: bool,
    focus: FocusHandle,
    mode: Option<Mode>,
}

impl EventEmitter<PaneEvent> for Pane {}

impl Focusable for Pane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Pane {
    /// A pane whose Preview drives `browser` from `page` and whose Files shows `folder`.
    pub fn new(browser: Arc<dyn Browser>, page: Preview, folder: Arc<dyn Folder>, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let preview = cx.new(|cx| PreviewView::new(browser, page, mode, window, cx));
        cx.subscribe(&preview, |_, _, event: &PreviewEvent, cx| match event {
            PreviewEvent::Start(command) => cx.emit(PaneEvent::Start(command.clone())),
        })
        .detach();
        let files = cx.new(|cx| FilesView::new(folder, mode, window, cx));
        cx.subscribe(&files, |_, _, event: &EditorEvent, cx| match event {
            EditorEvent::AddToMessage(mention) => cx.emit(PaneEvent::AddToMessage(mention.clone())),
            EditorEvent::OpenDefault(path) => cx.emit(PaneEvent::OpenDefault(path.clone())),
        })
        .detach();
        Self { tab: Tab::Preview, preview, files, width: WIDTH, drag: None, shown: false, focus: cx.focus_handle(), mode }
    }

    /// The tab last shown.
    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// The Preview tab.
    pub fn preview(&self) -> &Entity<PreviewView> {
        &self.preview
    }

    /// The Files tab.
    pub fn files(&self) -> &Entity<FilesView> {
        &self.files
    }

    /// Saves the open files with unsaved lines now (a message is about to be sent).
    pub fn save_all(&mut self, cx: &mut Context<Self>) -> usize {
        let editor = self.files.read(cx).editor().clone();
        editor.update(cx, |editor, cx| editor.save_all(cx))
    }

    /// The width it asks for.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Whether the pane is currently shown on screen.
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// Switches to `tab` without moving keyboard focus.
    pub fn set_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            if self.shown {
                self.preview.update(cx, |view, cx| view.set_visible(tab == Tab::Preview, cx));
                self.files.update(cx, |view, cx| view.set_visible(tab == Tab::Files, window, cx));
            }
            cx.notify();
        }
    }

    /// Whether the keyboard is in the pane.
    pub fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// Shows `tab` and moves the keyboard into it.
    pub fn show(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        self.set_shown(true, window, cx);
        match tab {
            Tab::Preview => window.focus(&self.preview.focus_handle(cx), cx),
            Tab::Files => window.focus(&self.files.focus_handle(cx), cx),
        }
        cx.notify();
    }

    /// The pane went on screen or off it: only the tab on show gets frames and looks at the folder.
    pub fn set_shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = shown;
        let (preview, files) = (shown && self.tab == Tab::Preview, shown && self.tab == Tab::Files);
        self.preview.update(cx, |view, cx| view.set_visible(preview, cx));
        self.files.update(cx, |view, cx| view.set_visible(files, window, cx));
    }

    fn tab_button(&self, tab: Tab, letter: &'static str, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.tab == tab;
        div()
            .id(match tab {
                Tab::Preview => "pane-tab-preview",
                Tab::Files => "pane-tab-files",
            })
            .flex()
            .flex_none()
            .items_center()
            .gap(px(7.0))
            .h(px(30.0))
            .px(px(12.0))
            .rounded(px(6.0))
            .text_size(px(13.0))
            .whitespace_nowrap()
            .cursor_pointer()
            .text_color(if on { t.ink } else { t.muted })
            .when(on, |b| b.bg(t.chip).border_b_w(2.0).border_color(t.ink).font_weight(FontWeight::SEMIBOLD))
            .child(words::tab(tab))
            .child(key(&alt_chord(letter, cx), t, cx))
            .on_click(cx.listener(move |pane, _, window, cx| pane.show(tab, window, cx)))
    }

    fn bar(&self, narrow: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let hide = div().id("pane-hide").flex().flex_none().items_center().gap(px(8.0)).text_size(px(12.0)).text_color(t.muted).whitespace_nowrap().cursor_pointer().on_click(cx.listener(|_, _, _, cx| cx.emit(PaneEvent::Hide)));
        let hide = if narrow { hide.text_size(px(18.0)).child("×") } else { hide.child(words::HIDE).child(key(&["Mod", "\\"], t, cx)) };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.0))
            .h(px(44.0))
            .pl(px(14.0))
            .pr(px(12.0))
            .border_b_w(1.0)
            .border_color(t.rule)
            .child(self.tab_button(Tab::Preview, "P", t, cx))
            .child(self.tab_button(Tab::Files, "E", t, cx))
            .child(div().flex_1())
            .child(hide)
    }

    /// While the grip is held, follows the pointer over the whole window.
    fn follow(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.drag?;
        let this = cx.entity().downgrade();
        Some(
            canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
                    let moving = this.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase.bubble() {
                            let x = waffle::unzoomed(f32::from(event.position.x));
                            let _ = moving.update(cx, |pane, cx| pane.dragged(x, cx));
                        }
                    });
                    let ending = this.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase.bubble() && event.button == MouseButton::Left {
                            let _ = ending.update(cx, |pane, cx| {
                                pane.drag = None;
                                cx.notify();
                            });
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        )
    }

    fn dragged(&mut self, x: f32, cx: &mut Context<Self>) {
        if let Some((from, width)) = self.drag {
            let next = (width + (from - x)).clamp(LIMITS.0, LIMITS.1).round();
            if next != self.width {
                self.width = next;
                cx.emit(PaneEvent::Resized(next));
                cx.notify();
            }
        }
    }
}

impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let narrow = Class::of(f32::from(waffle::viewport(window).width)) < Class::Wide;
        let bar = self.bar(narrow, &t, cx);
        let follow = self.follow(cx);
        let grip = div()
            .id("pane-grip")
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(px(8.0))
            .flex()
            .items_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_down(MouseButton::Left, cx.listener(|pane, event: &MouseDownEvent, _, cx| {
                pane.drag = Some((waffle::unzoomed(f32::from(event.position.x)), pane.width));
                cx.notify();
            }))
            .on_click(cx.listener(|pane, event: &gpui::ClickEvent, _, cx| {
                // A double-click puts the default width back.
                if event.click_count() == 2 {
                    pane.drag = None;
                    pane.width = WIDTH;
                    cx.emit(PaneEvent::Resized(WIDTH));
                    cx.notify();
                }
            }))
            .child(div().ml(px(2.0)).w(px(4.0)).h(px(32.0)).rounded(px(2.0)).bg(t.rule));
        let body = match self.tab {
            Tab::Preview => self.preview.clone().into_any_element(),
            Tab::Files => self.files.clone().into_any_element(),
        };
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|pane, _: &OpenPreview, window, cx| pane.show(Tab::Preview, window, cx)))
            .on_action(cx.listener(|pane, _: &OpenFiles, window, cx| pane.show(Tab::Files, window, cx)))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(t.paper)
            .text_color(t.ink)
            .when(!narrow, |p| p.child(grip))
            .children(follow)
            .child(bar)
            .child(div().flex().flex_col().flex_1().min_h_0().child(body))
    }
}
