//! Android's entry point. NativeActivity (see the manifest in
//! mobile/android/app) loads this library and calls `android_main` on its
//! own thread.

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: better_solitaire::AndroidApp) {
    better_solitaire::android_main(app);
}
