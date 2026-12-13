//! Draws a rich reply's blocks alone, 8 px in from the window's corner, to compare them with a
//! crop of the canvas ("Coverage · Rich reply", "Right-to-left text", "Table · spec").
//!
//! `cargo run --release -p flashboard-chat --example rich_preview -- <rich|rtl|table|wide-table> <light|dark> <width> [compact] [stream]`.
//! `stream` feeds the reply 7 bytes a frame, as a turn streams. Needs a display (`Xvfb`).
#![allow(missing_docs)]

use std::time::Duration;

use flashboard_chat::domain::rich::Document;
use flashboard_chat::interface::rich::{column, RichModel, RichSizes};
use gpui::{div, prelude::*, px, size, App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions};
use waffle::{Mode, Waffle};

/// The rich reply's body ("Compare the three router weightings"), as the agent writes it.
const RICH: &str = "### Results on 412 turns\n\n| Weighting | Accepted | Retries | Plan used |\n| :-- | --: | --: | --: |\n| Balanced (now) | 86% | 41 | 62% |\n| Cost-first | 79% | 77 | 38% |\n| Quality-first | 91% | 22 | 88% |\n\n### What I'd use\n\n1. Keep **Balanced** as the default; it loses 5 points of acceptance against Quality-first but uses a third less plan.\n2. Switch refactors to Quality-first, where retries cost the most:\n\n```toml\n[router.weights]\ndefault  = \"balanced\"\nrefactor = { profile = \"quality-first\", min_context = 200_000, fallback = [\"codex\", \"claude\"] }\n```\n\n- [x] Weights file read\n- [ ] Apply the change (needs Edit mode)\n";

/// The right-to-left reply (UI-17).
const RTL: &str = "أضفت عنصر **المظهر** بثلاثة خيارات: النظام والفاتح والداكن. الخيار يُحفظ في `settings.json` ويتبع `prefers-color-scheme` عند اختيار النظام.\n\n١. شغّلت اختبارات الإعدادات: نجحت كلها (١٢ من ١٢).\n\nThanks. Now the tray window too — חלון המגש as the Hebrew users call it.\n";

/// The table spec's wide table.
const WIDE_TABLE: &str = "| Weighting | Accepted | Retries | Plan used | Cost / turn | First try |\n| :-- | :-: | --: | --: | --: | --: |\n| Balanced `now` | 86% | 41 | 62% | $0.12 | 71% |\n| Cost-first | 79% | 77 | 38% | $0.09 | 64% |\n| **Quality-first** | 91% | 22 | 88% | $0.17 | 80% |\n";

struct Preview {
    doc: Document,
    model: RichModel,
    text: &'static str,
    mode: Mode,
    width: f32,
    sizes: RichSizes,
}

impl Preview {
    /// Feeds the next few bytes while streaming.
    fn feed(&mut self, cx: &mut Context<Self>) {
        let at = self.doc.source().len();
        if at >= self.text.len() {
            let from = self.doc.finish();
            self.model.sync(&self.doc, from);
            cx.notify();
            return;
        }
        let mut end = (at + 7).min(self.text.len());
        while !self.text.is_char_boundary(end) {
            end += 1;
        }
        let from = self.doc.push_str(&self.text[at..end]);
        self.model.sync(&self.doc, from);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(16)).await;
            this.update(cx, |this, cx| this.feed(cx)).ok();
        })
        .detach();
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::new(self.mode);
        let id = SharedString::new_static("preview");
        div()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .font(waffle::root_font())
            .text_size(px(16.0))
            .p(px(8.0))
            .child(div().w(px(self.width)).child(column(&id, None, &self.model, self.sizes, window, &t)))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let text = match args.first().map(String::as_str) {
        Some("rtl") => RTL,
        Some("table" | "wide-table") => WIDE_TABLE,
        _ => RICH,
    };
    let mode = args.get(1).and_then(|m| Mode::parse(m)).unwrap_or(Mode::Light);
    let width: f32 = args.get(2).and_then(|w| w.parse().ok()).unwrap_or(608.0);
    let compact = args.iter().any(|a| a == "compact");
    let stream = args.iter().any(|a| a == "stream");
    let sizes = if compact {
        RichSizes { compact: true, body: 15.0, line: 24.0, gap: 10.0 }
    } else {
        RichSizes { compact: false, body: 16.0, line: 26.0, gap: 14.0 }
    };
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx: &mut App| {
        if let Err(error) = waffle::fonts::load(cx) {
            eprintln!("rich_preview: {error}");
        }
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        let bounds = Bounds::centered(None, size(px(width + 16.0), px(900.0)), cx);
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("flashboard".to_owned()), ..Default::default() };
        cx.open_window(options, move |_, cx| {
            cx.new(|cx| {
                let doc = if stream { Document::new() } else { Document::parse(text) };
                let model = RichModel::new(&doc);
                let mut preview = Preview { doc, model, text, mode, width, sizes };
                if stream {
                    preview.feed(cx);
                }
                preview
            })
        })
        .detach_and_log_err(cx);
    });
}
