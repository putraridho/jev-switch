//! What fills the rail's place: the usage rail, the side chat, or another pane. One slot, one
//! setter ([`ChatScreen::fill_rail`]): the last one asked for wins, and closing gives the rail
//! back. From wide up the slot is drawn in the rail's column; below that, and while the rail is
//! folded, it is a sheet over the conversation (in the window's layer once it is lifted).

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, AnyView, App, Context, Entity, Focusable, Window, WindowId};
use waffle::{px, Waffle};

use super::ChatScreen;
use crate::domain::layout::{ChatLayout, Rail};
use crate::interface::side_chat::{self as side, SideChats, SideEvent, SidePanel};

/// What fills the rail's place.
#[derive(Clone, Default)]
pub enum RailSlot {
    /// The usage rail (routing, folder, branch, providers).
    #[default]
    Usage,
    /// The side chat.
    SideChat,
    /// Another pane (a preview, a file).
    Pane(AnyView),
}

impl RailSlot {
    fn is_side_chat(&self) -> bool {
        matches!(self, Self::SideChat)
    }
}

/// The slot and the side chat's panel (made in each window, its questions kept here).
#[derive(Default)]
pub(super) struct State {
    pub(super) slot: RailSlot,
    /// The pane's width as last asked for (the pane remembers it; the layout fits it).
    pub(super) pane_width: Option<f32>,
    pub(super) chats: SideChats,
    panel: Option<(WindowId, Entity<SidePanel>)>,
}

impl ChatScreen {
    /// Migrates a session's side chat when its first turn saves and gives it a permanent id.
    pub(super) fn rename_side_chat(&self, from: crate::domain::transcript::SessionId, to: crate::domain::transcript::SessionId, cx: &mut Context<Self>) {
        if let Some(chat) = self.rail_slot.chats.borrow_mut().remove(&from) {
            self.rail_slot.chats.borrow_mut().insert(to, chat);
        }
        if let Some((_, panel)) = &self.rail_slot.panel {
            panel.update(cx, |panel, _| panel.session_renamed(from, to));
        }
    }

    /// Puts `slot` in the rail's place. The side chat it replaces closes and keeps its
    /// questions (the rail's first line offers it again).
    pub fn fill_rail(&mut self, slot: RailSlot, cx: &mut Context<Self>) {
        if self.rail_slot.slot.is_side_chat() && !slot.is_side_chat() {
            if let Some((_, panel)) = &self.rail_slot.panel {
                panel.update(cx, |panel, cx| panel.put_away(cx));
            }
        }
        self.rail_slot.slot = slot;
        cx.notify();
    }

    /// Whether a pane (not the usage rail or the side chat) fills the rail's place.
    pub fn has_pane(&self) -> bool {
        matches!(self.rail_slot.slot, RailSlot::Pane(_))
    }

    /// The width the pane asks for; the layout keeps it between 420 and 60% of the window and
    /// leaves the conversation its least.
    pub fn set_pane_width(&mut self, width: f32, cx: &mut Context<Self>) {
        if self.rail_slot.pane_width != Some(width) {
            self.rail_slot.pane_width = Some(width);
            cx.notify();
        }
    }

    /// The layout with the pane in the rail's place, when one is there.
    pub(super) fn with_pane(&self, layout: ChatLayout) -> ChatLayout {
        match self.rail_slot.slot {
            RailSlot::Pane(_) => layout.with_side(self.rail_slot.pane_width.unwrap_or(crate::domain::layout::SIDE_DEFAULT)),
            _ => layout,
        }
    }

    /// The side chat's panel for `window`, made when it is a new one.
    fn side_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<SidePanel> {
        let id = window.window_handle().window_id();
        if let Some((_, panel)) = self.rail_slot.panel.as_ref().filter(|(on, _)| *on == id) {
            return panel.clone();
        }
        let (aside, chats, main, mode) = (Rc::clone(&self.ports.aside), Rc::clone(&self.rail_slot.chats), std::sync::Arc::clone(&self.transcript), self.mode);
        let panel = cx.new(|cx| SidePanel::new(aside, chats, main, mode, window, cx));
        cx.subscribe_in(&panel, window, Self::on_side).detach();
        self.rail_slot.panel = Some((id, panel.clone()));
        self.sync_side(cx);
        panel
    }

    /// Hands the panel the main chat as it is now.
    pub(super) fn sync_side(&self, cx: &mut Context<Self>) {
        let Some((_, panel)) = &self.rail_slot.panel else { return };
        let working = self.transcript.turns().last().filter(|turn| turn.is_live()).and_then(|turn| turn.reply.as_ref()).map(|reply| reply.provider.to_string().into());
        let (main, h24) = (std::sync::Arc::clone(&self.transcript), self.h24);
        panel.update(cx, |panel, cx| panel.set_main(main, working, h24, cx));
    }

    /// The side chat's key: opens it (the cursor in its box) or closes it.
    pub fn toggle_side_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.side_panel(window, cx);
        if self.rail_slot.slot.is_side_chat() && panel.read(cx).is_open() {
            panel.update(cx, |panel, cx| panel.close(cx));
        } else {
            self.fill_rail(RailSlot::SideChat, cx);
            panel.update(cx, |panel, cx| panel.open(window, cx));
        }
    }

    /// `/btw …`: opens the side chat and asks what followed it (`clear` forgets its questions).
    pub(super) fn btw(&mut self, rest: &str, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.side_panel(window, cx);
        self.fill_rail(RailSlot::SideChat, cx);
        match crate::domain::side_chat::Btw::of(&format!("{} {rest}", crate::domain::side_chat::COMMAND)) {
            Some(crate::domain::side_chat::Btw::Ask(question)) => panel.update(cx, |panel, cx| panel.ask(&question, window, cx)),
            Some(crate::domain::side_chat::Btw::Clear) => panel.update(cx, |panel, cx| {
                panel.clear(cx);
                panel.open(window, cx);
            }),
            _ => panel.update(cx, |panel, cx| panel.open(window, cx)),
        }
    }

    fn on_side(&mut self, _: &Entity<SidePanel>, event: &SideEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SideEvent::Closed => {
                if self.rail_slot.slot.is_side_chat() {
                    self.fill_rail(RailSlot::Usage, cx);
                }
                if let Some(parts) = &self.parts {
                    window.focus(&parts.composer.focus_handle(cx), cx);
                }
            }
            SideEvent::AddToMessage(quote) => {
                if let Some(parts) = &self.parts {
                    let composer = parts.composer.clone();
                    let draft = format!("{quote}{}", composer.read(cx).draft(cx));
                    composer.update(cx, |composer, cx| composer.set_draft(&draft, window, cx));
                    window.focus(&composer.focus_handle(cx), cx);
                }
            }
        }
    }

    /// Whether the slot shows something besides the usage rail.
    pub(super) fn slot_open(&self, cx: &App) -> bool {
        match &self.rail_slot.slot {
            RailSlot::Usage => false,
            RailSlot::SideChat => self.rail_slot.panel.as_ref().is_some_and(|(_, panel)| panel.read(cx).is_open()),
            RailSlot::Pane(_) => true,
        }
    }

    /// What the slot draws, when it holds something besides the usage rail.
    fn slot_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.slot_open(cx) {
            return None;
        }
        match self.rail_slot.slot.clone() {
            RailSlot::Usage => None,
            RailSlot::SideChat => Some(self.side_panel(window, cx).into_any_element()),
            RailSlot::Pane(view) => Some(view.into_any_element()),
        }
    }

    /// The rail's column, when the slot fills it (wide and up, rail not folded).
    pub(super) fn rail_slot_column(&mut self, layout: &ChatLayout, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !matches!(layout.rail, Rail::Column(_) | Rail::Side(_)) {
            return None;
        }
        self.slot_view(window, cx)
    }

    /// The slot as a sheet over the conversation, where the rail has no column.
    pub(super) fn rail_slot_sheet(&mut self, layout: &ChatLayout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if matches!(layout.rail, Rail::Column(_) | Rail::Side(_)) {
            return None;
        }
        let full = matches!(self.rail_slot.slot, RailSlot::Pane(_));
        let view = self.slot_view(window, cx)?;
        // A pane is a full sheet (the design's): its own tabs and Hide sit at its top.
        if full {
            return Some(div().id("chat-rail-slot-sheet").absolute().inset_0().flex().flex_col().bg(t.paper).occlude().child(div().flex_1().min_h_0().child(view)).into_any_element());
        }
        let sheet = div()
            .id("chat-side-chat-sheet")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(gpui::relative(0.72))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded_t(px(12.0))
            .border_t_1()
            .border_color(t.rule)
            .bg(t.paper)
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().flex_none().self_center().mt(px(8.0)).w(px(36.0)).h(px(4.0)).rounded(px(2.0)).bg(t.rule))
            .child(div().flex_1().min_h_0().child(view));
        let scrim = div()
            .id("chat-side-chat-scrim")
            .absolute()
            .inset_0()
            .bg(t.scrim)
            .on_click(cx.listener(|screen, _, window, cx| {
                if screen.rail_slot.slot.is_side_chat() {
                    screen.toggle_side_chat(window, cx);
                }
            }));
        Some(div().id("chat-rail-slot-sheet").absolute().inset_0().child(scrim).child(sheet).into_any_element())
    }

    /// The usage rail's first line while the side chat is closed and holds questions.
    pub(super) fn side_rail_line(&self, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_, panel) = self.rail_slot.panel.as_ref()?;
        let count = panel.read(cx).rail_line()?;
        let this = cx.entity().downgrade();
        let open = move |window: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |screen, cx| screen.toggle_side_chat(window, cx));
        };
        Some(side::rail_line(count, open, t).into_any_element())
    }
}
