//! Pure geometry and SVG path builders for Circular dials, arcs, rings, and wedges.
//!
//! All coordinates are in the 1920x1080 logical canvas space (scaled by `TvUi.u` in Slint).

pub use crate::ring_geom::{clock_arc_path, clock_polar, polar, ring_fraction_path, wedge_path};

pub const SECTION_DIAL_CX: f32 = -300.0;
pub const SECTION_DIAL_CY: f32 = 540.0;
pub const SECTION_DIAL_R: f32 = 820.0;
pub const SECTION_LABEL_R: f32 = 720.0;
pub const SECTION_STEP_DEG: f32 = 12.0;

pub const RIGHT_DIAL_CX: f32 = 2220.0;
pub const RIGHT_DIAL_CY: f32 = 540.0;
pub const RIGHT_DIAL_R: f32 = 820.0;
pub const RIGHT_LABEL_R: f32 = 720.0;
pub const RIGHT_POSTER_R: f32 = 700.0;

pub const CLOCK_CX: f32 = 1160.0;
pub const CLOCK_CY: f32 = 492.0;
pub const CLOCK_FACE_R: f32 = 330.0;
pub const CLOCK_TEMP_R: f32 = 370.0;
pub const CLOCK_LEAF_R: f32 = 234.0;

pub const SHOW_RING_CX: f32 = 1110.0;
pub const SHOW_RING_CY: f32 = 650.0;
pub const SHOW_SEASON_R1: f32 = 132.0;
pub const SHOW_SEASON_R2: f32 = 222.0;
pub const SHOW_EP_R1: f32 = 234.0;
pub const SHOW_EP_R2: f32 = 340.0;

/// Wrap index delta into the shortest signed distance on a ring of length `len`.
pub fn wrapped_delta(idx: usize, focus: usize, len: usize) -> i32 {
    if len == 0 {
        return 0;
    }
    let len_i = len as i32;
    let mut d = idx as i32 - focus as i32;
    while d > len_i / 2 {
        d -= len_i;
    }
    while d < -(len_i / 2) {
        d += len_i;
    }
    d
}

/// Section dial label size (px) and opacity by distance from the 3 o'clock pointer (§4.2).
pub fn section_label_style(abs_step: i32) -> (f32, f32) {
    match abs_step {
        0 => (64.0, 1.0),
        1 => (34.0, 0.62),
        2 => (26.0, 0.38),
        3 => (20.0, 0.20),
        _ => (18.0, 0.0),
    }
}

/// Right dial text label size (px) and opacity (Movie page, Settings).
pub fn right_label_style(abs_step: i32) -> (f32, f32) {
    match abs_step {
        0 => (46.0, 1.0),
        1 => (28.0, 0.65),
        2 => (22.0, 0.40),
        3 => (18.0, 0.22),
        _ => (16.0, 0.0),
    }
}

/// Right dial poster size (w, h) and opacity (Library, Browse all, Collection).
pub fn poster_style(abs_step: i32) -> (f32, f32, f32) {
    match abs_step {
        0 => (170.0, 255.0, 1.0),
        1 => (112.0, 168.0, 0.82),
        2 => (94.0, 141.0, 0.55),
        3 => (86.0, 129.0, 0.35),
        4 => (80.0, 120.0, 0.25),
        _ => (76.0, 114.0, 0.0),
    }
}

/// Build SVG path commands for rim ticks around a dial edge.
/// `base_deg` is 0.0 for the left-edge dial (facing right) and 180.0 for the right-edge dial (facing left).
pub fn build_ticks(cx: f32, cy: f32, r: f32, base_deg: f32, span_deg: f32) -> (String, String) {
    let mut major = String::new();
    let mut minor = String::new();
    let steps = (span_deg as i32) / 2;
    for s in -steps..=steps {
        let offset = (s * 2) as f32;
        let angle = base_deg + offset;
        let is_major = (s * 2) % 12 == 0;
        let len = if is_major { 34.0 } else { 16.0 };
        let (x1, y1) = polar(cx, cy, r - len, angle);
        let (x2, y2) = polar(cx, cy, r, angle);
        let dst = if is_major { &mut major } else { &mut minor };
        use std::fmt::Write;
        let _ = write!(dst, "M {x1:.1} {y1:.1} L {x2:.1} {y2:.1} ");
    }
    (major, minor)
}

/// Build a guide arc path on the left-edge section dial's frame.
pub fn guide_arc_path(cx: f32, cy: f32, r: f32, start_deg: f32, end_deg: f32) -> String {
    let (x1, y1) = polar(cx, cy, r, start_deg);
    let (x2, y2) = polar(cx, cy, r, end_deg);
    format!("M {x1:.1} {y1:.1} A {r:.1} {r:.1} 0 0 1 {x2:.1} {y2:.1}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_delta_picks_shortest_way() {
        assert_eq!(wrapped_delta(6, 0, 7), -1);
        assert_eq!(wrapped_delta(0, 6, 7), 1);
        assert_eq!(wrapped_delta(2, 1, 7), 1);
    }

    #[test]
    fn ticks_build_major_and_minor_paths() {
        let (major, minor) = build_ticks(SECTION_DIAL_CX, SECTION_DIAL_CY, SECTION_DIAL_R, 0.0, 40.0);
        assert!(!major.is_empty());
        assert!(!minor.is_empty());
    }
}
