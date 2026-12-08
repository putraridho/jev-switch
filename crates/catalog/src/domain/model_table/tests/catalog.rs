use super::*;

#[test]
fn model_ids_are_unique_and_chains_resolve() {
    let mut ids: Vec<_> = models().iter().map(|m| m.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), models().len());
    for t in TaskType::ALL {
        for vh in [false, true] {
            assert!(!default_chain(t, vh).is_empty(), "{t} very_hard={vh}");
        }
    }
}

#[test]
fn default_chains_put_every_measured_model_before_any_unmeasured_one() {
    use crate::domain::evidence::{measured, tiers, Basis};
    for t in TaskType::ALL {
        for vh in [false, true] {
            let chain = default_chain(t, vh);
            let first_unmeasured = chain.iter().position(|s| measured(s, Basis::Task(t)).is_none()).unwrap_or(chain.len());
            assert!(chain[first_unmeasured..].iter().all(|s| measured(s, Basis::Task(t)).is_none()), "{t} very_hard={vh}");
            assert!(chain[first_unmeasured..].windows(2).all(|w| w[0].tier >= w[1].tier), "{t}: unmeasured models go by tier");
            assert!(chain.iter().all(|s| tiers(t).contains(&s.tier) && s.routed), "{t}");
        }
    }
}

#[test]
fn the_evidence_picks_each_tasks_first_choice() {
    let first = |t, vh| default_chain(t, vh)[0].id;
    assert_eq!(first(TaskType::Feature, false), "claude-sonnet-5-5", "best Coding Agent Index and Terminal-Bench of the everyday models");
    assert_eq!(first(TaskType::Frontend, false), "claude-sonnet-5-5", "best WebDev Arena of the everyday models");
    assert_eq!(first(TaskType::Unclear, false), "claude-sonnet-5-5");
    assert_eq!(first(TaskType::HardDebug, false), "claude-opus-5-5", "Terminal-Bench 65.15% and FrontierSWE 62.3%");
    assert_eq!(first(TaskType::Security, false), "claude-opus-5-5", "3 points ahead of Argon, outside the tie band");
    assert_eq!(first(TaskType::Review, false), "claude-opus-5-5", "Argon ties it but is beta/opt-in");
    assert_eq!(first(TaskType::Docs, false), "claude-sonnet-5-5", "Hydrogen ties it but is beta/opt-in");
    for t in [TaskType::Explain, TaskType::CurrentInfo, TaskType::SimpleEdit] {
        assert_eq!(first(t, false), "gpt-6.1-terra", "{t}: good enough and cheapest per task");
    }
}
#[test]
fn older_claude_models_are_listed_after_the_current_ones_and_never_routed_by_default() {
    const OLDER: [&str; 9] = [
        "claude-fable-5-1",
        "claude-fable-5",
        "claude-opus-5",
        "claude-opus-4-8",
        "claude-opus-4-7",
        "claude-opus-4-6",
        "claude-sonnet-5",
        "claude-sonnet-4-6",
        "claude-haiku-4-5",
    ];
    let claude: Vec<_> = models().iter().filter(|m| m.provider == Claude).map(|m| m.id).collect();
    for family in ["opus", "sonnet", "haiku", "fable"] {
        let first = claude.iter().find(|id| id.split('-').any(|part| part == family)).unwrap();
        assert!(!OLDER.contains(first), "`{family}` must resolve to the current model, got {first}");
    }
    for t in TaskType::ALL {
        for vh in [false, true] {
            assert!(default_chain(t, vh).iter().all(|s| !OLDER.contains(&s.id)), "{t} very_hard={vh}");
        }
    }
    assert_eq!(find(Claude, "claude-haiku-4-5").map(|m| m.context_tokens), Some(200_000));
}

#[test]
fn task_type_round_trips() {
    for t in TaskType::ALL {
        assert_eq!(t.as_str().parse::<TaskType>().unwrap(), t);
    }
    assert!("nope".parse::<TaskType>().is_err());
}

#[test]
fn very_hard_only_models_need_very_hard() {
    for t in TaskType::ALL {
        assert!(default_chain(t, false).iter().all(|s| !s.very_hard_only));
    }
    let hard = default_chain(TaskType::HardDebug, true);
    assert_eq!(hard[0].id, "claude-fable-5-2", "Terminal-Bench 65.15%, tied with Opus 5.5, and the best FrontierSWE");
    assert!(hard.iter().any(|s| s.id == "gpt-6-astra"));
    assert!(default_chain(TaskType::HardDebug, false).iter().all(|s| s.id != "gpt-6-astra" && s.id != "claude-fable-5-2"));
}

#[test]
fn allowed_for_blocks_security_on_deepseek_and_grok_for_every_task() {
    for spec in models() {
        for t in TaskType::ALL {
            let blocked = t == TaskType::Security && matches!(spec.provider, DeepSeek | Grok);
            assert_eq!(allowed_for(t, spec), !blocked, "{t} {}", spec.id);
        }
    }
    for t in TaskType::ALL {
        for vh in [false, true] {
            for s in default_chain(t, vh) {
                assert!(allowed_for(t, s));
            }
        }
    }
}

#[test]
fn verified_providers_are_in_default_chains_and_beta_providers_are_not() {
    for (p, id) in [
        (Claude, "claude-opus-5-5"),
        (Codex, "gpt-6.2-sol"),
    ] {
        assert!(find(p, id).is_some(), "missing {p}:{id}");
        assert!(
            TaskType::ALL.iter().any(|&t| default_chain(t, false).iter().any(|s| s.provider == p && s.id == id)),
            "{p}:{id} is not reachable in any default chain"
        );
    }
    for (p, id) in [
        (DeepSeek, "deepseek-v4-pro"),
        (Gemini, "gemini-4-neon-high"),
        (Gemini, "gemini-4-hydrogen-low"),
        (Gemini, "gemini-pro-orchestrator"),
        (Gemini, "claude-opus-5-5-high"),
        (Grok, "grok-4.7"),
        (Grok, "grok-4.6"),
        (Grok, "grok-4.5"),
    ] {
        assert!(find(p, id).is_some(), "missing {p}:{id}");
        assert!(
            TaskType::ALL.iter().all(|&t| default_chain(t, false).iter().all(|s| s.provider != p)),
            "{p}:{id} is auto-selected in a default chain despite being beta/opt-in"
        );
    }
}
