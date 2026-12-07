//! Table backgrounds. Each built-in one is a small tile generated in code at
//! startup and repeated across the table, so backgrounds cost no files and
//! next to nothing in app size. Every tile wraps seamlessly: all noise here
//! is periodic over the tile.

use crate::cards::SplitMix64;

pub const TILE: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Background {
    GreenFelt,
    BlueFelt,
    RedFelt,
    Wood,
    Slate,
    Casino,
}

impl Background {
    pub const ALL: [Background; 6] = [
        Background::GreenFelt,
        Background::BlueFelt,
        Background::RedFelt,
        Background::Wood,
        Background::Slate,
        Background::Casino,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Background::GreenFelt => "Green felt",
            Background::BlueFelt => "Blue felt",
            Background::RedFelt => "Red felt",
            Background::Wood => "Wood",
            Background::Slate => "Slate",
            Background::Casino => "Casino",
        }
    }

    /// Opaque RGBA pixels, `TILE` x `TILE`, or None if it is drawn from SVG
    /// (see `casino_svg`).
    pub fn tile(self) -> Option<Vec<u8>> {
        match self {
            Background::GreenFelt => Some(felt([24, 92, 58], 1)),
            Background::BlueFelt => Some(felt([22, 66, 112], 2)),
            Background::RedFelt => Some(felt([112, 26, 34], 3)),
            Background::Wood => Some(wood()),
            Background::Slate => Some(slate()),
            Background::Casino => None,
        }
    }
}

/// Periodic value noise: a lattice of `cells` x `cells` random values that
/// wraps around, smoothly interpolated. Returns 0..1.
/// `cx` and `cy` may differ, for streaky noise that still wraps.
struct Noise {
    cx: usize,
    cy: usize,
    values: Vec<f32>,
}

impl Noise {
    fn new(cells: usize, seed: u64) -> Noise {
        Noise::stretched(cells, cells, seed)
    }

    fn stretched(cx: usize, cy: usize, seed: u64) -> Noise {
        let mut rng = SplitMix64::new(seed);
        let values = (0..cx * cy).map(|_| (rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32).collect();
        Noise { cx, cy, values }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        // x, y in tile pixels; one lattice cell spans TILE / cells pixels.
        let (fx, fy) = (x * self.cx as f32 / TILE as f32, y * self.cy as f32 / TILE as f32);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (smooth(fx - x0), smooth(fy - y0));
        let (cx, cy) = (self.cx as i64, self.cy as i64);
        let v = |i: i64, j: i64| self.values[(j.rem_euclid(cy) * cx + i.rem_euclid(cx)) as usize];
        let (i, j) = (x0 as i64, y0 as i64);
        let top = lerp(v(i, j), v(i + 1, j), tx);
        let bottom = lerp(v(i, j + 1), v(i + 1, j + 1), tx);
        lerp(top, bottom, ty)
    }
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Sum of periodic octaves, 0..1.
fn fbm(octaves: &[Noise], x: f32, y: f32) -> f32 {
    let mut sum = 0.0;
    let mut weight = 0.0;
    let mut amp = 1.0;
    for n in octaves {
        sum += n.at(x, y) * amp;
        weight += amp;
        amp *= 0.5;
    }
    sum / weight
}

fn octaves(first_cells: usize, count: usize, seed: u64) -> Vec<Noise> {
    (0..count).map(|k| Noise::new(first_cells << k, seed.wrapping_add(k as u64 * 7919))).collect()
}

fn shade(base: [u8; 3], factor: f32) -> [u8; 3] {
    base.map(|c| (c as f32 * factor).round().clamp(0.0, 255.0) as u8)
}

fn image(mut pixel: impl FnMut(usize, usize) -> [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(TILE * TILE * 4);
    for y in 0..TILE {
        for x in 0..TILE {
            let [r, g, b] = pixel(x, y);
            out.extend_from_slice(&[r, g, b, 255]);
        }
    }
    out
}

/// Felt: soft blotches plus fine fibre grain.
fn felt(base: [u8; 3], seed: u64) -> Vec<u8> {
    let soft = octaves(4, 3, seed);
    let fibre = octaves(64, 2, seed ^ 0xF17E);
    let mut grain = SplitMix64::new(seed ^ 0x6A41);
    image(|x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let blotch = fbm(&soft, fx, fy) - 0.5;
        let fib = fbm(&fibre, fx, fy) - 0.5;
        let speck = (grain.below(1000) as f32 / 1000.0 - 0.5) * 0.05;
        shade(base, 1.0 + blotch * 0.16 + fib * 0.10 + speck)
    })
}

/// Wood: grain lines that ripple with noise, plus fine streaks.
fn wood() -> Vec<u8> {
    let warp = octaves(2, 3, 41);
    // Long along the grain (x), fine across it (y).
    let streak = [Noise::stretched(8, 64, 43), Noise::stretched(16, 128, 47)];
    let dark = [92.0, 58.0, 32.0];
    let light = [156.0, 104.0, 60.0];
    image(|x, y| {
        let (fx, fy) = (x as f32, y as f32);
        // An integer number of grain bands across the tile keeps it periodic.
        let phase = fy / TILE as f32 * 14.0 + fbm(&warp, fx, fy) * 0.9;
        let band = 0.5 + 0.5 * (phase * std::f32::consts::TAU).sin();
        let t = band.powf(2.2) * 0.55 + fbm(&streak, fx, fy) * 0.55;
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|i| lerp(dark[i], light[i], t).round() as u8)
    })
}

/// Slate: dark, cool, with large soft patches.
fn slate() -> Vec<u8> {
    let patches = octaves(3, 4, 77);
    let mut grain = SplitMix64::new(79);
    image(|x, y| {
        let p = fbm(&patches, x as f32, y as f32) - 0.5;
        let speck = (grain.below(1000) as f32 / 1000.0 - 0.5) * 0.06;
        shade([46, 52, 60], 1.0 + p * 0.30 + speck)
    })
}

/// Casino: gold diamond lattice on burgundy, rendered from SVG.
pub fn casino_svg() -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="{TILE}" height="{TILE}"><rect width="64" height="64" fill="#5c0f1c"/><path d="M32 0 L64 32 L32 64 L0 32 Z" fill="#6b1424" stroke="#c9a24a" stroke-width="1.2"/><path d="M32 12 L52 32 L32 52 L12 32 Z" fill="none" stroke="#c9a24a" stroke-width="0.6" opacity="0.5"/><circle cx="32" cy="32" r="2.2" fill="#e2c26a"/><circle cx="0" cy="0" r="2.2" fill="#e2c26a"/><circle cx="64" cy="0" r="2.2" fill="#e2c26a"/><circle cx="0" cy="64" r="2.2" fill="#e2c26a"/><circle cx="64" cy="64" r="2.2" fill="#e2c26a"/></svg>"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(t: &[u8], x: usize, y: usize) -> [f32; 3] {
        let i = (y * TILE + x) * 4;
        [t[i] as f32, t[i + 1] as f32, t[i + 2] as f32]
    }

    fn diff(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|i| (a[i] - b[i]).abs()).sum()
    }

    /// The tile's right edge must meet its left edge (and bottom meet top)
    /// as smoothly as neighbouring columns inside the tile meet each other,
    /// or the repeat shows a seam.
    #[test]
    fn tiles_wrap_without_seams() {
        for bg in Background::ALL {
            let Some(t) = bg.tile() else { continue };
            assert_eq!(t.len(), TILE * TILE * 4);
            let seam_x: f32 = (0..TILE).map(|y| diff(px(&t, TILE - 1, y), px(&t, 0, y))).sum();
            let inner_x: f32 = (0..TILE).map(|y| diff(px(&t, TILE / 2 - 1, y), px(&t, TILE / 2, y))).sum();
            let seam_y: f32 = (0..TILE).map(|x| diff(px(&t, x, TILE - 1), px(&t, x, 0))).sum();
            let inner_y: f32 = (0..TILE).map(|x| diff(px(&t, x, TILE / 2 - 1), px(&t, x, TILE / 2))).sum();
            assert!(seam_x < inner_x * 2.0 + 1.0, "{bg:?}: vertical seam {seam_x} vs inside {inner_x}");
            assert!(seam_y < inner_y * 2.0 + 1.0, "{bg:?}: horizontal seam {seam_y} vs inside {inner_y}");
        }
    }

    #[test]
    fn tiles_are_deterministic_and_textured() {
        for bg in Background::ALL {
            let Some(t) = bg.tile() else { continue };
            assert_eq!(Some(t.clone()), bg.tile(), "{bg:?} changes between runs");
            let first = px(&t, 0, 0);
            assert!((0..TILE).any(|x| diff(px(&t, x, x), first) > 6.0), "{bg:?} is flat");
        }
    }

    #[test]
    fn periodic_noise_wraps() {
        let n = Noise::new(8, 5);
        for y in [0.0, 13.5, 200.25] {
            assert!((n.at(0.0, y) - n.at(TILE as f32, y)).abs() < 1e-5);
        }
    }
}

/// Writes 2 x 2 repeats of every built-in background side by side, to check
/// tiling by eye: `BG_SHEET=/path/out.png cargo test bg_sheet -- --ignored`
#[cfg(test)]
#[test]
#[ignore]
fn bg_sheet() {
    use resvg::tiny_skia;
    let out = std::env::var("BG_SHEET").expect("set BG_SHEET");
    let r = crate::render::Rasterizer::new();
    let n = Background::ALL.len();
    let (w, h) = ((TILE * 2 + 16) * n, TILE * 2);
    let mut sheet = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
    for (i, bg) in Background::ALL.iter().enumerate() {
        let rgba = match bg.tile() {
            Some(t) => t,
            None => r.render_rgba(&casino_svg(), TILE as u32).unwrap().2,
        };
        let tile = tiny_skia::Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(TILE as u32, TILE as u32).unwrap()).unwrap();
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let x = i * (TILE * 2 + 16) + dx * TILE;
            sheet.draw_pixmap(x as i32, (dy * TILE) as i32, tile.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
    }
    sheet.save_png(out).unwrap();
}
