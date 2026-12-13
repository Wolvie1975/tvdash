# tvdash — Ticker v2 (Strip style + style button) and Windows → Edge: build spec for a coding agent (2026-12-11)

Two changes in one branch:

- **Part A — Ticker v2.** The ticker gets a second style, **Strip** (concept B): a 72 px band *below* a slightly shrunk picture, next to today's **Float** (concept D, the floating bar). A new **style button** in the playback controls (Plex HUD and the Brave back pill) swaps between them, and Settings › Ticker gets a **STYLE** capsule and a **live preview** of the real ticker (from Settings concept 2).
- **Part B — Windows uses Edge.** On Windows, tvdash always opens streaming apps in **Microsoft Edge**, never Brave, and the UI names the browser it really uses.

**Builds on:** `docs/ticker/ticker-build-spec.md` (v1, built). Everything there still applies unless this spec changes it.

- **Concepts:** design canvas https://claude.ai/artifact/QxHxP1qWQfFTuRjKpRTpVg. Pictures and markup are in [`concepts/`](concepts/): **`Slim.png` / `Slim.dc.html` is Strip** (concept B), **`Float.png` / `Float.dc.html` is Float** (concept D). The playback-control buttons are described in §A4 (no artboard).
- **Base:** branch `bugfix/paper-fix` (from `development` at `c96e9ba`, v1.15.1). This work goes on that branch, after its Paper fixes.
- Sizes are px at **1920×1080**; scale with `TvUi.u` in Slint, CSS px in the extension.

---

## Reference pictures

The pictures are rendered from the canvas artboards; the `.dc.html` beside each one has the exact sizes and colours (inline styles). **Headlines and scores in them are sample data.** Take from each only what the table under it says.

### Strip — concept B (`concepts/Slim.png`, `Slim.dc.html`)

![Concept B: Strip — picture shrunk to 1920 × 1008, 72 px band below it](concepts/Slim.png)

| Take from it | Don't take |
|---|---|
| The layout: picture in the top **1008 px**, a **72 px band** under it, full width, no rounding; the square accent block on the left; the clock cell with a divider on the right; mixed chips (league / NEWS) in one crawl | The sample progress bar and labels in the "video" area (they stand in for the site's own player). Chip, text and meta sizes: use v1's (same as Float) so both styles show the same thing |

### Float — concept D, today (`concepts/Float.png`, `Float.dc.html`)

![Concept D: Float — rounded bar 12 px above the bottom edge, over the full picture](concepts/Float.png)

Already built (v1). Here for comparison: Strip must carry the **same items, chips and clock** as this bar, just laid out as a band.

### Live preview — from Settings concept 2 (`concepts/SettingsPreview.png`, `SettingsPreview.dc.html`)

![Settings concept 2: the LIVE PREVIEW panel at the top shows the real bar over a stand-in picture](concepts/SettingsPreview.png)

| Take from it | Don't take |
|---|---|
| **Only the top panel:** a dark "picture" panel with the `LIVE PREVIEW` kicker and the ticker running along its bottom (§A5.1) | The two cards (Live scores, Headlines) and the bottom strip: Settings stays concept 3 (below). The "Teams I follow" wording: follows were removed in v1 |

### Settings › Ticker — concept 3, today (`concepts/SettingsBubbles.png`, `SettingsBubbles.dc.html`)

![Settings concept 3: source bubbles, the focused bubble's panel, capsules](concepts/SettingsBubbles.png)

Already built (v1). v2 adds a **STYLE** capsule to the capsule row (§A5) and the **live preview panel under the capsules** (§A5.1).

---

## 0. Decisions (Jason, 2026-12-11)

| Topic | Decision |
|---|---|
| Styles | **Float** (concept D, today's bar) and **Strip** (concept B: a 72 px band under the picture, which shrinks to make room) |
| Where to switch | A **style button in the playback controls**, next to the existing Ticker on/off button: Plex player HUD **and** the back pill (Brave on Linux, Edge on Windows). Also a **STYLE** capsule in Settings › Ticker. The yellow badge on the bar stays decorative |
| What the switch changes | The saved setting `[ticker] style`. One style for every player; the HUD/pill button and the Settings capsule always agree |
| Live preview | Settings › Ticker shows the real ticker in a preview panel under the capsules (from Settings concept 2), following every setting as you change it |
| Settings layout | **Ticker becomes its own Settings section**, split from "Sports & ticker"; Sports keeps only the Show Sports tab toggle (§A5) |
| Hide toggle | Unchanged: Ticker on/off (HUD tile 10, pill button, F8) hides and shows whichever style is set; it resets when the video or app ends |
| Brave sites that won't shrink | They show **Float** instead, automatically, and the style button says so (§A3.3) |
| Windows browser | **Edge always.** Brave is never picked on Windows, even for an old Brave-made profile. Fallback if Edge is somehow missing: Chrome |
| Browser name in the UI | Every "Brave" in user-facing text becomes the real browser's name (Edge on Windows, Brave on Linux) |
| Screens | **One screen only: the TV.** The two-screen layout (laptop dashboard + TV) is switched off first, in its own commit (`Layout: switch off two screens`): Auto means TV only (or Deck on a Steam Deck), an old `layout = "dual"` loads as TV only, and "Dual" leaves Settings and setup. Its window code stays, unused, for a later second-screen feature. So the ticker only needs to work in the TV-only layout, and Metro's extra dashboard ticker (`metro/shell.slint`, outside the video block) is removed: the ticker only ever shows over the playing content |
| Steam Deck UI | **Out of scope** for Part A: no Strip, no style button, no preview in Deck. Part B's browser-name text change still applies to Deck's Quit text |
| Old Brave profile on Windows | Fine to start Edge on a fresh `browser-edge` profile and sign in to each app again (§B1.1) |

## 1. Find these first

Answer each row in the repo, write the answers into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Where to look | Answer |
|---|---|---|---|
| Q1 | How `TickerBar` is positioned in each shell, and what `TickerState` exposes (`visible`, `available`, `hidden`, items, speed) | `ui/shared/ticker_bar.slint`, `ui/state.slint`, `crates/app/src/ticker.rs` | `TickerBar` is a full-size overlay mounted in each shell's full-screen video block after the `Image` and before the HUD (Metro 170, PS5 369, Orbit 327, Float 140, Paper 233). It draws only while `shown` = `TickerState.on && !hud-open && !next-ep-open && !sleep warning && !weather alert`. `TickerState`: `on`, `available`, `hidden`, `items`, `speed`, `clock`, `key`, callbacks `wrapped`, `toggle`. Set from `TickerFeed` in `bridge/ticker.rs::forward` (`on` = over Plex && `feed.visible()`). **Also:** Metro mounts a second `TickerBar` outside the video block (`metro/shell.slint:149`, `if !root.is-picker`). **The TV window (`tv.slint`, dual-screen layout) has no `TickerBar`**: the ticker over Plex exists only in the TV-only layout |
| Q2 | The HUD row layout: x / width of tiles 0–10 at 1920 (tile 10 Ticker is at x 1564, w 132), the panel's right edge, and the HUD rects in `tv_nav.rs` | `ui/shared/player_hud.slint`, `rg -n "hud" crates/app/src/tv_nav.rs` | Panel is 1728 wide, centred (x 96 at 1920); tiles start at x 32 in the panel, 16 apart; widths 120 · 140 · 120 · 120 · 140 · 156 · 140 · 140 · 140 · 156 · 132; tile 10 ends at 1696 = the panel's right padding. **No room for tile 11:** with tiles 10 and 11 at 120 it ends at 1820, 124 over; taking that from tiles 8 and 9 leaves them 78 and 94 wide. **Decision needed (see §A4).** `tv_nav.rs` has no HUD rects: ← → step through tile indexes (`last` = 10 or 9, line ~4297) and OK dispatches by index |
| Q3 | Settings capsules: tiles 14–18 (SHOW OVER, SKIP IN, HEADLINES FROM, SPEED, SPORTS TAB) and `tv_nav::ticker_settings_rects` | `ui/shared/ticker_settings.slint`, `tv_nav.rs` | As stated: bubbles 7–13, capsules 14–18 at pane y 456, h 76, `(w − 64) / 5`. Pane height 532. `activate_ticker_setting` (18 = Sports tab). Pane origins in `tv_nav.rs`: Metro (710, 286, w 1130), Orbit (560, 252, w 1250), Float (672, 140, w 1126), PS5 (540, 150, w 1284); Paper uses its own rects |
| Q4 | How `pill.js` builds the ticker bar, its `.tk-btn` and the `/ticker` state it reads (`TickerHttpState` in `home_cmd.rs`) | `extras/back-pill/pill.js` ~line 445–630, `crates/app/src/home_cmd.rs` | `.tk-btn` is a pill button (`right: 640px`) in the shadow root. `TickerHttpState`: `show`, `available`, `hidden`, `site`, `key`, `speed`, `rev`, `items` |
| Q5 | Is the libmpv render size fixed at the window size, or does it follow the `Image` it's shown in? (Decides §A2's render-size step) | `crates/app/src/video.rs` | **Fixed at the window size** (`render_frame(window().size())`, lines ~257 and ~292). So §A2's render-size step is needed: render at window height − 72 × scale while `reserve` is true |
| Q6 | Every user-facing "Brave" string (Slint, Rust, JS, setup) | `rg -n '"[^"]*Brave' crates/app/ui crates/app/src extras --glob '!*test*'` | Deck `settings.slint:316`; Float `apps.slint:101`, `quit_dialog.slint:71`, `settings.slint:175`; Metro `settings.slint:118`, `:822`; **Paper** `settings.slint:115`, `:156` (upper case, missed by a case-sensitive search); `controller.rs:2950` (Widevine hint, stays); `pill.js:666`. `setup/scan.rs:321` already has a browser display-name helper |
| Q7 | On a **Windows** machine with current Edge: does Edge still honour `--load-extension` for the back pill? | Launch tvdash on Windows, open any app, look for the pill (§B3) | **Yes** (2026-12-11, Edge 158.0.4370.61): with only `--load-extension`, the back pill's `worker.js` service worker loads in a fresh profile. **Correction (live test, same day):** once Edge's feature rollout reaches the profile (from about its second start), Edge switches the pill off with `DISABLE_UNSUPPORTED_DEVELOPER_EXTENSION` (feature `msTieUnpackedExtensionsToDevMode`). tvdash passes `--disable-features=msTieUnpackedExtensionsToDevMode` to Edge, which keeps it on (checked with `edge://extensions-internals`). B-3 is still skipped |
| Q8 | Height of the new Settings › Ticker section at 1080p in each UI, from the pane's top (for §A5.1's preview: 756 px for full size, 716 with the smaller options panel) | each UI's `settings.slint` where `TickerSettingsPane` is mounted | Room from the pane's top at 1080p: **Metro 718** (section 780, pane at y 62) → compact panel, preview 200. **Paper 650** (right panel 742, pane at y 88, 4 px margin) → compact panel, preview 134. **Float 820** (Flickable 60 + 900, pane at y 140), **Orbit 808** (Flickable bottom 1060, pane at y 252), **PS5 930** (pane at y 150 to the bottom) → full-size panel, preview 200. Blades (not in the default build): compact |
| Q9 | How each UI lists its Settings sections (ids, labels, sub-lines, order) and how `tv_nav.rs` maps them to tiles and rects | each UI's `settings.slint` (`settings-tab`, Metro `sec`), `rg -n "settings" crates/app/src/tv_nav.rs` | Every UI has **seven section tiles, 0–6** (display, accounts, sites, sports, server, diagnostics, changelog; `tv_nav.rs` ~3660), and each section's contents start at **tile 7** (accounts `idx - 7`, sites 7/8, ticker 7–18, Metro weather `7 + n`, …). A Ticker section means 8 section tiles and every content tile id moving up by one, in `tv_nav.rs` (~34 places) and the UIs' `settings.slint` (Metro ~33, Paper ~7) and `ticker_settings.slint`. Mechanical, but it touches every Settings page: do it with one shared constant (first content tile = 8) |

## Ground rules

- Follow **`GEMINI.md`**, except that on this branch the agent **may run `cargo` itself** (Jason's OK, 2026-12-11): always `-j 2`, one crate at a time, lightest first, never `--workspace`. Dev loop with one UI (`--no-default-features --features ui-metro`). Test every UI before the PR.
- Editing `extras/back-pill/` needs a browser restart to take effect.
- One commit per section, in order. No refactors or `cargo fmt` outside touched lines. **Hover = focus** on every new control.
- Windows-only code goes behind `#[cfg(windows)]` / `cfg!(windows)` as the existing browser code does; Linux behaviour must not change except the label in §B2.

---

# Part A — Ticker v2: Strip style and the style button

## A1. Config

```rust
// crates/core/src/config.rs — TickerConfig
/// "float" (concept D, the floating bar) | "strip" (concept B, a band under a shrunk picture).
pub style: String,
```

Default `"float"` (today's behaviour). Unknown values fall back to `"float"` (unit test). Add `TickerConfig::is_strip(&self) -> bool`.

```toml
[ticker]
style = "float"   # or "strip"
```

## A2. Strip over Plex (Slint)

Matches `concepts/Slim.png`, but keep **today's bar contents and type** (badge, chips, text, meta, clock) so both styles show the same thing.

| Part | Float (today) | Strip |
|---|---|---|
| Video `Image` area | Full 1920 × 1080 | **1920 × 1008**: top-aligned, `image-fit: contain`, black behind (16:9 video ends up 1792 × 1008, centred) |
| Bar | Rounded floating bar, 12 px from the bottom, inset 64 | **Band** `y: 1008, height: 72`, full width, no radius, no inset. Fill `#0B0D10`, 2 px top line `rgba(255,255,255,.10)` |
| Badge | 48 circle | **72 × 72 square** block at the left (accent fill, same TV icon 32 px), like concept B |
| Clock | Pill on the right | **160 px cell** on the right, 2 px left divider `rgba(255,255,255,.08)`, same type |
| Crawl, chips, text, meta | as v1 | same as v1 |
| Subtitles | `sub-margin-y` raised by +54 while the bar shows | **No raise**: the subtitles are part of the shrunk picture and sit above the band already. Put `sub-margin-y` back to its default while Strip is in use |

- Add `TickerState.strip: bool` (from `style`), and in each shell's video block (`ui/{metro,ps5,orbit,float,paper}/shell.slint`, Q1) give the `Image` `height: TickerState.reserve ? parent.height - 72px * TvUi.u : parent.height`.
- **`TickerState.reserve`** = Strip style **and** the ticker covers this video **and** isn't hidden. Note it does **not** depend on the HUD: while the HUD is open the band stays reserved (the HUD covers it), so the picture doesn't jump in size every time the HUD opens or closes. Only the hide toggle, the style switch, and the video ending resize the picture.
- When the loop is empty (no items yet), keep the band reserved but draw it with just the badge and clock, so the picture doesn't jump when the first items arrive.
- If Q5 says the libmpv render target follows the window, render at 1920 × 1008 while `reserve` is true, so the video isn't scaled down twice. If it already follows the `Image`, do nothing.
- Resize with a 200 ms ease on the `Image` height and the band's opacity, so hiding or switching doesn't snap.

## A3. Strip over streaming apps (back pill)

### A3.1 Shrinking the page

When `/ticker` says the style is Strip and the bar should show, `pill.js` adds a stylesheet to the page (in its own `<style id="tvdash-strip">`, added to `document.documentElement`, removed when Strip turns off or the bar hides):

```css
/* Strip: the page gets the top 1008 px, the band gets the rest. */
html, body { overflow: hidden !important; }
body {
  position: fixed !important;
  inset: 0 0 72px 0 !important;     /* top right bottom left */
  height: auto !important;
  transform: translateZ(0) !important;  /* makes body the box that position:fixed players size against */
}
```

- `guard.js` already stops true full screen (v1 §7.2). That stays: true full screen would put the player above everything again.
- The band itself is the v1 bar restyled to §A2's Strip column, `position: fixed; left: 0; right: 0; bottom: 0; height: 72px`, in the pill's shadow root, **outside** `body` (the shadow host is on `document.documentElement`, as today), so the shrink doesn't move it.
- Fade/hide rules from v1 still apply (pill showing, Quick switch, sleep card, weather takeover). While the band is faded for the pill, **keep the page shrunk** (same no-jump rule as §A2).

### A3.2 Checking it worked

Some players size themselves to the screen (`100vh`, `screen.height`) and ignore `body`, and some only create their `<video>` after a few seconds. After applying the stylesheet, again 2 s later, on every `resize`, and whenever a `<video>` fires `playing` (listen in the capture phase on `document`, so late players are caught):

```js
// The biggest playing video must end above the band (2 px slack).
const v = [...document.querySelectorAll('video')].sort((a, b) =>
  (b.clientWidth * b.clientHeight) - (a.clientWidth * a.clientHeight))[0];
const ok = !v || v.getBoundingClientRect().bottom <= innerHeight - 72 + 2;
```

If `ok` is false twice in a row, **remove the stylesheet, draw Float for this site**, and report it: `POST /ticker {"action":"strip_unsupported","site":"…"}`. tvdash keeps a per-run set of such sites (not saved to config) and returns `"strip_ok": false` for them in `GET /ticker`.

### A3.3 What the user sees on such a site

- The bar shows as Float.
- The style button (§A4) still switches the saved setting, but on this site it reads **`Strip · not here`** (dimmed) when Strip is chosen, so it's clear why the picture didn't shrink.
- Note each such site in the PR (§A7 check 4).

### A3.4 `/ticker` additions

`TickerHttpState` (`home_cmd.rs`) gains `style: "float" | "strip"` and `strip_ok: bool` (false for sites in the unsupported set). `POST /ticker` accepts `{"action":"style"}` (flip and save) and `{"action":"strip_unsupported","site":"…"}`.

## A4. The style button (playback controls)

Sits **next to the Ticker on/off button** in both places and does the same thing: flips `[ticker] style` between `float` and `strip`, saves the config, and redraws at once.

| | Plex player HUD | Back pill (streaming apps) |
|---|---|---|
| Where | New **tile 11**, right after tile 10 (Ticker) | New button left of `.tk-btn`, same style |
| Shown when | `TickerState.available` (same as tile 10) | `available` from `/ticker` (same as `.tk-btn`) |
| Label | `Float` or `Strip` (the current style) | same, or `Strip · not here` (§A3.3) |
| Icon | **Float:** a screen outline with a short rounded bar inside, near its bottom. **Strip:** a screen outline with a bar *below* it. 24 px stroke icons, added to `icons.slint` as `ticker-float` / `ticker-strip` | Same two icons as inline SVG |
| When the ticker is hidden | Still works, dimmed (`Theme.text-secondary`), so you can choose a style before showing it | same |
| Action | `TickerState.toggle_style()` → `ticker::set_style()` | `POST /ticker {"action":"style"}` |

- **HUD room (Q2), decided 2026-12-11:** there's no room for a twelfth tile, so **the -10s and +30s tiles are removed** (Jason scrubs instead: the progress bar stays draggable, and ← / → with the HUD closed still jump −10 s / +30 s). The row becomes, left to right: **0 Play/Pause · 1 Stop · 2 Home · 3 Subtitles · 4 Audio · 5 Sleep · 6 Next ep · 7 From start · 8 Ticker · 9 Style**, all at their current widths (Ticker and Style 132), 16 apart from x 32; it ends at x 1572 of the panel's 1696. Renumber everywhere the HUD uses tile indexes: `tv_nav.rs` (← → range, OK dispatch, "OK opens the HUD on Play/Pause"), the shells' click-to-open (`focused-tile = 1` → `0`), the track-menu focus (Subtitles 3, Audio 4) and the tests. The tile numbers in the rest of this section (10 Ticker, 11 Style) mean these new 8 and 9.
- **Remote key:** none new. The arrow keys reach tile 11 in the HUD; in Brave the pill buttons are mouse targets (as `.tk-btn` is today).
- No toast. The button label and the picture changing are the feedback.

## A5. Settings › Ticker (its own section)

**Split today's "Sports & ticker" Settings section into two sections** in Metro, PS5, Orbit, Float and Paper (Jason, 2026-12-11), so the ticker pane and its live preview get the whole section height:

| Section | Contents |
|---|---|
| **Sports** (same place in the list as today's "Sports & ticker") | Just the **Show Sports tab** toggle, drawn as each UI's normal settings row (Paper already has this row). Sub-line in UIs that show one, e.g. Paper: `SPORTS TAB ON` / `OFF` |
| **Ticker** (new, right after Sports) | `TickerSettingsPane` at the top of the section, then the live preview (§A5.1). Sub-line e.g. Paper: `FLOAT · STREAMING + PLEX` (style · show over) |

- **Capsules:** SPORTS TAB leaves the pane (it's now the Sports section's row), and **STYLE** (`Float` / `Strip`, OK flips it) takes its place after SPEED: SHOW OVER · SKIP IN · HEADLINES FROM · SPEED · **STYLE**. Still five capsules, `(width − 64) / 5` wide, tiles 14–18, so `tv_nav::ticker_settings_rects` keeps its geometry; only tile 18's action changes. Update the comment at the top of `ticker_settings.slint` (it still says "Sports & ticker" and lists Classic).
- STYLE reads and writes the same `[ticker] style`, so it always matches the HUD and pill buttons.
- **Navigation:** add the new section id (e.g. `settings-tab == "ticker"`, Metro `sec == "ticker"`) wherever the section list, its tile ids and its focus rects live (`tv_nav.rs` and each UI's `settings.slint`); ↑ ↓ through the list reaches it, hover = focus, and Sports keeps working with one row. Find these first (Q9).
- Sports section in PS5, which has no section titles: the one row at y 0.

## A5.1 Live preview (from Settings concept 2)

Settings › Ticker gets a **live preview** of the real ticker, as in `concepts/SettingsPreview.png` (the preview panel at the top of that concept), added to the chosen bubbles layout (concept 3).

| Part | Spec |
|---|---|
| Where | A panel **under the capsules**, full pane width, 24 px below them, filling the rest of the Ticker section: height `min(200, room)`, where room is what's left at 1080p (Q8). If room is under 200, shrink the options panel from 170 to 130 first, then let the preview shrink, **not below 130** (Paper is expected to land around there). Never scroll |
| Frame | Radius as the UI's other panels; a dark "picture" fill (`#1E232D`) standing in for video; a small kicker top-left, 18 / 700 letter-spacing 3, muted: `LIVE PREVIEW` |
| Contents | The **real** ticker, not a picture of one: the same `TickerBar` component and the same loop the player uses, crawling at the chosen speed. **Float:** the rounded bar 12 px above the panel's bottom, inset 24. **Strip:** the band along the panel's bottom edge, full width, with the "picture" area above it ending where the band starts |
| Follows the settings | Instantly, without leaving the page: turning a source bubble on or off rebuilds the loop (the counts and the preview change together); STYLE switches Float ↔ Strip; SPEED changes the crawl speed; SHOW OVER = Off dims the preview to 40 % with the line "The ticker is off" |
| Empty | No items yet (still fetching, or every source off): the bar shows only the badge and clock, plus "Nothing to show yet" in the crawl area |
| Data | The same one-off fetch the Settings page already does for the bubble counts (v1 §6), refreshed when sources or HEADLINES FROM change. No polling while the page is open |
| Focus | Not focusable (display only), so the remote's ↓ from the capsules goes nowhere new |
| Cost | The crawl runs only while Settings › Ticker is on screen (the component isn't instantiated otherwise), at the same 30 fps cap as v1 §7.3 |

Implementation note: give `TickerBar` an `in property <bool> preview` (draw inside its parent's box instead of the full screen, ignore `TickerState.visible` / `hidden` / HUD rules) and an `in property <bool> strip` override, so the same component serves the player and the preview. In PS5, Orbit, Float, Metro and Paper the preview sits in the shared `ticker_settings.slint`, so it appears in every UI at once.

## A6. Commits (Part A)

| # | Commit | Contents |
|---|---|---|
| A-1 | `Ticker: style setting` | §A1, `TickerState.strip` / `reserve`, `toggle_style`, `/ticker` fields and actions (§A3.4), unit tests (default, unknown value, flip, reserve truth table) |
| A-2 | `Ticker: Strip over Plex` | §A2 in Metro, PS5, Orbit, Float and Paper shells; `sub-margin-y` rule; Q5 render size |
| A-3 | `Ticker: Strip over streaming apps` | §A3 in `pill.js` (stylesheet, band, check, fallback) |
| A-4 | `Ticker: style button in the playback controls` | §A4 HUD tile 11 + icons + `tv_nav.rs`, pill button |
| A-5 | `Settings: Ticker section, STYLE capsule and live preview` | §A5 (split Sports / Ticker, STYLE replaces SPORTS TAB) and §A5.1 |

## A7. Manual checks (report in the PR)

1. **Plex, Strip:** the picture shrinks to the top 1008 px and the band sits under it; subtitles sit inside the picture, above the band. Open and close the HUD: the picture **doesn't** change size. Hide with tile 10 / F8: the picture grows back to full height; show again: it shrinks back.
2. **Style button:** HUD tile 11 and the pill button flip Float ↔ Strip instantly, their labels and icons follow, and Settings › Ticker › STYLE shows the same value afterwards (and the other way round).
3. **Hidden + style:** with the ticker hidden, the style button is dimmed but still switches; showing the ticker uses the new style.
4. **Brave, Strip** on YouTube TV, Netflix, Hulu, Disney+, Prime Video, Apple TV, Tubi, Crunchyroll, Fandango at Home and YouTube: for each, record **shrinks / falls back to Float**, and that the player's own controls still work. Sites that fall back show `Strip · not here`.
5. **Performance** (v1 §7.3) for Strip as well as Float: Plex 4K HEVC and YouTube best quality, ticker on vs off, ≤ 0.1 % extra dropped frames.
6. All five UIs (Metro, PS5, Orbit, Float, Paper): HUD tile 11 reachable by arrows and hover; Settings lists **Sports** and **Ticker** as separate sections, both reachable; the Sports tab toggle still works from Sports; STYLE capsule reachable; nothing clipped at 1080p, 1440p or 4K.
7. **Live preview:** in Settings › Ticker, the preview crawls with real items; turning a bubble off removes its items from the preview; STYLE flips it between Float and Strip; SPEED changes it; SHOW OVER Off dims it. Leaving the page stops it (no SQL or CPU use afterwards).

---

# Part B — Windows: always Edge

Today on Windows `resolve_binary` (`crates/player/src/browser.rs`) picks **Edge → Brave → Chrome**, but picks **Brave first if the profile folder was made by Brave** (`find_windows_browser(is_brave_profile(profile))`). Some UI text also says "Brave" on every platform.

## B1. Picking the browser (`crates/player/src/browser.rs`)

| Configured `[browser] binary` | Windows result |
|---|---|
| `auto`, empty, or `brave-browser` (an old Linux default copied over) | **Edge.** If Edge isn't found, **Chrome**. Never Brave |
| A full path or `.exe` name the user typed | Used as given (escape hatch). Log `warn!` if it's Brave: "tvdash on Windows is meant to use Edge; [browser] binary points at Brave" |

- Remove the `prefer_brave` parameter and the Brave entry from `find_windows_browser`; keep Edge (App Paths, then Program Files) then Chrome.
- The `warn!` when nothing is found becomes "no Edge or Chrome found; set [browser] binary in config.toml".
- Linux is unchanged: `auto` → `brave-browser`.
- Update the doc comments here and on `BrowserConfig::default` ("Windows: `auto` picks Edge, then Chrome").

### B1.1 An old Brave profile

Edge must not open a profile Brave created. On Windows, when the resolved browser is Edge (or Chrome) and `is_brave_profile(profile_dir)` is true:

- Use a sibling folder instead: `<profile_dir>-edge` (e.g. `~/AppData/Local/tvdash/browser-edge`), created if missing. Don't delete or touch the Brave one.
- Log once at `info!`: "Brave profile found at …; Edge uses … instead (sign in to each app once)".
- Do it in one helper, `pub fn effective_profile(binary: &str, profile: &Path) -> PathBuf`, and use it everywhere the profile path is passed to the browser.

Unit tests (they can run on Linux by testing the pure parts): Brave `Local State` → sibling path; non-Brave → same path; mapping of `auto` / `brave-browser` / explicit paths with a fake "found browsers" list.

## B2. The browser's name in the UI

Every user-facing "Brave" (Q6) uses the real name from `tvdash_player::browser::display_name(&resolved_binary)` ("Edge", "Brave", "Chrome").

- Add `in property <string> browser-name: "Brave";` to the `Dash` global in `ui/state.slint`, set once at start-up from the resolved binary.
- Replace the hard-coded text, for example:
  - `"Stops playback · closes Brave · asks first"` → `"Stops playback · closes " + Dash.browser-name + " · asks first"` (Float and Metro Settings)
  - Quit dialog `"… Brave closes too."` (Float), Apps `"opens full screen in Brave"` (Float), Metro's `"Stops playback and closes Brave."`, Deck's `"…closes Brave."`
- `controller.rs` Widevine hint: keep it Brave-only (it's about Brave's Widevine prompt); Edge needs no hint.
- `pill.js`: the message "Brave is still running an older part of this extension…" becomes "The browser is still running…" (the extension can't know tvdash's setting; keep it generic).
- Code comments and log lines may keep saying Brave where they mean Linux; only user-facing text must change.

## B3. The back pill in Edge (Q7)

**Answered (Q7): Edge 158 loads it, with `--disable-features=msTieUnpackedExtensionsToDevMode` (see Q7), so B-3 is not built.** Kept below in case a later Edge drops the flag or that feature switch.

Also found in the live test: on a **new** profile Edge exits right after launch and carries on in a fresh process. tvdash then finds the process that owns the profile (Chromium's `Chrome_MessageWindow`, titled with the profile path) and follows it, so F12 and the pill can still close it.

Newer branded Chrome builds ignore `--load-extension`; Edge may too. Check on Windows (Q7):

- **If Edge loads it:** nothing to do.
- **If Edge ignores it:** the pill, ticker, Quick switch and sleep card won't appear in Edge. Then:
  1. First-run setup (`crates/app/src/setup/`): on Windows, add a step after the browser check, **"Add the tvdash extension to Edge"**, with the three actions in plain words: open `edge://extensions`, turn on **Developer mode**, **Load unpacked** → the folder path (shown, with a Copy button). The step is done when `GET /home` has been called by the extension once (the pill pings on load), so it ticks itself off.
  2. Settings › Diagnostics: a line **"Edge extension"** (✓ seen / ✗ not seen this run) with the same instructions.
  3. Report which case it was in the PR.

## B4. Commits (Part B)

| # | Commit | Contents |
|---|---|---|
| B-1 | `Windows: always use Edge for streaming apps` | §B1 + §B1.1 + tests |
| B-2 | `UI: name the real browser` | §B2 in every UI |
| ~~B-3~~ | ~~`Windows: Edge extension setup step`~~ | **Skipped:** Q7 found Edge 158 loads the pill by flag |

## B5. Manual checks

1. **Windows, fresh config:** apps open in Edge; the pill and ticker show (or §B3's setup step appears and, once followed, they do).
2. **Windows, old Brave profile** in `~/AppData/Local/tvdash/browser`: apps open in **Edge** with the `browser-edge` profile; the log has the info line; the Brave folder is untouched.
3. **Windows, Brave and Edge both installed, `binary = "auto"`:** Edge.
4. **Windows, explicit `binary = "C:\…\brave.exe"`:** Brave, with the warning in the log.
5. **Windows UI text:** Settings, Quit dialog and Apps say **Edge**. **Linux:** they still say **Brave**, and nothing else changed.

---

## Version and docs

**Minor** bump (new feature): `Cargo.toml`, `CHANGELOG.md` (`Ticker: Strip style and style button; Windows: always Edge`), `docs/fedora.md`, `docs/ubuntu.md`, `docs/fedora-install.txt`, `docs/status.md`, `releases/README.md` (`GEMINI.md`). Add a line to `docs/ticker/ticker-build-spec.md`'s change log pointing to this spec.

Tests for Jason (`GEMINI.md` order): `cargo test -j 2 -p tvdash-core`, `cargo test -j 2 -p tvdash-player`, `cargo test -j 2 -p tvdash -- --test-threads=1`.

## Done when

- [ ] Float and Strip both work over Plex and over streaming apps; sites that won't shrink fall back to Float and say so.
- [ ] HUD tile 11, the pill's style button and Settings › STYLE switch the style and always agree; the hide toggle is unchanged.
- [ ] Opening and closing the HUD never resizes the picture.
- [ ] Settings › Ticker shows a live preview that follows every setting instantly.
- [ ] No extra dropped frames beyond v1's limit in either style.
- [ ] On Windows, streaming apps always open in Edge (Chrome only if Edge is missing); an old Brave profile is left alone and a separate Edge profile is used.
- [ ] User-facing text names the real browser on each platform.
- [ ] The back pill works in Edge, by flag or by the setup step.

## Change log

| Date | Change |
|---|---|
| 2026-12-11 | Spec written. Decided: Strip (concept B) alongside Float (concept D); style button in the playback controls (HUD tile 11 + pill), plus a STYLE capsule; one style for all players; Brave sites that won't shrink fall back to Float; a live preview (from Settings concept 2) under the capsules in Settings › Ticker; Windows always uses Edge (Chrome fallback, Brave never), with a separate Edge profile if the old one was Brave's; UI names the real browser |
| 2026-12-11 | Review answers: build on `bugfix/paper-fix`; Steam Deck UI out of scope for Part A; the agent may run cargo (`-j 2`, per crate); Q7 answered (Edge 158 loads the pill by flag, B-3 skipped); fresh Edge profile and re-sign-in accepted; Strip check also runs on `<video>` `playing`; Classic dropped from §A5.1; Ticker gets its own Settings section (Sports keeps the Sports tab toggle; STYLE replaces SPORTS TAB as capsule 5); preview shrinks to fit, not below 130 |
