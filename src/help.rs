//! Help and About: the native macOS menu bar, the help text (HELP.md,
//! compiled in), and the About details.

use eframe::egui::{self, RichText, text::LayoutJob, TextFormat, FontId};

use crate::difficulty::Difficulty;
use crate::celebrate::Style as CelebrateStyle;
use crate::deal::Style as DealStyle;
use crate::rage::Style as RageStyle;
use crate::sound::Sound;

pub const HELP_MD: &str = include_str!("../HELP.md");

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Developer mode: exposes tools players should not see (previews of
/// celebrations and the like). On when started with `--dev` or with
/// `BETTER_SOLITAIRE_DEV` set to anything but `0` or empty.
pub fn dev_mode() -> bool {
    dev_mode_from(std::env::args().skip(1), std::env::var("BETTER_SOLITAIRE_DEV").ok().as_deref())
}

fn dev_mode_from(mut args: impl Iterator<Item = String>, env: Option<&str>) -> bool {
    args.any(|a| a == "--dev") || env.is_some_and(|v| !v.is_empty() && v != "0")
}
pub const BUILD: &str = env!("BUILD_GIT_HASH");
pub const BUILD_DATE: &str = env!("BUILD_DATE");

/// Things the menu bar can ask the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuCommand {
    Help,
    About,
    Settings,
    Appearance,
    NewGame,
    Undo,
    Hint,
    RageQuit,
    DrawOne,
    DrawThree,
    PreviewCelebration,
    BiggerCards,
    SmallerCards,
    LevelEasy,
    LevelMedium,
    LevelHard,
    LevelClassic,
    AmIStuck,
    PreviewTrash,
    Records,
    /// Developer: rage quit in this style.
    RageAs(RageStyle),
    /// Developer: deal a new game in this style.
    DealAs(DealStyle),
    /// Developer: preview this win celebration.
    CelebrateAs(CelebrateStyle),
    /// Developer: play this sound effect.
    PlaySound(Sound),
    GameKlondike,
    GamePyramid,
    GameFreeCell,
    GameSpider,
    SpiderOne,
    SpiderTwo,
    SpiderFour,
}

impl MenuCommand {
    /// Every command without a payload (`RageAs` is named per style).
    const ALL: [MenuCommand; 27] = [
        MenuCommand::Help,
        MenuCommand::About,
        MenuCommand::Settings,
        MenuCommand::Appearance,
        MenuCommand::NewGame,
        MenuCommand::Undo,
        MenuCommand::Hint,
        MenuCommand::RageQuit,
        MenuCommand::DrawOne,
        MenuCommand::DrawThree,
        MenuCommand::PreviewCelebration,
        MenuCommand::BiggerCards,
        MenuCommand::SmallerCards,
        MenuCommand::LevelEasy,
        MenuCommand::LevelMedium,
        MenuCommand::LevelHard,
        MenuCommand::LevelClassic,
        MenuCommand::AmIStuck,
        MenuCommand::PreviewTrash,
        MenuCommand::Records,
        MenuCommand::GameKlondike,
        MenuCommand::GamePyramid,
        MenuCommand::GameFreeCell,
        MenuCommand::GameSpider,
        MenuCommand::SpiderOne,
        MenuCommand::SpiderTwo,
        MenuCommand::SpiderFour,
    ];

    /// The difficulty a level command selects.
    pub fn level(self) -> Option<Difficulty> {
        match self {
            MenuCommand::LevelEasy => Some(Difficulty::Easy),
            MenuCommand::LevelMedium => Some(Difficulty::Medium),
            MenuCommand::LevelHard => Some(Difficulty::Hard),
            MenuCommand::LevelClassic => Some(Difficulty::Classic),
            _ => None,
        }
    }

    /// Stable menu item id.
    #[cfg(any(target_os = "macos", test))]
    fn id(self) -> String {
        if let MenuCommand::RageAs(style) = self {
            return format!("rage_as_{}", style.id());
        }
        if let MenuCommand::DealAs(style) = self {
            return format!("deal_as_{}", style.id());
        }
        if let MenuCommand::CelebrateAs(style) = self {
            return format!("celebrate_as_{}", style.id());
        }
        if let MenuCommand::PlaySound(sound) = self {
            return format!("play_sound_{}", sound.id());
        }
        self.plain_id().to_owned()
    }

    fn plain_id(self) -> &'static str {
        match self {
            MenuCommand::RageAs(_) => "rage_as",
            MenuCommand::DealAs(_) => "deal_as",
            MenuCommand::CelebrateAs(_) => "celebrate_as",
            MenuCommand::PlaySound(_) => "play_sound",
            MenuCommand::Help => "help",
            MenuCommand::About => "about",
            MenuCommand::Settings => "settings",
            MenuCommand::Appearance => "appearance",
            MenuCommand::NewGame => "new_game",
            MenuCommand::Undo => "undo",
            MenuCommand::Hint => "hint",
            MenuCommand::RageQuit => "rage_quit",
            MenuCommand::DrawOne => "draw_one",
            MenuCommand::DrawThree => "draw_three",
            MenuCommand::PreviewCelebration => "preview_celebration",
            MenuCommand::BiggerCards => "bigger_cards",
            MenuCommand::SmallerCards => "smaller_cards",
            MenuCommand::LevelEasy => "level_easy",
            MenuCommand::LevelMedium => "level_medium",
            MenuCommand::LevelHard => "level_hard",
            MenuCommand::LevelClassic => "level_classic",
            MenuCommand::AmIStuck => "am_i_stuck",
            MenuCommand::PreviewTrash => "preview_trash",
            MenuCommand::Records => "records",
            MenuCommand::GameKlondike => "game_klondike",
            MenuCommand::GamePyramid => "game_pyramid",
            MenuCommand::GameFreeCell => "game_freecell",
            MenuCommand::GameSpider => "game_spider",
            MenuCommand::SpiderOne => "spider_one",
            MenuCommand::SpiderTwo => "spider_two",
            MenuCommand::SpiderFour => "spider_four",
        }
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn from_id(id: &str) -> Option<MenuCommand> {
        if let Some(style) = id.strip_prefix("rage_as_") {
            return RageStyle::from_id(style).map(MenuCommand::RageAs);
        }
        if let Some(style) = id.strip_prefix("deal_as_") {
            return DealStyle::from_id(style).map(MenuCommand::DealAs);
        }
        if let Some(style) = id.strip_prefix("celebrate_as_") {
            return CelebrateStyle::from_id(style).map(MenuCommand::CelebrateAs);
        }
        if let Some(sound) = id.strip_prefix("play_sound_") {
            return Sound::from_id(sound).map(MenuCommand::PlaySound);
        }
        MenuCommand::ALL.into_iter().find(|c| c.plain_id() == id)
    }
}

#[cfg(target_os = "macos")]
pub use native::NativeMenu;

#[cfg(target_os = "macos")]
mod native {
    use super::{CelebrateStyle, DealStyle, MenuCommand, RageStyle, Sound};
    use crate::difficulty::Difficulty;
    use crate::game::DrawMode;
    use crate::kind::GameKind;
    use crate::spider::Suits;
    use eframe::egui;
    use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use std::sync::mpsc;

    fn item(cmd: MenuCommand, text: &str, accel: Option<&str>) -> MenuItem {
        MenuItem::with_id(cmd.id(), text, true, accel.and_then(|a| a.parse().ok()))
    }

    fn check(cmd: MenuCommand, text: &str, checked: bool) -> CheckMenuItem {
        CheckMenuItem::with_id(cmd.id(), text, true, checked, None)
    }

    /// The macOS menu bar. Keep it alive for as long as the app runs.
    pub struct NativeMenu {
        _menu: Menu,
        rx: mpsc::Receiver<MenuCommand>,
        undo: MenuItem,
        stuck: MenuItem,
        draw_one: CheckMenuItem,
        draw_three: CheckMenuItem,
        levels: Vec<(Difficulty, CheckMenuItem)>,
        games: Vec<(GameKind, CheckMenuItem)>,
        suits: Vec<(Suits, CheckMenuItem)>,
        /// Last state pushed to AppKit, so it is only touched on change.
        shown: Option<(bool, bool, GameKind, DrawMode, Suits, Difficulty)>,
    }

    impl NativeMenu {
        /// `dev` adds the Developer menu.
        pub fn install(ctx: &egui::Context, dev: bool) -> Option<NativeMenu> {
            use MenuCommand as C;
            let sep = PredefinedMenuItem::separator;
            let app = Submenu::with_items(
                "Better Solitaire",
                true,
                &[
                    &item(C::About, "About Better Solitaire", None),
                    &sep(),
                    &item(C::Settings, "Settings...", Some("CmdOrCtrl+Comma")),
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
            let undo = item(C::Undo, "Undo", Some("CmdOrCtrl+Z"));
            let stuck = item(C::AmIStuck, "Am I Stuck?", None);
            let games = vec![
                (GameKind::Klondike, check(C::GameKlondike, "Klondike", true)),
                (GameKind::Pyramid, check(C::GamePyramid, "Pyramid", false)),
                (GameKind::FreeCell, check(C::GameFreeCell, "FreeCell", false)),
                (GameKind::Spider, check(C::GameSpider, "Spider", false)),
            ];
            let suits = vec![
                (Suits::One, check(C::SpiderOne, "Spider: 1 Suit", true)),
                (Suits::Two, check(C::SpiderTwo, "Spider: 2 Suits", false)),
                (Suits::Four, check(C::SpiderFour, "Spider: 4 Suits", false)),
            ];
            let draw_one = check(C::DrawOne, "Draw 1", true);
            let draw_three = check(C::DrawThree, "Draw 3", false);
            let levels: Vec<(Difficulty, CheckMenuItem)> = [C::LevelEasy, C::LevelMedium, C::LevelHard, C::LevelClassic]
                .into_iter()
                .map(|c| {
                    let d = c.level().expect("level command");
                    let text = if d == Difficulty::Classic { "Classic (random deal)" } else { d.name() };
                    (d, check(c, text, false))
                })
                .collect();
            let game = Submenu::with_items(
                "Game",
                true,
                &[
                    &item(C::NewGame, "New Game", Some("CmdOrCtrl+N")),
                    &undo,
                    &sep(),
                    &item(C::Hint, "Hint  (H)", None),
                    &item(C::RageQuit, "Rage Quit", None),
                    &stuck,
                    &sep(),
                    &item(C::Records, "Records...", None),
                    &sep(),
                    &games[0].1,
                    &games[1].1,
                    &games[2].1,
                    &games[3].1,
                    &sep(),
                    &draw_one,
                    &draw_three,
                    &suits[0].1,
                    &suits[1].1,
                    &suits[2].1,
                    &sep(),
                    &levels[0].1,
                    &levels[1].1,
                    &levels[2].1,
                    &levels[3].1,
                ],
            )
            .ok()?;
            let view = Submenu::with_items(
                "View",
                true,
                &[
                    &item(C::Appearance, "Appearance...", None),
                    &sep(),
                    &item(C::BiggerCards, "Larger Cards", Some("CmdOrCtrl+Equal")),
                    &item(C::SmallerCards, "Smaller Cards", Some("CmdOrCtrl+Minus")),
                ],
            )
            .ok()?;
            let window = Submenu::with_items(
                "Window",
                true,
                &[&PredefinedMenuItem::minimize(None), &PredefinedMenuItem::fullscreen(None)],
            )
            .ok()?;
            let help_menu = Submenu::with_items("Help", true, &[&item(C::Help, "Better Solitaire Help", None)]).ok()?;
            let menu = Menu::with_items(&[&app, &game, &view, &window, &help_menu]).ok()?;
            if dev {
                let developer = Submenu::with_items(
                    "Developer",
                    true,
                    &[
                        &item(C::PreviewCelebration, "Preview Win Celebration", None),
                        &item(C::PreviewTrash, "Preview Trash Can", None),
                        &PredefinedMenuItem::separator(),
                    ],
                )
                .ok()?;
                for style in RageStyle::ALL {
                    developer.append(&item(C::RageAs(style), &format!("Rage Quit: {}", style.name()), None)).ok()?;
                }
                developer.append(&PredefinedMenuItem::separator()).ok()?;
                for style in DealStyle::ALL {
                    developer.append(&item(C::DealAs(style), &format!("Deal: {}", style.name()), None)).ok()?;
                }
                developer.append(&PredefinedMenuItem::separator()).ok()?;
                for style in CelebrateStyle::ALL {
                    developer.append(&item(C::CelebrateAs(style), &format!("Celebrate: {}", style.name()), None)).ok()?;
                }
                developer.append(&PredefinedMenuItem::separator()).ok()?;
                let sounds = Submenu::new("Play Sound", true);
                for group in crate::sound::Group::ALL {
                    let sub = Submenu::new(group.name(), true);
                    for &s in Sound::ALL.iter().filter(|s| s.group() == group) {
                        sub.append(&item(C::PlaySound(s), s.id(), None)).ok()?;
                    }
                    sounds.append(&sub).ok()?;
                }
                developer.append(&sounds).ok()?;
                // Just before Window and Help, where macOS expects them.
                menu.insert(&developer, 3).ok()?;
            }
            menu.init_for_nsapp();
            window.set_as_windows_menu_for_nsapp();
            help_menu.set_as_help_menu_for_nsapp();

            // Menu clicks arrive outside egui's event loop, so wake it up.
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                if let Some(cmd) = MenuCommand::from_id(e.id.as_ref()) {
                    let _ = tx.send(cmd);
                    ctx.request_repaint();
                }
            })));
            Some(NativeMenu { _menu: menu, rx, undo, stuck, draw_one, draw_three, levels, games, suits, shown: None })
        }

        pub fn poll(&self) -> Option<MenuCommand> {
            self.rx.try_recv().ok()
        }

        /// Keeps enabled and checked states in step with the game.
        pub fn sync(&mut self, can_undo: bool, can_ask_stuck: bool, game: GameKind, draw: DrawMode, spider: Suits, level: Difficulty) {
            let state = (can_undo, can_ask_stuck, game, draw, spider, level);
            if self.shown == Some(state) {
                return;
            }
            self.shown = Some(state);
            for (k, item) in &self.games {
                item.set_checked(*k == game);
            }
            // Draw 1 / Draw 3 are Klondike's.
            self.draw_one.set_enabled(game == GameKind::Klondike);
            self.draw_three.set_enabled(game == GameKind::Klondike);
            for (s, item) in &self.suits {
                item.set_checked(*s == spider);
                item.set_enabled(game == GameKind::Spider);
            }
            self.stuck.set_enabled(can_ask_stuck);
            for (d, item) in &self.levels {
                item.set_checked(*d == level);
            }
            self.undo.set_enabled(can_undo);
            self.draw_one.set_checked(draw == DrawMode::One);
            self.draw_three.set_checked(draw == DrawMode::Three);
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
    fn every_menu_command_round_trips_through_its_id() {
        let every = MenuCommand::ALL
            .into_iter()
            .chain(RageStyle::ALL.into_iter().map(MenuCommand::RageAs))
            .chain(DealStyle::ALL.into_iter().map(MenuCommand::DealAs))
            .chain(CelebrateStyle::ALL.into_iter().map(MenuCommand::CelebrateAs))
            .chain(Sound::ALL.iter().copied().map(MenuCommand::PlaySound));
        let mut ids = Vec::new();
        for c in every {
            assert_eq!(MenuCommand::from_id(&c.id()), Some(c));
            ids.push(c.id());
        }
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "menu ids must be unique");
    }

    #[test]
    fn dev_mode_needs_the_switch_or_the_variable() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>().into_iter();
        assert!(!dev_mode_from(args(&[]), None));
        assert!(!dev_mode_from(args(&["--devious"]), None));
        assert!(!dev_mode_from(args(&[]), Some("")));
        assert!(!dev_mode_from(args(&[]), Some("0")));
        assert!(dev_mode_from(args(&["--dev"]), None));
        assert!(dev_mode_from(args(&[]), Some("1")));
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
