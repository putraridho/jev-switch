#!/usr/bin/env python3
"""Measure the audit log's quality metrics, to test whether the trust-pyramid workflow helps.

Reads the audit log (~/.local/state/jev-router/audit.jsonl, or XDG_STATE_HOME), one JSON
event per line, and reports the metrics the workflow should move:

  verification coverage   % of turns whose changes were checked (verdict passed/failed)
  rejected (check)        % of turns a failed check caught
  rejected (reverted)     % of turns you undid
  rework                  % of turns that redid files after a failure or revert
  tokens/turn             mean tokens spent per turn

Usage:
  bench.py                  print the current metrics
  bench.py snap [name]      save them to target/bench/<name-or-now>.json
  bench.py diff <file>      print the change from a snapshot to now
  bench.py diff <a> <b>     print the change from snapshot a to b

Run with `python3 -I scripts/bench.py`.
"""

import json
import os
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def audit_path():
    state = os.environ.get("XDG_STATE_HOME") or os.path.expanduser("~/.local/state")
    return os.path.join(state, "jev-router", "audit.jsonl")


def metrics(path):
    """Count the turn events in `path`; `None` when the log is unreadable."""
    m = {
        "turns": 0, "verified": 0, "passed": 0, "failed": 0,
        "accepted": 0, "rejected_check": 0, "rejected_reverted": 0, "unverified": 0,
        "rework": 0, "spent": 0, "in_tokens": 0, "out_tokens": 0,
    }
    try:
        f = open(path, encoding="utf-8")
    except OSError:
        return None
    with f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                obj = json.loads(line)
            except json.JSONDecodeError:
                continue
            if not isinstance(obj, dict) or obj.get("event") != "turn":
                continue
            m["turns"] += 1
            verdict = obj.get("verdict")
            if verdict is not None:
                m["verified"] += 1
                if verdict == "passed":
                    m["passed"] += 1
                else:
                    m["failed"] += 1
            q = obj.get("quality") or {}
            acc = q.get("acceptance", "unverified")
            if acc == "accepted":
                m["accepted"] += 1
            elif acc == "rejected_check_failed":
                m["rejected_check"] += 1
            elif acc == "rejected_reverted":
                m["rejected_reverted"] += 1
            else:
                m["unverified"] += 1
            if q.get("rework") not in (None, "", "none"):
                m["rework"] += 1
            m["spent"] += q.get("spent_tokens", 0) or 0
            m["in_tokens"] += obj.get("in_tokens") or 0
            m["out_tokens"] += obj.get("out_tokens") or 0
    return m


def render(m):
    n = max(m["turns"], 1)
    rows = [
        ("turns", str(m["turns"])),
        ("verification coverage", pct(m["verified"], n)),
        ("  passed", pct(m["passed"], n)),
        ("  failed", pct(m["failed"], n)),
        ("rejected (check)", pct(m["rejected_check"], n)),
        ("rejected (reverted)", pct(m["rejected_reverted"], n)),
        ("rework", pct(m["rework"], n)),
        ("tokens/turn", "%.0f (spent)" % (m["spent"] / n)),
        ("in/out tokens", "%d / %d" % (m["in_tokens"], m["out_tokens"])),
    ]
    width = max(len(k) for k, _ in rows)
    for k, v in rows:
        print("  %s  %s" % (k.ljust(width), v))


def pct(count, n):
    return "%5.1f%%  (%d)" % (100.0 * count / n, count)


def snap(name):
    m = metrics(audit_path())
    if m is None:
        print("no audit log at %s" % audit_path(), file=sys.stderr)
        return 1
    out = ROOT / "target" / "bench"
    out.mkdir(parents=True, exist_ok=True)
    if name is None:
        name = time.strftime("%Y-%m-%d-%H%M%S")
    path = out / (name if name.endswith(".json") else name + ".json")
    path.write_text(json.dumps(m, indent=2))
    print("wrote %s" % path)
    render(m)
    return 0


def delta(base, now):
    n_b, n_n = max(base["turns"], 1), max(now["turns"], 1)
    keys = ["turns", "verified", "rejected_check", "rejected_reverted", "rework", "spent"]
    print("  %-22s %12s %12s" % ("metric", "before", "after"))
    for k in keys:
        if k == "turns":
            b, a = str(base[k]), str(now[k])
        elif k == "spent":
            b, a = "%.0f" % (base[k] / n_b), "%.0f" % (now[k] / n_n)
        else:
            b, a = pct(base[k], n_b), pct(now[k], n_n)
        print("  %-22s %12s %12s" % (k, b, a))


def main(argv):
    args = argv[1:]
    if not args:
        m = metrics(audit_path())
        if m is None:
            print("no audit log at %s" % audit_path(), file=sys.stderr)
            return 1
        render(m)
        return 0
    if args[0] == "snap":
        return snap(args[1] if len(args) > 1 else None)
    if args[0] == "diff":
        if len(args) == 2:
            base = json.loads(Path(args[1]).read_text())
            now = metrics(audit_path())
            if now is None:
                return 1
        elif len(args) == 3:
            base = json.loads(Path(args[1]).read_text())
            now = json.loads(Path(args[2]).read_text())
        else:
            print("usage: bench.py diff <snapshot> [<snapshot>]", file=sys.stderr)
            return 2
        delta(base, now)
        return 0
    print("usage: bench.py [snap [name] | diff <a> [<b>]]", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
