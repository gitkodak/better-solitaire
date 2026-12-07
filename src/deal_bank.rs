//! The graded deal bank (data/deals.txt, built into the app) so a new Easy,
//! Medium or Hard game starts instantly. Regenerate it with the
//! `generate_deal_bank` ignored test in difficulty.rs.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::cards::SplitMix64;
use crate::difficulty::Difficulty;
use crate::game::DrawMode;

const BANK_TEXT: &str = include_str!("../data/deals.txt");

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

pub fn deals(mode: DrawMode, level: Difficulty) -> &'static [u64] {
    bank().get(&(mode, level)).map(Vec::as_slice).unwrap_or(&[])
}

/// A deal number of this level, avoiding `avoid` (the deal just played)
/// when there is a choice. None for Classic or an empty bank.
pub fn pick(mode: DrawMode, level: Difficulty, rng: &mut SplitMix64, avoid: u64) -> Option<u64> {
    let deals = deals(mode, level);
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
}
