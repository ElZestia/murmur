//! Main window backdrop: the cover blurred, then darkened just enough that the text on it reads.

use image::{imageops::FilterType, RgbaImage};

/// Background when there is no cover, and the colour the window fades from.
pub const PLUM: [u8; 3] = [0x1A, 0x12, 0x14];
/// Secondary text (artist, times, detail); the scrim is sized so this reads at 4.5:1.
pub const SOFT: [u8; 3] = [0xD2, 0xCD, 0xC3];
/// Quiet text off the backdrop (Settings labels and notes).
pub const OFF: [u8; 3] = [0xA3, 0x9D, 0x94];

const SAMPLE: u32 = 96; // blur a small copy: cheap, and a soft blur still looks smooth when scaled up
const BLUR: f32 = 14.0; // a strong blur: the cover becomes soft colour and light, not a hard picture
const OUT: u32 = 480; // the window is at most 360 wide, so this covers it with room to crop
const SCRIM_MIN_PCT: u32 = 30; // even dark covers get some darkening, like the Apple Music look
const SCRIM_MAX_PCT: u32 = 80;

/// The blurred backdrop for a cover, and the black scrim (0 to 0.8) to lay over it.
pub fn backdrop(cover: &RgbaImage) -> (RgbaImage, f32) {
    let small = image::imageops::thumbnail(cover, SAMPLE, SAMPLE);
    let blurred = image::imageops::fast_blur(&small, BLUR);
    let scrim = scrim(&blurred);
    (image::imageops::resize(&blurred, OUT, OUT, FilterType::Triangle), scrim)
}

/// The smallest scrim, at least 30%, that puts the secondary text (SOFT) at 4.5:1 on the brightest 5% of the backdrop.
/// shortcut: darkens sRGB values, which darkens more than a true linear layer, so the check errs on the dark side.
pub fn scrim(blurred: &RgbaImage) -> f32 {
    let mut px: Vec<[u8; 3]> = blurred.pixels().map(|p| [p[0], p[1], p[2]]).collect();
    px.sort_by(|a, b| luminance(*a).total_cmp(&luminance(*b)));
    let bright = px[px.len() * 95 / 100];
    for pct in SCRIM_MIN_PCT..=SCRIM_MAX_PCT {
        let k = 1.0 - pct as f32 / 100.0;
        let dark = bright.map(|v| (v as f32 * k).round() as u8);
        if contrast(SOFT, dark) >= 4.5 {
            return pct as f32 / 100.0;
        }
    }
    SCRIM_MAX_PCT as f32 / 100.0
}

/// WCAG contrast ratio between two colors.
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn luminance(c: [u8; 3]) -> f64 {
    let f = |v: u8| {
        let c = v as f64 / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const WHITE: [u8; 3] = [255, 255, 255];

    fn solid(c: [u8; 3]) -> RgbaImage {
        RgbaImage::from_pixel(128, 128, Rgba([c[0], c[1], c[2], 255]))
    }

    fn darkened(c: [u8; 3], scrim: f32) -> [u8; 3] {
        c.map(|v| (v as f32 * (1.0 - scrim)).round() as u8)
    }

    #[test]
    fn backdrop_is_window_sized_and_a_hard_edge_becomes_soft() {
        // left half black, right half white: the edge should spread out into grey
        let split = RgbaImage::from_fn(128, 128, |x, _| if x < 64 { Rgba([0, 0, 0, 255]) } else { Rgba([255, 255, 255, 255]) });
        let (img, _) = backdrop(&split);
        assert_eq!(img.dimensions(), (OUT, OUT));
        let mid = img.get_pixel(OUT / 2, OUT / 2)[0];
        assert!((100..=155).contains(&mid), "edge should blur to grey, got {mid}");
        assert!(img.get_pixel(0, 0)[0] < 40 && img.get_pixel(OUT - 1, 0)[0] > 215);
    }

    #[test]
    fn white_cover_gets_a_strong_scrim_that_passes() {
        let (_, scrim) = backdrop(&solid(WHITE));
        assert!(scrim >= 0.6, "got {scrim}");
        assert!(contrast(SOFT, darkened(WHITE, scrim)) >= 4.5);
    }

    #[test]
    fn pale_cover_meets_secondary_text_contrast() {
        let pale = [0xE8, 0xC8, 0x90];
        let (_, scrim) = backdrop(&solid(pale));
        assert!(contrast(SOFT, darkened(pale, scrim)) >= 4.5, "scrim {scrim}");
    }

    #[test]
    fn dark_cover_keeps_the_minimum_scrim() {
        let (_, scrim) = backdrop(&solid([20, 18, 30]));
        assert!((scrim - 0.30).abs() < 1e-6, "got {scrim}");
    }

    /// Writes the blurred backdrop with its scrim to the scratch folder, so the result can be looked at.
    /// Needs a cover downloaded to ~/.hermes/cache/scratch/cover-test.jpg first.
    #[test]
    #[ignore = "reads a downloaded cover from the scratch folder and writes a preview PNG"]
    fn write_backdrop_preview() {
        let dir = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".hermes/cache/scratch");
        let cover = image::open(dir.join("cover-test.jpg")).unwrap().to_rgba8();
        let (blurred, scrim) = backdrop(&cover);
        let k = 1.0 - scrim;
        let out = RgbaImage::from_fn(blurred.width(), blurred.height(), |x, y| {
            let p = blurred.get_pixel(x, y);
            Rgba([(p[0] as f32 * k) as u8, (p[1] as f32 * k) as u8, (p[2] as f32 * k) as u8, 255])
        });
        out.save(dir.join("backdrop-preview.png")).unwrap();
        println!("scrim {scrim}");
    }
}
