//! Draws Chat's splitter and usage-sheet pieces alone, at the design's frames, to compare them
//! with the canvas: `split_preview --frame states|wide|sheet [--theme light|dark] [--size WxH]`.
//! `states` is "Resizable · splitter states", `wide` "Resizable · chat wide+ · full width" (the
//! panels row with remembered widths, its handles live: drag, keys, double-click), `sheet`
//! "Usage sheet · compact" (the routing scene is a stand-in box: the scene is its own view).
#![allow(missing_docs)]

use std::rc::Rc;

use flashboard_chat::domain::layout::{Panel, PanelSizes, Viewport};
use flashboard_chat::interface::split::{usage_sheet, ChangedFile, Work, PanelSplit, UsageRow, UsageSummary};
use flashboard_usage::domain::waffle::Waffle as Meter;
use gpui::{div, prelude::*, px, AnyElement, Bounds, Context, Div, Entity, FontWeight, Window, WindowBounds, WindowOptions};
use waffle::split::{place, Edge, Limits, Look, Split, Splitter, Stored};
use waffle::text::{serif, tracked};
use waffle::{face, fonts, Mode, Waffle};

#[derive(Clone, Copy, PartialEq)]
enum Frame {
    States,
    Wide,
    Sheet,
}

struct Preview {
    frame: Frame,
    t: Waffle,
    states: Vec<Entity<Splitter>>,
    split: PanelSplit,
    sheet_open: bool,
}

fn meter(used: u8) -> Meter {
    Meter { used, raised: false, stale: false, pending: false, warn_at: 80, critical_at: 95 }
}

fn summary() -> UsageSummary {
    let row = |name: &'static str, line: &'static str, used: Option<u8>| UsageRow { name: name.into(), line: line.into(), meter: used.map(meter), ready: used.is_some(), answering: false };
    UsageSummary {
        folder: "~/src/jev-switch".into(),
        warning: "▸ 80% warning mark".into(),
        providers: vec![
            row("Claude", "Max 5x · 5-hour · 2h 10m", Some(64)),
            row("Codex", "Plus · 5-hour · 3h 40m", Some(31)),
            row("Antigravity", "Free · daily · to midnight", Some(18)),
            row("DeepSeek", "Not signed in", None),
            row("Grok", "Not signed in", None),
        ],
        changed: vec![
            ChangedFile { path: "screens/Settings.svelte".into(), added: 14, removed: 2 },
            ChangedFile { path: "stores/settings.svelte.ts".into(), added: 6, removed: 0 },
        ],
        tokens: "4,212 in · 612 out so far".into(),
    }
}

impl Preview {
    fn new(frame: Frame, t: Waffle, cx: &mut Context<Self>) -> Self {
        let limits = Limits { min: 40.0, max: 200.0, folds: true };
        let looks = [(Look::Rest, 90.0, false), (Look::Hover, 90.0, false), (Look::Active, 140.0, false), (Look::Folded, 48.0, true)];
        let states = looks
            .iter()
            .map(|&(look, width, folded)| {
                cx.new(|cx| {
                    let mut s = Splitter::new(limits, Edge::Start, "Panel", t, cx);
                    s.set_frame(Split { width, folded }, 200.0, t);
                    s.pin(Some(look));
                    s
                })
            })
            .collect();
        let sizes = PanelSizes { sessions: Stored { width: Some(300.0), folded: false }, rail: Stored { width: Some(360.0), folded: false } };
        let split = PanelSplit::new(sizes, t, cx, |p: &mut Preview| &mut p.split)
            .on_remember(Rc::new(|sizes, _| eprintln!("remember {sizes:?}")));
        if !std::env::args().any(|a| a == "--live") {
            // The frame shows the sessions handle hovered and the rail's focused.
            split.handle(Panel::Sessions).update(cx, |s, _| s.pin(Some(Look::Hover)));
            split.handle(Panel::Rail).update(cx, |s, _| s.pin(Some(Look::Active)));
        }
        Self { frame, t, states, split, sheet_open: true }
    }

    fn states(&self) -> Div {
        let t = &self.t;
        let looks = [
            ("Rest", "Invisible; the panel's 1 px rule shows the edge.", 90.0, false),
            ("Hover (after 120 ms)", "2 px rule line, 4×32 faint grip.", 90.0, false),
            ("Focus · dragging", "Accent line and grip; ←/→ 16 px, Shift 64, Home/End, Enter folds.", 140.0, false),
            ("Collapsed", "Dragged 48 px past min. A 16 px tab on the edge: click or Enter brings it back.", 48.0, true),
        ];
        let cards = looks.iter().zip(&self.states).map(|(&(name, note, width, folded), handle)| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .w_0()
                .min_w_0()
                .gap(px(10.0))
                .child(
                    div()
                        .relative()
                        .flex()
                        .h(px(260.0))
                        .border_1()
                        .border_color(t.rule)
                        .rounded(px(10.0))
                        .overflow_hidden()
                        .bg(t.paper)
                        .child(div().w(px(width)).h_full().border_r_1().border_color(t.rule))
                        .child(place(handle.clone(), width, folded, Edge::Start)),
                )
                .child(div().text_size(px(14.0)).line_height(px(21.0)).font_weight(FontWeight::SEMIBOLD).child(name))
                .child(div().text_size(px(13.0)).line_height(px(19.5)).text_color(t.muted).child(note))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .p(px(32.0))
            .bg(t.desk)
            .text_color(t.ink)
            .child(div().text_size(px(18.0)).line_height(px(27.0)).font_weight(FontWeight::SEMIBOLD).child("Splitter states (8 px hit area on the panel edge, cursor col-resize)"))
            .child(div().flex().gap(px(20.0)).children(cards))
    }

    fn wide(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let t = self.t;
        let size = window.viewport_size();
        let l = self.split.layout(Viewport::new(f32::from(size.width), f32::from(size.height)));
        let nav = |label: &'static str, on: bool| {
            let pill = div().child(label);
            if on {
                pill.px(px(12.0)).py(px(4.0)).rounded(px(14.0)).bg(t.ink).text_color(t.paper)
            } else {
                pill
            }
        };
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(48.0))
            .px(px(48.0))
            .border_b_1()
            .border_color(t.rule)
            .text_size(px(15.0))
            .line_height(px(22.5))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Flashboard"))
            .child(div().flex().gap(px(16.0)).text_size(px(14.0)).text_color(t.muted).child(nav("Usage", false)).child(nav("Chat", true)).child(nav("Settings", false)));
        let item = |label: &'static str, on: bool| {
            let row = div().py(px(8.0)).px(px(12.0)).child(label);
            if on {
                row.bg(t.chip).border_l(px(3.0)).border_color(t.ink)
            } else {
                row
            }
        };
        let sessions = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .py(px(24.0))
            .px(px(16.0))
            .text_size(px(14.0))
            .line_height(px(21.0))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Sessions"))
            .child(div().py(px(6.0)).px(px(12.0)).border_1().border_color(t.rule).rounded(px(6.0)).text_color(t.muted).child("Search sessions"))
            .child(tracked("This session", 12.0, 1.0, t.muted))
            .child(item("Dark-mode toggle in Settings", true))
            .child(item("Router weights for refactors", false))
            .child(item("Fix flaky watch test on macOS", false))
            .into_any_element();
        let chat = div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(20.0))
            .py(px(24.0))
            .px(px(48.0))
            .child(serif("Dark-mode toggle in Settings", 40.0, 60.0))
            .child(div().flex_1())
            .child(div().py(px(16.0)).px(px(20.0)).text_size(px(16.0)).line_height(px(24.0)).bg(t.chip).rounded(px(8.0)).child("Add a dark-mode toggle to the Settings page and explain what you changed."))
            .child(div().text_size(px(16.0)).line_height(px(25.6)).child("Settings now has a Theme control with System, Light and Dark. It writes to the existing settings store, so the choice survives restarts, and System follows your OS. Lines run the full width of the chat panel."))
            .child(div().py(px(10.0)).px(px(14.0)).text_size(px(14.0)).line_height(px(21.0)).font_family(face::MONO).bg(t.chip).rounded(px(6.0)).child("$ pnpm test --filter settings"))
            .child(div().flex_none().h(px(116.0)).p(px(16.0)).border_1().border_color(t.faint).rounded(px(8.0)).text_size(px(16.0)).line_height(px(24.0)).text_color(t.muted).child("Ask, edit or run checks. Drop or paste files to attach."))
            .into_any_element();
        let caps = |s: &'static str| tracked(s, 13.0, 1.0, t.muted);
        let rail = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(24.0))
            .text_size(px(13.0))
            .line_height(px(19.5))
            .child(caps("Routing"))
            .child(div().flex_none().h(px(240.0)).rounded(px(10.0)).bg(gpui::rgb(0x141416)))
            .child(caps("Working in"))
            .child(div().font_family(face::MONO).child("/workspace/project"))
            .child(caps("Providers"))
            .child(div().child("Claude 86% · Codex 61%"))
            .into_any_element();
        let row = self.split.row(&l, Some(sessions), chat, Some(rail), &t, cx);
        div().size_full().flex().flex_col().bg(t.paper).text_color(t.ink).child(header).child(row)
    }

    fn sheet(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let t = self.t;
        let size = window.viewport_size();
        let l = self.split.layout(Viewport::new(f32::from(size.width), f32::from(size.height)));
        // Stand-in for the routing scene (its own view): the header, the 250 px desk box, the tally.
        let routing: AnyElement = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(div().flex().justify_between().items_end().child(tracked("Routing", 12.0, 0.6, t.muted).line_height(px(18.0))).child(div().text_size(px(11.0)).line_height(px(16.5)).text_color(t.muted).child("Drag to turn")))
            .child(div().flex_none().h(px(250.0)).mx(px(-8.0)).bg(t.desk).border_1().border_color(t.rule).rounded(px(10.0)))
            .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child("Last 12 turns: Claude 8 · Codex 3 · Antigravity 1"))
            .into_any_element();
        let this = cx.entity().downgrade();
        let close = Rc::new(move |_: &mut Window, cx: &mut gpui::App| {
            let _ = this.update(cx, |p: &mut Preview, cx| {
                p.sheet_open = false;
                cx.notify();
            });
        });
        div()
            .relative()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .when(self.sheet_open, |d| d.child(usage_sheet(&summary(), Some(routing), Work::default(), &l, close, &t)))
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.frame {
            Frame::States => self.states(),
            Frame::Wide => self.wide(window, cx),
            Frame::Sheet => self.sheet(window, cx),
        };
        div().size_full().font_family(face::SANS).child(body)
    }
}

fn main() {
    let mut frame = Frame::States;
    let mut mode = Mode::Light;
    let mut size = (1200.0_f32, 451.0_f32);
    let mut sized = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--live" {
            continue;
        }
        let value = args.next().unwrap_or_default();
        match arg.as_str() {
            "--frame" => {
                frame = match value.as_str() {
                    "wide" => Frame::Wide,
                    "sheet" => Frame::Sheet,
                    _ => Frame::States,
                }
            }
            "--theme" => mode = Mode::parse(&value).unwrap_or(Mode::Light),
            "--size" => {
                if let Some((w, h)) = value.split_once('x') {
                    size = (w.parse().unwrap_or(size.0), h.parse().unwrap_or(size.1));
                    sized = true;
                }
            }
            _ => {}
        }
    }
    if !sized {
        size = match frame {
            Frame::States => (1200.0, 451.0),
            Frame::Wide => (1440.0, 900.0),
            Frame::Sheet => (360.0, 760.0),
        };
    }
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx| {
        if fonts::load(cx).is_err() {
            cx.quit();
            return;
        }
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        let bounds = Bounds::centered(None, gpui::size(px(size.0), px(size.1)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("split-preview".to_owned()), ..Default::default() },
            move |_, cx| cx.new(|cx| Preview::new(frame, Waffle::new(mode), cx)),
        )
        .detach();
    });
}
