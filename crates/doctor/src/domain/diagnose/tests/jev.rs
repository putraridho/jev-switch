use super::*;

#[test]
fn missing_jev_key_is_not_a_problem_and_skips_reachability() {
    let mut i = inputs(vec![av(Claude, State::Ready)]);
    i.jev_key_present = false;
    i.jev_reachable = None;
    let r = diagnose(&i);
    let c = find(&r, "jev-key");
    assert_eq!(c.severity, Severity::Info, "no key is a valid mode: routing uses local rules");
    assert_eq!(c.fix, vec!["Add JEV_API_KEY=... to ~/.jev-router.env".to_string()]);
    assert!(!has_check(&r, "jev-reachable"));
}

#[test]
fn jev_reachability_table() {
    for (reachable, expect) in [(Some(true), Some(Severity::Ok)), (Some(false), Some(Severity::Warn)), (None, None)] {
        let mut i = inputs(vec![av(Claude, State::Ready)]);
        i.jev_reachable = reachable;
        let r = diagnose(&i);
        assert_eq!(r.checks.iter().find(|c| c.id == "jev-reachable").map(|c| c.severity), expect);
    }
}

#[test]
fn only_beta_providers_ready_warns_with_the_opt_in_and_a_mixed_setup_only_informs() {
    let mut i = inputs(vec![av(Gemini, State::Ready), av(Grok, State::Ready)]);
    i.beta_left_out = vec![DeepSeek, Gemini, Grok];
    let c = find(&diagnose(&i), "beta-left-out").clone();
    assert_eq!(c.severity, Severity::Warn);
    assert_eq!(c.fix[0], "Add JEV_BETA_PROVIDERS=antigravity,grok to ~/.jev-router.env");
    let mut mixed = inputs(vec![av(Claude, State::Ready), av(Gemini, State::Ready)]);
    mixed.beta_left_out = vec![DeepSeek, Gemini, Grok];
    assert_eq!(find(&diagnose(&mixed), "beta-left-out").severity, Severity::Info);
    mixed.beta_left_out = Vec::new();
    assert!(!has_check(&diagnose(&mixed), "beta-left-out"), "all opted in: nothing to say");
}
