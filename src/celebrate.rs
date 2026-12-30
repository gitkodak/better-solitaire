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

mod shows;
use shows::Rocket;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Cards bounce along the floor leaving a trail of copies.
    Cascade,
    /// Rockets whistle up and burst into stars, flinging cards out.
    Fireworks,
    /// Cards shoot straight up and rain back down.
    Fountain,
    /// A champagne cork pops and the cards spray out in a foaming arc.
    Champagne,
    /// The cards stand in a line and topple like dominoes.
    Dominoes,
    /// Each card floats away on its own balloon.
    Balloons,
    /// The dog does a victory lap with a trophy, scattering cards.
    DogLap,
    /// Each foundation lifts off like a rocket.
    Liftoff,
    /// Lights down, mirror ball, and the cards dance.
    Disco,
    /// The cards build a house of cards, which then collapses.
    CardHouse,
    /// Rage quit: every card on the table blasts away from an impact point.
    Blast,
}

impl Style {
    /// The win celebrations (Blast is not one).
    pub const ALL: [Style; 10] = [
        Style::Cascade,
        Style::Fireworks,
        Style::Fountain,
        Style::Champagne,
        Style::Dominoes,
        Style::Balloons,
        Style::DogLap,
        Style::Liftoff,
        Style::Disco,
        Style::CardHouse,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Cascade => "Cascade",
            Style::Fireworks => "Fireworks",
            Style::Fountain => "Fountain",
            Style::Champagne => "Champagne",
            Style::Dominoes => "Dominoes",
            Style::Balloons => "Balloons",
            Style::DogLap => "Dog's Victory Lap",
            Style::Liftoff => "Liftoff",
            Style::Disco => "Disco",
            Style::CardHouse => "House of Cards",
            Style::Blast => "Blast",
        }
    }

    /// Stable name (demo states).
    pub fn id(self) -> &'static str {
        match self {
            Style::Cascade => "cascade",
            Style::Fireworks => "fireworks",
            Style::Fountain => "fountain",
            Style::Champagne => "champagne",
            Style::Dominoes => "dominoes",
            Style::Balloons => "balloons",
            Style::DogLap => "doglap",
            Style::Liftoff => "liftoff",
            Style::Disco => "disco",
            Style::CardHouse => "cardhouse",
            Style::Blast => "blast",
        }
    }

    pub fn from_id(id: &str) -> Option<Style> {
        Style::ALL.into_iter().find(|s| s.id() == id)
    }

    fn interval(self) -> f32 {
        match self {
            Style::Cascade => 0.16,
            Style::Fireworks | Style::Dominoes | Style::Disco => 0.025,
            Style::Fountain => 0.05,
            Style::Champagne => 0.03,
            Style::Balloons => 0.09,
            Style::DogLap => 0.07,
            Style::Liftoff | Style::CardHouse => 0.09,
            Style::Blast => 0.0,
        }
    }

    fn gravity(self) -> f32 {
        match self {
            Style::Cascade | Style::DogLap | Style::Dominoes | Style::CardHouse => 1400.0,
            Style::Fireworks => 700.0,
            Style::Fountain | Style::Champagne => 1300.0,
            Style::Liftoff | Style::Disco => 1100.0,
            Style::Balloons => 0.0,
            Style::Blast => 1500.0,
        }
    }

    /// Choreographed: cards follow a script (see `shows::pose`) before
    /// physics takes over.
    /// Launches straight up from the piles: they slide down the table
    /// first, so the show isn't over the top edge of the window or the
    /// screen before it starts.
    fn lowers(self) -> bool {
        matches!(self, Style::Liftoff | Style::Fountain)
    }

    fn scripted(self) -> bool {
        matches!(self, Style::Dominoes | Style::Disco | Style::CardHouse | Style::Balloons)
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
    /// The game window's table, for shows that stay on it (dominoes, the
    /// disco, the house of cards, the dog's lap).
    pub stage: Rect,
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
    /// A funnel moving from `start_x` in direction `dir` at `speed`: each
    /// card it reaches whirls up around it, then is flung away.
    Tornado { start_x: f32, dir: f32, speed: f32 },
    /// Cards spiral in to `center`, shrinking to nothing.
    BlackHole { center: Pos2 },
    /// Fire spreading from `origin` at `speed`: each card chars and burns
    /// away where it lies.
    Burn { origin: Pos2, speed: f32 },
}

/// How long a card whirls in the tornado before it is flung out.
const TORNADO_LIFT: f32 = 1.1;
/// How long a card takes to burn away.
const BURN_TIME: f32 = 0.9;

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
    /// Rounds that hit whatever card is in the way at that moment (table
    /// or air): where and when, in the same coordinates as `cards`.
    pub hits: Vec<(Pos2, f32)>,
    /// Soot from a blast: cards within the radius of the centre are
    /// blackened, the nearest most.
    pub soot: Option<(Pos2, f32)>,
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
    /// Where it was when it launched (for whirling and spiralling).
    origin: Pos2,
    /// The part of the card face drawn (a chainsaw cuts cards in two).
    uv: Rect,
    scale: f32,
    /// Burnt away, 0 to 1.
    fade: f32,
    /// Blackened by a blast, 0 to 1.
    soot: f32,
    /// Bullet holes, relative to the centre of the (unrotated) piece.
    holes: Vec<Vec2>,
    /// Opacity (fading out at the end of some shows).
    alpha: f32,
    /// Following a script rather than physics (see `Style::scripted`).
    scripted: bool,
    /// Its place in its foundation, counting from the top (0 = the King).
    depth: usize,
}

const FULL_UV: Rect = Rect { min: Pos2 { x: 0.0, y: 0.0 }, max: Pos2 { x: 1.0, y: 1.0 } };

impl Flyer {
    fn new(card: CardKey, face_up: bool, foundation: Option<usize>, pos: Pos2, launch_at: f32) -> Flyer {
        Flyer {
            card,
            face_up,
            foundation,
            pos,
            vel: Vec2::ZERO,
            angle: 0.0,
            spin: 0.0,
            launch_at,
            launched: false,
            done: false,
            age: 0.0,
            last_stamp: pos,
            origin: pos,
            uv: FULL_UV,
            scale: 1.0,
            fade: 0.0,
            soot: 0.0,
            holes: Vec::new(),
            alpha: 1.0,
            scripted: false,
            depth: 0,
        }
    }

    fn size(&self, card: Vec2) -> Vec2 {
        card * self.uv.size() * self.scale
    }

    /// `p` in the piece's own frame (unrotated, unscaled), if it is on it.
    fn local(&self, p: Pos2, card: Vec2) -> Option<Vec2> {
        let v = Rot2::from_angle(-self.angle) * (p - self.pos) / self.scale.max(0.01);
        let half = card * self.uv.size() / 2.0;
        (v.x.abs() <= half.x && v.y.abs() <= half.y).then_some(v)
    }
}

struct Confetti {
    pos: Pos2,
    vel: Vec2,
    angle: f32,
    spin: f32,
    color: Color32,
    size: Vec2,
    life: f32,
    /// A round spark rather than a paper rectangle.
    round: bool,
}

/// Bits of felt and table knocked loose by the punch.
const DEBRIS_COLORS: [Color32; 4] = [
    Color32::from_rgb(20, 70, 44),
    Color32::from_rgb(31, 104, 66),
    Color32::from_rgb(92, 64, 40),
    Color32::from_rgb(12, 40, 26),
];

const EMBER_COLORS: [Color32; 3] = [
    Color32::from_rgb(255, 196, 60),
    Color32::from_rgb(255, 120, 30),
    Color32::from_rgb(200, 50, 20),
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
    /// Pending rounds (see `BlastSetup::hits`), soonest last.
    hits: Vec<(Pos2, f32)>,
    /// The game window's table (see `Setup::stage`).
    stage: Rect,
    /// Fireworks rockets.
    rockets: Vec<Rocket>,
    /// Each foundation's centre: where the show starts it from (lower down
    /// the table for the shows that launch up, see `Style::lowers`).
    piles: [Pos2; 4],
    /// Where each foundation was on the table.
    home: [Pos2; 4],
}

/// How long the piles take to slide down before a show that launches up.
const LOWER_TIME: f32 = 0.6;

impl Celebration {
    pub fn new(style: Style, setup: Setup) -> Self {
        let mut flyers = Vec::with_capacity(52);
        // Round-robin from the top: every king, then every queen, ...
        let deepest = setup.foundations.iter().map(|(cards, _)| cards.len()).max().unwrap_or(0);
        for depth in 0..deepest {
            for (f, (cards, center)) in setup.foundations.iter().enumerate() {
                if let Some(&card) = cards.len().checked_sub(depth + 1).and_then(|i| cards.get(i)) {
                    let lead = if style.lowers() { LOWER_TIME } else { 0.0 };
                    let at = lead + flyers.len() as f32 * style.interval();
                    let mut flyer = Flyer::new(card, true, Some(f), *center, at);
                    flyer.depth = depth;
                    flyers.push(flyer);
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
            hits: Vec::new(),
            stage: setup.stage,
            rockets: Vec::new(),
            piles: std::array::from_fn(|f| setup.foundations[f].1),
            home: std::array::from_fn(|f| setup.foundations[f].1),
        };
        if style.lowers() {
            // About three quarters of the way down the table, and never
            // higher than where the piles already are.
            let stage = setup.stage;
            let low = (stage.top() + stage.height() * 0.72).min(stage.bottom() - setup.card_size.y * 0.6);
            for p in &mut c.piles {
                p.y = p.y.max(low);
            }
        }
        let centers: Vec<Pos2> = setup.foundations.iter().map(|(_, p)| *p).collect();
        let mid = centers.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / centers.len() as f32;
        // The shows with a slower start keep their confetti for later.
        if matches!(style, Style::Cascade | Style::Fountain | Style::Balloons) {
            c.burst(mid.to_pos2(), 160, 900.0, &CONFETTI_COLORS);
        }
        c.set_up_show();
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
            hits: setup.hits.clone(),
            stage: setup.bounds,
            rockets: Vec::new(),
            piles: [Pos2::ZERO; 4],
            home: [Pos2::ZERO; 4],
        };
        // Soonest last, so landing rounds pop off the end.
        c.hits.sort_by(|a, b| b.1.total_cmp(&a.1));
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
                Throw::Tornado { start_x, dir, speed } => (((pos.x - start_x) * dir).max(0.0) / speed - 0.05).max(0.0),
                Throw::BlackHole { center } => 0.15 + pos.distance(center) / 1600.0,
                Throw::Burn { origin, speed } => pos.distance(origin) / speed,
            } + jitter;
            let delay = setup.delays.as_ref().and_then(|d| d.get(i).copied()).unwrap_or(delay);
            let mut f = Flyer::new(card, face_up, None, pos, delay);
            if let Some((center, radius)) = setup.soot {
                f.soot = (1.0 - pos.distance(center) / radius).clamp(0.0, 1.0);
            }
            match setup.throw {
                // A card the blade goes through comes apart in two pieces.
                Throw::Saw { y, .. } if (y - pos.y).abs() < setup.card_size.y * 0.45 => {
                    let cut = ((y - (pos.y - setup.card_size.y / 2.0)) / setup.card_size.y).clamp(0.05, 0.95);
                    let mut top = Flyer::new(card, face_up, None, pos - vec2(0.0, setup.card_size.y * (1.0 - cut) / 2.0), delay);
                    top.uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, cut));
                    top.soot = f.soot;
                    f.pos += vec2(0.0, setup.card_size.y * cut / 2.0);
                    f.origin = f.pos;
                    f.uv = Rect::from_min_max(pos2(0.0, cut), pos2(1.0, 1.0));
                    c.flyers.push(top);
                }
                _ => {}
            }
            c.flyers.push(f);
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
            | Throw::Shot
            | Throw::Tornado { .. }
            | Throw::BlackHole { .. }
            | Throw::Burn { .. } => {}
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
                round: false,
            };
            self.confetti.push(piece);
        }
    }

    fn launch(&mut self, i: usize) {
        if self.style.lowers() {
            let p = self.flyers[i].foundation.unwrap_or(0);
            self.flyers[i].pos = self.pile_at(p, self.elapsed);
        }
        let (vel, spin) = match self.style {
            Style::Cascade => {
                let vx = self.sign() * self.range(140.0, 420.0);
                (vec2(vx, -self.range(0.0, 380.0)), 0.0)
            }
            Style::Fireworks
            | Style::Champagne
            | Style::Dominoes
            | Style::Balloons
            | Style::DogLap
            | Style::Liftoff
            | Style::Disco
            | Style::CardHouse => self.launch_show(i),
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
                // Moved by hand in `step`.
                Throw::Tornado { .. } | Throw::BlackHole { .. } => (Vec2::ZERO, self.sign() * self.range(4.0, 9.0)),
                Throw::Burn { .. } => {
                    // A few short-lived embers drifting up.
                    let at = self.flyers[i].pos;
                    for _ in 0..4 {
                        let piece = Confetti {
                            pos: at + vec2(self.range(-30.0, 30.0), self.range(-40.0, 40.0)),
                            vel: vec2(self.range(-60.0, 60.0), -self.range(250.0, 450.0)),
                            angle: 0.0,
                            spin: self.range(-6.0, 6.0),
                            color: EMBER_COLORS[(self.rand() * 3.0) as usize % 3],
                            size: vec2(4.0, 4.0),
                            life: self.range(0.5, 1.0),
                            round: true,
                        };
                        self.confetti.push(piece);
                    }
                    (Vec2::ZERO, self.range(-0.4, 0.4))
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
        let scripted = self.follows_script(i);
        let f = &mut self.flyers[i];
        f.launched = true;
        f.vel = vel;
        f.spin = spin;
        if let Some(found) = f.foundation {
            self.launched_per_foundation[found] += 1;
        }
        f.scripted = scripted;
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
        // Rounds landing now go through every card in the way, on the
        // table or in the air.
        while self.hits.last().is_some_and(|h| h.1 <= self.elapsed) {
            let (p, _) = self.hits.pop().expect("checked");
            let card = self.card;
            for f in self.flyers.iter_mut().filter(|f| !f.done) {
                if let Some(v) = f.local(p, card) {
                    f.holes.push(v);
                }
            }
        }

        self.step_show(dt);
        // Scripted cards' places this frame (None once physics takes over).
        let poses: Vec<Option<(Pos2, f32, f32)>> =
            if self.style.scripted() { (0..self.flyers.len()).map(|i| self.pose(i)).collect() } else { Vec::new() };
        for (i, pose) in poses.iter().enumerate() {
            let f = &self.flyers[i];
            if !f.launched || f.done || !f.scripted {
                continue;
            }
            match pose {
                Some((p, angle, scale)) => {
                    let f = &mut self.flyers[i];
                    f.age += dt;
                    f.pos = *p;
                    f.angle = *angle;
                    f.scale = *scale;
                }
                None => {
                    // The script is over: off it goes.
                    let (vel, spin) = self.free_kick(i);
                    let f = &mut self.flyers[i];
                    f.scripted = false;
                    f.vel = vel;
                    f.spin = spin;
                    f.age = 0.0;
                }
            }
        }

        let (g, half, bounds, floor) = (self.style.gravity(), self.card / 2.0, self.bounds, self.floor);
        let (style, stage) = (self.style, self.stage);
        let stamp_gap = self.card.x * 0.22;
        let wind = match self.throw {
            Throw::Wind { dir, .. } if self.style == Style::Blast => Some(dir),
            _ => None,
        };
        let (throw, elapsed, card) = (self.throw, self.elapsed, self.card);
        for f in self.flyers.iter_mut().filter(|f| f.launched && !f.done && !f.scripted) {
            f.age += dt;
            let phase = f.card.0 as f32 * 0.9 + f.origin.x * 0.01;
            match throw {
                Throw::Tornado { start_x, dir, speed } if self.style == Style::Blast && f.age < TORNADO_LIFT => {
                    // Whirling up around the moving funnel.
                    let k = f.age / TORNADO_LIFT;
                    let fx = start_x + dir * speed * elapsed;
                    let a = phase + f.age * 9.0;
                    let r = card.x * (0.3 + 1.2 * k);
                    f.pos = pos2(fx + a.cos() * r, f.origin.y - k * k * 650.0);
                    f.angle += f.spin * dt;
                    if f.age + dt >= TORNADO_LIFT {
                        // Flung out of the top.
                        f.vel = vec2(-a.sin() * r * 9.0 + dir * 450.0, -450.0);
                    }
                    continue;
                }
                Throw::BlackHole { center } if self.style == Style::Blast => {
                    // Spiralling in, faster and smaller.
                    let r0 = f.origin.distance(center);
                    let k = (f.age / (1.0 + r0 / 900.0)).min(1.0);
                    let a0 = (f.origin - center).angle();
                    let r = r0 * (1.0 - k).powf(1.3);
                    let a = a0 + f.age * (2.0 + 10.0 * k);
                    f.pos = center + vec2(a.cos(), a.sin()) * r;
                    f.scale = (1.0 - k).max(0.0);
                    f.angle += f.spin * dt * (1.0 + 3.0 * k);
                    if k >= 1.0 {
                        f.done = true;
                    }
                    continue;
                }
                Throw::Burn { .. } if self.style == Style::Blast => {
                    f.fade = (f.age / BURN_TIME).min(1.0);
                    f.pos.y -= 12.0 * dt;
                    f.angle += f.spin * dt;
                    if f.fade >= 1.0 {
                        f.done = true;
                    }
                    continue;
                }
                _ => {}
            }
            if style == Style::Balloons {
                // Floating up, swaying on the string.
                f.vel.y = (f.vel.y - 130.0 * dt).max(-360.0);
                f.vel.x += (f.age * 2.0 + phase).sin() * 45.0 * dt;
                f.pos += f.vel * dt;
                f.angle = (f.age * 1.6 + phase).sin() * 0.12;
                if f.pos.y + half.y + card.x * 1.6 < bounds.top() {
                    f.done = true;
                }
                continue;
            }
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
            if style == Style::CardHouse {
                // The heap settles on the table, then fades away.
                let rest = stage.bottom() - half.y * f.scale * 0.6;
                if f.pos.y > rest {
                    f.pos.y = rest;
                    f.vel.y *= -0.3;
                    f.vel.x *= 0.7;
                    f.spin *= 0.6;
                }
                if f.age > 2.4 {
                    f.alpha -= dt / 0.6;
                    if f.alpha <= 0.0 {
                        f.done = true;
                    }
                }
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
            // Sparks drift; paper falls.
            c.vel.y += if c.round { 160.0 } else { 500.0 } * dt;
            c.vel *= if c.round { 0.97 } else { 0.985 };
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
        if self.style.lowers() {
            // The piles move, so the show draws them itself.
            return self.flyers.iter().filter(|x| x.foundation == Some(f)).count();
        }
        self.launched_per_foundation[f]
    }

    pub fn finished(&self) -> bool {
        self.elapsed > MAX_SECONDS
            || (self.elapsed > 0.5
                && self.flyers.iter().all(|f| f.done)
                && self.confetti.is_empty()
                && self.elapsed > self.show_end())
    }

    /// `offset` converts global coordinates to the painter's.
    /// `tex` maps a card and whether it is face up to its image.
    pub fn paint(&self, painter: &egui::Painter, offset: Vec2, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if self.style.lowers() {
            // Each pile's top card, sliding down to where the show starts.
            for p in 0..4 {
                let top = self.flyers.iter().filter(|f| !f.launched && f.foundation == Some(p)).min_by_key(|f| f.depth);
                if let Some(f) = top {
                    let at = self.pile_at(p, self.elapsed) + offset;
                    painter.image(tex(f.card, true), Rect::from_center_size(at, self.card), uv, Color32::WHITE);
                }
            }
        }
        self.paint_back(painter, offset, tex);
        for &(card, pos) in &self.stamps {
            painter.image(tex(card, true), Rect::from_center_size(pos + offset, self.card), uv, Color32::WHITE);
        }
        for c in &self.confetti {
            let rot = Rot2::from_angle(c.angle);
            let h = c.size / 2.0;
            let pts = [vec2(-h.x, -h.y), vec2(h.x, -h.y), vec2(h.x, h.y), vec2(-h.x, h.y)]
                .map(|v| c.pos + offset + rot * v)
                .to_vec();
            if c.round {
                let fade = (c.life / 0.4).min(1.0);
                painter.circle_filled(c.pos + offset, c.size.x / 2.0, c.color.gamma_multiply(fade));
            } else {
                painter.add(Shape::convex_polygon(pts, c.color, Stroke::NONE));
            }
        }
        // A blast's cards stay put on the table until they are hit.
        if self.style == Style::Blast {
            for f in self.flyers.iter().filter(|f| !f.launched) {
                self.paint_flyer(painter, offset, f, tex);
            }
        }
        for f in self.flyers.iter().filter(|f| f.launched && !f.done) {
            self.paint_flyer(painter, offset, f, tex);
            if self.style == Style::Balloons {
                self.paint_balloon(painter, offset, f);
            }
        }
        self.paint_front(painter, offset);
    }

    /// One card (or piece of one), with whatever has happened to it.
    fn paint_flyer(&self, painter: &egui::Painter, offset: Vec2, f: &Flyer, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        if f.scale <= 0.01 {
            return;
        }
        let center = f.pos + offset;
        let rot = Rot2::from_angle(f.angle);
        // Soot and fire darken it; burning away fades it out.
        let dark = (f.soot * 0.75 + f.fade * 0.85).min(0.9);
        let shade = |c: f32, to: f32| (c + (to - c) * dark) as u8;
        let alpha = (1.0 - f.fade * f.fade) * f.alpha.clamp(0.0, 1.0);
        let tint = Color32::from_rgba_unmultiplied(shade(255.0, 60.0), shade(255.0, 44.0), shade(255.0, 34.0), (alpha * 255.0) as u8);
        let mut mesh = Mesh::with_texture(tex(f.card, f.face_up));
        mesh.add_rect_with_uv(Rect::from_center_size(center, f.size(self.card)), f.uv, tint);
        if f.angle != 0.0 {
            mesh.rotate(rot, center);
        }
        painter.add(Shape::mesh(mesh));
        // A glowing edge while it burns.
        if f.fade > 0.05 && f.fade < 0.95 {
            let h = f.size(self.card) / 2.0;
            let pts: Vec<Pos2> = [vec2(-h.x, -h.y), vec2(h.x, -h.y), vec2(h.x, h.y), vec2(-h.x, h.y), vec2(-h.x, -h.y)]
                .iter()
                .map(|v| center + rot * *v)
                .collect();
            painter.add(Shape::line(pts, Stroke::new(3.0, Color32::from_rgba_unmultiplied(255, 140, 30, (alpha * 200.0) as u8))));
        }
        // Bullet holes, riding along with the card.
        for v in &f.holes {
            let p = center + rot * (*v * f.scale);
            let r = self.card.x * 0.06 * f.scale;
            painter.circle_filled(p, r * 1.5, Color32::from_rgba_unmultiplied(90, 80, 70, (alpha * 200.0) as u8));
            painter.circle_filled(p, r, Color32::from_rgba_unmultiplied(10, 8, 8, (alpha * 255.0) as u8));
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
            stage: Rect::from_min_size(pos2(100.0, 50.0), vec2(1000.0, 800.0)),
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
            hits: Vec::new(),
            soot: None,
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
                hits: Vec::new(),
                soot: None,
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
            hits: Vec::new(),
            soot: None,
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
            (Throw::Tornado { start_x: -150.0, dir: 1.0, speed: 480.0 }, None),
            (Throw::Tornado { start_x: 1350.0, dir: -1.0, speed: 480.0 }, None),
            (Throw::BlackHole { center: pos2(600.0, 450.0) }, None),
            (Throw::Burn { origin: pos2(300.0, 200.0), speed: 380.0 }, None),
        ];
        for (throw, delays) in throws {
            let mut c = Celebration::blast(BlastSetup {
                cards: cards.clone(),
                throw,
                delays,
                card_size: vec2(80.0, 112.0),
                bounds,
                seed: 7,
                hits: Vec::new(),
                soot: None,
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
