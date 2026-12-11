//! TEMPORARY (helper 7): draws the overlay frames' mock pages with the real Waffle overlays,
//! to compare with the design. Removed before handing back.
#![allow(missing_docs, clippy::unwrap_used)]

use gpui::{div, prelude::*, px, App, Bounds, Context, Entity, FontWeight, Window, WindowBounds, WindowOptions};
use waffle::button::Look;
use waffle::dialog::{self, dialog, Dialog};
use waffle::menu::{ActionMenu, Entry, Item};
use waffle::text::serif;
use waffle::toast::{toast_card, Toast, Tone};
use waffle::{Mode, Waffle};

#[derive(Clone, Copy, PartialEq)]
enum Frame {
    Confirm,
    Sheet,
    Wide,
    Toasts,
    Live,
}

struct Harness {
    frame: Frame,
    mode: Mode,
    menu: Option<Entity<ActionMenu>>,
    toasts: Option<Entity<waffle::toast::Toasts>>,
}

fn entries() -> Vec<Entry> {
    vec![
        Item::new("Refresh").key("R").into(),
        Item::new("Copy command").key("C").into(),
        Entry::Separator,
        Item::new("Settings").key(",").into(),
        Entry::Separator,
        Item::new("Hide provider").key("H").danger().into(),
    ]
}

fn body() -> gpui::AnyElement {
    div().child("Flashboard will send one small request to Claude each time it checks. It uses a little of your plan.").into_any_element()
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::new(self.mode);
        let root = div().relative().size_full().flex().flex_col().bg(t.paper).text_color(t.ink).font(waffle::root_font());
        let header = || div().flex().flex_none().items_center().h(px(44.0)).px(px(16.0)).text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).border_b_1().border_color(t.rule).child("Flashboard");
        let bar = |w: f32| div().flex_none().w(px(w)).h(px(10.0)).bg(t.rule);
        let dots = || div().id("dots").relative().flex().flex_none().items_center().justify_center().size(px(32.0)).rounded(px(6.0)).bg(t.hover).child("⋯");
        match self.frame {
            Frame::Confirm => {
                let compact = true;
                root.child(header())
                    .child(div().flex().flex_col().gap(px(10.0)).p(px(16.0)).child(serif("Settings", 32.0, 48.0)).child(bar(260.0)).child(bar(200.0)))
                    .child(dialog(
                        Dialog {
                            title: "Turn on the Claude live check?".into(),
                            body: body(),
                            actions: vec![
                                dialog::action("c", "Cancel", Look::Default, compact, &t).into_any_element(),
                                dialog::action("y", "Turn on", Look::Primary, compact, &t).into_any_element(),
                            ],
                        },
                        compact,
                        None,
                        &t,
                    ))
                    .into_any_element()
            }
            Frame::Sheet => root
                .child(header())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .p(px(16.0))
                        .child(div().flex().items_start().gap(px(8.0)).child(serif("Claude", 26.0, 39.0)).child(div().flex_1()).child(dots().mt(px(7.0)).children(self.menu.clone())))
                        .child(bar(260.0)),
                )
                .into_any_element(),
            Frame::Wide => {
                let nav = |label: &'static str| div().px(px(12.0)).text_size(px(13.0)).text_color(t.muted).child(label);
                root.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(12.0))
                        .h(px(48.0))
                        .pl(px(32.0))
                        .pr(px(24.0))
                        .border_b_1()
                        .border_color(t.rule)
                        .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child("Flashboard"))
                        .child(div().flex_1())
                        .child(nav("Usage"))
                        .child(nav("Chat"))
                        .child(div().flex().items_center().h(px(28.0)).px(px(12.0)).rounded(px(14.0)).bg(t.ink).text_color(t.paper).text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child("Settings")),
                )
                .child(
                    div().flex().gap(px(48.0)).p(px(32.0)).child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .w(px(360.0))
                            .child(div().relative().flex().items_center().gap(px(8.0)).child(serif("Claude", 28.0, 42.0)).child(div().flex_1()).child(dots()).children(self.menu.clone()))
                            .child(div().h(px(156.0)))
                            .child(div().mt(px(8.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(t.faint).child("Medium and up: 280 px popover under its trigger, rows 32, flips above when it would leave the window.")),
                    ),
                )
                .child(
                    div().absolute().top(px(48.0)).left(px(456.0)).right_0().bottom_0().child(dialog(
                        Dialog {
                            title: "Turn on the Claude live check?".into(),
                            body: body(),
                            actions: vec![
                                dialog::action("c", "Cancel", Look::Default, false, &t).into_any_element(),
                                dialog::action("y", "Turn on", Look::Primary, false, &t).into_any_element(),
                            ],
                        },
                        false,
                        None,
                        &t,
                    )),
                )
                .into_any_element()
            }
            Frame::Live => root.child("page").children(self.toasts.clone()).into_any_element(),
            Frame::Toasts => {
                let toasts = [
                    Toast::new("Saved").tone(Tone::Info),
                    Toast::new("Signed in to linear · 12 tools").tone(Tone::Ok),
                    Toast::new("Refresh failed. Showing readings from 2:14 PM.").tone(Tone::Fail).action("Retry"),
                    Toast::new("Couldn't save Theme. It's back to System.").tone(Tone::Fail).action("Retry"),
                    Toast::new("Removed Bash(pnpm test:*). Chat will ask again next time.").action("Undo"),
                    Toast::new("Session continued in jev-code; showing its latest turn").tone(Tone::Info),
                    Toast::new("Pasted text didn't fit: 10 attachments is the limit. It was put in the message instead.").tone(Tone::Info),
                ];
                root.p(px(20.0)).gap(px(12.0))
                    .children(toasts.iter().map(|toast| {
                        toast_card(toast, &t)
                            .w(px(420.0))
                            .children(toast.action.clone().map(|a| div().flex_none().font_weight(FontWeight::SEMIBOLD).underline().child(a)))
                            .child(div().opacity(0.6).child("×"))
                    }))
                    .into_any_element()
            }
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let frame = match args.next().as_deref() {
        Some("confirm") => Frame::Confirm,
        Some("sheet") => Frame::Sheet,
        Some("toasts") => Frame::Toasts,
        Some("live") => Frame::Live,
        _ => Frame::Wide,
    };
    let mode = if args.next().as_deref() == Some("dark") { Mode::Dark } else { Mode::Light };
    let size = match frame {
        Frame::Confirm | Frame::Sheet => (360.0, 640.0),
        Frame::Wide => (1024.0, 640.0),
        Frame::Toasts => (460.0, 560.0),
        Frame::Live => (1024.0, 640.0),
    };
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx: &mut App| {
        waffle::fonts::load(cx).unwrap();
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        waffle::menu::bind_keys(cx);
        waffle::motion::init(cx);
        let bounds = Bounds::centered(None, gpui::size(px(size.0), px(size.1)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("flashboard".into()), ..Default::default() },
            move |window, cx| {
                let menu = matches!(frame, Frame::Sheet | Frame::Wide).then(|| ActionMenu::open("Claude", entries(), Some(mode), window, cx));
                let toasts = (frame == Frame::Live).then(|| {
                    let stack = waffle::toast::stack(Some(mode), cx);
                    stack.update(cx, |s, cx| {
                        s.push(Toast::new("Refresh failed. Showing readings from 2:14 PM.").tone(Tone::Fail).action("Retry"), cx);
                        s.push(Toast::new("Removed Bash(pnpm test:*). Chat will ask again next time.").action("Undo"), cx);
                    });
                    stack
                });
                cx.new(|_| Harness { frame, mode, menu, toasts })
            },
        )
        .detach_and_log_err(cx);
    });
}
