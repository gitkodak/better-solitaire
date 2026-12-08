//! Rage quit: the crack the punch leaves in the table.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, TextureId, Vec2, emath::Rot2, epaint::Mesh, pos2, vec2};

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
    /// Hands flip the whole table up and over.
    Flip,
    /// A karate chop splits the table in two.
    Chop,
    /// A gust of wind blows the cards away like leaves.
    Wind,
    /// A cat jumps on the table and deals with the cards.
    Cat,
}

impl Style {
    pub const ALL: [Style; 7] = [Style::Punch, Style::Sweep, Style::Kick, Style::Flip, Style::Chop, Style::Wind, Style::Cat];

    /// A word for the result box.
    pub fn flavour(self) -> &'static str {
        match self {
            Style::Punch => "Wham.",
            Style::Sweep => "Swept clean.",
            Style::Kick => "Kicked over.",
            Style::Flip => "Table flipped.",
            Style::Chop => "Hi-yah!",
            Style::Wind => "Gone with the wind.",
            Style::Cat => "The cat has opinions, and left one on the table.",
        }
    }

    /// Stable name for the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Style::Punch => "punch",
            Style::Sweep => "sweep",
            Style::Kick => "kick",
            Style::Flip => "flip",
            Style::Chop => "chop",
            Style::Wind => "wind",
            Style::Cat => "cat",
        }
    }

    pub fn from_id(id: &str) -> Option<Style> {
        Style::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// Picks the next style from a shuffle bag: every style once, in random
/// order, before any repeats, and a new bag never starts with the style
/// that ended the last one. `bag` holds what is left of the current round.
pub fn next_style(bag: &mut Vec<Style>, last: Option<Style>, rng: &mut SplitMix64) -> Style {
    if bag.is_empty() {
        let mut fresh = Style::ALL.to_vec();
        for i in (1..fresh.len()).rev() {
            fresh.swap(i, rng.below(i as u64 + 1) as usize);
        }
        // The bag is used from the end; keep `last` away from the end.
        if fresh.len() > 1 && fresh.last().copied() == last {
            let n = fresh.len();
            fresh.swap(n - 1, rng.below(n as u64 - 1) as usize);
        }
        *bag = fresh;
    }
    bag.pop().expect("bag refilled above")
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
    let tip = pos2(x, area.bottom() + card_w * 0.4 - reach * up);
    // A side-on boot, toe pointing up and a little forward, drawn in its own
    // frame: +y runs down the leg, the sole faces -x... then tilted.
    let rot = Rot2::from_angle(0.3);
    let u = card_w;
    let at = |v: Vec2| tip + rot * (v * u);
    let leather = Color32::from_rgb(110, 66, 34);
    let edge = Color32::from_rgb(48, 28, 14);
    let sole = Color32::from_rgb(30, 26, 24);
    // Leg of the boot (shaft) running down out of view.
    let shaft = vec![at(vec2(-0.05, 0.9)), at(vec2(0.75, 0.9)), at(vec2(0.8, 3.6)), at(vec2(-0.1, 3.6))];
    painter.add(Shape::convex_polygon(shaft, leather, Stroke::new(2.0, edge)));
    // Foot: from the heel (bottom right) up to the toe (top left).
    let foot = vec![
        at(vec2(0.75, 1.35)),
        at(vec2(-0.05, 1.35)),
        at(vec2(-0.35, 0.5)),
        at(vec2(-0.3, 0.12)),
        at(vec2(0.05, -0.02)),
        at(vec2(0.45, 0.25)),
        at(vec2(0.75, 0.9)),
    ];
    painter.add(Shape::convex_polygon(foot, leather, Stroke::new(2.0, edge)));
    // Rounded toe cap.
    painter.circle(at(vec2(-0.12, 0.18)), u * 0.24, leather, Stroke::new(2.0, edge));
    // Thick sole along the striking (left) side, with a heel block.
    let sole_poly = vec![at(vec2(-0.32, 0.12)), at(vec2(-0.2, 0.0)), at(vec2(-0.05, 0.05)), at(vec2(-0.18, 0.2)), at(vec2(-0.45, 0.55))];
    painter.add(Shape::convex_polygon(sole_poly, sole, Stroke::NONE));
    let heel = vec![at(vec2(-0.48, 0.55)), at(vec2(-0.3, 0.55)), at(vec2(-0.12, 1.35)), at(vec2(-0.3, 1.35))];
    painter.add(Shape::convex_polygon(heel, sole, Stroke::NONE));
    // Laces up the front of the shaft and a pull tab at the top.
    for k in 0..5 {
        let yy = 0.55 + 0.38 * k as f32;
        painter.line_segment([at(vec2(0.45, yy)), at(vec2(0.78, yy + 0.08))], Stroke::new(2.0, Color32::from_rgb(222, 205, 160)));
    }
    painter.line_segment([at(vec2(-0.05, 0.9)), at(vec2(0.75, 0.9))], Stroke::new(3.0, edge));
    true
}

// ---------------------------------------------------------------------
// Table flip

/// When the hands start lifting, and how long the flip takes (seconds).
pub const FLIP_START: f32 = 0.18;
pub const FLIP_TIME: f32 = 0.75;

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far the table has turned over, 0 to PI.
pub fn flip_angle(t: f32) -> f32 {
    smoothstep((t - FLIP_START) / FLIP_TIME) * std::f32::consts::PI
}

fn paint_floor(painter: &egui::Painter, area: Rect) {
    painter.rect_filled(area, 0.0, Color32::from_rgb(58, 42, 30));
    let plank = area.height() / 7.0;
    let mut y = area.top() + plank;
    while y < area.bottom() {
        painter.line_segment([pos2(area.left(), y), pos2(area.right(), y)], Stroke::new(2.0, Color32::from_rgb(40, 28, 20)));
        y += plank;
    }
}

/// A textured quad from four corners (clockwise from top left) and its UVs.
fn quad(painter: &egui::Painter, tex: TextureId, pts: [Pos2; 4], uv: [Pos2; 4], tint: Color32) {
    let mut mesh = Mesh::with_texture(tex);
    for (p, t) in pts.iter().zip(uv) {
        mesh.vertices.push(egui::epaint::Vertex { pos: *p, uv: t, color: tint });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

/// Draws the table flipping up and over its far edge, in place of the
/// normal table. `felt` is the table texture repeated every `tile` points.
pub fn paint_flip_table(painter: &egui::Painter, area: Rect, felt: TextureId, tile: f32, t: f32) {
    paint_floor(painter, area);
    let a = flip_angle(t);
    if a >= std::f32::consts::PI - 0.02 {
        return;
    }
    let (w, h) = (area.width(), area.height());
    let near_y = area.top() + h * a.cos();
    let spread = w * 0.5 * (1.0 + 0.35 * a.sin());
    let cx = area.center().x;
    let pts = [area.left_top(), area.right_top(), pos2(cx + spread, near_y), pos2(cx - spread, near_y)];
    let (u, v) = (w / tile, h / tile);
    if a.cos() >= 0.0 {
        // Felt side, darkening as it tilts away from the light.
        let shade = (255.0 * (0.55 + 0.45 * a.cos())) as u8;
        let uv = [pos2(0.0, 0.0), pos2(u, 0.0), pos2(u, v), pos2(0.0, v)];
        quad(painter, felt, pts, uv, Color32::from_rgb(shade, shade, shade));
    } else {
        // Underside: plain wood.
        let wood = Color32::from_rgb(120, 82, 48);
        painter.add(Shape::convex_polygon(pts.to_vec(), wood, Stroke::new(2.0, Color32::from_rgb(70, 46, 26))));
    }
}

/// The two hands gripping the near edge of the flipping table.
pub fn paint_flip_hands(painter: &egui::Painter, area: Rect, card_w: f32, t: f32) {
    let a = flip_angle(t);
    if a > 2.0 {
        return;
    }
    let rise = smoothstep(t / FLIP_START);
    let near_y = area.top() + area.height() * a.cos();
    let spread = area.width() * 0.5 * (1.0 + 0.35 * a.sin());
    let y = if t < FLIP_START { area.bottom() + card_w * (1.0 - rise) } else { near_y };
    for side in [-1.0, 1.0] {
        let x = area.center().x + side * spread * 0.62;
        paint_hand(painter, pos2(x, y), card_w * 0.5, side);
    }
}

fn paint_hand(painter: &egui::Painter, at: Pos2, r: f32, side: f32) {
    // Palm below the edge, fingers curled over it.
    capsule(painter, at + vec2(0.0, r * 1.2), at + vec2(-side * r * 0.4, r * 3.5), r * 1.1, SLEEVE, Color32::from_rgb(30, 50, 90));
    painter.circle(at + vec2(0.0, r * 0.6), r, SKIN, Stroke::new(2.0, SKIN_EDGE));
    for k in 0..4 {
        let fx = at.x + (k as f32 - 1.5) * r * 0.48;
        painter.circle(pos2(fx, at.y - r * 0.15), r * 0.26, SKIN, Stroke::new(1.5, SKIN_EDGE));
    }
}

// ---------------------------------------------------------------------
// Karate chop

/// The hand lands, then the halves part for SPLIT_TIME.
pub const CHOP_HIT: f32 = 0.16;
pub const SPLIT_TIME: f32 = 0.55;

/// The jagged split line, top to bottom, as x offsets from the chop.
pub fn chop_seam(seed: u64, area: Rect, card_w: f32) -> Vec<Pos2> {
    let mut rng = SplitMix64::new(seed);
    let steps = 14;
    (0..=steps)
        .map(|i| {
            let y = area.top() + area.height() * i as f32 / steps as f32;
            let jitter = if i == 0 || i == steps { 0.0 } else { (unit(&mut rng) - 0.5) * card_w * 0.5 };
            pos2(jitter, y)
        })
        .collect()
}

/// How far apart the halves have moved, 0 to 1.
fn split(t: f32) -> f32 {
    smoothstep((t - CHOP_HIT) / SPLIT_TIME)
}

/// Draws the table split at `x` (the seam is offsets from it), in place of
/// the normal table.
pub fn paint_chop_table(painter: &egui::Painter, area: Rect, felt: TextureId, tile: f32, x: f32, seam: &[Pos2], t: f32) {
    let s = split(t);
    if s <= 0.0 {
        return; // Still whole: the normal table is drawn.
    }
    paint_floor(painter, area);
    for side in [-1.0f32, 1.0] {
        // Each half slides out and tips a little about its outer bottom corner.
        let pivot = if side < 0.0 { area.left_bottom() } else { area.right_bottom() };
        let rot = Rot2::from_angle(side * s * 0.07);
        let shift = vec2(side * s * area.width() * 0.06, s * area.height() * 0.03);
        let place = |p: Pos2| pivot + rot * (p - pivot) + shift;
        // The half as a strip of quads along the seam, so its inner edge is jagged.
        for pair in seam.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (inner_a, inner_b) = (pos2(x + a.x, a.y), pos2(x + b.x, b.y));
            let (outer_a, outer_b) = if side < 0.0 {
                (pos2(area.left(), a.y), pos2(area.left(), b.y))
            } else {
                (pos2(area.right(), a.y), pos2(area.right(), b.y))
            };
            let pts = [outer_a, inner_a, inner_b, outer_b];
            let uv = pts.map(|p| pos2((p.x - area.left()) / tile, (p.y - area.top()) / tile));
            quad(painter, felt, pts.map(place), uv, Color32::WHITE);
        }
        let edge: Vec<Pos2> = seam.iter().map(|p| place(pos2(x + p.x, p.y))).collect();
        painter.add(Shape::line(edge, Stroke::new(3.0, Color32::from_rgb(20, 40, 26))));
    }
}

/// The flat hand coming down edge-first on `x`, then lifting away.
pub fn paint_chop_hand(painter: &egui::Painter, area: Rect, card_w: f32, x: f32, t: f32) {
    let hit_y = area.top() + area.height() * 0.45;
    let y = if t < CHOP_HIT {
        let k = smoothstep(t / CHOP_HIT);
        area.top() - card_w * 3.0 + (hit_y - area.top() + card_w * 3.0) * k
    } else {
        let back = ((t - CHOP_HIT - 0.15) / 0.3).clamp(0.0, 1.0);
        hit_y - back * (hit_y - area.top() + card_w * 4.0)
    };
    if t > CHOP_HIT + 0.5 {
        return;
    }
    let w = card_w * 0.5;
    // Forearm up out of view, then the flat hand with its edge down.
    capsule(painter, pos2(x + w * 0.2, y - card_w * 1.0), pos2(x + w * 0.6, y - card_w * 3.5), w * 1.2, SLEEVE, Color32::from_rgb(30, 50, 90));
    let hand = vec![pos2(x - w * 0.35, y), pos2(x + w * 0.35, y), pos2(x + w * 0.55, y - card_w * 1.2), pos2(x - w * 0.15, y - card_w * 1.25)];
    painter.add(Shape::convex_polygon(hand, SKIN, Stroke::new(2.0, SKIN_EDGE)));
    // Thumb tucked along the side.
    capsule(painter, pos2(x + w * 0.4, y - card_w * 0.9), pos2(x + w * 0.55, y - card_w * 0.5), w * 0.3, SKIN, SKIN_EDGE);
    if (CHOP_HIT..CHOP_HIT + 0.2).contains(&t) {
        // Impact lines.
        for k in [-1.0, 1.0] {
            for j in 0..3 {
                let a = pos2(x + k * w * (0.9 + 0.5 * j as f32), hit_y - card_w * 0.1 * j as f32);
                painter.line_segment([a, a + vec2(k * w * 0.8, -w * 0.4)], Stroke::new(2.5, Color32::from_white_alpha(170)));
            }
        }
    }
}

// ---------------------------------------------------------------------
// Gust of wind

pub const WIND_SPEED: f32 = 1200.0;

/// Wavy wind lines blowing across from `start_x` in direction `dir`.
/// Returns false once they have blown past.
pub fn paint_wind(painter: &egui::Painter, area: Rect, card_w: f32, start_x: f32, dir: f32, t: f32) -> bool {
    let front = start_x + dir * WIND_SPEED * t;
    let mut any = false;
    for k in 0..9 {
        let lag = (k as f32 * 0.37).fract() * card_w * 4.0 + k as f32 * card_w * 0.2;
        let head = front - dir * lag;
        let len = card_w * (2.0 + (k % 3) as f32);
        let y = area.top() + area.height() * (0.12 + 0.09 * k as f32);
        if (dir > 0.0 && head - len > area.right()) || (dir < 0.0 && head + len < area.left()) {
            continue;
        }
        any = true;
        let pts: Vec<Pos2> = (0..=16)
            .map(|i| {
                let f = i as f32 / 16.0;
                let px = head - dir * len * f;
                pos2(px, y + (f * 9.0 + t * 8.0 + k as f32).sin() * card_w * 0.12)
            })
            .collect();
        painter.add(Shape::line(pts, Stroke::new(3.5, Color32::from_white_alpha(160))));
    }
    any || t < 0.2
}

// ---------------------------------------------------------------------
// Cat

/// Cat timeline (seconds): leap in, a frenzy of swats that scatters every
/// card, a squat, a deposit, and a proud exit.
pub const CAT_LAND: f32 = 0.6;
/// Swat moments; the paw alternates sides, starting with `first` (see
/// `cat_swat_dir`).
pub const CAT_SWATS: [f32; 8] = [0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.2];
/// Any card the swats missed slides off from here (none normally).
pub const CAT_SQUAT: f32 = 2.6;
pub const CAT_POOP: f32 = 3.1;
pub const CAT_LEAVE: f32 = 3.9;
const CAT_WALK: f32 = 1.3;
/// The result box waits until the cat has gone.
pub const CAT_DONE: f32 = CAT_LEAVE + CAT_WALK;

/// Which way swat `i` goes, given the first one's direction.
pub fn cat_swat_dir(i: usize, first: f32) -> f32 {
    if i % 2 == 0 { first } else { -first }
}

/// How long after the style starts the result box may appear.
pub fn result_after(style: Style) -> f32 {
    match style {
        Style::Cat => CAT_DONE,
        _ => 0.0,
    }
}

const FUR: Color32 = Color32::from_rgb(232, 145, 62);
const FUR_DARK: Color32 = Color32::from_rgb(170, 92, 34);
const POO: Color32 = Color32::from_rgb(112, 70, 36);
const POO_DARK: Color32 = Color32::from_rgb(66, 40, 20);
const POO_SHINE: Color32 = Color32::from_rgb(160, 112, 66);

fn ellipse(center: Pos2, rx: f32, ry: f32, angle: f32) -> Vec<Pos2> {
    let rot = Rot2::from_angle(angle);
    (0..24)
        .map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            center + rot * vec2(a.cos() * rx, a.sin() * ry)
        })
        .collect()
}

/// A cartoon pile, three swirls high, grown to `grow` (0 to 1), with stink
/// lines once it has settled.
fn paint_poop(painter: &egui::Painter, base: Pos2, u: f32, grow: f32, t: f32) {
    let g = smoothstep(grow);
    if g <= 0.0 {
        return;
    }
    let edge = Stroke::new(2.0, POO_DARK);
    let tiers = [(0.62, 0.22, 0.0), (0.46, 0.19, 0.3), (0.30, 0.16, 0.56)];
    for (k, (rx, ry, lift)) in tiers.iter().enumerate() {
        // Each swirl lands on the one below as it grows.
        let tg = ((g * 3.0) - k as f32).clamp(0.0, 1.0);
        if tg <= 0.0 {
            continue;
        }
        let c = base - vec2(0.0, u * (lift + ry * 0.6) * tg);
        painter.add(Shape::convex_polygon(ellipse(c, u * rx * tg, u * ry * tg, 0.0), POO, edge));
        painter.add(Shape::line(
            vec![c + vec2(-u * rx * 0.45 * tg, -u * ry * 0.35 * tg), c + vec2(u * rx * 0.1 * tg, -u * ry * 0.55 * tg)],
            Stroke::new(2.0, POO_SHINE),
        ));
    }
    // The curl on top.
    if g >= 1.0 {
        let tip = base - vec2(0.0, u * 0.98);
        painter.add(Shape::line(
            vec![tip + vec2(-u * 0.12, u * 0.12), tip + vec2(-u * 0.02, -u * 0.02), tip + vec2(u * 0.1, -u * 0.08)],
            Stroke::new(u * 0.12, POO),
        ));
        // Stink lines: three wavy wisps that rise and fade, over and over.
        for k in 0..3 {
            let phase = ((t * 0.7) + k as f32 / 3.0).fract();
            let x0 = base.x + (k as f32 - 1.0) * u * 0.4;
            let y0 = base.y - u * (1.0 + phase * 1.2);
            let alpha = (1.0 - phase) * (phase * 4.0).min(1.0);
            let wisp: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let f = i as f32 / 8.0;
                    pos2(x0 + (f * 9.0 + t * 4.0 + k as f32).sin() * u * 0.08, y0 - f * u * 0.6)
                })
                .collect();
            painter.add(Shape::line(wisp, Stroke::new(3.5, Color32::from_rgba_unmultiplied(170, 200, 110, (alpha * 235.0) as u8))));
        }
    }
}

/// Where the cat leaves its deposit: under its rear end at `spot`.
fn poop_spot(spot: Pos2, u: f32, facing: f32) -> Pos2 {
    spot + vec2(-facing * u * 0.95, u * 1.05)
}

/// The cat: leaps from the `from` side (-1 left, +1 right) to `spot`,
/// swats in a frenzy (paw alternating sides, starting toward `first_swat`),
/// squats, leaves a pile, and walks off the far side.
pub fn paint_cat(painter: &egui::Painter, area: Rect, card_w: f32, spot: Pos2, from: f32, first_swat: f32, t: f32) {
    let u = card_w * 0.9;
    let facing = -from;
    let start = pos2(if from < 0.0 { area.left() - u * 3.0 } else { area.right() + u * 3.0 }, area.bottom() - u);
    // The pile stays where it was left, under the cat and after it goes.
    paint_poop(painter, poop_spot(spot, u, facing), u, (t - CAT_POOP) / 0.45, t);

    let body = if t < CAT_LAND {
        // Leap: an arc from off the table edge to the spot.
        let k = t / CAT_LAND;
        start.lerp(spot, k) - vec2(0.0, (k * std::f32::consts::PI).sin() * area.height() * 0.35)
    } else if t >= CAT_LEAVE {
        // Strut off the far side, nose in the air.
        let k = ((t - CAT_LEAVE) / CAT_WALK).clamp(0.0, 1.0);
        let goal = if facing > 0.0 { area.right() + u * 3.5 } else { area.left() - u * 3.5 };
        let bob = ((t - CAT_LEAVE) * 14.0).sin().abs() * u * 0.08;
        // Unhurried at first, then off.
        pos2(spot.x + (goal - spot.x) * k * k, spot.y - bob)
    } else {
        spot
    };
    if t >= CAT_LEAVE + CAT_WALK + 0.2 {
        return;
    }
    // Which swat is happening, and how far the paw is out (0..1..0).
    let swat = CAT_SWATS
        .iter()
        .enumerate()
        .find(|(_, s)| (**s - 0.08..**s + 0.1).contains(&t))
        .map(|(i, s)| (cat_swat_dir(i, first_swat), 1.0 - ((t - s) / 0.09).abs().min(1.0)));
    // Squatting (rear down, tail up) from CAT_SQUAT until it gets up to go.
    let squat = smoothstep((t - CAT_SQUAT) / 0.3) * (1.0 - smoothstep((t - CAT_LEAVE + 0.25) / 0.25));
    // A little strain while it squats.
    let strain = if squat > 0.5 && t < CAT_POOP + 0.45 { ((t * 40.0).sin()) * u * 0.03 } else { 0.0 };
    let landing = if (CAT_LAND..CAT_LAND + 0.2).contains(&t) { ((t - CAT_LAND) / 0.2 * std::f32::consts::PI).sin() * 0.15 } else { 0.0 };
    let stroke = Stroke::new(2.0, FUR_DARK);
    let body = body + vec2(strain, 0.0);

    let (rx, ry) = (u * 1.25, u * 0.7 * (1.0 - landing));
    let tilt = -facing * 0.32 * squat;
    let body_c = body + vec2(0.0, ry * 0.25 * squat);

    // Tail: swishes while scattering, straight up while squatting, high
    // and proud on the way out.
    let swish = (t * 9.0).sin() * 0.5 * (1.0 - squat);
    let proud = if t >= CAT_LEAVE { 1.0 } else { squat };
    let tail_base = body_c + Rot2::from_angle(tilt) * vec2(-facing * rx * 0.9, -ry * 0.2);
    let tail: Vec<Pos2> = (0..=12)
        .map(|i| {
            let f = i as f32 / 12.0;
            let lazy = vec2(-facing * u * (0.2 + 0.9 * f), -u * (1.4 * f) + (f * 3.0 + swish).sin() * u * 0.35);
            let up = vec2(-facing * u * 0.15 * f + (f * 6.0).sin() * u * 0.05, -u * 1.9 * f);
            tail_base + lazy * (1.0 - proud) + up * proud
        })
        .collect();
    painter.add(Shape::line(tail, Stroke::new(u * 0.28, FUR)));

    // Legs (front and back) unless mid-leap; they step while walking.
    if t >= CAT_LAND {
        let walking = t >= CAT_LEAVE;
        for (n, k) in [-0.7f32, 0.7].into_iter().enumerate() {
            let step = if walking { ((t - CAT_LEAVE) * 14.0 + n as f32 * 3.1).sin() * u * 0.2 } else { 0.0 };
            let top = body_c + Rot2::from_angle(tilt) * vec2(k * rx, ry * 0.5);
            let foot = pos2(top.x + step, body.y + ry * 1.05);
            painter.line_segment([top, foot], Stroke::new(u * 0.22, FUR));
        }
    }
    painter.add(Shape::convex_polygon(ellipse(body_c, rx, ry, tilt), FUR, stroke));
    for k in 0..3 {
        let rot = Rot2::from_angle(tilt);
        let a = body_c + rot * vec2((k as f32 - 1.0) * rx * 0.45, -ry * 0.9);
        let b = body_c + rot * vec2((k as f32 - 1.0) * rx * 0.45 - facing * u * 0.1, -ry * 0.35);
        painter.line_segment([a, b], Stroke::new(3.0, FUR_DARK));
    }
    // Swatting paw reaching out toward the cards.
    if let Some((dir, reach)) = swat {
        let shoulder = body_c + vec2(dir * rx * 0.6, -ry * 0.2);
        let paw = shoulder + vec2(dir * u * (0.4 + 1.6 * reach), -u * 0.3 * reach);
        painter.line_segment([shoulder, paw], Stroke::new(u * 0.24, FUR));
        painter.circle(paw, u * 0.16, FUR, stroke);
    }
    // Head with ears, eyes (squeezed shut while squatting), nose.
    let head = body_c + Rot2::from_angle(tilt) * vec2(facing * rx * 0.85, -ry * 0.9) - vec2(0.0, u * 0.15 * squat);
    for side in [-1.0, 1.0] {
        let ear = vec![head + vec2(side * u * 0.42, -u * 0.25), head + vec2(side * u * 0.12, -u * 0.45), head + vec2(side * u * 0.38, -u * 0.8)];
        painter.add(Shape::convex_polygon(ear, FUR, stroke));
    }
    painter.circle(head, u * 0.5, FUR, stroke);
    for side in [-1.0, 1.0] {
        let eye = head + vec2(facing * u * 0.12 + side * u * 0.18, -u * 0.05);
        if squat > 0.5 && t < CAT_LEAVE {
            // Concentrating.
            painter.add(Shape::line(
                vec![eye + vec2(-u * 0.08, -u * 0.03), eye + vec2(0.0, u * 0.02), eye + vec2(u * 0.08, -u * 0.03)],
                Stroke::new(2.5, Color32::from_rgb(60, 40, 20)),
            ));
        } else {
            painter.circle_filled(eye, u * 0.07, Color32::from_rgb(40, 90, 40));
            painter.circle_filled(eye, u * 0.03, Color32::BLACK);
        }
    }
    painter.circle_filled(head + vec2(facing * u * 0.12, u * 0.14), u * 0.05, Color32::from_rgb(220, 110, 120));
    for side in [-1.0, 1.0] {
        let w0 = head + vec2(facing * u * 0.12 + side * u * 0.1, u * 0.18);
        painter.line_segment([w0, w0 + vec2(side * u * 0.45, -u * 0.05)], Stroke::new(1.0, Color32::from_gray(240)));
    }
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
    fn shuffle_bag_never_repeats_back_to_back_and_uses_every_style() {
        let mut rng = SplitMix64::new(9);
        let (mut bag, mut last) = (Vec::new(), None);
        let mut picks = Vec::new();
        for _ in 0..Style::ALL.len() * 50 {
            let s = next_style(&mut bag, last, &mut rng);
            assert_ne!(Some(s), last, "same style twice in a row");
            picks.push(s);
            last = Some(s);
        }
        // Each round of the bag holds every style exactly once.
        for round in picks.chunks(Style::ALL.len()) {
            let mut r = round.to_vec();
            r.sort_by_key(|s| s.id());
            r.dedup();
            assert_eq!(r.len(), Style::ALL.len());
        }
        for s in Style::ALL {
            assert_eq!(Style::from_id(s.id()), Some(s));
        }
    }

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
    fn cat_scatters_then_squats_then_leaves() {
        assert!(CAT_SWATS.windows(2).all(|w| w[0] < w[1]));
        assert!(CAT_LAND < CAT_SWATS[0] && *CAT_SWATS.last().unwrap() < CAT_SQUAT);
        assert!(CAT_SQUAT < CAT_POOP && CAT_POOP < CAT_LEAVE && CAT_LEAVE < CAT_DONE);
        assert_eq!(cat_swat_dir(0, 1.0), 1.0);
        assert_eq!(cat_swat_dir(1, 1.0), -1.0, "the paw alternates");
        assert_eq!(result_after(Style::Cat), CAT_DONE);
        assert_eq!(result_after(Style::Punch), 0.0);
        // Painting any moment, before and after it leaves, is fine.
        let ctx = egui::Context::default();
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        for i in 0..80 {
            paint_cat(&painter, area, 80.0, pos2(500.0, 300.0), 1.0, -1.0, i as f32 * 0.1);
        }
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
