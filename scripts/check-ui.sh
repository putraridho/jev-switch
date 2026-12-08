#!/usr/bin/env bash
# Flashboard UI: types, lint and unit tests. scripts/check.sh runs them all; CI runs each in its
# own job: scripts/check-ui.sh [check] [lint] [test]
set -eu
[ "$#" -gt 0 ] || set -- check lint test
pnpm --dir dashboard install --frozen-lockfile
for step in "$@"; do
    case "$step" in
        check | lint | test) pnpm --dir dashboard "$step" ;;
        *) echo "Usage: scripts/check-ui.sh [check] [lint] [test]" >&2; exit 2 ;;
    esac
done
