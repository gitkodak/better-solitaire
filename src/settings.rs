//! Remembered settings: a small `key = value` text file in the platform's
//! settings folder. Unknown keys and bad values are ignored (falling back to
//! defaults), so an old or hand-edited file can never stop the game starting.

use std::io;
use std::path::{Path, PathBuf};

use crate::art::{Back, Deck};
use crate::backgrounds::Background;
use crate::deal::Style as DealStyle;
use crate::difficulty::Difficulty;
use crate::game::DrawMode;
use crate::kind::GameKind;
use crate::rage::Style as RageStyle;
use crate::sound::Sound;
use crate::spider::Suits;
use crate::store;

const FILE: &str = "settings.txt";

/// How a custom picture covers the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureMode {
    /// Fill the table exactly, even if the picture gets distorted.
    Stretch,
    /// Fill the table keeping the picture's shape, cropping what spills over.
    Fill,
    /// Repeat the picture at its own size.
    Tile,
}

impl PictureMode {
    pub const ALL: [PictureMode; 3] = [PictureMode::Stretch, PictureMode::Fill, PictureMode::Tile];

    pub fn name(self) -> &'static str {
        match self {
            PictureMode::Stretch => "Stretch",
            PictureMode::Fill => "Fill",
            PictureMode::Tile => "Tile",
        }
    }
}

/// How the player's picture fits a card back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackFit {
    /// Stretched or shrunk to fill the back exactly.
    Stretch,
    /// Fills the back keeping the picture's shape, cropping what spills over.
    Fill,
}

impl BackFit {
    pub const ALL: [BackFit; 2] = [BackFit::Stretch, BackFit::Fill];

    pub fn name(self) -> &'static str {
        match self {
            BackFit::Stretch => "Stretch",
            BackFit::Fill => "Fill",
        }
    }
}

/// What is on the back of the cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardBack {
    Design(Back),
    /// The player's own picture (see `Settings::back_picture`).
    Picture,
}

/// What covers the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    Builtin(Background),
    /// The player's own picture (see `Settings::picture`).
    Picture,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub game: GameKind,
    pub draw_mode: DrawMode,
    pub spider_suits: Suits,
    pub difficulty: Difficulty,
    pub card_w: f32,
    pub anim_ms: f32,
    pub celebrate_outside: bool,
    /// Optional mid-game trash can (off by default).
    pub midgame_trash: bool,
    /// Sound effects on, and how loud (0 to 1).
    pub sound: bool,
    pub volume: f32,
    /// Single sounds turned off in Advanced options.
    pub sounds_off: Vec<Sound>,
    /// Rage quit shuffle bag (rest of this round) and the last style used.
    pub rage_bag: Vec<RageStyle>,
    pub rage_last: Option<RageStyle>,
    /// How new games are dealt: one style, or None to pick a different one
    /// each time (from a shuffle bag, like rage quits).
    pub deal: Option<DealStyle>,
    pub deal_bag: Vec<DealStyle>,
    pub deal_last: Option<DealStyle>,
    pub deck: Deck,
    pub back: CardBack,
    /// The player's card back picture, copied into the settings folder (in
    /// the file, just its name there, like `picture`).
    pub back_picture: Option<PathBuf>,
    pub back_fit: BackFit,
    pub table: Table,
    /// The player's picture, copied into the settings folder. In the file it
    /// is just the name within that folder (see `picture_from_file`), so the
    /// folder can move.
    pub picture: Option<PathBuf>,
    pub picture_mode: PictureMode,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            game: GameKind::Klondike,
            draw_mode: DrawMode::One,
            spider_suits: Suits::One,
            difficulty: Difficulty::Medium,
            card_w: 100.0,
            anim_ms: 180.0,
            celebrate_outside: true,
            midgame_trash: false,
            sound: true,
            volume: 0.7,
            sounds_off: Vec::new(),
            rage_bag: Vec::new(),
            rage_last: None,
            deal: None,
            deal_bag: Vec::new(),
            deal_last: None,
            // A phone's cards are small: the biggest corner indexes.
            deck: if crate::platform::MOBILE { Deck::Jumbo } else { Deck::Classic },
            back: CardBack::Design(Back::BlueLattice),
            back_picture: None,
            back_fit: BackFit::Stretch,
            table: Table::Builtin(Background::GreenFelt),
            picture: None,
            picture_mode: PictureMode::Fill,
        }
    }
}

// Stable names for the file. Never derive these from Debug: renaming an enum
// variant must not silently reset everyone's choice.
const DECKS: [(Deck, &str); 5] = [
    (Deck::Classic, "classic"),
    (Deck::LargePrint, "large-print"),
    (Deck::HighContrast, "high-contrast"),
    (Deck::Minimal, "minimal"),
    (Deck::Jumbo, "jumbo"),
];
const BACKS: [(Back, &str); 6] = [
    (Back::BlueLattice, "blue-lattice"),
    (Back::RedLattice, "red-lattice"),
    (Back::GreenDots, "green-dots"),
    (Back::CharcoalWaves, "charcoal-waves"),
    (Back::PurpleStripes, "purple-stripes"),
    (Back::GoldChecks, "gold-checks"),
];
const BACKGROUNDS: [(Background, &str); 6] = [
    (Background::GreenFelt, "green-felt"),
    (Background::BlueFelt, "blue-felt"),
    (Background::RedFelt, "red-felt"),
    (Background::Wood, "wood"),
    (Background::Slate, "slate"),
    (Background::Casino, "casino"),
];
const DIFFICULTIES: [(Difficulty, &str); 4] = [
    (Difficulty::Easy, "easy"),
    (Difficulty::Medium, "medium"),
    (Difficulty::Hard, "hard"),
    (Difficulty::Classic, "classic"),
];
const FITS: [(BackFit, &str); 2] = [(BackFit::Stretch, "stretch"), (BackFit::Fill, "fill")];
const MODES: [(PictureMode, &str); 3] =
    [(PictureMode::Stretch, "stretch"), (PictureMode::Fill, "fill"), (PictureMode::Tile, "tile")];

fn name_of<T: PartialEq + Copy>(table: &[(T, &'static str)], v: T) -> &'static str {
    table.iter().find(|(t, _)| *t == v).map(|(_, n)| *n).expect("every variant is named")
}

fn parse_name<T: Copy>(table: &[(T, &'static str)], s: &str) -> Option<T> {
    table.iter().find(|(_, n)| *n == s).map(|(t, _)| *t)
}

impl Settings {
    pub fn to_text(&self) -> String {
        let back = match self.back {
            CardBack::Design(b) => name_of(&BACKS, b),
            CardBack::Picture => "picture",
        };
        let table = match self.table {
            Table::Builtin(bg) => name_of(&BACKGROUNDS, bg),
            Table::Picture => "picture",
        };
        let mut out = format!(
            "# Better Solitaire settings\n\
             game = {}\n\
             draw = {}\n\
             difficulty = {}\n\
             card_width = {}\n\
             animation_ms = {}\n\
             celebrate_outside = {}\n\
             midgame_trash_can = {}\n\
             sound_effects = {}\n\
             volume = {}\n\
             deck = {}\n\
             back = {back}\n\
             back_fit = {}\n\
             table = {table}\n\
             picture_mode = {}\n",
            self.game.id(),
            if self.draw_mode == DrawMode::Three { 3 } else { 1 },
            name_of(&DIFFICULTIES, self.difficulty),
            self.card_w,
            self.anim_ms,
            self.celebrate_outside,
            self.midgame_trash,
            self.sound,
            self.volume,
            name_of(&DECKS, self.deck),
            name_of(&FITS, self.back_fit),
            name_of(&MODES, self.picture_mode),
        );
        let bag: Vec<&str> = self.rage_bag.iter().map(|s| s.id()).collect();
        out.push_str(&format!("rage_bag = {}\n", bag.join(",")));
        if let Some(last) = self.rage_last {
            out.push_str(&format!("rage_last = {}\n", last.id()));
        }
        out.push_str(&format!("spider_suits = {}\n", self.spider_suits.id()));
        let off: Vec<&str> = self.sounds_off.iter().map(|s| s.id()).collect();
        out.push_str(&format!("sounds_off = {}\n", off.join(",")));
        out.push_str(&format!("deal = {}\n", self.deal.map_or("surprise", |d| d.id())));
        let bag: Vec<&str> = self.deal_bag.iter().map(|s| s.id()).collect();
        out.push_str(&format!("deal_bag = {}\n", bag.join(",")));
        if let Some(last) = self.deal_last {
            out.push_str(&format!("deal_last = {}\n", last.id()));
        }
        if let Some(p) = &self.picture {
            out.push_str(&format!("picture = {}\n", p.display()));
        }
        if let Some(p) = &self.back_picture {
            out.push_str(&format!("back_picture = {}\n", p.display()));
        }
        out
    }

    pub fn from_text(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            match key {
                "game" => s.game = GameKind::from_id(value).unwrap_or(s.game),
                "spider_suits" => s.spider_suits = Suits::from_id(value).unwrap_or(s.spider_suits),
                "draw" => match value {
                    "1" => s.draw_mode = DrawMode::One,
                    "3" => s.draw_mode = DrawMode::Three,
                    _ => {}
                },
                "card_width" => {
                    if let Ok(v) = value.parse::<f32>()
                        && v.is_finite() {
                        s.card_w = v.clamp(30.0, 400.0);
                    }
                }
                "animation_ms" => {
                    if let Ok(v) = value.parse::<f32>()
                        && v.is_finite() {
                        s.anim_ms = v.clamp(0.0, 2000.0);
                    }
                }
                "celebrate_outside" => {
                    if let Ok(v) = value.parse() {
                        s.celebrate_outside = v;
                    }
                }
                "difficulty" => s.difficulty = parse_name(&DIFFICULTIES, value).unwrap_or(s.difficulty),
                "midgame_trash_can" => {
                    if let Ok(v) = value.parse() {
                        s.midgame_trash = v;
                    }
                }
                "sound_effects" => {
                    if let Ok(v) = value.parse() {
                        s.sound = v;
                    }
                }
                "volume" => {
                    if let Ok(v) = value.parse::<f32>()
                        && v.is_finite() {
                        s.volume = v.clamp(0.0, 1.0);
                    }
                }
                "rage_bag" => {
                    s.rage_bag = value.split(',').filter_map(|v| RageStyle::from_id(v.trim())).collect();
                }
                "rage_last" => s.rage_last = RageStyle::from_id(value),
                "sounds_off" => {
                    s.sounds_off = value.split(',').filter_map(|v| Sound::from_id(v.trim())).collect();
                }
                "deal" => {
                    if value == "surprise" {
                        s.deal = None;
                    } else if let Some(d) = DealStyle::from_id(value) {
                        s.deal = Some(d);
                    }
                }
                "deal_bag" => s.deal_bag = value.split(',').filter_map(|v| DealStyle::from_id(v.trim())).collect(),
                "deal_last" => s.deal_last = DealStyle::from_id(value),
                "deck" => s.deck = parse_name(&DECKS, value).unwrap_or(s.deck),
                "back" => {
                    if value == "picture" {
                        s.back = CardBack::Picture;
                    } else if let Some(b) = parse_name(&BACKS, value) {
                        s.back = CardBack::Design(b);
                    }
                }
                "back_fit" => s.back_fit = parse_name(&FITS, value).unwrap_or(s.back_fit),
                "back_picture" if !value.is_empty() => s.back_picture = Some(PathBuf::from(value)),
                "table" => {
                    if value == "picture" {
                        s.table = Table::Picture;
                    } else if let Some(bg) = parse_name(&BACKGROUNDS, value) {
                        s.table = Table::Builtin(bg);
                    }
                }
                "picture_mode" => s.picture_mode = parse_name(&MODES, value).unwrap_or(s.picture_mode),
                "picture" if !value.is_empty() => s.picture = Some(PathBuf::from(value)),
                _ => {}
            }
        }
        // A picture table with no picture falls back to the default table.
        if s.table == Table::Picture && s.picture.is_none() {
            s.table = Settings::default().table;
        }
        // Likewise picture card backs.
        if s.back == CardBack::Picture && s.back_picture.is_none() {
            s.back = Settings::default().back;
        }
        s
    }
}

/// Where settings, records and the player's picture live:
/// macOS `~/Library/Application Support/Better Solitaire`,
/// Windows `%APPDATA%\Better Solitaire`,
/// Linux `$XDG_CONFIG_HOME/better-solitaire` (or `~/.config/...`).
/// `BETTER_SOLITAIRE_CONFIG_DIR` overrides it.
///
/// A dev copy (`dev`) uses its own folder beside that one, "... Dev", so
/// trying things out never touches the real records. The first time, it
/// starts from a copy of the real settings (never the records).
pub fn config_dir(dev: bool) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("BETTER_SOLITAIRE_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    let real = platform_dir()?;
    if !dev {
        return Some(real);
    }
    let dev_dir = dev_dir(&real)?;
    if !dev_dir.join(FILE).exists()
        && let Ok(store::Text::Read(text)) = store::read_text(&real, FILE) {
        let _ = store::write_atomic(&dev_dir, FILE, text.as_bytes());
    }
    Some(dev_dir)
}

/// The dev copy's folder: the real one's name with " Dev" on the end (the
/// same place `scripts/dev.sh` uses).
fn dev_dir(real: &Path) -> Option<PathBuf> {
    let mut name = real.file_name()?.to_os_string();
    name.push(" Dev");
    Some(real.with_file_name(name))
}

/// Where the platform says the app's files go, when only the running app
/// can find out (Android's private data folder): set once at startup.
static PLATFORM_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Called by the Android entry point before the game starts.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn set_platform_dir(dir: PathBuf) {
    let _ = PLATFORM_DIR.set(dir);
}

fn platform_dir() -> Option<PathBuf> {
    if let Some(dir) = PLATFORM_DIR.get() {
        return Some(dir.clone());
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    // iOS gives each app its own HOME, laid out like a Mac's.
    if cfg!(any(target_os = "macos", target_os = "ios")) {
        Some(home()?.join("Library/Application Support/Better Solitaire"))
    } else if cfg!(target_os = "windows") {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Better Solitaire"))
    } else {
        let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(home()?.join(".config")))?;
        Some(base.join("better-solitaire"))
    }
}

/// The settings kept in `dir` (defaults if there is no file). An error
/// means the file is there but couldn't be read: it must be left alone.
pub fn load(dir: &Path) -> io::Result<Settings> {
    Ok(store::read_text(dir, FILE)?.into_text().map(|t| Settings::from_text(&t)).unwrap_or_default())
}

/// Saves the settings in one step (see `store`).
pub fn save(dir: &Path, settings: &Settings) -> io::Result<()> {
    store::with_lock(dir, || store::write_atomic(dir, FILE, settings.to_text().as_bytes()))
}

/// The picture path as the settings file has it, made whole: a bare name is
/// in the settings folder (older files have the full path).
pub fn picture_from_file(dir: Option<&Path>, stored: &Path) -> PathBuf {
    match dir {
        Some(dir) if stored.is_relative() => dir.join(stored),
        _ => stored.to_path_buf(),
    }
}

/// The picture path as the settings file should have it: just the name, if
/// the picture is in the settings folder.
pub fn picture_for_file(dir: Option<&Path>, actual: &Path) -> PathBuf {
    dir.and_then(|d| actual.strip_prefix(d).ok()).map_or_else(|| actual.to_path_buf(), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_choice() -> Settings {
        Settings {
            game: GameKind::Pyramid,
            draw_mode: DrawMode::Three,
            spider_suits: Suits::Four,
            difficulty: Difficulty::Hard,
            card_w: 137.5,
            anim_ms: 0.0,
            celebrate_outside: false,
            midgame_trash: true,
            sound: false,
            volume: 0.25,
            sounds_off: vec![Sound::WinDisco, Sound::RageCatPoop],
            rage_bag: vec![RageStyle::Cat, RageStyle::Punch],
            rage_last: Some(RageStyle::Wind),
            deal: Some(DealStyle::Ufo),
            deal_bag: vec![DealStyle::Hands, DealStyle::Pickup],
            deal_last: Some(DealStyle::Classic),
            deck: Deck::HighContrast,
            back: CardBack::Picture,
            back_picture: Some(PathBuf::from("back-picture.jpg")),
            back_fit: BackFit::Fill,
            table: Table::Picture,
            picture: Some(PathBuf::from("/tmp/some dir/my pic.png")),
            picture_mode: PictureMode::Tile,
        }
    }

    #[test]
    fn round_trips() {
        let s = every_choice();
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(Settings::from_text(&Settings::default().to_text()), Settings::default());
    }

    #[test]
    fn every_variant_has_a_unique_name() {
        let names: Vec<&str> = DECKS.iter().map(|x| x.1).chain(BACKS.iter().map(|x| x.1)).chain(BACKGROUNDS.iter().map(|x| x.1)).collect();
        let mut sorted = names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
        for d in Deck::ALL {
            assert_eq!(parse_name(&DECKS, name_of(&DECKS, d)), Some(d));
        }
        for b in Back::ALL {
            assert_eq!(parse_name(&BACKS, name_of(&BACKS, b)), Some(b));
        }
        for b in Background::ALL {
            assert_eq!(parse_name(&BACKGROUNDS, name_of(&BACKGROUNDS, b)), Some(b));
        }
    }

    #[test]
    fn garbage_falls_back_to_defaults() {
        let s = Settings::from_text("game = solitaire\ndraw = 7\ncard_width = huge\nanimation_ms = NaN\ndeck = plaid\nnonsense\n=\nfuture_key = 1\ntable = picture\n");
        assert_eq!(s, Settings::default());
        // A picture back with no picture is the default back.
        assert_eq!(Settings::from_text("back = picture\nback_fit = sideways").back, Settings::default().back);
        let gold = Settings { back: CardBack::Design(Back::GoldChecks), ..Settings::default() };
        assert_eq!(Settings::from_text(&gold.to_text()), gold);
        let s = Settings::from_text("card_width = 99999");
        assert_eq!(s.card_w, 400.0, "clamped");
    }

    #[test]
    fn saves_and_loads_from_a_folder() {
        let dir = std::env::temp_dir().join(format!("bs-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir).unwrap(), Settings::default(), "missing file means defaults");
        save(&dir, &every_choice()).unwrap();
        assert_eq!(load(&dir).unwrap(), every_choice());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_picture_is_stored_by_name_within_the_folder() {
        let dir = Path::new("/home/someone/settings");
        let pic = dir.join("table-picture.png");
        let stored = picture_for_file(Some(dir), &pic);
        assert_eq!(stored, PathBuf::from("table-picture.png"));
        assert_eq!(picture_from_file(Some(dir), &stored), pic);
        // Older files have the full path; a demo run (no folder) keeps it too.
        assert_eq!(picture_from_file(Some(dir), &pic), pic);
        let elsewhere = PathBuf::from("/tmp/dog.jpg");
        assert_eq!(picture_for_file(Some(dir), &elsewhere), elsewhere);
        assert_eq!(picture_for_file(None, &pic), pic);
    }

    #[test]
    fn the_dev_copy_has_its_own_folder_beside_the_real_one() {
        let real = Path::new("/Users/someone/Library/Application Support/Better Solitaire");
        assert_eq!(
            dev_dir(real).unwrap(),
            PathBuf::from("/Users/someone/Library/Application Support/Better Solitaire Dev")
        );
    }
}
