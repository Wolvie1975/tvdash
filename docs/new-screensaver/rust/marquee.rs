//! "Now showing": the marquee's third line. Pure logic, no UI.

/// Text for how long the feature takes from now. `end` is the already formatted
/// clock time (12/24 h) at `now + minutes_left`.
pub fn minutes_left(runtime_secs: u32, resume_secs: u32) -> u32 {
    runtime_secs.saturating_sub(resume_secs).div_ceil(60)
}

pub fn out_by(resume_secs: u32, end: &str) -> String {
    format!("{} now, out by {end}", if resume_secs > 0 { "Resume" } else { "Start" })
}

/// "1 h 28 m left" / "41 m left".
pub fn left_text(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} m left"),
        (h, 0) => format!("{h} h left"),
        (h, m) => format!("{h} h {m} m left"),
    }
}

/// Title size on the board (px at 1920x1080): shrink long titles instead of cutting them.
pub fn title_px(chars: usize) -> f32 {
    match chars {
        0..=18 => 112.0,
        19..=26 => 84.0,
        27..=36 => 62.0,
        _ => 50.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_time_left_when_paused() {
        assert_eq!(minutes_left(112 * 60, 24 * 60), 88); // 6:09 PM + 88 min = 7:37 PM
        assert_eq!(out_by(24 * 60, "7:37 PM"), "Resume now, out by 7:37 PM");
        assert_eq!(out_by(0, "8:01 PM"), "Start now, out by 8:01 PM");
        assert_eq!(left_text(88), "1 h 28 m left");
        assert_eq!(left_text(41), "41 m left");
        assert_eq!(left_text(120), "2 h left");
        assert_eq!(minutes_left(60, 90), 0);
    }
}
