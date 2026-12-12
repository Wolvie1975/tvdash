# tvdash — News & sports ticker: build spec for a coding agent (2026-12-09)

**What it is:** a broadcast-style ticker that floats along the bottom of the TV **while you watch**, over the Plex player and over streaming apps in Brave. It scrolls **live sports scores** and **news headlines** from the MyNewsFeed database. You choose what goes in it in **Settings › Ticker** and hide or show it from the **player controls** while watching.

**This spec also removes sports follows and sports alerts from tvdash entirely** (Part B). Jason's words: "it never really worked."

- **Concepts:** design canvas https://claude.ai/artifact/QxHxP1qWQfFTuRjKpRTpVg. The markup of every artboard is copied into [`concepts/`](concepts/), and [`concepts/README.md`](concepts/README.md) says what each one is. Each one also has a `.png` picture. **Jason chose `Float` (the ticker, concept D) and `SettingsBubbles` (Settings, concept 3).** Headlines and scores in the concepts are sample data.
- **Base:** `development` at `c2e94f4` (v1.11.5) or later. Branch: `feature/ticker`.
- Sizes are px at **1920×1080**. Scale with `TvUi.u` in Slint as on every other page. In the Brave extension, use CSS px (the kiosk window is the TV's resolution).

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Look | **Concept D:** a rounded floating bar over the picture, sitting **12 px above the bottom edge**, inset 64 px left and right. The picture is **not** shrunk |
| Content | Headlines and scores **mixed in one crawl**, scrolling right to left (like concept B), each item with a small chip (league or section) |
| Scores | **Every game that's live right now**, all leagues. A **finished game stays 30 min**, then drops off. No other score options |
| Headlines | Sections chosen in Settings: **News, Kansas City, Your topics, Sports, Entertainment, Tech** |
| Where | Over **Plex video** (drawn by tvdash in Slint) and over **streaming apps** (drawn by the back-pill extension in Brave) |
| Settings | **Settings › Ticker, concept 3 "Source bubbles"** (`SettingsBubbles`): each source is a ring bubble you turn on or off, an options panel for the focused bubble, and four capsules for the general settings (§6) |
| Hide / show while watching | A **Ticker** button in the Plex player HUD, a **Ticker** button on the Brave back pill, and a **remote key** (default **F8**). Each one **toggles**, as often as you like |
| How long "hide" lasts | **Until the video or app ends.** The next thing you play shows the ticker again. The Settings switch is the permanent off |
| Follows | **Removed app-wide** (Part B): no ★ Following on the Scoreboard, no follows refresh, no `ResultFollows` / `ResultFollowTeams` reads |
| Sports alerts | **Removed app-wide** (Part B): no Starting soon / Final toasts, no alerts watcher, no `/alerts` |
| Steam Deck variant (`ui-deck`) | **Out of scope.** No ticker, but Part B's removals apply to it too |
| Time zone | **Central Time (`America/Chicago`) everywhere**: the bar's clock, headline ages, the "only from the last N hours" window, "today/yesterday" for scoreboard dates, and logs shown to Jason. See §4.0 for how stored times are read |

---

## 1. What was checked while writing this

The spec was written with both repos open (tvdash `c2e94f4`, My-Newsfeed `main`). Re-check anything that has moved.

| # | Fact | Where |
|---|---|---|
| R1 | Plex video is drawn **inside the tvdash window**: libmpv renders into `TvUi.video`, an `Image` in each shell's `if TvUi.video-on && TvUi.video-full:` block. So the Plex ticker is a **Slint component**, with no mpv OSD or Lua | `crates/player/src/libmpv.rs`, `ui/*/shell.slint` |
| R2 | Classic, PS5, Orbit and Float all mount the shared **`tv/player_hud.slint`** (10 tiles, `TvUi.focused-tile` 0–9: −10s, Play/Pause, +30s, Stop, Home, Subtitles, Audio, Sleep, Next ep, From start). Blades (`v3/`) has its own HUD but is off | `ui/tv/player_hud.slint` |
| R3 | The local server is a hand-written HTTP loop on `127.0.0.1:47800` in **`home_cmd.rs`** (`serve_pill`, `handle_conn`) with routes `/home`, `/sleep`, `/alerts`, `/quick`, `/weather`, each fed by a `tokio::sync::watch` channel, behind `request_allowed` | `crates/app/src/home_cmd.rs` |
| R4 | The back pill (`extras/back-pill/`) polls through `worker.js` messages (`sleep?`, `alert?`, `quick?`, `weather?`), and `pill.js` draws everything in one **closed shadow root**. The Quick switch key comes from `/quick` (`qState.key`, default F9) | `extras/back-pill/*.js` |
| R5 | MyNewsFeed headlines are **`dbo.Pages`** → **`dbo.Sources`** (`SourceId`) → **`dbo.SourceCategories`** (`SourceCategoryId`, nullable). The section is **`SourceCategories.NewsHub`**: `headlines`, `sports`, `entertainment` or `tech`. A source with **no category counts as `headlines`**. **Kansas City** is the headlines category **`CategoryName = 'Kansas City News'`** | My-Newsfeed `src/myNewspaper.Shared/Data/Models/{Page,Source,SourceCategory}.cs`, `FeedQuery.cs`, `Web/Components/SectionChoices.cs` |
| R6 | Page columns: `Id`, `Url`, `Title`, `Description`, `Published` (nullable), `ScrapedAt` (default `sysutcdatetime()`), `SourceId`, `ImageUrl`. Source columns: `Id`, `Url`, `Label`, `Enabled`, `SourceCategoryId` | same |
| R7 | Your topics are **`dbo.ProfileTopics`** per profile: `ProfileId`, `Terms` (comma-separated alternatives, max 5), `ExceptTerms` (comma-separated), `Hub` (null = all sections). Profiles are **`dbo.Profiles`** (`Id`, `Name`, `Hidden`). MyNewsFeed matches terms as **whole words, case-insensitive** (`TopicQuery.Words`) | My-Newsfeed `Data/Models/Profiles.cs`, `Profiles/TopicQuery.cs` |
| R8 | Scoreboard rows already carry `Status`, `StatusText`, `Period`, `DisplayClock`, `League`, `Sport`, team ids and scores, `LastObservedAtUtc` | `crates/events/src/scoreboard.rs` |
| R9 | Follows and alerts code: `sports_follows.rs`, `sports_watch.rs`, `sports_alerts.rs`, `next_game.rs`, `bridge/alerts.rs`, `events/src/alerts.rs`, `SportsConfig.alerts`, `controller.rs` (`sports_tx`, `WatcherMsg::*`), `/alerts` in `home_cmd.rs`, the alert card in `pill.js`, "following" in the Sports `.slint` files | see Part B |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Where to look | Answer |
|---|---|---|---|
| F1 | *Answered while writing:* MyNewsFeed stores `Pages.Published` and `ScrapedAt` as **UTC** and converts to `America/Chicago` only for display (`FeedDates.cs`, `SiteTimeZoneId = "America/Chicago"`; `FeedQuery` filters with `startUtc`). Spot-check one row against its source site anyway | `sqlcmd` (§9) | UTC in the database, shown as CT |
| F2 | Can the `mynewspaper_web` login `SELECT` from `Pages`, `Sources`, `SourceCategories`, `Profiles`, `ProfileTopics`? | `sqlcmd` (§9); My-Newsfeed `new development/sql-credentials/02-verify-app-logins.sql` | _pending_ |
| F3 | Exact scoreboard column names for team abbreviation/name and scores, and the existing women's-basketball filter | `crates/events/src/scoreboard.rs` query near line 90 | _pending_ |
| F4 | HUD tile rects and key handling for tiles 0–9 (to add tile 10) | `rg -n "focused-tile\|hud" crates/app/src/tv_nav.rs` | _pending_ |
| F5 | How the app knows Brave is open and which site (`last_service_name`, `open_site`), and where Brave closing is detected | `rg -n "fn open_site\|last_service\|browser.take\|BraveClosed" crates/app/src` | _pending_ |
| F6 | Where each UI's Settings page lists its sections, and how a row with pill options is built (reuse it) | `ui/{tv,orbit,ps5,float}/settings.slint` | _pending_ |
| F7 | Is `next_game.rs` still used anywhere besides `sports_watch.rs`? (Home stopped showing Next Game on 2026-12-03) | `rg -n "next_game" crates/app` | _pending_ |

## Ground rules

- Follow **`GEMINI.md`**: never run `cargo` yourself; hand test/build commands to Jason (`-j 2`, one crate at a time, lightest first). Dev loop: one UI (`--no-default-features --features ui-orbit`). Final live test with default features.
- **Editing `extras/back-pill/`** needs a Brave restart to take effect.
- One commit per section below, in order. No refactors or `cargo fmt` outside touched lines. Line numbers are approximate.
- **Hover = focus** on every new control (air mouse), as on every other tvdash control.

---

# Part A — The ticker

## 2. Look (all players)

Matches `concepts/Float.dc.html`. One look in every dashboard UI, since it sits over video.

| Part | Spec |
|---|---|
| Bar | `left: 64; right: 64; bottom: 12; height: 68`, radius 34, fill `rgba(11,13,16,.86)`, 1 px border `rgba(255,255,255,.12)`, padding 0 10, gap 20, clips its content |
| Badge (left) | 48 circle, accent `#F5A524`, tvdash TV icon (rect 18×12 r2 + stand), stroke `#1A1200` 2.2, 26 px |
| Crawl (middle) | Fills the rest, clipped. Items in a row, 52 px apart, scrolling right to left at the Speed setting (§4.4) |
| Item | Chip · text · meta, gap 14 |
| Chip | 15 / 900, letter-spacing 2, padding 5 × 12, radius 14. **Score:** bg `rgba(245,165,36,.16)`, text `#F5A524`. **Headline:** bg `#252A31`, text `#A3ABB6` |
| Text | 26 / 600, `#F2F4F7`, one line |
| Meta | 16 / 800, letter-spacing 1. Live score `#FF4D5E` (with `●`), anything else `#A3ABB6` |
| Clock (right) | Pill 48 high, padding 0 18, radius 24, bg `#1C2026`, current **CT** time 22 / 700 mono, tabular (`9:14`) |
| Fonts | Slint: the bundled UI font and mono font. Brave: `Inter, system-ui, sans-serif` and `'JetBrains Mono', ui-monospace, monospace` |
| Show / hide | Fade 200 ms |

Item text formats (built once in Rust, §4.3, so both players show the same thing):

| Item | Chip | Text | Meta |
|---|---|---|---|
| Live game | League short name (`NCAAB`, `NBA`, `NHL`, `NFL`, `MLB`, `MLS`, `EPL` …) | `ISU 61  KU 68` (away first, two spaces between teams) | `● 2ND 4:12`: `StatusText` upper-cased if set, else `Period` + `DisplayClock` |
| Finished game | League | same | `FINAL` (or `StatusText` upper-cased, e.g. `FINAL/OT`) |
| Headline | `NEWS` (headlines hub) · `KC` (Kansas City News) · `SPORTS` · `ENT` · `TECH` · `TOPIC` (Your topics match) | Page title, whitespace collapsed, cut at 110 chars with `…` | `SOURCE · AGE`: `Sources.Label` upper-cased (fall back to the source's host), age `12M` / `2H` (minutes under an hour, else hours) |

## 3. Where it shows, and when

The ticker is **visible** when all of these are true:

1. Something is playing **full screen**: Plex video with `TvUi.video-full`, or a Brave streaming app on top.
2. Settings › Ticker › **Show ticker** covers that player (`both`, or `plex` / `streaming`).
3. The Brave app isn't in **Skip in apps** (default: Google Meet, YouTube Music).
4. It hasn't been **hidden for this session** (§5).
5. There is at least one item.

Also hide it while these are on screen, and bring it back when they close:

| Over | Rule |
|---|---|
| Plex | The **player HUD** is open (it covers the bottom 250 px), the Up Next card, the Skip intro button, the sleep warning, a weather takeover |
| Brave | The **back pill** is showing (mouse moved: the site's own controls are showing too), the Quick switch overlay, the sleep card, the weather takeover. The weather card (bottom-right, 120 px up) can stay: it sits above the bar |

**Subtitles over Plex:** while the ticker is visible, raise mpv's subtitles so they clear the bar. Set `sub-margin-y` to its normal value plus the bar's height and gap (80 px at 1080p) converted to mpv's 720-line units, so **+54**. Put it back when the ticker hides. Use the existing libmpv command path (`set sub-margin-y N`). Brave sites' subtitles can't be moved: accept the overlap.

## 4. Data

### 4.0 Time zone: CT everywhere

Everything Jason sees or chooses is in **Central Time** (`chrono_tz::America::Chicago`, already used in tvdash). The database stores **UTC** (F1), the same way MyNewsFeed does, so convert at the edges and never write CT values back or compare CT with UTC:

| Use | Rule |
|---|---|
| Reading `Published`, `ScrapedAt`, `StartsAtUtc` | Treat as UTC (`Utc.from_utc_datetime`), then `.with_timezone(&Chicago)` |
| "Only from the last N hours" (`@P1` in §4.2) | `Utc::now() − N h`. A duration is the same in any zone, so this is the same instant as "N hours ago in CT" |
| "Yesterday" for `ScoreboardDate` (§4.1) | Today's date **in CT** minus one day (`Utc::now().with_timezone(&Chicago).date_naive() − 1 day`), not the server's or UTC's date |
| Headline age (`12M`, `2H`) | Now minus the converted time. The same in any zone |
| Clock on the bar | CT. In Slint, from the existing CT clock. In Brave, `new Date().toLocaleTimeString('en-US', {timeZone: 'America/Chicago', hour: 'numeric', minute: '2-digit'})` without the AM/PM (`9:14`), so it's right even if Brave's zone differs |
| Logs and Diagnostics times | CT |

Unit tests: a headline published 23:30 CT shows the right age just after midnight CT; the ScoreboardDate window uses the CT date around 18:00–24:00 CT (when the UTC date has already rolled over); the window holds across the DST change.

### 4.1 Scores (`crates/events/src/ticker.rs`, new)

One query, reusing `connect()` and the scoreboard's column list (F3):

```sql
SELECT g.EventId, g.League, g.Sport, g.Status, g.StatusText, g.Period, g.DisplayClock,
       /* away/home abbreviation + score columns as in scoreboard.rs (F3) */
       g.StartsAtUtc
FROM dbo.SportsScoreboard g
WHERE g.Status IN ('live', 'final')
  AND g.ScoreboardDate >= @P1          -- yesterday in CT (§4.0), so late games after midnight still count
  AND /* the existing women's basketball exclusion (F3) */
ORDER BY g.League, g.StartsAtUtc
```

The **30-minute rule** lives in Rust (`crates/app/src/ticker.rs`), not SQL, because the table has no "ended at" column:

```rust
/// Event ids seen live this run, and when each was first seen final.
pub struct FinalClock { live_seen: HashSet<i64>, final_at: HashMap<i64, Instant> }

impl FinalClock {
    /// Keep live games. Keep a final only if it was seen live earlier this run and went final < 30 min ago.
    pub fn filter(&mut self, rows: Vec<ScoreRow>, now: Instant) -> Vec<ScoreRow> { /* … */ }
}
```

- A game first seen already final (for example, tvdash started after it ended) is **not** shown. That keeps a restart from re-showing old finals.
- Ids that drop out of the query are forgotten.

### 4.2 Headlines

```sql
SELECT TOP (400) p.Id, p.Title, p.Description, p.Url,
       COALESCE(p.Published, p.ScrapedAt) AS At,
       s.Label, s.Url AS SourceUrl,
       c.CategoryName,
       COALESCE(c.NewsHub, 'headlines') AS Hub
FROM dbo.Pages p
JOIN dbo.Sources s ON s.Id = p.SourceId
LEFT JOIN dbo.SourceCategories c ON c.Id = s.SourceCategoryId
WHERE s.Enabled = 1
  AND COALESCE(p.Published, p.ScrapedAt) >= @P1      -- Utc::now() − max_age_hours; the column is UTC (§4.0)
ORDER BY COALESCE(p.Published, p.ScrapedAt) DESC
```

Sort into sections in Rust:

| Section (`sections` value) | Rows |
|---|---|
| `news` | `Hub = 'headlines'` and `CategoryName` isn't `Kansas City News` |
| `kansas-city` | `CategoryName = 'Kansas City News'` |
| `sports` / `entertainment` / `tech` | `Hub` = that value |
| `topics` | Rows matching one of the profile's topics (below), any hub. A match is shown **once**, as `TOPIC`, and removed from its own section |

**Your topics:**

```sql
SELECT t.Terms, t.ExceptTerms, t.Hub
FROM dbo.ProfileTopics t JOIN dbo.Profiles p ON p.Id = t.ProfileId
WHERE p.Name = @P1
```

- `@P1` = `[ticker] topics_profile`. If it's empty or the profile isn't found, the **Your topics** chip in Settings is disabled, with the hint "Set topics_profile in config.toml".
- Match like MyNewsFeed: split `Terms` and `ExceptTerms` on commas (trim, drop empties, max 5 terms). A row matches if **any** term appears as a **whole word, case-insensitive** in `Title` or `Description`, **no** except-term does, and the topic's `Hub` is null or equals the row's hub.

**Per section:** newest first, **max 5** per section per loop. Drop duplicate titles (same text after trimming and lower-casing).

### 4.3 Building the loop

```rust
// crates/app/src/ticker.rs
pub enum TickerKind { Score { live: bool }, Headline }
pub struct TickerItem { pub kind: TickerKind, pub chip: String, pub text: String, pub meta: String }

/// Scores and headlines take turns: s1, h1, s2, h2, …; when one list runs out, the other continues.
/// Headlines are taken round-robin across the chosen sections, in Settings order. Max 30 items.
pub fn build_loop(scores: &[TickerItem], heads: &[Vec<TickerItem>]) -> Vec<TickerItem> { /* … */ }
```

- League short names and team initials: move `league_display_name` out of `sports_follows.rs` (deleted in Part B) into `crates/events/src/format.rs` next to `team_initials`, and use both.
- Unit tests: alternation, one empty list, round-robin, max 30, the 30-minute rule (live → final → 31 min later gone; first seen final → never shown), topic matching (whole word, except-terms, hub), dedupe, 110-char cut.

### 4.4 Polling and speed

| What | When |
|---|---|
| Scores | Every **60 s** |
| Headlines + topics | Every **5 min**, and right after a Settings change |
| Both | **Only while something is playing** (§3 item 1) and Show ticker isn't Off. Stop polling when playback stops. This matters on the laptop: nothing runs while you're browsing tvdash |
| Timeout | Wrap the **whole fetch** (connect + login + queries) in `tokio::time::timeout(15 s)`. The existing 10 s only covers the TCP connect (known gap in `tvdash-mynewsfeed-db-connection.md`). On timeout or error, keep the last good loop and log once |

Speed (px/s at 1080p, scale with `TvUi.u`): **Slow 80 · Normal 120 · Fast 170**.

**A new loop never makes the text jump.** The crawl swaps in new items only when the current loop has scrolled fully out.

## 5. Hide / show while watching

```rust
// crates/app/src/ticker.rs
pub struct TickerSession { pub hidden: bool }   // reset to false when playback ends
```

| Control | Where | Does |
|---|---|---|
| **Ticker** tile | Plex player HUD, **tile 10**, after From start (F4). Icon: three lines. Label `Ticker on` (lit, accent) / `Ticker off` (dim). Not shown when Settings › Show ticker excludes Plex | Toggles `hidden` |
| **Ticker** button | Brave back pill, next to the Switch button, same style. Label `Ticker on` / `Ticker off`, plus `<kbd>F8</kbd>`. Not shown when the ticker can't show for this app | `POST /ticker {"action":"toggle"}` |
| Remote key **F8** (`[ticker] key`) | In tvdash during Plex: handled in `tv_nav.rs` like the other player keys. In Brave: `pill.js` listens for the key (capture phase), as for Quick switch's F9 | Toggles `hidden` |
| `tvdash --ticker toggle\|show\|hide\|status` | CLI → Unix socket line `ticker …` (same handler as `home` and `sleep`) | For a GNOME shortcut or testing |

- **Reset:** `hidden = false` when Plex playback stops (Stop, end of item, Home) or when Brave closes or opens another site (F5). Moving from one episode to the next with Up Next counts as the same session: keep `hidden`.
- Showing a toast is **not** needed. The button label and the bar itself are the feedback.

## 6. Settings › Ticker

**Concept 3, Source bubbles** (Jason's pick). Matches `concepts/SettingsBubbles.dc.html` / `.png` (drawn in Orbit). Add a **Ticker** section to the Settings page of **Classic, PS5, Orbit and Float** (F6). Orbit uses the ring bubbles as drawn. Classic, PS5 and Float show the **same seven sources, same order, same options panel and same four settings** in their own style (Classic: tiles; PS5: round-cornered cards; Float: One UI toggle tiles). The section icon is three horizontal lines (the HUD tile uses the same).

**Header:** kicker `SETTINGS`, title `Ticker`, line: "Lit bubbles go in the ticker. OK turns one on or off; ↓ opens its options."

**Source bubbles** (one row, evenly spaced):

| Bubble | Icon | Config |
|---|---|---|
| Live scores | ball (circle + cross line) | `scores` |
| News | newspaper | `sections` has `news` |
| Kansas City | map pin | `kansas-city` |
| Your topics | star | `topics` (disabled with "Set topics_profile" under it when §4.2's profile is missing) |
| Sports | stadium / pillars | `sports` |
| Entertainment | clapperboard | `entertainment` |
| Tech | chip | `tech` |

| Bubble part | Orbit spec |
|---|---|
| Ring | 160 circle, 8 px ring: **on** `accent` (`#8FC1FF`), **off** `track` (`#FFFFFF2E`) |
| Disc | 128 circle inside: on `#3A4A63`, off `#12151C`. Icon 48, stroke 1.8: on `text`, off `muted` |
| Label | 24 / 600 under the bubble |
| State line | 18 / 600: on `accent` with the count from the **current loop** (`3 live now`, `8 stories`; `None right now` when 0), off `muted` `Off` |
| Focus / hover | The Orbit focus ring (4 px `text`, 5 px `bg` gap) |

**Options panel** (below the bubbles, `row` card, radius 48): shows the **focused** bubble's options, titled with its name and "options for the focused bubble".

| Focused | Panel |
|---|---|
| Live scores | Two lines, no controls: `● Every game that's live right now` (red dot) · `● Finished games stay for 30 min, then drop off` (grey dot), and "Nothing else to set. Turn the bubble off if you only want headlines." |
| A headline section | The **3 newest headlines** in that section from the current loop (text + `SOURCE · AGE`), so you can see what it adds. Empty: "No stories in the last N hours." |
| Your topics | The profile name and its topics (`Terms`), or the hint "Set `topics_profile` in config.toml to a MyNewsFeed profile". |

**General settings** (four capsules in a row under the panel; label 16 / 700 `muted`, value 23 / 600 with `›`):

| Capsule | OK does | Config |
|---|---|---|
| SHOW OVER | Cycles **Streaming + Plex** → Streaming → Plex → Off | `show_over` |
| SKIP IN | Opens a checklist of every `[[streaming]]` site (value shows the names) | `skip_apps` |
| HEADLINES FROM | Cycles Last 3 / **6** / 12 / 24 hours | `max_age_hours` |
| SPEED | Cycles Slow / **Normal** / Fast | `speed` |

**Focus and keys** (`tv_nav.rs`, F4/F6): ← → move along the bubbles; **OK** toggles the focused bubble; **↓** moves into the options panel (if it has anything focusable, otherwise straight to the capsules), then the capsules; ↑ goes back; Back returns to the section list. Hover = focus.

- When SHOW OVER is Off, the bubbles and panel dim but stay readable and changeable.
- Changing anything saves the config at once, rebuilds the loop and refetches headlines (§4.4).
- The counts need data even when nothing is playing: when the Ticker section opens, fetch once (same queries and timeout as §4.4) and keep it while the section is open. No polling outside playback otherwise.

### 6.1 Config (`crates/core/src/config.rs`)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TickerConfig {
    /// "off" | "streaming" | "plex" | "both"
    pub show_over: String,
    /// `[[streaming]]` site names the ticker never shows over.
    pub skip_apps: Vec<String>,
    pub scores: bool,
    /// Any of: "news", "kansas-city", "topics", "sports", "entertainment", "tech" (in this order).
    pub sections: Vec<String>,
    /// 3, 6, 12 or 24.
    pub max_age_hours: u32,
    /// "slow" | "normal" | "fast"
    pub speed: String,
    /// MyNewsFeed profile name whose topics feed "Your topics". Empty = off.
    pub topics_profile: String,
    /// `KeyboardEvent.key` value that toggles the ticker while watching.
    pub key: String,
}

impl Default for TickerConfig {
    fn default() -> Self {
        Self {
            show_over: "both".into(),
            skip_apps: vec!["Google Meet".into(), "YouTube Music".into()],
            scores: true,
            sections: ["news", "kansas-city", "sports", "entertainment"].map(String::from).to_vec(),
            max_age_hours: 6,
            speed: "normal".into(),
            topics_profile: String::new(),
            key: "F8".into(),
        }
    }
}
```

Add `pub ticker: TickerConfig` to the top-level config with `#[serde(default)]`. Unknown values fall back to the default (unit test).

```toml
# ~/.config/tvdash/config.toml
[ticker]
show_over = "both"
skip_apps = ["Google Meet", "YouTube Music"]
scores = true
sections = ["news", "kansas-city", "sports", "entertainment"]
max_age_hours = 6
speed = "normal"
topics_profile = "Jason"
key = "F8"
```

## 7. Drawing it

### 7.1 Over Plex (Slint)

- New shared component **`ui/shared/ticker_bar.slint`** (`TickerBar`), fed by a new global **`TickerState`**: `visible: bool`, `items: [TickerItemUi]` (`chip`, `chip-score: bool`, `text`, `meta`, `meta-live: bool`), `speed: length` (px/s, already scaled), `clock: string`.
- Mount it in each shell's full-screen video block (`ui/{tv,ps5,orbit,float}/shell.slint`), **after** the video `Image` and **before** `TvPlayerHud`, with `visible: TickerState.visible && !TvUi.hud-open` (and the other §3 overlays).
- **Crawl:** two copies of the item row inside a clipped `Rectangle`. Its `x` steps at **30 fps**, not every vsync (§7.3): a `slint::Timer` in Rust at 33 ms sets `TickerState.offset`, or `x` is `-mod(floor(animation-tick() / 33ms) * 33ms / 1s * speed, row-width)`. When `visible` is false the component isn't instantiated (`if`) and the timer stops, so nothing ticks.
- **Swapping loops (§4.4):** Rust keeps a `pending` loop. Slint calls `TickerState.wrapped()` each time the first copy has fully scrolled out, and Rust swaps `items` then.

### 7.2 Over streaming apps (back pill)

**Local server (`home_cmd.rs`):** add a `ticker_rx: watch::Receiver<TickerHttpState>` next to the others, and two routes behind `request_allowed`:

| Method | Path | Body | Reply |
|---|---|---|---|
| `GET` | `/ticker` | none | `{"show":true,"hidden":false,"site":"Netflix","key":"F8","speed":120,"rev":42,"items":[{"chip","score":bool,"text","meta","live":bool}]}`. `show` = §3 rules 2–3 and 5 for the current site; `hidden` = §5 |
| `POST` | `/ticker` | `{"action":"toggle"\|"show"\|"hide"}` | `204` |

**`worker.js`:** `{t:'ticker?'}` → `GET /ticker`, `{t:'ticker', action}` → `POST /ticker`, next to the others.

**`pill.js`:** a ticker bar in the same closed shadow root, built to §2.

- Poll `ticker?` every **3 s** (the same as weather), but rebuild the item row only when `rev` changes, and only at a loop boundary.
- Crawl with a CSS `@keyframes` `transform: translateX(…)` on a doubled row, duration = row width ÷ speed. Recompute on `rev` change at `animationiteration`.
- Fade out while the pill shows (mouse moved) and while the Quick switch overlay, sleep card or weather takeover is open. Fade back in 3 s after the pill hides.
- Add the **Ticker** button and the **F8** key (§5).
- Clock: **CT** (§4.0), updated each minute.

**Full-screen guard (new file `extras/back-pill/guard.js`):** a site's own full-screen mode puts its player in the browser's top layer, above any page overlay. Brave already runs in kiosk mode, so the window fills the TV without it. Add a content script that runs in the page's **MAIN** world at `document_start` and turns `Element.prototype.requestFullscreen` (and `webkitRequestFullscreen`) into a resolved no-op:

```json
// manifest.json, content_scripts: add next to pill.js
{ "matches": ["<all_urls>"], "js": ["guard.js"], "run_at": "document_start", "world": "MAIN" }
```

```js
// extras/back-pill/guard.js — keep sites from covering the ticker with true full screen.
(() => {
  const SKIP = [];   // hostnames where the guard breaks the player (fill in from §10 check 6)
  if (SKIP.includes(location.hostname)) return;
  const noop = function () { return Promise.resolve(); };
  Element.prototype.requestFullscreen = noop;
  if (Element.prototype.webkitRequestFullscreen) Element.prototype.webkitRequestFullscreen = noop;
})();
```

If a site still covers the bar or breaks with the guard, add its host to `SKIP` and note it in the PR. On those sites the ticker may be hidden behind the player, as the back pill already can be.

---

# Part B — Remove sports follows and sports alerts

Jason's decision (2026-12-09): follows never really worked, and with the ticker showing live scores and finals, alerts go too. **Weather alerts stay.**

| Remove | Notes |
|---|---|
| `crates/app/src/sports_follows.rs` | Move `league_display_name` to `events/src/format.rs` first (§4.3) |
| `crates/app/src/sports_watch.rs`, `sports_alerts.rs` | The watcher, its `WatcherMsg` enum, `team_badge_color` (move it to `scoreboard_view.rs` if the Scoreboard uses it) |
| `crates/app/src/next_game.rs` | If F7 shows nothing else uses it |
| `crates/app/src/bridge/alerts.rs` | And its uses in `bridge/mod.rs` (`sports_alerts`), `callbacks.rs` (`set_cmd_tx`, `on_primary`, `on_dismiss`), `tv_nav.rs` (`reset_countdown`) |
| `crates/events/src/alerts.rs` | `fetch_followed_teams`, `fetch_alert_games`, `fetch_window_games`, `NextGameRow`. Keep any row type the Scoreboard still needs by moving it to `scoreboard.rs` |
| `controller.rs` | `sports_tx`, both `sports_watch::spawn` calls, the `EnqueueTest` / `AlertShown` / `UpdateAlertsConfig` / `ToggleStar` / `Unstar` / `RefreshFollows` / `SetHeld` sends |
| `SportsConfig.alerts` (`SportsAlertsConfig`) | Remove the field and type. **Old configs must still load:** keep `#[serde(default)]` on `SportsConfig` and make sure it doesn't use `deny_unknown_fields`, so an old `[sports.alerts]` table is ignored (unit test with an old config) |
| `/alerts` route, `alert_rx`, `AlertHttpState` | In `home_cmd.rs` and its tests |
| Pill alert card | `alert?` / `alert` in `worker.js`, the alert card, `pollAlert` and `aTick` in `pill.js`. The weather card took the sports card's slot. Keep its position (`right: 96px; bottom: 120px`) |
| CLI and socket | `--alert-test`, `--alerts status` and their socket lines |
| Settings | Every Sports alerts row (Soon / Final / during video) in every UI |
| Scoreboard | "Following" / ★ marks and any follows-based highlight or sort in `ui/{tv,v3,ps5,orbit,float,deck}/sports.slint`, `tv/scoreboard_panel.slint`, `state.slint`, `ps5/show.slint`. The Scoreboard lists games by league only |
| Diagnostics | Rename the **Alerts** line (it showed SQL connection health) to **Sports data**, and have the ticker's fetch report into it too |
| Docs | Mark `tvdash-sports-alerts.md` and `tvdash-follows-replace-star.md` (wherever kept) as superseded by this spec |

Afterwards these must print nothing (apart from this spec and the changelog):

```bash
rg -n -i "ResultFollow|sports_follows|sports_watch|sports_alerts|fetch_alert_games|fetch_followed_teams|alert-test|/alerts" crates extras
```

---

### 7.3 Playback performance

The ticker must not cost video quality or smoothness. **Picture quality** (resolution, bitrate) isn't affected: the streaming sites choose it from bandwidth and DRM, and the ticker's SQL traffic is a few KB a minute on the LAN. **Smoothness** can be, because the bar is drawn over moving video. Measure it, and fix what the numbers show.

| Player | Cost | Rule |
|---|---|---|
| Brave | Anything over a `<video>` can stop Chromium from using a hardware overlay plane for the video, so the GPU composites every frame | Animate **only `transform`** (no `left`, `margin`, `background-position` or layout changes), give the moving row `will-change: transform`, and keep the bar's blur-free solid fill (no `backdrop-filter`) |
| Plex (Slint) | `animation-tick()` makes Slint redraw at the display rate (60 Hz) instead of the video's (24/30 fps), so more frames are rendered | Cap the crawl at **30 fps**: drive `x` from a Rust `slint::Timer` at 33 ms (or step `animation-tick()` to 33 ms buckets) instead of every vsync. Scroll speed in px/s stays the same |
| Both | Fetching | Never fetch on the UI thread. Parse and build the loop on a Tokio task and hand Slint/`/ticker` the finished list (§4.4) |

**Measure before the PR** (10-minute plays, ticker on vs Settings › Show ticker Off, results in the PR as a table):

| Test | How to read dropped frames | Pass |
|---|---|---|
| Plex 1080p and **4K HEVC** (direct play) | mpv `frame-drop-count` and `decoder-frame-drop-count` (log them at the end of play with `RUST_LOG=info`, or show them in Settings › Diagnostics) | Ticker on drops **no more than 0.1 %** more frames than off (≈ 1 frame a minute at 24 fps) |
| YouTube 1080p60 and the best quality it offers | YouTube's *Stats for nerds* (`Dropped frames`) | same |
| Netflix and YouTube TV | `chrome://media-internals` › the player › `dropped frames` | same |
| CPU / GPU | `top` (tvdash, brave) and `intel_gpu_top` / `nvtop` while playing | Note the difference. More than **+10 %** CPU on one core is worth investigating |

If a test fails:

1. Plex: lower the crawl to 24 fps, or stop the crawl while the video is paused (it's static then anyway).
2. Brave: check the bar isn't forcing layout (DevTools › Performance, with the remote debugging port tvdash already opens). If one site still drops frames, add it to **Skip in apps** by default and note it in the PR.

## 8. Commits

| # | Commit | Contents |
|---|---|---|
| 1 | `Remove sports follows and alerts` | Part B, with the §1.1 answers table |
| 2 | `Ticker: config and data` | `TickerConfig`, `events/src/ticker.rs` (§4.1–4.2), `app/src/ticker.rs` (§4.3, `FinalClock`, `build_loop`), unit tests |
| 3 | `Ticker: polling and session state` | §4.4 poller (only while playing, whole-fetch timeout), `TickerSession` (§5 reset rules), `--ticker` CLI and socket line, Diagnostics |
| 4 | `Ticker over Plex` | `TickerBar` + `TickerState` (§7.1) in Classic, PS5, Orbit and Float; HUD tile 10; F8 in `tv_nav.rs`; `sub-margin-y` (§3) |
| 5 | `Ticker over streaming apps` | `/ticker` route, `worker.js`, `pill.js` bar + button + key, `guard.js` (§7.2) |
| 6 | `Settings › Ticker` | §6 (source bubbles, options panel, capsules) in all four UIs |
| 7 | Version bump | **Minor** (new feature): `Cargo.toml`, `CHANGELOG.md`, `docs/fedora.md`, `docs/ubuntu.md`, `docs/fedora-install.txt`, `docs/status.md`, `releases/README.md` (`GEMINI.md`) |

Tests for Jason after commits 1–3 (`GEMINI.md` order): `cargo test -j 2 -p tvdash-core`, `cargo test -j 2 -p tvdash-events`, `cargo test -j 2 -p tvdash -- --test-threads=1`.

## 9. Database checks (for F1 and F2)

```bash
# Login and permissions (F2)
sqlcmd -S 192.168.1.100,1433 -U mynewspaper_web -d WebScraper -C -Q "
SELECT TOP 5 p.Title, COALESCE(c.NewsHub,'headlines') AS Hub, c.CategoryName, p.Published, p.ScrapedAt
FROM dbo.Pages p JOIN dbo.Sources s ON s.Id = p.SourceId
LEFT JOIN dbo.SourceCategories c ON c.Id = s.SourceCategoryId
ORDER BY COALESCE(p.Published, p.ScrapedAt) DESC;
SELECT p.Name, t.Terms, t.ExceptTerms, t.Hub FROM dbo.ProfileTopics t JOIN dbo.Profiles p ON p.Id = t.ProfileId;"

# Live and final games right now
sqlcmd -S 192.168.1.100,1433 -U mynewspaper_web -d WebScraper -C -Q "
SELECT League, Status, StatusText, Period, DisplayClock FROM dbo.SportsScoreboard WHERE Status IN ('live','final')
  AND ScoreboardDate >= CAST(DATEADD(day, -1, SYSUTCDATETIME() AT TIME ZONE 'UTC' AT TIME ZONE 'Central Standard Time') AS date)"
```

## 10. Manual checks (report in the PR)

1. **Plex:** play an episode. The bar appears 12 px above the bottom edge, inset 64 px, and scrolls. Subtitles sit above it. Open the HUD: the bar hides, and comes back when the HUD closes.
2. **HUD tile 10** and **F8** toggle it; the label follows. Play the next episode with Up Next: still hidden. Stop, then play something else: it's back.
3. **Brave:** open YouTube TV, Netflix, Hulu, Disney+, Prime Video, Apple TV, Tubi, Crunchyroll, Fandango at Home and YouTube. On each, note whether the bar shows over the playing video with the guard on, and whether the player still works. Move the mouse: the bar fades and the pill shows. The pill's **Ticker** button and **F8** toggle it.
4. **Google Meet** and **YouTube Music:** no bar, no Ticker button.
5. **Scores:** with a live game in the database, it shows with `●` and the clock. When it goes final, it shows `FINAL` for 30 min, then drops off. Restart tvdash after a game has ended: that final doesn't appear.
6. **Headlines:** turn sections on and off in Settings. The loop changes within a few seconds (no text jump). Set `topics_profile`: `TOPIC` items appear and aren't repeated in their own section.
7. **Speed:** Slow / Normal / Fast are clearly different and smooth at 1080p and 4K.
7b. **Time:** the bar's clock matches the tvdash clock (CT), over Plex and over Brave. Between 6 pm and midnight CT, games from earlier today still show, and headline ages match MyNewsFeed's.
7c. **Performance:** the §7.3 measurements, as a table in the PR (ticker on vs off, dropped frames and CPU, per test).
8. **Settings › Ticker** in Classic, PS5, Orbit and Float: the same seven source bubbles and four capsules in the same order; OK toggles a bubble, ↓ reaches the panel and capsules; the counts match what's in the loop; remote and air mouse (hover = focus).
9. **Offline:** stop SQL Server or unplug the network while watching. The last loop keeps scrolling, tvdash doesn't stall, and Diagnostics › Sports data shows the error.
10. **Nothing playing:** no SQL traffic from the ticker (check the log with `RUST_LOG=info`).
11. **Part B:** the Scoreboard shows no ★ / Following, Settings shows no sports-alert rows, an old config with `[sports.alerts]` still loads, weather alerts still work over Plex and Brave, and the `rg` in Part B is clean.

## 11. Done when

- [ ] The ticker shows over Plex and over every streaming app except the skipped ones, styled as concept D.
- [ ] Live games scroll with their clock; finals stay 30 min and then drop off; headlines follow the Settings choices.
- [ ] HUD tile, pill button and F8 toggle it any number of times; it resets when the video or app ends.
- [ ] Settings › Ticker matches in all four UIs and saves to `[ticker]`.
- [ ] No SQL polling unless something is playing; a hung server can't stall anything.
- [ ] Follows and sports alerts are gone; weather alerts work as before.
- [ ] Looks right at 1080p, 1440p and 4K; works by remote and air mouse alone.
- [ ] Turning the ticker on adds no more than 0.1 % dropped frames in any §7.3 test, Plex 4K included.

## Change log

| Date | Change |
|---|---|
| 2026-12-12 | **Ticker v2** (v1.16.0): Strip style, style button, Settings › Ticker as its own section with a live preview. See `docs/ticker/ticker-v2-build-spec.md` |
| 2026-12-09 d | **Playback performance** (§7.3): transform-only animation in Brave, Slint crawl capped at 30 fps, dropped-frame and CPU measurements (on vs off) required in the PR, ≤ 0.1 % extra drops to pass |
| 2026-12-09 c | Jason picked **Settings concept 3, Source bubbles** (§0, §6 rewritten) and confirmed **floating bar D**. Concept pictures (`.png`) added to `concepts/` |
| 2026-12-09 b | **Central Time everywhere** (§0, §4.0): clock, ages, windows and dates in CT; the database's UTC values are converted on read |
| 2026-12-09 | Spec written. Decided: concept D (floating bar, 12 px from the bottom), mixed crawl like B; every live game, finals for 30 min; headlines from News, Kansas City, Your topics, Sports, Entertainment, Tech; toggle in the HUD, the pill and F8, reset per video; Settings concept 1 (*default*); sports follows and sports alerts removed app-wide |
