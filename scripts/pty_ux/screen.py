"""Scenarios: full screen, streaming, thinking, status line, resize, provider probes."""

from .harness import *  # noqa: F401,F403


@scenario
def the_terminal_is_restored_when_the_program_ends(w):
    p = Pty(w, [w.repo], "restore")
    try:
        prompt_ready(p)
        p.send("slow work please\r")
        wait_prompt(p, 25, "the prompt after a slow turn")
        quit_with_ctrl_d(p)
        raw = p.raw.decode("utf-8", "replace")
        if raw.rfind("\x1b[?25l") > raw.rfind("\x1b[?25h"):
            raise Fail("the cursor was left hidden at exit")
    finally:
        p.close()


@scenario
def full_screen_draws_header_chat_and_box_and_leaves_the_terminal_clean(w):
    """Without JEV_INLINE the app takes the alternate screen: the header row on top, the chat
    under it, the box at the bottom; PageUp is read, SGR mouse reporting is enabled for wheel
    scrolling, and both the mouse modes and the alternate screen are given back at exit. The tiny
    emulator does not know absolute cursor moves, so this reads the bytes written."""
    p = Pty(w, [w.repo], "fullscreen", env=w.env(JEV_INLINE=None), cols=130, rows=34)
    try:
        p.expect("ask anything", 15, "the input")
        p.send("explain the code quick\r")
        p.expect(ANSWER, 20, "the answer in the chat pane")
        p.settle(0.5)
        raw = p.raw.decode("utf-8", "replace")
        for needle, what in (
            ("\x1b[?1049h", "the alternate screen"),
            ("\x1b[?1000h", "mouse reporting"),
            ("\x1b[?1002h", "mouse drags (selection)"),
            ("\x1b[?1006h", "SGR mouse encoding"),
            ("\x1b[1;1H", "rows drawn in place"),
            ("orchestrate on", "the header row"),
        ):
            if needle not in raw:
                raise Fail(f"full screen should use {what} ({needle!r}):\n{p.tail()}")
        # PageUp is a key the app reads, not text in the box.
        p.send("\x1b[5~")
        p.settle(0.4)
        if "[5~" in p.printed().split(ANSWER)[-1]:
            raise Fail("PageUp was typed into the box")
        p.send("\x04")
        code = p.wait_exit(10)
        if code != 0:
            raise Fail(f"Ctrl-D should exit with 0, got {code}")
        raw = p.raw.decode("utf-8", "replace")
        if raw.rfind("\x1b[?1000l") < raw.rfind("\x1b[?1000h") or raw.rfind("\x1b[?1006l") < raw.rfind("\x1b[?1006h") or raw.rfind("\x1b[?1002l") < raw.rfind("\x1b[?1002h"):
            raise Fail("mouse reporting was not turned off at exit")
        if raw.rfind("\x1b[?1049l") < raw.rfind("\x1b[?1049h"):
            raise Fail("the alternate screen was not left at exit")
        if raw.rfind("\x1b[?25l") > raw.rfind("\x1b[?25h"):
            raise Fail("the cursor was left hidden at exit")
    finally:
        p.close()


@scenario
def a_streamed_answer_is_drawn_before_the_turn_ends(w):
    """With `--include-partial-messages`, the full-screen chat shows the answer as it is
    written: the first piece is on screen while the fake CLI still holds the second. The turn
    then commits the whole answer and the choice of asking for partial text is visible."""
    p = Pty(w, [w.repo], "stream", env=w.env(JEV_INLINE=None), cols=130, rows=34)
    try:
        p.expect("ask anything", 15, "the input")
        p.send("streamtest please\r")
        p.expect("STREAMCHUNKONE", 10, "the first piece of the answer while it is written")
        if "✓ claude" in p.printed():
            raise Fail(f"the answer was committed before the turn ended:\n{p.tail()}")
        p.expect("✓ claude", 20, "the end of the turn")
        p.expect("STREAMCHUNKONE STREAMCHUNKTWO", 10, "the finished answer in the chat")
        if "--include-partial-messages" not in cli_args(w):
            raise Fail(f"the streaming turn should ask for partial messages: {cli_args(w)}")
        p.settle(0.3)
        p.send("\x04")
        if p.wait_exit(10) != 0:
            raise Fail("Ctrl-D should exit with 0")
    finally:
        p.close()


def thinking_pref(w, value):
    path = os.path.join(w.state, "jev-router", "thinking")
    with open(path) as f:
        got = f.read().strip()
    if got != value:
        raise Fail(f"thinking should be kept as {value!r}, the file says {got!r}")


@scenario
def thinking_shows_the_whole_reasoning_when_turned_on_and_the_choice_is_kept(w):
    """`/thinking on` prints the model's reasoning in full for the turn; the choice is saved and
    a new session starts with it. `/thinking off` goes back to the one-line trace."""
    p = Pty(w, [w.repo], "thinking")
    try:
        prompt_ready(p)
        p.send("/thinking on\r")
        p.expect("thinking: on", 10, "the confirmation")
        p.send("realistic please\r")
        p.expect("The user reports empty input", 20, "the whole reasoning")
        p.expect("… 1 more line of thinking", 10, "the rest of the reasoning counted")
        p.expect("Fixed: an empty input", 20, "the answer")
        p.expect("✓ claude", 20, "the end of the turn")
        wait_prompt(p, 10, "the next prompt")
        thinking_pref(w, "on")
        p.send("/thinking off\r")
        p.expect("thinking: off", 10, "the toggle off")
        thinking_pref(w, "off")
        quit_with_ctrl_d(p)
    finally:
        p.close()
    # The saved choice is read at startup: no need to set it again.
    p = Pty(w, [w.repo], "thinking2")
    try:
        prompt_ready(p)
        p.send("/thinking\r")
        p.expect("▸ off", 10, "the saved choice marked in the thinking picker")
        quit_with_ctrl_d(p)
    finally:
        p.close()


# The working row: `● running ls  ●●●○○  12s ... [esc] stop`. A long label is cut before the
# meter, but the stop keycap always stays; either one on a second row is what a wrapped frame or
# an unerased one leaves behind.


def working_rows(vt):
    """Rows that carry the working row or what is left of one."""
    return vt.status_rows()


def watch_status_rows(p):
    """From now on, fail the moment the emulated screen shows more than one working row:
    a frame that wrapped, or leftovers a redraw did not erase."""

    def check(vt):
        rows = working_rows(vt)
        if len(rows) > 1:
            shown = "\n".join(f"      | {r}" for r in rows[:6])
            raise Fail(f"the status line is on {len(rows)} rows at {vt.cols} columns (it must always be one):\n{shown}")

    p.on_chunk = check


def status_row(vt):
    """The one working row: how wide it is drawn (up to its last printed character), and what
    stands left of its stop key (the mark, what runs, the meter and the clock), trailing blanks
    dropped. The stop key sits at the right edge, so the row's own width says little about how
    much of the label survived; the left part does."""
    rows = [line for line in vt.rows if STOP_KEY.search("".join(c or " " for c in line))]
    if len(rows) != 1:
        raise Fail(f"expected exactly one status row, found {len(rows)}: {working_rows(vt)}")
    cells = [c for c in rows[0] if c]
    text = "".join(cells)
    left = text[: STOP_KEY.search(text).start()].rstrip()
    return sum(vt.width_of(c) for c in cells), left, sum(vt.width_of(c) for c in left)


# What the stop key and the gap around it take on the right of the working row.
STOP_ROOM = len("[esc] stop") + 12


def expect_status_fills(vt, cols, label):
    """The working row fits in `cols - 1` columns and its left part keeps the meter and the
    clock; from 41 columns it also says what runs and fills the room the stop key leaves."""
    width, left, used = status_row(vt)
    if width > cols - 1:
        raise Fail(f"{label}: the status frame is {width} columns wide at {cols} columns (the last column must stay free)")
    if not WORKING_METER.search(left):
        raise Fail(f"{label}: the meter and the clock should stay on the row: {left!r}")
    if cols >= 41:
        if "running ls" not in left:
            raise Fail(f"{label}: the row should still say what runs: {left!r}")
        if used < cols - STOP_ROOM:
            raise Fail(f"{label}: the label is cut far short ({used} of {cols} columns): {left!r}")
        if "…" not in left:
            raise Fail(f"{label}: a 200-character command cannot fit, so the label should end in …: {left!r}")


def wait_status_fills(p, cols, label, timeout=3.0):
    """[`expect_status_fills`] once the redraw after a resize has landed."""
    deadline = time.time() + timeout
    while True:
        try:
            return expect_status_fills(p.vt, cols, label)
        except Fail:
            if time.time() > deadline:
                raise
            p.pump(0.1)


def expect_one_row_status_then_nothing_left(p, label):
    left = working_rows(p.vt)
    if left:
        raise Fail(f"{label}: fragments of the status line are left on screen after the turn:\n" + "\n".join(f"      | {r}" for r in left))
    tool_rows = [r for r in p.vt.screen() if "→ list   1 folder" in r]
    if len(tool_rows) != 1:
        raise Fail(f"{label}: the run with the long tool call should print as ONE row, found {len(tool_rows)}: {tool_rows}")
    if any("[31m" in r or "\x07" in r for r in p.vt.screen()):
        raise Fail(f"{label}: the control characters of the tool command leaked to the screen")


@scenario
def the_status_line_is_one_row_on_a_narrow_terminal_whatever_columns_says(w):
    # A 60-column window, COLUMNS unset (shells rarely export it) and a 200-char tool command.
    p = Pty(w, [w.repo], "narrow", env=w.env(COLUMNS=None), cols=60)
    try:
        prompt_ready(p)
        watch_status_rows(p)
        p.send("longcmd please\r")
        p.expect("running ls", 15, "the working row of the long command")
        p.settle(2.0)
        expect_status_fills(p.vt, 60, "a 60-column window")
        p.expect("✓ claude", 20, "the end of the turn")
        wait_prompt(p, 10, "the next prompt")
        expect_one_row_status_then_nothing_left(p, "narrow")
        # Nothing but known escape sequences was written for the turn: no lone ESC, bell or other control byte.
        raw = p.raw.decode("utf-8", "replace")
        plain = strip_known_escapes(raw)
        turn = plain[plain.find("longcmd please") : plain.find("✓ claude")]
        stray = sorted({c for c in turn if ord(c) < 0x20 and c not in "\r\n"} | ({"\x7f"} if "\x7f" in turn else set()))
        if stray:
            raise Fail(f"stray control bytes were written during the turn: {[hex(ord(c)) for c in stray]}")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def the_status_line_follows_a_resize_in_the_middle_of_a_turn(w):
    # COLUMNS lies (200) and the window starts at 100: only the live window size can be right.
    p = Pty(w, [w.repo], "resize", env=w.env(COLUMNS="200"), cols=100)
    try:
        prompt_ready(p)
        watch_status_rows(p)
        p.send("longcmd please\r")
        p.expect("running ls", 15, "the working row of the long command")
        p.settle(0.5)
        expect_status_fills(p.vt, 100, "at 100 columns")
        for cols in (50, 30, 120, 41):
            p.resize(cols)
            wait_status_fills(p, cols, f"after resizing to {cols} columns")
        p.expect("✓ claude", 20, "the end of the turn")
        wait_prompt(p, 10, "the next prompt")
        left = working_rows(p.vt)
        if left:
            raise Fail("fragments of the status line are left after the resized turn:\n" + "\n".join(f"      | {r}" for r in left))
        quit_with_ctrl_d(p)
    finally:
        p.close()


def providers_line(p, name):
    """The row `/providers` prints for one provider (`● codex  codex  yes  plus  ready`)."""
    p.send("/providers\r")
    deadline = time.time() + 10
    while True:
        text = p.visible()
        shown = text[text.rfind("you    /providers") :] if "you    /providers" in text else ""
        rows = re.findall(rf"^\s*[●◌○■?]\s+{name}\b.*$", shown, re.M)
        if rows:
            return rows[-1]
        if time.time() > deadline:
            return ""
        p.pump(0.1)


@scenario
def a_slow_provider_probe_is_retried_in_the_background_applied_after_the_turn_and_reported_then(w):
    w.add_slow_codex()  # `codex login status` takes 7 s: past the 5 s startup cap, inside the 20 s retry cap
    started = time.time()
    p = Pty(w, [w.repo], "slow-probe-turn")
    try:
        wait_prompt(p, 20, "the prompt")
        if time.time() - started > 9:
            raise Fail("the banner waited for the slow probe: startup must only wait for the 5 s cap")
        if "codex" in banner_line(p):
            raise Fail(f"a probe that timed out is not named ready in the banner:\n{banner_line(p)}")
        watch_status_rows(p)
        p.send("please stall forever\r")
        p.expect("running sleep 300", 15, "the working row of the stalled turn")
        # The retry answers ~7 s after the banner, mid-turn. Routing never changes under a
        # running turn, and the notice only reports what was applied, so it must NOT appear
        # yet, and the live status line must stay one row.
        p.settle(10.0)
        if "ready now" in p.visible():
            raise Fail(f"the notice was printed before the answer was applied (mid-turn):\n{p.tail()}")
        if len(working_rows(p.vt)) != 1:
            raise Fail("the live status line must stay a single row")
        p.send("\x03")
        p.expect("Stopped after", 10, "the `stopped` summary")
        # As soon as the turn ends the answer is applied and reported, before the next prompt.
        p.expect("codex is ready now", 10, "the notice right after the turn ends")
        wait_prompt(p, 10, "the prompt")
        if p.visible().count("codex is ready now") != 1:
            raise Fail(f"the notice should be printed once:\n{p.tail()}")
        line = providers_line(p, "codex")
        if "● codex" not in line:
            raise Fail(f"/providers should show codex ready (●) after the retry, got {line!r}:\n{p.tail()}")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def a_slow_provider_probe_that_finishes_at_the_prompt_is_reported_at_the_next_input(w):
    w.add_slow_codex()
    p = Pty(w, [w.repo], "slow-probe-idle")
    try:
        prompt_ready(p, 20)
        if "codex" in banner_line(p):
            raise Fail(f"the banner should not name codex ready yet:\n{banner_line(p)}")
        # Idle at the prompt, the retry finishes ~7 s after the banner. The notice goes above
        # the input box at the next key, and what is being typed stays as it is.
        p.send("typed ")
        p.settle(9.0)
        p.send("x")
        p.expect("codex is ready now", 10, "the notice at the next key")
        p.settle(0.3)
        if not re.search(r"^› typed x\s*$", screen_text(p.vt), re.M):
            raise Fail(f"the notice must not disturb what is being typed:\n{screen_text(p.vt)}")
        p.send("\x15")  # clear the box
        line = providers_line(p, "codex")
        if "● codex" not in line:
            raise Fail(f"/providers should show codex ready (●), got {line!r}:\n{p.tail()}")
        if p.visible().count("codex is ready now") != 1:
            raise Fail("the notice should be printed once")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def mouse_wheel_scrolls_the_chat_and_an_arrow_still_recalls_history(w):
    """In full-screen mode with SGR mouse reporting enabled, mouse wheel events scroll the chat
    without typing into the box or recalling history, while an Up arrow still recalls the last
    message."""
    p = Pty(w, [w.repo], "wheel", env=w.env(JEV_INLINE=None), cols=130, rows=34)
    try:
        p.expect("ask anything", 15, "the input")
        p.send("explain the code quick\r")
        p.expect(ANSWER, 20, "the answer in the chat pane")
        p.settle(1.0)
        working = "reading a.txt"
        turns = p.printed().count(working)
        # SGR mouse wheel up (\x1b[<64;10;10M) scrolls the chat: Enter on the still-empty box sends nothing.
        p.send("\x1b[<64;10;10M")
        p.settle(0.5)
        p.send("\r")
        p.settle(1.0)
        if p.printed().count(working) != turns:
            raise Fail(f"mouse wheel must not recall history; the message was sent again:\n{p.tail()}")
        # One arrow is a key press: history comes back and Enter sends it.
        p.send("\x1b[A")
        p.settle(0.5)
        p.send("\r")
        p.expect(working, 20, "the working row of the recalled message")
        p.expect(ANSWER, 20, "the answer to the recalled message")
        p.settle(1.0)
        p.send("\x04")
        code = p.wait_exit(10)
        if code != 0:
            raise Fail(f"Ctrl-D should exit with 0, got {code}")
    finally:
        p.close()


ESC_CLOSE = re.compile(r"esc\]? +close")


@scenario
def a_sheet_opens_over_the_full_screen_and_esc_or_q_closes_it(w):
    """Full screen, a report sheet (`/cost`, `/why`) is a box over the dimmed screen that ends
    with `[esc] close`; Esc (or q) takes it away and the input box is drawn again. Inline and in
    a pipe the same sheet is printed, with no key hint (nothing closes printed text)."""
    p = Pty(w, [w.repo], "sheet-overlay", env=w.env(JEV_INLINE=None), cols=120, rows=30)
    try:
        p.expect("ask anything", 15, "the input")
        for command, title, close in (("/cost", "COST THIS SESSION", "\x1b"), ("/why", "WHY", "q")):
            p.send(command + "\r")
            p.expect(title, 10, f"the {command} sheet over the screen")
            if not wait_until(p, lambda p: ESC_CLOSE.search(p.printed().split(title)[-1]), 5):
                raise Fail(f"the {command} sheet over the screen should offer [esc] close:\n{p.tail()}")
            p.settle(CARD_GRACE)
            mark = len(p.raw)
            p.send(close)
            wait_until(p, lambda p: "ask anything" in p.printed_since(mark), 5)
            p.settle(0.3)
            after = p.printed_since(mark)
            if "ask anything" not in after:
                raise Fail(f"{close!r} should close the {command} sheet and draw the box again:\n{after[-1500:]}")
            if title in after or ESC_CLOSE.search(after):
                raise Fail(f"the {command} sheet is still drawn after {close!r}:\n{after[-1500:]}")
        p.send("\x04")
        code = p.wait_exit(10)
        if code != 0:
            raise Fail(f"Ctrl-D should exit with 0, got {code}")
    finally:
        p.close()
    inline = Pty(w, [w.repo], "sheet-inline")
    try:
        prompt_ready(inline)
        inline.send("/cost\r")
        inline.expect("COST THIS SESSION", 10, "the /cost sheet printed inline")
        inline.settle(0.5)
        if ESC_CLOSE.search(inline.visible()):
            raise Fail(f"a sheet printed inline offers no [esc] close:\n{inline.tail()}")
        quit_with_ctrl_d(inline)
    finally:
        inline.close()
    r = run_cli(w, [w.repo], env=w.env(NO_COLOR="1"), stdin="/cost\n/status\n/quit\n")
    expect_no_escapes("piped sheets", r.stdout)
    if "COST THIS SESSION" not in r.stdout or "STATUS" not in r.stdout or ESC_CLOSE.search(r.stdout):
        raise Fail(f"piped sheets are printed whole, with no key hint:\n{r.stdout}")


ROW_WRITE = re.compile(r"\x1b\[(\d+);1H\x1b\[2K")
RULE_GLYPHS = re.compile(r"[─━]")


def row_writes(raw):
    """Each full-screen row write in `raw` bytes, in order: (row, its text without escapes)."""
    text = raw.decode("utf-8", "replace")
    starts = list(ROW_WRITE.finditer(text))
    ends = [m.start() for m in starts[1:]] + [len(text)]
    return [(int(m.group(1)), strip_known_escapes(text[m.end():end])) for m, end in zip(starts, ends)]


@scenario
def a_sheet_opens_with_its_rule_drawn_a_few_cells_at_a_time(w):
    """Full screen, a sheet does not just appear: the screen behind dims, then its top rule is
    drawn out from the centre over a few frames while its rows ink in, and it settles on the
    whole sheet. Two frames of the rule's row are compared: an early one part drawn, the last
    one whole. Closing is instant: the box is gone in the next frame."""
    p = Pty(w, [w.repo], "sheet-motion", env=w.env(JEV_INLINE=None), cols=120, rows=30)
    try:
        p.expect("ask anything", 15, "the input")
        p.settle(0.5)
        mark = len(p.raw)
        p.send("/cost\r")
        p.expect("COST THIS SESSION", 10, "the /cost sheet")
        p.settle(0.6)
        writes = row_writes(p.raw[mark:])
        rows = [r for r, t in writes if "COST THIS SESSION" in t]
        if not rows:
            raise Fail(f"the sheet's rule row was never written:\n{p.tail()}")
        rule_row = rows[-1]
        frames = [t for r, t in writes if r == rule_row]
        last = len(RULE_GLYPHS.findall(frames[-1]))
        partial = [t for t in frames[:-1] if 0 < len(RULE_GLYPHS.findall(t)) < last]
        if not partial:
            raise Fail(f"the rule should be drawn over several frames, got {len(frames)} writes of its row:\n" + "\n".join(repr(f) for f in frames))
        if "COST THIS SESSION" in partial[0] and len(partial) == 1:
            raise Fail(f"the rule's first frames should show only part of it: {partial!r}")
        p.settle(CARD_GRACE)
        mark = len(p.raw)
        p.send("\x1b")
        wait_until(p, lambda p: "ask anything" in p.printed_since(mark), 5)
        p.settle(0.4)
        after = row_writes(p.raw[mark:])
        if any("COST THIS SESSION" in t for _, t in after):
            raise Fail(f"closing is instant, with no frames of the sheet:\n{after!r}")
        p.send("\x04")
        p.wait_exit(10)
    finally:
        p.close()


@scenario
def the_header_draws_in_and_the_panel_folds_as_the_terminal_narrows(w):
    """Full screen, the header's rules draw in over the first frames (its words at once) and
    settle whole. Narrowed below 110 columns, the side panel shrinks over a few frames (its
    dashed rule moves right) and is gone, leaving the strips."""
    p = Pty(w, [w.repo], "fold-motion", env=w.env(JEV_INLINE=None), cols=130, rows=30)
    try:
        p.expect("ask anything", 15, "the input")
        p.settle(0.6)
        header = [t for r, t in row_writes(p.raw) if r == 1 and "JEV" in t]
        if not header:
            raise Fail(f"the header row was never written:\n{p.tail()}")
        last = len(RULE_GLYPHS.findall(header[-1]))
        if not any(len(RULE_GLYPHS.findall(t)) < last for t in header[:-1]):
            raise Fail("the header's rules should draw in over several frames, got:\n" + "\n".join(repr(t) for t in header))
        if any(not t.startswith("JEV") for t in header):
            raise Fail(f"the header's words show at once: {header!r}")
        mark = len(p.raw)
        p.resize(100)
        p.settle(0.8)
        writes = row_writes(p.raw[mark:])
        bars = {t.index("┊") for _, t in writes if "┊" in t}
        if len(bars) < 2:
            raise Fail(f"the panel should fold over several frames, its rule seen at columns {sorted(bars)}:\n{p.screen_tail()}")
        settled = dict(writes)
        if any("┊" in t for t in settled.values()):
            raise Fail("once folded, the panel is gone:\n" + "\n".join(f"      | {settled[r]}" for r in sorted(settled)))
        p.send("\x04")
        p.wait_exit(10)
    finally:
        p.close()


@scenario
def a_picker_opens_over_the_full_screen_and_enter_applies_the_choice(w):
    """Full screen, a bare `/model` opens the model picker: a filter line, `▸` on the current
    choice; ↓ then ⏎ pins the next model through the same `/model <target>` typing it runs.
    A bare `/mode` opens its picker and Esc closes it with nothing changed. Ctrl-P opens the
    command menu. Inline the same command still prints its sheet."""
    p = Pty(w, [w.repo], "picker", env=w.env(JEV_INLINE=None), cols=120, rows=40)
    try:
        p.expect("ask anything", 15, "the input")
        p.send("/model\r")
        p.expect("type to filter", 10, "the model picker's filter line")
        if not wait_until(p, lambda p: "▸ auto" in p.printed().split("type to filter")[-1], 5):
            raise Fail(f"the picker should open on the current choice (auto):\n{p.tail()}")
        p.settle(CARD_GRACE)
        p.send("\x1b[B")
        p.settle(0.4)
        p.send("\r")
        p.expect("model: claude:", 10, "the chosen model pinned, as /model claude:<model> says")
        p.settle(0.4)
        mark = len(p.raw)
        p.send("/mode\r")
        p.expect("shift-tab cycles", 10, "the mode picker")
        if not wait_until(p, lambda p: re.search(r"esc\]? +keep", p.printed_since(mark)), 5):
            raise Fail(f"the mode picker should offer esc keep:\n{p.tail()}")
        p.settle(CARD_GRACE)
        mark = len(p.raw)
        p.send("\x1b")
        wait_until(p, lambda p: "ask anything" in p.printed_since(mark), 5)
        p.settle(0.3)
        after = p.printed_since(mark)
        if "ask anything" not in after or "shift-tab cycles" in after:
            raise Fail(f"Esc should close the picker and draw the box again:\n{after[-1500:]}")
        if "mode: " in after:
            raise Fail(f"Esc should change nothing:\n{after[-1500:]}")
        p.send("\x10")
        p.expect("COMMANDS", 10, "Ctrl-P opens the command menu")
        p.send("\x1b")
        p.settle(0.3)
        p.send("\x15\x04")
        code = p.wait_exit(10)
        if code != 0:
            raise Fail(f"Ctrl-D should exit with 0, got {code}")
    finally:
        p.close()
    inline = Pty(w, [w.repo], "picker-inline")
    try:
        prompt_ready(inline)
        inline.send("/mode\r")
        inline.expect("/mode <name> switch", 10, "the /mode sheet printed inline with its commands")
        wait_prompt(inline, 5, "the prompt")
        inline.send("/mode plan\r")
        inline.expect("mode: plan", 10, "the typed argument still sets it")
        quit_with_ctrl_d(inline)
    finally:
        inline.close()


@scenario
def diff_opens_a_full_screen_viewer_that_esc_closes(w):
    """Full screen, `/diff` opens the viewer over the screen: the files on the left, the diff
    on the right, `[esc] close` at the bottom; Esc puts the screen back with the box."""
    p = Pty(w, [w.repo], "diff-viewer", env=w.env(JEV_INLINE=None), cols=120, rows=30)
    try:
        p.expect("ask anything", 15, "the input")
        p.send("edit a file quick\r")
        p.expect("/diff to review", 20, "the review hint")
        p.settle(0.5)
        opened = len(p.raw)
        p.send("/diff\r")
        p.expect("CHANGES", 10, "the viewer's header")

        # The viewer opens over a few frames (its rule draws while its rows ink in): look at
        # everything drawn since it was asked for, not only after the header's last frame.
        def viewer_drawn(p):
            shown = p.printed_since(opened)
            return "CHANGES" in shown and "new.txt" in shown and ESC_CLOSE.search(shown)

        if not wait_until(p, viewer_drawn, 5):
            raise Fail(f"the viewer should list new.txt and offer [esc] close:\n{p.tail()}")
        p.settle(CARD_GRACE)
        mark = len(p.raw)
        p.send("j")
        p.settle(0.4)
        p.send("\x1b")
        wait_until(p, lambda p: "ask anything" in p.printed_since(mark), 5)
        p.settle(0.3)
        after = p.printed_since(mark)
        if "ask anything" not in after:
            raise Fail(f"Esc should close the viewer and draw the box again:\n{after[-1500:]}")
        if "[j" in after.split("ask anything")[-1]:
            raise Fail("a key for the viewer was typed into the box")
        p.send("\x04")
        code = p.wait_exit(10)
        if code != 0:
            raise Fail(f"Ctrl-D should exit with 0, got {code}")
    finally:
        p.close()


@scenario
def commit_proposes_a_message_in_a_card_and_esc_commits_nothing(w):
    """Full screen, `/commit` asks the model for a message, shows it in a card with
    `[⏎] Commit`, `[e] edit message` and `[esc] cancel`; Esc leaves the repository as it was."""
    p = Pty(w, [w.repo], "commit-card", env=w.env(JEV_INLINE=None), cols=120, rows=34)
    try:
        p.expect("ask anything", 15, "the input")
        p.send("edit a file quick\r")
        p.expect("/diff to review", 20, "the review hint")
        p.settle(0.5)
        before = subprocess.run(["git", "rev-list", "--count", "--all"], cwd=w.repo, capture_output=True, text=True).stdout.strip()
        p.send("/commit\r")
        p.expect("edit message", 25, "the commit card")

        def card_drawn(p):
            card = p.printed().split("COMMIT")[-1]
            return ANSWER in card and "new.txt" in card

        if not wait_until(p, card_drawn, 5):
            raise Fail(f"the card should carry the proposed message and the file:\n{p.tail()}")
        p.settle(CARD_GRACE)
        p.send("\x1b")
        p.expect("commit cancelled", 10, "the cancel notice")
        after = subprocess.run(["git", "rev-list", "--count", "--all"], cwd=w.repo, capture_output=True, text=True).stdout.strip()
        if after != before:
            raise Fail(f"Esc must commit nothing: {before} commits before, {after} after")
        p.send("\x04")
        code = p.wait_exit(10)
        if code != 0:
            raise Fail(f"Ctrl-D should exit with 0, got {code}")
    finally:
        p.close()
    inline = Pty(w, [w.repo], "picker-inline")
    try:
        prompt_ready(inline)
        inline.send("/mode\r")
        inline.expect("/mode <name> switch", 10, "the /mode sheet printed inline with its commands")
        wait_prompt(inline, 5, "the prompt")
        inline.send("/mode plan\r")
        inline.expect("mode: plan", 10, "the typed argument still sets it")
        quit_with_ctrl_d(inline)
    finally:
        inline.close()




@scenario
def the_side_panel_names_each_workers_part_and_the_worker_view_switches_with_arrows(w):
    """Workers on record carry their part of the plan: the side panel shows it in the role
    column with the worker's state (running, done), and the worker view says it too. In the
    worker view, with an empty box, → goes to the next worker and ← back, offered as a key only
    when there is another worker."""
    workers = os.path.join(w.state, "jev-router", "workers")
    os.makedirs(workers, exist_ok=True)
    owner = {"pid": os.getpid(), "start": None}
    now_ms = int(time.time() * 1000)
    for wid, part, running, age in (("w9-1", "tests", True, 30_000), ("w9-2", "docs", False, 20_000)):
        record = {"worker_id": wid, "path": w.repo, "repo": w.repo, "provider": "codex", "model": "gpt-x", "created_ms": now_ms - age,
                  "running": running, "owner": owner, "part": {"title": part, "attempt": 1, "took_over": None}}
        with open(os.path.join(workers, f"{wid}.json"), "w") as f:
            json.dump(record, f)
    with open(os.path.join(workers, "w9-1.activity"), "w") as f:
        f.write("2\nBash cargo test importer")
    p = Pty(w, [w.repo], "team-parts", env=w.env(JEV_INLINE=None), cols=140, rows=34)
    try:
        p.expect("ask anything", 15, "the input")
        p.expect("tests", 10, "the running worker's part in the panel")
        p.expect("done", 10, "the finished worker's state in the panel")
        if not wait_until(p, lambda p: "w1 codex" in p.printed() and "w2 codex" in p.printed(), 5):
            raise Fail(f"the panel should name the workers by their short ids:\n{p.screen_tail()}")
        p.send("/worker w1\r")
        p.expect("running 0:", 10, "the worker view's status")
        p.expect("other worker", 10, "the ←→ key, since there is another worker")
        p.send("\x1b[C")
        p.expect("done, waiting for the planner", 10, "→ goes to w2")
        p.send("\x1b[D")
        p.expect("tests · ", 10, "← goes back to w1, its part in the status")
        p.send("\x1b")
        p.settle(0.4)
        p.send("\x04")
        code = p.wait_exit(10)
        if code != 0:
            raise Fail(f"Ctrl-D should exit with 0, got {code}")
    finally:
        p.close()
