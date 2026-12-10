#!/usr/bin/env python3
"""Does orchestrate mode save money? Also sums up jev-code's worker attempts
(`orchestration.jsonl`): how they landed, which models ran them, how long they took.
Reads the gateway logs and compares each
orchestrated task's actual cost with the same tokens priced as if Sonnet had done
all of it. A task is the typed prompt plus the follow-up turns (subagent hand-backs,
the planner's review) up to the user's next prompt.

    python3 -I scripts/orch_report.py [--since YYYY-MM-DD] [--state DIR]

Costs are in Sonnet-equivalent units, from assumed price ratios (below), not a bill.
The counterfactual keeps the tokens the orchestrated turn actually used, so it does
not know if Sonnet alone would have needed fewer or more; read the result as an
estimate, and watch the quality columns next to it.
"""
import argparse
import collections
import datetime
import json
import os
import statistics
import sys

# Relative price per token type, Anthropic's usual ratios (input = 1).
IN, CACHE_WRITE, CACHE_WRITE_1H, CACHE_READ, OUT = 1.0, 1.25, 2.0, 0.1, 5.0
# Relative price per model family, Sonnet = 1, as Claude Code's own cost estimate
# (`claude -p` total_cost_usd) prices the same calls: Opus 2.0x, Fable 4.0x (cache write
# and output; Fable's cache read is ~2x), Haiku ~0.05x. Measured 2026-11-16 with small
# prompts; an estimate, not a bill.
FAMILY = {"opus": 2.0, "fable": 4.0, "sonnet": 1.0, "haiku": 0.05}
MIN_TURNS = 10  # fewer orchestrated turns than this is an anecdote, not a result


def family(model):
    return next((f for f in FAMILY if f in (model or "")), "sonnet")


NEAR_MISS_BAND = 0.15  # how far under the cutoff still counts as "just under"


def is_vetoed(check):
    """Jev judged this prompt a sequence of dependent steps, so it is never orchestrated.
    Rows from before the veto existed have no `vetoed` field and were never vetoed."""
    return bool(check.get("vetoed"))


def number(v):
    """`v` when it is a real number (not a bool, not missing or null), else None."""
    return v if isinstance(v, (int, float)) and not isinstance(v, bool) else None


def score(check):
    """The raw `multi_part_p` of a check, or None when the row has no number for it (Jev
    failed or timed out). Such a row is never a near miss or a veto: there is nothing to rank."""
    return number(check.get("multi_part_p"))


def near_misses(checks, cutoff):
    """Checks that did not trigger but whose raw multi-part judgment came close, by raw
    `multi_part_p` (what Jev said, before the veto; old rows only have that field).
    Vetoed checks are left out: `vetoes` lists them, and their raw score is high on purpose."""
    return [c for c in checks
            if not c.get("trigger") and not is_vetoed(c) and score(c) is not None and score(c) >= cutoff - NEAR_MISS_BAND]


def vetoes(checks):
    """Prompts the sequential veto actually held back: a sequence whose raw `multi_part_p`
    reached the row's cutoff (a sequence that scored low was never going to trigger).
    Highest raw score first."""
    held = [c for c in checks
            if is_vetoed(c) and score(c) is not None and number(c.get("cutoff")) is not None and score(c) >= c["cutoff"]]
    return sorted(held, key=lambda c: -score(c))


def write_1h(u):
    """Cache writes kept for an hour (2x input), as the gateway's turn log or the API's
    nested `cache_creation` reports them; the rest of the writes are five-minute (1.25x)."""
    nested = (u.get("cache_creation") or {}).get("ephemeral_1h_input_tokens", 0)
    return min(u.get("cache_creation_1h_input_tokens", nested), u.get("cache_creation_input_tokens", 0))


def tokens_cost(u):
    return (
        u.get("input_tokens", 0) * IN
        + (u.get("cache_creation_input_tokens", 0) - write_1h(u)) * CACHE_WRITE
        + write_1h(u) * CACHE_WRITE_1H
        + u.get("cache_read_input_tokens", 0) * CACHE_READ
        + u.get("output_tokens", 0) * OUT
    )


def worker_summary(rows):
    """jev-code's worker attempts (`orchestration.jsonl`, one row per attempt) summed up: how
    many, how many answered, how each landed (`tests_passed`, `review_tests_failed`, …; rows
    from before landings were logged count as `unknown`), per worker model, and the median wall
    time. Rows that are not worker attempts are skipped."""
    rows = [r for r in rows if r.get("kind") == "delegate"]
    walls = [w for w in (number(r.get("wall_ms")) for r in rows) if w is not None]
    models = collections.Counter(f"{r.get('provider') or '?'}:{r.get('model') or '?'}" for r in rows)
    return {
        "attempts": len(rows),
        "ok": sum(1 for r in rows if r.get("ok") is True),
        "read_only": sum(1 for r in rows if r.get("read_only") is True),
        "landings": collections.Counter(r.get("landing") or "unknown" for r in rows),
        "errors": collections.Counter(r.get("error_kind") for r in rows if r.get("ok") is not True and r.get("error_kind")),
        "models": models,
        "median_wall_s": statistics.median(walls) / 1000 if walls else None,
    }


def print_workers(summary):
    if not summary["attempts"]:
        return
    s = summary
    print(f"jev-code workers: {s['attempts']} attempts, {s['ok']} answered, {s['read_only']} read-only"
          + (f", median {s['median_wall_s']:.0f}s" if s["median_wall_s"] is not None else ""))
    print(f"  landed: {dict(s['landings'].most_common())}")
    if s["errors"]:
        print(f"  failed: {dict(s['errors'].most_common())}")
    print(f"  models: {dict(s['models'].most_common())}")


def read_jsonl(path):
    try:
        with open(path) as f:
            for line in f:
                try:
                    yield json.loads(line)
                except ValueError:
                    pass
    except FileNotFoundError:
        return


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--state", default=os.path.expanduser("~/.local/state/jev-router"))
    ap.add_argument("--since", default="")
    ap.add_argument("--exclude", action="append", default=[], metavar="PREFIX",
                    help="ignore sessions whose id starts with PREFIX (repeatable), e.g. test traffic")
    a = ap.parse_args()
    since_ms = int(datetime.datetime.fromisoformat(a.since).timestamp() * 1000) if a.since else 0

    keep = lambda s: not any(str(s or "").startswith(x) for x in a.exclude)  # noqa: E731
    turns = [t for t in read_jsonl(f"{a.state}/turns.jsonl") if t.get("ts_ms", 0) >= since_ms and keep(t.get("session"))]
    by_turn = collections.defaultdict(list)
    for r in list(read_jsonl(f"{a.state}/usage.jsonl.1")) + list(read_jsonl(f"{a.state}/usage.jsonl")):
        if r.get("usage") and r.get("prompt_id") and r.get("ts_ms", 0) >= since_ms and keep(r.get("session")):
            by_turn[(r["session"], r["prompt_id"])].append(r)

    def cost(rows):
        actual = sum(tokens_cost(r["usage"]) * FAMILY[family(r["model"])] for r in rows)
        as_sonnet = sum(tokens_cost(r["usage"]) for r in rows)
        return actual, as_sonnet

    # A task is a prompt the user typed plus the turns that follow it until their next
    # prompt: subagent hand-backs and the planner's review run as separate turns, so
    # counting only the first would hide most of an orchestrated task's cost. The
    # gateway logs a decision for typed prompts only, which tells the two apart.
    typed = {(g.get("session"), g.get("prompt_id")) for g in read_jsonl(f"{a.state}/gateway.jsonl")}
    tasks, current = [], None
    for t in sorted(turns, key=lambda t: t.get("ts_ms", 0)):
        if not t.get("prompt_id"):
            continue
        if (t["session"], t["prompt_id"]) in typed:
            current = {"turn": t, "turns": [t], "session": t["session"]}
            tasks.append(current)
        elif current and current["session"] == t["session"]:
            current["turns"].append(t)
    orch, other = [], []
    for k in tasks:
        rows = [r for t in k["turns"] for r in by_turn.get((t["session"], t["prompt_id"]), [])]
        if not rows:
            continue
        reason = (k["turn"].get("decision") or {}).get("reason")
        (orch if reason == "orchestrate" else other).append((k, rows))

    logged = [c for c in read_jsonl(f"{a.state}/orch.jsonl") if c.get("ts", 0) * 1000 >= since_ms and keep(c.get("session"))]
    checks = [c for c in logged if c.get("kind") != "worker"]
    workers = [c for c in logged if c.get("kind") == "worker"]
    cutoff = checks[-1]["cutoff"] if checks else None
    not_opus = [c for c in checks if c.get("skipped")]
    if not_opus:
        print(f"multi-part prompts left on normal routing because it would not use Opus: {len(not_opus)}")
    print(f"orchestrate checks: {len(checks)}, triggered: {sum(1 for c in checks if c.get('trigger'))}"
          + (f" (cutoff {cutoff})" if cutoff else ""))
    if cutoff:
        near = near_misses(checks, cutoff)
        print(f"  just under the cutoff (within {NEAR_MISS_BAND}, raw multi_part, vetoes excluded): {len(near)}")
        for c in near[:5]:
            print(f"    p={c['multi_part_p']:.2f}  {c.get('prompt', '')[:80]!r}")
    held = vetoes(checks)
    if held:
        print(f"  multi-part prompts the sequence veto kept on one thread: {len(held)}")
        for c in held[:5]:
            seq = number(c.get("sequential_p"))
            print(f"    multi_part={score(c):.2f} sequential={'-' if seq is None else f'{seq:.2f}'}  "
                  f"{c.get('prompt', '')[:80]!r}")

    if workers:
        picked = collections.Counter(w.get("model") or "planner's choice" for w in workers)
        print(f"worker models picked by Jev: {dict(picked)}")
    planners = collections.Counter(c.get("planner") for c in checks if c.get("trigger"))
    if planners:
        print(f"planner models picked by Jev: {dict(planners)}")
    print_workers(worker_summary(
        r for r in read_jsonl(f"{a.state}/orchestration.jsonl") if r.get("ts_ms", 0) >= since_ms and keep(r.get("session"))))

    print(f"\norchestrated tasks with usage: {len(orch)}")
    if not orch:
        print("nothing to compare yet.")
        return 0

    rows_out, tot_a, tot_s = [], 0.0, 0.0
    delegated = clean = 0
    for k, rows in orch:
        t = k["turn"]
        act, sonnet = cost(rows)
        main_cost = sum(tokens_cost(r["usage"]) * FAMILY[family(r["model"])] for r in rows if r["class"] == "main")
        tools = t.get("tools") or {}
        did_delegate = bool(tools.get("Agent") or tools.get("Task"))
        ended = k["turns"][-1].get("ended")
        delegated += did_delegate
        clean += ended == "end_turn"
        tot_a += act
        tot_s += sonnet
        rows_out.append((k, act, sonnet, main_cost, did_delegate, ended))

    print(f"\n{'task':18} {'turns':>5} {'actual':>12} {'as-Sonnet':>12} {'saving':>8} {'planner%':>9} deleg  ended")
    for k, act, sonnet, main_cost, d, ended in rows_out:
        t = k["turn"]
        print(f"{t['prompt_id'][:8]}…{t['session'][:6]:9} {len(k['turns']):5} {act:12,.0f} {sonnet:12,.0f} "
              f"{(1 - act / sonnet) if sonnet else 0:8.0%} {main_cost / act if act else 0:9.0%} {'yes' if d else 'NO ':5}  {ended}")

    print("\nparallelism (Agent calls per planner message):")
    for k, rows in orch:
        batches = [sum(1 for x in (r.get("tools_called") or []) if x == "Agent") for r in rows if r["class"] == "main"]
        batches = [b for b in batches if b]
        calls = sum(batches)
        verdict = "parallel" if calls and max(batches) > 1 else ("ONE AT A TIME" if calls > 1 else "single step")
        print(f"  {k['turn']['prompt_id'][:8]}…: {calls} Agent calls in {len(batches)} message(s), largest batch {max(batches, default=0)} -> {verdict}")

    print(f"\ntotal actual {tot_a:,.0f} vs as-Sonnet {tot_s:,.0f}: "
          f"{'saves' if tot_a < tot_s else 'COSTS'} {abs(1 - tot_a / tot_s):.0%} (Sonnet-equivalent units)")
    print(f"planner delegated (Agent call, first turn): {delegated}/{len(orch)}; last turn ended normally: {clean}/{len(orch)}")

    # Context: what comparable ordinary turns cost per request, same pricing.
    sizes = [cost(r)[0] for _, r in other if len(r) >= 20]
    if sizes:
        print(f"ordinary tasks with 20+ requests: {len(sizes)}, median cost {statistics.median(sizes):,.0f} "
              f"(orchestrated median {statistics.median(x[1] for x in rows_out):,.0f})")

    if len(orch) < MIN_TURNS:
        print(f"\nOnly {len(orch)} orchestrated tasks (< {MIN_TURNS}): too few to conclude anything.")
    print("\nCaveats: ratios are assumed, not billed; the as-Sonnet figure reuses the turn's own tokens;"
          " check the quality columns (delegated, ended) before trusting a saving.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
