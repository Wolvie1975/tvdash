//! Keeping the focused item in view.

/// Keep `sel` in a window of `rows` (of `n`, all the same height) starting at `first`.
pub fn keep_visible(first: usize, sel: usize, n: usize, rows: usize) -> usize {
    let first = if sel < first { sel } else if sel >= first + rows { sel + 1 - rows } else { first };
    first.min(n.saturating_sub(rows))
}

/// The wheel over a list or grid of `items` (`per_row` across, `rows` in view): scroll by `delta`
/// rows, and take the focused item along so it stays in view. Returns the first row and the item.
///
/// Kept from the GNOME dashboard for the shared lists and grids (unified base, step 6).
#[allow(dead_code)]
pub fn wheel(
    first: usize, delta: i32, items: usize, per_row: usize, rows: usize, focused: Option<usize>,
) -> (usize, Option<usize>) {
    let last = items.div_ceil(per_row).saturating_sub(rows);
    let first = first.saturating_add_signed(delta as isize).min(last);
    let focused = focused.filter(|i| *i < items).map(|i| {
        let row = (i / per_row).clamp(first, first + rows - 1);
        (row * per_row + i % per_row).min(items - 1)
    });
    (first, focused)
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
    fn the_wheel_takes_the_focused_item_along() {
        // 12 items, 5 across: 3 rows, 2 in view.
        assert_eq!(wheel(0, 1, 12, 5, 2, Some(3)), (1, Some(8)));
        assert_eq!(wheel(1, 1, 12, 5, 2, Some(8)), (1, Some(8))); // the end
        assert_eq!(wheel(1, -1, 12, 5, 2, Some(11)), (0, Some(6)));
        assert_eq!(wheel(0, -1, 12, 5, 2, None), (0, None));
        // The last row is short.
        assert_eq!(wheel(0, 2, 12, 5, 1, Some(4)), (2, Some(11)));
        assert_eq!(wheel(0, 1, 0, 5, 2, Some(0)), (0, None));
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
