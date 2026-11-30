//! Owns how a run is set up: the Jev client, the provider probe and the engine. Must not run a turn.

use std::io::IsTerminal;
use std::path::PathBuf;
use crate::cli_args::Args;
use crate::command as commands;
use crate::console::terminal_ui::Console;
use jev_shared::infrastructure::env_file as envfile;
use jev_shared::infrastructure::jsonl_log as log;
use jev_approval::domain::mode;
use jev_orchestration::domain::orchestration_gate as orchestrate;
use jev_orchestration::domain::orchestration_gate::Setup;
use crate::app::preferences::Saved;
use jev_providers::domain::probe_source::ProbeSource;
use jev_providers::infrastructure::probe_cache as probecache;
use jev_providers::application::provider_registry::{ProbeCache, Runtime};
use jev_judgment::application::judge::Router;
use jev_judgment::domain::thresholds::CODE_STRONG_THRESHOLD;
use jev_turn::application::engine::Engine;
use jev_judgment::infrastructure::typesafe_http::TypeSafe;
use crate::render as uifmt;
use crate::render::Style;

/// How long the check after a turn may run before it counts as not checked.
const VERIFY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

// ------------------------------------------------------------------------ setup

/// The Jev client, or the message that says how to get a key.
pub(super) fn jev_client(style: Style) -> Result<TypeSafe, String> {
    TypeSafe::from_env().map_err(|_| {
        let steps = [
            "Add JEV_API_KEY=... to ~/.jev-router.env (copy .jev-router.env.example and `chmod 600` it)".to_string(),
            "Or export JEV_API_KEY (or TYPESAFE_API_KEY) in your shell".to_string(),
            "Then check everything with `jev-code doctor`".to_string(),
        ];
        uifmt::problem_block("No Jev key found", &["jev-code asks Jev to judge each task, so it needs a key.".to_string()], &steps, style)
    })
}

/// Whether the provider probe may reuse the last run's answer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ProbeMode {
    /// Sessions and one-shot turns: a fresh cached answer is used at once and checked in the
    /// background, so the prompt never waits for the provider CLIs.
    Cached,
    /// `doctor` reports what is true now.
    Live,
}

/// The probe cache of this machine, unless the user turned it off.
pub(super) fn probe_cache() -> Option<ProbeCache> {
    if probecache::disabled(envfile::lookup("JEV_PROBE_CACHE").as_deref()) {
        return None;
    }
    Some(ProbeCache { path: probecache::default_path()?, fingerprint: probecache::fingerprint(&|name| envfile::lookup(name)) })
}

/// Probe the providers, with a one-line notice on a terminal when it has to ask the CLIs
/// (that can take seconds); a cached answer needs no notice.
pub(super) async fn start_runtime(console: &Console, mode: ProbeMode) -> (Runtime, ProbeSource) {
    let cache = (mode == ProbeMode::Cached).then(probe_cache).flatten();
    let warm = cache.as_ref().is_some_and(|c| probecache::load(&c.path, log::now_ms(), c.fingerprint).is_some());
    let live = !warm && console.err_style().enabled && std::io::stderr().is_terminal();
    if live {
        eprint!("{}", console.err_style().dim("checking providers..."));
    }
    let started = Runtime::start_cached(cache, std::sync::Arc::new(jev_providers::infrastructure::probe_facts::SystemProbes)).await;
    if live {
        eprint!("{}", uifmt::clear_line());
    }
    started
}

/// Settings come from the environment or `~/.jev-router.env`, like every other setting.
/// `can_ask`: the console can put an approval question to a person
/// ([`Console::can_ask`]); otherwise the CLIs run without the host prompt protocol.
/// `session`: what the last session left (`/mode`, `/model`, `/effort`, `/verify`,
/// `/orchestrate`, `/provider`, `/thinking`) for an interactive session; a one-shot run
/// nobody can answer passes `None` and starts from the flags and the environment alone.
pub(super) fn engine_for(args: &Args, runtime: Runtime, router: Router, dir: PathBuf, can_ask: bool, session: Option<Saved>) -> Engine {
    let is_session = session.is_some();
    let saved = session.unwrap_or_default();
    let mut runtime = runtime;
    runtime.attach_project(&dir);
    let mode = mode::start(args.mode, saved.mode, envfile::lookup("CODE_PERMISSION_MODE").as_deref());
    let routing = saved.routing.unwrap_or_else(|| commands::typo::routing_enabled(envfile::lookup("JEV_PROVIDERS").as_deref()));
    let orchestrate = orchestrate::start(saved.orchestrate, envfile::lookup("JEV_ORCHESTRATE").as_deref(), is_session);
    let verify = saved.verify.clone().unwrap_or_else(|| jev_turn::domain::verify_mode::VerifyMode::from_env(envfile::lookup("JEV_VERIFY").as_deref()));
    let hooks = std::sync::Arc::new(jev_approval::application::extension_hooks::Hooks::load(&jev_approval::application::extensions::Places::from_env(&dir)));
    // The check after a turn is a quick one, so it gets a short timeout.
    let checks = std::sync::Arc::new(jev_orchestration::infrastructure::worker_check::ProjectChecks { timeout: VERIFY_TIMEOUT });
    let mut engine = Engine::new(runtime, router, dir, jev_turn::infrastructure::engine_adapters::real())
        .with_working_tree(std::sync::Arc::new(jev_changes::infrastructure::git_tree::GitWorkingTree))
        .with_backend_factory(Box::new(jev_providers::infrastructure::backend_factory::run_backends(can_ask)))
        .with_enabled(routing)
        .with_mode(mode)
        .with_orchestrate(orchestrate)
        .with_verify(verify, Some(checks.clone()), Some(checks))
        .with_outcomes(
            jev_turn::domain::outcomes::Outcomes::from_entries(&log::state_dir().map(|d| jev_turn::infrastructure::audit::read(&jev_turn::infrastructure::audit::path_in(&d))).unwrap_or_default()),
            jev_orchestration::domain::orchestration_gate::env_choice(envfile::lookup("JEV_LEARNED_ROUTING").as_deref()) != Some(false),
        )
        .with_orch_setup(
            Setup::detect(jev_shared::infrastructure::jsonl_log::state_dir(), envfile::lookup("JEV_DELEGATE_BIN"), std::env::current_exe().ok().as_deref(), &|p| p.is_file())
                .map(|s| s.with_gate(jev_orchestration::infrastructure::gate_settings::from_env())),
        )
        .with_hooks(hooks)
        .with_downgrade_after(envfile::lookup_f64("DOWNGRADE_AFTER", 2.0) as u32);
    if let Some(pin) = args.pin.as_ref().or(saved.pin.as_ref()) {
        engine.set_pin(pin.clone());
    }
    if let Some(effort) = saved.effort {
        engine.set_effort(effort);
    }
    engine
}

pub(super) fn router_for(ts: TypeSafe) -> Router {
    // The strong threshold only matters with routing off (the Claude-only tier rule).
    Router::new(ts, 1.0).with_jev_timeout_from(&jev_shared::infrastructure::system_host::SystemHost).with_strong_threshold(envfile::lookup_f64("CODE_STRONG_THRESHOLD", CODE_STRONG_THRESHOLD))
}
