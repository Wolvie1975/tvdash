//! "Bounce": where the tvdash TV is at time `t`. Pure logic, no UI.

/// Seconds between true corner hits, and wall-to-wall crossings in that time.
/// The two counts are coprime, so nothing lines up in between.
pub const CORNER_EVERY: f64 = 900.0;
const CROSS_X: f64 = 101.0;
const CROSS_Y: f64 = 79.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// 0.0..=1.0 across the free width / height.
    pub x: f64,
    pub y: f64,
    /// Goes up by one at every wall hit: when it changes, pick the next movie.
    pub bounces: u64,
    /// Goes up by one at every true corner hit.
    pub corners: u64,
}

pub fn at(t: f64) -> Spot {
    let turn = t / CORNER_EVERY;
    let (a, b) = (turn * CROSS_X, turn * CROSS_Y);
    let tri = |v: f64| {
        let m = v.rem_euclid(2.0);
        if m < 1.0 { m } else { 2.0 - m }
    };
    Spot { x: tri(a), y: tri(b), bounces: a.floor() as u64 + b.floor() as u64, corners: turn.floor() as u64 }
}

/// The exact resting spot for corner number `n` (1-based): (x, y) as 0.0 or 1.0.
pub fn corner(n: u64) -> (f64, f64) {
    if n % 2 == 1 { (1.0, 1.0) } else { (0.0, 0.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_real_and_on_schedule() {
        let mut last = at(0.0).corners;
        let mut hits = vec![];
        for i in 1..=(4 * 900 * 60) {
            let t = i as f64 / 60.0;
            let s = at(t);
            if s.corners != last {
                last = s.corners;
                let c = corner(s.corners);
                assert!((s.x - c.0).abs() < 0.01 && (s.y - c.1).abs() < 0.01, "{s:?}");
                hits.push(t.round() as u32);
            }
        }
        assert_eq!(hits, vec![900, 1800, 2700, 3600]);
    }

    #[test]
    fn no_other_corner_in_between() {
        // Both walls within 1 px (of 1360 x 750) only happens around the real corners.
        for i in (900..(900 * 60 - 900)).map(|i| i as f64 / 60.0) {
            let s = at(i);
            let wall = |v: f64, px: f64| v.min(1.0 - v) * px < 1.0;
            assert!(!(wall(s.x, 1360.0) && wall(s.y, 750.0)), "near corner at {i}");
        }
    }

    #[test]
    fn bounces_count_every_wall() {
        assert_eq!(at(899.99).bounces, 100 + 78);
        assert_eq!(at(900.0).bounces, 180);
    }
}
