//! Help and About: the native macOS menu bar, the help text (HELP.md,
//! compiled in), and the About details.

use eframe::egui::{self, RichText, text::LayoutJob, TextFormat, FontId};

pub const HELP_MD: &str = include_str!("../HELP.md");

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD: &str = env!("BUILD_GIT_HASH");
pub const BUILD_DATE: &str = env!("BUILD_DATE");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuCommand {
    Help,
    About,
}

#[cfg(target_os = "macos")]
pub use native::NativeMenu;

#[cfg(target_os = "macos")]
mod native {
    use super::MenuCommand;
    use eframe::egui;
    use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use std::sync::mpsc;

    /// The macOS menu bar. Keep it alive for as long as the app runs.
    pub struct NativeMenu {
        _menu: Menu,
        rx: mpsc::Receiver<MenuCommand>,
    }

    impl NativeMenu {
        pub fn install(ctx: &egui::Context) -> Option<NativeMenu> {
            let about = MenuItem::new("About Better Solitaire", true, None);
            let help = MenuItem::new("Better Solitaire Help", true, None);
            let sep = PredefinedMenuItem::separator;
            let app = Submenu::with_items(
                "Better Solitaire",
                true,
                &[
                    &about,
                    &sep(),
                    &PredefinedMenuItem::services(None),
                    &sep(),
                    &PredefinedMenuItem::hide(None),
                    &PredefinedMenuItem::hide_others(None),
                    &PredefinedMenuItem::show_all(None),
                    &sep(),
                    &PredefinedMenuItem::quit(None),
                ],
            )
            .ok()?;
            let window = Submenu::with_items(
                "Window",
                true,
                &[&PredefinedMenuItem::minimize(None), &PredefinedMenuItem::fullscreen(None)],
            )
            .ok()?;
            let help_menu = Submenu::with_items("Help", true, &[&help]).ok()?;
            let menu = Menu::with_items(&[&app, &window, &help_menu]).ok()?;
            menu.init_for_nsapp();
            window.set_as_windows_menu_for_nsapp();
            help_menu.set_as_help_menu_for_nsapp();

            // Menu clicks arrive outside egui's event loop, so wake it up.
            let (tx, rx) = mpsc::channel();
            let (about_id, help_id) = (about.id().clone(), help.id().clone());
            let ctx = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                let cmd = if e.id == about_id {
                    MenuCommand::About
                } else if e.id == help_id {
                    MenuCommand::Help
                } else {
                    return;
                };
                let _ = tx.send(cmd);
                ctx.request_repaint();
            })));
            Some(NativeMenu { _menu: menu, rx })
        }

        pub fn poll(&self) -> Option<MenuCommand> {
            self.rx.try_recv().ok()
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Block {
    Title(String),
    Heading(String),
    Paragraph(String),
    Bullet(String),
}

/// The small subset of Markdown HELP.md uses: `#`/`##` headings, paragraphs,
/// `- ` bullets (wrapped lines continue them), and `**bold**`.
fn parse(md: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut open: Option<Block> = None;
    let flush = |open: &mut Option<Block>, blocks: &mut Vec<Block>| {
        if let Some(b) = open.take() {
            blocks.push(b);
        }
    };
    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush(&mut open, &mut blocks);
        } else if let Some(h) = line.strip_prefix("## ") {
            flush(&mut open, &mut blocks);
            blocks.push(Block::Heading(h.trim().into()));
        } else if let Some(h) = line.strip_prefix("# ") {
            flush(&mut open, &mut blocks);
            blocks.push(Block::Title(h.trim().into()));
        } else if let Some(b) = line.strip_prefix("- ") {
            flush(&mut open, &mut blocks);
            open = Some(Block::Bullet(b.trim().into()));
        } else {
            match &mut open {
                Some(Block::Paragraph(t)) | Some(Block::Bullet(t)) => {
                    t.push(' ');
                    t.push_str(trimmed);
                }
                _ => open = Some(Block::Paragraph(trimmed.into())),
            }
        }
    }
    flush(&mut open, &mut blocks);
    blocks
}

fn rich(ui: &egui::Ui, text: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::proportional(14.0);
    for (i, part) in text.split("**").enumerate() {
        let color = if i % 2 == 1 { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
        job.append(part, 0.0, TextFormat { font_id: font.clone(), color, ..Default::default() });
    }
    job
}

pub fn help_ui(ui: &mut egui::Ui) {
    for block in parse(HELP_MD) {
        match block {
            Block::Title(_) => {} // The window title says it.
            Block::Heading(h) => {
                ui.add_space(10.0);
                ui.label(RichText::new(h).size(17.0).strong());
                ui.add_space(2.0);
            }
            Block::Paragraph(t) => {
                let job = rich(ui, &t);
                ui.add(egui::Label::new(job).wrap());
                ui.add_space(4.0);
            }
            Block::Bullet(t) => {
                ui.horizontal_top(|ui| {
                    ui.label("  -");
                    let job = rich(ui, &t);
                    ui.add(egui::Label::new(job).wrap());
                });
            }
        }
    }
}

pub fn about_ui(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.heading("Better Solitaire");
        ui.label(format!("Version {VERSION}"));
        ui.weak(format!("Build {BUILD}"));
        ui.weak(format!("Built {BUILD_DATE}"));
        ui.weak(format!("{} {}", std::env::consts::OS, std::env::consts::ARCH));
        ui.add_space(8.0);
        ui.label("Klondike with a solver that knows which deals can be won.");
        ui.weak("Made with Rust, egui and resvg. The cards are drawn by the game itself.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_parses_into_sections_with_content() {
        let blocks = parse(HELP_MD);
        assert!(matches!(blocks.first(), Some(Block::Title(_))));
        let headings = blocks.iter().filter(|b| matches!(b, Block::Heading(_))).count();
        assert!(headings >= 8, "only {headings} sections");
        // Every heading is followed by some content.
        for pair in blocks.windows(2) {
            if let Block::Heading(h) = &pair[0] {
                assert!(!matches!(pair[1], Block::Heading(_)), "section '{h}' is empty");
            }
        }
    }

    #[test]
    fn help_bold_markers_are_balanced_per_block() {
        for block in parse(HELP_MD) {
            if let Block::Paragraph(t) | Block::Bullet(t) = block {
                assert_eq!(t.matches("**").count() % 2, 0, "unbalanced ** in: {t}");
            }
        }
    }

    #[test]
    fn wrapped_bullet_lines_join() {
        let b = parse("- one\n  two\n- three\n\npara\nmore");
        assert_eq!(
            b,
            vec![
                Block::Bullet("one two".into()),
                Block::Bullet("three".into()),
                Block::Paragraph("para more".into())
            ]
        );
    }
}
