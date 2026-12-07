//! Rage quit: the crack the punch leaves in the table.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2, emath::Rot2, pos2, vec2};

use crate::cards::SplitMix64;

/// The ways to rage quit. One is picked at random each time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// A fist hits the table: it cracks and the cards blast away.
    Punch,
    /// An arm sweeps the table clear, side to side.
    Sweep,
    /// A boot kicks the table from below: it jumps and the cards fly up.
    Kick,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Punch, Style::Sweep, Style::Kick];

    /// A word for the result box.
    pub fn flavour(self) -> &'static str {
        match self {
            Style::Punch => "Wham.",
            Style::Sweep => "Swept clean.",
            Style::Kick => "Kicked over.",
        }
    }
}

/// Speed of the sweeping arm, in points per second.
pub const SWEEP_SPEED: f32 = 2600.0;
/// When the boot connects, after the rage quit starts (seconds).
pub const KICK_HIT: f32 = 0.15;
const KICK_HOLD: f32 = 0.08;
const KICK_BACK: f32 = 0.3;

const SKIN: Color32 = Color32::from_rgb(226, 176, 136);
const SKIN_EDGE: Color32 = Color32::from_rgb(150, 100, 70);
const SLEEVE: Color32 = Color32::from_rgb(52, 84, 140);

/// The arm sweeping across at height `y`, `t` seconds in. `start_x` is where
/// the hand starts (just off the table) and `dir` +1 or -1. Returns false once
/// the arm has gone.
pub fn paint_sweep(painter: &egui::Painter, area: Rect, card_w: f32, start_x: f32, dir: f32, y: f32, t: f32) -> bool {
    let hand_x = start_x + dir * SWEEP_SPEED * t;
    let arm_len = card_w * 4.0;
    // Gone once the shoulder is off the far side.
    let shoulder_x = hand_x - dir * arm_len;
    if (dir > 0.0 && shoulder_x > area.right() + card_w) || (dir < 0.0 && shoulder_x < area.left() - card_w) {
        return false;
    }
    let hand = pos2(hand_x, y);
    let shoulder = pos2(shoulder_x, y + card_w * 1.4);
    let elbow = hand.lerp(shoulder, 0.55);
    let thick = card_w * 0.55;
    // Speed lines behind the hand.
    for k in 0..4 {
        let off = (k as f32 - 1.5) * thick * 0.35;
        let a = pos2(hand.x - dir * card_w * (0.9 + 0.3 * k as f32), y + off);
        let b = pos2(a.x - dir * card_w * 1.6, a.y + card_w * 0.25);
        painter.line_segment([a, b], Stroke::new(2.0, Color32::from_white_alpha(90)));
    }
    // Sleeve (upper arm) then forearm, as thick rounded strokes.
    capsule(painter, elbow, shoulder, thick * 1.15, SLEEVE, Color32::from_rgb(30, 50, 90));
    capsule(painter, hand, elbow, thick, SKIN, SKIN_EDGE);
    // Fist with knuckles on the leading side.
    let r = thick * 0.75;
    painter.circle(hand, r, SKIN, Stroke::new(2.0, SKIN_EDGE));
    for k in 0..4 {
        let kp = hand + vec2(dir * r * 0.75, (k as f32 - 1.5) * r * 0.42);
        painter.circle(kp, r * 0.24, SKIN, Stroke::new(1.5, SKIN_EDGE));
    }
    true
}

/// The boot kicking up from the bottom edge at `x`, `t` seconds in.
/// Returns false once it has pulled back out of sight.
pub fn paint_kick(painter: &egui::Painter, area: Rect, card_w: f32, x: f32, t: f32) -> bool {
    let reach = area.height() * 0.32;
    let up = if t < KICK_HIT {
        (t / KICK_HIT).powi(2)
    } else if t < KICK_HIT + KICK_HOLD {
        1.0
    } else {
        1.0 - ((t - KICK_HIT - KICK_HOLD) / KICK_BACK).min(1.0)
    };
    if t > KICK_HIT + KICK_HOLD + KICK_BACK {
        return false;
    }
    let toe = pos2(x, area.bottom() + card_w * 0.4 - reach * up);
    let rot = Rot2::from_angle(-0.35);
    let at = |v: Vec2| toe + rot * v;
    let (w, len) = (card_w * 1.1, card_w * 3.2);
    let brown = Color32::from_rgb(92, 56, 30);
    let edge = Color32::from_rgb(45, 26, 12);
    // Shaft running down out of view, then the foot with its toe cap.
    let shaft = vec![at(vec2(-w * 0.5, w * 0.6)), at(vec2(w * 0.35, w * 0.6)), at(vec2(w * 0.35, len)), at(vec2(-w * 0.5, len))];
    painter.add(Shape::convex_polygon(shaft, brown, Stroke::new(2.0, edge)));
    let foot = vec![
        at(vec2(-w * 0.5, w * 0.7)),
        at(vec2(-w * 0.55, w * 0.1)),
        at(vec2(-w * 0.2, -w * 0.25)),
        at(vec2(w * 0.55, -w * 0.15)),
        at(vec2(w * 0.6, w * 0.35)),
        at(vec2(w * 0.35, w * 0.7)),
    ];
    painter.add(Shape::convex_polygon(foot, brown, Stroke::new(2.0, edge)));
    // Sole on the striking face, with tread.
    let sole = vec![at(vec2(-w * 0.2, -w * 0.25)), at(vec2(w * 0.55, -w * 0.15)), at(vec2(w * 0.5, -w * 0.32)), at(vec2(-w * 0.25, -w * 0.42))];
    painter.add(Shape::convex_polygon(sole, Color32::from_rgb(28, 24, 22), Stroke::NONE));
    for k in 0..4 {
        let u = -0.1 + 0.18 * k as f32;
        painter.line_segment([at(vec2(w * u, -w * 0.4)), at(vec2(w * (u + 0.05), -w * 0.22))], Stroke::new(1.5, Color32::from_gray(70)));
    }
    // Laces.
    for k in 0..4 {
        let yy = w * (0.75 + 0.45 * k as f32);
        painter.line_segment([at(vec2(-w * 0.3, yy)), at(vec2(w * 0.15, yy - w * 0.1))], Stroke::new(2.0, Color32::from_rgb(210, 190, 150)));
    }
    true
}

fn capsule(painter: &egui::Painter, a: Pos2, b: Pos2, width: f32, fill: Color32, edge: Color32) {
    painter.line_segment([a, b], Stroke::new(width + 3.0, edge));
    painter.circle_filled(a, (width + 3.0) / 2.0, edge);
    painter.circle_filled(b, (width + 3.0) / 2.0, edge);
    painter.line_segment([a, b], Stroke::new(width, fill));
    painter.circle_filled(a, width / 2.0, fill);
    painter.circle_filled(b, width / 2.0, fill);
}

/// Jagged lines radiating from the impact, relative to it, in points.
pub struct Crack {
    branches: Vec<Vec<Vec2>>,
    scale: f32,
}

fn unit(rng: &mut SplitMix64) -> f32 {
    (rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
}

impl Crack {
    /// `scale` is roughly a card width, so the crack fits the table size.
    pub fn new(seed: u64, scale: f32) -> Crack {
        let mut rng = SplitMix64::new(seed);
        let mut branches = Vec::new();
        let n = 7 + rng.below(4) as usize;
        for k in 0..n {
            let angle = TAU * (k as f32 + 0.6 * unit(&mut rng)) / n as f32;
            let len = scale * (1.5 + 3.5 * unit(&mut rng));
            grow(&mut branches, &mut rng, Vec2::ZERO, angle, len, scale, 0);
        }
        Crack { branches, scale }
    }

    /// Draws the crack grown to `progress` (0 to 1) around `impact`.
    pub fn paint(&self, painter: &egui::Painter, impact: Pos2, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        painter.circle_filled(impact, self.scale * 0.16, Color32::from_black_alpha(110));
        painter.circle_stroke(impact, self.scale * 0.22, Stroke::new(1.5, Color32::from_black_alpha(60)));
        let dark = Color32::from_black_alpha(210);
        let light = Color32::from_white_alpha(40);
        for branch in &self.branches {
            let shown = ((branch.len() as f32) * progress).ceil() as usize;
            for (i, seg) in branch.windows(2).take(shown.saturating_sub(1)).enumerate() {
                let taper = 1.0 - i as f32 / branch.len() as f32;
                let (a, b) = (impact + seg[0], impact + seg[1]);
                painter.line_segment([a, b], Stroke::new(0.8 + 3.0 * taper, dark));
                painter.line_segment([a + vec2(1.2, 1.2), b + vec2(1.2, 1.2)], Stroke::new(1.0, light));
            }
        }
    }

    #[cfg(test)]
    fn reach(&self) -> f32 {
        self.branches.iter().flatten().map(|p| p.length()).fold(0.0, f32::max)
    }
}

fn grow(out: &mut Vec<Vec<Vec2>>, rng: &mut SplitMix64, start: Vec2, angle: f32, len: f32, scale: f32, depth: u32) {
    let mut pts = vec![start];
    let (mut p, mut a, mut travelled) = (start, angle, 0.0);
    while travelled < len {
        let step = scale * (0.12 + 0.18 * unit(rng));
        a += (unit(rng) - 0.5) * 0.7;
        p += vec2(a.cos(), a.sin()) * step;
        travelled += step;
        pts.push(p);
        if depth < 2 && unit(rng) < 0.15 {
            let fork = if unit(rng) < 0.5 { -1.0 } else { 1.0 } * (0.4 + 0.6 * unit(rng));
            grow(out, rng, p, a + fork, (len - travelled) * 0.6, scale, depth + 1);
        }
    }
    out.push(pts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limbs_leave_the_table_when_done() {
        let ctx = egui::Context::default();
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        assert!(paint_sweep(&painter, area, 80.0, -80.0, 1.0, 300.0, 0.1));
        assert!(!paint_sweep(&painter, area, 80.0, -80.0, 1.0, 300.0, 2.0), "arm must leave");
        assert!(!paint_sweep(&painter, area, 80.0, 1080.0, -1.0, 300.0, 2.0), "and from the other side");
        assert!(paint_kick(&painter, area, 80.0, 500.0, KICK_HIT));
        assert!(!paint_kick(&painter, area, 80.0, 500.0, 1.0), "boot must pull back");
    }

    #[test]
    fn crack_is_deterministic_and_bounded() {
        let a = Crack::new(11, 100.0);
        let b = Crack::new(11, 100.0);
        assert_eq!(a.branches, b.branches);
        assert!(a.branches.len() >= 7);
        assert!(a.branches.iter().all(|br| br.len() >= 2));
        // Longest branch is 5 card widths plus a little wobble from forks.
        assert!(a.reach() < 100.0 * 6.0, "reach {}", a.reach());
        assert!(a.reach() > 100.0, "reach {}", a.reach());
        assert_ne!(Crack::new(12, 100.0).branches, a.branches);
    }
}
