#!/bin/sh
# Renders each design frame's state in a virtual X display (larger than the window, so it is not clamped) and saves a PNG per frame.
# usage: scripts/capture.sh <out-dir>   (needs Xvfb, xdotool, ImageMagick's `import`, a Vulkan driver)
set -eu
out=${1:?out dir}
here=$(cd "$(dirname "$0")/.." && pwd)
bin="$here/target/release/flashboard-agents"
mkdir -p "$out"
display=:${CAPTURE_DISPLAY:-77}
Xvfb "$display" -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
sleep 1
shot() {
  name=$1; shift
  DISPLAY=$display "$bin" "$@" >/dev/null 2>&1 &
  app=$!
  sleep "${CAPTURE_WAIT:-4}"
  window=$(DISPLAY=$display xdotool search --sync --class flashboard-agents | head -n 1)
  DISPLAY=$display import -window "$window" "$out/$name.png"
  kill $app 2>/dev/null || true
  wait $app 2>/dev/null || true
}
# The frames: 01/04 asks you (agent 2), 02/05 board, 03/06 approval (agent 1).
shot 01-rail-peek-dark --theme dark --start 2
shot 02-board-dark --theme dark --start board
shot 03-approval-dark --theme dark --start 1
shot 04-rail-peek-light --theme light --start 2
shot 05-board-light --theme light --start board
shot 06-approval-light --theme light --start 1
