//! The side chat's panel: in the rail's place on wide and wide+ (the screen's rail slot), and a
//! sheet below that. Its head, its questions and answers, and its own box. It keeps one side
//! chat per session; the screen tells it which session is open and hands it the main chat's
//! transcript, which each question reads as it stands. The words are `domain::side_chat`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{div, prelude::*, App, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, MouseButton, ScrollHandle, SharedString, Subscription, Task, Window};
use waffle::button::{button, Look};
use waffle::field::area::{Height, TextArea};
use waffle::field::FieldEvent;
use waffle::{face, px, Mode as Theme, Waffle};

use crate::application::side_chat::AskAside;
use crate::domain::side_chat::{self as words, Answer, Exchange, SideChat};
use crate::domain::transcript::{SessionId, Transcript};

/// What the panel asks the screen to do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SideEvent {
    /// Put this in the main box (an answer, quoted).
    AddToMessage(String),
    /// The panel closed (Esc, ×): give the rail back.
    Closed,
}

/// Each session's side chat, kept by the screen so a new window finds them.
pub type SideChats = Rc<RefCell<HashMap<SessionId, SideChat>>>;

/// The side chat's panel.
pub struct SidePanel {
    aside: Rc<dyn AskAside>,
    chats: SideChats,
    session: SessionId,
    /// Tracks a first-turn save rename (`old -> new`) so an in-flight answer lands in the saved session.
    renamed: Option<(SessionId, SessionId)>,
    main: Arc<Transcript>,
    area: Entity<TextArea>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    copied: Option<usize>,
    _copy_clear: Option<Task<()>>,
    theme: Option<Theme>,
    h24: bool,
    /// Who is working on the main turn ("Codex"), for the empty panel's line.
    working: Option<SharedString>,
    _area_events: Subscription,
}

impl EventEmitter<SideEvent> for SidePanel {}

impl Focusable for SidePanel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.area.focus_handle(cx)
    }
}

impl SidePanel {
    /// A panel asking through `aside`, over the main chat `main`.
    pub fn new(aside: Rc<dyn AskAside>, chats: SideChats, main: Arc<Transcript>, theme: Option<Theme>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = cx.new(|cx| {
            let mut area = TextArea::new(words::PLACEHOLDER, theme, cx);
            area.set_height(Height { min: px(21.0), max_rows: 5 }, cx);
            area
        });
        let events = cx.subscribe_in(&area, window, |panel: &mut Self, _, event, window, cx| match event {
            FieldEvent::Submit => panel.ask_typed(window, cx),
            FieldEvent::Escape => panel.close(cx),
            FieldEvent::Changed => cx.notify(),
        });
        let session = main.head().id;
        Self {
            aside,
            chats,
            session,
            renamed: None,
            main,
            area,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            copied: None,
            _copy_clear: None,
            theme,
            h24: false,
            working: None,
            _area_events: events,
        }
    }

    /// Notes that session `from` was saved as `to` so in-flight answers land in `to`.
    pub fn session_renamed(&mut self, from: SessionId, to: SessionId) {
        self.renamed = Some((from, to));
        if self.session == from {
            self.session = to;
        }
    }

    /// The main chat now: its session (each has its own side chat) and transcript.
    pub fn set_main(&mut self, main: Arc<Transcript>, working: Option<SharedString>, h24: bool, cx: &mut Context<Self>) {
        self.session = main.head().id;
        self.main = main;
        self.working = working;
        self.h24 = h24;
        cx.notify();
    }

    /// The light or dark it draws in.
    pub fn set_theme(&mut self, theme: Option<Theme>, cx: &mut Context<Self>) {
        self.theme = theme;
        self.area.update(cx, |area, _| area.set_mode(theme));
        cx.notify();
    }

    /// Reads the open session's side chat (`None`: it has none yet).
    fn read<R>(&self, f: impl FnOnce(Option<&SideChat>) -> R) -> R {
        f(self.chats.borrow().get(&self.session))
    }

    /// Changes the open session's side chat, making it when it has none.
    fn change<R>(&self, f: impl FnOnce(&mut SideChat) -> R) -> R {
        f(self.chats.borrow_mut().entry(self.session).or_default())
    }

    /// Whether the open session's side chat shows.
    pub fn is_open(&self) -> bool {
        self.read(|chat| chat.is_some_and(SideChat::is_open))
    }

    /// The rail's first line while the panel is closed and holds questions ("2 questions").
    pub fn rail_line(&self) -> Option<String> {
        self.read(|chat| chat.and_then(SideChat::rail_line))
    }

    /// Opens the panel with the cursor in its box.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.change(SideChat::open);
        window.focus(&self.area.focus_handle(cx), cx);
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// Closes it without telling the screen (something else took the rail's place).
    pub fn put_away(&mut self, cx: &mut Context<Self>) {
        self.change(SideChat::close);
        cx.notify();
    }

    /// Closes it; its questions stay.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.change(SideChat::close);
        cx.emit(SideEvent::Closed);
        cx.notify();
    }

    /// Forgets the open session's questions.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.change(SideChat::clear);
        cx.notify();
    }

    /// Asks `question` (`/btw …` or the box): opens the panel and sends it.
    pub fn ask(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.aside.now();
        let Ok(index) = self.change(|chat| chat.ask(question, at)) else {
            self.open(window, cx);
            return;
        };
        self.scroll.scroll_to_bottom();
        self.send(index, cx);
        window.focus(&self.area.focus_handle(cx), cx);
    }

    fn ask_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.area.read(cx).text().to_owned();
        if text.trim().is_empty() || self.read(|chat| chat.is_some_and(SideChat::waiting)) {
            return;
        }
        self.area.update(cx, |area, cx| {
            let _ = area.take(window, cx);
        });
        self.ask(&text, window, cx);
    }

    /// Sends the question at `index` to the port; its answer lands in the session it was asked in.
    fn send(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(question) = self.read(|chat| chat.and_then(|chat| chat.exchanges().get(index)).map(|e| e.question.clone())) else { return };
        let session = self.session;
        let snapshot = words::snapshot(&self.main, words::SNAPSHOT_CHARS);
        let folder = self.main.head().folder.to_string();
        let answer = self.aside.ask(folder, snapshot, question);
        let chats = Rc::clone(&self.chats);
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let target = this
                .read_with(cx, |panel, _| match panel.renamed {
                    Some((from, to)) if from == session => to,
                    _ => session,
                })
                .unwrap_or(session);
            // The answer lands even when the panel or its window has gone.
            if let Some(chat) = chats.borrow_mut().get_mut(&target) {
                chat.answered(index, answer);
            }
            let _ = this.update(cx, |panel, cx| {
                if panel.session == target {
                    panel.scroll.scroll_to_bottom();
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn retry(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.change(|chat| chat.retry(index)) {
            self.send(index, cx);
        }
    }

    fn copy_answer(&mut self, index: usize, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some(index);
        self._copy_clear = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
            let _ = this.update(cx, |panel, cx| {
                if panel.copied == Some(index) {
                    panel.copied = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn head(&self, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.read(|chat| chat.map(SideChat::count_label).unwrap_or_default());
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(6.0))
            .px(px(20.0))
            .pt(px(20.0))
            .pb(px(14.0))
            .border_b_1()
            .border_color(t.rule)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().font_family(face::SERIF).text_size(px(26.0)).line_height(px(28.0)).child(words::TITLE))
                    .child(div().text_size(px(12.0)).text_color(t.faint).child(count))
                    .child(div().flex_1())
                    .child(div().text_size(px(11.0)).font_family(face::MONO).text_color(t.faint).child(crate::domain::composer::ESC))
                    .child(
                        div()
                            .id("side-close")
                            .size(px(28.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .text_size(px(18.0))
                            .text_color(t.muted)
                            .hover(|s| s.bg(t.hover).text_color(t.ink))
                            .cursor_pointer()
                            .on_click(cx.listener(|panel, _, _, cx| panel.close(cx)))
                            .child("×"),
                    ),
            )
            .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).child(words::READS))
    }

    fn exchange(&self, index: usize, exchange: &Exchange, t: &Waffle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let you = div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(10.0))
            .pt(px(8.0))
            .pb(px(10.0))
            .rounded(px(8.0))
            .bg(t.chip)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_baseline()
                    .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child("You"))
                    .child(div().text_size(px(11.0)).text_color(t.faint).child(exchange.at.label(self.h24))),
            )
            .child(div().text_size(px(14.0)).line_height(px(21.0)).child(exchange.question.clone()));
        let reply = match &exchange.answer {
            Answer::Waiting => div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(2.0))
                .text_size(px(12.0))
                .text_color(t.muted)
                .child(div().flex().gap(px(3.0)).children([1.0, 1.0, 0.45, 0.25].map(|o| div().size(px(5.0)).rounded(px(3.0)).bg(t.ink).opacity(o))))
                .child(div().font_weight(FontWeight::SEMIBOLD).text_color(t.ink).child(words::ANSWERING))
                .into_any_element(),
            Answer::Answered { provider, model, text, cost } => {
                let (add, copy) = (text.clone(), text.clone());
                let copied = self.copied == Some(index);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .px(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.0))
                            .child(div().font_family(face::SERIF).text_size(px(20.0)).line_height(px(22.0)).child(provider.to_string()))
                            .child(div().text_size(px(10.0)).text_color(t.muted).child(format!("{} · {}", model.to_uppercase(), exchange.at.label(self.h24)))),
                    )
                    .child(div().text_size(px(14.0)).line_height(px(21.0)).child(text.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .mt(px(2.0))
                            .child(link(SharedString::from(format!("side-add-{index}")), words::ADD_TO_MESSAGE, true, t).on_click(cx.listener(move |_, _, _, cx| cx.emit(SideEvent::AddToMessage(words::quote(&add))))))
                            .child(link(SharedString::from(format!("side-copy-{index}")), if copied { "✓ Copied" } else { words::COPY }, copied, t).on_click(cx.listener(move |panel, _, _, cx| panel.copy_answer(index, copy.clone(), cx))))
                            .child(div().flex_1())
                            .when(cost.new > 0, |row| row.child(div().text_size(px(11.0)).text_color(t.faint).whitespace_nowrap().child(cost.label()))),
                    )
                    .into_any_element()
            }
            Answer::Failed(why) => div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .px(px(2.0))
                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(t.alert).child(words::FAILED))
                .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(why.to_string()))
                .child(link(SharedString::from(format!("side-retry-{index}")), words::TRY_AGAIN, true, t).on_click(cx.listener(move |panel, _, _, cx| panel.retry(index, cx))))
                .into_any_element(),
        };
        div().flex().flex_col().gap(px(16.0)).child(you).child(reply).into_any_element()
    }

    fn body(&self, t: &Waffle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let exchanges: Vec<Exchange> = self.read(|chat| chat.map(|chat| chat.exchanges().to_vec()).unwrap_or_default());
        if exchanges.is_empty() {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .justify_end()
                .gap(px(10.0))
                .px(px(20.0))
                .pb(px(20.0))
                .child(div().font_family(face::SERIF).text_size(px(22.0)).line_height(px(26.0)).child(words::EMPTY))
                .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(words::empty_note(self.working.as_deref())))
                .into_any_element();
        }
        div()
            .id("side-exchanges")
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(16.0))
            .px(px(16.0))
            .pt(px(16.0))
            .pb(px(12.0))
            .children(exchanges.iter().enumerate().map(|(index, exchange)| self.exchange(index, exchange, t, cx)))
            .into_any_element()
    }

    fn ask_box(&self, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = !self.area.read(cx).is_blank() && !self.read(|chat| chat.is_some_and(SideChat::waiting));
        let ask = button("side-ask", words::ASK, None, if ready { Look::Primary } else { Look::Default }, t)
            .h(px(28.0))
            .when(!ready, |b| b.border_0().bg(t.selected).text_color(t.faint).cursor_default())
            .when(ready, |b| b.on_click(cx.listener(|panel, _, window, cx| panel.ask_typed(window, cx))));
        let target = self.area.clone();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.0))
            .px(px(16.0))
            .pt(px(12.0))
            .pb(px(16.0))
            .border_t_1()
            .border_color(t.rule)
            .child(
                div()
                    .id("side-ask-frame")
                    .flex()
                    .flex_col()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(t.faint)
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&target.focus_handle(cx), cx))
                    .child(div().px(px(12.0)).pt(px(9.0)).pb(px(2.0)).text_size(px(14.0)).line_height(px(21.0)).child(self.area.clone()))
                    .child(div().flex().items_center().justify_end().p(px(6.0)).child(ask)),
            )
            .child(div().text_size(px(11.0)).line_height(px(16.0)).text_color(t.faint).child(words::LIMITS))
    }
}

/// An underlined text link, ink when `strong`.
fn link(id: SharedString, label: &'static str, strong: bool, t: &Waffle) -> gpui::Stateful<gpui::Div> {
    div().id(id).text_size(px(12.0)).text_color(if strong { t.ink } else { t.muted }).underline().cursor_pointer().whitespace_nowrap().child(label)
}

impl Render for SidePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.theme, window);
        div()
            .id("side-chat")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|panel, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
                    panel.close(cx);
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(t.paper)
            .text_color(t.ink)
            .child(self.head(&t, cx))
            .child(self.body(&t, cx))
            .child(self.ask_box(&t, cx))
    }
}

/// The rail's first line while the side chat is closed and holds questions: Open reopens it.
pub fn rail_line(count: String, on_open: impl Fn(&mut Window, &mut App) + 'static, t: &Waffle) -> impl IntoElement {
    div()
        .id("side-rail-line")
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.0))
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(t.rule)
        .cursor_pointer()
        .on_click(move |_, window, cx| on_open(window, cx))
        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(words::TITLE))
        .child(div().text_size(px(12.0)).text_color(t.muted).child(count))
        .child(div().flex_1())
        .child(div().text_size(px(12.0)).underline().child(words::OPEN))
}
