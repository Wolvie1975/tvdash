//! Pre-blurred backdrop helper for Float frosted surfaces (§1.5).

use image::imageops;
use tvdash_core::models::RgbaImage;

pub const FROST_W: u32 = 240;
pub const FROST_H: u32 = 135;

/// Downscale to 1/8 (240x135), Gaussian blur (sigma 6), and darken by 10%.
pub fn blur_backdrop(src: &RgbaImage) -> RgbaImage {
    let Some(img) = image::RgbaImage::from_raw(src.width, src.height, src.pixels.clone()) else {
        return RgbaImage {
            width: FROST_W,
            height: FROST_H,
            pixels: vec![0; (FROST_W * FROST_H * 4) as usize],
        };
    };
    let small = imageops::resize(&img, FROST_W, FROST_H, imageops::FilterType::Triangle);
    let mut blurred = imageops::blur(&small, 6.0);
    for px in blurred.pixels_mut() {
        px.0[0] = ((px.0[0] as u16 * 9) / 10) as u8;
        px.0[1] = ((px.0[1] as u16 * 9) / 10) as u8;
        px.0[2] = ((px.0[2] as u16 * 9) / 10) as u8;
    }
    RgbaImage {
        width: blurred.width(),
        height: blurred.height(),
        pixels: blurred.into_raw(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downscales_1080p_to_240x135_and_darkens() {
        let mut pixels = Vec::with_capacity(1920 * 1080 * 4);
        for _ in 0..(1920 * 1080) {
            pixels.extend_from_slice(&[200, 100, 50, 255]);
        }
        let src = RgbaImage { width: 1920, height: 1080, pixels };
        let out = blur_backdrop(&src);
        assert_eq!((out.width, out.height), (FROST_W, FROST_H));
        let idx = ((67 * FROST_W + 120) * 4) as usize;
        let r = out.pixels[idx];
        assert!(r < 200 && r >= 170, "expected ~180, got {r}");
        assert_eq!(out.pixels[idx + 3], 255);
    }
}
