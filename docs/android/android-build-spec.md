# tvdash v2 for Android: build spec

Written 2026-12-24 for a coding agent. Branch `development_android`, folder `android/`.

**What it is:** one Android app for one phone (Pixel 11, Android 17). Plugged into the TV, the TV shows a dashboard called **Beam** and the phone sits under it as a display. Unplugged, the phone is a full touch app in a **Metro** style.

**Files that go with this spec**

| File | What it holds |
|---|---|
| [`screens/`](screens/) | A PNG of each of the 55 chosen screens. TV: 1920 × 1080. Phone and lens: drawn at 390 × 844 or 844 × 390 dp, saved at 2× |
| [`measurements.csv`](measurements.csv) | Position, size, font, color and corner radius of everything on each screen, in the units above. **Use it for exact numbers**; this spec gives the rules behind them |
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
| Fonts | **Outfit** (TV and lens) and **Open Sans** (phone), bundled in `res/font`. Both use the SIL Open Font License; include the license files |

### 1.1 Layout

```text
android/app/src/main/kotlin/io/github/wolvie1975/tvdash/
  playback/   PlaybackService, stream choice, progress reports
  display/    DisplayWatcher, TvState
  data/       repositories over the Rust bridge, settings
  tv/         TvActivity, beam/ (shared drawing), one file per screen
  lens/       the phone while it is under the TV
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
| `TvActivity` | The Beam dashboard and player on the TV |
| `PhoneActivity` | Always on the phone. Shows the **lens** when the TV is connected, else the **Metro** app |

Switch on the **TV connection only**, never on whether a keyboard is paired.

### 2.2 What happens when

| When | TV | Phone |
|---|---|---|
| Plugged in, nothing playing | Opening (6.1), then Home | Lens, idle |
| Plugged in while a video plays on the phone | The same video carries on, without a restart or an opening | Lens, playing |
| Unplugged during a video | – | Video pauses, place saved. Start screen with the paused video as the big tile ([picture](screens/phone-18-start-unplugged.png)) |
| Unplugged, nothing playing | – | Start screen |
| Plugged back in after that | Home, with that video selected. It doesn't start by itself | Lens, idle |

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
| Esc or Back | One level up. From a section's first page: Home. On Home: nothing |
| Home | Home |
| Space, media play/pause | Play or pause, when a video is loaded |
| 1 to 7 | The seven sections, in lamp order |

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

## 4. Beam: shared drawing for the TV

Draw in a 1920 × 1080 space and scale to the TV. Test at 1080p first, then 4K.

### 4.1 Colors and type

| Token | Value |
|---|---|
| Background | `#07080C` |
| Text / soft text | `#FFFFFF` / `#D5D9E2` |
| Good, charging, on | `#7EE0B0` |
| Live | `#FF8A80` |
| Focus ring | `#FFFFFF` |
| Font | Outfit: 200 for clocks and big numbers, 400 text, 500 labels, 600 titles |

| Section | Color | Text on that color |
|---|---|---|
| Apps | `#FF9D8A` | `#1B0D0A` |
| Collections | `#B79BFF` | `#150D26` |
| Library | `#8AB4FF` | `#0A1222` |
| Home | `#FFE2A0` | `#1B1405` |
| Information | `#8FE3C0` | `#0C2219` |
| Sports | `#FFD27A` | `#1F1605` |
| Settings | `#C8CED8` | `#12161D` |

A page's buttons, selected items and progress bars use its section's color. The player uses Home's.

### 4.2 Rays

All rays start at **C = (960, 1150)**, just below the screen. Angles are measured from straight up; left is negative.

```text
x = 960 + r · sin(a)      y = 1150 − r · cos(a)
```

| Pattern | Used on | Geometry |
|---|---|---|
| **Lit ray** | Apps, Information, Library | −24° to +24°. Holds the selected item and its buttons |
| **Side rays** | Same | Start 25° each side and end by 78°. Width = 53° ÷ rays on that side. Labels at r 820 to 900 |
| **Fan** | Browse all, Settings | −62° to +62°, split evenly, over a dark dome centered on C (r 860 Browse all, r 690 Settings) |
| **Home** | Home | Center −30.5° to +30.5°; sides 31–44°, 46–59°, 61–74° |

Leave a gap of about 0.8° on each side of a ray. Resting rays are 13 to 18% opaque; a focused one is brighter.

### 4.3 Light, lamp and projection

- **Glow:** radial gradient at (960, 1080), radius 420, in the section color: 80% at the center, 30% at 0.3, 0% at the edge.
- **Lamp** (every page except Home and the player): seven wedges in a half circle centered on (960, 1086), inner radius 52, outer 128, in this order: Apps, Collections, Library, Home, Information, Sports, Settings. The current one is full color and reaches 158; the others are 34% opaque. In the middle, a circle of radius 42 in `#FFF3D0`.
- The wedges are buttons. Focusing one shows its name in place of the page name at x 1140.
- **Projection** (Show, Collections, Sports): a panel at x 236, y 70, 1448 × 826, radius 14, joined to the lamp by a triangle of the section color at 16%. The item's artwork fills the panel under 78% of `#0B1020`.

### 4.4 Focus ring

- Buttons and rows: 4 to 5 px of the background color, then 4 px white.
- Posters and pictures: 6 px, then 5 px white.

### 4.5 On every page

- **Clock and weather** top left. Smaller on projection pages.
- **Page name** at x 1140, y 1004, in the section color. **‹ Back** at bottom left on inner pages.
- **Leaf:** while the car is charging, the green charge arc from Information (around the lamp, radius 214, 16 px) shows on every page. Its label shows only on Information.
- **Nothing scrolls sideways.** Long lists scroll up and down or page.
- Every movie shows its year. Time is the time **left**, plus when it ends.
- Rays sweep to their new place in 250 ms when the selection changes. Pages change by the light moving to the new color, 300 ms.

---

## 5. Beam: the screens

"↑↓" and "←→" are the arrow keys. **↓ from the last row of any page goes to the lamp**; ↑ comes back.

### 5.1 Home

<img src="screens/tv-02-home.png" width="720">

- The center ray holds the newest Continue watching item: artwork, title, time left, **Resume**. The next three are listed under it.
- Side rays are the other sections, each with one line of detail.
- Top right: weather, and the Leaf with its target time ("Leaf 82% · 85% by 12:10 AM").
- ←→ moves across the rays. ↑↓ on the center moves between Resume and the three titles. The artwork follows the selected title.
- **Unread texts and missed calls** (9.4) are two small buttons under the weather, each only when there are some. ↑ from any side ray reaches them. [Picture](screens/tv-23-home-texts.png)
- Nothing to continue: show the newest just added movie with **Play**.

### 5.2 Apps

<img src="screens/tv-03-apps.png" width="720">

- The lit ray is the selected app, in its color: logo, when it was last used, **Open**. Opens on the last used app.
- Other apps by last use, alternating left and right. The last ray is **+ Add**, which opens Settings › Apps.
- Up to 7 rays a side. **Logos only**, no names; give each one an accessible name.
- If the app carries live games, say how many.
- **Open** starts the real Android app on the TV. If it can't open there, stay on the page and say so.
- If the app isn't installed, the button says **Install** and opens its store page.

### 5.3 Information

<img src="screens/tv-04-information.png" width="720">

- Lit ray: weather now. Left: next 5 days. Right: tonight, every 2 hours. Weather advisories sit in a yellow label on top.
- The Leaf's arc is a half circle for 0 to 100%. Under it, the charge and the target time. Not charging: empty grey arc and "Leaf not charging", because there is no charge to show (9.1). **No miles.**
- Rays are colored by weather: rain blue, sun yellow, cloud grey.
- Only the advisory and the Leaf take focus. The advisory opens its full text; Enter on the Leaf turns its alarm on or off (9.6), shown as a bell beside the charge.

### 5.4 Library and Browse all

<img src="screens/tv-05-library.png" width="480"> <img src="screens/tv-06-browse-all.png" width="480">

**Library**

- Opens on **Movies**, Continue watching. The switch on top changes to TV Series.
- The lit ray holds the selected title. Side rays hold the ones around it, up to six posters in view, then **See all**.
- ←→ or the scroll wheel moves to the next title. ↑↓ moves through the shelves top right: Continue watching, Just added, New releases, Browse all. ↑ from the first shelf reaches the Movies / TV Series switch.
- **Resume** starts playing. **Details** opens the movie or show page.

**Browse all**

- 28 rays: All, #, A to Z. Letters with no titles are grey and skipped.
- Opens on **All**: 10 random picks in A–Z order, new on every visit.
- ←→ moves through titles, up to seven posters in the dome, then on to the next ones. ↑ goes to the letters, where ←→ picks a letter and ↓ returns. **Typing a letter jumps to it.**
- Ignore "The", "A" and "An" when sorting, as Plex does (`titleSort`).

### 5.5 Movie

<img src="screens/tv-07-movie.png" width="720">

- The artwork fills the TV, darkened on the left and at the bottom.
- Title, `2024 · 2 h 46 m · PG-13 · sci-fi`, summary (3 lines), **Resume** or **Play**, time left and end time.
- An arc of round buttons around the lamp: **Start over**, **Trailer**, **Cast & crew**, **Collection**, **Extras**. Leave out any that don't apply and center the rest.
- ↓ from Resume goes to the arc.

### 5.6 Show

<img src="screens/tv-08-show.png" width="720">

- Opens on the season with the next episode, with **Resume** focused.
- Season buttons on one line; finished seasons have ✓. More than 12: the line wraps.
- Episodes five across, two rows in view, scrolling down. Opens with the next episode in view. ✓ = watched, a bar = partly watched.
- ←→ on the seasons changes season straight away. Enter on an episode plays it.

### 5.7 Collections

<img src="screens/tv-09-collections.png" width="480"> <img src="screens/tv-10-collection.png" width="480">

- **All:** covers six across, A–Z, scrolling down. The top shows the selected collection: films, years, watched, next film, **Open** and **Play** the next one. Typing a letter jumps to it.
- **One:** cover, progress and next film on the left; films four across on the right. **Order:** release, A–Z, or the collection's own. **Hide watched:** on or off. Both are remembered per collection.
- Opens with **Play** focused. The next film is the one in progress, else the first unwatched, else the first.

### 5.8 Sports

<img src="screens/tv-11-sports.png" width="720">

- **Live now:** three across, two rows at most, then scroll. Followed teams first, then the closest games. Each card fades between the two teams' colors.
- **Later today** by start time, then **Final**. Leave out empty groups. No live games: Later today moves to the top.
- League buttons top right, only for leagues with games that day.
- The leading score is bold. Use the teams' logos when there are any, else initials.
- **Watch button:** see 9.3. Enter on a card with no service opens the game's details.
- Refresh every 60 seconds while a game is live, else every 10 minutes.

### 5.9 Player

<img src="screens/tv-12-player.png" width="480"> <img src="screens/tv-13-player-subtitles.png" width="480">

- Title top left, time and temperature top right, and a dock in the middle at the bottom: timeline, then **Back 10, Pause, Forward 30, Subtitles, Audio, Sleep, Episodes, Next**. Movies have no Episodes or Next.
- Subtitles, Audio, Sleep and Episodes open a shelf above the buttons, in the same dock.
- Any key or mouse movement shows the dock. It hides after 4 seconds while playing, and stays while paused.
- Dock hidden: ←→ seek −10 and +30 seconds, Enter or Space pauses. Dock showing: ←→ moves between buttons, ↑ goes to the timeline.
- Esc: closes the shelf, then the dock, then goes back to the page it started from, saving the place.

### 5.10 Settings

<img src="screens/tv-14-settings-under-the-tv.png" width="720">

- Eight settings on the fan. They never move; the open one's ray is lit and its options are in the dome.
- ←→ picks a setting, ↓ goes into the options, ↑ from the first option comes back. On a row, ←→ changes a choice and Enter flips a switch. Changes apply and save straight away.
- **Rows** for six pages, **logos to switch on and off** for Apps and Sports.

| Setting | Options (default) | Picture |
|---|---|---|
| Accounts | Plex, Nissan Leaf, MyNewsFeed scores, Weather. Enter: details, sign in or out | [15](screens/tv-15-settings-accounts.png) |
| Playback | Quality at home (Original) · Quality away from home (1080p) · Skip intros by itself (off) · Play the next episode by itself (on) | [16](screens/tv-16-settings-playback.png) |
| Apps | Which apps show | [17](screens/tv-17-settings-apps.png) |
| Sports | YouTube TV, ESPN, Prime Video, Netflix, Apple TV (on) · Peacock, Paramount+ (off) | [18](screens/tv-18-settings-sports.png) |
| TV screen | Picture size (Fit to TV) · Resolution (opens Android's display settings) · Screensaver after (10 min) | [19](screens/tv-19-settings-tv-screen.png) |
| Under the TV | Dim at night, 10 PM – 6 AM (on) · Dim while playing (on) · Show the Leaf while charging (on) · Match the light to the section (off) · Texts and calls on the TV (Name · Count only · Off; Name) | [14](screens/tv-14-settings-under-the-tv.png) |
| Look | Clock (12-hour) · Temperature (°F) · Text size (Normal) · **Opening animation (on)**, with Enter to preview | [20](screens/tv-20-settings-look.png) |
| About | Status of each account · Version · Save a log · **Exit tvdash** | [21](screens/tv-21-settings-about.png) |

---

## 6. Openings

Moving versions of both are on Jason's preview page, "tvdash v2 openings". Times are in milliseconds.

### 6.1 TV: the light comes on (2.0 s)

<img src="screens/tv-01-opening.png" width="720">

Plays when the TV is connected with nothing playing. Home sits underneath, fully laid out, so nothing jumps at the end.

| Start | Length | What |
|---|---|---|
| 0 | 320 | Lamp grows from radius 10 to 74 and glows. Glow radius 120 → 620 |
| 350 | 1050 | A bright beam, 10° wide, `#FFF8E4` at 62%, sweeps from −84° to +84° at an even speed |
| as it passes | 420 | Each ray flashes to 62%, then settles at 13%. Its label fades in over 260 |
| as it passes 0° | 420 | The Home ray settles from 70% to 25%. Its artwork fades in over 600 |
| 1420 | 450 | Title rises 24 px and fades in; the list follows 90 later |
| 1450 | 450 | Clock and weather fade in |
| 1500 | 450 | Glow shrinks to 420. The lamp fades into it |

- **Waiting for Plex:** hold at 350. The glow gently brightens and dims every 1.2 seconds until Continue watching arrives, for 6 seconds at most. Then open Home with whatever is ready.
- Any key or click jumps to the end.

### 6.2 Phone: tiles flip in (0.9 s)

Plays on a **fresh start** only. Coming back from another app goes straight to where you were. Skip it when the app opens on the lens.

Use Android's splash screen with a black background and the app icon, and take over from it without a gap:

| Start | Length | What |
|---|---|---|
| 180 | 170 | Icon shrinks to 60% and fades out |
| 250 | 300 | Clock and date slide in 40 dp from the right |
| 270 + 38 per tile | 290 | Each Start tile turns from −90° to 0° around its vertical center line, in reading order |

Ease-out (cubic) for all. Data still loading: flip the tiles in with their plain color and fill them when it arrives.

### 6.3 Both

- Off when "Opening animation" is off, or when Android's own "Remove animations" is on.
- **App icon:** a lens, like the one in section 7, on black. The round icon in the previews is a stand-in, so show Jason a proposal.

---

## 7. The lens: the phone under the TV

| Playing, Leaf charging | Idle, Leaf charging | Idle |
|---|---|---|
| <img src="screens/lens-01-playing.png" width="300"> | <img src="screens/lens-02-idle-charging.png" width="300"> | <img src="screens/lens-03-idle.png" width="300"> |

Sideways, full screen, Outfit. The lens sits at the middle of the top edge, right under the TV's beam: circles of radius 166, 142, 116 and 86, with a progress ring of radius 196, 12 wide.

| State | Ring | Text |
|---|---|---|
| Playing | Progress, `#FFE2A0` | Minutes left, clock, end time, title, next. Under 1 minute: "1" |
| Paused | Progress, dimmed | The same, with "paused" in place of the end time |
| Idle, Leaf charging | Charge, green | Charge, clock, target time, weather |
| Leaf alarm ringing | Green ([picture](screens/lens-05-leaf-alarm.png)) | Charge, clock, and Stop, Snooze, Open Autel |
| Idle | Empty, dim lens | Large clock, date, weather |
| A streaming app is on the TV | As idle | The app's name under the clock |
| A text or call just came in | Blue for 10 seconds, `#8AB4FF` ([picture](screens/lens-04-text.png)) | Count, name, clock. Then back to the state before, with a small "3 unread" under the clock while there are any |

- **Whenever the Leaf is charging it is shown.** While playing, that's the bar along the bottom, with a mark at the target.
- **Nothing reacts to touch**, except the Leaf alarm's buttons (9.6) and: a tap while a video plays shows Play / Pause for 5 seconds, in case the keyboard is asleep.
- Keep the screen on only while connected. Dim at night and while playing, as set.
- Move everything by up to 6 dp every few minutes, to protect the screen.
- "Match the light to the section": the lens takes the color of the section open on the TV.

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

The same eight settings, options and stored values as the TV (5.10). Phone only: **Look** also has the accent color, and **Sports** has "Show games tile". Sub-pages without a picture follow the Sports page: title, one line of help, rows.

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

---

## 9. Shared rules

### 9.1 Text

- Time left: `26 min left`, `1 h 12 m left`. End time: `ends 9:08`. TV and lens use AM and PM only where it could be unclear.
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

<img src="screens/tv-22-text-arrives.png" width="720">

tvdash tells you about them and opens the real apps. It never shows a message's text, and has no reading or replying.

**Where it comes from:** a `NotificationListenerService`, looking only at the default Messages app (`Telephony.Sms.getDefaultSmsPackage`) and Phone app (`TelecomManager.getDefaultDialerPackage`).

| Count | How |
|---|---|
| Unread texts | Messages still waiting in the Messages app's notifications. Leave out group summaries, or each text counts twice |
| Missed calls | The Phone app's missed call notifications |

- It counts what still has a notification. One that's swiped away unread leaves the count. That's expected.
- Keep only the name, time and count, in memory. **Never save or log message text.** Android hides the text of login codes; the name and count still work.
- No access given: no tiles, no buttons, no reminders to turn it on, except in Settings › Accounts.

**On the TV, when a text arrives:** a glow in `#8AB4FF` rises from the bottom center, radius 430, over 400 ms, with a label on it: name, "sent a text", count. It fades after 5 seconds.

- It **never takes focus** and never pauses the video. Click it, or press **M**, to open Messages while it shows.
- Subtitles on, or the dock showing: the label sits above them.
- Several within 5 seconds share one label: "Sam and 2 more".
- **Incoming call:** the same light with "Alex is calling", for as long as it rings. M opens the Phone app.
- "Count only" shows "New text · 3 unread", with no name. "Off" shows nothing on the TV, and the lens still does.
- **Over Netflix, YouTube TV and other apps**, this needs Android's "Display over other apps". Use it only if the test app shows that it works on the TV. Otherwise only the lens shows it.

**The buttons and tiles** open the real app, on the TV when connected and on the phone when not. If the app won't open on the TV, open it on the phone.

### 9.5 Exit

The phone's power icon and the TV's Settings › About › **Exit tvdash** do the same thing:

1. Pause, save the place and report it to Plex. Wait 2 seconds at most.
2. Stop `PlaybackService` and release the player.
3. Close both screens and remove tvdash from recent apps (`finishAndRemoveTask`). The TV goes back to Android's desktop or the mirrored phone.

- Don't ask "are you sure?". The place is saved.
- Don't kill the process. Android keeps the notification listener (9.4) running if access is on, but it shows nothing until tvdash is opened again.
- **While connected, the lens has no exit.** Use the TV's.
- Alarms that were set still ring (9.6).
- After an exit, plugging into the TV doesn't open tvdash by itself. Opening it again is a fresh start, with the opening.

### 9.6 Leaf alarm

| Turned on | Ringing |
|---|---|
| <img src="screens/phone-25-leaf-alarm-on.png" width="240"> | <img src="screens/phone-26-leaf-alarm-ringing.png" width="240"> |

When the Leaf reaches its target there is **always a quiet notification**, "Leaf reached 85%", with an **Open Autel** button. An **alarm rings only if the bell is on for that charge**.

- The bell is on the Leaf tile in Information, only while charging. Outline = off, filled = on, with "alarm 12:10 am" in place of the target time.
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
| [TV](screens/tv-24-leaf-alarm.png) | The light in `#7EE0B0` for as long as it rings: "Leaf reached 85%", **S** Stop, **O** Open Autel. Click or press the key. Nothing takes focus | On the TV, for the keyboard and mouse. The video pauses |
| [Phone](screens/lens-05-leaf-alarm.png) | The lens in green with **Stop**, **Snooze** and **Open Autel**. This is the one time the lens has buttons | On the phone. The video on the TV keeps playing |

- Closing Autel brings back what was there before: the paused video on the TV, or the lens on the phone.
- If Autel won't open on the TV, open it on the phone.
- Answering on one screen clears both.
- Without the alarm, the light shows for 5 seconds with no sound, with **O** Open Autel. The rules for showing over other apps are in 9.4.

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
| Screensaver on the TV | Large clock and dim lamp, moving slowly |

---

## 11. Quality

- Smooth: no dropped frames you can see in the sweep or in lists, on the TV at 1080p.
- Load images at the size shown, on a background thread. Never hold every poster in memory.
- Compose previews for each screen with sample data, so a design can be checked without a TV.
- Unit tests for the plain logic: up next, watch button choice, letters and sorting, time text, ray geometry, `TvState` changes. For Rust, tests in `crates/mobile`.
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
| 6 | Beam drawing, Home, player | An evening of TV works with keyboard and mouse |
| 7 | Beam Library, Browse all, Movie, Show, Collections | Every title can be reached with the keyboard alone, and with the mouse alone |
| 8 | Lens | It runs all evening without attention |
| 9 | Information on both, Leaf, weather | The Leaf shows while charging, on every TV page. The alarm rings with the phone locked and tvdash closed |
| 10 | Apps and Sports on both, watch buttons | Each of the five services opens on the TV |
| 11 | Texts and calls on both | A text shows on the TV and the lens, and the count drops when it's read in Messages |
| 12 | Settings on both | A change on one screen shows on the other |
| 13 | Widget | Resizing switches between wide and tall, and resume starts the right video |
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
| TV pages other than Information | Drawn without the Leaf's arc (4.5) |
| TV Settings › Look | "Opening animation" isn't drawn |
| Phone pages | Drawn at 3:02 PM; the TV mostly at 8:42 PM |

## 14. Confirmed, and assumed

**Chosen by Jason:** every screen in the pictures, both openings, what happens on plugging in and unplugging, the list of sports services, the options and defaults in Settings, having no search, texts and calls as in 9.4 (the light on the TV, the tiles on the phone), the power icon on every phone page, the widget in its wide and tall sizes, weather in the Leaf's place when it isn't charging, and a Leaf alarm when it reaches its target.

**Assumed, and easy to change:** exit without asking, how often the widget refreshes, the Leaf alarm being off until turned on for a charge, its snooze and early choices, the keys in section 5, the refresh and hide times, the grey games tile, the Leaf arc on every TV page, tap to pause on the lens, the lens icon, and for texts and calls: the M key, the times, incoming calls, and the setting with its three choices.
