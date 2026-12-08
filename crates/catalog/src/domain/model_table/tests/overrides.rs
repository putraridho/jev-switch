use super::*;

fn chains(entries: &[(&str, &[&str])]) -> Overrides {
    Overrides::from_raw(entries.iter().map(|(task, refs)| (task.to_string(), RawChain::of(refs))).collect())
}

#[test]
fn overrides_cannot_route_security_to_deepseek() {
    let o = chains(&[("security", &["deepseek:deepseek-v4-pro", "grok:grok-4.7", "claude:claude-opus-5-5"])]);
    let chain = chain_with(TaskType::Security, true, &o);
    assert_eq!(chain.iter().map(|s| s.id).collect::<Vec<_>>(), ["claude-opus-5-5"]);
}

#[test]
fn overrides_replace_defaults_and_report_unknowns() {
    let raw: Vec<(String, RawChain)> = vec![
        ("feature".into(), RawChain::of(&["claude:claude-haiku-5-5", "claude:nope", "bogus:x", "grok-4.7"])),
        ("weird".into(), RawChain::of(&["claude:claude-opus-5-5"])),
        ("docs".into(), RawChain::NotAList),
    ];
    let o = Overrides::from_raw(raw);
    assert_eq!(o.notes.len(), 5, "{:?}", o.notes);
    let chain = chain_with(TaskType::Feature, false, &o);
    assert_eq!(chain.iter().map(|s| s.id).collect::<Vec<_>>(), ["claude-haiku-5-5"]);
    assert_eq!(chain_with(TaskType::Review, false, &o), default_chain(TaskType::Review, false));
}

#[test]
fn a_users_chain_keeps_its_own_order_whatever_the_evidence_says() {
    let o = chains(&[("feature", &["deepseek:deepseek-flash", "claude:claude-sonnet-5-5"])]);
    let chain = chain_with(TaskType::Feature, false, &o);
    assert_eq!(chain.iter().map(|s| s.id).collect::<Vec<_>>(), ["deepseek-flash", "claude-sonnet-5-5"]);
    assert_eq!(default_chain(TaskType::Feature, false)[0].id, "claude-sonnet-5-5");
}

fn providers_in(chain: &[&'static ModelSpec]) -> std::collections::BTreeSet<ProviderId> {
    chain.iter().map(|s| s.provider).collect()
}

#[test]
fn without_beta_opt_in_automatic_routing_stays_on_verified_providers() {
    let o = Overrides::default();
    for task in TaskType::ALL {
        let used = providers_in(&chain_with(task, true, &o));
        assert!(used.iter().all(|p| p.verification() == Verification::Verified), "{task}: {used:?}");
        assert_eq!(chain_with(task, true, &o), default_chain(task, true), "{task}");
    }
}

#[test]
fn beta_opt_in_admits_only_the_named_providers() {
    let o = Overrides::default().with_beta(Some(" grok , nope,deepseek,grok"));
    assert_eq!(o.notes.len(), 1, "{:?}", o.notes);
    assert!(o.notes[0].contains("JEV_BETA_PROVIDERS") && o.notes[0].contains("nope"), "{:?}", o.notes);
    let used: std::collections::BTreeSet<_> = TaskType::ALL.iter().flat_map(|&t| providers_in(&chain_with(t, true, &o))).collect();
    assert!(used.contains(&Grok) && used.contains(&DeepSeek), "{used:?}");
    assert!(o.auto_routes(Claude) && o.auto_routes(Codex) && o.auto_routes(Gemini) && o.auto_routes(Grok) && o.auto_routes(DeepSeek));
}

#[test]
fn beta_opt_in_all_admits_every_beta_provider_and_keeps_the_hard_filters() {
    let o = Overrides::default().with_beta(Some("ALL"));
    assert!(o.notes.is_empty(), "{:?}", o.notes);
    assert!([DeepSeek, Gemini, Grok].iter().all(|&p| o.auto_routes(p)));
    let security = providers_in(&chain_with(TaskType::Security, true, &o));
    assert!(!security.contains(&DeepSeek) && !security.contains(&Grok), "{security:?}");
    assert_eq!(chain_with(TaskType::Review, false, &o)[0].id, "gemini-4-argon", "evidence decides once Gemini is in");
}

#[test]
fn an_empty_beta_setting_changes_nothing() {
    for setting in [None, Some(""), Some("  "), Some(" , ")] {
        let o = Overrides::default().with_beta(setting);
        assert!(o.notes.is_empty() && !o.auto_routes(Grok) && o.auto_routes(Gemini), "{setting:?}");
    }
}
