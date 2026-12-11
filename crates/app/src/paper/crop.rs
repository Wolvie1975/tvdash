//! Content-aware crop for Paper's wide art slots (v1.15.1).
//!
//! Paper's art slots are far wider than a 16:9 backdrop (the Home hero is ~3.5:1, the
//! Movie / Show band ~5:1), so a centred `image-fit: cover` crop throws away the top of
//! the picture, which is where faces usually are. Instead we pick the crop window here:
//! the source is shrunk to a small analysis map, each pixel gets a "detail" score (edges,
//! a nudge for skin tones, a lean towards the upper part of the frame), and we keep the
//! window that holds the most detail where it will actually be seen. For the bands the
//! headline patch covers the lower left, so detail there counts for little and the crop
//! may zoom in a little to move the subject to the right.
//!
//! The crop is cut from the full-resolution source (no resampling); Slint scales it.

use image::imageops;
use tvdash_core::models::RgbaImage;

/// Which Paper slot the art is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Home "now showing" still (1104 × 317 at 1080p). Nothing covers it.
    Hero,
    /// Movie / Show art band (content width ~1696 × 332). Headline patch covers lower left.
    Band,
}

impl Slot {
    /// Width / height of the slot at the 1080p reference layout.
    fn aspect(self) -> f32 {
        match self {
            Slot::Hero => 1104.0 / 317.0,
            Slot::Band => 1696.0 / 332.0,
        }
    }

    /// Window scales to try (1.0 = largest window of the slot's aspect that fits).
    fn scales(self) -> &'static [f32] {
        match self {
            Slot::Hero => &[1.0],
            Slot::Band => &[1.0, 0.85, 0.72],
        }
    }

    /// Part of the slot (normalised x0, y0, x1, y1) that an overlay hides.
    fn hidden(self) -> Option<(f32, f32, f32, f32)> {
        match self {
            Slot::Hero => None,
            // Headline patch: bottom-left, ~2/3 of the height, up to ~55 % of the width.
            Slot::Band => Some((0.0, 0.33, 0.55, 1.0)),
        }
    }
}

/// How much detail under an overlay still counts.
const HIDDEN_WEIGHT: f64 = 0.2;
/// Zoomed-in windows must win by this much (they upscale and lose context).
const ZOOM_PENALTY: f64 = 0.12;
/// Analysis map width in pixels.
const MAP_W: u32 = 192;

/// Crop `src` for `slot`: same pixels, cut to the slot's aspect around its detail.
pub fn smart_crop(src: &RgbaImage, slot: Slot) -> RgbaImage {
    let (sw, sh) = (src.width, src.height);
    if sw < 4 || sh < 4 || src.pixels.len() != (sw * sh * 4) as usize {
        return src.clone();
    }
    let (x, y, w, h) = crop_rect(src, slot);
    if (x, y, w, h) == (0, 0, sw, sh) {
        return src.clone();
    }
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for row in y..y + h {
        let start = ((row * sw + x) * 4) as usize;
        pixels.extend_from_slice(&src.pixels[start..start + (w * 4) as usize]);
    }
    RgbaImage { width: w, height: h, pixels }
}

/// The crop window (x, y, w, h) in source pixels.
fn crop_rect(src: &RgbaImage, slot: Slot) -> (u32, u32, u32, u32) {
    let (sw, sh) = (src.width, src.height);
    let aspect = slot.aspect();

    // Largest window of the slot's aspect inside the source.
    let (full_w, full_h) = if sw as f32 / sh as f32 > aspect {
        ((sh as f32 * aspect).round() as u32, sh)
    } else {
        (sw, (sw as f32 / aspect).round() as u32)
    };
    let full_w = full_w.clamp(1, sw);
    let full_h = full_h.clamp(1, sh);

    let Some(img) = image::RgbaImage::from_raw(sw, sh, src.pixels.clone()) else {
        return centred(sw, sh, full_w, full_h);
    };
    let mw = MAP_W.min(sw);
    let mh = ((sh as f32 * mw as f32 / sw as f32).round() as u32).max(2);
    let small = imageops::thumbnail(&img, mw, mh);
    let sat = Sat::new(&energy_map(&small), mw as usize, mh as usize);
    if sat.total() <= f64::EPSILON {
        return centred(sw, sh, full_w, full_h);
    }

    let sx = mw as f32 / sw as f32;
    let sy = mh as f32 / sh as f32;
    let mut best: Option<(f64, u32, u32, u32, u32)> = None;
    for &scale in slot.scales() {
        let cw = ((full_w as f32 * scale).round() as u32).clamp(1, sw);
        let ch = ((full_h as f32 * scale).round() as u32).clamp(1, sh);
        // Window in map coordinates.
        let ww = ((cw as f32 * sx).round() as usize).clamp(1, mw as usize);
        let wh = ((ch as f32 * sy).round() as usize).clamp(1, mh as usize);
        let penalty = 1.0 - ZOOM_PENALTY * f64::from((1.0 - scale) / 0.28).min(1.0);
        for my in 0..=(mh as usize - wh) {
            for mx in 0..=(mw as usize - ww) {
                let mut score = sat.sum(mx, my, ww, wh);
                if let Some((hx0, hy0, hx1, hy1)) = slot.hidden() {
                    let x0 = mx + (hx0 * ww as f32) as usize;
                    let y0 = my + (hy0 * wh as f32) as usize;
                    let x1 = mx + (hx1 * ww as f32) as usize;
                    let y1 = my + (hy1 * wh as f32) as usize;
                    score -= (1.0 - HIDDEN_WEIGHT) * sat.sum(x0, y0, x1 - x0, y1 - y0);
                }
                score *= penalty;
                if best.is_none_or(|b| score > b.0) {
                    let x = ((mx as f32 / sx).round() as u32).min(sw - cw);
                    let y = ((my as f32 / sy).round() as u32).min(sh - ch);
                    best = Some((score, x, y, cw, ch));
                }
            }
        }
    }
    best.map_or_else(|| centred(sw, sh, full_w, full_h), |(_, x, y, w, h)| (x, y, w, h))
}

fn centred(sw: u32, sh: u32, w: u32, h: u32) -> (u32, u32, u32, u32) {
    ((sw - w) / 2, (sh - h) / 2, w, h)
}

/// Per-pixel detail score: luminance gradient, plus skin tones, leaning towards the top.
fn energy_map(img: &image::RgbaImage) -> Vec<f64> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let raw = img.as_raw();
    let px = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        (raw[i] as f64, raw[i + 1] as f64, raw[i + 2] as f64)
    };
    let lum: Vec<f64> = (0..w * h)
        .map(|i| {
            let (r, g, b) = px(i % w, i / w);
            (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
        })
        .collect();
    let l = |x: usize, y: usize| lum[y * w + x];

    let mut out = vec![0.0; w * h];
    for y in 0..h {
        let yn = y as f64 / h as f64;
        let upper = 1.0 - 0.45 * yn;
        for x in 0..w {
            let gx = l((x + 1).min(w - 1), y) - l(x.saturating_sub(1), y);
            let gy = l(x, (y + 1).min(h - 1)) - l(x, y.saturating_sub(1));
            let mut e = gx.abs() + gy.abs();
            let (r, g, b) = px(x, y);
            let skin = r > 95.0 && g > 40.0 && b > 20.0 && r > g && r > b && r - g.min(b) > 15.0 && (r - g).abs() > 15.0;
            if skin {
                e += 0.12;
            }
            out[y * w + x] = e * upper;
        }
    }
    out
}

/// Summed-area table for O(1) rectangle sums.
struct Sat {
    w: usize,
    t: Vec<f64>,
}

impl Sat {
    fn new(v: &[f64], w: usize, h: usize) -> Self {
        let mut t = vec![0.0; (w + 1) * (h + 1)];
        for y in 0..h {
            let mut row = 0.0;
            for x in 0..w {
                row += v[y * w + x];
                t[(y + 1) * (w + 1) + x + 1] = t[y * (w + 1) + x + 1] + row;
            }
        }
        Self { w, t }
    }

    fn at(&self, x: usize, y: usize) -> f64 {
        self.t[y * (self.w + 1) + x]
    }

    fn sum(&self, x: usize, y: usize, w: usize, h: usize) -> f64 {
        self.at(x + w, y + h) - self.at(x, y + h) - self.at(x + w, y) + self.at(x, y)
    }

    fn total(&self) -> f64 {
        *self.t.last().unwrap_or(&0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat grey image with a busy checkerboard patch at (px, py, pw, ph).
    fn with_patch(w: u32, h: u32, px: u32, py: u32, pw: u32, ph: u32) -> RgbaImage {
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let inside = x >= px && x < px + pw && y >= py && y < py + ph;
                let v = if inside && ((x / 24 + y / 24) % 2 == 0) { 240 } else if inside { 10 } else { 120 };
                pixels.extend_from_slice(&[v, v, v, 255]);
            }
        }
        RgbaImage { width: w, height: h, pixels }
    }

    #[test]
    fn crop_has_slot_aspect() {
        let src = with_patch(1920, 1080, 800, 400, 200, 200);
        for slot in [Slot::Hero, Slot::Band] {
            let out = smart_crop(&src, slot);
            let a = out.width as f32 / out.height as f32;
            assert!((a - slot.aspect()).abs() / slot.aspect() < 0.02, "{slot:?}: {a}");
            assert_eq!(out.pixels.len(), (out.width * out.height * 4) as usize);
        }
    }

    #[test]
    fn hero_keeps_detail_near_the_top() {
        // Detail in the top fifth: a centred crop would cut it off.
        let src = with_patch(1920, 1080, 700, 40, 500, 160);
        let (_, y, _, h) = crop_rect(&src, Slot::Hero);
        assert!(y <= 40 && y + h >= 200, "y {y} h {h}");
    }

    /// Fraction of the subject rect (sx, sy, sw, sh) that lands in the window's visible area.
    fn visible_fraction(win: (u32, u32, u32, u32), subj: (u32, u32, u32, u32), slot: Slot) -> f32 {
        let overlap = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| {
            let w = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
            let h = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
            w.max(0.0) * h.max(0.0)
        };
        let f = |r: (u32, u32, u32, u32)| (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
        let (wx, wy, ww, wh) = f(win);
        let s = f(subj);
        let mut seen = overlap((wx, wy, ww, wh), s);
        if let Some((x0, y0, x1, y1)) = slot.hidden() {
            seen -= overlap((wx + x0 * ww, wy + y0 * wh, (x1 - x0) * ww, (y1 - y0) * wh), s);
        }
        seen / (s.2 * s.3)
    }

    #[test]
    fn band_lifts_subject_out_from_under_the_headline() {
        // Subject low on the left, where a centred crop puts it under the headline patch.
        let subj = (100, 700, 300, 120);
        let src = with_patch(1920, 1080, subj.0, subj.1, subj.2, subj.3);
        let win = crop_rect(&src, Slot::Band);
        let full_h = (1920.0 / Slot::Band.aspect()).round() as u32;
        let centred = (0, (1080 - full_h) / 2, 1920, full_h);
        assert!(visible_fraction(centred, subj, Slot::Band) < 0.3);
        assert!(visible_fraction(win, subj, Slot::Band) > 0.9, "{win:?}");
    }

    #[test]
    fn flat_image_crops_centred() {
        let src = with_patch(1920, 1080, 0, 0, 0, 0);
        let (x, _, w, _) = crop_rect(&src, Slot::Hero);
        assert_eq!(x, (1920 - w) / 2);
    }
}
