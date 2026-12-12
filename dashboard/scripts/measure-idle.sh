#!/usr/bin/env bash
# Idle resource budgets: launches the native app (dashboard/native, binary `flashboard`) hidden
# under dbus-run-session against a temp tree with stub CLIs and measures the fetch-free window
# from 60 s to 660 s after launch, summed over the whole process tree and all threads.
#
#   dashboard/scripts/measure-idle.sh [--floor <empty-binary>] [app-binary]
#
# Budgets (hidden in the tray, the default): CPU time < 0.5 s, wakeups (voluntary context
# switches) at most IDLE_WAKEUPS_ABOVE_FLOOR per minute above the floor (default 250), RSS <=
# IDLE_RSS_MB (default 45), binary <= IDLE_BINARY_BYTES (default 83886080, 80 MiB; raised from 48 MiB for the side pane,
# then from 52 MiB when the release build kept its function names for the crash log, then
# from 64 MiB to leave room to grow). They were set from
# the measured figures with headroom (README, "Measured"); the wakeup budget is what the
# `blocking` crate's one idle thread costs (120 a minute), the app's own timers sleep hidden.
# With a page shown (IDLE_PAGE) the figures are printed and not judged: a visible X11 window
# is redrawn at the display's rate by GPUI itself, a 3D scene adds its own frames, and on a
# software rasteriser (Xvfb) those frames are the whole of the CPU time.
# Without --floor an empty sleeping program is built with `rustc` (when there is one).
# The floor binary is an empty program built the same way; it is measured identically and
# printed beside the app's figures. Without it the wakeup budget cannot be judged and the run
# is not a pass. A budget is never met by changing how it is measured: a miss prints FAIL and
# exits 1. With no display it starts Xvfb (e2e/smoke/lib.sh).
# IDLE_PAGE=<page> shows the window on that page for the run (the default is hidden).
# MEASURE_FROM / MEASURE_TO (seconds) shorten the window for a trial run; any other values
# than 60 / 660 print "NOT THE FULL WINDOW" and never count as a pass.
set -u

here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../e2e/smoke/lib.sh
. "$here/../e2e/smoke/lib.sh"
floor=""
if [ "${1:-}" = "--floor" ]; then floor="${2:?--floor needs a binary}"; shift 2; fi
if [ -z "$floor" ] && command -v rustc >/dev/null 2>&1; then
  floor_dir="$(mktemp -d)"
  printf 'fn main() { loop { std::thread::sleep(std::time::Duration::from_secs(3600)); } }\n' >"$floor_dir/floor.rs"
  rustc -O -C strip=symbols -o "$floor_dir/floor" "$floor_dir/floor.rs" && floor="$floor_dir/floor"
fi
bin="${1:-$dashboard/native/target/dist/flashboard}"
from="${MEASURE_FROM:-60}"
to="${MEASURE_TO:-660}"
# IDLE_QUICK=1 judges the same budgets over 30 s to 90 s (CI's smoke job: a steady idle app has
# the same rates in any minute, and the full window is 22 minutes with the floor). It prints
# "quick window" and is not the release gate: that is the default window.
if [ "${IDLE_QUICK:-}" = 1 ]; then from=30; to=90; fi
rss_budget_mb="${IDLE_RSS_MB:-45}"
binary_budget="${IDLE_BINARY_BYTES:-83886080}"
wakeup_budget="${IDLE_WAKEUPS_ABOVE_FLOOR:-250}"
# IDLE_PAGE=usage|chat|agents measures with that page on screen instead of hidden in the tray.
show="${IDLE_PAGE:-}"

bin="$(cd -- "$(dirname -- "$bin")" 2>/dev/null && pwd)/$(basename -- "$bin")"
[ -x "$bin" ] || { echo "measure-idle: binary not found: $bin" >&2; exit 1; }
command -v dbus-run-session >/dev/null 2>&1 || { echo "measure-idle: NOT RUN: dbus-run-session is missing" >&2; exit 3; }
command -v dbus-daemon >/dev/null 2>&1 || { echo "measure-idle: NOT RUN: dbus-daemon is missing" >&2; exit 3; }
smoke_display || exit 3
trap 'smoke_stop_display; [ -n "${floor_dir:-}" ] && rm -rf -- "$floor_dir"' EXIT

ticks_per_s="$(getconf CLK_TCK)"

# descendants <pid>: the pid and every descendant, one per line.
descendants() {
  local pid="$1" child
  echo "$pid"
  for child in $(pgrep -P "$pid" 2>/dev/null); do descendants "$child"; done
}

# tree_figures <root-pid>: "ticks wakeups rss_kb procs" summed over the tree and all threads.
tree_figures() {
  local pid ticks=0 wake=0 rss=0 procs=0 t v r
  for pid in $(descendants "$1"); do
    [ -d "/proc/$pid" ] || continue
    procs=$((procs + 1))
    for task in /proc/"$pid"/task/*; do
      [ -r "$task/stat" ] || continue
      # utime and stime are fields 14 and 15 after the ") " that ends the command name.
      t="$(sed 's/^.*) //' "$task/stat" | awk '{print $12 + $13}')"
      ticks=$((ticks + ${t:-0}))
      v="$(awk '/^voluntary_ctxt_switches/ {print $2}' "$task/status" 2>/dev/null)"
      wake=$((wake + ${v:-0}))
    done
    r="$(awk '/^VmRSS/ {print $2}' "/proc/$pid/status" 2>/dev/null)"
    rss=$((rss + ${r:-0}))
  done
  echo "$ticks $wake $rss $procs"
}

# measure <binary> <label>: prints "<label> cpu_s wakeups_per_min rss_mb procs_at_end".
measure() {
  local binary="$1" label="$2" session app
  bin="$binary"
  smoke_tree "$dashboard/fixtures/claude-gateway/sample.jsonl"
  if [ -n "$show" ]; then smoke_launch "$tree/stderr" --page "$show"; else smoke_launch "$tree/stderr" --hidden; fi
  session=$session_pid
  sleep "$from"
  # Anchored: the dbus-run-session command line also contains the binary path.
  app="$(smoke_app_pids | head -n1)"
  if [ -z "$app" ]; then
    echo "measure-idle: $label exited before the window opened; stderr:" >&2
    cat "$tree/stderr" >&2
    kill "$session" 2>/dev/null; rm -rf -- "$tree"
    return 1
  fi
  read -r t0 w0 _ _ <<<"$(tree_figures "$app")"
  sleep $((to - from))
  if ! kill -0 "$app" 2>/dev/null; then
    echo "measure-idle: $label died during the window" >&2
    rm -rf -- "$tree"
    return 1
  fi
  read -r t1 w1 rss procs <<<"$(tree_figures "$app")"
  kill -TERM "$app" 2>/dev/null
  wait "$session" 2>/dev/null
  rm -rf -- "$tree"
  awk -v l="$label" -v t0="$t0" -v t1="$t1" -v w0="$w0" -v w1="$w1" -v rss="$rss" \
    -v procs="$procs" -v hz="$ticks_per_s" -v secs=$((to - from)) \
    'BEGIN { printf "%s %.2f %.2f %.1f %d\n", l, (t1 - t0) / hz, (w1 - w0) * 60 / secs, rss / 1024, procs }'
}

app_line="$(measure "$bin" app)" || exit 1
floor_line=""
if [ -n "$floor" ]; then floor_line="$(measure "$floor" floor)" || exit 1; fi

size=$(wc -c <"$bin")
printf '\n%-8s %10s %14s %9s %6s\n' "" "cpu s" "wakeups/min" "rss MB" "procs"
printf '%-8s %10s %14s %9s %6s\n' $app_line
if [ -n "$floor_line" ]; then
  printf '%-8s %10s %14s %9s %6s\n' $floor_line
else
  echo "floor: not measured (pass --floor <an empty binary built the same way>)"
fi
printf 'binary %d bytes (budget %d)\n' "$size" "$binary_budget"

if [ -n "$show" ]; then
  echo "page shown (${show}): figures only, nothing is judged"
  exit 0
fi
read -r _ cpu wake rss _ <<<"$app_line"
status=0
awk -v c="$cpu" 'BEGIN { exit !(c < 0.5) }' || { echo "FAIL: CPU $cpu s >= 0.5 s"; status=1; }
awk -v r="$rss" -v b="$rss_budget_mb" 'BEGIN { exit !(r <= b) }' || { echo "FAIL: RSS $rss MB > $rss_budget_mb MB"; status=1; }
[ "$size" -le "$binary_budget" ] || { echo "FAIL: binary over $binary_budget bytes"; status=1; }
if [ -n "$floor_line" ]; then
  read -r _ _ floor_wake _ _ <<<"$floor_line"
  # A shown window is redrawn by the toolkit, not by idle code: only the hidden app is judged.
  if [ -z "$show" ]; then
    awk -v w="$wake" -v f="$floor_wake" -v b="$wakeup_budget" 'BEGIN { exit !(w - f <= b) }' ||
      { echo "FAIL: wakeups $wake/min are more than $wakeup_budget/min above the floor $floor_wake/min"; status=1; }
  fi
else
  echo "wakeups: NOT JUDGED without --floor: this run is not a pass"
  [ "$status" -eq 0 ] && status=3
fi
if [ "${IDLE_QUICK:-}" = 1 ]; then
  echo "quick window (${from}s to ${to}s): the budgets are judged, the release gate is the full window"
elif [ "$from" != 60 ] || [ "$to" != 660 ]; then
  echo "NOT THE FULL WINDOW (${from}s to ${to}s): this run is not a pass"
  [ "$status" -eq 0 ] && status=3
fi
[ "$status" -eq 0 ] && echo "idle budgets: PASS"
exit "$status"
