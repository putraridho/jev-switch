#!/usr/bin/env bash
# Keeps the native app open on macOS and checks it does not crash.
#
#   dashboard/e2e/smoke/mac-alive.sh [path/to/flashboard] [seconds per launch]
#
# Opens each screen with the design's samples, then the real app over the stub provider CLIs
# with HOME in a temp tree, and keeps each one open for the given time (default 20). A launch
# that ends on its own fails the run, and the script prints what the app said on stderr, its
# crash log (~/Library/Logs/Flashboard/crash.log in the temp HOME) and the newest macOS crash
# report for it (~/Library/Logs/DiagnosticReports), whose stack names the crashing function
# when the binary keeps its symbols (a debug build does).
# Exit: 0 pass, 1 fail, 3 NOT RUN (not macOS).
set -u

here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
bin="${1:-$here/../../native/target/debug/flashboard}"
hold="${2:-20}"

[ "$(uname -s)" = Darwin ] || { echo "mac-alive: NOT RUN: not macOS" >&2; exit 3; }
[ -x "$bin" ] || { echo "mac-alive: FAIL: binary not found: $bin" >&2; exit 1; }

reports="$HOME/Library/Logs/DiagnosticReports"
tree="$(mktemp -d)"
chmod 700 "$tree"
mkdir -p "$tree/home" "$tree/bin"
cp "$here"/stubs/* "$tree/bin/"
chmod +x "$tree"/bin/*
marker="$tree/started"
failed=0
trap 'rm -rf -- "$tree"' EXIT

report() { # report <name> <stderr file>
  echo "---- $1: stderr (last 40 lines)"
  tail -n 40 "$2"
  echo "---- $1: crash log"
  cat "$tree/home/Library/Logs/Flashboard/crash.log" 2>/dev/null || echo "(none)"
  echo "---- $1: newest macOS crash report"
  # The system writes the report a moment after the process dies.
  local ips="" i
  for i in $(seq 1 30); do
    ips="$(find "$reports" -maxdepth 1 -name 'flashboard*' -newer "$marker" 2>/dev/null | head -n1)"
    [ -n "$ips" ] && break
    sleep 1
  done
  if [ -n "$ips" ]; then
    head -c 200000 "$ips"
    echo
  else
    echo "(none)"
  fi
}

# launch <name> [args...]: keeps the app open for $hold seconds; a launch that ends early fails.
launch() {
  local name="$1"; shift
  local err="$tree/$name.err"
  touch "$marker"
  env -i PATH="$tree/bin:/usr/bin:/bin" HOME="$tree/home" TMPDIR="$tree" "$bin" "$@" 2>"$err" >/dev/null &
  local pid=$! i
  for i in $(seq 1 "$hold"); do
    if ! kill -0 "$pid" 2>/dev/null; then
      wait "$pid"
      echo "mac-alive: FAIL: $name ended after ${i}s (exit $?)" >&2
      report "$name" "$err" >&2
      failed=1
      return
    fi
    sleep 1
  done
  kill "$pid" 2>/dev/null
  wait "$pid" 2>/dev/null
  echo "mac-alive: ok: $name stayed open ${hold}s"
}

launch chat --sample --page chat --peek 2
launch agents --sample --page agents
launch usage --sample --page usage
launch detail --sample --provider claude
launch settings --sample --page settings
launch real
exit "$failed"
