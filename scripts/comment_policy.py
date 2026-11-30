#!/usr/bin/env python3
"""Ban non-doc `//` comments in Rust source, and (with `--fix`) remove them safely.

A `//` line that is not a doc comment (`///`, `//!`) and not `// SAFETY:` is a
violation. The scanner tracks raw strings and block comments so it never mistakes
string content for a comment: a `//` inside `r#"..."#` or `/* ... */` is left alone.

Modes:
  (default)   list violations, exit 1 if any
  --count     print the number of violations
  --max N     fail only when there are more than N
  --dry-run   show what --fix would remove, without writing
  --fix       remove the violating comment lines

Run:  python3 -I scripts/comment_policy.py [--count|--max N|--dry-run|--fix] [root]
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIRS = ["crates", "src", "tests"]

LINE = re.compile(r"^\s*//(?![!/])")
ALLOWED = re.compile(r"^\s*//\s*SAFETY:")


def skip_quoted(line, i, quote):
    """Skip a single-line string/char literal starting at the opening quote."""
    i += 1
    n = len(line)
    while i < n:
        if line[i] == "\\":
            i += 2
            continue
        if line[i] == quote:
            return i + 1
        i += 1
    return n


def raw_at(line, i):
    """If a raw string starts at `i` (`r"`, `r#"`, ..., `br"`, `br#"`), return
    `(hash_count, index_of_opening_quote)`, else `None`."""
    j = i
    if line[j] == "b":
        j += 1
        if j >= len(line) or line[j] != "r":
            return None
    if line[j] != "r":
        return None
    k = j + 1
    hashes = 0
    while k < len(line) and line[k] == "#":
        hashes += 1
        k += 1
    if k < len(line) and line[k] == '"':
        return hashes, k
    return None


def scan(line, in_block, raw):
    """Advance the block-comment / raw-string state through one kept line."""
    i, n = 0, len(line)
    while i < n:
        if in_block:
            j = line.find("*/", i)
            if j < 0:
                return in_block, raw
            in_block = False
            i = j + 2
            continue
        if raw is not None:
            j = line.find('"', i)
            if j < 0:
                return in_block, raw
            hashes = raw
            if line[j + 1:j + 1 + hashes] == "#" * hashes:
                raw = None
                i = j + 1 + hashes
            else:
                i = j + 1
            continue
        c = line[i]
        d = line[i + 1] if i + 1 < n else ""
        if c == "/" and d == "/":
            return in_block, raw
        if c == "/" and d == "*":
            in_block = True
            i += 2
            continue
        if c == '"':
            i = skip_quoted(line, i, '"')
            continue
        if c == "'":
            i = skip_quoted(line, i, "'")
            continue
        if c == "b" and d == '"':
            i = skip_quoted(line, i + 1, '"')
            continue
        if c in "rb":
            info = raw_at(line, i)
            if info is not None:
                hashes, quote = info
                close = line.find('"' + "#" * hashes, quote + 1)
                if close != -1:
                    i = close + 1 + hashes
                else:
                    return in_block, hashes
                continue
        i += 1
    return in_block, raw


def comment_lines(text):
    """0-based indices of removable full-line `//` comment lines."""
    lines = text.split("\n")
    in_block = False
    raw = None
    out = []
    for idx, line in enumerate(lines):
        if LINE.match(line) and not ALLOWED.match(line) and not in_block and raw is None:
            out.append(idx)
            continue  # a line comment runs to end of line: state is unchanged
        in_block, raw = scan(line, in_block, raw)
    return out


def rs_files(root):
    files = []
    for name in DIRS:
        base = root / name
        if base.is_dir():
            files.extend(sorted(base.rglob("*.rs")))
    return files


def main(argv):
    root = ROOT
    mode = "list"
    max_count = None
    args = argv[1:]
    i = 0
    while i < len(args):
        arg = args[i]
        if arg == "--count":
            mode = "count"
        elif arg == "--max":
            mode = "max"
            i += 1
            max_count = int(args[i])
        elif arg == "--dry-run":
            mode = "dry-run"
        elif arg == "--fix":
            mode = "fix"
        elif arg == "--help":
            print("usage: comment_policy.py [--count|--max N|--dry-run|--fix] [root]")
            return 0
        else:
            root = Path(arg)
        i += 1

    removed = 0
    for path in rs_files(root):
        text = path.read_text()
        idxs = comment_lines(text)
        if not idxs:
            continue
        removed += len(idxs)
        if mode == "fix":
            keep = set(idxs)
            lines = [l for j, l in enumerate(text.split("\n")) if j not in keep]
            path.write_text("\n".join(lines))
        elif mode == "dry-run":
            for idx in idxs:
                print("%s:%d: %s" % (path.relative_to(root), idx + 1, text.split("\n")[idx].strip()))

    if mode == "count":
        print(removed)
        return 0
    if mode == "fix":
        print("removed %d non-doc `//` comment line(s)" % removed)
        return 0
    if mode == "dry-run":
        print("%d non-doc `//` comment line(s) would be removed" % removed)
        return 0
    if mode == "max":
        if removed <= max_count:
            print("no new non-doc `//` comments (%d total, %d allowed)" % (removed, max_count))
            return 0
        print("%d new non-doc `//` comment(s): %d total, %d allowed"
              % (removed - max_count, removed, max_count))
        print("run `python3 -I scripts/comment_policy.py` to list them")
        return 1

    # default: list
    if removed == 0:
        print("no non-doc `//` comments under %s" % ", ".join(DIRS))
        return 0
    print("%d non-doc `//` comment(s):" % removed)
    for path in rs_files(root):
        text = path.read_text()
        for idx in comment_lines(text):
            print("  %s:%d: %s" % (path.relative_to(root), idx + 1, text.split("\n")[idx].strip()))
    print("Remove them, or make them `///` doc comments (`// SAFETY:` is allowed).")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
