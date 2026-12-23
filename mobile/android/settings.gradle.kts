// The Android app around the game. The game itself is Rust: the native
// library is built by scripts/android-build.sh (cargo-ndk) into
// app/src/main/jniLibs before Gradle packages it.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "BetterSolitaire"
include(":app")
