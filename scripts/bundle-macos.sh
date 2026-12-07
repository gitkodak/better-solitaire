#!/usr/bin/env bash
# Builds "Better Solitaire.app" in target/release/bundle/.
# Usage: scripts/bundle-macos.sh [--universal]
#   --universal  build for both Apple Silicon and Intel (needs both rustup targets)
set -euo pipefail
cd "$(dirname "$0")/.."

NAME="Better Solitaire"
BIN="better_solitaire"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
OUT="target/release/bundle/$NAME.app"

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

cat > "$OUT/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$NAME</string>
    <key>CFBundleDisplayName</key><string>$NAME</string>
    <key>CFBundleIdentifier</key><string>dev.bettersolitaire.BetterSolitaire</string>
    <key>CFBundleExecutable</key><string>$BIN</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.card-games</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signature so Apple Silicon will launch it locally.
codesign --force --deep --sign - "$OUT" >/dev/null
echo "Built: $OUT"
