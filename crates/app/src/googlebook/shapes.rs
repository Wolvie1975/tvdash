//! Expressive shapes and wavy lines as SVG path commands (spec §4.3).
//!
//! Fixed shapes are built once in a 100 × 100 viewbox: Slint's `Path` scales its viewbox
//! to the element, so one string per kind serves every size (that is the per-size cache).
//! The generator matches the boards' markup: scallops are 360 polar samples starting at
//! θ = 0 (the right-hand point), squircles are quadratic corners that start 30 % in.

#![allow(dead_code)] // List order and the wavy ring are used by the pages (Tasks 5–10).

use std::fmt::Write;

/// Viewbox edge for the fixed shapes.
pub const VIEW: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Circle,
    Cookie,
    Clover,
    Flower,
    Sunny,
    Squircle,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 6] = [Self::Circle, Self::Cookie, Self::Clover, Self::Flower, Self::Sunny, Self::Squircle];

    /// Order for lists (apps, avatars, letter keys), repeating (§4.3).
    pub const LIST_ORDER: [ShapeKind; 6] = [Self::Squircle, Self::Cookie, Self::Circle, Self::Clover, Self::Flower, Self::Sunny];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Cookie => "cookie",
            Self::Clover => "clover",
            Self::Flower => "flower",
            Self::Sunny => "sunny",
            Self::Squircle => "squircle",
        }
    }

    /// `(lobes, depth as a fraction of the size)` for scallops; `None` for the others.
    fn scallop(self) -> Option<(u32, f32)> {
        match self {
            Self::Cookie => Some((9, 0.05)),
            Self::Clover => Some((4, 0.12)),
            Self::Flower => Some((6, 0.09)),
            Self::Sunny => Some((12, 0.025)),
            Self::Circle | Self::Squircle => None,
        }
    }

    /// The shape for item `i` of a list.
    pub fn for_index(i: usize) -> Self {
        Self::LIST_ORDER[i % Self::LIST_ORDER.len()]
    }
}

fn push_pt(out: &mut String, cmd: char, x: f32, y: f32) {
    if !out.is_empty() {
        out.push(' ');
    }
    let _ = write!(out, "{cmd}{x:.1} {y:.1}");
}

/// Scallop `r(θ) = R − depth + depth·cos(lobes·θ)` in a `size` viewbox, 360 samples.
/// `depth` is `depth_frac × size`, so the edge swings between `R − 2·depth` and `R`.
pub fn scallop_commands(size: f32, lobes: u32, depth_frac: f32) -> String {
    let c = size / 2.0;
    let depth = depth_frac * size;
    let mut out = String::with_capacity(360 * 13);
    for i in 0..=360 {
        let t = (i as f32).to_radians();
        let r = c - depth + depth * (lobes as f32 * t).cos();
        push_pt(&mut out, if i == 0 { 'M' } else { 'L' }, c + r * t.cos(), c + r * t.sin());
    }
    out.push_str(" Z");
    out
}

/// Rounded square whose corners start 30 % in, with the control point on the corner.
pub fn squircle_commands(size: f32) -> String {
    let a = size * 0.3;
    let b = size - a;
    let s = size;
    format!(
        "M{a:.1} 0 H{b:.1} Q{s:.1} 0 {s:.1} {a:.1} V{b:.1} Q{s:.1} {s:.1} {b:.1} {s:.1} H{a:.1} Q0 {s:.1} 0 {b:.1} V{a:.1} Q0 0 {a:.1} 0 Z"
    )
}

pub fn circle_commands(size: f32) -> String {
    let r = size / 2.0;
    format!("M{s:.1} {r:.1} A{r:.1} {r:.1} 0 1 1 0 {r:.1} A{r:.1} {r:.1} 0 1 1 {s:.1} {r:.1} Z", s = size)
}

/// Path commands for `kind` in the shared 100 × 100 viewbox.
pub fn shape_commands(kind: ShapeKind) -> String {
    match (kind, kind.scallop()) {
        (_, Some((lobes, depth))) => scallop_commands(VIEW, lobes, depth),
        (ShapeKind::Squircle, None) => squircle_commands(VIEW),
        _ => circle_commands(VIEW),
    }
}

/// A wavy-progress preset: amplitude and wavelength in design px (§4.3: 4–7, 26–40).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WavePreset {
    pub amplitude: f32,
    pub wavelength: f32,
    pub stroke: f32,
}

impl WavePreset {
    /// Hero progress (Home, Movie, Show).
    pub const LG: Self = Self { amplitude: 6.0, wavelength: 40.0, stroke: 7.0 };
    /// Cards and big live games.
    pub const MD: Self = Self { amplitude: 5.0, wavelength: 32.0, stroke: 6.0 };
    /// Posters, rows, thumbnails.
    pub const SM: Self = Self { amplitude: 4.0, wavelength: 26.0, stroke: 5.0 };

    /// Viewbox height: the swing plus room for the stroke.
    pub fn height(self) -> f32 {
        2.0 * self.amplitude + self.stroke + 2.0
    }
}

/// How long the shared wave is: Slint clips it to `fraction × width`, so one string per
/// preset covers every progress value and every width up to this.
pub const WAVE_LEN: f32 = 2000.0;

/// A sine from x 0 to `len`, centred in the preset's height, sampled every 4 px like the boards.
pub fn wave_commands(p: WavePreset, len: f32) -> String {
    let mid = p.height() / 2.0;
    let k = std::f32::consts::TAU / p.wavelength;
    let steps = (len / 4.0).ceil() as usize;
    let mut out = String::with_capacity(steps * 13);
    for i in 0..=steps {
        let x = (i as f32 * 4.0).min(len);
        push_pt(&mut out, if i == 0 { 'M' } else { 'L' }, x, mid + p.amplitude * (k * x).sin());
    }
    out
}

/// Wavy ring (Leaf on Home): `r + amplitude·sin(lobes·θ)` from 12 o'clock clockwise to
/// `fraction` of a turn, in a `size` viewbox. Empty for a zero fraction.
pub fn wave_ring_commands(size: f32, radius: f32, amplitude: f32, lobes: u32, fraction: f32) -> String {
    let f = fraction.clamp(0.0, 1.0);
    let n = (360.0 * f).round() as usize;
    if n == 0 {
        return String::new();
    }
    let c = size / 2.0;
    let mut out = String::with_capacity((n + 1) * 13);
    for i in 0..=n {
        let a = (i as f32).to_radians();
        let r = radius + amplitude * (lobes as f32 * a).sin();
        let t = a - std::f32::consts::FRAC_PI_2; // start at 12 o'clock
        push_pt(&mut out, if i == 0 { 'M' } else { 'L' }, c + r * t.cos(), c + r * t.sin());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(cmds: &str) -> Vec<(f32, f32)> {
        cmds.split(['M', 'L'])
            .filter_map(|p| {
                let mut it = p.trim().trim_end_matches('Z').split_whitespace().map(|v| v.parse::<f32>().ok());
                Some((it.next()??, it.next()??))
            })
            .collect()
    }

    fn radius_range(cmds: &str) -> (f32, f32) {
        let c = VIEW / 2.0;
        points(cmds).iter().map(|(x, y)| ((x - c).hypot(y - c))).fold((f32::MAX, 0.0), |(lo, hi), r| (lo.min(r), hi.max(r)))
    }

    #[test]
    fn scallops_match_board_depths() {
        // Depth d swings the edge between R − 2d and R (boards: clover 54 px → 14..27).
        for (kind, depth) in [(ShapeKind::Cookie, 5.0), (ShapeKind::Clover, 12.0), (ShapeKind::Flower, 9.0), (ShapeKind::Sunny, 2.5)] {
            let (lo, hi) = radius_range(&shape_commands(kind));
            assert!((hi - 50.0).abs() < 0.15, "{kind:?} max {hi}");
            assert!((lo - (50.0 - 2.0 * depth)).abs() < 0.15, "{kind:?} min {lo}");
        }
    }

    #[test]
    fn scallop_starts_right_and_closes() {
        let c = shape_commands(ShapeKind::Cookie);
        assert!(c.starts_with("M100.0 50.0"));
        assert!(c.ends_with('Z'));
        assert_eq!(points(&c).len(), 361);
    }

    #[test]
    fn squircle_matches_board_at_84() {
        assert_eq!(
            squircle_commands(84.0),
            "M25.2 0 H58.8 Q84.0 0 84.0 25.2 V58.8 Q84.0 84.0 58.8 84.0 H25.2 Q0 84.0 0 58.8 V25.2 Q0 0 25.2 0 Z"
        );
    }

    #[test]
    fn list_order_repeats() {
        assert_eq!(ShapeKind::for_index(0), ShapeKind::Squircle);
        assert_eq!(ShapeKind::for_index(5), ShapeKind::Sunny);
        assert_eq!(ShapeKind::for_index(6), ShapeKind::Squircle);
    }

    #[test]
    fn wave_spans_and_stays_in_bounds() {
        let p = WavePreset::LG;
        let pts = points(&wave_commands(p, 860.0));
        assert_eq!(pts.first().unwrap().0, 0.0);
        assert_eq!(pts.last().unwrap().0, 860.0);
        let h = p.height();
        assert!(pts.iter().all(|&(_, y)| y >= p.stroke / 2.0 && y <= h - p.stroke / 2.0));
    }

    #[test]
    fn wave_ring_follows_fraction() {
        assert!(wave_ring_commands(220.0, 96.0, 4.0, 14, 0.0).is_empty());
        let half = points(&wave_ring_commands(220.0, 96.0, 4.0, 14, 0.5));
        assert_eq!(half.len(), 181);
        // Starts at 12 o'clock, ends at 6 o'clock.
        assert!((half[0].0 - 110.0).abs() < 0.1 && half[0].1 < 20.0);
        let end = half.last().unwrap();
        assert!((end.0 - 110.0).abs() < 0.2 && end.1 > 200.0);
    }
}
