//! The commit card and the Create PR card, which take the composer's place (they ask before
//! anything changes, as an approval does), and the merge dialog. Keys: ⌘↵ the first button,
//! ⌘⇧↵ the second, Esc cancels.

use gpui::{div, prelude::*, AnyElement, App, ClickEvent, Context, Div, Entity, Focusable, FontWeight, KeyDownEvent, Render, SharedString, Window};
use waffle::button::{button, Look};
use waffle::dialog::{action, dialog, Dialog};
use waffle::field::area::TextArea;
use waffle::keytext::hint;
use waffle::text::{mono, serif};
use waffle::zoom::Borders;
use waffle::{px, Waffle};

use super::parts::counts;
use super::publishing::{Card, CommitCard, PrCard, Publishing};
use crate::domain::pull::{self, Standing};

impl Publishing {
    fn card_frame(t: &Waffle) -> Div {
        div().flex().flex_col().gap(px(12.0)).p(px(16.0)).rounded(px(8.0)).border_w(1.0).border_color(t.faint).bg(t.paper).text_color(t.ink)
    }

    /// A box around a text area: `ring` draws the focused 2 px ink edge.
    fn boxed(id: &'static str, area: &Entity<TextArea>, mono_text: bool, ring: bool, t: &Waffle) -> gpui::Stateful<Div> {
        let target = area.clone();
        let frame = div()
            .id(id)
            .flex()
            .rounded(px(6.0))
            .px(px(12.0))
            .py(px(10.0))
            .text_size(px(13.0))
            .line_height(px(20.0))
            .cursor_text()
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| window.focus(&target.focus_handle(cx), cx));
        let frame = if mono_text { frame.font_family(waffle::face::MONO) } else { frame };
        let frame = if ring { frame.border_w(2.0).border_color(t.ink) } else { frame.border_w(1.0).border_color(t.rule) };
        frame.child(area.clone())
    }

    fn commit_card(&self, card: &CommitCard, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let ticked = card.files.iter().filter(|file| file.ticked).count();
        let branch = match self.watch.read(cx).state() {
            crate::domain::branch::BlockState::Branch(branch) => branch.name.clone(),
            _ => String::new(),
        };
        let files = card.files.iter().enumerate().map(|(i, file)| {
            let on = file.ticked;
            let tick = div()
                .id(("commit-tick", i))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(14.0))
                .rounded(px(3.0))
                .border_w(1.5)
                .border_color(if on { t.ink } else { t.faint })
                .when(on, |b| b.bg(t.ink).text_color(t.paper).text_size(px(10.0)).font_family(waffle::face::MARKS).child("✓"))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.tick(i, cx)));
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(13.0))
                .child(tick)
                .child(mono(SharedString::from(file.path.clone()), 12.0, t.ink).italic().underline())
                .child(div().text_size(px(12.0)).text_color(t.faint).child(if file.staged { "staged" } else { "not staged" }))
                .child(div().flex_1())
                .child(counts(file.added, file.removed, t))
        });
        let busy = self.busy.is_some();
        let can_commit = !busy && ticked > 0;
        let key = |keys: &[&str]| hint(keys, cx);
        let push = button("commit-push", "Commit and push", Some(&key(&["Mod", "Enter"])), Look::Primary, t)
            .when(can_commit, |b| b.on_click(cx.listener(|this, _, _, cx| this.commit(true, cx))))
            .when(!can_commit, |b| b.opacity(0.55));
        let only = button("commit-only", "Commit only", Some(&key(&["Mod", "Shift", "Enter"])), Look::Default, t)
            .when(can_commit, |b| b.on_click(cx.listener(|this, _, _, cx| this.commit(false, cx))))
            .when(!can_commit, |b| b.opacity(0.55));
        let cancel = button("commit-cancel", "Cancel", Some(&key(&["Esc"])), Look::Default, t).on_click(cx.listener(|this, _, _, cx| this.cancel(cx)));
        let caption = format!("{} Esc commits nothing.", card.caption);
        Self::card_frame(t)
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(8.0))
                    .child(div().flex().items_baseline().gap(px(5.0)).text_size(px(15.0)).child(serif("Commit", 22.0, 28.0)).child(SharedString::from(pull::commit_title(ticked))))
                    .child(div().flex_1())
                    .child(mono(SharedString::from(format!("to {branch}")), 12.0, t.muted)),
            )
            .child(Self::boxed("commit-message-box", &card.text, true, true, t))
            .child(div().id("commit-files").max_h(px(180.0)).overflow_y_scroll().flex().flex_col().gap(px(6.0)).children(files))
            .child(div().flex().items_center().gap(px(8.0)).flex_wrap().child(push).child(only).child(div().flex_1()).child(cancel))
            .child(match (&card.error, self.busy) {
                (Some(error), _) => div().text_size(px(12.0)).text_color(t.alert).child(SharedString::from(error.clone())),
                (None, Some(busy)) => div().text_size(px(12.0)).text_color(t.muted).child(busy),
                (None, None) => div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.faint).child(SharedString::from(caption)),
            })
    }

    fn pr_card(&self, card: &PrCard, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let draft = &card.draft;
        let busy = self.busy.is_some();
        let key = |keys: &[&str]| hint(keys, cx);
        let make_draft = button("pr-draft", "Create draft PR", Some(&key(&["Mod", "Enter"])), Look::Primary, t)
            .when(!busy, |b| b.on_click(cx.listener(|this, _, _, cx| this.create_pr(true, cx))))
            .when(busy, |b| b.opacity(0.55));
        let make = button("pr-create", "Create PR", None, Look::Default, t)
            .when(!busy, |b| b.on_click(cx.listener(|this, _, _, cx| this.create_pr(false, cx))))
            .when(busy, |b| b.opacity(0.55));
        let cancel = button("pr-cancel", "Cancel", Some(&key(&["Esc"])), Look::Default, t).on_click(cx.listener(|this, _, _, cx| this.cancel(cx)));
        Self::card_frame(t)
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(5.0))
                            .text_size(px(15.0))
                            .child(serif("Create PR", 22.0, 28.0))
                            .child(mono(SharedString::from(format!("{} ← {}", draft.base, draft.head)), 12.0, t.muted)),
                    )
                    .child(div().flex_1())
                    .child(div().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(format!("{} · {}", crate::domain::words::commits(draft.commits), crate::domain::words::files(draft.files))))),
            )
            .child(Self::boxed("pr-title-box", &card.title, false, false, t).font_weight(FontWeight::MEDIUM).text_size(px(14.0)))
            .child(Self::boxed("pr-body-box", &card.body, false, false, t).text_color(t.muted))
            .child(div().flex().items_center().gap(px(8.0)).child(make_draft).child(make).child(div().flex_1()).child(cancel))
            .children(card.error.as_ref().map(|error| div().text_size(px(12.0)).text_color(t.alert).child(SharedString::from(error.clone()))))
            .children(self.busy.map(|busy| div().text_size(px(12.0)).text_color(t.muted).child(busy)))
    }

    /// The merge dialog, while it is open: over the whole window, with the base and branch named.
    pub fn merge_dialog(this: &Entity<Self>, compact: bool, t: &Waffle, cx: &App) -> Option<AnyElement> {
        let me = this.read(cx);
        if !me.confirm {
            return None;
        }
        let Standing::Ready(Some(pull)) = &me.standing else { return None };
        let branch = match me.watch.read(cx).state() {
            crate::domain::branch::BlockState::Branch(branch) => branch.clone(),
            _ => return None,
        };
        let (cancel_to, merge_to, scrim_to) = (this.downgrade(), this.downgrade(), this.downgrade());
        let body = div().text_size(px(14.0)).line_height(px(20.0)).text_color(t.muted).child(SharedString::from(pull::merge_body(pull.request.number, &branch.name, &branch.base)));
        let content = Dialog {
            title: SharedString::from(pull::merge_title(pull.request.number, &branch.base)),
            body: body.into_any_element(),
            actions: vec![
                action("merge-cancel", "Cancel", Look::Default, compact, t).on_click(move |_, _, cx| { let _ = cancel_to.update(cx, |p, cx| p.cancel(cx)); }).into_any_element(),
                action("merge-confirm", "Merge", Look::Primary, compact, t).on_click(move |_, _, cx| { let _ = merge_to.update(cx, |p, cx| p.merge(cx)); }).into_any_element(),
            ],
        };
        let on_scrim: waffle::dialog::OnScrim = Box::new(move |_, cx| { let _ = scrim_to.update(cx, |p, cx| p.cancel(cx)); });
        Some(dialog(content, compact, Some(on_scrim), t).into_any_element())
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" {
            self.cancel(cx);
            cx.stop_propagation();
        } else if keystroke.key == "enter" && keystroke.modifiers.secondary(cx) {
            // ⌘↵ and ⌘⇧↵: the card's first and second button.
            let second = keystroke.modifiers.shift;
            match &self.card {
                Some(Card::Commit(_)) => self.commit(!second, cx),
                Some(Card::Pr(_)) => self.create_pr(!second, cx),
                None => {}
            }
            cx.stop_propagation();
        }
    }
}

impl Render for Publishing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let card = match self.card.take() {
            Some(Card::Commit(card)) => {
                let element = self.commit_card(&card, &t, cx);
                self.card = Some(Card::Commit(card));
                Some(element)
            }
            Some(Card::Pr(card)) => {
                let element = self.pr_card(&card, &t, cx);
                self.card = Some(Card::Pr(card));
                Some(element)
            }
            None => None,
        };
        div().on_key_down(cx.listener(Self::on_key)).children(card)
    }
}
