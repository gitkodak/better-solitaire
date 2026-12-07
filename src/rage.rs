//! Rage quit: the crack the punch leaves in the table.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Pos2, Stroke, Vec2, vec2};

use crate::cards::SplitMix64;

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
