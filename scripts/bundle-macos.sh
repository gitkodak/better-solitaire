#!/usr/bin/env bash
# Builds "Better Solitaire.app" in target/release/bundle/.
# Usage: scripts/bundle-macos.sh [--universal]
#   --universal  build for both Apple Silicon and Intel (needs both rustup targets)
set -euo pipefail
cd "$(dirname "$0")/.."

# BUNDLE_NAME and BUNDLE_ID make a differently named copy (scripts/dev.sh
# uses them for "Better Solitaire Dev"); the name is what the menu bar shows.
NAME="${BUNDLE_NAME:-Better Solitaire}"
ID="${BUNDLE_ID:-dev.bettersolitaire.BetterSolitaire}"
BIN="better_solitaire"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
OUT="target/release/bundle/$NAME.app"

# The name becomes a folder that is deleted and rebuilt, and both values go
# into the Info.plist XML: allow only plain names.
if [[ ! "$NAME" =~ ^[A-Za-z0-9][A-Za-z0-9\ ._-]*$ || "$NAME" == *..* ]]; then
    echo "BUNDLE_NAME must be letters, digits, spaces, '.', '_' or '-' (got: $NAME)" >&2
    exit 1
fi
if [[ ! "$ID" =~ ^[A-Za-z0-9][A-Za-z0-9.-]*$ ]]; then
    echo "BUNDLE_ID must be letters, digits, '.' or '-' (got: $ID)" >&2
    exit 1
fi

if [[ "${1:-}" == "--universal" ]]; then
    rustup target add aarch64-apple-darwin x86_64-apple-darwin
    cargo build --release --target aarch64-apple-darwin
    cargo build --release --target x86_64-apple-darwin
    EXE="target/release/$BIN-universal"
    lipo -create -output "$EXE" \
        "target/aarch64-apple-darwin/release/$BIN" \
        "target/x86_64-apple-darwin/release/$BIN"
else
    cargo build --release
    EXE="target/release/$BIN"
fi

rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"
cp "$EXE" "$OUT/Contents/MacOS/$BIN"

# The icon is drawn in code (src/icon.rs); the app writes its own iconset.
ICONSET="$(mktemp -d)/AppIcon.iconset"
"$EXE" --write-iconset "$ICONSET"
iconutil -c icns "$ICONSET" -o "$OUT/Contents/Resources/AppIcon.icns"
rm -rf "$(dirname "$ICONSET")"

cat > "$OUT/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$NAME</string>
    <key>CFBundleDisplayName</key><string>$NAME</string>
    <key>CFBundleIdentifier</key><string>$ID</string>
    <key>CFBundleExecutable</key><string>$BIN</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.card-games</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signature so Apple Silicon will launch it locally. (The bundle has
# one executable and nothing nested, so no --deep, which Apple deprecates.)
codesign --force --sign - "$OUT" >/dev/null
echo "Built: $OUT"
