#!/bin/sh
# Installs Better Solitaire for the current user (no root needed):
#   ~/.local/bin/better-solitaire, its menu entry, and its icons.
# PREFIX=/usr/local sudo ./install.sh installs for everyone instead.
# ./install.sh --uninstall removes it again (your settings and records,
# in ~/.config/better-solitaire, are left alone).
set -eu
cd "$(dirname "$0")"
PREFIX="${PREFIX:-$HOME/.local}"
BIN="$PREFIX/bin/better-solitaire"
APPS="$PREFIX/share/applications"
ICONS="$PREFIX/share/icons"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$BIN" "$APPS/better-solitaire.desktop"
    find "$ICONS/hicolor" -name better-solitaire.png -delete 2>/dev/null || true
    echo "Removed Better Solitaire from $PREFIX"
    exit 0
fi

install -Dm755 better_solitaire "$BIN"
# The menu entry names the program by its full path, so it works even
# when $PREFIX/bin is not on PATH.
mkdir -p "$APPS"
sed "s|^Exec=.*|Exec=\"$BIN\"|" better-solitaire.desktop > "$APPS/better-solitaire.desktop"
chmod 644 "$APPS/better-solitaire.desktop"
(cd icons && find hicolor -name '*.png' | while read -r f; do install -Dm644 "$f" "$ICONS/$f"; done)
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$APPS" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$ICONS/hicolor" || true
echo "Installed Better Solitaire to $BIN"
echo "It's in your applications menu under Games."
