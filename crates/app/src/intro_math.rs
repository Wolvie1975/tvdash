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
