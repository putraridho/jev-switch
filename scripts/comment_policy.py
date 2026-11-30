#!/usr/bin/env python3
"""Fail on non-doc `//` comments in Rust source.

The talk "All Code Is Slop (Except Mine)" argues comments are liabilities: they go
stale, are not enforceable, and inflate every file an agent reads. This check makes the
rule executable: a `//` line that is not a doc comment (`///`, `//!`) and not an allowed
justification fails, so the ban cannot drift.

Allowed: `// SAFETY:` (Rust's required unsafe justification). Everything else must be a
doc comment or removed.

Run:  python3 -I scripts/comment_policy.py [root]
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIRS = ["crates", "src", "tests"]

# A line whose first non-space is `//` but not `///` or `//!`.
LINE = re.compile(r"^\s*//(?![!/])")
ALLOWED = re.compile(r"^\s*//\s*SAFETY:")


def violations(root):
    found = []
    for name in DIRS:
        base = root / name
        if not base.is_dir():
            continue
        for path in sorted(base.rglob("*.rs")):
            for i, line in enumerate(path.read_text().splitlines(), 1):
                if LINE.match(line) and not ALLOWED.match(line):
                    found.append("%s:%d: %s" % (path.relative_to(root), i, line.strip()))
    return found


def main(argv):
    root = Path(argv[1]) if len(argv) > 1 else ROOT
    bad = violations(root)
    if not bad:
        print("no non-doc `//` comments under %s" % ", ".join(DIRS))
        return 0
    print("%d non-doc `//` comment(s):" % len(bad))
    for line in bad[:50]:
        print("  " + line)
    if len(bad) > 50:
        print("  ... and %d more" % (len(bad) - 50))
    print("Remove them, or make them `///` doc comments (`// SAFETY:` is allowed).")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
