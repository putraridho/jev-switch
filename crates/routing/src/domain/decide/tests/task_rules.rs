//! The task type: the hard security rule and the no-Jev fallback.

use super::*;

#[test]
fn security_rule_beats_jevs_task_type() {
    let strong = Signals { security_keywords: Security::Strong, ..sig(TaskType::Docs) };
    let by_p = Signals { security_p: 0.9, ..sig(TaskType::Docs) };
    let weak_edit = Signals { security_keywords: Security::Weak, edit_p: 0.6, ..sig(TaskType::Docs) };
    let weak_no_edit = Signals { security_keywords: Security::Weak, edit_p: 0.1, ..sig(TaskType::Docs) };
    let f = Fixture::new(&PROVIDERS);
    for (s, security) in [(strong, true), (by_p, true), (weak_edit, true), (weak_no_edit, false)] {
        let d = f.run(&mut RoutingState::default(), Some(&s), NEW_TASK_WORDS).unwrap();
        assert_eq!(d.task == TaskType::Security, security, "{s:?}");
        if security {
            assert!(d.reason.contains("security rule"), "{}", d.reason);
            assert!(allowed_for(TaskType::Security, d.spec));
        }
    }
}

#[test]
fn security_with_only_deepseek_or_grok_is_nothing_usable() {
    let s = Signals { security_keywords: Security::Strong, ..sig(TaskType::Feature) };
    for provs in [vec![DeepSeek], vec![Grok], vec![DeepSeek, Grok]] {
        let f = Fixture::new(&provs);
        assert_eq!(
            f.run(&mut RoutingState::default(), Some(&s), 20).unwrap_err(),
            NoRoute::NothingUsable { task: TaskType::Security }
        );
    }
}

#[test]
fn no_signals_stays_on_the_current_model_if_usable() {
    let mut f = Fixture::new(&PROVIDERS);
    f.overrides = Overrides::default().with_beta(Some("deepseek"));
    let mut st = on("deepseek-flash");
    let d = f.run(&mut st, None, 3).unwrap();
    assert_eq!((d.spec.id, d.switched_provider, d.task), ("deepseek-flash", false, TaskType::Unclear));
    let d = f.run(&mut RoutingState::default(), None, 3).unwrap();
    assert_eq!(d.spec.id, "claude-sonnet-5-5");
    let f = Fixture::new(&[Codex]);
    let d = f.run(&mut on("deepseek-flash"), None, 3).unwrap();
    assert_eq!(d.spec.id, "gpt-6.1-terra");
    assert!(d.switched_provider);
}

#[test]
fn dropped_tier_comes_from_the_pick() {
    let f = Fixture::new(&[Claude]);
    assert!(!f.run(&mut RoutingState::default(), Some(&sig(TaskType::Explain)), 20).unwrap().dropped_tier);
    let mut f = Fixture::new(&[Gemini]);
    f.overrides = Overrides::default().with_beta(Some("gemini"));
    f.usable = Usable::new([(Gemini, "gemini-3.8-flash")]);
    assert!(f.run(&mut RoutingState::default(), Some(&sig(TaskType::Explain)), 20).unwrap().dropped_tier);
}

#[test]
fn a_pin_reaches_a_beta_provider_that_automatic_routing_leaves_out() {
    let mut f = Fixture::new(&[Claude, Gemini]);
    let auto = f.run(&mut RoutingState::default(), Some(&sig(TaskType::Review)), NEW_TASK_WORDS).unwrap();
    assert_ne!(auto.spec.provider, Gemini, "Gemini is beta and not opted in: {}", auto.reason);
    f.pin = Pin::Provider(Gemini);
    let pinned = f.run(&mut RoutingState::default(), Some(&sig(TaskType::Review)), NEW_TASK_WORDS).unwrap();
    assert_eq!(pinned.spec.provider, Gemini, "{}", pinned.reason);
}

#[test]
fn a_beta_model_left_over_from_a_pin_is_not_kept_by_automatic_routing() {
    let mut f = Fixture::new(&[Claude, Gemini]);
    for signals in [None, Some(sig(TaskType::Feature))] {
        let d = f.run(&mut on("gemini-4-neon"), signals.as_ref(), 3).unwrap();
        assert_eq!(d.spec.provider, Claude, "{signals:?}: {}", d.reason);
        assert!(d.reason.contains("gemini-4-neon is beta"), "{}", d.reason);
    }
    f.overrides = Overrides::default().with_beta(Some("antigravity"));
    let d = f.run(&mut on("gemini-4-neon"), None, 3).unwrap();
    assert_eq!(d.spec.id, "gemini-4-neon", "opted in, so the current model may stay: {}", d.reason);
}
