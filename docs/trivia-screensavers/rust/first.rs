//! "Which came first?": picking a fair pair and the words for the answer. Pure logic, no UI.

pub const ASK_SECS: u32 = 15;
pub const ANSWER_SECS: u32 = 12;
pub const ROUND_SECS: u32 = ASK_SECS + ANSWER_SECS;
/// Pairs further apart than this are too easy; the same year can't be answered.
pub const MAX_GAP: u32 = 25;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Film {
    pub id: String,
    pub title: String,
    pub year: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    pub revealed: bool,
    /// 0.0..=1.0 of the countdown ring, full at the start.
    pub ring: f32,
    pub next_in: u32,
}

pub fn stage(secs: u32) -> Stage {
    let s = secs % ROUND_SECS;
    if s >= ASK_SECS {
        return Stage { revealed: true, ring: 0.0, next_in: ROUND_SECS - s };
    }
    Stage { revealed: false, ring: 1.0 - s as f32 / ASK_SECS as f32, next_in: ASK_SECS - s }
}

/// The next fair pair from `pool`, starting the search at `seed` (any number; the round count
/// works). Skips ids in `recent`. Returns indices `(left, right)`; which side is older varies.
pub fn pick(pool: &[Film], seed: usize, recent: &[String]) -> Option<(usize, usize)> {
    let n = pool.len();
    if n < 2 {
        return None;
    }
    let ok = |f: &Film| f.year > 1900 && !recent.contains(&f.id);
    for k in 0..n {
        let a = (seed + k) % n;
        if !ok(&pool[a]) {
            continue;
        }
        for j in 1..n {
            let b = (a + j * 7 + seed) % n;
            if b == a || !ok(&pool[b]) {
                continue;
            }
            let gap = pool[a].year.abs_diff(pool[b].year);
            if (1..=MAX_GAP).contains(&gap) && pool[a].title != pool[b].title {
                return Some(if seed % 2 == 0 { (a, b) } else { (b, a) });
            }
        }
    }
    None
}

/// `"3 YEARS"` / `"1 YEAR"`; the line under it is always "apart".
pub fn gap_text(a: &Film, b: &Film) -> String {
    let g = a.year.abs_diff(b.year);
    format!("{g} {}", if g == 1 { "YEAR" } else { "YEARS" })
}

/// Heading on the answer screen: `"Alien came first"`.
pub fn answer_heading(a: &Film, b: &Film) -> String {
    let first = if a.year <= b.year { a } else { b };
    format!("{} came first", first.title)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(id: &str, t: &str, y: u32) -> Film {
        Film { id: id.into(), title: t.into(), year: y }
    }

    #[test]
    fn timeline() {
        assert_eq!(stage(0), Stage { revealed: false, ring: 1.0, next_in: 15 });
        assert!(stage(15).revealed);
        assert_eq!(stage(26).next_in, 1);
        assert_eq!(stage(27), stage(0));
    }

    #[test]
    fn never_the_same_year_or_too_far() {
        let pool = vec![f("1", "A", 2000), f("2", "B", 2000), f("3", "C", 1950)];
        assert_eq!(pick(&pool, 0, &[]), None);
        let pool = vec![f("1", "A", 2000), f("2", "B", 2000), f("3", "C", 2010)];
        let (l, r) = pick(&pool, 0, &[]).unwrap();
        assert_ne!(pool[l].year, pool[r].year);
    }

    #[test]
    fn skips_recent_and_unknown_years() {
        let pool = vec![f("1", "A", 2000), f("2", "B", 0), f("3", "C", 2003), f("4", "D", 2005)];
        let (l, r) = pick(&pool, 0, &["3".into()]).unwrap();
        let ids = [pool[l].id.as_str(), pool[r].id.as_str()];
        assert!(ids.contains(&"1") && ids.contains(&"4"));
    }

    #[test]
    fn sides_alternate() {
        let pool = vec![f("1", "A", 1990), f("2", "B", 1995)];
        assert_ne!(pick(&pool, 0, &[]), pick(&pool, 1, &[]));
    }

    #[test]
    fn words() {
        let (a, b) = (f("1", "Blade Runner", 1982), f("2", "Alien", 1979));
        assert_eq!(gap_text(&a, &b), "3 YEARS");
        assert_eq!(answer_heading(&a, &b), "Alien came first");
        assert_eq!(gap_text(&f("x", "X", 2000), &f("y", "Y", 2001)), "1 YEAR");
    }
}
