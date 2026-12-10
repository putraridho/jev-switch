#!/usr/bin/env bash
# Package a Flashboard release build into a Linux archive, and its checksum.
#
#   dashboard/scripts/package-release.sh <tag> [out-dir] [platform]
#
# Run it after:
#   cd dashboard/native && cargo build --profile dist --locked -p flashboard-native
# <platform> is linux-x86_64 (default) or linux-aarch64; the binary is read from
# dashboard/native/target/dist.
# It writes <out-dir>/jev-dashboard-<tag>-<platform>.tar.gz and the same name + .sha256. The
# archive keeps its pre-1.0 name because the in-app updater of every release so far looks it up
# (dashboard/crates/usage-io/src/updater.rs).
# The folder inside holds the binary, install.sh, the desktop entry and the hicolor icons,
# so `tar -xzf ... && ./jev-dashboard-<tag>-<platform>/install.sh` needs no source tree. The
# binary is `flashboard`; the same file is also there as `jev-dashboard`, the name that updater
# extracts. install.sh ignores that copy. Drop it when the updater asks for `flashboard`.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
tag="${1:?usage: package-release.sh <tag> [out-dir]}"
out="${2:-dist}"
platform="${3:-linux-x86_64}"
name="jev-dashboard-$tag-$platform"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$out"
out="$(cd "$out" && pwd)"
binary="$root/dashboard/native/target/dist/flashboard"
[ -f "$binary" ] || { echo "built binary not found: $binary" >&2; exit 1; }
dir="$stage/$name"
mkdir -p "$dir/icons"
install -m755 "$binary" "$dir/flashboard"
install -m755 "$binary" "$dir/jev-dashboard"
install -m755 "$here/install-release.sh" "$dir/install.sh"
install -m644 "$root/dashboard/packaging/dev.jev.flashboard.desktop" "$dir/dev.jev.flashboard.desktop"
for file in 16x16.png 32x32.png 48x48.png 64x64.png 128x128.png 256x256.png; do
  install -m644 "$root/dashboard/native/packaging/icons/$file" "$dir/icons/$file"
done
archive="$name.tar.gz"
tar -czf "$out/$archive" -C "$stage" "$name"
(
  cd "$out"
  if command -v sha256sum >/dev/null; then sha256sum "$archive"; else shasum -a 256 "$archive"; fi > "$archive.sha256"
)
echo "wrote $out/$archive and $archive.sha256"
