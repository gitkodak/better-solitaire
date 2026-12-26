//! What only Android needs, reached through JNI.
//!
//! The game draws edge to edge (Android 15 and later insist), so the
//! status bar's space, the camera cutout and the gesture bar are all over
//! the window. egui keeps its layout clear of a "safe area" when told where
//! it is; egui-winit only works it out on iOS, so here we ask Android.

use std::sync::OnceLock;

use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::{JavaVM, jni_sig, jni_str};

use crate::AndroidApp;

static APP: OnceLock<AndroidApp> = OnceLock::new();

/// Keeps the app handle for the JNI calls below.
pub fn init(app: &AndroidApp) {
    let _ = APP.set(app.clone());
}

/// WindowInsets.Type: systemBars() (the status, navigation and caption
/// bars, 1 | 2 | 4), mandatorySystemGestures() (32: the strips along the
/// top and bottom edges where a swipe or even a tap goes to the system,
/// pulling down the notification shade; deeper than the bars) and
/// displayCutout() (128: the camera).
const KEEP_CLEAR_OF: i32 = 1 | 2 | 4 | 32 | 128;

/// Pixels the system covers along each edge: left, top, right, bottom.
/// None if the window isn't laid out yet or a call fails.
pub fn system_insets() -> Option<[i32; 4]> {
    let app = APP.get()?;
    let sdk = app.config().sdk_version();
    // SAFETY: the pointer is the process's JavaVM, valid while `app` is.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let result = vm.attach_current_thread(|env| -> jni::errors::Result<Option<[i32; 4]>> {
        let raw = app.activity_as_ptr() as jni::sys::jobject;
        // SAFETY: a global reference android-activity keeps alive (and
        // owns: it is borrowed here, not wrapped to be deleted).
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        // Android 11 and later: the window manager's view of the window,
        // which any thread may ask for. Before that, the window's root
        // view (null until it is attached).
        let insets = if sdk >= 30 {
            let wm = env
                .call_method(&*activity, jni_str!("getWindowManager"), jni_sig!("()Landroid/view/WindowManager;"), &[])?
                .l()?;
            let metrics = env
                .call_method(&wm, jni_str!("getCurrentWindowMetrics"), jni_sig!("()Landroid/view/WindowMetrics;"), &[])?
                .l()?;
            env.call_method(&metrics, jni_str!("getWindowInsets"), jni_sig!("()Landroid/view/WindowInsets;"), &[])?.l()?
        } else {
            let window = env.call_method(&*activity, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
            let decor = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
            env.call_method(&decor, jni_str!("getRootWindowInsets"), jni_sig!("()Landroid/view/WindowInsets;"), &[])?.l()?
        };
        if insets.is_null() {
            return Ok(None);
        }
        if sdk >= 30 {
            let sides = env
                .call_method(
                    &insets,
                    jni_str!("getInsets"),
                    jni_sig!("(I)Landroid/graphics/Insets;"),
                    &[JValue::Int(KEEP_CLEAR_OF)],
                )?
                .l()?;
            let mut side = |name| env.get_field(&sides, name, jni_sig!("I")).and_then(|v| v.i());
            Ok(Some([side(jni_str!("left"))?, side(jni_str!("top"))?, side(jni_str!("right"))?, side(jni_str!("bottom"))?]))
        } else {
            // Android 8 to 10: the older calls, which count the bars.
            let mut side = |name| env.call_method(&insets, name, jni_sig!("()I"), &[]).and_then(|v| v.i());
            Ok(Some([
                side(jni_str!("getSystemWindowInsetLeft"))?,
                side(jni_str!("getSystemWindowInsetTop"))?,
                side(jni_str!("getSystemWindowInsetRight"))?,
                side(jni_str!("getSystemWindowInsetBottom"))?,
            ]))
        }
    });
    result.unwrap_or_else(|e| {
        eprintln!("could not read the window insets: {e}");
        None
    })
}
