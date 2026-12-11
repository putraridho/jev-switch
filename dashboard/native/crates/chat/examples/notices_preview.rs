//! Draws one of Chat's turn outcomes or notices alone, 8 px in from the window's corner, to
//! compare it with a crop of the canvas.
//!
//! `cargo run --release -p flashboard-chat --example notices_preview -- <failed|stopped|noroute|note|limit|senderror|queued|refusals|opening|sessions> <light|dark> <width> [compact]`.
//! Needs a display (`Xvfb`).
#![allow(missing_docs)]

use std::time::Duration;

use flashboard_chat::domain::outcomes::{self as o, Failure, FailedOver, SendError, Stopped, Tone, Unready};
use flashboard_chat::interface::notices;
use flashboard_usage::domain::copy::Clock;
use flashboard_usage::infrastructure::fixture::{Jakarta, NOW_MS};
use gpui::{div, prelude::*, px, size, AnyElement, App, Bounds, Context, Window, WindowBounds, WindowOptions};
use jev_usage_core::ipc::{HourCycle, ProviderKey};
use jev_usage_core::meter::WindowKind;
use jev_usage_core::time::UnixMillis;
use waffle::{Mode, Waffle};

struct Preview {
    part: String,
    mode: Mode,
    width: f32,
    compact: bool,
}

/// The preview's buttons do nothing.
fn press_nothing() -> notices::OnAction {
    std::rc::Rc::new(|_, _, _| {})
}

impl Preview {
    fn part(&self, t: &Waffle) -> AnyElement {
        let clock = Clock { now: UnixMillis(NOW_MS), local: &Jakarta, hour: HourCycle::H12 };
        let at_410 = NOW_MS / 1000 + 3600 + 54 * 60;
        match self.part.as_str() {
            "stopped" => notices::status_line(
                "stopped",
                &o::stopped(&Stopped { partial: true, edited: vec!["Settings.svelte".into()], lines: (14, 2) }),
                self.compact,
                &press_nothing(),
                t,
            )
            .into_any_element(),
            "noroute" => {
                let five = WindowKind::FiveHour;
                let card = o::no_route(
                    &[
                        (ProviderKey::Claude, Unready::AtLimit { window: five.clone(), resets_at: Some(at_410) }),
                        (ProviderKey::Codex, Unready::AtLimit { window: five, resets_at: Some(at_410 + 90 * 60) }),
                        (ProviderKey::Antigravity, Unready::NotSignedIn),
                        (ProviderKey::DeepSeek, Unready::NoKey),
                        (ProviderKey::Grok, Unready::NotInstalled),
                    ],
                    &clock,
                );
                notices::no_route_card(&card, self.compact, t).into_any_element()
            }
            "note" => notices::note_row(
                o::failed_over(&FailedOver { from: ProviderKey::Claude, window: WindowKind::FiveHour, resets_at: Some(at_410) }, &clock),
                Tone::Fail,
                t,
            )
            .into_any_element(),
            "limit" => notices::banner(
                "limit",
                &o::at_limit(ProviderKey::Claude, Some(at_410), &[ProviderKey::Codex, ProviderKey::Antigravity], &clock),
                t,
            )
            .into_any_element(),
            "senderror" => notices::banner("senderror", &o::send_error(SendError::AttachmentMoved), t).into_any_element(),
            "queued" => notices::queue_list(
                o::queue_title(2),
                &[
                    notices::Queued::text("Also make the toggle remember System when the OS changes"),
                    notices::Queued::with_files("Then update the screenshot in the README", ["settings-dark.png", "README.md"].into_iter()),
                ],
                self.compact,
                t,
                &|_, _| Box::new(|_, _, _| {}),
            )
            .into_any_element(),
            "refusals" => notices::refusal_line(o::refusals(3, 1), t).into_any_element(),
            "opening" => notices::opening(o::opening("Fix flaky watch test on macOS"), o::reading(18), t).into_any_element(),
            "sessions" => notices::sessions_loading(t).into_any_element(),
            _ => {
                let reason = o::failure(Failure::Silent { seconds: 60 }, ProviderKey::Claude);
                notices::status_line("failed", &o::failed(&reason, Duration::from_secs(72), 0, Some(ProviderKey::Codex)), self.compact, &press_nothing(), t)
                    .into_any_element()
            }
        }
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::new(self.mode);
        div()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .font(waffle::root_font())
            .text_size(px(16.0))
            .p(px(8.0))
            .child(div().w(px(self.width)).child(self.part(&t)))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let part = args.first().cloned().unwrap_or_else(|| "failed".to_owned());
    let mode = args.get(1).and_then(|m| Mode::parse(m)).unwrap_or(Mode::Light);
    let width: f32 = args.get(2).and_then(|w| w.parse().ok()).unwrap_or(616.0);
    let compact = args.get(3).is_some_and(|c| c == "compact");
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx: &mut App| {
        if let Err(error) = waffle::fonts::load(cx) {
            eprintln!("notices_preview: {error}");
        }
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        let bounds = Bounds::centered(None, size(px(width + 16.0), px(320.0)), cx);
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("flashboard".to_owned()), ..Default::default() };
        cx.open_window(options, move |_, cx| cx.new(|_| Preview { part, mode, width, compact })).detach_and_log_err(cx);
    });
}
