mod app;
mod art;
mod cards;
mod game;
mod render;
mod scoring;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Better Solitaire")
            .with_inner_size([1100.0, 820.0])
            .with_min_inner_size([560.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Better Solitaire",
        options,
        Box::new(|cc| Ok(Box::new(app::SolitaireApp::new(cc)))),
    )
}
