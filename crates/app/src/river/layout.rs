//! Pure Rust layout maths for the River horizontal timeline UI.
//!
//! No Slint dependency: positions, alternating above/below label sides,
//! viewport filtering, snap-to-nearest, and the Information temperature curve
//! are all computed here and unit-tested directly.

/// Canonical 1920×1080 logical dimensions.
pub const VIEW_W: f32 = 1920.0;
pub const NOW_X: f32 = 325.0;
pub const VIEW_MARGIN: f32 = 200.0;
pub const MIN_SAME_SIDE_GAP: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    None,
}

/// Input specification for one item laid out along a river line.
#[derive(Debug, Clone)]
pub struct LayoutInput {
    pub x: f32,
    pub kicker_len: usize,
    pub title_len: usize,
    pub sub_len: usize,
    pub has_poster: bool,
    /// Fixed side override (e.g. weather advisory always Above, gate pills None).
    pub force_side: Option<Side>,
}

/// Output placement for one item on a river line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub x: f32,
    pub side: Side,
    pub width: f32,
}

/// Estimate the rendered width of a node's label block (px at 1920×1080).
pub fn estimate_label_width(kicker_len: usize, title_len: usize, sub_len: usize, has_poster: bool) -> f32 {
    let text_w = (title_len as f32 * 11.5)
        .max(kicker_len as f32 * 9.5)
        .max(sub_len as f32 * 8.0)
        .clamp(60.0, 220.0);
    let poster_w = if has_poster { 54.0 } else { 0.0 };
    (text_w + poster_w).min(240.0)
}

/// Assign alternating `Above`/`Below` sides and push `x` rightward whenever two
/// labels on the same side would violate `MIN_SAME_SIDE_GAP`.
pub fn place_nodes(items: &[LayoutInput]) -> Vec<Placed> {
    let mut out = Vec::with_capacity(items.len());
    let mut last_above_end: f32 = f32::NEG_INFINITY;
    let mut last_below_end: f32 = f32::NEG_INFINITY;
    let mut toggle = false; // false -> Above, true -> Below

    for item in items {
        let width = estimate_label_width(item.kicker_len, item.title_len, item.sub_len, item.has_poster);
        let half = width * 0.5;
        let side = match item.force_side {
            Some(s) => s,
            None => {
                let s = if toggle { Side::Below } else { Side::Above };
                toggle = !toggle;
                s
            }
        };

        let mut x = item.x;
        match side {
            Side::Above => {
                let min_x = last_above_end + MIN_SAME_SIDE_GAP + half;
                if x < min_x {
                    x = min_x;
                }
                last_above_end = x + half;
            }
            Side::Below => {
                let min_x = last_below_end + MIN_SAME_SIDE_GAP + half;
                if x < min_x {
                    x = min_x;
                }
                last_below_end = x + half;
            }
            Side::None => {}
        }

        out.push(Placed { x, side, width });
    }
    out
}

/// List-page offset so the focused node lands right on the Now point (`x = NOW_X`).
pub fn offset_for_focus(node_x: f32, now_x: f32) -> f32 {
    node_x - now_x
}

/// Detail-page offset (Movie, Show, Collection): keep the line fixed unless the
/// focused node would leave the visible window `[pad, VIEW_W - pad]`.
pub fn detail_scroll_offset(node_x: f32, cur_offset: f32, view_w: f32, pad: f32) -> f32 {
    let screen_x = node_x - cur_offset;
    if screen_x < pad {
        (node_x - pad).max(0.0)
    } else if screen_x > view_w - pad {
        node_x - (view_w - pad)
    } else {
        cur_offset
    }
}

/// True when a node at `x` in line space is inside the viewport (plus `VIEW_MARGIN`).
pub fn is_visible(node_x: f32, offset: f32) -> bool {
    let sx = node_x - offset;
    sx >= -VIEW_MARGIN && sx <= VIEW_W + VIEW_MARGIN
}

/// Find the index of the node whose `x` is closest to `line_x` (for drag-scrub snap).
pub fn nearest_index(xs: &[f32], line_x: f32) -> Option<usize> {
    xs.iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| ((*a - line_x).abs()).total_cmp(&((*b - line_x).abs())))
        .map(|(i, _)| i)
}

/// Map a temperature onto a Y coordinate between `bottom_y` (coldest) and `top_y` (warmest).
pub fn temp_curve_y(temp: f64, min_t: f64, max_t: f64, top_y: f32, bottom_y: f32) -> f32 {
    let span = (max_t - min_t).max(1.0);
    let frac = ((temp - min_t) / span).clamp(0.0, 1.0) as f32;
    bottom_y - frac * (bottom_y - top_y)
}

/// Build a smooth Catmull-Rom → cubic Bézier SVG path string from `(x, y)` points.
pub fn catmull_rom_svg(points: &[(f32, f32)]) -> String {
    if points.len() < 2 {
        return String::new();
    }
    let mut d = format!("M {:.1} {:.1}", points[0].0, points[0].1);
    for i in 0..points.len() - 1 {
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < points.len() { points[i + 2] } else { p2 };
        let c1x = p1.0 + (p2.0 - p0.0) / 6.0;
        let c1y = p1.1 + (p2.1 - p0.1) / 6.0;
        let c2x = p2.0 - (p3.0 - p1.0) / 6.0;
        let c2y = p2.1 - (p3.1 - p1.1) / 6.0;
        d.push_str(&format!(" C {:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", c1x, c1y, c2x, c2y, p2.0, p2.1));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inp(x: f32, title_len: usize) -> LayoutInput {
        LayoutInput { x, kicker_len: 4, title_len, sub_len: 6, has_poster: false, force_side: None }
    }

    #[test]
    fn alternates_sides_and_prevents_same_side_overlap() {
        let items = vec![inp(100.0, 12), inp(140.0, 12), inp(180.0, 12), inp(220.0, 12)];
        let placed = place_nodes(&items);
        assert_eq!(placed[0].side, Side::Above);
        assert_eq!(placed[1].side, Side::Below);
        assert_eq!(placed[2].side, Side::Above);
        assert_eq!(placed[3].side, Side::Below);

        let gap_above = (placed[2].x - placed[2].width * 0.5) - (placed[0].x + placed[0].width * 0.5);
        let gap_below = (placed[3].x - placed[3].width * 0.5) - (placed[1].x + placed[1].width * 0.5);
        assert!(gap_above >= MIN_SAME_SIDE_GAP - 0.01, "above gap {gap_above}");
        assert!(gap_below >= MIN_SAME_SIDE_GAP - 0.01, "below gap {gap_below}");
    }

    #[test]
    fn respects_forced_side_and_poster_width() {
        let mut a = inp(300.0, 10);
        a.force_side = Some(Side::None);
        let mut b = inp(320.0, 10);
        b.has_poster = true;
        b.force_side = Some(Side::Above);
        let placed = place_nodes(&[a, b]);
        assert_eq!(placed[0].side, Side::None);
        assert_eq!(placed[1].side, Side::Above);
        assert!(placed[1].width > estimate_label_width(4, 10, 6, false));
    }

    #[test]
    fn offsets_visibility_and_snap() {
        assert_eq!(offset_for_focus(825.0, NOW_X), 500.0);
        assert_eq!(detail_scroll_offset(500.0, 0.0, VIEW_W, 120.0), 0.0);
        assert_eq!(detail_scroll_offset(1900.0, 0.0, VIEW_W, 120.0), 100.0);
        assert_eq!(detail_scroll_offset(50.0, 200.0, VIEW_W, 120.0), 0.0);

        assert!(is_visible(500.0, 500.0));
        assert!(!is_visible(-300.0, 0.0));
        assert!(!is_visible(2200.0, 0.0));

        assert_eq!(nearest_index(&[100.0, 325.0, 600.0], 340.0), Some(1));
        assert_eq!(nearest_index(&[], 0.0), None);
    }

    #[test]
    fn temp_curve_and_svg_path() {
        assert!((temp_curve_y(70.0, 30.0, 70.0, 560.0, 760.0) - 560.0).abs() < 0.01);
        assert!((temp_curve_y(30.0, 30.0, 70.0, 560.0, 760.0) - 760.0).abs() < 0.01);
        let svg = catmull_rom_svg(&[(0.0, 700.0), (200.0, 650.0), (400.0, 680.0)]);
        assert!(svg.starts_with("M 0.0 700.0 C ") && svg.matches(" C ").count() == 2);
        assert!(catmull_rom_svg(&[(0.0, 0.0)]).is_empty());
    }
}
