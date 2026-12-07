//! The trash can: every card on the table is thrown into a can, and the can
//! can be tipped upside down and shaken to put them all back.
//!
//! Positions are in window coordinates (the can stays on the table).

use std::f32::consts::PI;
use std::time::Instant;

use eframe::egui::{
    self, Color32, Pos2, Rect, Shape, Stroke, TextureId, Vec2, emath::Rot2, epaint::Mesh, pos2, vec2,
};

use crate::anim::CardKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The can rises from the bottom of the table.
    Appear,
    /// Cards fly into it.
    Swallow,
    /// Lid shut; waiting for the player.
    Full,
    /// Turning upside down.
    Flip,
    /// Shaking.
    Shake,
    /// Cards fly back out to where they were.
    Return,
    /// Turning back over and sinking away.
    Leave,
    Done,
}

const APPEAR: f32 = 0.4;
const FLIGHT: f32 = 0.55;
const STAGGER_IN: f32 = 0.028;
const FLIP: f32 = 0.35;
const SHAKE: f32 = 0.75;
const STAGGER_OUT: f32 = 0.018;
const LEAVE: f32 = 0.45;

struct TrashCard {
    key: CardKey,
    face_up: bool,
    home: Rect,
    /// Which way it spins in flight.
    spin: f32,
}

pub struct TrashCan {
    phase: Phase,
    phase_start: Instant,
    cards: Vec<TrashCard>,
    /// Where the can stands (its body and lid), in window coordinates.
    rest: Rect,
    area: Rect,
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// Point on a quadratic curve from `a` to `b` that bulges up by `lift`.
fn arc(a: Pos2, b: Pos2, lift: f32, t: f32) -> Pos2 {
    let control = pos2((a.x + b.x) / 2.0, a.y.min(b.y) - lift);
    let u = 1.0 - t;
    pos2(
        u * u * a.x + 2.0 * u * t * control.x + t * t * b.x,
        u * u * a.y + 2.0 * u * t * control.y + t * t * b.y,
    )
}

impl TrashCan {
    /// `cards`: every card with whether it shows its face and where it is.
    pub fn new(cards: Vec<(CardKey, bool, Rect)>, area: Rect, card_w: f32) -> Self {
        let size = vec2(card_w * 1.5, card_w * 1.8);
        let rest = Rect::from_center_size(pos2(area.center().x, area.bottom() - size.y / 2.0 - card_w * 0.25), size);
        let cards = cards
            .into_iter()
            .enumerate()
            .map(|(i, (key, face_up, home))| TrashCard { key, face_up, home, spin: if i % 2 == 0 { 1.0 } else { -1.0 } })
            .collect();
        TrashCan { phase: Phase::Appear, phase_start: Instant::now(), cards, rest, area }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    fn t(&self) -> f32 {
        self.phase_start.elapsed().as_secs_f32()
    }

    fn go(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_start = Instant::now();
    }

    fn swallow_time(&self) -> f32 {
        self.cards.len() as f32 * STAGGER_IN + FLIGHT
    }

    fn return_time(&self) -> f32 {
        self.cards.len() as f32 * STAGGER_OUT + FLIGHT
    }

    /// Advances through the timed phases. (Full waits for `shake`.)
    pub fn step(&mut self) {
        let t = self.t();
        match self.phase {
            Phase::Appear if t >= APPEAR => self.go(Phase::Swallow),
            Phase::Swallow if t >= self.swallow_time() + 0.25 => self.go(Phase::Full),
            Phase::Flip if t >= FLIP => self.go(Phase::Shake),
            Phase::Shake if t >= SHAKE => self.go(Phase::Return),
            Phase::Return if t >= self.return_time() => self.go(Phase::Leave),
            Phase::Leave if t >= LEAVE => self.go(Phase::Done),
            _ => {}
        }
    }

    /// Tip it upside down and shake the cards back out.
    pub fn shake(&mut self) {
        if self.phase == Phase::Full {
            self.go(Phase::Flip);
        }
    }

    /// Is `p` on the can (to let a click on it shake it)?
    pub fn hit(&self, p: Pos2) -> bool {
        self.phase == Phase::Full && self.rest.expand(6.0).contains(p)
    }

    /// The can's centre and rotation right now.
    fn pose(&self) -> (Pos2, f32) {
        let t = self.t();
        let below = pos2(self.rest.center().x, self.area.bottom() + self.rest.height());
        match self.phase {
            Phase::Appear => (below.lerp(self.rest.center(), ease_out((t / APPEAR).min(1.0))), 0.0),
            Phase::Swallow | Phase::Full => (self.rest.center(), 0.0),
            Phase::Flip => (self.rest.center() - vec2(0.0, self.rest.height() * 0.25 * (t / FLIP).min(1.0)), PI * ease_in_out((t / FLIP).min(1.0))),
            Phase::Shake => {
                let k = 1.0 - (t / SHAKE).min(1.0);
                let lift = self.rest.center() - vec2(0.0, self.rest.height() * 0.25);
                (lift + vec2((t * 38.0).sin() * 10.0 * k, (t * 47.0).cos() * 6.0 * k), PI + (t * 31.0).sin() * 0.18 * k)
            }
            Phase::Return => (self.rest.center() - vec2(0.0, self.rest.height() * 0.25), PI),
            Phase::Leave => {
                let u = ease_in_out((t / LEAVE).min(1.0));
                let lift = self.rest.center() - vec2(0.0, self.rest.height() * 0.25);
                (lift.lerp(below, u), PI * (1.0 - u))
            }
            Phase::Done => (below, 0.0),
        }
    }

    /// Where cards enter or leave: the can's open end.
    fn mouth(&self) -> Pos2 {
        let (c, angle) = self.pose();
        c + Rot2::from_angle(angle) * vec2(0.0, -self.rest.height() * 0.5)
    }

    /// How open the lid is, 0 (shut) to 1.
    fn lid_open(&self) -> f32 {
        let t = self.t();
        match self.phase {
            Phase::Swallow => {
                let close_at = self.swallow_time();
                if t < 0.15 {
                    t / 0.15
                } else if t < close_at {
                    1.0
                } else {
                    // Slam shut with a little bounce.
                    let u = ((t - close_at) / 0.25).min(1.0);
                    ((1.0 - u) * (1.0 + (u * 12.0).sin() * 0.25)).max(0.0)
                }
            }
            Phase::Flip | Phase::Shake | Phase::Return => 1.0,
            _ => 0.0,
        }
    }

    pub fn paint(&self, painter: &egui::Painter, tex: &mut dyn FnMut(CardKey, bool) -> TextureId) {
        let t = self.t();
        let n = self.cards.len();
        let mouth = self.mouth();
        // Cards resting in place, then the can, then cards in the air.
        let mut flying = Vec::new();
        for (i, card) in self.cards.iter().enumerate() {
            let state = match self.phase {
                Phase::Appear => Some((card.home.center(), 1.0, 0.0)),
                Phase::Swallow => {
                    let u = (t - i as f32 * STAGGER_IN) / FLIGHT;
                    if u <= 0.0 {
                        Some((card.home.center(), 1.0, 0.0))
                    } else if u < 1.0 {
                        let e = ease_in_out(u);
                        flying.push((card, arc(card.home.center(), mouth, 140.0, e), 1.0 - 0.7 * e, card.spin * e * PI * 1.5));
                        None
                    } else {
                        None
                    }
                }
                Phase::Return => {
                    // Last in, first out.
                    let u = (t - (n - 1 - i) as f32 * STAGGER_OUT) / FLIGHT;
                    if u >= 1.0 {
                        Some((card.home.center(), 1.0, 0.0))
                    } else if u > 0.0 {
                        let e = ease_in_out(u);
                        flying.push((card, arc(mouth, card.home.center(), 90.0, e), 0.3 + 0.7 * e, card.spin * (1.0 - e) * PI * 1.5));
                        None
                    } else {
                        None
                    }
                }
                Phase::Leave | Phase::Done => Some((card.home.center(), 1.0, 0.0)),
                _ => None,
            };
            if let Some((center, scale, angle)) = state {
                draw_card(painter, tex(card.key, card.face_up), center, card.home.size() * scale, angle);
            }
        }
        if self.phase != Phase::Done {
            let (c, angle) = self.pose();
            paint_can(painter, c, self.rest.size(), angle, self.lid_open());
        }
        for (card, center, scale, angle) in flying {
            draw_card(painter, tex(card.key, card.face_up), center, card.home.size() * scale, angle);
        }
    }
}

fn draw_card(painter: &egui::Painter, tex: TextureId, center: Pos2, size: Vec2, angle: f32) {
    let mut mesh = Mesh::with_texture(tex);
    mesh.add_rect_with_uv(
        Rect::from_center_size(center, size),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    if angle != 0.0 {
        mesh.rotate(Rot2::from_angle(angle), center);
    }
    painter.add(Shape::mesh(mesh));
}

/// A metal bin with ridges and a hinged lid, drawn around `center`.
fn paint_can(painter: &egui::Painter, center: Pos2, size: Vec2, angle: f32, lid_open: f32) {
    let rot = Rot2::from_angle(angle);
    let at = |v: Vec2| center + rot * v;
    let (w, h) = (size.x, size.y);
    let body_top = -h * 0.36;
    let body_bottom = h * 0.5;
    let body = vec![
        at(vec2(-w * 0.46, body_top)),
        at(vec2(w * 0.46, body_top)),
        at(vec2(w * 0.38, body_bottom)),
        at(vec2(-w * 0.38, body_bottom)),
    ];
    let metal = Color32::from_rgb(150, 156, 163);
    let dark = Color32::from_rgb(78, 84, 92);
    painter.add(Shape::convex_polygon(body, metal, Stroke::new(2.0, dark)));
    for k in [-0.22, 0.0, 0.22] {
        painter.line_segment(
            [at(vec2(w * k * 1.05, body_top + h * 0.08)), at(vec2(w * k * 0.85, body_bottom - h * 0.08))],
            Stroke::new(3.0, Color32::from_rgb(118, 124, 131)),
        );
    }
    // Lid: hinged at its left end, swinging open.
    let hinge = vec2(-w * 0.52, body_top);
    let lid_rot = Rot2::from_angle(-lid_open * 1.9);
    let lid_at = |v: Vec2| at(hinge + lid_rot * (v - hinge));
    let lid = vec![
        lid_at(vec2(-w * 0.52, body_top)),
        lid_at(vec2(w * 0.52, body_top)),
        lid_at(vec2(w * 0.5, body_top - h * 0.07)),
        lid_at(vec2(-w * 0.5, body_top - h * 0.07)),
    ];
    painter.add(Shape::convex_polygon(lid, Color32::from_rgb(120, 126, 134), Stroke::new(2.0, dark)));
    let handle = vec![
        lid_at(vec2(-w * 0.12, body_top - h * 0.07)),
        lid_at(vec2(w * 0.12, body_top - h * 0.07)),
        lid_at(vec2(w * 0.1, body_top - h * 0.12)),
        lid_at(vec2(-w * 0.1, body_top - h * 0.12)),
    ];
    painter.add(Shape::convex_polygon(handle, dark, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Suit;

    fn can(n: usize) -> TrashCan {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        let cards = (0..n).map(|i| ((1 + (i % 13) as u8, Suit::ALL[i % 4]), true, Rect::from_min_size(pos2(i as f32 * 10.0, 50.0), vec2(80.0, 112.0)))).collect();
        TrashCan::new(cards, area, 80.0)
    }

    fn age(c: &mut TrashCan, secs: f32) {
        c.phase_start -= std::time::Duration::from_secs_f32(secs);
        c.step();
    }

    #[test]
    fn swallows_waits_then_shakes_everything_back() {
        let mut c = can(52);
        assert_eq!(c.phase(), Phase::Appear);
        age(&mut c, APPEAR);
        assert_eq!(c.phase(), Phase::Swallow);
        let swallow = c.swallow_time();
        age(&mut c, swallow + 0.3);
        assert_eq!(c.phase(), Phase::Full);
        age(&mut c, 60.0);
        assert_eq!(c.phase(), Phase::Full, "waits for the player");
        let inside = c.rest.center();
        assert!(c.hit(inside));
        c.shake();
        for expected in [Phase::Shake, Phase::Return, Phase::Leave, Phase::Done] {
            let d = match c.phase() {
                Phase::Flip => FLIP,
                Phase::Shake => SHAKE,
                Phase::Return => c.return_time(),
                _ => LEAVE,
            };
            age(&mut c, d + 0.01);
            assert_eq!(c.phase(), expected);
        }
        assert!(!c.hit(inside));
    }

    #[test]
    fn the_can_turns_upside_down_to_pour_out() {
        let mut c = can(3);
        c.go(Phase::Return);
        let (centre, angle) = c.pose();
        assert!((angle - PI).abs() < 1e-5);
        assert!(c.mouth().y > centre.y, "open end must face down when pouring");
        c.go(Phase::Swallow);
        let (centre, _) = c.pose();
        assert!(c.mouth().y < centre.y, "open end faces up when swallowing");
    }

    #[test]
    fn arc_hits_both_ends() {
        let (a, b) = (pos2(0.0, 100.0), pos2(200.0, 300.0));
        assert!(arc(a, b, 50.0, 0.0).distance(a) < 1e-4);
        assert!(arc(a, b, 50.0, 1.0).distance(b) < 1e-4);
        // Above the straight line between the ends (smaller y is higher).
        assert!(arc(a, b, 50.0, 0.5).y < (a.y + b.y) / 2.0, "bulges upward");
        assert!(arc(a, b, 0.0, 0.5).y < (a.y + b.y) / 2.0 + 1e-3);
    }
}
