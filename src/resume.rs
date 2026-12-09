//! The game in progress, kept between runs: `game.txt` in the settings
//! folder.
//!
//! What is kept is the deal (its seed) and the moves played from it, not the
//! cards' positions. Loading plays the moves again through the game's own
//! rules, so a damaged or hand-edited file can only ever give a position
//! that real play could reach; anything that doesn't replay is thrown away.

use std::io;
use std::path::Path;
use std::time::Duration;

use crate::difficulty::Difficulty;
use crate::game::{self, DrawMode, PileId, Step};
use crate::kind::GameKind;
use crate::spider::{self, Suits};
use crate::store;
use crate::{freecell, pyramid};

const FILE: &str = "game.txt";
const VERSION: &str = "1";
/// No real game comes near this many moves; a file claiming more is junk.
const MAX_STEPS: usize = 20_000;

/// A game in progress, with what the app needs to carry on with it.
pub struct Saved {
    pub level: Difficulty,
    /// A deal picked to be unwinnable (it doesn't count in the records).
    pub surprise: bool,
    /// Time played so far.
    pub elapsed: Duration,
    pub game: Playing,
}

pub enum Playing {
    Klondike(game::Game),
    Pyramid(pyramid::Game),
    FreeCell(freecell::Game),
    Spider(spider::Game),
}

impl Playing {
    pub fn kind(&self) -> GameKind {
        match self {
            Playing::Klondike(_) => GameKind::Klondike,
            Playing::Pyramid(_) => GameKind::Pyramid,
            Playing::FreeCell(_) => GameKind::FreeCell,
            Playing::Spider(_) => GameKind::Spider,
        }
    }
}

/// What to write: the same as `Saved`, but borrowing the game.
pub struct ToSave<'a> {
    pub level: Difficulty,
    pub surprise: bool,
    pub elapsed: Duration,
    pub game: PlayingRef<'a>,
}

#[derive(Clone, Copy)]
pub enum PlayingRef<'a> {
    Klondike(&'a game::Game),
    Pyramid(&'a pyramid::Game),
    FreeCell(&'a freecell::Game),
    Spider(&'a spider::Game),
}

const LEVELS: [(Difficulty, &str); 4] = [
    (Difficulty::Easy, "easy"),
    (Difficulty::Medium, "medium"),
    (Difficulty::Hard, "hard"),
    (Difficulty::Classic, "classic"),
];

pub fn to_text(s: &ToSave) -> String {
    let level = LEVELS.iter().find(|(d, _)| *d == s.level).map_or("classic", |(_, n)| n);
    let (kind, seed, moves, extra, steps) = match s.game {
        PlayingRef::Klondike(g) => (
            GameKind::Klondike,
            g.seed,
            g.moves,
            format!("draw = {}\n", if g.draw_mode == DrawMode::Three { 3 } else { 1 }),
            g.steps().iter().map(|&st| klondike_step(st)).collect::<Vec<_>>(),
        ),
        PlayingRef::Pyramid(g) => {
            (GameKind::Pyramid, g.seed, g.moves, String::new(), g.steps().iter().map(|&a| pyramid_act(a)).collect())
        }
        PlayingRef::FreeCell(g) => {
            (GameKind::FreeCell, g.seed, g.moves, String::new(), g.steps().iter().map(|&m| freecell_move(m)).collect())
        }
        PlayingRef::Spider(g) => (
            GameKind::Spider,
            g.seed,
            g.moves,
            format!("suits = {}\n", g.suits.id()),
            g.steps().iter().map(|&a| spider_act(a)).collect(),
        ),
    };
    format!(
        "# Better Solitaire game in progress\n\
         version = {VERSION}\n\
         game = {}\n\
         seed = {seed}\n\
         {extra}\
         level = {level}\n\
         surprise = {}\n\
         elapsed_ms = {}\n\
         moves = {moves}\n\
         steps = {}\n",
        kind.id(),
        s.surprise,
        s.elapsed.as_millis(),
        steps.join(" "),
    )
}

/// The game a saved file describes, or None if it isn't one this version
/// can replay exactly.
pub fn from_text(text: &str) -> Option<Saved> {
    let mut fields = std::collections::HashMap::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            fields.insert(k.trim(), v.trim());
        }
    }
    if fields.get("version") != Some(&VERSION) {
        return None;
    }
    let kind = GameKind::from_id(fields.get("game")?)?;
    let seed: u64 = fields.get("seed")?.parse().ok()?;
    let level = LEVELS.iter().find(|(_, n)| Some(n) == fields.get("level")).map(|(d, _)| *d)?;
    let surprise: bool = fields.get("surprise")?.parse().ok()?;
    let elapsed = Duration::from_millis(fields.get("elapsed_ms")?.parse().ok()?);
    let moves: u32 = fields.get("moves")?.parse().ok()?;
    let tokens: Vec<&str> = fields.get("steps")?.split_whitespace().collect();
    if tokens.len() > MAX_STEPS {
        return None;
    }
    let game = match kind {
        GameKind::Klondike => {
            let draw = match *fields.get("draw")? {
                "1" => DrawMode::One,
                "3" => DrawMode::Three,
                _ => return None,
            };
            let steps: Vec<Step> = tokens.iter().map(|t| parse_klondike_step(t)).collect::<Option<_>>()?;
            Playing::Klondike(replay(|| game::Game::replay(seed, draw, &steps, moves))?)
        }
        GameKind::Pyramid => {
            let acts: Vec<pyramid::Act> = tokens.iter().map(|t| parse_pyramid_act(t)).collect::<Option<_>>()?;
            Playing::Pyramid(replay(|| pyramid::Game::replay(seed, &acts, moves))?)
        }
        GameKind::FreeCell => {
            let ms: Vec<freecell::Move> = tokens.iter().map(|t| parse_freecell_move(t)).collect::<Option<_>>()?;
            Playing::FreeCell(replay(|| freecell::Game::replay(seed, &ms, moves))?)
        }
        GameKind::Spider => {
            let suits = Suits::from_id(fields.get("suits")?)?;
            let acts: Vec<spider::Act> = tokens.iter().map(|t| parse_spider_act(t)).collect::<Option<_>>()?;
            Playing::Spider(replay(|| spider::Game::replay(seed, suits, &acts, moves))?)
        }
    };
    Some(Saved { level, surprise, elapsed, game })
}

/// Runs a replay, treating a panic in the game code (which the parsing
/// above should make impossible) as a file that can't be used, rather than
/// a crash at launch.
fn replay<G>(f: impl FnOnce() -> Option<G> + std::panic::UnwindSafe) -> Option<G> {
    std::panic::catch_unwind(f).ok().flatten()
}

/// The game in progress kept in `dir`, if there is one that replays.
pub fn load(dir: &Path) -> Option<Saved> {
    store::read_text(dir, FILE).ok()?.into_text().as_deref().and_then(from_text)
}

pub fn save(dir: &Path, s: &ToSave) -> io::Result<()> {
    store::with_lock(dir, || store::write_atomic(dir, FILE, to_text(s).as_bytes()))
}

/// Forgets the game in progress (it was won, given up or replaced).
pub fn clear(dir: &Path) -> io::Result<()> {
    match std::fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------
// Moves as text. Every index is range-checked here; whether a move is legal
// is left to the game.

fn index(s: &str, below: usize) -> Option<usize> {
    s.parse().ok().filter(|&i| i < below)
}

fn count(s: &str) -> Option<usize> {
    s.parse().ok().filter(|&n| (1..=104).contains(&n))
}

fn pile(p: PileId) -> String {
    match p {
        PileId::Stock => "s".into(),
        PileId::Waste => "w".into(),
        PileId::Foundation(i) => format!("f{i}"),
        PileId::Tableau(i) => format!("t{i}"),
    }
}

fn parse_pile(s: &str) -> Option<PileId> {
    match s.split_at_checked(1)? {
        ("s", "") => Some(PileId::Stock),
        ("w", "") => Some(PileId::Waste),
        ("f", i) => Some(PileId::Foundation(index(i, 4)?)),
        ("t", i) => Some(PileId::Tableau(index(i, 7)?)),
        _ => None,
    }
}

/// `d` for the stock, `<from>.<count>.<to>` for a move.
fn klondike_step(s: Step) -> String {
    match s {
        Step::Stock => "d".into(),
        Step::Move { from, count, to } => format!("{}.{count}.{}", pile(from), pile(to)),
    }
}

fn parse_klondike_step(s: &str) -> Option<Step> {
    if s == "d" {
        return Some(Step::Stock);
    }
    let mut p = s.split('.');
    let (from, n, to) = (p.next()?, p.next()?, p.next()?);
    if p.next().is_some() {
        return None;
    }
    Some(Step::Move { from: parse_pile(from)?, count: count(n)?, to: parse_pile(to)? })
}

fn spot(s: pyramid::Spot) -> String {
    match s {
        pyramid::Spot::Pyramid(i) => format!("p{i}"),
        pyramid::Spot::Waste => "w".into(),
    }
}

fn parse_spot(s: &str) -> Option<pyramid::Spot> {
    match s.split_at_checked(1)? {
        ("w", "") => Some(pyramid::Spot::Waste),
        ("p", i) => Some(pyramid::Spot::Pyramid(index(i, pyramid::PYRAMID)?)),
        _ => None,
    }
}

/// `d` to draw, `<spot>` for a King, `<spot>+<spot>` for a pair.
fn pyramid_act(a: pyramid::Act) -> String {
    match a {
        pyramid::Act::Draw => "d".into(),
        pyramid::Act::Remove(a, None) => spot(a),
        pyramid::Act::Remove(a, Some(b)) => format!("{}+{}", spot(a), spot(b)),
    }
}

fn parse_pyramid_act(s: &str) -> Option<pyramid::Act> {
    if s == "d" {
        return Some(pyramid::Act::Draw);
    }
    match s.split_once('+') {
        Some((a, b)) => Some(pyramid::Act::Remove(parse_spot(a)?, Some(parse_spot(b)?))),
        None => Some(pyramid::Act::Remove(parse_spot(s)?, None)),
    }
}

fn loc(l: freecell::Loc) -> String {
    match l {
        freecell::Loc::Col(i) => format!("c{i}"),
        freecell::Loc::Cell(i) => format!("e{i}"),
        freecell::Loc::Found(i) => format!("f{i}"),
    }
}

fn parse_loc(s: &str) -> Option<freecell::Loc> {
    match s.split_at_checked(1)? {
        ("c", i) => Some(freecell::Loc::Col(index(i, freecell::COLS)?)),
        ("e", i) => Some(freecell::Loc::Cell(index(i, freecell::CELLS)?)),
        ("f", i) => Some(freecell::Loc::Found(index(i, 4)?)),
        _ => None,
    }
}

/// `<from>.<count>.<to>`.
fn freecell_move(m: freecell::Move) -> String {
    format!("{}.{}.{}", loc(m.from), m.count, loc(m.to))
}

fn parse_freecell_move(s: &str) -> Option<freecell::Move> {
    let mut p = s.split('.');
    let (from, n, to) = (p.next()?, p.next()?, p.next()?);
    if p.next().is_some() {
        return None;
    }
    Some(freecell::Move { from: parse_loc(from)?, count: count(n)?, to: parse_loc(to)? })
}

/// `d` to deal a row, `<from>.<index>.<to>` for a move.
fn spider_act(a: spider::Act) -> String {
    match a {
        spider::Act::Deal => "d".into(),
        spider::Act::Move { from, idx, to } => format!("{from}.{idx}.{to}"),
    }
}

fn parse_spider_act(s: &str) -> Option<spider::Act> {
    if s == "d" {
        return Some(spider::Act::Deal);
    }
    let mut p = s.split('.');
    let (from, idx, to) = (p.next()?, p.next()?, p.next()?);
    if p.next().is_some() {
        return None;
    }
    Some(spider::Act::Move { from: index(from, spider::COLS)?, idx: index(idx, 104)?, to: index(to, spider::COLS)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved_text(game: PlayingRef) -> String {
        to_text(&ToSave { level: Difficulty::Hard, surprise: false, elapsed: Duration::from_millis(83_250), game })
    }

    /// Plays some legal moves into each game (with an undo in the middle),
    /// then checks the file brings back exactly the same game.
    #[test]
    fn every_game_comes_back_exactly() {
        // Klondike: a few rounds of the stock and whatever moves turn up.
        let mut k = game::Game::new(7, DrawMode::Three);
        for _ in 0..40 {
            let auto = (0..7).map(PileId::Tableau).chain([PileId::Waste]).any(|p| k.auto_move(p, 1));
            if !auto {
                k.click_stock();
            }
        }
        k.undo();
        let back = from_text(&saved_text(PlayingRef::Klondike(&k))).expect("Klondike replays");
        let Playing::Klondike(b) = back.game else { panic!("wrong game") };
        assert!(b.board == k.board && b.score == k.score && b.moves == k.moves && b.draw_mode == k.draw_mode);
        assert_eq!(b.steps(), k.steps());
        assert_eq!((back.level, back.surprise, back.elapsed), (Difficulty::Hard, false, Duration::from_millis(83_250)));

        // Pyramid: its own best guesses.
        let mut p = pyramid::Game::new(11);
        for _ in 0..30 {
            if let Some(a) = pyramid::best_guess(&p.board) {
                p.apply(a);
            }
        }
        p.undo();
        let Playing::Pyramid(b) = from_text(&saved_text(PlayingRef::Pyramid(&p))).expect("Pyramid replays").game else {
            panic!("wrong game")
        };
        assert!(b.board == p.board && b.score == p.score && b.moves == p.moves);

        // FreeCell: the first legal move each time.
        let mut f = freecell::Game::new(5);
        for _ in 0..25 {
            if let Some(&m) = f.board.moves().first() {
                f.try_move(m);
            }
        }
        f.undo();
        let Playing::FreeCell(b) = from_text(&saved_text(PlayingRef::FreeCell(&f))).expect("FreeCell replays").game else {
            panic!("wrong game")
        };
        assert!(b.board == f.board && b.score == f.score && b.moves == f.moves);

        // Spider, two suits: best guesses (deals included).
        let mut s = spider::Game::new(3, Suits::Two);
        for _ in 0..30 {
            if let Some(a) = spider::best_guess(&s.board) {
                s.apply(a);
            }
        }
        s.undo();
        let Playing::Spider(b) = from_text(&saved_text(PlayingRef::Spider(&s))).expect("Spider replays").game else {
            panic!("wrong game")
        };
        assert!(b.board == s.board && b.score == s.score && b.moves == s.moves && b.suits == Suits::Two);
    }

    #[test]
    fn a_file_that_does_not_replay_is_refused() {
        let mut k = game::Game::new(7, DrawMode::One);
        k.click_stock();
        let good = saved_text(PlayingRef::Klondike(&k));
        assert!(from_text(&good).is_some());
        // An illegal move, a pile that doesn't exist, a silly count, junk,
        // a different deal, a newer version, too many steps.
        for bad in [
            good.replace("steps = d", "steps = d t0.1.t0"),
            good.replace("steps = d", "steps = d t9.1.t0"),
            good.replace("steps = d", "steps = d t1.99999999999.t2"),
            good.replace("steps = d", "steps = d ??"),
            // (A draw alone would be a fine Pyramid game; a tableau move isn't.)
            good.replace("game = klondike", "game = pyramid").replace("steps = d", "steps = d t0.1.t1"),
            good.replace("version = 1", "version = 2"),
            good.replace("draw = 1", "draw = 2"),
            good.replace("steps = d", &format!("steps = {}", vec!["d"; MAX_STEPS + 1].join(" "))),
            String::new(),
        ] {
            assert!(from_text(&bad).is_none(), "accepted:\n{bad}");
        }
    }

    #[test]
    fn out_of_range_indexes_never_reach_the_game() {
        assert_eq!(parse_spot("p28"), None);
        assert_eq!(parse_spot("p27"), Some(pyramid::Spot::Pyramid(27)));
        assert_eq!(parse_loc("c8"), None);
        assert_eq!(parse_loc("e4"), None);
        assert_eq!(parse_spider_act("10.0.1"), None);
        assert_eq!(parse_spider_act("1.104.2"), None);
        assert_eq!(parse_pile("f4"), None);
        assert_eq!(parse_klondike_step("t1.0.t2"), None);
        assert_eq!(parse_freecell_move("c1.1.c2.c3"), None);
    }

    #[test]
    fn saves_loads_and_clears() {
        let dir = std::env::temp_dir().join(format!("bs-resume-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(load(&dir).is_none());
        clear(&dir).expect("clearing nothing is fine");
        let mut g = freecell::Game::new(9);
        let m = g.board.moves()[0];
        g.try_move(m);
        let save_it = ToSave { level: Difficulty::Easy, surprise: true, elapsed: Duration::from_secs(5), game: PlayingRef::FreeCell(&g) };
        save(&dir, &save_it).unwrap();
        let back = load(&dir).expect("saved game loads");
        assert!(back.surprise && back.level == Difficulty::Easy && back.game.kind() == GameKind::FreeCell);
        clear(&dir).unwrap();
        assert!(load(&dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
