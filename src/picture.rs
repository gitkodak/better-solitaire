//! The player's own picture as the table.

use std::path::{Path, PathBuf};

use eframe::egui::{Rect, Vec2, pos2, vec2};

use crate::settings::PictureMode;

/// Larger pictures are scaled down to this on their longest side, which
/// keeps them within what any graphics card accepts as one texture.
pub const MAX_SIDE: u32 = 4096;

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

pub fn load(path: &Path) -> Result<Picture, String> {
    let img = image::ImageReader::open(path)
        .map_err(|e| format!("Couldn't open {}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?
        .decode()
        .map_err(|e| format!("{} isn't a picture this game can show ({e})", path.display()))?;
    let img = if img.width().max(img.height()) > MAX_SIDE {
        img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok(Picture { size: [rgba.width() as usize, rgba.height() as usize], rgba: rgba.into_raw() })
}

/// Copies the picture into the settings folder as `table-picture.<ext>`, so
/// moving or deleting the original does not lose the table. Older copies are
/// removed.
pub fn import(src: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
    let dest = dir.join(format!("table-picture.{ext}"));
    if src != dest {
        let tmp = dir.join(format!("table-picture.tmp.{ext}"));
        std::fs::copy(src, &tmp)?;
        for old in EXTENSIONS {
            let _ = std::fs::remove_file(dir.join(format!("table-picture.{old}")));
        }
        std::fs::rename(tmp, &dest)?;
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
        let copy = import(&src, &settings).unwrap();
        assert_eq!(copy, settings.join("table-picture.png"));
        std::fs::remove_file(&src).unwrap();
        let pic = load(&copy).expect("the copy outlives the original");
        assert_eq!(pic.size, [5, 3]);
        assert_eq!(&pic.rgba[..4], &[10, 200, 30, 255]);

        assert!(load(&dir.join("missing.png")).is_err());
        std::fs::write(dir.join("fake.png"), b"not a picture").unwrap();
        assert!(load(&dir.join("fake.png")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
