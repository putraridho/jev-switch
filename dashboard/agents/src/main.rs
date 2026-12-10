//! `flashboard-agents`: opens the agents monitor.
//!
//! Options: `--theme light|dark` (else the system's), and `--start chat|next|board|<agent id>`
//! (the screen it opens on). Agents come from the design fixture until the live sources land.

use flashboard_agents::infrastructure::fixture::DesignFixture;
use flashboard_agents::interface::app::{self, Start};
use flashboard_agents::interface::theme::Mode;
use flashboard_agents::domain::agent::AgentId;

fn main() {
    let mut mode = std::env::var("JEV_THEME").ok().as_deref().and_then(Mode::parse);
    let mut start = Start::Chat;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().unwrap_or_default();
        match arg.as_str() {
            "--theme" => mode = Mode::parse(&value),
            "--start" => {
                start = match value.as_str() {
                    "next" => Start::NextWaiting,
                    "board" => Start::Board,
                    other => other.parse().map(|id| Start::Peek(AgentId(id))).unwrap_or(Start::Chat),
                }
            }
            _ => {
                eprintln!("usage: flashboard-agents [--theme light|dark] [--start chat|next|board|<agent id>]");
                std::process::exit(2);
            }
        }
    }
    gpui_platform::application().run(move |cx| {
        let fixture = DesignFixture::new();
        if let Err(error) = app::open(cx, Box::new(fixture.clone()), Box::new(fixture), mode, start) {
            eprintln!("flashboard-agents: {error:#}");
            cx.quit();
        }
    });
}
