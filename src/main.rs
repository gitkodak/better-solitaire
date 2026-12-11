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
    // Used by scripts/bundle-macos.sh to make AppIcon.icns.
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--write-iconset") {
        let Some(dir) = args.next() else {
            eprintln!("usage: better_solitaire --write-iconset <dir>");
            std::process::exit(2);
        };
        if let Err(e) = icon::write_iconset(std::path::Path::new(&dir)) {
            eprintln!("couldn't write the icon: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default();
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
