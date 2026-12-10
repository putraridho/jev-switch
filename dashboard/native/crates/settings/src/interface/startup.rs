//! Startup & tray: start at login, and what closing the window does.

use gpui::{div, prelude::*, px, AnyElement, Context, Div};
use jev_usage_core::ipc::SettingsPatch;
use waffle::switch::switch;
use waffle::theme::face;
use waffle::Waffle;

use super::parts::{glyph, panel, status, Head, Row};
use super::screen::SettingsScreen;
use crate::domain::layout::Layout;
use crate::domain::page::Page;
use crate::domain::status::Health;

/// The tray drawn small: a menu bar with Flashboard's mark, its menu under it, and what the
/// tray does; says whether this system has one.
fn tray_art(tray: bool, l: &Layout, t: &Waffle) -> Div {
    let compact = l.compact();
    let bar = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .h(px(22.0))
        .px(px(8.0))
        .rounded(px(5.0))
        .bg(t.chip)
        .children((0..3).map(|_| div().size(px(8.0)).rounded(px(2.0)).bg(t.faint.opacity(0.6))))
        .child(div().p(px(2.0)).rounded(px(4.0)).border(px(1.5)).border_color(if tray { t.ink } else { t.faint }).child(glyph(Page::Providers.glyph(), 12.0, t.ink, t)))
        .child(div().text_size(px(10.0)).font_family(face::MONO).text_color(t.muted).child("9:41"));
    let menu = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .self_end()
        .w(px(120.0))
        .py(px(6.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .bg(t.paper)
        .border_1()
        .border_color(t.rule)
        .text_size(px(11.0))
        .line_height(px(15.0))
        .child("Open Flashboard")
        .child(div().text_color(t.muted).child("Claude 62% · Codex 31%"))
        .child(div().pt(px(4.0)).border_t_1().border_color(t.rule).child("Quit"));
    let picture = div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(8.0))
        .p(px(10.0))
        .rounded(px(8.0))
        .bg(t.desk)
        .border_1()
        .border_color(t.rule)
        .when(compact, |p| p.w_full())
        .when(!compact, |p| p.w(px(220.0)))
        .when(!tray, |p| p.opacity(0.5))
        .child(bar)
        .child(menu);
    let words = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(8.0))
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(t.muted)
        .child("In the tray, Flashboard keeps checking your providers and can still notify you. Its menu shows the numbers at a glance, opens the window, and quits.")
        .child(if tray {
            status(Health::Ok, "A tray is available on this system.", t)
        } else {
            status(Health::Off, "No tray here, so the window stays a normal window.", t)
        });
    div()
        .flex()
        .gap(px(16.0))
        .pt(px(14.0))
        .pb(px(16.0))
        .border_b_1()
        .border_color(t.rule)
        .when(compact, |a| a.flex_col())
        .when(!compact, |a| a.items_center())
        .child(picture)
        .child(words)
}

impl SettingsScreen {
    pub(super) fn startup_page(&mut self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let settings = self.current();
        let tray = self.system.tray().unwrap_or(true);
        let autostart = settings.autostart;
        let close_to_tray = settings.close_to_tray && tray;
        let login = switch("autostart", autostart, t).on_click(self.saver(move |_| SettingsPatch { autostart: Some(!autostart), ..SettingsPatch::default() }, cx));
        let keep = switch("close-to-tray", close_to_tray, t).when(tray, |s| s.on_click(self.saver(move |_| SettingsPatch { close_to_tray: Some(!close_to_tray), ..SettingsPatch::default() }, cx)));
        vec![
            panel(
                Head::titled("When you log in"),
                div().child(Row::new("Start at login").help("Opens quietly and waits in the tray.").control(login).last(true).render(l, t)),
                l,
                t,
            )
            .into_any_element(),
            panel(
                Head::titled("When you close the window").purpose("The tray keeps Flashboard close without a window in the way."),
                div().flex().flex_col().child(tray_art(tray, l, t)).child(
                    Row::new("Keep running in the tray when the window closes")
                        .help(if tray { "Closing the window hides it; quit from the tray menu." } else { "No tray is available here." })
                        .control(keep)
                        .dim(!tray)
                        .last(true)
                        .render(l, t),
                ),
                l,
                t,
            )
            .into_any_element(),
            self.reset(Page::Startup, l, t, cx),
        ]
    }
}
