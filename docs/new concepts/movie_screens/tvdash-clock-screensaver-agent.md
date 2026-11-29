# tvdash — Clock screensaver: implementation brief for a coding agent

This replaces tvdash's poster-wall screensaver with SmartClock's clock screen, and adds a clock face picker in Settings › Display. Four faces: Digital, Chronograph, Split-flap and Tape. SmartClock's Dot matrix face is **left out** (hard to read). It's tvdash (Rust + Slint 1.18). Make **five commits**, in the order below. The code is given; apply it, and adapt only where the surrounding code has moved.

Background and decisions: `tvdash-clock-screensaver.md`. Where the two differ, **this brief wins**. In particular, burn-in drift reuses tvdash's existing `Dash.screensaver-dx/dy` instead of SmartClock's table.

---

## Ground rules

- **Base:** `development` at `8862afb` ("Release v1.1.1") or later. Work on a new branch, `clock-screensaver`.
- **Don't run `cargo fmt` on the workspace.** About 380 files are already unformatted, and reformatting them would bury these changes. Keep new code in the style around it (`rustfmt.toml`: `max_width = 120`).
- **Screensaver only.** The clock faces appear on the screensaver and on the face picker page, nowhere else. Don't change the Home clock or any other dashboard clock in any UI: each one is tied to its UI's look. Apart from the small `now_local` / `zone_abbrev` / `format` helpers in Commit 2, `clock.rs` and the existing clock properties (`Dash.clock-*`) stay as they are.
- **Don't change anything else:** no refactors, no dependency bumps, no clippy fixes outside the lines you touch.
- **Template:** commit `1a9ff37` ("Settings › Quick switch") added a Settings row and a shared sub-page picker across every UI. When a step says "as Quick switch does", open that diff (`git show 1a9ff37`) and follow it.
- **The compiler finds the match arms.** Adding `Page::ClockFacePicker` makes every `match page` in `tv_nav.rs` fail until it has an arm. Fix each one as shown in Commit 4.
- If a snippet doesn't match the current code, find the equivalent code and make the same change. **Stop and report** if the intent no longer applies.
- **You can't see the screen.** Don't claim visual results. List what needs checking on the TV in your final report.

```bash
git checkout development && git pull
git checkout -b clock-screensaver
# SmartClock source, for copying the faces and fonts (read only)
git clone --depth 1 -b development https://github.com/Wolvie1975/SmartClock /tmp/SmartClock
git -C /tmp/SmartClock log -1 --format=%h   # expect f394249 or later
```

---

## Commit 1: Clock faces, ported from SmartClock

### 1.1 Fonts

```bash
cp /tmp/SmartClock/crates/app/ui/fonts/JetBrainsMono-{Light,Regular,Medium,Bold}.ttf assets/fonts/
cp /tmp/SmartClock/crates/app/ui/fonts/OFL-JetBrainsMono.txt assets/fonts/
```

Check that `packaging/` doesn't list font files one by one: `grep -rn "Inter-Light" packaging`. If it does, add the four new `.ttf` files the same way.

### 1.2 `crates/app/ui/shared/clock/theme.slint` (new)

```slint
// SmartClock "Instrument" look, dark only. 1u = 1px at 1920×1080, scaled by TvUi.u.
// Paths: this file is five levels below the repo root (ui/theme.slint uses ../../../).
import "../../../../../assets/fonts/JetBrainsMono-Light.ttf";
import "../../../../../assets/fonts/JetBrainsMono-Regular.ttf";
import "../../../../../assets/fonts/JetBrainsMono-Medium.ttf";
import "../../../../../assets/fonts/JetBrainsMono-Bold.ttf";
import { TvUi } from "../../state.slint";

export global ClockTheme {
    out property <length> u: 1px * TvUi.u;

    out property <color> bg:          #0E0E0C;
    out property <color> panel:       #151512;
    out property <color> line:        #2E2E29;
    out property <color> text:        #EDEBE3;
    out property <color> muted:       #9C9A8F;
    out property <color> accent-fill: #C6F36B;
    out property <color> accent-text: #C6F36B;
    out property <color> on-accent:   #0E0E0C;

    out property <string> mono: "JetBrains Mono";
    out property <length> clock-idle: 480 * u;
    out property <length> clock-dashboard: 320 * u;
    out property <length> label: 13 * u;
    out property <length> label-spacing: 1.5 * u;
    out property <length> radius: 4 * u;
    out property <length> hairline: 1px;
    out property <length> page-pad: 48 * u;
}
```

### 1.3 `crates/app/ui/shared/clock/label.slint` (new)

```slint
import { ClockTheme } from "theme.slint";

// Uppercase mono label. Pass text already in uppercase.
export component ClockLabel inherits Text {
    font-family: ClockTheme.mono;
    font-size: ClockTheme.label;
    letter-spacing: ClockTheme.label-spacing;
    color: ClockTheme.muted;
}
```

### 1.4 `crates/app/ui/shared/clock/faces.slint` (copied, then edited)

```bash
cp /tmp/SmartClock/crates/app/ui/widgets/clock-faces.slint crates/app/ui/shared/clock/faces.slint
sed -i 's/\bTheme\./ClockTheme./g' crates/app/ui/shared/clock/faces.slint
```

Then edit `faces.slint` by hand:

1. **Imports:** replace SmartClock's `import { Theme } from "../theme.slint";` (and any other imports) with:
   ```slint
   import { ClockTheme } from "theme.slint";
   ```
2. **New property** on `ClockDisplay`, after `in property <int> second;`:
   ```slint
   in property <bool> show-seconds: true;
   ```
3. **Digital face:** in the `VerticalLayout` next to the big time:
   - wrap the AM/PM `Text` (the one with `text: root.ampm;`) as `if root.ampm != "": Text { … }`;
   - wrap the seconds `Text` (`text: root.time-ss;`) as `if root.show-seconds: Text { … }`.

   Use `if`, not `visible`, because hidden children still take up space in a Slint layout.
4. **Chronograph:** find the element whose rotation uses `root.second * 6`, the second hand. Wrap that element in `if root.show-seconds: …` in the same way. If it isn't a direct child you can wrap, add `visible: root.show-seconds;` instead.
5. **Remove Dot matrix:**
   - delete the `if face == "dot-matrix": HorizontalLayout { … }` block near the end of `ClockDisplay`;
   - delete the two helper components at the top of the file, `DotRow` and `DotDigit`;
   - delete the four properties only that face used: `hour-tens`, `hour-ones`, `minute-tens`, `minute-ones`.

   Then `grep -n "dot\|tens\|ones" crates/app/ui/shared/clock/faces.slint` should only find unrelated words, if anything.
6. Leave everything else as it is. The hour hand already does `Math.mod(root.hour, 12)`, so a 0–23 hour works.

### 1.5 `crates/app/ui/shared/clock/timeline.slint` (new; replaces SmartClock's `DayTimeline`)

```slint
import { ClockTheme } from "theme.slint";
import { ClockLabel } from "label.slint";

// 24-hour day bar, 12 AM → 12 AM. Night-mode hours are shaded; the sleep timer's end is an accent stripe.
export component DayTimeline inherits Rectangle {
    in property <float> progress;        // 0..1 of the day elapsed
    in property <bool> night-band;       // night mode enabled
    in property <float> night-start;     // 0..1
    in property <float> night-end;       // 0..1 (may be < night-start: wraps midnight)
    in property <bool> has-marker;
    in property <float> marker-pos;      // 0..1
    in property <string> marker-label;   // "11:42 PM"
    in property <[string]> ticks: ["12A", "3A", "6A", "9A", "12P", "3P", "6P", "9P", "12A"];
    height: 76 * ClockTheme.u;

    property <length> caption-h: 20 * ClockTheme.u;

    if root.has-marker: Text {
        y: 0;
        height: root.caption-h - 4 * ClockTheme.u;
        x: max(0px, min(root.width - self.width, root.width * root.marker-pos - self.width / 2));
        text: root.marker-label;
        font-family: ClockTheme.mono;
        font-size: ClockTheme.label;
        font-weight: 500;
        color: ClockTheme.accent-text;
        vertical-alignment: center;
    }

    bar := Rectangle {
        y: root.caption-h;
        height: 20 * ClockTheme.u;
        border-width: ClockTheme.hairline;
        border-color: ClockTheme.line;
        border-radius: ClockTheme.radius;
        clip: true;

        // Night band: one rectangle, or two when it wraps past midnight.
        if root.night-band && root.night-start < root.night-end: Rectangle {
            x: parent.width * root.night-start;
            width: parent.width * (root.night-end - root.night-start);
            background: ClockTheme.panel;
            opacity: 0.5;
        }
        if root.night-band && root.night-start >= root.night-end: Rectangle {
            x: parent.width * root.night-start;
            width: parent.width * (1 - root.night-start);
            background: ClockTheme.panel;
            opacity: 0.5;
        }
        if root.night-band && root.night-start >= root.night-end: Rectangle {
            x: 0;
            width: parent.width * root.night-end;
            background: ClockTheme.panel;
            opacity: 0.5;
        }

        // Elapsed part of the day.
        Rectangle {
            x: 0;
            width: parent.width * root.progress;
            background: ClockTheme.panel;
        }
        for t[i] in root.ticks: Rectangle {
            x: parent.width * i / 8;
            width: ClockTheme.hairline;
            background: ClockTheme.line;
        }
        if root.has-marker: Rectangle {
            x: parent.width * root.marker-pos - self.width / 2;
            width: 4 * ClockTheme.u;
            background: ClockTheme.accent-fill;
        }
        // Now line
        Rectangle {
            x: parent.width * root.progress - 1px;
            width: 2 * ClockTheme.u;
            background: ClockTheme.text;
        }
    }

    for t[i] in root.ticks: ClockLabel {
        y: bar.y + bar.height + 10 * ClockTheme.u;
        x: i == 0 ? 0 : i == 8 ? root.width - self.width : root.width * i / 8 - self.width / 2;
        text: t;
    }
}
```

### Check

```bash
cargo check -p tvdash   # the new files aren't imported yet; this checks nothing else broke
```

Nothing imports these files until Commit 3. To catch Slint errors early, temporarily add `import { ClockDisplay } from "shared/clock/faces.slint";` to `ui/app.slint`, then run `cargo check -p tvdash`. **Remove the line again** before committing.

### Commit message

```
Clock faces: port SmartClock widgets

Copy four of SmartClock's clock faces (Digital, Chronograph, Split-flap,
Tape), its Instrument tokens and JetBrains Mono into ui/shared/clock/.
Dot matrix is left out: it was hard to read. ClockDisplay gains
show-seconds, and AM/PM hides when
empty, so the faces work with tvdash's 24 h and seconds-off settings.
DayTimeline is rewritten for tvdash: night-mode band and a sleep-timer
marker instead of SmartClock's alarm and reminder markers.
```

---

## Commit 2: Config, the `ClockFace` global, and the Rust that fills it

### 2.1 `crates/core/src/config.rs`

Add the struct near `StartupConfig`:

```rust
/// The TV screensaver: SmartClock's clock screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreensaverConfig {
    /// `digital` | `chronograph` | `split-flap` | `tape`
    pub clock_face: String,
    /// Opacity of the black overlay during night-mode hours, 0.0–0.9.
    pub night_dim: f32,
}

impl ScreensaverConfig {
    /// Face ids and display names, in picker order.
    pub const FACES: [(&'static str, &'static str); 4] = [
        ("digital", "Digital"),
        ("chronograph", "Chronograph"),
        ("split-flap", "Split-flap"),
        ("tape", "Tape"),
    ];

    /// The saved face, or `digital` if it isn't one we know.
    pub fn face(&self) -> &str {
        Self::FACES.iter().map(|(id, _)| *id).find(|id| *id == self.clock_face).unwrap_or("digital")
    }

    pub fn face_label(&self) -> &'static str {
        Self::FACES.iter().find(|(id, _)| *id == self.face()).map(|(_, name)| *name).unwrap_or("Digital")
    }

    pub fn dim(&self) -> f32 {
        if self.night_dim.is_finite() { self.night_dim.clamp(0.0, 0.9) } else { 0.65 }
    }
}

impl Default for ScreensaverConfig {
    fn default() -> Self {
        Self { clock_face: "digital".into(), night_dim: 0.65 }
    }
}
```

- In `pub struct Config`, add `pub screensaver: ScreensaverConfig,` **after `weather_alerts` and before `streaming`**. TOML arrays of tables must stay last.
- In `impl Default for Config`, add `screensaver: ScreensaverConfig::default(),` in the same place.
- If anything derives `Eq` on a type that contains `Config`, the `f32` won't compile. In that case store `night_dim` as `u8` percent (`65`) and divide by 100 in `dim()`. Report it if this happens.

Add a test in the existing `mod tests`:

```rust
#[test]
fn screensaver_face_falls_back_to_digital() {
    let mut s = ScreensaverConfig::default();
    assert_eq!((s.face(), s.face_label()), ("digital", "Digital"));
    s.clock_face = "split-flap".into();
    assert_eq!((s.face(), s.face_label()), ("split-flap", "Split-flap"));
    s.clock_face = "sundial".into();
    assert_eq!(s.face(), "digital");
    s.clock_face = "dot-matrix".into(); // SmartClock's face, not ported
    assert_eq!(s.face(), "digital");
    s.night_dim = 3.0;
    assert_eq!(s.dim(), 0.9);
    let toml = toml::to_string(&Config::default()).unwrap();
    assert!(toml.contains("[screensaver]"), "{toml}");
}
```

### 2.2 `crates/core/src/events.rs`

In `pub enum Command`, right after `SetStartupIntro(bool),`:

```rust
/// Settings › Display › Screensaver clock: save the face id (`ScreensaverConfig::FACES`).
SetClockFace(String),
```

### 2.3 `crates/app/src/controller.rs`

Right after the `Command::SetStartupIntro(on) => { … }` arm:

```rust
Command::SetClockFace(face) => {
    self.update_config(|c| c.screensaver.clock_face = face);
}
```

### 2.4 `crates/app/ui/state.slint`

Add this global (next to `AmbientState` is fine):

```slint
// Screensaver clock (SmartClock faces). Filled by clock_face.rs while the screensaver or picker is up.
export global ClockFace {
    in property <string> face: "digital";
    in property <string> face-label: "Digital";

    // ClockDisplay inputs
    in property <string> time-hm;
    in property <string> time-ss;
    in property <string> ampm;
    in property <string> hour-label;
    in property <string> minute-label;
    in property <string> previous-minute;
    in property <string> next-minute;
    in property <int> hour;
    in property <int> minute;
    in property <int> second;
    in property <bool> show-seconds: false;

    // Screen
    in property <string> date-label;
    in property <string> week-label;
    in property <string> tz-label;
    in property <string> info-strip;
    in property <float> day-progress;
    in property <bool> night: false;
    in property <float> night-dim: 0.65;
    in property <bool> night-band: false;
    in property <float> night-start;
    in property <float> night-end;
    in property <bool> has-sleep-marker: false;
    in property <float> sleep-pos;
    in property <string> sleep-label;

    callback open-picker();
    callback choose-face(string);
    callback preview();
}
```

Add `ClockFace` to the `export { … } from "state.slint";` list in `ui/app.slint`, in alphabetical position (after `ChangelogEntry`).

### 2.5 `crates/app/src/clock.rs`: three helpers

Add these below `set_format`:

```rust
/// Now, in the clock's zone (the weather location's, or system local).
pub fn now_local() -> NaiveDateTime {
    match TZ.get() {
        Some(tz) => Utc::now().with_timezone(&tz).naive_local(),
        None => Local::now().naive_local(),
    }
}

/// "CST", or "" when the zone has no abbreviation (system local often prints an offset).
pub fn zone_abbrev() -> String {
    let s = match TZ.get() {
        Some(tz) => Utc::now().with_timezone(&tz).format("%Z").to_string(),
        None => Local::now().format("%Z").to_string(),
    };
    if s.starts_with('+') || s.starts_with('-') { String::new() } else { s }
}

/// Current (12/24 h, seconds) setting.
pub fn format() -> (ClockFormat, bool) {
    FORMAT.get()
}
```

In `start`'s tick closure, right after `last = Some(text);`, add:

```rust
if let Some(l) = laptop.upgrade() {
    crate::clock_face::refresh(&l);
}
```

The tick only gets there when the text changed: once a second with seconds on, once a minute with them off.

### 2.6 `crates/app/src/bridge/mod.rs`

1. Add a reader, next to `set_night_config`:
   ```rust
   /// True during night-mode hours (screensaver dimming).
   pub fn night_active() -> bool {
       STATE.with_borrow(|s| s.night_active)
   }
   ```
2. At the end of `set_night_config`, after the `STATE.with_borrow_mut(…)` block:
   ```rust
   crate::clock_face::set_night_band(laptop, &display_copy);
   ```
   `display` is moved into the state, so add `let display_copy = display.clone();` as the first line of the function.

### 2.7 `crates/app/src/clock_face.rs` (new)

Add `mod clock_face;` in `main.rs`, next to `mod clock;`.

```rust
//! The screensaver's clock faces (ported from SmartClock): face text, info strip, timeline.

use chrono::{Datelike, NaiveDateTime, NaiveTime, Timelike};
use slint::ComponentHandle;
use tvdash_core::config::{ClockFormat, Config, DisplayConfig, ScreensaverConfig};

use crate::{ClockFace, Dash, LaptopWindow, SleepState, TvUi};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceText {
    pub time_hm: String,
    pub time_ss: String,
    pub ampm: String,
    pub hour_label: String,
    pub minute_label: String,
    pub previous_minute: String,
    pub next_minute: String,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub date_label: String,
    pub week_label: String,
}

pub fn face_text(now: NaiveDateTime, format: ClockFormat) -> FaceText {
    let (h, m) = (now.hour(), now.minute());
    let shown = match format {
        ClockFormat::H24 => h,
        ClockFormat::H12 => match h % 12 {
            0 => 12,
            x => x,
        },
    };
    FaceText {
        time_hm: match format {
            ClockFormat::H24 => format!("{shown:02}:{m:02}"),
            ClockFormat::H12 => format!("{shown}:{m:02}"),
        },
        time_ss: format!("{:02}", now.second()),
        ampm: match format {
            ClockFormat::H12 => if h >= 12 { "PM" } else { "AM" }.into(),
            ClockFormat::H24 => String::new(),
        },
        hour_label: format!("{shown:02}"),
        minute_label: format!("{m:02}"),
        previous_minute: format!("{:02}", (m + 59) % 60),
        next_minute: format!("{:02}", (m + 1) % 60),
        hour: h as i32,
        minute: m as i32,
        second: now.second() as i32,
        date_label: now.format("%A, %-d %B %Y").to_string().to_uppercase(),
        week_label: format!("WEEK {}", now.iso_week().week()),
    }
}

/// Fraction of the day elapsed at `t` (0..1).
pub fn day_fraction(t: NaiveTime) -> f32 {
    t.num_seconds_from_midnight() as f32 / 86_400.0
}

/// Where a moment `secs_from_now` ahead lands on today's 24 h bar, wrapping past midnight.
pub fn marker_pos(now: NaiveDateTime, secs_from_now: i64) -> f32 {
    let at = now.time().num_seconds_from_midnight() as i64 + secs_from_now.max(0);
    at.rem_euclid(86_400) as f32 / 86_400.0
}

/// "34° CLOUDY · H 41° L 28°  ·  SLEEP · 42 MIN". Empty parts are skipped.
pub fn info_strip(weather: Option<(&str, &str, &str)>, sleep: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some((temp, condition, detail)) = weather {
        let mut w = format!("{temp} {condition}").trim().to_string();
        if !detail.is_empty() {
            w = format!("{w} · {detail}");
        }
        parts.push(w.to_uppercase());
    }
    if let Some(s) = sleep {
        parts.push(format!("SLEEP · {}", s.to_uppercase()));
    }
    parts.join("  ·  ")
}

fn hhmm_fraction(s: &str) -> Option<f32> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok().map(day_fraction)
}

/// Startup: the saved face, dim level and night band.
pub fn init(laptop: &LaptopWindow, config: &Config) {
    apply_face(laptop, &config.screensaver);
    laptop.global::<ClockFace>().set_night_dim(config.screensaver.dim());
    set_night_band(laptop, &config.display);
}

pub fn apply_face(laptop: &LaptopWindow, cfg: &ScreensaverConfig) {
    let cf = laptop.global::<ClockFace>();
    cf.set_face(cfg.face().into());
    cf.set_face_label(cfg.face_label().into());
}

/// Night-mode hours as fractions of the day, for the timeline band.
pub fn set_night_band(laptop: &LaptopWindow, display: &DisplayConfig) {
    let cf = laptop.global::<ClockFace>();
    match (display.night_mode, hhmm_fraction(&display.night_start), hhmm_fraction(&display.night_end)) {
        (true, Some(start), Some(end)) => {
            cf.set_night_start(start);
            cf.set_night_end(end);
            cf.set_night_band(true);
        }
        _ => cf.set_night_band(false),
    }
}

/// Fill everything the screensaver shows. Does nothing unless the screensaver or the picker is up.
pub fn refresh(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let dash = laptop.global::<Dash>();
    if !(tv.get_ambient() || dash.get_screensaver_open() || tv.get_screen() == "clock_face_picker") {
        return;
    }
    let now = crate::clock::now_local();
    let (format, seconds) = crate::clock::format();
    let t = face_text(now, format);
    let cf = laptop.global::<ClockFace>();
    cf.set_time_hm(t.time_hm.into());
    cf.set_time_ss(t.time_ss.into());
    cf.set_ampm(t.ampm.into());
    cf.set_hour_label(t.hour_label.into());
    cf.set_minute_label(t.minute_label.into());
    cf.set_previous_minute(t.previous_minute.into());
    cf.set_next_minute(t.next_minute.into());
    cf.set_hour(t.hour);
    cf.set_minute(t.minute);
    cf.set_second(t.second);
    cf.set_show_seconds(seconds);
    cf.set_date_label(t.date_label.into());
    cf.set_week_label(t.week_label.into());
    cf.set_tz_label(crate::clock::zone_abbrev().into());
    cf.set_day_progress(day_fraction(now.time()));
    cf.set_night(crate::bridge::night_active());

    let (temp, cond, detail) =
        (dash.get_weather_temp().to_string(), dash.get_weather_condition().to_string(), dash.get_weather_detail().to_string());
    let weather = dash.get_weather_on().then_some((temp.as_str(), cond.as_str(), detail.as_str()));

    let sl = laptop.global::<SleepState>();
    let phase = sl.get_phase();
    let counting = sl.get_active() && (phase == "counting" || phase == "warn");
    let sleep_text = if counting {
        Some(sl.get_label().to_string())
    } else if sl.get_active() && phase == "end_of_item" {
        Some("end of episode".to_string())
    } else {
        None
    };
    cf.set_info_strip(info_strip(weather, sleep_text.as_deref()).into());

    cf.set_has_sleep_marker(counting);
    if counting {
        cf.set_sleep_pos(marker_pos(now, sl.get_left() as i64));
        cf.set_sleep_label(sl.get_ends_at());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(h: u32, m: u32, s: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 28).unwrap().and_hms_opt(h, m, s).unwrap()
    }

    #[test]
    fn h12_midnight_and_noon() {
        let t = face_text(at(0, 5, 9), ClockFormat::H12);
        assert_eq!((t.time_hm.as_str(), t.ampm.as_str()), ("12:05", "AM"));
        assert_eq!((t.hour_label.as_str(), t.hour), ("12", 0));
        assert_eq!(t.time_ss, "09");
        let t = face_text(at(12, 30, 0), ClockFormat::H12);
        assert_eq!((t.time_hm.as_str(), t.ampm.as_str()), ("12:30", "PM"));
    }

    #[test]
    fn h24_labels() {
        let t = face_text(at(19, 5, 0), ClockFormat::H24);
        assert_eq!((t.time_hm.as_str(), t.ampm.as_str()), ("19:05", ""));
        assert_eq!((t.hour_label.as_str(), t.hour), ("19", 19));
        assert_eq!(face_text(at(7, 4, 0), ClockFormat::H24).time_hm, "07:04");
    }

    #[test]
    fn tape_wraps() {
        let t = face_text(at(10, 59, 0), ClockFormat::H12);
        assert_eq!((t.previous_minute.as_str(), t.next_minute.as_str()), ("58", "00"));
        let t = face_text(at(10, 0, 0), ClockFormat::H12);
        assert_eq!(t.previous_minute, "59");
    }

    #[test]
    fn date_and_week() {
        let t = face_text(at(21, 0, 0), ClockFormat::H12);
        assert_eq!(t.date_label, "SATURDAY, 28 NOVEMBER 2026");
        assert_eq!(t.week_label, "WEEK 48");
    }

    #[test]
    fn marker_wraps_past_midnight() {
        assert!((marker_pos(at(12, 0, 0), 6 * 3600) - 0.75).abs() < 1e-6);
        assert!((marker_pos(at(23, 0, 0), 2 * 3600) - 1.0 / 24.0).abs() < 1e-6);
        assert_eq!(marker_pos(at(12, 0, 0), -50), 0.5);
    }

    #[test]
    fn strip_skips_empty_parts() {
        assert_eq!(info_strip(None, None), "");
        assert_eq!(info_strip(Some(("34°", "Cloudy", "")), None), "34° CLOUDY");
        assert_eq!(
            info_strip(Some(("34°", "Cloudy", "H 41° L 28°")), Some("42 min")),
            "34° CLOUDY · H 41° L 28°  ·  SLEEP · 42 MIN"
        );
        assert_eq!(info_strip(None, Some("42 min")), "SLEEP · 42 MIN");
    }
}
```

> **Before you trust two assumptions, check them:**
> - `SleepState.left` is in **seconds**. Look where `bridge` sets it from `sleep::Tick::Counting(left)`. If it's in minutes, multiply by 60 in `refresh`.
> - `SleepState.label` is short text such as "42 min". If it's longer (for example "Sleep in 42 min"), use the part the strip needs, or report it.

### 2.8 `crates/app/src/main.rs`: startup

Right after `let _clock = clock::start(&laptop, &tv, &config.general);`:

```rust
clock_face::init(&laptop, &config);
```

### Check

```bash
cargo test -p tvdash-core screensaver
cargo test -p tvdash --bin tvdash clock_face
cargo check -p tvdash
```

### Commit message

```
Clock faces: config, face text and info strip

Add [screensaver] clock_face / night_dim to the config, the ClockFace
global and clock_face.rs, which fills it from the clock tick (in the
weather location's time zone) only while the screensaver or the face
picker is open. The info strip shows weather and the sleep timer; the
timeline gets the night-mode band and the sleep timer's end.
```

---

## Commit 3: `ClockScreensaver` replaces the old screensavers

### 3.1 `crates/app/ui/shared/clock_screensaver.slint` (new)

```slint
// TV screensaver: SmartClock's idle screen + the Up Next card. Same in every Dashboard UI.

import { AmbientState, ClockFace, Dash, TvUi } from "../state.slint";
import { ClockTheme } from "clock/theme.slint";
import { ClockLabel } from "clock/label.slint";
import { ClockDisplay } from "clock/faces.slint";
import { DayTimeline } from "clock/timeline.slint";

export component ClockScreensaver inherits Rectangle {
    width: 1920px * TvUi.u;
    height: 1080px * TvUi.u;
    background: ClockTheme.bg;
    clip: true;

    property <length> clock-size: min(ClockTheme.clock-idle, (root.width - 2 * ClockTheme.page-pad) / 3.5);

    // Burn-in drift: tvdash's existing per-minute offset (bridge::on_minute).
    Rectangle {
        x: Dash.screensaver-dx * 1px * TvUi.u;
        y: Dash.screensaver-dy * 1px * TvUi.u;
        width: root.width;
        height: root.height;

        VerticalLayout {
            padding: ClockTheme.page-pad;
            spacing: 0;

            HorizontalLayout {
                height: 24 * ClockTheme.u;
                ClockLabel { text: ClockFace.date-label; color: ClockTheme.text; }
                Rectangle { horizontal-stretch: 1; }
                if ClockFace.tz-label != "": ClockLabel { text: ClockFace.tz-label; }
                Rectangle { width: 32 * ClockTheme.u; }
                ClockLabel { text: ClockFace.week-label; }
            }

            Rectangle { vertical-stretch: 1; }

            HorizontalLayout {
                alignment: center;
                ClockDisplay {
                    face: ClockFace.face;
                    time-hm: ClockFace.time-hm;
                    time-ss: ClockFace.time-ss;
                    ampm: ClockFace.ampm;
                    hour-label: ClockFace.hour-label;
                    minute-label: ClockFace.minute-label;
                    previous-minute: ClockFace.previous-minute;
                    next-minute: ClockFace.next-minute;
                    hour: ClockFace.hour;
                    minute: ClockFace.minute;
                    second: ClockFace.second;
                    show-seconds: ClockFace.show-seconds;
                    size: root.clock-size;
                }
            }

            Rectangle { vertical-stretch: 1; }

            Rectangle { height: ClockTheme.hairline; background: ClockTheme.line; }
            Rectangle { height: 20 * ClockTheme.u; }

            HorizontalLayout {
                spacing: 24 * ClockTheme.u;
                height: 112 * ClockTheme.u;
                ClockLabel {
                    horizontal-stretch: 1;
                    text: ClockFace.info-strip;
                    color: ClockTheme.text;
                    vertical-alignment: top;
                }

                // Up Next card (data: bridge::start_ambient → AmbientState.up-next-*)
                if AmbientState.up-next-title != "": Rectangle {
                    width: 480 * ClockTheme.u;
                    background: ClockTheme.panel;
                    border-width: ClockTheme.hairline;
                    border-color: ClockTheme.line;
                    border-radius: ClockTheme.radius;

                    HorizontalLayout {
                        padding: 16 * ClockTheme.u;
                        spacing: 14 * ClockTheme.u;

                        if AmbientState.up-next-has-poster: Rectangle {
                            width: 54 * ClockTheme.u;
                            height: 80 * ClockTheme.u;
                            border-radius: ClockTheme.radius;
                            clip: true;
                            Image {
                                source: AmbientState.up-next-poster;
                                width: 100%;
                                height: 100%;
                                image-fit: cover;
                            }
                        }

                        VerticalLayout {
                            horizontal-stretch: 1;
                            alignment: center;
                            spacing: 4 * ClockTheme.u;
                            ClockLabel { text: AmbientState.up-next-label; color: ClockTheme.accent-text; }
                            Text {
                                text: AmbientState.up-next-title;
                                font-family: ClockTheme.mono;
                                font-size: 20 * ClockTheme.u;
                                font-weight: 500;
                                color: ClockTheme.text;
                                overflow: elide;
                            }
                            if AmbientState.up-next-line != "": Text {
                                text: AmbientState.up-next-line;
                                font-family: ClockTheme.mono;
                                font-size: 14 * ClockTheme.u;
                                color: ClockTheme.muted;
                                overflow: elide;
                            }
                            if AmbientState.up-next-has-bar: Rectangle {
                                height: 3 * ClockTheme.u;
                                background: ClockTheme.line;
                                Rectangle {
                                    x: 0;
                                    width: parent.width * AmbientState.up-next-progress;
                                    background: ClockTheme.accent-fill;
                                }
                            }
                        }
                    }
                }
            }

            Rectangle { height: 28 * ClockTheme.u; }

            DayTimeline {
                progress: ClockFace.day-progress;
                night-band: ClockFace.night-band;
                night-start: ClockFace.night-start;
                night-end: ClockFace.night-end;
                has-marker: ClockFace.has-sleep-marker;
                marker-pos: ClockFace.sleep-pos;
                marker-label: ClockFace.sleep-label;
            }
        }
    }

    // Night mode: dim the whole screen.
    Rectangle {
        width: root.width;
        height: root.height;
        background: #000000;
        opacity: ClockFace.night ? ClockFace.night-dim : 0.0;
        animate opacity { duration: 2s; }
    }
}
```

### 3.2 Mount it in every shell

| File | Replace | With |
|---|---|---|
| `ui/tv/shell.slint` | `import { TvAmbient } from "ambient.slint";` | `import { ClockScreensaver } from "../shared/clock_screensaver.slint";` |
| | `if TvUi.ambient: TvAmbient { }` | `if TvUi.ambient: ClockScreensaver { }` |
| `ui/ps5/shell.slint` | `import { TvAmbient } from "../tv/ambient.slint";` | `import { ClockScreensaver } from "../shared/clock_screensaver.slint";` |
| | `if TvUi.ambient: TvAmbient { }` | `if TvUi.ambient: ClockScreensaver { }` |
| `ui/orbit/shell.slint` | same as PS5 | same as PS5 |
| `ui/v3/shell.slint` | `import { V3Ambient } from "ambient.slint";` | `import { ClockScreensaver } from "../shared/clock_screensaver.slint";` |
| | `if TvUi.ambient \|\| Dash.screensaver-open: V3Ambient {` … `}` | `if TvUi.ambient \|\| Dash.screensaver-open: ClockScreensaver { }` |

For Blades, the old block may set properties inside its braces. Drop them; `ClockScreensaver` sizes itself.

### 3.3 Fill it the moment it opens

The clock tick fires at most once a minute with seconds off, so fill the screen when it opens. At the end of `start_ambient` in `bridge/ambient.rs`, after the `STATE.with_borrow_mut(…)` block, add:

```rust
crate::clock_face::refresh(laptop);
```

`refresh` checks `TvUi.ambient`, and every caller sets that **after** `start_ambient`. So change the three call sites to set `ambient` first, then start, for example:

```rust
tv.set_ambient(true);
crate::bridge::start_ambient(laptop);
```

| Call site | Where |
|---|---|
| Idle timeout | `tv_nav.rs`, `tick` |
| Screensaver quick tile | `tv_nav.rs`, around line 2220 |
| Laptop button | `callbacks.rs`, `on_open_screensaver` (it sets `screensaver-open`; set it before `start_ambient`) |

Leave the old `ui/tv/ambient.slint` and `ui/v3/ambient.slint` files in place for now. Commit 5 removes them.

### Check

```bash
cargo check -p tvdash
cargo build -p tvdash
grep -rn "TvAmbient\|V3Ambient" crates/app/ui/*/shell.slint   # expect no hits
```

### Commit message

```
Screensaver: SmartClock clock screen in all UIs

ClockScreensaver replaces TvAmbient (Classic, PS5, Orbit) and V3Ambient
(Blades): the selected clock face, date and week, an info strip
(weather, sleep timer), the day timeline and the Up Next card, in
SmartClock's Instrument look. It reuses tvdash's per-minute burn-in
drift and dims during night-mode hours.
```

---

## Commit 4: Settings › Display › Screensaver clock (the picker)

### 4.1 `crates/app/src/shell_tv.rs`

In `pub enum Page`, after `QuickSwitchPicker,`, add:

```rust
ClockFacePicker,
```

### 4.2 `crates/app/ui/shared/clock_face_picker.slint` (new)

The layout uses fixed 1920×1080 design coordinates scaled by `TvUi.u`, so one focus table in `tv_nav.rs` serves every UI, as with `QuickSwitchPicker`. Four cards, 320×220, at x = 296 + i·336, y = 420 (1328 px wide, centred).

```slint
// Settings › Display › Screensaver clock: pick one of four SmartClock faces.

import { ClockFace, TvUi } from "../state.slint";
import { ClockTheme } from "clock/theme.slint";
import { ClockLabel } from "clock/label.slint";
import { ClockDisplay } from "clock/faces.slint";

export component ClockFacePicker inherits Rectangle {
    width: 100%;
    height: 100%;
    background: ClockTheme.bg;

    property <[{ id: string, name: string }]> faces: [
        { id: "digital", name: "DIGITAL" },
        { id: "chronograph", name: "CHRONOGRAPH" },
        { id: "split-flap", name: "SPLIT-FLAP" },
        { id: "tape", name: "TAPE" },
    ];

    ClockLabel {
        x: 296px * TvUi.u;
        y: 200px * TvUi.u;
        text: "SETTINGS › DISPLAY › SCREENSAVER CLOCK";
    }
    Text {
        x: 296px * TvUi.u;
        y: 232px * TvUi.u;
        text: "Choose a clock face";
        font-family: ClockTheme.mono;
        font-size: 48px * TvUi.u;
        font-weight: 300;
        color: ClockTheme.text;
    }

    for f[i] in root.faces: Rectangle {
        property <bool> is-foc: !TvUi.bar-focused && TvUi.focused-tile == i;
        property <bool> current: ClockFace.face == f.id;
        x: (296px + i * 336px) * TvUi.u;
        y: 420px * TvUi.u;
        width: 320px * TvUi.u;
        height: 220px * TvUi.u;
        border-radius: ClockTheme.radius;
        background: self.is-foc ? ClockTheme.panel : transparent;
        border-width: self.is-foc ? 2 * ClockTheme.u : ClockTheme.hairline;
        border-color: self.is-foc ? ClockTheme.accent-fill : ClockTheme.line;

        // Live preview (ClockFace is filled while this screen is open).
        Rectangle {
            y: 24px * TvUi.u;
            height: 120px * TvUi.u;
            HorizontalLayout {
                alignment: center;
                ClockDisplay {
                    face: f.id;
                    time-hm: ClockFace.time-hm;
                    time-ss: ClockFace.time-ss;
                    ampm: ClockFace.ampm;
                    hour-label: ClockFace.hour-label;
                    minute-label: ClockFace.minute-label;
                    previous-minute: ClockFace.previous-minute;
                    next-minute: ClockFace.next-minute;
                    hour: ClockFace.hour;
                    minute: ClockFace.minute;
                    second: ClockFace.second;
                    show-seconds: ClockFace.show-seconds;
                    size: 56 * ClockTheme.u;
                }
            }
        }

        ClockLabel {
            x: 20px * TvUi.u;
            y: parent.height - 44px * TvUi.u;
            text: f.name;
            color: parent.is-foc ? ClockTheme.text : ClockTheme.muted;
        }
        if parent.current: ClockLabel {
            x: parent.width - self.width - 20px * TvUi.u;
            y: parent.height - 44px * TvUi.u;
            text: "✓ CURRENT";
            color: ClockTheme.accent-text;
        }

        TouchArea {
            mouse-cursor: pointer;
            clicked => { TvUi.tile-activated(i); }
        }
    }

    ClockLabel {
        x: 296px * TvUi.u;
        y: 690px * TvUi.u;
        text: "← → CHOOSE  ·  OK USE THIS FACE  ·  BACK CANCEL";
    }
}
```

If `TvUi.tile-hovered(i)` is how other pickers track mouse hover, add `moved => { TvUi.tile-hovered(i); }` (or the equivalent in `QuickSwitchPicker`) to the `TouchArea`.

### 4.3 Mount it in every shell

Follow how each shell mounts `QuickSwitchPicker` (or `TvDashboardPicker` for PS5):

| File | Add |
|---|---|
| `ui/tv/shell.slint` | `import { ClockFacePicker } from "../shared/clock_face_picker.slint";` and `if TvUi.screen == "clock_face_picker": ClockFacePicker { width: parent.width; height: parent.height; }` next to the Quick switch picker line. Also add `\|\| TvUi.screen == "clock_face_picker"` to the two long conditions that list `"quick_switch_picker"` (around lines 110 and 135). |
| `ui/ps5/shell.slint` | The import, and the same `if` beside its `TvDashboardPicker` mount |
| `ui/orbit/shell.slint` | The import, and the `if` beside its `QuickSwitchPicker` line |
| `ui/v3/shell.slint` | The import; add `\|\| TvUi.screen == "clock_face_picker"` to the conditions at lines ~105 and ~138 that list `"quick_switch_picker"`, and mount it inside the same container (line ~113) |

### 4.4 Settings rows

**Classic** (`ui/tv/settings.slint`, Display tab). Add after `// 21: Quick switch`, following the Startup animation and Preview pair (rows 19 and 20). Add `ClockFace` to the file's `state.slint` import.

```slint
        // 22: Screensaver clock
        SettingRow {
            x: 96px * TvUi.u;
            y: 890px * TvUi.u;
            base-width: 644px * TvUi.u;
            base-height: 66px * TvUi.u;
            fill: Theme.surface;
            label: "Screensaver clock";
            value: ClockFace.face-label;
            focused: !TvUi.bar-focused && TvUi.focused-tile == 22;
            activated => { TvUi.tile-activated(22); }
            hovered => { TvUi.tile-hovered(22); }
        }

        // 23: Preview screensaver
        Tile {
            x: 752px * TvUi.u;
            y: 890px * TvUi.u;
            base-width: 184px * TvUi.u;
            base-height: 66px * TvUi.u;
            fill: Theme.surface;
            focused: !TvUi.bar-focused && TvUi.focused-tile == 23;
            activated => { TvUi.tile-activated(23); }
            hovered => { TvUi.tile-hovered(23); }

            Text {
                text: "Preview";
                font-size: 22px * TvUi.u;
                font-weight: 500;
                color: Theme.text-primary;
                horizontal-alignment: center;
                vertical-alignment: center;
            }
        }
```

> **Check:** y 890–956 must sit above anything pinned to the bottom of the Classic Settings page, such as the hint bar. If it overlaps, report it rather than moving other rows.

**Blades** (`ui/v3/settings.slint`, Display tab). Add after `// 20: Preview startup animation`, copying that row's `Rectangle` style. Add `ClockFace` to the import.

- **22:** `y: 652px * TvUi.u`, height 56. Label "Screensaver clock" on the left, `ClockFace.face-label + " ›"` on the right (style it like row 19's "On"/"Off" text, in `V3Theme.text-secondary`), and `clicked => { TvUi.tile-activated(22); }`.
- **23:** `y: 720px * TvUi.u`, height 56. Centred "Preview screensaver", and `clicked => { TvUi.tile-activated(23); }`.
- Both use `property <bool> is-foc: !TvUi.bar-focused && TvUi.focused-tile == 22;` (or `23`) and the same border logic as row 20.

**Orbit** (`ui/orbit/settings.slint`). Add an `OrbitRow` after the Quick switch row, exactly as `1a9ff37` added Quick switch, with `activated => { ClockFace.open-picker(); }`, the text "Screensaver clock" and an `OrbitPill` labelled `ClockFace.face-label + " ›"`. Add a second `OrbitRow` "Preview screensaver" with `activated => { ClockFace.preview(); }`. Raise the Flickable's `content-height` by 2 × 90 px (Quick switch raised it 620 → 710 for one row). Add `ClockFace` to the import. No `tv_nav` change: Orbit's focus table only covers the left rail.

**PS5** (`ui/ps5/settings.slint`). Copy its "Dashboard UI picker row" (around lines 83–105) twice, below the existing rows on the Display page:
- "Screensaver clock", with label `ClockFace.face-label + " ›"` and `clicked => { ClockFace.open-picker(); }`;
- "Preview screensaver", with `clicked => { ClockFace.preview(); }`.

Add `ClockFace` to the import. No `tv_nav` change (PS5's Settings focus table is the left rail only).

### 4.5 `crates/app/src/tv_nav.rs`

1. **`page_name`:** add `Page::ClockFacePicker => "clock_face_picker",`.
2. **`hint_for`:** add `Page::ClockFacePicker => "OK Use this face · ‹ › Pick · Back Cancel",`.
3. **`tile_rects`:** right after the `if matches!(page, Page::QuickSwitchPicker) { … }` early return, add:
   ```rust
   if matches!(page, Page::ClockFacePicker) {
       return (0..4).map(|i| Rect { x: 296.0 + i as f32 * 336.0, y: 420.0, w: 320.0, h: 220.0 }).collect();
   }
   ```
4. **Every other `match page`** that the compiler flags (`orbit_tile_rects`, `ps5_tile_rects`, `blades_tile_rects`, the Classic table in `tile_rects`) gets `Page::ClockFacePicker => Vec::new(),` next to its `Page::QuickSwitchPicker` arm. Any other flagged match gets the same treatment as its `QuickSwitchPicker` arm.
5. **Classic Settings rects:** after `rects.push(Rect { x: 96.0, y: 812.0, w: 840.0, h: 66.0 });  // 21: Quick switch`:
   ```rust
   rects.push(Rect { x: 96.0, y: 890.0, w: 644.0, h: 66.0 });  // 22: Screensaver clock
   rects.push(Rect { x: 752.0, y: 890.0, w: 184.0, h: 66.0 }); // 23: Preview screensaver
   ```
6. **Blades Settings rects:** after `… // 21: Quick switch` in `blades_tile_rects` (the rect y is the Slint y + 106, as for rows 19–21):
   ```rust
   rects.push(Rect { x: ox + 1168.0, y: oy + 758.0, w: 392.0, h: 56.0 }); // 22: Screensaver clock
   rects.push(Rect { x: ox + 1168.0, y: oy + 826.0, w: 392.0, h: 56.0 }); // 23: Preview screensaver
   ```
7. **`activate_tile`:**
   - Add a page arm next to `Page::QuickSwitchPicker => { … }`:
     ```rust
     Page::ClockFacePicker => {
         if let Some((id, _)) = tvdash_core::config::ScreensaverConfig::FACES.get(idx) {
             laptop.global::<crate::ClockFace>().invoke_choose_face((*id).into());
         }
     }
     ```
   - In the Display-tab `match item` (where `14 => …QuickSwitch…invoke_open_picker()`), add:
     ```rust
     15 => laptop.global::<crate::ClockFace>().invoke_open_picker(),
     16 => laptop.global::<crate::ClockFace>().invoke_preview(),
     ```
     Tiles 22 and 23 arrive as `item = idx - 7`, so they're 15 and 16.
8. **Open and close helpers**, next to `open_quick_switch_picker`:
   ```rust
   pub fn open_clock_face_picker(laptop: &LaptopWindow) {
       let cur = laptop.global::<crate::ClockFace>().get_face();
       let idx = tvdash_core::config::ScreensaverConfig::FACES
           .iter()
           .position(|(id, _)| *id == cur.as_str())
           .unwrap_or(0);
       STATE.with_borrow_mut(|s| {
           if !matches!(s.shell.current(), Page::ClockFacePicker) {
               s.shell.push(Page::ClockFacePicker);
           }
           s.shell.focused_tile = idx;
       });
       sync(laptop);
       crate::clock_face::refresh(laptop); // live previews right away
   }

   /// After a face is chosen: back to Settings › Display, focus on the row (Classic/Blades).
   pub fn close_clock_face_picker(laptop: &LaptopWindow) {
       let ui = laptop.global::<Display>().get_dashboard_ui();
       STATE.with_borrow_mut(|s| {
           if matches!(s.shell.current(), Page::ClockFacePicker) {
               s.shell.back();
           }
           if ui == "classic" || ui == "blades" {
               s.shell.focused_tile = 22;
           }
       });
       sync(laptop);
   }
   ```

`refresh` checks `TvUi.screen == "clock_face_picker"`. If `sync` doesn't set `TvUi.screen` straight away, call `refresh` again after the screen name updates. Check where `sync` sets the screen.

### 4.6 `crates/app/src/callbacks.rs`

Wire the three callbacks next to the `Intro` callbacks (`intro.on_set_enabled`, around line 1550). Use the same `send` closure and the `weak` pattern used there:

```rust
let cf = laptop.global::<crate::ClockFace>();
let weak = laptop.as_weak();
cf.on_open_picker(move || {
    if let Some(l) = weak.upgrade() {
        crate::tv_nav::open_clock_face_picker(&l);
    }
});
let weak = laptop.as_weak();
let s = send.clone();
cf.on_choose_face(move |face| {
    if let Some(l) = weak.upgrade() {
        let cfg = tvdash_core::config::ScreensaverConfig { clock_face: face.to_string(), ..Default::default() };
        crate::clock_face::apply_face(&l, &cfg);
        crate::bridge::toast(&l, &format!("Clock face · {}", cfg.face_label()));
        crate::tv_nav::close_clock_face_picker(&l);
    }
    s(Command::SetClockFace(face.to_string()));
});
let weak = laptop.as_weak();
cf.on_preview(move || {
    if let Some(l) = weak.upgrade() {
        l.global::<crate::TvUi>().set_ambient(true);
        crate::bridge::start_ambient(&l);
    }
});
```

If the local sender in that function isn't called `send`, or isn't cloneable that way, copy how the `on_set_enabled` handler gets its `s`.

### Check

```bash
cargo check -p tvdash
cargo test -p tvdash --bin tvdash tv_nav
```

### Commit message

```
Settings: screensaver clock face picker

Settings › Display gets "Screensaver clock" (opens a picker with live
previews of the four faces) and "Preview screensaver", in Classic,
PS5, Orbit and Blades. The picker is one shared sub-page with one
focus table, like Quick switch. The choice is saved as
[screensaver] clock_face.
```

---

## Commit 5: Remove the poster wall

1. **`crates/app/src/bridge/ambient.rs`:**
   - Delete `image_to_pixmap`, `build_poster_wall`, the constants (`COLS`, `ROWS`, `TILE_W`, `TILE_H`, `GAP`, `STEP_X`, `STEP_Y`, `REPEAT_H`, `WALL_W`, `WALL_H`) and the `use` lines that are now unused (`rand::seq::SliceRandom`, `Rgba8Pixel`, `SharedPixelBuffer`, maybe `Image` and `Model`).
   - In `start_ambient`, delete block `// 1. Poster wall` and block `// 3. Footer library count`. Keep `// 2. Up next block` and the `ambient_starts` counter.
   - Update the module doc comment to say it fills the screensaver's Up Next card.
2. **`crates/app/ui/state.slint`, `AmbientState`:** remove `wall`, `has-wall`, `repeat-height` and `footer-line`.
3. **Delete** `crates/app/ui/tv/ambient.slint` and `crates/app/ui/v3/ambient.slint`.
4. **`tiny-skia`:** `grep -rn tiny_skia crates` should now find nothing. Remove `tiny-skia.workspace = true` from `crates/app/Cargo.toml` and `tiny-skia = "0.11"` from the root `Cargo.toml`. Run `cargo check -p tvdash` so `Cargo.lock` updates, and include it in the commit.
5. **Keep `UiState.posters`.** `bridge/library.rs` uses it.
6. If `rand` is now unused in `crates/app` (`grep -rn "rand::" crates/app/src`), leave it. Removing a dependency that other code might use is out of scope.

### Check

```bash
grep -rn "TvAmbient\|V3Ambient\|has-wall\|footer-line\|build_poster_wall\|tiny_skia" crates   # expect no hits
cargo check -p tvdash
```

### Commit message

```
Screensaver: remove the poster wall

The clock screensaver replaced TvAmbient and V3Ambient. Remove the
poster wall renderer, the library footer, the two old screensaver
components and the AmbientState fields they used. tiny-skia was only
used by the wall, so it goes too. The Up Next data stays.
```

---

## Final verification

```bash
cargo build --release
cargo clippy --workspace --all-targets   # no new warnings in the files you touched, no errors
cargo test --workspace                   # all pass
```

Compare clippy against `development` (`git stash; cargo clippy …; git stash pop`). Only new warnings count.

**Manual checks on the TV.** Report each one as "needs checking"; don't mark it done.

1. Wait 5 minutes on Home in each Dashboard UI (Classic, PS5, Orbit, Blades). The clock screensaver appears, and any key closes it.
2. The Screensaver quick tile, the laptop button and Settings › Display › Preview screensaver all open it.
3. Settings › Display › Screensaver clock opens the picker with four live faces. ←/→ moves, OK saves (toast "Clock face · …") and returns to the row, and Back cancels. The choice survives a restart.
4. Each of the four faces at 1080p and 4K, in 12 h and 24 h. Seconds off hides the Digital seconds and the Chronograph second hand.
5. Set a weather location in another time zone: the screensaver's time and zone label match the Home clock.
6. With a sleep timer set, the info strip shows it, and the timeline has an accent marker at its end time.
7. With night mode on and the hours set to include now, the screen dims over 2 seconds.
8. The Up Next card shows a paused item or the next episode, and is absent when there's nothing.
9. A severe-weather takeover still closes the screensaver.

Then push and open a PR to `development`:

```bash
git push -u origin clock-screensaver
gh pr create --base development --title "Clock screensaver: SmartClock faces + face picker" \
  --body "Implements tvdash-clock-screensaver-agent.md: SmartClock's clock screen replaces the poster-wall screensaver in every UI, with a Settings › Display face picker."
```
