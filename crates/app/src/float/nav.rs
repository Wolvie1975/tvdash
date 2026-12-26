//! Float's poster grid and pills. Moving by rows is shared: `src/nav/rows.rs`.

use super::Target;
use crate::focus::Rect;
pub(super) use crate::nav::rows::{Go, Group, go, step_for};

/// Posters in rows that scroll one row at a time: two full rows, the third fades out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Grid {
    pub n: usize,
    pub cols: usize,
    pub pitch_x: f32,
}

pub(super) const GRID_Y: f32 = 252.0;
pub(super) const ROW_PITCH: f32 = 248.0;
pub(super) const POSTER_W: f32 = 152.0;
const POSTER_H: f32 = 228.0;
const FULL_ROWS: usize = 2;

impl Grid {
    /// Before scrolling.
    pub fn rect(self, i: usize) -> Rect {
        Rect {
            x: 110.0 + (i % self.cols) as f32 * self.pitch_x,
            y: GRID_Y + (i / self.cols) as f32 * ROW_PITCH,
            w: POSTER_W,
            h: POSTER_H,
        }
    }

    pub fn last_step(self) -> usize {
        self.n.div_ceil(self.cols).saturating_sub(FULL_ROWS)
    }

    /// The step nearest to `step` that shows poster `i` in full.
    pub fn step_for(self, step: usize, i: usize) -> usize {
        let row = i / self.cols;
        step.clamp((row + 1).saturating_sub(FULL_ROWS), row).min(self.last_step())
    }

    /// The posters on screen at `step`, with the row that fades out and the next one.
    pub fn window(self, step: usize) -> std::ops::Range<usize> {
        let end = ((step + FULL_ROWS + 2) * self.cols).min(self.n);
        (step * self.cols).min(end)..end
    }
}

/// Rough width of a pill: Slint sizes the real one to its label, focus only needs the order.
pub(super) fn pill_w(label: &str, px: f32, pad: f32) -> f32 {
    label.chars().count() as f32 * px * 0.55 + pad * 2.0
}

/// A row of pills starting at `x`.
pub(super) fn pills(ids: Vec<(String, f32)>, mut x: f32, y: f32, h: f32, gap: f32) -> Vec<Target> {
    ids.into_iter()
        .map(|(id, w)| {
            let t = Target { id, rect: Rect { x, y, w, h } };
            x += w + gap;
            t
        })
        .collect()
}

/// The same, ending at `right`.
pub(super) fn pills_to(ids: Vec<(String, f32)>, right: f32, y: f32, h: f32, gap: f32) -> Vec<Target> {
    let w: f32 = ids.iter().map(|(_, w)| w + gap).sum::<f32>() - gap;
    pills(ids, right - w, y, h, gap)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::focus::Dir;

    /// Every target can be reached from the first, nothing overlaps, and nothing is below y 842 once
    /// the page has scrolled to it.
    pub fn check(targets: &[Target], extra: impl Fn(usize, Dir) -> Option<usize>, groups: &[Group], y: impl Fn(usize) -> f32) {
        let mut seen = vec![false; targets.len()];
        let mut todo = vec![0];
        while let Some(i) = todo.pop() {
            if i >= targets.len() || std::mem::replace(&mut seen[i], true) {
                continue;
            }
            for dir in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                match (extra(i, dir), go(groups, i, dir)) {
                    (Some(to), _) | (None, Go::To(to)) => todo.push(to),
                    _ => {}
                }
            }
        }
        for (i, t) in targets.iter().enumerate() {
            assert!(seen[i], "{} can't be reached in {targets:?}", t.id);
            let r = t.rect;
            assert!(r.x >= 110.0 && r.x + r.w <= 1810.5, "{} sticks out: {r:?}", t.id);
            assert!(y(i) >= 50.0 && y(i) + r.h <= 842.0, "{} at y {}", t.id, y(i));
            for o in &targets[i + 1..] {
                let b = o.rect;
                let apart = r.x + r.w <= b.x || b.x + b.w <= r.x || r.y + r.h <= b.y || b.y + b.h <= r.y;
                assert!(apart, "{} overlaps {}: {r:?} {b:?}", t.id, o.id);
            }
        }
    }

    #[test]
    fn grids_show_the_focused_poster() {
        for n in 1..80 {
            let g = Grid { n, cols: 10, pitch_x: 172.0 };
            for i in 0..n {
                for from in 0..=g.last_step() {
                    let step = g.step_for(from, i);
                    let y = g.rect(i).y - step as f32 * ROW_PITCH;
                    assert!((GRID_Y..=500.0).contains(&y), "{i} of {n} from {from}: y {y}");
                    assert!(g.window(step).contains(&i));
                }
            }
        }
        let g = Grid { n: 60, cols: 10, pitch_x: 172.0 };
        // One row at a time, and no jump while it already shows.
        assert_eq!([5, 15, 25, 35].map(|i| g.step_for(0, i)), [0, 0, 1, 2]);
        assert_eq!((g.step_for(3, 35), g.step_for(3, 15), g.last_step()), (3, 1, 4));
        assert_eq!((g.window(0), g.window(4)), (0..40, 40..60));
    }
}
