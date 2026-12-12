#!/usr/bin/env bash
# Build Flashboard's installers from an already built `flashboard` binary.
#
#   dashboard/native/packaging/package.sh <profile> <formats> <out-dir>
#
# <profile> is the cargo profile the binary was built with (`dist` for a release, see
# [profile.dist] in dashboard/native/Cargo.toml; `release` works too). <formats> is a comma
# list of: deb, appimage (Linux), rpm (Linux), app, dmg (macOS), nsis, wix (Windows).
# The installers land in <out-dir>, named by cargo-packager: Flashboard_<version>_<arch>.<ext>.
#
# Needs cargo-packager (`cargo install cargo-packager --locked --version =0.11.8`) and jq;
# `rpm` also needs cargo-generate-rpm (`--version =0.21.1`). The version is the one in
# dashboard/native/Cargo.toml [workspace.package], so the release has a single place to bump.
# Set FLASHBOARD_SIGNING_IDENTITY to sign the macOS app with that identity (the build's own
# ad-hoc "-" signature otherwise); packager.json holds everything else. Under CI=true
# cargo-packager skips Finder's layout of the .dmg window, so this script clears CI for it.
# Set FLASHBOARD_TARGET to the target triple of a cross-built binary (`cargo build --target`,
# as the release builds the Apple Silicon app on an Intel Mac): the binary is then read from
# target/<triple>/<profile> and the installers are named for that triple's architecture.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
native="$(cd "$here/.." && pwd)"
profile="${1:?usage: package.sh <profile> <formats> <out-dir>}"
formats="${2:?usage: package.sh <profile> <formats> <out-dir>}"
mkdir -p "${3:?usage: package.sh <profile> <formats> <out-dir>}"
out="$(cd "$3" && pwd)"
# Windows' cargo-packager is a native program: hand it C:/ paths, not Git Bash's /c/ ones.
winpath() { if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s\n' "$1"; fi; }
# `release` is cargo's name for the profile and its folder; every other profile has its own.
target="${FLASHBOARD_TARGET:-}"
bindir="$native/target/${target:+$target/}$profile"
[ -f "$bindir/flashboard" ] || [ -f "$bindir/flashboard.exe" ] || { echo "no built flashboard in $bindir" >&2; exit 1; }

version="$(awk -F'"' '/^\[workspace.package\]/{f=1;next} /^\[/{f=0} f && /^version/{print $2; exit}' "$native/Cargo.toml")"
[ -n "$version" ] || { echo "no version in $native/Cargo.toml" >&2; exit 1; }

# cargo-packager fetches AppImage's helper tools the first time and saves them mode 764, which
# the newest appimagetool refuses ("AppRun" must be readable by everyone). Fetching them here
# with mode 755 makes it skip its own download.
seed_appimage_tools() {
  local arch tools base="https://github.com/tauri-apps/binary-releases/releases/download"
  arch="$(uname -m)"
  tools="${XDG_CACHE_HOME:-$HOME/.cache}/.cargo-packager/AppImage"
  mkdir -p "$tools"
  fetch() { [ -f "$tools/$1" ] || { curl -fsSL --proto '=https' -o "$tools/$1" "$2" && chmod 755 "$tools/$1"; }; }
  fetch "AppRun-$arch" "$base/apprun-old/AppRun-$arch"
  fetch "linuxdeploy-$arch.AppImage" "$base/linuxdeploy/linuxdeploy-$arch.AppImage"
  fetch linuxdeploy-plugin-appimage.AppImage "https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-$arch.AppImage"
}

want_rpm=0
packager_formats=()
IFS=, read -r -a requested <<<"$formats"
for f in "${requested[@]}"; do
  if [ "$f" = rpm ]; then want_rpm=1; else packager_formats+=("$f"); fi
  if [ "$f" = appimage ]; then seed_appimage_tools; fi
done

if [ "${#packager_formats[@]}" -gt 0 ]; then
  config="$(jq -c --arg v "$version" --arg bin "$(winpath "$bindir")" --arg id "${FLASHBOARD_SIGNING_IDENTITY:-}" \
    '.version = $v | .binariesDir = $bin | if $id != "" then .macos.signingIdentity = $id else . end' "$here/packager.json")"
  joined="$(IFS=,; echo "${packager_formats[*]}")"
  # Paths in the config (icons, desktop template, dmg background) are relative to this folder.
  (cd "$here" && CI=false cargo packager --config "$config" --formats "$joined" --out-dir "$(winpath "$out")" ${target:+--target "$target"})
fi

if [ "$want_rpm" = 1 ]; then
  (cd "$native" && cargo generate-rpm -p crates/app --profile "$profile" --metadata-overwrite packaging/rpm.toml -o "$out")
fi
# The names the in-app updater of Flashboard 0.x looks up (dashboard/crates/usage-io/src/updater.rs):
# the product name capitalised, and Debian's name for the x86_64 AppImage. The packages
# themselves are named `flashboard`.
for f in "$out"/flashboard[_-]*; do
  [ -f "$f" ] || continue
  name="$(basename "$f")"
  name="Flashboard${name#flashboard}"
  name="${name/_x86_64.AppImage/_amd64.AppImage}"
  mv -- "$f" "$out/$name"
done
rm -rf "$out/.cargo-packager"
ls -la "$out"
