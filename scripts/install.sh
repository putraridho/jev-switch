#!/usr/bin/env bash
# Build jev-router (optimised, incremental `local` profile) and install jev-code, jev-ask, jev-chat, jev-gateway,
# jev-claude and the delegate tool that jev-code's orchestration needs.
#
#   scripts/install.sh [dest]        dest defaults to ~/.local/bin
#   scripts/install.sh --uninstall [dest]
#
# `--uninstall` removes the programs and the jev-orchestrate mod that this script installs,
# and leaves your settings, API key, sessions and audit log alone. It needs no build.
#
# The delegate tool is installed as `jev-delegate-mcp` next to `jev-code`, which is where
# `/orchestrate` looks for it (orchestrate::beside); JEV_DELEGATE_BIN overrides the path.
#
# `kael`, the product's new name, is a link to `jev-code`, so `/update` replacing `jev-code`
# updates both.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=install
case "${1-}" in
  --uninstall) mode=uninstall; shift ;;
esac
[ "$#" -le 1 ] || { echo "usage: scripts/install.sh [--uninstall] [dest]" >&2; exit 1; }
dest="${1:-$HOME/.local/bin}"
mods="${XDG_DATA_HOME:-$HOME/.local/share}/jev-router/mods"
programs="jev-code jev-ask jev-delegate-mcp jev-chat jev-gateway jev-claude"

if [ "$mode" = uninstall ]; then
  pkill -x jev-gateway 2>/dev/null || true
  status=0
  for p in $programs; do
    rm -f -- "$dest/$p" || status=1
  done
  if [ -L "$dest/kael" ]; then rm -f -- "$dest/kael" || status=1; fi
  rm -rf -- "$mods/jev-orchestrate" || status=1
  echo "uninstalled kael, jev-code, jev-ask, jev-delegate-mcp, jev-chat, jev-gateway and jev-claude from $dest"
  echo "removed the jev-orchestrate mod from $mods"
  echo "kept your settings, API key, sessions and audit log (~/.jev-router.env and ~/.local/state/jev-router)"
  exit "$status"
fi
# The `local` profile is release with incremental builds: a reinstall after a small change
# takes seconds instead of a full optimised rebuild.
cargo build --profile local --bin code --bin ask --bin chat --bin gateway --bin delegate_mcp
install -Dm755 target/local/code "$dest/jev-code"
install -Dm755 target/local/ask "$dest/jev-ask"
install -Dm755 target/local/delegate_mcp "$dest/jev-delegate-mcp"
install -Dm755 target/local/chat "$dest/jev-chat"
install -Dm755 target/local/gateway "$dest/jev-gateway"
install -Dm755 scripts/jev-claude "$dest/jev-claude"
# Never replace a real file someone else installed as `kael`; a link of ours is refreshed.
if [ ! -e "$dest/kael" ] || [ -L "$dest/kael" ]; then
  ln -sfn jev-code "$dest/kael"
else
  echo "note: $dest/kael already exists and is not a link to jev-code; left it alone" >&2
fi
# The orchestrate-mode mod, loaded by jev-claude with --plugin-dir.
mkdir -p "$mods"
rm -rf "$mods/jev-orchestrate.new"
cp -r mods/jev-orchestrate "$mods/jev-orchestrate.new"
rm -rf "$mods/jev-orchestrate"
mv "$mods/jev-orchestrate.new" "$mods/jev-orchestrate"
# Restart a running gateway so it picks up the new binary.
pkill -x jev-gateway 2>/dev/null || true
echo "installed jev-code (also as kael), jev-ask, jev-delegate-mcp, jev-chat, jev-gateway and jev-claude in $dest, and the jev-orchestrate mod in $mods"
case ":$PATH:" in
  *":$dest:"*) ;;
  *) echo "note: $dest is not on your PATH; add it to run jev-code from anywhere" ;;
esac
echo "next: cp .jev-router.env.example ~/.jev-router.env && chmod 600 ~/.jev-router.env, optionally add JEV_API_KEY, then run: jev-code doctor"
