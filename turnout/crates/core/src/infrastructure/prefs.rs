//! The mode, model pick, effort and orchestration that carry over to the next session, kept in
//! the same files as jev-code's, so a choice made in the terminal is Turnout's next default and
//! the other way round.

use std::path::Path;

use engine::prefs::{Flag, Saved};
use jev_embed as engine;

use crate::application::Steer;
use crate::domain::session::{Effort, Mode, Pick};

/// What the last session in either program left, as the window's controls; jev-code's own
/// defaults where nothing was kept (edit, auto routing, automatic effort, orchestration on).
pub fn load(state: &Path) -> Steer {
    from_saved(&Saved::load(state))
}

/// Keep `steer` for the next session in either program. A file that can't be written keeps
/// the old choice; the window still uses the new one.
pub fn keep(state: &Path, steer: &Steer) {
    let _ = engine::prefs::save_mode_with(&engine::prefs::SystemHost, state, mode(steer.mode));
    let _ = engine::prefs::save_pin(state, &pin(&steer.pick));
    let _ = engine::prefs::save_effort(state, effort(steer.effort));
    let _ = engine::prefs::save_flag(state, Flag::Orchestrate, steer.orchestrate);
}

fn from_saved(saved: &Saved) -> Steer {
    Steer {
        mode: match saved.mode {
            Some(engine::Mode::Ask) => Mode::Ask,
            Some(engine::Mode::Plan) => Mode::Plan,
            Some(engine::Mode::Auto) => Mode::Auto,
            Some(engine::Mode::Edit) | None => Mode::Edit,
        },
        pick: match &saved.pin {
            Some(engine::Pin::Provider(p)) => Pick::Provider(p.to_string()),
            Some(engine::Pin::Model(p, model)) => Pick::Model {
                provider: p.to_string(),
                model: model.clone(),
            },
            Some(engine::Pin::Auto) | None => Pick::Auto,
        },
        effort: match saved.effort {
            Some(engine::EffortSetting::Fixed(engine::Effort::Low)) => Effort::Low,
            Some(engine::EffortSetting::Fixed(engine::Effort::Medium)) => Effort::Medium,
            Some(engine::EffortSetting::Fixed(engine::Effort::High)) => Effort::High,
            Some(engine::EffortSetting::Auto | engine::EffortSetting::Default) | None => {
                Effort::Default
            }
        },
        orchestrate: saved.orchestrate.unwrap_or(true),
    }
}

fn mode(mode: Mode) -> engine::Mode {
    match mode {
        Mode::Ask => engine::Mode::Ask,
        Mode::Edit => engine::Mode::Edit,
        Mode::Plan => engine::Mode::Plan,
        Mode::Auto => engine::Mode::Auto,
    }
}

/// The engine's pin for `pick`; a provider jev-code doesn't know routes automatically.
pub fn pin(pick: &Pick) -> engine::Pin {
    match pick {
        Pick::Auto => engine::Pin::Auto,
        Pick::Provider(p) => p.parse().map_or(engine::Pin::Auto, engine::Pin::Provider),
        Pick::Model { provider, model } => provider
            .parse()
            .map_or(engine::Pin::Auto, |p| engine::Pin::Model(p, model.clone())),
    }
}

/// The engine's effort for the window's: "Default" is jev-code's default, automatic effort.
pub fn effort(effort: Effort) -> engine::EffortSetting {
    match effort {
        Effort::Default => engine::EffortSetting::Auto,
        Effort::Low => engine::EffortSetting::Fixed(engine::Effort::Low),
        Effort::Medium => engine::EffortSetting::Fixed(engine::Effort::Medium),
        Effort::High => engine::EffortSetting::Fixed(engine::Effort::High),
    }
}

/// The engine's mode for the window's.
pub fn engine_mode(m: Mode) -> engine::Mode {
    mode(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("turnout-prefs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::create_dir_all(&d);
        d
    }

    #[test]
    fn nothing_kept_starts_where_jev_code_starts() {
        let d = dir("none");
        assert_eq!(
            load(&d),
            Steer {
                mode: Mode::Edit,
                pick: Pick::Auto,
                effort: Effort::Default,
                orchestrate: true,
            }
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_turnout_keeps_is_what_jev_code_reads_and_back() {
        let d = dir("both");
        let steer = Steer {
            mode: Mode::Plan,
            pick: Pick::Model {
                provider: "codex".into(),
                model: "gpt-5.6-sol".into(),
            },
            effort: Effort::High,
            orchestrate: false,
        };
        keep(&d, &steer);
        let saved = Saved::load(&d);
        assert_eq!(saved.mode, Some(engine::Mode::Plan));
        assert_eq!(saved.orchestrate, Some(false));
        assert_eq!(
            saved.effort,
            Some(engine::EffortSetting::Fixed(engine::Effort::High))
        );
        assert_eq!(
            saved.pin.map(|p| p.to_string()).as_deref(),
            Some("codex:gpt-5.6-sol")
        );
        assert_eq!(load(&d), steer);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_choice_made_in_the_terminal_is_turnouts_next_default() {
        let d = dir("terminal");
        let _ = std::fs::write(d.join("model"), "claude");
        let _ = std::fs::write(d.join("effort"), "low");
        let _ = engine::prefs::save_mode_with(&engine::prefs::SystemHost, &d, engine::Mode::Auto);
        let steer = load(&d);
        assert_eq!(steer.mode, Mode::Auto);
        assert_eq!(steer.pick, Pick::Provider("claude".into()));
        assert_eq!(steer.effort, Effort::Low);
        let _ = std::fs::remove_dir_all(&d);
    }
}
