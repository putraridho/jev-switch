//! The frame probe on the design's samples: opens Flashboard on one page and draws frames as
//! fast as the platform hands them out, then prints the CPU time per frame (render, layout,
//! prepaint, paint) and the gap between frames.
//!
//! `cargo run --release -p flashboard-native --example frames -- [page] [frames] [WxH]`, where
//! page is `usage`, `chat`, `agents`, `settings`, `usage:<provider>` (that provider's page)
//! or `settings:<page>`; 300 frames at 1440x900 by default. Needs a display (`Xvfb`).

use flashboard_agents::interface::screen::Start;
use flashboard_native::nav::Page;
use flashboard_native::services::Services;
use flashboard_native::window::{self, Opening, DESIGN_SIZE};
use flashboard_settings::domain::page::Page as SettingsPage;
use flashboard_usage::infrastructure::fixture::Scenario;
use jev_usage_core::ipc::ProviderKey;
use waffle::Mode;

const USAGE: &str = "usage: frames [usage|chat|agents|settings|usage:<provider>|settings:<page>] [frames] [WxH]";

fn main() {
    let mut args = std::env::args().skip(1);
    let page = args.next().unwrap_or_else(|| "usage".to_owned());
    let frames: usize = args.next().map_or(Some(300), |n| n.parse().ok()).unwrap_or_else(|| fail());
    let size = args
        .next()
        .map(|size| size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or_else(|| fail()))
        .unwrap_or(DESIGN_SIZE);
    let opening = opening(&page, size).unwrap_or_else(|| fail());
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx| {
        if let Err(error) = window::open(cx, Services::sample(Scenario::Normal), Some(Mode::Light), opening) {
            eprintln!("frames: {error:#}");
            cx.quit();
            return;
        }
        flashboard_native::bench::run(cx, frames);
    });
}

/// What `page` opens.
fn opening(page: &str, size: (f32, f32)) -> Option<Opening> {
    let mut opening = Opening { page: Page::Chat, agents: Start::Chat, provider: None, settings: None, detail: None, size };
    let (name, inner) = page.split_once(':').map_or((page, None), |(name, inner)| (name, Some(inner)));
    opening.page = Page::ALL.into_iter().find(|p| p.label().eq_ignore_ascii_case(name))?;
    match (opening.page, inner) {
        (_, None) => {}
        (Page::Usage, Some(name)) => {
            opening.provider = Some(ProviderKey::ALL.into_iter().find(|key| jev_usage_core::text::provider_name(*key).eq_ignore_ascii_case(name))?);
        }
        (Page::Settings, Some(slug)) => opening.settings = Some(SettingsPage::parse(slug)?),
        _ => return None,
    }
    if opening.page == Page::Agents {
        opening.agents = Start::Board;
    }
    Some(opening)
}

fn fail() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}
