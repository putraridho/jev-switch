//! Types into a long draft and times each frame: the cost of one keystroke in a text area
//! holding 10,000 characters, as paragraphs (a pasted document) or as one run (a long line).
//!
//! `cargo run --release -p flashboard-native --example typing -- [paragraphs|line] [frames]`.
//! Needs a display (`Xvfb`).

use flashboard_native::bench;
use gpui::{div, prelude::*, px, size, App, Bounds, Context, Entity, Window, WindowBounds, WindowOptions};
use waffle::field::area::TextArea;
use waffle::{root_font, Mode, Waffle};

/// The draft's size.
const CHARS: usize = 10_000;

/// A window holding one text area; every frame types a letter into it.
struct Typing {
    area: Entity<TextArea>,
}

impl Render for Typing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.area.update(cx, |area, cx| area.insert("x", window, cx));
        let t = Waffle::new(Mode::Light);
        div().size_full().bg(t.paper).text_color(t.ink).font(root_font()).text_size(px(14.0)).line_height(px(20.0)).p(px(24.0)).child(self.area.clone())
    }
}

/// `CHARS` characters of prose in lines of about 60 (`paragraphs`) or in one line.
fn draft(paragraphs: bool) -> String {
    let words = ["the", "router", "picks", "a", "model", "for", "each", "turn", "and", "falls", "back", "when", "a", "plan", "runs", "out"];
    let mut text = String::with_capacity(CHARS + 64);
    let mut line = 0;
    let mut i = 0;
    while text.len() < CHARS {
        let word = words[i % words.len()];
        i += 1;
        text.push_str(word);
        line += word.len() + 1;
        if paragraphs && line > 60 {
            text.push('\n');
            line = 0;
        } else {
            text.push(' ');
        }
    }
    text.truncate(CHARS);
    text
}

fn main() {
    let mut args = std::env::args().skip(1);
    let paragraphs = args.next().is_none_or(|kind| kind != "line");
    let frames: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(300);
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx: &mut App| {
        if let Err(error) = waffle::fonts::load(cx) {
            eprintln!("typing: {error:#}");
            return cx.quit();
        }
        let bounds = Bounds::centered(None, size(px(900.0), px(700.0)), cx);
        let opened = cx.open_window(WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() }, move |window, cx| {
            let area = cx.new(|cx| {
                let mut area = TextArea::new("", Some(Mode::Light), cx);
                area.set_height(waffle::field::area::Height { min: px(0.0), max_rows: 30 }, cx);
                area
            });
            area.update(cx, |area, cx| area.set_text(&draft(paragraphs), window, cx));
            cx.new(|_| Typing { area })
        });
        // The window opens on GPUI's next turn; the probe waits for it.
        opened.detach();
        bench::run(cx, frames);
    });
}
