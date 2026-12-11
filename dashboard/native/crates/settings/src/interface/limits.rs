//! Limits & alerts: the marks (a dot rail with draggable markers, two number boxes, a live
//! preview) and the notifications.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    canvas, div, prelude::*, AnyElement, Bounds, Context, Div, FocusHandle, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, SharedString, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use jev_usage_core::ipc::{Settings, SettingsPatch, Snapshot};
use waffle::theme::face;
use waffle::Waffle;

use super::parts::{panel, subheading, Head};
use super::screen::SettingsScreen;
use crate::domain::layout::Layout;
use crate::domain::marks::{self, Cell as Spot, Dot, Marks, Refused};
use crate::domain::page::Page;
use crate::domain::search::Entry;

/// How much the rail's column gives up to the preview beside it: the design's two flex items
/// both shrink to fit, and the rail (468 wide at 1024) ends 8 px narrower than it asks.
const RAIL_SQUEEZE: f32 = 8.0;

/// Which mark.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Which {
    /// The warning mark.
    Warn,
    /// The critical mark.
    Critical,
}

/// The marks being edited: typed into a box, or dragged along the rail.
pub struct MarksEdit {
    /// The number boxes' keyboard focus, warning first.
    focus: [FocusHandle; 2],
    /// The markers' keyboard focus, warning first.
    markers: [FocusHandle; 2],
    /// The page just opened: the warning marker takes the keyboard.
    arrive: bool,
    typed: Option<(Which, String)>,
    dragged: Option<(Which, Marks)>,
    rail: Rc<Cell<Option<Bounds<Pixels>>>>,
    watching: bool,
}

impl MarksEdit {
    /// Nothing edited yet.
    pub fn new<T>(cx: &mut Context<T>) -> Self {
        Self {
            focus: [cx.focus_handle(), cx.focus_handle()],
            markers: [cx.focus_handle(), cx.focus_handle()],
            arrive: true,
            typed: None,
            dragged: None,
            rail: Rc::default(),
            watching: false,
        }
    }

    /// Drops what was not saved (the page was left); next time the page opens, the warning
    /// marker takes the keyboard again.
    pub fn leave(&mut self) {
        self.typed = None;
        self.dragged = None;
        self.arrive = true;
    }

    fn handle(&self, which: Which) -> &FocusHandle {
        &self.focus[usize::from(which == Which::Critical)]
    }

    fn marker(&self, which: Which) -> &FocusHandle {
        &self.markers[usize::from(which == Which::Critical)]
    }

    /// The marker shows its focus ring: it, or its number box, has the keyboard.
    fn ringed(&self, which: Which, window: &Window) -> bool {
        self.marker(which).is_focused(window) || self.handle(which).is_focused(window)
    }

    /// The marks on screen, and a typed value that breaks the rule.
    fn shown(&self, saved: Marks) -> (Marks, Option<Refused>) {
        if let Some((_, marks)) = self.dragged {
            return (marks, None);
        }
        match &self.typed {
            Some((which, text)) => {
                let typed = text.parse::<u8>().unwrap_or(0);
                let (warn, critical) = match which {
                    Which::Warn => (typed, saved.critical),
                    Which::Critical => (saved.warn, typed),
                };
                match Marks::checked(warn, critical) {
                    Ok(marks) => (marks, None),
                    Err(refused) => (saved, Some(refused)),
                }
            }
            None => (saved, None),
        }
    }
}

fn marks_of(settings: &Settings) -> Marks {
    Marks::of(settings.warn_bp, settings.critical_bp)
}

fn patch(m: Marks) -> SettingsPatch {
    let (warn_bp, critical_bp) = m.basis_points();
    SettingsPatch { warn_bp: Some(warn_bp), critical_bp: Some(critical_bp), ..SettingsPatch::default() }
}

/// `marks` with `which` moved to `pct`, kept in order.
fn moved(marks: Marks, which: Which, pct: u8) -> Marks {
    match which {
        Which::Warn => Marks { warn: pct.clamp(marks::LOW, marks.critical - 1), ..marks },
        Which::Critical => Marks { critical: pct.clamp(marks.warn + 1, marks::HIGH), ..marks },
    }
}

/// The preview: a 10 × 10 waffle `size` square, with ◀ at the warning mark.
fn mini_waffle(value: u8, warn: u8, size: f32, t: &Waffle) -> Div {
    let pitch = size / 10.0;
    let d = pitch * 0.66;
    let cells = marks::cells(value, warn);
    let mut grid = div().relative().flex().flex_col().size(px(size));
    for row in cells.chunks(10) {
        grid = grid.child(div().flex().children(row.iter().map(|cell| {
            let dot = div().flex_none().size(px(d)).m(px(pitch * 0.17)).rounded(px(pitch));
            match cell {
                Spot::Empty => dot.border_w(1.0).border_color(t.faint),
                Spot::Used => dot.bg(t.ink),
                Spot::Past => dot.bg(t.crit),
            }
        })));
    }
    grid.child(
        div()
            .absolute()
            .right(px(-12.0))
            .top(px(size - f32::from(warn) / 100.0 * size - 6.0))
            .text_size(px(10.0))
            .line_height(px(12.0))
            .text_color(t.muted)
            .child("◀"),
    )
}

impl SettingsScreen {
    /// Saves the typed value if it keeps the rule; either way the box shows the saved value.
    fn commit_typed(&mut self, cx: &mut Context<Self>) {
        let saved = marks_of(&self.current());
        let (marks, refused) = self.marks.shown(saved);
        self.marks.typed = None;
        if refused.is_none() && marks != saved {
            self.save(patch(marks), cx);
        }
        cx.notify();
    }

    fn key(&mut self, which: Which, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let saved = marks_of(&self.current());
        let now = match which {
            Which::Warn => saved.warn,
            Which::Critical => saved.critical,
        };
        let key = event.keystroke.key.as_str();
        match key {
            "enter" | "tab" => return self.commit_typed(cx),
            "escape" => self.marks.typed = None,
            "up" | "down" => {
                let step: i16 = if key == "up" { 1 } else { -1 };
                let base = self.marks.typed.as_ref().and_then(|(_, t)| t.parse::<i16>().ok()).unwrap_or(i16::from(now));
                let next = u8::try_from((base + step).clamp(0, 100)).unwrap_or(now);
                self.marks.typed = Some((which, next.to_string()));
                return self.commit_typed(cx);
            }
            "backspace" => {
                let text = self.marks.typed.take().map(|(_, t)| t).unwrap_or_else(|| now.to_string());
                self.marks.typed = Some((which, text[..text.len().saturating_sub(1)].to_owned()));
            }
            _ => {
                let Some(digit) = event.keystroke.key_char.as_deref().filter(|c| c.len() == 1 && c.as_bytes()[0].is_ascii_digit()) else {
                    return;
                };
                let mut text = match self.marks.typed.take() {
                    Some((w, t)) if w == which => t,
                    _ => String::new(),
                };
                if text.len() < 3 {
                    text.push_str(digit);
                }
                self.marks.typed = Some((which, text));
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Arrow keys on a focused marker: left and down lower it by 1, right and up raise it,
    /// Page Down and Page Up by 5; it saves at once, kept in order.
    fn marker_key(&mut self, which: Which, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let step: i16 = match event.keystroke.key.as_str() {
            "left" | "down" => -1,
            "right" | "up" => 1,
            "pagedown" => -5,
            "pageup" => 5,
            _ => return,
        };
        let saved = marks_of(&self.current());
        let now = match which {
            Which::Warn => saved.warn,
            Which::Critical => saved.critical,
        };
        let pct = u8::try_from((i16::from(now) + step).clamp(0, 100)).unwrap_or(now);
        let next = moved(saved, which, pct);
        self.marks.typed = None;
        if next != saved {
            self.save(patch(next), cx);
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn drag_to(&mut self, x: Pixels, width: f32, start: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bounds) = self.marks.rail.get() else { return };
        let pct = marks::pct_at(waffle::unzoomed(f32::from(x - bounds.origin.x)), width);
        let saved = marks_of(&self.current());
        let current = self.marks.dragged.map_or(saved, |(_, m)| m);
        let which = match self.marks.dragged {
            Some((which, _)) if !start => which,
            _ if pct.abs_diff(current.warn) <= pct.abs_diff(current.critical) && pct <= current.warn.max(current.critical) => Which::Warn,
            _ if pct < current.warn => Which::Warn,
            _ => Which::Critical,
        };
        self.marks.typed = None;
        self.marks.dragged = Some((which, moved(current, which, pct)));
        if start {
            window.focus(self.marks.marker(which), cx);
        }
        cx.notify();
    }

    fn drop_marker(&mut self, cx: &mut Context<Self>) {
        if let Some((_, marks)) = self.marks.dragged.take() {
            if marks != marks_of(&self.current()) {
                self.save(patch(marks), cx);
            }
            cx.notify();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rail(&self, shown: Marks, refused: bool, width: f32, compact: bool, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let held = self.marks.dragged.map(|(which, _)| which);
        let ring_of = |which: Which| held == Some(which) || self.marks.ringed(which, window);
        let marker = |which: Which, pct: u8, label: &'static str, color: gpui::Hsla, ghost: bool, cx: &mut Context<Self>| {
            let ring = ring_of(which);
            let handle = self.marks.marker(which).clone();
            let lean = if shown.close() { if pct == shown.warn.min(shown.critical) { -9.0 } else { 9.0 } } else { 0.0 };
            div()
                .id(label)
                .track_focus(&handle)
                .on_key_down(cx.listener(move |screen, e: &KeyDownEvent, _, cx| screen.marker_key(which, e, cx)))
                .absolute()
                .top_0()
                .left(px(marks::x(f32::from(pct), width) - 30.0))
                .w(px(60.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .when(ghost, |m| m.opacity(0.6))
                .child(div().ml(px(lean * 2.0)).text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(color).whitespace_nowrap().child(label))
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(22.0))
                        .rounded(px(11.0))
                        .bg(t.paper)
                        .when(!ring, |m| m.border_w(1.0).border_color(t.rule))
                        .text_size(px(11.0))
                        .text_color(color)
                        // The focus ring: 2 px of paper, then 2 px of ink, outside the marker.
                        .when(ring, |m| {
                            m.child(div().absolute().top(px(-2.0)).left(px(-2.0)).size(px(26.0)).rounded(px(13.0)).bg(t.paper))
                                .child(div().absolute().top(px(-4.0)).left(px(-4.0)).size(px(30.0)).rounded(px(15.0)).border_w(2.0).border_color(t.ink))
                        })
                        .child(div().relative().child("▼")),
                )
                .child(div().w(px(1.5)).h(px(14.0)).bg(color))
        };
        let mut rail_dots = div().absolute().top(px(60.0)).left_0().w(px(width)).h(px(14.0));
        for (pct, dot) in marks::rail(shown, compact) {
            let d = dot.size();
            let left = marks::x(pct, width) - d / 2.0;
            let el = div().absolute().left(px(left)).top(px(7.0 - d / 2.0)).size(px(d)).rounded(px(d / 2.0));
            rail_dots = rail_dots.child(match dot {
                Dot::Below => el.border(px(1.25)).border_color(t.faint),
                Dot::Warn => el.bg(t.alert),
                Dot::Critical => el.bg(t.crit),
            });
        }
        let mut ticks = div().absolute().top(px(80.0)).left_0().w(px(width)).text_size(px(11.0)).font_family(face::MONO).text_color(t.muted);
        for tick in marks::TICKS {
            ticks = ticks.child(div().absolute().left(px(marks::x(f32::from(tick), width) - 12.0)).w(px(24.0)).flex().justify_center().child(tick.to_string()));
        }
        let cell = Rc::clone(&self.marks.rail);
        div()
            .id("marks-rail")
            .relative()
            .w(px(width))
            .h(px(96.0))
            .cursor_pointer()
            .child(canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, _, _, _| {}).absolute().inset_0())
            .child(marker(Which::Warn, shown.warn, "Warning", t.ink, false, cx))
            .child(marker(Which::Critical, shown.critical, "Critical", t.alert, refused, cx))
            .child(rail_dots)
            .child(ticks)
            .on_mouse_down(MouseButton::Left, cx.listener(move |screen, e: &MouseDownEvent, window, cx| screen.drag_to(e.position.x, width, true, window, cx)))
            .on_mouse_move(cx.listener(move |screen, e: &MouseMoveEvent, window, cx| {
                if screen.marks.dragged.is_some() && e.pressed_button == Some(MouseButton::Left) {
                    screen.drag_to(e.position.x, width, false, window, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|screen, _, _, cx| screen.drop_marker(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|screen, _, _, cx| screen.drop_marker(cx)))
    }

    fn number_box(&self, which: Which, value: u8, refused: bool, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let handle = self.marks.handle(which).clone();
        let focused = handle.is_focused(window);
        let typed = self.marks.typed.as_ref().filter(|(w, _)| *w == which).map(|(_, text)| text.clone());
        let error = refused && typed.is_some();
        let border = if error { t.alert } else if focused { t.ink } else { t.rule };
        let label = match which {
            Which::Warn => "Warning",
            Which::Critical => "Critical",
        };
        let focus_on_click = handle.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(t.muted).child(label))
            .child(
                div()
                    .id(SharedString::from(format!("marks-{label}")))
                    .track_focus(&handle)
                    .flex()
                    .items_end()
                    .gap(px(2.0))
                    .h(px(44.0))
                    .w(px(92.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .bg(t.paper)
                    .border_w(1.0)
                    .border_color(border)
                    .when(focused, |b| b.border_w(2.0))
                    .cursor_text()
                    .on_click(cx.listener(move |_, _, window, cx| window.focus(&focus_on_click, cx)))
                    .on_key_down(cx.listener(move |screen, e: &KeyDownEvent, _, cx| screen.key(which, e, cx)))
                    .child(
                        div()
                            .font_family(face::SERIF)
                            .text_size(px(32.0))
                            .line_height(px(42.0))
                            .text_color(if error { t.alert } else { t.ink })
                            .child(typed.unwrap_or_else(|| value.to_string())),
                    )
                    .child(div().pb(px(6.0)).text_size(px(13.0)).text_color(t.muted).child("%")),
            )
    }

    pub(super) fn limits_page(&mut self, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !self.marks.watching {
            self.marks.watching = true;
            for handle in self.marks.focus.clone() {
                cx.on_focus_out(&handle, window, |screen, _, _, cx| screen.commit_typed(cx)).detach();
            }
        }
        let settings = self.current();
        let saved_marks = marks_of(&settings);
        let (shown, refused) = self.marks.shown(saved_marks);
        let inner = l.panel_inner();
        let side = !l.compact() && inner > 560.0;
        let rail_width = if side { inner - 180.0 } else { inner };
        let help_line = marks::help(refused, saved_marks);
        if std::mem::take(&mut self.marks.arrive) {
            window.focus(self.marks.marker(Which::Warn), cx);
        }
        let rail = self.rail(shown, refused.is_some(), rail_width, l.compact(), window, t, cx);
        let boxes = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(16.0))
            .child(self.number_box(Which::Warn, shown.warn, refused.is_some(), window, t, cx))
            .child(self.number_box(Which::Critical, shown.critical, refused.is_some(), window, t, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(160.0))
                    .gap(px(6.0))
                    .pb(px(4.0))
                    .text_size(px(13.0))
                    .line_height(px(19.0))
                    .text_color(if refused.is_some() { t.alert } else { t.muted })
                    .when(refused.is_some(), |h| h.child(div().font_weight(FontWeight::BOLD).child("✗")))
                    .child(div().flex_1().min_w_0().child(help_line)),
            );
        let snapshot = self.feed.snapshot().unwrap_or(Snapshot { generated_at: 0, providers: Vec::new(), headline: None });
        let (label, value) = marks::preview_meter(&snapshot).unwrap_or_else(|| ("an example meter".to_owned(), 84));
        let size = if side { 112.0 } else { 80.0 };
        let preview = div()
            .flex()
            .gap(px(12.0))
            .when(side, |p| p.flex_1().min_w_0().flex_col().items_start().pt(px(6.0)).pl(px(24.0)).border_l_w(1.0).border_color(t.rule))
            .when(!side, |p| p.items_center().pt(px(12.0)).border_t_w(1.0).border_color(t.rule).w_full())
            .child(mini_waffle(value, shown.warn, size, t))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(2.0))
                    .max_w(px(150.0))
                    .child(div().text_size(px(12.0)).text_color(t.muted).child(format!("Preview: {label}")))
                    .child(div().font_family(face::SERIF).text_size(px(28.0)).line_height(px(28.0)).text_color(if value >= shown.warn { t.alert } else { t.ink }).child(format!("{value}%")))
                    .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(t.muted).child(marks::preview(value, shown.warn))),
            );
        let marks_body = div()
            .flex()
            .gap(px(28.0))
            .items_start()
            .pt(px(16.0))
            .pb(px(18.0))
            .when(!side, |b| b.flex_col())
            .child(div().flex().flex_col().flex_none().gap(px(16.0)).w(px(rail_width - if side { RAIL_SQUEEZE } else { 0.0 })).child(rail).child(boxes))
            .child(preview);

        let on = settings.notifications;
        let notifications = div()
            .flex()
            .flex_col()
            .child(self.entry_row(Entry::Notifications, "", l, t, cx).render(l, t))
            .child(subheading("Usage", !on, t))
            .child(self.entry_row(Entry::NotifyWarn, "", l, t, cx).indent().dim(!on).min_h(48.0).render(l, t))
            .child(self.entry_row(Entry::NotifyCritical, "", l, t, cx).indent().dim(!on).min_h(48.0).render(l, t))
            .child(subheading("Agents", !on, t))
            .child(self.entry_row(Entry::NotifyChat, "", l, t, cx).indent().dim(!on).min_h(48.0).render(l, t))
            .child(self.entry_row(Entry::NotifyFinished, "", l, t, cx).indent().dim(!on).last(true).render(l, t));
        vec![
            panel(Head::titled("Marks").purpose("Drag a marker along the rail, or type the number."), marks_body, l, t).into_any_element(),
            panel(Head::titled("Notifications").purpose("Each alert comes once per window, never repeated."), notifications, l, t).into_any_element(),
            self.reset(Page::Limits, l, t, cx),
        ]
    }
}
