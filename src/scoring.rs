//! Scoring, modeled on classic Windows Solitaire "standard" scoring.
//!
//! Play earns points; elapsed time costs 2 points per 10 seconds; finishing
//! earns a time bonus. The displayed score is never negative.

use crate::game::{DrawMode, MoveOutcome, PileId};

pub const WASTE_TO_TABLEAU: i32 = 5;
pub const TO_FOUNDATION: i32 = 10;
pub const REVEAL_CARD: i32 = 5;
pub const FOUNDATION_TO_TABLEAU: i32 = -15;

pub fn move_points(m: &MoveOutcome) -> i32 {
    let base = match (m.from, m.to) {
        (PileId::Waste, PileId::Tableau(_)) => WASTE_TO_TABLEAU,
        (PileId::Waste | PileId::Tableau(_), PileId::Foundation(_)) => TO_FOUNDATION,
        (PileId::Foundation(_), PileId::Tableau(_)) => FOUNDATION_TO_TABLEAU,
        _ => 0,
    };
    base + if m.revealed { REVEAL_CARD } else { 0 }
}

/// Turning the waste back over is expensive in draw-one, where it is easy.
pub fn recycle_points(mode: DrawMode) -> i32 {
    match mode {
        DrawMode::One => -100,
        DrawMode::Three => -20,
    }
}

pub fn time_penalty(secs: u64) -> i32 {
    (2 * (secs / 10)).min(i32::MAX as u64) as i32
}

/// Paid only for wins that took at least 30 seconds, as in the original.
pub fn win_bonus(secs: u64) -> i32 {
    if secs >= 30 { (700_000 / secs) as i32 } else { 0 }
}

pub fn display_score(play_points: i32, secs: u64, won: bool) -> i32 {
    let base = (play_points - time_penalty(secs)).max(0);
    if won { base + win_bonus(secs) } else { base }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_penalty_and_bonus() {
        assert_eq!(display_score(100, 9, false), 100);
        assert_eq!(display_score(100, 10, false), 98);
        assert_eq!(display_score(10, 1000, false), 0, "never negative");
        assert_eq!(display_score(500, 100, true), 500 - 20 + 7000);
        assert_eq!(display_score(500, 20, true), 496, "no bonus under 30s");
    }
}
