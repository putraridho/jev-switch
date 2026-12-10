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

# Outside CI one heavy build runs at a time on this machine: a second gate waits its turn.
if [ -z "${CI:-}" ] && [ "${JEV_CHECK_LOCK:-on}" != off ] && command -v flock >/dev/null 2>&1; then
    jev_lock_dir="${XDG_CACHE_HOME:-$HOME/.cache}"
    mkdir -p "$jev_lock_dir"
    exec 9>"$jev_lock_dir/jev-heavy.lock"
    flock -n 9 || { echo '==> Waiting for another heavy build on this machine to finish'; flock 9; }
fi

# A shared compiler cache when sccache is installed.
if [ -z "${RUSTC_WRAPPER:-}" ] && command -v sccache >/dev/null 2>&1; then
    export RUSTC_WRAPPER=sccache
fi

# CI runs every step, but a pull request's run (JEV_CHECK_SCOPE=ci) skips the areas the branch
# did not touch. A local run tests what this branch changed since origin/main
# (scripts/gate_scope.py); JEV_CHECK_ALL=1 runs every step locally too.
full=1 engine='' flashboard='' ui=1 pty=1 native=1 specs=''
if [ "${JEV_CHECK_ALL:-}" != 1 ] && git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    if [ -z "${CI:-}" ]; then
        eval "$(python3 -I scripts/gate_scope.py)"
    elif [ "${JEV_CHECK_SCOPE:-}" = ci ]; then
        eval "$(python3 -I scripts/gate_scope.py --ci)"
    fi
fi
# JEV_CHECK_STEPS runs only the named steps, so CI can spread the gate over parallel jobs:
# engine-clippy, engine-tests, flashboard, native, ui, pty, scripts (default: all of them).
want() { case " ${JEV_CHECK_STEPS:-all} " in *" all "* | *" $1 "*) return 0 ;; esac; return 1; }
want flashboard || flashboard=''
want ui || ui=0
want pty || pty=0
want native || native=0
[ "$full" = 1 ] && want native && native=1
if [ "$full" = 1 ]; then
    echo '==> Scope: every step'
else
    echo "==> Scope: what this branch changed (JEV_CHECK_ALL=1 runs every step)"
    echo "    engine: ${engine:-none}"
    echo "    flashboard crates: ${flashboard:-none}"
    echo "    UI: $([ "$ui" = 1 ] && echo yes || echo no), terminal UX: $([ "$pty" = 1 ] && echo yes || echo no), screens: ${specs:-none}"
    echo "    flashboard native: $([ "$native" = 1 ] && echo yes || echo no)"
fi
pkg_args() { for name in "$@"; do printf -- '-p %s ' "$name"; done; }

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

# shellcheck disable=SC2086 # package lists are words on purpose
engine_args=$(pkg_args $engine)
if { [ "$full" = 1 ] || [ -n "$engine" ]; } && { want engine-clippy || want engine-tests; }; then
  if want engine-clippy; then
    echo '==> Clippy'
    # shellcheck disable=SC2086
    if [ "${JEV_CHECK_CLIPPY:-}" = warn ]; then
        cargo clippy $engine_args --all-targets
    else
        cargo clippy $engine_args --all-targets -- -D warnings
    fi
  fi
  if want engine-tests; then
    echo '==> Rust tests'
    # shellcheck disable=SC2086
    if command -v cargo-nextest >/dev/null 2>&1; then
        cargo nextest run $engine_args
    else
        cargo test $engine_args
    fi
  fi
else
    echo '==> Engine crates: unchanged or not asked for, skipped'
fi

# Flashboard (dashboard/) is in the workspace but not in its default members, so the steps
# above do not build it: its crates and its UI are checked here.
[ "$full" = 1 ] && want flashboard && flashboard="jev-usage-core jev-usage-io jev-chat-core jev-chat-io jev-dashboard"
if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null && [ -n "$flashboard" ]; then
    # shellcheck disable=SC2086
    flashboard=$(printf '%s\n' $flashboard | grep -vx jev-dashboard | tr '\n' ' ' || true)
    echo 'Skipping the Tauri shell (jev-dashboard): webkit2gtk-4.1 development files are not installed.'
fi
# shellcheck disable=SC2086
dashboard_crates=$(pkg_args $flashboard)
if [ -n "$dashboard_crates" ]; then
echo '==> Flashboard crates: clippy and tests'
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
else
    echo '==> Flashboard crates: unchanged, skipped'
fi

# Flashboard native is its own Cargo workspace on a newer toolchain (dashboard/native/README.md).
echo '==> Flashboard native (GPUI): clippy and tests'
if [ "$native" != 1 ]; then
    echo 'Unchanged or checked elsewhere, skipped.'
elif [ "$(uname -s)" = Linux ] && ! pkg-config --exists xkbcommon-x11 wayland-client 2>/dev/null; then
    echo 'Skipping Flashboard native: the xkbcommon-x11 and wayland development files are not installed.'
else
    (cd dashboard/native && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
fi

echo '==> Flashboard UI: types, lint and unit tests'
if [ "$ui" != 1 ]; then
    echo 'Unchanged or checked elsewhere, skipped.'
elif command -v pnpm >/dev/null 2>&1; then
    scripts/check-ui.sh
else
    echo 'Skipping the Flashboard UI checks: pnpm is not installed (CI installs it).'
fi

if [ "$fast" -eq 1 ]; then
    echo 'Gate passed (fast).'
    exit 0
fi

if [ "$pty" = 1 ]; then
    echo '==> Terminal UX tests'
    cargo build --bin code
    # The gate never trusts the pass cache: it does not see changes to the suite's own helpers.
    JEV_PTY_FRESH=1 python3 -I scripts/test_pty_ux.py
    echo '==> ACP agent test'
    cargo build --bin jev-acp
    python3 -I scripts/test_acp.py
else
    echo '==> Terminal UX tests: engine unchanged, skipped'
fi

# CI runs every screen spec in its own job; locally only the specs the change can affect.
if [ "$full" = 0 ] && [ -n "$specs" ] && [ "${JEV_CHECK_SCREENS:-on}" != off ]; then
    chrome="${FLASHBOARD_CHROME:-$(command -v google-chrome || command -v chromium || true)}"
    if [ -n "$chrome" ] && command -v pnpm >/dev/null 2>&1; then
        echo "==> Flashboard screens: $specs"
        pnpm --dir dashboard build
        # shellcheck disable=SC2086
        if [ "$specs" = all ]; then
            FLASHBOARD_CHROME="$chrome" pnpm --dir dashboard test:screens
        else
            FLASHBOARD_CHROME="$chrome" pnpm --dir dashboard test:screens $specs
        fi
    else
        echo '==> Flashboard screens: no Chrome or pnpm here, left to CI'
    fi
fi

if want scripts; then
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
python3 -I scripts/test_baseline.py
python3 -I scripts/test_gate_scope.py
python3 -I scripts/test_check_dmg.py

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

fi

if [ "$full" = 1 ]; then echo 'Gate passed (full).'; else echo 'Gate passed (scoped to this branch; CI on main runs every step).'; fi
