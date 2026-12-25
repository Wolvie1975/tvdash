//! Moving by rows, for pages whose rows go in a fixed order: the nearest-target search
//! (`focus::next`) would jump between them by distance.

use crate::focus::Dir;

/// Targets that belong together: one row, or a grid of rows of `cols`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Group {
    pub first: usize,
    pub len: usize,
    pub cols: usize,
    /// Where ▲ ▼ enter it.
    pub entry: usize,
}

impl Group {
    pub fn row(first: usize, len: usize, entry: usize) -> Self {
        Self { first, len, cols: len.max(1), entry }
    }

    fn has(&self, i: usize) -> bool {
        (self.first..self.first + self.len).contains(&i)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    To(usize),
    /// At the end of a row, or at the top.
    End,
    /// ▼ from the lowest row.
    Below,
}

/// `groups` go from top to bottom; empty ones are skipped.
pub fn go(groups: &[Group], i: usize, dir: Dir) -> Go {
    let Some(at) = groups.iter().position(|g| g.has(i)) else { return Go::End };
    let g = groups[at];
    let k = i - g.first;
    let enter = |g: Option<&Group>| g.map(|g| Go::To(g.entry.clamp(g.first, g.first + g.len - 1)));
    match dir {
        Dir::Left if k % g.cols > 0 => Go::To(i - 1),
        Dir::Right if k % g.cols + 1 < g.cols && k + 1 < g.len => Go::To(i + 1),
        Dir::Left | Dir::Right => Go::End,
        Dir::Up if k >= g.cols => Go::To(i - g.cols),
        Dir::Up => enter(groups[..at].iter().rev().find(|g| g.len > 0)).unwrap_or(Go::End),
        // A shorter last row: its last poster.
        Dir::Down if k / g.cols < (g.len - 1) / g.cols => Go::To((i + g.cols).min(g.first + g.len - 1)),
        Dir::Down => enter(groups[at + 1..].iter().find(|g| g.len > 0)).unwrap_or(Go::Below),
    }
}

/// The step nearest to `step` that shows item `i` of a list with room for `fit`.
pub fn step_for(step: usize, i: usize, fit: usize) -> usize {
    step.clamp((i + 1).saturating_sub(fit), i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_go_in_order_and_skip_empty_ones() {
        // Tabs 0–2, no buttons, chips 3–5 (selected 4), a grid of 7 posters in rows of 3.
        let g = [
            Group::row(0, 3, 1),
            Group::row(3, 0, 3),
            Group::row(3, 3, 4),
            Group { first: 6, len: 7, cols: 3, entry: 8 },
        ];
        assert_eq!(go(&g, 0, Dir::Up), Go::End);
        assert_eq!(go(&g, 0, Dir::Down), Go::To(4));
        assert_eq!(go(&g, 5, Dir::Up), Go::To(1));
        assert_eq!(go(&g, 3, Dir::Down), Go::To(8));
        assert_eq!((go(&g, 6, Dir::Left), go(&g, 8, Dir::Right), go(&g, 6, Dir::Right)), (Go::End, Go::End, Go::To(7)));
        assert_eq!((go(&g, 8, Dir::Down), go(&g, 11, Dir::Down), go(&g, 12, Dir::Down)), (Go::To(11), Go::To(12), Go::Below));
        assert_eq!((go(&g, 12, Dir::Up), go(&g, 7, Dir::Up)), (Go::To(9), Go::To(4)));
    }
}
