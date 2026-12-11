"""Decide what the local gate has to run for the files a branch changed.

scripts/check.sh runs this outside CI. It prints shell assignments:

    full=1           run every step (the gate itself, the toolchain or the root package changed)
    engine="..."     engine packages to clippy and test (touched crates and their dependents)
    flashboard="..." Flashboard crates to clippy and test
    pty=1            the terminal UX suite has to run
    native=1         Flashboard native (dashboard/native, its own GPUI workspace: clippy, tests and the real-binary smoke
                     test), the dashboard crates it uses, or its end-to-end scripts changed

With --ci it scopes a pull request's CI run (.github/workflows/ci.yml) by whole areas: any
engine change runs the whole gate, any Flashboard crate change runs every Flashboard crate.

Usage: python3 -I scripts/gate_scope.py [--ci] [file ...]   (no files: read them from git)

Without files it reads the branch's changes since it left JEV_SCOPE_BASE (default origin/main).
CI sets it to the pull request's own base: a pull request stacked on another branch is scoped
by what it adds to that branch, not by everything the branch below it changed since main.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

FLASHBOARD = {"jev-usage-core", "jev-usage-io", "jev-chat-core", "jev-chat-io"}

FULL_PREFIXES = (
    "Cargo.toml",
    "Cargo.lock",
    ".cargo/",
    "rust-toolchain",
    "src/",
    "tests/",
    "crates/testkit/",
    "scripts/check.sh",
    "scripts/gate_scope.py",
    "scripts/cached-test.sh",
    ".github/workflows/ci.yml",
    ".github/actions/",
    # What ships: a change to how releases are made, or to the packaged app's layout, is
    # checked against everything, never a slice.
    ".github/workflows/release",
    "dashboard/packaging/",
)

PTY_PREFIXES = ("scripts/test_pty_ux.py", "scripts/pty_ux/")

NATIVE_PREFIXES = ("dashboard/native/", "dashboard/crates/", "dashboard/clippy.toml", "dashboard/e2e/smoke/",
                   "dashboard/fixtures/", "dashboard/scripts/measure-idle.sh")

# The fixtures are read by the Flashboard crates' tests, which no crate folder owns.
FIXTURES_PREFIX = "dashboard/fixtures/"


def changed_files() -> list[str]:
    """Files changed on this branch since it left its base (JEV_SCOPE_BASE, default origin/main),
    committed or not."""
    def lines(*args: str) -> list[str]:
        out = subprocess.run(["git", *args], capture_output=True, text=True, check=False)
        return out.stdout.splitlines() if out.returncode == 0 else []

    base = lines("merge-base", "HEAD", os.environ.get("JEV_SCOPE_BASE") or "origin/main")
    files = lines("diff", "--name-only", base[0]) if base else []
    files += lines("diff", "--name-only", "HEAD")
    files += lines("ls-files", "-o", "--exclude-standard")
    return sorted(set(files))


def workspace() -> tuple[dict[str, str], dict[str, set[str]]]:
    """Each workspace package's folder, and the workspace packages that depend on each one."""
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"], text=True))
    root = Path(meta["workspace_root"])
    folders: dict[str, str] = {}
    for package in meta["packages"]:
        folder = Path(package["manifest_path"]).parent.relative_to(root).as_posix()
        folders[package["name"]] = "" if folder == "." else folder + "/"
    by_path = {Path(p["manifest_path"]).parent.resolve(): p["name"] for p in meta["packages"]}
    dependents: dict[str, set[str]] = {name: set() for name in folders}
    for package in meta["packages"]:
        for dep in package["dependencies"]:
            path = dep.get("path")
            if path and Path(path).resolve() in by_path:
                dependents[by_path[Path(path).resolve()]].add(package["name"])
    return folders, dependents


def owner(path: str, folders: dict[str, str]) -> str | None:
    """The workspace package (not the root) whose folder holds the file."""
    best = None
    for name, folder in folders.items():
        if folder and path.startswith(folder) and (best is None or len(folder) > len(folders[best])):
            best = name
    return best


def with_dependents(names: set[str], dependents: dict[str, set[str]]) -> set[str]:
    seen = set(names)
    todo = list(names)
    while todo:
        for user in dependents.get(todo.pop(), ()):
            if user not in seen:
                seen.add(user)
                todo.append(user)
    return seen


def scope(files: list[str], folders: dict[str, str], dependents: dict[str, set[str]]) -> dict[str, str]:
    if not files or any(f.startswith(FULL_PREFIXES) for f in files):
        return {"full": "1"}
    touched = {name for name in (owner(f, folders) for f in files) if name}
    affected = with_dependents(touched, dependents)
    engine = sorted(name for name in affected if name not in FLASHBOARD)
    if engine:
        affected.add("jev-router")
        engine = sorted(name for name in affected if name not in FLASHBOARD)
    flashboard = sorted(name for name in affected if name in FLASHBOARD)
    if any(f.startswith(FIXTURES_PREFIX) for f in files):
        flashboard = sorted(FLASHBOARD)
    pty = bool(engine) or any(f.startswith(PTY_PREFIXES) for f in files)
    native = any(f.startswith(NATIVE_PREFIXES) for f in files)
    return {
        "full": "0",
        "engine": " ".join(engine),
        "flashboard": " ".join(flashboard),
        "pty": "1" if pty else "0",
        "native": "1" if native else "0",
    }


def ci_scope(local: dict[str, str]) -> dict[str, str]:
    """Widen a local scope for a pull request's CI run: whole areas only, so the run keeps full
    coverage of what the branch touches."""
    if local["full"] == "1" or local["engine"]:
        return {"full": "1"}
    return {**local, "flashboard": " ".join(sorted(FLASHBOARD)) if local["flashboard"] else ""}


def main() -> None:
    args = sys.argv[1:]
    ci = args[:1] == ["--ci"]
    files = (args[1:] if ci else args) or changed_files()
    try:
        folders, dependents = workspace()
        result = scope(files, folders, dependents)
    except (OSError, subprocess.CalledProcessError, ValueError):
        result = {"full": "1"}
    if ci:
        result = ci_scope(result)
    for key, value in result.items():
        print(f"{key}='{value}'")


if __name__ == "__main__":
    main()
