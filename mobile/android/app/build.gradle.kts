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
        versionCode = 3
        versionName = "0.3.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Until there is a real upload key, release builds are signed
            // with the debug key so they install for testing.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    packaging {
        jniLibs {
            // Keep the Rust library's symbols for crash reports.
            keepDebugSymbols += "**/libbetter_solitaire_android.so"
        }
    }
}
