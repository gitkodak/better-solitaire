//! Card movement tweens.
//!
//! The app records where every card is on screen before an action, applies
//! the action, and starts a tween for each card whose position changed. That
//! one mechanism animates clicks, drops, draws, recycles, undo and dealing.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::Rect;

use crate::cards::{Card, Suit};

/// A card's identity on the table: its rank (with the copy number in the
/// high bits, for Spider's duplicate cards) and suit. Use `face_rank` to get
/// the rank back.
pub type CardKey = (u8, Suit);

pub fn key(c: Card) -> CardKey {
    (c.rank | (c.copy << 4), c.suit)
}

/// The rank shown on the card with this key.
pub fn face_rank(k: CardKey) -> u8 {
    k.0 & 0x0F
}

struct Tween {
    from: Rect,
    start: Instant,
    dur: Duration,
}

#[derive(Default)]
pub struct Tweens {
    map: HashMap<CardKey, Tween>,
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

impl Tweens {
    /// Starts moving `card` from `from` to wherever its layout places it.
    /// The card waits at `from` for `delay` first (used for dealing).
    pub fn start(&mut self, card: CardKey, from: Rect, dur: Duration, delay: Duration) {
        if dur.is_zero() {
            self.map.remove(&card);
            return;
        }
        self.map.insert(card, Tween { from, start: Instant::now() + delay, dur });
    }

    /// Where `card` is right now, if it is mid-flight toward `target`.
    pub fn current(&self, card: CardKey, target: Rect, now: Instant) -> Option<Rect> {
        let tw = self.map.get(&card)?;
        if now < tw.start {
            return Some(tw.from);
        }
        let t = (now - tw.start).as_secs_f32() / tw.dur.as_secs_f32();
        if t >= 1.0 {
            return None;
        }
        let e = ease_out_cubic(t);
        Some(Rect::from_min_max(
            tw.from.min.lerp(target.min, e),
            tw.from.max.lerp(target.max, e),
        ))
    }

    pub fn prune(&mut self, now: Instant) {
        self.map.retain(|_, tw| now < tw.start + tw.dur);
    }

    pub fn active(&self) -> bool {
        !self.map.is_empty()
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    #[test]
    fn tween_moves_from_start_to_target_then_ends() {
        let mut t = Tweens::default();
        let from = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 14.0));
        let to = Rect::from_min_size(pos2(100.0, 0.0), vec2(10.0, 14.0));
        let k = (1, Suit::Hearts);
        t.start(k, from, Duration::from_millis(100), Duration::ZERO);
        let now = Instant::now();
        let mid = t.current(k, to, now + Duration::from_millis(50)).unwrap();
        assert!(mid.min.x > 0.0 && mid.min.x < 100.0);
        assert!(t.current(k, to, now + Duration::from_millis(150)).is_none());
        t.prune(now + Duration::from_millis(150));
        assert!(!t.active());
    }

    #[test]
    fn zero_duration_is_instant() {
        let mut t = Tweens::default();
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 14.0));
        t.start((1, Suit::Hearts), r, Duration::ZERO, Duration::ZERO);
        assert!(!t.active());
    }

    #[test]
    fn delayed_tween_holds_at_start() {
        let mut t = Tweens::default();
        let from = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 14.0));
        let to = Rect::from_min_size(pos2(100.0, 0.0), vec2(10.0, 14.0));
        let k = (2, Suit::Clubs);
        t.start(k, from, Duration::from_millis(100), Duration::from_millis(500));
        assert_eq!(t.current(k, to, Instant::now()), Some(from));
    }
}
