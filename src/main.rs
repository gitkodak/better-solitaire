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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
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
