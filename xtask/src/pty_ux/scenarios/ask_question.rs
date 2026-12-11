//! Scenarios: the model's own questions (Claude's AskUserQuestion) as a card. The fake `claude`
//! asks two questions: "Which library?" (one choice: serde, miniserde) and "Which checks?"
//! (several: fmt, test, lint). Its answer names what the reply held.

use super::prelude::*;
use serde_json::json;

pub(super) const SCENARIOS: &[Scenario] = &[
    scenario!(the_models_questions_are_answered_with_number_keys_and_space),
    scenario!(the_other_row_takes_free_text_and_arrows_with_enter_choose),
    scenario!(escape_declines_the_models_questions),
];

fn open_card(p: &mut Pty, w: &World) -> R {
    prompt_ready(p, 15)?;
    p.send("askquestion please quick\r")?;
    p.expect("LIBRARY", 15, "the first question's card")?;
    p.expect("Which library?", 5, "the first question")?;
    p.expect("miniserde", 5, "the choices")?;
    p.expect("Other", 5, "the free text row")?;
    let screen = screen_text(&p.vt);
    for part in ["serde", "derive based", "small and fast"] {
        if !screen.contains(part) {
            fail!("the card should show {part:?}:\n{screen}");
        }
    }
    let args = cli_args(w)?;
    if args.iter().any(|a| a == "AskUserQuestion") {
        fail!("the full-screen session must leave AskUserQuestion on, got: {args:?}");
    }
    Ok(())
}

fn the_models_questions_are_answered_with_number_keys_and_space(w: &World) -> R {
    let mut p = Pty::new(w, &[&w.repo], "ask-question-pick")?;
    open_card(&mut p, w)?;
    answer_card(&mut p, "2")?;
    p.expect("CHECKS", 10, "the second question's card")?;
    p.expect("Which checks?", 5, "the second question")?;
    let screen = screen_text(&p.vt);
    if !screen.contains("[ ]") {
        fail!("a multiple choice should show boxes:\n{screen}");
    }
    p.settle(0.35)?;
    p.send("1")?;
    p.send("3")?;
    p.expect("[x]", 5, "a toggled box")?;
    p.send("\r")?;
    p.expect("FAKE ANSWERED miniserde fmt-and-lint", 10, "the answer that names the choices")?;
    let reply = host_reply(w)?;
    let answer = &reply["response"];
    if reply["request_id"].as_str() != Some("ask-1") || answer["behavior"].as_str() != Some("allow") {
        fail!("the host answer should allow the question: {reply}");
    }
    let answers = &answer["updatedInput"]["answers"];
    if *answers != json!({"Which library?": "miniserde", "Which checks?": "fmt, lint"}) {
        fail!("the answers are keyed by the exact question text: {answers}");
    }
    if answer["updatedInput"].get("questions").is_none() {
        fail!("the original input must be echoed back");
    }
    wait_prompt(&mut p, 10, "the next prompt")?;
    quit_with_ctrl_d(&mut p)
}

fn the_other_row_takes_free_text_and_arrows_with_enter_choose(w: &World) -> R {
    let mut p = Pty::new(w, &[&w.repo], "ask-question-other")?;
    open_card(&mut p, w)?;
    answer_card(&mut p, "3")?;
    p.settle(0.2)?;
    p.send("toml\r")?;
    p.expect("CHECKS", 10, "the second question's card")?;
    p.settle(0.35)?;
    p.send("\x1b[B")?;
    p.send(" ")?;
    p.send("\r")?;
    p.expect("FAKE ANSWERED toml test-only", 10, "the answer that names the choices")?;
    let answers = host_reply(w)?["response"]["updatedInput"]["answers"].clone();
    if answers != json!({"Which library?": "toml", "Which checks?": "test"}) {
        fail!("the typed text is the answer: {answers}");
    }
    wait_prompt(&mut p, 10, "the next prompt")?;
    quit_with_ctrl_d(&mut p)
}

fn escape_declines_the_models_questions(w: &World) -> R {
    let mut p = Pty::new(w, &[&w.repo], "ask-question-decline")?;
    open_card(&mut p, w)?;
    answer_card(&mut p, "\x1b")?;
    p.expect("FAKE DECLINED", 10, "the turn goes on after declining")?;
    let answer = host_reply(w)?["response"].clone();
    if answer["behavior"].as_str() != Some("deny") || answer["message"].as_str().unwrap_or("").is_empty() {
        fail!("declining is a deny with a reason: {answer}");
    }
    if screen_text(&p.vt).contains("LIBRARY") {
        fail!("the card is still on screen after declining");
    }
    wait_prompt(&mut p, 10, "the next prompt")?;
    quit_with_ctrl_d(&mut p)
}
