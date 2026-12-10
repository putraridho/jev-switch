"""Scenarios: the model's own questions (Claude's AskUserQuestion) as a card."""

from .harness import *  # noqa: F401,F403


# The fake `claude` asks two questions: "Which library?" (one choice: serde, miniserde) and
# "Which checks?" (several: fmt, test, lint). Its answer names what the reply held.

def answer_card(p, key):
    """Press a key at the card once it has been up long enough to be read."""
    p.settle(0.35)
    p.send(key)


def host_reply(w):
    with open(os.path.join(w.pids, "reply.json")) as f:
        return json.loads(f.read())["response"]


def open_card(p, w):
    prompt_ready(p)
    p.send("askquestion please quick\r")
    p.expect("LIBRARY", 15, "the first question's card")
    p.expect("Which library?", 5, "the first question")
    p.expect("miniserde", 5, "the choices")
    p.expect("Other", 5, "the free text row")
    screen = screen_text(p.vt)
    for part in ("serde", "derive based", "small and fast"):
        if part not in screen:
            raise Fail(f"the card should show {part!r}:\n{screen}")
    args = open(os.path.join(w.pids, "args.txt")).read().split("\n")
    if "AskUserQuestion" in args:
        raise Fail(f"the full-screen session must leave AskUserQuestion on, got: {args}")


@scenario
def the_models_questions_are_answered_with_number_keys_and_space(w):
    p = Pty(w, [w.repo], "ask-question-pick")
    try:
        open_card(p, w)
        answer_card(p, "2")  # one choice: the second option, at once
        p.expect("CHECKS", 10, "the second question's card")
        p.expect("Which checks?", 5, "the second question")
        screen = screen_text(p.vt)
        if "[ ]" not in screen:
            raise Fail(f"a multiple choice should show boxes:\n{screen}")
        p.settle(0.35)
        p.send("1")  # fmt on
        p.send("3")  # lint on
        p.expect("[x]", 5, "a toggled box")
        p.send("\r")
        p.expect("FAKE ANSWERED miniserde fmt-and-lint", 10, "the answer that names the choices")
        reply = host_reply(w)
        answer = reply["response"]
        if reply["request_id"] != "ask-1" or answer.get("behavior") != "allow":
            raise Fail(f"the host answer should allow the question: {reply}")
        answers = answer.get("updatedInput", {}).get("answers")
        if answers != {"Which library?": "miniserde", "Which checks?": "fmt, lint"}:
            raise Fail(f"the answers are keyed by the exact question text: {answers}")
        if "questions" not in answer["updatedInput"]:
            raise Fail("the original input must be echoed back")
        wait_prompt(p, 10, "the next prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def the_other_row_takes_free_text_and_arrows_with_enter_choose(w):
    p = Pty(w, [w.repo], "ask-question-other")
    try:
        open_card(p, w)
        answer_card(p, "3")  # the "Other" row
        p.settle(0.2)
        p.send("toml\r")
        p.expect("CHECKS", 10, "the second question's card")
        p.settle(0.35)
        p.send("\x1b[B")  # down to test
        p.send(" ")  # toggle it
        p.send("\r")
        p.expect("FAKE ANSWERED toml test-only", 10, "the answer that names the choices")
        answers = host_reply(w)["response"]["updatedInput"]["answers"]
        if answers != {"Which library?": "toml", "Which checks?": "test"}:
            raise Fail(f"the typed text is the answer: {answers}")
        wait_prompt(p, 10, "the next prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def escape_declines_the_models_questions(w):
    p = Pty(w, [w.repo], "ask-question-decline")
    try:
        open_card(p, w)
        answer_card(p, "\x1b")
        p.expect("FAKE DECLINED", 10, "the turn goes on after declining")
        answer = host_reply(w)["response"]
        if answer.get("behavior") != "deny" or not answer.get("message"):
            raise Fail(f"declining is a deny with a reason: {answer}")
        if "LIBRARY" in screen_text(p.vt):
            raise Fail("the card is still on screen after declining")
        wait_prompt(p, 10, "the next prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()
