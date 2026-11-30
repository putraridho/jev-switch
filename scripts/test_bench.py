#!/usr/bin/env python3
"""Tests for `scripts/bench.py`'s audit-log reader.

Run:  python3 -I scripts/test_bench.py
"""

import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bench import metrics  # noqa: E402


def main():
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "audit.jsonl"
        lines = [
            {"event": "turn", "verdict": "passed", "quality": {"acceptance": "accepted", "spent_tokens": 100}},
            {"event": "turn", "verdict": "failed", "quality": {"acceptance": "rejected_check_failed", "rework": "after_failed_check", "spent_tokens": 200}},
            {"event": "turn", "quality": {"acceptance": "unverified"}},
            {"event": "turn", "quality": {"acceptance": "rejected_reverted", "rework": "after_revert"}},
            {"event": "export", "path": "/x"},
            "not json",
        ]
        path.write_text("\n".join(json.dumps(line) for line in lines) + "\n")
        m = metrics(str(path))
        assert m["turns"] == 4, m
        assert m["verified"] == 2 and m["passed"] == 1 and m["failed"] == 1, m
        assert m["accepted"] == 1 and m["rejected_check"] == 1 and m["rejected_reverted"] == 1 and m["unverified"] == 1, m
        assert m["rework"] == 2, m
        assert m["spent"] == 300, m

    print("test_bench.py ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
