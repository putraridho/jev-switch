#!/usr/bin/env bash
# Fails when a Linux release binary needs a newer glibc than the oldest system we ship for.
#
#   scripts/check-glibc.sh <binary>...
#
# The floor is Ubuntu 24.04's glibc (GLIBC_FLOOR, default 2.39). A binary links against the
# glibc of the machine that built it, so one built on a newer runner (Flashboard 1.0.0 on
# ubuntu-latest, then Ubuntu 26.04) refuses to start on 24.04 with "GLIBC_2.43 not found".
# The release workflows build Linux on ubuntu-24.04 and run this on every Linux binary
# before packaging.
set -euo pipefail

floor="${GLIBC_FLOOR:-2.39}"
[ "$#" -gt 0 ] || { echo "usage: scripts/check-glibc.sh <binary>..." >&2; exit 2; }
command -v objdump >/dev/null || { echo "check-glibc: objdump is missing (apt install binutils)" >&2; exit 2; }

status=0
for bin in "$@"; do
  [ -f "$bin" ] || { echo "check-glibc: no such file: $bin" >&2; status=1; continue; }
  newest="$(objdump -T "$bin" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -Vu | tail -n 1)"
  if [ -z "$newest" ]; then
    echo "check-glibc: $bin needs no versioned glibc symbol"
  elif [ "$(printf '%s\n%s\n' "$floor" "$newest" | sort -V | tail -n 1)" != "$floor" ]; then
    echo "check-glibc: $bin needs glibc $newest, newer than $floor (Ubuntu 24.04); build it on ubuntu-24.04" >&2
    objdump -T "$bin" | grep -F "GLIBC_$newest" | awk '{print "  " $NF}' | sort -u | head -n 10 >&2
    status=1
  else
    echo "check-glibc: $bin needs glibc $newest (floor $floor)"
  fi
done
exit "$status"
