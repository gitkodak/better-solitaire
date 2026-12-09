//! Personal records per game (Klondike draw 1, draw 3, Pyramid) and level: games played and won, win
//! streaks, best time, fewest moves and highest score. Stored as
//! `records.txt` next to the settings, in the same forgiving `key = value`
//! form.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use crate::difficulty::Difficulty;
use crate::game::DrawMode;
use crate::spider::Suits;
use crate::store;

const FILE: &str = "records.txt";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub played: u32,
    pub won: u32,
    pub streak: u32,
    pub best_streak: u32,
    /// Seconds, wins only.
    pub best_time: Option<u64>,
    pub fewest_moves: Option<u32>,
    pub high_score: Option<i32>,
}

impl Stats {
    pub fn win_percent(&self) -> Option<u32> {
        // (In u64: a hand-edited file can hold numbers that would overflow.)
        let (won, played) = (u64::from(self.won), u64::from(self.played));
        (played > 0).then(|| ((won * 100 + played / 2) / played) as u32)
    }
}

/// What records are kept apart by, besides the level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Draw1,
    Draw3,
    Pyramid,
    FreeCell,
    Spider1,
    Spider2,
    Spider4,
}

impl Mode {
    pub const ALL: [Mode; 7] = [Mode::Draw1, Mode::Draw3, Mode::Pyramid, Mode::FreeCell, Mode::Spider1, Mode::Spider2, Mode::Spider4];

    pub fn spider(suits: Suits) -> Mode {
        match suits {
            Suits::One => Mode::Spider1,
            Suits::Two => Mode::Spider2,
            Suits::Four => Mode::Spider4,
        }
    }

    pub fn klondike(draw: DrawMode) -> Mode {
        match draw {
            DrawMode::One => Mode::Draw1,
            DrawMode::Three => Mode::Draw3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Draw1 => "Klondike draw 1",
            Mode::Draw3 => "Klondike draw 3",
            Mode::Pyramid => "Pyramid",
            Mode::FreeCell => "FreeCell",
            Mode::Spider1 => "Spider 1 suit",
            Mode::Spider2 => "Spider 2 suits",
            Mode::Spider4 => "Spider 4 suits",
        }
    }

    /// Short tab label.
    pub fn tab(self) -> &'static str {
        match self {
            Mode::Draw1 => "Draw 1",
            Mode::Draw3 => "Draw 3",
            Mode::Pyramid => "Pyramid",
            Mode::FreeCell => "FreeCell",
            Mode::Spider1 => "Spider 1",
            Mode::Spider2 => "Spider 2",
            Mode::Spider4 => "Spider 4",
        }
    }
}

/// Something worth celebrating after a win.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewRecord {
    /// The first win at this draw mode and level.
    FirstWin,
    /// New value and the one it beat.
    BestTime { secs: u64, was: u64 },
    FewestMoves { moves: u32, was: u32 },
    HighScore { score: i32, was: i32 },
    BestStreak { streak: u32 },
}

pub type Key = (Mode, Difficulty);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Records {
    map: HashMap<Key, Stats>,
}

// Stable names for the file ("draw1" and "draw3" predate Pyramid).
const MODES: [(Mode, &str); 7] = [
    (Mode::Draw1, "draw1"),
    (Mode::Draw3, "draw3"),
    (Mode::Pyramid, "pyramid"),
    (Mode::FreeCell, "freecell"),
    (Mode::Spider1, "spider1"),
    (Mode::Spider2, "spider2"),
    (Mode::Spider4, "spider4"),
];
const LEVELS: [(Difficulty, &str); 4] = [
    (Difficulty::Easy, "easy"),
    (Difficulty::Medium, "medium"),
    (Difficulty::Hard, "hard"),
    (Difficulty::Classic, "classic"),
];

impl Records {
    pub fn get(&self, mode: Mode, level: Difficulty) -> Stats {
        self.map.get(&(mode, level)).cloned().unwrap_or_default()
    }

    /// Records a win and returns what it improved, best first.
    pub fn record_win(&mut self, mode: Mode, level: Difficulty, secs: u64, moves: u32, score: i32) -> Vec<NewRecord> {
        let s = self.map.entry((mode, level)).or_default();
        let first = s.won == 0;
        let mut new = Vec::new();
        s.played += 1;
        s.won += 1;
        s.streak += 1;
        if first {
            new.push(NewRecord::FirstWin);
        } else {
            if let Some(was) = s.best_time.filter(|&b| secs < b) {
                new.push(NewRecord::BestTime { secs, was });
            }
            if let Some(was) = s.fewest_moves.filter(|&b| moves < b) {
                new.push(NewRecord::FewestMoves { moves, was });
            }
            if let Some(was) = s.high_score.filter(|&b| score > b) {
                new.push(NewRecord::HighScore { score, was });
            }
        }
        if s.streak > s.best_streak {
            if s.streak >= 2 {
                new.push(NewRecord::BestStreak { streak: s.streak });
            }
            s.best_streak = s.streak;
        }
        s.best_time = Some(s.best_time.map_or(secs, |b| b.min(secs)));
        s.fewest_moves = Some(s.fewest_moves.map_or(moves, |b| b.min(moves)));
        s.high_score = Some(s.high_score.map_or(score, |b| b.max(score)));
        new
    }

    /// A game given up on (abandoned or rage quit): ends the streak.
    pub fn record_loss(&mut self, mode: Mode, level: Difficulty) {
        let s = self.map.entry((mode, level)).or_default();
        s.played += 1;
        s.streak = 0;
    }

    pub fn to_text(&self) -> String {
        let mut out = String::from("# Better Solitaire records\n");
        for (mode, m) in MODES {
            for (level, l) in LEVELS {
                let Some(s) = self.map.get(&(mode, level)) else { continue };
                let mut put = |field: &str, v: String| out.push_str(&format!("{m}.{l}.{field} = {v}\n"));
                put("played", s.played.to_string());
                put("won", s.won.to_string());
                put("streak", s.streak.to_string());
                put("best_streak", s.best_streak.to_string());
                if let Some(v) = s.best_time {
                    put("best_time", v.to_string());
                }
                if let Some(v) = s.fewest_moves {
                    put("fewest_moves", v.to_string());
                }
                if let Some(v) = s.high_score {
                    put("high_score", v.to_string());
                }
            }
        }
        out
    }

    pub fn from_text(text: &str) -> Records {
        let mut r = Records::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let mut parts = key.trim().split('.');
            let (Some(m), Some(l), Some(field), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            let Some(mode) = MODES.iter().find(|(_, n)| *n == m).map(|(d, _)| *d) else { continue };
            let Some(level) = LEVELS.iter().find(|(_, n)| *n == l).map(|(d, _)| *d) else { continue };
            let value = value.trim();
            let s = r.map.entry((mode, level)).or_default();
            match field {
                "played" => s.played = value.parse().unwrap_or(s.played),
                "won" => s.won = value.parse().unwrap_or(s.won),
                "streak" => s.streak = value.parse().unwrap_or(s.streak),
                "best_streak" => s.best_streak = value.parse().unwrap_or(s.best_streak),
                "best_time" => s.best_time = value.parse().ok().or(s.best_time),
                "fewest_moves" => s.fewest_moves = value.parse().ok().or(s.fewest_moves),
                "high_score" => s.high_score = value.parse().ok().or(s.high_score),
                _ => {}
            }
        }
        // Keep the numbers consistent even if the file was edited by hand.
        for s in r.map.values_mut() {
            s.won = s.won.min(s.played);
            s.streak = s.streak.min(s.won);
            s.best_streak = s.best_streak.max(s.streak).min(s.won);
        }
        r
    }

    pub fn reset(&mut self) {
        self.map.clear();
    }
}

/// The records kept in `dir` (none yet if there is no file). An error means
/// the file is there but couldn't be read: it must be left alone.
pub fn load(dir: &Path) -> io::Result<Records> {
    Ok(store::read_text(dir, FILE)?.into_text().map(|t| Records::from_text(&t)).unwrap_or_default())
}

/// Changes the records kept in `dir`: reads them afresh (another running
/// copy of the game may have added to them), applies `f`, and writes them
/// back, all under the folder's lock. Returns the records as saved and
/// what `f` returned. If the file can't be read, nothing is written.
pub fn update<R>(dir: &Path, f: impl FnOnce(&mut Records) -> R) -> io::Result<(Records, R)> {
    store::with_lock(dir, || {
        let mut records = load(dir)?;
        let out = f(&mut records);
        store::write_atomic(dir, FILE, records.to_text().as_bytes())?;
        Ok((records, out))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: Mode = Mode::Draw1;
    const L: Difficulty = Difficulty::Medium;

    #[test]
    fn first_win_is_its_own_celebration() {
        let mut r = Records::default();
        assert_eq!(r.record_win(M, L, 300, 120, 900), vec![NewRecord::FirstWin]);
        let s = r.get(M, L);
        assert_eq!((s.played, s.won, s.streak, s.best_time, s.fewest_moves, s.high_score), (1, 1, 1, Some(300), Some(120), Some(900)));
    }

    #[test]
    fn only_real_improvements_are_celebrated() {
        let mut r = Records::default();
        r.record_win(M, L, 300, 120, 900);
        // Slower, more moves, lower score, but a two-win streak.
        assert_eq!(r.record_win(M, L, 400, 150, 800), vec![NewRecord::BestStreak { streak: 2 }]);
        // Faster and fewer moves; streak 3.
        assert_eq!(
            r.record_win(M, L, 250, 110, 850),
            vec![
                NewRecord::BestTime { secs: 250, was: 300 },
                NewRecord::FewestMoves { moves: 110, was: 120 },
                NewRecord::BestStreak { streak: 3 }
            ]
        );
        // A tie is not a record.
        r.record_loss(M, L);
        assert_eq!(r.record_win(M, L, 250, 110, 900), vec![]);
        let s = r.get(M, L);
        assert_eq!((s.played, s.won, s.streak, s.best_streak), (5, 4, 1, 3));
        assert_eq!(s.win_percent(), Some(80));
    }

    #[test]
    fn modes_and_levels_are_kept_apart() {
        let mut r = Records::default();
        r.record_win(Mode::Draw1, Difficulty::Easy, 100, 90, 1000);
        r.record_loss(Mode::Draw3, Difficulty::Hard);
        assert_eq!(r.get(Mode::Draw1, Difficulty::Hard), Stats::default());
        assert_eq!(r.get(Mode::Draw3, Difficulty::Hard).played, 1);
    }

    #[test]
    fn round_trips_and_tolerates_junk() {
        let mut r = Records::default();
        r.record_win(M, L, 300, 120, 900);
        r.record_win(Mode::Draw3, Difficulty::Classic, 500, 200, -5);
        r.record_loss(M, Difficulty::Hard);
        r.record_win(Mode::Pyramid, Difficulty::Easy, 90, 40, 300);
        assert_eq!(Records::from_text(&r.to_text()), r);
        assert!(r.to_text().contains("pyramid.easy.won = 1"));
        let junk = Records::from_text("draw1.medium.won = 9\ndraw1.medium.played = 3\nnope\ndraw9.easy.won = 1\ndraw1.medium.best_time = soon\n");
        let s = junk.get(M, L);
        assert_eq!((s.played, s.won, s.best_time), (3, 3, None), "won capped at played");
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("bs-records-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir).unwrap(), Records::default());
        let (saved, new) = update(&dir, |r| r.record_win(M, L, 300, 120, 900)).unwrap();
        assert_eq!(new, vec![NewRecord::FirstWin]);
        assert_eq!(load(&dir).unwrap(), saved);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn two_running_copies_both_count() {
        // Each copy loaded the records at start; each then records a game.
        // Neither may undo the other.
        let dir = std::env::temp_dir().join(format!("bs-records-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        update(&dir, |r| r.record_win(M, L, 300, 120, 900)).unwrap();
        update(&dir, |r| r.record_loss(M, L)).unwrap();
        let s = load(&dir).unwrap().get(M, L);
        assert_eq!((s.played, s.won, s.streak), (2, 1, 0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn records_that_cannot_be_read_are_never_overwritten() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("bs-records-locked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        std::fs::write(&path, "draw1.medium.played = 500\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&path).is_err() {
            assert!(load(&dir).is_err());
            assert!(update(&dir, |r| r.record_loss(M, L)).is_err());
        }
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "draw1.medium.played = 500\n", "overwritten");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn win_percent_survives_huge_numbers() {
        let s = Stats { played: u32::MAX, won: u32::MAX, ..Stats::default() };
        assert_eq!(s.win_percent(), Some(100));
        let s = Stats { played: 3, won: 1, ..Stats::default() };
        assert_eq!(s.win_percent(), Some(33));
    }
}
