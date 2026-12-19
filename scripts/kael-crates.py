#!/usr/bin/env python3
"""Rename the workspace's packages and libraries from jev-* to kael-*.

Run it from the repository root: `python3 scripts/kael-crates.py`, then `cargo check` to refresh
Cargo.lock. It is safe to run again (on a newer main, after other changes land): text it already
changed no longer matches.

What changes:
  - the root package `jev-router` (library `jev_router`) becomes `kael` (library `kael`);
  - every crate under crates/ goes from `jev-<name>` (library `jev_<name>`) to `kael-<name>`
    (`kael_<name>`): in the manifests (the package's `name`, never a binary's, dependency keys,
    `<crate>/testing` features),
    in Rust paths (`use jev_shared::...`), in `-p` arguments of cargo commands, and in the
    places that list package names (xtask's gate scope, the architecture test);
  - the same names in the architecture and development docs.

What is kept, and why:
  - eval/: its tasks run the tests of older commits, where the packages still have their old
    names;
  - CHANGELOG.md, NEXT.md and docs/CHANGELOG.md: history is not rewritten;
  - docs/architecture/DDD.md keeps the names it was written with, apart from a note at its top
    and the Flashboard contract in 4.4, which FIXUPS bring up to date;
  - the jev-* names that are not packages: the older program names (jev-chat, jev-gateway,
    jev-acp), the jev-router state and share folders, the jev-code model alias and TypeSafe's
    Jev (JEV_API_KEY, the jev_service checks).
"""
import pathlib
import re
import subprocess
import sys

CRATES = [
    "acp", "approval", "backend", "calibration", "catalog", "changes", "chat", "checks", "doctor",
    "embed", "gateway", "judgment", "orchestration", "providers", "routing", "session", "shared",
    "testkit", "tui", "turn",
]
NAMES = "|".join(CRATES)

SKIP_PREFIXES = ("eval/",)
SKIP_FILES = {
    "CHANGELOG.md",
    "NEXT.md",
    "docs/CHANGELOG.md",
    "docs/architecture/DDD.md",
    "scripts/kael-crates.py",
    "Cargo.lock",
}
TEXT_SUFFIXES = (".rs", ".toml", ".sh", ".yml", ".yaml", ".py", ".md", ".ps1", ".json")

RULES = [
    (re.compile(r"\bjev_router\b"), "kael"),
    (re.compile(rf"\bjev_({NAMES})\b"), r"kael_\1"),
    (re.compile(r"(-p |--package )jev-router\b"), r"\1kael"),
    (re.compile(rf"(-p |--package )jev-({NAMES})\b"), r"\1kael-\2"),
    (re.compile(rf"\bjev-({NAMES})/testing\b"), r"kael-\1/testing"),
    (re.compile(rf'package = "jev-({NAMES})"'), r'package = "kael-\1"'),
]

PACKAGE_NAME = re.compile(rf'^(\[package\]\n(?:[^\[\n].*\n|\n)*?)name = "jev-(router|{NAMES})"$', re.M)
DEPENDENCY = re.compile(rf"^jev-({NAMES}) = ", re.M)


def package_name(match):
    name = "kael" if match.group(2) == "router" else f"kael-{match.group(2)}"
    return f'{match.group(1)}name = "{name}"'


DDD = "docs/architecture/DDD.md"
FIXUPS = [
    (
        DDD,
        "This document moves no code.\n",
        "This document moves no code.\n\n"
        "Since 2026-12-19 the packages are named `kael` (the root, `jev-router` here) and\n"
        "`kael-<context>` (library `kael_<context>`). The rest of this document keeps the names it was\n"
        "written with; section 4.4, the contract with Flashboard, gives the current ones.\n",
    ),
    (
        DDD,
        "`crates/embed` (package `jev-embed`, library `jev_embed`) is the engine's one stable surface\nfor other programs. These three names are final.",
        "`crates/embed` (package `kael-embed`, library `kael_embed`) is the engine's one stable surface\n"
        "for other programs. These three names are final. They changed once, from `jev-embed` and\n"
        "`jev_embed`, when the product was renamed Kael (2026-12-19); the only line of Flashboard's\n"
        "that names them is the `package =` below.",
    ),
    (DDD, "(`let _: fn() -> Option<PathBuf> = jev_embed::state_dir;`)", "(`let _: fn() -> Option<PathBuf> = kael_embed::state_dir;`)"),
    (DDD, 'jev-engine = { package = "jev-embed", path = "../../../crates/embed" }', 'jev-engine = { package = "kael-embed", path = "../../../crates/embed" }'),
    (DDD, "names no `jev-*` engine crate except `jev-embed` in `usage-io`", "names no `kael-*` engine crate except `kael-embed` in `usage-io`"),
    ("tests/architecture.rs", 'word.strip_prefix("jev-")', 'word.strip_prefix("kael-")'),
    ("xtask/src/gate_scope.rs", '"jev-embed jev-router jev-turn"', '"kael kael-embed kael-turn"'),
    ("tests/architecture.rs", 'token.text.strip_prefix("jev_")', 'token.text.strip_prefix("kael_")'),
    ("tests/architecture.rs", "and `jev_<other>` (another context's", "and `kael_<other>` (another context's"),
    ("tests/architecture.rs", "depends on jev-{dep}, which", "depends on kael-{dep}, which"),
    ("tests/architecture.rs", "dev-depends on jev-{dep}, which", "dev-depends on kael-{dep}, which"),
    (
        "Cargo.toml",
        'description = "A Jev-gated router for Claude Code: a gateway for jev-claude that routes between Claude models, and jev-code, a terminal agent',
        'description = "Kael: kael-claude, a gateway that routes Claude Code between Claude models, and kael, a terminal agent',
    ),
]


def gate_scope_literals(text):
    text = re.sub(r'"jev-router"', '"kael"', text)
    return re.sub(rf'"jev-({NAMES})"', r'"kael-\1"', text)


def rename(name, text):
    for pattern, repl in RULES:
        text = pattern.sub(repl, text)
    if name.endswith("Cargo.toml"):
        text = PACKAGE_NAME.sub(package_name, text)
        text = DEPENDENCY.sub(r"kael-\1 = ", text)
    if name == "xtask/src/gate_scope.rs":
        text = gate_scope_literals(text)
    return text


def main():
    files = subprocess.run(["git", "ls-files"], capture_output=True, text=True, check=True).stdout.split()
    changed = 0
    for name in files:
        if name in SKIP_FILES or name.startswith(SKIP_PREFIXES) or not name.endswith(TEXT_SUFFIXES):
            continue
        path = pathlib.Path(name)
        old = path.read_text()
        new = rename(name, old)
        if new != old:
            path.write_text(new)
            changed += 1
    for name, old, new in FIXUPS:
        path = pathlib.Path(name)
        text = path.read_text()
        if new in text:
            continue
        if old not in text:
            sys.exit(f"fixup not found in {name}: {old}")
        path.write_text(text.replace(old, new))
    print(f"renamed packages in {changed} files", file=sys.stderr)


if __name__ == "__main__":
    main()
