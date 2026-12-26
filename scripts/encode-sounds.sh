#!/usr/bin/env bash
# Turns the sound effects dropped into assets/sounds (.wav or .flac, named
# as in assets/sounds/README.md) into the .ogg files the game builds in:
# mono, silence trimmed from both ends, Ogg Vorbis at quality 4. The
# originals are left where they are (git ignores them).
#
# Needs ffmpeg (macOS: brew install ffmpeg; Windows: winget install
# Gyan.FFmpeg). Pass file names to convert just those; otherwise every
# original is converted.
set -euo pipefail
cd "$(dirname "$0")/../assets/sounds"

command -v ffmpeg >/dev/null || { echo "ffmpeg is needed (see the top of $0)" >&2; exit 1; }

# Trims leading and trailing silence below -60 dB, keeping a little of it
# so soft attacks and tails are not clipped.
trim="silenceremove=start_periods=1:start_threshold=-60dB:start_silence=0.01,areverse,silenceremove=start_periods=1:start_threshold=-60dB:start_silence=0.02,areverse"

if [ $# -eq 0 ]; then
    shopt -s nullglob
    set -- *.wav *.flac
fi
for src in "$@"; do
    out="${src%.*}.ogg"
    ffmpeg -loglevel error -y -i "$src" -af "$trim" -ac 1 -c:a libvorbis -q:a 4 "$out"
    printf '%-28s %7d -> %6d bytes\n' "$src" "$(wc -c <"$src")" "$(wc -c <"$out")"
done
