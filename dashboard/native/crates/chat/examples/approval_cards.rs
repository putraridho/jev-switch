//! Draws one approval card alone on paper, for comparing it with the design's frames.
//!
//! `cargo run --release -p flashboard-chat --example approval_cards -- <command|edit|long|question> <light|dark> <width> [compact]`.
//! Needs a display (`Xvfb`).

use std::rc::Rc;
use std::time::Instant;

use flashboard_chat::interface::approval::{self, samples};
use gpui::{div, prelude::*, px, size, App, Bounds, Context, Window, WindowBounds, WindowOptions};
use waffle::{Mode, Waffle};

struct Cards {
    variant: String,
    mode: Mode,
    compact: bool,
}

impl Render for Cards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::new(self.mode);
        let now = Instant::now();
        let card = match self.variant.as_str() {
            "question" => approval::question_card(&samples::mcp_question(now), self.compact, None, Rc::new(|_: &mut Self, _, _, _| {}), &t, cx),
            other => {
                let card = match other {
                    "edit" => samples::edit(now),
                    "long" => samples::long_command(now),
                    _ => samples::command(now),
                };
                approval::approval_card(&card, self.compact, None, Rc::new(|_: &mut Self, _, _, _| {}), &t, cx)
            }
        };
        div().size_full().bg(t.paper).text_color(t.ink).font(waffle::root_font()).p(px(4.0)).child(card)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let variant = args.first().cloned().unwrap_or_else(|| "command".to_owned());
    let mode = args.get(1).and_then(|m| Mode::parse(m)).unwrap_or(Mode::Light);
    let width: f32 = args.get(2).and_then(|w| w.parse().ok()).unwrap_or(626.0);
    let compact = args.get(3).is_some_and(|c| c == "compact");
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx: &mut App| {
        if let Err(error) = waffle::fonts::load(cx) {
            eprintln!("approval_cards: {error}");
        }
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        let bounds = Bounds::centered(None, size(px(width + 8.0), px(560.0)), cx);
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("flashboard".to_owned()), ..Default::default() };
        cx.open_window(options, move |_, cx| cx.new(|_| Cards { variant, mode, compact })).detach_and_log_err(cx);
    });
}
