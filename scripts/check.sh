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
# (cargo xtask gate-scope); JEV_CHECK_ALL=1 runs every step locally too.
full=1 engine='' flashboard='' pty=1 native=1 turnout=1
if [ "${JEV_CHECK_ALL:-}" != 1 ] && git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    if [ -z "${CI:-}" ]; then
        eval "$(cargo xtask gate-scope)"
    elif [ "${JEV_CHECK_SCOPE:-}" = ci ]; then
        eval "$(cargo xtask gate-scope --ci)"
    fi
fi
# JEV_CHECK_STEPS runs only the named steps, so CI can spread the gate over parallel jobs:
# engine-clippy, engine-tests, flashboard, native (or one half: native-clippy, native-tests),
# turnout (or turnout-clippy, turnout-tests), pty, scripts (default: all of them).
want() { case " ${JEV_CHECK_STEPS:-all} " in *" all "* | *" $1 "*) return 0 ;; esac; return 1; }
want flashboard || flashboard=''
want pty || pty=0
want_native() { want native || want "native-$1"; }
want_native clippy || want_native tests || native=0
[ "$full" = 1 ] && { want_native clippy || want_native tests; } && native=1
want_turnout() { want turnout || want "turnout-$1"; }
want_turnout clippy || want_turnout tests || turnout=0
[ "$full" = 1 ] && { want_turnout clippy || want_turnout tests; } && turnout=1
if [ "$full" = 1 ]; then
    echo '==> Scope: every step'
else
    echo "==> Scope: what this branch changed (JEV_CHECK_ALL=1 runs every step)"
    echo "    engine: ${engine:-none}"
    echo "    flashboard crates: ${flashboard:-none}"
    echo "    terminal UX: $([ "$pty" = 1 ] && echo yes || echo no)"
    echo "    flashboard native: $([ "$native" = 1 ] && echo yes || echo no)"
    echo "    turnout (GPUI): $([ "$turnout" = 1 ] && echo yes || echo no)"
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

# Flashboard's shared backend crates (dashboard/crates) are in the workspace but not in its
# default members, so the steps above do not build them: they are checked here.
[ "$full" = 1 ] && want flashboard && flashboard="jev-usage-core jev-usage-io jev-chat-core jev-chat-io"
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
    (
        cd dashboard/native
        if want_native clippy; then cargo clippy --all-targets --locked -- -D warnings; fi
        if want_native tests; then cargo test --locked; fi
    )
fi

echo '==> Turnout (GPUI): clippy and tests'
if [ "$turnout" != 1 ]; then
    echo 'Unchanged or checked elsewhere, skipped.'
elif [ "$(uname -s)" = Linux ] && ! pkg-config --exists xkbcommon-x11 wayland-client 2>/dev/null; then
    echo 'Skipping Turnout: the xkbcommon-x11 and wayland development files are not installed.'
else
    (
        cd turnout
        if want_turnout clippy; then cargo clippy --all-targets --locked -- -D warnings; fi
        if want_turnout tests; then cargo test --locked; fi
    )
fi

if [ "$fast" -eq 1 ]; then
    echo 'Gate passed (fast).'
    exit 0
fi

if [ "$pty" = 1 ]; then
    echo '==> Terminal UX tests'
    cargo build --bin code
    # The gate never trusts the pass cache: it does not see changes to the suite's own helpers.
    JEV_PTY_FRESH=1 cargo xtask pty
    echo '==> ACP agent test'
    cargo build --bin jev-acp
    cargo xtask acp-test
else
    echo '==> Terminal UX tests: engine unchanged, skipped'
fi

if want scripts; then
# The repository's own tooling (xtask/, its own small workspace): its tests stand in for the old
# scripts/test_*.py files, then the checks it runs over this repository.
echo '==> Tooling tests (xtask)'
cargo clippy --manifest-path xtask/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path xtask/Cargo.toml
echo '==> Feature map'
cargo xtask feature-map
echo '==> Comment policy'
cargo xtask comment-policy --max "$(cat scripts/comment_baseline.txt)"
echo '==> Budget report'
cargo xtask budget
if [ -d tests/architecture_baseline ]; then
    echo '==> Architecture baseline ratchet'
    cargo xtask arch-ratchet
fi

fi

if [ "$full" = 1 ]; then echo 'Gate passed (full).'; else echo 'Gate passed (scoped to this branch; CI on main runs every step).'; fi
