//! Shared easing and interpolation helpers for skin startup animations.

pub fn cl(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

pub fn out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

pub fn in_out(x: f32) -> f32 {
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

pub fn lerp(a: f32, b: f32, p: f32) -> f32 {
    a + (b - a) * p
}

/// A CSS cubic-bezier. Exact at both ends.
pub fn bezier((x1, y1, x2, y2): (f32, f32, f32, f32), x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return cl(x);
    }
    let at = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..20 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < x { lo = mid } else { hi = mid }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// 0 before `from`, 1 after `to`.
pub fn ramp(t: f32, from: f32, to: f32, ease: (f32, f32, f32, f32)) -> f32 {
    bezier(ease, cl((t - from) / (to - from)))
}
