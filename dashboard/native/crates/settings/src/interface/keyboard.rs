//! Keyboard: the single-key switch, and every command's keys with a recorder to change them
//! (a clash names the command that has the keys and offers to take them over).

use command::domain::keymap::Refusal;
use command::interface::caps::{caps, Look as CapLook};
use command::interface::record::stroke_of;
use command::Group;
use gpui::{div, prelude::*, AnyElement, App, Context, FocusHandle, Focusable, KeyDownEvent, SharedString, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, Look};
use waffle::focus::{FocusRing, Ring};
use waffle::Waffle;

use super::parts::{panel, Head};
use super::screen::SettingsScreen;
use crate::domain::keys::{press, rows, KeyRow, Press, Recording};
use crate::domain::layout::Layout;
use crate::domain::search::Entry;

/// The Keyboard page's state: the group listed and the row being recorded.
pub struct KeyEdit {
    group: Group,
    recording: Option<Recording>,
    /// Takes the key presses while a row records.
    focus: FocusHandle,
    /// Why `keymap.json` could not be opened, said under the page.
    open_error: Option<String>,
    /// The recording is a design state shown without the keyboard: it stays until a key or
    /// click of the person's changes it.
    pinned: bool,
}

impl KeyEdit {
    /// The first group listed, nothing recorded.
    pub fn new<T>(cx: &mut Context<T>) -> Self {
        Self { group: Group::Everywhere, recording: None, focus: cx.focus_handle(), open_error: None, pinned: false }
    }

    /// Stops recording (and answers keys again) when the page was left or the recorder lost
    /// the keyboard: the keys must never stay paused.
    pub fn guard(&mut self, on_page: bool, window: &Window, cx: &mut App) {
        if !self.pinned && self.recording.is_some() && !(on_page && self.focus.is_focused(window)) {
            self.recording = None;
            command::pause(cx, false);
        }
    }
}

impl SettingsScreen {
    /// The design's clash state (`--settings keyboard-clash`): the keys of "Next agent waiting
    /// for you" being recorded, and refused because the side list has them. Nothing is saved.
    pub(super) fn show_clash(&mut self, cx: &mut Context<Self>) {
        self.keys.recording = crate::domain::keys::design_clash(command::keymap(cx));
        self.keys.pinned = self.keys.recording.is_some();
        cx.notify();
    }

    fn record(&mut self, action: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.keys.pinned = false;
        self.keys.recording = Some(Recording { action, refused: None });
        command::pause(cx, true);
        window.focus(&self.keys.focus, cx);
        cx.notify();
    }

    fn stop_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keys.pinned = false;
        self.keys.recording = None;
        command::pause(cx, false);
        window.focus(&self.focus_handle(cx), cx);
        cx.notify();
    }

    /// A key pressed while a row records.
    fn recorded(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(recording) = self.keys.recording.clone() else { return };
        cx.stop_propagation();
        let keymap = command::keymap(cx);
        let Some(stroke) = stroke_of(&event.keystroke, keymap.platform()) else { return };
        match press(keymap, recording.action, stroke) {
            Press::Cancel => self.stop_recording(window, cx),
            Press::Remove => {
                command::change(cx, |keymap| keymap.rebind(recording.action, None, false)).ok();
                self.stop_recording(window, cx);
            }
            Press::Take(stroke) => {
                command::change(cx, |keymap| keymap.rebind(recording.action, Some(stroke), false)).ok();
                self.stop_recording(window, cx);
            }
            Press::Refuse(stroke, refusal) => {
                self.keys.recording = Some(Recording { action: recording.action, refused: Some((stroke, refusal)) });
                cx.notify();
            }
        }
    }

    /// "Use it here, unbind there".
    fn take_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Recording { action, refused: Some((stroke, _)) }) = self.keys.recording.clone() else { return };
        command::change(cx, |keymap| keymap.rebind(action, Some(stroke), true)).ok();
        self.stop_recording(window, cx);
    }

    fn key_row(&self, row: &KeyRow, singles_on: bool, platform: command::Platform, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        let action = row.action;
        let recording = self.keys.recording.as_ref().filter(|r| r.action == action);
        let asking = recording.and_then(|r| r.refused.as_ref());
        let ring = Ring::inside(t);
        let id = SharedString::from(format!("key-{action}"));
        let keys: AnyElement = match recording {
            Some(r) => {
                let shown = r.refused.as_ref().map(|(stroke, refusal)| (stroke.clone(), if matches!(refusal, Refusal::Clash(_)) { CapLook::Clash } else { CapLook::Normal }));
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().text_size(px(12.0)).text_color(t.muted).child("Press the new keys"))
                    .child(
                        div()
                            .flex()
                            .gap(px(3.0))
                            .p(px(3.0))
                            .min_w(px(28.0))
                            .min_h(px(28.0))
                            .border_w(1.0)
                            .border_dashed()
                            .border_color(t.faint)
                            .rounded(px(7.0))
                            .children(shown.map(|(stroke, look)| caps(&stroke, platform, look, t))),
                    )
                    .into_any_element()
            }
            None => command::interface::caps::keys(&row.keys, &row.singles, singles_on, platform, t).into_any_element(),
        };
        let state: AnyElement = if row.changed && recording.is_none() {
            let reset = this.clone();
            div()
                .id(SharedString::from(format!("reset-{action}")))
                .focus_ring(ring)
                .w(px(64.0))
                .flex()
                .justify_end()
                .text_size(px(12.0))
                .text_color(t.ink)
                .cursor_pointer()
                .rounded(px(4.0))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    command::change(cx, |keymap| {
                        keymap.reset(action);
                        Ok(())
                    })
                    .ok();
                    reset.update(cx, |_, cx| cx.notify()).ok();
                })
                .child("↺ Reset")
                .into_any_element()
        } else {
            div().w(px(64.0)).flex().justify_end().text_size(px(12.0)).text_color(t.faint).child(if recording.is_some() { "" } else { "Default" }).into_any_element()
        };
        let line = div()
            .id(id)
            .focus_ring(ring)
            .flex()
            .items_center()
            .gap(px(16.0))
            .min_h(px(46.0))
            .px(px(10.0))
            .mx(px(-10.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .when(recording.is_some(), |r| r.shadow(ring.shadows()))
            .on_click({
                let this = this.clone();
                move |_, window, cx| {
                    this.update(cx, |screen, cx| screen.record(action, window, cx)).ok();
                }
            })
            .child(div().flex_1().min_w_0().text_size(px(13.5)).child(row.title))
            .child(keys)
            .child(state);
        let message = asking.map(|(stroke, refusal)| {
            let words = refusal.words(stroke, platform);
            let clash = matches!(refusal, Refusal::Clash(_));
            let (take, cancel) = (this.clone(), this.clone());
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .pt(px(10.0))
                .pb(px(14.0))
                .child(div().text_color(t.decide).child("◆"))
                .child(div().flex_1().min_w_0().text_size(px(13.0)).child(words))
                .when(clash, |m| {
                    m.child(button(format!("take-{action}"), "Use it here, unbind there", None, Look::Primary, t).on_click(move |_, window, cx| {
                        take.update(cx, |screen, cx| screen.take_over(window, cx)).ok();
                    }))
                })
                .child(button(format!("cancel-{action}"), "Cancel", Some("Esc"), Look::Default, t).on_click(move |_, window, cx| {
                    cancel.update(cx, |screen, cx| screen.stop_recording(window, cx)).ok();
                }))
        });
        let was = (row.changed && recording.is_none()).then(|| row.default_hint.clone()).flatten().map(|hint| {
            div().text_size(px(12.0)).text_color(t.muted).pb(px(10.0)).mt(px(-6.0)).child(format!("Changed from {hint}"))
        });
        div().flex().flex_col().border_t_w(1.0).border_color(t.rule).child(line).children(message).children(was).into_any_element()
    }

    pub(super) fn keyboard_page(&mut self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let on = self.current().shortcuts;
        let platform = command::keymap(cx).platform();
        let list = rows(command::keymap(cx), self.keys.group);
        let group = self.keys.group;
        let this = cx.entity().downgrade();
        let chips = div().flex().flex_wrap().gap(px(6.0)).children(Group::ALL.map(|g| {
            let this = this.clone();
            let current = g == group;
            div()
                .id(SharedString::from(format!("group-{}", g.title())))
                .focus_ring(Ring::on_paper(t))
                .px(px(10.0))
                .py(px(3.0))
                .rounded(px(99.0))
                .text_size(px(12.5))
                .cursor_pointer()
                .when(current, |c| c.bg(t.chip).text_color(t.ink))
                .when(!current, |c| c.text_color(t.muted))
                .on_click(move |_, _, cx| {
                    this.update(cx, |screen, cx| {
                        screen.keys.group = g;
                        screen.keys.recording = None;
                        command::pause(cx, false);
                        cx.notify();
                    })
                    .ok();
                })
                .child(g.title())
        }));
        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.0))
            .mb(px(10.0))
            .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(group.title()))
            .child(div().text_size(px(13.0)).text_color(t.muted).whitespace_nowrap().child(group.works()))
            .child(div().flex_1())
            .child(chips);
        let recorder = self.keys.focus.clone();
        let rows_view = div()
            .flex()
            .flex_col()
            .track_focus(&recorder)
            .capture_key_down(cx.listener(|screen, event: &KeyDownEvent, window, cx| screen.recorded(event, window, cx)))
            .children(list.iter().map(|row| self.key_row(row, on, platform, t, cx)));
        let foot = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(16.0))
            .border_t_w(1.0)
            .border_color(t.rule)
            .pt(px(12.0))
            .pb(px(8.0))
            .text_size(px(12.5))
            .text_color(t.muted)
            .child(div().flex_1().min_w(px(200.0)).child(self.keys.open_error.clone().unwrap_or_else(|| "While recording: Esc cancels, Backspace removes the shortcut. Keys the system owns are refused with the reason.".to_owned())))
            .child(
                div()
                    .id("open-keymap-file")
                    .focus_ring(Ring::on_paper(t))
                    .text_color(t.ink)
                    .underline()
                    .cursor_pointer()
                    .child("Open keymap.json")
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.keys.open_error = command::open_file(cx).err();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("reset-all-keys")
                    .focus_ring(Ring::on_paper(t))
                    .text_color(t.ink)
                    .underline()
                    .cursor_pointer()
                    .child("Reset all")
                    .on_click(move |_, _, cx: &mut App| command::reset_all(cx)),
            );
        vec![
            panel(
                Head::default(),
                div().flex().flex_col().py(px(4.0)).child(self.entry_row(Entry::SingleKeys, "", l, t, cx).last(true).render(l, t)),
                l,
                t,
            )
            .into_any_element(),
            panel(
                Head::default(),
                div().flex().flex_col().pt(px(16.0)).child(head).child(rows_view).child(foot),
                l,
                t,
            )
            .into_any_element(),
        ]
    }
}
