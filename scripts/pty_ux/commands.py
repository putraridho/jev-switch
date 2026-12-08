"""Scenarios: permissions, doctor, sessions, mcp, workflows, skills, carried-over prefs."""

from .harness import *  # noqa: F401,F403


@scenario
def permissions_command_lists_adds_and_removes_rules(w):
    p = Pty(w, [w.repo], "permissions")
    try:
        prompt_ready(p)
        p.send("/permissions\r")
        p.expect("none yet", 10, "the empty list")
        wait_prompt(p, 5, "the prompt")
        p.send("/permissions allow Bash(ls:*)\r")
        p.expect("✓ allowed Bash(ls:*)", 10, "the confirmation")
        wait_prompt(p, 5, "the prompt")
        if settings_rules(w) != ["Bash(ls:*)"]:
            raise Fail(f"the rule should be in the project file: {settings_rules(w)}")
        p.send("/permissions remove Bash(ls:*)\r")
        p.expect("✓ removed Bash(ls:*)", 10, "the removal")
        wait_prompt(p, 5, "the prompt")
        if settings_rules(w) != []:
            raise Fail(f"the rule should be gone: {settings_rules(w)}")
        p.send("/permissions allow nonsense(\r")
        p.expect("not a permission rule", 10, "the refusal of a bad rule")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def doctor_exit_codes(w):
    r = run_cli(w, ["doctor", w.repo])
    if r.returncode != 0:
        raise Fail(f"doctor on a healthy fake setup should exit 0, got {r.returncode}:\n{r.stdout}{r.stderr}")
    if "claude is ready" not in r.stdout or "Jev is reachable" not in r.stdout:
        raise Fail(f"doctor should report claude and Jev:\n{r.stdout}")
    nokey = run_cli(w, ["doctor", w.repo], env=w.env(JEV_API_KEY=None))
    if nokey.returncode != 0:
        raise Fail(f"no Jev key is a valid mode (local rules), so doctor should exit 0, got {nokey.returncode}:\n{nokey.stdout}")
    if "Jev key not set" not in nokey.stdout or "JEV_API_KEY" not in nokey.stdout:
        raise Fail(f"doctor should say a key is optional and how to add one:\n{nokey.stdout}")
    broken = run_cli(w, ["doctor", w.repo], env=w.env(CLAUDE_BIN="/nonexistent/claude", PATH="/nonexistent"))
    if broken.returncode != 1:
        raise Fail(f"doctor with a Problem (no provider can run) should exit 1, got {broken.returncode}:\n{broken.stdout}")
    last = broken.stdout.strip().splitlines()[-1] if broken.stdout.strip() else ""
    if not (last.startswith("✗ ") and "problem" in last):
        raise Fail(f"doctor should close on its verdict line:\n{broken.stdout}")


@scenario
def arguments_help_version_and_errors_never_panic(w):
    h = run_cli(w, ["--help"])
    if h.returncode != 0 or "-p, --print" not in h.stdout or "doctor" not in h.stdout:
        raise Fail(f"--help: {h.returncode} {h.stdout[:300]!r}")
    for flag in ["--version", "-V", "-v"]:
        v = run_cli(w, [flag])
        if v.returncode != 0 or not v.stdout.startswith("jev-code "):
            raise Fail(f"{flag}: {v.returncode} {v.stdout!r}")
    bad = run_cli(w, ["--frobnicate"])
    if bad.returncode != 2 or "unknown option --frobnicate" not in bad.stderr or "panicked" in bad.stderr:
        raise Fail(f"an unknown flag is a usage error (2), got {bad.returncode}: {bad.stderr!r}")
    missing = run_cli(w, ["/definitely/not/a/dir"])
    if missing.returncode != 2 or "Can't open the project folder" not in missing.stderr:
        raise Fail(f"a missing directory should be explained (2), got {missing.returncode}: {missing.stderr!r}")
    nokey = run_cli(w, ["-p", "say hi quick", w.repo], env=w.env(JEV_API_KEY=None))
    if nokey.returncode != 0 or not nokey.stdout.strip() or "panicked" in nokey.stderr:
        raise Fail(f"without a Jev key a turn should still run on local rules, got {nokey.returncode}: {nokey.stdout!r} {nokey.stderr!r}")


@scenario
def continue_resumes_the_saved_session(w):
    # Session 1 has two turns. Session 2 starts, is offered session 1, ignores the offer and
    # types a prompt: that must NOT destroy session 1 (each session has its own file).
    p = Pty(w, [w.repo], "continue-1")
    try:
        prompt_ready(p)
        ask(p, "explain quick")
        ask(p, "explain again")
        quit_with_ctrl_d(p)
    finally:
        p.close()
    q = Pty(w, [w.repo], "continue-2")
    try:
        prompt_ready(q)
        if "previous session: 2 turns" not in q.visible() or "/resume" not in q.visible():
            raise Fail(f"a saved session should be offered at start:\n{q.tail()}")
        ask(q, "a different topic")
        quit_with_ctrl_d(q)
    finally:
        q.close()
    # -c loads the MOST RECENT session (session 2: one turn), and continues it in place.
    c = Pty(w, ["-c", w.repo], "continue-3")
    try:
        prompt_ready(c)
        if "resumed 1 turn" not in c.visible():
            raise Fail(f"-c should resume the most recent saved session:\n{c.tail()}")
        # /resume again steps back to the one before: the original two turns are still there.
        # A bare /resume shows even a single session to pick, so Esc can keep this one.
        c.send("/resume\r")
        c.expect("1 of 1 · this folder", 10, "the picker, even for one session")
        c.settle(0.3)
        if "resumed 2 turns" in c.visible():
            raise Fail(f"/resume must not switch before a choice:\n{c.tail()}")
        c.send("\r")
        c.expect("resumed 2 turns", 10, "the original session survived the newer one")
        quit_with_ctrl_d(c)
    finally:
        c.close()


@scenario
def rename_names_the_session_in_the_header_and_in_resume(w):
    p = Pty(w, [w.repo], "rename-1")
    try:
        prompt_ready(p)
        p.send("/rename\r")
        p.expect("This session has no name yet", 10, "/rename alone says how")
        wait_prompt(p, 5)
        ask(p, "explain quick")
        p.send("/rename parser   fix\r")
        p.expect("this session is now called \u201cparser fix\u201d", 10, "the confirmation")
        wait_prompt(p, 5)
        if not any("\u201cparser fix\u201d" in r and r.startswith("JEV \u2500\u2500") for r in p.vt.screen()):
            raise Fail(f"the header row should show the session's name:\n{p.screen_tail()}")
        quit_with_ctrl_d(p)
    finally:
        p.close()
    q = Pty(w, [w.repo], "rename-2")
    try:
        prompt_ready(q)
        ask(q, "another topic quick")
        q.send("/resume\r")
        q.expect("1 of 1 · this folder", 10, "the picker, even for one session")
        q.send("\r")
        q.expect("resumed 1 turn", 10, "the named session resumed")
        wait_prompt(q, 5)
        if not any("\u201cparser fix\u201d" in r and r.startswith("JEV \u2500\u2500") for r in q.vt.screen()):
            raise Fail(f"a resumed session keeps its name in the header row:\n{q.screen_tail()}")
        quit_with_ctrl_d(q)
    finally:
        q.close()


@scenario
def mcp_picker_shows_health_opens_a_card_and_logs_in(w):
    # Three servers under claude: the fake `claude mcp list` says docs is connected, tracker
    # needs a login and files failed.
    servers = {
        "docs": {"type": "http", "url": "https://docs.example/mcp"},
        "tracker": {"type": "http", "url": "https://tracker.example/mcp"},
        "files": {"command": "npx", "args": ["files-mcp"]},
    }
    with open(os.path.join(w.home, ".claude.json"), "w") as f:
        json.dump({"mcpServers": servers}, f)
    p = Pty(w, [w.repo], "mcp-picker")
    try:
        prompt_ready(p)
        p.send("/mcp\r")
        p.expect("MCP SERVERS", 10, "the picker opens")
        p.expect("checking servers", 5, "it says the check is running")
        p.expect("needs login", 10, "the health check fills in the rows")
        p.settle(0.5)
        screen = p.visible()
        # Each server's own row: its mark, name, where it is set up, transport and health.
        for row in [r"● docs +claude +http +connected", r"◌ tracker +claude +http +needs login", r"✗ files +claude +stdio +failed"]:
            if not re.search(row, screen):
                raise Fail(f"the list should have a row matching {row!r}:\n{p.screen_tail()}")
        # Esc leaves without doing anything.
        p.send("\x1b")
        wait_prompt(p, 5, "the prompt after Esc")
        # Type to find it, open its card, log in.
        p.send("/mcp\r")
        p.expect("MCP SERVERS", 10, "the picker opens again")
        p.settle(0.3)
        p.send("track")
        p.settle(0.5)
        p.send("\r")
        p.expect("Log in with claude", 10, "the card offers the login")
        p.send("\r")
        p.expect("Signed in to `tracker`", 10, "the login ran")
        wait_prompt(p, 5)
        with open(os.path.join(w.pids, "mcp-login.txt")) as f:
            if f.read().strip() != "tracker":
                raise Fail("`claude mcp login` should have been run for tracker")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def workflows_shows_orchestration_and_is_in_the_menu(w):
    p = Pty(w, [w.repo], "workflows")
    try:
        prompt_ready(p)
        p.send("/work")
        p.expect("/workflows", 5, "/workflows in the command menu")
        p.send("\x15")
        p.settle(0.2)
        p.send("/workflows\r")
        p.expect("RECENT DELEGATIONS", 10, "the workflows screen")
        # The screen is printed row by row: wait for its last row before reading it.
        p.expect("none in this project yet", 10, "the end of the workflows screen")
        shown = p.printed()
        for part in ("ORCHESTRATION", "/orchestrate off", "OPEN WORKERS", "none: nothing is running or waiting for review", "none in this project yet"):
            if part not in shown:
                raise Fail(f"/workflows should show {part!r}:\n{p.screen_tail()}")
        wait_prompt(p, 5)
        p.send("/workers\r")
        p.expect("OPEN WORKERS", 10, "/workers is the same screen")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def skill_starts_lists_shows_and_completes_a_skill(w):
    p = Pty(w, [w.repo], "skill")
    try:
        prompt_ready(p)
        p.send("/skill\r")
        p.expect("no skills yet", 10, "the empty state")
        wait_prompt(p, 5)
        p.send("/skill new db query the database\r")
        p.expect("started skill /db", 10, "the new skill")
        wait_prompt(p, 5)
        if not os.path.exists(os.path.join(w.repo, ".jev", "skills", "db", "SKILL.md")):
            raise Fail("the skill file should be written in the project")
        p.send("/skill\r")
        p.expect("1 found", 10, "the list")
        # The sheet is printed row by row: wait for its last row before reading it.
        p.expect("/skill show <name>", 10, "the end of the list")
        shown = p.printed()
        if "query the database" not in shown or "/skill show <name>" not in shown:
            raise Fail(f"the list should show the description and how to use it:\n{p.screen_tail()}")
        wait_prompt(p, 5)
        p.send("/skill show db\r")
        p.expect("run it: /skill db", 10, "the skill text")
        wait_prompt(p, 5)
        p.send("/skill ")
        p.expect("query the database", 5, "the skill and its description in the menu")
        p.send("\x15")
        p.settle(0.2)
        p.send("/skill dbb\r")
        p.expect("Did you mean /skill db?", 10, "the near-miss suggestion")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def the_permission_mode_carries_over_to_the_next_session(w):
    def start(args, name):
        p = Pty(w, args + [w.repo], name)
        prompt_ready(p)
        return p

    def hint(p):
        """The mode the status line starts with (`EDIT   …`)."""
        for row in reversed(p.vt.screen()):
            m = re.match(r"(ASK|EDIT|PLAN|AUTO)   ", row)
            if m:
                return m.group(1).lower()
        return None

    def wait_hint(p, want, timeout):
        deadline = time.time() + timeout
        while hint(p) != want and time.time() < deadline:
            p.settle(0.1)
        return hint(p)

    # /mode is kept: the next session starts in it, with no flag.
    p = start([], "mode-1")
    try:
        if hint(p) != "edit":
            raise Fail(f"a first session starts in edit mode:\n{p.tail()}")
        p.send("/mode auto\r")
        p.expect("mode: auto", 10, "/mode confirms")
        quit_with_ctrl_d(p)
    finally:
        p.close()
    # Shift-Tab is kept too, even when the line is thrown away: auto -> ask.
    q = start([], "mode-2")
    try:
        if hint(q) != "auto":
            raise Fail(f"the mode set with /mode should carry over:\n{q.tail()}")
        q.send("\x1b[Z")
        if wait_hint(q, "ask", 10) != "ask":
            raise Fail(f"shift-tab moves to the next mode:\n{q.screen_tail()}")
        q.settle(0.3)
        quit_with_ctrl_d(q)
    finally:
        q.close()
    # --mode wins for its own session but is not itself kept.
    r = start(["--mode", "plan"], "mode-3")
    try:
        if hint(r) != "plan":
            raise Fail(f"--mode should win over the kept mode:\n{r.tail()}")
        quit_with_ctrl_d(r)
    finally:
        r.close()
    t = start([], "mode-4")
    try:
        if hint(t) != "ask":
            raise Fail(f"the mode kept by Shift-Tab should carry over, and --mode should not replace it:\n{t.tail()}")
        quit_with_ctrl_d(t)
    finally:
        t.close()
    saved = os.path.join(w.state, "jev-router", "mode")
    if not os.path.isfile(saved) or os.stat(saved).st_mode & 0o777 != 0o600:
        raise Fail(f"the kept mode should be a private file at {saved}")


@scenario
def orchestrate_starts_on_and_it_and_provider_carry_over_to_the_next_session(w):
    def start(name):
        p = Pty(w, [w.repo], name)
        prompt_ready(p)
        return p

    def banner_routing(p):
        return "routing off" if "Claude only" in banner_line(p) else "routing on"

    # A first session: orchestration is on, routing is on. Turn both off.
    p = start("flags-1")
    try:
        p.send("/orchestrate\r")
        p.expect("\u25b8 on ", 10, "orchestration is on by default")
        if banner_routing(p) != "routing on":
            raise Fail(f"routing starts on:\n{p.tail()}")
        p.send("/orchestrate off\r")
        p.expect("orchestrate: off", 10, "/orchestrate off confirms")
        p.send("/provider off\r")
        p.expect("routing: off", 10, "/provider off confirms")
        p.send("/model codex\r")
        p.expect("model: codex", 10, "/model codex confirms")
        p.send("/effort high\r")
        p.expect("effort: high", 10, "/effort high confirms")
        p.send("/verify cargo check\r")
        p.expect("verify: command: cargo check", 10, "/verify confirms")
        wait_prompt(p, 10, "the prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()
    # The next one starts the way they were left.
    q = start("flags-2")
    try:
        if banner_routing(q) != "routing off":
            raise Fail(f"/provider off should carry over:\n{q.tail()}")
        q.send("/orchestrate\r")
        q.expect("\u25b8 off ", 10, "/orchestrate off should carry over")
        q.send("/model\r")
        q.expect("now codex", 10, "/model codex should carry over")
        q.send("\x1b")
        q.send("/effort\r")
        q.expect("effort: high", 10, "/effort high should carry over")
        q.send("\x1b")
        q.send("/verify\r")
        q.expect("verify: command: cargo check", 10, "/verify should carry over")
        q.send("/orchestrate on\r")
        q.expect("orchestrate: on", 10, "/orchestrate on confirms")
        q.send("/provider auto\r")
        q.expect("routing: on", 10, "/provider auto confirms")
        q.send("/model auto\r")
        q.expect("model: auto", 10, "/model auto confirms")
        q.send("/effort default\r")
        q.expect("effort: default", 10, "/effort default confirms")
        q.send("/verify off\r")
        q.expect("verify: off", 10, "/verify off confirms")
        wait_prompt(q, 10, "the prompt")
        quit_with_ctrl_d(q)
    finally:
        q.close()
    r = start("flags-3")
    try:
        if banner_routing(r) != "routing on":
            raise Fail(f"/provider auto should carry over:\n{r.tail()}")
        r.send("/orchestrate\r")
        r.expect("\u25b8 on ", 10, "/orchestrate on should carry over")
        r.send("\x1b")
        r.send("/verify\r")
        r.expect("verify: off", 10, "/verify off should carry over")
        quit_with_ctrl_d(r)
    finally:
        r.close()
    for name, want in (("orchestrate", "on"), ("routing", "on"), ("model", "auto"), ("effort", "default"), ("verify", "off")):
        path = os.path.join(w.state, "jev-router", name)
        if not os.path.isfile(path) or open(path).read() != want or os.stat(path).st_mode & 0o777 != 0o600:
            raise Fail(f"{path} should hold {want!r} and be private")


def model_asked(w, args_file):
    """The model a fake CLI was started with (`--model` for claude, `-m` for codex)."""
    path = os.path.join(w.pids, args_file)
    if not os.path.isfile(path):
        return None
    with open(path) as f:
        args = f.read().split("\n")
    for flag in ("--model", "-m"):
        if flag in args:
            return args[args.index(flag) + 1]
    return None


def turn_on(p, w, text, args_file, answer):
    """Run one turn and return the model the fake CLI behind `args_file` was asked for."""
    path = os.path.join(w.pids, args_file)
    if os.path.exists(path):
        os.remove(path)
    ask(p, text, answer)
    return model_asked(w, args_file)


@scenario
def model_switches_reach_the_next_turn_even_after_a_backend_rerouted_one(w):
    """Every way of switching `/model` changes the model the next turn's CLI is started with.
    When Codex's backend (the AI Controller) serves another model than the pinned one, the
    next turn is refused and says so; choosing codex again with `/model` is the answer, and
    the turn after it runs on codex with the chosen model."""
    w.add_codex()
    p = Pty(w, [w.repo], "model-switch")
    try:
        prompt_ready(p)
        p.send("/model codex:gpt-6.1-sol\r")
        p.expect("model: codex:gpt-6.1-sol", 10, "/model confirms")
        got = turn_on(p, w, "explain reroute please", "codex-args.txt", "FAKE CODEX ANSWER")
        if got != "gpt-6.1-sol":
            raise Fail(f"the pinned codex turn should ask for gpt-6.1-sol, codex got {got!r}")
        os.remove(os.path.join(w.pids, "codex-args.txt"))
        p.send("explain again\r")
        p.expect("rerouted by its backend", 10, "the pin the backend ignored is reported")
        wait_prompt(p, 10, "the prompt after the refusal")
        if model_asked(w, "codex-args.txt") is not None:
            raise Fail("a refused turn must not start codex")
        p.send("/model codex:gpt-6-luna\r")
        p.expect("model: codex:gpt-6-luna", 10, "/model confirms")
        got = turn_on(p, w, "explain third", "codex-args.txt", "FAKE CODEX ANSWER")
        if got != "gpt-6-luna":
            raise Fail(f"choosing codex again should run the next turn on it, codex got {got!r}:\n{p.tail()}")
        p.send("/model sonnet\r")
        p.expect("model: claude:claude-sonnet-5-5", 10, "/model sonnet confirms")
        got = turn_on(p, w, "explain fourth", "args.txt", ANSWER)
        if got != "claude-sonnet-5-5":
            raise Fail(f"/model sonnet should reach claude, it got {got!r}")
        quit_with_ctrl_d(p)
    finally:
        p.close()
    # The full screen's picker runs the same `/model`: filter, Enter, and the next turn has it.
    # The choice is kept: the next launch starts on it.
    q = Pty(w, [w.repo], "model-picker", env=w.env(JEV_INLINE=None), cols=130, rows=34)
    try:
        q.expect("ask anything", 15, "the input")
        q.send("/model\r")
        q.expect("now claude:claude-sonnet-5-5", 10, "the picker marks the kept choice")
        q.send("opus")
        q.settle(0.4)
        q.send("\r")
        q.expect("model: claude:claude-opus-5-5", 10, "Enter in the picker runs /model")
        os.remove(os.path.join(w.pids, "args.txt"))
        q.send("explain fifth\r")
        q.expect(ANSWER, 20, "the answer")
        q.settle(0.5)
        if model_asked(w, "args.txt") != "claude-opus-5-5":
            raise Fail(f"the model chosen in the picker should reach claude, it got {model_asked(w, 'args.txt')!r}")
        q.send("\x04")
        if q.wait_exit(10) != 0:
            raise Fail("Ctrl-D should exit with 0")
    finally:
        q.close()
    with open(os.path.join(w.jev_state, "model")) as f:
        if f.read() != "claude:claude-opus-5-5":
            raise Fail("the model chosen last should be kept for the next session")


@scenario
def a_message_steers_routing_for_one_turn_or_for_the_session(w):
    """"use codex" in a message runs that turn on codex and the route line says so. "From now
    on never use codex" keeps codex out of every later turn until "back to auto", and `/model
    asks` shows and drops it. A message that only mentions a provider claims nothing."""
    w.add_codex()
    p = Pty(w, [w.repo], "message-asks", env=w.env(COLUMNS="160"), cols=160)
    try:
        prompt_ready(p)
        if turn_on(p, w, "use codex to explain the parser", "codex-args.txt", "FAKE CODEX ANSWER") is None:
            raise Fail(f"a message asking for codex should run on codex:\n{p.tail()}")
        p.expect("using codex as you asked", 5, "the route line acknowledges the ask")
        mark = len(p.raw)
        if turn_on(p, w, "from now on never use codex. explain the lexer", "codex-args.txt", ANSWER) is not None:
            raise Fail("a turn after 'never use codex' must not start codex")
        p.expect("not using codex, as you asked (this session)", 5, "the route line says what it kept out")
        if turn_on(p, w, "explain the printer", "codex-args.txt", ANSWER) is not None:
            raise Fail(f"the session ask must hold for the next turn:\n{p.printed_since(mark)}")
        p.send("/model asks\r")
        p.expect("session: avoid codex", 10, "/model asks shows the session's asks")
        mark = len(p.raw)
        ask(p, "explain the integration with claude")
        if "using claude" in p.printed_since(mark):
            raise Fail(f"a mention must claim nothing:\n{p.printed_since(mark)}")
        ask(p, "back to auto please")
        p.expect("back to automatic routing, as you asked", 5, "the route line says routing was handed back")
        p.send("/model asks\r")
        p.expect("session: no asks", 10, "the session's asks are gone")
        quit_with_ctrl_d(p)
    finally:
        p.close()
