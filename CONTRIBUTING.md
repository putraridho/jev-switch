# Contributing to jev-router

This file says plainly what we want and what we do not want right now, so you can tell quickly
whether a change is worth your time. The current plan lives in [`NEXT.md`](NEXT.md) section 0;
read it before proposing anything that is not a bug fix.

## What we want

- **Bug fixes.** Please send them. Small, tested fixes to `jev-code`, `jev-claude` or the routing
  core are welcome at any time.
- **Clear bug reports.** Use the bug report template. A repro plus the output of
  `jev-code doctor` gets a fix much faster than a one-line description.

## What is gated

- **Features are gated behind the 30-day routing-value gate.** The plan is to prove routing is
  worth it before adding any new surface, so during the gate we merge bug fixes and correctness
  fixes, not new features or new surfaces. You are welcome to open a feature request (use the
  feature request template) so it is on the list when the gate closes — but do not expect a
  feature pull request to be merged before then, and do not promise roadmap items that
  [`NEXT.md`](NEXT.md) has paused.

## What we do not want

- **A T3 fork.** We are not forking T3, and we do not want a fork-shaped contribution: no
  rebranding, no cloning a T3 feature, no importing T3 code. T3 is a compatibility target we
  route inside, not our codebase.

## Before you open a pull request

1. Open an issue first (bug or feature request) unless the fix is trivial and self-evident.
2. Read [`AGENTS.md`](AGENTS.md) for the build, test and style rules. `scripts/check.sh` is the
   local gate.
3. Keep the change small and on one topic.
4. For a user-visible change, add a bullet under `## Unreleased` in [`CHANGELOG.md`](CHANGELOG.md),
   following [`docs/changelog-guide.md`](docs/changelog-guide.md).
5. Fill in the pull request template.

## House rules

- Match the voice of the rest of the repo: plain, direct, no fluff.
- A contribution should not commit the project to work that is paused or gated in
  [`NEXT.md`](NEXT.md).
