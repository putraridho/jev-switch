#!/usr/bin/env python3
"""Drive jev-code's TUI over a real PTY and print the screen.

A one-off command to show a UI change works without writing a PTY scenario first. It runs
the real binary against the hermetic fakes (no quota, no network), sends keystrokes, waits
for expected text, and prints the final screen.

Each argument is one step, in order:

  key:<text>     send keystrokes; \\r = Enter, \\x1b = Esc, \\x04 = Ctrl-D
  expect:<text>  wait for <text> on the screen, else fail
  screen:        print the screen now (for a mid-sequence snapshot)
  anything else  send it as a message followed by Enter (a command or a prompt)

Needs `cargo build --bin code`.

Run:  python3 -I scripts/drive.py key:/help screen: key:\\x1b key:\\x04
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from pty_ux.harness import *  # noqa: F401,F403  (World, Pty, start_jev, screen_text, Fail, ...)


def decode_key(text):
    return (
        text.replace("\\r", "\r")
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\x1b", "\x1b")
        .replace("\\x04", "\x04")
        .replace("\\\\", "\\")
    )


def main():
    if not os.path.exists(BIN):
        print("missing %s: run `cargo build --bin code` first" % BIN, file=sys.stderr)
        return 2
    steps = sys.argv[1:]
    if not steps:
        print("no steps: give `key:...` and/or `expect:...` arguments", file=sys.stderr)
        return 2

    jev, url = start_jev()
    world = World(url, "drive")
    try:
        p = Pty(world, [world.repo], "drive")
        try:
            prompt_ready(p)
            for step in steps:
                if step == "screen:":
                    p.settle(0.3)
                    print(screen_text(p.vt))
                elif step.startswith("key:"):
                    p.send(decode_key(step[4:]))
                elif step.startswith("expect:"):
                    p.expect(step[7:], 15, "waiting for %r" % step[7:])
                else:
                    p.send(step + "\r")
            p.settle(0.5)
            print(screen_text(p.vt))
        except Fail as e:
            print("drive.py: " + str(e), file=sys.stderr)
            print(screen_text(p.vt))
            return 1
        finally:
            p.close()
    finally:
        world.cleanup()
        jev.shutdown()
    return 0


if __name__ == "__main__":
    sys.exit(main())
