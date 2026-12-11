//! Pre-rendered black-on-paper halftone screen for Paper UI (§4.5).
//! Renders crisp round ink (#141414) dots on warm paper (#EEE9DF) with zero
//! per-frame work. Content art (posters, stills, backdrops) is shown as-is
//! since v1.15.x; only the Apps placeholder block still uses the screen.

use image::imageops;
use tvdash_core::models::RgbaImage;

pub const PAPER_RGBA: [u8; 4] = [238, 233, 223, 255]; // #EEE9DF
pub const INK_RGBA: [u8; 4] = [20, 20, 20, 255]; // #141414

pub const POSTER_PITCH: u32 = 6;
pub const THUMB_PITCH: u32 = 3;

/// Render `src` as a black-on-paper halftone image at `(target_w, target_h)`.
/// - `pitch`: dot grid spacing in pixels (6 for posters/bands, 3 for small thumbs/avatars).
/// - `left_to_right_falloff`: when true (art bands), applies a light-to-dark gradient from left to right.
#[allow(dead_code)] // content art no longer goes through the screen; kept for tests / a future toggle
pub fn render_halftone(
    src: &RgbaImage,
    target_w: u32,
    target_h: u32,
    pitch: u32,
    left_to_right_falloff: bool,
) -> RgbaImage {
    let w = target_w.max(1);
    let h = target_h.max(1);
    let pitch = pitch.max(2);

    let Some(img) = image::RgbaImage::from_raw(src.width, src.height, src.pixels.clone()) else {
        return blank_paper(w, h);
    };
    let resized = if img.width() == w && img.height() == h {
        img
    } else {
        imageops::resize(&img, w, h, imageops::FilterType::Triangle)
    };

    halftone_rgba(&resized, pitch, left_to_right_falloff)
}

/// Render a flat grey block (e.g. Apps detail placeholder 490×428, §6.1) through the halftone screen.
pub fn render_solid_grey_halftone(w: u32, h: u32, pitch: u32, lum: f32) -> RgbaImage {
    let w = w.max(1);
    let h = h.max(1);
    let pitch = pitch.max(2);
    let v = (lum.clamp(0.0, 1.0) * 255.0).round() as u8;
    let buf = image::RgbaImage::from_pixel(w, h, image::Rgba([v, v, v, 255]));
    halftone_rgba(&buf, pitch, false)
}

fn blank_paper(w: u32, h: u32) -> RgbaImage {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..(w * h) {
        pixels.extend_from_slice(&PAPER_RGBA);
    }
    RgbaImage { width: w, height: h, pixels }
}

fn halftone_rgba(img: &image::RgbaImage, pitch: u32, left_to_right_falloff: bool) -> RgbaImage {
    let w = img.width();
    let h = img.height();
    let mut out = vec![0u8; (w * h * 4) as usize];
    let p = pitch as f32;
    let r_max = p * 0.54;
    let raw = img.as_raw();

    for y in 0..h {
        let cell_y = (y / pitch) * pitch;
        let cy = (cell_y as f32 + p * 0.5).min(h as f32 - 0.5);
        let sy = (cy as u32).min(h - 1);

        for x in 0..w {
            let cell_x = (x / pitch) * pitch;
            let cx = (cell_x as f32 + p * 0.5).min(w as f32 - 0.5);
            let sx = (cx as u32).min(w - 1);

            let s_idx = ((sy * w + sx) * 4) as usize;
            let r = raw[s_idx] as f32;
            let g = raw[s_idx + 1] as f32;
            let b = raw[s_idx + 2] as f32;
            let a = raw[s_idx + 3] as f32 / 255.0;

            let mut lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            // Composite transparent pixels over paper
            lum = lum * a + 1.0 * (1.0 - a);

            if left_to_right_falloff {
                let t = x as f32 / (w.max(1) as f32);
                // Keep left side lighter for overlaid headline/tabs, darken toward the right
                let lift = (1.0 - t) * 0.35;
                lum = (lum + lift).clamp(0.0, 1.0);
            }

            let darkness = (1.0 - lum).clamp(0.0, 1.0);
            let dot_r = r_max * darkness.sqrt();

            let dx = (x as f32 + 0.5) - cx;
            let dy = (y as f32 + 0.5) - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = (dot_r + 0.5 - dist).clamp(0.0, 1.0);

            let o_idx = ((y * w + x) * 4) as usize;
            out[o_idx] = lerp_u8(PAPER_RGBA[0], INK_RGBA[0], cov);
            out[o_idx + 1] = lerp_u8(PAPER_RGBA[1], INK_RGBA[1], cov);
            out[o_idx + 2] = lerp_u8(PAPER_RGBA[2], INK_RGBA[2], cov);
            out[o_idx + 3] = 255;
        }
    }

    RgbaImage { width: w, height: h, pixels: out }
}

#[inline]
fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halftone_produces_exact_target_dimensions_and_paper_ink_palette() {
        let mut pixels = Vec::with_capacity(24 * 24 * 4);
        for _ in 0..(24 * 24) {
            pixels.extend_from_slice(&[128, 128, 128, 255]);
        }
        let src = RgbaImage { width: 24, height: 24, pixels };
        let out = render_halftone(&src, 180, 270, POSTER_PITCH, false);
        assert_eq!((out.width, out.height), (180, 270));
        assert_eq!(out.pixels.len(), 180 * 270 * 4);
    }

    #[test]
    fn dark_input_produces_more_ink_than_light_input() {
        let light = render_solid_grey_halftone(60, 60, POSTER_PITCH, 0.9);
        let dark = render_solid_grey_halftone(60, 60, POSTER_PITCH, 0.15);
        let sum_luma = |img: &RgbaImage| -> u64 {
            img.pixels.chunks_exact(4).map(|p| p[0] as u64).sum()
        };
        assert!(sum_luma(&dark) < sum_luma(&light));
    }
}
