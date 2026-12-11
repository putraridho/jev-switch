//! A question an MCP server asks you, in the composer's place: its form (text, choices,
//! switches, numbers), a link to open, or a question this app can't show and only declines.
//! The card keeps what you typed, checks it against its fields before it goes, and shows the
//! service's refusal in place so you can fix the form and send it again.
//!
//! Keys: ↵ declines (the default button) and Esc cancels, once the card has been up a quarter
//! second; a message typed ahead can't answer it. Typing in a field is the field's own.

use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, AnyElement, App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, SharedString, StyledText, Task, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, Look};
use waffle::field::{FieldEvent, TextField};
use waffle::menu::{menu, menu_row, select_field};
use waffle::switch::switch;
use waffle::{face, Mode, Waffle};

use super::approval::{actions_row, armed, fit, focus_ring, sans, text_run, waiting_label, Cancel, Decline, QUESTION_CONTEXT, QUESTION_NOTE};
use crate::domain::question::{Field, Form, Kind, Question, Reply, REJECTED};

/// What the card tells the screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QuestionEvent {
    /// You answered; the screen sends it and tells the card how it went.
    Reply(Reply),
    /// You pressed "Open link": the screen opens it.
    OpenLink(String),
}

/// One field's input while the form is open.
enum Input {
    /// A text box (text, whole number, number).
    Typed(Entity<TextField>),
    /// A choice or a switch: its value as text.
    Picked(String),
}

/// The question card.
pub struct QuestionView {
    question: Question,
    inputs: Vec<Input>,
    error: Option<SharedString>,
    /// The choice field whose menu is open.
    open: Option<usize>,
    sending: bool,
    shown: Instant,
    compact: bool,
    mode: Option<Mode>,
    focus: FocusHandle,
    _tick: Task<()>,
}

impl EventEmitter<QuestionEvent> for QuestionView {}

impl Focusable for QuestionView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl QuestionView {
    /// The card for `question`, with each field at the server's default.
    pub fn new(question: Question, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let inputs = question
            .fields()
            .iter()
            .map(|field| match field.kind {
                Kind::Text | Kind::Integer | Kind::Number => {
                    let input = cx.new(|cx| TextField::new("", mode, cx));
                    let initial = field.initial();
                    input.update(cx, |input, cx| input.set_text(&initial, window, cx));
                    cx.subscribe_in(&input, window, Self::on_field).detach();
                    Input::Typed(input)
                }
                Kind::Choice(_) | Kind::Boolean => Input::Picked(field.initial()),
            })
            .collect();
        // The waiting time counts up; a second at a time is enough.
        let tick = cx.spawn(async move |this, cx| loop {
            waffle::presence::until_shown(cx).await;
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        });
        Self { question, inputs, error: None, open: None, sending: false, shown: Instant::now(), compact: false, mode, focus: cx.focus_handle(), _tick: tick }
    }

    /// The question this card asks.
    pub fn question(&self) -> &Question {
        &self.question
    }

    /// Whether the card is laid out for a compact window (stacked, full-width buttons).
    pub fn set_compact(&mut self, compact: bool, cx: &mut Context<Self>) {
        if self.compact != compact {
            self.compact = compact;
            cx.notify();
        }
    }

    /// The service did not take the answer: the form stays, with the reason.
    pub fn refuse(&mut self, cx: &mut Context<Self>) {
        self.sending = false;
        self.error = Some(REJECTED.into());
        cx.notify();
    }

    /// The link the question offers can't be opened: the card says why.
    pub fn link_refused(&mut self, why: String, cx: &mut Context<Self>) {
        self.error = Some(why.into());
        cx.notify();
    }

    /// Each field's value as it stands.
    fn values(&self, cx: &App) -> Vec<String> {
        self.inputs
            .iter()
            .map(|input| match input {
                Input::Typed(field) => field.read(cx).text().to_owned(),
                Input::Picked(value) => value.clone(),
            })
            .collect()
    }

    fn on_field(&mut self, _: &Entity<TextField>, event: &FieldEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed => {
                if self.error.take().is_some() {
                    cx.notify();
                }
            }
            FieldEvent::Submit => self.send(cx),
            FieldEvent::Escape => self.answer(Reply::Cancel, cx),
        }
    }

    /// Sends the form when it fits; else says which field does not.
    fn send(&mut self, cx: &mut Context<Self>) {
        if self.sending || !self.question.answerable() {
            return;
        }
        let values = self.values(cx);
        if let Some(complaint) = self.question.first_complaint(&values) {
            self.error = Some(complaint.into());
            cx.notify();
            return;
        }
        self.answer(Reply::Send(self.question.answer(&values)), cx);
    }

    fn answer(&mut self, reply: Reply, cx: &mut Context<Self>) {
        if self.sending {
            return;
        }
        self.sending = true;
        self.error = None;
        cx.emit(QuestionEvent::Reply(reply));
        cx.notify();
    }

    fn pick(&mut self, index: usize, value: String, cx: &mut Context<Self>) {
        if let Some(Input::Picked(held)) = self.inputs.get_mut(index) {
            *held = value;
            self.error = None;
            cx.notify();
        }
    }

    /// One field: its label, its help, then its control.
    fn field(&self, index: usize, field: &Field, window: &mut Window, t: &Waffle, cx: &mut Context<Self>) -> gpui::Div {
        let label = div().text_size(px(12.0)).text_color(t.muted).child(field.caption());
        let help = (!field.description.is_empty()).then(|| div().text_size(px(12.0)).text_color(t.faint).child(SharedString::from(field.description.to_string())));
        let control = match (&field.kind, self.inputs.get(index)) {
            (Kind::Choice(choices), Some(Input::Picked(value))) => {
                let open = self.open == Some(index);
                let rows: Vec<AnyElement> = choices
                    .iter()
                    .enumerate()
                    .map(|(i, choice)| {
                        let pick = choice.to_string();
                        menu_row(SharedString::from(format!("question-choice-{index}-{i}")), choice, **choice == *value, t)
                            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                                view.pick(index, pick.clone(), cx);
                                view.open = None;
                            }))
                            .into_any_element()
                    })
                    .collect();
                let field = select_field(SharedString::from(format!("question-select-{index}")), value, 0.0, t)
                    .w_full()
                    .h(px(36.0))
                    .px(px(10.0))
                    .border_color(t.rule)
                    .text_size(px(14.0))
                    .bg(t.paper)
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        view.open = if view.open == Some(index) { None } else { Some(index) };
                        cx.notify();
                    }));
                div().relative().child(field).children(open.then(|| menu(rows, 160.0, t)))
            }
            (Kind::Boolean, Some(Input::Picked(value))) => {
                let on = value == "true";
                div().flex().items_center().child(
                    switch(SharedString::from(format!("question-switch-{index}")), on, t)
                        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| view.pick(index, if on { "false" } else { "true" }.to_owned(), cx))),
                )
            }
            (_, Some(Input::Typed(input))) => {
                input.update(cx, |input, _| input.set_mode(Some(t.mode)));
                let focused = input.focus_handle(cx).is_focused(window);
                div()
                    .flex()
                    .items_center()
                    .h(px(36.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .border_w(1.0)
                    .border_color(if focused { t.ink } else { t.rule })
                    .text_size(px(14.0))
                    .child(input.clone())
            }
            _ => div(),
        };
        div().flex().flex_col().gap(px(4.0)).flex_1().min_w_0().child(label).child(control).children(help)
    }
}

impl Render for QuestionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let compact = self.compact;
        let shown = self.shown;
        let waiting = waiting_label(shown.elapsed().as_secs());
        let server = self.question.server.to_string();
        let (asks, tail) = (" asks ", "(MCP server)");
        let head_runs = vec![
            text_run(server.len(), sans(FontWeight::BOLD), t.ink),
            text_run(asks.len(), sans(FontWeight::NORMAL), t.ink),
            text_run(tail.len(), sans(FontWeight::NORMAL), t.muted),
        ];
        let head = div()
            .flex()
            .items_baseline()
            .justify_between()
            .gap(px(8.0))
            .child(div().text_size(px(15.0)).child(StyledText::new(format!("{server}{asks}{tail}")).with_runs(head_runs)))
            .child(div().text_size(px(12.0)).text_color(t.stale).whitespace_nowrap().child(SharedString::from(waiting)));
        let message = div().text_size(px(14.0)).child(SharedString::from(self.question.message.to_string()));
        let fields: Vec<Field> = self.question.fields().to_vec();
        let grid = (!fields.is_empty()).then(|| {
            let rows: Vec<_> = fields.iter().enumerate().map(|(i, field)| self.field(i, field, window, &t, cx)).collect();
            div().flex().flex_wrap().gap(px(10.0)).when(compact, |grid| grid.flex_col()).children(rows)
        });
        let detail = match &self.question.form {
            Form::Link(url) => {
                let link = url.to_string();
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().font_family(face::MONO).text_size(px(13.0)).text_color(t.muted).child(SharedString::from(link.clone())))
                        .child(
                            button("question-open", "Open link", None, Look::Default, &t)
                                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(QuestionEvent::OpenLink(link.clone())))),
                        ),
                )
            }
            Form::Unsupported(why) => Some(div().text_size(px(13.0)).text_color(t.muted).child(SharedString::from(format!("This question can't be shown here: {why}. You can decline it.")))),
            Form::Fields(_) => None,
        };
        let error = self.error.clone().map(|text| div().text_size(px(12.0)).text_color(t.alert).child(text));
        let answerable = self.question.answerable();
        let send = answerable.then(|| {
            fit(button("question-send", self.question.send_label(), None, Look::Primary, &t), compact)
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.send(cx)))
        });
        let decline = fit(button("question-decline", "Decline", None, Look::Default, &t), compact)
            .border_color(t.faint)
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.answer(Reply::Decline, cx)));
        let cancel = fit(button("question-cancel", "Cancel", None, Look::Default, &t), compact)
            .children(command::hint(cx, command::catalog::id::CHAT_CANCEL).map(|key| waffle::text::key_hint(&key, waffle::Caps::on(&t))))
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.answer(Reply::Cancel, cx)));
        let actions = actions_row(compact)
            .children(send)
            .child(focus_ring(decline, t.paper, t.ink, compact))
            .when(!compact, |row| row.child(div().flex_1()))
            .child(cancel);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(12.0))
            .p(px(if compact { 14.0 } else { 16.0 }))
            .rounded(px(8.0))
            .border_w(1.0)
            .border_color(t.faint)
            .bg(t.paper)
            .text_color(t.ink)
            .track_focus(&self.focus)
            .key_context(QUESTION_CONTEXT)
            .on_action(cx.listener(move |view, _: &Decline, _, cx| {
                if armed(shown, Instant::now()) {
                    view.answer(Reply::Decline, cx);
                }
            }))
            .on_action(cx.listener(move |view, _: &Cancel, _, cx| {
                if armed(shown, Instant::now()) {
                    view.answer(Reply::Cancel, cx);
                }
            }))
            .child(head)
            .child(message)
            .children(detail)
            .children(grid)
            .children(error)
            .child(actions)
            .child(div().text_size(px(12.0)).text_color(t.muted).child(QUESTION_NOTE))
    }
}
