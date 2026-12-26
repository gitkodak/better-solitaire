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

/// How much more of each face-up card shows down a column: phones have
/// height to spare, and the Jumbo deck's corner index needs it.
pub const FAN_STRETCH: f32 = if MOBILE { 1.26 } else { 1.0 };

/// The gap between columns, relative to the desktop's: phones narrow it
/// so the cards can be wider (seven columns across a portrait phone).
pub const GAP_SCALE: f32 = if MOBILE { 0.4 } else { 1.0 };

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
