//! A collection's movies by decade: the decades to jump to, and rows of posters under headings.

/// Decades with movies in them, in order: (decade start, count, index of the first item).
pub fn decades(years: &[Option<u32>]) -> Vec<(u32, usize, usize)> {
    let mut out: Vec<(u32, usize, usize)> = Vec::new();
    for (i, y) in years.iter().enumerate() {
        let Some(y) = y else { continue };
        let d = y / 10 * 10;
        match out.iter_mut().find(|(dd, ..)| *dd == d) {
            Some(e) => e.1 += 1,
            None => out.push((d, 1, i)),
        }
    }
    out.sort_by_key(|e| e.0);
    out
}

/// A heading (`label` set) or a row of `count` posters from `start`. `y` is its top.
///
/// Kept from the GNOME dashboard for the shared Collection page (unified base, step 6).
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub start: usize,
    pub count: usize,
    pub y: f32,
    pub h: f32,
}

/// Movies in release order grouped by decade, `per_row` to a row. No year → "Other".
#[allow(dead_code)]
pub fn rows(years: &[Option<u32>], per_row: usize, head_h: f32, row_h: f32) -> Vec<Row> {
    let decade = |i: usize| years[i].map(|y| y / 10 * 10);
    let (mut out, mut y, mut i) = (Vec::new(), 0.0, 0);
    while i < years.len() {
        let d = decade(i);
        let label = d.map_or_else(|| "Other".to_string(), |d| format!("{d}s"));
        out.push(Row { label, start: i, count: 0, y, h: head_h });
        y += head_h;
        let end = (i..years.len()).find(|&j| decade(j) != d).unwrap_or(years.len());
        while i < end {
            let count = (end - i).min(per_row);
            out.push(Row { label: String::new(), start: i, count, y, h: row_h });
            y += row_h;
            i += count;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::scroll::Window;

    #[test]
    fn decades_count_and_point_at_first_movie() {
        let years = [Some(1962), Some(1963), None, Some(1971), Some(1965), Some(2021)];
        assert_eq!(decades(&years), vec![(1960, 3, 0), (1970, 1, 3), (2020, 1, 5)]);
        assert!(decades(&[]).is_empty());
    }

    #[test]
    fn movies_sit_under_their_decade() {
        let years = [Some(1979), Some(1986), Some(1992), Some(1997), Some(2024), Some(2025), None];
        let rows = rows(&years, 4, 44.0, 232.0);
        let shape: Vec<(&str, usize, usize)> = rows.iter().map(|r| (r.label.as_str(), r.start, r.count)).collect();
        assert_eq!(shape, [
            ("1970s", 0, 0), ("", 0, 1),
            ("1980s", 1, 0), ("", 1, 1),
            ("1990s", 2, 0), ("", 2, 2),
            ("2020s", 4, 0), ("", 4, 2),
            ("Other", 6, 0), ("", 6, 1),
        ]);
        assert_eq!(rows[7].y, 4.0 * 44.0 + 3.0 * 232.0);

        // Focus on the 2020s scrolls so they fit; back up at the 1970s their heading shows.
        let w = Window { top: 104.0, bottom: 1028.0, gap: 0.0 };
        let h: Vec<f32> = rows.iter().map(|r| r.h).collect();
        let focusable: Vec<bool> = rows.iter().map(|r| r.count > 0).collect();
        let first = w.keep_visible(&h, &focusable, 0, 7);
        assert!(first > 0 && w.layout(&h, first)[7] + 232.0 <= w.bottom);
        assert_eq!(w.keep_visible(&h, &focusable, first, 1), 0);
    }

    #[test]
    fn a_long_decade_wraps() {
        let rows = rows(&[Some(1990); 6], 4, 44.0, 232.0);
        assert_eq!(rows.iter().map(|r| (r.start, r.count)).collect::<Vec<_>>(), [(0, 0), (0, 4), (4, 2)]);
    }
}
