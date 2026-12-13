//! The composer and what sits on it: the AI's questions and the approval the turn waits on,
//! messages queued behind the running turn, attachments, the mode picker, the model, effort
//! and orchestration menus, the context ring, and Stop beside Send.

use gpui::{anchored, deferred, div, prelude::*, px, Anchor, Context, Div, Focusable, FontWeight, Hsla};
use turnout_core::domain::asks::ApprovalAnswer;
use turnout_core::domain::session::{Effort, Mode, Pick};
use turnout_core::infrastructure::engine::provider_name;

use crate::conversation::file_chip;
use crate::icon::{self, Icon};
use crate::theme::{face, Palette, Type};
use crate::ui::{divider, menu, menu_label, Button, Kind, MenuRow};
use crate::window::{Menu, Workspace};

fn effort_label(e: Effort) -> &'static str {
    match e {
        Effort::Default => "Default",
        Effort::Low => "Low",
        Effort::Medium => "Medium",
        Effort::High => "High",
    }
}

impl Workspace {
    pub(crate) fn composer_dock(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let mut dock = div().flex().flex_col().flex_none().w_full().max_w(t.len(820.0)).mx_auto().px(t.len(32.0)).pb(t.len(20.0)).gap(t.len(8.0));
        if self.session.questions.is_some() {
            dock = dock.child(self.question_card(t, cx));
        }
        if !self.session.queue.is_empty() {
            dock = dock.child(self.queue_view(t, cx));
        }
        dock.child(self.composer_box(t, cx))
    }

    fn queue_view(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let mut col = div().flex().flex_col().gap(t.len(4.0));
        col = col.child(div().text_size(t.small()).text_color(Palette::muted()).child("Queued · sent in order when this turn ends"));
        for (i, text) in self.session.queue.iter().enumerate() {
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.len(8.0))
                    .h(t.control())
                    .px(t.len(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(Palette::line())
                    .child(div().flex_none().font_family(face::MONO).text_size(t.mono()).text_color(Palette::faint()).child(format!("{}", i + 1)))
                    .child(div().flex_1().min_w_0().truncate().text_color(Palette::text2()).child(text.clone()))
                    .child(
                        crate::ui::icon_button(("unqueue", i), Icon::Close, false, t)
                            .tooltip(crate::tooltip::text("Remove from the queue"))
                            .on_click(cx.listener(move |this, _, _, cx| this.unqueue(i, cx))),
                    ),
            );
        }
        col
    }

    fn composer_box(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let busy = self.session.busy();
        let mut boxed = div()
            .flex()
            .flex_col()
            .gap(t.len(8.0))
            .p(t.len(12.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(if self.session.approval.is_some() { Palette::needs() } else { Palette::line_strong() })
            .bg(Palette::surface());
        if self.session.approval.is_some() {
            return boxed.child(self.approval_bar(t, cx));
        }
        if !self.attachments.is_empty() {
            let mut chips = div().flex().flex_wrap().gap(t.len(6.0));
            for (i, a) in self.attachments.iter().enumerate() {
                chips = chips.child(
                    div()
                        .id(("attachment", i))
                        .tooltip(crate::tooltip::text(a.clone()))
                        .child(
                            file_chip(a, 0, 0, t).child(
                                div()
                                    .id(("detach", i))
                                    .cursor_pointer()
                                    .child(Icon::Close.view(t.icon(), Palette::muted()))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if i < this.attachments.len() {
                                            this.attachments.remove(i);
                                        }
                                        cx.notify();
                                    })),
                            ),
                        ),
                );
            }
            boxed = boxed.child(chips);
        }
        let placeholder = if busy { "Add to the queue…" } else { "Ask anything…" };
        self.composer.update(cx, |a, cx| a.set_placeholder(placeholder, cx));
        boxed = boxed.child(div().px(t.len(2.0)).text_size(t.body()).line_height(t.len(20.0)).child(self.composer.clone()));

        // The toolbar.
        let mut bar = div().flex().items_center().gap(t.len(6.0));
        bar = bar.child(
            crate::ui::icon_button("attach", Icon::Attach, false, t)
                .tooltip(crate::tooltip::text("Attach files"))
                .on_click(cx.listener(|this, _, _, cx| this.attach(cx))),
        );
        bar = bar.child(self.mode_picker(t, cx));
        bar = bar.child(self.model_trigger(t, cx));
        bar = bar.child(self.effort_trigger(t, cx));
        bar = bar.child(div().flex_1());
        if let Some(pct) = self.session.context_percent() {
            bar = bar.child(div().id("context").tooltip(crate::tooltip::text(format!("{pct}% of the context window used"))).child(crate::ui::usage_ring(pct, t)));
        }
        if busy {
            bar = bar.child(
                Button::new("stop", "Stop")
                    .icon(Icon::Stop)
                    .key("Esc")
                    .render(t)
                    .on_click(cx.listener(|this, _, _, cx| this.stop(cx))),
            );
        }
        bar = bar.child(
            Button::new("send", if busy { "Queue" } else { "Send" })
                .icon(Icon::Send)
                .kind(Kind::Primary)
                .render(t)
                .on_click(cx.listener(|this, _, w, cx| this.submit(w, cx))),
        );
        boxed.child(bar)
    }

    fn mode_picker(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let mut seg = div().flex().flex_none().items_center().h(t.control()).p(px(2.0)).rounded(px(8.0)).border_1().border_color(Palette::line());
        for mode in Mode::ALL {
            let on = self.session.mode == mode;
            let color: Hsla = if mode == Mode::Auto && on { Palette::needs().into() } else if on { Palette::text().into() } else { Palette::text2().into() };
            seg = seg.child(
                div()
                    .id(("mode", mode as usize))
                    .flex()
                    .items_center()
                    .h_full()
                    .px(t.len(8.0))
                    .rounded(px(6.0))
                    .text_size(t.small())
                    .text_color(color)
                    .when(on, |d| d.bg(Palette::raised()).font_weight(FontWeight::MEDIUM))
                    .cursor_pointer()
                    .hover(|s| s.bg(Palette::hover()))
                    .tooltip(crate::tooltip::text(mode.meaning()))
                    .child(mode.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.session.mode = mode;
                        cx.notify();
                    })),
            );
        }
        seg
    }

    fn trigger(id: &'static str, lead: gpui::AnyElement, label: String, open: bool, t: Type) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap(t.len(6.0))
            .h(t.control())
            .px(t.len(8.0))
            .rounded(px(8.0))
            .text_size(t.small())
            .text_color(Palette::text2())
            .when(open, |d| d.bg(Palette::raised()))
            .cursor_pointer()
            .hover(|s| s.bg(Palette::hover()))
            .child(lead)
            .child(label)
    }

    fn model_trigger(&self, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        let (lead, label) = match &self.session.pick {
            Pick::Auto => (Icon::Auto.view(t.icon(), Palette::text2()).into_any_element(), "Auto".to_owned()),
            Pick::Provider(p) => (icon::provider(p, t.icon(), Palette::text2()).into_any_element(), provider_name(p)),
            Pick::Model { provider, model } => (icon::provider(provider, t.icon(), Palette::text2()).into_any_element(), model.clone()),
        };
        let open = matches!(self.menu, Some(Menu::Model | Menu::Models(_)));
        let mut el = Self::trigger("model", lead, label, open, t)
            .tooltip(crate::tooltip::text("Model"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu = if matches!(this.menu, Some(Menu::Model | Menu::Models(_))) { None } else { Some(Menu::Model) };
                cx.notify();
            }));
        if open {
            el = el.child(self.popover(self.model_menu(t, cx), t, cx));
        }
        el
    }

    fn model_menu(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let pick = self.session.pick.clone();
        let mut m = menu(t).child(
            MenuRow::new("pick-auto", "Auto")
                .lead(Icon::Auto.view(t.icon(), Palette::text2()))
                .hint("Best model for each turn")
                .checked(pick == Pick::Auto)
                .render(t)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.session.pick = Pick::Auto;
                    this.menu = None;
                    cx.notify();
                })),
        );
        m = m.child(divider());
        for (i, p) in self.providers.iter().enumerate() {
            let id = p.id.clone();
            let chosen = matches!(&pick, Pick::Provider(x) if *x == id) || matches!(&pick, Pick::Model { provider, .. } if *provider == id);
            let showing = matches!(&self.menu, Some(Menu::Models(x)) if *x == id);
            let mut row = MenuRow::new(("pick-provider", i), p.name.clone())
                .lead(icon::provider(&p.id, t.icon(), Palette::text2()))
                .checked(chosen)
                .submenu(true);
            if !p.ready {
                row = row.hint(p.detail.clone());
            }
            let mut el = row.render(t).on_click(cx.listener(move |this, _, _, cx| {
                this.menu = Some(Menu::Models(id.clone()));
                cx.notify();
            }));
            if showing {
                el = el.child(self.submenu(self.models_menu(&p.id, t, cx), t));
            }
            m = m.child(el);
        }
        m
    }

    fn models_menu(&self, provider: &str, t: Type, cx: &mut Context<Self>) -> Div {
        let pick = self.session.pick.clone();
        let p = provider.to_owned();
        let mut m = menu(t).child(menu_label(provider_name(provider), t)).child(
            MenuRow::new("any-model", "Any model")
                .hint("jev-code picks")
                .checked(pick == Pick::Provider(p.clone()))
                .render(t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.session.pick = Pick::Provider(p.clone());
                    this.menu = None;
                    cx.notify();
                })),
        );
        for (i, (_, model)) in self.models.iter().filter(|(id, _)| id == provider).enumerate() {
            let chosen = matches!(&pick, Pick::Model { model: m, .. } if m == model);
            let (provider, model) = (provider.to_owned(), model.clone());
            m = m.child(
                MenuRow::new(("model", i), model.clone()).checked(chosen).render(t).on_click(cx.listener(move |this, _, _, cx| {
                    this.session.pick = Pick::Model { provider: provider.clone(), model: model.clone() };
                    this.menu = None;
                    cx.notify();
                })),
            );
        }
        m
    }

    fn effort_trigger(&self, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        let label = if self.session.orchestrate {
            format!("{} · helpers", effort_label(self.session.effort))
        } else {
            effort_label(self.session.effort).to_owned()
        };
        let open = self.menu == Some(Menu::Effort);
        let mut el = Self::trigger("effort", Icon::Effort.view(t.icon(), Palette::text2()).into_any_element(), label, open, t)
            .tooltip(crate::tooltip::text("Effort and helpers"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu = if this.menu == Some(Menu::Effort) { None } else { Some(Menu::Effort) };
                cx.notify();
            }));
        if open {
            let mut m = menu(t).child(menu_label("Effort", t));
            for e in [Effort::Default, Effort::Low, Effort::Medium, Effort::High] {
                m = m.child(
                    MenuRow::new(("effort", e as usize), effort_label(e))
                        .hint(match e {
                            Effort::Default => "Each model's own",
                            Effort::Low => "Quick edits",
                            Effort::Medium => "Most work",
                            Effort::High => "Hard bugs, reviews",
                        })
                        .checked(self.session.effort == e)
                        .render(t)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.session.effort = e;
                            this.menu = None;
                            cx.notify();
                        })),
                );
            }
            m = m.child(divider()).child(
                MenuRow::new("orchestrate", "Use helpers")
                    .lead(Icon::Orchestrate.view(t.icon(), Palette::text2()))
                    .hint("Split big work across models")
                    .checked(self.session.orchestrate)
                    .render(t)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.orchestrate = !this.session.orchestrate;
                        cx.notify();
                    })),
            );
            el = el.child(self.popover(m, t, cx));
        }
        el
    }

    /// A menu that opens upward from its trigger and closes on a click elsewhere.
    fn popover(&self, content: Div, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        deferred(
            anchored().anchor(Anchor::BottomLeft).snap_to_window_with_margin(px(8.0)).child(
                div()
                    .mb(t.len(36.0))
                    .occlude()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        cx.notify();
                    }))
                    .child(content),
            ),
        )
        .with_priority(1)
    }

    /// A submenu beside its row.
    fn submenu(&self, content: Div, t: Type) -> impl IntoElement {
        deferred(anchored().anchor(Anchor::TopLeft).snap_to_window_with_margin(px(8.0)).child(div().ml(t.len(210.0)).occlude().child(content))).with_priority(2)
    }

    fn approval_bar(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let Some(a) = &self.session.approval else { return div() };
        let mut col = div().flex().flex_col().gap(t.len(10.0));
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap(t.len(8.0))
                .text_color(Palette::needs())
                .font_weight(FontWeight::MEDIUM)
                .child(Icon::NeedsYou.view(t.icon(), Palette::needs()))
                .child(format!("Allow {}?", a.tool)),
        );
        col = col.child(
            div()
                .px(t.len(12.0))
                .py(t.len(8.0))
                .rounded(px(8.0))
                .bg(Palette::well())
                .border_1()
                .border_color(Palette::line())
                .font_family(face::MONO)
                .text_size(t.mono())
                .child(a.summary.clone()),
        );
        if self.refusing {
            return col
                .child(div().text_size(t.small()).text_color(Palette::text2()).child("Tell it why, so it can try another way. Enter sends."))
                .child(div().px(t.len(10.0)).py(t.len(6.0)).rounded(px(8.0)).border_1().border_color(Palette::line_strong()).child(self.reason.clone()))
                .child(
                    div()
                        .flex()
                        .gap(t.len(6.0))
                        .child(div().flex_1())
                        .child(Button::new("cancel-no", "Back").kind(Kind::Quiet).render(t).on_click(cx.listener(|this, _, _, cx| {
                            this.refusing = false;
                            cx.notify();
                        })))
                        .child(Button::new("send-no", "Don't allow").kind(Kind::Danger).render(t).on_click(cx.listener(|this, _, w, cx| this.refuse(w, cx)))),
                );
        }
        let mut buttons = div().flex().items_center().gap(t.len(6.0));
        buttons = buttons.child(Button::new("allow-once", "Allow once").kind(Kind::Primary).render(t).on_click(cx.listener(|this, _, _, cx| this.approve(ApprovalAnswer::Once, cx))));
        if let Some(always) = &a.always {
            buttons = buttons.child(
                Button::new("allow-always", format!("Always allow {always}"))
                    .render(t)
                    .on_click(cx.listener(|this, _, _, cx| this.approve(ApprovalAnswer::Always, cx))),
            );
        }
        buttons = buttons.child(div().flex_1());
        buttons = buttons.child(Button::new("deny", "No").kind(Kind::Danger).render(t).on_click(cx.listener(|this, _, w, cx| {
            if turnout_core::domain::asks::click_counts(this.session.approval.as_ref().map_or(0, |a| a.shown_ms), turnout_core::infrastructure::engine::now_ms()) {
                this.refusing = true;
                let focus = this.reason.read(cx).focus_handle(cx);
                w.focus(&focus, cx);
                cx.notify();
            }
        })));
        if let Some(why) = &a.no_always {
            col = col.child(div().text_size(t.small()).text_color(Palette::muted()).child(why.clone()));
        }
        col.child(buttons)
    }

    fn question_card(&self, t: Type, cx: &mut Context<Self>) -> Div {
        let (Some(qs), Some(picks)) = (&self.session.questions, &self.picks) else { return div() };
        let mut card = div()
            .flex()
            .flex_col()
            .gap(t.len(14.0))
            .p(t.len(16.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(Palette::needs())
            .bg(Palette::surface())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.len(8.0))
                    .text_color(Palette::needs())
                    .font_weight(FontWeight::MEDIUM)
                    .child(Icon::Ask.view(t.icon(), Palette::needs()))
                    .child(if qs.questions.len() == 1 { "It has a question for you".to_owned() } else { format!("It has {} questions for you", qs.questions.len()) }),
            );
        for (qi, q) in qs.questions.iter().enumerate() {
            let mut block = div().flex().flex_col().gap(t.len(6.0));
            if !q.header.is_empty() {
                block = block.child(div().text_size(t.small()).text_color(Palette::muted()).child(q.header.clone()));
            }
            block = block.child(div().font_weight(FontWeight::MEDIUM).child(q.text.clone()));
            if q.multi {
                block = block.child(div().text_size(t.small()).text_color(Palette::muted()).child("Pick any that apply"));
            }
            let chosen = picks.labels.get(qi).cloned().unwrap_or_default();
            for (ci, c) in q.choices.iter().enumerate() {
                let on = chosen.contains(&c.label);
                let label = c.label.clone();
                block = block.child(
                    div()
                        .id(("choice", qi * 100 + ci))
                        .flex()
                        .items_start()
                        .gap(t.len(10.0))
                        .px(t.len(10.0))
                        .py(t.len(8.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(if on { Palette::text2() } else { Palette::line() })
                        .when(on, |d| d.bg(Palette::raised()))
                        .cursor_pointer()
                        .hover(|s| s.bg(Palette::hover()))
                        .child(div().flex_none().pt(px(2.0)).child(if on { Icon::Done.view(t.icon(), Palette::text()) } else { Icon::More.view(t.icon(), Palette::faint()) }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(c.label.clone())
                                .when(!c.description.is_empty(), |d| d.child(div().text_size(t.small()).text_color(Palette::text2()).child(c.description.clone()))),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let (Some(qs), Some(picks)) = (&this.session.questions, &mut this.picks) {
                                picks.pick(qs, qi, &label);
                            }
                            cx.notify();
                        })),
                );
            }
            card = card.child(block);
        }
        card.child(
            div()
                .flex()
                .items_center()
                .gap(t.len(6.0))
                .child(div().flex_1().text_size(t.small()).text_color(Palette::muted()).child("Skip lets it carry on without an answer."))
                .child(Button::new("skip-questions", "Skip").kind(Kind::Quiet).render(t).on_click(cx.listener(|this, _, _, cx| this.answer(true, cx))))
                .child(
                    Button::new("answer", "Answer")
                        .kind(Kind::Primary)
                        .disabled(!picks.complete())
                        .render(t)
                        .on_click(cx.listener(|this, _, _, cx| this.answer(false, cx))),
                ),
        )
    }
}

