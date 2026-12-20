//! "Redacted": which words of a plot summary are blacked out, and when each bar lifts.
//! Pure logic, no UI.

pub const LIFT_SECS: u32 = 10;
pub const REVEAL_SECS: u32 = 20;
/// Most bars lifted before the reveal (the title never lifts early).
pub const MAX_LIFTS: usize = 4;
/// Summaries are cut to about this many characters, at a sentence end.
pub const MAX_CHARS: usize = 420;
pub const MIN_CHARS: usize = 120;

const STOP: [&str; 12] = ["the", "a", "an", "of", "and", "in", "on", "to", "at", "for", "with", "part"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Plain text, shown as it is.
    Text(String),
    /// A hidden word. `group` says which lift uncovers it; `title` words lift only at the reveal.
    Bar { word: String, group: usize, title: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub pieces: Vec<Piece>,
    /// Lift groups other than the title, in the order they lift.
    pub groups: usize,
}

fn norm(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

/// Cut to `MAX_CHARS` at the last sentence end before it (or the last space).
pub fn trim_summary(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= MAX_CHARS {
        return s.to_owned();
    }
    let cut: String = s.chars().take(MAX_CHARS).collect();
    if let Some(i) = cut.rfind(|c| c == '.' || c == '!' || c == '?') {
        if i > MIN_CHARS {
            return cut[..=i].to_owned();
        }
    }
    let i = cut.rfind(' ').unwrap_or(cut.len());
    format!("{}…", cut[..i].trim_end_matches(|c: char| c == ',' || c == ';'))
}

/// Build the case file. `names` are people (cast, characters, director), in billing order;
/// each name's words share one group. Title words are hidden but lift only at the reveal.
/// `None` when the summary is unusable (too short, or nothing to hide).
pub fn build(summary: &str, title: &str, names: &[String]) -> Option<File> {
    let text = trim_summary(summary);
    if text.chars().count() < MIN_CHARS {
        return None;
    }
    let title_words: Vec<String> = title
        .split_whitespace()
        .map(norm)
        .filter(|w| w.chars().count() >= 3 && !STOP.contains(&w.as_str()))
        .collect();
    // word -> group, first name in billing order wins
    let mut name_words: Vec<(String, usize)> = Vec::new();
    for (g, n) in names.iter().enumerate() {
        for w in n.split_whitespace().map(norm).filter(|w| w.chars().count() >= 2) {
            if !name_words.iter().any(|(x, _)| *x == w) && !title_words.contains(&w) {
                name_words.push((w, g));
            }
        }
    }
    let mut pieces = Vec::new();
    let mut buf = String::new();
    // groups are renumbered in order of first appearance in the text
    let mut seen: Vec<usize> = Vec::new();
    for tok in text.split_inclusive(' ') {
        let core = norm(tok);
        let is_title = title_words.contains(&core);
        let name_g = name_words.iter().find(|(w, _)| *w == core).map(|(_, g)| *g);
        if !(is_title || name_g.is_some()) || core.is_empty() {
            buf.push_str(tok);
            continue;
        }
        // keep punctuation outside the bar
        let start = tok.find(|c: char| c.is_alphanumeric()).unwrap_or(0);
        let end = tok.rfind(|c: char| c.is_alphanumeric()).map(|i| i + tok[i..].chars().next().unwrap().len_utf8()).unwrap_or(tok.len());
        buf.push_str(&tok[..start]);
        if !buf.is_empty() {
            pieces.push(Piece::Text(std::mem::take(&mut buf)));
        }
        let group = if is_title {
            usize::MAX
        } else {
            let g = name_g.unwrap();
            match seen.iter().position(|x| *x == g) {
                Some(i) => i,
                None => {
                    seen.push(g);
                    seen.len() - 1
                }
            }
        };
        pieces.push(Piece::Bar { word: tok[start..end].to_owned(), group, title: is_title });
        buf.push_str(&tok[end..]);
    }
    if !buf.is_empty() {
        pieces.push(Piece::Text(buf));
    }
    let bars = pieces.iter().filter(|p| matches!(p, Piece::Bar { .. })).count();
    if bars < 2 {
        return None;
    }
    Some(File { pieces, groups: seen.len() })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    /// Name groups uncovered so far (0..=MAX_LIFTS).
    pub lifted: usize,
    /// Evidence cards shown: 2 = year + genre, 3 = + length, 4 = + rating.
    pub evidence: u32,
    pub revealed: bool,
    pub next_in: u32,
}

pub fn round_secs(f: &File) -> u32 {
    LIFT_SECS * (f.groups.min(MAX_LIFTS) as u32 + 1) + REVEAL_SECS
}

pub fn stage(f: &File, secs: u32) -> Stage {
    let lifts = f.groups.min(MAX_LIFTS) as u32;
    let s = secs % round_secs(f);
    let reveal_at = LIFT_SECS * (lifts + 1);
    if s >= reveal_at {
        return Stage { lifted: lifts as usize, evidence: 4, revealed: true, next_in: round_secs(f) - s };
    }
    let n = s / LIFT_SECS;
    Stage { lifted: n as usize, evidence: (2 + n).min(4), revealed: false, next_in: LIFT_SECS - s % LIFT_SECS }
}

/// Is this bar uncovered at this stage?
pub fn shown(p: &Piece, st: Stage) -> bool {
    match p {
        Piece::Text(_) => true,
        Piece::Bar { title: true, .. } => st.revealed,
        Piece::Bar { group, .. } => st.revealed || *group < st.lifted,
    }
}

/// Bar width in characters (the bar keeps the word's length, so the layout never jumps).
pub fn bar_chars(p: &Piece) -> usize {
    match p {
        Piece::Bar { word, .. } => word.chars().count(),
        Piece::Text(t) => t.chars().count(),
    }
}


/// One run of text on a line of the monospace grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    /// Column where it starts (x = col × the font's advance width).
    pub col: usize,
    pub text: String,
    /// `Some(index into File::pieces)` when this is a bar (or a lifted word).
    pub piece: Option<usize>,
}

/// Wrap the file to `cols` columns. Words never split; a bar keeps its word's width, so lifting
/// a bar never moves anything. Returns one list of spans per line.
pub fn wrap(f: &File, cols: usize) -> Vec<Vec<Span>> {
    // tokens: (text, piece) with spaces kept as separate tokens
    let mut toks: Vec<(String, Option<usize>)> = Vec::new();
    for (i, p) in f.pieces.iter().enumerate() {
        match p {
            Piece::Bar { word, .. } => toks.push((word.clone(), Some(i))),
            Piece::Text(t) => {
                let mut cur = String::new();
                for ch in t.chars() {
                    if ch == ' ' {
                        if !cur.is_empty() {
                            toks.push((std::mem::take(&mut cur), None));
                        }
                        toks.push((" ".into(), None));
                    } else {
                        cur.push(ch);
                    }
                }
                if !cur.is_empty() {
                    toks.push((cur, None));
                }
            }
        }
    }
    // glue a bar to punctuation right after it ("Blanc" + ",") so they wrap together
    let mut words: Vec<Vec<(String, Option<usize>)>> = Vec::new();
    for t in toks {
        if t.0 == " " {
            words.push(vec![t]);
        } else if let Some(last) = words.last_mut().filter(|w| w[0].0 != " ") {
            last.push(t);
        } else {
            words.push(vec![t]);
        }
    }
    let mut lines: Vec<Vec<Span>> = vec![Vec::new()];
    let mut col = 0;
    for w in words {
        let wlen: usize = w.iter().map(|(t, _)| t.chars().count()).sum();
        if w[0].0 == " " {
            if col > 0 {
                col += 1;
            }
            continue;
        }
        if col > 0 && col + wlen > cols {
            lines.push(Vec::new());
            col = 0;
        }
        for (t, piece) in w {
            let n = t.chars().count();
            let line = lines.last_mut().unwrap();
            match line.last_mut() {
                Some(sp) if sp.piece.is_none() && piece.is_none() && sp.col + sp.text.chars().count() == col => sp.text.push_str(&t),
                Some(sp) if sp.piece.is_none() && piece.is_none() => {
                    let gap = col - (sp.col + sp.text.chars().count());
                    sp.text.push_str(&" ".repeat(gap));
                    sp.text.push_str(&t);
                }
                _ => line.push(Span { col, text: t, piece }),
            }
            col += n;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: &str = "The morning after his 85th birthday party, famous mystery writer Harlan Thrombey is found dead in his country house. A detective, Benoit Blanc, is hired to question the family. His nurse, Marta, knows more than she lets on.";
    fn names() -> Vec<String> {
        ["Benoit Blanc", "Marta", "Harlan Thrombey"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn hides_names_and_title_words() {
        let f = build(S, "Knives Out", &names()).unwrap();
        let bars: Vec<_> = f.pieces.iter().filter_map(|p| if let Piece::Bar { word, .. } = p { Some(word.as_str()) } else { None }).collect();
        assert_eq!(bars, ["Harlan", "Thrombey", "Benoit", "Blanc", "Marta"]);
        assert_eq!(f.groups, 3);
    }

    #[test]
    fn groups_follow_the_text_order() {
        let f = build(S, "Knives Out", &names()).unwrap();
        let g = |w: &str| f.pieces.iter().find_map(|p| match p { Piece::Bar { word, group, .. } if word == w => Some(*group), _ => None }).unwrap();
        assert_eq!((g("Harlan"), g("Thrombey"), g("Benoit"), g("Marta")), (0, 0, 1, 2));
    }

    #[test]
    fn punctuation_stays_outside_the_bar() {
        let f = build(S, "Knives Out", &names()).unwrap();
        let i = f.pieces.iter().position(|p| matches!(p, Piece::Bar { word, .. } if word == "Blanc")).unwrap();
        assert!(matches!(&f.pieces[i + 1], Piece::Text(t) if t.starts_with(", is hired")));
    }

    #[test]
    fn title_words_hide_until_reveal() {
        let f = build("In Dune the desert planet Arrakis is fought over by great houses, and young Paul must survive the sands while a spice war builds.", "Dune", &["Paul Atreides".into()]).unwrap();
        let dune = f.pieces.iter().find(|p| matches!(p, Piece::Bar { title: true, .. })).unwrap();
        assert!(!shown(dune, stage(&f, 15)));
        assert!(shown(dune, stage(&f, LIFT_SECS * 2 + 1)));
    }

    #[test]
    fn timeline() {
        let f = build(S, "Knives Out", &names()).unwrap();
        assert_eq!(round_secs(&f), 10 * 4 + 20);
        assert_eq!(stage(&f, 0), Stage { lifted: 0, evidence: 2, revealed: false, next_in: 10 });
        assert_eq!(stage(&f, 25).lifted, 2);
        assert_eq!(stage(&f, 25).evidence, 4);
        assert!(stage(&f, 40).revealed);
        assert_eq!(stage(&f, 60), stage(&f, 0));
    }

    #[test]
    fn at_most_four_lifts() {
        let many: Vec<String> = (0..8).map(|i| format!("Name{i}")).collect();
        let s = format!("{} walk into a long bar together and order drinks, then argue about which one of them should pay the very large bill.", many.join(", "));
        let f = build(&s, "Bar", &many).unwrap();
        assert_eq!(f.groups, 8);
        assert_eq!(round_secs(&f), 10 * 5 + 20);
        assert_eq!(stage(&f, 49).lifted, 4);
    }

    #[test]
    fn rejects_short_or_unhideable() {
        assert!(build("Too short.", "X", &[]).is_none());
        assert!(build(&"A plain sentence with nothing to hide at all. ".repeat(4), "Zzz", &[]).is_none());
    }

    #[test]
    fn wraps_without_moving_bars() {
        let f = build(S, "Knives Out", &names()).unwrap();
        let lines = wrap(&f, 43);
        for l in &lines {
            let end = l.last().map(|s| s.col + s.text.chars().count()).unwrap_or(0);
            assert!(end <= 43, "line too long: {l:?}");
        }
        // every bar appears exactly once
        let bars: usize = lines.iter().flatten().filter(|s| s.piece.is_some()).count();
        assert_eq!(bars, 5);
        // a bar keeps its word's width
        let blanc = lines.iter().flatten().find(|s| s.text == "Blanc").unwrap();
        assert!(blanc.piece.is_some());
        // the comma after Blanc stays on the same line, right after it
        let line = lines.iter().find(|l| l.iter().any(|s| s.text == "Blanc")).unwrap();
        let i = line.iter().position(|s| s.text == "Blanc").unwrap();
        assert!(line[i + 1].text.starts_with(','));
        assert_eq!(line[i + 1].col, blanc.col + 5);
    }

    #[test]
    fn trims_at_a_sentence() {
        let long = "One sentence that is long enough to count here. ".repeat(20);
        let t = trim_summary(&long);
        assert!(t.chars().count() <= MAX_CHARS && t.ends_with('.'));
    }
}
