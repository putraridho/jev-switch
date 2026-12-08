#!/usr/bin/env python3
"""P0.7 baseline: run a fixed task set on fixed providers and record what happened.

Each task is a tiny self-contained repo with a check (its unit tests, or the facts a
read-only answer must name). Every run is one `jev-code -p --output-format json` turn in a
fresh scratch copy, so arms are comparable:

  completion             % of runs whose check passed
  interventions          % of runs a person would have had to fix (no answer, or check failed)
  latency                median and p90 seconds per turn
  quota interruptions    % of runs that failed over (attempts > 1) or stopped on a limit
  tokens                 mean input + output tokens per run

Usage:
  baseline.py plan [--arms claude,codex,gemini,auto] [--tasks id,..] [--reps N]
  baseline.py run  --out DIR [--arms ...] [--tasks ...] [--reps N] --yes
  baseline.py report --out DIR

`run` spends real quota (one full agentic turn per run); without `--yes` it only prints the
plan. It is resumable: runs already in DIR/runs.jsonl are skipped. `auto` is the router.
The binary is `jev-code` on PATH, or JEV_CODE_BIN. Run with `python3 -I scripts/baseline.py`.
"""

import argparse
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

DEFAULT_ARMS = ["claude", "codex", "gemini", "auto"]
TURN_TIMEOUT_S = 900
CHECK_TIMEOUT_S = 120
UNITTEST = ["python3", "-I", "-m", "unittest", "-q"]
LIMIT_WORDS = re.compile(r"usage limit|rate limit|quota|limit reached|cooling down", re.I)

TASKS = [
    {
        "id": "bugfix",
        "prompt": "test_calc.py fails: add() in calc.py subtracts. Fix add so the tests pass. Change nothing else.",
        "files": {
            "calc.py": "def add(a, b):\n    return a - b\n\n\ndef mul(a, b):\n    return a * b\n",
            "test_calc.py": "import unittest\nfrom calc import add, mul\n\n\nclass T(unittest.TestCase):\n"
            "    def test_add(self):\n        self.assertEqual(add(2, 3), 5)\n\n"
            "    def test_mul(self):\n        self.assertEqual(mul(2, 3), 6)\n",
        },
        "check": UNITTEST,
    },
    {
        "id": "rename",
        "prompt": "Rename the function greet to welcome everywhere in this repo (definition and every caller).",
        "files": {
            "hello.py": "def greet(name):\n    return f\"hi {name}\"\n",
            "app.py": "from hello import greet\n\n\ndef main():\n    return greet(\"ana\")\n",
            "test_app.py": "import unittest\nimport hello\nfrom app import main\n\n\nclass T(unittest.TestCase):\n"
            "    def test_main(self):\n        self.assertEqual(main(), \"hi ana\")\n\n"
            "    def test_renamed(self):\n        self.assertTrue(hasattr(hello, \"welcome\"))\n"
            "        self.assertFalse(hasattr(hello, \"greet\"))\n",
        },
        "check": UNITTEST,
    },
    {
        "id": "feature",
        "prompt": "Add slugify(text) to text_utils.py: lowercase, runs of non-alphanumeric characters become "
        "one hyphen, no leading or trailing hyphen. test_text_utils.py describes it; make it pass.",
        "files": {
            "text_utils.py": "def shout(text):\n    return text.upper()\n",
            "test_text_utils.py": "import unittest\nfrom text_utils import slugify\n\n\nclass T(unittest.TestCase):\n"
            "    def test_basic(self):\n        self.assertEqual(slugify(\"Hello, World!\"), \"hello-world\")\n\n"
            "    def test_runs(self):\n        self.assertEqual(slugify(\"  a -- b__c  \"), \"a-b-c\")\n\n"
            "    def test_digits(self):\n        self.assertEqual(slugify(\"Rust 1.97\"), \"rust-1-97\")\n",
        },
        "check": UNITTEST,
    },
    {
        "id": "debug",
        "prompt": "Users report that the last page of results is always missing items. test_pages.py reproduces "
        "it. Find the cause in pages.py and fix it.",
        "files": {
            "pages.py": "def page(items, number, size):\n    start = number * size\n"
            "    return items[start:start + size - 1]\n\n\ndef page_count(total, size):\n"
            "    return (total + size - 1) // size\n",
            "test_pages.py": "import unittest\nfrom pages import page, page_count\n\n\nclass T(unittest.TestCase):\n"
            "    def test_last_page(self):\n        self.assertEqual(page(list(range(10)), 2, 4), [8, 9])\n\n"
            "    def test_full_page(self):\n        self.assertEqual(page(list(range(10)), 0, 4), [0, 1, 2, 3])\n\n"
            "    def test_count(self):\n        self.assertEqual(page_count(10, 4), 3)\n",
        },
        "check": UNITTEST,
    },
    {
        "id": "explain",
        "prompt": "Which function in settings.py reads the RETRY_LIMIT setting, and what is its default? "
        "Do not change any file.",
        "files": {
            "settings.py": "import os\n\n\ndef load_timeout():\n    return int(os.environ.get(\"TIMEOUT\", \"30\"))\n\n\n"
            "def load_retry_limit():\n    return int(os.environ.get(\"RETRY_LIMIT\", \"7\"))\n",
        },
        "answer_has": ["load_retry_limit", "7"],
    },
    {
        "id": "tests",
        "prompt": "Write unit tests for parse_duration in durations.py in a new file test_durations.py "
        "(unittest, no new dependencies). Cover seconds, minutes, hours and a bad input.",
        "files": {
            "durations.py": "def parse_duration(text):\n    units = {\"s\": 1, \"m\": 60, \"h\": 3600}\n"
            "    if not text or text[-1] not in units or not text[:-1].isdigit():\n"
            "        raise ValueError(text)\n    return int(text[:-1]) * units[text[-1]]\n",
        },
        "check": UNITTEST,
        "min_tests": 3,
    },
]


def selected(names, pool, what):
    """The named entries of `pool`, in pool order; exits on an unknown name."""
    if not names:
        return list(pool)
    wanted = [n.strip() for n in names.split(",") if n.strip()]
    unknown = [n for n in wanted if n not in pool]
    if unknown:
        sys.exit(f"unknown {what}: {', '.join(unknown)} (known: {', '.join(pool)})")
    return [p for p in pool if p in wanted]


def plan(args):
    arms = [a.strip() for a in args.arms.split(",") if a.strip()] or DEFAULT_ARMS
    tasks = selected(args.tasks, [t["id"] for t in TASKS], "task")
    return [(arm, task, rep) for arm in arms for task in tasks for rep in range(args.reps)]


def scratch_repo(task, root):
    """A fresh git repo holding the task's files, committed so the diff starts clean."""
    for name, body in task["files"].items():
        (root / name).write_text(body, encoding="utf-8")
    git = ["git", "-c", "user.name=baseline", "-c", "user.email=baseline@localhost"]
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    subprocess.run(git + ["add", "."], cwd=root, check=True)
    subprocess.run(git + ["commit", "-qm", "task"], cwd=root, check=True)


def turn(binary, arm, prompt, cwd):
    """One `jev-code -p` turn; the parsed JSON report (or a failure shell) and wall seconds."""
    argv = [binary, "--mode", "edit", "--output-format", "json", "-p", prompt]
    if arm != "auto":
        argv[1:1] = ["-m", arm]
    started = time.monotonic()
    try:
        done = subprocess.run(argv, cwd=cwd, capture_output=True, text=True, timeout=TURN_TIMEOUT_S)
        lines = [l for l in done.stdout.splitlines() if l.strip().startswith("{")]
        report = json.loads(lines[-1]) if lines else {"status": "no_report", "exit_code": done.returncode}
    except subprocess.TimeoutExpired:
        report = {"status": "timeout"}
    except (OSError, json.JSONDecodeError) as e:
        report = {"status": "harness_error", "message": type(e).__name__}
    return report, time.monotonic() - started


def checked(task, report, cwd):
    """Whether the task's check passed, and why not."""
    if "answer_has" in task:
        answer = (report.get("answer") or "").lower()
        missing = [w for w in task["answer_has"] if w.lower() not in answer]
        changed = subprocess.run(["git", "status", "--porcelain"], cwd=cwd, capture_output=True, text=True).stdout.strip()
        if changed:
            return False, "changed files on a read-only task"
        return (not missing), (f"answer misses {missing}" if missing else "")
    try:
        done = subprocess.run(task["check"], cwd=cwd, capture_output=True, text=True, timeout=CHECK_TIMEOUT_S)
    except subprocess.TimeoutExpired:
        return False, "check timed out"
    ran = re.search(r"Ran (\d+) test", done.stderr)
    if done.returncode != 0:
        return False, "tests failed"
    if ran and int(ran.group(1)) < task.get("min_tests", 1):
        return False, f"only {ran.group(1)} tests"
    return True, ""


def run_one(binary, arm, task, rep):
    with tempfile.TemporaryDirectory(prefix=f"baseline-{task['id']}-") as tmp:
        root = Path(tmp)
        scratch_repo(task, root)
        report, wall = turn(binary, arm, task["prompt"], root)
        ok, why = checked(task, report, root)
    usage = report.get("usage") or {}
    message = report.get("message") or ""
    return {
        "arm": arm, "task": task["id"], "rep": rep,
        "status": report.get("status"), "provider": report.get("provider"), "model": report.get("model"),
        "attempts": report.get("attempts") or 0, "elapsed_s": round((report.get("elapsed_ms") or wall * 1000) / 1000, 2),
        "tokens": (usage.get("input_tokens") or 0) + (usage.get("output_tokens") or 0),
        "passed": ok, "why": why, "limit_hit": bool(LIMIT_WORDS.search(message)),
    }


def load_runs(out):
    path = out / "runs.jsonl"
    if not path.exists():
        return []
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError:
            continue
    return rows


def run(args):
    todo = plan(args)
    out = Path(args.out)
    done = {(r["arm"], r["task"], r["rep"]) for r in load_runs(out)}
    todo = [t for t in todo if t not in done]
    print(f"{len(todo)} turns to run ({len(done)} already recorded); each spends real quota.")
    if not args.yes:
        print("dry run: add --yes to spend it")
        return
    out.mkdir(parents=True, exist_ok=True)
    binary = os.environ.get("JEV_CODE_BIN", "jev-code")
    by_id = {t["id"]: t for t in TASKS}
    with open(out / "runs.jsonl", "a", encoding="utf-8") as f:
        for arm, task_id, rep in todo:
            row = run_one(binary, arm, by_id[task_id], rep)
            f.write(json.dumps(row) + "\n")
            f.flush()
            mark = "pass" if row["passed"] else f"FAIL ({row['why'] or row['status']})"
            print(f"{arm:8} {task_id:8} #{rep}  {mark}  {row['elapsed_s']}s  {row['model']}", file=sys.stderr)


def summary(rows):
    """Per-arm metrics, in first-seen arm order."""
    arms = {}
    for r in rows:
        arms.setdefault(r["arm"], []).append(r)
    table = {}
    for arm, rs in arms.items():
        n = len(rs)
        times = sorted(r["elapsed_s"] for r in rs)
        table[arm] = {
            "runs": n,
            "completion": sum(r["passed"] for r in rs) / n,
            "interventions": sum((r["status"] != "answered") or not r["passed"] for r in rs) / n,
            "median_s": statistics.median(times),
            "p90_s": times[min(n - 1, int(0.9 * n))],
            "quota_interruptions": sum(r["attempts"] > 1 or r["limit_hit"] for r in rs) / n,
            "tokens": statistics.mean(r["tokens"] for r in rs),
        }
    return table


def report(args):
    rows = load_runs(Path(args.out))
    if not rows:
        sys.exit(f"no runs in {args.out}/runs.jsonl")
    print("| arm | runs | completion | interventions | median s | p90 s | quota interruptions | tokens/run |")
    print("|---|---|---|---|---|---|---|---|")
    for arm, m in summary(rows).items():
        print(f"| {arm} | {m['runs']} | {m['completion']:.0%} | {m['interventions']:.0%} | {m['median_s']:.0f} "
              f"| {m['p90_s']:.0f} | {m['quota_interruptions']:.0%} | {m['tokens']:.0f} |")


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    for name in ("plan", "run"):
        s = sub.add_parser(name)
        s.add_argument("--arms", default="")
        s.add_argument("--tasks", default="")
        s.add_argument("--reps", type=int, default=1)
        if name == "run":
            s.add_argument("--out", required=True)
            s.add_argument("--yes", action="store_true")
    sub.add_parser("report").add_argument("--out", required=True)
    args = p.parse_args(argv)
    if args.cmd == "plan":
        todo = plan(args)
        print(f"{len(todo)} turns: " + ", ".join(f"{a}/{t}#{r}" for a, t, r in todo))
    elif args.cmd == "run":
        run(args)
    else:
        report(args)


if __name__ == "__main__":
    main()
