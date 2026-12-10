//! `flashboard`: opens Flashboard in a native window.
//!
//! Options: `--theme light|dark` (else `JEV_THEME`, else the system's), `--page
//! usage|chat|agents|settings` (the page it opens on) and `--peek next|<agent id>` (an agent
//! opened in the Chat page's peek).

use flashboard_agents::domain::agent::AgentId;
use flashboard_agents::infrastructure::fixture::DesignFixture;
use flashboard_agents::interface::screen::Start;
use flashboard_native::nav::Page;
use flashboard_native::window::{self, Opening};
use waffle::Mode;

const USAGE: &str = "usage: flashboard [--theme light|dark] [--page usage|chat|agents|settings] [--peek next|<agent id>]";

fn main() {
    let mut mode = std::env::var("JEV_THEME").ok().as_deref().and_then(Mode::parse);
    let mut opening = Opening { page: Page::Chat, agents: Start::Chat };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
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
    gpui_platform::application().run(move |cx| {
        let fixture = DesignFixture::new();
        if let Err(error) = window::open(cx, Box::new(fixture.clone()), Box::new(fixture), mode, opening) {
            eprintln!("flashboard: {error:#}");
            cx.quit();
        }
    });
}

fn fail() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}
