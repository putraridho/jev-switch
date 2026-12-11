#!/bin/sh
# Frees disk in target/: keeps only the newest build folder of each flashboard crate (older ones are
# stale copies from earlier builds) and drops the incremental caches. Safe while nothing is building.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
build="$here/target/debug/build"
[ -d "$build" ] || exit 0
for crate in "$build"/flashboard-*; do
  [ -d "$crate" ] || continue
  ls -1t "$crate" | tail -n +2 | while read -r old; do rm -rf "${crate:?}/${old:?}"; done
done
rm -rf "${here:?}/target/debug/incremental"
df -h "$here" | tail -1
