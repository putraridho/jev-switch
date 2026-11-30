"""Scenarios: typing during a turn, esc, bang and backslash input."""

from .harness import *  # noqa: F401,F403


def expect_stop_key(p, timeout, what):
    """Wait for a new drawing of the working row's stop keycap (`[esc] stop`, or ` esc  stop`
    with colour on)."""
    deadline = time.time() + timeout
    key = "<stop-key>"
    while True:
        seen = len(STOP_KEY.findall(p.printed()))
        if seen > p.counts.get(key, 0):
            p.counts[key] = seen
            return
        if time.time() >= deadline or (p.eof and p.poll() is not None):
            raise Fail(f"{what} ('[esc] stop') within {timeout}s, got:\n{p.screen_tail()}")
        p.pump(0.1)


@scenario
def typing_during_a_turn_queues_a_message_that_runs_after_it(w):
    p = Pty(w, [w.repo], "queue")
    try:
        prompt_ready(p)
        p.send("slow work please\r")
        expect_stop_key(p, 15, "the working row of the slow turn")
        p.settle(0.3)
        p.send("and then hello")
        p.expect("› and then hello", 5, "the typed message in the box")
        p.send("\r")
        p.expect("#1 and then hello", 5, "the queued message above the box")
        p.expect("✓ claude", 20, "the end of the slow turn")
        p.expect("you    and then hello", 10, "the queued message run as the next one")
        p.expect(ANSWER, 20, "the answer to the queued message")
        wait_prompt(p, 10, "the next prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def the_input_box_stays_under_the_working_row_for_the_whole_turn(w):
    p = Pty(w, [w.repo], "field")
    try:
        prompt_ready(p)
        p.send("slow work please\r")
        # Before anything is typed the box is there, saying what it is for during a turn.
        p.expect("type to queue a message for after this turn", 15, "the input with its turn hint")
        p.settle(0.2)
        rows = [r for r in p.vt.screen() if r.strip()]
        work = [i for i, r in enumerate(rows) if STOP_KEY.search(r)]
        box = [i for i, r in enumerate(rows) if r.startswith("› ")]
        if not work or not box or [b for b in box if b > work[-1]][:1] != [work[-1] + 1]:
            raise Fail(f"the input should sit right under the working row:\n{p.screen_tail()}")

        # Under load a frame can be read half drawn: wait for the status line rather than read it once.
        def says_queue():
            f = footer(p)
            return f.startswith(MODE_WORDS) and re.search(r"⏎\]? +queue", f)

        deadline = time.time() + 5
        while not says_queue() and time.time() < deadline:
            p.pump(0.1)
        if not says_queue() or "esc" in footer(p).lower():
            raise Fail(f"the status line should say what Enter does now, and leave esc to the working row:\n{p.screen_tail()}")
        p.send("and then hello")
        p.expect("› and then hello", 5, "what is typed in the box")
        p.send("\r")
        p.expect("#1 and then hello", 5, "the waiting message above the box")
        p.expect("✓ claude", 20, "the end of the turn")
        p.expect(ANSWER, 20, "the answer to the queued message")
        wait_prompt(p, 10, "the next prompt")
        if STOP_KEY.search(screen_text(p.vt)):
            raise Fail(f"the working row must be gone once the turn is over:\n{p.screen_tail()}")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def esc_stops_the_turn_and_sends_what_was_typed_right_after(w):
    p = Pty(w, [w.repo], "esc")
    try:
        prompt_ready(p)
        p.send("slow work please\r")
        expect_stop_key(p, 15, "the working row of the slow turn")
        p.settle(0.3)
        p.send("do this now")
        p.expect("› do this now", 5, "the typed message in the box")
        p.send("\x1b")
        p.expect("Stopped after", 10, "the stopped turn")
        p.expect("you    do this now", 10, "the message run at once")
        p.expect(ANSWER, 20, "its answer")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def backslash_enter_adds_a_line_and_bang_runs_a_shell_command(w):
    p = Pty(w, [w.repo], "backslash")
    try:
        prompt_ready(p)
        start = len(p.raw)
        p.send("first line\\\r")

        def added(p):
            rows = p.vt.screen()
            first = [i for i, r in enumerate(rows) if r.startswith("› first line")]
            # The new, empty line sits under the first one (indented, so blank), above the underline.
            return bool(first) and first[-1] + 1 < len(rows) and not rows[first[-1] + 1].strip()

        added = wait_until(p, added, 3)
        p.settle(0.3)  # and nothing was sent meanwhile
        if "✓ claude" in p.raw[start:].decode("utf-8", "replace") or not added:
            raise Fail(f"backslash then Enter must add a line, not send the message:\n{p.screen_tail()}")
        ask(p, "second line")
        p.send("!echo shell-says-hi\r")
        p.expect("✓ exit 0", 10, "the shell block's head with its exit status")
        if "$ echo shell-says-hi ┄" not in screen_text(p.vt):
            raise Fail(f"the head should carry the command:\n{p.screen_tail()}")
        if "you    !echo" in screen_text(p.vt):
            raise Fail(f"no `you` row repeats the command:\n{p.screen_tail()}")
        wait_prompt(p, 10, "the next prompt")
        if not any(r.strip() == "shell-says-hi" for r in p.vt.screen()):
            raise Fail(f"the shell output should show as its own line:\n{p.screen_tail()}")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def a_bang_command_stops_on_esc_or_ctrl_c_and_the_session_stays(w):
    p = Pty(w, [w.repo], "bang-stop")
    try:
        prompt_ready(p)
        for key, name in (("\x1b", "Esc"), ("\x03", "Ctrl-C")):
            p.send("!sleep 30\r")
            # The block prints when the command ends: until then the working row names it.
            if not wait_until(p, lambda p: "running sleep 30" in screen_text(p.vt) and STOP_KEY.search(screen_text(p.vt)), 10):
                raise Fail(f"the working row should name the command ({name}):\n{p.screen_tail()}")
            started = time.time()
            p.send(key)
            p.expect("■ stopped", 5, f"the command stopped by {name}")
            if "$ sleep 30 ─" not in screen_text(p.vt):
                raise Fail(f"the block's head should say it was stopped:\n{p.screen_tail()}")
            if time.time() - started > 4:
                raise Fail(f"{name} took {time.time() - started:.1f}s to stop the command")
            wait_prompt(p, 10, f"the prompt after {name}")
            if p.poll() is not None:
                raise Fail(f"{name} must stop the command, not end the session")
        if STOP_KEY.search(screen_text(p.vt)):
            raise Fail(f"the working row must be gone once the command stopped:\n{p.screen_tail()}")
        ask(p, "explain quick")
        quit_with_ctrl_d(p)
    finally:
        p.close()
