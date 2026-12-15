//! "Guess the movie": one round's timing and letter tiles. Pure logic, no UI.

pub const CLUE_SECS: u32 = 15;
pub const CLUES: u32 = 5; // year, genre, length, rating, star
pub const REVEAL_SECS: u32 = 20;
pub const ROUND_SECS: u32 = CLUE_SECS * CLUES + REVEAL_SECS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    /// Clue cards turned over, 1..=5.
    pub clues: u32,
    /// 0 = 16x9 mosaic, 1 = 32x18, 2 = 64x36, 3 = 128x72, 4 = sharp (reveal only).
    pub sharpness: u32,
    pub revealed: bool,
    /// Seconds until the next clue, the reveal, or the next movie.
    pub next_in: u32,
}

pub fn stage(secs: u32) -> Stage {
    let s = secs % ROUND_SECS;
    let clue_end = CLUE_SECS * CLUES;
    if s >= clue_end {
        return Stage { clues: CLUES, sharpness: 4, revealed: true, next_in: ROUND_SECS - s };
    }
    let n = s / CLUE_SECS;
    Stage { clues: n + 1, sharpness: n.min(3), revealed: false, next_in: CLUE_SECS - s % CLUE_SECS }
}

/// Titles that fit the tiles and are fair to guess.
pub fn playable(title: &str) -> bool {
    let n = title.chars().count();
    (3..=24).contains(&n) && title.chars().filter(|c| c.is_alphabetic()).count() >= 3
}

/// One tile per letter or digit. `None` = a space (a gap, not a tile).
/// Punctuation always shows. First letters show from clue 3; two more random-looking
/// but stable letters show at clue 4, and two more at clue 5.
pub fn tiles(title: &str, st: Stage) -> Vec<Option<(char, bool)>> {
    let chars: Vec<char> = title.to_uppercase().chars().collect();
    let first = |i: usize| i == 0 || chars[i - 1] == ' ';
    let hidden: Vec<usize> = (0..chars.len()).filter(|&i| chars[i].is_alphanumeric() && !first(i)).collect();
    let extra = match st.clues {
        4 => 2,
        5 => 4,
        _ => 0,
    }
    .min(hidden.len() / 2);
    // Spread the extra letters through the title; same picks every tick.
    let step = hidden.len().checked_div(extra).unwrap_or(1);
    let given: Vec<usize> = (0..extra).map(|k| hidden[(k * step + step / 2).min(hidden.len() - 1)]).collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            if c == ' ' {
                return None;
            }
            let shown =
                st.revealed || !c.is_alphanumeric() || (first(i) && st.clues >= 3) || given.contains(&i);
            Some((c, shown))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_timing() {
        assert_eq!(stage(0), Stage { clues: 1, sharpness: 0, revealed: false, next_in: 15 });
        assert_eq!(stage(31), Stage { clues: 3, sharpness: 2, revealed: false, next_in: 14 });
        assert_eq!(stage(74).sharpness, 3);
        assert_eq!(stage(75), Stage { clues: 5, sharpness: 4, revealed: true, next_in: 20 });
        assert_eq!(stage(95), stage(0));
    }

    fn text(t: &str, secs: u32) -> String {
        tiles(t, stage(secs)).iter().map(|x| x.map_or(' ', |(c, s)| if s { c } else { '_' })).collect()
    }

    #[test]
    fn letters_open_up() {
        assert_eq!(text("The Last Ferry", 0), "___ ____ _____");
        assert_eq!(text("The Last Ferry", 31), "T__ L___ F____");
        let four = text("The Last Ferry", 50);
        let five = text("The Last Ferry", 65);
        assert_eq!(four.matches('_').count(), 7);
        assert_eq!(five.matches('_').count(), 5);
        assert_eq!(text("The Last Ferry", 80), "THE LAST FERRY");
    }

    #[test]
    fn punctuation_and_length() {
        assert_eq!(text("Low Tide: 2", 0), "___ ____: _");
        assert!(playable("Static Hill"));
        assert!(!playable("Up"));
        assert!(!playable("300"));
        assert!(!playable("A Very Long Movie Title That Will Not Fit"));
    }
}
