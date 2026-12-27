//! Frame-by-frame math for the Windows startup (docs/windows/windows-build-spec.md §6): the ring with the
//! time fills to the Leaf's charge, every section flies in as a window, and Home grows out of its own
//! while the ring becomes the clock in the nav. Seconds, and places on the 1920 × 1080 design.

use crate::intro_math::{lerp, ramp};

/// In ms.
pub const LOGO: u64 = 1300;
pub const REVEAL: u64 = 2100;
/// Sections, with Sports.
pub const WINDOWS: usize = 7;

/// A window in the zoomed-out screen (§4.3), and Home's page area.
const SMALL: (f32, f32) = (420.0, 225.0);
const PAGE: (f32, f32, f32, f32) = (120.0, 142.0, 1680.0, 900.0);
const NAV_H: f32 = 104.0;
/// Middle and diameter: at first, over the windows, and in the nav.
const RING: (f32, f32, f32) = (960.0, 446.0, 352.0);
const RING_UP: (f32, f32, f32) = (960.0, 154.0, 211.0);
const CLOCK: (f32, f32, f32) = (1844.0, 52.0, 88.0);

/// The reveal starts here, however long it waited.
const GO: f32 = LOGO as f32 / 1000.0;
/// While waiting, once around takes this long.
const TURN: f32 = 1.2;

type Ease = (f32, f32, f32, f32);
const EASE: Ease = (0.25, 0.1, 0.25, 1.0);
const MOVE: Ease = (0.3, 0.7, 0.2, 1.0);
const ZOOM: Ease = (0.45, 0.0, 0.15, 1.0);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The startup has the clock, so the nav doesn't.
    pub on: bool,
    /// The dark layer over the wallpaper.
    pub dark: f32,
    pub name: f32,
    pub ring_x: f32,
    pub ring_y: f32,
    pub ring_d: f32,
    pub ring_opacity: f32,
    /// How much of the Leaf's charge the ring shows.
    pub fill: f32,
    /// 1: a short piece that turns, instead of the charge. `turn` is where it starts, in turns.
    pub spin: f32,
    pub turn: f32,
    /// How far the ring is on its way to the nav.
    pub flight: f32,
    pub windows: [Window; WINDOWS],
    // What's under it
    pub page: f32,
    pub nav_y: f32,
    pub nav_text: f32,
}

/// The dashboard as it stays.
impl Default for Frame {
    fn default() -> Self {
        Self {
            on: false,
            dark: 0.0,
            name: 0.0,
            ring_x: CLOCK.0,
            ring_y: CLOCK.1,
            ring_d: CLOCK.2,
            ring_opacity: 0.0,
            fill: 1.0,
            spin: 0.0,
            turn: 0.0,
            flight: 1.0,
            windows: Default::default(),
            page: 1.0,
            nav_y: 0.0,
            nav_text: 1.0,
        }
    }
}

/// Where window `i` of `n` is in the zoomed-out screen: four in the first row, the rest in the middle
/// of the second.
pub fn place(i: usize, n: usize) -> (f32, f32) {
    const STEP: f32 = 460.0;
    if i < 4 {
        return (60.0 + STEP * i as f32, 290.0);
    }
    let row = n.saturating_sub(4) as f32 * STEP - (STEP - SMALL.0);
    ((1920.0 - row) / 2.0 + STEP * (i - 4) as f32, 615.0)
}

/// When a window starts, after the first ones. Home, Apps, Information, Library, Collections, Sports,
/// Settings; Sports can be switched off.
fn delay(i: usize, sports: bool) -> f32 {
    match i {
        0 => 0.14,
        1 | 2 => 0.0,
        5 if sports => 0.0,
        _ => 0.07,
    }
}

/// `t`: seconds since the logo began. `reveal_at`: `t` when Home was ready (`None` before).
pub fn frame(t: f32, reveal_at: Option<f32>, sports: bool) -> Frame {
    let logo = reveal_at.map_or(t, |r| t.min(r));
    let mut f = Frame {
        on: true,
        dark: 1.0,
        name: ramp(logo, 0.15, 0.62, EASE),
        ring_x: RING.0,
        ring_y: RING.1,
        ring_d: RING.2,
        ring_opacity: ramp(logo, 0.10, 0.50, EASE),
        fill: ramp(logo, 0.25, GO, EASE),
        spin: ramp(logo, GO, GO + 0.4, EASE),
        turn: ((logo - GO).max(0.0) / TURN).fract(),
        flight: 0.0,
        windows: Default::default(),
        page: 0.0,
        nav_y: -NAV_H,
        nav_text: 0.0,
    };
    let Some(reveal_at) = reveal_at else { return f };
    // The spec's times: as if it didn't wait.
    let t = GO + (t - reveal_at).max(0.0);

    // The turning piece goes to the top by the shorter way, and fills.
    let full = ramp(t, GO, GO + 0.45, EASE);
    f.fill = lerp(f.fill, 1.0, full);
    f.spin *= 1.0 - full;
    f.turn = lerp(f.turn, if f.turn < 0.5 { 0.0 } else { 1.0 }, full);

    f.name *= 1.0 - ramp(t, GO, 1.50, EASE);
    f.dark = 1.0 - ramp(t, GO, 2.05, EASE);

    let up = ramp(t, GO, 1.93, MOVE);
    f.flight = ramp(t, 2.27, 3.19, ZOOM);
    let way = |from: f32, over: f32, to: f32| lerp(lerp(from, over, up), to, f.flight);
    (f.ring_x, f.ring_y) = (way(RING.0, RING_UP.0, CLOCK.0), way(RING.1, RING_UP.1, CLOCK.1));
    f.ring_d = way(RING.2, RING_UP.2, CLOCK.2);

    // All windows move as one picture, so that Home's covers the page.
    let zoom = ramp(t, 2.27, 3.22, ZOOM);
    let scale = lerp(1.0, PAGE.2 / SMALL.0, zoom);
    let home = place(0, WINDOWS);
    let (dx, dy) = (lerp(home.0, PAGE.0, zoom) - home.0 * scale, lerp(home.1, PAGE.1, zoom) - home.1 * scale);
    let n = if sports { WINDOWS } else { WINDOWS - 1 };
    for (i, w) in f.windows.iter_mut().enumerate().take(n) {
        let from = GO + delay(i, sports);
        let p = ramp(t, from, from + 0.75, MOVE);
        let (x, y) = place(i, n);
        let size = lerp(0.15, 1.0, p);
        let (ww, wh) = (SMALL.0 * size, SMALL.1 * size);
        let (cx, cy) = (lerp(960.0, x + SMALL.0 / 2.0, p), lerp(540.0, y + SMALL.1 / 2.0, p));
        let gone = if i == 0 { ramp(t, 3.0, 3.37, EASE) } else { ramp(t, 2.9, 3.22, EASE) };
        *w = Window {
            x: (cx - ww / 2.0) * scale + dx,
            y: (cy - wh / 2.0) * scale + dy,
            w: ww * scale,
            h: wh * scale,
            opacity: ramp(t, from, from + 0.2, EASE) * (1.0 - gone),
        };
    }

    f.page = ramp(t, 2.85, 3.10, EASE);
    f.nav_y = -NAV_H * (1.0 - ramp(t, 2.55, 3.15, MOVE));
    f.nav_text = ramp(t, 3.10, 3.40, EASE);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: (f32, f32, f32), b: (f32, f32, f32)) {
        assert!((a.0 - b.0).abs() < 0.1 && (a.1 - b.1).abs() < 0.1 && (a.2 - b.2).abs() < 0.1, "{a:?} {b:?}");
    }

    fn ring(f: &Frame) -> (f32, f32, f32) {
        (f.ring_x, f.ring_y, f.ring_d)
    }

    #[test]
    fn places_for_six_and_seven() {
        let row = |n| (4..n).map(|i| place(i, n)).collect::<Vec<_>>();
        assert_eq!((place(0, 7), place(3, 7)), ((60.0, 290.0), (1440.0, 290.0)));
        assert_eq!(row(7), [(290.0, 615.0), (750.0, 615.0), (1210.0, 615.0)]);
        assert_eq!(row(6), [(520.0, 615.0), (980.0, 615.0)]);
    }

    #[test]
    fn it_starts_dark_and_ends_as_the_dashboard() {
        let f = frame(0.0, None, true);
        assert_eq!((f.dark, f.name, f.ring_opacity, f.page, f.nav_text, f.nav_y), (1.0, 0.0, 0.0, 0.0, 0.0, -104.0));
        for wait in [1.3, 1.5, 4.0] {
            for sports in [true, false] {
                let f = frame(wait + REVEAL as f32 / 1000.0 + 0.001, Some(wait), sports);
                near(ring(&f), CLOCK);
                assert_eq!((f.dark, f.name, f.spin, f.fill, f.ring_opacity), (0.0, 0.0, 0.0, 1.0, 1.0));
                assert_eq!((f.page, f.nav_y, f.nav_text, f.turn.fract()), (1.0, 0.0, 1.0, 0.0));
                assert!(f.windows.iter().all(|w| w.opacity == 0.0));
            }
        }
    }

    #[test]
    fn every_window_gets_to_its_place() {
        for (sports, n) in [(true, 7), (false, 6)] {
            let f = frame(1.3 + 0.9, Some(1.3), sports);
            near(ring(&f), RING_UP);
            for (i, w) in f.windows.iter().enumerate().take(n) {
                let (x, y) = place(i, n);
                near((w.x, w.y, w.w), (x, y, SMALL.0));
                assert_eq!(w.opacity, 1.0);
            }
            assert!(f.windows[n..].iter().all(|w| w.opacity == 0.0));
            // Home's is the page then, and the others are off the screen.
            let f = frame(1.3 + 1.93, Some(1.3), sports);
            near((f.windows[0].x, f.windows[0].y, f.windows[0].w), (PAGE.0, PAGE.1, PAGE.2));
            assert!((f.windows[0].h - PAGE.3).abs() < 0.1);
            assert!(f.windows[1..n].iter().all(|w| w.x >= 1920.0 || w.y >= 1080.0));
        }
    }

    #[test]
    fn only_the_ring_turns_while_waiting() {
        let still = |f: Frame| Frame { spin: 0.0, turn: 0.0, ..f };
        let first = frame(GO, None, true);
        assert_eq!((first.fill, first.spin, first.turn), (1.0, 0.0, 0.0));
        for t in [1.5, 2.0, 3.3, 7.9] {
            assert_eq!(still(frame(t, None, true)), still(first));
        }
        assert_eq!(frame(2.0, None, true).spin, 1.0);
        assert!((frame(GO + 0.6, None, true).turn - 0.5).abs() < 1e-3);
        // Nothing jumps when Home is ready.
        for wait in [1.3, 1.45, 2.3, 5.0] {
            let (a, b) = (frame(wait, None, true), frame(wait, Some(wait), true));
            assert_eq!((ring(&a), a.fill, a.spin, a.turn, a.dark, a.name), (ring(&b), b.fill, b.spin, b.turn, b.dark, b.name));
        }
    }
}
