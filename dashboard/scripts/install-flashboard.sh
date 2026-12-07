#!/bin/sh
# Install the newest Flashboard desktop release on Linux or macOS (separate from jev-code).
#
#   curl -fsSL https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.sh | sh
#   sh install-flashboard.sh [--uninstall] [dest]
#
# Linux: downloads the portable tarball, checks SHA-256, installs jev-dashboard + desktop
# entry + icons (default dest: ~/.local/bin). Native .deb, .rpm and .AppImage packages are
# also attached to each Flashboard GitHub release.
# macOS: downloads the .dmg for your architecture, checks SHA-256, and copies Flashboard.app
# to /Applications (or ~/Applications if /Applications is not writable).
set -eu

repo="putraridho/jev-switch"

fail() {
  printf '%s\n' "Flashboard: $*" >&2
  exit 1
}

mode=install
if [ "${1-}" = "--uninstall" ]; then
  mode=uninstall
  shift
fi
[ "$#" -le 1 ] || fail 'usage: install-flashboard.sh [--uninstall] [dest]'
dest="${1-}"

os="$(uname -s)"
arch="$(uname -m)"

if [ "$mode" = uninstall ]; then
  case "$os" in
    Linux)
      bin_dest="${dest:-$HOME/.local/bin}"
      data="${XDG_DATA_HOME:-$HOME/.local/share}"
      config="${XDG_CONFIG_HOME:-$HOME/.config}"
      rm -f -- "$bin_dest/jev-dashboard" \
        "$data/applications/dev.jev.flashboard.desktop" \
        "$config/autostart/dev.jev.flashboard.desktop"
      for size in 16x16 32x32 48x48 64x64 128x128 256x256; do
        rm -f -- "$data/icons/hicolor/$size/apps/dev.jev.flashboard.png"
      done
      echo "uninstalled Flashboard from $bin_dest"
      ;;
    Darwin)
      app_dest="${dest:-/Applications}"
      rm -rf -- "$app_dest/Flashboard.app" "$HOME/Applications/Flashboard.app" \
        "$HOME/Library/LaunchAgents/dev.jev.flashboard.plist"
      echo "uninstalled Flashboard"
      ;;
    *) fail "unsupported OS: $os" ;;
  esac
  exit 0
fi

# Find the newest Flashboard release tag (`flashboard-v*`), ignoring `jev-code` releases (`v*`).
tag="$(curl -fsSL "https://api.github.com/repos/$repo/releases?per_page=30" \
  | sed -n 's/.*"tag_name": *"\(flashboard-v[^"]*\)".*/\1/p' | head -n 1)"
case "$tag" in
  flashboard-v[0-9]*) ;;
  *) fail "could not find a Flashboard release on $repo" ;;
esac
version="${tag#flashboard-v}"
base="https://github.com/$repo/releases/download/$tag"

work="$(mktemp -d)"
mount_dir=""
cleanup() {
  if [ -n "$mount_dir" ] && [ -d "$mount_dir" ]; then
    hdiutil detach "$mount_dir" -quiet 2>/dev/null || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT

verify_sha256() {
  file="$1"
  sha_file="$2"
  want="$(cut -d ' ' -f 1 "$sha_file")"
  if command -v sha256sum >/dev/null 2>&1; then
    got="$(sha256sum "$file" | cut -d ' ' -f 1)"
  else
    got="$(shasum -a 256 "$file" | cut -d ' ' -f 1)"
  fi
  [ "$want" = "$got" ] || fail "checksum mismatch (expected $want, got $got); nothing was installed"
}

case "$os-$arch" in
  Linux-x86_64)
    asset="jev-dashboard-$tag-linux-x86_64.tar.gz"
    echo "downloading Flashboard $version for linux-x86_64"
    curl -fsSL --proto '=https' -o "$work/$asset" "$base/$asset"
    curl -fsSL --proto '=https' -o "$work/$asset.sha256" "$base/$asset.sha256"
    verify_sha256 "$work/$asset" "$work/$asset.sha256"
    tar -xzf "$work/$asset" -C "$work"
    if [ -n "$dest" ]; then
      "$work/jev-dashboard-$tag-linux-x86_64/install.sh" "$dest"
    else
      "$work/jev-dashboard-$tag-linux-x86_64/install.sh"
    fi
    ;;
  Darwin-arm64 | Darwin-x86_64)
    if [ "$arch" = "arm64" ]; then
      dmg_arch="aarch64"
    else
      dmg_arch="x64"
    fi
    asset="Flashboard_${version}_${dmg_arch}.dmg"
    echo "downloading Flashboard $version for macos-$dmg_arch"
    curl -fsSL --proto '=https' -o "$work/$asset" "$base/$asset"
    curl -fsSL --proto '=https' -o "$work/$asset.sha256" "$base/$asset.sha256"
    verify_sha256 "$work/$asset" "$work/$asset.sha256"
    mount_dir="$work/mnt"
    mkdir -p "$mount_dir"
    hdiutil attach "$work/$asset" -mountpoint "$mount_dir" -nobrowse -quiet
    if [ -n "$dest" ]; then
      app_dest="$dest"
    elif [ -w "/Applications" ]; then
      app_dest="/Applications"
    else
      app_dest="$HOME/Applications"
    fi
    mkdir -p "$app_dest"
    rm -rf "$app_dest/Flashboard.app"
    cp -R "$mount_dir/Flashboard.app" "$app_dest/Flashboard.app"
    echo "installed Flashboard $version in $app_dest/Flashboard.app"
    ;;
  *)
    fail "no prebuilt Flashboard installer for $os-$arch"
    ;;
esac
