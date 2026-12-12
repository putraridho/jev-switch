//! The ranking rule: independent figures first, vendor figures discounted, ties settled by cost,
//! missing evidence never helping.

use super::*;

#[test]
fn an_independent_figure_counts_over_a_vendors_and_the_newest_over_an_older_one() {
    let opus = counted(families_name("claude-opus-5-5"), Benchmark::TerminalBench).unwrap();
    assert_eq!((opus.value, opus.source.origin), (65.15, Origin::Independent), "Vals' run, not Anthropic's 66.4%");
    let carbon = counted(families_name("gemini-4-carbon"), Benchmark::Hallucination).unwrap();
    assert_eq!(carbon.value, 4.0, "December's figure, not October's 11%");
}

fn families_name(id: &str) -> &'static str {
    family_of(id).unwrap().0.name
}

#[test]
fn a_vendor_figure_is_used_only_when_no_independent_one_exists_and_is_discounted() {
    let fable = counted(families_name("claude-fable-5-2"), Benchmark::FrontierSwe).unwrap();
    assert_eq!(fable.source.origin, Origin::Vendor);
    let expected = 0.7 * 100.0 + 0.3 * 100.0 * VENDOR_DISCOUNT;
    assert!(close(score("claude-fable-5-2", Basis::Task(TaskType::HardDebug)), expected));
}

#[test]
fn a_benchmark_without_a_figure_counts_as_zero_so_missing_evidence_never_helps() {
    let neon = score("gemini-4-neon", Basis::Task(TaskType::Security));
    let tb = Benchmark::TerminalBench.normalized(61.62, 65.15);
    assert!(close(neon, 0.35 * 100.0 + 0.35 * tb), "{neon}: Neon has no CyberBench figure");
    assert!(neon < score("claude-opus-5-5", Basis::Task(TaskType::Security)));
}

#[test]
fn elo_scores_are_shares_of_votes_against_the_best() {
    assert!(close(Benchmark::WebDevArena.normalized(1822.0, 1822.0), 100.0));
    assert!(close(Benchmark::WebDevArena.normalized(1422.0, 1822.0), 200.0 / 11.0));
    assert!(close(Benchmark::Hallucination.normalized(52.0, 4.0), 50.0), "48 of the best 96 points");
}

#[test]
fn models_within_the_tie_band_go_cheapest_per_task_first() {
    let review = Basis::Task(TaskType::Review);
    let (argon, opus) = (score("gemini-4-argon", review), score("claude-opus-5-5", review));
    assert!(opus > argon && opus - argon <= predictors(review).tie_band, "{opus} vs {argon}");
    let ranked = rank(&[spec("claude-opus-5-5"), spec("gemini-4-argon")], review, Unmeasured::ByTier);
    assert_eq!(ids(&ranked), ["gemini-4-argon", "claude-opus-5-5"], "Argon costs $7.06 a task, Opus $10.04");
}

#[test]
fn outside_the_tie_band_the_higher_score_wins_whatever_it_costs() {
    let security = Basis::Task(TaskType::Security);
    assert!(score("claude-opus-5-5", security) - score("gemini-4-argon", security) > predictors(security).tie_band);
    let ranked = rank(&[spec("gemini-4-argon"), spec("claude-opus-5-5")], security, Unmeasured::ByTier);
    assert_eq!(ids(&ranked), ["claude-opus-5-5", "gemini-4-argon"]);
}

#[test]
fn ids_of_one_measured_model_tie_and_keep_its_default_effort_first() {
    let ranked = rank(&[spec("gemini-4-neon-xhigh"), spec("gemini-4-neon-high"), spec("gemini-4-neon")], Basis::Task(TaskType::Review), Unmeasured::ByTier);
    assert_eq!(ids(&ranked), ["gemini-4-neon", "gemini-4-neon-high", "gemini-4-neon-xhigh"]);
}

#[test]
fn unmeasured_models_rank_after_every_measured_one_by_tier() {
    let pool = [spec("gemini-4-neon-low"), spec("claude-sonnet-5-5-low"), spec("grok-4.5"), spec("gemini-4-hydrogen")];
    let ranked = rank(&pool, Basis::Task(TaskType::Feature), Unmeasured::ByTier);
    assert_eq!(ids(&ranked), ["gemini-4-hydrogen", "grok-4.5", "gemini-4-neon-low", "claude-sonnet-5-5-low"], "Grok 4.5's 8.59% still counts as measured");
    let kept = rank(&pool, Basis::Situation(Situation::Video), Unmeasured::AsGiven);
    assert_eq!(ids(&kept), ["gemini-4-hydrogen", "gemini-4-neon-low", "claude-sonnet-5-5-low", "grok-4.5"], "a situation keeps the chain's order for the rest");
}

#[test]
fn video_and_long_context_follow_the_measured_models_not_a_provider() {
    let routed: Vec<_> = models().iter().filter(|m| m.routed).collect();
    let video = rank(&routed, Basis::Situation(Situation::Video), Unmeasured::ByTier);
    assert_eq!(video[0].id, "gemini-4-neon", "native video input (independently confirmed) and LVBench 89");
    let opus_at = video.iter().position(|s| s.id == "claude-opus-5-5").unwrap();
    let gpt_at = video.iter().position(|s| s.id == "gpt-6.2-sol").unwrap();
    assert!(gpt_at < opus_at, "GPT-6.2 Sol's LVBench 87.6 beats Opus 5.5, which takes no video");
    let long = rank(&routed, Basis::Situation(Situation::LongContext), Unmeasured::ByTier);
    assert_eq!(ids(&long[..2]), ["gemini-4-neon", "gemini-4-neon-high"], "tied with Carbon on GraphWalks, cheaper per task");
    assert!(long.iter().position(|s| s.provider == Codex) < long.iter().position(|s| s.provider == Claude));
}

#[test]
fn quick_work_treats_good_enough_models_as_tied_and_picks_the_cheapest() {
    let chain = default_chain(TaskType::SimpleEdit, false);
    assert_eq!(chain[0].id, "gpt-6.1-terra");
    let edit = Basis::Task(TaskType::SimpleEdit);
    assert!(score("claude-sonnet-5-5", edit) - score("gpt-6.1-terra", edit) <= predictors(edit).tie_band);
    assert!(score("claude-sonnet-5-5", edit) - score("claude-haiku-5-5", edit) > predictors(edit).tie_band, "Haiku is not good enough");
}

#[test]
fn quick_questions_and_simple_edits_may_use_light_models_and_frontier_work_only_top_ones() {
    assert!(tiers(TaskType::SimpleEdit).contains(&Tier::Light));
    assert!(default_chain(TaskType::Explain, false).iter().any(|s| s.tier == Tier::Light));
    for t in [TaskType::Security, TaskType::HardDebug, TaskType::Review] {
        assert!(default_chain(t, true).iter().all(|s| s.tier == Tier::Top), "{t}");
    }
    assert!(default_chain(TaskType::Security, true).iter().all(|s| s.provider != Grok), "the security rule still holds");
}

#[test]
fn gpt_6_3_astra_outranks_6_2_where_measured_and_waits_for_a_terminal_bench_4_0_run() {
    for task in [TaskType::Review, TaskType::Unclear] {
        let b = Basis::Task(task);
        assert!(score("gpt-6.3-astra", b) > score("gpt-6.2-astra", b), "{task}: Coding Agent Index 55 and Intelligence Index 64");
    }
    let routed: Vec<_> = models().iter().filter(|m| m.routed).collect();
    let video = rank(&routed, Basis::Situation(Situation::Video), Unmeasured::ByTier);
    let first_codex = video.iter().find(|s| s.provider == Codex).unwrap();
    assert_eq!(first_codex.id, "gpt-6.3-astra", "the only Codex model with native video input");
    assert!(measured(spec("gpt-6.3-astra"), Basis::Task(TaskType::HardDebug)).is_none(), "Vals ran it on Terminal-Bench 4.1, not 4.0");
}
