//! Better Solitaire. The desktop program (src/main.rs) and the iOS and
//! Android wrappers (mobile/) all start the game from here.

#[cfg(target_os = "android")]
mod android;
mod anim;
mod app;
mod art;
mod backgrounds;
mod cards;
mod celebrate;
mod deal;
mod deal_bank;
mod difficulty;
mod freecell;
mod game;
mod help;
mod icon;
mod job;
mod kind;
mod picture;
mod platform;
mod pyramid;
mod rage;
mod records;
mod render;
mod resume;
mod scoring;
mod trash;
mod settings;
mod solver;
mod sound;
mod spider;
mod store;

use eframe::egui;

#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// The game in a window (or on the whole screen, on a phone or tablet).
pub fn run(#[allow(unused_mut)] mut options: eframe::NativeOptions) -> eframe::Result {
    #[cfg(windows)]
    see_through_on_windows(&mut options);
    #[cfg(target_os = "linux")]
    if use_xwayland() {
        use winit::platform::x11::EventLoopBuilderExtX11;
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_x11();
        }));
    }
    eframe::run_native("Better Solitaire", options, Box::new(|cc| Ok(Box::new(app::SolitaireApp::new(cc)))))
}

/// The celebration overlay is a see-through window. DX12's default swap
/// chain (made from the window handle) can't be see-through, so the overlay
/// came out as a solid rectangle; one made from a DirectComposition visual
/// can. Vulkan surfaces on Windows are opaque too, so stick to DX12.
#[cfg(windows)]
fn see_through_on_windows(options: &mut eframe::NativeOptions) {
    use eframe::{egui_wgpu::WgpuSetup, wgpu};
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = wgpu::Backends::DX12;
        setup.instance_descriptor.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
    }
}

/// Wayland won't tell a window where it is on screen, or let one be put at
/// a chosen spot, so the celebration overlay can't line up with the game and
/// cards couldn't leave the window. Under a Wayland desktop, run through its
/// X11 layer (XWayland) when there is one, where both work.
/// `BETTER_SOLITAIRE_WAYLAND=1` keeps native Wayland (sharper with fractional
/// scaling; cards then stay inside the window).
#[cfg(target_os = "linux")]
fn use_xwayland() -> bool {
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    set("WAYLAND_DISPLAY") && set("DISPLAY") && !set("BETTER_SOLITAIRE_WAYLAND")
}

/// The desktop program: a window of its own, plus the packaging switches
/// that write the icon out in each platform's format.
pub fn desktop_main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, path] = args.as_slice() {
        let path = std::path::Path::new(path);
        let written = match flag.as_str() {
            "--write-iconset" => Some(icon::write_iconset(path)),
            "--write-ico" => Some(icon::write_ico(path)),
            "--write-hicolor" => Some(icon::write_hicolor(path)),
            "--write-android-res" => Some(icon::write_android_res(path)),
            "--write-ios-icon" => Some(icon::write_ios_icon(path)),
            _ => None,
        };
        if let Some(result) = written {
            if let Err(e) = result {
                eprintln!("couldn't write the icon: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
    }
    // The app id ties the window to its desktop file and icon on Linux.
    let mut viewport = egui::ViewportBuilder::default().with_app_id(icon::LINUX_NAME);
    // The Dock icon while running (and the window icon off macOS), so a
    // plain `cargo run` looks the same as the app bundle.
    if let Some(icon) = icon::window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    run(eframe::NativeOptions {
        viewport: viewport
            // A dev copy says so, to tell it apart from the one being played.
            .with_title(if help::dev_mode() { "Better Solitaire (dev)" } else { "Better Solitaire" })
            .with_inner_size([1100.0, 820.0])
            .with_min_inner_size([560.0, 420.0])
            // The renderer only supports see-through windows if the root
            // window asks for it at creation. The celebration overlay needs
            // that; the app switches the main window back to opaque on its
            // first frame (otherwise macOS hides the title bar).
            .with_transparent(true),
        ..Default::default()
    })
}

/// iOS: the whole screen, nothing else to set up (settings go in the app's
/// own Library folder, found from HOME like on a Mac).
#[cfg(target_os = "ios")]
pub fn ios_main() -> eframe::Result {
    run(eframe::NativeOptions::default())
}

/// Android: called by the NativeActivity wrapper in mobile/android. The app
/// keeps its settings in its private data folder.
#[cfg(target_os = "android")]
pub fn android_main(app: AndroidApp) {
    if let Some(dir) = app.internal_data_path() {
        settings::set_platform_dir(dir);
    }
    android::init(&app);
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    if let Err(e) = run(options) {
        eprintln!("Better Solitaire stopped: {e}");
    }
    // Android may start the activity again in this same process, but winit
    // makes one event loop per process, so a second start would hang on a
    // black screen. Ending the process means each start gets a new one.
    std::process::exit(0);
}
