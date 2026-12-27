# tvdash v2 for Android: build spec

Written 2026-12-24, TV part changed 2026-12-27, for a coding agent. Branch `development_android`, folder `android/`.

**What it is:** one Android app for one phone (Pixel 11, Android 17). Plugged into the TV, the TV shows a dashboard called **Windows** and the phone sits under it as a display. Unplugged, the phone is a full touch app in a **Metro** style.

> **Changed 2026-12-27: the TV uses Windows, not Beam.** It's v1's Windows dashboard with changes for Android. Beam and its lens are gone from this spec. Anything you find elsewhere about rays, a lamp or a lens is out of date.

**What is ready to build**

| Part | State |
|---|---|
| Test app (0.2), phone app, widget, playback, rules for texts, calls and the Leaf alarm | Ready |
| TV: everything, with the player, the Leaf alarm and the opening | Ready |
| Phone under the TV (7) | Ready |

**Files that go with this spec**

| File | What it holds |
|---|---|
| [`screens/`](screens/) | 61 pictures. TV: 1920 × 1080. Phone: drawn at 390 × 844 dp, or 844 × 390 under the TV, saved at 2× |
| [`plugging-in.html`](plugging-in.html) | The TV's opening, moving |
| [`screensavers.html`](screensavers.html) | Both screensavers, moving |
| [`measurements.csv`](measurements.csv) | Position, size, font, color and corner radius of everything on the **phone** screens, in the units above. **Use it for exact numbers there.** For the TV, the numbers are in sections 4 and 5 |
| `docs/windows/windows-build-spec.md`, on `feature/windows-ui` | v1's Windows dashboard, with its code in `crates/app/src/windows/`. Good for checking how something behaves. For Android, this spec wins |
| [`../android-test-app-spec.md`](../android-test-app-spec.md) | The test app that comes first |
| [`../android-progress.md`](../android-progress.md) | Tools, versions and phone pairing |

This spec replaces `docs/android-plan.md` wherever they differ. The biggest changes: the phone is **not** a remote while connected, a Bluetooth keyboard and mouse control the TV, and there is no companion mode.

Where a picture and the text disagree, **the text wins**. Section 13 lists the known differences. Movie art and scores in the pictures are placeholders.

---

## 0. Before you start

### 0.1 Phase 0 — Environment setup and validation

Before starting the external-display test app, follow the [Phase 0 checklist](../android-progress.md).
Repeat it on a new machine or after changing toolchains. A previous machine's build does not validate this one.

1. Review available disk space, RAM and swap. Verify JDK, Gradle, SDK, build tools, NDK, ADB and ARM64 Rust with `./scripts/check-android-environment.sh`.
2. Run `./scripts/smoke-android.sh` to compile Compose and Rust together and verify the signed debug APK contains the ARM64 library.
3. Pair the phone and run `./scripts/check-android-environment.sh --device`. Record the results in the progress document.

### 0.2 External-display test app

Don't start this spec until `docs/android-test-results.md` exists. It decides how the TV screen opens (`TvActivity` or `Presentation`), whether it can fill the TV without a title bar, and where the keyboard goes. The screens here don't depend on the answer. Section 2 does.

### 0.3 Rules

- Follow `GEMINI.md`. **Don't run Cargo.** Give Jason the commands, one crate at a time.
- You can't see the phone or the TV. Never report something as working on them; ask Jason to check.
- Don't change `crates/app` or `crates/player`. They are the desktop app.
- Changes to shared crates (`core`, `media`, `widgets`, `events`) must keep the desktop build working.
- No other dashboards, no tablets, no Play Store, no Jellyfin, no Brave, **no search**. Browse all and its letters are how you find a title.
- Commit one milestone (section 12) at a time, and stop for Jason to test.

---

## 1. Project

| Setting | Value |
|---|---|
| Application ID | `io.github.wolvie1975.tvdash` |
| App name | `tvdash` |
| `compileSdk`, `minSdk`, `targetSdk` | 37 |
| ABI | `arm64-v8a` only |
| Tools | As in `docs/android-progress.md`. Set `ndkVersion` |
| Libraries | Compose (BOM), `activity-compose`, `lifecycle-runtime-compose`, `core-splashscreen`, Media3 `exoplayer`, `session`, `ui-compose`, `glance-appwidget` and `work-runtime-ktx` (widget only). Ask before adding others |
| Fonts | **Inter** (TV, and the phone under it) and **Open Sans** (phone app), bundled in `res/font`. Both use the SIL Open Font License; include the license files |

### 1.1 Layout

```text
android/app/src/main/kotlin/io/github/wolvie1975/tvdash/
  playback/   PlaybackService, stream choice, progress reports
  display/    DisplayWatcher, TvState
  data/       repositories over the Rust bridge, settings
  tv/         TvActivity, windows/ (shared drawing), one file per screen
  under/      the phone while it is under the TV
  phone/      PhoneActivity, metro/ (shared tiles), one file per screen
  widget/     the Home Screen widget
crates/mobile/  Rust library for Android, exposed through UniFFI
```

Set `default-members` in the root `Cargo.toml` to the desktop crates, so `crates/mobile` doesn't join desktop builds.

### 1.2 Rust bridge (`crates/mobile`)

Keep it thin: small plain types, no UI text. Kotlin formats what people read.

| Need | Existing code |
|---|---|
| Sign in, find the server | `plex.rs`: `create_pin`, `check_pin`, `discover` |
| Continue watching, just added | `continue_watching`, `recently_added` |
| New releases | `recently_released` |
| Browse all | `random_movies`, `unstarted_random_shows` (the 10 picks); `section_letter_counts`, `section_letter` (letters) |
| Movie, extras, cast | `movie_detail`, `extras` |
| Show, seasons, episodes, next episode | `show_seasons`, `season_episodes`, `show_on_deck`, `adjacent_episode` |
| Collections | `collections`, `collection_entries` |
| Skip intro and credits | `markers` |
| Images | `poster`, `backdrop` |
| Resume points | `report_progress`, `scrobble` |
| Weather and advisories | `widgets`: `weather::fetch`, `nws::fetch` |
| Leaf | `widgets`: `my_dashboard::fetch_charge` |
| Scores | `events`: `fetch_scoreboard` |

Missing, to be added in `crates/media`: a stream call that takes the formats the phone can play and a maximum bitrate, and returns either the original file or a converted stream. See section 3.

Pass the app's private folder in for files. Keep tokens and the database password in storage backed by the Android Keystore. Never write them to the log.

### 1.3 Permissions and setup

- `ACCESS_LOCAL_NETWORK`: ask on first run, before the first server call. If refused, say what won't work and offer to open Android's settings.
- `<queries>` lines for every streaming app, or Android hides them.
- **Notification access** for texts and calls (9.4): optional, and off until Jason turns it on. Android only lets the app open the right settings page. If the switch there is greyed out, he first allows restricted settings on tvdash's App info page.
- **Leaf alarm** (9.6): `USE_EXACT_ALARM`, notifications, and full-screen alerts (`USE_FULL_SCREEN_INTENT`). Ask the first time the bell is turned on, not before.
- `rustls-platform-verifier` needs its small Kotlin part set up before the first HTTPS request.

---

## 2. Two screens

### 2.1 Parts

| Part | Job |
|---|---|
| `PlaybackService` | A Media3 `MediaSessionService`. **Owns the only ExoPlayer.** No screen creates or releases a player |
| `DisplayWatcher` | Watches for the TV and holds one shared `StateFlow<TvState>` |
| `TvActivity` | The Windows dashboard and player on the TV |
| `PhoneActivity` | Always on the phone. Shows the **under-the-TV screen** (7) when the TV is connected, else the **Metro** app |

Switch on the **TV connection only**, never on whether a keyboard is paired.

### 2.2 What happens when

| When | TV | Phone |
|---|---|---|
| Plugged in, nothing playing | Opening (6.1), then Home | Under-the-TV screen, idle |
| Plugged in while a video plays on the phone | The same video carries on, without a restart or an opening | Under-the-TV screen, playing |
| Unplugged during a video | – | Video pauses, place saved. Start screen with the paused video as the big tile ([picture](screens/phone-18-start-unplugged.png)) |
| Unplugged, nothing playing | – | Start screen |
| **TV turned off**, phone still in the adapter | – | Video pauses, place saved. 30 seconds later **tvdash quits** (2.4) |
| Plugged back in after that | Home, with that video selected. It doesn't start by itself | Under-the-TV screen, idle |

Android **moves** an activity to the phone when its display goes away. `TvActivity` must close itself when `TvState` is `None` or when it finds itself on the default display. Handle both orders.

The "unplugged · paused" label goes away once the video is resumed, or after 12 hours. The tile itself stays, as normal Continue watching.

### 2.3 Keyboard and mouse (TV)

Everything works with either one alone.

- **Hover is focus.** Moving the mouse over something selects it. Clicking is the same as Enter.
- Hide the mouse pointer after 3 seconds without movement.
- Only one thing has focus. It always shows the focus ring (4.4).

| Key | Does |
|---|---|
| Arrows | Move. Each screen in section 5 says how |
| Enter | Open, play or change |
| Esc or Back | See 4.6 |
| Home | Home |
| Space, media play/pause | Play or pause, when a video is loaded |
| 1 to 7 | The seven sections, in nav order |

### 2.4 The TV is turned off

Jason's TV drops the connection when it's turned off (checked 2026-12-27), so to Android it looks like unplugging. **The charger tells them apart:**

| Display gone, and | It means | Do |
|---|---|---|
| The phone still has power from the adapter | The TV was turned off, or changed input | Wait 30 seconds, then quit as in 9.5 |
| No power | The phone was unplugged | Start screen, as in 2.2. Don't quit |

1. Display gone: **pause and save at once**, whatever the reason. The phone shows the Start screen.
2. Wait 2 seconds for the power to settle, then read it (`BatteryManager.EXTRA_PLUGGED`, not whether the battery is charging, because it may be full).
3. Still powered: count 30 seconds, with "TV is off · closing" under the clock.
4. **Stop counting** when the TV comes back, the power goes, the screen is touched, or a video is resumed. If the TV comes back within the 30 seconds, go on where it was: same page, or the same video, paused.
5. Otherwise quit.

- **Plugged in without a charger on the adapter:** both cases have no power, so tvdash shows the Start screen and doesn't quit.
- **A streaming app was on the TV:** Android moves it to the phone, where it might keep playing. With notification access, pause it with `MediaSessionManager.getActiveSessions` before quitting. Try this in the test app.
- After quitting, a set Leaf alarm still rings, and Android's screen saver (8.10) can start, since the phone is charging.
- **Turning the TV back on doesn't open tvdash by itself**, as after any exit. Android doesn't let a closed app open its own screen.

---

## 3. Playback

1. Ask Plex for the file's formats. If the phone can decode the picture, sound and chosen subtitles, play the original.
2. If not, ask Plex to convert only what's needed. DTS and TrueHD sound and picture-based subtitles are the likely cases.
3. Away from home, use the "Quality away from home" limit.

- Report progress every 10 seconds, and on pause, seek, stop and unplug.
- Mark watched at 90%, or when the credits marker starts.
- Remember subtitle and audio choices per show.
- **Up next:** at the credits, offer the next episode. Play it after 10 seconds if "Play the next episode by itself" is on.
- **Skip intro:** a button during the intro marker. If "Skip intros by itself" is on, skip and show "Intro skipped" for 3 seconds.
- **Sleep:** 15, 30, 45, 60 minutes, end of episode. Pauses, saves the place, and fades the sound over 5 seconds.

Streaming apps use their own players. tvdash only opens them.

---

## 4. Windows: shared drawing for the TV

Every section is a window. Zoom out to see all seven, pick one and it grows. It's v1's Windows dashboard, drawn in Compose, for a keyboard and mouse.

Draw in a 1920 × 1080 space and scale to the TV. Test at 1080p first, then 4K.

### 4.1 Colors, type and shape

| Token | Value | Use |
|---|---|---|
| `bg` | `#0B1020` | Behind everything |
| `nav` | `#0F1420` at 94% | Top bar, with a 1 px line under it, white at 12% |
| `glass` | `#0F1420` at 88% | Panels, 1 px edge, white at 14% |
| `window` | `#222735` | Settings frame, empty windows |
| `item` | White at 9% | Cards and rows on glass |
| `button` | White at 18% | Second buttons |
| `button-main` | `#F1F3F7`, text `#11151F` | Resume, Play |
| `text` / `sub` / `muted` | `#F1F3F7` / `#D3D9E4` / `#A0A6B5` | |
| `focus` | `#5B9DFF` | Focus ring |
| `good` | `#7EE0B0` | Leaf, ✓ |
| `next` | `#FBBF24`, text `#1C1505` | "Next" and "Up next" tags, Library tabs |
| `live` | `#FF5A5F`, text `#FF9A9D` | Live games only |

**Sections**, in nav order: Home `#5B9DFF`, Apps `#A78BFA`, Information `#2DD4BF`, Library `#FBBF24`, Collections `#F472B6`, Sports `#FB7185`, Settings `#A9B6C9`. Used for the nav icon, the line under the open section, and the selected tab on that page.

- **Inter.** Titles 700 with −2.5 px tracking, everything else 400, 500 or 600. Nothing under 18.
- Panels have radius 18, windows 16, cards and buttons 12.
- "Glass" is a flat see-through color. **No blur.**
- A title that doesn't fit gets smaller first, then ends in "…".
- Compose writes alpha first: 88% of `#0F1420` is `0xE00F1420`.

### 4.2 Frame of every page

| Part | Place |
|---|---|
| Nav | 0, 0, 1920 × 104 |
| Page area | 120, 142, 1680 × 900. Side margins inside it 24 |
| Backdrop | Full screen, with a dark layer from the left: 85% at the edge, 55% at 42% of the width, 15% at 78% |

Places in section 5 are inside the page area: 0, 0 is its top left corner.

### 4.3 Nav and previews

<img src="screens/tv-17-nav-preview.png" width="720">

- **Left:** All sections, which zooms out.
- **Middle:** the seven sections, 64 high, icon 24, name 21. The open one is 600 with a 4 px line in its color. Sports has a red `2 live` pill while games are live.
- **Right:** `41° cloudy` over `Leaf 82%`, then the clock, 88 px, with a 7 px ring around it. Track `#3B4557`, the Leaf's charge in `good`.
- **Leaf not charging:** no Leaf line, and the ring is only the track. The charge is known only while it charges (9.1).
- **The ring is also where news shows up:** blue for texts and calls (9.4), green for the Leaf's alarm (9.6).
- Sports switched off in Settings: it's gone from the nav and from All sections.

**Previews:** when a nav item has focus, its preview drops down under it after 150 ms (180 ms, fade and 14 px down). They can't take focus. Enter opens the section.

| Section | Shows |
|---|---|
| Home | Continue watching, 5 |
| Apps | Last used, 5 |
| Information | Tonight: 9 PM, 11 PM, 1 AM, tomorrow, Leaf |
| Library | Recently added, 5 |
| Collections | Started, not finished, 5 |
| Sports | Live, then next, 4 |
| Settings | Screensaver, Time format, Quality at home, Texts and calls on the TV |

### 4.4 Focus

- A 4 px ring in `focus`, 3 px away from the item. On All sections: 5 px, white.
- Give every item a name (`game:<id>`, `ep:<key>`), never a number, so a refresh keeps focus on the same thing.

| Going into | Lands on |
|---|---|
| A row of tabs, seasons or decades | The selected one, not the nearest |
| The episodes | The one last focused, else the next one |
| The movies of a collection | The one last focused, else the next one |
| All sections | The window you came from |

### 4.5 All sections, and the zoom

<img src="screens/tv-16-all-sections.png" width="720">

- Windows of 420 × 225. First row four, x `60 + 460 × i`, y 290. Second row the rest, centered, y 615. Name 26 / 600 and one line of 21 under each.
- **The zoom:** 600 ms, `cubic-bezier(0.3, 0.7, 0.2, 1)`. Out: the page shrinks to its place while the others appear. In: the window grows to the page area, then the live page takes over in 150 ms.
- From section to section in the nav: a 200 ms fade. Only All sections zooms.
- **The other windows are saved pictures**, one per section, 1680 × 900. Take one with a Compose `GraphicsLayer` 500 ms after the page stopped changing, never on the key press itself. Shrink and save it on another thread, in the cache folder. No picture yet: `window` with the section's icon and name.
- Keep them only in the cache folder. They cover the page area, not the nav, so no name from 9.4 ends up in one.

> **Try the zoom first.** Two pages, one saved picture, on the TV at 1080p and 4K. If it isn't smooth, stop and tell Jason before building the pages.

### 4.6 Back and arrows

| On | Esc or Back |
|---|---|
| Open preview | Closes it |
| Movie, Show, one collection, letter, game | Goes to where you came from |
| A section | Zooms out |
| All sections | Opens Home |

- ↑ from the top row goes to the nav. ↓ goes back to the item you left.
- The Home key opens Home from anywhere.
- Lists only scroll up and down. The mouse wheel turns shelves and rows too.
- Every movie shows its year. Time is the time **left**.

---

## 5. Windows: the screens

The pictures are v1's. **"For Android"** says what changes.

### 5.1 Home

<img src="screens/tv-02-home.png" width="720">

| Part | Spec |
|---|---|
| Text | x 24, bottom 306: `Up next · Season 2, Episode 5` 24 / 600, title 128, episode and time left 26, bar 560 × 5 |
| Buttons | **Resume** · Episodes (Movie page for a movie) · From start. 68 high. From start only for something already started |
| Right | `Drizzle after 11 PM • Leaf full by 6:10 AM`, 22 |
| Panel | 262 high: Continue watching 5 · Just added 2 · Last used 4 apps, 2 × 2 |

- Starts on Resume. Nothing to continue: the newest title with **Play**. Empty library: a button to the Library. No sports on this page.
- **For Android:** two buttons in the nav, left of the weather, for **unread texts and missed calls** (9.4). Each only when there are some, on every page. ←→ in the nav reaches them. No room: they take the place of the weather text.

### 5.2 Apps

| App with games | App without games |
|---|---|
| <img src="screens/tv-03-apps.png" width="400"> | <img src="screens/tv-28-apps-no-games.png" width="400"> |

- **Shelf:** panel at the bottom, 344 high, 6 × 2, last used first. Tiles 260 × 117. More than 12: it scrolls. **Real logos, no names**; give each tile an accessible name. The names in the pictures are stand-ins.
- **Above it, the highlighted app:** `Last opened 20 min ago` and its name. Behind it a glow in the app's color. It changes 250 ms after focus rests on a tile.
- **On now:** up to 3 of today's games that this app carries, live ones first, then the next. Which app carries a game comes from the table in 9.3. Title bar with the clock or start time and the channel, teams 30, score. 218 high, `glass`, radius 16.
  - Enter on a live game opens it the way a Watch button does: the game, else the channel, else the app.
  - Enter on a later game opens its page in Sports.
- **No games:** leave the row out, the name moves down to the shelf and grows to 128, and the app's logo shows large behind it, as in the second picture.
- ↑ from the shelf goes to the games, then to the nav. **The page opens on the last used app's tile**, so Enter still just opens the app.
- **Opening an app** starts the real Android app on the TV. If it can't open there, stay on the page and say so.
- **Not installed:** a grey tile that says **Install** and opens its store page.
- **Choose apps**, the last tile, opens Settings › Apps.
- The second picture is v1's, so it shows `+ Add site` and two apps Android doesn't have.

### 5.3 Information

| Leaf charging | Not charging |
|---|---|
| <img src="screens/tv-04-information.png" width="400"> | <img src="screens/tv-21-information-not-charging.png" width="400"> |

- **Headline** of two lines: what the weather does tonight, then the Leaf. Not charging: tonight's low.
- **Chart** 420 high, y 174 to 594 in the page area: temperature line `#FFD27A`, rain bars `#5B9DFF`, Leaf line `good`, both lines 7 px, a dotted line for now. Under it one box per hour: time, temperature, rain, Leaf.
- **The Leaf line** rises to the target and then stays flat, with a dot where it gets there. Its height is stretched so a few percent still show.
- **Strip** along the bottom, 134 high: the next five days.
- Weather advisory: a line above the headline. Enter opens its full text. No weather: "Weather unavailable".

| | Charging | Not charging |
|---|---|---|
| Headline | 54 / 600 | 62 / 600 |
| Chart | 9 hours, 137 px each | 12 hours, 140 px each |
| Leaf window | Yes | Gone, and no Leaf line or numbers |

**Leaf window**, x 1264, y 0, 416 × 742, `window`, radius 16. Title bar 52 high in `good` at 20%: "Leaf · charging". Then a 230 px ring with the charge at 66 / 700, `85% by 12:10 AM` at 32 / 700, the time to go, and two buttons, 72 high:

- **Alarm on / Alarm off** (9.6). On: `good` with a filled bell. Off: `button` with an outline. Enter switches it.
- **Open Autel** opens the Autel Charge app on the TV. Not installed: leave it out.

Target reached, still plugged in: full ring, "85% · done", and no alarm button. **No miles.** There is no "Check the car now", because this app only reads a charge that is running (9.1).

The page starts on the alarm button, or on the current hour when there's no Leaf window. The hours can have focus, but Enter does nothing on them.

### 5.4 Library and Browse all

<img src="screens/tv-05-library.png" width="480"> <img src="screens/tv-06-browse-all.png" width="480">

**Library**

- Text: shelf name, title 108, year, length and time left, bar.
- Panel 438 high: tabs **Movies** · TV Series, **Browse all** on the right, one shelf of 8 posters, 272 high. ↓ brings the next shelf, with `1 of 3` on the right.
- Movies: Continue watching, Recently added, Recently released. TV Series: Continue watching, Start watching (6, numbered), Recently released.
- Behind it the art of the highlighted title, 250 ms after focus rests on it. Enter opens its page.

**Browse all**

- Panel 900 high: `‹ Library`, Movies, TV Series, then 7 × 4 tiles: All, #, A to Z, each with its number of titles. A letter without titles is dim and is skipped.
- Enter zooms in (scale 0.6 to 1, 300 ms) to the Library's layout, with rows of 8, `1 of 11` on the right and **‹ Browse all**.
- **All** is 10 random titles in A to Z order, new on every visit.
- **For Android:** typing a letter jumps to it. Ignore "The", "A" and "An" when sorting, as Plex does (`titleSort`).

### 5.5 Movie

<img src="screens/tv-07-movie.png" width="720">

- `‹ Back`. Text at bottom 352: title 104, facts, two lines of summary, bar, **Resume** · From start · Trailer · Mark watched.
- Panel 328 high with tabs: Cast & crew (8 per row) · Trailers & extras (5) · the collection's name. A tab with nothing in it isn't there. Tabs switch as focus moves along them.
- The collection's tab is one card: its first posters, `Movie 3 of 5` and what's next. Enter opens the collection on this movie.
- People can be highlighted, but Enter does nothing on them, here and on the Show page.

### 5.6 Show

<img src="screens/tv-08-show.png" width="480"> <img src="screens/tv-19-show-long.png" width="480">

- Left, 680 wide, bottom 24: title 104, facts, summary, `S2 E5 · Trojan's Horse`, bar, **Resume S2 E5** · From start · Trailer.
- Right, 930 × 900: tabs Episodes · Cast & crew · Trailers & extras.
- Seasons 206 wide, 84 high, with `Watched` or `4 of 10 watched`. Episodes 100 high every 112, seven in view: picture 150 × 84, `5 · Trojan's Horse`, time, ✓.
- Opens with the previous episode on top of the list. A season loads 250 ms after focus lands on it.
- → from the buttons goes to the next episode, ← from there to its season. After the last episode: `Season 4 ›`.
- Specials last. It must work for a show with 20 seasons: the season list scrolls.

### 5.7 Collections

<img src="screens/tv-09-collections.png" width="480"> <img src="screens/tv-10-collection.png" width="480">

**All**

- Panel 412 high: 6 × 4 buttons, 262 × 72, A to Z. Each has its Plex collection poster, 48 × 72, the name, then `4 of 7`, the number of movies, or ✓. Started ones have a bar along the bottom. More than 24: it scrolls. Typing a letter jumps to it.
- Above it on the left: name 76, facts, `Next: Prometheus (2012)`.
- On the right the fan: posters 214 × 321, one every 146 px, each over the one before. ✓ on watched ones, **Next** on the next.
- More than 7 movies: 6, starting one before the next to watch, then `+19 more`. Movies load 250 ms after focus rests. Until then, show empty cards, not the last collection's.

**One**

- Top left: `‹ Collections`, **Order** (collection, release date, A to Z), **Hide watched**. Both are remembered per collection.
- Left: the collection and progress, the highlighted movie's title 84, year and state, **Play** (Resume if started) · Movie page.
- Right, 930 × 900: 5 × 3 posters, 253 high. Opens on the next movie to watch, or on the movie you came from.
- Decade buttons over them only with release order, more than 8 movies and 2 or more decades.
- The next movie is the one in progress, else the first unwatched, else the first.

### 5.8 Sports

<img src="screens/tv-11-sports.png" width="720">

- Top line: Scoreboard · Competitions, the date with ‹ ›. League buttons on the right, A to Z after All.
- **Large windows**, 300 high: live games, up to 3. No live game: the next 3. Title bar with `● Q3 8:12` and the league, teams with 54 px logos, points per period (only with 1 or 2 large windows), score 46. Along the bottom: place and channel, **Details**, and the **Watch button**.
- **Watch button** (9.3): `Watch on YouTube TV`, 56 high, `button-main`. It opens the service on the TV. The page opens with the first one focused. With 3 large windows there's no room for the place, so show only the channel.
- **A service Jason doesn't have:** no Watch button, only the channel and Details.
- **Panel** below: the rest in groups, 7 across. It scrolls. Upcoming games are 158 high with a **tag for the service** in its color, grey when Jason doesn't have it. Finished games are 118 high, without a tag.
- Enter on a card in the panel opens the game's page, which has the same Watch button.
- ←→ goes through Details and Watch of one window, then on to the next window. ↓ goes to the panel.
- The leading score is 700, the other 400. Tied or not started: both 600.
- Team colors come from the team's logo. No logo: `#22304A`.
- One day at a time. Refresh every 60 seconds while a game is live, else every 10 minutes. Focus stays on the same game.
- Competitions looks the same, with today's games that haven't been played yet ([v1's picture](screens/tv-18-competitions.png), without the watch buttons).

### 5.9 Player

<img src="screens/tv-12-player.png" width="480"> <img src="screens/tv-13-player-subtitles.png" width="480">

- Title top left at 80, 40, 52 / 700. Top right the weather, the Leaf and the clock ring, 92 px, 44 from the right and 36 from the top. That's exactly where the ring of 9.4 sits, so a text opens from it. In the middle at the bottom a dock: timeline, then **Back 10, Pause, Forward 30, Subtitles, Audio, Sleep, Episodes, Next**. Movies have no Episodes or Next.
- Subtitles, Audio, Sleep and Episodes open a shelf above the buttons, in the same dock.
- Any key or mouse movement shows the dock. It hides after 4 seconds while playing, and stays while paused.
- Dock hidden: ←→ seek −10 and +30 seconds, Enter or Space pauses. Dock showing: ←→ moves between buttons, ↑ goes to the timeline.
- Esc: closes the shelf, then the dock, then goes back to the page it started from, saving the place.
- **Dock:** 1240 wide, 40 from the bottom, padding 26 and 40, `nav`, radius 18. Buttons 70 × 70 in `button`, radius 12, with their name under them, 18. Pause, and the button with focus, are 88 × 88. Pause is `button-main`. Choices in the shelf are 58 high, the chosen one in `button-main`. Timeline 10 high in `#5B9DFF`.

### 5.10 Settings

<img src="screens/tv-14-settings.png" width="720">

The same pages as v1's Settings in the Windows look, with Android's own settings. Eight buttons, each opening a page of rows.

| Page | Rows (default) | Picture |
|---|---|---|
| Display | Picture size (Fit to TV) · Resolution, opens Android's display settings · Screensaver (after 10 min) · Preview screensaver · Startup animation (on) · Preview startup animation · Time format (12-hour) · Text size (Normal) | [15](screens/tv-15-settings-display.png) |
| Accounts | Plex · Nissan Leaf · Leaf alarm rings early (Off, 5, 10, 15 min; Off) · MyNewsFeed scores · Texts and calls, the notification access · Weather: Units (°F), Location. Enter on an account: details, sign in or out | [22](screens/tv-22-settings-accounts.png) |
| Apps | A switch per app (on), last used first. Not installed: Install | [23](screens/tv-23-settings-apps.png) |
| Sports | Show Sports (on) · a switch per service: YouTube TV, ESPN, Prime Video, Netflix, Apple TV (on), Peacock, Paramount+ (off) | [24](screens/tv-24-settings-sports.png) |
| Playback | Quality at home (Original) · Quality away from home (1080p) · Skip intros by itself (off) · Play the next episode by itself (on) | [25](screens/tv-25-settings-playback.png) |
| Phone under the TV | Dim at night, 10 PM to 6 AM (on) · Dim while playing (on) · Show the Leaf while charging (on) · Texts and calls on the TV (Name, Count only, Off; Name) | [26](screens/tv-26-settings-under-the-tv.png) |
| About | Status of each account · Version · What's new · Save a log | [27](screens/tv-27-settings-about.png) |
| Quit tvdash | Quits straight away and saves the place (9.5) | |

- **Frame:** 120, 142, 1680 × 900, `window`, radius 16. Title bar 52 high, `#A9B6C9` at 20%: a 14 px square, `Settings`, then `· Playback` for the open one. Behind it Home's picture.
- **Buttons:** 373 × 300, 36 apart, card `#2D3343`, radius 16. Icon 116 × 116, radius 28. Colors in order: `#3568D4` `#27804F` `#B3601C` `#B13A30` `#6748C4` `#1D7577` `#5B6473`, Quit in red `#FF8A95`. The line under each name shows its current state.
- **Rows:** 88 high, 12 apart, `#2D3343`, radius 12, focused `#3A4257` with the focus ring. Name 23 / 600, help 18, value 21 in `#8FBCFF`. Switches 72 × 42.
- Enter opens, flips a switch, or goes to the next choice. ←→ also changes a choice. Changes apply and save straight away.
- **‹ Settings** and Esc go back to the button you came from. Longer pages scroll.
- **The phone (8.8) keeps its own eight pages.** It has the same settings and stored values, but there Display is split into TV screen and Look.

### 5.11 Screensaver: windows trade places

<img src="screens/tv-30-screensaver.png" width="720">

The same windows as the phone under the TV (7), on `#070B16`. **Moving version, sped up:** [`screensavers.html`](screensavers.html).

| Window | Size | Side A | Side B | Shows |
|---|---|---|---|---|
| Large | 860 × 650 | 90, 200 | 970, 240 | Date in the title bar, clock 330, one line of weather |
| Small 1 | 400 × 320 | 1010, 190 | 90, 190 | Leaf: charge 110, target time, bar. Not charging: tonight's low |
| Small 2 | 400 × 320 | 1430, 190 | 510, 190 | Weather: temperature 130, sky |
| Small 3 | 400 × 320 | 1010, 540 | 90, 540 | A live game, changing every 30 seconds with more than one. None: the next game. None today: tomorrow's weather |
| Small 4 | 400 × 320 | 1430, 540 | 510, 540 | Up next: title 48, episode and time left, bar. Nothing: the newest title |

- **Every 5 minutes they swap sides**, in 1.8 seconds, `cubic-bezier(0.6, 0, 0.2, 1)`. The large one goes first and passes in front, the small ones follow 0.3 seconds apart.
- In between, everything drifts by up to 14 px, slowly, to protect the TV. Dim to 60% from 10 PM to 6 AM.
- **Starts** after the time set in Settings › Display (10 min; choices 5, 10, 20, 30, Off) without a key or mouse movement, on any page and in a paused video. Never while a video plays or a streaming app is on the TV.
- **Any key or mouse movement closes it** and does nothing else. You're back where you were. Ignore mouse movement in the first second.
- **Texts, calls and the Leaf alarm** still open their bar at the top right (9.4, 9.6), and M, S and O still work. They don't close it.
- The phone under the TV keeps its windows, dimmed.
- It's a layer inside `TvActivity`, not Android's own screen saver.

---

## 6. Openings

A moving version of the phone's is on Jason's preview page, "tvdash v2 openings". The TV version there is Beam's, so ignore it. Times are in milliseconds.

### 6.1 TV: ring and windows from the phone (3.4 s)

<img src="screens/tv-01-opening.png" width="720">

Plays when the TV is connected with nothing playing. The picture shows it at 0.4, 0.75, 1.1, 1.6, 2.9 and 3.8 seconds, with the TV on top and the phone under it. **Moving version:** open [`plugging-in.html`](plugging-in.html) in a browser. Times are in seconds from the moment both screens are ready. TV places are at 1920 × 1080, phone places at 844 × 390 dp.

**On the phone**

| What | From | To | Change |
|---|---|---|---|
| Seven windows | 0.05 | 0.45 | Small pictures of the sections, 192 × 102, four over three, fade in from 80% size, 0.02 apart |
| Ring | 0 | 0.30 | Clock ring of 244, in front of them in the middle, fades in from 60% size |
| Ring | 0.45 | 0.80 | Flies up off the top edge, speeding up |
| Each window | 0.60 + 0.11 × i | 0.32 later | Flies up off the top edge, in nav order |
| Under-the-TV screen (7) | 1.50 | 1.95 | Fades in from 94% size |

**On the TV**

| What | From | To | Change |
|---|---|---|---|
| Background | 0 | 0.50 | `bg` with a soft glow, fades in |
| Ring | 0.72 | 1.30 | Comes in at the bottom center, 289 px, and stops at y 154, 211 px. Slows down |
| Each window | 0.87 + 0.11 × i | 0.68 later | Comes in at the bottom, above where it left the phone, and flies to its place in 4.5 |
| Ring fills | 1.00 | 2.25 | 0 to the Leaf's charge, at an even speed |
| **Waits here** | | | Until Home is ready, 6 seconds at most |
| Other six windows | 2.50 | 2.85 | Fade out |
| Home's window | 2.50 | 3.30 | Grows to the page area, `cubic-bezier(0.45, 0, 0.15, 1)`. The live page takes over from 3.05 |
| Ring | 2.50 | 3.30 | Flies to the clock at 1844, 52 and becomes it |
| Nav | 2.60 | 3.20 | Comes down |

- Flying in: `cubic-bezier(0.15, 0.7, 0.25, 1)`. Leaving the phone: `cubic-bezier(0.5, 0, 0.9, 0.5)`.
- **Both screens follow one clock**, in `TvState`, or the ring won't look like it goes from one to the other. The gap between the screens is hidden: a thing leaves the phone just as it arrives on the TV.
- **While waiting:** a 60° part of the ring keeps turning, once every 1.2 s.
- **Leaf not charging:** the ring fills completely, then empties to the track as it becomes the clock.
- Windows use the saved pictures from last time (4.5). First start: icon and name.
- Any key, click or tap jumps to the end once Home is ready.
- Only position, size and opacity change. If the phone can't draw both screens smoothly, leave out the phone's part first.

### 6.2 Phone: tiles flip in (0.9 s)

Plays on a **fresh start** only. Coming back from another app goes straight to where you were. Skip it when the app opens under the TV.

Use Android's splash screen with a black background and the app icon, and take over from it without a gap:

| Start | Length | What |
|---|---|---|
| 180 | 170 | Icon shrinks to 60% and fades out |
| 250 | 300 | Clock and date slide in 40 dp from the right |
| 270 + 38 per tile | 290 | Each Start tile turns from −90° to 0° around its vertical center line, in reading order |

Ease-out (cubic) for all. Data still loading: flip the tiles in with their plain color and fill them when it arrives.

### 6.3 Both

- Off when "Opening animation" is off, or when Android's own "Remove animations" is on.
- **App icon:** not decided. The lens went with Beam. Show Jason a proposal.

---

## 7. The phone under the TV: small windows

| Playing | Idle |
|---|---|
| <img src="screens/under-01-playing.png" width="400"> | <img src="screens/under-02-idle.png" width="400"> |

Picked by Jason because it's easy to read. **Keep the numbers this large.** If something doesn't fit, shorten the text, never the numbers.

Sideways, full screen, Inter, on `bg`. Three windows in `window`, radius 16, each with a 38 dp title bar in its color at 22%: a 12 dp square and the name, 18 / 600. Places are drawn at 844 × 390 dp:

| Window | Place | Size |
|---|---|---|
| Large | 14, 14 | 500 × 362 |
| Top right | 528, 14 | 302 × 174 |
| Bottom right | 528, 202 | 302 × 174 |

| State | Large | Top right | Bottom right |
|---|---|---|---|
| Playing | **Now playing** `#FBBF24`: minutes left 150, end time, title 28, next, bar. Under 1 minute: "1" | **Now** `#5B9DFF`: clock 68, weather | **Leaf** `#7EE0B0`: charge 58, target time, bar |
| Paused | The same, dimmed, with "paused" in place of the end time | Same | Same |
| Idle | **The date** `#5B9DFF`: clock 190, one line of weather | **Weather** `#2DD4BF`: temperature 68, sky | Leaf |
| A streaming app is on the TV | As idle, with the app's name in place of the weather line | Weather | Leaf |
| A text or call just came in | **Messages** or **Phone** `#5B9DFF`, for 10 seconds: count, name 104, "sent a text" ([picture](screens/under-04-text.png)). Then back | Same as before | Same as before |
| Leaf alarm ringing | **Leaf** `#7EE0B0`: charge 150, and Stop, Snooze, Open Autel, 72 high ([picture](screens/under-03-leaf-alarm.png), 9.6) | Now | Now playing: minutes left and bar. Idle: weather |

- **Leaf not charging:** the bottom right window shows the weather later on ("Drizzle after 11 PM"), as on the Start screen (9.1).
- **Unread:** a small "3 unread" in the title bar of the window with the clock, while there are any.
- **Nothing reacts to touch**, except the Leaf alarm's buttons (9.6) and: a tap while a video plays shows Play / Pause for 5 seconds, in case the keyboard is asleep.
- Keep the screen on only while connected. Dim at night and while playing, as set.
- Move everything by up to 6 dp every few minutes, to protect the screen.

Jason picked the look from the two pictures. The rows without a picture are suggestions.

---

## 8. Metro: the phone app

### 8.1 Style

| Token | Value |
|---|---|
| Background | `#000000` |
| Accent / accent tile | `#1BA1E2` / `#0E70A0` |
| Tiles | `#222222`, `#262626`, `#333333` |
| Purple / live / advisory | `#6A3FA0` / `#A20025` / `#F09609` |
| Text / soft text | `#FFFFFF` / `#A0A0A0` |
| Font | Open Sans: 300 for titles and big numbers, 400 text, 600 for the "‹ LIBRARY" back line |

- 20 dp side margins, 8 dp between tiles, **square corners**, no shadows. Titles in lower case, except names of movies, shows and apps.
- Tiles fill the width in equal columns, so they stretch to the real screen. The pictures are 390 dp wide.
- Bottom bar: **home · library · apps · info**, 78 dp, `#1A1A1A`, plus the system's own bottom space. The current one is white with an accent line. Not shown on Start or in the player.
- **Exit:** a power icon at the top right of **every page**, 28 dp drawn, 48 dp to tap, in the same place each time: 20 dp from the right, just below Android's status bar. In the upright player it sits on the video's top right corner. Sideways it is right of the clock and hides with the controls. What it does: 9.5.
- Pressing a tile tilts it slightly. Everything tappable is at least 48 dp.
- Tiles with a counter ("1/4") change item every 6 seconds.
- Upright only, except the player.

### 8.2 Start, Apps, Information

| Start | Apps | Information |
|---|---|---|
| <img src="screens/phone-01-start.png" width="240"> | <img src="screens/phone-02-apps.png" width="240"> | <img src="screens/phone-03-information.png" width="240"> |

**Start:** clock, date, weather. Then the Resume tile, continue watching, Leaf (opens Information), library, three last used apps and all apps, games, settings.

- **Games tile:** red with a count while games are live, cycling through them. Grey with "next 6:00" when there are games today but none live. No games: gone, and settings takes the row.

- **Texts and calls:** a row under the big tile, **only while there is something new**. Texts `#00756B`, missed calls `#333333`: the count, the newest name and when. If there is only one of the two, its tile fills the row. Start scrolls when it doesn't fit. [Picture](screens/phone-19-start-texts.png)
- tvdash shows **no pop-up of its own on the phone**; Android already does.

**Apps:** the last used app large on top, the rest three across by last use. Logos only.

**Information:** advisory when there is one, weather now, Leaf with **check now** (loads it again) and a **bell** for the alarm (9.6), tonight, 5 days, next hours.

### 8.3 Library

| Library | Browse all | Letters | A letter |
|---|---|---|---|
| <img src="screens/phone-05-library.png" width="200"> | <img src="screens/phone-06-browse-all.png" width="200"> | <img src="screens/phone-07-letters.png" width="200"> | <img src="screens/phone-08-letter-open.png" width="200"> |

- **movies** and **tv series** open Browse all: 10 random picks, A–Z, new every visit.
- The blue **all** tile opens the letters. Empty letters are grey.

### 8.4 Movie, show and season

| Movie | Show | Season |
|---|---|---|
| <img src="screens/phone-09-movie.png" width="240"> | <img src="screens/phone-10-show.png" width="240"> | <img src="screens/phone-11-season.png" width="240"> |

- **Movie:** poster beside a big Resume tile, then from start, trailer, summary, cast, collection, extras.
- **Show:** the same, with a tile per season showing how much is watched.
- **Season:** the list opens with the next episode highlighted and in view.

### 8.5 Collections

| All | One |
|---|---|
| <img src="screens/phone-12-collections.png" width="240"> | <img src="screens/phone-13-collection.png" width="240"> |

- **All:** the collection in progress on top, then two across, A–Z, with the same letter tile.
- **One:** play next, order, hide watched, then posters three across with the full title and year.

### 8.6 Scoreboard

<img src="screens/phone-04-scoreboard.png" width="240">

- The day in start order, with a line at the current time. Opens with that line in view.
- Red = live, blue = later, grey = final. The tile on the right is the watch button (9.3).

### 8.7 Player

<img src="screens/phone-14-player-upright.png" width="240"> <img src="screens/phone-15-player-sideways.png" width="480">

- Upright: video on top, tiles below, next episodes under them. Sideways: video full screen, tiles along the bottom, hidden after 4 seconds.
- Turning the phone switches between them **without restarting the video**.
- **mini** uses Android's picture-in-picture.

### 8.8 Settings

| Settings | Sports |
|---|---|
| <img src="screens/phone-16-settings.png" width="240"> | <img src="screens/phone-17-settings-sports.png" width="240"> |

Eight settings: Accounts, Playback, Apps, Sports, TV screen, Under the TV, Look, About. Same options and stored values as the TV (5.10). Phone only: **Look** also has the accent color, and **Sports** has "Show games tile". Sub-pages without a picture follow the Sports page: title, one line of help, rows.

### 8.9 Home Screen widget

| Wide | Tall |
|---|---|
| <img src="screens/phone-20-widget-wide.png" width="240"> | <img src="screens/phone-21-widget-tall.png" width="240"> |

**One widget, "tvdash", that changes layout as it's resized.** Build it with Glance and `SizeMode.Responsive`. No single-tile widgets.

| Layout | Size when drawn | Shows |
|---|---|---|
| **Wide** (default when added) | 350 × 190 dp, about 2 rows | Poster, title, time left and play. Under it: Leaf, games, library |
| **Tall** | 350 × 430 dp, about 4 to 5 rows | The big resume tile, Leaf, games, three last used apps, all apps |

Use the largest layout that fits, and stretch the tiles to the space. Full width only. The wallpaper and icons in the pictures are only there for scale.

| Tap | Opens |
|---|---|
| Resume, or anywhere on the poster | The video, playing from the saved place |
| Leaf | Information |
| Games | Scoreboard |
| Library, all apps | That page |
| An app's logo | That app |

- **Looks:** Metro colors. Tiles are square inside, but Android rounds the outside. Text uses Android's own font, since widgets can't load the app's.
- **Refresh:** right away when a video pauses or stops, and when the app loads new data. Otherwise every 30 minutes, or every 15 while a followed or shown game is live. Don't run it when no widget is placed.
- **Games** always say when the score was loaded: "as of 2:58". None live: grey, with the next game. None today: library takes the space.
- **Leaf** follows 9.1. Not charging: the weather is there instead.
- Nothing to continue: the newest just added movie, with play. Signed out: one tile, "Open tvdash to sign in".
- Keep the last good data, so it's never blank after a restart.
- After an exit (9.5) the widget stays and keeps refreshing.

### 8.10 Screen saver: big type

<img src="screens/phone-27-screensaver.png" width="240">

A real Android screen saver (`DreamService`), so the phone can show it while it charges, with tvdash closed. **Moving version, sped up:** [`screensavers.html`](screensavers.html).

- Black, Open Sans 300, three lines much wider than the screen: the **day** in the accent color, 190 dp · the **time** in white, 440 dp · the **weather** in `#6B6B6B`, 130 dp. Tops at 90, 230 and 610 on an 844 dp screen.
- Each line drifts slowly from one end to the other and back, eased at both ends, the middle one against the others. About 60 seconds each way.
- At the bottom one line, 22 dp, that changes every 8 seconds: it slides out to the left over 0.6 seconds and the next comes in from the right. In turn: Leaf, a live or the next game, unread texts, up next. Leave out what there isn't.
- **It can show over the lock screen, so texts are a count only**, "3 unread", never a name. 
- `isInteractive = false`: any touch ends it. `isFullscreen = true`. `isScreenBright = false` from 10 PM to 6 AM.
- Refresh the Leaf every 60 seconds, scores every 60 seconds while a game is live, weather every 30 minutes. No network: the time and day only.
- **Turning it on:** Android's Settings › Display › Screen saver, then tvdash. Add a row in tvdash's Settings › Look, "Screen saver", that opens that page (`Settings.ACTION_DREAM_SETTINGS`).
- It doesn't run while the phone is under the TV, because that screen stays on by itself (7). Check that in milestone 13.

---

## 9. Shared rules

### 9.1 Text

- Time left: `26 min left`, `1 h 12 m left`. End time: `ends 9:08`. The TV and the phone under it use AM and PM only where it could be unclear.
- Leaf: `85% by 12:10 AM`. The target is `target_pct` and the time is the session's `stop_at`; don't fix it at 85.
- **The Leaf's charge is worked out, not read from the car:** start charge + minutes since plugging in ÷ `minutes_per_pct`, up to the target. My-Dashboard only has it while a charging session exists. Copy the rules and states (charging, done, idle, offline) from `crates/app/src/leaf.rs`; best is to move that logic to `core` so both apps share it. Refresh every 60 seconds.
- **Target reached, still plugged in:** `85% · done`, until the session ends.
- **Not charging: the weather takes the Leaf's place** on the phone's Start tile and in the widget, in `#3D5161`. The tile still opens Information. The Leaf comes back by itself when a session starts.

| Where | Shows when not charging | Picture |
|---|---|---|
| Start tile | What's coming, not the temperature, which is already under the date: "drizzle, at 11 pm · low 33°". Nothing coming: tomorrow, "friday, 39° · rain" | [22](screens/phone-22-start-not-charging.png) |
| Widget, wide | "41° cloudy" | [23](screens/phone-23-widget-wide-not-charging.png) |
| Widget, tall | Temperature, icon, sky now and what's coming | [24](screens/phone-24-widget-tall-not-charging.png) |
| Phone Information page | "leaf · not charging", no number | |
| TV Home | The Leaf's line is left out | |
- Episodes: `S3 E10` when short, `Season 3 · Episode 10` when there's room.

### 9.2 Apps

YouTube TV, Netflix, YouTube, ESPN, Apple TV, Disney+, Hulu, Prime Video, Crunchyroll, Tubi, Fandango at Home. Use the package names confirmed by the test app.

Logos are in `assets/logos` and colors in `crates/app/src/brand.rs`. **ESPN needs a logo.** Near-black tiles are lightened so they show on black.

### 9.3 Watch buttons

1. Read the game's channels from `Broadcasts`.
2. Go through the services Jason has on, in this order. The first match gets the button.

| Order | Service | Carries |
|---|---|---|
| 1 | YouTube TV | ESPN, ESPN2, TNT, TBS, ABC, CBS, FOX, FS1, NBC, NFL Network and other normal channels |
| 2 | ESPN | Games only in the ESPN app |
| 3 | Prime Video | Thursday NFL, its NBA games |
| 4 | Netflix | Its NFL games |
| 5 | Apple TV | MLS |

3. Open the closest thing available: the game itself, else the channel, else the app.
4. **No match: no button.** Show "On Paramount+, which you don't have", or just the channel.

Keep this table in one data file, easy to change. Check the channel list with Jason; rights change every season.

### 9.4 Texts and calls

<img src="screens/tv-20-text-arrives.png" width="720">

tvdash tells you about them and opens the real apps. It never shows a message's text, and has no reading or replying.

**Where it comes from:** a `NotificationListenerService`, looking only at the default Messages app (`Telephony.Sms.getDefaultSmsPackage`) and Phone app (`TelecomManager.getDefaultDialerPackage`).

| Count | How |
|---|---|
| Unread texts | Messages still waiting in the Messages app's notifications. Leave out group summaries, or each text counts twice |
| Missed calls | The Phone app's missed call notifications |

- It counts what still has a notification. One that's swiped away unread leaves the count. That's expected.
- Keep only the name, time and count, in memory. **Never save or log message text.** Android hides the text of login codes; the name and count still work.
- No access given: no tiles, no buttons, no reminders to turn it on, except in Settings › Accounts.

**On the TV, when a text arrives:** the clock ring slides in at the top right, over the show, and opens to the left. The bar is 116 high, 32 from the right and 24 from the top, in `#0F1420` at 94% with a 1 px edge. From the left: a text icon, the name (30 / 700) with "sent a text · 3 unread" under it, **M** Open, and the 92 px ring, full, in `#5B9DFF`. It takes 250 ms to come in and goes after 5 seconds. If the nav is on screen, its own ring turns blue and the bar opens from there.

- **The ring's color says what it is:** blue for texts and calls, green for the Leaf.
- It **never takes focus** and never pauses the video. Click it, or press **M**, to open Messages while it shows.
- Several within 5 seconds share one bar: "Sam and 2 more".
- **Incoming call:** the same bar with "Alex is calling", for as long as it rings. M opens the Phone app.
- "Count only" shows "New text · 3 unread", with no name. "Off" shows nothing on the TV, and the phone under it still does.
- **Over Netflix, YouTube TV and other apps**, this needs Android's "Display over other apps". Use it only if the test app shows that it works on the TV. Otherwise only the phone under the TV shows it.

**The buttons and tiles** open the real app, on the TV when connected and on the phone when not. If the app won't open on the TV, open it on the phone.

### 9.5 Exit

The phone's power icon, the TV's Settings › **Quit tvdash** and turning the TV off (2.4) do the same thing:

1. Pause, save the place and report it to Plex. Wait 2 seconds at most.
2. Stop `PlaybackService` and release the player.
3. Close both screens and remove tvdash from recent apps (`finishAndRemoveTask`). The TV goes back to Android's desktop or the mirrored phone.

- Don't ask "are you sure?". The place is saved.
- Don't kill the process. Android keeps the notification listener (9.4) running if access is on, but it shows nothing until tvdash is opened again.
- **While connected, the phone under the TV has no exit.** Use the TV's.
- Alarms that were set still ring (9.6).
- After an exit, plugging into the TV doesn't open tvdash by itself. Opening it again is a fresh start, with the opening.

### 9.6 Leaf alarm

| Turned on | Ringing |
|---|---|
| <img src="screens/phone-25-leaf-alarm-on.png" width="240"> | <img src="screens/phone-26-leaf-alarm-ringing.png" width="240"> |

When the Leaf reaches its target there is **always a quiet notification**, "Leaf reached 85%", with an **Open Autel** button. An **alarm rings only if the bell is on for that charge**.

- The bell is on the Leaf tile in Information on the phone, and a button in the Leaf window on the TV, only while charging. Outline = off, filled = on, with "alarm 12:10 am" in place of the target time.
- **It turns itself off** when the alarm is stopped or the session ends. The next charge starts with it off.
- Schedule both with `AlarmManager`: `setAlarmClock` for the alarm, so it works in deep sleep and Android shows it as the next alarm. Schedule again after a restart.
- **The time is an estimate** from the charging speed, `stop_at`. While the bell is on, check the session every 15 minutes and move the alarm if it changed.
- **When it's due, check the session once more**, 5 seconds at most. Ended: don't ring. Later than thought: move it. No answer: ring anyway.
- It rings on the phone's alarm volume with the phone's alarm sound, over the lock screen, with three choices:
  - **stop** ends the alarm.
  - **snooze** rings again in 10 minutes.
  - **open autel** ends the alarm and opens the Autel Charge app. On a locked phone, ask for the unlock first (`requestDismissKeyguard`).
- After 10 minutes unanswered it stops and leaves the notification.
- "Ring early" in Settings › Accounts › Nissan Leaf: off (default), 5, 10 or 15 minutes.
- It works after an exit (9.5). That's the point of it.
- **tvdash only opens the Autel app.** It doesn't control the charger. Find Autel Charge's package name on the phone (`adb shell pm list packages | grep -i autel`), add it to `<queries>`, and open its launch intent. Not installed: leave the button out.

**While connected**, the phone rings and both screens offer the choices. The video keeps playing.

| Screen | Shows | Autel opens |
|---|---|---|
| [TV](screens/tv-29-leaf-alarm.png) | The clock ring's bar (9.4) in `#7EE0B0`, for as long as it rings: "Leaf reached 85%", **S** Stop, **O** Open Autel. Click or press the key. Nothing takes focus | On the TV, for the keyboard and mouse. The video pauses |
| [Phone](screens/under-03-leaf-alarm.png) | Green, with **Stop**, **Snooze** and **Open Autel**. This is the one time the phone under the TV has buttons | On the phone. The video on the TV keeps playing |

- Closing Autel brings back what was there before: the paused video on the TV, or the under-the-TV screen on the phone.
- If Autel won't open on the TV, open it on the phone.
- Answering on one screen clears both.
- Without the alarm, the bar shows for 5 seconds with no sound, with **O** Open Autel. The rules for showing over other apps are in 9.4.

### 9.7 When something is missing

| Problem | Do |
|---|---|
| Plex unreachable | Show what's saved from last time, with "Plex isn't answering" and **Try again**. Apps, Information and Sports keep working |
| Weather, Leaf or scores fail | Keep the last value with its time ("as of 8:10"). After 6 hours, hide it |
| No artwork | The section color with the title |
| A list is empty | One plain sentence and one button. No blank pages |
| Signed out of Plex | Straight to sign-in |

Keep the last good lists and posters on the phone, so both screens open with something at once.

---

## 10. Not designed yet

These have no picture. Build a plain version in the page's own style, and show it to Jason before polishing.

| Missing | Plain version |
|---|---|
| **First run and Plex sign-in** | Phone only: one step per page (network permission, Plex code, Leaf, scores, weather place). On the TV: "Finish setup on the phone" |
| Cast & crew, Extras | A list or grid in the movie page's style |
| Game details | The score by period, place and channel |
| Collection letters on the phone | Same as 8.3 |

---

## 11. Quality

- Smooth: no dropped frames you can see in the sweep or in lists, on the TV at 1080p.
- Load images at the size shown, on a background thread. Never hold every poster in memory.
- Compose previews for each screen with sample data, so a design can be checked without a TV.
- Unit tests for the plain logic: up next, watch button choice, letters and sorting, time text, which movies the fan shows, which games are large, `TvState` changes. For Rust, tests in `crates/mobile`.
- Every button has an accessible name. "Remove animations" is respected.

---

## 12. Milestones

Stop after each one. Jason tests a **release** build.

| # | Build | Done when |
|---|---|---|
| 1 | Project, `crates/mobile`, Plex sign-in, Continue watching as a plain list | A real title plays on the phone and resumes at the right place |
| 2 | Two screens: service, `DisplayWatcher`, plain TV and phone pages | Every row of 2.2 is right, five times in a row |
| 3 | Stream choice and conversion | A list of Jason's difficult files plays, including DTS and picture subtitles |
| 4 | Metro style, Start, Library, movie, show, season, collections | A film started on v1 resumes on the phone, and the other way round |
| 5 | Phone player, upright and sideways | Turning the phone never restarts the video |
| 6 | Windows drawing, nav, the zoom test (4.5), All sections, Home, player | An evening of TV works with keyboard and mouse |
| 7 | Windows Library, Browse all, Movie, Show, Collections | Every title can be reached with the keyboard alone, and with the mouse alone |
| 8 | Phone under the TV | It runs all evening without attention |
| 9 | Information on both, Leaf, weather | The Leaf shows while charging, on every TV page. The alarm rings with the phone locked and tvdash closed |
| 10 | Apps and Sports on both, watch buttons | Each of the five services opens on the TV |
| 11 | Texts and calls on both | A text shows on the TV and the phone under it, and the count drops when it's read in Messages |
| 12 | Settings on both | A change on one screen shows on the other |
| 13 | Widget, both screensavers | Resizing switches between wide and tall, and resume starts the right video. The TV's screensaver runs all night without a frozen picture, and the phone's shows while charging with tvdash closed |
| 14 | Openings, icon, first run, missing states, signed build | A clean install needs no help from a computer |

### Commands for Jason

```bash
cargo test -j 2 -p tvdash-mobile        # only this crate
cd crates/mobile && cargo ndk -t arm64-v8a -P 37 -o ../../android/app/src/main/jniLibs build --release
cd ../../android && ./gradlew assembleRelease
adb install -r app/build/outputs/apk/release/app-release.apk
```

Run one build at a time, and close other tvdash builds first. Memory is tight on this machine.

---

## 13. Where the pictures differ from this spec

| Picture | Difference |
|---|---|
| All | Titles, artwork, scores, colors behind teams and the Leaf's numbers are samples |
| Phone and TV Apps | ESPN is missing. It belongs there |
| TV pages from v1 | They show v1's data and some apps Android doesn't have. Only Home shows the texts and calls buttons |
| Browse all | The letter tiles show a title. The app shows the number of titles |
| Movie | **Mark watched** is missing |
| Phone pages | Drawn at 3:02 PM; the TV mostly at 8:42 PM |

## 14. Confirmed, and assumed

**Chosen by Jason:** Windows for the TV, the clock ring for texts and calls, the ring and windows flying up from the phone, small windows on the phone under the TV, the watch buttons in Sports, the Leaf window in Information, the games above the shelf in Apps, Settings like v1's, both screensavers, the phone screens and their opening, how the player works, what happens on plugging in and unplugging, quitting when the TV is turned off, the list of sports services, the options and defaults in Settings, having no search, texts and calls as in 9.4 (the clock ring on the TV, the tiles on the phone), the power icon on every phone page, the widget in its wide and tall sizes, weather in the Leaf's place when it isn't charging, and a Leaf alarm when it reaches its target.

**Assumed, and easy to change:** the 30 seconds before quitting when the TV is off, exit without asking, how often the widget refreshes, the Leaf alarm being off until turned on for a charge, its snooze and early choices, the keys in section 5, the refresh and hide times, the grey games tile, unread counts in the nav on every page, jumping to a letter by typing, tap to pause on the phone under the TV, and for texts and calls: the M key, the times, incoming calls, and the setting with its three choices.
