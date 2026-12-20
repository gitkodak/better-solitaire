// No console window behind the game on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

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
mod pyramid;
mod rage;
mod records;
mod render;
mod resume;
mod scoring;
mod trash;
mod settings;
mod solver;
mod spider;
mod store;

use eframe::egui;

fn main() -> eframe::Result {
    // Packaging: write the icon out in each platform's format.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, path] = args.as_slice() {
        let path = std::path::Path::new(path);
        let written = match flag.as_str() {
            "--write-iconset" => Some(icon::write_iconset(path)),
            "--write-ico" => Some(icon::write_ico(path)),
            "--write-hicolor" => Some(icon::write_hicolor(path)),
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
    let options = eframe::NativeOptions {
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
    };
    eframe::run_native(
        "Better Solitaire",
        options,
        Box::new(|cc| Ok(Box::new(app::SolitaireApp::new(cc)))),
    )
}
