//! The session's own actions, behind the "…" beside its title: rename, pin, copy, save as
//! Markdown, compact and archive. Pin and archive are the same marks the terminal's `/sessions` sets.

use gpui::prelude::*;
use gpui::{deferred, div, px, Context, Div, Focusable, Window};
use turnout_core::domain::session::SessionMark;

use crate::icon::Icon;
use crate::input::{FieldEvent, Height, TextArea};
use crate::theme::{Palette, Type};
use crate::ui::{divider, icon_button, menu, MenuRow};
use crate::window::{Menu, Workspace};

impl Workspace {
    /// Whether the store has this session pinned.
    pub(crate) fn pinned(&self) -> bool {
        self.session
            .key
            .as_ref()
            .is_some_and(|k| self.saved.iter().any(|r| &r.key == k && r.pinned))
    }

    /// The "…" button and, while open, its menu under it, right-aligned.
    pub(crate) fn session_actions(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let open = self.menu == Some(Menu::Session);
        let button = icon_button("session-more", Icon::More, open, t)
            .tooltip(crate::tooltip::text("Session actions"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu = if this.menu == Some(Menu::Session) {
                    None
                } else {
                    Some(Menu::Session)
                };
                cx.notify();
            }));
        let mut el = div().relative().flex_none().child(button);
        if open {
            el = el.child(
                deferred(
                    div()
                        .absolute()
                        .top(t.control() + px(6.0))
                        .right_0()
                        .occlude()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            if this.menu == Some(Menu::Session) {
                                this.menu = None;
                                cx.notify();
                            }
                        }))
                        .child(crate::ui::enter(
                            "session-menu",
                            self.session_menu(t, cx),
                            -6.0,
                        )),
                )
                .with_priority(1),
            );
        }
        el
    }

    /// "Compact the chat", with how full the context is and what compacting does.
    fn compact_row(&self, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        let pct = self.session.context_percent();
        let mut row = MenuRow::new("session-compact", "Compact the chat")
            .lead(Icon::Layers.view(t.icon(), Palette::text2()))
            .dim(self.session.turns.is_empty() || self.session.busy());
        if let Some(p) = pct {
            row = row.hint(format!("{p}% full"));
        }
        div()
            .flex()
            .flex_col()
            .child(row.render(t).on_click(cx.listener(|this, _, _, cx| {
                this.menu = None;
                this.compact(cx);
                cx.notify();
            })))
            .children(pct.map(|p| div().px(t.len(8.0)).child(crate::ui::usage_bar(p, t))))
            .child(
                div()
                    .px(t.len(8.0))
                    .pt(t.len(4.0))
                    .pb(t.len(6.0))
                    .max_w(t.len(300.0))
                    .text_size(t.small())
                    .text_color(Palette::muted())
                    .child("Sums up the chat so far and carries on in a fresh one with more room"),
            )
    }

    fn session_menu(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let saved = self.session.key.is_some();
        let pinned = self.pinned();
        let busy = self.session.busy();
        let lead = |i: Icon| i.view(t.icon(), Palette::text2());
        let mut pin = MenuRow::new(
            "session-pin",
            if pinned { "Unpin" } else { "Pin to the top" },
        )
        .lead(lead(Icon::Pin))
        .dim(!saved);
        let mut archive = MenuRow::new("session-archive", "Archive")
            .lead(lead(Icon::Archive))
            .dim(!saved || busy);
        if !saved {
            pin = pin.hint("After the first turn");
            archive = archive.hint("After the first turn");
        } else if busy {
            archive = archive.hint("Stop the turn first");
        }
        menu(t)
            .min_w(t.len(280.0))
            .child(
                MenuRow::new("session-rename", "Rename")
                    .lead(lead(Icon::Edit))
                    .render(t)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.menu = None;
                        this.start_rename(window, cx);
                    })),
            )
            .child(
                pin.render(t)
                    .tooltip(crate::tooltip::text(
                        "Pinned sessions stay at the top here and in jev-code",
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        if this.session.key.is_some() {
                            this.mark_session(SessionMark::Pin(!pinned), cx);
                        }
                    })),
            )
            .child(divider())
            .child(self.compact_row(t, cx))
            .child(divider())
            .child(
                MenuRow::new("session-copy", "Copy the last answer")
                    .lead(lead(Icon::Copy))
                    .render(t)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        this.copy_last_answer(cx);
                        cx.notify();
                    })),
            )
            .child(
                MenuRow::new("session-export", "Save as Markdown")
                    .lead(lead(Icon::Download))
                    .render(t)
                    .tooltip(crate::tooltip::text(
                        "Saves the chat to your Downloads folder",
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        this.export(cx);
                        cx.notify();
                    })),
            )
            .child(divider())
            .child(
                archive
                    .render(t)
                    .tooltip(crate::tooltip::text(
                        "Takes it off the list. jev-code's /sessions can bring it back.",
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        if this.session.key.is_some() && !this.session.busy() {
                            this.mark_session(SessionMark::Archive(true), cx);
                        }
                        cx.notify();
                    })),
            )
    }

    /// Saves a pin or an archive mark; archiving moves to a new session in the same folder.
    pub(crate) fn mark_session(&mut self, mark: SessionMark, cx: &mut Context<Self>) {
        let Some(key) = self.session.key.clone() else {
            return;
        };
        match self.history.mark(&key, mark) {
            Ok(()) => {
                if mark == SessionMark::Archive(true) {
                    let title = self.session.title.clone();
                    let folder = self.session.folder.clone();
                    self.open(folder, None, cx);
                    self.notice = Some(format!(
                        "Archived \u{201c}{title}\u{201d}. jev-code's /sessions can bring it back."
                    ));
                }
                self.reload_saved(cx);
            }
            Err(e) => self.notice = Some(format!("Couldn't save that: {e}.")),
        }
        cx.notify();
    }

    /// Turns the title into a field; Enter keeps the new name, Esc puts the old one back.
    pub(crate) fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.session.title.clone();
        let field = cx.new(|cx| {
            let mut area = TextArea::new("Name this session", None, cx);
            area.set_height(
                Height {
                    min: px(0.0),
                    max_rows: 1,
                },
                cx,
            );
            area.set_text(&title, cx);
            area
        });
        let sub = cx.subscribe_in(
            &field,
            window,
            |this, field, event: &FieldEvent, window, cx| match event {
                FieldEvent::Submit => {
                    let name = field.read(cx).text().to_owned();
                    this.end_rename(window, cx);
                    this.rename(name, cx);
                }
                FieldEvent::Escape => this.end_rename(window, cx),
                FieldEvent::Changed => {}
            },
        );
        let focus = field.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        self.title_edit = Some((field, sub));
        cx.notify();
    }

    fn end_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.title_edit = None;
        let area = self.composer.read(cx).focus_handle(cx);
        window.focus(&area, cx);
        cx.notify();
    }
}
