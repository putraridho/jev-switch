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
fn gemini_neon_comes_before_argon_in_the_frontier_chains() {
    let neon = find(Gemini, "gemini-4-neon").expect("neon is catalogued");
    assert_eq!(neon.tier, Tier::Top);
    assert!(!neon.very_hard_only);
    for task in [TaskType::Security, TaskType::HardDebug, TaskType::Review] {
        let ids: Vec<_> = default_chain(task, false).iter().map(|s| s.id).collect();
        let at = |id: &str| ids.iter().position(|i| *i == id);
        let (neon_at, argon_at) = (at("gemini-4-neon"), at("gemini-4-argon"));
        assert!(neon_at.is_some() && argon_at.is_some(), "{task}");
        assert!(neon_at < argon_at, "{task}");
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
    assert_eq!(hard[0].id, "gpt-6-astra");
    assert!(default_chain(TaskType::HardDebug, false).iter().all(|s| s.id != "gpt-6-astra"));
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
fn all_five_providers_have_verified_models_in_catalog_and_chains() {
    for (p, id) in [
        (Claude, "claude-opus-5-5"),
        (Codex, "gpt-6.2-sol"),
        (Gemini, "gemini-4-neon-high"),
        (Gemini, "gemini-4-hydrogen-low"),
        (Gemini, "gemini-pro-orchestrator"),
        (Gemini, "claude-opus-5-5-high"),
        (DeepSeek, "deepseek-v4-pro"),
        (Grok, "grok-4.7"),
        (Grok, "grok-4.6"),
        (Grok, "grok-4.5"),
    ] {
        assert!(find(p, id).is_some(), "missing {p}:{id}");
        assert!(
            TaskType::ALL.iter().any(|&t| default_chain(t, false).iter().any(|s| s.provider == p && s.id == id)),
            "{p}:{id} is not reachable in any default chain"
        );
    }
}
