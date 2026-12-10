"""Scenarios: the information commands (/settings, /audit, /history, /bench, /cost, /cache,
/budget, /privacy, /failover, /scoreboard, /config). Each runs real fake-CLI turns first, so
the numbers they print are the ones the fake reported (15 tokens in, 3 out, 5 of them cached)."""

import os

from .harness import *  # noqa: F401,F403


def session(w, name, turns, then, env=None):
    """Start jev-code, run `turns` turns, hand the live Pty to `then`, quit."""
    p = Pty(w, [w.repo], name, env=env)
    try:
        prompt_ready(p)
        for _ in range(turns):
            ask(p, "explain quick")
        then(p)
        quit_with_ctrl_d(p)
    finally:
        p.close()


def sheet(p, command, *needles):
    p.send(command + "\r")
    for needle in needles:
        p.expect(needle, 10, f"{needle!r} in the answer to {command}")
    wait_prompt(p, 5, "the prompt")


@scenario
def settings_names_the_file_each_value_came_from(w):
    folder = os.path.join(w.home, ".config", "jev-code")
    os.makedirs(folder)
    with open(os.path.join(folder, "config.env"), "w") as f:
        f.write("JEV_THEME=mono\n")
    session(w, "settings", 0, lambda p: sheet(p, "/settings", "settings from files", "JEV_THEME", "mono"))


@scenario
def audit_lists_each_turn_with_its_model(w):
    session(w, "audit", 1, lambda p: sheet(p, "/audit", "Audit log: the last 1 of 1 entries", "Answered · claude · claude-sonnet-5-5", "explain quick"))


@scenario
def history_counts_the_turns_and_tokens_of_the_day(w):
    session(w, "history", 2, lambda p: sheet(p, "/history", "Usage history", "2 turns (0 failed)", "30 in / 6 out tokens", "claude-sonnet-5-5 x2"))


@scenario
def health_sums_up_the_last_day_per_provider(w):
    session(w, "health", 2, lambda p: sheet(p, "/health", "Last 24 hours · 2 turns · 0 failovers", "claude", "2 attempts", "2 ok"))


@scenario
def bench_ranks_nothing_until_three_turns_are_recorded(w):
    session(w, "bench-two", 2, lambda p: sheet(p, "/bench", "No ranking yet: a model needs 3 recorded turns", "33% of input read from cache"))

    def ranked(p):
        mark = len(p.raw)
        sheet(p, "/bench", "claude-sonnet-5-5")
        if "No ranking yet" in p.printed_since(mark):
            raise Fail(f"after 3 recorded turns /bench should rank the model:\n{p.tail()}")

    session(w, "bench-three", 1, ranked)


@scenario
def cost_adds_up_the_session_by_model_and_cache(w):
    session(w, "cost", 2, lambda p: sheet(p, "/cost", "COST THIS SESSION", "2 turns", "claude · claude-sonnet-5-5       2", "30 / 6", "33%", "CACHE BY PROVIDER"))


@scenario
def cache_reports_the_hit_rate_and_what_is_warm(w):
    session(w, "cache", 1, lambda p: sheet(p, "/cache", "CACHE BY PROVIDER", "hit  33%", "read      5", "rebuilt     10", "WARM NOW", "first turn"))


@scenario
def budget_sets_a_cap_that_the_sheet_and_the_next_start_show(w):
    def set_cap(p):
        sheet(p, "/budget usd 5", "✓")
        sheet(p, "/budget", "session: $0.0000 / 0 tokens spent", "$5.00")

    session(w, "budget-1", 1, set_cap)

    def kept(p):
        sheet(p, "/budget", "$5.00")

    session(w, "budget-2", 0, kept)


@scenario
def privacy_local_only_switches_on_and_the_sheet_says_so(w):
    def switch(p):
        sheet(p, "/privacy", "local-only     off", "secret scan    on")
        sheet(p, "/privacy local-only on", "✓")
        sheet(p, "/privacy", "local-only     on")

    session(w, "privacy", 0, switch)


@scenario
def failover_changes_how_many_models_a_turn_may_try(w):
    def change(p):
        sheet(p, "/failover", "max-attempts   all", "paid-fallback  on")
        sheet(p, "/failover max-attempts 2", "✓")
        sheet(p, "/failover paid-fallback off", "✓")
        sheet(p, "/failover", "max-attempts   2", "paid-fallback  off")

    session(w, "failover-1", 0, change)

    def kept(p):
        sheet(p, "/failover", "max-attempts   2", "paid-fallback  off")

    session(w, "failover-2", 0, kept)


@scenario
def scoreboard_counts_answers_per_provider(w):
    session(w, "scoreboard", 2, lambda p: sheet(p, "/scoreboard", "SCOREBOARD", "claude     2 answered   0 failed  100% ok"))


@scenario
def config_shows_the_effective_settings_without_the_key_value(w):
    def show(p):
        sheet(p, "/config", "JEV_API_KEY", "FILES", "permissions", "history")
        rows = [r for r in p.vt.screen() if r.startswith("JEV_API_KEY")]
        if not rows or " set " not in rows[-1]:
            raise Fail(f"the key should show as set:\n{p.tail()}")
        if "test" in rows[-1]:
            raise Fail(f"the key's value must never be shown: {rows[-1]!r}")

    session(w, "config", 0, show)
