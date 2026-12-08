//! The graded deal bank (data/deals.txt, built into the app) so a new Easy,
//! Medium or Hard game starts instantly. Regenerate it with the
//! `generate_deal_bank` ignored test in difficulty.rs.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::cards::SplitMix64;
use crate::difficulty::Difficulty;
use crate::game::DrawMode;

const BANK_TEXT: &str = include_str!("../data/deals.txt");
/// Deals proven unwinnable twice (with and without the solver's unproven
/// pruning), for the trash-can surprise: `<draw 1|3> <deal number>`.
const UNWINNABLE_TEXT: &str = include_str!("../data/unwinnable.txt");

type Bank = HashMap<(DrawMode, Difficulty), Vec<u64>>;

fn parse(text: &str) -> Bank {
    let mut bank = Bank::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let mode = match parts.next() {
            Some("1") => DrawMode::One,
            Some("3") => DrawMode::Three,
            _ => continue,
        };
        let level = match parts.next() {
            Some("easy") => Difficulty::Easy,
            Some("medium") => Difficulty::Medium,
            Some("hard") => Difficulty::Hard,
            _ => continue,
        };
        if let Some(seed) = parts.next().and_then(|s| s.parse().ok()) {
            bank.entry((mode, level)).or_default().push(seed);
        }
    }
    bank
}

fn bank() -> &'static Bank {
    static BANK: OnceLock<Bank> = OnceLock::new();
    BANK.get_or_init(|| parse(BANK_TEXT))
}

fn unwinnable_pool() -> &'static HashMap<DrawMode, Vec<u64>> {
    static POOL: OnceLock<HashMap<DrawMode, Vec<u64>>> = OnceLock::new();
    POOL.get_or_init(|| {
        let mut pool: HashMap<DrawMode, Vec<u64>> = HashMap::new();
        for line in UNWINNABLE_TEXT.lines().filter(|l| !l.trim_start().starts_with('#')) {
            let mut parts = line.split_whitespace();
            let mode = match parts.next() {
                Some("1") => DrawMode::One,
                Some("3") => DrawMode::Three,
                _ => continue,
            };
            if let Some(seed) = parts.next().and_then(|s| s.parse().ok()) {
                pool.entry(mode).or_default().push(seed);
            }
        }
        pool
    })
}

/// A deal that can never be won, for the trash-can surprise.
pub fn pick_unwinnable(mode: DrawMode, rng: &mut SplitMix64) -> Option<u64> {
    let pool = unwinnable_pool().get(&mode)?;
    (!pool.is_empty()).then(|| pool[rng.below(pool.len() as u64) as usize])
}

pub fn deals(mode: DrawMode, level: Difficulty) -> &'static [u64] {
    bank().get(&(mode, level)).map(Vec::as_slice).unwrap_or(&[])
}

/// A deal number of this level, avoiding `avoid` (the deal just played)
/// when there is a choice. None for Classic or an empty bank.
pub fn pick(mode: DrawMode, level: Difficulty, rng: &mut SplitMix64, avoid: u64) -> Option<u64> {
    pick_from(deals(mode, level), rng, avoid)
}

/// A random deal from `deals`, avoiding `avoid` when there is a choice.
pub fn pick_from(deals: &[u64], rng: &mut SplitMix64, avoid: u64) -> Option<u64> {
    if deals.is_empty() {
        return None;
    }
    for _ in 0..4 {
        let seed = deals[rng.below(deals.len() as u64) as usize];
        if seed != avoid || deals.len() == 1 {
            return Some(seed);
        }
    }
    deals.iter().copied().find(|&s| s != avoid).or(deals.first().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Board;
    use crate::solver::{Verdict, solve};

    #[test]
    fn parses_and_skips_junk() {
        let b = parse("# header\n1 easy 5\n3 hard 9\n1 easy 7\n\n2 easy 1\n1 classic 3\n1 medium x\n");
        assert_eq!(b[&(DrawMode::One, Difficulty::Easy)], vec![5, 7]);
        assert_eq!(b[&(DrawMode::Three, Difficulty::Hard)], vec![9]);
        assert_eq!(b.len(), 2);
    }

    #[test]
    fn bank_covers_every_level_with_distinct_deals() {
        for mode in [DrawMode::One, DrawMode::Three] {
            for level in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
                let d = deals(mode, level);
                assert!(d.len() >= 100, "{mode:?} {level:?}: only {} deals", d.len());
                let mut sorted = d.to_vec();
                sorted.sort_unstable();
                sorted.dedup();
                assert_eq!(sorted.len(), d.len(), "{mode:?} {level:?} has duplicates");
            }
            assert!(deals(mode, Difficulty::Classic).is_empty());
        }
    }

    /// Spot-check that banked deals really are winnable.
    #[test]
    fn banked_deals_are_winnable() {
        for mode in [DrawMode::One, DrawMode::Three] {
            for level in [Difficulty::Easy, Difficulty::Medium] {
                let seed = deals(mode, level)[0];
                let r = solve(&Board::deal(seed), mode, 4_000_000, None);
                assert_eq!(r.verdict, Verdict::Winnable, "{mode:?} {level:?} deal {seed}");
            }
        }
    }

    #[test]
    fn pick_avoids_the_last_deal() {
        let mut rng = SplitMix64::new(1);
        let d = deals(DrawMode::One, Difficulty::Easy);
        for _ in 0..50 {
            assert_ne!(pick(DrawMode::One, Difficulty::Easy, &mut rng, d[0]), Some(d[0]));
        }
        assert_eq!(pick(DrawMode::One, Difficulty::Classic, &mut rng, 0), None);
    }

    /// Unwinnable pool for every mode, with a spot-check that a sample
    /// really is unwinnable.
    #[test]
    fn unwinnable_pool_is_unwinnable() {
        for mode in [DrawMode::One, DrawMode::Three] {
            let pool = unwinnable_pool().get(&mode).expect("pool for every draw mode");
            assert!(pool.len() >= 50, "{mode:?}: only {}", pool.len());
            let r = solve(&Board::deal(pool[0]), mode, 2_000_000, None);
            assert_eq!(r.verdict, Verdict::Unwinnable, "{mode:?} deal {}", pool[0]);
        }
    }

    /// Builds data/unwinnable.txt: `cargo test --release generate_unwinnable_pool -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn generate_unwinnable_pool() {
        use crate::solver::solve_with;
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicU64, Ordering};
        const PER_MODE: usize = 100;
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let mut lines = vec!["# Deals proven unwinnable with and without unproven pruning: <draw 1|3> <deal number>".to_string()];
        for mode in [DrawMode::One, DrawMode::Three] {
            let found = Mutex::new(Vec::new());
            let next = AtomicU64::new(0);
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| loop {
                        if found.lock().unwrap().len() >= PER_MODE {
                            return;
                        }
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        let seed = 1 + SplitMix64::new(0x7A54_0000 + n).below(999_999_999);
                        let board = Board::deal(seed);
                        if solve(&board, mode, 4_000_000, None).verdict != Verdict::Unwinnable {
                            continue;
                        }
                        // Confirm without the pruning that is not formally proven.
                        if solve_with(&board, mode, 20_000_000, None, false).verdict == Verdict::Unwinnable {
                            let mut f = found.lock().unwrap();
                            if f.len() < PER_MODE {
                                f.push(seed);
                            }
                        }
                    });
                }
            });
            let mut seeds = found.into_inner().unwrap();
            seeds.sort_unstable();
            let draw = if mode == DrawMode::One { 1 } else { 3 };
            lines.extend(seeds.iter().map(|s| format!("{draw} {s}")));
            println!("{mode:?}: checked {} deals", next.load(Ordering::Relaxed));
        }
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/data/unwinnable.txt");
        std::fs::write(out, lines.join("\n") + "\n").unwrap();
        println!("wrote {out}");
    }
}
