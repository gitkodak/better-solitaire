//! SVG -> pixels, at any requested width.

use eframe::egui;
use resvg::{tiny_skia, usvg};

use crate::art;
use crate::settings::BackFit;

pub struct Rasterizer {
    options: usvg::Options,
    /// Fonts, loaded lazily the first time a card needs text.
    fonts: usvg::FontdbResolver,
}

/// The system's fonts, plus egui's own (always there) as the last resort
/// for the generic families the card art falls back on: Android has no
/// fonts fontdb finds by itself, and a phone may have none of the named
/// ones. Without any, the ranks and letters would simply be missing.
fn font_database(system: bool) -> usvg::fontdb::Database {
    let mut db = usvg::fontdb::Database::new();
    if system {
        db.load_system_fonts();
        #[cfg(target_os = "android")]
        db.load_fonts_dir("/system/fonts");
    }
    db.load_font_data(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
    let has = |db: &usvg::fontdb::Database, family: &str| db.faces().any(|f| f.families.iter().any(|(name, _)| name == family));
    let first = |db: &usvg::fontdb::Database, families: &[&str]| families.iter().find(|f| has(db, f)).map(|f| f.to_string());
    if let Some(serif) = first(&db, &["Times New Roman", "DejaVu Serif", "Liberation Serif", "Noto Serif", "Ubuntu"]) {
        db.set_serif_family(serif);
    }
    if let Some(sans) = first(&db, &["Arial", "Helvetica", "DejaVu Sans", "Liberation Sans", "Roboto", "Ubuntu"]) {
        db.set_sans_serif_family(sans);
    }
    db
}

impl Rasterizer {
    pub fn new() -> Self {
        Self::with_fonts(true)
    }

    /// `system: false` leaves out the system's fonts (for testing the
    /// fallback).
    fn with_fonts(system: bool) -> Self {
        Rasterizer { options: usvg::Options::default(), fonts: usvg::FontdbResolver::new(move || font_database(system)) }
    }

    /// Premultiplied RGBA pixels, with height following the SVG's aspect ratio.
    pub fn render_rgba(&self, svg: &str, width_px: u32) -> Option<(u32, u32, Vec<u8>)> {
        let resolvers = usvg::Resolvers { font: &self.fonts, ..Default::default() };
        let tree = usvg::Tree::from_str(svg, &self.options, &resolvers).ok()?;
        let size = tree.size();
        let w = width_px.max(1);
        let h = ((w as f32) * size.height() / size.width()).round().max(1.0) as u32;
        let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
        let t = tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height());
        resvg::render(&tree, t, &mut pixmap.as_mut());
        Some((w, h, pixmap.take()))
    }

    /// Draws `svg` over what is already in `pixmap`, scaled to fill it.
    fn render_over(&self, svg: &str, pixmap: &mut tiny_skia::Pixmap) -> Option<()> {
        let resolvers = usvg::Resolvers { font: &self.fonts, ..Default::default() };
        let tree = usvg::Tree::from_str(svg, &self.options, &resolvers).ok()?;
        let size = tree.size();
        let t = tiny_skia::Transform::from_scale(
            pixmap.width() as f32 / size.width(),
            pixmap.height() as f32 / size.height(),
        );
        resvg::render(&tree, t, &mut pixmap.as_mut());
        Some(())
    }

    /// A card back with the player's picture in its frame, `width_px` wide
    /// (premultiplied RGBA). The picture is resized to the exact pixels it
    /// covers, so it is sharp at every card size.
    pub fn picture_back_rgba(&self, pic: &image::RgbaImage, fit: BackFit, width_px: u32) -> Option<(u32, u32, Vec<u8>)> {
        let w = width_px.max(1);
        let h = ((w as f32) * art::CARD_H / art::CARD_W).round().max(1.0) as u32;
        let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
        self.render_over(&art::picture_back_card_svg(), &mut pixmap)?;

        let s = w as f32 / art::CARD_W;
        let [fx, fy, fw, fh, fr] = art::PICTURE_FRAME.map(|v| v * s);
        let (pw, ph) = (pic.width().max(1) as f32, pic.height().max(1) as f32);
        // The picture's size on the card, and where its corner goes.
        let (tw, th) = match fit {
            BackFit::Stretch => (fw, fh),
            BackFit::Fill => {
                let k = (fw / pw).max(fh / ph);
                (pw * k, ph * k)
            }
        };
        let (tw_px, th_px) = (tw.round().max(1.0) as u32, th.round().max(1.0) as u32);
        let (ox, oy) = (fx + (fw - tw_px as f32) / 2.0, fy + (fh - th_px as f32) / 2.0);
        let sized = image::imageops::resize(pic, tw_px, th_px, image::imageops::FilterType::CatmullRom);
        let mut data = sized.into_raw();
        for px in data.chunks_exact_mut(4) {
            let a = u16::from(px[3]);
            for c in &mut px[..3] {
                *c = ((u16::from(*c) * a + 127) / 255) as u8;
            }
        }
        let picture = tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(tw_px, th_px)?)?;
        let paint = tiny_skia::Paint {
            anti_alias: true,
            shader: tiny_skia::Pattern::new(
                picture.as_ref(),
                tiny_skia::SpreadMode::Pad,
                tiny_skia::FilterQuality::Nearest,
                1.0,
                tiny_skia::Transform::from_translate(ox, oy),
            ),
            ..tiny_skia::Paint::default()
        };
        // The frame's rounded rectangle is the clip: the picture only
        // shows inside it.
        let frame = round_rect(fx, fy, fw, fh, fr)?;
        pixmap.fill_path(&frame, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
        self.render_over(&art::picture_back_frame_svg(), &mut pixmap)?;
        Some((w, h, pixmap.take()))
    }

    pub fn picture_back(&self, pic: &image::RgbaImage, fit: BackFit, width_px: u32) -> egui::ColorImage {
        to_color_image(self.picture_back_rgba(pic, fit, width_px))
    }

    pub fn rasterize(&self, svg: &str, width_px: u32) -> egui::ColorImage {
        to_color_image(self.render_rgba(svg, width_px))
    }
}

fn to_color_image(rendered: Option<(u32, u32, Vec<u8>)>) -> egui::ColorImage {
    match rendered {
        Some((w, h, data)) => egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &data),
        // Magenta makes a broken image obvious instead of invisible.
        None => egui::ColorImage::from_rgba_premultiplied([1, 1], &[255, 0, 255, 255]),
    }
}

/// A rectangle with rounded corners of radius `r`.
fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    // Control-point distance for a quarter circle drawn as a cubic.
    let k = r * 0.552_284_8;
    let (x1, y1) = (x + w, y + h);
    let mut p = tiny_skia::PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x1 - r, y);
    p.cubic_to(x1 - r + k, y, x1, y + r - k, x1, y + r);
    p.line_to(x1, y1 - r);
    p.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    p.line_to(x + r, y1);
    p.cubic_to(x + r - k, y1, x, y1 - r + k, x, y1 - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    p.close();
    p.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art;
    use crate::cards::Suit;

    /// With none of the card fonts on the system (as on Android), the
    /// ranks still draw, in egui's built-in font.
    #[test]
    fn card_text_draws_without_any_system_fonts() {
        let ink = |r: &Rasterizer| {
            // The corner of an Ace of Spades: its "A" and nothing else
            // dark sits in the top-left 50 x 62 of a 250 x 350 card.
            let (w, _, px) = r.render_rgba(&art::card_svg(1, Suit::Spades, art::Deck::Classic), 250).expect("draws");
            (0..62u32).flat_map(|y| (0..50u32).map(move |x| (x, y))).filter(|&(x, y)| px[((y * w + x) * 4) as usize] < 100).count()
        };
        let bare = ink(&Rasterizer::with_fonts(false));
        // Against no fonts at all (the pip and frame have some dark pixels
        // of their own in that corner): the letter adds plenty.
        let none = ink(&Rasterizer { options: usvg::Options::default(), fonts: usvg::FontdbResolver::default() });
        assert!(bare > none + 100, "the rank letter is missing without system fonts ({bare} dark pixels against {none} with no fonts at all)");
    }

    #[test]
    fn a_picture_back_is_the_picture_inside_the_card_frame() {
        // A wide picture: its left quarter green, the rest red.
        let pic = image::RgbaImage::from_fn(400, 100, |x, _| {
            if x < 100 { image::Rgba([0, 200, 0, 255]) } else { image::Rgba([220, 0, 0, 255]) }
        });
        let r = Rasterizer::new();
        let at = |data: &[u8], w: u32, x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            [data[i], data[i + 1], data[i + 2], data[i + 3]]
        };
        let (w, h, stretch) = r.picture_back_rgba(&pic, BackFit::Stretch, 250).unwrap();
        assert_eq!((w, h), (250, 350));
        assert_eq!(at(&stretch, w, 0, 0)[3], 0, "the card's rounded corner is see-through");
        assert!(at(&stretch, w, 7, 175)[..3].iter().all(|&c| c > 240), "white card border round the picture");
        // Stretched, the whole picture shows: green near the frame's left.
        let left = at(&stretch, w, 30, 175);
        assert!(left[1] > 150 && left[0] < 50, "stretched: expected green at the left, got {left:?}");
        let right = at(&stretch, w, 220, 175);
        assert!(right[0] > 150 && right[1] < 50, "stretched: expected red at the right, got {right:?}");
        // Filled, the picture keeps its shape: only its middle shows, so no
        // green anywhere in the frame.
        let (_, _, fill) = r.picture_back_rgba(&pic, BackFit::Fill, 250).unwrap();
        let left = at(&fill, w, 30, 175);
        assert!(left[0] > 150 && left[1] < 50, "filled: expected red at the left, got {left:?}");
        // Any card size works, tiny included.
        for px in [1, 17, 800] {
            let (w, h, _) = r.picture_back_rgba(&pic, BackFit::Fill, px).unwrap();
            assert_eq!(w, px);
            assert!(h >= 1);
        }
    }

    #[test]
    fn every_card_renders() {
        let r = Rasterizer::new();
        for deck in art::Deck::ALL {
            for s in Suit::ALL {
                for rank in 1..=13 {
                    let (w, h, _) = r
                        .render_rgba(&art::card_svg(rank, s, deck), 100)
                        .unwrap_or_else(|| panic!("{deck:?} card {rank} {s:?} failed to render"));
                    assert_eq!((w, h), (100, 140));
                }
            }
        }
        for back in art::Back::ALL {
            let (_, _, px) = r.render_rgba(&art::back_svg(back), 100).unwrap();
            // The pattern must actually fill the back, not leave it blank.
            let centre = (70 * 100 + 50) * 4;
            assert!(px[centre + 3] == 255 && px[centre..centre + 3].iter().any(|&c| c < 200), "{back:?} has no pattern");
        }
    }

    /// Text silently disappears if no listed font resolves, so check that
    /// the rank in the corner actually puts ink on the card.
    #[test]
    fn corner_rank_text_is_drawn() {
        let r = Rasterizer::new();
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 250 350" width="250" height="350"><text x="30" y="56" font-family="Georgia, 'Times New Roman', 'DejaVu Serif', 'Liberation Serif', serif" font-size="48" font-weight="bold" text-anchor="middle" fill="#000">K</text></svg>"##;
        let (_, _, px) = r.render_rgba(svg, 250).unwrap();
        let inked = px.chunks(4).filter(|p| p[3] > 128).count();
        assert!(inked > 100, "rank text rendered {inked} pixels; are fonts available?");
    }
}

/// Writes every card (both decks) and every back to one PNG for eyeballing:
/// `SHEET=/path/out.png cargo test contact_sheet -- --ignored`
#[cfg(test)]
#[test]
#[ignore]
fn contact_sheet() {
    use crate::{art, cards::Suit};
    let out = std::env::var("SHEET").expect("set SHEET to an output path");
    let r = Rasterizer::new();
    let (cw, ch, pad) = (125u32, 175u32, 8u32);
    let rows = 4 * art::Deck::ALL.len() as u32 + 1;
    let mut sheet = tiny_skia::Pixmap::new(13 * (cw + pad) + pad, rows * (ch + pad) + pad).unwrap();
    sheet.fill(tiny_skia::Color::from_rgba8(24, 92, 58, 255));
    let mut put = |svg: String, col: u32, row: u32| {
        let (w, h, data) = r.render_rgba(&svg, cw).unwrap();
        let card = tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
        let (x, y) = (pad + col * (cw + pad), pad + row * (ch + pad));
        sheet.draw_pixmap(x as i32, y as i32, card.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    };
    for (d, deck) in art::Deck::ALL.iter().enumerate() {
        for (row, s) in Suit::ALL.iter().enumerate() {
            for col in 0..13u32 {
                put(art::card_svg(col as u8 + 1, *s, *deck), col, d as u32 * 4 + row as u32);
            }
        }
    }
    for (i, back) in art::Back::ALL.iter().enumerate() {
        put(art::back_svg(*back), i as u32, rows - 1);
    }
    sheet.save_png(out).unwrap();
}
