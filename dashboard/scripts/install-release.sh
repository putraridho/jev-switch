#!/bin/sh
# Install Flashboard from a release download (no Rust, no pnpm, no source tree).
#
#   tar -xzf jev-dashboard-vX.Y.Z-linux-x86_64.tar.gz
#   ./jev-dashboard-vX.Y.Z-linux-x86_64/install.sh [dest]
#
# `dest` defaults to ~/.local/bin. It writes the binary, a desktop entry and hicolor icons
# under your own directories only (no sudo, no network).
set -u

fail() {
    printf '%s\n' "Flashboard: $*" >&2
    exit 1
}

mode=install
if [ "${1-}" = "--uninstall" ]; then
    mode=uninstall
    shift
fi
[ "$#" -le 1 ] || fail 'usage: install.sh [--uninstall] [dest]'
if [ "$#" -eq 1 ]; then
    dest=$1
else
    [ -n "${HOME-}" ] || fail 'HOME is not set; specify a destination'
    dest=$HOME/.local/bin
fi
[ -n "$dest" ] || fail 'destination must not be empty'

if [ -n "${XDG_CONFIG_HOME-}" ]; then
    config=$XDG_CONFIG_HOME
else
    [ -n "${HOME-}" ] || fail 'HOME is not set and XDG_CONFIG_HOME is unset'
    config=$HOME/.config
fi
if [ -n "${XDG_DATA_HOME-}" ]; then
    data=$XDG_DATA_HOME
else
    [ -n "${HOME-}" ] || fail 'HOME is not set and XDG_DATA_HOME is unset'
    data=$HOME/.local/share
fi

if [ "$mode" = uninstall ]; then
    status=0
    rm -f -- "$data/applications/dev.jev.flashboard.desktop" || status=1
    for size in 16x16 32x32 48x48 64x64 128x128 256x256; do
        rm -f -- "$data/icons/hicolor/$size/apps/dev.jev.flashboard.png" || status=1
    done
    rm -f -- "$dest/jev-dashboard" 2>/dev/null || :  # the name before 1.0.0
    rm -f -- "$dest/flashboard" || { printf '%s\n' 'Flashboard: could not remove the installed binary' >&2; status=1; }
    rm -f -- "$config/autostart/dev.jev.flashboard.desktop" || { printf '%s\n' 'Flashboard: could not remove the autostart entry' >&2; status=1; }
    exit "$status"
fi

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || fail 'cannot locate the script directory'
source=$script_dir/flashboard
[ -f "$source" ] || fail "release binary not found next to install.sh: $source"

created_dest=0
if [ ! -d "$dest" ]; then
    mkdir -p -- "$dest" || fail "cannot create destination: $dest"
    created_dest=1
fi
stage=$(mktemp -d "$dest/.flashboard-install.XXXXXXXX") || {
    [ "$created_dest" -eq 0 ] || rmdir "$dest" 2>/dev/null || :
    fail "cannot create temporary directory in $dest"
}
cleanup() {
    if [ -e "$stage/old" ] || [ -L "$stage/old" ]; then
        if [ ! -e "$dest/flashboard" ] && [ ! -L "$dest/flashboard" ]; then
            mv "$stage/old" "$dest/flashboard" || printf '%s\n' "Flashboard: old binary remains at $stage/old" >&2
        fi
    fi
    rm -f "$stage/new"
    rmdir "$stage" 2>/dev/null || :
    [ "$created_dest" -eq 0 ] || rmdir "$dest" 2>/dev/null || :
}
trap cleanup 0
trap 'exit 1' HUP INT TERM
cp "$source" "$stage/new" || fail 'cannot copy the release binary'
[ ! -d "$dest/flashboard" ] || fail 'destination binary is a directory'
if [ -e "$dest/flashboard" ] || [ -L "$dest/flashboard" ]; then
    mv "$dest/flashboard" "$stage/old" || fail 'cannot move the old binary aside'
    if ! mv "$stage/new" "$dest/flashboard"; then
        mv "$stage/old" "$dest/flashboard" || fail "cannot restore old binary; it remains at $stage/old"
        fail 'cannot install the new binary; the old binary was restored'
    fi
    rm -f "$stage/old" || fail "installed new binary but cannot remove old binary at $stage/old"
else
    mv "$stage/new" "$dest/flashboard" || fail 'cannot install the new binary'
fi

case $dest in
    /*) abs_dest=$dest ;;
    *) abs_dest=$(CDPATH= cd -- "$dest" && pwd) || fail 'cannot resolve the destination' ;;
esac
mkdir -p -- "$data/applications" || fail 'cannot create the applications directory'
# Same quoting rule as dashboard/scripts/install.sh: escape what the Desktop Entry spec
# says, double %, and refuse a newline in the path.
case $abs_dest in
    *'
'*) fail 'the destination must not contain a newline' ;;
esac
# Flashboard before 1.0.0 was installed as jev-dashboard; two copies would make the old one win on PATH.
rm -f -- "$dest/jev-dashboard" 2>/dev/null || :
exec_quoted=$(printf '%s' "$abs_dest/flashboard" | sed -e 's/\\/\\\\\\\\/g' -e 's/["`$]/\\&/g' -e 's/%/%%/g')
entry=$data/applications/dev.jev.flashboard.desktop
while IFS= read -r line || [ -n "$line" ]; do
    case $line in
        Exec=*) printf 'Exec="%s"\n' "$exec_quoted" ;;
        *) printf '%s\n' "$line" ;;
    esac
done < "$script_dir/dev.jev.flashboard.desktop" > "$entry" || fail 'cannot write the desktop entry'
for pair in 16x16:16x16.png 32x32:32x32.png 48x48:48x48.png 64x64:64x64.png 128x128:128x128.png 256x256:256x256.png; do
    size=${pair%%:*}
    file=${pair#*:}
    mkdir -p -- "$data/icons/hicolor/$size/apps" || fail 'cannot create the icon directory'
    cp -- "$script_dir/icons/$file" "$data/icons/hicolor/$size/apps/dev.jev.flashboard.png" \
        || fail 'cannot install an icon'
done

echo "installed Flashboard in $dest and its launcher entry in $data/applications"
case ":$PATH:" in
    *":$dest:"*) ;;
    *) echo "note: $dest is not on your PATH; the launcher entry runs it by absolute path" ;;
esac
