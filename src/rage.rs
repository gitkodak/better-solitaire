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
    /// A chainsaw revs and cuts the table in two, sideways.
    Chainsaw,
    /// A cartoon bomb: flash, shockwave, mushroom cloud.
    Nuke,
    /// Frantic axe blows hack a hole through the table.
    Axe,
    /// Sprays of bullet holes stitch across the table.
    Bullets,
    /// A twister crosses the table and whirls the cards away.
    Tornado,
    /// A black hole opens and swallows everything.
    BlackHole,
    /// A wrecking ball swings through.
    Wreck,
    /// Fire spreads across the table; the cards burn away.
    Burn,
    /// A giant foot stomps down from above.
    Stomp,
    /// A dog charges through, then lifts its leg on the table.
    Dog,
    /// A firework tips over and skitters round the table, setting off the
    /// others.
    Misfire,
}

impl Style {
    pub const ALL: [Style; 18] = [
        Style::Punch,
        Style::Sweep,
        Style::Kick,
        Style::Flip,
        Style::Chop,
        Style::Wind,
        Style::Cat,
        Style::Chainsaw,
        Style::Nuke,
        Style::Axe,
        Style::Bullets,
        Style::Tornado,
        Style::BlackHole,
        Style::Wreck,
        Style::Burn,
        Style::Stomp,
        Style::Dog,
        Style::Misfire,
    ];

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
            Style::Chainsaw => "Brrrrrap.",
            Style::Nuke => "A little overkill.",
            Style::Axe => "An axe to grind.",
            Style::Bullets => "Rat-a-tat-tat.",
            Style::Tornado => "Twister.",
            Style::BlackHole => "Spaghettified.",
            Style::Wreck => "Demolished.",
            Style::Burn => "Burned it all down.",
            Style::Stomp => "Stomped flat.",
            Style::Dog => "Good boy. Sort of.",
            Style::Misfire => "That is not how fireworks work.",
        }
    }

    /// Name for menus.
    pub fn name(self) -> &'static str {
        match self {
            Style::Punch => "Punch",
            Style::Sweep => "Sweep",
            Style::Kick => "Kick",
            Style::Flip => "Table Flip",
            Style::Chop => "Karate Chop",
            Style::Wind => "Gust of Wind",
            Style::Cat => "Cat",
            Style::Chainsaw => "Chainsaw",
            Style::Nuke => "Nuke",
            Style::Axe => "Axe",
            Style::Bullets => "Bullet Holes",
            Style::Tornado => "Tornado",
            Style::BlackHole => "Black Hole",
            Style::Wreck => "Wrecking Ball",
            Style::Burn => "Burn It Down",
            Style::Stomp => "Giant Foot",
            Style::Dog => "Dog",
            Style::Misfire => "Fireworks Gone Wrong",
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
            Style::Chainsaw => "chainsaw",
            Style::Nuke => "nuke",
            Style::Axe => "axe",
            Style::Bullets => "bullets",
            Style::Tornado => "tornado",
            Style::BlackHole => "blackhole",
            Style::Wreck => "wreck",
            Style::Burn => "burn",
            Style::Stomp => "stomp",
            Style::Dog => "dog",
            Style::Misfire => "misfire",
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
    crate::cards::next_from_bag(bag, last, &Style::ALL, rng)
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
    if i.is_multiple_of(2) { first } else { -first }
}

/// How long after the style starts the result box may appear.
pub fn result_after(style: Style) -> f32 {
    match style {
        Style::Cat => CAT_DONE,
        // Let the mushroom cloud have its moment.
        Style::Nuke => NUKE_DROP + 2.4,
        Style::BlackHole => HOLE_END + 0.5,
        Style::Dog => DOG_DONE,
        // Time to see the dud fizzing.
        Style::Misfire => MISFIRE_LIT + MISFIRE_RUN + 1.3,
        _ => 0.0,
    }
}

/// When the crack in the table starts to spread (the punch's at once, the
/// foot's when it lands).
pub fn crack_at(style: Style) -> f32 {
    if style == Style::Stomp { STOMP_HIT } else { 0.0 }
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

/// The cat's deposit at `spot` (it came from the `from` side), which stays
/// after the cat has gone.
pub fn paint_cat_mess(painter: &egui::Painter, card_w: f32, spot: Pos2, from: f32, t: f32) {
    let u = card_w * 0.9;
    paint_poop(painter, poop_spot(spot, u, -from), u, (t - CAT_POOP) / 0.45, t);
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

// ---------------------------------------------------------------------
// Chainsaw

/// The saw revs at the edge for SAW_REV, then cuts across at SAW_SPEED.
pub const SAW_REV: f32 = 0.45;
pub const SAW_SPEED: f32 = 650.0;

/// Where the tip of the blade is at `t`.
pub fn saw_tip(start_x: f32, dir: f32, t: f32) -> f32 {
    start_x + dir * SAW_SPEED * (t - SAW_REV).max(0.0)
}

/// The cut the chainsaw leaves across the table at height `y`, from the
/// edge it came in at up to its blade (its tip starts at `start_x`, just off
/// the table, and travels `dir`).
pub fn paint_saw_cut(painter: &egui::Painter, area: Rect, card_w: f32, start_x: f32, dir: f32, y: f32, t: f32) {
    let u = card_w;
    let tip_x = saw_tip(start_x, dir, t);
    let edge = if dir > 0.0 { area.left() } else { area.right() };
    // The cut: a dark ragged kerf from the edge to the blade.
    let reach = if dir > 0.0 { tip_x.min(area.right()) } else { tip_x.max(area.left()) };
    if (reach - edge) * dir > 0.0 {
        let n = (((reach - edge) * dir) / (u * 0.12)).ceil().max(1.0) as usize;
        let kerf: Vec<Pos2> = (0..=n)
            .map(|i| {
                let x = edge + (reach - edge) * i as f32 / n as f32;
                pos2(x, y + if i % 2 == 0 { -1.0 } else { 1.0 } * u * 0.025)
            })
            .collect();
        painter.add(Shape::line(kerf.clone(), Stroke::new(u * 0.09, Color32::from_rgb(28, 20, 12))));
        painter.add(Shape::line(kerf.iter().map(|p| *p + vec2(0.0, u * 0.06)).collect(), Stroke::new(1.5, Color32::from_rgb(196, 160, 110))));
    }
}

/// The chainsaw itself (its cut is `paint_saw_cut`). Returns false once it
/// has gone.
pub fn paint_chainsaw(painter: &egui::Painter, area: Rect, card_w: f32, start_x: f32, dir: f32, y: f32, t: f32) -> bool {
    let u = card_w;
    let tip_x = saw_tip(start_x, dir, t);
    // Off the far side: done.
    let body_x = tip_x - dir * u * 2.6;
    if (dir > 0.0 && body_x - u > area.right()) || (dir < 0.0 && body_x + u < area.left()) {
        return false;
    }
    let cutting = t > SAW_REV;
    let buzz = if cutting { vec2(((t * 97.0).sin()) * 2.0, ((t * 83.0).cos()) * 2.0) } else { vec2(0.0, ((t * 60.0).sin()) * 1.5) };
    let at = |dx: f32, dy: f32| pos2(tip_x - dir * dx * u, y + dy * u) + buzz;
    // Sawdust spraying back from the blade while cutting.
    if cutting {
        for k in 0..34 {
            let seed = k as f32 * 12.9898;
            let age = (t * 2.6 + (seed.sin() * 43758.547).fract().abs()).fract() * 0.5;
            let spread = (seed * 1.7).sin();
            let vel = vec2(-dir * (250.0 + 260.0 * (seed * 0.3).cos().abs()), -220.0 + 300.0 * spread);
            let p = at(0.3, 0.0) + vel * age + vec2(0.0, 600.0 * age * age);
            let shade = if k % 3 == 0 { Color32::from_rgb(214, 182, 128) } else { Color32::from_rgb(170, 128, 76) };
            painter.circle_filled(p, u * 0.025 + 1.0, shade.gamma_multiply(1.0 - age * 1.6));
        }
    }
    // Exhaust puffs out the back.
    for k in 0..3 {
        let age = (t * 1.8 + k as f32 / 3.0).fract();
        let p = at(3.7 + age * 0.8, -0.2 - age * 0.5);
        painter.circle_filled(p, u * (0.08 + age * 0.18), Color32::from_gray(160).gamma_multiply(0.55 * (1.0 - age)));
    }
    // Guide bar with its chain.
    let bar = vec![at(0.0, -0.13), at(2.0, -0.17), at(2.0, 0.17), at(0.0, 0.13)];
    painter.add(Shape::convex_polygon(bar, Color32::from_rgb(150, 156, 164), Stroke::new(2.0, Color32::from_rgb(70, 74, 80))));
    painter.circle(at(0.0, 0.0), u * 0.13, Color32::from_rgb(150, 156, 164), Stroke::new(2.0, Color32::from_rgb(70, 74, 80)));
    let run = (t * if cutting { 14.0 } else { 6.0 }).fract();
    for side in [-1.0, 1.0] {
        for k in 0..12 {
            let f = (k as f32 + run) / 12.0;
            let a = at(2.0 * f, side * 0.18);
            painter.line_segment([a, a + vec2(-dir * u * 0.07, side * u * 0.05)], Stroke::new(2.5, Color32::from_rgb(40, 40, 44)));
        }
    }
    // Engine body, top handle and rear handle.
    let body = vec![at(1.9, -0.45), at(3.3, -0.45), at(3.5, -0.2), at(3.5, 0.4), at(1.9, 0.4)];
    painter.add(Shape::convex_polygon(body, Color32::from_rgb(236, 120, 24), Stroke::new(2.0, Color32::from_rgb(120, 56, 10))));
    painter.add(Shape::line(vec![at(2.2, -0.45), at(2.4, -0.85), at(3.2, -0.85), at(3.4, -0.45)], Stroke::new(u * 0.1, Color32::from_rgb(30, 30, 32))));
    painter.add(Shape::line(vec![at(3.5, 0.0), at(4.1, -0.05), at(4.1, 0.35), at(3.5, 0.3)], Stroke::new(u * 0.1, Color32::from_rgb(30, 30, 32))));
    painter.line_segment([at(2.05, -0.5), at(2.05, 0.45)], Stroke::new(u * 0.08, Color32::from_rgb(30, 30, 32)));
    true
}

// ---------------------------------------------------------------------
// Nuke

/// The bomb lands and goes off at NUKE_DROP; the shockwave travels at
/// NUKE_WAVE points a second.
pub const NUKE_DROP: f32 = 0.55;
pub const NUKE_WAVE: f32 = 1400.0;

/// The scorch mark the bomb leaves, for good.
pub fn paint_nuke_scorch(painter: &egui::Painter, card_w: f32, ground: Pos2, t: f32) {
    let s = t - NUKE_DROP;
    if s < 0.0 {
        return;
    }
    for k in 0..5 {
        let r = card_w * (1.6 - 0.28 * k as f32) * smoothstep(s / 0.3);
        painter.circle_filled(ground, r, Color32::from_black_alpha(40 + 30 * k as u8));
    }
}

/// The white flash over everything (0 to 1).
pub fn nuke_flash(t: f32) -> f32 {
    let u = t - NUKE_DROP;
    if !(0.0..0.6).contains(&u) { 0.0 } else { 1.0 - smoothstep(u / 0.6) }
}

/// The bomb falling onto `ground`, then the scorch mark, the shockwave and
/// the mushroom cloud.
pub fn paint_nuke(painter: &egui::Painter, area: Rect, card_w: f32, ground: Pos2, t: f32) {
    let u = card_w;
    if t < NUKE_DROP {
        // A cartoon bomb whistling down, fins up.
        let k = (t / NUKE_DROP).powi(2);
        let c = pos2(ground.x, area.top() - u * 1.5 + (ground.y - area.top() + u * 1.5) * k);
        painter.add(Shape::convex_polygon(ellipse(c, u * 0.32, u * 0.55, 0.0), Color32::from_rgb(70, 76, 70), Stroke::new(2.0, Color32::from_rgb(30, 32, 30))));
        for side in [-1.0, 1.0] {
            let fin = vec![c + vec2(side * u * 0.12, -u * 0.45), c + vec2(side * u * 0.42, -u * 0.8), c + vec2(side * u * 0.1, -u * 0.75)];
            painter.add(Shape::convex_polygon(fin, Color32::from_rgb(90, 96, 90), Stroke::new(1.5, Color32::from_rgb(30, 32, 30))));
        }
        painter.line_segment([c + vec2(-u * 0.3, -u * 0.05), c + vec2(u * 0.3, -u * 0.05)], Stroke::new(3.0, Color32::from_rgb(220, 190, 40)));
        return;
    }
    let s = t - NUKE_DROP;
    // Shockwave ring.
    let ring = s * NUKE_WAVE;
    if ring < area.width().max(area.height()) * 1.3 {
        let fade = (1.0 - ring / (area.width() * 1.2)).clamp(0.0, 1.0);
        painter.circle_stroke(ground, ring, Stroke::new(u * 0.18 * fade + 2.0, Color32::from_white_alpha((200.0 * fade) as u8)));
        painter.circle_stroke(ground, ring * 0.92, Stroke::new(u * 0.08 * fade + 1.0, Color32::from_rgba_unmultiplied(255, 190, 90, (160.0 * fade) as u8)));
    }
    // Mushroom cloud: rises, billows, then drifts away.
    let rise = smoothstep(s / 1.4);
    let fade = 1.0 - smoothstep((s - 2.6) / 1.2);
    if fade <= 0.0 {
        return;
    }
    let hot = 1.0 - smoothstep((s - 0.2) / 1.2);
    let tint = |base: [f32; 3], a: f32| {
        let fire = [255.0, 150.0, 40.0];
        let c: Vec<u8> = (0..3).map(|i| (base[i] + (fire[i] - base[i]) * hot) as u8).collect();
        Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (a * fade * 255.0) as u8)
    };
    let height = area.height() * 0.32 * rise;
    let top = ground - vec2(0.0, height);
    // Skirt of dust at the base.
    for k in 0..7 {
        let x = (k as f32 - 3.0) * u * 0.42 * (0.5 + rise);
        painter.circle_filled(ground + vec2(x, -u * 0.15), u * (0.35 + 0.25 * rise), tint([120.0, 104.0, 90.0], 0.85));
    }
    // Stem.
    for k in 0..10 {
        let f = k as f32 / 9.0;
        let p = ground.lerp(top, f) + vec2(((s * 2.0 + f * 7.0).sin()) * u * 0.06, 0.0);
        painter.circle_filled(p, u * (0.42 - 0.12 * f) * (0.4 + 0.6 * rise), tint([140.0, 120.0, 104.0], 0.92));
    }
    // Cap: a ring of billows around a core, rolling.
    let cap_r = u * (0.55 + 1.05 * rise);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU + s * 0.6;
        let p = top + vec2(a.cos() * cap_r * 0.75, a.sin() * cap_r * 0.35);
        painter.circle_filled(p, cap_r * 0.42, tint([150.0, 132.0, 116.0], 0.95));
    }
    painter.circle_filled(top - vec2(0.0, cap_r * 0.15), cap_r * 0.62, tint([170.0, 150.0, 132.0], 0.95));
    painter.circle_filled(top - vec2(0.0, cap_r * 0.2), cap_r * 0.35, tint([190.0, 172.0, 154.0], 0.9));
}

// ---------------------------------------------------------------------
// Axe

/// The blows, quicker and quicker; the last one sends everything flying.
pub const AXE_CHOPS: [f32; 6] = [0.35, 0.8, 1.15, 1.42, 1.62, 1.78];
pub const AXE_LAST: f32 = AXE_CHOPS[AXE_CHOPS.len() - 1];

/// How many blows have landed by `t`.
fn chops_by(t: f32) -> usize {
    AXE_CHOPS.iter().filter(|&&c| c <= t).count()
}

/// The hole hacked through the table at `hole`, widening with every blow.
pub fn paint_axe_hole(painter: &egui::Painter, card_w: f32, hole: Pos2, t: f32) {
    let u = card_w;
    let n = chops_by(t);
    // The hole: a jagged, splintered gap that widens with every blow.
    if n > 0 {
        let size = u * (0.18 + 0.17 * n as f32);
        let pts = 18;
        let rim: Vec<Pos2> = (0..pts)
            .map(|i| {
                let a = i as f32 / pts as f32 * TAU;
                let jag = 0.65 + 0.35 * ((i as f32 * 7.31 + hole.x * 0.013).sin() * 0.5 + 0.5) + if i % 2 == 0 { 0.25 } else { 0.0 };
                // Wider along the grain of the blows.
                hole + vec2(a.cos() * size * jag * 1.35, a.sin() * size * jag * 0.8)
            })
            .collect();
        // Splintered wood around the edge, then the dark hole itself (a fan
        // from the centre, since the outline is not convex).
        let wood: Vec<Pos2> = rim.iter().map(|p| hole + (*p - hole) * 1.18).collect();
        fan(painter, hole, &wood, Color32::from_rgb(176, 128, 74));
        fan(painter, hole, &rim, Color32::from_rgb(16, 12, 10));
        for (i, p) in rim.iter().enumerate().step_by(2) {
            let out = (*p - hole).normalized();
            let len = u * (0.18 + 0.12 * ((i as f32 * 3.7).sin() * 0.5 + 0.5));
            painter.line_segment([*p, *p + out * len], Stroke::new(2.5, Color32::from_rgb(196, 150, 96)));
        }
        // Chips flying off the latest blow.
        let since = t - AXE_CHOPS[n - 1];
        if since < 0.35 {
            for k in 0..14 {
                let a = -PI_F * (0.1 + 0.8 * ((k as f32 * 2.17).sin() * 0.5 + 0.5));
                let p = hole + vec2(a.cos(), a.sin()) * (u * 3.5 * since) + vec2(0.0, 900.0 * since * since);
                painter.line_segment([p, p + vec2(a.cos(), a.sin()) * u * 0.12], Stroke::new(3.0, Color32::from_rgb(200, 156, 100).gamma_multiply(1.0 - since / 0.35)));
            }
        }
    }
}

/// Where the axe is at `t`: the hand on the grip, the end of the handle the
/// head sits on, and two unit vectors at the head -- `along` the handle
/// (grip to head) and `edge`, the way the cutting edge faces.
struct AxePose {
    grip: Pos2,
    head: Pos2,
    along: Vec2,
    edge: Vec2,
}

/// How far the cutting edge sits out from the handle, in card widths.
const AXE_REACH: f32 = 0.62;

fn axe_pose(card_w: f32, hole: Pos2, side: f32, t: f32) -> AxePose {
    let u = card_w;
    let leave = ((t - AXE_LAST - 0.35) / 0.3).clamp(0.0, 1.0);
    // How raised the axe is (0 = blade in the hole, 1 = wound back).
    let next = AXE_CHOPS.iter().copied().find(|&c| c > t);
    let prev = AXE_CHOPS.iter().copied().rfind(|&c| c <= t);
    let raised = match (prev, next) {
        (_, Some(c)) if t >= c - 0.09 => (c - t) / 0.09,
        (Some(p), _) if t - p < 0.07 => 0.0,
        (Some(p), _) => smoothstep((t - p - 0.07) / 0.14),
        (None, _) => 1.0,
    };
    let enter = smoothstep(t / 0.25);
    // Grip below and to the side, off the table; swing about it. Raising
    // turns the handle by `side * 1.35` (clockwise on screen for the right
    // side), so coming down turns it the other way, and the head travels
    // along `swing_dir` below: that is the side the edge has to face.
    let grip = hole + vec2(side * u * 2.4, u * 2.9) + vec2(side * u * 2.5, u * 2.5) * ((1.0 - enter) + leave);
    let swing_dir = |along: Vec2| vec2(along.y, -along.x) * side;
    // Aim the handle so the edge, not the end of the handle, lands in the
    // hole: the handle (length l) and the reach out to the edge (r) are at
    // right angles, so l = sqrt(d^2 - r^2), turned back from the hole by
    // the angle whose tangent is r / l.
    let to_hole = hole - grip;
    let (d, r) = (to_hole.length(), u * AXE_REACH);
    let l = (d * d - r * r).max(0.0).sqrt();
    let down = (to_hole.normalized() * l - swing_dir(to_hole.normalized()) * r) * (l / d);
    let head = grip + Rot2::from_angle(side * 1.35 * raised) * down;
    let along = (head - grip).normalized();
    AxePose { grip, head, along, edge: swing_dir(along) }
}

/// The axe itself, swung from the `side` it comes from (-1 left, +1 right)
/// at `hole` (see `paint_axe_hole` for the damage).
pub fn paint_axe(painter: &egui::Painter, card_w: f32, hole: Pos2, side: f32, t: f32) {
    let u = card_w;
    // Gone shortly after the last blow.
    if t >= AXE_LAST + 0.65 {
        return;
    }
    let AxePose { grip, head, along, edge } = axe_pose(card_w, hole, side, t);
    // Arm and hands on the handle.
    capsule(painter, grip + vec2(side * u * 1.6, u * 1.8), grip, u * 0.55, SLEEVE, Color32::from_rgb(30, 50, 90));
    capsule(painter, grip - along * u * 0.4, head, u * 0.2, Color32::from_rgb(150, 104, 58), Color32::from_rgb(80, 52, 26));
    painter.circle(grip, u * 0.3, SKIN, Stroke::new(2.0, SKIN_EDGE));
    painter.circle(grip.lerp(head, 0.35), u * 0.27, SKIN, Stroke::new(2.0, SKIN_EDGE));
    // Steel head: a wedge, narrow at the handle and flaring to the edge,
    // which leads the swing.
    let blade = vec![
        head - along * u * 0.25 - edge * u * 0.18,
        head + along * u * 0.25 - edge * u * 0.18,
        head + along * u * 0.45 + edge * u * AXE_REACH,
        head - along * u * 0.45 + edge * u * AXE_REACH,
    ];
    painter.add(Shape::convex_polygon(blade, Color32::from_rgb(170, 176, 184), Stroke::new(2.0, Color32::from_rgb(60, 64, 70))));
    painter.line_segment([head + along * u * 0.45 + edge * u * AXE_REACH, head - along * u * 0.45 + edge * u * AXE_REACH], Stroke::new(2.5, Color32::from_rgb(236, 240, 244)));
}

const PI_F: f32 = std::f32::consts::PI;

/// A filled star-shaped outline, as a fan of triangles from `center`.
fn fan(painter: &egui::Painter, center: Pos2, rim: &[Pos2], color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for p in rim {
        mesh.colored_vertex(*p, color);
    }
    let n = rim.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

// ---------------------------------------------------------------------
// Bullet holes

/// Three sprays back and forth across the table: where each round lands and
/// when (seconds into the style).
pub fn bullet_holes(seed: u64, area: Rect, card_w: f32) -> Vec<(Pos2, f32)> {
    let mut rng = SplitMix64::new(seed);
    let mut out = Vec::new();
    let rounds = 16;
    let start_dir = if rng.below(2) == 0 { 1.0 } else { -1.0 };
    for pass in 0..3 {
        let dir = if pass % 2 == 0 { start_dir } else { -start_dir };
        let y0 = area.top() + area.height() * (0.18 + 0.25 * pass as f32);
        for k in 0..rounds {
            let f = (k as f32 + 0.5) / rounds as f32;
            let fx = if dir > 0.0 { f } else { 1.0 - f };
            let x = area.left() + area.width() * (0.04 + 0.92 * fx) + (unit(&mut rng) - 0.5) * card_w * 0.5;
            let y = y0 + (f * 9.0 + pass as f32).sin() * card_w * 0.6 + (unit(&mut rng) - 0.5) * card_w * 0.5;
            out.push((pos2(x, y), 0.15 + pass as f32 * 0.62 + f * 0.5));
        }
    }
    out
}

/// When the spray is over.
pub fn bullets_end(holes: &[(Pos2, f32)]) -> f32 {
    holes.iter().map(|h| h.1).fold(0.0, f32::max)
}

/// The holes that have landed by `t`, each with a flash and a puff of felt
/// as it hits.
pub fn paint_bullets(painter: &egui::Painter, card_w: f32, holes: &[(Pos2, f32)], shift: Vec2, t: f32) {
    let u = card_w;
    for (i, &(p, at)) in holes.iter().enumerate() {
        let age = t - at;
        if age < 0.0 {
            continue;
        }
        let p = p + shift;
        // Cracks, the torn ring, the hole.
        for k in 0..5 {
            let a = (i as f32 * 2.3 + k as f32 * 1.256).sin() * PI_F + k as f32 * 1.256;
            let len = u * (0.12 + 0.1 * ((i * 5 + k) as f32 * 1.7).sin().abs());
            painter.line_segment([p, p + vec2(a.cos(), a.sin()) * len], Stroke::new(1.5, Color32::from_black_alpha(170)));
        }
        painter.circle_filled(p, u * 0.085, Color32::from_rgb(120, 116, 108));
        painter.circle_filled(p, u * 0.055, Color32::from_rgb(12, 10, 10));
        if age < 0.08 {
            // Spark.
            for k in 0..6 {
                let a = k as f32 / 6.0 * TAU + i as f32;
                painter.line_segment([p, p + vec2(a.cos(), a.sin()) * u * 0.28], Stroke::new(2.5, Color32::from_rgb(255, 230, 120)));
            }
        }
        if age < 0.3 {
            for k in 0..5 {
                let a = -PI_F * (0.2 + 0.6 * (k as f32 / 4.0));
                let q = p + vec2(a.cos(), a.sin()) * u * 0.8 * age / 0.3;
                painter.circle_filled(q, u * 0.04, Color32::from_rgb(40, 110, 70).gamma_multiply(1.0 - age / 0.3));
            }
        }
    }
}

// ---------------------------------------------------------------------
// Tornado

pub const TORNADO_SPEED: f32 = 480.0;

/// The funnel crossing from `start_x` in direction `dir`. Returns false
/// once it has gone.
pub fn paint_tornado(painter: &egui::Painter, area: Rect, card_w: f32, start_x: f32, dir: f32, t: f32) -> bool {
    let u = card_w;
    let x = start_x + dir * TORNADO_SPEED * t;
    if (dir > 0.0 && x - u * 4.0 > area.right()) || (dir < 0.0 && x + u * 4.0 < area.left()) {
        return false;
    }
    let (bottom, top) = (area.bottom() - u * 0.2, area.top() - u * 0.6);
    let layers = 26;
    for i in 0..layers {
        let f = i as f32 / (layers - 1) as f32;
        let y = bottom + (top - bottom) * f;
        let r = u * (0.22 + 2.3 * f * f);
        let sway = ((t * 3.0 + f * 4.0).sin()) * u * 0.7 * f;
        let c = pos2(x + sway, y);
        let shade = 120 + ((i * 37) % 40) as u8;
        painter.add(Shape::convex_polygon(ellipse(c, r, r * 0.24, 0.0), Color32::from_rgba_unmultiplied(shade, shade, shade + 6, 150), Stroke::NONE));
        // Streaks racing round the funnel.
        let a = t * 14.0 + i as f32 * 0.9;
        let streak = vec![c + vec2(a.cos() * r, a.sin() * r * 0.24), c + vec2((a + 0.9).cos() * r, (a + 0.9).sin() * r * 0.24)];
        painter.add(Shape::line(streak, Stroke::new(2.0, Color32::from_rgba_unmultiplied(70, 70, 78, 170))));
    }
    // Dust and bits whirling at the base.
    for k in 0..16 {
        let a = t * 10.0 + k as f32 * 0.7;
        let r = u * (0.6 + 0.5 * ((k as f32 * 1.3).sin().abs()));
        let p = pos2(x + a.cos() * r, bottom - u * 0.3 - (k as f32 * 0.17).fract() * u * 0.8 + a.sin() * r * 0.2);
        painter.circle_filled(p, u * 0.05, Color32::from_rgb(90, 76, 60));
    }
    true
}

// ---------------------------------------------------------------------
// Black hole

/// It opens over HOLE_GROW, swallows, and closes from HOLE_END.
const HOLE_GROW: f32 = 0.4;
pub const HOLE_END: f32 = 2.1;

pub fn paint_black_hole(painter: &egui::Painter, card_w: f32, center: Pos2, t: f32) {
    let u = card_w;
    let open = smoothstep(t / HOLE_GROW) * (1.0 - smoothstep((t - HOLE_END) / 0.35));
    if open <= 0.0 {
        // A last pop as it closes.
        let since = t - HOLE_END - 0.35;
        if (0.0..0.4).contains(&since) {
            painter.circle_stroke(center, u * 3.0 * since / 0.4, Stroke::new(3.0, Color32::from_rgba_unmultiplied(200, 160, 255, (200.0 * (1.0 - since / 0.4)) as u8)));
        }
        return;
    }
    let r = u * 0.75 * open;
    // Glowing accretion disk: spiral arms of light, rolling inward.
    for arm in 0..4 {
        for k in 0..28 {
            let f = k as f32 / 27.0;
            let a = arm as f32 * TAU / 4.0 + f * 5.0 - t * 4.0;
            let d = r * (1.15 + 2.4 * f);
            let p = center + vec2(a.cos() * d, a.sin() * d * 0.55);
            let hot = 1.0 - f;
            let c = Color32::from_rgba_unmultiplied(255, (120.0 + 120.0 * hot) as u8, (200.0 * (1.0 - hot)) as u8 + 40, (220.0 * (1.0 - f * 0.7) * open) as u8);
            painter.circle_filled(p, u * (0.09 - 0.05 * f) + 1.0, c);
        }
    }
    painter.add(Shape::convex_polygon(ellipse(center, r * 1.35, r * 0.75, 0.0), Color32::from_rgba_unmultiplied(255, 170, 80, (120.0 * open) as u8), Stroke::NONE));
    painter.circle_filled(center, r, Color32::BLACK);
    painter.circle_stroke(center, r * 1.04, Stroke::new(2.5, Color32::from_rgba_unmultiplied(255, 220, 160, (230.0 * open) as u8)));
}

// ---------------------------------------------------------------------
// Wrecking ball

/// One swing across the table.
pub const BALL_SWING: f32 = 1.25;

/// The pivot (far above the table) and the ball's centre at `t`, for a
/// swing in direction `dir`.
pub fn wrecking_ball(area: Rect, card_w: f32, dir: f32, t: f32) -> (Pos2, Pos2) {
    let pivot = pos2(area.center().x, area.top() - area.height() * 1.1);
    let len = area.height() * 1.1 + area.height() * 0.48;
    let reach = ((area.width() * 0.5 + card_w * 3.0) / len).min(0.95).asin();
    let k = smoothstep(t / BALL_SWING);
    let theta = dir * (-reach + 2.0 * reach * k);
    (pivot, pivot + vec2(theta.sin(), theta.cos()) * len)
}

pub fn ball_radius(card_w: f32) -> f32 {
    card_w * 1.25
}

pub fn paint_wrecking_ball(painter: &egui::Painter, area: Rect, card_w: f32, dir: f32, t: f32) -> bool {
    if t > BALL_SWING + 0.1 {
        return false;
    }
    let (pivot, ball) = wrecking_ball(area, card_w, dir, t);
    let r = ball_radius(card_w);
    // Chain of links down to the hook.
    let top = ball - (ball - pivot).normalized() * r;
    let links = 40;
    for i in 0..links {
        let f = i as f32 / links as f32;
        let p = pivot.lerp(top, f);
        if !area.expand(card_w).contains(p) {
            continue;
        }
        let along = (top - pivot).angle();
        let a = if i % 2 == 0 { along } else { along + std::f32::consts::FRAC_PI_2 };
        painter.add(Shape::closed_line(ellipse(p, card_w * 0.13, card_w * 0.06, a), Stroke::new(3.0, Color32::from_rgb(90, 90, 96))));
    }
    painter.circle_filled(ball, r, Color32::from_rgb(46, 48, 54));
    painter.circle_stroke(ball, r, Stroke::new(3.0, Color32::from_rgb(20, 20, 24)));
    painter.circle_filled(ball + vec2(-r * 0.35, -r * 0.35), r * 0.28, Color32::from_rgba_unmultiplied(200, 204, 214, 90));
    painter.circle_stroke(top, card_w * 0.15, Stroke::new(4.0, Color32::from_rgb(70, 70, 76)));
    // Speed lines behind it.
    for k in 0..3 {
        let off = (k as f32 - 1.0) * r * 0.5;
        let a = ball + vec2(-dir * r * 1.1, off);
        painter.line_segment([a, a + vec2(-dir * r * 1.2, 0.0)], Stroke::new(2.0, Color32::from_white_alpha(80)));
    }
    true
}

// ---------------------------------------------------------------------
// Burn it down

pub const FIRE_SPEED: f32 = 380.0;

/// A ragged circle (for the burnt patch), as a fan.
fn ragged(center: Pos2, r: f32, t: f32, wobble: f32) -> Vec<Pos2> {
    (0..40)
        .map(|i| {
            let a = i as f32 / 40.0 * TAU;
            let j = 1.0 + wobble * ((a * 5.0 + t * 0.5).sin() * 0.6 + (a * 11.0).cos() * 0.4);
            center + vec2(a.cos(), a.sin()) * r * j
        })
        .collect()
}

/// The charred table the fire leaves behind it.
pub fn paint_char(painter: &egui::Painter, card_w: f32, origin: Pos2, t: f32) {
    let r = FIRE_SPEED * t;
    if r <= 0.0 {
        return;
    }
    fan(painter, origin, &ragged(origin, r, t, 0.06), Color32::from_rgba_unmultiplied(30, 20, 14, 215));
    // Glowing embers in the ash.
    for k in 0..30 {
        let a = k as f32 * 2.4;
        let d = r * ((k as f32 * 0.37).fract() * 0.9);
        let glow = ((t * 3.0 + k as f32).sin() * 0.5 + 0.5) * 0.8;
        painter.circle_filled(origin + vec2(a.cos(), a.sin()) * d, card_w * 0.04, Color32::from_rgba_unmultiplied(255, 110, 30, (glow * 200.0) as u8));
    }
}

/// Flames along the spreading edge, smoke above; they die down once the
/// fire has gone past every edge of the table.
pub fn paint_fire(painter: &egui::Painter, area: Rect, card_w: f32, origin: Pos2, t: f32) -> bool {
    let u = card_w;
    let r = FIRE_SPEED * t;
    let corners = [area.left_top(), area.right_top(), area.left_bottom(), area.right_bottom()];
    let full = corners.iter().map(|c| c.distance(origin)).fold(0.0, f32::max) / FIRE_SPEED;
    let life = 1.0 - smoothstep((t - full) / 1.2);
    if life <= 0.0 {
        return false;
    }
    let count = ((TAU * r) / (u * 0.45)).clamp(6.0, 220.0) as usize;
    for i in 0..count {
        let a = i as f32 / count as f32 * TAU;
        let base = origin + vec2(a.cos(), a.sin()) * r;
        if !area.expand(u * 0.5).contains(base) {
            continue;
        }
        let flick = ((t * 13.0 + i as f32 * 1.7).sin() * 0.5 + 0.5) * 0.6 + 0.6;
        let h = u * 0.75 * flick * life;
        for (scale, color) in [(1.0, Color32::from_rgb(220, 50, 20)), (0.7, Color32::from_rgb(255, 140, 30)), (0.4, Color32::from_rgb(255, 225, 90))] {
            let w = u * 0.2 * scale;
            let tip = base + vec2(((t * 9.0 + i as f32).sin()) * w * 0.6, -h * scale);
            painter.add(Shape::convex_polygon(vec![base + vec2(-w, 0.0), base + vec2(0.0, w * 0.6), base + vec2(w, 0.0), tip], color, Stroke::NONE));
        }
    }
    // Smoke rising from the burnt middle.
    for k in 0..14 {
        let age = (t * 0.6 + k as f32 / 14.0).fract();
        let a = k as f32 * 1.9;
        let p = origin + vec2(a.cos(), a.sin()) * r * 0.5 + vec2(((age * 6.0 + a).sin()) * u * 0.3, -age * u * 3.0);
        painter.circle_filled(p, u * (0.25 + 0.5 * age), Color32::from_gray(70).gamma_multiply(0.45 * (1.0 - age) * life));
    }
    true
}

// ---------------------------------------------------------------------
// Giant foot

/// The shadow grows, then the foot lands at STOMP_HIT, waits, and lifts.
pub const STOMP_HIT: f32 = 0.85;
const STOMP_HOLD: f32 = 0.35;
const STOMP_LIFT: f32 = 0.45;

const SCALES: Color32 = Color32::from_rgb(96, 146, 74);
const SCALES_DARK: Color32 = Color32::from_rgb(52, 92, 40);

/// The shadow on the table and the foot coming down on `spot`.
pub fn paint_stomp(painter: &egui::Painter, area: Rect, card_w: f32, spot: Pos2, t: f32) -> bool {
    let u = card_w;
    if t > STOMP_HIT + STOMP_HOLD + STOMP_LIFT {
        return false;
    }
    let down = if t < STOMP_HIT {
        (t / STOMP_HIT).powi(3)
    } else if t < STOMP_HIT + STOMP_HOLD {
        1.0
    } else {
        1.0 - smoothstep((t - STOMP_HIT - STOMP_HOLD) / STOMP_LIFT)
    };
    // Shadow: wider and darker as it comes down.
    let shadow = 0.3 + 0.7 * down;
    painter.add(Shape::convex_polygon(ellipse(spot, u * 2.2 * shadow, u * 1.5 * shadow, 0.0), Color32::from_black_alpha((60.0 + 100.0 * down) as u8), Stroke::NONE));
    // The foot, from above: it grows as it comes closer.
    let size = 0.55 + 0.45 * down;
    let c = spot + vec2(0.0, -(1.0 - down) * area.height() * 0.4);
    let s = u * size;
    let stroke = Stroke::new(2.5, SCALES_DARK);
    // Leg going up out of view.
    painter.add(Shape::convex_polygon(vec![c + vec2(-s * 1.2, -s * 0.6), c + vec2(s * 1.2, -s * 0.6), c + vec2(s * 1.4, -area.height()), c + vec2(-s * 1.4, -area.height())], SCALES, stroke));
    painter.add(Shape::convex_polygon(ellipse(c, s * 1.7, s * 1.3, 0.0), SCALES, stroke));
    // Three toes with claws, pointing down the table.
    for k in [-1.0, 0.0, 1.0] {
        let toe = c + vec2(k * s * 1.05, s * (1.25 - 0.15 * k * k));
        painter.add(Shape::convex_polygon(ellipse(toe, s * 0.5, s * 0.62, k * 0.25), SCALES, stroke));
        let tip = toe + vec2(k * s * 0.15, s * 0.6);
        painter.add(Shape::convex_polygon(vec![tip + vec2(-s * 0.18, -s * 0.05), tip + vec2(s * 0.18, -s * 0.05), tip + vec2(k * s * 0.05, s * 0.38)], Color32::from_rgb(236, 232, 214), Stroke::new(1.5, Color32::from_rgb(120, 116, 100))));
    }
    // Scales.
    for k in 0..9 {
        let p = c + vec2(((k % 3) as f32 - 1.0) * s * 0.7, ((k / 3) as f32 - 1.0) * s * 0.55);
        painter.add(Shape::closed_line(ellipse(p, s * 0.18, s * 0.12, 0.0), Stroke::new(1.5, SCALES_DARK)));
    }
    true
}

/// The dent the foot leaves.
pub fn paint_footprint(painter: &egui::Painter, card_w: f32, spot: Pos2, t: f32) {
    if t < STOMP_HIT {
        return;
    }
    let s = card_w;
    let dent = Color32::from_black_alpha(110);
    painter.add(Shape::convex_polygon(ellipse(spot, s * 1.6, s * 1.2, 0.0), dent, Stroke::NONE));
    for k in [-1.0, 0.0, 1.0] {
        let toe = spot + vec2(k * s * 1.05, s * (1.25 - 0.15 * k * k));
        painter.add(Shape::convex_polygon(ellipse(toe, s * 0.45, s * 0.55, k * 0.25), dent, Stroke::NONE));
    }
}

// ---------------------------------------------------------------------
// Dog

/// Charge across (DOG_RUN), come back and sniff, lift a leg, then trot off.
pub const DOG_RUN: f32 = 1.1;
const DOG_BACK: f32 = 1.6;
pub const DOG_ARRIVE: f32 = 2.5;
const DOG_LIFT: f32 = 2.9;
pub const DOG_PEE: f32 = 3.1;
const DOG_DRY: f32 = 4.3;
pub const DOG_TROT: f32 = 4.6;
pub const DOG_DONE: f32 = 5.7;

const DOG_FUR: Color32 = Color32::from_rgb(186, 128, 72);
const DOG_DARK: Color32 = Color32::from_rgb(108, 68, 36);
const PEE: Color32 = Color32::from_rgb(242, 214, 64);

/// Where the dog's nose starts its charge, and how fast it runs.
pub fn dog_run(area: Rect, card_w: f32, dir: f32) -> (f32, f32) {
    let start = if dir > 0.0 { area.left() - card_w * 2.5 } else { area.right() + card_w * 2.5 };
    (start, (area.width() + card_w * 6.0) / DOG_RUN)
}

/// Where the dog stands (its body centre) and which way it faces, at `t`.
/// `spot` is where it ends up doing its business; it charges in `dir`.
fn dog_place(area: Rect, card_w: f32, spot: Pos2, dir: f32, t: f32) -> (Pos2, f32, bool) {
    let u = card_w;
    let (start, speed) = dog_run(area, u, dir);
    if t < DOG_RUN {
        let x = start + dir * speed * t - dir * u * 1.6;
        return (pos2(x, area.top() + area.height() * 0.4), dir, true);
    }
    // Back in from the far side, facing the other way.
    let far = if dir > 0.0 { area.right() + u * 3.0 } else { area.left() - u * 3.0 };
    if t < DOG_ARRIVE {
        let k = smoothstep((t - DOG_BACK) / (DOG_ARRIVE - DOG_BACK));
        return (pos2(far + (spot.x - far) * k, spot.y), -dir, t > DOG_BACK);
    }
    if t < DOG_TROT {
        return (spot, -dir, false);
    }
    // Trotting off the way it was facing.
    let k = (t - DOG_TROT) / (DOG_DONE - DOG_TROT);
    let gone = if dir > 0.0 { area.left() - u * 4.0 } else { area.right() + u * 4.0 };
    (pos2(spot.x + (gone - spot.x) * k * k, spot.y), -dir, true)
}

/// Where the puddle goes: behind the dog, under its raised leg.
fn puddle_spot(spot: Pos2, card_w: f32, facing: f32) -> Pos2 {
    spot + vec2(-facing * card_w * 2.0, card_w * 1.0)
}

/// The puddle on the table, growing while the dog goes.
pub fn paint_puddle(painter: &egui::Painter, card_w: f32, spot: Pos2, dir: f32, t: f32) {
    let grow = smoothstep((t - DOG_PEE - 0.1) / (DOG_DRY - DOG_PEE));
    if grow <= 0.0 {
        return;
    }
    let p = puddle_spot(spot, card_w, -dir);
    let rim = ragged(p, card_w * 0.9 * grow, 0.0, 0.12).into_iter().map(|q| p + (q - p) * vec2(1.3, 0.55)).collect::<Vec<_>>();
    // A darker wet edge, then the puddle itself: opaque enough to read as
    // yellow on green felt.
    let edge: Vec<Pos2> = rim.iter().map(|q| p + (*q - p) * 1.06).collect();
    fan(painter, p, &edge, Color32::from_rgba_unmultiplied(170, 140, 20, 200));
    fan(painter, p, &rim, Color32::from_rgba_unmultiplied(255, 226, 60, 235));
    painter.add(Shape::convex_polygon(ellipse(p + vec2(-card_w * 0.3, -card_w * 0.1), card_w * 0.3 * grow, card_w * 0.08 * grow, 0.0), Color32::from_rgba_unmultiplied(255, 250, 210, 120), Stroke::NONE));
}

/// How the dog is holding itself.
#[derive(Clone, Copy, Default)]
pub struct DogPose {
    /// Running stride, -1 to 1 (0 standing).
    pub gallop: f32,
    /// Tail angle offset.
    pub wag: f32,
    /// Head down to the ground, 0 to 1.
    pub sniff: f32,
    /// Near hind leg raised, 0 to 1.
    pub lift: f32,
    pub tongue: bool,
}

/// Draws the dog with its body centred at `body`, facing `facing` (-1
/// left, +1 right). Returns where its mouth is (for carrying things).
pub fn draw_dog(painter: &egui::Painter, body: Pos2, card_w: f32, facing: f32, pose: DogPose) -> Pos2 {
    let u = card_w * 0.85;
    let body = body - vec2(0.0, pose.gallop.abs() * u * 0.12);
    let stroke = Stroke::new(2.0, DOG_DARK);
    let (rx, ry) = (u * 1.2, u * 0.55);
    let tail_base = body + vec2(-facing * rx * 0.9, -ry * 0.3);
    let tail_tip = tail_base + Rot2::from_angle(-facing * (0.6 + pose.wag)) * vec2(-facing * u * 0.9, -u * 0.3);
    painter.line_segment([tail_base, tail_tip], Stroke::new(u * 0.16, DOG_FUR));
    // Legs: front pair and back pair; the near back leg lifts.
    let foot_y = body.y + ry + u * 0.7;
    for (n, k) in [0.7f32, 0.45, -0.55, -0.8].into_iter().enumerate() {
        let top = body + vec2(facing * k * rx, ry * 0.5);
        let swing = pose.gallop * if n % 2 == 0 { 1.0 } else { -1.0 } * u * 0.3;
        let mut foot = pos2(top.x + swing, foot_y);
        if n == 3 && pose.lift > 0.0 {
            // Up and out to the back.
            foot = top + Rot2::from_angle(facing * pose.lift * 1.9) * (foot - top);
        }
        painter.line_segment([top, foot], Stroke::new(u * 0.22, if n % 2 == 1 { DOG_DARK } else { DOG_FUR }));
        painter.circle_filled(foot, u * 0.12, DOG_DARK);
    }
    painter.add(Shape::convex_polygon(ellipse(body, rx, ry, 0.0), DOG_FUR, stroke));
    // A patch on the back.
    painter.add(Shape::convex_polygon(ellipse(body + vec2(-facing * rx * 0.2, -ry * 0.3), rx * 0.35, ry * 0.4, 0.0), DOG_DARK, Stroke::NONE));
    // Head: down while sniffing, otherwise up and happy.
    let head = body + vec2(facing * rx * 1.05, -ry * (0.9 - 1.1 * pose.sniff));
    painter.circle(head, u * 0.45, DOG_FUR, stroke);
    let snout = head + vec2(facing * u * 0.45, u * 0.12);
    painter.add(Shape::convex_polygon(ellipse(snout, u * 0.3, u * 0.2, 0.0), DOG_FUR, stroke));
    painter.circle_filled(snout + vec2(facing * u * 0.27, -u * 0.04), u * 0.09, Color32::BLACK);
    painter.circle_filled(head + vec2(facing * u * 0.15, -u * 0.12), u * 0.07, Color32::BLACK);
    // Floppy ear, flapping when running.
    let ear = head + vec2(-facing * u * 0.15, u * 0.05);
    painter.add(Shape::convex_polygon(ellipse(ear + vec2(0.0, u * 0.25), u * 0.16, u * 0.32, -facing * (0.3 + pose.gallop * 0.5)), DOG_DARK, Stroke::NONE));
    if pose.tongue {
        painter.add(Shape::convex_polygon(ellipse(snout + vec2(facing * u * 0.05, u * 0.22), u * 0.08, u * 0.14, 0.0), Color32::from_rgb(230, 110, 130), Stroke::NONE));
    }
    snout + vec2(facing * u * 0.2, u * 0.15)
}

pub fn paint_dog(painter: &egui::Painter, area: Rect, card_w: f32, spot: Pos2, dir: f32, t: f32) -> bool {
    let u = card_w * 0.85;
    if t > DOG_DONE {
        return false;
    }
    let (body, facing, moving) = dog_place(area, card_w, spot, dir, t);
    if t > DOG_RUN && t < DOG_BACK {
        return true; // Off screen, turning round.
    }
    let gallop = if moving { (t * if t < DOG_RUN { 22.0 } else { 14.0 }).sin() } else { 0.0 };
    let pose = DogPose {
        gallop,
        // Faster wagging when it's pleased with itself.
        wag: (t * if t > DOG_DRY { 26.0 } else { 16.0 }).sin() * 0.5,
        sniff: if (DOG_ARRIVE..DOG_LIFT).contains(&t) { ((t - DOG_ARRIVE) * 12.0).sin().abs() } else { 0.0 },
        lift: smoothstep((t - DOG_LIFT) / 0.2) * (1.0 - smoothstep((t - DOG_DRY) / 0.2)),
        tongue: t > DOG_DRY && t < DOG_TROT + 0.6,
    };
    draw_dog(painter, body, card_w, facing, pose);
    let body = body - vec2(0.0, gallop.abs() * u * 0.12);
    let (rx, ry) = (u * 1.2, u * 0.55);

    // The stream, arcing down behind it.
    if (DOG_PEE..DOG_DRY).contains(&t) {
        let from = body + vec2(-facing * rx * 0.55, ry * 0.65);
        let to = puddle_spot(spot, card_w, facing);
        let mid = from.lerp(to, 0.5) + vec2(-facing * u * 0.4, -u * 0.5);
        let curve: Vec<Pos2> = (0..=20)
            .map(|i| {
                let f = i as f32 / 20.0;
                from.lerp(mid, f).lerp(mid.lerp(to, f), f)
            })
            .collect();
        painter.add(Shape::line(curve.clone(), Stroke::new(u * 0.11, Color32::from_rgb(200, 160, 20))));
        painter.add(Shape::line(curve, Stroke::new(u * 0.07, PEE)));
        // Droplets running down it, and a splash where it lands.
        let flow = (t * 5.0).fract();
        for k in 0..8 {
            let f = ((k as f32 + flow) / 8.0).min(1.0);
            let p = from.lerp(mid, f).lerp(mid.lerp(to, f), f);
            painter.circle_filled(p, u * 0.07, Color32::from_rgb(255, 240, 140));
        }
        for k in 0..5 {
            let a = -std::f32::consts::PI * (0.15 + 0.7 * k as f32 / 4.0);
            let hop = ((t * 9.0 + k as f32).sin() * 0.5 + 0.5) * u * 0.3;
            painter.circle_filled(to + vec2(a.cos(), a.sin()) * hop, u * 0.04, PEE);
        }
    }
    true
}

// ---------------------------------------------------------------------
// Fireworks gone wrong

/// The fuse burns for MISFIRE_LIT, then the rocket skitters for MISFIRE_RUN
/// and goes off.
pub const MISFIRE_LIT: f32 = 0.8;
pub const MISFIRE_RUN: f32 = 2.0;
const MISFIRE_SPEED: f32 = 950.0;
/// Path samples per second.
const MISFIRE_RATE: f32 = 60.0;

/// The rocket's path across the table from `start` (sampled MISFIRE_RATE
/// times a second from MISFIRE_LIT), and the bangs along the way: where and
/// when (the last one is its own).
pub fn misfire_path(seed: u64, area: Rect, card_w: f32, start: Pos2) -> (Vec<Pos2>, Vec<(Pos2, f32)>) {
    let mut rng = SplitMix64::new(seed);
    let inner = area.shrink(card_w * 0.4);
    let mut pos = start;
    let mut dir = unit(&mut rng) * TAU;
    let steps = (MISFIRE_RUN * MISFIRE_RATE) as usize;
    let mut path = Vec::with_capacity(steps + 1);
    for k in 0..=steps {
        path.push(pos);
        if k % 18 == 0 {
            dir += (unit(&mut rng) - 0.5) * 2.4; // A swerve.
        }
        let mut next = pos + vec2(dir.cos(), dir.sin()) * MISFIRE_SPEED / MISFIRE_RATE;
        // Bounce off the edges of the table.
        if next.x < inner.left() || next.x > inner.right() {
            dir = PI_F - dir;
            next.x = next.x.clamp(inner.left(), inner.right());
        }
        if next.y < inner.top() || next.y > inner.bottom() {
            dir = -dir;
            next.y = next.y.clamp(inner.top(), inner.bottom());
        }
        pos = next;
    }
    let mut bangs: Vec<(Pos2, f32)> = (0..3)
        .map(|_| {
            let k = ((0.2 + 0.6 * unit(&mut rng)) * steps as f32) as usize;
            // Another firework set off where it passes, a little to the side.
            let off = vec2(unit(&mut rng) - 0.5, unit(&mut rng) - 0.5) * card_w * 1.5;
            (path[k] + off, MISFIRE_LIT + k as f32 / MISFIRE_RATE)
        })
        .collect();
    bangs.sort_by(|a, b| a.1.total_cmp(&b.1));
    bangs.push((*path.last().expect("a path"), MISFIRE_LIT + MISFIRE_RUN));
    (path, bangs)
}

/// Where the rocket is at `t`, and which way it points.
fn misfire_at(path: &[Pos2], start: Pos2, t: f32) -> (Pos2, f32) {
    if t < MISFIRE_LIT || path.len() < 2 {
        return (start, -PI_F / 2.0);
    }
    let k = (((t - MISFIRE_LIT) * MISFIRE_RATE) as usize).min(path.len() - 2);
    let d = path[k + 1] - path[k];
    (path[k], d.y.atan2(d.x))
}

fn paint_firework(painter: &egui::Painter, at: Pos2, angle: f32, u: f32) {
    let rot = Rot2::from_angle(angle);
    let p = |x: f32, y: f32| at + rot * vec2(x * u, y * u);
    // A red tube pointing along `angle`, a cone on the front, a stick behind.
    painter.line_segment([p(-0.2, 0.0), p(-1.1, 0.0)], Stroke::new(2.5, Color32::from_rgb(170, 130, 80)));
    painter.add(Shape::convex_polygon(vec![p(-0.25, -0.1), p(0.35, -0.1), p(0.35, 0.1), p(-0.25, 0.1)], Color32::from_rgb(210, 45, 45), Stroke::new(1.5, Color32::from_rgb(110, 20, 20))));
    painter.add(Shape::convex_polygon(vec![p(0.35, -0.1), p(0.55, 0.0), p(0.35, 0.1)], Color32::from_rgb(240, 200, 60), Stroke::NONE));
    painter.line_segment([p(0.0, -0.1), p(0.0, 0.1)], Stroke::new(2.0, Color32::from_rgb(250, 230, 120)));
}

/// The scorched track and the bang marks it leaves.
pub fn paint_misfire_marks(painter: &egui::Painter, card_w: f32, path: &[Pos2], bangs: &[(Pos2, f32)], shift: Vec2, t: f32) {
    if t > MISFIRE_LIT && !path.is_empty() {
        let k = (((t - MISFIRE_LIT) * MISFIRE_RATE) as usize).min(path.len() - 1);
        let track: Vec<Pos2> = path[..=k].iter().map(|p| *p + shift).collect();
        painter.add(Shape::line(track, Stroke::new(card_w * 0.08, Color32::from_black_alpha(90))));
    }
    for &(p, at) in bangs {
        let s = t - at;
        if s >= 0.0 {
            for r in 0..4 {
                painter.circle_filled(p + shift, card_w * (0.9 - 0.18 * r as f32) * smoothstep(s / 0.2), Color32::from_black_alpha(35 + 25 * r as u8));
            }
        }
    }
}

/// The rocket (fuse, run, bang), the bangs it sets off, and the dud left
/// fizzing.
pub fn paint_misfire(painter: &egui::Painter, card_w: f32, path: &[Pos2], bangs: &[(Pos2, f32)], start: Pos2, shift: Vec2, t: f32) {
    let u = card_w;
    let end = MISFIRE_LIT + MISFIRE_RUN;
    // The dud, lying beside where it all started, fizzing now and then.
    let dud = start + shift + vec2(u * 0.9, u * 0.4);
    paint_firework(painter, dud, 0.3, u * 0.8);
    let fizz = (t * 1.4).fract();
    if t > end + 0.3 && fizz < 0.25 {
        for k in 0..6 {
            let a = k as f32 * 1.1 + t * 7.0;
            painter.circle_filled(dud + vec2(-u * 0.75, 0.0) + vec2(a.cos(), a.sin()) * u * 0.15 * (1.0 + fizz * 4.0), 2.0, Color32::from_rgb(255, 220, 120));
        }
    }
    if t < end {
        let (at, angle) = misfire_at(path, start, t);
        let at = at + shift;
        if t < MISFIRE_LIT {
            // Standing, the fuse spitting.
            paint_firework(painter, at, -PI_F / 2.0, u);
            let fuse = at + vec2(0.0, u * 0.5);
            for k in 0..8 {
                let a = k as f32 * 0.8 + t * 30.0;
                painter.circle_filled(fuse + vec2(a.cos(), a.sin()) * u * 0.12 * ((t * 23.0 + k as f32).sin().abs() + 0.3), 2.0, Color32::from_rgb(255, 230, 120));
            }
        } else {
            // Skittering: a jet of sparks out the back.
            let k = (((t - MISFIRE_LIT) * MISFIRE_RATE) as usize).min(path.len().saturating_sub(1));
            for (n, p) in path[k.saturating_sub(24)..=k].iter().rev().enumerate() {
                let fade = 1.0 - n as f32 / 25.0;
                painter.circle_filled(*p + shift + vec2(((n * 7) % 5) as f32 - 2.0, ((n * 3) % 5) as f32 - 2.0) * 2.0, 2.5 * fade + 1.0, Color32::from_rgb(255, 180, 70).gamma_multiply(fade));
            }
            paint_firework(painter, at, angle, u);
        }
    }
    // The bangs: a flash and a starburst of colour.
    let colors = [Color32::from_rgb(255, 90, 90), Color32::from_rgb(255, 220, 80), Color32::from_rgb(120, 220, 255), Color32::from_rgb(200, 140, 255)];
    for (n, &(p, at)) in bangs.iter().enumerate() {
        let s = t - at;
        if !(0.0..0.6).contains(&s) {
            continue;
        }
        let p = p + shift;
        let big = if n + 1 == bangs.len() { 1.8 } else { 1.0 };
        let k = s / 0.6;
        painter.circle_filled(p, u * 0.6 * big * (1.0 - k), Color32::from_white_alpha((230.0 * (1.0 - k)) as u8));
        for r in 0..16 {
            let a = r as f32 / 16.0 * TAU + n as f32;
            let d = u * big * (0.3 + 2.0 * k);
            let c = colors[(r + n) % colors.len()].gamma_multiply(1.0 - k);
            painter.line_segment([p + vec2(a.cos(), a.sin()) * d * 0.6, p + vec2(a.cos(), a.sin()) * d], Stroke::new(3.0, c));
        }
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
        const { assert!(CAT_SQUAT < CAT_POOP && CAT_POOP < CAT_LEAVE && CAT_LEAVE < CAT_DONE) };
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
    fn new_styles_have_sensible_timelines() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        // Bullets: inside the table, in time order per pass, all done in ~2 s.
        let holes = bullet_holes(5, area, 80.0);
        assert_eq!(holes.len(), 48);
        assert!(holes.iter().all(|(p, _)| area.expand(80.0).contains(*p)));
        assert!(bullets_end(&holes) < 2.2);
        // The axe speeds up and the nuke's flash comes and goes.
        assert!(AXE_CHOPS.windows(3).all(|w| w[2] - w[1] <= w[1] - w[0] + 1e-6));
        assert_eq!(chops_by(0.0), 0);
        assert_eq!(chops_by(AXE_LAST), AXE_CHOPS.len());
        assert_eq!(nuke_flash(NUKE_DROP - 0.1), 0.0);
        assert!(nuke_flash(NUKE_DROP + 0.01) > 0.9);
        assert_eq!(nuke_flash(NUKE_DROP + 1.0), 0.0);
        // The chainsaw waits, then travels and leaves.
        assert_eq!(saw_tip(-100.0, 1.0, SAW_REV), -100.0);
        assert!(saw_tip(-100.0, 1.0, SAW_REV + 1.0) > 500.0);
        let ctx = egui::Context::default();
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        assert!(paint_chainsaw(&painter, area, 80.0, -100.0, 1.0, 300.0, 0.2));
        assert!(!paint_chainsaw(&painter, area, 80.0, -100.0, 1.0, 300.0, 5.0), "saw must leave");
        assert!(!paint_chainsaw(&painter, area, 80.0, 1100.0, -1.0, 300.0, 5.0), "from either side");
        // Everything that comes on goes off again.
        assert!(!paint_tornado(&painter, area, 80.0, -150.0, 1.0, 6.0));
        assert!(!paint_tornado(&painter, area, 80.0, 1150.0, -1.0, 6.0));
        assert!(!paint_wrecking_ball(&painter, area, 80.0, 1.0, BALL_SWING + 0.5));
        assert!(!paint_fire(&painter, area, 80.0, pos2(500.0, 350.0), 8.0), "the fire dies down");
        assert!(!paint_stomp(&painter, area, 80.0, pos2(500.0, 350.0), 3.0));
        assert!(!paint_dog(&painter, area, 80.0, pos2(500.0, 350.0), 1.0, DOG_DONE + 0.1));
        // The ball sweeps from beyond one edge to beyond the other, lowest
        // in the middle.
        let (_, a) = wrecking_ball(area, 80.0, 1.0, 0.0);
        let (_, m) = wrecking_ball(area, 80.0, 1.0, BALL_SWING / 2.0);
        let (_, b) = wrecking_ball(area, 80.0, 1.0, BALL_SWING);
        assert!(a.x < area.left() && b.x > area.right(), "{a:?} {b:?}");
        assert!(m.y > a.y && (m.x - area.center().x).abs() < 1.0);
        assert_eq!(crack_at(Style::Stomp), STOMP_HIT);
        // The misfiring rocket stays on the table and ends with its own bang.
        let (path, bangs) = misfire_path(5, area, 80.0, pos2(500.0, 350.0));
        assert!(path.iter().all(|p| area.contains(*p)));
        assert_eq!(bangs.len(), 4);
        assert_eq!(bangs.last().unwrap(), &(*path.last().unwrap(), MISFIRE_LIT + MISFIRE_RUN));
        assert!(bangs.windows(2).all(|w| w[0].1 <= w[1].1));
        assert_eq!(crack_at(Style::Punch), 0.0);
        for i in 0..60 {
            let t = i as f32 * 0.08;
            paint_nuke(&painter, area, 80.0, pos2(500.0, 350.0), t);
            paint_axe(&painter, 80.0, pos2(500.0, 350.0), 1.0, t);
            paint_axe_hole(&painter, 80.0, pos2(500.0, 350.0), t);
            paint_nuke_scorch(&painter, 80.0, pos2(500.0, 350.0), t);
            paint_saw_cut(&painter, area, 80.0, -100.0, 1.0, 300.0, t);
            paint_cat_mess(&painter, 80.0, pos2(500.0, 300.0), 1.0, t);
            paint_tornado(&painter, area, 80.0, -150.0, 1.0, t);
            paint_black_hole(&painter, 80.0, pos2(500.0, 350.0), t);
            paint_wrecking_ball(&painter, area, 80.0, 1.0, t);
            paint_char(&painter, 80.0, pos2(500.0, 350.0), t);
            paint_fire(&painter, area, 80.0, pos2(500.0, 350.0), t);
            paint_stomp(&painter, area, 80.0, pos2(500.0, 350.0), t);
            paint_footprint(&painter, 80.0, pos2(500.0, 350.0), t);
            paint_dog(&painter, area, 80.0, pos2(500.0, 350.0), 1.0, t);
            paint_puddle(&painter, 80.0, pos2(500.0, 350.0), 1.0, t);
            let (path, bangs) = misfire_path(3, area, 80.0, pos2(500.0, 350.0));
            paint_misfire(&painter, 80.0, &path, &bangs, pos2(500.0, 350.0), Vec2::ZERO, t);
            paint_misfire_marks(&painter, 80.0, &path, &bangs, Vec2::ZERO, t);
            paint_bullets(&painter, 80.0, &holes, Vec2::ZERO, t);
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

    /// The sharp side has to lead: just before each blow lands, the head
    /// moves the way the edge faces, and at the blow the edge is in the hole.
    #[test]
    fn the_axe_hits_with_its_edge() {
        let hole = pos2(500.0, 300.0);
        let card_w = 80.0;
        for side in [-1.0, 1.0] {
            for &c in &AXE_CHOPS {
                let before = axe_pose(card_w, hole, side, c - 0.04);
                let at = axe_pose(card_w, hole, side, c);
                let moving = at.head - before.head;
                assert!(moving.length() > 1.0, "side {side} chop {c}: the head should be swinging");
                assert!(moving.normalized().dot(before.edge) > 0.7, "side {side} chop {c}: the edge trails the swing");
                let cut = at.head + at.edge * card_w * AXE_REACH;
                assert!((cut - hole).length() < card_w * 0.01, "side {side} chop {c}: the edge lands {:?} from the hole", cut - hole);
            }
        }
    }
}
