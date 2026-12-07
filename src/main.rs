mod anim;
mod app;
mod art;
mod cards;
mod celebrate;
mod game;
mod render;
mod scoring;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Better Solitaire")
            .with_inner_size([1100.0, 820.0])
            .with_min_inner_size([560.0, 420.0])
            // The renderer only supports see-through windows if the root
            // window asks for it. The game window stays opaque (its panels
            // cover it), but the win-celebration overlay needs it.
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native(
        "Better Solitaire",
        options,
        Box::new(|cc| Ok(Box::new(app::SolitaireApp::new(cc)))),
    )
}
