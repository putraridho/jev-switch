#!/usr/bin/env python3
"""Keep the project's feature map in sync with its source of truth.

The source of truth — a file that lists the features, and the regex that reads their
names out of it — comes from `docs/features.toml`, falling back to jev-code's own layout
when that file is absent. The check fails when a feature is in the source but missing
from the map, or named in the map but absent from the source.

Run:  python3 -I scripts/feature_map.py
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

DEFAULT_SOURCE = "crates/tui/src/command_table.rs"
DEFAULT_PATTERN = r'name:\s*"/([a-z0-9-]+)"'
DEFAULT_MAP = "docs/features.md"
CONFIG = "docs/features.toml"
MAP_NAME = re.compile(r"`/([a-z0-9-]+)`")


def config():
    """`(source, pattern, map)` from `docs/features.toml`, else the defaults."""
    source, pattern, map_file = DEFAULT_SOURCE, DEFAULT_PATTERN, DEFAULT_MAP
    path = ROOT / CONFIG
    if path.is_file():
        for line in path.read_text().splitlines():
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, _, value = line.partition("=")
            key, value = key.strip(), value.strip()
            if key == "source":
                source = value
            elif key == "pattern":
                pattern = value
            elif key == "map":
                map_file = value
    return source, pattern, map_file


def command_names(source, pattern):
    path = ROOT / source
    if not path.exists():
        sys.exit("missing feature source: " + source)
    return set(re.compile(pattern).findall(path.read_text()))


def mapped_names(map_file):
    path = ROOT / map_file
    if not path.exists():
        return set()
    return set(MAP_NAME.findall(path.read_text()))


def main():
    source, pattern, map_file = config()
    code = command_names(source, pattern)
    doc = mapped_names(map_file)
    missing = sorted(code - doc)
    stale = sorted(doc - code)
    if not missing and not stale:
        print("feature map covers all %d features" % len(code))
        return 0
    if missing:
        print("feature map is missing %d feature(s): %s" % (len(missing), ", ".join(missing)))
        print("  add a row for each to " + map_file)
    if stale:
        print("feature map lists %d unknown feature(s): %s" % (len(stale), ", ".join(stale)))
        print("  remove them or fix the spelling in " + map_file)
    return 1


if __name__ == "__main__":
    sys.exit(main())
