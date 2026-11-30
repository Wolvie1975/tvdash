# tvdash — TV idle screen: Suggestions (2026-11-29)

Replaces the plain TV idle screen in **two-screen mode** (dim clock, date, "Ready — pick something on the laptop") with a clock header, a row of six content suggestions and a row of app tiles. Design: option **C — Suggestions: content + apps** on https://claude.ai/artifact/BaeQeft4YiAQ86nxJxBu7K (options A and B are kept there for reference).

Everything shown comes from data tvdash already fetches. No new services.

---

## 1. Decisions

| Question | Decision |
|---|---|
| Interactive on the TV? | **No.** Display only: no focus ring, no hover, no click or key handlers. You still pick on the laptop |
| What it shows | **Content + apps**, always (no time-of-day switching, no setting) |
| How the six posters are chosen | **Fixed recipe**, one rule per slot (§4). A slot with nothing to show is dropped; the rest close up, left-aligned |
| Theme | Always Dark, like the current idle window (`tvdash-two-screen-build.md` §7) |

---

## 2. Files

```text
crates/app/
├─ src/shell_dual.rs            # TV idle window: swap the old layout for TvIdle
├─ src/idle_suggestions.rs      # NEW: builds the six slots + app list (§4, §5)
└─ ui/dual/
   └─ tv_idle.slint             # NEW: TvIdle, IdlePoster, IdleAppTile
```

Reuse the shelf code from the Library (`tvdash-laptop-current.md` §4: Finish a season, Continue watching, Added this week), the Tautulli client and its 1 h cache (`tvdash-dashboard-library-update.md` §7a), `recent.rs`, and the logo tiles from `tvdash-app-logos.md`.

---

## 3. Layout (same pixel sizes at 1440p and 4K)

Window background: `#07090B` with a faint radial glow top-right (`#141B23` → `#07090B`, 70% × 60% ellipse at 100% 0%). Font Inter. Safe area: 128 px left/right, 80 px top, 72 px bottom.

### 3.1 Header (top)

| Part | Spec |
|---|---|
| Clock | `3:47`, 170 px, weight 200, `#E8EAED`, tabular digits, letter-spacing −3% |
| Date + weather | Right of the clock, baseline-aligned, 48 px gap. Line 1: `Sunday, November 29`, 44 px / 300, `#C4C8CE`. Line 2: `38° · Cloudy`, 40 px / 300, `#8A9099` |
| Hint | Right edge: `Ready — pick something on the laptop`, 36 px, `#8A9099` |

> The old idle clock was about 50 px off-centre from its date line (a reserved AM/PM slot or a fixed-width digit box). The new header is left-aligned, so this goes away, but don't carry a fixed-width clock box over.

### 3.2 Suggestions (bottom-aligned, 72 px between the two rows)

**SOMETHING TO WATCH** label: 34 px / 600, caps, letter-spacing 0.12 em, `#8A9099`; 28 px above the posters.

| Part | Spec |
|---|---|
| Poster | 280 × 420, radius 16, 40 px gap, shadow `0 20 50 #00000073` |
| Reason chip | Top-left, 14 px inset: pill, `#07090BD1` fill, 24 px / 500, `#C4C8CE` |
| Title | 36 px / 500, `#E8EAED`, one line with ellipsis, 14 px below the poster |
| Sub-line | 30 px, `#8A9099`, 6 px below the title |
| Up next slot | Chip text and a **6 px ring** around the poster in `Tint.accent` (that poster's tint) |

**OR OPEN AN APP** label: same style; 28 px above the tiles.

| Part | Spec |
|---|---|
| Tile | **184 × 104**, radius 14, 24 px gap, the app's logo tile (`tvdash-app-logos.md`: tile colour + logo, `image-fit: contain`) |
| Name | Under the tile, 28 px, centred, one line |
| Recently used | Opened in the last **24 h** (from `recent.rs`): 2 px `Tint.accent` border, name `#E8EAED`. Others: 2 px `#E8EAED14` border, name `#8A9099` |

All 11 apps fit in one row at 1440p (11 × 184 + 10 × 24 = 2264 px of 2304). Order: the Apps page's A–Z order, so tiles don't jump around.

### 3.3 Burn-in

Like the screensaver: the whole content block drifts a few pixels every minute (±8 px, slow ease).

```slint
// ui/dual/tv_idle.slint (outline)
export struct IdlePosterData { art: image, reason: string, title: string, sub: string, up-next: bool, accent: color }
export struct IdleAppData { logo: image, color: color, name: string, recent: bool }

export component TvIdle inherits Rectangle {
    in property <string> time;
    in property <string> date;
    in property <string> weather;
    in property <[IdlePosterData]> posters;
    in property <[IdleAppData]> apps;
    in property <color> accent;
    in property <length> drift-x;
    in property <length> drift-y;
    background: @radial-gradient(circle, #141B23 0%, #07090B 60%);
    // header row, then a VerticalLayout aligned to the bottom:
    // "SOMETHING TO WATCH" + HorizontalLayout { for p in posters: IdlePoster { … } }
    // "OR OPEN AN APP"     + HorizontalLayout { for a in apps: IdleAppTile { … } }
    // No TouchArea / FocusScope anywhere in this component.
}
```

---

## 4. The six slots (fixed recipe)

Built in `idle_suggestions.rs`, in this order. A title already used by an earlier slot is skipped and that slot takes its own next candidate. If a slot has no candidate, it's left out.

| # | Chip | Rule (Plex / Tautulli) | Title | Sub-line |
|---|---|---|---|---|
| 1 | **Up next** (accent ring) | First `episode` in `/hubs/continueWatching` | Show title | `S2 · E8 · 41 min left` (or `S2 · E8` if not started) |
| 2 | **Finish the season** | Season with `leafCount − viewedLeafCount` ≤ 3 and > 0; most recently watched first | Show title | `2 episodes left` / `1 episode left` |
| 3 | **Added this week** | Newest movie or new show with `addedAt` ≥ Monday 00:00 | Title | Movie: `2009 · 2 h 4 m`. Show: `New show` |
| 4 | **Popular here** | Tautulli `top_tv`, 7 days, highest-ranked not already shown (cached 1 h) | Show title | `Top on Republic City` |
| 5 | **Continue** | Most recent movie with `viewOffset > 0` | Movie title | `58 min left` |
| 6 | **New episode** | Newest episode with `addedAt` in the last 7 days from a show you've watched (`viewedLeafCount > 0`) | Show title | `S4 · E3 · Added today` / `Added 2 days ago` |

- Tautulli down or not set up → slot 4 is dropped (no error on the TV; Diagnostics shows why).
- Posters: Plex transcode at 280 × 420 (request 560 × 840 on a 4K TV). Use the shared image cache.
- `accent` for slot 1 = that poster's tint (Option B, as elsewhere).

---

## 5. Refresh

| What | When |
|---|---|
| Clock | Every minute (soft crossfade, as on the laptop) |
| Weather | From the existing weather poller |
| Six slots | When the idle window appears, then every **15 min** while it's showing |
| Apps / recent | When the idle window appears (and when `push_recent` fires) |

The idle window only shows when nothing is playing on the TV (unchanged), so playback ending also triggers a refresh, and "Up next" is current right after an episode.

---

## 6. Done when

- [ ] Two-screen mode with nothing playing shows the header, six posters and the app row at 1440p and 4K, nothing cut off.
- [ ] Clicking, hovering or pressing keys on the TV does nothing (no focus ring, no hover lift).
- [ ] Slot 1 has the accent ring in its poster's tint; chips read Up next / Finish the season / Added this week / Popular here / Continue / New episode.
- [ ] No title appears twice; empty slots disappear and the rest close up left.
- [ ] Stopping Tautulli removes slot 4 without an error on the TV.
- [ ] Apps used in the last 24 h have the accent border; order stays A–Z.
- [ ] Content drifts slowly against burn-in; the clock updates every minute.
- [ ] Starting playback from the laptop hides the idle screen as before; stopping brings it back with refreshed slots.

---

## Change log

| Date | Change |
|---|---|
| 2026-11-29 | Option C chosen over A (backdrop slideshow) and B (sentence clock + info strip). Not interactive; Content + apps always; fixed six-slot recipe. App row sized for 11 apps (Google Meet included) |
