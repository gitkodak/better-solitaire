//! The player's own picture as the table.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use eframe::egui::{Rect, Vec2, pos2, vec2};

use crate::settings::PictureMode;
use crate::store;

/// Larger pictures are scaled down to this on their longest side, which
/// keeps them within what any graphics card accepts as one texture.
pub const MAX_SIDE: u32 = 4096;

/// Pictures bigger than this, as a file or once decoded, are turned away
/// rather than risk running out of memory (no photo comes close).
const MAX_FILE_BYTES: u64 = 256 << 20;
const MAX_DECODED_SIDE: u32 = 16_384;
const MAX_DECODE_ALLOC: u64 = 512 << 20;

pub const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Decoded RGBA pixels.
pub struct Picture {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

/// Reads and decodes a picture. Slow for big photos: call it off the UI
/// thread. Returns the file's bytes too, so the copy kept in the settings
/// folder is exactly what was checked.
pub fn load(path: &Path) -> Result<(Picture, Vec<u8>), String> {
    let size = std::fs::metadata(path).map_err(|e| format!("Couldn't open {}: {e}", path.display()))?.len();
    if size > MAX_FILE_BYTES {
        return Err(format!("{} is too big a file for the table (over {} MB).", path.display(), MAX_FILE_BYTES >> 20));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("Couldn't open {}: {e}", path.display()))?;
    let picture = decode(&bytes).map_err(|e| format!("{} isn't a picture this game can show ({e})", path.display()))?;
    Ok((picture, bytes))
}

fn decode(bytes: &[u8]) -> Result<Picture, String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DECODED_SIDE);
    limits.max_image_height = Some(MAX_DECODED_SIDE);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?;
    let img = if img.width().max(img.height()) > MAX_SIDE {
        img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok(Picture { size: [rgba.width() as usize, rgba.height() as usize], rgba: rgba.into_raw() })
}

/// File names (before the extension) for the pictures kept in the settings
/// folder.
pub const TABLE: &str = "table-picture";
pub const BACK: &str = "back-picture";

/// Card back pictures are shrunk to this on their longest side once
/// loaded: plenty for the biggest card on a high-resolution screen, and
/// quick to resize whenever the card size changes.
pub const BACK_SIDE: u32 = 1600;

impl Picture {
    /// The same picture no bigger than `max` on its longest side.
    pub fn shrunk(self, max: u32) -> Picture {
        let [w, h] = self.size.map(|v| v as u32);
        if w.max(h) <= max {
            return self;
        }
        let img = image::RgbaImage::from_raw(w, h, self.rgba).expect("size matches the pixels");
        let small = image::DynamicImage::ImageRgba8(img).resize(max, max, image::imageops::FilterType::Triangle).to_rgba8();
        Picture { size: [small.width() as usize, small.height() as usize], rgba: small.into_raw() }
    }

    pub fn into_image(self) -> image::RgbaImage {
        let [w, h] = self.size.map(|v| v as u32);
        image::RgbaImage::from_raw(w, h, self.rgba).expect("size matches the pixels")
    }
}

/// Keeps the picture (`bytes`, read from `src`) in the settings folder as
/// `<stem>.<ext>` (stem `TABLE` or `BACK`), so moving or deleting the
/// original does not lose it. Older copies under that stem are removed.
pub fn import(src: &Path, bytes: &[u8], dir: &Path, stem: &str) -> std::io::Result<PathBuf> {
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| EXTENSIONS.contains(&e.as_str()))
        .unwrap_or_else(|| "png".into());
    let name = format!("{stem}.{ext}");
    let dest = dir.join(&name);
    if src != dest {
        store::write_atomic(dir, &name, bytes)?;
        for old in EXTENSIONS.iter().filter(|&&old| old != ext) {
            let _ = std::fs::remove_file(dir.join(format!("{stem}.{old}")));
        }
    }
    Ok(dest)
}

/// The part of the picture (in texture coordinates, which repeat past 1 for
/// tiling) to show across a table of `area` points, for a picture whose
/// natural size is `pic` points.
pub fn uv_for(mode: PictureMode, area: Vec2, pic: Vec2) -> Rect {
    match mode {
        PictureMode::Stretch => Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        PictureMode::Fill => {
            let scale = (area.x / pic.x).max(area.y / pic.y);
            let shown = vec2(area.x / (pic.x * scale), area.y / (pic.y * scale));
            let min = pos2((1.0 - shown.x) / 2.0, (1.0 - shown.y) / 2.0);
            Rect::from_min_size(min, shown)
        }
        PictureMode::Tile => Rect::from_min_size(pos2(0.0, 0.0), vec2(area.x / pic.x, area.y / pic.y)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_keeps_the_pictures_shape_and_centres_the_crop() {
        // A wide picture on a tall table: crop the sides.
        let uv = uv_for(PictureMode::Fill, vec2(600.0, 900.0), vec2(2000.0, 1000.0));
        assert!((uv.height() - 1.0).abs() < 1e-5);
        let shown = vec2(uv.width() * 2000.0, uv.height() * 1000.0);
        assert!((shown.x / shown.y - 600.0 / 900.0).abs() < 1e-4, "aspect changed");
        assert!((uv.center().x - 0.5).abs() < 1e-5 && (uv.center().y - 0.5).abs() < 1e-5);
        // A tall picture on a wide table: crop top and bottom.
        let uv = uv_for(PictureMode::Fill, vec2(1200.0, 600.0), vec2(500.0, 1000.0));
        assert!((uv.width() - 1.0).abs() < 1e-5 && uv.height() < 1.0);
    }

    #[test]
    fn stretch_shows_everything_and_tile_repeats() {
        let uv = uv_for(PictureMode::Stretch, vec2(800.0, 600.0), vec2(100.0, 100.0));
        assert_eq!(uv, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
        let uv = uv_for(PictureMode::Tile, vec2(800.0, 600.0), vec2(100.0, 200.0));
        assert_eq!((uv.width(), uv.height()), (8.0, 3.0));
    }

    #[test]
    fn imports_a_copy_and_loads_it() {
        let dir = std::env::temp_dir().join(format!("bs-picture-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("holiday.PNG");
        image::RgbaImage::from_pixel(5, 3, image::Rgba([10, 200, 30, 255])).save_with_format(&src, image::ImageFormat::Png).unwrap();
        assert!(is_supported(&src));
        assert!(!is_supported(Path::new("notes.txt")));

        let settings = dir.join("settings");
        let (_, bytes) = load(&src).unwrap();
        std::fs::create_dir_all(&settings).unwrap();
        std::fs::write(settings.join("table-picture.jpg"), b"an older picture").unwrap();
        std::fs::write(settings.join("back-picture.png"), b"the card back").unwrap();
        let copy = import(&src, &bytes, &settings, TABLE).unwrap();
        assert_eq!(copy, settings.join("table-picture.png"));
        assert!(!settings.join("table-picture.jpg").exists(), "older copy kept");
        assert!(settings.join("back-picture.png").exists(), "the card back picture went too");
        // A card back picture is kept under its own name, beside the table's.
        let back = import(&src, &bytes, &settings, BACK).unwrap();
        assert_eq!(back, settings.join("back-picture.png"));
        assert!(copy.exists(), "importing the back removed the table picture");
        std::fs::remove_file(&src).unwrap();
        let (pic, _) = load(&copy).expect("the copy outlives the original");
        assert_eq!(pic.size, [5, 3]);
        assert_eq!(&pic.rgba[..4], &[10, 200, 30, 255]);

        assert!(load(&dir.join("missing.png")).is_err());
        std::fs::write(dir.join("fake.png"), b"not a picture").unwrap();
        assert!(load(&dir.join("fake.png")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn shrinking_keeps_the_shape() {
        let pic = Picture { size: [4000, 1000], rgba: vec![7; 4000 * 1000 * 4] };
        let small = pic.shrunk(BACK_SIDE);
        assert_eq!(small.size, [1600, 400]);
        assert_eq!(small.rgba.len(), 1600 * 400 * 4);
        let tiny = Picture { size: [10, 20], rgba: vec![1; 800] }.shrunk(BACK_SIDE);
        assert_eq!(tiny.size, [10, 20], "small pictures are left alone");
        assert_eq!(tiny.into_image().dimensions(), (10, 20));
    }

    #[test]
    fn turns_away_pictures_too_big_to_decode() {
        // A tiny file claiming to be enormous: a PNG header for 100000 x 100000.
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255]))
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        // IHDR width and height sit at bytes 16..24.
        png[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        png[20..24].copy_from_slice(&100_000u32.to_be_bytes());
        // Fix the chunk's checksum (over type and data, bytes 12..29) so it
        // is the size, not the checksum, that is turned away.
        let crc = png[12..29].iter().fold(!0u32, |mut c, &b| {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
            c
        });
        png[29..33].copy_from_slice(&(!crc).to_be_bytes());
        let err = decode(&png).err().expect("decoded a 100000-pixel-wide picture");
        assert!(err.to_lowercase().contains("limit"), "{err}");
        // An ordinary picture still decodes.
        let mut ok = Vec::new();
        image::RgbaImage::from_pixel(64, 48, image::Rgba([1, 2, 3, 255])).write_to(&mut Cursor::new(&mut ok), image::ImageFormat::Png).unwrap();
        assert_eq!(decode(&ok).unwrap().size, [64, 48]);
    }
}
