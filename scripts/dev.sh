#!/bin/bash
# Builds and starts a developer copy of the game: the Developer menu (rage
# quit styles, celebration and trash can previews) is in the menu bar.
#
# It keeps its own settings and records in "Better Solitaire Dev", so dev
# rage quits never count against your real records. The first run copies
# your real settings (look, game, level) to start from.
set -euo pipefail
cd "$(dirname "$0")/.."

case "$(uname)" in
  Darwin) real="$HOME/Library/Application Support/Better Solitaire" ;;
  *) real="${XDG_CONFIG_HOME:-$HOME/.config}/better-solitaire" ;;
esac
dev="$real Dev"

mkdir -p "$dev"
if [ ! -f "$dev/settings.txt" ] && [ -f "$real/settings.txt" ]; then
  cp "$real/settings.txt" "$dev/settings.txt"
fi

cargo build --release
BETTER_SOLITAIRE_CONFIG_DIR="$dev" nohup target/release/better_solitaire --dev > /dev/null 2>&1 &
echo "Started the dev copy (pid $!), settings in: $dev"
