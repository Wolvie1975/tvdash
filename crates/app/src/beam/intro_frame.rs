//! The opening uses two clocks, in milliseconds. Home can wait without advancing the reveal.
use crate::intro_math::{cl, in_out, lerp, out};
use crate::{BeamFrame, BeamStagger};

pub const LOGO: u64 = 1150;
pub const REVEAL: u64 = 2050;
const SETTLE: f32 = 300.;
const PITCH: f32 = 8.;

pub fn settle_end(ready: f32) -> f32 {
    if ready > LOGO as f32 { ready + SETTLE } else { LOGO as f32 }
}

fn rotation(t: f32, ready: Option<f32>) -> (f32, i32) {
    let hold = LOGO as f32;
    let spin = |ms| -200. * (1. - out(cl(ms / 1180.)));
    let drift = |ms| spin(hold) + (ms - hold) * 0.020;
    let Some(at) = ready.filter(|&r| r > hold) else {
        return (if ready.is_none() && t > hold { drift(t) } else { spin(t) }, 0);
    };
    if t < at { return (if t < hold { spin(t) } else { drift(t) }, 0); }
    let slots = (drift(at) / PITCH).round();
    let angle = lerp(drift(at), slots * PITCH, out(cl((t - at) / SETTLE)));
    (angle, (-(slots as i32)).rem_euclid(45))
}

// All concealment amounts go to zero. Slint's default frame is the finished Home page.
pub fn frame(t: f32, ready: Option<f32>, reveal: Option<f32>) -> BeamFrame {
    let (rotation, top) = rotation(t, ready);
    let time = LOGO as f32 + reveal.unwrap_or_default();
    let phase = |start, length| cl((time - start) / length);
    let sequence = |start: f32, length, step: f32| {
        let hide = |i: f32| 1. - out(phase(start + step * i, length));
        BeamStagger { first: hide(0.), second: hide(1.), third: hide(2.), fourth: hide(3.) }
    };
    let shrink = in_out(phase(1560., 350.));
    let rise = out(phase(1150., 300.));
    BeamFrame {
        rotation, top,
        tray: 1. - shrink,
        shrink: 0.14 * shrink,
        white: rise,
        lift: 26. * rise,
        fade: phase(1640., 210.),
        lens_hide: 1. - out(cl(t / 300.)),
        clock_hide: 1. - cl((t - 150.) / 420.),
        glow_hide: 1. - phase(1200., 420.),
        beam_hide: 1. - out(phase(1280., 300.)),
        narrow: 0.92 * (1. - in_out(phase(1580., 500.))),
        rays: sequence(1650., 550., 60.),
        labels: sequence(2000., 420., 60.),
        title_hide: 1. - out(phase(1980., 460.)),
        circles: sequence(2120., 400., 80.),
        leaf_hide: 1. - in_out(phase(2200., 800.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_and_rest() {
        let at = |t: f32| frame(t, Some(0.), (t >= 1150.).then_some(t - 1150.));
        assert_eq!(LOGO + REVEAL, 3200);
        assert_eq!(at(0.).rotation, -200.);
        assert_eq!(at(0.).lens_hide, 1.);
        assert_eq!(at(800.).clock_hide, 0.);
        assert_eq!(at(1180.).rotation, 0.);
        assert_eq!(at(1500.).lift, 26.);
        assert_eq!(at(1580.).beam_hide, 0.);
        assert!(at(1700.).rays.first < at(1700.).rays.second);
        assert_eq!(at(1910.).tray, 0.);
        assert_eq!(at(2080.).narrow, 0.);
        assert!(at(2200.).circles.first < at(2200.).circles.second);
        let end = at(3200.);
        assert_eq!((end.title_hide, end.circles.fourth, end.labels.third, end.leaf_hide), (0., 0., 0., 0.));
    }

    #[test]
    fn hold_drifts_then_lands_on_nearest_slot_before_reveal() {
        let held = |t| frame(t, None, None);
        assert!((held(3150.).rotation - held(2150.).rotation - 20.).abs() < 0.001);
        assert_eq!(held(6000.).beam_hide, 1.);
        assert_eq!(settle_end(500.), 1150.);
        for ready in [2100., 3450., 6000., 22000.] {
            let end = settle_end(ready);
            assert_eq!(end, ready + 300.);
            let f = frame(end, Some(ready), Some(0.));
            assert!((f.rotation - held(ready).rotation).abs() <= 4.);
            assert_eq!((f.rotation + f.top as f32 * PITCH).rem_euclid(360.), 0.);
        }
    }
}
