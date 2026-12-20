//! "Common thread": find three films from the pool that share one thing, and the words for it.
//! Pure logic, no UI.

pub const HINT_SECS: u32 = 15;
pub const HINTS: u32 = 3;
pub const REVEAL_SECS: u32 = 18;
pub const ROUND_SECS: u32 = HINT_SECS * HINTS + REVEAL_SECS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    // order = preference: a shared star is the most fun, a shared year the least
    Actor,
    Director,
    Collection,
    Year,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Film {
    pub id: String,
    pub title: String,
    pub year: Option<u32>,
    /// Top-billed first; the list endpoint usually gives three.
    pub cast: Vec<String>,
    pub directors: Vec<String>,
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub kind: Kind,
    /// The shared name, year or collection.
    pub value: String,
    /// Three indices into the pool, oldest first.
    pub films: [usize; 3],
}

/// Best thread in `pool`, skipping any value in `recent` (values used tonight).
/// Prefers Actor > Director > Collection > Year; among equals, the value seen in the most films,
/// then the first found. Within a value, the three oldest films are used.
pub fn find(pool: &[Film], recent: &[String]) -> Option<Thread> {
    let mut best: Option<(Kind, usize, String, Vec<usize>)> = None;
    let mut consider = |kind: Kind, value: String, idx: Vec<usize>| {
        if idx.len() < 3 || recent.contains(&value) {
            return;
        }
        let better = match &best {
            None => true,
            Some((k, n, _, _)) => kind < *k || (kind == *k && idx.len() > *n),
        };
        if better {
            best = Some((kind, idx.len(), value, idx));
        }
    };
    let mut groups = |kind: Kind, key: &dyn Fn(&Film) -> Vec<String>| {
        let mut seen: Vec<(String, Vec<usize>)> = Vec::new();
        for (i, f) in pool.iter().enumerate() {
            for v in key(f) {
                match seen.iter_mut().find(|(x, _)| *x == v) {
                    Some((_, list)) => list.push(i),
                    None => seen.push((v, vec![i])),
                }
            }
        }
        for (v, idx) in seen {
            consider(kind, v, idx);
        }
    };
    groups(Kind::Actor, &|f| f.cast.iter().take(3).cloned().collect());
    groups(Kind::Director, &|f| f.directors.clone());
    groups(Kind::Collection, &|f| f.collections.clone());
    groups(Kind::Year, &|f| f.year.map(|y| y.to_string()).into_iter().collect());
    let (kind, _, value, mut idx) = best?;
    idx.sort_by_key(|&i| (pool[i].year.unwrap_or(9999), i));
    Some(Thread { kind, value, films: [idx[0], idx[1], idx[2]] })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    /// Hints shown, 1..=3 (hint 1 shows at the start).
    pub hints: u32,
    pub revealed: bool,
    pub next_in: u32,
}

pub fn stage(secs: u32) -> Stage {
    let s = secs % ROUND_SECS;
    if s >= HINT_SECS * HINTS {
        return Stage { hints: HINTS, revealed: true, next_in: ROUND_SECS - s };
    }
    Stage { hints: s / HINT_SECS + 1, revealed: false, next_in: HINT_SECS - s % HINT_SECS }
}

/// The three hints, vaguest first.
pub fn hints(t: &Thread) -> [String; 3] {
    match t.kind {
        Kind::Actor => ["It’s a person".into(), "It’s someone in front of the camera".into(), format!("Their initials are {}", initials(&t.value))],
        Kind::Director => ["It’s a person".into(), "It’s someone behind the camera".into(), format!("Their initials are {}", initials(&t.value))],
        Kind::Collection => ["It isn’t a person".into(), "They belong together on a shelf".into(), format!("It starts with “{}”", t.value.chars().next().unwrap_or('?'))],
        Kind::Year => ["It isn’t a person".into(), "Look at the calendar".into(), format!("It was the {}s", t.value.get(..3).unwrap_or("?").to_owned() + "0")],
    }
}

/// The answer line: `"All three star Oscar Isaac"`.
pub fn answer(t: &Thread) -> String {
    match t.kind {
        Kind::Actor => format!("All three star {}", t.value),
        Kind::Director => format!("All three were directed by {}", t.value),
        Kind::Collection => format!("All three are in {}", t.value),
        Kind::Year => format!("All three came out in {}", t.value),
    }
}

fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).map(|c| format!("{c}.")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn film(id: &str, y: u32, cast: &[&str], dir: &[&str], coll: &[&str]) -> Film {
        Film {
            id: id.into(),
            title: format!("T{id}"),
            year: Some(y),
            cast: cast.iter().map(|s| s.to_string()).collect(),
            directors: dir.iter().map(|s| s.to_string()).collect(),
            collections: coll.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn prefers_an_actor_and_orders_by_year() {
        let pool = vec![
            film("1", 2021, &["Oscar Isaac"], &["D1"], &[]),
            film("2", 2014, &["Oscar Isaac"], &["D1"], &[]),
            film("3", 2013, &["Oscar Isaac"], &["D1"], &[]),
        ];
        let t = find(&pool, &[]).unwrap();
        assert_eq!((t.kind, t.value.as_str(), t.films), (Kind::Actor, "Oscar Isaac", [2, 1, 0]));
        assert_eq!(answer(&t), "All three star Oscar Isaac");
        assert_eq!(hints(&t)[2], "Their initials are O. I.");
    }

    #[test]
    fn falls_back_to_director_collection_then_year() {
        let p = vec![film("1", 2001, &["A"], &["Nolan"], &["Set"]), film("2", 2001, &["B"], &["Nolan"], &["Set"]), film("3", 2001, &["C"], &["Nolan"], &["Set"])];
        assert_eq!(find(&p, &[]).unwrap().kind, Kind::Director);
        assert_eq!(find(&p, &["Nolan".into()]).unwrap().kind, Kind::Collection);
        let t = find(&p, &["Nolan".into(), "Set".into()]).unwrap();
        assert_eq!((t.kind, answer(&t)), (Kind::Year, "All three came out in 2001".to_owned()));
        assert_eq!(hints(&t)[2], "It was the 2000s");
    }

    #[test]
    fn only_the_top_three_billed_count() {
        let p = vec![film("1", 2000, &["A", "B", "C", "Extra"], &[], &[]), film("2", 2001, &["D", "E", "F", "Extra"], &[], &[]), film("3", 2002, &["G", "H", "I", "Extra"], &[], &[])];
        assert!(find(&p, &[]).is_none() || find(&p, &[]).unwrap().kind == Kind::Year);
    }

    #[test]
    fn none_when_nothing_is_shared() {
        let p = vec![film("1", 2000, &["A"], &["X"], &[]), film("2", 2001, &["B"], &["Y"], &[]), film("3", 2002, &["C"], &["Z"], &[])];
        assert!(find(&p, &[]).is_none());
    }

    #[test]
    fn timeline() {
        assert_eq!(stage(0), Stage { hints: 1, revealed: false, next_in: 15 });
        assert_eq!(stage(31).hints, 3);
        assert!(stage(45).revealed);
        assert_eq!(stage(ROUND_SECS), stage(0));
    }
}
