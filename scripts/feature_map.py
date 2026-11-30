#!/usr/bin/env python3
"""Keep `docs/features.md` in sync with the slash-command table.

The command table `crates/tui/src/command_table.rs` is the source of truth for
every slash command. This check fails when a command in the table is missing
from the feature map, or when the map names a command the table does not have.

It is wired into `scripts/check.sh`, so every provider's CI lands on the same
red gate regardless of which model wrote the change.

Run:  python3 -I scripts/feature_map.py
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TABLE = ROOT / "crates" / "tui" / "src" / "command_table.rs"
MAP = ROOT / "docs" / "features.md"

# `name: "/model"` in the table; `` `/model` `` in the map.
NAME = re.compile(r'name:\s*"/([a-z0-9-]+)"')
DOC = re.compile(r"`/([a-z0-9-]+)`")


def command_names():
    if not TABLE.exists():
        sys.exit("missing command table: " + str(TABLE))
    return set(NAME.findall(TABLE.read_text()))


def mapped_names():
    if not MAP.exists():
        return set()
    return set(DOC.findall(MAP.read_text()))


def main():
    code = command_names()
    doc = mapped_names()
    missing = sorted(code - doc)  # in the table, absent from the map
    stale = sorted(doc - code)    # in the map, absent from the table
    if not missing and not stale:
        print("feature map covers all %d commands" % len(code))
        return 0
    if missing:
        print("feature map is missing %d command(s): %s"
              % (len(missing), ", ".join(missing)))
        print("  add a row for each to docs/features.md")
    if stale:
        print("feature map lists %d unknown command(s): %s"
              % (len(stale), ", ".join(stale)))
        print("  remove them or fix the spelling in docs/features.md")
    return 1


if __name__ == "__main__":
    sys.exit(main())
