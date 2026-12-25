//! Keeping the focused item in view.

/// Keep `sel` in a window of `rows` (of `n`, all the same height) starting at `first`.
pub fn keep_visible(first: usize, sel: usize, n: usize, rows: usize) -> usize {
    let first = if sel < first { sel } else if sel >= first + rows { sel + 1 - rows } else { first };
    first.min(n.saturating_sub(rows))
}

/// A list of rows with their own heights, between y `top` and `bottom` with `gap` between rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub top: f32,
    pub bottom: f32,
    pub gap: f32,
}

impl Window {
    /// Y of every row with `first` at the top; rows above it sit above the window (so ▲ still
    /// reaches them and scrolls back).
    pub fn layout(self, heights: &[f32], first: usize) -> Vec<f32> {
        let mut ys = vec![0.0; heights.len()];
        let mut y = self.top;
        for i in first..heights.len() {
            ys[i] = y;
            y += heights[i] + self.gap;
        }
        let mut y = self.top;
        for i in (0..first.min(heights.len())).rev() {
            y -= heights[i] + self.gap;
            ys[i] = y;
        }
        ys
    }

    /// The first row in view that keeps row `idx` fully on screen (plus a heading right above it;
    /// back to the top when only headings sit above).
    pub fn keep_visible(self, heights: &[f32], focusable: &[bool], first: usize, idx: usize) -> usize {
        let fits =
            |f: usize| self.top + heights[f..=idx].iter().map(|h| h + self.gap).sum::<f32>() - self.gap <= self.bottom;
        let mut f = first.min(idx);
        while f < idx && !fits(f) {
            f += 1;
        }
        if f == idx && idx > 0 && !focusable[idx - 1] && fits(idx - 1) {
            f = idx - 1;
        }
        if focusable[..f].iter().all(|x| !x) && fits(0) {
            f = 0;
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_moves_no_further_than_needed() {
        assert_eq!([0, 3, 4, 9].map(|sel| keep_visible(0, sel, 10, 4)), [0, 0, 1, 6]);
        assert_eq!((keep_visible(5, 6, 10, 4), keep_visible(5, 2, 10, 4)), (5, 2));
        // The list got shorter.
        assert_eq!((keep_visible(6, 6, 7, 4), keep_visible(3, 0, 2, 4)), (3, 0));
    }

    #[test]
    fn rows_scroll_to_keep_focus_in_view() {
        let w = Window { top: 236.0, bottom: 1040.0, gap: 12.0 };
        // A heading then 20 rows of 88.
        let mut h = vec![48.0];
        h.extend(vec![88.0; 20]);
        let mut f = vec![false];
        f.extend(vec![true; 20]);
        // Row 1 (under the heading) keeps the heading in view.
        assert_eq!(w.keep_visible(&h, &f, 0, 1), 0);
        // Row 8 doesn't fit from the top (236 + 60 + 8·100 − 12 = 1084 > 1040).
        assert_eq!(w.keep_visible(&h, &f, 0, 7), 0);
        let first = w.keep_visible(&h, &f, 0, 8);
        assert!(first >= 1);
        let ys = w.layout(&h, first);
        assert!(ys[8] + 88.0 <= w.bottom);
        assert!(ys[first] == w.top);
        // Back up to row 1: the heading comes back too.
        assert_eq!(w.keep_visible(&h, &f, first, 1), 0);
        // Rows above the window sit above it.
        assert!(w.layout(&h, 3)[2] < w.top);
    }
}
