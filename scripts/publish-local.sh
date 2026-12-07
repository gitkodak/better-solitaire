#!/usr/bin/env bash
# Builds the app and installs it to ~/Applications/Better Solitaire.app for
# playing, separate from the development build in target/.
#
# The new bundle is staged next to the old one and swapped in with renames,
# so a copy that is already running keeps working (it holds the old files)
# and simply picks up the new build the next time it is opened.
set -euo pipefail
cd "$(dirname "$0")/.."

scripts/bundle-macos.sh >/dev/null
SRC="target/release/bundle/Better Solitaire.app"
DEST_DIR="$HOME/Applications"
DEST="$DEST_DIR/Better Solitaire.app"

mkdir -p "$DEST_DIR"
rm -rf "$DEST.new" "$DEST.old"
cp -R "$SRC" "$DEST.new"
[[ -e "$DEST" ]] && mv "$DEST" "$DEST.old"
mv "$DEST.new" "$DEST"
rm -rf "$DEST.old"
echo "Installed: $DEST ($(git rev-parse --short HEAD)$(git diff --quiet || echo '+uncommitted'))"
