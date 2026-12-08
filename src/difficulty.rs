//! Difficulty levels, and how deals are graded into them.
//!
//! Easy, Medium and Hard deals are all proven winnable by the solver. What
//! separates them is how forgiving they are: a simple player that only sees
//! what a person sees (no peeking at face-down cards) plays each deal many
//! times with some randomness in its choices, and its win rate decides the
//! level. Classic is a plain random shuffle with no promise of a win.
//!
//! Grading runs offline (it builds data/deals.txt), so the app itself only
//! uses `Difficulty`.
#![cfg_attr(not(test), allow(dead_code))]

use crate::cards::SplitMix64;
use crate::game::{Board, DrawMode, PileId};
use crate::solver::{self, Verdict};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    /// A random shuffle; may be unwinnable.
    Classic,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard, Difficulty::Classic];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Medium => "Medium",
            Difficulty::Hard => "Hard",
            Difficulty::Classic => "Classic",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Difficulty::Easy => "Always winnable. Straightforward play usually gets there.",
            Difficulty::Medium => "Always winnable, but it takes some care.",
            Difficulty::Hard => "Always winnable, but only with real planning.",
            Difficulty::Classic => "A random shuffle, like classic solitaire. It might not be winnable.",
        }
    }
}

/// Plays one game with only the information a person has, the way a
/// reasonable player might: safe cards up first, uncover the most hidden
/// cards, play the waste, and only then draw. It sometimes picks a different
/// useful move than its favourite, as people do. Returns how many cards it
/// got onto the foundations (52 is a win).
pub fn play_simple(start: &Board, mode: DrawMode, rng: &mut SplitMix64) -> u32 {
    let mut b = start.clone();
    let progress = |b: &Board| b.foundations.iter().map(|f| f.len() as u32).sum::<u32>();
    // Give up after a full pass through the stock with nothing else to do.
    let mut idle_draws = 0;
    for _ in 0..3000 {
        if b.is_won() {
            return 52;
        }
        let moves = ranked_moves(&b);
        if let Some(&(from, count, to)) = choose(&moves, rng) {
            b.apply_move(from, count, to);
            idle_draws = 0;
            continue;
        }
        let cycle = b.stock.len() + b.waste.len();
        if cycle == 0 || idle_draws > cycle + 3 {
            return progress(&b);
        }
        b.draw(mode);
        idle_draws += 1;
    }
    progress(&b)
}

/// Usually the best-ranked move; now and then another useful one.
fn choose<'a, T>(ranked: &'a [T], rng: &mut SplitMix64) -> Option<&'a T> {
    if ranked.is_empty() {
        return None;
    }
    if ranked.len() > 1 && rng.below(100) < 25 {
        return ranked.get(1 + rng.below(ranked.len() as u64 - 1) as usize);
    }
    ranked.first()
}

/// A card is safe to send up when no card that could be built on it is
/// still in play: both opposite-colour foundations are close behind.
fn safe_up(b: &Board, from: PileId) -> bool {
    let Some(card) = b.pile(from).last() else { return false };
    if card.rank <= 2 {
        return true;
    }
    let top = |red: bool| {
        b.foundations
            .iter()
            .filter(|f| f.last().is_some_and(|c| c.suit.is_red() == red))
            .map(|f| f.len() as u8)
            .collect::<Vec<_>>()
    };
    let other = top(!card.suit.is_red());
    other.len() == 2 && other.iter().all(|&n| n + 1 >= card.rank)
}

/// Useful moves, best first, judged only from face-up cards.
fn ranked_moves(b: &Board) -> Vec<(PileId, usize, PileId)> {
    let mut scored: Vec<(i32, (PileId, usize, PileId))> = Vec::new();
    let up_to = |from: PileId| PileId::FOUNDATIONS.into_iter().find(|&to| b.can_move(from, 1, to));
    for from in std::iter::once(PileId::Waste).chain(PileId::TABLEAU) {
        if let Some(to) = up_to(from) {
            let score = if safe_up(b, from) { 100 } else { 20 };
            scored.push((score, (from, 1, to)));
        }
    }
    for from in PileId::TABLEAU {
        let pile = b.pile(from);
        let Some(first_up) = pile.iter().position(|c| c.face_up) else { continue };
        for i in first_up..pile.len() {
            let count = pile.len() - i;
            let whole = i == first_up;
            // Whole runs that uncover a face-down card, most hidden first.
            // Partial runs only to free the card beneath for a foundation.
            let score = if whole && first_up > 0 {
                60 + first_up as i32
            } else if !whole && PileId::FOUNDATIONS.into_iter().any(|f| b.can_drop(pile[i - 1], 1, f)) {
                50
            } else {
                continue;
            };
            for to in PileId::TABLEAU {
                if b.can_move(from, count, to) {
                    scored.push((score, (from, count, to)));
                }
            }
        }
    }
    if let Some(to) = PileId::TABLEAU.into_iter().find(|&to| b.can_move(PileId::Waste, 1, to)) {
        scored.push((40, (PileId::Waste, 1, to)));
    }
    scored.sort_by_key(|&(s, _)| -s);
    scored.into_iter().map(|(_, m)| m).collect()
}

pub const TRIALS: u32 = 20;

/// How far the simple player gets with this deal: its average number of
/// cards on the foundations over `TRIALS` games (52 = always wins).
pub fn ease(board: &Board, mode: DrawMode, seed: u64) -> f32 {
    let mut rng = SplitMix64::new(seed ^ 0xD1FF_1C01);
    (0..TRIALS).map(|_| play_simple(board, mode, &mut rng)).sum::<u32>() as f32 / TRIALS as f32
}

/// Ease cut-offs per draw mode, (Easy at or above, Medium at or above),
/// set from measured distributions so the levels come out reasonably
/// balanced (see `difficulty_stats`).
fn cutoffs(mode: DrawMode) -> (f32, f32) {
    match mode {
        DrawMode::One => (EASY_ONE, MEDIUM_ONE),
        DrawMode::Three => (EASY_THREE, MEDIUM_THREE),
    }
}
const EASY_ONE: f32 = 20.0;
const MEDIUM_ONE: f32 = 8.5;
const EASY_THREE: f32 = 9.0;
const MEDIUM_THREE: f32 = 4.5;

/// Level for a deal the solver has proven winnable.
pub fn level_for(ease: f32, mode: DrawMode) -> Difficulty {
    let (easy, medium) = cutoffs(mode);
    if ease >= easy {
        Difficulty::Easy
    } else if ease >= medium {
        Difficulty::Medium
    } else {
        Difficulty::Hard
    }
}

/// Grades a deal: None unless the solver proves it winnable within budget.
pub fn grade(seed: u64, mode: DrawMode, budget: u64) -> Option<Difficulty> {
    let board = Board::deal(seed);
    if solver::solve(&board, mode, budget, None).verdict != Verdict::Winnable {
        return None;
    }
    Some(level_for(ease(&board, mode, seed), mode))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{Card, Suit};

    #[test]
    fn simple_player_wins_a_board_that_plays_itself() {
        let mut b = Board::default();
        for (i, s) in Suit::ALL.iter().enumerate() {
            b.tableau[i] = (1..=13).rev().map(|r| Card::new(r, *s).up()).collect();
        }
        assert_eq!(ease(&b, DrawMode::One, 1), 52.0);
    }

    #[test]
    fn simple_player_gives_up_on_a_deadlock() {
        let mut b = Board::default();
        b.tableau[0] = vec![Card::new(1, Suit::Clubs), Card::new(2, Suit::Diamonds).up()];
        b.tableau[1] = vec![Card::new(1, Suit::Diamonds), Card::new(2, Suit::Clubs).up()];
        b.stock = vec![Card::new(9, Suit::Hearts)];
        let mut rng = SplitMix64::new(3);
        assert_eq!(play_simple(&b, DrawMode::Three, &mut rng), 0);
    }

    #[test]
    fn levels_follow_the_cutoffs() {
        for mode in [DrawMode::One, DrawMode::Three] {
            let (easy, medium) = cutoffs(mode);
            assert!(easy > medium);
            assert_eq!(level_for(52.0, mode), Difficulty::Easy);
            assert_eq!(level_for(easy, mode), Difficulty::Easy);
            assert_eq!(level_for(easy - 0.1, mode), Difficulty::Medium);
            assert_eq!(level_for(medium, mode), Difficulty::Medium);
            assert_eq!(level_for(medium - 0.1, mode), Difficulty::Hard);
        }
    }

    /// Ease distribution over winnable deals, with the resulting levels:
    /// `cargo test --release difficulty_stats -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn difficulty_stats() {
        for mode in [DrawMode::One, DrawMode::Three] {
            let mut eases = Vec::new();
            for seed in 1..=300u64 {
                let board = Board::deal(seed);
                if solver::solve(&board, mode, 2_000_000, None).verdict == Verdict::Winnable {
                    eases.push(ease(&board, mode, seed));
                }
            }
            eases.sort_by(f32::total_cmp);
            let pct = |p: usize| eases[(eases.len() - 1) * p / 100];
            let count = |d| eases.iter().filter(|&&e| level_for(e, mode) == d).count();
            println!("{mode:?}: {} winnable", eases.len());
            println!("  ease percentiles 20/35/50/65/80: {} {} {} {} {}", pct(20), pct(35), pct(50), pct(65), pct(80));
            println!(
                "  levels: Easy {} Medium {} Hard {}",
                count(Difficulty::Easy),
                count(Difficulty::Medium),
                count(Difficulty::Hard)
            );
        }
    }

    /// Builds the deal bank: `cargo test --release generate_deal_bank -- --ignored --nocapture`
    /// writes data/deals.txt with BANK_PER_LEVEL graded deals per draw mode
    /// and level. Deal numbers are stable forever, so the bank stays valid.
    #[test]
    #[ignore]
    fn generate_deal_bank() {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::sync::Mutex;
        const BANK_PER_LEVEL: usize = 400;
        const BUDGET: u64 = 4_000_000;
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let mut lines = vec!["# Graded deals: <draw 1|3> <level> <deal number>".to_string()];
        for mode in [DrawMode::One, DrawMode::Three] {
            let found: Mutex<[Vec<u64>; 3]> = Mutex::new(Default::default());
            let next = AtomicU64::new(0);
            let done = |f: &[Vec<u64>; 3]| f.iter().all(|v| v.len() >= BANK_PER_LEVEL);
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| loop {
                        if done(&found.lock().unwrap()) {
                            return;
                        }
                        // Spread deal numbers over the whole range.
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        let seed = 1 + SplitMix64::new(0xBA4C_0000 + n).below(999_999_999);
                        if let Some(level) = grade(seed, mode, BUDGET) {
                            let slot = level as usize;
                            let mut f = found.lock().unwrap();
                            if f[slot].len() < BANK_PER_LEVEL {
                                f[slot].push(seed);
                            }
                        }
                    });
                }
            });
            let found = found.into_inner().unwrap();
            let draw = if mode == DrawMode::One { 1 } else { 3 };
            for (level, seeds) in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard].iter().zip(found.iter()) {
                let mut seeds = seeds.clone();
                seeds.sort_unstable();
                for seed in seeds {
                    lines.push(format!("{draw} {} {seed}", level.name().to_lowercase()));
                }
            }
            println!("{mode:?}: graded {} deals", next.load(Ordering::Relaxed));
        }
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/data/deals.txt");
        std::fs::create_dir_all(std::path::Path::new(out).parent().unwrap()).unwrap();
        std::fs::write(out, lines.join("\n") + "\n").unwrap();
        println!("wrote {out}");
    }
}
