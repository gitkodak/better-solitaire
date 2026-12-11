//! The app icon, drawn in code like the cards: a fan of cards bursting off
//! the felt, the Ace of Spades in front in mirrored shades.
//!
//! The same picture is the Dock and window icon while the app runs
//! (`window_icon`) and, through `--write-iconset`, the bundle's AppIcon.icns
//! (see scripts/bundle-macos.sh).

use std::fmt::Write as _;
use std::path::Path;

use crate::art::{FONT, suit_shape};
use crate::cards::Suit;
use crate::render::Rasterizer;

/// The icon on a 1024 canvas. The tile follows Apple's icon grid (824
/// square at 100, corner radius 185) so macOS shows it as is rather than
/// framing it in a grey tile of its own.
pub fn svg() -> String {
    let mut s = String::new();
    s.push_str(r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024"><defs>"##);
    // Felt, lit from above the fan.
    s.push_str(r##"<radialGradient id="felt" cx="512" cy="430" r="560" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#3ccf7f"/><stop offset="0.45" stop-color="#178a4c"/><stop offset="1" stop-color="#06341f"/></radialGradient>"##);
    s.push_str(r##"<clipPath id="tile"><rect x="100" y="100" width="824" height="824" rx="185"/></clipPath>"##);
    s.push_str(r##"<filter id="shadow" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="14"/></filter>"##);
    s.push_str(r##"<filter id="glow" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="22"/></filter>"##);
    // Mirrored shades: a sunset in each lens.
    s.push_str(r##"<linearGradient id="lens" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a1a6e"/><stop offset="0.5" stop-color="#ff3d9a"/><stop offset="1" stop-color="#ffd04d"/></linearGradient>"##);
    s.push_str(r##"<linearGradient id="sheen" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0"/><stop offset="1" stop-color="#ffffff" stop-opacity="0.25"/></linearGradient>"##);
    s.push_str(r##"<pattern id="lattice" width="28" height="28" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="28" height="28" fill="#1f4f8b"/><path d="M0 0 H28 M0 0 V28" stroke="#7fa6dc" stroke-width="5"/></pattern>"##);
    s.push_str("</defs>");

    s.push_str(r##"<g clip-path="url(#tile)"><rect x="100" y="100" width="824" height="824" fill="url(#felt)"/>"##);
    // Rays bursting out from behind the fan.
    let (rx, ry) = (512.0f32, 560.0f32);
    for i in 0..18 {
        let a0 = (i as f32) * std::f32::consts::TAU / 18.0;
        let a1 = a0 + std::f32::consts::TAU / 36.0;
        let r = 900.0;
        let _ = write!(
            s,
            r##"<path d="M{rx} {ry} L{:.1} {:.1} L{:.1} {:.1} Z" fill="#ffffff" opacity="0.07"/>"##,
            rx + r * a0.cos(),
            ry + r * a0.sin(),
            rx + r * a1.cos(),
            ry + r * a1.sin()
        );
    }
    // A warm glow behind the cards.
    s.push_str(r##"<circle cx="512" cy="520" r="250" fill="#ffe27a" opacity="0.35" filter="url(#glow)"/>"##);

    // The fan, each card turned about a point below the tile.
    let card = |s: &mut String, angle: f32, body: &str| {
        let _ = write!(s, r##"<g transform="translate(540 1010) rotate({angle}) translate(0 -670) scale(1.04)">"##);
        s.push_str(r##"<rect x="-142" y="14" width="300" height="420" rx="30" fill="#000000" opacity="0.45" filter="url(#shadow)"/>"##);
        s.push_str(r##"<rect x="-150" y="0" width="300" height="420" rx="30" fill="#fffdf7" stroke="#c9c3b3" stroke-width="3"/>"##);
        s.push_str(body);
        s.push_str("</g>");
    };
    card(&mut s, -21.0, r##"<rect x="-132" y="18" width="264" height="384" rx="18" fill="url(#lattice)" stroke="#173d6c" stroke-width="5"/>"##);
    card(&mut s, -5.0, &ace(Suit::Hearts, "#f23a1d", ""));
    card(&mut s, 12.0, &ace(Suit::Spades, "#1b1b1b", &shades()));
    s.push_str("</g>");

    // Sparkles.
    for (x, y, r) in [(232.0, 300.0, 46.0), (800.0, 250.0, 34.0), (850.0, 640.0, 22.0)] {
        s.push_str(&sparkle(x, y, r));
    }
    s.push_str("</svg>");
    s
}

/// An ace: index in the corner and one big pip, in the card's own frame
/// (x -150..150, y 0..420), with `extra` drawn over the pip.
fn ace(suit: Suit, ink: &str, extra: &str) -> String {
    let pip = |cx: f32, cy: f32, size: f32| {
        let k = size / 100.0;
        format!(r##"<g transform="translate({cx} {cy}) scale({k}) translate(-50 -50)" fill="{ink}">{}</g>"##, suit_shape(suit))
    };
    format!(
        r##"<text x="-108" y="70" font-family="{FONT}" font-size="66" font-weight="bold" text-anchor="middle" fill="{ink}">A</text>{}{}{extra}"##,
        pip(-108.0, 108.0, 42.0),
        pip(0.0, 230.0, 190.0)
    )
}

/// Aviator shades across the big spade (pip centred at 0, 230, size 190),
/// wider than the spade itself.
fn shades() -> String {
    let (y, w, h) = (198.0f32, 64.0f32, 50.0f32);
    let lens = |cx: f32| {
        let (l, r) = (cx - w, cx + w);
        format!(
            r##"<path d="M{l} {y} Q{cx} {} {r} {y} Q{} {} {cx} {} Q{} {} {l} {y} Z" fill="url(#lens)" stroke="#f3c64a" stroke-width="8" stroke-linejoin="round"/><path d="M{} {} L{} {}" stroke="#ffffff" stroke-width="8" stroke-linecap="round" opacity="0.85"/>"##,
            y - 12.0,
            r - 2.0,
            y + h * 0.75,
            y + h,
            l + 2.0,
            y + h * 0.75,
            cx - w * 0.55,
            y + 10.0,
            cx - w * 0.3,
            y + h * 0.55,
        )
    };
    format!(
        r##"<path d="M-14 {} Q0 {} 14 {}" fill="none" stroke="#f3c64a" stroke-width="8"/><path d="M{} {y} L{} {} M{} {y} L{} {}" stroke="#f3c64a" stroke-width="8" stroke-linecap="round"/>{}{}"##,
        y + 4.0,
        y - 8.0,
        y + 4.0,
        -2.0 * w - 4.0,
        -2.0 * w - 20.0,
        y - 12.0,
        2.0 * w + 4.0,
        2.0 * w + 20.0,
        y - 12.0,
        lens(-w - 4.0),
        lens(w + 4.0)
    )
}

/// A four-pointed gold twinkle.
fn sparkle(x: f32, y: f32, r: f32) -> String {
    let t = r * 0.18;
    format!(
        r##"<path d="M{x} {} Q{} {} {} {y} Q{} {} {x} {} Q{} {} {} {y} Q{} {} {x} {} Z" fill="#fff3b0"/>"##,
        y - r,
        x + t,
        y - t,
        x + r,
        x + t,
        y + t,
        y + r,
        x - t,
        y + t,
        x - r,
        x - t,
        y - t,
        y - r
    )
}

/// The icon as straight (not premultiplied) RGBA, `px` square.
pub fn rgba(px: u32) -> Option<Vec<u8>> {
    let (_, _, mut pixels) = Rasterizer::new().render_rgba(&svg(), px)?;
    for p in pixels.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Some(pixels)
}

/// For the Dock and window while the app runs.
pub fn window_icon() -> Option<eframe::egui::IconData> {
    const PX: u32 = 512;
    Some(eframe::egui::IconData { rgba: rgba(PX)?, width: PX, height: PX })
}

/// Writes the PNGs `iconutil` turns into AppIcon.icns.
pub fn write_iconset(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for size in [16u32, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let px = size * scale;
            let pixels = rgba(px).ok_or("couldn't draw the icon")?;
            let path = dir.join(format!("icon_{size}x{size}{suffix}.png"));
            image::save_buffer(&path, &pixels, px, px, image::ExtendedColorType::Rgba8).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_draws_and_its_corners_are_clear() {
        let px = 256;
        let pixels = rgba(px).expect("the icon SVG should parse and draw");
        let at = |x: u32, y: u32| pixels[((y * px + x) * 4 + 3) as usize];
        // Outside the rounded tile: see-through, so macOS doesn't frame it.
        assert_eq!(at(2, 2), 0);
        assert_eq!(at(px - 3, px - 3), 0);
        assert_eq!(at(28, 28), 0, "the tile's rounded corner");
        // Inside: solid.
        assert_eq!(at(px / 2, px / 2), 255);
        assert_eq!(at(px / 2, 30), 255, "the tile's top edge");
        // The soft edge is straight alpha, as PNGs and the Dock expect: in
        // premultiplied pixels no colour can exceed the alpha, which would
        // darken the edge into a grey fringe.
        let edge: Vec<&[u8]> = pixels.chunks_exact(4).filter(|p| p[3] > 0 && p[3] < 128).collect();
        assert!(!edge.is_empty(), "the tile should have a soft edge");
        assert!(edge.iter().any(|p| p[..3].iter().any(|&c| c > p[3])), "edge pixels are still premultiplied");
    }
}
