//! SVG -> pixels, at any requested width.

use eframe::egui;
use resvg::{tiny_skia, usvg};

pub struct Rasterizer {
    options: usvg::Options,
    /// System fonts, loaded lazily the first time a card needs text.
    fonts: usvg::FontdbResolver,
}

impl Rasterizer {
    pub fn new() -> Self {
        Rasterizer { options: usvg::Options::default(), fonts: usvg::FontdbResolver::system() }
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

    pub fn rasterize(&self, svg: &str, width_px: u32) -> egui::ColorImage {
        match self.render_rgba(svg, width_px) {
            Some((w, h, data)) => {
                egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &data)
            }
            // Magenta makes a broken SVG obvious instead of invisible.
            None => egui::ColorImage::from_rgba_premultiplied([1, 1], &[255, 0, 255, 255]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art;
    use crate::cards::Suit;

    #[test]
    fn every_card_renders() {
        let r = Rasterizer::new();
        for s in Suit::ALL {
            for rank in 1..=13 {
                let (w, h, _) = r
                    .render_rgba(&art::card_svg(rank, s), 100)
                    .unwrap_or_else(|| panic!("card {rank} {s:?} failed to render"));
                assert_eq!((w, h), (100, 140));
            }
        }
        assert!(r.render_rgba(&art::back_svg(), 100).is_some());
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

/// Writes every card to one PNG for eyeballing the art:
/// `SHEET=/path/out.png cargo test contact_sheet -- --ignored`
#[cfg(test)]
#[test]
#[ignore]
fn contact_sheet() {
    use crate::{art, cards::Suit};
    let out = std::env::var("SHEET").expect("set SHEET to an output path");
    let r = Rasterizer::new();
    let (cw, ch, pad) = (125u32, 175u32, 8u32);
    let mut sheet = tiny_skia::Pixmap::new(14 * (cw + pad) + pad, 4 * (ch + pad) + pad).unwrap();
    sheet.fill(tiny_skia::Color::from_rgba8(24, 92, 58, 255));
    for (row, s) in Suit::ALL.iter().enumerate() {
        for col in 0..14u32 {
            let svg = if col == 13 { art::back_svg() } else { art::card_svg(col as u8 + 1, *s) };
            let (w, h, data) = r.render_rgba(&svg, cw).unwrap();
            let card = tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            let (x, y) = (pad + col * (cw + pad), pad + row as u32 * (ch + pad));
            sheet.draw_pixmap(x as i32, y as i32, card.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
    }
    sheet.save_png(out).unwrap();
}
