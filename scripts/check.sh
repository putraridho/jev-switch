#!/usr/bin/env bash
set -eu

fast=0
if [ "$#" -gt 0 ]; then
    if [ "$#" -eq 1 ] && [ "$1" = "--fast" ]; then
        fast=1
    else
        echo "Usage: scripts/check.sh [--fast]" >&2
        exit 2
    fi
fi

echo '==> Preparing hermetic environment'
unset JEV_API_KEY TYPESAFE_API_KEY DEEPSEEK_API_KEY GEMINI_API_KEY GOOGLE_API_KEY
unset GOOGLE_GENAI_USE_VERTEXAI GOOGLE_GENAI_USE_GCA CARGO_TARGET_DIR
for name in ${!ANTHROPIC_@}; do
    unset "$name"
done
jev_check_tmp=$(mktemp -d)
trap 'rm -rf -- "$jev_check_tmp"' EXIT
export JEV_ROUTER_ENV="$jev_check_tmp/router.env"
export XDG_STATE_HOME="$jev_check_tmp/state"
touch "$JEV_ROUTER_ENV"
# No test may ask a real `agy` for its usage.
export JEV_GEMINI_USAGE=off
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

echo '==> Clippy'
if [ "${JEV_CHECK_CLIPPY:-}" = warn ]; then
    cargo clippy --all-targets
else
    cargo clippy --all-targets -- -D warnings
fi

echo '==> Rust tests'
if command -v cargo-nextest >/dev/null 2>&1; then
    cargo nextest run
else
    cargo test
fi

# Flashboard (dashboard/) is in the workspace but not in its default members, so the steps
# above do not build it: its crates and its UI are checked here.
echo '==> Flashboard crates: clippy and tests'
dashboard_crates="-p jev-usage-core -p jev-usage-io -p jev-chat-core -p jev-chat-io"
if pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
    dashboard_crates="$dashboard_crates -p jev-dashboard"
else
    echo 'Skipping the Tauri shell (jev-dashboard): webkit2gtk-4.1 development files are not installed.'
fi
# shellcheck disable=SC2086 # the crate list is words on purpose
cargo clippy $dashboard_crates --all-targets -- -D warnings
if command -v cargo-nextest >/dev/null 2>&1; then
    # shellcheck disable=SC2086
    cargo nextest run $dashboard_crates
else
    # shellcheck disable=SC2086
    cargo test $dashboard_crates
fi
echo '==> Flashboard IPC bindings are up to date'
cargo test -p jev-chat-core --features bindings --test bindings
cargo test -p jev-usage-core --features bindings --test ipc_types export_bindings
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    git diff --exit-code -- dashboard/src/lib/ipc/bindings \
        || { echo 'The usage bindings changed: commit the regenerated files.' >&2; exit 1; }
fi

echo '==> Flashboard UI: types, lint and unit tests'
if command -v pnpm >/dev/null 2>&1; then
    pnpm --dir dashboard install --frozen-lockfile
    pnpm --dir dashboard check
    pnpm --dir dashboard lint
    pnpm --dir dashboard test
else
    echo 'Skipping the Flashboard UI checks: pnpm is not installed (CI installs it).'
fi

if [ "$fast" -eq 1 ]; then
    echo 'Gate passed (fast).'
    exit 0
fi

echo '==> Terminal UX tests'
cargo build --bin code
# The gate never trusts the pass cache: it does not see changes to the suite's own helpers.
JEV_PTY_FRESH=1 python3 -I scripts/test_pty_ux.py

echo '==> Orchestration report tests'
python3 -I scripts/test_orch_report.py
echo '==> Task type accuracy tests'
python3 -I scripts/test_task_type_accuracy.py
echo '==> Provider evaluation tests'
python3 -I scripts/test_provider_eval.py
echo '==> Feature map'
python3 -I scripts/feature_map.py
echo '==> Comment policy'
python3 -I scripts/comment_policy.py --max "$(cat scripts/comment_baseline.txt)"
python3 -I scripts/test_comment_policy.py
python3 -I scripts/test_bench.py

if [ -f scripts/budget.py ]; then
    echo '==> Budget report'
    python3 -I scripts/budget.py
fi

if [ -d tests/architecture_baseline ]; then
    echo '==> Architecture baseline ratchet'
    python3 -I - <<'PY'
from collections import defaultdict
from pathlib import Path
import subprocess
import sys

directory = Path("tests/architecture_baseline")
parent_exists = subprocess.run(
    ["git", "rev-parse", "--verify", "HEAD~1"], capture_output=True, text=True,
)
if parent_exists.returncode != 0:
    print("Skipping architecture baseline ratchet: no parent.")
    sys.exit(0)

parent = subprocess.check_output(
    ["git", "ls-tree", "--name-only", "HEAD~1", "--", str(directory) + "/"],
    text=True,
)
if not parent.strip():
    print("Skipping architecture baseline ratchet: no parent baseline.")
    sys.exit(0)

parent_files = [name for name in parent.splitlines() if name.endswith(".txt")]
if not parent_files:
    print("Skipping architecture baseline ratchet: no parent baseline.")
    sys.exit(0)

def totals(contents, result):
    for line in contents.splitlines():
        if not line.strip():
            continue
        fields = [field.strip() for field in line.split("|")]
        if len(fields) != 4 or not fields[0]:
            raise ValueError(f"Invalid baseline line: {line}")
        result[fields[0]] += int(fields[3])

previous = defaultdict(int)
current = defaultdict(int)
for name in parent_files:
    contents = subprocess.check_output(["git", "show", f"HEAD~1:{name}"], text=True)
    totals(contents, previous)
for path in directory.glob("*.txt"):
    totals(path.read_text(), current)

increased = False
for check in sorted(current):
    if check not in previous:
        print(f"{check}: a new check, {current[check]} in its first baseline")
        continue
    if current[check] > previous[check]:
        print(f"{check}: {previous[check]} -> {current[check]} (increased)", file=sys.stderr)
        increased = True
if increased:
    sys.exit(1)
print("Architecture baseline totals did not increase.")
PY
fi

echo 'Gate passed (full).'
