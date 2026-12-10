//! `flashboard`: opens Flashboard in a native window.
//!
//! Options: `--theme light|dark` (else `JEV_THEME`, else the system's), `--page
//! usage|chat|agents|settings` (the page it opens on) and `--peek next|<agent id>` (an agent
//! opened in the Chat page's peek). `--sample` shows the design's sample data at the design's
//! moment instead of the live services (for comparing with the frames).

use flashboard_agents::domain::agent::AgentId;
use flashboard_agents::interface::screen::Start;
use flashboard_native::nav::Page;
use flashboard_native::services::Services;
use flashboard_native::window::{self, Opening};
use waffle::Mode;

const USAGE: &str =
    "usage: flashboard [--sample] [--theme light|dark] [--page usage|chat|agents|settings] [--peek next|<agent id>]";

fn main() {
    let mut mode = std::env::var("JEV_THEME").ok().as_deref().and_then(Mode::parse);
    let mut opening = Opening { page: Page::Chat, agents: Start::Chat };
    let mut sample = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--sample" {
            sample = true;
            continue;
        }
        let value = args.next().unwrap_or_default();
        match (arg.as_str(), value.as_str()) {
            ("--theme", value) => mode = Mode::parse(value),
            ("--page", value) => match Page::ALL.into_iter().find(|page| page.label().eq_ignore_ascii_case(value)) {
                Some(page) => opening.page = page,
                None => fail(),
            },
            ("--peek", "next") => opening.agents = Start::NextWaiting,
            ("--peek", id) => match id.parse() {
                Ok(id) => opening.agents = Start::Peek(AgentId(id)),
                Err(_) => fail(),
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
        let services = if sample { Services::sample() } else { Services::live(&handle).unwrap_or_else(Services::sample) };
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
