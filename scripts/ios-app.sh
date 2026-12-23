#!/usr/bin/env bash
# Builds "Better Solitaire.app" for iOS in target/ios/<simulator|device>/.
# Usage: scripts/ios-app.sh [--device] [--run]
#   (default)  for the iOS Simulator, ad-hoc signed
#   --device   for an iPhone or iPad; needs IOS_SIGN_IDENTITY (a signing
#              identity, as `security find-identity -p codesigning` lists)
#              and IOS_PROFILE (a .mobileprovision for this bundle id)
#   --run      simulator: boot a simulator, install and launch the app
#
# No Xcode project: winit runs a plain Rust binary as an iOS app. Needs
# Xcode (for the SDK, actool and simctl); running in the Simulator also
# needs an iOS simulator runtime (Xcode > Settings > Components, or
# `xcodebuild -downloadPlatform iOS`).
set -euo pipefail
cd "$(dirname "$0")/.."

KIND=simulator
RUN=0
for arg in "$@"; do
    case "$arg" in
        --device) KIND=device ;;
        --run) RUN=1 ;;
        *) echo "unknown option: $arg" >&2; exit 2 ;;
    esac
done
if [[ "$KIND" == simulator ]]; then
    TARGET=aarch64-apple-ios-sim PLATFORM=iphonesimulator
else
    TARGET=aarch64-apple-ios PLATFORM=iphoneos
    : "${IOS_SIGN_IDENTITY:?set IOS_SIGN_IDENTITY to your signing identity}"
    : "${IOS_PROFILE:?set IOS_PROFILE to a .mobileprovision for dev.bettersolitaire.BetterSolitaire}"
fi
MIN_IOS=16.0
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
APP="target/ios/$KIND/Better Solitaire.app"

rustup target add "$TARGET" >/dev/null
IPHONEOS_DEPLOYMENT_TARGET=$MIN_IOS cargo build --release --target "$TARGET"

rm -rf "$APP"
mkdir -p "$APP"
cp "target/$TARGET/release/better_solitaire" "$APP/"
sed "s/VERSION/$VERSION/g" mobile/ios/Info.plist > "$APP/Info.plist"

# The icon, drawn by the game itself (a desktop build runs here), compiled
# into the app's asset catalog.
cargo build --release
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
target/release/better_solitaire --write-ios-icon "$WORK/Assets.xcassets/AppIcon.appiconset"
xcrun actool "$WORK/Assets.xcassets" --compile "$APP" --platform "$PLATFORM" \
    --minimum-deployment-target "$MIN_IOS" --app-icon AppIcon \
    --target-device iphone --target-device ipad \
    --output-partial-info-plist "$WORK/icon.plist" >/dev/null
/usr/libexec/PlistBuddy -c "Merge $WORK/icon.plist" "$APP/Info.plist" >/dev/null

if [[ "$KIND" == simulator ]]; then
    codesign --force --sign - --timestamp=none "$APP"
else
    cp "$IOS_PROFILE" "$APP/embedded.mobileprovision"
    security cms -D -i "$IOS_PROFILE" > "$WORK/profile.plist"
    /usr/libexec/PlistBuddy -x -c "Print :Entitlements" "$WORK/profile.plist" > "$WORK/entitlements.plist"
    codesign --force --sign "$IOS_SIGN_IDENTITY" --entitlements "$WORK/entitlements.plist" --timestamp=none "$APP"
fi
echo "Built: $APP"

if [[ "$RUN" == 1 ]]; then
    [[ "$KIND" == simulator ]] || { echo "--run is for the simulator; install on a device with Xcode's Devices window or \`xcrun devicectl\`." >&2; exit 1; }
    DEVICE="$(xcrun simctl list devices available | sed -n 's/^ *iPhone[^(]*(\([0-9A-F-]\{36\}\)).*/\1/p' | head -1)"
    if [[ -z "$DEVICE" ]]; then
        echo "No iOS simulator installed: Xcode > Settings > Components, or \`xcodebuild -downloadPlatform iOS\`." >&2
        exit 1
    fi
    xcrun simctl boot "$DEVICE" 2>/dev/null || true
    open -a Simulator
    xcrun simctl install "$DEVICE" "$APP"
    xcrun simctl launch "$DEVICE" dev.bettersolitaire.BetterSolitaire
fi
