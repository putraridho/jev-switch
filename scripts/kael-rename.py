#!/usr/bin/env python3
"""Rename what people see from jev-code to Kael, keeping the names that must not change yet.

Run it from the repository root: `python3 scripts/kael-rename.py`. It is safe to run again (on
a newer main, after other changes land): text it already changed no longer matches.

What changes, in Rust sources and in tests/golden (outside SKIP_DIRS and SKIP_FILES):
  - the command in usage lines, hints and error prefixes: `jev-code key` -> `kael key`,
    `jev-code: no prompt` -> `kael: no prompt`;
  - the product named in prose and on screen: "restart jev-code" -> "restart Kael", the
    session banner `Kael 1.2.0 · ...` and the header's `JEV ──` -> `KAEL ──`;
  - FIXUPS: a few exact edits the rules can't decide alone (a test's expected width, a
    title that wants a capital), each checked to match before it is applied.

What is kept (the keep-list), and why:
  - KEEP_PATTERNS: release asset names (`jev-code-v1.2.0-linux-x86_64.tar.gz`), the installed
    program files and package names, which change only with a release (step 4);
  - SKIP_FILES: files whose every mention is one of those names, or an old name read for
    compatibility (the folder and setting names Kael still accepts), or the `jev-code` model
    alias that Claude Code sessions started by jev-claude select;
  - Jev with a capital J and JEV_ names: TypeSafe's Jev service, its key (JEV_API_KEY, the
    "JEV KEY" card), its URL and the jev-1.x models are not renamed; JEV_ settings already
    answer to their KAEL_ names.
"""
import pathlib
import re
import subprocess
import sys

SKIP_DIRS = (
    "crates/gateway/",
    "tests/golden/gateway/",
)

SKIP_FILES = {
    "crates/shared/src/domain/kael_names.rs",
    "crates/shared/src/application/kael_paths.rs",
    "crates/shared/src/infrastructure/env_file.rs",
    "crates/tui/src/app/release_update.rs",
    "crates/tui/src/app/uninstall.rs",
    "crates/tui/src/app/key_setup.rs",
    "crates/gateway/src/domain/model_choice.rs",
    "crates/gateway/src/infrastructure/anthropic_wire.rs",
    "crates/gateway/src/infrastructure/haiku_adaptation.rs",
    "crates/gateway/src/interface/http/proxy_handler.rs",
    "crates/providers/src/infrastructure/probe_facts.rs",
    "crates/orchestration/src/domain/orchestration_gate.rs",
    "xtask/src/baseline.rs",
    "xtask/src/router_ab/mod.rs",
    "scripts/kael-rename.py",
    "src/bin/gateway.rs",
}

KEEP_PATTERNS = [
    r"jev-code-(?=[v{$])",
    r"\.jev-code\.old",
    r"fake-jev-code",
    r"\.config/jev-code",
    r"jev-code(?=\.exe)",
    r"JEV_CODE_\w+",
    r"\(jev-router\)",
    r"apt-get remove jev-code",
    r"remove jev-code\)",
    r"Apps > jev-code",
    r"\b(?:[Oo]lder|[Oo]ld|former|earlier) `?jev-code`?",
    r"`jev-code` model",
    r"\bjev-code\[1m\]",
    r'"jev-code", "this repo"',
    r"`kael` or `jev-code`",
]

COMMAND_WORDS = r"(?:(?:key|doctor|check|ext|update|uninstall|agents|trial)\b|-c\b|-p\b|-u\b|--|\[|<)"

RULES = [
    (re.compile(r"usage: jev-code\b"), "usage: kael"),
    (re.compile(r'(?<=["(])jev-code:'), "kael:"),
    (re.compile(r"(?<=\\n)jev-code:"), "kael:"),
    (re.compile(r'"jev-code"'), '"kael"'),
    (re.compile(r"\bjev-code (?=" + COMMAND_WORDS + ")"), "kael "),
    (re.compile(r"\bthis jev-code\b(?!-)"), "this copy of Kael"),
    (re.compile(r"`jev-code`'s\b"), "Kael's"),
    (re.compile(r"`jev-code`"), "`kael`"),
    (re.compile(r"\bjev-code's\b"), "Kael's"),
    (re.compile(r"\bjev-code\b(?!-)"), "Kael"),
    (re.compile(r"\bJEV\b(?=(?: ──| \\u\{2500\}|\"|\)| ·))"), "KAEL"),
]


FIXUPS = [
    ("crates/backend/src/infrastructure/claude/claude_cli/tests/command.rs", 'SESSION_NOTE.contains("kael")', 'SESSION_NOTE.contains("Kael")'),
    ("crates/backend/src/infrastructure/codex/codex_cli/app_server.rs", '"title": "kael"', '"title": "Kael"'),
    ("crates/tui/src/render/look.rs", 'header("jev", &["~/p/jev"', 'header("kael", &["~/p/jev"'),
    ("crates/tui/src/views/frontend_view/tests/motion.rs", 'header(t0).starts_with("JEV ")', 'header(t0).starts_with("KAEL ")'),
    ("crates/tui/src/views/frontend_view/tests/header.rs", "render(&a, 102, Instant::now(), OFF)", "render(&a, 103, Instant::now(), OFF)"),
    ("crates/tui/src/render/screens.rs", '"━━ STATUS ───────────────────────────────────────────── 1 turn', '"━━ STATUS ───────────────────────────────────────── 1 turn'),
    ("xtask/src/pty_ux/scenarios/input_output.rs", '!r.stdout.contains("kael") || !r.stdout.contains("Routing")', '!r.stdout.contains("Kael") || !r.stdout.contains("Routing")'),
    ("crates/tui/src/app/key_setup.rs", '.unwrap_or_else(|| "jev-code".into())', '.unwrap_or_else(|| "kael".into())'),
    ("crates/orchestration/src/interface/mcp/daemon.rs", "the planner, the Kael and the terminal", "the planner, the Kael session and the terminal"),
    ("crates/orchestration/src/domain/orchestration_gate.rs", "/// When jev-code orchestrates:", "/// When Kael orchestrates:"),
    ("crates/orchestration/src/domain/orchestration_gate.rs", "keeps two `jev-code` sessions", "keeps two Kael sessions"),
    ("tests/golden/backend/codex_args.txt", '"title":"kael"', '"title":"Kael"'),
    ("crates/judgment/src/application/judge/provider.rs", '["jev-code", "this repo"', '["kael", "jev-code", "this repo"'),
    ("crates/session/src/application/export.rs", '{ "kael" } else', '{ "Kael" } else'),
    ("crates/session/src/domain/session_log.rs", '{ "kael".to_string() } else', '{ "Kael".to_string() } else'),
    ("crates/tui/src/app/code/shell_commands.rs", "or set JEV_CODE_CONFIG_DIR)", "or set KAEL_CONFIG_DIR)"),
    ("crates/tui/src/cli_args.rs", 'pub const HELP: &str = "kael: a coding agent', 'pub const HELP: &str = "Kael: a coding agent'),
    ("crates/tui/src/tty/title.rs", '{ "kael" } else { name }', '{ "Kael" } else { name }'),
    ("crates/tui/src/views/status_facts/startup.rs", 'lk.strong("kael")', 'lk.strong("Kael")'),
    ("crates/tui/src/app/code/entry.rs", 'println!("Kael {}", env!("CARGO_PKG_VERSION"))', 'println!("kael {}", env!("CARGO_PKG_VERSION"))'),
    ("xtask/src/pty_ux/scenarios/commands.rs", 'v.stdout.starts_with("Kael ")', 'v.stdout.starts_with("kael ")'),
    ("crates/tui/src/views/frontend_view/header.rs", 'const BRAND: &str = "jev";', 'const BRAND: &str = "kael";'),
    ("crates/tui/src/views/frontend_view/header.rs", "/// `JEV ── ~/Playground", "/// `KAEL ── ~/Playground"),
    ("crates/tui/src/render/look.rs", "/// The header threaded with rules: `JEV ──", "/// The header threaded with rules: `KAEL ──"),
    ("crates/acp/src/interface/server.rs", 'AgentInfo { name: "jev", title: "Jev router",', 'AgentInfo { name: "kael", title: "Kael",'),
    ("crates/acp/src/interface/ui.rs", "/// A line of jev's own,", "/// A line of Kael's own,"),
    ("crates/acp/src/interface/ui.rs", '{lead}[jev] {line}', '{lead}[kael] {line}'),
    ("xtask/src/acp_test/mod.rs", "[jev] ", "[kael] "),
    ("crates/tui/src/views/frontend_view/activity.rs", '"{} not jev-tracked"', '"{} not tracked by Kael"'),
    ("crates/tui/src/views/frontend_view/activity.rs", 'contains("NOT JEV-TRACKED")', 'contains("NOT TRACKED BY KAEL")'),
]


def protect(text):
    saved = []

    def hold(m):
        saved.append(m.group(0))
        return f"\x00{len(saved) - 1}\x00"

    for pattern in KEEP_PATTERNS:
        text = re.sub(pattern, hold, text)
    return text, saved


def restore(text, saved):
    return re.sub(r"\x00(\d+)\x00", lambda m: saved[int(m.group(1))], text)


def rename(text):
    text, saved = protect(text)
    for rule, new in RULES:
        text = rule.sub(new, text)
    return restore(text, saved)


def main():
    files = subprocess.run(["git", "ls-files", "*.rs", "tests/golden/*.txt"], capture_output=True, text=True, check=True).stdout.split()
    changed = 0
    for name in files:
        if name in SKIP_FILES or name.startswith(SKIP_DIRS):
            continue
        path = pathlib.Path(name)
        old = path.read_text()
        new = rename(old)
        if new != old:
            path.write_text(new)
            changed += 1
    for name, old, new in FIXUPS:
        path = pathlib.Path(name)
        text = path.read_text()
        if new in text and old not in text:
            continue
        if old not in text:
            sys.exit(f"fixup not found in {name}: {old}")
        path.write_text(text.replace(old, new))
    print(f"renamed jev-code in {changed} files", file=sys.stderr)


if __name__ == "__main__":
    main()
