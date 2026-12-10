"""Decide what the local gate has to run for the files a branch changed.

scripts/check.sh runs this outside CI. It prints shell assignments:

    full=1           run every step (the gate itself, the toolchain or the root package changed)
    engine="..."     engine packages to clippy and test (touched crates and their dependents)
    flashboard="..." Flashboard crates to clippy and test
    ui=1             the Flashboard UI changed: pnpm check, lint and unit tests
    pty=1            the terminal UX suite has to run
    native=1         Flashboard native (dashboard/native, its own GPUI workspace: clippy, tests and the real-binary smoke
                     test), the dashboard crates it uses, or its end-to-end scripts changed
    specs="..."      Playwright specs to run locally ("all", or spec file names)

With --ci it scopes a pull request's CI run (.github/workflows/ci.yml) by whole areas: any
engine change runs the whole gate, any Flashboard crate change runs every Flashboard crate,
and `specs` stays empty because CI runs the screens in their own job. It adds:

    screens=1        the Flashboard UI changed: CI runs every screen spec

Usage: python3 -I scripts/gate_scope.py [--ci] [file ...]   (no files: read them from git)
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

FLASHBOARD = {"jev-usage-core", "jev-usage-io", "jev-chat-core", "jev-chat-io", "jev-dashboard"}

FULL_PREFIXES = (
    "Cargo.toml",
    "Cargo.lock",
    ".cargo/",
    "rust-toolchain",
    "src/",
    "tests/",
    "crates/testkit/",
    "scripts/check.sh",
    "scripts/check-ui.sh",
    "scripts/gate_scope.py",
    "scripts/cached-test.sh",
    ".github/workflows/ci.yml",
    ".github/actions/",
    # What ships: a change to how releases or baselines are made, or to the packaged app's
    # layout, is checked against everything, never a slice.
    ".github/workflows/release",
    ".github/workflows/screens-baselines.yml",
    "dashboard/packaging/",
    "dashboard/src-tauri/tauri.conf.json",
)

PTY_PREFIXES = ("scripts/test_pty_ux.py", "scripts/pty_ux/")

NATIVE_PREFIXES = ("dashboard/native/", "dashboard/crates/", "dashboard/clippy.toml", "dashboard/e2e/smoke/",
                   "dashboard/scripts/measure-idle.sh")

# Under the UI folders but about the native app: the smoke test and the idle measurement launch
# the `flashboard` binary, so a change to them runs the native steps, not the web UI's.
NOT_UI_PREFIXES = ("dashboard/e2e/smoke/", "dashboard/scripts/measure-idle.sh")

UI_PREFIXES = ("dashboard/src/", "dashboard/e2e/", "dashboard/fixtures/", "dashboard/package.json",
               "dashboard/pnpm-lock.yaml", "dashboard/vite", "dashboard/vitest", "dashboard/tsconfig",
               "dashboard/eslint", "dashboard/playwright", "dashboard/index.html", "dashboard/gallery.html",
               "dashboard/scripts/")

SPEC_RULES = (
    (("dashboard/src/screens/Chat", "dashboard/src/lib/components/chat/", "dashboard/src/lib/chat/"),
     ("chat.spec.ts",)),
    (("dashboard/src/screens/Settings", "dashboard/src/screens/settings/", "dashboard/src/lib/settings"),
     ("settings.spec.ts",)),
    (("dashboard/src/screens/ProviderDetail",), ("detail.spec.ts",)),
    (("dashboard/src/screens/Overview", "dashboard/src/lib/components/usage/"),
     ("usage.spec.ts", "detail.spec.ts", "history.spec.ts", "states.spec.ts")),
)


def changed_files() -> list[str]:
    """Files changed on this branch since it left origin/main, committed or not."""
    def lines(*args: str) -> list[str]:
        out = subprocess.run(["git", *args], capture_output=True, text=True, check=False)
        return out.stdout.splitlines() if out.returncode == 0 else []

    base = lines("merge-base", "HEAD", "origin/main")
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


def is_ui(path: str) -> bool:
    """Whether the file belongs to the web UI (its sources, tooling, specs and fixtures)."""
    return path.startswith(UI_PREFIXES) and not path.startswith(NOT_UI_PREFIXES)


def specs_for(files: list[str]) -> str:
    specs: set[str] = set()
    for path in files:
        if path.startswith("dashboard/e2e/screens/") and path.endswith(".spec.ts"):
            specs.add(Path(path).name)
            continue
        if ".spec.ts-snapshots/" in path:
            specs.add(path.split("/")[-2].removesuffix("-snapshots"))
            continue
        if not is_ui(path) or path.endswith(".test.ts"):
            continue
        for prefixes, names in SPEC_RULES:
            if path.startswith(prefixes):
                specs.update(names)
                break
        else:
            return "all"
    return " ".join(sorted(specs))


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
    if any(f.startswith("dashboard/src/lib/ipc/bindings/") for f in files):
        flashboard = sorted(set(flashboard) | {"jev-chat-core", "jev-usage-core"})
    ui = any(is_ui(f) for f in files)
    pty = bool(engine) or any(f.startswith(PTY_PREFIXES) for f in files)
    native = any(f.startswith(NATIVE_PREFIXES) for f in files)
    return {
        "full": "0",
        "engine": " ".join(engine),
        "flashboard": " ".join(flashboard),
        "ui": "1" if ui else "0",
        "pty": "1" if pty else "0",
        "native": "1" if native else "0",
        "specs": specs_for(files) if ui else "",
    }


def ci_scope(local: dict[str, str]) -> dict[str, str]:
    """Widen a local scope for a pull request's CI run: whole areas only, so the run keeps full
    coverage of what the branch touches. Screens run in their own CI job, never in the gate."""
    if local["full"] == "1" or local["engine"]:
        return {"full": "1", "screens": "1"}
    return {
        **local,
        "flashboard": " ".join(sorted(FLASHBOARD)) if local["flashboard"] else "",
        "specs": "",
        "screens": local["ui"],
    }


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
