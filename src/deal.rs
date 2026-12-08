//! Deal animations: how the cards arrive for a new game. Each style gives
//! every card a start time, a path from the deck to its place, a spin and
//! (for the UFO) a fade-in, and draws whatever is doing the dealing.

use std::f32::consts::TAU;
use std::time::Instant;

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, TextureId, Vec2, emath::Rot2, epaint::Mesh, pos2, vec2};

use crate::anim::CardKey;
use crate::cards::SplitMix64;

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
}

impl Style {
    pub const ALL: [Style; 4] = [Style::Classic, Style::Hands, Style::Ufo, Style::Pickup];

    pub fn name(self) -> &'static str {
        match self {
            Style::Classic => "Classic",
            Style::Hands => "Dealer's hands",
            Style::Ufo => "UFO",
            Style::Pickup => "52-card pickup",
        }
    }

    /// Stable name for the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Style::Classic => "classic",
            Style::Hands => "hands",
            Style::Ufo => "ufo",
            Style::Pickup => "pickup",
        }
    }

    pub fn from_id(id: &str) -> Option<Style> {
        Style::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Does every card fly (not just the ones being dealt)?
    pub fn moves_whole_deck(self) -> bool {
        self == Style::Pickup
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
    /// The UFO arrives from this side (-1 left, +1 right) and leaves by the
    /// other.
    side: f32,
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn bezier(a: Pos2, b: Pos2, c: Pos2, d: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    (a.to_vec2() * (u * u * u) + b.to_vec2() * (3.0 * u * u * t) + c.to_vec2() * (3.0 * u * t * t) + d.to_vec2() * (t * t * t)).to_pos2()
}

fn unit(rng: &mut SplitMix64) -> f32 {
    (rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
}

/// Hands come up from below over this long, and leave after the last card.
const HANDS_IN: f32 = 0.3;
const HANDS_GAP: f32 = 0.075;
/// The UFO flies in, then spends UFO_SLOT over each card.
const UFO_IN: f32 = 0.55;
const UFO_SLOT: f32 = 0.085;
const UFO_BEAM: f32 = 0.3;

impl DealShow {
    /// `speed` scales the whole show (1 at the default animation speed).
    pub fn new(style: Style, cards: Vec<Dealt>, area: Rect, card_w: f32, speed: f32, seed: u64) -> DealShow {
        let mut rng = SplitMix64::new(seed);
        let side = if rng.below(2) == 0 { -1.0 } else { 1.0 };
        let u = card_w;
        let paths = cards
            .iter()
            .enumerate()
            .map(|(k, d)| {
                let (a, b) = (d.from.center(), d.to.center());
                let k = k as f32;
                match style {
                    Style::Classic => Path { start: k * 0.054, dur: 0.18, c1: a.lerp(b, 0.33), c2: a.lerp(b, 0.66), turns: 0.0 },
                    Style::Hands => Path {
                        start: HANDS_IN + k * HANDS_GAP,
                        dur: 0.24,
                        c1: a.lerp(b, 0.33) - vec2(0.0, u * 0.7),
                        c2: a.lerp(b, 0.7) - vec2(0.0, u * 0.4),
                        turns: 1.0,
                    },
                    Style::Ufo => {
                        let beam_top = b - vec2(0.0, u * 1.6);
                        Path { start: UFO_IN + k * UFO_SLOT, dur: UFO_BEAM, c1: beam_top, c2: beam_top.lerp(b, 0.5), turns: 0.0 }
                    }
                    Style::Pickup => {
                        // Up in the air every which way, then (somehow)
                        // straight into place.
                        let c1 = pos2(area.left() + area.width() * unit(&mut rng), area.top() - area.height() * (0.1 + 0.5 * unit(&mut rng)));
                        let c2 = pos2(area.left() + area.width() * unit(&mut rng), area.top() + area.height() * unit(&mut rng));
                        let spin = (2.0 + 3.0 * unit(&mut rng)).round() * if rng.below(2) == 0 { -1.0 } else { 1.0 };
                        Path { start: 0.15 * unit(&mut rng), dur: 1.7 + 0.8 * unit(&mut rng), c1, c2, turns: spin }
                    }
                }
            })
            .collect();
        DealShow { style, started: Instant::now(), cards, paths, rate: 1.0 / speed.max(0.05), area, card_w, side }
    }

    fn t(&self) -> f32 {
        self.started.elapsed().as_secs_f32() * self.rate
    }

    /// When the last card lands.
    fn landed_at(&self) -> f32 {
        self.paths.iter().map(|p| p.start + p.dur).fold(0.0, f32::max)
    }

    /// When the dealer has gone too.
    fn end(&self) -> f32 {
        self.landed_at()
            + match self.style {
                Style::Hands => 0.35,
                Style::Ufo => 0.45,
                // A moment to take in the impossible.
                Style::Pickup => 1.1,
                Style::Classic => 0.0,
            }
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
        let (a, b) = (d.from.center(), d.to.center());
        match self.style {
            Style::Ufo => {
                // Materialising in the beam as it comes down.
                let e = ease_out(k);
                Some((bezier(p.c1, p.c1, p.c2, b, e), 0.0, 0.3 + 0.7 * e, 0.25 + 0.75 * e))
            }
            Style::Pickup => {
                let e = smoothstep(k);
                Some((bezier(a, p.c1, p.c2, b, e), p.turns * TAU * (1.0 - e), 1.0, 1.0))
            }
            Style::Classic | Style::Hands => {
                let e = ease_out(k);
                Some((bezier(a, p.c1, p.c2, b, e), p.turns * TAU * (1.0 - e), 1.0, 1.0))
            }
        }
    }

    /// The cards on their way, and whoever is dealing them.
    pub fn paint(&self, painter: &egui::Painter, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let t = self.t();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let size = self.cards.first().map_or(Vec2::ZERO, |d| d.to.size());
        match self.style {
            Style::Hands => self.paint_hands(painter, t, tex),
            Style::Ufo => self.paint_beams(painter, t),
            _ => {}
        }
        for i in 0..self.cards.len() {
            let Some((c, angle, scale, alpha)) = self.place(i, t) else { continue };
            let d = &self.cards[i];
            let mut mesh = Mesh::with_texture(tex(d.card, d.face_up));
            let tint = Color32::from_white_alpha((alpha * 255.0) as u8);
            mesh.add_rect_with_uv(Rect::from_center_size(c, size * scale), uv, tint);
            if angle != 0.0 {
                mesh.rotate(Rot2::from_angle(angle), c);
            }
            painter.add(Shape::mesh(mesh));
        }
        if self.style == Style::Ufo {
            self.paint_ufo(painter, t);
        }
        if self.style == Style::Pickup {
            let since = t - self.landed_at();
            if (0.0..1.1).contains(&since) {
                let a = (since / 0.15).min(1.0) * (1.0 - ((since - 0.7) / 0.4).clamp(0.0, 1.0));
                let pop = 1.0 + 0.15 * (1.0 - (since / 0.2).min(1.0));
                painter.text(
                    self.area.center_bottom() - vec2(0.0, self.area.height() * 0.18),
                    egui::Align2::CENTER_CENTER,
                    "Nailed it.",
                    egui::FontId::proportional(self.card_w * 0.4 * pop),
                    Color32::from_white_alpha((a * 230.0) as u8),
                );
            }
        }
    }

    // -----------------------------------------------------------------
    // Hands

    fn paint_hands(&self, painter: &egui::Painter, t: f32, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let Some(deck) = self.cards.first().map(|d| d.from) else { return };
        let u = self.card_w;
        let last = self.landed_at();
        // Up from below, then away again when done.
        let up = smoothstep(t / HANDS_IN) * (1.0 - smoothstep((t - last) / 0.35));
        if up <= 0.0 {
            return;
        }
        let drop = vec2(0.0, (1.0 - up) * self.area.height() * 0.6);
        // The deck in the left hand while cards remain.
        let left = deck.center() + vec2(-u * 0.15, u * 0.55) + drop;
        let remaining = self.paths.iter().filter(|p| t < p.start).count();
        if remaining > 0 {
            if let Some(d) = self.cards.first() {
                let rect = Rect::from_center_size(deck.center() + drop, deck.size());
                painter.image(tex(d.card, false), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        hand(painter, left, u, -1.0);
        // The right hand flicks with every card.
        let flick = self.paths.iter().map(|p| t - p.start).filter(|&s| (0.0..0.12).contains(&s)).map(|s| (s / 0.12 * std::f32::consts::PI).sin()).fold(0.0, f32::max);
        let right = deck.center() + vec2(u * (0.45 + 0.35 * flick), u * (0.35 - 0.2 * flick)) + drop;
        hand(painter, right, u, 1.0);
    }

    // -----------------------------------------------------------------
    // UFO

    /// Where the saucer hovers at `t`: in from off the table, over each card
    /// in turn, then off the other way.
    fn ufo_at(&self, t: f32) -> Pos2 {
        let u = self.card_w;
        let hover = |i: usize| self.cards[i].to.center() - vec2(0.0, u * 1.9);
        let enter = pos2(if self.side < 0.0 { self.area.left() - u * 3.0 } else { self.area.right() + u * 3.0 }, self.area.top() - u);
        let exit = pos2(if self.side < 0.0 { self.area.right() + u * 4.0 } else { self.area.left() - u * 4.0 }, self.area.top() - u * 2.0);
        if self.cards.is_empty() {
            return enter;
        }
        if t < UFO_IN {
            return enter.lerp(hover(0), smoothstep(t / UFO_IN));
        }
        let n = self.cards.len();
        let slot = (t - UFO_IN) / UFO_SLOT;
        let i = slot.floor() as usize;
        if i + 1 < n {
            return hover(i).lerp(hover(i + 1), smoothstep(slot.fract() * 1.6));
        }
        let since = t - (UFO_IN + (n - 1) as f32 * UFO_SLOT) - UFO_BEAM;
        if since < 0.0 {
            return hover(n - 1);
        }
        hover(n - 1).lerp(exit, smoothstep(since / 0.45).powi(2))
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
        // Dome, saucer, and blinking lights round the rim.
        painter.add(Shape::convex_polygon(ellipse(c - vec2(0.0, u * 0.18), u * 0.42, u * 0.36), Color32::from_rgba_unmultiplied(170, 220, 255, 220), Stroke::new(2.0, Color32::from_rgb(90, 130, 170))));
        painter.add(Shape::convex_polygon(ellipse(c, u * 1.05, u * 0.26), Color32::from_rgb(160, 166, 178), Stroke::new(2.0, Color32::from_rgb(70, 74, 84))));
        painter.add(Shape::convex_polygon(ellipse(c + vec2(0.0, u * 0.08), u * 0.55, u * 0.1), Color32::from_rgb(100, 104, 116), Stroke::NONE));
        for k in 0..7 {
            let x = (k as f32 - 3.0) / 3.0 * u * 0.85;
            let on = ((t * 8.0 + k as f32 * 0.7).sin() > 0.0) as u8;
            let col = [Color32::from_rgb(255, 80, 80), Color32::from_rgb(255, 220, 80), Color32::from_rgb(120, 255, 140)][k % 3];
            painter.circle_filled(c + vec2(x, u * 0.02), u * 0.06, if on == 1 { col } else { col.gamma_multiply(0.35) });
        }
    }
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
    // Thumb across the top.
    painter.line_segment([at + vec2(side * u * 0.2, -u * 0.05), at + vec2(-side * u * 0.15, -u * 0.25)], Stroke::new(u * 0.14, SKIN));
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
                assert!(angle.abs() < 0.05 && (scale - 1.0).abs() < 0.01 && alpha > 0.99, "{style:?}");
                assert!(s.place(i, p.start - 0.01).is_none() && s.place(i, p.start + p.dur * 1.001).is_none());
            }
            assert!(s.end() < 4.0, "{style:?} takes {}", s.end());
            // Hidden from the table until landed, then not.
            assert!(s.hides(s.cards[0].card));
        }
    }

    #[test]
    fn styles_round_trip_and_paint() {
        let ctx = egui::Context::default();
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        for style in Style::ALL {
            assert_eq!(Style::from_id(style.id()), Some(style));
            let s = show(style);
            for k in 0..50 {
                let t = k as f32 * 0.08;
                // Paint through the whole show via the time-based helpers.
                let _ = s.ufo_at(t);
                for i in 0..s.cards.len() {
                    let _ = s.place(i, t);
                }
            }
            s.paint(&painter, &mut |_, _| TextureId::default());
        }
    }
}
