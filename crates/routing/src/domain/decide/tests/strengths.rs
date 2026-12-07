//! Antigravity's strengths: reviews and quick questions in its chains, and a video or a long
//! context putting its models first.

use super::*;
use crate::domain::decide::strengths::{LONG_CONTEXT_TOKENS, mentions_video};

#[test]
fn reviews_and_quick_questions_start_on_antigravity() {
    let f = Fixture::new(&PROVIDERS);
    for task in [TaskType::Review, TaskType::Explain] {
        let d = f.run(&mut RoutingState::default(), Some(&sig(task)), NEW_TASK_WORDS).unwrap();
        assert_eq!(d.spec.provider, Gemini, "{task:?}: {}", d.reason);
    }
}

#[test]
fn a_video_puts_antigravity_first_even_over_a_warm_model() {
    let mut f = Fixture::new(&PROVIDERS);
    f.video = true;
    let mut st = on("claude-sonnet-5-5");
    let d = f.run(&mut st, Some(&sig(TaskType::Feature)), 5).unwrap();
    assert_eq!(d.spec.provider, Gemini, "{}", d.reason);
    assert!(d.reason.contains("Antigravity reads it itself"), "{}", d.reason);
}

#[test]
fn a_video_without_antigravity_still_routes() {
    let mut f = Fixture::new(&[Claude, Codex]);
    f.video = true;
    let d = f.run(&mut RoutingState::default(), Some(&sig(TaskType::Feature)), NEW_TASK_WORDS).unwrap();
    assert_ne!(d.spec.provider, Gemini);
    assert!(!d.reason.contains("Antigravity"), "{}", d.reason);
}

#[test]
fn a_long_context_leads_reading_work_to_antigravity_but_not_edits() {
    let mut f = Fixture::new(&PROVIDERS);
    f.context_tokens = LONG_CONTEXT_TOKENS;
    let docs = f.run(&mut RoutingState::default(), Some(&sig(TaskType::Docs)), NEW_TASK_WORDS).unwrap();
    assert_eq!(docs.spec.provider, Gemini, "{}", docs.reason);
    assert!(docs.reason.contains("long context"), "{}", docs.reason);
    let feature = f.run(&mut RoutingState::default(), Some(&sig(TaskType::Feature)), NEW_TASK_WORDS).unwrap();
    assert_ne!(feature.spec.provider, Gemini, "{}", feature.reason);
    f.context_tokens = LONG_CONTEXT_TOKENS - 1;
    let short = f.run(&mut RoutingState::default(), Some(&sig(TaskType::Docs)), NEW_TASK_WORDS).unwrap();
    assert_ne!(short.spec.provider, Gemini, "{}", short.reason);
}

#[test]
fn video_files_are_recognised_in_any_attached_form() {
    for prompt in [
        "what happens here? /home/me/clip.mp4",
        "Attached files (read them at these paths):\n- /tmp/Screen Recording.MOV",
        "see 'demo.webm', then fix it",
    ] {
        assert!(mentions_video(prompt), "{prompt}");
    }
    for prompt in ["the .mp4 format", "mp4 vs webm", "src/video.rs", "notes.txt"] {
        assert!(!mentions_video(prompt), "{prompt}");
    }
}
