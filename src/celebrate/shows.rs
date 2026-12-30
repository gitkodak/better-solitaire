//! The bigger win shows: fireworks with real rockets, champagne, dominoes,
//! balloons, the dog's victory lap, liftoff, the disco and the house of
//! cards. Each sets itself up, may move cards by script (`pose`), keeps its
//! props moving (`step_show`) and draws them (`paint_back`, `paint_front`).

use std::f32::consts::{PI, TAU};

use eframe::egui::{self, Color32, Pos2, Shape, Stroke, Vec2, emath::Rot2, pos2, vec2};

use super::{CONFETTI_COLORS, Celebration, Confetti, Flyer, Style};
use crate::rage;

/// A firework rocket carrying a few cards up to where it bursts.
pub(super) struct Rocket {
    at: f32,
    pos: Pos2,
    vel: Vec2,
    color: Color32,
    cards: Vec<usize>,
    started: bool,
    done: bool,
}

const STAR_COLORS: [Color32; 6] = [
    Color32::from_rgb(255, 90, 90),
    Color32::from_rgb(255, 210, 80),
    Color32::from_rgb(120, 220, 255),
    Color32::from_rgb(170, 255, 140),
    Color32::from_rgb(230, 140, 255),
    Color32::from_rgb(255, 255, 255),
];
const BALLOON_COLORS: [Color32; 6] = [
    Color32::from_rgb(235, 64, 64),
    Color32::from_rgb(64, 140, 235),
    Color32::from_rgb(250, 200, 50),
    Color32::from_rgb(90, 200, 110),
    Color32::from_rgb(200, 100, 220),
    Color32::from_rgb(255, 140, 60),
];

// Champagne timeline.
const SHAKE: f32 = 0.9;
const POP: f32 = 1.0;
// Dominoes.
const DOMINO_TRAVEL: f32 = 0.35;
const DOMINO_GAP: f32 = 0.06;
const DOMINO_FALL: f32 = 0.18;
// Disco.
const DANCE: f32 = 3.6;
// The house of cards.
const HOUSE_LEAN: f32 = 0.32;
const HOUSE_TRAVEL: f32 = 0.45;
// Liftoff.
const LIFT_AT: f32 = 0.9;
const LIFT_STAGGER: f32 = 0.35;
const LIFT_ACCEL: f32 = 700.0;

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn ellipse(center: Pos2, rx: f32, ry: f32, angle: f32) -> Vec<Pos2> {
    let rot = Rot2::from_angle(angle);
    (0..24)
        .map(|i| {
            let a = i as f32 / 24.0 * TAU;
            center + rot * vec2(a.cos() * rx, a.sin() * ry)
        })
        .collect()
}

impl Celebration {
    fn spark(&mut self, at: Pos2, vel: Vec2, color: Color32, size: f32, life: f32) {
        self.confetti.push(Confetti { pos: at, vel, angle: 0.0, spin: 0.0, color, size: vec2(size, size), life, round: true });
    }

    fn count(&self) -> usize {
        self.flyers.len()
    }

    // -----------------------------------------------------------------
    // Setting up

    pub(super) fn set_up_show(&mut self) {
        let n = self.count();
        match self.style {
            Style::Fireworks => {
                // Four cards to a rocket, one every so often, and the last
                // three go up together for the finale.
                let groups: Vec<Vec<usize>> = (0..n).collect::<Vec<_>>().chunks(4).map(<[usize]>::to_vec).collect();
                let last = groups.len().saturating_sub(3);
                for (r, cards) in groups.into_iter().enumerate() {
                    let at = 0.2 + r.min(last) as f32 * 0.42;
                    // Up from the bottom of the table, bursting in its upper
                    // part.
                    let from = pos2(self.stage.left() + self.stage.width() * self.range(0.15, 0.85), self.stage.bottom());
                    let burst_y = self.stage.top() + self.stage.height() * self.range(0.12, 0.4);
                    let speed = (2.0 * 650.0 * (from.y - burst_y).max(100.0)).sqrt();
                    let vel = vec2(self.range(-90.0, 90.0), -speed);
                    let color = STAR_COLORS[r % STAR_COLORS.len()];
                    for &i in &cards {
                        self.flyers[i].launch_at = f32::INFINITY;
                    }
                    self.rockets.push(Rocket { at, pos: from, vel, color, cards, started: false, done: false });
                }
            }
            Style::Champagne => {
                for (i, f) in self.flyers.iter_mut().enumerate() {
                    f.launch_at = POP + 0.05 + i as f32 * 0.03;
                }
            }
            Style::Liftoff => {
                // Each pile leaves with its rocket, the cards tumbling out
                // of the exhaust.
                let mut seen = [0usize; 4];
                for f in &mut self.flyers {
                    let p = f.foundation.unwrap_or(0);
                    f.launch_at = LIFT_AT + p as f32 * LIFT_STAGGER + 0.15 + seen[p] as f32 * 0.05;
                    seen[p] += 1;
                }
            }
            Style::CardHouse => {
                // Cards beyond what the house needs wait for the collapse.
                let need = house_need(house_levels(n));
                let collapse = self.house_collapse();
                for (i, f) in self.flyers.iter_mut().enumerate() {
                    f.launch_at = if i < need { 0.2 + i as f32 * 0.09 } else { collapse };
                }
            }
            _ => {}
        }
    }

    /// Launch velocity (and, for some, where it leaves from).
    pub(super) fn launch_show(&mut self, i: usize) -> (Vec2, f32) {
        let t = self.elapsed;
        match self.style {
            Style::Champagne => {
                self.flyers[i].pos = self.mouth(t);
                let a = -PI / 2.0 + self.range(-0.45, 0.45);
                let s = self.range(900.0, 1400.0);
                (vec2(a.cos(), a.sin()) * s, self.sign() * self.range(2.0, 7.0))
            }
            // Scripted down to the bottom of the table first (see `pose`).
            Style::Balloons => (Vec2::ZERO, 0.0),
            Style::DogLap => {
                let (body, facing) = self.dog_at(t);
                self.flyers[i].pos = body - vec2(0.0, self.card.y * 0.2);
                (vec2(-facing * self.range(100.0, 350.0), -self.range(350.0, 650.0)), self.sign() * self.range(3.0, 9.0))
            }
            Style::Liftoff => {
                let p = self.flyers[i].foundation.unwrap_or(0);
                self.flyers[i].pos = self.exhaust(p, t);
                (vec2(self.range(-260.0, 260.0), self.range(80.0, 300.0)), self.sign() * self.range(2.0, 8.0))
            }
            Style::CardHouse if self.elapsed >= self.house_collapse() - 0.01 && i >= house_need(house_levels(self.count())) => {
                // The spares shoot up as the house comes down.
                (vec2(self.range(-300.0, 300.0), -self.range(700.0, 1100.0)), self.sign() * self.range(2.0, 8.0))
            }
            // Scripted, or carried by a rocket: no velocity of their own.
            _ => (Vec2::ZERO, 0.0),
        }
    }

    /// Does card `i` follow a script when it launches? (The house of cards'
    /// spares do not: they just shoot up when it falls.)
    pub(super) fn follows_script(&self, i: usize) -> bool {
        self.style.scripted() && !(self.style == Style::CardHouse && i >= house_need(house_levels(self.count())))
    }

    /// When a scripted card's script ends: how it leaves.
    pub(super) fn free_kick(&mut self, _i: usize) -> (Vec2, f32) {
        match self.style {
            Style::CardHouse => (vec2(self.range(-140.0, 140.0), self.range(-80.0, 40.0)), self.sign() * self.range(1.0, 4.0)),
            Style::Disco => {
                let a = self.range(-PI * 0.9, -PI * 0.1);
                (vec2(a.cos(), a.sin()) * self.range(600.0, 1000.0), self.sign() * self.range(3.0, 8.0))
            }
            Style::Balloons => (vec2(self.range(-30.0, 30.0), -self.range(60.0, 120.0)), 0.0),
            _ => (vec2(self.range(-180.0, 180.0), -self.range(250.0, 550.0)), self.sign() * self.range(2.0, 6.0)),
        }
    }

    /// When the props are done (so the show does not end under them).
    pub(super) fn show_end(&self) -> f32 {
        let n = self.count() as f32;
        match self.style {
            Style::Fireworks => self.rockets.iter().map(|r| r.at).fold(0.0, f32::max) + 1.0,
            Style::DogLap => self.dog_run_end() + 0.9,
            Style::Liftoff => LIFT_AT + 3.0 * LIFT_STAGGER + 2.5,
            Style::Champagne => POP + n * 0.03 + 0.8,
            _ => 0.0,
        }
    }

    // -----------------------------------------------------------------
    // Moving the props

    pub(super) fn step_show(&mut self, dt: f32) {
        let t = self.elapsed;
        match self.style {
            Style::Fireworks => {
                for r in 0..self.rockets.len() {
                    if self.rockets[r].done || t < self.rockets[r].at {
                        continue;
                    }
                    if !self.rockets[r].started {
                        self.rockets[r].started = true;
                        for k in 0..self.rockets[r].cards.len() {
                            let i = self.rockets[r].cards[k];
                            if let Some(f) = self.flyers[i].foundation {
                                self.launched_per_foundation[f] += 1;
                            }
                        }
                    }
                    let (pos, vel) = {
                        let rk = &mut self.rockets[r];
                        rk.vel.y += 650.0 * dt;
                        rk.pos += rk.vel * dt;
                        (rk.pos, rk.vel)
                    };
                    // A trail of sparks.
                    for _ in 0..2 {
                        let v = vec2(self.range(-40.0, 40.0), self.range(40.0, 140.0));
                        let life = self.range(0.25, 0.45);
                        self.spark(pos, v, Color32::from_rgb(255, 200, 110), 3.0, life);
                    }
                    if vel.y > -40.0 {
                        // Bang: a star of sparks, and the cards fly out.
                        let color = self.rockets[r].color;
                        for k in 0..110 {
                            let a = k as f32 / 110.0 * TAU + self.range(-0.05, 0.05);
                            let s = self.range(200.0, 560.0);
                            let c = if k % 5 == 0 { Color32::WHITE } else { color };
                            let (size, life) = (self.range(5.0, 9.0), self.range(1.2, 2.0));
                            self.spark(pos, vec2(a.cos(), a.sin()) * s, c, size, life);
                        }
                        let cards = self.rockets[r].cards.clone();
                        for (k, &i) in cards.iter().enumerate() {
                            let a = k as f32 / cards.len() as f32 * TAU + self.range(0.0, 1.0);
                            let s = self.range(350.0, 650.0);
                            let spin = self.sign() * self.range(3.0, 9.0);
                            let f = &mut self.flyers[i];
                            f.pos = pos;
                            f.vel = vec2(a.cos(), a.sin()) * s - vec2(0.0, 120.0);
                            f.spin = spin;
                            f.launched = true;
                        }
                        self.rockets[r].done = true;
                    }
                }
            }
            Style::Champagne => {
                let last = POP + self.count() as f32 * 0.03 + 0.25;
                if (POP - 0.05..last).contains(&t) {
                    // Foam pouring out of the neck.
                    let mouth = self.mouth(t);
                    for _ in 0..3 {
                        let a = -PI / 2.0 + self.range(-0.6, 0.6);
                        let v = vec2(a.cos(), a.sin()) * self.range(250.0, 700.0);
                        let c = if self.rand() < 0.5 { Color32::from_rgb(255, 250, 235) } else { Color32::from_rgb(250, 228, 160) };
                        let (size, life) = (self.range(5.0, 11.0), self.range(0.5, 0.9));
                        self.spark(mouth, v, c, size, life);
                    }
                }
            }
            Style::DogLap => {
                if t < self.dog_run_end() && self.rand() < 0.6 {
                    let (body, _) = self.dog_at(t);
                    let c = CONFETTI_COLORS[(self.rand() * 6.0) as usize % 6];
                    let v = vec2(self.range(-120.0, 120.0), -self.range(80.0, 260.0));
                    let spin = self.range(-8.0, 8.0);
                    self.confetti.push(Confetti { pos: body, vel: v, angle: 0.0, spin, color: c, size: vec2(8.0, 4.0), life: 1.2, round: false });
                }
            }
            Style::Liftoff => {
                for p in 0..4 {
                    let t0 = LIFT_AT + p as f32 * LIFT_STAGGER;
                    if t < t0 - 0.5 || t > t0 + 2.0 {
                        continue;
                    }
                    // Smoke building at the pad, then the exhaust.
                    let ex = self.exhaust(p, t);
                    let up = t >= t0;
                    for _ in 0..if up { 3 } else { 1 } {
                        let v = vec2(self.range(-160.0, 160.0), if up { self.range(60.0, 260.0) } else { self.range(-40.0, 20.0) });
                        let grey = self.range(150.0, 220.0) as u8;
                        let (size, life) = (self.range(8.0, 18.0), self.range(0.5, 1.1));
                        self.spark(ex, v, Color32::from_rgb(grey, grey, grey), size, life);
                    }
                }
            }
            Style::Dominoes => {
                // A shower of confetti as the last one goes down.
                let end = self.domino_end();
                if t >= end && t - dt < end {
                    let last = self.domino_spot(self.count().saturating_sub(1));
                    self.burst(last, 120, 800.0, &CONFETTI_COLORS);
                }
            }
            Style::CardHouse => {
                let c = self.house_collapse();
                if t >= c && t - dt < c {
                    let top = self.stage.center_bottom() - vec2(0.0, self.stage.height() * 0.4);
                    self.burst(top, 60, 600.0, &CONFETTI_COLORS);
                }
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------
    // Scripts

    /// Where scripted card `i` is now: centre, angle, scale. None once its
    /// script is over.
    pub(super) fn pose(&self, i: usize) -> Option<(Pos2, f32, f32)> {
        let t = self.elapsed;
        let f = &self.flyers[i];
        let since = t - f.launch_at;
        match self.style {
            Style::Dominoes => {
                let (w, h) = (self.card.x, self.card.y);
                let spot = self.domino_spot(i);
                if since < DOMINO_TRAVEL {
                    let e = ease_out(since / DOMINO_TRAVEL);
                    let mid = f.origin.lerp(spot, 0.5) - vec2(0.0, h * 1.2);
                    let p = f.origin.lerp(mid, e).lerp(mid.lerp(spot, e), e);
                    return Some((p, (1.0 - e) * 2.0, 1.0));
                }
                if t > self.domino_end() + 0.6 {
                    return None;
                }
                // Toppling to the right, about the bottom right corner, until
                // it rests on the next one (the last one falls flat).
                let start = self.domino_wave() + i as f32 * DOMINO_GAP;
                let k = ((t - start) / DOMINO_FALL).clamp(0.0, 1.0);
                let last = i + 1 == self.count();
                // (Leaning further than real dominoes would, so the wave
                // reads when they stand close together.)
                let rest = if last { PI / 2.0 } else { (self.domino_spacing() / h).min(1.0).asin().max(1.05) };
                let a = rest * k * k;
                let pivot = spot + vec2(w / 2.0, h / 2.0);
                Some((pivot + Rot2::from_angle(a) * vec2(-w / 2.0, -h / 2.0), a, 1.0))
            }
            Style::Balloons => {
                // Drift down to a spot along the bottom while the balloon
                // fills, then float (physics takes over).
                const DRIFT: f32 = 0.7;
                if since >= DRIFT {
                    return None;
                }
                let spot = pos2(
                    self.stage.left() + self.stage.width() * (0.08 + 0.84 * (i as f32 * 0.618_034).fract()),
                    self.stage.bottom() - self.card.y * 0.6,
                );
                Some((f.origin.lerp(spot, smoothstep(since / DRIFT)), 0.0, 1.0))
            }
            Style::Disco => {
                let spot = self.disco_spot(i);
                if since < 0.5 {
                    let e = ease_out(since / 0.5);
                    return Some((f.origin.lerp(spot, e), (1.0 - e) * 3.0, 1.0));
                }
                if t > self.disco_end() {
                    return None;
                }
                let beat = t * 6.5;
                let col = f.depth as f32;
                let row = f.foundation.unwrap_or(0) as f32;
                let sway = vec2((beat + col * 0.6).sin() * self.card.x * 0.12, -(beat + row).sin().abs() * self.card.y * 0.12);
                Some((spot + sway, (beat + col).sin() * 0.15, 1.0))
            }
            Style::CardHouse => {
                let n = self.count();
                let levels = house_levels(n);
                if i >= house_need(levels) {
                    return None;
                }
                let (target, angle, scale) = self.house_place(i, levels);
                if since < HOUSE_TRAVEL {
                    let e = ease_out(since / HOUSE_TRAVEL);
                    let mid = f.origin.lerp(target, 0.5) - vec2(0.0, self.card.y);
                    let p = f.origin.lerp(mid, e).lerp(mid.lerp(target, e), e);
                    return Some((p, angle * e, 1.0 + (scale - 1.0) * e));
                }
                let collapse = self.house_collapse();
                if t >= collapse {
                    return None;
                }
                // A nervous wobble just before it goes.
                let wobble = smoothstep((t - collapse + 0.6) / 0.6) * (t * 31.0 + i as f32).sin() * 0.04;
                Some((target, angle + wobble, scale))
            }
            _ => None,
        }
    }

    // Dominoes ----------------------------------------------------------

    fn domino_spacing(&self) -> f32 {
        let span = self.stage.width() - self.card.x * 1.6;
        (span / self.count().saturating_sub(1).max(1) as f32).min(self.card.x * 0.45)
    }

    /// Where domino `i` stands (its centre).
    fn domino_spot(&self, i: usize) -> Pos2 {
        let spacing = self.domino_spacing();
        let line = spacing * self.count().saturating_sub(1) as f32;
        let x0 = self.stage.center().x - line / 2.0;
        pos2(x0 + i as f32 * spacing, self.stage.bottom() - self.card.y * 0.6)
    }

    fn domino_wave(&self) -> f32 {
        self.count() as f32 * self.style.interval() + DOMINO_TRAVEL + 0.5
    }

    fn domino_end(&self) -> f32 {
        self.domino_wave() + self.count() as f32 * DOMINO_GAP + DOMINO_FALL
    }

    // Disco ------------------------------------------------------------

    fn disco_spot(&self, i: usize) -> Pos2 {
        let f = &self.flyers[i];
        let cols = self.flyers.iter().map(|x| x.depth + 1).max().unwrap_or(1) as f32;
        let dx = (self.stage.width() * 0.92 / cols).min(self.card.x * 1.08);
        let dy = (self.stage.height() * 0.55 / 4.0).min(self.card.y * 0.62);
        let left = self.stage.center().x - dx * (cols - 1.0) / 2.0;
        let top = self.stage.top() + self.stage.height() * 0.22;
        pos2(left + f.depth as f32 * dx, top + f.foundation.unwrap_or(0) as f32 * dy)
    }

    fn disco_end(&self) -> f32 {
        self.count() as f32 * self.style.interval() + 0.5 + DANCE
    }

    // House of cards -----------------------------------------------------

    /// Where house card `i` (of a house `levels` high) goes, its angle, and
    /// how much the whole house is scaled down to fit.
    fn house_place(&self, i: usize, levels: usize) -> (Pos2, f32, f32) {
        let (w, h) = (self.card.x, self.card.y);
        let lean_h = h * HOUSE_LEAN.cos();
        let tall = levels as f32 * lean_h + (levels - 1) as f32 * w;
        let s = (self.stage.height() * 0.8 / tall).min(1.0);
        let dx = h * s * 0.85;
        let floor_y = self.stage.bottom() - h * 0.05;
        let cx = self.stage.center().x;
        // Walk the build order: each level's leaning pairs, then the flat
        // cards laid on top of them.
        let mut k = 0;
        for level in 0..levels {
            let pairs = levels - level;
            let base_y = floor_y - level as f32 * (lean_h + w) * s;
            let top_y = base_y - lean_h * s;
            let pair_x = |j: usize| cx + (j as f32 - (pairs - 1) as f32 / 2.0) * dx;
            for j in 0..pairs {
                for side in [-1.0f32, 1.0] {
                    if k == i {
                        // Tops meeting at the pair's peak.
                        let bottom = pos2(pair_x(j) + side * h * s * HOUSE_LEAN.sin(), base_y);
                        let angle = -side * HOUSE_LEAN;
                        return (bottom + Rot2::from_angle(angle) * vec2(0.0, -h * s / 2.0), angle, s);
                    }
                    k += 1;
                }
            }
            if level + 1 < levels {
                for j in 0..pairs - 1 {
                    if k == i {
                        let x = (pair_x(j) + pair_x(j + 1)) / 2.0;
                        return (pos2(x, top_y - w * s / 2.0), PI / 2.0, s);
                    }
                    k += 1;
                }
            }
        }
        (self.stage.center(), 0.0, s)
    }

    fn house_collapse(&self) -> f32 {
        let need = house_need(house_levels(self.count()));
        0.2 + need as f32 * 0.09 + HOUSE_TRAVEL + 1.2
    }

    // Champagne ----------------------------------------------------------

    /// The bottle: where it stands and how much it is tilted.
    fn bottle(&self, t: f32) -> (Pos2, f32) {
        let base = self.stage.center_bottom() - vec2(0.0, self.card.y * 0.15);
        let tilt = if t < SHAKE { (t * 40.0).sin() * 0.1 * (t / SHAKE) } else { -0.15 * smoothstep((t - SHAKE) / 0.2) };
        (base, tilt)
    }

    fn mouth(&self, t: f32) -> Pos2 {
        let (base, tilt) = self.bottle(t);
        base + Rot2::from_angle(tilt) * vec2(0.0, -self.card.y * 1.55)
    }

    // The dog --------------------------------------------------------------

    fn dog_run_end(&self) -> f32 {
        0.4 + self.count() as f32 * self.style.interval() + 0.4
    }

    /// The dog's body and which way it faces, racing round the table.
    fn dog_at(&self, t: f32) -> (Pos2, f32) {
        let c = self.stage.center() + vec2(0.0, self.stage.height() * 0.08);
        let (rx, ry) = (self.stage.width() * 0.36, self.stage.height() * 0.26);
        let speed = 2.4;
        let end = self.dog_run_end();
        let lap = |t: f32| {
            let a = PI + speed * t;
            (c + vec2(a.cos() * rx, a.sin() * ry), if -a.sin() >= 0.0 { 1.0 } else { -1.0 })
        };
        if t <= end {
            return lap(t);
        }
        // Off the side at full tilt.
        let (from, facing) = lap(end);
        let goal = pos2(if facing > 0.0 { self.bounds.right() + self.card.x * 3.0 } else { self.bounds.left() - self.card.x * 3.0 }, from.y);
        (from.lerp(goal, smoothstep((t - end) / 0.8)), facing)
    }

    // Liftoff --------------------------------------------------------------

    /// Pile `p`'s centre at `t`: sliding from its place on the table down
    /// to where the show starts it from.
    pub(super) fn pile_at(&self, p: usize, t: f32) -> Pos2 {
        self.home[p].lerp(self.piles[p], smoothstep(t / super::LOWER_TIME))
    }

    /// Rocket `p`'s centre at `t`.
    fn rocket_at(&self, p: usize, t: f32) -> Pos2 {
        let t0 = LIFT_AT + p as f32 * LIFT_STAGGER;
        let s = (t - t0).max(0.0);
        self.pile_at(p, t) - vec2(0.0, self.card.y * 0.25 + 0.5 * LIFT_ACCEL * s * s)
    }

    fn exhaust(&self, p: usize, t: f32) -> Pos2 {
        self.rocket_at(p, t) + vec2(0.0, self.card.y * 0.9)
    }

    // -----------------------------------------------------------------
    // Drawing

    pub(super) fn paint_back(&self, painter: &egui::Painter, offset: Vec2, tex: &mut dyn FnMut(crate::anim::CardKey, bool) -> egui::TextureId) {
        let t = self.elapsed;
        match self.style {
            Style::Disco => {
                let end = self.disco_end();
                let k = smoothstep(t / 0.5) * (1.0 - smoothstep((t - end) / 0.6));
                if k <= 0.0 {
                    return;
                }
                let stage = self.stage.translate(offset);
                painter.rect_filled(stage, 0.0, Color32::from_black_alpha((160.0 * k) as u8));
                // Sweeping spotlights.
                let colors = [Color32::from_rgb(255, 60, 200), Color32::from_rgb(60, 220, 255), Color32::from_rgb(255, 230, 60)];
                for (n, color) in colors.iter().enumerate() {
                    let apex = pos2(stage.left() + stage.width() * (0.2 + 0.3 * n as f32), stage.top());
                    let a = (t * 1.3 + n as f32 * 2.1).sin() * 0.55;
                    let dir = Rot2::from_angle(a) * vec2(0.0, stage.height());
                    let side = Rot2::from_angle(a) * vec2(self.card.x * 1.3, 0.0);
                    let cone = vec![apex, apex + dir - side, apex + dir + side];
                    painter.add(Shape::convex_polygon(cone, color.gamma_multiply(0.18 * k), Stroke::NONE));
                    painter.add(Shape::convex_polygon(ellipse(apex + dir, side.length(), self.card.x * 0.3, 0.0), color.gamma_multiply(0.25 * k), Stroke::NONE));
                }
            }
            Style::Champagne => {
                if t > self.show_end() {
                    return;
                }
                let (base, tilt) = self.bottle(t);
                let (w, h) = (self.card.x, self.card.y);
                let rot = Rot2::from_angle(tilt);
                let at = |x: f32, y: f32| base + offset + rot * vec2(x * w, y * h);
                let glass = Color32::from_rgb(30, 90, 50);
                let edge = Stroke::new(2.0, Color32::from_rgb(15, 50, 28));
                painter.add(Shape::convex_polygon(vec![at(-0.3, 0.0), at(0.3, 0.0), at(0.3, -0.75), at(0.12, -1.05), at(-0.12, -1.05), at(-0.3, -0.75)], glass, edge));
                painter.add(Shape::convex_polygon(vec![at(-0.12, -1.05), at(0.12, -1.05), at(0.1, -1.5), at(-0.1, -1.5)], glass, edge));
                // Label and gold foil.
                painter.add(Shape::convex_polygon(vec![at(-0.26, -0.18), at(0.26, -0.18), at(0.26, -0.55), at(-0.26, -0.55)], Color32::from_rgb(245, 236, 210), Stroke::NONE));
                painter.add(Shape::convex_polygon(vec![at(-0.11, -1.3), at(0.11, -1.3), at(0.11, -1.55), at(-0.11, -1.55)], Color32::from_rgb(214, 170, 60), Stroke::NONE));
                // The cork: in the neck, then off like a shot.
                let cork = if t < POP { self.mouth(t) } else { self.mouth(POP) - vec2(0.0, (t - POP) * 1800.0) };
                if self.bounds.translate(Vec2::ZERO).contains(cork) {
                    painter.add(Shape::convex_polygon(ellipse(cork + offset - vec2(0.0, h * 0.05), w * 0.1, h * 0.07, 0.0), Color32::from_rgb(200, 160, 110), Stroke::new(1.5, Color32::from_rgb(120, 90, 50))));
                }
                if (POP..POP + 0.35).contains(&t) {
                    let k = (t - POP) / 0.35;
                    painter.circle_stroke(self.mouth(POP) + offset, w * (0.2 + 0.8 * k), Stroke::new(3.0, Color32::from_white_alpha((220.0 * (1.0 - k)) as u8)));
                    painter.text(self.mouth(POP) + offset - vec2(-w * 0.6, h * 0.3), egui::Align2::LEFT_CENTER, "POP!", egui::FontId::proportional(w * 0.35), Color32::from_white_alpha((255.0 * (1.0 - k)) as u8));
                }
            }
            Style::Liftoff => {
                // The rockets sit over their piles until they go.
                for p in 0..4 {
                    self.paint_liftoff_rocket(painter, offset, p, t, tex);
                }
            }
            _ => {}
        }
    }

    pub(super) fn paint_front(&self, painter: &egui::Painter, offset: Vec2) {
        let t = self.elapsed;
        match self.style {
            Style::Fireworks => {
                for r in self.rockets.iter().filter(|r| r.started && !r.done) {
                    let p = r.pos + offset;
                    let back = -r.vel.normalized() * 22.0;
                    painter.line_segment([p, p + back * 1.8], Stroke::new(2.0, Color32::from_rgb(160, 120, 70)));
                    painter.line_segment([p, p + back], Stroke::new(6.0, Color32::from_rgb(210, 50, 50)));
                    painter.circle_filled(p, 3.5, Color32::from_rgb(255, 240, 180));
                }
            }
            Style::DogLap => {
                if t > self.dog_run_end() + 0.9 {
                    return;
                }
                let (body, facing) = self.dog_at(t);
                let pose = rage::DogPose { gallop: (t * 22.0).sin(), wag: (t * 26.0).sin() * 0.5, sniff: 0.0, lift: 0.0, tongue: true };
                let mouth = rage::draw_dog(painter, body + offset, self.card.x, facing, pose);
                // The trophy, held proudly.
                let u = self.card.x * 0.45;
                let cup = mouth + vec2(facing * u * 0.35, -u * 0.6);
                let gold = Color32::from_rgb(232, 190, 60);
                let edge = Stroke::new(1.5, Color32::from_rgb(150, 110, 20));
                painter.add(Shape::convex_polygon(vec![cup + vec2(-u * 0.5, -u * 0.6), cup + vec2(u * 0.5, -u * 0.6), cup + vec2(u * 0.25, u * 0.1), cup + vec2(-u * 0.25, u * 0.1)], gold, edge));
                painter.line_segment([cup + vec2(0.0, u * 0.1), cup + vec2(0.0, u * 0.45)], Stroke::new(u * 0.15, gold));
                painter.line_segment([cup + vec2(-u * 0.3, u * 0.5), cup + vec2(u * 0.3, u * 0.5)], Stroke::new(u * 0.15, gold));
                for side in [-1.0, 1.0] {
                    painter.add(Shape::closed_line(ellipse(cup + vec2(side * u * 0.55, -u * 0.3), u * 0.15, u * 0.2, 0.0), edge));
                }
            }
            Style::Disco => {
                let end = self.disco_end();
                let k = smoothstep(t / 0.5) * (1.0 - smoothstep((t - end) / 0.6));
                if k <= 0.0 {
                    return;
                }
                let stage = self.stage.translate(offset);
                let ball = pos2(stage.center().x, stage.top() + self.card.y * 0.45);
                let r = self.card.x * 0.45;
                painter.line_segment([pos2(ball.x, stage.top()), ball - vec2(0.0, r)], Stroke::new(2.0, Color32::from_gray(160)));
                painter.circle_filled(ball, r, Color32::from_gray(150).gamma_multiply(k));
                // Facets turning.
                for lat in 1..5 {
                    let y = ball.y - r + 2.0 * r * lat as f32 / 5.0;
                    let half = (r * r - (y - ball.y).powi(2)).max(0.0).sqrt();
                    painter.line_segment([pos2(ball.x - half, y), pos2(ball.x + half, y)], Stroke::new(1.0, Color32::from_gray(90)));
                }
                for lon in 0..6 {
                    let a = (lon as f32 / 6.0 + t * 0.3).fract() * PI;
                    painter.add(Shape::closed_line(ellipse(ball, r * a.cos().abs(), r, 0.0), Stroke::new(1.0, Color32::from_gray(90))));
                }
                // Glints across the room.
                for g in 0..24 {
                    let seed = g as f32 * 12.9898;
                    let x = stage.left() + stage.width() * (seed.sin() * 43758.547).fract().abs();
                    let y = stage.top() + stage.height() * ((seed * 1.3).cos() * 24634.63).fract().abs();
                    let on = ((t * 3.0 + g as f32 * 0.37).sin() * 0.5 + 0.5) * k;
                    painter.circle_filled(pos2(x, y), 2.5, Color32::from_white_alpha((on * 230.0) as u8));
                }
            }
            _ => {}
        }
    }

    fn paint_liftoff_rocket(&self, painter: &egui::Painter, offset: Vec2, p: usize, t: f32, tex: &mut dyn FnMut(crate::anim::CardKey, bool) -> egui::TextureId) {
        let _ = tex;
        let c = self.rocket_at(p, t) + offset;
        if c.y + self.card.y * 2.0 < self.bounds.top() + offset.y {
            return;
        }
        let (w, h) = (self.card.x * 1.15, self.card.y * 1.6);
        let white = Color32::from_rgb(240, 240, 245);
        let edge = Stroke::new(2.0, Color32::from_gray(120));
        let red = Color32::from_rgb(215, 50, 50);
        // Flame first, under the body.
        let t0 = LIFT_AT + p as f32 * LIFT_STAGGER;
        if t >= t0 - 0.1 {
            let flick = 0.8 + 0.2 * (t * 40.0 + p as f32).sin();
            let base = c + vec2(0.0, h * 0.5);
            painter.add(Shape::convex_polygon(vec![base + vec2(-w * 0.3, 0.0), base + vec2(w * 0.3, 0.0), base + vec2(0.0, h * 0.6 * flick)], Color32::from_rgb(255, 140, 30), Stroke::NONE));
            painter.add(Shape::convex_polygon(vec![base + vec2(-w * 0.16, 0.0), base + vec2(w * 0.16, 0.0), base + vec2(0.0, h * 0.35 * flick)], Color32::from_rgb(255, 235, 120), Stroke::NONE));
        }
        for side in [-1.0, 1.0] {
            painter.add(Shape::convex_polygon(vec![c + vec2(side * w * 0.35, h * 0.15), c + vec2(side * w * 0.7, h * 0.5), c + vec2(side * w * 0.35, h * 0.5)], red, edge));
        }
        painter.add(Shape::convex_polygon(vec![c + vec2(-w * 0.35, -h * 0.25), c + vec2(w * 0.35, -h * 0.25), c + vec2(w * 0.35, h * 0.5), c + vec2(-w * 0.35, h * 0.5)], white, edge));
        painter.add(Shape::convex_polygon(vec![c + vec2(-w * 0.35, -h * 0.25), c + vec2(w * 0.35, -h * 0.25), c + vec2(0.0, -h * 0.6)], red, edge));
        painter.circle(c + vec2(0.0, -h * 0.05), w * 0.16, Color32::from_rgb(120, 190, 240), edge);
    }

    pub(super) fn paint_balloon(&self, painter: &egui::Painter, offset: Vec2, f: &Flyer) {
        let (w, h) = (self.card.x, self.card.y);
        let rot = Rot2::from_angle(f.angle);
        let top = f.pos + offset + rot * vec2(0.0, -h / 2.0);
        let center = top - vec2(0.0, w * 1.05);
        let color = BALLOON_COLORS[f.card.0 as usize % BALLOON_COLORS.len()];
        // Filling up on the way down.
        let full = if f.scripted { (f.age / 0.7).clamp(0.15, 1.0) } else { 1.0 };
        let w = w * full;
        // A wavy string up to the knot.
        let string: Vec<Pos2> = (0..=10)
            .map(|k| {
                let s = k as f32 / 10.0;
                top.lerp(center + vec2(0.0, w * 0.42), s) + vec2((s * 9.0 + f.age * 3.0).sin() * 3.0, 0.0)
            })
            .collect();
        painter.add(Shape::line(string, Stroke::new(1.2, Color32::from_gray(230))));
        painter.add(Shape::convex_polygon(vec![center + vec2(-w * 0.06, w * 0.45), center + vec2(w * 0.06, w * 0.45), center + vec2(0.0, w * 0.38)], color, Stroke::NONE));
        painter.add(Shape::convex_polygon(ellipse(center, w * 0.33, w * 0.42, 0.0), color, Stroke::new(1.5, color.gamma_multiply(0.6))));
        painter.add(Shape::convex_polygon(ellipse(center + vec2(-w * 0.12, -w * 0.15), w * 0.07, w * 0.11, -0.4), Color32::from_white_alpha(130), Stroke::NONE));
    }
}

/// How tall a house of cards `n` cards can build (at most five levels).
fn house_levels(n: usize) -> usize {
    (1..=5).rev().find(|&l| house_need(l) <= n).unwrap_or(1)
}

/// Cards for a house `levels` high: two leaning cards per pair, the pairs
/// shrinking by one a level, and flat cards laid between pairs.
fn house_need(levels: usize) -> usize {
    (1..=levels).map(|p| 2 * p).sum::<usize>() + (1..levels).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn house_sizes() {
        assert_eq!(house_need(5), 40);
        assert_eq!(house_need(4), 26);
        assert_eq!(house_levels(52), 5);
        assert_eq!(house_levels(28), 4);
        assert_eq!(house_levels(3), 1);
    }
}
