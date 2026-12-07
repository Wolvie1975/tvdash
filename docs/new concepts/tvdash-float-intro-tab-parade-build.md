# tvdash — Float startup animation: Tab parade (replaces Now Bar → nav)

**Date:** 2026-12-06 · **Applies to:** Float Dashboard UI (`dashboard_ui = "float"`) only.
**Replaces:** the Float intro in `tvdash-float-build.md` §10 (Startup · Now Bar → nav: 420×96 capsule with a play circle and loading bar that morphs into the nav). Where the two disagree, this doc wins.
**Unchanged:** the shared stage machine and rules in `tvdash-startup-animation-build.md` (§1 rules, §2 config, §3 stages, §7 `IntroGate`). Classic, Blades, PS5 and Orbit intros are not touched.

**Status:** implemented on branch `feature/float-intro-tab-parade` (commit `6b31109`, off `development` at `6e4e25e` / v1.10.1). The Slint compiler accepts it; it still needs a full build and a check on the TV.

Prototype: the in-chat "B · Tab parade" concept from 2026-12-05 (chosen over A · Frost bloom and C · Poster drift).

---

## 1. What it looks like

1. **Logo.** On the plain Float background, the letters of `tvdash` rise in one at a time, and the blue `FLOAT` tag follows. Under the wordmark, a row of dots fades in, **one dot per nav tab**: the active tab's dot is accent blue and the others are dim white. The dots pulse one after another, left to right.
2. **Hold.** If the data isn't ready yet, the dots keep pulsing at the same rhythm. The pulse *is* the loading indicator, so there's no progress bar.
3. **Reveal.** The wordmark lifts away. The dot row drops to the nav position, and each dot stretches into its tab, ending at the tab's exact width. The frost capsule fills in around them. The active dot turns into the white active-tab pill, the other dots go transparent, and the labels fade in. Then the background fades out and Home shows through.
4. **Done.** The intro layer is removed. Because the intro's tabs were built from the same labels, font and sizes as `FloatNav`, the intro ends on top of the real nav and nothing jumps.

Total about **3.9 s** on a normal load (2.2 s logo + 1.7 s reveal), down from 5.3 s.

---

## 2. Look (1920 × 1080 design units, scaled by `TvUi.u`)

| Item | Value |
|---|---|
| Background | `FloatTheme.bg` `#24272E`, full screen; fades out late in the reveal |
| Wordmark | `t v d a s h` as 6 separate letters, Manrope 84 / 700, `FloatTheme.text` · 22 px gap · `FLOAT` 28 / 700, 10 tracking, `FloatTheme.accent`, sitting on the baseline (14 px bottom padding) · centred, block centre y **450** |
| Dot | 24 × 24 circle · active tab: `accent` · others: `#FFFFFF73` at opacity 0.55 → 1.0 with the pulse |
| Dot row (logo / hold) | Centred, vertical centre y **640**, 22 px gap |
| Pulse | Dot size +10 px at the peak, 1.2 s period, each dot 50° behind the one before it (sequential wave) |
| Tabs (end) | Height 54, width = label preferred width + 42 px (same as `FloatNav`), 4 px gap |
| Active tab (end) | `FloatTheme.text` pill, label `#1B1E24` 19 / 700 |
| Other tabs (end) | Transparent, label `FloatTheme.text` 19 / 500 |
| Capsule (end) | Width = row + 16 px, height 70, radius 35, `FloatTheme.frost` with 1 px `frost-border`, shadow 40 blur / 16 y / `#00000066` · x centred, y = 1080 − 32 − 70 = **978** (same as `FloatNav`) |

Tab list (same as `nav.slint`): Home · Apps · Information · Library · Collections · (Sports, only when `SportsAlertsSettings.tab-visible`) · Settings. So the row has 6 or 7 dots.

No blur in the intro itself. Everything is size, position, colour and opacity.

---

## 3. Timeline (milliseconds)

`t` = ms since `logo` began. `r` = ms since `reveal` began. Easings: **std** = `cubic-bezier(0.4, 0, 0.2, 1)`, **rise** = `cubic-bezier(0.2, 0.8, 0.2, 1)`.

### 3.1 Logo phase (`logo`, ends at **2200**)

| Element | Start | Duration | Change |
|---|---|---|---|
| Letter *i* (i = 0–5) | 60 × i | 450 | opacity 0 → 1, y +40 → 0 (rise) |
| `FLOAT` tag | 420 | 450 | opacity 0 → 1, y +40 → 0 (rise) |
| Dot *i* | 700 + 80 × i | 300 | opacity 0 → 1 (ease-out) |
| Pulse | 0 | loop | runs from `animation-tick()` while the stage is `logo` or `hold` |

### 3.2 Hold (`hold`, only while data isn't ready, capped by `startup.max_hold_secs`)

The dots keep pulsing. Nothing else changes.

### 3.3 Reveal (`reveal`, ends at **1700** → `done`)

| Element | Start | Duration | Change |
|---|---|---|---|
| Letter *i* / `FLOAT` | 25 × i | 300 (opacity) / 400 (y) | opacity 1 → 0, y 0 → −30 (rise) |
| Pulse bump | 0 | 250 | fades to 0, so the pulse never fights the stretch |
| Capsule + row | 200 | 900 | y: centre 640 → top 978 (std) |
| Row gap | 200 | 900 | 22 → 4 px (std) |
| Dot *i* stretch | 200 + 30 × i | 900 | 24 × 24 → tab width × 54 (std) |
| Frost capsule | 550 | 500 | opacity 0 → 1 (ease-out) |
| Dot colours | 850 | 350 | active: accent → `text` · others: dim white → transparent |
| Labels | 1000 | 300 | opacity 0 → 1 |
| Intro background | 900 | 600 | opacity 1 → 0 (ease-out) |
| *Reveal ends* | 1700 | | → `done`: intro layer removed, real `FloatNav` is already in the same place |

```rust
// src/intro.rs — replaces the Now Bar values
Skin::Float => Duration::from_millis(2200), // logo_len   (was 2900)
Skin::Float => Duration::from_millis(1700), // reveal_len (was 2400)
```

---

## 4. How it's driven

Unlike the Orbit ripple and the PS5 tiles, **no Rust frame timer is needed**. Every move is a one-shot change per stage, so it is plain Slint `animate` blocks keyed on `Intro.stage`, like the old Float intro. The only repeating motion, the pulse, is computed from `animation-tick()` in Slint, the same way `setup/steps.slint` does it.

- The pulse value is **not animated**. It's multiplied by `pulse-amt`, an animated float that drops 1 → 0 at reveal. That stops the pulse cleanly without restarting an animation every frame.
- `animation-tick()` is only read while the stage is `logo` or `hold`, so nothing keeps redrawing after the reveal starts.
- Each dot's width is `base-w` (animated, drives the layout) and the visible dot is `base-w + bump` centred inside it. So the pulse never pushes the row around.
- The capsule wraps the dot row the whole time. It is invisible during logo/hold and moves with the row, so it is always the right width when its frost fades in.
- Intro **Off** (`Intro.instant`): every duration and delay is 0 ms and the stage goes straight to `done`, as today.
- **Preview** (Settings, Startup animation row) uses the shared `Intro.preview()` path, which is unchanged.

### 4.1 Slint (`ui/float/intro.slint`, rewritten)

```slint
import { SportsAlertsSettings, TvUi } from "../state.slint";
import { Intro, IntroStage } from "../shared/intro.slint";
import { FloatTheme } from "theme.slint";

component IntroTab inherits Rectangle {
    in property <int> index;
    in property <string> label;
    in property <bool> active;
    in property <bool> shown;    // logo / hold / reveal
    in property <bool> reveal;
    in property <float> pulse;   // 0..1, tick-driven (not animated)

    // Target = FloatNav tab width (label preferred width + 42px).
    property <length> tab-w: lbl.preferred-width + 42px * TvUi.u;
    property <length> dot: 24px * TvUi.u;

    property <length> base-w: reveal ? tab-w : dot;
    property <length> base-h: reveal ? 54px * TvUi.u : dot;
    animate base-w, base-h {
        duration: Intro.instant ? 0ms : 900ms;
        delay: Intro.instant ? 0ms : 200ms + index * 30ms;
        easing: cubic-bezier(0.4, 0, 0.2, 1);
    }

    property <float> pulse-amt: reveal ? 0.0 : 1.0;
    animate pulse-amt { duration: Intro.instant ? 0ms : 250ms; }
    property <length> bump: 10px * TvUi.u * pulse * pulse-amt;

    property <color> fill: reveal
        ? (active ? FloatTheme.text : #FFFFFF00)
        : (active ? FloatTheme.accent : #FFFFFF73);
    animate fill {
        duration: Intro.instant ? 0ms : 350ms;
        delay: Intro.instant ? 0ms : 850ms;
        easing: ease-out;
    }

    width: base-w;
    height: 54px * TvUi.u;
    opacity: shown ? 1.0 : 0.0;
    animate opacity {
        duration: Intro.instant ? 0ms : 300ms;
        delay: Intro.instant ? 0ms : (reveal ? 0ms : 700ms + index * 80ms);
        easing: ease-out;
    }

    Rectangle {
        width: base-w + bump;
        height: base-h + bump;
        x: (parent.width - self.width) / 2;
        y: (parent.height - self.height) / 2;
        border-radius: self.height / 2;
        background: fill;
        opacity: reveal || active ? 1.0 : 0.55 + 0.45 * pulse;
    }

    lbl := Text {
        text: label;
        font-family: FloatTheme.font;
        font-size: 19px * TvUi.u;
        font-weight: active ? 700 : 500;
        color: active ? #1B1E24 : FloatTheme.text;
        horizontal-alignment: center;
        vertical-alignment: center;
        opacity: reveal ? 1.0 : 0.0;
        animate opacity {
            duration: Intro.instant ? 0ms : 300ms;
            delay: Intro.instant ? 0ms : (reveal ? 1000ms : 0ms);
            easing: ease-out;
        }
    }
}

component IntroLetter inherits Rectangle {
    in property <string> ch;
    in property <int> index;
    in property <length> size;
    in property <color> ink;
    in property <length> spacing: 0px;
    in property <bool> shown;
    in property <bool> gone;

    property <length> dy: gone ? -30px * TvUi.u : shown ? 0px : 40px * TvUi.u;
    animate dy {
        duration: Intro.instant ? 0ms : (gone ? 400ms : 450ms);
        delay: Intro.instant ? 0ms : (gone ? index * 25ms : index * 60ms);
        easing: cubic-bezier(0.2, 0.8, 0.2, 1);
    }

    width: t.preferred-width;
    height: t.preferred-height;
    opacity: (shown && !gone) ? 1.0 : 0.0;
    animate opacity {
        duration: Intro.instant ? 0ms : (gone ? 300ms : 450ms);
        delay: Intro.instant ? 0ms : (gone ? index * 25ms : index * 60ms);
        easing: ease-out;
    }

    t := Text {
        y: dy;
        text: ch;
        font-family: FloatTheme.font;
        font-size: size;
        font-weight: 700;
        letter-spacing: spacing;
        color: ink;
        vertical-alignment: bottom;
    }
}

export component FloatIntroLayer inherits Rectangle {
    // Active nav tab (shell's eff-tab), so the bold label width matches FloatNav exactly.
    in property <int> eff-tab: 0;

    property <bool> is-idle: Intro.stage == IntroStage.idle;
    property <bool> is-logo: Intro.stage == IntroStage.logo;
    property <bool> is-hold: Intro.stage == IntroStage.hold;
    property <bool> is-reveal: Intro.stage == IntroStage.reveal;
    property <bool> is-done: Intro.stage == IntroStage.done;
    property <bool> shown: !is-idle;

    // 1200ms sequential pulse; only ticks while dots are on screen.
    property <float> phase: (is-logo || is-hold) ? animation-tick() / 1ms * 0.3 : 0;

    width: 100%;
    height: 100%;
    visible: !is-done;

    Rectangle {
        width: 100%;
        height: 100%;
        background: FloatTheme.bg;
        opacity: is-reveal ? 0.0 : 1.0;
        animate opacity {
            duration: Intro.instant ? 0ms : 600ms;
            delay: Intro.instant ? 0ms : 900ms;
            easing: ease-out;
        }
    }

    word := HorizontalLayout {
        x: (root.width - self.preferred-width) / 2;
        y: 450px * TvUi.u - self.preferred-height / 2;
        spacing: 0px;
        alignment: center;

        for c[i] in ["t", "v", "d", "a", "s", "h"]: IntroLetter {
            ch: c;
            index: i;
            size: 84px * TvUi.u;
            ink: FloatTheme.text;
            shown: root.shown;
            gone: root.is-reveal;
        }
        Rectangle { width: 22px * TvUi.u; }
        VerticalLayout {
            alignment: end;
            padding-bottom: 14px * TvUi.u;
            IntroLetter {
                ch: "FLOAT";
                index: 7;
                size: 28px * TvUi.u;
                spacing: 10px * TvUi.u;
                ink: FloatTheme.accent;
                shown: root.shown;
                gone: root.is-reveal;
            }
        }
    }

    property <length> gap: is-reveal ? 4px * TvUi.u : 22px * TvUi.u;
    animate gap {
        duration: Intro.instant ? 0ms : 900ms;
        delay: Intro.instant ? 0ms : 200ms;
        easing: cubic-bezier(0.4, 0, 0.2, 1);
    }

    capsule := Rectangle {
        property <length> cap-h: 70px * TvUi.u;
        width: row.preferred-width + 16px * TvUi.u;
        height: cap-h;
        x: (root.width - self.width) / 2;
        y: is-reveal ? 1080px * TvUi.u - 32px * TvUi.u - cap-h : 640px * TvUi.u - cap-h / 2;
        animate y {
            duration: Intro.instant ? 0ms : 900ms;
            delay: Intro.instant ? 0ms : 200ms;
            easing: cubic-bezier(0.4, 0, 0.2, 1);
        }

        frost := Rectangle {
            width: parent.width;
            height: parent.height;
            border-radius: self.height / 2;
            background: FloatTheme.frost;
            border-width: 1px;
            border-color: FloatTheme.frost-border;
            drop-shadow-blur: 40px * TvUi.u;
            drop-shadow-offset-y: 16px * TvUi.u;
            drop-shadow-color: #00000066;
            opacity: is-reveal ? 1.0 : 0.0;
            animate opacity {
                duration: Intro.instant ? 0ms : 500ms;
                delay: Intro.instant ? 0ms : 550ms;
                easing: ease-out;
            }
        }

        row := HorizontalLayout {
            x: 6px * TvUi.u;
            y: 6px * TvUi.u;
            height: 54px * TvUi.u;
            spacing: root.gap;

            for tab[i] in SportsAlertsSettings.tab-visible ? [
                { idx: 0, label: "Home" },
                { idx: 1, label: "Apps" },
                { idx: 7, label: "Information" },
                { idx: 2, label: "Library" },
                { idx: 3, label: "Collections" },
                { idx: 4, label: "Sports" },
                { idx: 5, label: "Settings" },
            ] : [
                { idx: 0, label: "Home" },
                { idx: 1, label: "Apps" },
                { idx: 7, label: "Information" },
                { idx: 2, label: "Library" },
                { idx: 3, label: "Collections" },
                { idx: 5, label: "Settings" },
            ]: IntroTab {
                index: i;
                label: tab.label;
                active: root.eff-tab == tab.idx;
                shown: root.shown;
                reveal: root.is-reveal;
                pulse: max(0, sin((root.phase - i * 50) * 1deg));
            }
        }
    }
}
```

### 4.2 Shell wiring (`ui/float/shell.slint`)

```slint
// 5. Startup intro layer (§10)
if Intro.stage != IntroStage.done: FloatIntroLayer { eff-tab: root.eff-tab; }
```

`eff-tab` is the shell's existing property. On a cold start it is 0 (Home). Passing it matters because the active label is bold (700) and the others aren't (500), so the active tab's width depends on which tab it is.

### 4.3 Rust (`src/intro.rs`)

Only the two Float timings in `IntroGate::logo_len` / `reveal_len` (§3.3), plus a test:

```rust
// in lengths_match_spec()
let float = IntroGate::new(Skin::Float);
assert_eq!(float.logo_len(), Duration::from_millis(2200));
assert_eq!(float.reveal_len(), Duration::from_millis(1700));
```

---

## 5. Keep in sync with `FloatNav`

The intro's tabs copy `nav.slint`, so it does **not** read the nav's layout at run time. If you change any of these in `nav.slint`, make the same change in `intro.slint`, or the hand-off at `done` will jump:

- the tab list, its order, or the Sports condition
- label font, size or weights (19 px, 700 active / 500 other)
- tab padding (`+ 42px`), tab height (54), gap (4), row inset (x 6, y 6)
- capsule height (70), bottom offset (32), side padding (`+ 16px`), shadow

A comment at the top of `intro.slint` points back here.

---

## 6. Remove (Now Bar leftovers)

All gone in the rewrite of `ui/float/intro.slint`:

- The 420 × 96 now-bar capsule, the 76 px accent play circle and `Icon` import.
- The 6 px loading bar, and with it the old "bar fills to 100 % in logo, then goes *back* to 90 % in hold" quirk.
- The hard-coded 930 × 68 nav target at (495, 979), which was a pixel or two off the real `FloatNav` (70 px tall at y 978, width set by its tabs).
- The old Float timings `(2900 ms, 2400 ms)` in `intro.rs`.

---

## 7. Files

```text
crates/app/
├─ src/intro.rs           # Skin::Float timings 2200 / 2400→1700 + test
└─ ui/float/
   ├─ intro.slint         # rewritten: IntroTab, IntroLetter, FloatIntroLayer
   └─ shell.slint         # passes eff-tab into FloatIntroLayer
```

---

## 8. Done when

- [ ] Cold start in Float plays the Tab parade. `--home`, Ambient exit and tab switches never do.
- [ ] The row has 6 dots with Sports hidden and 7 with Sports shown; the Home dot is the accent one.
- [ ] Dots pulse in a left-to-right wave and keep pulsing through a long hold (test with the server unplugged, capped at `max_hold_secs`), without the row shifting sideways.
- [ ] At reveal, the dots land exactly on the real nav tabs, and nothing jumps at `done`, at 1080p, 1440p and 4K.
- [ ] Labels and the white active pill match the real nav (weight, size, colour) in the last frame of the reveal.
- [ ] A key press during the logo skips to reveal when data is ready.
- [ ] Startup animation **Off**: Home appears with no motion.
- [ ] Preview in Float Settings replays it and returns focus to Preview.
- [ ] Smooth at 4K on the laptop; CPU drops back after the intro (the pulse stops ticking at reveal).
- [ ] `cargo test -j 2 -p tvdash -- lengths_match_spec` passes; other skins' intros are unchanged.

---

## 9. Possible follow-ups (not in this build)

- **Home rise-in.** Float Home currently has no `IntroRise` wrappers, so the page just appears as the background fades (from r = 900). Wrapping the hero, the Now Bar and the first rows in `IntroRise` with delays of about 950–1200 ms would match the other skins.
- **Shared tab list.** Move the tab list into one exported model (in `state.slint` or `nav.slint`) used by both `FloatNav` and the intro, so §5 can't drift.

---

## Change log

| Date | Change |
|---|---|
| 2026-12-06 | Created. Tab parade chosen over Frost bloom and Poster drift (all three prototyped in chat on 2026-12-05), because its pulse doubles as the hold state and its dots *become* the nav tabs, so the hand-off is exact. Replaces `tvdash-float-build.md` §10. Implemented on `feature/float-intro-tab-parade` (`6b31109`) |
