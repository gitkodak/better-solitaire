#!/usr/bin/env bash
# Builds the Android app: the Rust library for each ABI (cargo-ndk), the
# launcher icons, then the APK (Gradle).
# Usage: scripts/android-build.sh [--release] [--install]
#   --release  a release APK, signed with the project key when ANDROID_KEYSTORE
#              and ANDROID_KEYSTORE_PASSWORD are set (else the debug key)
#   --install  install it on the connected device or emulator (adb)
#
# Needs: the Android SDK and NDK (ANDROID_HOME, and ANDROID_NDK_HOME or an
# NDK under $ANDROID_HOME/ndk), JDK 17 or newer, Gradle (or a wrapper in
# mobile/android), and `cargo install --locked cargo-ndk`.
set -euo pipefail
cd "$(dirname "$0")/.."

VARIANT=debug
INSTALL=0
for arg in "$@"; do
    case "$arg" in
        --release) VARIANT=release ;;
        --install) INSTALL=1 ;;
        *) echo "unknown option: $arg" >&2; exit 2 ;;
    esac
done

: "${ANDROID_HOME:=${ANDROID_SDK_ROOT:-}}"
if [[ -z "$ANDROID_HOME" || ! -d "$ANDROID_HOME" ]]; then
    echo "Set ANDROID_HOME to the Android SDK (Android Studio puts it in ~/Library/Android/sdk)." >&2
    exit 1
fi
export ANDROID_HOME
if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
    ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1 || true)"
fi
if [[ -z "$ANDROID_NDK_HOME" || ! -d "$ANDROID_NDK_HOME" ]]; then
    echo "No Android NDK found: install one with Android Studio's SDK Manager or set ANDROID_NDK_HOME." >&2
    exit 1
fi
export ANDROID_NDK_HOME
command -v cargo-ndk >/dev/null || { echo "Needs cargo-ndk: cargo install --locked cargo-ndk" >&2; exit 1; }

APP=mobile/android/app/src/main
# Phones (arm64) and the emulator on Intel machines (x86_64). Android 8.0+.
rustup target add aarch64-linux-android x86_64-linux-android >/dev/null
cargo ndk --platform 26 -t arm64-v8a -t x86_64 -o "$APP/jniLibs" build --release -p better_solitaire_android

# The launcher icons, drawn by the game itself (a desktop build runs here).
cargo build --release
target/release/better_solitaire --write-android-res "$APP/res"

if [[ -x mobile/android/gradlew ]]; then
    GRADLE=(mobile/android/gradlew -p mobile/android)
else
    command -v gradle >/dev/null || { echo "Needs Gradle (brew install gradle), or open mobile/android in Android Studio once to add a wrapper." >&2; exit 1; }
    GRADLE=(gradle -p mobile/android)
fi
TASK="assemble$(tr '[:lower:]' '[:upper:]' <<< "${VARIANT:0:1}")${VARIANT:1}"
"${GRADLE[@]}" "$TASK"

APK="mobile/android/app/build/outputs/apk/$VARIANT/app-$VARIANT.apk"
echo "Built: $APK"
if [[ "$INSTALL" == 1 ]]; then
    adb install -r "$APK"
    adb shell am start -n dev.bettersolitaire.app/android.app.NativeActivity
fi
