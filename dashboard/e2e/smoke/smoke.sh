#!/usr/bin/env bash
# Real-binary smoke test of the native app, no driver.
#
#   dashboard/e2e/smoke/smoke.sh [path/to/flashboard]
#
# Starts the `flashboard` binary (dashboard/native, built with `cargo build --profile dist -p
# flashboard-native`) on the current display, isolated from the user's session (lib.sh): a
# private activation-free bus, HOME, every XDG_*_HOME and XDG_RUNTIME_DIR inside a 0700 temp
# tree holding a synthetic, canary-laced usage.jsonl, and a PATH of the stub `codex`, `claude`
# and `agy` ahead of the system folders only. With no DISPLAY or WAYLAND_DISPLAY it starts
# Xvfb. It checks what the app says on stderr (`Started`, `SourceOk`, `WindowReady`,
# `Stopping`), that a row appended to usage.jsonl becomes a stored sample, that SIGTERM ends
# the app and leaves no child behind, that a hanging `codex` does not stop it, and that nothing
# secret or outside the tree is written.
# Exit: 0 pass, 1 fail, 3 NOT RUN (no display, no Xvfb, no dbus-run-session; never a pass).
# SMOKE_KEEP=<dir> keeps each launch's stderr there (CI uploads it).
set -u

here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib.sh
. "$here/lib.sh"
bin="${1:-$dashboard/native/target/dist/flashboard}"
canary='JEVCANARY_9f3c1b7e_DO_NOT_SURFACE'
# A shared CI runner draws in software: it may set a looser budget.
window_budget_ms="${SMOKE_WINDOW_BUDGET_MS:-550}"

fail() { printf 'smoke: FAIL: %s\n' "$*" >&2; exit 1; }
not_run() { printf 'smoke: NOT RUN: %s\n' "$*" >&2; exit 3; }

bin="$(cd -- "$(dirname -- "$bin")" 2>/dev/null && pwd)/$(basename -- "$bin")"
[ -x "$bin" ] || fail "binary not found: $bin (cargo build --profile dist -p flashboard-native, in dashboard/native)"
command -v dbus-run-session >/dev/null 2>&1 || not_run "dbus-run-session is missing (apt install dbus-daemon dbus-bin)"
command -v dbus-daemon >/dev/null 2>&1 || not_run "dbus-daemon is missing"
command -v sqlite3 >/dev/null 2>&1 || command -v python3 >/dev/null 2>&1 || not_run "neither sqlite3 nor python3 is installed"
smoke_display || exit 3

# What the real directories hold now: names only, sizes and times are not compared.
real_home="${HOME:?}"
real_config="${XDG_CONFIG_HOME:-$real_home/.config}"
real_data="${XDG_DATA_HOME:-$real_home/.local/share}"
real_cache="${XDG_CACHE_HOME:-$real_home/.cache}"
real_state="${XDG_STATE_HOME:-$real_home/.local/state}"
outside_names() {
  ls -1 "$real_config/autostart" 2>/dev/null | sed 's|^|autostart/|'
  ls -1d "$real_state"/jev-router/dashboard* 2>/dev/null
  ls -1d "$real_data"/dev.jev.flashboard* 2>/dev/null
  ls -1d "$real_cache"/dev.jev.flashboard* 2>/dev/null
}
outside_before="$(outside_names | sort)"

smoke_tree
children=""
cleanup() {
  # shellcheck disable=SC2046
  kill $(smoke_app_pids) 2>/dev/null
  [ -n "$children" ] && kill "$children" 2>/dev/null
  [ -n "${SMOKE_KEEP:-}" ] && { cp "$tree"/*.err "$SMOKE_KEEP"/ 2>/dev/null; }
  smoke_stop_display
  rm -rf -- "$tree"
}
trap cleanup EXIT

# launch <name>: starts the binary, stderr to $tree/<name>.err; sets $session_pid.
launch() { smoke_launch "$tree/$1.err"; children="$session_pid"; }

waitfor() { # waitfor <file> <pattern> <seconds>
  local i=0 limit=$(($3 * 10))
  while [ "$i" -lt "$limit" ]; do
    grep -q -- "$2" "$1" 2>/dev/null && return 0
    kill -0 "$session_pid" 2>/dev/null || return 1
    sleep 0.1
    i=$((i + 1))
  done
  return 1
}

stop() { # stop <seconds>: SIGTERM the app, wait for the session to end
  local app
  app="$(smoke_app_pids | head -n1)"
  smoke_app_seen="$app"
  [ -n "$app" ] || return 1
  kill -TERM "$app" 2>/dev/null
  local i=0 limit=$(($1 * 10))
  while kill -0 "$session_pid" 2>/dev/null; do
    [ "$i" -ge "$limit" ] && return 1
    sleep 0.1
    i=$((i + 1))
  done
  wait "$session_pid" 2>/dev/null
  children=""
  return 0
}

samples() {
  local db
  db="$(smoke_state_dir)/history.db" 2>/dev/null || { echo 0; return; }
  if command -v sqlite3 >/dev/null 2>&1; then
    sqlite3 -readonly "$db" 'select count(*) from sample' 2>/dev/null || echo 0
  else
    python3 -I -c 'import sqlite3,sys;print(sqlite3.connect("file:"+sys.argv[1]+"?mode=ro",uri=True).execute("select count(*) from sample").fetchone()[0])' "$db" 2>/dev/null || echo 0
  fi
}

# ---- launch 1: cold start (builds the font and shader caches), fetches, new sample ----
launch first
waitfor "$tree/first.err" 'flashboard: Started' 30 || fail "no Started line (see first launch stderr below)$(printf '\n'; cat "$tree/first.err")"
waitfor "$tree/first.err" 'SourceOk source=ClaudeGatewayLog' 20 || fail "no successful Claude-log fetch"
waitfor "$tree/first.err" 'SourceOk source=CodexAppServer' 30 || fail "no successful Codex fetch"
waitfor "$tree/first.err" 'WindowReady' 30 || fail "no WindowReady on the first launch"

before=$(samples)
now_ms=$(($(date +%s) * 1000))
sed '1!d; s/"ts_ms":[0-9]*/"ts_ms":'"$now_ms"'/' "$dashboard/fixtures/claude-gateway/sample.jsonl" >>"$usage"
i=0
while [ "$(samples)" -le "$before" ]; do
  [ "$i" -ge 50 ] && fail "no new sample within 5 s of an appended row (samples stayed at $before)"
  sleep 0.1
  i=$((i + 1))
done
stop 15 || fail "first launch did not exit on SIGTERM within 15 s"
grep -q 'flashboard: Stopping' "$tree/first.err" || fail "no Stopping line on the first launch"
[ "$(samples)" -ge 1 ] || fail "history.db has no rows"

# ---- launch 2: the second launch in the same tree is what WindowReady is judged on ----
launch second
waitfor "$tree/second.err" 'WindowReady' 30 || fail "no WindowReady on the second launch"
took=$(sed -n 's/.*WindowReady took_ms=\([0-9]*\).*/\1/p' "$tree/second.err" | head -n1)
[ -n "$took" ] || fail "WindowReady has no took_ms"
printf 'smoke: WindowReady took %s ms (budget %s ms)\n' "$took" "$window_budget_ms"
[ "$took" -le "$window_budget_ms" ] || fail "WindowReady took ${took} ms, over the ${window_budget_ms} ms budget"
# A second launch while the first runs only knocks: it exits at once, and the first stays.
env -i PATH="$tree/bin:/usr/bin:/bin" HOME="$tree/home" XDG_CONFIG_HOME="$tree/config" XDG_DATA_HOME="$tree/data" \
  XDG_CACHE_HOME="$tree/cache" XDG_STATE_HOME="$tree/state" XDG_RUNTIME_DIR="$tree/runtime" "${display_env[@]}" \
  timeout 10 "$bin" >/dev/null 2>&1
[ "$?" -ne 124 ] || fail "a second launch did not exit at once (it must only knock on the first)"
kill -0 "$session_pid" 2>/dev/null || fail "the first instance ended when a second one knocked"
stop 15 || fail "second launch did not exit on SIGTERM within 15 s"

# ---- launch 3: a hanging `codex`, then SIGTERM: clean exit and no child left ----
: >"$tree/bin/hang"
launch third
waitfor "$tree/third.err" 'flashboard: Started' 30 || fail "no Started line on the hanging launch"
sleep 2
stop 15 || fail "the hanging-codex launch did not exit on SIGTERM within 15 s"
sleep 1
if pgrep -f -- '^/usr/bin/sleep 86413$' >/dev/null 2>&1; then fail "a child of the stub codex is still running after exit"; fi
if [ -n "$(smoke_app_pids)" ]; then fail "the app is still running after exit"; fi
rm -f "$tree/bin/hang"

# ---- assertions on the tree ----
# The canary lives in the input log and in the claude stub's e-mail/org: it must be nowhere
# else, and never on stderr. Binary files too (SQLite, WAL): grep -a.
leaks="$(grep -rIl -e "$canary" -e 'canary-email' -e 'jevcanary_9f3c1b7e' "$tree" 2>/dev/null | grep -v -e "^$usage\$" -e "^$tree/bin/" || true)"
[ -z "$leaks" ] || fail "canary found in: $leaks"
leaks="$(grep -ral -e "$canary" -e 'canary-email' -e 'jevcanary_9f3c1b7e' "$tree" 2>/dev/null | grep -v -e "^$usage\$" -e "^$tree/bin/" || true)"
[ -z "$leaks" ] || fail "canary found in (binary): $leaks"

dash="$(smoke_state_dir)" || fail "no state directory under $tree/state/jev-router"
mode() { stat -c '%a' "$1"; }
[ "$(mode "$dash")" = 700 ] || fail "$dash is mode $(mode "$dash"), want 700"
for f in history.db history.db-wal history.db-shm settings.json; do
  [ -e "$dash/$f" ] || continue
  [ "$(mode "$dash/$f")" = 600 ] || fail "$f is mode $(mode "$dash/$f"), want 600"
done

# The native app has no web view: no browser page-data store may exist anywhere in the tree.
if find "$tree" \( -iname 'localstorage' -o -iname 'indexeddb' -o -iname 'cookies*' -o -iname 'serviceworkers' -o -iname 'WebKitCache' \) \
  -not -path "$tree/bin/*" 2>/dev/null | grep -q .; then
  fail "a browser page-data store exists in the temp tree"
fi

outside_after="$(outside_names | sort)"
[ "$outside_before" = "$outside_after" ] || fail "names changed outside the tree: $(diff <(echo "$outside_before") <(echo "$outside_after") | tr '\n' ' ')"

printf 'smoke: PASS\n'
