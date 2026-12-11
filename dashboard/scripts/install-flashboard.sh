#!/bin/sh
# Install the newest Flashboard desktop release on Linux or macOS (separate from jev-code).
#
#   curl -fsSL https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.sh | sh
#   sh install-flashboard.sh [--portable] [dest]
#   sh install-flashboard.sh --uninstall [dest]
#
# Linux (x86_64, ARM64): installs the native package with sudo, the .deb on Debian/Ubuntu (apt)
# or the .rpm on Fedora/RHEL/openSUSE (dnf, yum or zypper). With --portable or a dest folder, or
# when no package fits or sudo is unavailable, it installs the portable tarball instead:
# flashboard + desktop entry + icons under your home (default dest: ~/.local/bin). A
# .AppImage is also attached to each Flashboard release.
# macOS: downloads Flashboard.app for your architecture (the .app.tar.gz; the .dmg for releases
# before 0.5.2), checks SHA-256, and puts it in /Applications (or ~/Applications if
# /Applications is not writable). Flashboard isn't notarized by Apple, so a copy downloaded in a
# browser must be allowed once in System Settings; this copy opens straight away (see below).
# Every download's SHA-256 is checked before anything is installed.
#
# Everything runs from main(), called on the last line, so a download cut short runs nothing.
set -eu

repo="putraridho/jev-switch"

fail() {
  printf '%s\n' "Flashboard: $*" >&2
  exit 1
}

# Run a command as root (directly, or through sudo).
as_root() {
  if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi
}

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

# Download a release file and its .sha256 into $work and check it; returns 1 if either is missing.
fetch_verified() {
  curl -fsSL --proto '=https' -o "$work/$1" "$base/$1" 2>/dev/null || return 1
  curl -fsSL --proto '=https' -o "$work/$1.sha256" "$base/$1.sha256" 2>/dev/null || return 1
  verify_sha256 "$work/$1" "$work/$1.sha256"
}

uninstall() {
  case "$os" in
    Linux)
      # The native package, if one is installed (cargo-packager names it after the product, lower-cased).
      if command -v dpkg-query >/dev/null 2>&1 && dpkg-query -W flashboard >/dev/null 2>&1; then
        as_root apt-get remove -y flashboard
      elif command -v rpm >/dev/null 2>&1 && rpm -q flashboard >/dev/null 2>&1; then
        if command -v dnf >/dev/null 2>&1; then as_root dnf remove -y flashboard
        elif command -v yum >/dev/null 2>&1; then as_root yum remove -y flashboard
        else as_root zypper --non-interactive remove flashboard
        fi
      fi
      bin_dest="${dest:-$HOME/.local/bin}"
      data="${XDG_DATA_HOME:-$HOME/.local/share}"
      config="${XDG_CONFIG_HOME:-$HOME/.config}"
      rm -f -- "$bin_dest/flashboard" "$bin_dest/jev-dashboard" \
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
}

install_linux() {
  case "$arch" in
    x86_64) platform=linux-x86_64 deb_arch=amd64 rpm_arch=x86_64 ;;
    *) platform=linux-aarch64 deb_arch=arm64 rpm_arch=aarch64 ;;
  esac
  native=""
  if [ "$portable" = no ]; then
    if command -v apt-get >/dev/null 2>&1 && command -v dpkg >/dev/null 2>&1; then
      native=deb asset="Flashboard_${version}_${deb_arch}.deb"
    elif command -v rpm >/dev/null 2>&1 && { command -v dnf >/dev/null 2>&1 || command -v yum >/dev/null 2>&1 || command -v zypper >/dev/null 2>&1; }; then
      native=rpm asset="Flashboard-${version}-1.${rpm_arch}.rpm"
    fi
    if [ -n "$native" ] && [ "$(id -u)" != 0 ] && ! command -v sudo >/dev/null 2>&1; then
      echo "note: installing the .$native needs root and sudo is missing; using the portable tarball"
      native=""
    fi
  fi
  if [ -n "$native" ]; then
    echo "downloading Flashboard $version for $platform (.$native)"
    if fetch_verified "$asset"; then
      case "$native" in
        deb) as_root apt-get install -y "$work/$asset" ;;
        rpm)
          if command -v dnf >/dev/null 2>&1; then as_root dnf install -y "$work/$asset"
          elif command -v yum >/dev/null 2>&1; then as_root yum install -y "$work/$asset"
          else as_root zypper --non-interactive install --allow-unsigned-rpm "$work/$asset"
          fi ;;
      esac
      echo "installed Flashboard $version from the .$native (open it from your app menu, or run flashboard)"
      if [ -e "$HOME/.local/bin/jev-dashboard" ] || [ -e "$HOME/.local/bin/flashboard" ]; then
        echo "note: a portable Flashboard is in ~/.local/bin and may come first on PATH; remove it with:"
        echo "  rm -f ~/.local/bin/jev-dashboard ~/.local/bin/flashboard ~/.local/share/applications/dev.jev.flashboard.desktop"
      fi
      return 0
    fi
    echo "note: release $tag has no $asset; using the portable tarball"
  fi
  asset="jev-dashboard-$tag-$platform.tar.gz"
  echo "downloading Flashboard $version for $platform"
  fetch_verified "$asset" || fail "could not download $base/$asset"
  tar -xzf "$work/$asset" -C "$work"
  if [ -n "$dest" ]; then
    "$work/jev-dashboard-$tag-$platform/install.sh" "$dest"
  else
    "$work/jev-dashboard-$tag-$platform/install.sh"
  fi
}

install_macos() {
  if [ "$arch" = "arm64" ]; then
    mac_arch="aarch64"
  else
    mac_arch="x64"
  fi
  if [ -n "$dest" ]; then
    app_dest="$dest"
  elif [ -w "/Applications" ]; then
    app_dest="/Applications"
  else
    app_dest="$HOME/Applications"
  fi
  app="$app_dest/Flashboard.app"
  if pgrep -f "$app/Contents/MacOS/" >/dev/null 2>&1; then
    fail "Flashboard is running from $app; quit it and run this again"
  fi

  echo "downloading Flashboard $version for macos-$mac_arch"
  asset="Flashboard_${version}_${mac_arch}.app.tar.gz"
  if fetch_verified "$asset"; then
    mkdir "$work/app"
    tar -xzf "$work/$asset" -C "$work/app"
    src="$work/app/Flashboard.app"
  else
    # Releases before 0.5.2 have only the .dmg. Those carry a license agreement that hdiutil asks
    # about on stdin, which under `curl | sh` is this script, so answer it explicitly.
    asset="Flashboard_${version}_${mac_arch}.dmg"
    fetch_verified "$asset" || fail "could not download $base/$asset"
    mount_dir="$work/mnt"
    mkdir -p "$mount_dir"
    yes | hdiutil attach "$work/$asset" -mountpoint "$mount_dir" -nobrowse -readonly >/dev/null \
      || fail "could not open $asset"
    src="$mount_dir/Flashboard.app"
  fi
  [ -d "$src" ] || fail "$asset has no Flashboard.app"

  # Copy beside the old app, then swap, so a failed copy leaves the old one in place.
  mkdir -p "$app_dest"
  rm -rf "$app.new"
  ditto "$src" "$app.new"
  rm -rf "$app"
  mv "$app.new" "$app"
  # macOS only asks "Apple could not verify…" for apps marked as downloaded from the internet,
  # which browsers do and curl doesn't. Clear the mark on this one app in case anything set it.
  xattr -dr com.apple.quarantine "$app" 2>/dev/null || true
  echo "installed Flashboard $version in $app (open it from Applications, Launchpad or Spotlight)"
}

main() {
  mode=install
  portable=no
  case "${1-}" in
    --uninstall) mode=uninstall; shift ;;
    --portable) portable=yes; shift ;;
  esac
  [ "$#" -le 1 ] || fail 'usage: install-flashboard.sh [--portable | --uninstall] [dest]'
  dest="${1-}"
  [ -n "$dest" ] && portable=yes

  os="$(uname -s)"
  arch="$(uname -m)"

  if [ "$mode" = uninstall ]; then
    uninstall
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
  trap cleanup EXIT

  case "$os-$arch" in
    Linux-x86_64 | Linux-aarch64 | Linux-arm64) install_linux ;;
    Darwin-arm64 | Darwin-x86_64) install_macos ;;
    *) fail "no prebuilt Flashboard installer for $os-$arch" ;;
  esac
}

cleanup() {
  if [ -n "$mount_dir" ] && [ -d "$mount_dir" ]; then
    hdiutil detach "$mount_dir" -quiet 2>/dev/null || true
  fi
  rm -rf "$work"
}

main "$@"
