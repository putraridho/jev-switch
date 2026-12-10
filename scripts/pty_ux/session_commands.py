"""Scenarios: the session commands (/new, /sessions, /project, /profile, /copy, /export, /replay,
/edit, /terminal-setup). Each asserts what the command did, not just that it printed."""

import base64
import glob
import os

from .harness import *  # noqa: F401,F403


def one_turn(w, name, then=None):
    """Start jev-code, run one turn, hand the live Pty to `then`, quit."""
    p = Pty(w, [w.repo], name)
    try:
        prompt_ready(p)
        ask(p, "explain quick")
        if then:
            then(p)
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def new_starts_a_session_without_the_old_title(w):
    def then(p):
        mark = len(p.raw)
        p.send("/new\r")
        p.expect("✓ new session", 10, "the confirmation")
        wait_prompt(p, 5, "the prompt")
        headers = [l for l in p.printed_since(mark).splitlines() if l.startswith("JEV ──")]
        if not headers or "Explain quick" in headers[-1]:
            raise Fail(f"the header after /new should be the new session's, with no title: {headers}")

    one_turn(w, "new", then)


@scenario
def sessions_lists_the_saved_session_with_its_turns(w):
    def then(p):
        p.send("/sessions\r")
        p.expect("SESSIONS", 10, "the sessions sheet")
        p.expect("Explain quick", 10, "the saved session's title")
        p.expect("1 turn", 10, "its turn count")

    one_turn(w, "sessions", then)


@scenario
def project_reports_the_folder_it_has_no_checks_for_and_keeps_a_note(w):
    p = Pty(w, [w.repo], "project")
    try:
        prompt_ready(p)
        p.send("/project\r")
        p.expect("PROJECT", 10, "the project sheet")
        p.expect("no checks to run", 10, "the missing checks")
        wait_prompt(p, 5, "the prompt")
        p.send("/project note use tabs here\r")
        wait_prompt(p, 5, "the prompt")
        p.send("/project\r")
        p.expect("1 note", 10, "the note count after adding one")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def profile_switches_the_mode_and_the_choice_is_shown(w):
    p = Pty(w, [w.repo], "profile")
    try:
        prompt_ready(p)
        p.send("/profile\r")
        p.expect("▸ standard", 10, "the current profile marked")
        wait_prompt(p, 5, "the prompt")
        p.send("/profile careful\r")
        wait_prompt(p, 5, "the prompt")
        p.send("/profile\r")
        p.expect("▸ careful", 10, "the switched profile marked")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def copy_puts_the_last_answer_on_the_clipboard(w):
    def then(p):
        mark = len(p.raw)
        p.send("/copy\r")
        p.expect("✓ sent the last answer", 10, "the confirmation")
        wait_prompt(p, 5, "the prompt")
        want = base64.b64encode(ANSWER.encode()).decode().encode()
        if b"\x1b]52;c;" + want not in p.raw[mark:]:
            raise Fail(f"the terminal clipboard (OSC 52) should receive the answer {ANSWER!r}")

    one_turn(w, "copy", then)


@scenario
def export_saves_the_session_as_markdown_with_the_answer(w):
    def then(p):
        p.send("/export\r")
        p.expect("✓ saved 1 turns to", 10, "the confirmation")
        wait_prompt(p, 5, "the prompt")

    one_turn(w, "export", then)
    files = glob.glob(os.path.join(w.repo, "jev-session-*.md"))
    if len(files) != 1:
        raise Fail(f"/export should write one Markdown file in the project: {files}")
    text = open(files[0]).read()
    if "explain quick" not in text.lower() or ANSWER not in text:
        raise Fail(f"the export should hold the question and the answer:\n{text}")


@scenario
def replay_reads_a_saved_session_back(w):
    one_turn(w, "replay-1")
    p = Pty(w, [w.repo], "replay-2")
    try:
        prompt_ready(p)
        p.send("/replay 1\r")
        p.expect(ANSWER, 10, "the saved answer read back")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def edit_sends_what_the_editor_wrote(w):
    editor = os.path.join(w.bin, "fake-editor")
    with open(editor, "w") as f:
        f.write('#!/bin/sh\nprintf "explain quick" > "$1"\n')
    os.chmod(editor, 0o755)
    p = Pty(w, [w.repo], "edit", env=w.env(EDITOR=editor))
    try:
        prompt_ready(p)
        p.send("/edit\r")
        p.expect(ANSWER, 20, "the answer to the message the editor wrote")
        wait_prompt(p, 10, "the prompt")
        quit_with_ctrl_d(p)
    finally:
        p.close()


@scenario
def terminal_setup_names_the_terminal_and_the_snippet(w):
    r = Pty(w, [w.repo], "termsetup", env=w.env(TERM_PROGRAM="ghostty"))
    try:
        prompt_ready(r)
        r.send("/terminal-setup\r")
        r.expect("Shift-Enter for a new line", 10, "the explanation")
        quit_with_ctrl_d(r)
    finally:
        r.close()
