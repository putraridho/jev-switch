//! The routing scene alone in a window, for comparing still frames with the design's
//! ("3D · R1–R3") and for timing frames (`FLASHBOARD_DEPTH_STATS=1` prints the means).
//!
//! `--scene turn` shows the turn constellation (`--live none` for a finished turn, `--hover n`).
//!
//! usage: `routing [--theme dark|light] [--live <key>|none] [--at <seconds>] [--size <w>x<h>]
//! [--providers <spec>] [--workers running:brief,done:brief]`. `--at` shows one still frame
//! at that moment (as reduced motion does); without it the scene moves.

use depth::interface::stage;
use flashboard_chat::infrastructure::fixture::design_turn;
use flashboard_chat::interface::constellation;
use flashboard_chat::interface::routing::{self, RoutingModel, Worker, WorkerState};
use gpui::{div, prelude::*, px, size, App, Bounds, Entity, Window, WindowBounds, WindowOptions};
use waffle::{Mode, Waffle};

enum Scene {
    Routing(Entity<routing::RoutingStage>),
    Turn(Entity<constellation::TurnStage>),
}

struct Viewer {
    scene: Scene,
    t: Waffle,
}

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let view = match &self.scene {
            Scene::Routing(stage) => stage::view(stage).into_any_element(),
            Scene::Turn(stage) => stage::view(stage).into_any_element(),
        };
        div().size_full().bg(self.t.desk).child(view)
    }
}

fn main() {
    let mut mode = Mode::Dark;
    let mut live: Option<String> = Some("claude".into());
    let mut at: Option<f32> = None;
    let mut dims = (1280.0f32, 800.0f32);
    let mut providers: Option<String> = None;
    let mut workers = Vec::new();
    let mut turn = false;
    let mut hover: Option<usize> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().unwrap_or_default();
        match arg.as_str() {
            "--theme" => mode = Mode::parse(&value).unwrap_or(Mode::Dark),
            "--live" => live = (value != "none").then_some(value),
            "--at" => at = value.parse().ok(),
            "--size" => {
                if let Some((w, h)) = value.split_once('x') {
                    dims = (w.parse().unwrap_or(1280.0), h.parse().unwrap_or(800.0));
                }
            }
            "--providers" => providers = Some(value),
            "--scene" => turn = value == "turn",
            "--hover" => hover = value.parse().ok(),
            "--workers" => {
                workers = value
                    .split(',')
                    .filter_map(|w| w.split_once(':'))
                    .map(|(state, brief)| Worker {
                        state: match state {
                            "running" => WorkerState::Running,
                            "failed" => WorkerState::Failed,
                            _ => WorkerState::Done,
                        },
                        brief: brief.into(),
                    })
                    .collect()
            }
            _ => {
                eprintln!("routing: unknown option {arg}");
                std::process::exit(2);
            }
        }
    }
    let mut model = match &providers {
        Some(spec) => RoutingModel::from_spec(spec, &routing::words::SAMPLE_RECENT, live.as_deref()),
        None => RoutingModel::sample(live.as_deref()),
    };
    model.workers = workers;
    gpui_platform::application().run(move |cx: &mut App| {
        if let Err(error) = waffle::fonts::load(cx) {
            eprintln!("routing: {error:#}");
        }
        if at.is_some() {
            cx.set_reduce_motion(true);
        }
        let bounds = Bounds::centered(None, size(px(dims.0), px(dims.1)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("flashboard".into()), ..Default::default() },
            move |_, cx| {
                let t = Waffle::new(mode);
                let scene = if turn {
                    let mut s = constellation::stage(&design_turn(live.is_some()), &t);
                    s.scene_mut().hover(hover);
                    if let Some(at) = at {
                        s = s.still_at(at);
                    }
                    Scene::Turn(cx.new(|_| s))
                } else {
                    let mut s = routing::stage(&model, &t);
                    if let Some(at) = at {
                        s = s.still_at(at);
                    }
                    Scene::Routing(cx.new(|_| s))
                };
                cx.new(|_| Viewer { scene, t })
            },
        )
        .detach_and_log_err(cx);
    });
}
