#!/usr/bin/env bash
# Keeps the native app open on macOS and checks it does not crash.
#
#   dashboard/e2e/smoke/mac-alive.sh [path/to/flashboard] [seconds per launch]
#
# Opens each screen with the design's samples and the real app over the stub provider CLIs, all
# at once, each with its own HOME in a temp tree, and keeps them open for the given time
# (default 20). A launch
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
mkdir -p "$tree/bin"
cp "$here"/stubs/* "$tree/bin/"
chmod +x "$tree"/bin/*
marker="$tree/started"
touch "$marker"
trap 'rm -rf -- "$tree"' EXIT

report() { # report <name> <pid>
  echo "---- $1: stderr (last 40 lines)"
  tail -n 40 "$tree/$1/err"
  echo "---- $1: crash log"
  cat "$tree/$1/home/Library/Logs/Flashboard/crash.log" 2>/dev/null || echo "(none)"
  echo "---- $1: its macOS crash report"
  # The system writes the report a moment after the process dies; it names the process id.
  local ips="" i
  for i in $(seq 1 30); do
    ips="$(grep -l "\"pid\" : $2," $(find "$reports" -maxdepth 1 -name 'flashboard*' -newer "$marker" 2>/dev/null) /dev/null 2>/dev/null | head -n1)"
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

# launch <name> [args...]: keeps the app open for $hold seconds, in its own HOME; a launch that
# ends early fails. Every launch runs at once: the run takes one hold, not one per screen.
launch() {
  local name="$1"; shift
  mkdir -p "$tree/$name/home"
  (
    env -i PATH="$tree/bin:/usr/bin:/bin" HOME="$tree/$name/home" TMPDIR="$tree/$name" "$bin" "$@" 2>"$tree/$name/err" >/dev/null &
    pid=$!
    for i in $(seq 1 "$hold"); do
      if ! kill -0 "$pid" 2>/dev/null; then
        wait "$pid"
        code=$?
        { echo "mac-alive: FAIL: $name ended after ${i}s (exit $code)"; report "$name" "$pid"; } >"$tree/$name/out" 2>&1
        exit 1
      fi
      sleep 1
    done
    kill "$pid" 2>/dev/null
    wait "$pid" 2>/dev/null
    echo "mac-alive: ok: $name stayed open ${hold}s" >"$tree/$name/out"
  ) &
}

names="chat agents usage detail settings real"
launch chat --sample --page chat --peek 2
launch agents --sample --page agents
launch usage --sample --page usage
launch detail --sample --provider claude
launch settings --sample --page settings
launch real
failed=0
for job in $(jobs -p); do
  wait "$job" || failed=1
done
for name in $names; do
  cat "$tree/$name/out"
done
exit "$failed"
