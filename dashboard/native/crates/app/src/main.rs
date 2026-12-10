//! `flashboard`: opens Flashboard in a native window.
//!
//! Options: `--theme light|dark` (else `JEV_THEME`, else the system's), `--page
//! usage|chat|agents|settings` (the page it opens on) and `--peek next|<agent id>` (an agent
//! opened in the Chat page's peek), `--provider <name>` (that provider's page on Usage), `--size <w>x<h>` (the window, 1440x900
//! by default).
//! `--sample` shows the design's sample data at the design's moment instead of the live
//! services (for comparing with the frames); `--scenario <name>` picks which of the design's
//! Usage frames it draws (normal, history-failed, stale, error, first-run,
//! elapsed-refreshing, mixed) and implies
//! `--sample`.

use flashboard_agents::domain::agent::AgentId;
use flashboard_agents::interface::screen::Start;
use flashboard_native::nav::Page;
use flashboard_native::services::Services;
use flashboard_native::window::{self, Opening, DESIGN_SIZE};
use flashboard_settings::domain::page::Page as SettingsPage;
use flashboard_usage::infrastructure::fixture::Scenario;
use jev_usage_core::ipc::ProviderKey;
use waffle::Mode;

const USAGE: &str =
    "usage: flashboard [--sample] [--scenario normal|history-failed|stale|error|first-run|elapsed-refreshing|mixed] [--theme light|dark] [--page usage|chat|agents|settings] [--peek next|<agent id>] [--provider <name>] [--settings providers|limits|appearance|startup|keyboard|mcp|skills|permissions|diagnostics] [--size <w>x<h>]";

fn main() {
    let mut mode = std::env::var("JEV_THEME").ok().as_deref().and_then(Mode::parse);
    let mut opening = Opening { page: Page::Chat, agents: Start::Chat, provider: None, settings: None, size: DESIGN_SIZE };
    let mut sample: Option<Scenario> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--sample" {
            sample.get_or_insert_default();
            continue;
        }
        let value = args.next().unwrap_or_default();
        match (arg.as_str(), value.as_str()) {
            ("--theme", value) => mode = Mode::parse(value),
            ("--scenario", name) => match Scenario::parse(name) {
                Some(scenario) => sample = Some(scenario),
                None => fail(),
            },
            ("--page", value) => match Page::ALL.into_iter().find(|page| page.label().eq_ignore_ascii_case(value)) {
                Some(page) => opening.page = page,
                None => fail(),
            },
            ("--peek", "next") => opening.agents = Start::NextWaiting,
            ("--peek", id) => match id.parse() {
                Ok(id) => opening.agents = Start::Peek(AgentId(id)),
                Err(_) => fail(),
            },
            ("--provider", name) => {
                match ProviderKey::ALL.into_iter().find(|key| jev_usage_core::text::provider_name(*key).eq_ignore_ascii_case(name)) {
                    Some(key) => {
                        opening.page = Page::Usage;
                        opening.provider = Some(key);
                    }
                    None => fail(),
                }
            }
            ("--settings", slug) => match SettingsPage::parse(slug) {
                Some(page) => {
                    opening.page = Page::Settings;
                    opening.settings = Some(page);
                }
                None => fail(),
            },
            ("--size", value) => match value.split_once('x').map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>())) {
                Some((Ok(w), Ok(h))) if w >= 320.0 && h >= 320.0 => opening.size = (w, h),
                _ => fail(),
            },
            _ => fail(),
        }
    }
    // The services' runtime lives as long as `main`, so as long as the app.
    let runtime = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("flashboard: {error}");
            std::process::exit(1);
        }
    };
    let handle = runtime.handle().clone();
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx| {
        let services = match sample {
            Some(scenario) => Services::sample(scenario),
            None => Services::live(&handle).unwrap_or_else(|| Services::sample(Scenario::Normal)),
        };
        if let Err(error) = window::open(cx, services, mode, opening) {
            eprintln!("flashboard: {error:#}");
            cx.quit();
        }
    });
}

fn fail() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}
