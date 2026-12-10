//! Appearance: the theme tiles, the zoom and the clock.

use std::rc::Rc;

use gpui::{div, prelude::*, px, relative, AnyElement, Context, Div, FontWeight, Hsla, SharedString};
use jev_usage_core::ipc::{SettingsPatch, Theme};
use waffle::seg::{seg, Choose, SegLook};
use waffle::theme::face;
use waffle::{Mode, Waffle};

use super::parts::{panel, Head, Row};
use super::screen::SettingsScreen;
use crate::domain::appearance::{chosen, clock_example, theme_purpose, CLOCKS, THEMES, ZOOMS, ZOOM_LABELS};
use crate::domain::layout::Layout;
use crate::domain::page::Page;
use crate::domain::reset::{clock_name, theme_name};

/// The mode a theme forces; System follows the window.
pub fn forced(theme: Theme) -> Option<Mode> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(Mode::Light),
        Theme::Dark => Some(Mode::Dark),
    }
}

/// A small Usage page in `p`'s colours: a header bar, 36 dots and "62%".
fn sample(p: &Waffle, width: f32, compact: bool) -> Div {
    let (pad_y, pad_x, gap) = if compact { (7.0, 8.0, 2.0) } else { (9.0, 12.0, 3.0) };
    let dot = ((width - pad_x * 2.0 - gap * 11.0) / 12.0).max(2.0);
    let bar = |w: f32, color: Hsla| div().h(px(4.0)).w(px(w)).rounded(px(2.0)).bg(color);
    let mut dots = div().flex().flex_wrap().gap(px(gap)).w(px(dot * 12.0 + gap * 11.0));
    for i in 0..36 {
        let on = i >= 12 || i % 12 < 7;
        let d = div().size(px(dot)).rounded(px(dot / 2.0));
        dots = dots.child(if on { d.bg(if i < 12 && i % 12 >= 5 { p.alert } else { p.ink }) } else { d.border_1().border_color(p.faint) });
    }
    div()
        .flex()
        .flex_col()
        .gap(px(if compact { 5.0 } else { 7.0 }))
        .size_full()
        .py(px(pad_y))
        .px(px(pad_x))
        .bg(p.paper)
        .child(div().flex().items_center().gap(px(4.0)).child(bar(22.0, p.ink)).child(div().flex_1()).children((0..3).map(|i| bar(10.0, if i == 2 { p.ink } else { p.faint }))))
        .child(dots)
        .child(div().font_family(face::SERIF).text_size(px(if compact { 15.0 } else { 20.0 })).line_height(px(if compact { 15.0 } else { 20.0 })).text_color(p.ink).child("62%"))
}

/// One theme tile: the sample (System split down the middle) and a radio under it.
fn tile(theme: Theme, on: bool, width: f32, compact: bool, t: &Waffle) -> Div {
    let (light, dark) = (Waffle::new(Mode::Light), Waffle::new(Mode::Dark));
    let face = match theme {
        Theme::System => div()
            .size_full()
            .relative()
            .child(sample(&light, width, compact))
            .child(div().absolute().top_0().right_0().h_full().w(relative(0.5)).overflow_hidden().child(div().absolute().top_0().right_0().h_full().w(px(width)).child(sample(&dark, width, compact)))),
        Theme::Light => sample(&light, width, compact),
        Theme::Dark => sample(&dark, width, compact),
    };
    let radio = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.0))
        .rounded(px(8.0))
        .border(px(1.5))
        .border_color(if on { t.ink } else { t.faint })
        .when(on, |r| r.child(div().size(px(8.0)).rounded(px(4.0)).bg(t.ink)));
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .min_w_0()
        .child(
            div()
                .h(px(if compact { 70.0 } else { 96.0 }))
                .rounded(px(8.0))
                .overflow_hidden()
                .border_1()
                .border_color(if on { t.ink } else { t.rule })
                .when(on, |b| b.border_2())
                .child(face),
        )
        .child(div().flex().items_center().gap(px(7.0)).text_size(px(13.0)).when(on, |r| r.font_weight(FontWeight::SEMIBOLD)).child(radio).child(theme_name(theme)))
}

impl SettingsScreen {
    fn chooser<T: Copy + 'static>(&self, list: &'static [T], set: fn(T) -> SettingsPatch, cx: &mut Context<Self>) -> Choose {
        let this = cx.entity().downgrade();
        Rc::new(move |index, _, cx| {
            if let Some(value) = list.get(index).copied() {
                this.update(cx, |screen, cx| screen.save(set(value), cx)).ok();
            }
        })
    }

    pub(super) fn appearance_page(&mut self, l: &Layout, t: &Waffle, window: &gpui::Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let settings = self.current();
        let compact = l.compact();
        let gap = if compact { 10.0 } else { 16.0 };
        let width = (l.panel_inner() - gap * 2.0) / 3.0;
        let mut tiles = div().flex().gap(px(gap)).pt(px(14.0)).pb(px(20.0));
        for theme in THEMES {
            let on = settings.theme == theme;
            tiles = tiles.child(
                div()
                    .id(SharedString::from(format!("theme-{}", theme_name(theme))))
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .child(tile(theme, on, width, compact, t))
                    .on_click(self.saver(move |_| SettingsPatch { theme: Some(theme), ..SettingsPatch::default() }, cx)),
            );
        }
        let system_dark = Waffle::for_window(None, window).mode == Mode::Dark;
        let look = SegLook { full: compact, ..SegLook::default() };
        let zoom = seg("zoom", &ZOOM_LABELS, chosen(&ZOOMS, &settings.zoom_pct), SegLook { mono: true, ..look }, self.chooser(&ZOOMS, |z| SettingsPatch { zoom_pct: Some(z), ..SettingsPatch::default() }, cx), t);
        let clocks = CLOCKS.map(clock_name);
        let clock = seg("clock", &clocks, chosen(&CLOCKS, &settings.hour_cycle), look, self.chooser(&CLOCKS, |h| SettingsPatch { hour_cycle: Some(h), ..SettingsPatch::default() }, cx), t);
        let clock_help = div()
            .child("Resets read ")
            .child(div().font_family(face::MONO).text_color(t.ink).child(clock_example(settings.hour_cycle)))
            .child(format!(" with {} here.", clock_name(settings.hour_cycle)))
            .flex()
            .flex_wrap();
        vec![
            panel(Head::titled("Theme").purpose(theme_purpose(system_dark)), tiles, l, t).into_any_element(),
            panel(
                Head::titled("Size and time"),
                div()
                    .flex()
                    .flex_col()
                    .child(Row::new("Zoom").help("Ctrl and + or − also works; Ctrl and 0 resets.").control(zoom).stack(compact).render(l, t))
                    .child(Row::new("Clock").help(clock_help).control(clock).stack(compact).last(true).render(l, t)),
                l,
                t,
            )
            .into_any_element(),
            self.reset(Page::Appearance, l, t, cx),
        ]
    }
}
