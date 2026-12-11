#!/usr/bin/env bash
# Stops a release unless the ci workflow passed on the commit being released.
#   scripts/require-ci-green.sh <sha>     (needs GH_TOKEN and GITHUB_REPOSITORY, as in Actions)
# A release builds from one commit; this makes sure that commit is one CI has checked in full,
# so nothing ships that only a branch's narrowed run (or no run) looked at.
set -euo pipefail
sha="${1:?usage: require-ci-green.sh <sha>}"
# Only a full run counts: a push to main or a manual run. A pull request's run skips the
# areas the branch did not touch, and a push to another branch may check nothing at all (ci
# stops at once unless other pull requests are stacked on it).
passed=$(gh api "repos/$GITHUB_REPOSITORY/actions/workflows/ci.yml/runs?head_sha=$sha&status=success&per_page=100" \
    --jq '[.workflow_runs[] | select(.event == "workflow_dispatch" or (.event == "push" and .head_branch == "main"))] | length')
if [ "${passed:-0}" -gt 0 ]; then
    echo "ci passed in full on $sha"
    exit 0
fi
echo "::error title=ci has not passed in full on ${sha:0:12}::Land the commit through scripts/land.sh (or wait for its ci run to pass), then release again."
exit 1
