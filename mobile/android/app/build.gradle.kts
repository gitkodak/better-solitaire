plugins {
    id("com.android.application")
}

android {
    namespace = "dev.bettersolitaire"
    compileSdk = 36

    defaultConfig {
        applicationId = "dev.bettersolitaire.app"
        // Android 8.0: what wgpu's Vulkan backend and NativeActivity need.
        minSdk = 26
        targetSdk = 36
        versionCode = 5
        versionName = "0.4.0"
    }

    // Release builds are signed with the project's own key when it is
    // given (CI has it as secrets; see DEVELOPING.md), so each version
    // installs over the last. Without it they fall back to the debug key,
    // which differs from machine to machine.
    val releaseKey = System.getenv("ANDROID_KEYSTORE")?.takeIf { it.isNotEmpty() }
    signingConfigs {
        if (releaseKey != null) {
            create("release") {
                storeFile = file(releaseKey)
                storeType = "pkcs12"
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = "better-solitaire"
                keyPassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName(if (releaseKey != null) "release" else "debug")
        }
    }

    packaging {
        jniLibs {
            // Keep the Rust library's symbols for crash reports.
            keepDebugSymbols += "**/libbetter_solitaire_android.so"
        }
    }
}
