#!/usr/bin/env bash
# Flashboard UI: types, lint and unit tests. scripts/check.sh runs it; CI runs it in its own job.
set -eu
pnpm --dir dashboard install --frozen-lockfile
pnpm --dir dashboard check
pnpm --dir dashboard lint
pnpm --dir dashboard test
