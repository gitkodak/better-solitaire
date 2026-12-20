#!/usr/bin/env bash
# Packages a Linux build as dist/better-solitaire-<version>-linux-<arch>.tar.gz:
# the program, its menu entry, its icons and install.sh.
# Usage: scripts/package-linux.sh [path/to/better_solitaire]
#   (default: target/release/better_solitaire, built if missing)
set -euo pipefail
cd "$(dirname "$0")/.."

EXE="${1:-target/release/better_solitaire}"
[[ -x "$EXE" ]] || cargo build --release
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCH="$(uname -m)"
NAME="better-solitaire-$VERSION-linux-$ARCH"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
DIR="$STAGE/$NAME"
mkdir -p "$DIR"
cp "$EXE" "$DIR/better_solitaire"
cp packaging/linux/better-solitaire.desktop packaging/linux/install.sh "$DIR/"
"$EXE" --write-hicolor "$DIR/icons"
cp README.md HELP.md "$DIR/"

mkdir -p dist
tar -C "$STAGE" -czf "dist/$NAME.tar.gz" "$NAME"
echo "Packaged: dist/$NAME.tar.gz"
