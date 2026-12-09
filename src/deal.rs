//! Deal animations: how the cards arrive for a new game. Each style gives
//! every card a start time and a way to travel from the deck to its place
//! (a path, a spin, a fade or a pop), and draws whatever is doing the
//! dealing: hands, a saucer, a dog, a magician's wand, a cannon, ...

use std::f32::consts::{PI, TAU};
use std::time::Instant;

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, TextureId, Vec2, emath::Rot2, epaint::Mesh, pos2, vec2};

use crate::anim::CardKey;
use crate::cards::SplitMix64;
use crate::rage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Straight from the deck, one after another.
    Classic,
    /// A pair of hands at the deck pitches each card into place.
    Hands,
    /// A flying saucer beams each card down.
    Ufo,
    /// All 52 go up in the air, and every one happens to land exactly
    /// where it belongs.
    Pickup,
    /// The dog brings them, one by one, and is very pleased about it.
    Dog,
    /// A wand taps each spot and the card appears in a puff of smoke.
    Magician,
    /// A cannon fires each card into place.
    Cannon,
    /// Cards rain down from a cloud.
    Rain,
    /// A tornado crosses the table, dropping each card as it passes.
    Tornado,
    /// A croupier's rake pushes each card across the felt.
    Rake,
    /// Carrier pigeons fly each card in.
    Pigeons,
    /// A card shark spreads the deck in a ribbon across the table, rolls a
    /// wave down it, then spins each card from the ribbon into place.
    Shark,
}

impl Style {
    pub const ALL: [Style; 12] = [
        Style::Classic,
        Style::Hands,
        Style::Ufo,
        Style::Pickup,
        Style::Dog,
        Style::Magician,
        Style::Cannon,
        Style::Rain,
        Style::Tornado,
        Style::Rake,
        Style::Pigeons,
        Style::Shark,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Classic => "Classic",
            Style::Hands => "Dealer's hands",
            Style::Ufo => "UFO",
            Style::Pickup => "52-card pickup",
            Style::Dog => "The dog fetches them",
            Style::Magician => "Magician",
            Style::Cannon => "Card cannon",
            Style::Rain => "Raining cards",
            Style::Tornado => "Reverse tornado",
            Style::Rake => "Croupier's rake",
            Style::Pigeons => "Carrier pigeons",
            Style::Shark => "Card shark",
        }
    }

    /// Stable name for the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Style::Classic => "classic",
            Style::Hands => "hands",
            Style::Ufo => "ufo",
            Style::Pickup => "pickup",
            Style::Dog => "dog",
            Style::Magician => "magician",
            Style::Cannon => "cannon",
            Style::Rain => "rain",
            Style::Tornado => "tornado",
            Style::Rake => "rake",
            Style::Pigeons => "pigeons",
            Style::Shark => "shark",
        }
    }

    pub fn from_id(id: &str) -> Option<Style> {
        Style::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Does every card fly (not just the ones being dealt)?
    pub fn moves_whole_deck(self) -> bool {
        self == Style::Pickup
    }

    /// A word once every card is down.
    fn flourish(self) -> Option<&'static str> {
        match self {
            Style::Pickup => Some("Nailed it."),
            Style::Dog => Some("Good boy!"),
            Style::Magician => Some("Ta-da!"),
            _ => None,
        }
    }
}

/// One card to bring in: from the deck (`from`) to its place (`to`).
pub struct Dealt {
    pub card: CardKey,
    pub face_up: bool,
    pub from: Rect,
    pub to: Rect,
}

struct Path {
    start: f32,
    dur: f32,
    /// Where it sets off from (the deck, the dog's mouth, the sky, ...).
    from: Pos2,
    c1: Pos2,
    c2: Pos2,
    /// Whole turns of spin, unwinding to flat as it lands.
    turns: f32,
}

pub struct DealShow {
    pub style: Style,
    started: Instant,
    cards: Vec<Dealt>,
    paths: Vec<Path>,
    /// Seconds of show per second of real time (from the animation speed).
    rate: f32,
    area: Rect,
    card_w: f32,
    /// Which side things come in from (-1 left, +1 right).
    side: f32,
    /// How much of a step each card gets (1 for 28 cards or fewer).
    pace: f32,
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Overshoots a little, then settles: for things that pop into being.
fn ease_out_back(t: f32) -> f32 {
    let (c1, t) = (1.70158, t.clamp(0.0, 1.0));
    1.0 + (c1 + 1.0) * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn bezier(a: Pos2, b: Pos2, c: Pos2, d: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    (a.to_vec2() * (u * u * u) + b.to_vec2() * (3.0 * u * u * t) + c.to_vec2() * (3.0 * u * t * t) + d.to_vec2() * (t * t * t)).to_pos2()
}

fn unit(rng: &mut SplitMix64) -> f32 {
    (rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
}

const HANDS_IN: f32 = 0.3;
const HANDS_GAP: f32 = 0.075;
const UFO_IN: f32 = 0.55;
const UFO_SLOT: f32 = 0.085;
const UFO_BEAM: f32 = 0.3;
const DOG_IN: f32 = 0.6;
const DOG_SLOT: f32 = 0.11;
const WAND_IN: f32 = 0.35;
const WAND_SLOT: f32 = 0.08;
const CANNON_IN: f32 = 0.5;
const CANNON_SLOT: f32 = 0.085;
const RAKE_SLOT: f32 = 0.09;
const PIGEON_SLOT: f32 = 0.08;
/// The card shark sweeps the ribbon out over SPREAD, rolls the wave over
/// WAVE, then deals from the ribbon.
const SPREAD: f32 = 0.6;
const WAVE: f32 = 0.55;
const SHARK_SHOW: f32 = SPREAD + WAVE + 0.1;
/// How long the closing word shows.
const FLOURISH: f32 = 1.1;

impl DealShow {
    /// `speed` scales the whole show (1 at the default animation speed).
    pub fn new(style: Style, mut cards: Vec<Dealt>, area: Rect, card_w: f32, speed: f32, seed: u64) -> DealShow {
        let mut rng = SplitMix64::new(seed);
        let side = if rng.below(2) == 0 { -1.0 } else { 1.0 };
        let u = card_w;
        // The dog works its way across the table, left to right.
        if style == Style::Dog {
            cards.sort_by(|a, b| (a.to.center().x, a.to.center().y).partial_cmp(&(b.to.center().x, b.to.center().y)).unwrap_or(std::cmp::Ordering::Equal));
        }
        let pace = (28.0 / cards.len().max(1) as f32).min(1.0);
        let mut show = DealShow { style, started: Instant::now(), cards, paths: Vec::new(), rate: 1.0 / speed.max(0.05), area, card_w, side, pace };
        let n = show.cards.len();
        let pace = show.pace;
        let mut paths = Vec::with_capacity(n);
        for (i, d) in show.cards.iter().enumerate() {
            let (a, b) = (d.from.center(), d.to.center());
            // Steps between cards are set for a 28-card deal; bigger deals
            // (FreeCell, Spider) go faster so the show takes as long.
            let k = i as f32 * pace;
            let path = match style {
                Style::Classic => Path { start: k * 0.054, dur: 0.18, from: a, c1: a.lerp(b, 0.33), c2: a.lerp(b, 0.66), turns: 0.0 },
                Style::Hands => Path {
                    start: HANDS_IN + k * HANDS_GAP,
                    dur: 0.24,
                    from: a,
                    c1: a.lerp(b, 0.33) - vec2(0.0, u * 0.7),
                    c2: a.lerp(b, 0.7) - vec2(0.0, u * 0.4),
                    turns: 1.0,
                },
                Style::Ufo => {
                    let top = b - vec2(0.0, u * 1.6);
                    Path { start: UFO_IN + k * UFO_SLOT, dur: UFO_BEAM, from: top, c1: top, c2: top.lerp(b, 0.5), turns: 0.0 }
                }
                Style::Pickup => {
                    // Up in the air every which way, then (somehow) straight
                    // into place.
                    let c1 = pos2(area.left() + area.width() * unit(&mut rng), area.top() - area.height() * (0.1 + 0.5 * unit(&mut rng)));
                    let c2 = pos2(area.left() + area.width() * unit(&mut rng), area.top() + area.height() * unit(&mut rng));
                    let spin = (2.0 + 3.0 * unit(&mut rng)).round() * if rng.below(2) == 0 { -1.0 } else { 1.0 };
                    Path { start: 0.15 * unit(&mut rng), dur: 1.7 + 0.8 * unit(&mut rng), from: a, c1, c2, turns: spin }
                }
                Style::Dog => {
                    // Dropped from the dog's mouth right by its spot.
                    let mouth = dog_stop(d.to, u) + dog_mouth(u, 1.0);
                    Path { start: DOG_IN + k * DOG_SLOT, dur: 0.16, from: mouth, c1: mouth - vec2(0.0, u * 0.3), c2: b - vec2(0.0, u * 0.2), turns: 0.0 }
                }
                Style::Magician => Path { start: WAND_IN + k * WAND_SLOT, dur: 0.28, from: b, c1: b, c2: b, turns: 0.0 },
                Style::Cannon => {
                    let muzzle = cannon_pivot(area, u) - vec2(0.0, u * 0.9);
                    let high = (muzzle.y.min(b.y) - area.height() * 0.25).max(area.top() - u);
                    Path {
                        start: CANNON_IN + k * CANNON_SLOT,
                        dur: 0.45,
                        from: muzzle,
                        c1: pos2(muzzle.x + (b.x - muzzle.x) * 0.3, high),
                        c2: pos2(muzzle.x + (b.x - muzzle.x) * 0.8, high),
                        turns: 3.0,
                    }
                }
                Style::Rain => {
                    let x = b.x + (unit(&mut rng) - 0.5) * u * 0.8;
                    let top = pos2(x, area.top() - u * 1.5);
                    Path { start: 0.4 + 1.4 * unit(&mut rng), dur: 0.55 + 0.25 * unit(&mut rng), from: top, c1: top, c2: b, turns: 0.0 }
                }
                Style::Tornado => {
                    // Drops out as the funnel passes over its spot.
                    let start_x = tornado_start(area, u, side);
                    let reach = ((b.x - start_x) * -side).max(0.0) / rage::TORNADO_SPEED;
                    Path { start: (reach - 0.35).max(0.0), dur: 0.65, from: b, c1: b, c2: b, turns: 2.0 }
                }
                Style::Rake => {
                    let bend = vec2(0.0, u * 0.25 * (unit(&mut rng) - 0.5));
                    Path { start: 0.35 + k * RAKE_SLOT, dur: 0.35, from: a, c1: a.lerp(b, 0.4) + bend, c2: a.lerp(b, 0.75) + bend, turns: 0.0 }
                }
                Style::Pigeons => {
                    let from = pos2(area.left() + area.width() * unit(&mut rng), area.top() - u * 2.0);
                    let c1 = from.lerp(b, 0.4) - vec2((unit(&mut rng) - 0.5) * u * 3.0, u * 1.0);
                    Path { start: 0.2 + k * PIGEON_SLOT, dur: 0.85, from, c1, c2: b - vec2(0.0, u * 0.8), turns: 0.0 }
                }
                Style::Shark => {
                    // Flicked up off the ribbon and spun into place.
                    let from = ribbon_spot(area, u, d.to.height(), i, n);
                    Path { start: SHARK_SHOW + k * 0.05, dur: 0.32, from, c1: from - vec2(0.0, u * 1.3), c2: b - vec2(0.0, u * 0.6), turns: 2.0 }
                }
            };
            paths.push(path);
        }
        show.paths = paths;
        show
    }

    fn t(&self) -> f32 {
        self.started.elapsed().as_secs_f32() * self.rate
    }

    /// When the last card lands.
    fn landed_at(&self) -> f32 {
        self.paths.iter().map(|p| p.start + p.dur).fold(0.0, f32::max)
    }

    /// When the dealer has gone too (and any closing word has shown).
    fn end(&self) -> f32 {
        let tail = match self.style {
            Style::Classic => 0.0,
            Style::Hands | Style::Rake | Style::Rain => 0.4,
            Style::Shark => 0.2,
            Style::Ufo => 0.45,
            Style::Cannon | Style::Pigeons => 0.6,
            // Until the funnel has crossed and gone off the far side.
            Style::Tornado => ((self.area.width() + self.card_w * 10.0) / rage::TORNADO_SPEED - self.landed_at()).max(0.2),
            Style::Pickup | Style::Dog | Style::Magician => 0.0,
        };
        let word = if self.style.flourish().is_some() { FLOURISH } else { 0.0 };
        self.landed_at() + tail.max(word)
    }

    pub fn done(&self) -> bool {
        self.t() >= self.end()
    }

    /// Is this card still on its way (so the table should not draw it)?
    pub fn hides(&self, card: CardKey) -> bool {
        let t = self.t();
        self.cards.iter().zip(&self.paths).any(|(d, p)| d.card == card && t < p.start + p.dur)
    }

    /// Where card `i` is: centre, angle, scale and opacity. None before it
    /// sets off or once it has landed.
    fn place(&self, i: usize, t: f32) -> Option<(Pos2, f32, f32, f32)> {
        let (d, p) = (&self.cards[i], &self.paths[i]);
        let k = (t - p.start) / p.dur;
        if !(0.0..1.0).contains(&k) {
            return None;
        }
        let b = d.to.center();
        let u = self.card_w;
        let spin = |e: f32| p.turns * TAU * (1.0 - e);
        Some(match self.style {
            Style::Ufo => {
                // Materialising in the beam as it comes down.
                let e = ease_out(k);
                (bezier(p.from, p.c1, p.c2, b, e), 0.0, 0.3 + 0.7 * e, 0.25 + 0.75 * e)
            }
            Style::Pickup => {
                let e = smoothstep(k);
                (bezier(p.from, p.c1, p.c2, b, e), spin(e), 1.0, 1.0)
            }
            Style::Magician => (b, 0.0, 0.2 + 0.8 * ease_out_back(k), (k * 3.0).min(1.0)),
            Style::Cannon => {
                let e = smoothstep(k);
                (bezier(p.from, p.c1, p.c2, b, e), spin(e), 0.6 + 0.4 * e, 1.0)
            }
            Style::Rain => {
                let e = k * k;
                let sway = (k * 7.0 + i as f32).sin() * u * 0.25 * (1.0 - e);
                (p.from.lerp(b, e) + vec2(sway, 0.0), (k * 9.0 + i as f32).sin() * 0.35 * (1.0 - e), 1.0, 1.0)
            }
            Style::Tornado => {
                // Flung out of the funnel, spiralling down into place.
                let e = ease_out(k);
                let start_x = tornado_start(self.area, u, self.side);
                let fx = start_x - self.side * rage::TORNADO_SPEED * t;
                let out = pos2(fx, self.area.top() + self.area.height() * 0.2);
                let a = i as f32 * 1.3 + k * 10.0;
                let orbit = vec2(a.cos(), a.sin() * 0.35) * u * 1.4 * (1.0 - e);
                (out.lerp(b, e) + orbit, spin(e), 1.0, 1.0)
            }
            Style::Pigeons => {
                let e = smoothstep(k);
                (bezier(p.from, p.c1, p.c2, b, e), (t * 8.0 + i as f32).sin() * 0.15 * (1.0 - e), 1.0, 1.0)
            }
            Style::Classic | Style::Hands | Style::Dog | Style::Rake | Style::Shark => {
                let e = ease_out(k);
                (bezier(p.from, p.c1, p.c2, b, e), spin(e), 1.0, 1.0)
            }
        })
    }

    /// The cards on their way, and whoever is dealing them.
    pub fn paint(&self, painter: &egui::Painter, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let t = self.t();
        let size = self.cards.first().map_or(Vec2::ZERO, |d| d.to.size());
        // Behind the cards.
        match self.style {
            Style::Hands => self.paint_hands(painter, t, tex),
            Style::Shark => self.paint_ribbon(painter, t, tex),
            Style::Ufo => self.paint_beams(painter, t),
            Style::Rain => self.paint_rain(painter, t),
            Style::Tornado => {
                rage::paint_tornado(painter, self.area, self.card_w, tornado_start(self.area, self.card_w, self.side), -self.side, t);
            }
            Style::Magician => self.paint_smoke(painter, t),
            _ => {}
        }
        for i in 0..self.cards.len() {
            let Some((c, angle, scale, alpha)) = self.place(i, t) else { continue };
            let d = &self.cards[i];
            card(painter, tex(d.card, d.face_up), c, size * scale, angle, alpha);
        }
        // In front of them.
        match self.style {
            Style::Ufo => self.paint_ufo(painter, t),
            Style::Dog => self.paint_dog(painter, t, tex),
            Style::Magician => self.paint_wand(painter, t),
            Style::Cannon => self.paint_cannon(painter, t),
            Style::Rake => self.paint_rake(painter, t),
            Style::Pigeons => self.paint_pigeons(painter, t),
            _ => {}
        }
        if let Some(word) = self.style.flourish() {
            let since = t - self.landed_at();
            if (0.0..FLOURISH).contains(&since) {
                let a = (since / 0.15).min(1.0) * (1.0 - ((since - 0.7) / 0.4).clamp(0.0, 1.0));
                let pop = 1.0 + 0.15 * (1.0 - (since / 0.2).min(1.0));
                painter.text(
                    self.area.center_bottom() - vec2(0.0, self.area.height() * 0.18),
                    egui::Align2::CENTER_CENTER,
                    word,
                    egui::FontId::proportional(self.card_w * 0.4 * pop),
                    Color32::from_white_alpha((a * 230.0) as u8),
                );
            }
        }
    }

    /// Which card (if any) is being dealt in the slot at `t`, for dealers
    /// that move from spot to spot: (index, how far through its slot).
    fn slot(&self, t: f32, first: f32, gap: f32) -> (usize, f32) {
        let s = ((t - first) / gap).max(0.0);
        ((s.floor() as usize).min(self.cards.len().saturating_sub(1)), s.fract())
    }

    /// Follows spots in turn: at `spot(i)` for card i's slot, gliding to the
    /// next; coming in from `enter` before the first and leaving for `exit`
    /// after the last.
    fn tour(&self, t: f32, first: f32, gap: f32, enter: Pos2, exit: Pos2, spot: &dyn Fn(usize) -> Pos2) -> Pos2 {
        let n = self.cards.len();
        if n == 0 {
            return enter;
        }
        if t < first {
            return enter.lerp(spot(0), smoothstep(t / first.max(0.01)));
        }
        let (i, f) = self.slot(t, first, gap);
        let last_at = first + (n - 1) as f32 * gap;
        if t > last_at + 0.3 {
            return spot(n - 1).lerp(exit, smoothstep((t - last_at - 0.3) / 0.5).powi(2));
        }
        if i + 1 < n { spot(i).lerp(spot(i + 1), smoothstep(f * 1.6)) } else { spot(n - 1) }
    }

    // -----------------------------------------------------------------
    // Hands

    fn paint_hands(&self, painter: &egui::Painter, t: f32, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let Some(first) = self.cards.first() else { return };
        let deck = first.from;
        let u = self.card_w;
        let last = self.landed_at();
        let up = smoothstep(t / HANDS_IN) * (1.0 - smoothstep((t - last) / 0.35));
        if up <= 0.0 {
            return;
        }
        let drop = vec2(0.0, (1.0 - up) * self.area.height() * 0.6);
        let back = tex(first.card, false);
        let left = deck.center() + vec2(-u * 0.15, u * 0.55) + drop;
        if self.paths.iter().any(|p| t < p.start) {
            card(painter, back, deck.center() + drop, deck.size(), 0.0, 1.0);
        }
        hand(painter, left, u, -1.0);
        // The right hand flicks with every card.
        let flick = self.paths.iter().map(|p| t - p.start).filter(|&s| (0.0..0.12).contains(&s)).map(|s| (s / 0.12 * PI).sin()).fold(0.0, f32::max);
        let right = deck.center() + vec2(u * (0.45 + 0.35 * flick), u * (0.35 - 0.2 * flick)) + drop;
        hand(painter, right, u, 1.0);
    }

    // -----------------------------------------------------------------
    // Card shark: the ribbon spread

    /// The cards still waiting in the ribbon: swept out from the deck by one
    /// hand, then a wave rolls down it, then they leave one by one.
    fn paint_ribbon(&self, painter: &egui::Painter, t: f32, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let Some(first) = self.cards.first() else { return };
        let u = self.card_w;
        let n = self.cards.len();
        let size = first.to.size();
        let sweep = smoothstep(t / SPREAD);
        let left = self.area.left() + u;
        let reach = left + (self.area.width() - 2.0 * u) * sweep;
        for (i, (d, p)) in self.cards.iter().zip(&self.paths).enumerate() {
            if t >= p.start {
                continue;
            }
            let spot = p.from;
            if spot.x > reach {
                continue; // Not spread out this far yet.
            }
            // The wave: each card lifts and tips as it passes, left to right.
            let w = ((t - SPREAD) / WAVE - i as f32 / n as f32 * 0.6) / 0.4;
            let lift = if (0.0..1.0).contains(&w) { (w * PI).sin() } else { 0.0 };
            card(painter, tex(d.card, false), spot - vec2(0.0, lift * u * 0.5), size, -lift * 0.5, 1.0);
        }
        // The hand that spreads them, gliding along the ribbon.
        if t < SPREAD + 0.25 {
            let y = ribbon_spot(self.area, u, size.y, 0, n).y;
            let away = smoothstep((t - SPREAD) / 0.25);
            hand(painter, pos2(reach + u * 0.4, y + size.y * 0.2) + vec2(0.0, away * u * 4.0), u, 1.0);
        }
    }

    // -----------------------------------------------------------------
    // UFO

    fn ufo_at(&self, t: f32) -> Pos2 {
        let u = self.card_w;
        let enter = pos2(if self.side < 0.0 { self.area.left() - u * 3.0 } else { self.area.right() + u * 3.0 }, self.area.top() - u);
        let exit = pos2(if self.side < 0.0 { self.area.right() + u * 4.0 } else { self.area.left() - u * 4.0 }, self.area.top() - u * 2.0);
        self.tour(t, UFO_IN, UFO_SLOT * self.pace, enter, exit, &|i| self.cards[i].to.center() - vec2(0.0, u * 1.9))
    }

    fn paint_beams(&self, painter: &egui::Painter, t: f32) {
        let u = self.card_w;
        for i in 0..self.cards.len() {
            let k = (t - self.paths[i].start) / self.paths[i].dur;
            if !(0.0..1.0).contains(&k) {
                continue;
            }
            let to = self.cards[i].to;
            let top = to.center() - vec2(0.0, u * 1.6);
            let fade = (k * 4.0).min(1.0) * (1.0 - k).min(0.3) / 0.3;
            let beam = vec![top + vec2(-u * 0.25, 0.0), top + vec2(u * 0.25, 0.0), to.right_bottom() + vec2(u * 0.1, 0.0), to.left_bottom() - vec2(u * 0.1, 0.0)];
            painter.add(Shape::convex_polygon(beam, Color32::from_rgba_unmultiplied(190, 255, 170, (90.0 * fade) as u8), Stroke::NONE));
        }
    }

    fn paint_ufo(&self, painter: &egui::Painter, t: f32) {
        if t > self.end() {
            return;
        }
        let u = self.card_w;
        let c = self.ufo_at(t) + vec2(0.0, (t * 5.0).sin() * u * 0.05);
        painter.add(Shape::convex_polygon(ellipse(c - vec2(0.0, u * 0.18), u * 0.42, u * 0.36), Color32::from_rgba_unmultiplied(170, 220, 255, 220), Stroke::new(2.0, Color32::from_rgb(90, 130, 170))));
        painter.add(Shape::convex_polygon(ellipse(c, u * 1.05, u * 0.26), Color32::from_rgb(160, 166, 178), Stroke::new(2.0, Color32::from_rgb(70, 74, 84))));
        painter.add(Shape::convex_polygon(ellipse(c + vec2(0.0, u * 0.08), u * 0.55, u * 0.1), Color32::from_rgb(100, 104, 116), Stroke::NONE));
        for k in 0..7 {
            let x = (k as f32 - 3.0) / 3.0 * u * 0.85;
            let on = (t * 8.0 + k as f32 * 0.7).sin() > 0.0;
            let col = [Color32::from_rgb(255, 80, 80), Color32::from_rgb(255, 220, 80), Color32::from_rgb(120, 255, 140)][k % 3];
            painter.circle_filled(c + vec2(x, u * 0.02), u * 0.06, if on { col } else { col.gamma_multiply(0.35) });
        }
    }

    // -----------------------------------------------------------------
    // The dog

    fn paint_dog(&self, painter: &egui::Painter, t: f32, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let u = self.card_w;
        let Some(first) = self.cards.first() else { return };
        let enter = pos2(self.area.left() - u * 3.0, dog_stop(first.to, u).y);
        let exit = pos2(self.area.right() + u * 4.0, dog_stop(self.cards[self.cards.len() - 1].to, u).y);
        let body = self.tour(t, DOG_IN, DOG_SLOT * self.pace, enter, exit, &|i| dog_stop(self.cards[i].to, u));
        let n = self.cards.len();
        let last_at = DOG_IN + (n - 1) as f32 * DOG_SLOT * self.pace;
        let running = t < DOG_IN || t > last_at + 0.3;
        let pose = rage::DogPose {
            gallop: (t * if running { 22.0 } else { 14.0 }).sin() * if running { 1.0 } else { 0.5 },
            wag: (t * if t > last_at { 28.0 } else { 16.0 }).sin() * 0.5,
            sniff: 0.0,
            lift: 0.0,
            tongue: t > last_at,
        };
        let mouth = rage::draw_dog(painter, body, u, 1.0, pose);
        // A mouthful of cards until they are all delivered.
        if self.paths.iter().any(|p| t < p.start) {
            card(painter, tex(first.card, false), mouth + vec2(u * 0.1, u * 0.05), first.to.size() * 0.45, 0.4, 1.0);
        }
    }

    // -----------------------------------------------------------------
    // Magician

    fn wand_tip(&self, t: f32) -> Pos2 {
        let u = self.card_w;
        let enter = self.area.right_bottom() + vec2(u, u);
        let exit = self.area.right_bottom() + vec2(u * 2.0, u * 2.0);
        self.tour(t, WAND_IN, WAND_SLOT * self.pace, enter, exit, &|i| self.cards[i].to.center() - vec2(0.0, u * 0.2))
    }

    fn paint_wand(&self, painter: &egui::Painter, t: f32) {
        let u = self.card_w;
        if t > self.landed_at() + 0.9 {
            return;
        }
        // A tap: the tip dips at the start of each card's slot.
        let (_, f) = self.slot(t, WAND_IN, WAND_SLOT * self.pace);
        let tip = self.wand_tip(t) + vec2(0.0, (f * PI).sin() * u * 0.12);
        let grip = tip + vec2(u * 1.4, u * 1.5);
        painter.line_segment([grip, tip], Stroke::new(u * 0.09, Color32::from_rgb(20, 20, 24)));
        painter.line_segment([tip, tip + (grip - tip).normalized() * u * 0.25], Stroke::new(u * 0.1, Color32::WHITE));
        // White-gloved hand.
        painter.circle(grip, u * 0.3, Color32::WHITE, Stroke::new(2.0, Color32::from_gray(160)));
        painter.line_segment([grip + vec2(u * 0.2, u * 0.2), grip + vec2(u * 1.2, u * 1.4)], Stroke::new(u * 0.5, Color32::from_rgb(30, 20, 60)));
        // Sparkles off the tip.
        for k in 0..5 {
            let a = k as f32 / 5.0 * TAU + t * 6.0;
            painter.circle_filled(tip + vec2(a.cos(), a.sin()) * u * (0.15 + 0.1 * (t * 9.0 + k as f32).sin().abs()), u * 0.035, Color32::from_rgb(255, 236, 140));
        }
        // The top hat the cards come out of, by the deck.
        if let Some(first) = self.cards.first() {
            let base = first.from.center_bottom() + vec2(u * 1.25, -u * 0.1);
            painter.add(Shape::convex_polygon(ellipse(base, u * 0.6, u * 0.12), Color32::from_rgb(25, 25, 28), Stroke::NONE));
            painter.rect_filled(Rect::from_min_max(base + vec2(-u * 0.38, -u * 0.8), base + vec2(u * 0.38, 0.0)), 3.0, Color32::from_rgb(25, 25, 28));
            painter.rect_filled(Rect::from_min_max(base + vec2(-u * 0.38, -u * 0.3), base + vec2(u * 0.38, -u * 0.18)), 0.0, Color32::from_rgb(170, 30, 40));
        }
    }

    fn paint_smoke(&self, painter: &egui::Painter, t: f32) {
        let u = self.card_w;
        for (d, p) in self.cards.iter().zip(&self.paths) {
            let s = t - p.start;
            if !(0.0..0.45).contains(&s) {
                continue;
            }
            let f = s / 0.45;
            for k in 0..7 {
                let a = k as f32 / 7.0 * TAU;
                let c = d.to.center() + vec2(a.cos(), a.sin() * 0.7) * u * (0.3 + 0.6 * f);
                painter.circle_filled(c, u * (0.25 + 0.2 * f), Color32::from_gray(225).gamma_multiply(0.75 * (1.0 - f)));
            }
        }
    }

    // -----------------------------------------------------------------
    // Cannon

    fn paint_cannon(&self, painter: &egui::Painter, t: f32) {
        let u = self.card_w;
        let last = self.landed_at();
        let show = smoothstep(t / CANNON_IN) * (1.0 - smoothstep((t - last - 0.1) / 0.4));
        if show <= 0.0 {
            return;
        }
        let pivot = cannon_pivot(self.area, u) + vec2(0.0, (1.0 - show) * u * 4.0);
        // Aim at the card being fired (or about to be).
        let (i, _) = self.slot(t, CANNON_IN, CANNON_SLOT * self.pace);
        let target = self.paths.get(i).map_or(pivot - vec2(0.0, u), |p| p.c1);
        let aim = (target - pivot).normalized();
        let since = self.paths.get(i).map_or(1.0, |p| t - p.start);
        let recoil = if (0.0..0.08).contains(&since) { (1.0 - since / 0.08) * u * 0.25 } else { 0.0 };
        let muzzle = pivot + aim * (u * 1.3 - recoil);
        let breech = pivot - aim * (u * 0.4 + recoil);
        painter.line_segment([breech, muzzle], Stroke::new(u * 0.55, Color32::from_rgb(52, 54, 60)));
        painter.circle_filled(muzzle, u * 0.3, Color32::from_rgb(40, 42, 48));
        painter.circle_filled(muzzle, u * 0.16, Color32::from_rgb(12, 12, 14));
        painter.circle_filled(breech, u * 0.3, Color32::from_rgb(52, 54, 60));
        // Carriage and wheel.
        painter.add(Shape::convex_polygon(vec![pivot + vec2(-u * 0.7, u * 0.1), pivot + vec2(u * 0.7, u * 0.1), pivot + vec2(u * 0.5, u * 0.6), pivot + vec2(-u * 0.5, u * 0.6)], Color32::from_rgb(120, 76, 40), Stroke::new(2.0, Color32::from_rgb(70, 44, 22))));
        painter.circle(pivot + vec2(0.0, u * 0.5), u * 0.45, Color32::from_rgb(140, 92, 50), Stroke::new(3.0, Color32::from_rgb(70, 44, 22)));
        for k in 0..6 {
            let a = k as f32 / 6.0 * PI;
            let c = pivot + vec2(0.0, u * 0.5);
            painter.line_segment([c - vec2(a.cos(), a.sin()) * u * 0.42, c + vec2(a.cos(), a.sin()) * u * 0.42], Stroke::new(2.0, Color32::from_rgb(70, 44, 22)));
        }
        // Flash and smoke for each shot.
        for p in &self.paths {
            let s = t - p.start;
            if (0.0..0.07).contains(&s) {
                for k in 0..8 {
                    let a = k as f32 / 8.0 * TAU;
                    painter.line_segment([muzzle, muzzle + vec2(a.cos(), a.sin()) * u * 0.45], Stroke::new(3.0, Color32::from_rgb(255, 210, 80)));
                }
            }
            if (0.0..0.6).contains(&s) {
                let f = s / 0.6;
                painter.circle_filled(muzzle + aim * u * 0.6 * f - vec2(0.0, u * 0.4 * f), u * (0.2 + 0.35 * f), Color32::from_gray(200).gamma_multiply(0.5 * (1.0 - f)));
            }
        }
    }

    // -----------------------------------------------------------------
    // Rain

    fn paint_rain(&self, painter: &egui::Painter, t: f32) {
        let u = self.card_w;
        let fade = smoothstep(t / 0.3) * (1.0 - smoothstep((t - self.landed_at()) / 0.4));
        if fade <= 0.0 {
            return;
        }
        // Rain streaks.
        for k in 0..60 {
            let x = self.area.left() + self.area.width() * ((k as f32 * 0.618).fract());
            let y = self.area.top() + self.area.height() * ((k as f32 * 0.37 + t * 1.6).fract());
            painter.line_segment([pos2(x, y), pos2(x - u * 0.05, y + u * 0.35)], Stroke::new(1.5, Color32::from_rgba_unmultiplied(190, 210, 255, (110.0 * fade) as u8)));
        }
        // Grey clouds drifting along the top.
        for k in 0..5 {
            let x = self.area.left() + self.area.width() * (k as f32 + 0.5) / 5.0 + (t * 30.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
            let c = pos2(x, self.area.top() - u * 0.2);
            for (dx, dy, r) in [(-0.6, 0.1, 0.5), (0.0, -0.1, 0.65), (0.6, 0.1, 0.5)] {
                painter.circle_filled(c + vec2(dx * u, dy * u), u * r, Color32::from_rgba_unmultiplied(150, 156, 168, (230.0 * fade) as u8));
            }
        }
        // Little splashes where cards land.
        for (d, p) in self.cards.iter().zip(&self.paths) {
            let s = t - p.start - p.dur;
            if (0.0..0.3).contains(&s) {
                let f = s / 0.3;
                let r = d.to.width() * (0.55 + 0.3 * f);
                painter.add(Shape::closed_line(ellipse(d.to.center_bottom(), r, r * 0.22), Stroke::new(2.0, Color32::from_rgba_unmultiplied(200, 220, 255, (160.0 * (1.0 - f)) as u8))));
            }
        }
    }

    // -----------------------------------------------------------------
    // Croupier's rake

    fn paint_rake(&self, painter: &egui::Painter, t: f32) {
        let u = self.card_w;
        let last = self.landed_at();
        if t > last + 0.4 {
            return;
        }
        // Behind the card most recently set moving (or the last one home).
        let i = self.paths.iter().rposition(|p| t >= p.start).unwrap_or(0);
        let (c, dir) = match self.place(i, t) {
            Some((c, ..)) => {
                let p = &self.paths[i];
                let ahead = bezier(p.from, p.c1, p.c2, self.cards[i].to.center(), ease_out(((t - p.start) / p.dur + 0.05).min(1.0)));
                (c, (ahead - c).normalized())
            }
            None if t < self.paths[0].start => (self.cards[0].from.center(), vec2(1.0, 0.0)),
            None => (self.cards[i].to.center(), vec2(0.0, -1.0)),
        };
        let dir = if dir.is_finite() && dir.length() > 0.5 { dir } else { vec2(1.0, 0.0) };
        let away = (1.0 - smoothstep((t - last) / 0.4)).max(0.0);
        let head = c - dir * (self.cards[i].to.height() * 0.55 + u * 0.1);
        let across = vec2(-dir.y, dir.x);
        // The croupier stands off the bottom of the table.
        let croupier = pos2(self.area.center().x + self.side * self.area.width() * 0.3, self.area.bottom() + u * 3.0);
        let head = croupier.lerp(head, away);
        painter.line_segment([head, croupier], Stroke::new(u * 0.1, Color32::from_rgb(140, 96, 52)));
        painter.line_segment([head - across * u * 0.6, head + across * u * 0.6], Stroke::new(u * 0.14, Color32::from_rgb(110, 72, 36)));
    }

    // -----------------------------------------------------------------
    // Pigeons

    fn paint_pigeons(&self, painter: &egui::Painter, t: f32) {
        let u = self.card_w;
        for (i, (d, p)) in self.cards.iter().zip(&self.paths).enumerate() {
            let k = (t - p.start) / p.dur;
            if !(0.0..=1.6).contains(&k) {
                continue;
            }
            // Carrying the card, then (once it is down) off and away.
            let at = match self.place(i, t) {
                Some((c, ..)) => c - vec2(0.0, d.to.height() * 0.55),
                None => {
                    let s = k - 1.0;
                    d.to.center() - vec2(0.0, d.to.height() * 0.55) + vec2(self.side * s * u * 6.0, -s * u * 7.0)
                }
            };
            pigeon(painter, at, u * 0.55, (t * 18.0 + i as f32).sin(), if k > 1.0 { self.side } else { (d.to.center().x - p.from.x).signum() });
        }
    }
}

/// Where the dog stands to drop the card for spot `to`: just below it.
fn dog_stop(to: Rect, u: f32) -> Pos2 {
    to.center() + vec2(-u * 1.5, u * 1.15)
}

/// The dog's mouth relative to its body (facing right).
fn dog_mouth(u: f32, facing: f32) -> Vec2 {
    vec2(facing * u * 1.65, -u * 0.25)
}

/// Card `i` of `n` in the card shark's ribbon, low across the table.
fn ribbon_spot(area: Rect, u: f32, card_h: f32, i: usize, n: usize) -> Pos2 {
    let left = area.left() + u;
    let span = area.width() - 2.0 * u;
    let x = left + span * if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
    pos2(x, area.bottom() - card_h * 0.8)
}

fn cannon_pivot(area: Rect, u: f32) -> Pos2 {
    area.center_bottom() - vec2(0.0, u * 1.0)
}

/// The funnel starts off the `side` it comes from and crosses the table.
fn tornado_start(area: Rect, u: f32, side: f32) -> f32 {
    if side > 0.0 { area.right() + u * 3.0 } else { area.left() - u * 3.0 }
}

fn card(painter: &egui::Painter, tex: TextureId, center: Pos2, size: Vec2, angle: f32, alpha: f32) {
    let mut mesh = Mesh::with_texture(tex);
    mesh.add_rect_with_uv(Rect::from_center_size(center, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha((alpha * 255.0) as u8));
    if angle != 0.0 {
        mesh.rotate(Rot2::from_angle(angle), center);
    }
    painter.add(Shape::mesh(mesh));
}

fn ellipse(center: Pos2, rx: f32, ry: f32) -> Vec<Pos2> {
    (0..28)
        .map(|i| {
            let a = i as f32 / 28.0 * TAU;
            center + vec2(a.cos() * rx, a.sin() * ry)
        })
        .collect()
}

const SKIN: Color32 = Color32::from_rgb(226, 176, 136);
const SKIN_EDGE: Color32 = Color32::from_rgb(150, 100, 70);
const CUFF: Color32 = Color32::from_rgb(245, 245, 240);
const SLEEVE: Color32 = Color32::from_rgb(30, 30, 36);

/// A dealer's hand (white cuff, black sleeve running down out of view).
fn hand(painter: &egui::Painter, at: Pos2, u: f32, side: f32) {
    let wrist = at + vec2(side * u * 0.25, u * 0.55);
    let elbow = wrist + vec2(side * u * 0.6, u * 2.2);
    painter.line_segment([wrist, elbow], Stroke::new(u * 0.55, SLEEVE));
    painter.line_segment([wrist, wrist + (elbow - wrist).normalized() * u * 0.25], Stroke::new(u * 0.6, CUFF));
    painter.circle(at, u * 0.32, SKIN, Stroke::new(2.0, SKIN_EDGE));
    for k in 0..4 {
        let f = at + vec2(-side * u * 0.05 + (k as f32 - 1.5) * u * 0.14, -u * 0.28);
        painter.circle(f, u * 0.09, SKIN, Stroke::new(1.5, SKIN_EDGE));
    }
    painter.line_segment([at + vec2(side * u * 0.2, -u * 0.05), at + vec2(-side * u * 0.15, -u * 0.25)], Stroke::new(u * 0.14, SKIN));
}

/// A grey pigeon flying `facing` (-1 left, +1 right), wings at `flap`.
fn pigeon(painter: &egui::Painter, at: Pos2, s: f32, flap: f32, facing: f32) {
    let grey = Color32::from_rgb(150, 156, 170);
    let dark = Color32::from_rgb(80, 84, 96);
    let stroke = Stroke::new(1.5, dark);
    // Wings up or down.
    for w in [-0.3f32, 0.3] {
        let root = at + vec2(w * s, -s * 0.1);
        let tip = root + vec2(w * s * 1.6, -s * 1.1 * flap);
        painter.add(Shape::convex_polygon(vec![root - vec2(s * 0.3, 0.0), root + vec2(s * 0.3, 0.0), tip], grey, stroke));
    }
    painter.add(Shape::convex_polygon(ellipse(at, s * 0.8, s * 0.42), grey, stroke));
    let head = at + vec2(facing * s * 0.75, -s * 0.35);
    painter.circle(head, s * 0.3, Color32::from_rgb(120, 126, 140), stroke);
    // A green-purple sheen at the neck, eye and beak.
    painter.circle_filled(head + vec2(-facing * s * 0.15, s * 0.2), s * 0.16, Color32::from_rgb(90, 140, 110));
    painter.circle_filled(head + vec2(facing * s * 0.1, -s * 0.05), s * 0.06, Color32::from_rgb(230, 120, 40));
    painter.add(Shape::convex_polygon(vec![head + vec2(facing * s * 0.25, -s * 0.05), head + vec2(facing * s * 0.25, s * 0.08), head + vec2(facing * s * 0.5, s * 0.02)], Color32::from_rgb(60, 56, 52), Stroke::NONE));
    // Tail feathers.
    painter.add(Shape::convex_polygon(vec![at - vec2(facing * s * 0.6, s * 0.1), at - vec2(facing * s * 1.2, s * 0.2), at - vec2(facing * s * 1.15, -s * 0.15)], dark, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Suit;

    fn show(style: Style) -> DealShow {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        let deck = Rect::from_min_size(pos2(20.0, 20.0), vec2(80.0, 112.0));
        let cards = (0..28)
            .map(|i| Dealt {
                card: (1 + (i % 13) as u8, Suit::ALL[i % 4]),
                face_up: i % 3 == 0,
                from: deck,
                to: Rect::from_min_size(pos2(100.0 + 100.0 * (i % 7) as f32, 200.0 + 20.0 * (i / 7) as f32), vec2(80.0, 112.0)),
            })
            .collect();
        DealShow::new(style, cards, area, 80.0, 1.0, 3)
    }

    #[test]
    fn every_card_lands_flat_on_its_spot() {
        for style in Style::ALL {
            let s = show(style);
            for i in 0..s.cards.len() {
                let p = &s.paths[i];
                // Just before landing it is (almost) there, upright, full size.
                let (c, angle, scale, alpha) = s.place(i, p.start + p.dur * 0.999).expect("in flight");
                assert!(c.distance(s.cards[i].to.center()) < 2.0, "{style:?} card {i} lands at {c:?}");
                assert!(angle.abs() < 0.05 && (scale - 1.0).abs() < 0.01 && alpha > 0.99, "{style:?}: {angle} {scale} {alpha}");
                assert!(s.place(i, p.start - 0.01).is_none() && s.place(i, p.start + p.dur * 1.001).is_none());
            }
            assert!(s.end() < 5.0, "{style:?} takes {}", s.end());
            assert!(s.end() >= s.landed_at());
            assert!(s.hides(s.cards[0].card) || s.paths[0].start > 0.0);
        }
    }

    #[test]
    fn styles_round_trip_and_paint_throughout() {
        let ctx = egui::Context::default();
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        for style in Style::ALL {
            assert_eq!(Style::from_id(style.id()), Some(style));
            let s = show(style);
            for k in 0..60 {
                let t = k as f32 * 0.08;
                let _ = s.ufo_at(t);
                let _ = s.wand_tip(t);
                for i in 0..s.cards.len() {
                    let _ = s.place(i, t);
                }
            }
            s.paint(&painter, &mut |_, _| TextureId::default());
        }
    }

    #[test]
    fn big_deals_take_about_as_long_as_small_ones() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        let deck = Rect::from_min_size(pos2(20.0, 20.0), vec2(80.0, 112.0));
        let make = |n: usize, style| {
            let cards = (0..n)
                .map(|i| Dealt { card: ((1 + (i % 13) as u8) | (((i / 52) as u8) << 4), Suit::ALL[i % 4]), face_up: true, from: deck, to: Rect::from_min_size(pos2(100.0 + 50.0 * (i % 10) as f32, 200.0 + 10.0 * (i / 10) as f32), vec2(80.0, 112.0)) })
                .collect();
            DealShow::new(style, cards, area, 80.0, 1.0, 3)
        };
        for style in Style::ALL {
            let (small, big) = (make(28, style).landed_at(), make(54, style).landed_at());
            assert!(big < small * 1.25 + 0.3, "{style:?}: 28 cards {small}, 54 cards {big}");
        }
    }

    #[test]
    fn the_dog_works_left_to_right() {
        let s = show(Style::Dog);
        assert!(s.cards.windows(2).all(|w| w[0].to.center().x <= w[1].to.center().x));
    }
}
