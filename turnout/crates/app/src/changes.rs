//! The changes view: every file the session's turns changed, with their counts, and Undo for
//! the last turn's edits.

use gpui::{div, prelude::*, px, Context};
use turnout_core::application::{Command, EnginePort};


use crate::icon::Icon;
use crate::theme::{face, Palette, Type};
use crate::ui::{counts, Button, Kind};
use crate::window::{Centre, Workspace};

impl Workspace {
    pub(crate) fn changes(&self, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.changed_files();
        let (added, removed) = files.iter().fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
        let mut list = div().flex().flex_col();
        for f in &files {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.len(10.0))
                    .h(t.len(36.0))
                    .border_b_1()
                    .border_color(Palette::line())
                    .child(Icon::FileText.view(t.icon(), Palette::text2()))
                    .child(div().flex_1().min_w_0().truncate().font_family(face::MONO).text_size(t.mono()).child(f.path.clone()))
                    .child(counts(f.added, f.removed, t)),
            );
        }
        let busy = self.session.busy();
        div()
            .id("changes")
            .flex()
            .flex_col()
            .flex_1()
            .overflow_y_scroll()
            .px(t.len(32.0))
            .py(t.len(28.0))
            .gap(t.len(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.len(12.0))
                    .child(div().font_family(face::SERIF).text_size(t.headline()).child("Changes"))
                    .child(counts(added, removed, t))
                    .child(div().flex_1())
                    .child(Button::new("back", "Back to the conversation").kind(Kind::Quiet).render(t).on_click(cx.listener(|this, _, _, cx| {
                        this.centre = Centre::Conversation;
                        cx.notify();
                    })))
                    .child(
                        Button::new("undo", "Undo the last turn")
                            .icon(Icon::Rewind)
                            .kind(Kind::Danger)
                            .disabled(busy || files.is_empty())
                            .render(t)
                            .tooltip(crate::tooltip::text("Puts back the files the last turn changed"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.session.busy() {
                                    this.host.send(Command::Undo);
                                }
                                cx.notify();
                            })),
                    ),
            )
            .when_some(self.notice.clone(), |d, n| d.child(div().text_size(t.small()).text_color(Palette::text2()).child(n)))
            .when(files.is_empty(), |d| d.child(div().text_color(Palette::muted()).child("Nothing changed yet.")))
            .child(list)
            .child(div().h(px(1.0)))
    }
}
