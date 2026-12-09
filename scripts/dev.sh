#!/bin/bash
# Builds and starts a developer copy of the game: the Developer menu (rage
# quit styles, celebration and trash can previews) is in the menu bar.
#
# On macOS it is a separate app, "Better Solitaire Dev" (that name is in the
# menu bar, and the window title says "(dev)"), so it is easy to tell apart
# from the copy being played.
#
# In dev mode the game keeps its own settings and records in a "... Dev"
# folder beside the real one (it sets that up itself; the first run copies
# your real settings to start from), so dev rage quits never count against
# your real records.
set -euo pipefail
cd "$(dirname "$0")/.."

case "$(uname)" in
  Darwin) dev="$HOME/Library/Application Support/Better Solitaire Dev" ;;
  *) dev="${XDG_CONFIG_HOME:-$HOME/.config}/better-solitaire Dev" ;;
esac

if [ "$(uname)" = Darwin ]; then
  BUNDLE_NAME="Better Solitaire Dev" BUNDLE_ID="dev.bettersolitaire.BetterSolitaireDev" scripts/bundle-macos.sh
  # Started from inside the bundle, so macOS knows its name.
  exe="target/release/bundle/Better Solitaire Dev.app/Contents/MacOS/better_solitaire"
else
  cargo build --release
  exe="target/release/better_solitaire"
fi
nohup "$exe" --dev > /dev/null 2>&1 &
echo "Started the dev copy (pid $!), settings in: $dev"
