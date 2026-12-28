# tvdash Windows UI: build spec

> Pictures, mockups and sample code named here were removed from the repo on 2026-12-27. To get them back: `git restore --source=22fe4c0 -- docs/windows`. This also restores the old text of this spec.

Written 2026-12-26 against `development` at `8ad825b` (v1.26.0). A sixth dashboard. Built in v1.27.0; what differs from the plan is in the change log at the end.

**Design:** https://claude.ai/artifact/PpU6cjxMwvZe7FnaYVpBHN, page "Windows, chosen". Every board plays. Where this spec and a board differ, this spec wins.
**Pictures:** `docs/windows/concepts/` on `feature/windows-ui`, one per screen. Its README says which section of this spec each one belongs to.
**What was turned down:** `claude/tvdash-windows-ui-progress.md` in the tvOS project docs, not in the repo.

**Before starting:** do the TV check in `docs/unified-base/tv-checklist.md`. Steps 1 to 7 of the unified base are merged, and the TV check is all that's left of that plan. The rule was no new dashboards until step 7 is done.

---

## 0. Decisions

| Topic | Decision | By |
|---|---|---|
| Idea | Every section is a window. Zoom out to see all seven, pick one and it grows | Jason |
| Nav | At the top. Previews drop down from it | Jason |
| Borrowed | Leaf ring around the clock (Orbit), nav previews (Float), Up next backdrop on Home (Cinematic), live count on Sports (Metro) | Jason |
| Home | Open glass | Jason |
| Apps | Glass shelf, the app's logo large in the background | Jason |
| Information | Tonight on one chart | Jason |
| Library | One shelf at a time | Jason |
| Browse all | Zoom into a letter | Jason |
| Movie | Tabs in the panel | Jason |
| Show | Side panel | Jason |
| Collections | Movies fanned out, with a small poster card in each button | Jason |
| One collection | Side panel | Jason |
| Sports | Wall of windows | Jason |
| Settings | The shared page, unchanged, inside a window frame | Jason |
| Startup | Ring, then zoom | Jason |
| Back from a section | Zooms out. Back again opens Home | Suggested |
| `+ Add site` on Apps, `Check Leaf now` on Information | Shown in the demos | Suggested |
| Accent | Blue only. No Accent row | Jason |
| OK on a cast member | Nothing happens, the same as Float (`acts: !person` in `ui/float/detail.slint`) | Jason |
| ★ on teams you follow | Not in this UI | Jason |
| Search | None, like Float | Suggested |

---

## 1. What can't be built as drawn

| In the demo | In the app |
|---|---|
| All seven pages are drawn all the time, and the camera moves over them | Slint only builds the page on screen. The zoom uses **saved pictures** of the other sections (§4) |
| Sports takes each team's color | The data has no team colors. Take the hue from the team's **logo** with `tint::poster_hue`, the way posters get theirs. No logo: `#22304A` |
| Each letter tile shows a title | Only the number of titles per letter is loaded. Show `84 movies` instead |
| Glass | A flat see-through color. No blur |

---

## 2. Registration

Follow `docs/new-dashboard.md`. Values for this one:

| What | Value |
|---|---|
| `DashboardUi` | `Windows`, id `"windows"`, no old ids, last in `DASHBOARDS` |
| Picker texts | Name `Windows`, sub `Top nav · windows · zoom`, description `Every section is a window. Zoom out to see them all, pick one and it grows.` |
| Folders | `crates/app/src/windows/`, `crates/app/ui/windows/`, stub `ui/stubs/windows.slint` |
| Feature | `ui-windows`, also in `default` |
| Font | Inter, already in the app |

```rust
pub struct Windows;

static INFO: Info = Info {
    ui: DashboardUi::Windows,
    built_in: cfg!(feature = "ui-windows"),
    tabs: &[Tab::Home, Tab::Apps, Tab::Information, Tab::Library, Tab::Collections, Tab::Sports, Tab::Settings],
    settings_area: Rect { x: 160.0, y: 226.0, w: 1600.0, h: 800.0 },
    search: false,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: true,
    all_sports_days: true,
    library: LibraryInfo { shelf: 8, rail: true, all_episodes: true, episode_counts: false, browse: true },
};
```

A sketch. Check each `LibraryInfo` field against its comment in `dashboards.rs`: this Library shows one shelf at a time, which is what `rail` is for.

> **Name clash to watch:** `cfg(windows)` and `target_os = "windows"` mean the operating system. `displays.rs` and `build.rs` use them. The folder and the id are fine, but don't search and replace the word.

---

## 3. Look

All numbers are in 1920 × 1080 design px, multiplied by `TvUi.u`.

### 3.1 Colors

| Token | Value | Use |
|---|---|---|
| `bg` | `#0B1020` | Behind everything |
| `nav` | `#0F1420F0` | Top bar, 1 px line `#FFFFFF1F` under it |
| `glass` | `#0F1420E0` | Panels, 1 px edge `#FFFFFF24` |
| `window` | `#222735` | Settings frame |
| `item` | `#FFFFFF17` | Cards and rows on glass |
| `button` | `#FFFFFF2E` | Second buttons |
| `button-main` | `#F1F3F7`, text `#11151F` | Resume, Play |
| `text` / `sub` / `muted` | `#F1F3F7` / `#D3D9E4` / `#A0A6B5` | |
| `focus` | `#5B9DFF`, fixed | Ring: 4 px, 3 px away from the item |
| `good` | `#7EE0B0` | Leaf, ✓ |
| `next` | `#FBBF24`, text `#1C1505` | "Next" and "Up next" tags, Library tabs |
| `live` | `#FF5A5F`, text `#FF9A9D` | Live games only, never anything else |

**Sections:** Home `#5B9DFF`, Apps `#A78BFA`, Information `#2DD4BF`, Library `#FBBF24`, Collections `#F472B6`, Sports `#FB7185`, Settings `#A9B6C9`. Used for the nav icon, the line under the open section, and the selected tab on that page.

### 3.2 Type and shape

- Inter. Smallest text 18
- Titles 700 with −2.5 px tracking. Everything else 400, 500 or 600
- Panels radius 18, cards and buttons 12, windows 16
- Titles that don't fit get smaller first (`fit_title.slint`), then end in "…"

### 3.3 Frame of every page

| Part | Place |
|---|---|
| Nav | 0, 0, 1920 × 104 |
| Page area | 120, 142, 1680 × 900. Side margins inside it 24 |
| Backdrop | Full screen, with a dark layer from the left: 85 % at the edge, 55 % at 42 %, 15 % at 78 % |

---

## 4. Shell: nav, previews and zoom

### 4.1 Nav

- Left: **All sections** zooms out. Click it again or press OK on it to return to the section you came from, even if you moved focus to another window.
- Middle: the seven sections, 64 high, icon 24 and name 21. The open one is 600 with a 4 px line in its color. Sports has a red `2 live` pill while games are live
- Right: `41° cloudy` over `Leaf 82%`, then the clock, 88 px, with the Leaf ring around it: track `#3B4557`, 7 px, charge in `good`
- Leaf offline or unknown: no Leaf line, and the ring is only the track
- Sports switched off in Settings: it's gone from the nav and from the zoomed-out screen

### 4.2 Previews

When a nav item has focus, its preview drops down under it after 150 ms (180 ms, fade and 14 px down).

| Section | Shows |
|---|---|
| Home | Continue watching, 5 |
| Apps | Last used, 5 |
| Information | Tonight: 9 PM, 11 PM, 1 AM, tomorrow, Leaf |
| Library | Recently added, 5 |
| Collections | Started, not finished, 5 |
| Sports | Live, then next, 4 |
| Settings | Screensaver, Sleep timer, Time format, Dashboard UI |

Previews can't be focused. OK opens the section.

### 4.3 Zoomed out

Windows at 0.25, so 420 × 225. First row four, x `60 + 460 × i`, y 290. Second row the rest, centered, y 615. Name 26 / 600 and one line 21 under each. Focus: 5 px white ring.

This is a state of the shell (`WindowsState.overview`), not a `Page`, so the page stack in `tv_nav` doesn't change. While it's open, the targets are `win:home`, `win:apps` and so on.

### 4.4 Saved pictures

- One per section, 1680 × 900, about 6 MB each and 42 MB together, whatever the size of the TV
- Only `take_snapshot()` runs on the UI thread. Cropping, resizing and JPEG run on another one: together they take longer than the picture
- Loaded one at a time before the first zoom-out: seven at once made its first frame late
- Taken with `window().take_snapshot()`, cropped to the page area, **500 ms after the page stopped changing**, never on the key press itself
- Kept in memory for the zoom, and saved as JPEG in the cache folder for the next start
- Taken again when the section was open and changed. A picture from an earlier start is fine
- No picture yet: `window` with the section's icon and name
- Settings: only its first screen, never an open Accounts section

### 4.5 The zoom

600 ms, `cubic-bezier(0.3, 0.7, 0.2, 1)`.

- **Out:** put the picture of the open page over it, remove the page, shrink the picture to its place while the others appear
- **In:** grow the picture to the page area, build the live page under it, fade the picture out in 150 ms
- Section to section from the nav: a 200 ms fade. The full zoom only happens through the zoomed-out screen
- The picture only changes `x`, `y`, `width` and `height`. No `transform-scale` needed

### 4.6 Back and arrows

| On | Back does |
|---|---|
| Open preview | Closes it |
| Movie, Show, one collection, letter, game | Goes to where you came from |
| A section | Zooms out |
| Zoomed out | Opens Home |

▲ from the top row goes to the nav. ▼ goes back to the item you left. Pointing with the mouse moves the same focus. Lists only scroll up and down.

---

## 5. Pages

Places are inside the page area (0, 0 is its top left corner).

### 5.1 Home

| Part | Spec |
|---|---|
| Text | x 24, bottom 306: `Up next · Season 2, Episode 5` 24 / 600, title 128, episode and time left 26, bar 560 × 5 |
| Buttons | **Resume** · Episodes (Movie page for a movie) · From start. 68 high |
| Right | `Drizzle after 11 PM • Leaf full by 6:10 AM` 22 |
| Panel | 262 high: Continue watching 5 · Just added 2 · Last used 4 apps, 2 × 2 |

Start: Resume. Nothing to continue: the first new title with **Play**. Empty library: a button to the Library. No sports on this page.

### 5.2 Apps

- Panel 344 high, 6 × 2, last used first, `+ Add site` on the right of its heading. More than 12: the panel scrolls
- Above it: `Last opened 20 min ago` 24 / 600 and the app's name 128
- Background: a glow in the app's color, with its logo large at x 43 %, y 12.5 %, 52 × 38 %. No logo: only the glow
- `+ Add site` opens `SiteEditor`. Hidden sites don't show

### 5.3 Information

- Headline of two lines, 62 / 600: what the weather does tonight, and when Leaf is full
- Chart 420 high over 12 hours: temperature line `#FFD27A`, rain bars `#5B9DFF`, Leaf line `good`, both lines 7 px
- Under it one column per hour: time, temperature, rain, Leaf. Below that a strip with five days
- **Check Leaf now** on the right calls `InfoState.check-leaf`: My-Dashboard is asked at once, instead of at the next minute. tvdash never contacts the car itself
- Leaf line: straight from the charge now to the target at `Facts.leaf_stop`, then flat. Not charging: no line, and the second headline line gives the charge
- Weather advisory: a line above the headline, OK opens the shared card. No weather: `Words` "Weather unavailable"

Build the rows from `Facts` in `information()`, like Float does.

### 5.4 Library

- Text: shelf name, title 108, year, length and time left, bar
- Panel 438 high: tabs **Movies** · TV Series, **Browse all** on the right, one shelf of 8 posters (272 high). ▼ brings the next shelf, `1 of 3` on the right
- Movies: Continue watching, Recently added, Recently released. TV Series: Continue watching, Start watching (6, numbered), Recently released
- Backdrop: art of the highlighted title, 250 ms after focus rests on it

### 5.5 Browse all

- Panel 900 high: `‹ Library`, Movies, TV Series, then 7 × 4 tiles: All, #, A to Z, with the number of titles. A letter without titles is dim and is skipped
- OK zooms in (scale 0.6 to 1, 300 ms): Library's layout with a row of 8, more rows on ▼
- **All** = 10 random titles, A to Z (`browse_rotation.rs`)

### 5.6 Movie

- Back button. Text at bottom 352: title 104, facts, two lines of summary, bar, **Resume** · From start · Trailer · Mark watched
- Panel 328 high with tabs: Cast & crew (8 per row) · Trailers & extras (5) · the collection's name. A tab with nothing in it isn't there
- Tabs switch as focus moves along them. OK on the collection's tab content opens the collection on this movie
- People can be highlighted, but OK does nothing on them, here and on the Show page. Same as Float

Mark watched isn't on the board. The other dashboards have it, so it goes here too.

### 5.7 Show

- Left, 680 wide, bottom 24: title 104, facts, summary, `S2 E5 · Trojan's Horse`, bar, **Resume S2 E5** · From start · Trailer
- Right, 930 × 900: tabs Episodes · Cast & crew · Trailers & extras
- Seasons 206 wide, 84 high, with `Watched` or `4 of 10 watched`. Episodes 100 high every 112, seven visible: picture 150 × 84, `5 · Trojan's Horse`, time, ✓
- The list opens with the previous episode on top. A season loads 250 ms after focus lands on it
- ▶ from the buttons goes to the next episode, ◀ from there to its season
- After the last episode: `Season 4 ›`
- Specials last. Must work for Grimm (6 × 22) and for 20 seasons: the season list scrolls

### 5.8 Collections

- Panel 412 high: 6 × 4 buttons, 262 × 72, A to Z. Each has its **Plex collection poster**, 48 × 72, the name, then `4 of 7`, the number of movies, or ✓. Started ones have a bar along the bottom. More than 24: it scrolls
- Above it on the left: name 76, facts, `Next: Prometheus (2012)`
- On the right the fan: posters 214 × 321, one every 146 px, each over the one before. ✓ on watched ones, **Next** on the next
- More than 7 movies: 6, starting one before the next to watch, then `+19 more`
- Movies load with `Library.preview-collection` 250 ms after focus rests. Until they arrive, show empty cards, not the last collection's

### 5.9 One collection

- Top left: `‹ Collections`, **Order** (collection, release date, A to Z), **Hide watched**
- Left: the collection and progress, the highlighted movie's title 84, year and state, **Play** (Resume if started) · Movie page · Trailer
- Right, 930 × 900: 5 × 3 posters, 253 high
- Decade buttons over them only with release order, more than 8 movies and 2 or more decades (`nav::decades`). More decades than fit: a second line
- Opens on the next movie to watch, or on the movie you came from

### 5.10 Sports

- Opens on Competitions
- Top line: Scoreboard · Competitions, the date with ‹ ›, refresh. League buttons on the right, A to Z after All
- **Large windows**, 290 high: live games, up to 3. No live game: the next 3 of the first group. Title bar with `● Q3 8:12` and the league, teams with 58 px logos, points per period, score 46, place and channel. Period points only with 1 or 2 large windows
- **Panel** below: the rest in groups, 7 across, 118 high. Scoreboard: Live, Upcoming, Final. Competitions: only today's. It scrolls
- Leader 700, other 400. Tied or not started: both 600
- OK zooms into a game: large teams and score, points per period, **Open game**. For an event: Stream · Live stats · Audio · Details, only those with a link
- Backdrop: both teams' colors (§1) in two glows
- A refresh keeps focus on the same `event-id`
- Loading, failed and empty: the shared texts in `Words`

### 5.11 Settings

- The shared page in `settings_area`. The shell draws the frame: 120, 142, 1680 × 900, `window`, radius 16
- Title bar 52 high, `#A9B6C933`: a 14 px square in `#A9B6C9`, `Settings` 20 / 600, then `· Display` for the open section
- `SettingsStyle`: Inter, card `#2D3343`, focused card `#3A4257`, button `#3D465C`, card radius 16, rows and buttons 12, icon radius 0.24, ring `focus`
- Icon colors in order: `#3568D4` `#27804F` `#B3601C` `#B13A30` `#6748C4` `#1D7577` `#5B6473`
- The board centers the eight buttons a little lower. Don't change the shared page for that
- No rows of its own: no Accent and no Theme. The trait's `settings_rows` adds a Theme row by default (`dashboards.rs`), so return an empty list
- The Display button's line, `Dashboard, accent, screensaver`, is fixed text in `settings/sections.rs`. For Windows it reads `Dashboard, screensaver`

---

## 6. Startup

`src/windows/intro_frame.rs`: a pure function like Orbit's, pushed by the timer in `intro.rs` into a `WindowsIntro` global. `logo_len` **1300 ms**, `reveal_len` **2100 ms**.

| What | From | To | Change |
|---|---|---|---|
| Ring and time | 0.10 | 0.50 | Fade in at 960, 446, 352 px |
| Name `tvdash` | 0.15 | 0.62 | Fades in under the ring |
| Ring fills | 0.25 | 1.30 | 0 to the Leaf's charge |
| **Waits here** | | | Until Home is ready, or `max_hold_secs` |
| Name | 1.23 | 1.50 | Fades out |
| Dark layer | 1.25 | 2.05 | Fades out over the wallpaper |
| Ring | 1.30 | 1.93 | Rises to y 154, 211 px |
| Windows | 1.30 | 2.19 | Fly from the middle of the screen to their places in §4.3, from 0.15 of their size. 0.75 s each. Apps, Information and Sports first, then Library and Collections or Settings 0.07 s later, Home last |
| Zoom into Home | 2.27 | 3.22 | §4.5, `cubic-bezier(0.45, 0, 0.15, 1)` |
| Ring | 2.27 | 3.19 | Flies to the clock at 1844, 52 and becomes it |
| Nav | 2.55 | 3.15 | Comes down |
| Weather and Leaf text | 3.10 | 3.40 | Fades in, so the ring doesn't cross it |

- **While waiting:** a 60° part of the ring keeps turning, once every 1.2 s, so it never looks stuck. When Home is ready it fills and goes on. Not on the board
- Leaf unknown: the ring fills completely
- Windows use the saved pictures from last time. First start: icon and name
- Any key goes to the end once Home is ready. Startup animation off: Home at once
- Only position, size and opacity change

---

## 7. Focus

Use `nav::page::PageFocus`, starting from `src/metro/`. Targets have names, never numbers:

`back`, `resume`, `start`, `trailer`, `watched`, `tab:<id>`, `item:<key>`, `app:<id>`, `season:<key>`, `ep:<key>`, `coll:<key>`, `decade:<year>`, `league:<id>`, `game:<event-id>`, `win:<tab>`

| Leaving | Lands on |
|---|---|
| Into a row of tabs, seasons or decades | The selected one, not the nearest |
| Into the episodes | The episode last focused, else the next one |
| Into the movies of a collection | The one last focused, else the next one |
| Back to the zoomed-out screen | The window you came from |

---

## 8. Steps

One branch, `feature/windows-ui`, off `development`. Each step builds and can be looked at. Jason runs the Cargo builds on the host, one at a time, as `GEMINI.md` describes.

| Step | What | Done when |
|---|---|---|
| W0 | **Try the zoom first.** Take a picture of a page at 1080p and 4K on the TV computer, and grow it from 0.25 to 1. Write down the times | The picture takes under 50 ms and the zoom is smooth, or §4.4 changes before anything else is built |
| W1 | Registration, theme, nav with clock and Leaf ring, empty pages | It's in the picker, survives a restart, and ◀ ▶ reach every section |
| W2 | Settings in its frame | All eight buttons open, nothing is cut off |
| W3 | Home and Apps | |
| W4 | Library and Browse all | |
| W5 | Movie and Show | Grimm and a 20-season show work |
| W6 | Collections and one collection | A 25-movie and a 100-movie collection work |
| W7 | Sports, colors from logos | 0, 1, 3 and 6 live games look right |
| W8 | Information | |
| W9 | Zoomed-out screen, saved pictures, nav previews | |
| W10 | Startup and the picker's preview | |

**W0 is done** (`tools/zoom-test`, 2026-12-26, full screen at 2560 × 1440 on the development computer, Intel UHD 630). The zoom looked smooth, so it gets built. Not tried at 4K or on the TV computer.

| Measured | Result |
|---|---|
| Picture | 22 to 40 ms, the first one 64 ms |
| Cropping | 7 to 25 ms more |
| Resizing, JPEG | 42 to 63 ms, 19 to 63 ms |
| Late frames, pictures at 1680 × 900 | About 10 %. Without any pictures it was 17 %, so they aren't the cause |
| First frame of the first zoom-out | 14 to 36 ms, because it uploads all seven |

W2 to W8 only fade between sections. The zoom comes in W9, so a slow zoom never holds up the pages.

**Renamed:** what Float and Windows share in `bridge/` was called `float_*.rs`. It's `collection_pages.rs`, `title_pages.rs` (was `float_detail.rs`), `library_pages.rs` and `sports_pages.rs` now.

---

## 9. Tests

- [ ] `windows::tests::by_remote`: every page by remote, every button pressed
- [ ] `walk.rs`: its buttons and a test. Focus is never lost
- [ ] `windows_snapshots` (ignored by default): every page as a picture
- [ ] `intro_frame`: the ring ends exactly on the clock, every window ends in its place, nothing moves while waiting except the ring
- [ ] Zoomed-out places for 6 and 7 sections
- [ ] Which movies the fan shows: 2, 7, 8 and 25 movies, with none, some and all watched
- [ ] Which games are large: 0, 1, 3 and 6 live
- [ ] The full suite with all six, and a check with only `ui-windows` on

## 10. Done when

- [ ] Windows is in the picker in every dashboard, with its preview, and survives a restart
- [ ] Every page matches its board at 1080p and works at 4K
- [ ] Exactly one thing is highlighted on every screen, by remote and by mouse
- [ ] Back follows §4.6 everywhere
- [ ] Red is only used for live games
- [ ] **Check Leaf now** asks My-Dashboard at once. tvdash itself never contacts the car
- [ ] The zoom and the startup are smooth on the TV computer
- [ ] The other five dashboards look and work the same as before

---

## 11. Still to decide

| # | Question | Suggestion |
|---|---|---|
| Q1 | Is the picker name `Windows` fine, next to the operating system? | Yes, it's only for your own TV. Goes ahead unless Jason says otherwise |

## Change log

| Date | Change |
|---|---|
| 2026-12-26 | Written after the last screen was picked |
| 2026-12-26 | Jason's answers: OK on a cast member does what Float does, blue only, no ★. Step W11 is gone. No Theme row either, because there is only one look |
| 2026-12-26 | W0 passed: the zoom gets built, with pictures of 1680 × 900. W1 and W2 are built in one go, because without Settings there is no way back to another dashboard. **All sections** comes with W9: until then Back on a section goes Home |
| 2026-12-26 | W1 and W2 done. W3 as built: **From start** only shows for something already started. ▲ from the top row of apps goes to **+ Add site**, then to the nav, or the button couldn't be reached. App tiles show the logo, and the name without one. While an app is open on the TV, Home is about that app |
| 2026-12-26 | W4 as built: a letter has a **‹ Browse all** button, and shows its titles in rows of 8 with `1 of 11` on the right, like the shelves. The wheel turns the rows too. A letter opens once the counts have loaded, All opens at once. Movies and TV Series switch on OK. Leaving the section closes Browse all |
| 2026-12-26 | W5 as built: a movie's cast and extras come a row at a time, like the Library's shelves. On a show, cast and extras are lists. The collection's tab is one card with its first posters, `Movie 3 of 5` and what's next. OK on `Season 4 ›` opens that season, with focus on its name |
| 2026-12-26 | W6 as built: one collection has no **Trailer** button, because a movie's trailers are only known once its own page has loaded. ◀ ▶ on a decade go to its first movie. Fewer than 7 movies in the fan end at the right edge. The buttons of the collections use Plex's count of watched movies until a collection has loaded, and then the count of its movies |
| 2026-12-26 | W7 as built: a visit to Sports starts on Competitions, with all leagues. The Scoreboard then starts on today, with all leagues too. With more games in the first group than the large windows hold, the panel says `More live · 3`. Leagues that don't fit come a set at a time, with **More ›** at the end. The page of a game has a **‹ Scoreboard** button, and points per period under their labels. Scores load every minute while a game is on, and every 10 minutes on Competitions and the other pages, so the `2 live` in the nav is right |
| 2026-12-27 | Sports shows one day at a time: Competitions only has today's matchups, and Top 25 on the Scoreboard no longer adds the week's. ‹ › still go to other days of scores |
| 2026-12-27 | W8 as built: the hours can have focus, but OK does nothing on them. The page starts on the current hour, so OK right after opening it never contacts the car. No rain: `Dry until 8 AM`. While it charges every hour says how full Leaf will be. **Check the car now** isn't there when Leaf isn't set up, and the time of the last check is above it. Behind it is one of the shared weather pictures, darkened, not the drawn clouds. The chart helpers moved from Float to `bridge/info.rs` |
| 2026-12-27 | Settings checked against §5.11: only Home's picture behind the frame and the frame's edge were missing, and are added |
| 2026-12-27 | Startup built before W9: every window shows its icon and name until W9 has saved pictures. Without pictures Home fades in while its window still grows. The dark layer and the name only start to fade when Home is ready. The picker's preview was there already |
| 2026-12-27 | W9 as built. Nav: ◀ ▶ only move the focus and OK opens, where they used to open each section on the way. Back with a preview open closes it and leaves focus in the nav. Zoom: all windows move as one picture, like in the startup, so the others leave the screen instead of fading. Under it `tv_nav` is on Home, so its picture is behind the windows. Zooming in, the page and its backdrop are built once the window is there, and fade in under it |
| 2026-12-27 | Saved pictures: not taken with a preview, a dialog, a video or the bar of what's playing over the page. When only the data changed, at most every 10 s. They include the focus ring. They're in `~/.cache/tvdash/windows-dashboard`. At rest each one is drawn as one pixel under the nav, so it's loaded before the zoom. The startup uses the same ones |
| 2026-12-27 | A section opened through its window or the nav starts at its beginning, not on what last had focus. The line under Library counts titles added in the last 7 days |
| 2026-12-27 | Zooming in and out: what's behind a page fades in from Home's picture, not from dark. Zooming out it fades the other way, from the section's to Home's. The saved picture goes once the page had its first frame, 120 ms into that fade; on Home and Settings nothing fades behind it, so right away. Names and ring move with their windows. OK does nothing until the page is there |
| 2026-12-27 | **Check the car now** is **Check Leaf now**. It only reloaded the movie rows and scores, in Metro and Float too. Now it asks My-Dashboard at once (`Command::CheckLeaf`). Cinematic's Retry without weather did the same, and fetches the weather now (`Command::CheckWeather`) |
