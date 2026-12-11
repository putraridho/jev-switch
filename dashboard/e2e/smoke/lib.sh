# Shared by smoke.sh and dashboard/scripts/measure-idle.sh: an isolated launch of the native
# `flashboard` binary (dashboard/native). Source it; it sets `here`-independent helpers only.
#
#   smoke_display            find a display, or start Xvfb; sets DISPLAY or WAYLAND_DISPLAY
#                            for the child, or returns 3 (NOT RUN) with a message
#   smoke_tree               makes the temp tree (private HOME, XDG_*, stubs, bin) in $tree
#   smoke_launch <err> [arg] starts the binary in the tree under a private bus; stderr to <err>;
#                            sets $session_pid
#
# The isolation: a private activation-free bus (session-bus.conf), HOME, every XDG_*_HOME and
# XDG_RUNTIME_DIR inside a 0700 temp tree, and a PATH of the stub provider CLIs ahead of the
# system folders only (what an app opened from a desktop launcher gets).

smoke_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
dashboard="$(cd -- "$smoke_dir/../.." && pwd)"
display_env=()
xvfb_pid=""

# The state folder under XDG_STATE_HOME/jev-router: `dashboard`, or `dashboard-dev` in a debug build.
state_names='dashboard dashboard-dev'

smoke_display() {
  if [ -n "${DISPLAY:-}" ]; then
    display_env=("DISPLAY=$DISPLAY")
  elif [ -n "${WAYLAND_DISPLAY:-}" ]; then
    local real_runtime="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" socket
    case "$WAYLAND_DISPLAY" in /*) socket="$WAYLAND_DISPLAY" ;; *) socket="$real_runtime/$WAYLAND_DISPLAY" ;; esac
    [ -S "$socket" ] || { echo "NOT RUN: no Wayland socket at $socket" >&2; return 3; }
    display_env=("WAYLAND_DISPLAY=$socket")
  elif command -v Xvfb >/dev/null 2>&1; then
    # No graphical session: a virtual X server on a free display number.
    local n
    for n in $(seq 90 99); do
      [ -e "/tmp/.X$n-lock" ] && continue
      Xvfb ":$n" -screen 0 1600x1200x24 >/dev/null 2>&1 &
      xvfb_pid=$!
      sleep 1
      if kill -0 "$xvfb_pid" 2>/dev/null; then display_env=("DISPLAY=:$n"); return 0; fi
    done
    echo "NOT RUN: Xvfb would not start" >&2
    return 3
  else
    echo "NOT RUN: no DISPLAY or WAYLAND_DISPLAY, and no Xvfb (apt install xvfb)" >&2
    return 3
  fi
}

smoke_stop_display() { [ -n "$xvfb_pid" ] && kill "$xvfb_pid" 2>/dev/null; return 0; }

# smoke_tree [usage.jsonl source]: sets $tree and $usage.
smoke_tree() {
  tree="$(mktemp -d)"
  chmod 700 "$tree"
  mkdir -p "$tree"/{home,config,data,cache,state/jev-router,runtime,bin}
  chmod 700 "$tree"/{home,config,data,cache,state,state/jev-router,runtime}
  cp "$smoke_dir"/stubs/codex "$smoke_dir"/stubs/claude "$smoke_dir"/stubs/agy "$tree/bin/"
  chmod 755 "$tree"/bin/codex "$tree"/bin/claude "$tree"/bin/agy
  usage="$tree/state/jev-router/usage.jsonl"
  cp "${1:-$dashboard/fixtures/claude-gateway/canary.jsonl}" "$usage"
  chmod 600 "$usage"
}

# The folder Flashboard keeps its state in, once it has made it.
smoke_state_dir() {
  local name
  for name in $state_names; do
    [ -d "$tree/state/jev-router/$name" ] && { echo "$tree/state/jev-router/$name"; return 0; }
  done
  return 1
}

smoke_launch() { # smoke_launch <stderr file> [binary args...]
  local err="$1"; shift
  local dbus_daemon
  dbus_daemon="$(command -v dbus-daemon)"
  env -i \
    PATH="$tree/bin:/usr/bin:/bin" \
    HOME="$tree/home" \
    XDG_CONFIG_HOME="$tree/config" XDG_DATA_HOME="$tree/data" \
    XDG_CACHE_HOME="$tree/cache" XDG_STATE_HOME="$tree/state" \
    XDG_RUNTIME_DIR="$tree/runtime" \
    "${display_env[@]}" \
    /usr/bin/dbus-run-session --dbus-daemon="$dbus_daemon" --config-file="$smoke_dir/session-bus.conf" -- "$bin" "$@" \
    2>"$err" >/dev/null &
  session_pid=$!
}

# This tree's app processes: the command line is anchored (the dbus-run-session command line
# also contains the binary path) and the environment must hold this tree's runtime folder, so
# another copy of the binary running elsewhere is never touched. The app makes itself not
# dumpable (hardening), which leaves its environment readable only by root: for a user, it is
# this tree's app when this tree's session started it, or when it is the one `smoke_app_seen`
# noted while the session ran (for "still running after exit").
smoke_app_seen=""
smoke_app_pids() {
  local pid ppid
  for pid in $(pgrep -f -- "^$bin( |\$)" 2>/dev/null); do
    if [ -r "/proc/$pid/environ" ]; then
      tr '\0' '\n' <"/proc/$pid/environ" 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$tree/runtime" && echo "$pid"
    else
      ppid="$(ps -o ppid= -p "$pid" 2>/dev/null | tr -d ' ')"
      if { [ -n "${session_pid:-}" ] && [ "$ppid" = "$session_pid" ]; } || [ "$pid" = "$smoke_app_seen" ]; then
        echo "$pid"
      fi
    fi
  done
  return 0
}
