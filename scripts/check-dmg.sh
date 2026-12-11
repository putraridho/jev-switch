#!/usr/bin/env bash
# Checks a built Flashboard .dmg on macOS: no license prompt, a sealed app signature, and
# the window laid out as dashboard/native/packaging/packager.json asks (cargo xtask check-dmg).
#   scripts/check-dmg.sh <file.dmg>
set -euo pipefail
dmg="${1:?usage: check-dmg.sh <file.dmg>}"
root="$(cd "$(dirname "$0")/.." && pwd)"
# The .dmg has no license agreement to accept: hdiutil would ask for it on stdin, which under
# `curl | sh` is the install script, so the scripted install would be cancelled.
if hdiutil imageinfo "$dmg" | grep -q 'Software License Agreement: true'; then
    echo "::error::the .dmg carries a license agreement; remove licenseFile in packager.json"; exit 1
fi
mnt="$(mktemp -d)/dmg"
hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$dmg" < /dev/null > /dev/null
trap 'hdiutil detach "$mnt" > /dev/null || true' EXIT
# A downloaded app whose bundle isn't sealed is "damaged and can't be opened".
codesign --verify --deep --strict --verbose=2 "$mnt/Flashboard.app"
cargo run --quiet --manifest-path "$root/xtask/Cargo.toml" -- check-dmg "$mnt" "$root/dashboard/native/packaging/packager.json"
