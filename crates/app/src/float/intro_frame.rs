//! Frame-by-frame math of Float's startup (docs/float-dock/float-dock-build-spec.md §12): one dark
//! panel with the wordmark folds down into the dock, then the icons drop in and ripple as Home arrives.
//! Pure; `src/intro.rs` pushes the frames into the `FloatIntro` global.

use crate::intro_math::{cl, lerp};

/// All times are in ms.
pub const LOGO: u64 = 2000;
pub const REVEAL: u64 = 3700;
/// The dock has 7 icons, or the first 6 of these without Sports.
pub const ICONS: usize = 7;
/// Until Home's data is there the loading bar waits here, then finishes in `FINISH`.
const WAIT_AT: f32 = 0.94;
const FINISH: f32 = 200.0;
/// The panel has reached the dock's place: the real dock takes over.
const FOLDED: f32 = 1200.0;

/// How far an icon still is from its place. All 0 at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IconFrame {
    pub dy: f32,
    /// Added to its size of 1.
    pub grow: f32,
    /// How much of its own colour it shows.
    pub tint: f32,
    /// 1: invisible.
    pub hide: f32,
}

/// What's still away from the finished Home. `Frame::default()` is Home at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest {
    /// Added to the artwork's size of 1.
    pub art_grow: f32,
    pub dock_hide: bool,
    /// The dock's shadow and border come in after the panel is gone.
    pub dock_soft: f32,
    pub icons: [IconFrame; ICONS],
    pub hero_hide: f32,
    pub hero_dy: f32,
    pub next_hide: f32,
    pub next_dy: f32,
    pub card_hide: f32,
    pub card_dx: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// The panel covers the page (0: the whole window, 1: the closed dock's rect).
    pub panel: bool,
    pub fold: f32,
    pub word_opacity: f32,
    pub word_dy: f32,
    pub word_scale: f32,
    pub bar: f32,
    pub bar_opacity: f32,
    pub rest: Rest,
}

/// A CSS cubic-bezier. Exact at both ends.
fn bezier((x1, y1, x2, y2): (f32, f32, f32, f32), x: f32) -> f32 {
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

const LINEAR: (f32, f32, f32, f32) = (0.0, 0.0, 1.0, 1.0);
const FOLD: (f32, f32, f32, f32) = (0.6, 0.0, 0.15, 1.0);
const ART: (f32, f32, f32, f32) = (0.3, 0.0, 0.15, 1.0);
const FALL: (f32, f32, f32, f32) = (0.5, 0.0, 0.9, 0.6);
const ARRIVE: (f32, f32, f32, f32) = (0.2, 0.7, 0.2, 1.0);
const EASE: (f32, f32, f32, f32) = (0.25, 0.1, 0.25, 1.0);
const OUT: (f32, f32, f32, f32) = (0.0, 0.0, 0.58, 1.0);
const IN: (f32, f32, f32, f32) = (0.42, 0.0, 1.0, 1.0);
const IN_OUT: (f32, f32, f32, f32) = (0.42, 0.0, 0.58, 1.0);

/// 0 before `from`, 1 after `to`.
fn ramp(t: f32, from: f32, to: f32, ease: (f32, f32, f32, f32)) -> f32 {
    bezier(ease, cl((t - from) / (to - from)))
}

/// The bar when nothing holds it up.
fn bar_free(t: f32) -> f32 {
    let steps = [(560.0, 0.0), (1040.0, 0.34), (1440.0, 0.71), (1840.0, 1.0)];
    let mut v = 0.0;
    for w in steps.windows(2) {
        let ((a, from), (b, to)) = (w[0], w[1]);
        if t >= a {
            v = lerp(from, to, cl((t - a) / (b - a)));
        }
    }
    v
}

/// `ready`: when Home's data arrived.
fn bar(t: f32, ready: Option<f32>) -> f32 {
    match ready {
        Some(r) if bar_free(r) <= WAIT_AT => bar_free(t),
        Some(r) if t > r => lerp(WAIT_AT, 1.0, cl((t - r) / FINISH)),
        _ => bar_free(t).min(WAIT_AT),
    }
}

/// When the bar is full, for data that arrived at `ready`. The fold can't start before.
pub fn bar_full(ready: f32) -> f32 {
    if bar_free(ready) <= WAIT_AT { 1840.0 } else { ready + FINISH }
}

/// Icon `i`, `r` ms into the reveal.
fn icon(i: usize, r: f32) -> IconFrame {
    let t = r - 1160.0 - 90.0 * i as f32;
    let fall = -620.0 * (1.0 - ramp(t, 0.0, 400.0, FALL));
    let bounce = -34.0 * (ramp(t, 400.0, 560.0, OUT) - ramp(t, 560.0, 720.0, IN));
    let ripple = ramp(t, 1080.0, 1320.0, OUT) - ramp(t, 1320.0, 1640.0, IN_OUT);
    IconFrame {
        dy: fall + bounce - 14.0 * ripple,
        grow: 0.24 * ripple,
        tint: 1.0 - ramp(t, 1400.0, 1960.0, EASE),
        hide: 1.0 - ramp(t, 0.0, 80.0, LINEAR),
    }
}

/// `t`: ms since the logo began. `ready`: when Home's data arrived on that clock. `reveal`: ms since
/// the reveal began (`None` before).
pub fn frame(t: f32, ready: Option<f32>, reveal: Option<f32>) -> Frame {
    let r = reveal.unwrap_or(0.0).max(0.0);
    let word = ramp(t, 160.0, 640.0, OUT);
    let hero = 1.0 - ramp(r, 2000.0, 3120.0, ARRIVE);
    let late = 1.0 - ramp(r, 2320.0, 3440.0, ARRIVE);
    Frame {
        panel: r < FOLDED,
        fold: ramp(r, 0.0, FOLDED, FOLD),
        word_opacity: word * (1.0 - ramp(r, 800.0, 1120.0, FOLD)),
        word_dy: 24.0 * (1.0 - word),
        word_scale: lerp(1.0, 0.36, ramp(r, 0.0, 1120.0, FOLD)),
        bar: if reveal.is_some() { 1.0 } else { bar(t, ready) },
        bar_opacity: ramp(t, 560.0, 720.0, LINEAR) * (1.0 - ramp(r, 0.0, 80.0, LINEAR)),
        rest: Rest {
            art_grow: 0.14 * (1.0 - ramp(r, 0.0, 1840.0, ART)),
            dock_hide: r < FOLDED,
            dock_soft: 1.0 - ramp(r, FOLDED, 1500.0, OUT),
            icons: std::array::from_fn(|i| icon(i, r)),
            hero_hide: hero,
            hero_dy: 50.0 * hero,
            next_hide: late,
            next_dy: 60.0 * late,
            card_hide: late,
            card_dx: 50.0 * late,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_exactly_on_the_finished_home() {
        let f = frame(9000.0, Some(0.0), Some(REVEAL as f32));
        assert_eq!(f.rest, Rest::default());
        assert_eq!((f.panel, f.fold, f.word_opacity, f.bar_opacity), (false, 1.0, 0.0, 0.0));
    }

    #[test]
    fn the_dock_takes_over_when_the_panel_is_in_its_place() {
        let before = frame(4000.0, Some(0.0), Some(FOLDED - 1.0));
        assert!(before.panel && before.rest.dock_hide && before.fold > 0.999);
        let after = frame(4000.0, Some(0.0), Some(FOLDED));
        assert!(!after.panel && !after.rest.dock_hide && after.fold == 1.0);
        assert_eq!(after.word_opacity, 0.0);
    }

    #[test]
    fn nothing_folds_while_holding() {
        for t in (0..20_000).step_by(16) {
            let f = frame(t as f32, None, None);
            assert!(f.panel && f.fold == 0.0 && f.word_scale == 1.0 && f.bar <= WAIT_AT);
            assert!(f.rest.dock_hide && f.rest.hero_hide == 1.0 && f.rest.icons.iter().all(|i| i.hide == 1.0));
        }
        assert_eq!(frame(9000.0, None, None).bar, WAIT_AT);
    }

    #[test]
    fn the_bar_never_goes_back_and_is_full_before_the_fold() {
        for ready in [0.0, 500.0, 1300.0, 1750.0, 1760.0, 1800.0, 1990.0, 5000.0] {
            let mut last = 0.0;
            for t in 0..6000 {
                let b = bar(t as f32, Some(ready));
                // Up to `ready` the frames were drawn without knowing it.
                let shown = if (t as f32) <= ready { bar(t as f32, None) } else { b };
                assert!(shown >= last - 1e-5, "ready {ready}, {t} ms: {last} → {shown}");
                last = shown;
            }
            assert_eq!(bar(bar_full(ready), Some(ready)), 1.0);
        }
    }

    #[test]
    fn icons_fall_bounce_and_ripple() {
        let at = |ms: f32| icon(2, 1160.0 + 180.0 + ms);
        assert_eq!((at(0.0).dy, at(0.0).tint, at(0.0).hide), (-620.0, 1.0, 1.0));
        assert_eq!((at(400.0).dy, at(400.0).hide), (0.0, 0.0));
        assert_eq!(at(560.0).dy, -34.0);
        assert_eq!((at(720.0).dy, at(720.0).grow), (0.0, 0.0));
        assert_eq!((at(1320.0).dy, at(1320.0).grow), (-14.0, 0.24));
        assert_eq!(at(1960.0), IconFrame::default());
        // The last one is done before the reveal is.
        assert!(1160.0 + 90.0 * (ICONS - 1) as f32 + 1960.0 <= REVEAL as f32);
    }

    #[test]
    fn easing_matches_css() {
        assert_eq!((bezier(FOLD, 0.0), bezier(FOLD, 1.0)), (0.0, 1.0));
        assert!((bezier(LINEAR, 0.3) - 0.3).abs() < 1e-3);
        // cubic-bezier(.25, .1, .25, 1) at half time.
        assert!((bezier(EASE, 0.5) - 0.802).abs() < 2e-3);
        let all: Vec<f32> = (0..=100).map(|i| bezier(FOLD, i as f32 / 100.0)).collect();
        assert!(all.windows(2).all(|w| w[1] >= w[0] - 1e-5));
    }
}
