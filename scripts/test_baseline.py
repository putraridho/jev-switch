#!/usr/bin/env python3
"""Tests for `scripts/baseline.py`, driven by a fake jev-code (no network, no quota).

Run:  python3 -I scripts/test_baseline.py
"""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import baseline  # noqa: E402

FAKE = r'''#!/usr/bin/env python3
import json, sys
from pathlib import Path
args = sys.argv[1:]
arm = args[args.index("-m") + 1] if "-m" in args else "auto"
prompt = args[args.index("-p") + 1]
out = {"status": "answered", "exit_code": 0, "answer": "", "message": "", "provider": arm,
       "model": arm + "-model", "attempts": 1, "elapsed_ms": 1500, "usage": {"input_tokens": 10, "output_tokens": 5}}
if arm == "good":
    if "add()" in prompt:
        p = Path("calc.py"); p.write_text(p.read_text().replace("a - b", "a + b"))
    if "RETRY_LIMIT" in prompt:
        out["answer"] = "load_retry_limit, default 7"
else:
    out.update(status="failed", exit_code=1, attempts=2, message="claude hit its usage limit")
print(json.dumps(out))
'''


def main():
    with tempfile.TemporaryDirectory() as tmp:
        fake = Path(tmp) / "fake-jev-code"
        fake.write_text(FAKE)
        fake.chmod(0o755)
        out = Path(tmp) / "out"
        env = dict(os.environ, JEV_CODE_BIN=str(fake))
        cmd = [sys.executable, "-I", str(HERE / "baseline.py")]
        arms = ["--arms", "good,bad", "--tasks", "bugfix,explain"]

        dry = subprocess.run(cmd + ["run", "--out", str(out)] + arms, env=env, capture_output=True, text=True, check=True)
        assert "4 turns to run" in dry.stdout and "dry run" in dry.stdout, dry.stdout
        assert not out.exists(), "a dry run writes nothing"

        subprocess.run(cmd + ["run", "--out", str(out), "--yes"] + arms, env=env, capture_output=True, text=True, check=True)
        rows = [json.loads(l) for l in (out / "runs.jsonl").read_text().splitlines()]
        assert len(rows) == 4, rows
        good = [r for r in rows if r["arm"] == "good"]
        assert all(r["passed"] for r in good), good

        again = subprocess.run(cmd + ["run", "--out", str(out), "--yes"] + arms, env=env, capture_output=True, text=True, check=True)
        assert "0 turns to run (4 already recorded)" in again.stdout, again.stdout

        table = baseline.summary(rows)
        assert table["good"]["completion"] == 1.0 and table["good"]["interventions"] == 0.0, table
        assert table["good"]["quota_interruptions"] == 0.0 and table["good"]["median_s"] == 1.5, table
        assert table["bad"]["completion"] == 0.0 and table["bad"]["interventions"] == 1.0, table
        assert table["bad"]["quota_interruptions"] == 1.0, table

        rep = subprocess.run(cmd + ["report", "--out", str(out)], capture_output=True, text=True, check=True)
        assert "| good | 2 | 100% | 0% |" in rep.stdout, rep.stdout

    for task in baseline.TASKS:
        with tempfile.TemporaryDirectory() as tmp:
            baseline.scratch_repo(task, Path(tmp))
            ok, _ = baseline.checked(task, {"answer": ""}, Path(tmp))
            assert not ok, f"{task['id']} passes before any change"

    explain = next(t for t in baseline.TASKS if t["id"] == "explain")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        baseline.scratch_repo(explain, root)
        (root / "settings.py").write_text("x = 1\n")
        ok, why = baseline.checked(explain, {"answer": "load_retry_limit, 7"}, root)
        assert not ok and "read-only" in why, why
    print("test_baseline.py ok")


if __name__ == "__main__":
    main()
