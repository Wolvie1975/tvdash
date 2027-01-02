# tvdash Material UI: build spec

For a coding agent. Written 2027-01-01 against `development` at `234011b` (v1.30.0). **Planning only: nothing here is built.** Don't start on app code until Jason says so.

**What it is:** an eighth dashboard, `Material`. Big rounded tiles, one dock on the left, and colors taken from the artwork. The look comes from the "Material, left dock" concept that was drawn for the Android app.

- **Branch:** `feature/material-ui`, from `development`.
- **The other seven dashboards stay as they are.** Material is picked in Settings › Display, like the rest.
- All sizes are px at **1920 × 1080**, multiplied by `TvUi.u`. "112 / 700" is font size / weight. "(180, 32, 1196 × 664)" is x, y, width × height.
- Paths starting `src/` and `ui/` are under `crates/app/`.

![Home](concepts/home.png)

---

## 1. Decisions

| Topic | Decision | By |
|---|---|---|
| Look | The "Material, left dock" concept, with its own Home: big Resume tile, and clock, weather, Leaf and score on the right | Jason |
| Apps page, and Apps on Home | Stay. They open the **Brave web versions**, as the other dashboards do | Jason |
| Texts, missed calls, anything else from the phone | Not in this app | Jason |
| Where it goes | A new dashboard next to the others, not a replacement | Jason |
| Light and dark | Dark only, like the concept. The Android app has a light one too (§12) | Jason |
| A video keeps playing in the corner while you browse | Yes, because the concept shows it. Only in Material (§5) | Jason |
| Leaving full-screen video | Home goes to dashboard Home. Back restores the page and focused item from before playback (§5.1) | Jason |
| Corner video fallback | Test an instant resize first. If live video still stutters, pause it and show a Resume tile in the corner (§5.1) | Fallback to verify in M0 |
| Settings, ticker, screensavers, pickers | The shared ones, in Material's colors where they allow it | Suggested |
| Search | None, like Float and Windows | Suggested |
| Glance panel, evening timeline, flip board screensaver | Not here. They belong to the Android app | Suggested |

"Suggested" goes ahead unless Jason says otherwise.

## 2. The pictures

`concepts/` has one picture per page. `drawings/` has the HTML behind all of them except Home. **Read the HTML for any size or color the text doesn't give.** 1 CSS px is 1 design px. They are drawings, not code to port.

| Picture | Page | Spec |
|---|---|---|
| `home.png` | Home, with a video in the corner. The concept as Jason picked it, unchanged | §6.1 |
| `apps.png` | Apps | §6.2 |
| `information.png` | Information | §6.3 |
| `library-tv.png`, `library-movies.png` | Library | §6.4 |
| `library-video-playing.png` | Library with a video in the corner: what every page does then | §5 |
| `browse-movies.png`, `browse-tv.png` | Browse all | §6.5 |
| `movie.png`, `show.png` | Movie, Show | §6.6, §6.7 |
| `collections.png`, `one-collection.png` | Collections | §6.8, §6.9 |
| `sports.png` | Sports | §6.10 |
| `player.png` | Full-screen video with its controls | §7 |

The pages other than Home are the later Android drawings of the same look, changed for this app: no texts or missed calls in the dock or on Information, no phone alarm or Autel button, and this app's own buttons in Sports and the player.

**When they disagree: this text, then the pictures, then the HTML.** Titles, scores and numbers are samples, and the drawn art stands in for real posters and backdrops.

### 2.1 Where the build differs from the pictures

| Picture shows | Build this | Why |
|---|---|---|
| App names as text on Home (`YT TV`, `Prime`) | The app's logo, or its name without one | The app has the logos (`AppTile`) |
| ESPN | Only if Jason adds it with **+ Add site** | It isn't one of the default sites, and has no logo in `assets/logos/` |
| Three posters on each collection's card | The collection's own Plex poster | A collection's movies are only loaded when it's previewed or opened |
| A "Playing" tile, always | The corner video, or **Just added** when nothing plays (§6.1) | |
| `1 h 12 m left, ends 9:54` | `1 h 12 m left · ends 9:54 PM`, with the clock format from Settings | The app's own style |

---

## 3. What was checked in the code

| # | Fact | Where |
|---|---|---|
| C1 | **Leaving a full-screen video pauses it.** The concept's corner video needs it to keep playing | `minimize_to_home`, `src/tv_nav/keys.rs` |
| C2 | **No video frames are drawn unless the video is full screen** | `before_rendering_laptop`, `src/video.rs`: returns early when `!video_full` |
| C3 | The frame is an `Image` (`TvUi.video`), so a page can draw it at any size | `ui/*/shell.slint` |
| C4 | A floating player bar shows over every dashboard while a video is loaded but not full screen. It would cover Material's own corner video | `DualPlayerBar` in `ui/laptop.slint` |
| C5 | The screensaver starts after 5 minutes on Home when the video isn't full screen | `tick`, `src/tv_nav/mod.rs` |
| C6 | Opening an app **stops** the Plex video and saves the place | `open_site` → `clear_tv`, `src/controller/sites.rs` |
| C7 | The Home hero is about what's playing. So with a video in the corner it would show the same title twice | `pick_hero`, `src/whats_on.rs` |
| C8 | Up next has at most 4 titles, without the hero's | `build_up_next`, `src/up_next.rs` |
| C9 | `HomeState.apps-bar` has up to 7 apps, last used first | `src/bridge/home.rs` |
| C10 | All three Library shelves are loaded, but the reader gives one at a time | `shelves`, `src/bridge/library_pages.rs` |
| C11 | Browse all's **All** is 10 random titles | `take_visit_positions(…, 10, …)` in `src/controller/library.rs`, and `truncate(10)` in `src/bridge/library/browse.rs` |
| C12 | `tint::poster_hue` already finds the main hue of a poster. Hues are kept as posters arrive | `src/tint.rs`, `src/bridge/home.rs` |
| C13 | Asking My-Dashboard for the Leaf's charge: `InfoState.check-leaf`. The app has no Leaf alarm, only messages on screen and by email | `ui/state/info.slint`, `src/bridge/info.rs` |
| C14 | A game has its channel (`ScoreboardGame.broadcasts`) and a link (`ScoreCard.game-url`). Nothing says which app shows that channel | `crates/core/src/models.rs`, `ui/state/sports.slint` |
| C15 | Outfit is already in the app | `assets/fonts/Outfit.ttf`, used by Beam |
| C16 | The scoreboard response replaces the Sports page's current result | `AppEvent::Scoreboard`, `src/bridge/mod.rs` |
| C17 | Settings handles directional keys before the dashboard does | `src/tv_nav/keys.rs`, `src/settings/mod.rs` |

Check these again before building: line numbers and names may have moved.

---

## 4. Look and shell

### 4.1 Registration

Follow [`docs/new-dashboard.md`](../new-dashboard.md). Values for this one:

| What | Value |
|---|---|
| `DashboardUi` | `Material`, id `"material"`, no old ids, last in `DASHBOARDS` |
| Picker texts | Name `Material`, sub `Left dock · rounded tiles`, description `Big rounded tiles, a dock on the left and colours from the artwork.` |
| Folders | `src/material/`, `ui/material/`, stub `ui/stubs/material.slint` |
| Feature | `ui-material`, also in `default` |
| Fixed-size lists | `ALL` in `dashboards.rs` and `DASHBOARDS` in `config.rs` go from 7 to 8. The Metro line in `ui/laptop.slint` lists every other id |

```rust
static INFO: Info = Info {
    ui: DashboardUi::Material,
    built_in: cfg!(feature = "ui-material"),
    tabs: &Tab::ORDER,
    settings_area: Rect { x: 196.0, y: 140.0, w: 1676.0, h: 908.0 },
    search: false,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: true,
    all_sports_days: true,
    library: LibraryInfo { shelf: 8, rail: true, all_episodes: true, episode_counts: true, browse: true },
};
```

A sketch. Check each field against its comment in `dashboards.rs`. Start from `src/windows/`, which has the same kind of pages, and share its `bridge/` readers instead of copying them.

### 4.2 Colors

Only the **hue** comes from the artwork. The lightness of each role is fixed, so text stays readable whatever the picture.

| Role | Lightness (L*) | Chroma | Dune | Blue | Green | Use |
|---|---|---|---|---|---|---|
| `bg` | 6 | 7 | `#1D1011` | `#0C171F` | `#0D1A1C` | Behind everything, and panels over a video |
| `box` | 15 | 10 | `#321F1F` | `#182A35` | `#1D3134` | Dock, cards, rows |
| `box-high` | 25 | 14 | `#4A2F2D` | `#24404F` | `#2B464A` | Second buttons, the clock, the open row |
| `primary` | 82 | 28 | `#FFB59D` | `#9FD4F5` | `#A5E6DC` | Main button, open section, chosen tab, bars |
| `on-primary` | 20 | 25 | `#5B1A08` | `#04344B` | `#063732` | Text and icons on `primary` |
| `text` | 95 | 6 | `#FBE9E4` | `#E4F2FA` | `#E8F6F3` | |
| `sub` | 80 | 11 | `#DCBFB7` | `#B3CBD8` | `#B9D2D0` | |

- **How:** a pure function in `src/material/palette.rs`, from a `tint::Hue` to these seven colors. Work in CIE LCh (lightness, chroma, hue), and lower the chroma when a color doesn't fit in sRGB. HSL won't do: yellow and blue of the same HSL lightness look very different. The three columns are what it should come close to, not exact values to hit.
- **The hue from C12 is an HSL hue.** Turn it into an LCh one first, through a mid color such as `hsl(h, 0.6, 0.5)`.
- **No clear hue, or no art:** the blue column.
- **Which title:** the one in the page's big picture. Pages without one (Apps, Information, Sports, Settings) keep the colors they were opened with.
- **When:** 250 ms after focus rests on another title, then a 400 ms fade.

The same for every title:

| Role | Value | Use |
|---|---|---|
| `leaf` | `#16382B`, fill `#285C45`, bright `#8FE0B4` with `#063823` on it, text `#E2FFEE`, second text `#B9DCC8` | Everything about the Leaf |
| `live` | `#FFB3B0` | Live games only |
| `sun` / `rain` | `#FFD58A` / `#3F6FB5`, rain text `#A9C8F5` | Weather |
| `focus` | `#FFFFFF` | Focus ring |

### 4.3 Type and shape

- **Outfit**, weights 400 to 700. Page title 60 / 700, big titles 68 to 112 / 700, headings 26 to 28 / 600, names 22 to 28 / 600, small text 20 to 22. Nothing under 18.
- Radius: big pictures and panels 48, cards 32 to 40, second buttons 20 to 26.
- **The main button, the chosen tab and the selected poster or card are full pills.** Shape says it as well as color. A card changes its radius over 150 ms.
- In Home's Apps group every second tile is a pill, as drawn.
- No blur, no shadows, no lines between things.
- Long titles get smaller first (`FitTitle`), then end in "…".
- Text on a picture always has a dark layer under it: `bg`'s hue, 90 % on the text's side, to 0 at 75 % of the width.

### 4.4 Frame of every page

| Part | Place |
|---|---|
| Dock | (20, 32, 136 × 1016), `box`, radius 48 |
| Page title, tabs beside it | x 196, y 32, 84 high |
| Status pill | Right edge 1888, y 32, 84 high: `41°, cloudy`, `Leaf 82%` in bright green, time 38 / 600 |
| Page area | (180, 140, 1708 × 908) |
| Gaps | 16 to 24 |

Home has no title and no status pill. Leaf unknown or not set up: it leaves the pill. OK on the pill opens Information.

### 4.5 Dock

Home · Apps · Information · Library · Collections · Sports · Settings. Spread evenly: one every 136.5 px, the first at y 92. Icon 30, name 18 under it. The open section has its icon on an 84 × 48 pill in `primary`, and its name in `text` / 600.

- Always there, except over a full-screen video. It doesn't grow or open.
- **Sports switched off in Settings:** gone, and the others spread out. **Live games:** a 12 px dot in `live` on the Sports icon.
- From section to section the page fades in over 200 ms, and the dock's pill slides in 300 ms.

It's the shell's menu, so `bar_focused` means the dock has focus. It is vertical, and `tv_nav` expects a menu above or below the page. So handle its keys in Material's `key`: ▲▼ move, OK or ▶ opens, and ◀ from a page's first column goes to it. Don't let ◀ ▶ on it switch sections.

---

## 5. The right column and the corner video

![Library while a video plays](concepts/library-video-playing.png)

Home always has this column. **Every other page gets it while a video is in the corner, and only then.** It's one component, `ui/material/column.slint`, so nothing jumps between pages.

| Tile | Place | Shows |
|---|---|---|
| Clock | (1400, 32, 232 × 232), a circle, `box-high` | Time 72 / 600, weekday, date. OK: the clock face picker |
| Weather | (1656, 32, 232 × 232), radius 36 | Icon 40, temperature 60 / 600, one line: the next rain, else the sky now. OK: Information |
| Leaf | (1400, 288, 488 × 190), a pill, `leaf` | Filled to the charge. `Leaf is charging`, 64 / 600, `85% by 12:10 AM`. OK: Information |
| Score | (1400, 502, 488 × 194), radius 36 | `Live, Q3 8:12`, the channel, both teams with scores. Leader 700, other 400. OK: that game in Sports |
| Heading | x 1416, baseline of 26 / 600 text centered on y 745 | `Playing` |
| Video | (1400, 778, 488 × 274), radius 40, 5 px outline in `primary` | The video, title and time left, **Pause**, **Close** |

When there's nothing to show:

| Tile | Then |
|---|---|
| Leaf not charging, or offline | `box` instead of green, no fill: `Leaf 82%` and when that was read (`leaf-last-value`, `leaf-last-time`). Done: full fill, `85% · done` |
| Leaf not set up | Tonight's low, and the chance of rain |
| No live game | The next game today, with its start time |
| No games today, or Sports off | Tomorrow's weather |
| More than one live game | The next one every 30 s. Not while the tile has focus |
| No weather | `Weather unavailable`. OK tries again (`check-weather`) |

**The score must be fresh on every page where it shows.** Fetch today's scores across all leagues when the tile first needs data and when the date changes. Refresh once a minute while a game is live or due. Store the tile's result, loading state and errors separately from the Sports page's requests (C16). A tile refresh preserves the Sports page's selected day, league, results and focus, even when the requests finish out of order.

### 5.1 The video keeps playing

The player's **Home** button goes to dashboard Home and puts the video in the corner. **Back** first closes the controls if they're open. With the controls closed, Back puts the video in the corner and restores the page and focused item from before playback. If playback was expanded from the corner, restore the page and focus from before expansion. In live mode the video keeps its sound. Shared playback changes:

| # | Change | For |
|---|---|---|
| 1 | `Dashboard::corner_video(&self) -> bool`, default false, true for Material | Identifies dashboards with corner controls |
| 2 | Keep playback running on minimize only when live corner video is active | C1 |
| 3 | `video.rs` draws frames in live corner mode at the tile's size | C2 |
| 4 | Hide `DualPlayerBar` while an embedded session has Material's corner controls. Keep it for mpv's own window | C4 |
| 5 | Keep the screensaver off while a corner video plays. Use the usual timeout while paused | C5 |

- **Slint must not know dashboards by name here.** Pass the answer on as a property, set where the dashboard changes.
- **Changing size:** 300 ms, `cubic-bezier(0.3, 0.7, 0.2, 1)`. Keep the large texture during the move and change its size once at the end. Making a texture per frame would stutter.
- **Round corners:** clip the image in a rounded rectangle. If that's slow or has ragged edges, draw four corner pieces in `bg` over it.
- OK on the video: full screen again. **Close** stops it and saves the place (`transport("stop")`).
- Opening an app stops it (C6). Playing something else replaces it.
- The ticker only shows over full-screen video.

**Fallback to verify in M0**

1. If the 300 ms transition flashes or stutters, try an instant layout change. Keep the current image until the first frame at the new size is ready.
2. If live corner playback still fails, pause the embedded session at its current position and show its artwork, title, time left, **Resume** and **Close** in the corner. OK on the tile or **Resume** restores full-screen playback at the same position. **Close** stops and saves the place. Keep the page layout and focus rules of the live tile.
3. Use the paused tile if the corner render target cannot be created. Provide a Material-only **Play video in corner** switch under Settings › Display for setups where the corner plays but stutters. For a session already in mpv's own window, keep the existing external-player behavior and floating bar.

### 5.2 The page makes room

With the column in, a page is 1196 wide (x 180 to 1376) instead of 1708, and the status pill goes.

- Rows and grids show fewer across: Browse all 6 instead of 9, Library 2 titles per group instead of 3, Apps 3, games 2, cast 5.
- Pages in two parts: left 380 wide, right 792.
- Information leaves out its own Leaf panel, because the column has the Leaf.
- **Focus stays on the same item**, even when it lands on another row.

---

## 6. Pages

### 6.1 Home

**Hero** (180, 32, 1196 × 664), radius 48: the title's backdrop, full size.

| Part | Spec |
|---|---|
| Text | x 236: `Continue watching` 26 / 500 at y 340, title 112 / 700 with its baseline at y 474, then `1 h 12 m left · ends 9:54 PM` 26 at y 500. A second title line grows upward |
| Buttons | y 560, 84 high, 14 apart: **▶ Resume** · Movie page (Episodes for a show) · From start |

Which title it's about:

| When | Hero |
|---|---|
| Nothing plays | `HomeState.whats-on`, like the other dashboards |
| **A video in the corner** | The first Up next title other than the corner title. If there is none, feature Just added if it is a different title. Otherwise show `Nothing queued` with a Library button. Use `full_art::rest_on` for the featured title |
| An app is open | That app: its color, logo and name, and when it was opened. The main button goes back to it |
| Nothing started | The first new title, with **Play** and no From start |
| Empty library | `Nothing queued` and a button to the Library |

**Below it**, headings 26 / 600 centered on y 745:

| Group | Place | Shows |
|---|---|---|
| Next up | 4 cards, 234 × 150, x 180 + 250 × i, y 778, radius 32 | Wide art, name 24 / 600, one line 20 under it. A bar at the bottom of started ones |
| Apps | 6 tiles, 87 × 68, x 1188 and 1289, y 778, 860, 942 | Last used first. OK opens the site in Brave |
| Playing / Just added | The corner (§5) | No video: the heading is `Just added`, with that title's art and name and no outline. OK opens its page |

- With a video in the corner, remove the hero title from Next up. Fill an open place with Just added if it is distinct from the hero, the corner title and the other cards (C8).
- OK on a Next up card opens its page. It doesn't play straight away.
- Fewer than four: leave the places empty.
- Starts on the hero's main button.

### 6.2 Apps

![Apps](concepts/apps.png)

- The sites from Settings › Streaming sites, last used first. Hidden ones don't show. 4 across and 3 down, 412 × 289, radius 48, 20 apart. More than 12: it scrolls by row.
- Each has its logo on its own color (`AppTile`). A near-black color becomes `#2A2A2D`, so the tile shows on the dark page. Logos that are only a symbol (Netflix, YouTube, Fandango at Home, YouTube Music) have the name under them, 25 / 600. No logo: the name, 40 / 700.
- **OK opens the site in Brave**, full screen, with the same command as the other dashboards (`HomeState.launch-app`). The way back is the one there is now: the pill in the browser, or `tvdash --home`.
- **+ Add site** beside the title opens `SiteEditor`.
- Starts on the last used app.

### 6.3 Information

![Information](concepts/information.png)

- **Tonight** (180, 140, 1196 × 600): a headline of 52 / 600 with what the weather does, one line of 26, and a chart of 9 hours. Temperature line in `sun`, 8 px, with its number at each hour. Rain bars in `rain`, with the chance under the hour. No bar at 0 %.
- **Five days**, y 764, 284 high, starting with Today, which is a pill in `box-high`.
- **Leaf** (1400, 140, 488 × 908) in `leaf`: a ring of 360, `85% by 12:10 AM` 40 / 600, the time to go, and **Check Leaf now**, which calls `InfoState.check-leaf`. tvdash never contacts the car itself.
  - Done: full ring, `85% · done`. Not charging or offline: the last reading and its time. Not set up: no panel, and the chart is 1708 wide with 12 hours.
- **Nothing about texts or calls**, and no alarm button.
- Weather advisory: a bar above the headline, OK opens the shared card. No weather: `Weather unavailable` and Retry.
- Build the rows in `information()` from `Facts`. The headline rules are already in `src/windows/information.rs`: move them to `bridge/` and use them from both.
- Starts on **Check Leaf now**, else on the first hour.

### 6.4 Library

![Library, movies](concepts/library-movies.png)

- Tabs beside the title: **TV series** · Movies · Browse all.
- Big picture (180, 140, 1708 × 576): the highlighted title 112, its facts, a bar of 560 × 12 when it's started, **Resume** or Play, and Movie page or Episodes. It changes 250 ms after focus rests on a poster.
- **Three groups beside each other**, 529 wide, 60 apart, headings at y 742, posters at y 797. Three titles each, 167 × 251, radius 26, 14 apart. **Nothing scrolls.**
  - TV series: Continue watching · Start watching (numbered 1 to 3) · Recently released
  - Movies: Continue watching · Recently added · Recently released
- **OK on a group's heading** opens the whole shelf in Browse all's layout, without the letters. ▲ from its posters goes to the heading.
- OK on a poster opens its page. Fewer than three: empty places. An empty group goes, and the others move left.
- Needs a reader for all three shelves at once, next to `shelves` in `bridge/library_pages.rs` (C10).

### 6.5 Browse all

![Browse all](concepts/browse-movies.png)

- **Movies** and **TV series** beside the title, then the letter and its range: `B, 1 to 27 of 63`.
- **Letters:** a bar (180, 140, 1708 × 64), radius 32: All, #, A to Z. The open one is a pill in `primary`. A letter without titles is at 35 % and is skipped. ◀ ▶ while the bar has focus opens a letter, 250 ms after focus rests on it.
- **Posters:** 9 across, 3 down from y 224, 175 × 264, radius 26, 16 apart. Watched: a check at the top right. Started: a bar at the bottom.
- **Paging:** ▼ from the last row, or the wheel, turns to the next page. ▲ goes back. Each page holds 27 titles at full width and 18 with the corner column. When the layout changes, show the page containing the focused title and keep focus on it.
- **All** is a sample of 27 random titles sorted A to Z. Keep that sample when the corner opens or closes. Today it's 10 in two places (C11): make the sample size a field of `LibraryInfo`, and keep 10 for the others.
- Opens on All. Back from a title returns to the same poster.
- Names aren't under the posters. A title without a poster has its name on `box-high`.

### 6.6 Movie

![Movie](concepts/movie.png)

- Big picture (180, 140, 1708 × 520): title 104, facts and time left, two lines of summary, bar, **Resume** · From start · Trailer · Mark watched. **Back** beside the page title.
- Tabs at y 688: Cast and crew (8 across) · Trailers and extras (5) · the collection's name. A tab with nothing in it isn't there. Tabs switch as focus moves along them.
- The collection's tab is one card: its poster, `Movie 3 of 5` and what's next. OK opens the collection on this movie.
- People can be highlighted, but OK does nothing on them, as in Float and Windows.

### 6.7 Show

![Show](concepts/show.png)

- Left (180, 140, 760 × 908): the show's art, `Season 2, Episode 5`, its name 68, time left, bar, **Resume** · From start · Trailer. The show's name is the page title.
- Right, 924 wide: a tab per season, then Cast and crew, Extras. Many seasons: the tabs scroll sideways. It must work for a show with 20.
- Episodes 125 high every 139, six in view: picture 180 × 101, number and name, length, **Watched** or **Next**. The next one is a pill in `box-high`.
- Opens with the next episode two from the top. A season loads 250 ms after focus lands on it.
- After the last episode: the next season's button. Specials last (`title_pages::in_order`).

### 6.8 Collections

![Collections](concepts/collections.png)

- Tabs: **In progress** · A to Z. Cards 3 across and 3 down, 289 high: the Plex poster, the name, `4 of 11 watched` and a bar. More than nine turn a page at a time.
- Nothing in progress: it opens on A to Z.

### 6.9 One collection

![One collection](concepts/one-collection.png)

- Beside the title: **Back**, the order (collection, release date, A to Z), **Hide watched**.
- Left (180, 140, 560 × 908): the highlighted movie, `Next, 3 of 7 watched`, title 72, year and length, **Play** (Resume if started) · Movie page.
- Right: posters 4 across, 2 down, with name and year. **Watched** as a label, the next one as a pill. More than 8 turn a page at a time.
- More than 24 movies by release date: decade buttons above them (`nav::decades`).
- Opens on the next movie to watch, or on the movie you came from (`open_collection`).

### 6.10 Sports

![Sports](concepts/sports.png)

- Beside the title: **Scoreboard** · Competitions, then ‹ Today ›, then the league (`All sports`). OK on the league opens a list of them.
- **Large cards**, 842 × 420: live games, up to 2, else the next 2. Status, league and channel, teams 46 with their logos, score 68, **Open game** (its `game-url`) and **Details**.
- There's no "Open YouTube TV" button. Nothing in the data says which app has a channel (C14), so the card names the channel and Jason opens the app from Apps.
- **Small cards:** any live games beyond the two large cards come first, then later and finished games. Each game appears once. Cards are 196 high, four per row at full width and two with the corner column. Show two rows per page. OK opens the game.
- **Details:** points per period, place and channel, and the links there are: Stream · Live stats · Audio · Details.
- **Competitions:** the same small cards, in groups by league, with the day's matchups.
- The leading score is 700, the other 400. Tied or not started: both 600. Team colors come from the logo (`sports_pages::team_hue`).
- A refresh keeps focus on the same `event-id`. Loading, failed and empty: the shared `Words`.

### 6.11 Settings

The shared page in `settings_area`, with Material's `SettingsStyle`: Outfit, `box` cards, `box-high` when focused, `primary` accent, `focus` ring, card radius 40, row 26, button 26, icon radius 0.5. The title and status pill are the normal frame.

- Add **Play video in corner** to Display for Material. Turning it off uses the paused Resume tile (§5.1). The colors come from the artwork, so there's no Theme or Accent row.
- Give shared Settings a way to use the same horizontal focus exits as the rest of Material (C17). At the left edge, ◀ enters the dock. At the right edge, ▶ enters the nearest tile in the right column when visible. Returning restores the Settings row that had focus. Apply the exit at the edge of the active Settings view, after any local arrow action.
- No picture, because the Android one shows other settings than this app has.

---

## 7. Full-screen video

![Player](concepts/player.png)

The same controls as today, in Material's shapes: Pause · Stop · Home · Subtitles · Audio · Sleep · Next ep · From start · Ticker · its style.

- **Keep the order and the numbers 0 to 9.** `tv_nav/keys.rs` decides what ◀ ▶ and OK do by `TvUi.focused-tile`, and it stays unchanged.
- New component `ui/material/player.slint` in place of `TvPlayerHud`: (56, bottom 48, 1808 wide), `bg`, radius 56. Name 36 / 600, the episode 22, time in and time left on the right, a bar of 14 to click or drag, buttons 84 high with their names under them at 21. Pause is a wider pill in `primary`.
- **Home** puts the video in the corner on dashboard Home. **Back** puts it in the corner on the previous page once the controls are closed (§5.1).
- The track list, hiding after 3.5 seconds, and the two ticker buttons that come and go: as in the shared one.
- The ticker, next episode card, sleep picker and warnings are the shared ones.

## 8. Startup

`src/material/intro_frame.rs`: a pure function like Float's, pushed by the timer in `intro.rs` into a `MaterialIntro` global. About 1.1 s, a wait until Home is ready, then 1.4 s.

| What | From | To |
|---|---|---|
| The clock circle | The middle of the screen, 420 px, fading in | Its place at (1400, 32), 232 px |
| Dock | 156 px to the left | Its place, sections one after the other, 50 ms apart |
| Hero | Hidden, 40 px lower | Its place, 0.2 s after the clock starts to move |
| Weather, Leaf, score | Hidden | One after the other, top to bottom |
| Next up, Apps, corner | Hidden, 40 px lower | Their places, last |

- While it waits, a ring turns around the clock.
- The last frame is exactly Home without the animation. Any key skips it once Home is ready.

---

## 9. Focus and keys

Use `nav::page::PageFocus`. Targets have names, never numbers: `resume`, `page`, `start`, `up:<key>`, `app:<id>`, `added`, `clock`, `weather`, `leaf`, `score`, `corner`, `corner:pause`, `corner:close`, `tab:<id>`, `item:<key>`, `letter:<x>`, `season:<key>`, `ep:<key>`, `coll:<key>`, `decade:<year>`, `game:<event-id>`, `back`, `add`.

- The ring is 4 px in `focus`, 4 px away from the item, in the item's own shape. Exactly one thing has it.
- Pointing with the mouse moves the same focus. A click is OK.

| From | Key | Goes to |
|---|---|---|
| A page's first column | ◀ | The dock, on the open section |
| The dock | ▶ | The item you left |
| A page's top row | ▲ | The tabs, on the chosen one |
| A page's last column | ▶ | The right column, when it's there: the tile nearest in height |
| The right column | ◀ | The item you left |
| Home, hero buttons | ▼ | Next up |
| Home, last Next up card | ▶ | Apps, then the corner |
| The corner video | ▶ | Pause, then Close |

| On | Back |
|---|---|
| Full-screen video | Closes the controls, then the page it started from, with the video in the corner |
| Movie, Show, one collection, a whole shelf, a game | Where you came from |
| A section | Home |
| Home | Nothing |

If the corner goes while it has focus (the video ends or is closed), focus goes back to the page.

---

## 10. Steps

One branch. Each step builds and can be looked at. Jason runs every Cargo command, one at a time, with the memory limits in `GEMINI.md`. Stop after each step.

| Step | What | Done when |
|---|---|---|
| M0 | **Try the corner video first** (§5.1), with a plain tile on an empty Material page | Verify live corner playback at 1080p and 4K, including both directions of the transition. If the animated change fails, try the instant change. Verify the paused Resume fallback, including returning full screen at the same position and saving the place on Close. Record which modes passed and check with Jason before M1 if live playback still fails on either display |
| M1 | Registration, theme, palette, dock, empty pages, Settings | It's in the picker, survives a restart, and every section opens |
| M2 | Home and the right column | All the states in §5 and §6.1 |
| M3 | Apps and Information | |
| M4 | Library and Browse all | |
| M5 | Movie and Show | A long show and one with 20 seasons work |
| M6 | Collections | A collection of 25 and one of 100 movies work |
| M7 | Sports | 0, 1, 3 and 6 live games look right |
| M8 | Player controls, then every page with a video in the corner (§5.2) | |
| M9 | Startup, and the picker's preview | |

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo run -j 1 -p tvdash --no-default-features --features ui-material -- --windowed --layout tv
```

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash --no-default-features --features ui-material -- --test-threads=1
```

M0, M4 and M8 touch shared code, so run the tests with the default features after those too. Don't bump the version or build a release until Jason asks.

### M0 prototype check

Use the Material-only build and select **Play** on the prototype to start the Plex title it shows. Check on 1080p and 4K outputs. Close the full-screen controls with Back, then press Back again to shrink the video. Let the tile play with sound, pause it, expand it with OK, and repeat using the player's **Home** control. Switch **Resize** to **instant** to compare transitions. Check for a flash both ways.

Open Settings › Display and switch off **Play video in corner**. Back out to the prototype and check that minimizing pauses on artwork. **Resume** should go full-screen at the same position, and **Close** should save the place. The M0 switch and resize choice apply to the current run.

Run the config and shared playback tests one command at a time, along with the Material-only test command above.

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash-core -- --test-threads=1
```

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash -- --test-threads=1
```

### M1 shell check

Use the Material-only build to open every section by remote and mouse. From a page, press Left to enter the dock. Up and Down move focus without opening another section. Press OK or Right to open it. Turn Sports off and confirm the dock skips it. The Home tile can start a Plex title so the M0 playback checks are still available. The instant resize toggle is now **Animate player resize** in Settings › Display.

From the left edge of Settings, press Left to enter the dock, then Right to restore the Settings row. From the right edge, press Right to enter the status pill or corner controls, then Left to return to the same row. Close the corner video while it has focus and verify that Settings widens and restores the row.

With a default-feature build, pick Material in Settings › Display, restart, and confirm that Material is still selected. Open a colorful Plex title on Home and check that the shell colors settle with the artwork, then open Apps or Settings and check that those colors carry over. Artwork-free Home uses the blue palette. M1 supplies the section frames. Their page content and independent score refresh arrive in the later steps above.

### M2 Home and right column check

Open Home with a partly watched title, an unstarted title, an open app, and an empty Plex queue. Check Resume, From start, the detail-page button, Next up, the six recent app tiles, and Just added. Start a video and minimize it. Home should feature another title, and the same right column and player should carry across sections. Starting another title or opening a site replaces or closes the current playback.

Open the clock face picker from the clock tile. Check weather and Leaf with recent readings and with each unavailable. With Sports on, check the next scheduled game and the 30-second rotation through live games. Focus the score tile to hold it, open a matchup, and use Back to return. Switch Sports off and verify the tomorrow forecast fills its space. A right-column score refresh preserves the Sports page result and filters.

### M3 Apps and Information check

On Apps, check that hidden sites stay out, the last opened site has initial focus, and more than twelve sites scroll by row with the remote and mouse wheel. **Add site** opens the shared editor. Select a site to check that Brave opens it and the browser's Home pill returns to tvdash. With a corner video, the Apps grid has three columns and keeps the focused site during reflow.

On Information, check the temperature line, rain bars and five-day outlook. Check Retry with weather unavailable, and open a weather advisory through the shared card. With Leaf configured, focus starts at **Check Leaf now** and the chart shows nine hours. Without Leaf the chart uses the full width and shows twelve hours. With a corner video, the right column supplies the Leaf tile and the chart uses nine hours.

## 11. Tests, and done when

Tests:

- [ ] `walk.rs`: its buttons and a test. Focus is never lost
- [ ] Every page by remote, every button pressed, with and without a video in the corner
- [ ] Palette: `text`, `sub` and `on-primary` have at least 4.5:1 on what they sit on, for every hue in steps of 10
- [ ] Targets don't overlap, on every page, with and without the right column
- [ ] The column's tiles in each state of §5
- [ ] Home's hero: nothing playing, a corner video, an app open, an empty library, and a corner video with no eligible Up next title
- [ ] Player Home lands on Home. Back dismisses the controls, then restores the previous page and focus
- [ ] The paused Resume tile works by remote and mouse, preserves the place, and follows the usual screensaver timeout
- [ ] The score tile refreshes independently while Sports shows a different day or league and keeps that page's focus
- [ ] Settings moves focus to the dock and to the right column, and restores the previous Settings row on return
- [ ] `corner_video` off: the other seven still pause when a video is left, and still have the floating bar
- [ ] **All** in Browse all: the same 27 sampled titles and focused title survive reflow between pages of 27 and 18. The other dashboards sample 10
- [ ] With 3 or 6 live games, all are reachable and appear once, including with the corner visible
- [ ] `intro_frame`: the last frame is Home as it stays
- [ ] The full suite with all eight, and a build with only `ui-material`

On screen:

- [ ] Every page matches its picture at 1080p and works at 1440p and 4K
- [ ] The corner video keeps its sound and picture from page to page, and nothing covers it
- [ ] Every app on Home and Apps opens its site in Brave, and the way back works
- [ ] Nothing mentions texts, calls, a phone or Android
- [ ] Red is only used for live games
- [ ] Everything works by remote, air mouse and mouse
- [ ] The other seven dashboards look and work the same as before

---

## 12. Still to decide

| # | Question | Suggestion |
|---|---|---|
| Q1 | When to add a light look by day, as on Android? Jason agreed to dark only for now | Later, as its own step. Light colors and pictures for these pages exist in `docs/ui-update/` on `Feature/ui-update` in the `tvdash-android` repo. Home would need a light picture first |
| Q2 | Should Material become the default dashboard? | No. Metro stays, until Jason has used this one for a while |
| Q3 | Should leaving a video keep it playing in the other dashboards too? | No. They have no place to show it |
