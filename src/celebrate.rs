//! "You won" animations.
//!
//! Simulation runs in global screen coordinates (egui points), so the same
//! physics can be drawn inside the game window or on a transparent overlay
//! that covers the whole screen and lets the cards leave the window.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::time::Instant;

use eframe::egui::{
    self, Color32, Pos2, Rect, Shape, Stroke, TextureId, Vec2, emath::Rot2, epaint::Mesh, pos2,
    vec2,
};

use crate::anim::CardKey;
use crate::cards::SplitMix64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Cards bounce along the floor leaving a trail of copies.
    Cascade,
    /// Cards burst out of the foundations, spinning.
    Fireworks,
    /// Cards shoot straight up and rain back down.
    Fountain,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Cascade, Style::Fireworks, Style::Fountain];

    fn interval(self) -> f32 {
        match self {
            Style::Cascade => 0.16,
            Style::Fireworks => 0.06,
            Style::Fountain => 0.05,
        }
    }

    fn gravity(self) -> f32 {
        match self {
            Style::Cascade => 1400.0,
            Style::Fireworks => 900.0,
            Style::Fountain => 1300.0,
        }
    }
}

pub struct Setup {
    /// Each foundation's cards bottom to top, and the pile's center.
    pub foundations: [(Vec<CardKey>, Pos2); 4],
    pub card_size: Vec2,
    /// The region cards may fly through; they finish when they leave it.
    pub bounds: Rect,
    /// Where cascading cards bounce.
    pub floor: f32,
    pub seed: u64,
}

struct Flyer {
    card: CardKey,
    foundation: usize,
    pos: Pos2,
    vel: Vec2,
    angle: f32,
    spin: f32,
    launch_at: f32,
    launched: bool,
    done: bool,
    age: f32,
    last_stamp: Pos2,
}

struct Confetti {
    pos: Pos2,
    vel: Vec2,
    angle: f32,
    spin: f32,
    color: Color32,
    size: Vec2,
    life: f32,
}

const CONFETTI_COLORS: [Color32; 6] = [
    Color32::from_rgb(244, 67, 54),
    Color32::from_rgb(255, 193, 7),
    Color32::from_rgb(76, 175, 80),
    Color32::from_rgb(33, 150, 243),
    Color32::from_rgb(156, 39, 176),
    Color32::from_rgb(255, 255, 255),
];
const MAX_STAMPS: usize = 2500;
const MAX_SECONDS: f32 = 25.0;

pub struct Celebration {
    pub style: Style,
    last: Instant,
    elapsed: f32,
    flyers: Vec<Flyer>,
    stamps: VecDeque<(CardKey, Pos2)>,
    confetti: Vec<Confetti>,
    bounds: Rect,
    floor: f32,
    card: Vec2,
    rng: SplitMix64,
    launched_per_foundation: [usize; 4],
}

impl Celebration {
    pub fn new(style: Style, setup: Setup) -> Self {
        let mut flyers = Vec::with_capacity(52);
        // Round-robin from the top: every king, then every queen, ...
        for depth in 0..13 {
            for (f, (cards, center)) in setup.foundations.iter().enumerate() {
                if let Some(&card) = cards.len().checked_sub(depth + 1).and_then(|i| cards.get(i)) {
                    flyers.push(Flyer {
                        card,
                        foundation: f,
                        pos: *center,
                        vel: Vec2::ZERO,
                        angle: 0.0,
                        spin: 0.0,
                        launch_at: flyers.len() as f32 * style.interval(),
                        launched: false,
                        done: false,
                        age: 0.0,
                        last_stamp: *center,
                    });
                }
            }
        }
        let mut c = Celebration {
            style,
            last: Instant::now(),
            elapsed: 0.0,
            flyers,
            stamps: VecDeque::new(),
            confetti: Vec::new(),
            bounds: setup.bounds,
            floor: setup.floor,
            card: setup.card_size,
            rng: SplitMix64::new(setup.seed),
            launched_per_foundation: [0; 4],
        };
        let centers: Vec<Pos2> = setup.foundations.iter().map(|(_, p)| *p).collect();
        let mid = centers.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / centers.len() as f32;
        c.burst(mid.to_pos2(), 160, 900.0);
        c
    }

    fn rand(&mut self) -> f32 {
        (self.rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.rand()
    }

    fn sign(&mut self) -> f32 {
        if self.rand() < 0.5 { -1.0 } else { 1.0 }
    }

    fn burst(&mut self, at: Pos2, n: usize, speed: f32) {
        for _ in 0..n {
            let a = self.range(-PI, 0.0);
            let s = self.range(0.25, 1.0) * speed;
            let color = CONFETTI_COLORS[(self.rand() * CONFETTI_COLORS.len() as f32) as usize % CONFETTI_COLORS.len()];
            let w = self.range(5.0, 10.0);
            let piece = Confetti {
                pos: at,
                vel: vec2(a.cos(), a.sin()) * s,
                angle: self.range(0.0, PI),
                spin: self.range(-10.0, 10.0),
                color,
                size: vec2(w, w * 0.45),
                life: self.range(2.5, 5.0),
            };
            self.confetti.push(piece);
        }
    }

    fn launch(&mut self, i: usize) {
        let (vel, spin) = match self.style {
            Style::Cascade => {
                let vx = self.sign() * self.range(140.0, 420.0);
                (vec2(vx, -self.range(0.0, 380.0)), 0.0)
            }
            Style::Fireworks => {
                let a = self.range(-PI * 0.95, -PI * 0.05);
                let s = self.range(700.0, 1500.0);
                (vec2(a.cos(), a.sin()) * s, self.sign() * self.range(2.0, 8.0))
            }
            Style::Fountain => {
                let vx = self.range(-260.0, 260.0);
                (vec2(vx, -self.range(1100.0, 1700.0)), self.sign() * self.range(1.0, 5.0))
            }
        };
        let f = &mut self.flyers[i];
        f.launched = true;
        f.vel = vel;
        f.spin = spin;
        self.launched_per_foundation[f.foundation] += 1;
        let at = f.pos;
        if self.style == Style::Fireworks {
            self.burst(at, 8, 500.0);
        }
    }

    pub fn step(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(1.0 / 30.0);
        self.last = now;
        self.elapsed += dt;

        for i in 0..self.flyers.len() {
            if !self.flyers[i].launched && self.elapsed >= self.flyers[i].launch_at {
                self.launch(i);
            }
        }

        let (g, half, bounds, floor) = (self.style.gravity(), self.card / 2.0, self.bounds, self.floor);
        let stamp_gap = self.card.x * 0.22;
        for f in self.flyers.iter_mut().filter(|f| f.launched && !f.done) {
            f.age += dt;
            f.vel.y += g * dt;
            f.pos += f.vel * dt;
            f.angle += f.spin * dt;
            if self.style == Style::Cascade && f.pos.y + half.y > floor {
                f.pos.y = floor - half.y;
                f.vel.y = -f.vel.y * 0.78;
            }
            if self.style == Style::Cascade && f.pos.distance(f.last_stamp) >= stamp_gap {
                self.stamps.push_back((f.card, f.pos));
                f.last_stamp = f.pos;
                if self.stamps.len() > MAX_STAMPS {
                    self.stamps.pop_front();
                }
            }
            let gone = f.pos.x + half.x < bounds.left()
                || f.pos.x - half.x > bounds.right()
                || f.pos.y - half.y > bounds.bottom();
            if gone || f.age > 14.0 {
                f.done = true;
            }
        }

        for c in &mut self.confetti {
            c.vel.y += 500.0 * dt;
            c.vel *= 0.985;
            c.pos += c.vel * dt;
            c.angle += c.spin * dt;
            c.life -= dt;
        }
        self.confetti.retain(|c| c.life > 0.0 && c.pos.y < bounds.bottom());
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// How many cards have left foundation `f` so far.
    pub fn launched_from(&self, f: usize) -> usize {
        self.launched_per_foundation[f]
    }

    pub fn finished(&self) -> bool {
        self.elapsed > MAX_SECONDS
            || (self.elapsed > 0.5 && self.flyers.iter().all(|f| f.done) && self.confetti.is_empty())
    }

    /// `offset` converts global coordinates to the painter's.
    pub fn paint(&self, painter: &egui::Painter, offset: Vec2, tex: &mut dyn FnMut(CardKey) -> TextureId) {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for &(card, pos) in &self.stamps {
            painter.image(tex(card), Rect::from_center_size(pos + offset, self.card), uv, Color32::WHITE);
        }
        for c in &self.confetti {
            let rot = Rot2::from_angle(c.angle);
            let h = c.size / 2.0;
            let pts = [vec2(-h.x, -h.y), vec2(h.x, -h.y), vec2(h.x, h.y), vec2(-h.x, h.y)]
                .map(|v| c.pos + offset + rot * v)
                .to_vec();
            painter.add(Shape::convex_polygon(pts, c.color, Stroke::NONE));
        }
        for f in self.flyers.iter().filter(|f| f.launched && !f.done) {
            let center = f.pos + offset;
            let mut mesh = Mesh::with_texture(tex(f.card));
            mesh.add_rect_with_uv(Rect::from_center_size(center, self.card), uv, Color32::WHITE);
            if f.angle != 0.0 {
                mesh.rotate(Rot2::from_angle(f.angle), center);
            }
            painter.add(Shape::mesh(mesh));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Suit;

    fn setup() -> Setup {
        let pile = |s: Suit, x: f32| ((1..=13).map(|r| (r, s)).collect(), pos2(x, 100.0));
        Setup {
            foundations: [
                pile(Suit::Clubs, 400.0),
                pile(Suit::Diamonds, 500.0),
                pile(Suit::Hearts, 600.0),
                pile(Suit::Spades, 700.0),
            ],
            card_size: vec2(100.0, 140.0),
            bounds: Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0)),
            floor: 890.0,
            seed: 9,
        }
    }

    /// Drives the simulation with a fake clock until it ends.
    fn run(style: Style) -> Celebration {
        let mut c = Celebration::new(style, setup());
        for _ in 0..(60 * 30) {
            c.last -= std::time::Duration::from_millis(16);
            c.step();
            if c.finished() {
                break;
            }
        }
        c
    }

    #[test]
    fn kings_launch_first() {
        let c = Celebration::new(Style::Cascade, setup());
        assert!(c.flyers[..4].iter().all(|f| f.card.0 == 13));
        assert!(c.flyers[48..].iter().all(|f| f.card.0 == 1));
    }

    #[test]
    fn every_style_launches_all_cards_and_finishes() {
        for style in Style::ALL {
            let c = run(style);
            assert!(c.finished(), "{style:?} never finished");
            assert!(c.elapsed < MAX_SECONDS, "{style:?} hit the safety timeout");
            assert_eq!(c.launched_per_foundation, [13; 4], "{style:?}");
            assert!(c.flyers.iter().all(|f| f.done));
            assert!(
                c.flyers.iter().all(|f| f.age < 14.0),
                "{style:?}: a card hit the age cap instead of leaving the screen"
            );
        }
    }

    #[test]
    fn cascade_leaves_trails_and_others_do_not() {
        assert!(!run(Style::Cascade).stamps.is_empty());
        assert!(run(Style::Fireworks).stamps.is_empty());
    }
}
