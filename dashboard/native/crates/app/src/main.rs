//! `flashboard`: opens Flashboard in a native window.
//!
//! Options: `--theme light|dark` (else `JEV_THEME`, else the system's), `--page
//! usage|chat|agents|settings` (the page it opens on) and `--peek next|<agent id>` (an agent
//! opened in the agents monitor's peek), `--chat conversation|long|empty|streaming|approval`
//! (which of the design's Chat frames the Chat page draws; implies `--sample`), `--provider <name>` (that provider's page on Usage), `--size <w>x<h>` (the window, 1440x900
//! by default).
//! `--sample` shows the design's sample data at the design's moment instead of the live
//! services (for comparing with the frames); `--scenario <name>` picks which of the design's
//! Usage frames it draws (normal, history-failed, stale, error, first-run,
//! elapsed-refreshing, mixed) and implies
//! `--sample`.
//! `--hidden` starts in the tray without a window (the login entry starts it so); without a
//! tray it opens the window anyway. `--tray-window` opens the tray window (360 × 480) instead
//! of the main window.
//!
//! The live app runs once per user: a second launch brings the first one's window forward and
//! exits. It puts the Flashboard mark in the tray, keeps running there when the window is
//! closed (Settings › Startup & tray), and sends desktop notifications for limits and for a
//! chat waiting on you. `--sample` runs are independent of all that (no instance claim, no
//! notifications), so several can run side by side.

use flashboard_agents::domain::agent::AgentId;
use flashboard_agents::interface::screen::Start;
use flashboard_chat::infrastructure::fixture::{ChatScenario, DesignChat};
use std::sync::Arc;

use flashboard_native::instance::{self, Claim};
use flashboard_native::keymap::{Frame, Layer};
use flashboard_native::nav::Page;
use flashboard_native::notify::{self, ChatNotifier};
use flashboard_native::services::Services;
use flashboard_native::tray;
use flashboard_native::window::{self, Opening, Target, DESIGN_SIZE};
use flashboard_settings::domain::page::Page as SettingsPage;
use flashboard_settings::interface::screen::SettingsScreen;
use flashboard_usage::infrastructure::fixture::Scenario;
use jev_usage_core::ipc::ProviderKey;
use waffle::Mode;

const USAGE: &str =
    "usage: flashboard [--sample] [--scenario normal|history-failed|stale|error|first-run|elapsed-refreshing|mixed] [--theme light|dark] [--page usage|chat|agents|settings] [--peek next|<agent id>] [--chat conversation|long|empty|streaming|failed|approval|approval-edit|attach-menu|attach-tray|attach-tray-four|attach-dropping|attach-sent|sessions|session-search|folder-picker|usage-sheet] [--provider <name>] [--settings providers|limits|appearance|startup|keyboard|mcp|skills|permissions|diagnostics, + -detail on a Workspace page or -setup-install|signin|key|ready on providers] [--size <w>x<h>] [--palette <query>|_] [--cheatsheet on] [--platform mac|windows|linux] [--hidden] [--tray-window]";

fn main() {
    let mut mode = std::env::var("JEV_THEME").ok().as_deref().and_then(Mode::parse);
    let mut opening = Opening { page: Page::Chat, agents: Start::Chat, provider: None, settings: None, detail: None, size: DESIGN_SIZE };
    let mut sample: Option<Scenario> = None;
    let mut frame = Frame::default();
    let mut chat: Option<ChatScenario> = None;
    let (mut hidden, mut tray_window) = (false, false);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--sample" => {
                sample.get_or_insert_default();
                continue;
            }
            "--hidden" => {
                hidden = true;
                continue;
            }
            "--tray-window" => {
                tray_window = true;
                continue;
            }
            _ => {}
        }
        let value = args.next().unwrap_or_default();
        match (arg.as_str(), value.as_str()) {
            ("--theme", value) => mode = Mode::parse(value),
            // Design frames of the keyboard model: the palette with a query typed (`_` for none), the
            // cheatsheet, and the keys drawn for another system.
            ("--palette", query) => frame.layer = Some(Layer::Palette(query.trim_start_matches('_').to_owned())),
            ("--cheatsheet", _) => frame.layer = Some(Layer::Cheatsheet),
            ("--platform", name) => frame.platform = Some(command::Platform::parse(name).unwrap_or_else(|| fail())),
            ("--scenario", name) => match Scenario::parse(name) {
                Some(scenario) => sample = Some(scenario),
                None => fail(),
            },
            ("--page", value) => match Page::ALL.into_iter().find(|page| page.label().eq_ignore_ascii_case(value)) {
                Some(page) => opening.page = page,
                None => fail(),
            },
            // An agent in the peek is the agents monitor's rail and peek.
            ("--peek", "next") => (opening.agents, opening.page) = (Start::NextWaiting, Page::Agents),
            ("--peek", id) => match id.parse() {
                Ok(id) => (opening.agents, opening.page) = (Start::Peek(AgentId(id)), Page::Agents),
                Err(_) => fail(),
            },
            ("--chat", name) => match ChatScenario::parse(name) {
                Some(scenario) => {
                    (chat, opening.page) = (Some(scenario), Page::Chat);
                    sample.get_or_insert_default();
                }
                None => fail(),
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
            ("--settings", slug) => {
                let (name, state) = slug.split_once('-').map_or((slug, None), |(name, state)| (name, Some(state)));
                let known = state.map(|state| SettingsScreen::DESIGN_STATES.into_iter().find(|known| *known == state));
                match (SettingsPage::parse(name), known) {
                    (Some(page), None | Some(Some(_))) => {
                        opening.page = Page::Settings;
                        opening.settings = Some(page);
                        opening.detail = known.flatten();
                    }
                    _ => fail(),
                }
            }
            ("--size", value) => match value.split_once('x').map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>())) {
                Some((Ok(w), Ok(h))) if w >= 320.0 && h >= 320.0 => opening.size = (w, h),
                _ => fail(),
            },
            _ => fail(),
        }
    }
    // A second launch only knocks on the first and leaves, before any window or service
    // starts. Its arguments go nowhere.
    let knocks = match sample.is_none().then(instance::claim).flatten() {
        Some(Claim::Second) => return,
        Some(Claim::First(listener)) => Some(listener),
        None => None,
    };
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
        let live = sample.is_none();
        cx.set_global(frame);
        let mut services = match sample {
            Some(scenario) => Services::sample(scenario),
            None => Services::live(&handle).unwrap_or_else(|| Services::sample(Scenario::Normal)),
        };
        if let Some(scenario) = chat {
            services.chat = DesignChat::new(scenario).ports();
        }
        if let Err(error) = window::start(cx, services, mode, opening) {
            eprintln!("flashboard: {error:#}");
            cx.quit();
            return;
        }
        let ports = window::ports(cx);
        let waiting = notify::chat_waiting(cx);
        if let Err(tray::native::TrayUnavailable(why)) = tray::install(cx, ports, waiting, window::on_tray) {
            eprintln!("flashboard: no tray icon ({why})");
        }
        if live {
            follow_knocks(cx, knocks);
            follow_chat(cx);
            sync_login_entry(cx);
        }
        if tray_window {
            window::toggle_tray_window(cx, None);
        } else if !(hidden && tray::installed(cx)) {
            window::show(cx, None);
        }
    });
}

/// Each later launch brings the window forward.
fn follow_knocks(cx: &mut gpui::App, listener: Option<instance::Listener>) {
    let Some(listener) = listener else { return };
    let (knock, mut knocked) = tokio::sync::mpsc::unbounded_channel::<()>();
    listener.serve(move || {
        let _ = knock.send(());
    });
    cx.spawn(async move |cx| {
        while knocked.recv().await.is_some() {
            cx.update(|cx| window::show(cx, None));
        }
    })
    .detach();
}

/// "Claude is waiting for you" while no window is open; a click opens Chat.
fn follow_chat(cx: &mut gpui::App) {
    let ports = window::ports(cx);
    notify::follow(
        cx,
        ChatNotifier {
            sink: Arc::new(jev_usage_io::notifier::NotifyRustSink),
            settings: Box::new(move |_| ports.feed.settings()),
            window_shown: Box::new(window::shown),
            open_chat: Box::new(|cx| window::show(cx, Some(Target::Page(Page::Chat)))),
        },
    );
}

/// The login entry follows the setting and points at this binary (a release build only, so a
/// development build never rewrites the installed app's entry). Off the UI thread: it writes
/// a file or the registry.
fn sync_login_entry(cx: &mut gpui::App) {
    if cfg!(debug_assertions) {
        return;
    }
    let autostart = window::ports(cx).feed.settings().autostart;
    cx.background_executor().spawn(async move { jev_usage_io::autostart::apply(autostart) }).detach();
}

fn fail() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}
