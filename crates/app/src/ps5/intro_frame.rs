//! Frame-by-frame math for the PS5 "Line to tile" startup animation (§10).

use std::f32::consts::PI;

use crate::intro_math::{cl, in_out, lerp, out};

pub const LOGO: f32 = 2.0;
pub const REVEAL: f32 = 2.15;
pub const TILES: usize = 8; // row tiles 2–9

/// Row geometry in 1080p units, matching `ps5/home.slint` and `ps5_tile_rects()`.
#[derive(Clone, Copy, Debug)]
pub struct RowGeom {
    pub tile0: (f32, f32, f32),
    pub tile_x: [f32; TILES],
}

/// Default PS5 Home row geometry (x96, y140, tile0 216x216, gap 16, tiles 1..8 132x132).
pub const ROW: RowGeom = RowGeom {
    tile0: (96.0, 140.0, 216.0),
    tile_x: [
        96.0 + 216.0 + 16.0,
        96.0 + 216.0 + 16.0 + 148.0,
        96.0 + 216.0 + 16.0 + 296.0,
        96.0 + 216.0 + 16.0 + 444.0,
        96.0 + 216.0 + 16.0 + 592.0,
        96.0 + 216.0 + 16.0 + 740.0,
        96.0 + 216.0 + 16.0 + 888.0,
        96.0 + 216.0 + 16.0 + 1036.0,
    ],
};

#[derive(Clone, Copy, Default, Debug)]
pub struct Frame {
    // the line / square
    pub line_x: f32,
    pub line_y: f32,
    pub line_w: f32,
    pub line_h: f32,
    pub line_r: f32,
    pub line_opacity: f32,
    pub center_weight: f32,
    pub art: f32,
    pub glow: f32,
    pub word_opacity: f32,
    pub word_dy: f32,
    // Home
    pub backdrop: f32,
    pub tile0: f32,
    pub tile_dx: [f32; TILES],
    pub tile_opacity: [f32; TILES],
    pub header: f32,
    pub hero: f32,
    pub hero_dy: f32,
    pub cards: f32,
    pub cards_dy: f32,
    pub focus: f32,
}

/// `t`: seconds since `logo` began. `reveal_at`: value of `t` when `reveal` began (`None` before).
pub fn frame(t: f32, reveal_at: Option<f32>, g: &RowGeom) -> Frame {
    let mut f = Frame {
        line_y: 539.0,
        line_h: 2.0,
        line_r: 1.0,
        line_opacity: 1.0,
        center_weight: 1.0,
        ..Default::default()
    };

    // Logo + hold
    let draw = out(cl((t - 0.1) / 0.8));
    f.line_w = 1920.0 * draw;
    f.line_x = 960.0 - f.line_w / 2.0;
    let w = out(cl((t - 0.6) / 0.6));
    f.word_opacity = w;
    f.word_dy = lerp(16.0, 0.0, w);
    f.glow = if t >= 0.9 {
        // 0.55 -> 1 -> 0.55 every 1.1 s, through logo and hold
        0.775 - 0.225 * (2.0 * PI * (t - 0.9) / 1.1).cos()
    } else {
        0.55 * cl(t / 0.9)
    };

    let Some(ra) = reveal_at else { return f };
    let r = (t - ra).max(0.0);

    // Wordmark and glow out
    let o = out(cl(r / 0.3));
    f.word_opacity *= 1.0 - o;
    f.word_dy = lerp(f.word_dy, -30.0, o);
    f.glow *= 1.0 - o;

    // Line -> short line -> square -> tile 1
    let a = in_out(cl(r / 0.4));
    f.line_w = lerp(1920.0, 300.0, a);
    f.line_x = 960.0 - f.line_w / 2.0;
    let b = in_out(cl((r - 0.4) / 0.35));
    f.line_h = lerp(2.0, 300.0, b);
    f.line_y = lerp(539.0, 390.0, b);
    f.line_r = lerp(1.0, 40.0, b);
    f.art = b;
    let c = in_out(cl((r - 0.75) / 0.45));
    f.center_weight = 1.0 - c;
    let (tx, ty, ts) = g.tile0;
    f.line_x = lerp(f.line_x, tx, c);
    f.line_y = lerp(f.line_y, ty, c);
    f.line_w = lerp(f.line_w, ts, c);
    f.line_h = lerp(f.line_h, ts, c);
    f.line_r = lerp(f.line_r, 22.0, c);
    let landed = r >= 1.2;
    f.line_opacity = if landed { 0.0 } else { 1.0 };
    f.tile0 = if landed { 1.0 } else { 0.0 };

    // Home
    f.backdrop = out(cl((r - 0.6) / 0.7));
    for i in 0..TILES {
        let start = 1.15 + 0.05 * i as f32;
        let p = out(cl((r - start) / 0.45));
        f.tile_dx[i] = lerp((tx + 42.0) - g.tile_x[i], 0.0, p);
        f.tile_opacity[i] = if r >= start { 1.0 } else { 0.0 };
    }
    f.header = out(cl((r - 1.1) / 0.3));
    f.hero = out(cl((r - 1.4) / 0.35));
    f.hero_dy = lerp(12.0, 0.0, f.hero);
    f.cards = out(cl((r - 1.55) / 0.35));
    f.cards_dy = lerp(16.0, 0.0, f.cards);
    f.focus = out(cl((r - 1.9) / 0.25));
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_has_zero_width_and_home_hidden() {
        let f = frame(0.0, None, &ROW);
        assert_eq!(f.line_w, 0.0);
        assert_eq!(f.word_opacity, 0.0);
        assert_eq!(f.backdrop, 0.0);
        assert_eq!(f.tile0, 0.0);
        assert_eq!(f.header, 0.0);
        assert_eq!(f.hero, 0.0);
        assert_eq!(f.cards, 0.0);
        assert_eq!(f.focus, 0.0);
    }

    #[test]
    fn logo_breath_and_hold_stay_in_bounds() {
        let peak = frame(1.45, None, &ROW);
        assert!((peak.glow - 1.0).abs() < 0.01);

        let hold = frame(10.0, None, &ROW);
        assert!((0.55..=1.0).contains(&hold.glow));
        assert_eq!(hold.line_w, 1920.0);
    }

    #[test]
    fn reveal_square_and_landing_match_tile0() {
        let sq = frame(LOGO + 0.75, Some(LOGO), &ROW);
        assert!((sq.line_x - 810.0).abs() < 0.01);
        assert!((sq.line_y - 390.0).abs() < 0.01);
        assert!((sq.line_w - 300.0).abs() < 0.01);
        assert!((sq.line_h - 300.0).abs() < 0.01);
        assert!((sq.art - 1.0).abs() < 0.01);

        let land = frame(LOGO + 1.2, Some(LOGO), &ROW);
        assert_eq!(land.line_opacity, 0.0);
        assert_eq!(land.tile0, 1.0);
        assert!((land.line_x - ROW.tile0.0).abs() < 0.01);
        assert!((land.line_y - ROW.tile0.1).abs() < 0.01);
        assert!((land.line_w - ROW.tile0.2).abs() < 0.01);
        assert!((land.line_h - ROW.tile0.2).abs() < 0.01);
    }

    #[test]
    fn reveal_end_settles_all_home_elements() {
        let done = frame(LOGO + REVEAL, Some(LOGO), &ROW);
        assert!(done.tile_dx.iter().all(|dx| *dx == 0.0));
        assert!(done.tile_opacity.iter().all(|op| *op == 1.0));
        assert_eq!(done.header, 1.0);
        assert_eq!(done.hero, 1.0);
        assert_eq!(done.cards, 1.0);
        assert_eq!(done.focus, 1.0);
    }
}
