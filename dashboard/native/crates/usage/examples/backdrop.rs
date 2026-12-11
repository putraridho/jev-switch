//! The Usage backdrop alone in a window, for comparing still frames with the design's
//! ("3D · Usage backdrop") and for timing frames (`FLASHBOARD_DEPTH_STATS=1`).
//!
//! usage: `backdrop [--theme dark|light] [--heat <percent>] [--at <seconds>] [--size <w>x<h>]`.
//! `--at` shows one still frame at that moment (as reduced motion does).

use depth::interface::stage::{self, Stage};
use flashboard_usage::interface::backdrop::{self, Backdrop};
use gpui::{div, prelude::*, px, size, App, Bounds, Entity, Hsla, Window, WindowBounds, WindowOptions};
use waffle::{Mode, Waffle};

struct Viewer {
    stage: Entity<Stage<Backdrop>>,
    ground: Hsla,
}

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        div().size_full().bg(self.ground).child(stage::view(&self.stage, cx))
    }
}

fn main() {
    let (mut mode, mut heat, mut at, mut dims) = (Mode::Dark, 86.0f32, None::<f32>, (1280.0f32, 420.0f32));
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().unwrap_or_default();
        match arg.as_str() {
            "--theme" => mode = Mode::parse(&value).unwrap_or(Mode::Dark),
            "--heat" => heat = value.parse().unwrap_or(86.0),
            "--at" => at = value.parse().ok(),
            "--size" => {
                if let Some((w, h)) = value.split_once('x') {
                    dims = (w.parse().unwrap_or(1280.0), h.parse().unwrap_or(420.0));
                }
            }
            _ => {
                eprintln!("backdrop: unknown option {arg}");
                std::process::exit(2);
            }
        }
    }
    gpui_platform::application().run(move |cx: &mut App| {
        if at.is_some() {
            cx.set_reduce_motion(true);
        }
        let bounds = Bounds::centered(None, size(px(dims.0), px(dims.1)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("flashboard".into()), ..Default::default() },
            move |_, cx| {
                let t = Waffle::new(mode);
                // The design's frames draw the field on the desk tone.
                let ground = t.desk;
                let palette = backdrop::palette(&t);
                let stage = cx.new(|_| Stage::new(Backdrop::new(heat / 100.0, mode == Mode::Dark), palette, ground, at.unwrap_or(6.0)));
                cx.new(|_| Viewer { stage, ground })
            },
        )
        .detach_and_log_err(cx);
    });
}
