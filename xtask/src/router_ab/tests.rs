use super::check::judge;
use super::report::render;
use super::row::Row;
use super::stats::{sign_test, wilson};
use super::turn::parse;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_named_test_passes_only_when_libtest_says_ok() {
    let out = "running 2 tests\ntest domain::tests::a_thing ... ok\ntest other::b_thing ... FAILED\n";
    assert!(judge(out, &names(&["a_thing"])).passed);
    let failed = judge(out, &names(&["a_thing", "b_thing"]));
    assert_eq!((failed.passed, failed.why.as_str()), (false, "b_thing: FAILED"));
    assert_eq!(judge(out, &names(&["c_thing"])).why, "c_thing did not run");
    assert_eq!(judge("test x::thing_two ... ok\n", &names(&["two"])).why, "two did not run", "a name matches a whole path segment only");
}

#[test]
fn the_last_json_line_is_the_report() {
    let out = "progress\n{\"status\":\"answered\",\"exit_code\":0,\"answer\":\"x\",\"message\":\"\",\"provider\":\"claude\",\"model\":\"claude-sonnet-5-5\",\"attempts\":1,\"elapsed_ms\":1200,\"usage\":{\"input_tokens\":10,\"cached_input_tokens\":4,\"output_tokens\":2},\"files\":[]}\n";
    let report = parse(out);
    assert_eq!((report.status.as_str(), report.model.as_deref(), report.attempts), ("answered", Some("claude-sonnet-5-5"), 1));
    assert_eq!(report.usage.and_then(|u| u.cached_input_tokens), Some(4));
    assert_eq!(parse("nothing here").status, "no_report");
}

#[test]
fn intervals_and_the_sign_test_match_known_values() {
    let (lo, hi) = wilson(8, 10);
    assert!((lo - 0.490).abs() < 0.005 && (hi - 0.943).abs() < 0.005, "{lo} {hi}");
    assert_eq!(wilson(0, 0), (0.0, 1.0));
    assert!((sign_test(0, 6) - 0.03125).abs() < 1e-9);
    assert!((sign_test(1, 5) - 0.21875).abs() < 1e-9);
    assert_eq!(sign_test(0, 0), 1.0);
}

fn row(arm: &str, task: &str, passed: bool) -> Row {
    Row {
        arm: arm.into(),
        task: task.into(),
        kind: "feature".into(),
        rep: 1,
        status: "answered".into(),
        provider: Some("claude".into()),
        model: Some("m".into()),
        attempts: 1,
        elapsed_s: 60.0,
        input_tokens: Some(1000),
        cached_input_tokens: Some(400),
        output_tokens: Some(50),
        changed: true,
        passed,
        why: String::new(),
    }
}

#[test]
fn the_report_pairs_tasks_and_refuses_a_winner_on_few_of_them() {
    let rows = vec![row("sonnet", "a", true), row("auto", "a", true), row("sonnet", "b", false), row("auto", "b", true)];
    let text = render(&rows, None);
    assert!(text.contains("| sonnet | 1/2 (50%)"), "{text}");
    assert!(text.contains("both pass 1, only sonnet 0, only auto 1, neither 0. too few paired tasks"), "{text}");
    assert!(text.contains("| 0.6k |"), "fresh input leaves the cached share out: {text}");
}
