//! What differs between the desktop and phones and tablets.

use std::path::PathBuf;

/// iOS or Android.
pub const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// Whether this platform can pick a picture file (the desktop file
/// dialog; phones and tablets need their photo pickers, not done yet).
pub const PICKS_PICTURES: bool = !MOBILE;

/// Whether celebrations can fly outside the window (a see-through window
/// over the whole screen). Phones and tablets have one screen-sized window.
pub const SEPARATE_WINDOWS: bool = !MOBILE;

/// Asks for a picture; None if cancelled or if there is no picker here.
pub fn pick_picture(title: &str) -> Option<PathBuf> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        rfd::FileDialog::new().set_title(title).add_filter("Pictures", &crate::picture::EXTENSIONS).pick_file()
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = title;
        None
    }
}
