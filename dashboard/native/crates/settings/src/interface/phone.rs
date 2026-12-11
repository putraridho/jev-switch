//! Phone: the switch and the network, pairing a phone by QR code or typed code, and the
//! phones paired.

use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, Context, Div};
use waffle::button::{button, small_button, Look};
use waffle::px;
use waffle::zoom::Borders;
use waffle::theme::face;
use waffle::Waffle;

use super::parts::{panel, status, Head, Row};
use super::screen::SettingsScreen;
use crate::domain::layout::Layout;
use crate::domain::page::Page;
use crate::domain::phone::{PairingCard, PhoneStatus, Qr};
use crate::domain::search::Entry;

/// How often the page looks again while it is open: the countdown, and phones pairing.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// The QR code's side.
const QR_SIDE: f32 = 184.0;
/// The QR code's light paper, the same in both themes so every camera reads it.
const QR_PAPER: u32 = 0xfaf8f4;
/// Its dark modules.
const QR_INK: u32 = 0x26262a;

/// The QR code, drawn as runs of dark modules row by row, with its quiet zone.
fn qr_code(qr: &Qr, t: &Waffle) -> Div {
    let cell = QR_SIDE / qr.width.max(1) as f32;
    let rows = (0..qr.width).map(|y| {
        let mut row = div().flex().h(px(cell));
        let mut x = 0;
        while x < qr.width {
            let dark = qr.at(x, y);
            let start = x;
            while x < qr.width && qr.at(x, y) == dark {
                x += 1;
            }
            let run = div().h_full().w(px(cell * (x - start) as f32));
            row = row.child(if dark { run.bg(gpui::rgb(QR_INK)) } else { run });
        }
        row
    });
    div().flex_none().self_start().p(px(12.0)).rounded(px(10.0)).border_w(1.0).border_color(t.rule).bg(gpui::rgb(QR_PAPER)).child(div().flex().flex_col().size(px(QR_SIDE)).children(rows))
}

impl SettingsScreen {
    /// Looks at the phone server every second while Phone is open; stops when another page opens.
    fn follow_phones(&mut self, cx: &mut Context<Self>) {
        if self.phone_watch.is_some() {
            return;
        }
        self.phone_watch = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(LOOK_EVERY).await;
            let open = this
                .update(cx, |screen, cx| {
                    let open = screen.page == Page::Phone;
                    if open {
                        let generation = screen.phones.generation();
                        if generation != screen.phone_seen || screen.phones.status().pairing.is_some() {
                            screen.phone_seen = generation;
                            cx.notify();
                        }
                    } else {
                        screen.phone_watch = None;
                    }
                    open
                })
                .unwrap_or(false);
            if !open {
                return;
            }
        }));
    }

    fn pairing_panel(&self, card: &PairingCard, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let phones = self.phones.clone();
        let again = phones.clone();
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(10.0))
            .text_size(px(13.5))
            .line_height(px(20.0))
            .child("Or open this on the phone:")
            .child(div().self_start().font_family(face::MONO).text_size(px(13.0)).bg(t.chip).rounded(px(6.0)).px(px(10.0)).py(px(6.0)).child(card.link.clone()))
            .child(div().flex().flex_wrap().text_color(t.muted).child("and type ").child(div().font_family(face::MONO).text_color(t.ink).child(card.code.clone())))
            .child(div().text_size(px(12.5)).text_color(t.faint).child(card.note()))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(small_button("phone-new-code", "New code", Look::Outline, t).on_click(cx.listener(move |_, _, _, cx| {
                        again.pair();
                        cx.notify();
                    })))
                    .child(small_button("phone-done", "Done", Look::Outline, t).on_click(cx.listener(move |_, _, _, cx| {
                        phones.done();
                        cx.notify();
                    }))),
            );
        let body = div().flex().gap(px(24.0)).pt(px(10.0)).pb(px(18.0)).when(l.compact(), |b| b.flex_col()).when(!l.compact(), |b| b.items_center()).children(card.qr.as_ref().map(|qr| qr_code(qr, t))).child(words);
        panel(Head::titled("Pair a phone").purpose("Scan with the phone's camera. The code works once, for 5 minutes."), body, l, t)
    }

    fn phones_panel(&self, status: &PhoneStatus, can_pair: bool, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let mut body = div().flex().flex_col();
        if status.phones.is_empty() {
            body = body.child(Row::new("No phone is paired yet.").help("Pair one, and it can answer until you remove it.").render(l, t));
        }
        for phone in &status.phones {
            let (phones, id) = (self.phones.clone(), phone.id);
            let remove = small_button(gpui::SharedString::from(format!("phone-remove-{id}")), "Remove", Look::Outline, t).on_click(cx.listener(move |_, _, _, cx| {
                phones.remove(id);
                cx.notify();
            }));
            body = body.child(Row::new(phone.name.clone()).help(phone.line(status.now_ms)).control(remove).render(l, t));
        }
        let phones = self.phones.clone();
        let pair = button("phone-pair", "Pair a phone", None, Look::Primary, t)
            .when(!can_pair, |b| b.opacity(0.5))
            .when(can_pair, |b| {
                b.on_click(cx.listener(move |_, _, _, cx| {
                    phones.pair();
                    cx.notify();
                }))
            });
        body = body.child(div().flex().pt(px(14.0)).pb(px(16.0)).child(pair));
        panel(Head::titled("Paired phones").purpose("Each one can answer until you remove it."), body, l, t)
    }

    /// The Phone page.
    pub(super) fn phone_page(&mut self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.follow_phones(cx);
        let on = self.current().phone_answers;
        let now = self.phones.status();
        let (health, line) = now.reach.line();
        let switches = div()
            .flex()
            .flex_col()
            .child(self.entry_row(Entry::PhoneAnswers, "", l, t, cx).render(l, t))
            .child(self.entry_row(Entry::PhoneNetwork, "", l, t, cx).last(true).render(l, t))
            .child(div().pt(px(12.0)).pb(px(16.0)).text_size(px(13.0)).child(status(health, line, t)));
        let mut pages = vec![panel(Head::titled("Answer from your phone").purpose("Off until you turn it on. Flashboard must be running; nothing goes through a server."), switches, l, t).into_any_element()];
        let listening = on && now.reach.listening();
        if let Some(card) = now.pairing.as_ref().filter(|_| listening) {
            pages.push(self.pairing_panel(card, l, t, cx).into_any_element());
        }
        pages.push(self.phones_panel(&now, listening, l, t, cx).into_any_element());
        pages
    }
}
