//! The app icon, drawn in code like the cards: a fan of cards bursting off
//! the felt, the Ace of Spades in front in mirrored shades.
//!
//! The same picture is the Dock and window icon while the app runs
//! (`window_icon`), and the app writes it out for packaging: the macOS
//! iconset (`--write-iconset`, see scripts/bundle-macos.sh), the Windows
//! .ico embedded in the .exe (`--write-ico`, see build.rs) and the Linux
//! hicolor icons (`--write-hicolor`, see scripts/package-linux.sh).

use std::fmt::Write as _;
use std::path::Path;

use crate::art::{FONT, suit_shape};
use crate::cards::Suit;
use crate::render::Rasterizer;

/// How much room the tile gets on its canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// Apple's icon grid: an 824 tile at 100 on a 1024 canvas (corner
    /// radius 185), so macOS shows it as is rather than framing it in a
    /// grey tile of its own.
    Apple,
    /// The tile nearly filling the canvas, as Windows, Linux and Android
    /// launcher icons do.
    Tight,
    /// Square, edge to edge, no rounded corners: iOS rounds icons itself.
    Square,
}

impl Frame {
    /// Native for the platform this was built for.
    pub const NATIVE: Frame = if cfg!(target_os = "macos") { Frame::Apple } else { Frame::Tight };
}

/// The icon as SVG. Drawn on a 1024 canvas; `Frame::Tight` just crops it.
pub fn svg(frame: Frame) -> String {
    let view = match frame {
        Frame::Apple => "0 0 1024 1024",
        Frame::Tight => "84 84 856 856",
        Frame::Square => "100 100 824 824",
    };
    let corner = if frame == Frame::Square { 0 } else { 185 };
    let mut s = String::new();
    let _ = write!(s, r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="{view}"><defs>"##);
    // Felt, lit from above the fan.
    s.push_str(r##"<radialGradient id="felt" cx="512" cy="430" r="560" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#3ccf7f"/><stop offset="0.45" stop-color="#178a4c"/><stop offset="1" stop-color="#06341f"/></radialGradient>"##);
    let _ = write!(s, r##"<clipPath id="tile"><rect x="100" y="100" width="824" height="824" rx="{corner}"/></clipPath>"##);
    s.push_str(r##"<filter id="shadow" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="14"/></filter>"##);
    s.push_str(r##"<filter id="glow" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="22"/></filter>"##);
    // Mirrored shades: a sunset in each lens.
    s.push_str(r##"<linearGradient id="lens" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a1a6e"/><stop offset="0.5" stop-color="#ff3d9a"/><stop offset="1" stop-color="#ffd04d"/></linearGradient>"##);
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
pub fn rgba(frame: Frame, px: u32) -> Option<Vec<u8>> {
    let (_, _, mut pixels) = Rasterizer::new().render_rgba(&svg(frame), px)?;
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

fn png(frame: Frame, px: u32) -> Result<Vec<u8>, String> {
    let pixels = rgba(frame, px).ok_or("couldn't draw the icon")?;
    let mut out = Vec::new();
    image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut out), &pixels, px, px, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// For the Dock (macOS) or the title bar and taskbar while the app runs.
pub fn window_icon() -> Option<eframe::egui::IconData> {
    const PX: u32 = 512;
    Some(eframe::egui::IconData { rgba: rgba(Frame::NATIVE, PX)?, width: PX, height: PX })
}

/// Writes the PNGs `iconutil` turns into AppIcon.icns.
pub fn write_iconset(dir: &Path) -> Result<(), String> {
    for size in [16u32, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            write_file(&dir.join(format!("icon_{size}x{size}{suffix}.png")), &png(Frame::Apple, size * scale)?)?;
        }
    }
    Ok(())
}

/// The sizes in the Windows .ico.
const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// A Windows .ico holding PNGs (understood since Windows Vista).
pub fn ico() -> Result<Vec<u8>, String> {
    let images: Vec<(u32, Vec<u8>)> = ICO_SIZES.iter().map(|&px| Ok((px, png(Frame::Tight, px)?))).collect::<Result<_, String>>()?;
    let count = images.len() as u16;
    let mut out = Vec::new();
    // ICONDIR: reserved, type 1 (icon), image count.
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (px, data) in &images {
        // ICONDIRENTRY: width and height (0 means 256), no palette,
        // reserved, one plane, 32 bits per pixel, size, offset.
        let side = if *px >= 256 { 0 } else { *px as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        out.extend_from_slice(data);
    }
    Ok(out)
}

pub fn write_ico(path: &Path) -> Result<(), String> {
    write_file(path, &ico()?)
}

/// Writes Android's launcher icons into a `res` folder:
/// `mipmap-<density>/ic_launcher.png`.
pub fn write_android_res(res: &Path) -> Result<(), String> {
    for (density, px) in [("mdpi", 48u32), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)] {
        write_file(&res.join(format!("mipmap-{density}/ic_launcher.png")), &png(Frame::Tight, px)?)?;
    }
    Ok(())
}

/// Writes an iOS asset catalog's app icon set (`AppIcon.appiconset`):
/// one opaque 1024 square, which `actool` makes every size from.
pub fn write_ios_icon(set: &Path) -> Result<(), String> {
    const PX: u32 = 1024;
    let rgba = rgba(Frame::Square, PX).ok_or("couldn't draw the icon")?;
    // No alpha channel: iOS wants app icons opaque.
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::new();
    image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut out), &rgb, PX, PX, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    write_file(&set.join("icon-1024.png"), &out)?;
    write_file(
        &set.join("Contents.json"),
        br#"{
  "images" : [
    { "filename" : "icon-1024.png", "idiom" : "universal", "platform" : "ios", "size" : "1024x1024" }
  ],
  "info" : { "author" : "better-solitaire", "version" : 1 }
}
"#,
    )
}

/// The Linux icon name (also the desktop file's and the app id).
pub const LINUX_NAME: &str = "better-solitaire";

/// Writes `<dir>/hicolor/<n>x<n>/apps/better-solitaire.png` for each size,
/// the layout of `~/.local/share/icons` and `/usr/share/icons`.
pub fn write_hicolor(dir: &Path) -> Result<(), String> {
    for px in [16u32, 24, 32, 48, 64, 128, 256, 512] {
        write_file(&dir.join(format!("hicolor/{px}x{px}/apps/{LINUX_NAME}.png")), &png(Frame::Tight, px)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_draws_and_its_corners_are_clear() {
        let px = 256;
        let pixels = rgba(Frame::Apple, px).expect("the icon SVG should parse and draw");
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

    #[test]
    fn the_tight_icon_fills_its_canvas() {
        let px = 256;
        let pixels = rgba(Frame::Tight, px).expect("draws");
        let at = |x: u32, y: u32| pixels[((y * px + x) * 4 + 3) as usize];
        assert_eq!(at(0, 0), 0, "the rounded corner stays clear");
        assert_eq!(at(px / 2, 12), 255, "the tile reaches near the top");
        assert_eq!(at(12, px / 2), 255, "and near the side");
    }

    #[test]
    fn the_ico_is_well_formed() {
        let ico = ico().expect("builds");
        assert_eq!(&ico[..4], &[0, 0, 1, 0]);
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        assert_eq!(count, ICO_SIZES.len());
        let mut end = 6 + 16 * count;
        for (i, &px) in ICO_SIZES.iter().enumerate() {
            let e = &ico[6 + 16 * i..6 + 16 * (i + 1)];
            let side = if px >= 256 { 0 } else { px as u8 };
            assert_eq!((e[0], e[1]), (side, side), "entry {i} size");
            let size = u32::from_le_bytes(e[8..12].try_into().unwrap()) as usize;
            let offset = u32::from_le_bytes(e[12..16].try_into().unwrap()) as usize;
            assert_eq!(offset, end, "entry {i} follows the one before");
            let image = image::load_from_memory(&ico[offset..offset + size]).expect("each entry is a PNG");
            assert_eq!((image.width(), image.height()), (px, px), "entry {i} pixels");
            end = offset + size;
        }
        assert_eq!(end, ico.len(), "nothing after the last image");
    }

    #[test]
    fn the_ios_icon_is_square_to_the_corners() {
        let px = 128;
        let pixels = rgba(Frame::Square, px).expect("draws");
        for (x, y) in [(0, 0), (px - 1, 0), (0, px - 1), (px - 1, px - 1)] {
            assert_eq!(pixels[((y * px + x) * 4 + 3) as usize], 255, "corner {x},{y} should be opaque");
        }
    }
}
