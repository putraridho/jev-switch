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

use flashboard_native::bench;
use flashboard_native::instance::{self, Claim};
use flashboard_native::keymap::{Frame, Layer};
use flashboard_native::nav::Page;
use flashboard_native::notify;
use flashboard_native::services::Services;
use flashboard_native::tray;
use flashboard_native::window::{self, Opening, DESIGN_SIZE};
use flashboard_settings::domain::page::Page as SettingsPage;
use flashboard_settings::interface::screen::SettingsScreen;
use flashboard_usage::infrastructure::fixture::Scenario;
use jev_usage_core::ipc::ProviderKey;
use waffle::Mode;

const USAGE: &str =
    "usage: flashboard [--sample] [--scenario normal|history-failed|stale|error|first-run|elapsed-refreshing|mixed] [--theme light|dark] [--page usage|chat|agents|settings] [--peek next|<agent id>] [--chat <sample>] [--worktree branch|menu|new|merge|merge-behind|tools|outline|preview|preview-outside|done|fork|undo|reroute|reroute-open|reroute-kept] [--composer slash|slash-hint|slash-nomatch|slash-running|mention|mention-toobig|context|context-soon|context-full|context-unknown|context-compacting|context-near|compacted|compact-failed|side|dictate|dictate-offer] [--scheduled list|new] [--changes all|commit|uncommitted|pushed|notpushed|clean|noupstream|detached|nobase|merging|headers|huge|toobig|gitmissing|gitfailed|notgit|reading|live:<folder>] [--branch rail|pushed|clean|notgit] [--pr failing|nopr|running|fixing|passed|conflict|merged|signedout] [--pr-open commit|pr|merge] [--comments drafting|sent] [--terminal open] [--pane preview|take-over|files|locked|conflict|live:<address>] [--provider <name>] [--settings providers|limits|appearance|startup|keyboard|mcp|skills|permissions|diagnostics, + -detail on a Workspace page or -setup-install|signin|key|ready on providers] [--size <w>x<h>] [--palette <query>|_] [--cheatsheet on] [--platform mac|windows|linux] [--hidden] [--tray-window] [--quit-confirm] [--bench-frames <n>]";

fn main() {
    quiet_blocking_pool();
    let mut mode = std::env::var("JEV_THEME").ok().as_deref().and_then(Mode::parse);
    let mut opening = Opening { page: Page::Chat, agents: Start::Chat, provider: None, settings: None, detail: None, size: DESIGN_SIZE };
    let mut sample: Option<Scenario> = None;
    let mut frame = Frame::default();
    let mut chat: Option<ChatScenario> = None;
    let mut composer_frame: Option<flashboard_chat::infrastructure::composing_sample::Frame> = None;
    let mut worktree_frame: Option<flashboard_chat::application::worktree::Frame> = None;
    let (mut sheet, mut branch): (Option<(changes::infrastructure::fixture::Sample, changes::domain::scope::Scope)>, Option<changes::infrastructure::fixture::Sample>) = (None, None);
    let mut live_sheet: Option<(String, changes::domain::scope::Scope)> = None;
    let mut terminal_frame: Option<flashboard_native::terminal::Frame> = None;
    let mut pane_frame: Option<flashboard_native::sidepane::Frame> = None;
    let mut comments: Option<changes::interface::sheet::SeedComments> = None;
    let (mut pr, mut pr_open): (Option<changes::infrastructure::publish_fixture::PrSample>, changes::application::publish::Opened) = (None, Default::default());
    let (mut hidden, mut tray_window, mut quit_confirm) = (false, false, false);
    let mut bench_frames: Option<usize> = None;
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
            "--quit-confirm" => {
                quit_confirm = true;
                continue;
            }
            // Check for (or install) a newer release from the terminal, then exit.
            "--check-update" => flashboard_native::updater::run_and_exit(false),
            "--update" | "update" => flashboard_native::updater::run_and_exit(true),
            // Check that this build draws letters with the bundled fonts, then exit.
            "--check-text" => flashboard_native::text_check::run_and_exit(),
            _ => {}
        }
        let value = args.next().unwrap_or_default();
        match (arg.as_str(), value.as_str()) {
            ("--theme", value) => mode = Mode::parse(value),
            ("--zoom", value) => flashboard_native::zoom::force(value.parse().unwrap_or_else(|_| fail())),
            ("--bench-frames", value) => bench_frames = Some(value.parse().unwrap_or_else(|_| fail())),
            // The Changes sheet open over the page at the design's branch: all, commit,
            // uncommitted, pushed or notpushed; `--branch rail|pushed|clean|notgit` picks the
            // branch Chat's rail shows.
            // `live:<folder>[@scope]` reads a real folder with git instead of the design's sample.
            ("--changes", name) if name.starts_with("live:") => {
                let (folder, scope) = name["live:".len()..].split_once('@').unwrap_or((&name["live:".len()..], "all"));
                match changes::infrastructure::fixture::scope(scope) {
                    Some(scope) => live_sheet = Some((folder.to_owned(), scope)),
                    None => fail(),
                }
                sample.get_or_insert_default();
            }
            ("--changes", name) => match changes::infrastructure::fixture::design(name) {
                Some(design) => {
                    sheet = Some(design);
                    sample.get_or_insert_default();
                }
                None => fail(),
            },
            // The Branch block's pull request in one of the design's stages (B1 to B6), and what is
            // open over it (`--pr-open commit|pr|merge`).
            ("--pr", name) => match changes::infrastructure::publish_fixture::PrSample::parse(name) {
                Some(which) => {
                    pr = Some(which);
                    sample.get_or_insert_default();
                }
                None => fail(),
            },
            // The terminal panel open as in the design's frame T1 (`--terminal open`).
            ("--terminal", "open") => {
                terminal_frame = Some(flashboard_native::terminal::Frame::Open);
                sample.get_or_insert_default();
            }
            // The side pane as in the design's frames V1, V2, F1 and F2 (`--pane files`).
            ("--pane", name) => match flashboard_native::sidepane::Frame::parse(name) {
                Some(frame) => {
                    pane_frame = Some(frame);
                    sample.get_or_insert_default();
                }
                None => fail(),
            },
            // Comments on the sheet's diff lines, as the design draws them (`--changes sheet`).
            ("--comments", name) => {
                comments = Some(match name {
                    "drafting" => changes::interface::sheet::SeedComments::Drafting,
                    "sent" => changes::interface::sheet::SeedComments::Sent,
                    _ => fail(),
                })
            }
            ("--pr-open", name) => pr_open = changes::application::publish::Opened::parse(name).unwrap_or_else(|| fail()),
            ("--branch", name) => match changes::infrastructure::fixture::sample(name) {
                Some(which) => {
                    branch = Some(which);
                    sample.get_or_insert_default();
                }
                None => fail(),
            },
            // Design frames of the keyboard model: the palette with a query typed (`_` for none), the
            // cheatsheet, and the keys drawn for another system.
            ("--palette", query) => frame.layer = Some(Layer::Palette(query.trim_start_matches('_').to_owned())),
            ("--cheatsheet", _) => frame.layer = Some(Layer::Cheatsheet),
            ("--scheduled", name) => {
                frame.layer = Some(Layer::Scheduled(match name {
                    "list" => false,
                    "new" => true,
                    _ => fail(),
                }));
                opening.page = Page::Chat;
                sample.get_or_insert_default();
            }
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
            // The design's composer frames: a menu open, the context card, after compacting.
            ("--composer", name) => match flashboard_chat::infrastructure::composing_sample::Frame::parse(name) {
                Some(frame) => {
                    composer_frame = Some(frame);
                    opening.page = Page::Chat;
                    sample.get_or_insert_default();
                }
                None => fail(),
            },
            // The design's worktree, rewind and fork frames (`branch`, `merge`, `preview`, `reroute`, ...).
            ("--worktree", name) => match flashboard_chat::application::worktree::Frame::parse(name) {
                Some(frame) => {
                    worktree_frame = Some(frame);
                    opening.page = Page::Chat;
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
    // A launch from the desktop inherits the system's PATH only: take the login shell's, so
    // the provider CLIs (claude, codex, agy, grok) are found. Still single-threaded here.
    if sample.is_none() {
        // Before any thread starts: no core dumps, umask 022, a panic that names no path.
        jev_usage_io::hardening::apply();
        flashboard_native::crash_log::install();
        jev_usage_io::login_path::adopt();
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
        if let Some(platform) = frame.platform {
            cx.set_global(waffle::keytext::MacKeys(platform.is_mac()));
        }
        cx.set_global(frame);
        if let Some(seed) = comments {
            cx.set_global(seed);
        }
        // Shells: a sample run draws the design's screens; a live one starts the real thing.
        if live {
            cx.set_global(flashboard_native::terminal::Spawning(Arc::new(terminal::infrastructure::pty::PtySpawner)));
        } else {
            cx.set_global(flashboard_native::terminal::Spawning(Arc::new(terminal::infrastructure::fixture::DesignShells)));
        }
        if let Some(frame) = terminal_frame {
            cx.set_global(frame);
        }
        // The side pane: the design's page and folder in a sample run, the disk in a live one.
        cx.set_global(match (&pane_frame, live) {
            (_, true) => flashboard_native::sidepane::Sources::live(),
            (Some(flashboard_native::sidepane::Frame::Live(_)), false) => flashboard_native::sidepane::Sources::sample_folder_live_page(),
            _ => flashboard_native::sidepane::Sources::sample(),
        });
        if let Some(frame) = pane_frame {
            cx.set_global(frame);
        }
        let mut services = match sample {
            Some(scenario) => Services::sample(scenario),
            None => Services::live(&handle).unwrap_or_else(|| Services::sample(Scenario::Normal)),
        };
        if let Some(which) = branch {
            services.changes = changes::infrastructure::fixture::ports(which, "~/src/jev-switch");
        }
        if let Some(which) = pr {
            let mut publish = changes::infrastructure::publish_fixture::ports(which);
            publish.opened = pr_open;
            services.changes = services.changes.clone().with_publish(publish);
        }
        if let Some((which, scope)) = sheet {
            let ports = changes::infrastructure::fixture::ports(which, "~/src/jev-switch");
            services.first_sheet = Some(changes::interface::sheet::OpenChanges { ports, opening: changes::interface::sheet::Opening { scope, file: (which == changes::infrastructure::fixture::Sample::Sheet).then(|| "crates/approval/src/domain/permission_rule.rs".to_owned()) } });
        }
        if let Some((folder, scope)) = live_sheet {
            let ports = changes::infrastructure::live::ports(folder, changes::application::ports::SessionLabel { title: "Review".into(), provider: "Claude".into() });
            services.first_sheet = Some(changes::interface::sheet::OpenChanges { ports, opening: changes::interface::sheet::Opening { scope, file: None } });
        }
        if let Some(scenario) = chat {
            services.chat = DesignChat::new(scenario).ports();
        }
        if let Some(frame) = worktree_frame {
            services.chat = DesignChat::for_frame(frame).ports();
        }
        if let Some(frame) = composer_frame {
            let scenario = chat.unwrap_or(if frame.working() { ChatScenario::Streaming } else { ChatScenario::Conversation });
            let base = DesignChat::new(scenario);
            services.chat = match frame.transcript() {
                Some(transcript) => base.with_transcript(transcript),
                None => base,
            }
            .ports();
            services.chat.composing = frame.composing();
        }
        let phone = services.phone.take();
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
            flashboard_native::exit::follow(cx, &handle);
            flashboard_native::appearance::follow(cx, window::ports(cx));
            flashboard_native::zoom::follow(cx, window::ports(cx));
            flashboard_native::keymap::greet(cx);
            jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::Started);
            follow_knocks(cx, knocks);
            follow_agents(cx);
            if let Some(phone) = phone {
                flashboard_native::phone::follow(cx, phone, &window::agents(cx), window::ports(cx));
            }
            sync_login_entry(cx);
        }
        #[cfg(feature = "probe")]
        flashboard_native::probe::start(cx);
        if quit_confirm {
            // The design's frame: Claude working on the dark-mode toggle.
            let turn = tray::quit::Turn { provider: "Claude".to_owned(), title: "Dark-mode toggle in Settings".to_owned() };
            if let Some(prompt) = tray::quit::prompt(&[turn]) {
                window::open_quit_confirm(cx, prompt, mode);
            }
        } else if tray_window {
            window::toggle_tray_window(cx, None);
        } else if !(hidden && tray::installed(cx)) {
            window::show(cx, None);
        }
        // The frame probe: draw this many frames as fast as possible, print p50/p95, quit.
        if let Some(frames) = bench_frames {
            bench::run(cx, frames);
        }
    });
    // A blocking task (a CLI read) must not keep the process alive after quit: give the
    // services' runtime two seconds, then leave.
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
}

/// Each later launch brings the window forward; once quitting begins, the claim is given up,
/// so a launch made while this one shuts down opens its own window.
fn follow_knocks(cx: &mut gpui::App, listener: Option<instance::Listener>) {
    let Some(listener) = listener else { return };
    let release = listener.release();
    cx.on_app_quit(move |_| {
        release.release();
        async {}
    })
    .detach();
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

/// The dock or taskbar badge follows how many agents wait on the person, and an agent that
/// starts waiting or finishes while no window shows is announced; a click opens it.
fn follow_agents(cx: &mut gpui::App) {
    let ports = window::ports(cx);
    let agents = window::agents(cx);
    notify::follow_agents(
        cx,
        &agents,
        notify::AgentAlerts {
            sink: notify::desktop::system(),
            badge: tray::badge::system(),
            settings: Box::new(move |_| ports.feed.settings()),
            window_shown: Box::new(window::shown),
            open_agent: Box::new(window::open_agent),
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

/// GPUI's D-Bus and portal clients run their file and process work on the `blocking` crate's
/// shared pool, and every thread of that pool wakes twice a second for as long as the app runs
/// (it never lets a thread under the limit stop). One thread is all this app asks of it, and
/// one is two wakeups a second fewer than the default of up to 500. Before any thread starts.
fn quiet_blocking_pool() {
    const VAR: &str = "BLOCKING_MAX_THREADS";
    if std::env::var_os(VAR).is_none() {
        std::env::set_var(VAR, "1");
    }
}

fn fail() -> ! {
    let samples: Vec<&str> = ChatScenario::ALL.iter().map(|(_, name)| *name).collect();
    eprintln!("{USAGE}\n  <sample>: {}", samples.join("|"));
    std::process::exit(2);
}
