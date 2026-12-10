"""Scenarios: the project commands (/clear, /compact, /context, /init, /memory, /review,
/recipe, /extensions, /hooks, /pr, /team). Each asserts what the command did, not just that it
printed."""

import os

from .harness import *  # noqa: F401,F403


def write(w, rel, text):
    path = os.path.join(w.repo, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)
    return path


def last_prompt(w):
    with open(os.path.join(w.pids, "prompt.txt")) as f:
        return f.read()


def started(w, name, env=None):
    p = Pty(w, [w.repo], name, env=env)
    prompt_ready(p)
    return p


def with_one_turn(w, name, then, env=None):
    p = started(w, name, env)
    try:
        ask(p, "explain quick")
        then(p)
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def clear_starts_a_new_session_without_the_old_title(w):
    def then(p):
        mark = len(p.raw)
        p.send("/clear\r")
        p.expect("✓ new session", 10, "the confirmation")
        wait_prompt(p, 5, "the prompt")
        headers = [l for l in p.printed_since(mark).splitlines() if l.startswith("JEV ──")]
        if not headers or "Explain quick" in headers[-1]:
            raise Fail(f"the header after /clear should be the new session's, with no title: {headers}")

    with_one_turn(w, "clear", then)


@scenario
def compact_summarises_and_the_next_message_starts_from_the_summary(w):
    def then(p):
        p.send("/compact\r")
        p.expect("✓ compacted 1 turn", 20, "the confirmation")
        wait_prompt(p, 5, "the prompt")
        if "summar" not in last_prompt(w).lower():
            raise Fail(f"/compact should ask the model for a summary:\n{last_prompt(w)}")
        ask(p, "carry on")
        if ANSWER not in last_prompt(w) or "carry on" not in last_prompt(w):
            raise Fail(f"the next turn should start from the summary and the new message:\n{last_prompt(w)}")

    with_one_turn(w, "compact", then)


@scenario
def context_shows_the_window_and_the_turns_so_far(w):
    def then(p):
        p.send("/context\r")
        p.expect("CONTEXT", 10, "the context sheet")
        p.expect("window", 10, "the window size")
        p.expect("turns       1", 10, "the turn count")
        p.expect("compacts itself at 90%", 10, "the auto-compact threshold")

    with_one_turn(w, "context", then)


@scenario
def init_asks_the_model_to_write_agents_md(w):
    p = started(w, "init")
    try:
        p.send("/init\r")
        p.expect(ANSWER, 20, "the turn's answer")
        wait_prompt(p, 10, "the prompt")
        prompt = last_prompt(w)
        if "AGENTS.md" not in prompt:
            raise Fail(f"/init should ask for an AGENTS.md:\n{prompt}")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def memory_opens_the_projects_instructions_in_the_editor(w):
    editor = os.path.join(w.bin, "fake-editor")
    seen = os.path.join(w.pids, "edited.txt")
    with open(editor, "w") as f:
        f.write(f'#!/bin/sh\nprintf "%s" "$1" > "{seen}"\n')
    os.chmod(editor, 0o755)
    p = started(w, "memory", env=w.env(EDITOR=editor))
    try:
        p.send("/memory\r")
        deadline = time.time() + 10
        while not os.path.exists(seen) and time.time() < deadline:
            p.pump(0.1)
        if not os.path.exists(seen):
            raise Fail(f"the editor was never started:\n{p.tail()}")
        opened = os.path.basename(open(seen).read())
        if opened not in ("AGENTS.md", "CLAUDE.md", "GEMINI.md"):
            raise Fail(f"/memory should open the project's instructions file, opened {opened!r}")
        wait_prompt(p, 10, "the prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def review_runs_in_plan_mode_on_the_uncommitted_changes(w):
    p = started(w, "review")
    try:
        p.send("/review\r")
        p.expect("/review runs in plan mode", 10, "the plan-mode note")
        p.expect(ANSWER, 20, "the review's answer")
        wait_prompt(p, 10, "the prompt")
        with open(os.path.join(w.pids, "args.txt")) as f:
            args = f.read().split()
        if "plan" not in args[args.index("--permission-mode") + 1:][:1]:
            raise Fail(f"the review should run in plan mode: {args}")
        prompt = last_prompt(w)
        if "git diff HEAD" not in prompt or "Do not edit any file" not in prompt:
            raise Fail(f"the review should be told to read the uncommitted diff and not edit:\n{prompt}")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def recipe_lists_a_recipe_and_runs_one_turn_per_step(w):
    write(w, ".jev/recipes/two-step.md", "## first\nexplain quick\n\n## second\nexplain again\n")
    p = started(w, "recipe")
    try:
        p.send("/recipe\r")
        p.expect("two-step", 10, "the recipe in the list")
        wait_prompt(p, 5, "the prompt")
        p.send("/recipe two-step\r")
        p.expect("step 1/2: first", 20, "the first step")
        p.expect("step 2/2: second", 30, "the second step")
        wait_prompt(p, 20, "the prompt")
        if "explain again" not in last_prompt(w):
            raise Fail(f"the last turn should be the second step:\n{last_prompt(w)}")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def extensions_lists_a_custom_command_and_runs_it(w):
    write(w, ".jev/commands/greet.md", "Say hello to $ARGUMENTS and nothing else.\n")
    p = started(w, "extensions")
    try:
        p.send("/extensions\r")
        p.expect("1 command", 10, "the command count")
        p.expect("greet", 10, "the command in the list")
        wait_prompt(p, 5, "the prompt")
        p.send("/greet world\r")
        p.expect(ANSWER, 20, "the answer")
        wait_prompt(p, 10, "the prompt")
        if "Say hello to world" not in last_prompt(w):
            raise Fail(f"the command should fill $ARGUMENTS in:\n{last_prompt(w)}")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def hooks_stay_off_until_trusted_and_then_can_refuse_a_tool(w):
    write(w, ".jev/hooks.json", '{"hooks":[{"event":"pre_tool","tool":"Bash","run":"echo no cargo here >&2; exit 2"}]}')
    p = started(w, "hooks")
    try:
        p.send("/hooks\r")
        p.expect("HOOKS", 10, "the hooks sheet")
        p.expect("0 on", 10, "the project's hooks off before trust")
        wait_prompt(p, 5, "the prompt")
        p.send("/hooks trust\r")
        p.expect("✓ saved trust for this project's hooks", 10, "the trust being saved")
        wait_prompt(p, 5, "the prompt")
        p.send("approve it\r")
        p.expect("FAKE DENIED", 20, "the hook's refusal reaching the model")
        wait_prompt(p, 10, "the prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def pr_on_the_main_branch_asks_for_a_branch_first(w):
    p = started(w, "pr")
    try:
        p.send("/pr\r")
        p.expect("PR", 10, "the pr sheet")
        p.expect("cannot open a pull request", 10, "the refusal on the default branch")
        p.expect("→ default branch", 10, "the branch it would open from, whatever git calls it")
        p.settle(1.5)
        if "pull request" not in last_prompt(w).lower():
            raise Fail(f"/pr should hand the model the pull-request task:\n{last_prompt(w)}")
        wait_prompt(p, 20, "the prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def team_shows_the_shared_rules_and_caps_the_profile(w):
    p = started(w, "team-none")
    try:
        p.send("/team\r")
        p.expect("No shared rules", 10, "the empty state")
        quit_with_ctrl_d(p)
    finally:
        p.close()
    write(w, ".jev/team.json", '{"max_profile":"careful"}')
    q = started(w, "team-set")
    try:
        q.send("/team\r")
        q.expect("careful", 10, "the profile cap")
        wait_prompt(q, 5, "the prompt")
        q.send("/profile trusted\r")
        q.expect("careful", 10, "the cap refusing a looser profile")
        quit_with_ctrl_d(q)
    finally:
        q.close()
