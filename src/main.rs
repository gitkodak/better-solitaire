// No console window behind the game on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> eframe::Result {
    #[cfg(target_os = "ios")]
    return better_solitaire::ios_main();
    #[cfg(not(target_os = "ios"))]
    better_solitaire::desktop_main()
}
