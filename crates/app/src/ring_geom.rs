//! Shared pure geometry and SVG path builders for circular rings, arcs, wedges, and orbits.
//!
//! All coordinates are in the 1920x1080 logical canvas space (scaled by `TvUi.u` in Slint).

use std::f32::consts::PI;

/// Point on a circle at `angle_deg` where `0°` is 3 o'clock and positive angles go clockwise.
pub fn polar(cx: f32, cy: f32, r: f32, angle_deg: f32) -> (f32, f32) {
    let rad = angle_deg * PI / 180.0;
    (cx + r * rad.cos(), cy + r * rad.sin())
}

/// Point on a clock face where `0°` is 12 o'clock and positive angles go clockwise.
pub fn clock_polar(cx: f32, cy: f32, r: f32, angle_deg: f32) -> (f32, f32) {
    polar(cx, cy, r, angle_deg - 90.0)
}

/// Build an SVG arc path in clock coordinates (`0°` = 12 o'clock, clockwise).
pub fn clock_arc_path(cx: f32, cy: f32, r: f32, start_deg: f32, end_deg: f32) -> String {
    let mut sweep = end_deg - start_deg;
    if sweep <= 0.1 {
        return String::new();
    }
    if sweep >= 359.5 {
        sweep = 359.5;
    }
    let (x1, y1) = clock_polar(cx, cy, r, start_deg);
    let (x2, y2) = clock_polar(cx, cy, r, start_deg + sweep);
    let large = if sweep > 180.0 { 1 } else { 0 };
    format!("M {x1:.1} {y1:.1} A {r:.1} {r:.1} 0 {large} 1 {x2:.1} {y2:.1}")
}

/// Build a fraction ring arc (0.0..=1.0) clockwise from 12 o'clock.
pub fn ring_fraction_path(cx: f32, cy: f32, r: f32, fraction: f32) -> String {
    let f = fraction.clamp(0.0, 1.0);
    if f <= 0.005 {
        return String::new();
    }
    clock_arc_path(cx, cy, r, 0.0, f * 360.0)
}

/// Build an SVG annulus wedge path in clock coordinates (`0°` = 12 o'clock, clockwise).
/// Supports any episode count. Returns `(svg_path, label_x, label_y)`.
pub fn wedge_path(
    cx: f32,
    cy: f32,
    r1: f32,
    r2: f32,
    start_deg: f32,
    end_deg: f32,
    pull_px: f32,
) -> (String, f32, f32) {
    let mid_deg = (start_deg + end_deg) * 0.5;
    let (dx, dy) = if pull_px.abs() > 0.01 {
        clock_polar(0.0, 0.0, pull_px, mid_deg)
    } else {
        (0.0, 0.0)
    };
    let wcx = cx + dx;
    let wcy = cy + dy;
    // A single SVG arc with identical endpoints disappears for a one-item ring.
    let sweep = (end_deg - start_deg).clamp(0.01, 359.9);
    let large = if sweep > 180.0 { 1 } else { 0 };

    let (ax, ay) = clock_polar(wcx, wcy, r2, start_deg);
    let (bx, by) = clock_polar(wcx, wcy, r2, start_deg + sweep);
    let (cxp, cyp) = clock_polar(wcx, wcy, r1, start_deg + sweep);
    let (dxp, dyp) = clock_polar(wcx, wcy, r1, start_deg);

    let (lx, ly) = clock_polar(wcx, wcy, (r1 + r2) * 0.5, mid_deg);
    let cmd = format!(
        "M {ax:.1} {ay:.1} A {r2:.1} {r2:.1} 0 {large} 1 {bx:.1} {by:.1} L {cxp:.1} {cyp:.1} A {r1:.1} {r1:.1} 0 {large} 0 {dxp:.1} {dyp:.1} Z"
    );
    (cmd, lx, ly)
}

/// Which wedge is under a point? `None` in the hub, in the gap between rings, or outside.
/// Angles are clockwise from 12 o'clock, like [`wedge_path`].
pub fn wedge_hit(cx: f32, cy: f32, r1: f32, r2: f32, n: usize, x: f32, y: f32) -> Option<usize> {
    let (dx, dy) = (x - cx, y - cy);
    let r = dx.hypot(dy);
    if n == 0 || r < r1 || r > r2 {
        return None;
    }
    let deg = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
    Some(((deg / (360.0 / n as f32)) as usize).min(n - 1))
}

/// Angles (clockwise from 12 o'clock) for `n` small rings on the right side of the orbit.
pub fn orbit_angles(n: usize) -> &'static [f32] {
    match n {
        0 => &[],
        1 => &[90.0],
        2 => &[65.0, 115.0],
        3 => &[40.0, 90.0, 140.0],
        4 => &[37.0, 72.0, 108.0, 143.0],
        _ => &[30.0, 60.0, 90.0, 120.0, 150.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polar_and_clock_polar_match_axes() {
        let (x, y) = polar(0.0, 0.0, 100.0, 0.0);
        assert!((x - 100.0).abs() < 0.01 && y.abs() < 0.01);

        let (x, y) = clock_polar(0.0, 0.0, 100.0, 0.0);
        assert!(x.abs() < 0.01 && (y + 100.0).abs() < 0.01);
    }

    #[test]
    fn wedge_path_closes_and_scales_for_many_episodes() {
        let (cmd, lx, ly) = wedge_path(1110.0, 650.0, 234.0, 340.0, 0.0, 12.0, 10.0);
        assert!(cmd.starts_with("M ") && cmd.ends_with(" Z"));
        assert!(lx > 1100.0 && ly < 650.0);
    }

    #[test]
    fn ring_fraction_path_handles_edges() {
        assert!(ring_fraction_path(140.0, 140.0, 130.0, 0.0).is_empty());
        let half = ring_fraction_path(140.0, 140.0, 130.0, 0.5);
        assert!(half.contains("A 130.0 130.0"));
        let full = ring_fraction_path(140.0, 140.0, 130.0, 1.0);
        assert!(full.contains("0 1 1"));
    }

    #[test]
    fn wedge_hit_quadrants_and_bounds() {
        assert_eq!(wedge_hit(0.0, 0.0, 10.0, 20.0, 4, 1.0, -15.0), Some(0));
        assert_eq!(wedge_hit(0.0, 0.0, 10.0, 20.0, 4, 15.0, 1.0), Some(1));
        assert_eq!(wedge_hit(0.0, 0.0, 10.0, 20.0, 4, -1.0, 15.0), Some(2));
        assert_eq!(wedge_hit(0.0, 0.0, 10.0, 20.0, 4, -15.0, -1.0), Some(3));
        assert_eq!(wedge_hit(0.0, 0.0, 10.0, 20.0, 4, 0.0, 5.0), None);
        assert_eq!(wedge_hit(0.0, 0.0, 10.0, 20.0, 4, 0.0, 25.0), None);
        assert_eq!(wedge_hit(0.0, 0.0, 10.0, 20.0, 0, 15.0, 0.0), None);
    }

    #[test]
    fn wedge_label_points_hit_own_index() {
        for n in [1usize, 6, 22, 40, 57] {
            let step = 360.0 / n as f32;
            for i in 0..n {
                let start = i as f32 * step;
                let end = start + step;
                let (_, lx, ly) = wedge_path(1370.0, 625.0, 262.0, 412.0, start, end, 0.0);
                assert_eq!(
                    wedge_hit(1370.0, 625.0, 262.0, 412.0, n, lx, ly),
                    Some(i),
                    "n={n} i={i}"
                );
            }
        }
    }

    #[test]
    fn orbit_angles_count() {
        for n in 0..=8 {
            assert_eq!(orbit_angles(n).len(), n.min(5));
        }
    }
}
