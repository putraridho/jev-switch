//! Times the pure code each frame or each change runs: the tokens, the Usage page's model,
//! waffle and chart, the text formatting, Settings' builders and the text field's buffer.
//!
//! `cargo run --release -p flashboard-native --example hotpath [filter]`: one line per case,
//! the median time per call. A filter keeps only the cases whose name contains it.

use std::sync::Arc;

use flashboard_native::bench::{measure, Timing};
use flashboard_settings::domain::layout::Layout;
use flashboard_settings::domain::marks::{self, Marks};
use flashboard_settings::domain::page::Group;
use flashboard_settings::domain::providers;
use flashboard_settings::domain::search::{self, Facts};
use flashboard_settings::domain::summary::summary;
use flashboard_usage::application::ports::Time;
use flashboard_usage::domain::copy::Clock;
use flashboard_usage::domain::history::{chart, Ask, Levels};
use flashboard_usage::domain::model;
use flashboard_usage::domain::sizes::Sizes;
use flashboard_usage::domain::waffle::{Waffle as Dots, SIDE};
use flashboard_usage::infrastructure::fixture::{design_history, design_snapshot, DesignTime, Scenario};
use gpui::{point, px, PathBuilder, Pixels, Point};
use jev_usage_core::ipc::{Currency, HistoryQuery, HistoryRange, HourCycle, ProviderKey, Settings, WindowKind};
use jev_usage_core::meter::MeterId;
use jev_usage_core::quantity::Percent;
use jev_usage_core::text;
use jev_usage_core::time::{UnixMillis, UnixSeconds};
use waffle::field::buffer::Buffer;
use waffle::{Mode, Waffle};

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default();
    let report = |timing: Timing| println!("{timing}");
    let case = |name: &'static str, run: &mut dyn FnMut()| {
        if name.contains(filter.as_str()) {
            report(measure(name, run));
        }
    };

    // Tokens: every view asks for them every frame.
    case("tokens: Waffle::new", &mut || {
        std::hint::black_box(Waffle::new(std::hint::black_box(Mode::Light)));
    });

    // The read model the views copy out of the feed.
    let snapshot = design_snapshot(Scenario::Normal);
    let settings = Settings { hour_cycle: HourCycle::H12, ..Settings::defaults() };
    let shared = Arc::new(snapshot.clone());
    case("feed: Snapshot clone", &mut || {
        std::hint::black_box(snapshot.clone());
    });
    case("feed: Settings clone", &mut || {
        std::hint::black_box(settings.clone());
    });
    case("feed: Arc<Snapshot> clone", &mut || {
        std::hint::black_box(Arc::clone(&shared));
    });

    let time = DesignTime;
    let clock = Clock { now: time.now(), local: time.local(), hour: settings.hour_cycle };
    case("usage: model::page", &mut || {
        std::hint::black_box(model::page(Some(&snapshot), &settings, &clock));
    });
    case("usage: Sizes::at", &mut || {
        std::hint::black_box(Sizes::at(std::hint::black_box(1440.0), 900.0));
    });

    // The waffle: one per meter per frame.
    let dots = Dots { used: 84, raised: true, stale: false, pending: false, warn_at: 80, critical_at: 95 };
    case("waffle: cells", &mut || {
        std::hint::black_box(std::hint::black_box(dots).cells());
    });
    case("waffle: markers", &mut || {
        std::hint::black_box(std::hint::black_box(dots).markers());
    });
    case("waffle: 100 arc circles, tessellated", &mut || {
        std::hint::black_box(arc_circles(dots));
    });

    // The detail page's chart, built on every history answer.
    for (name, range) in [("history: chart day", HistoryRange::Day), ("history: chart quarter", HistoryRange::Quarter)] {
        let series = design_history(&HistoryQuery { provider: ProviderKey::Claude, meter_id: MeterId::Window(WindowKind::SevenDay), range });
        let ask = Ask { levels: Some(Levels { warn_bp: 8000, critical_bp: 9500 }), currency: Currency::Usd, range, narrow: false };
        case(name, &mut || {
            std::hint::black_box(chart(&series, ask, &clock));
        });
    }

    // The text every caption is made of.
    let now = UnixMillis(time.now().0);
    case("text: percent", &mut || {
        std::hint::black_box(text::percent(Percent::from_basis_points(std::hint::black_box(6_240))));
    });
    case("text: countdown", &mut || {
        std::hint::black_box(text::countdown(UnixSeconds(now.seconds().0 + 8_040), now.seconds()));
    });
    case("text: money", &mut || {
        std::hint::black_box(text::money(std::hint::black_box(18_400_000), Currency::Usd));
    });
    case("text: age", &mut || {
        std::hint::black_box(text::age(UnixMillis(now.0 - 7_500_000), now, time.local(), HourCycle::H12));
    });
    case("text: reset_absolute", &mut || {
        std::hint::black_box(text::reset_absolute(UnixSeconds(now.seconds().0 + 90_000), now.seconds(), time.local(), HourCycle::H12));
    });

    // Settings: built in every render.
    case("settings: providers::rows", &mut || {
        std::hint::black_box(providers::rows(&snapshot, &settings.hidden_providers, &clock));
    });
    let rows = providers::rows(&snapshot, &settings.hidden_providers, &clock);
    case("settings: summary of every page", &mut || {
        for group in Group::ALL {
            for &page in group.pages() {
                std::hint::black_box(summary(page, &settings, &rows, "0.1.0"));
            }
        }
    });
    case("settings: search::results \"no\"", &mut || {
        std::hint::black_box(search::results(std::hint::black_box("no"), Facts { settings: &settings, tray: Some(true) }));
    });
    case("settings: marks::rail", &mut || {
        std::hint::black_box(marks::rail(Marks::of(8000, 9500), false));
    });
    case("settings: marks::cells", &mut || {
        std::hint::black_box(marks::cells(std::hint::black_box(84), 80));
    });
    case("settings: Layout::at", &mut || {
        std::hint::black_box(Layout::at(std::hint::black_box(1440.0), 900.0));
    });

    // The text field: every key press.
    let long = "the quick brown fox jumps over the lazy dog ".repeat(4);
    case("field: set 176 chars", &mut || {
        let mut buffer = Buffer::default();
        buffer.set(&long);
        std::hint::black_box(buffer);
    });
    let mut typed = Buffer::default();
    typed.set(&long);
    case("field: type a letter, then backspace", &mut || {
        typed.replace(None, "x");
        typed.backspace();
    });
    case("field: caret to utf16", &mut || {
        std::hint::black_box(typed.to_utf16(std::hint::black_box(typed.caret())));
    });
}

/// The waffle as the meter paints it today: 100 circles of two arcs each, tessellated.
fn arc_circles(meter: Dots) -> usize {
    let at = |x: f32, y: f32| -> Point<Pixels> { point(px(x), px(y)) };
    let mut fill = PathBuilder::fill();
    let mut ring = PathBuilder::stroke(px(1.5));
    for (index, cell) in meter.cells().into_iter().enumerate() {
        let (cx, cy) = ((index % SIDE) as f32 * 24.0 + 12.0, (index / SIDE) as f32 * 24.0 + 12.0);
        let (path, r) = match cell {
            flashboard_usage::domain::waffle::Cell::Used | flashboard_usage::domain::waffle::Cell::Over => (&mut fill, 8.0),
            _ => (&mut ring, 7.25),
        };
        path.move_to(at(cx + r, cy));
        path.arc_to(point(px(r), px(r)), px(0.0), false, true, at(cx - r, cy));
        path.arc_to(point(px(r), px(r)), px(0.0), false, true, at(cx + r, cy));
        path.close();
    }
    let built = [fill.build(), ring.build()];
    built.iter().filter(|path| path.is_ok()).count()
}
