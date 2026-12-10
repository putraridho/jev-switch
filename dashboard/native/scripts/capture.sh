#!/bin/sh
# Renders each design frame's state in a virtual X display (larger than the window, so it is not clamped) and saves a PNG per frame.
# The frames and the options for each come from design/frames.txt.
# usage: scripts/capture.sh <out-dir> [name-prefix]   (needs Xvfb, xdotool, ImageMagick's `import`, a Vulkan driver)
# CAPTURE_BIN picks another binary (e.g. target/debug/flashboard), CAPTURE_DISPLAY the X display, CAPTURE_WAIT the seconds to wait.
set -eu
out=${1:?out dir}
only=${2:-}
here=$(cd "$(dirname "$0")/.." && pwd)
bin="${CAPTURE_BIN:-$here/target/release/flashboard}"
frames="$here/design/frames.txt"
mkdir -p "$out"
display=:${CAPTURE_DISPLAY:-77}
Xvfb "$display" -screen 0 2400x1600x24 -nolisten tcp >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
sleep 1
shot() {
  name=$1; shift
  # `--keys Tab,Tab`: key presses sent to the window before the capture (focus rings draw only
  # for keyboard focus, which a still capture never has); not an option of the app.
  keys=
  case " $* " in *" --keys "*) keys=$(echo "$*" | sed 's/.*--keys \([^ ]*\).*/\1/'); set -- $(echo "$*" | sed 's/--keys [^ ]*//') ;; esac
  DISPLAY=$display JEV_REDUCED_MOTION=${JEV_REDUCED_MOTION:-1} "$bin" "$@" >/dev/null 2>&1 &
  app=$!
  sleep "${CAPTURE_WAIT:-4}"
  if ! kill -0 $app 2>/dev/null; then echo "capture: flashboard exited for $name" >&2; return 1; fi
  window=$(DISPLAY=$display timeout 10 xdotool search --sync --class flashboard | head -n 1)
  if [ -n "$keys" ]; then
    for key in $(echo "$keys" | tr ',' ' '); do DISPLAY=$display xdotool windowfocus "$window" key "$key"; sleep 0.4; done
  fi
  DISPLAY=$display import -window "$window" "$out/$name.png"
  kill $app 2>/dev/null || true
  wait $app 2>/dev/null || true
}
grep -v '^#' "$frames" | while IFS='|' read -r name options; do
  name=$(echo "$name" | tr -d ' ')
  case $name in "$only"*) ;; *) continue ;; esac
  # shellcheck disable=SC2086 # the options are words
  shot "$name" $options
done
