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
    /// Rage quit: every card on the table blasts away from an impact point.
    Blast,
}

impl Style {
    /// The win celebrations (Blast is not one).
    pub const ALL: [Style; 3] = [Style::Cascade, Style::Fireworks, Style::Fountain];

    fn interval(self) -> f32 {
        match self {
            Style::Cascade => 0.16,
            Style::Fireworks => 0.06,
            Style::Fountain => 0.05,
            Style::Blast => 0.0,
        }
    }

    fn gravity(self) -> f32 {
        match self {
            Style::Cascade => 1400.0,
            Style::Fireworks => 900.0,
            Style::Fountain => 1300.0,
            Style::Blast => 1500.0,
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

/// How a rage quit throws the cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Throw {
    /// Everything blasts away from one point (the punch).
    Radial { impact: Pos2 },
    /// An arm sweeps across at `speed` points a second from `start_x`, in
    /// direction `dir` (+1 left to right, -1 right to left); each card goes
    /// when the arm reaches it.
    Sweep { start_x: f32, dir: f32, speed: f32 },
    /// A kick from below at `origin`: cards fly up and away.
    Kick { origin: Pos2 },
    /// The table flips up over its far edge (`top`, with `bottom` the near
    /// edge): cards are flung up, the nearest hardest.
    Flip { top: f32, bottom: f32, center_x: f32 },
    /// The table splits at `seam_x`; cards within `gap` of it fall in, the
    /// rest slide off their side.
    Chop { seam_x: f32, gap: f32 },
    /// A gust from `start_x` blowing `dir`: cards lift and drift like leaves
    /// as the wind front reaches them.
    Wind { start_x: f32, dir: f32, speed: f32 },
    /// A cat at `center`: swatted cards (given explicit early delays) fly off
    /// sideways; the rest are pushed out from under it when it sits at `sit`.
    Cat { center: Pos2, sit: f32 },
    /// A chainsaw cutting across at height `y`: its tip starts at `start_x`,
    /// waits `rev` seconds, then moves `dir` at `speed`. Cards go as the
    /// blade reaches them, up if above the cut, down if below.
    Saw { y: f32, start_x: f32, dir: f32, speed: f32, rev: f32 },
    /// Each card hops off when it is hit (explicit delays give the moment).
    Shot,
}

/// Where the rage-quit blast comes from and what it throws.
pub struct BlastSetup {
    /// Every card to throw: identity, whether it shows its face, center.
    pub cards: Vec<(CardKey, bool, Pos2)>,
    pub throw: Throw,
    /// Per-card launch times overriding the throw's own timing (the cat's
    /// swats).
    pub delays: Option<Vec<f32>>,
    pub card_size: Vec2,
    pub bounds: Rect,
    pub seed: u64,
}

struct Flyer {
    card: CardKey,
    face_up: bool,
    /// The foundation it leaves from, for win celebrations.
    foundation: Option<usize>,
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

/// Bits of felt and table knocked loose by the punch.
const DEBRIS_COLORS: [Color32; 4] = [
    Color32::from_rgb(20, 70, 44),
    Color32::from_rgb(31, 104, 66),
    Color32::from_rgb(92, 64, 40),
    Color32::from_rgb(12, 40, 26),
];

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
    throw: Throw,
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
                        face_up: true,
                        foundation: Some(f),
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
            throw: Throw::Radial { impact: Pos2::ZERO },
        };
        let centers: Vec<Pos2> = setup.foundations.iter().map(|(_, p)| *p).collect();
        let mid = centers.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / centers.len() as f32;
        c.burst(mid.to_pos2(), 160, 900.0, &CONFETTI_COLORS);
        c
    }

    /// Rage quit: cards nearest the impact go first and fastest.
    pub fn blast(setup: BlastSetup) -> Self {
        let mut c = Celebration {
            style: Style::Blast,
            last: Instant::now(),
            elapsed: 0.0,
            flyers: Vec::with_capacity(setup.cards.len()),
            stamps: VecDeque::new(),
            confetti: Vec::new(),
            bounds: setup.bounds,
            floor: setup.bounds.bottom(),
            card: setup.card_size,
            rng: SplitMix64::new(setup.seed),
            launched_per_foundation: [0; 4],
            throw: setup.throw,
        };
        for (i, (card, face_up, pos)) in setup.cards.into_iter().enumerate() {
            let jitter = c.range(0.0, 0.04);
            let delay = match setup.throw {
                Throw::Radial { impact } => pos.distance(impact) / 3000.0,
                Throw::Sweep { start_x, dir, speed } => ((pos.x - start_x) * dir).max(0.0) / speed,
                Throw::Kick { origin } => pos.distance(origin) / 5000.0,
                Throw::Flip { .. } | Throw::Chop { .. } => c.range(0.0, 0.12),
                Throw::Wind { start_x, dir, speed } => ((pos.x - start_x) * dir).max(0.0) / speed + c.range(0.0, 0.3),
                Throw::Cat { sit, .. } => sit + c.range(0.0, 0.25),
                Throw::Saw { start_x, dir, speed, rev, .. } => rev + ((pos.x - start_x) * dir).max(0.0) / speed,
                Throw::Shot => c.range(0.0, 1.5),
            } + jitter;
            let delay = setup.delays.as_ref().and_then(|d| d.get(i).copied()).unwrap_or(delay);
            c.flyers.push(Flyer {
                card,
                face_up,
                foundation: None,
                pos,
                vel: Vec2::ZERO,
                angle: 0.0,
                spin: 0.0,
                launch_at: delay,
                launched: false,
                done: false,
                age: 0.0,
                last_stamp: pos,
            });
        }
        match setup.throw {
            Throw::Radial { impact } => c.burst(impact, 90, 700.0, &DEBRIS_COLORS),
            Throw::Kick { origin } => c.burst(origin, 60, 900.0, &DEBRIS_COLORS),
            Throw::Sweep { .. }
            | Throw::Flip { .. }
            | Throw::Chop { .. }
            | Throw::Wind { .. }
            | Throw::Cat { .. }
            | Throw::Saw { .. }
            | Throw::Shot => {}
        }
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

    fn burst(&mut self, at: Pos2, n: usize, speed: f32, colors: &[Color32]) {
        for _ in 0..n {
            let a = self.range(-PI, 0.0);
            let s = self.range(0.25, 1.0) * speed;
            let color = colors[(self.rand() * colors.len() as f32) as usize % colors.len()];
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
            Style::Blast => match self.throw {
                Throw::Radial { impact } | Throw::Kick { origin: impact } => {
                    let kick = matches!(self.throw, Throw::Kick { .. });
                    let away = self.flyers[i].pos - impact;
                    let dir = if away.length() < 1.0 {
                        let a = self.range(-PI, 0.0);
                        vec2(a.cos(), a.sin())
                    } else {
                        away.normalized()
                    };
                    // Closer cards take more of the blow.
                    let punch = (1.0 - away.length() / 1500.0).clamp(0.4, 1.0);
                    let speed = self.range(900.0, 1700.0) * punch * if kick { 1.2 } else { 1.0 };
                    let lift = if kick { self.range(700.0, 1100.0) } else { self.range(250.0, 600.0) };
                    (dir * speed - vec2(0.0, lift), self.sign() * self.range(3.0, 12.0))
                }
                Throw::Sweep { dir, .. } => {
                    // Swept along with the arm, tumbling, a little upward.
                    let vx = dir * self.range(1000.0, 1700.0);
                    let vy = -self.range(150.0, 650.0);
                    (vec2(vx, vy), dir * self.range(4.0, 11.0))
                }
                Throw::Flip { top, bottom, center_x } => {
                    let p = self.flyers[i].pos;
                    // Nearer the lifted edge, the harder the fling.
                    let near = ((p.y - top) / (bottom - top).max(1.0)).clamp(0.0, 1.0);
                    let vy = -self.range(1100.0, 1700.0) * (0.55 + 0.45 * near);
                    let vx = (p.x - center_x) * 0.9 + self.range(-200.0, 200.0);
                    (vec2(vx, vy), self.sign() * self.range(4.0, 12.0))
                }
                Throw::Chop { seam_x, gap } => {
                    let dx = self.flyers[i].pos.x - seam_x;
                    if dx.abs() < gap {
                        // Into the gap: a nudge toward it, then gravity.
                        (vec2(-dx * 1.5, self.range(-80.0, 80.0)), self.sign() * self.range(2.0, 5.0))
                    } else {
                        let side = dx.signum();
                        (vec2(side * self.range(700.0, 1200.0), -self.range(80.0, 320.0)), side * self.range(2.0, 6.0))
                    }
                }
                Throw::Wind { dir, .. } => {
                    (vec2(dir * self.range(250.0, 550.0), -self.range(150.0, 450.0)), self.sign() * self.range(1.0, 4.0))
                }
                Throw::Saw { y, dir, .. } => {
                    let above = self.flyers[i].pos.y < y;
                    let vx = dir * self.range(150.0, 650.0);
                    let vy = if above { -self.range(600.0, 1100.0) } else { self.range(50.0, 350.0) };
                    (vec2(vx, vy), self.sign() * self.range(6.0, 14.0))
                }
                Throw::Shot => {
                    let vx = self.sign() * self.range(250.0, 900.0);
                    (vec2(vx, -self.range(500.0, 1000.0)), self.sign() * self.range(5.0, 13.0))
                }
                Throw::Cat { center, sit } => {
                    let p = self.flyers[i].pos;
                    if self.flyers[i].launch_at < sit - 0.05 {
                        // Swatted off sideways.
                        let side = if p.x < center.x { -1.0 } else { 1.0 };
                        (vec2(side * self.range(900.0, 1300.0), -self.range(300.0, 600.0)), side * self.range(5.0, 10.0))
                    } else {
                        // Pushed out from under the cat as it settles.
                        let away = (p - center).normalized();
                        let away = if away.is_finite() { away } else { vec2(1.0, 0.0) };
                        (away * self.range(450.0, 800.0) - vec2(0.0, self.range(50.0, 200.0)), self.sign() * self.range(1.0, 4.0))
                    }
                }
            },
        };
        let f = &mut self.flyers[i];
        f.launched = true;
        f.vel = vel;
        f.spin = spin;
        if let Some(found) = f.foundation {
            self.launched_per_foundation[found] += 1;
        }
        let at = f.pos;
        if self.style == Style::Fireworks {
            self.burst(at, 8, 500.0, &CONFETTI_COLORS);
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
        let wind = match self.throw {
            Throw::Wind { dir, .. } if self.style == Style::Blast => Some(dir),
            _ => None,
        };
        for f in self.flyers.iter_mut().filter(|f| f.launched && !f.done) {
            f.age += dt;
            if let Some(dir) = wind {
                // Leaves: light, pushed along, swaying up and down.
                let phase = f.card.0 as f32 * 1.7;
                f.vel.x += dir * 380.0 * dt;
                f.vel.y += (130.0 + (f.age * 4.5 + phase).sin() * 520.0) * dt;
                f.vel *= 1.0 - 0.6 * dt;
                f.spin += (f.age * 3.0 + phase).cos() * 2.0 * dt;
            } else {
                f.vel.y += g * dt;
            }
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
    /// `tex` maps a card and whether it is face up to its image.
    pub fn paint(&self, painter: &egui::Painter, offset: Vec2, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for &(card, pos) in &self.stamps {
            painter.image(tex(card, true), Rect::from_center_size(pos + offset, self.card), uv, Color32::WHITE);
        }
        for c in &self.confetti {
            let rot = Rot2::from_angle(c.angle);
            let h = c.size / 2.0;
            let pts = [vec2(-h.x, -h.y), vec2(h.x, -h.y), vec2(h.x, h.y), vec2(-h.x, h.y)]
                .map(|v| c.pos + offset + rot * v)
                .to_vec();
            painter.add(Shape::convex_polygon(pts, c.color, Stroke::NONE));
        }
        // A blast's cards stay put on the table until they are hit.
        if self.style == Style::Blast {
            for f in self.flyers.iter().filter(|f| !f.launched) {
                let rect = Rect::from_center_size(f.pos + offset, self.card);
                painter.image(tex(f.card, f.face_up), rect, uv, Color32::WHITE);
            }
        }
        for f in self.flyers.iter().filter(|f| f.launched && !f.done) {
            let center = f.pos + offset;
            let mut mesh = Mesh::with_texture(tex(f.card, f.face_up));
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
    fn blast_throws_every_card_away_from_the_impact() {
        let impact = pos2(600.0, 500.0);
        let cards: Vec<(CardKey, bool, Pos2)> = (0..20)
            .map(|i| ((1 + (i % 13) as u8, Suit::ALL[i % 4]), i % 2 == 0, pos2(300.0 + 30.0 * i as f32, 400.0)))
            .collect();
        let mut c = Celebration::blast(BlastSetup {
            cards: cards.clone(),
            throw: Throw::Radial { impact },
            delays: None,
            card_size: vec2(100.0, 140.0),
            bounds: Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0)),
            seed: 4,
        });
        for _ in 0..30 {
            c.last -= std::time::Duration::from_millis(16);
            c.step();
        }
        assert!(c.flyers.iter().all(|f| f.launched), "all cards go within half a second");
        for (f, (_, _, start)) in c.flyers.iter().zip(&cards) {
            let away = *start - impact;
            assert!(f.vel.x * away.x >= 0.0, "card at {start:?} flew toward the impact");
        }
        for _ in 0..(60 * 20) {
            c.last -= std::time::Duration::from_millis(16);
            c.step();
            if c.finished() {
                break;
            }
        }
        assert!(c.finished());
        assert!(c.flyers.iter().all(|f| f.done && f.age < 14.0), "every card leaves the screen");
        assert_eq!(c.launched_per_foundation, [0; 4]);
    }

    #[test]
    fn sweep_hits_cards_in_order_and_throws_them_its_way() {
        let cards: Vec<(CardKey, bool, Pos2)> =
            (0..10).map(|i| ((1 + i as u8, Suit::Spades), true, pos2(100.0 + 100.0 * i as f32, 300.0))).collect();
        for dir in [1.0, -1.0] {
            let start_x = if dir > 0.0 { 0.0 } else { 1200.0 };
            let c = Celebration::blast(BlastSetup {
                cards: cards.clone(),
                throw: Throw::Sweep { start_x, dir, speed: 2000.0 },
                delays: None,
                card_size: vec2(80.0, 112.0),
                bounds: Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0)),
                seed: 2,
            });
            let order: Vec<f32> = c.flyers.iter().map(|f| f.launch_at).collect();
            // Cards further along the sweep go later (allowing for jitter).
            let (first, last) = if dir > 0.0 { (order[0], order[9]) } else { (order[9], order[0]) };
            assert!(last > first + 0.3, "dir {dir}: {order:?}");
            let mut c = c;
            for _ in 0..60 {
                c.last -= std::time::Duration::from_millis(16);
                c.step();
            }
            assert!(c.flyers.iter().filter(|f| f.launched).all(|f| f.vel.x * dir > 0.0 || f.done));
        }
    }

    #[test]
    fn kick_sends_cards_upward() {
        let cards: Vec<(CardKey, bool, Pos2)> =
            (0..8).map(|i| ((1 + i as u8, Suit::Hearts), true, pos2(200.0 + 100.0 * i as f32, 400.0))).collect();
        let mut c = Celebration::blast(BlastSetup {
            cards,
            throw: Throw::Kick { origin: pos2(600.0, 880.0) },
            delays: None,
            card_size: vec2(80.0, 112.0),
            bounds: Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0)),
            seed: 3,
        });
        for _ in 0..12 {
            c.last -= std::time::Duration::from_millis(16);
            c.step();
        }
        assert!(c.flyers.iter().all(|f| f.launched));
        assert!(c.flyers.iter().all(|f| f.vel.y < 0.0), "kicked cards head up");
    }

    /// Every rage throw must clear the table and finish, or the result box
    /// would never appear.
    #[test]
    fn every_rage_throw_clears_the_table() {
        let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 900.0));
        let cards: Vec<(CardKey, bool, Pos2)> = (0..52)
            .map(|i| ((1 + (i % 13) as u8, Suit::ALL[i % 4]), i % 3 == 0, pos2(150.0 + 120.0 * (i % 7) as f32, 150.0 + 40.0 * (i / 7) as f32)))
            .collect();
        let mut cat_delays = vec![2.2; 52];
        cat_delays[0] = 0.95;
        cat_delays[1] = 1.35;
        let throws = [
            (Throw::Flip { top: 0.0, bottom: 900.0, center_x: 600.0 }, None),
            (Throw::Chop { seam_x: 600.0, gap: 120.0 }, None),
            (Throw::Wind { start_x: -100.0, dir: 1.0, speed: 900.0 }, None),
            (Throw::Wind { start_x: 1300.0, dir: -1.0, speed: 900.0 }, None),
            (Throw::Cat { center: pos2(600.0, 450.0), sit: 2.15 }, Some(cat_delays)),
            (Throw::Saw { y: 400.0, start_x: -100.0, dir: 1.0, speed: 650.0, rev: 0.45 }, None),
            (Throw::Saw { y: 400.0, start_x: 1300.0, dir: -1.0, speed: 650.0, rev: 0.45 }, None),
            (Throw::Shot, None),
            (Throw::Radial { impact: pos2(600.0, 450.0) }, None),
        ];
        for (throw, delays) in throws {
            let mut c = Celebration::blast(BlastSetup {
                cards: cards.clone(),
                throw,
                delays,
                card_size: vec2(80.0, 112.0),
                bounds,
                seed: 7,
            });
            for _ in 0..(60 * 25) {
                c.last -= std::time::Duration::from_millis(16);
                c.step();
                if c.finished() {
                    break;
                }
            }
            assert!(c.finished(), "{throw:?} never finished");
            assert!(c.flyers.iter().all(|f| f.done && f.age < 14.0), "{throw:?}: a card stayed on screen");
        }
    }

    #[test]
    fn cascade_leaves_trails_and_others_do_not() {
        assert!(!run(Style::Cascade).stamps.is_empty());
        assert!(run(Style::Fireworks).stamps.is_empty());
    }
}
