# tvdash Changelog

## v1.30.0 — 2026-12-29

- **Float Home:** the time card shrinks to fit its text (up to 430 px wide, 200 px tall, or 430 × 310 with Leaf).
- **Float Home:** added a live games count card under the time card when Sports is on and games are live today. It refreshes live scores every minute on Home, always loads today with all leagues, hides after 10 minutes without a successful load, and fades out with an open dock shelf when Leaf is showing.
- **Float Home:** added the Just added card at the end of the Up next row (hidden when its item id is already in Up next), sharing one card component with Up next.
- **Float Home:** added a dark gradient behind Up next progress bars, switched the hero's time left to `m`, and tightened two-line hero titles (`line-height-factor: 0.79` in `FitTitle`, off by default).
- **Up next:** episodes now show short minutes (`S1 · E1 · 8 m left`) like movies across all dashboards.

## v1.29.1 — 2026-12-28

- **Windows dashboard.** Select All sections again with a click or remote OK to return to the section you came from. Back still goes Home.

## v1.29.0 — 2026-12-27

- **Sharper full-screen art in every dashboard.** The backdrop behind Home, Library, Movie and Show pages is now fetched at the display's resolution, up to 4K, instead of 1300 px wide. The normal one shows first and the sharp one replaces it. Titles without larger art look as before.
- **Sharper posters on 4K displays.** Above 1440p, posters are fetched at 540 × 810 instead of 320 × 480. At 1440p and below nothing changes.
- **PS5: Browse all** shows the backdrop of the title you're on. Before, it kept the one from the Library page.
- **Home:** the Up next and Just added cards show the title's wide artwork instead of a slice of its poster. Titles without any keep the poster.
- **PS5: Search** results show wide artwork too, also in the details of a result.
- **Removed: Jellyfin.** Plex is now the only media server. If you used Jellyfin, its library, Continue Watching and playback are gone from tvdash after this update; nothing changes on the Jellyfin server. The old `[jellyfin]` settings are ignored, and the saved sign-in is deleted from the keyring at startup.

## v1.28.0 — 2026-12-27

- **New dashboard: Beam** joins the TV dashboards. Pick a section around the clock, browse movies by year or decade, and keep the same league when switching between scores and upcoming games.
- Beam uses the shared Settings pages. Its opening plays on startup and can be skipped with any key or replayed from Display.

## v1.27.0 — 2026-12-27

- **New dashboard: Windows.** Every section is a window. Back zooms out to all of them, and OK on one makes it grow into the page. Pick it in **Settings › Display**, or in first-run setup. Metro is still the default.
- **Windows: bar at the top.** ◀ ▶ move between the sections with a preview under each one, and OK opens it. The clock has Leaf's charge as a ring around it, and Sports shows how many games are live.
- **Windows: every page** is new: Home, Apps, Information, Library, Browse all, Movie, Show, Collections, one collection and Sports. Settings is the same page as in the other dashboards.
- **Windows: Sports** shows one day at a time. It opens on today's competitions, and the Scoreboard has up to three games in large windows.
- **Windows: startup.** A ring becomes the clock while the sections fly in as windows, and Home grows out of its own.
- **Leaf:** the button on Information in Metro and Float (OK on Leaf) now asks My-Dashboard at once. Before, it only reloaded the movie rows and scores. It says so when Leaf isn't set up.
- **Cinematic:** Retry on "Weather unavailable" fetches the weather again. Before, it said "Checking Leaf…" and fetched nothing.

## v1.26.0 — 2026-12-25

- **Five dashboards on one shared base:** Metro (default), PS5, Orbit, Float and Cinematic. They share their focus rules, Settings and common texts, so a feature or fix is made once.
- **Removed: GNOME and Googlebook.** A saved setting for either one opens Metro. The GNOME desktop integration (F12, TV output, keyring) is unchanged.
- **One Settings page** in every dashboard: eight big buttons, each opening a list of options. It works fully by remote.
- **More within reach of the remote:** a movie's tabs, cast and extras, a show's seasons, every game, league and event link in Sports, open search results, and all the movies of a collection. OK does the same as a click.
- **Metro and PS5** Sports say when scores or the schedule are loading, failed or empty. OK on the tab tries again.
- **Same wording everywhere:** "From start", "✓ Watched", "Loading scores…", "Loading schedule…", "No games on this day" and "Weather unavailable".
- **Dashboard previews** are the same in the picker and in first-run setup. Cinematic's was black in first-run setup.
- **Collections:** a collection opened from a movie starts on that movie in Metro, Orbit and Cinematic. In Orbit and Cinematic, OK opens the highlighted movie instead of the one before it. Orbit can reach the movies after the 12th.
- **Search:** Show in Library opens the show and Play goes to Home. Before, Search stayed open.
- **Float:** the Library no longer opens from the dock with nothing focused.
- **PS5:** the Show page's text stays inside its card, and every season shows its poster.
- **Metro:** the highlight around a Library tab no longer touches the section names.
- **Cinematic:** "INFORMATION" is no longer drawn through the title when there is no weather, and a collection's order button shows the right order.
- **Orbit:** Search's "Only what I can watch now" and the buttons of an open result are in their places.
- **Settings file:** an unknown `dashboard_ui` opens Metro instead of failing the whole file.
- **Builds:** about 29% less interface code to compile than in v1.25.0. The largest source files are split by subject.

## v1.25.0 — 2026-12-24

- **Float: icon dock.** The text pills at the bottom are now a centred dock of icons that grow under focus. It opens upward into a shelf with what's inside the section: recent apps, the next hours, continue watching and just added, collections, game counts, and Screensaver / Sleep timer / Dashboard UI / Quit. ◀ ▶ on the dock no longer switches pages; OK does.
- **Float: new Home.** The title, progress with times, and buttons on the left, including Movie page / Show page; Up next below; one card with the time, date, weather for the night and Leaf. The app tiles, quick icons and Just added moved into the dock.
- **Float: new Apps.** The last 4 apps used are big cards; everything else is below, A–Z, with when you last opened it. The background takes the focused app's colour.
- **Float: new Information.** The sky behind the page follows the weather. One timeline shows the next 14 hours: temperature, chance of rain, and when Leaf reaches its target. OK on an advisory opens its details; OK on Leaf checks it again. The forecast now covers 5 days after today.
- **Float: new Library.** The focused title over its backdrop, with Resume / Play, From start and Movie page / Show page, and one shelf of posters below. Shelves hold up to 60 titles; **See all** opens the whole shelf as a grid and Back returns to the same poster. TV posters show how many episodes you've watched, and ✓ marks what you've finished. OK on Watching now lists the streams.
- **Float: new Browse all.** 10 random picks per visit, or every title of a letter. An A–Z bar on the right loads a letter after a short rest, and skips letters without titles.
- **Float: new Movie page.** The title, buttons and collection on the left; a panel with **Cast & crew** and **Trailers & extras** on the right.
- **Float: new Show page.** Seasons and episodes in one panel, opened on the next episode with the one before it above, plus **Cast & crew** (when Plex has it) and **Extras**. Seasons load after a short rest.
- **Float: new Collections.** Posters A–Z, and a panel with the movies of the collection in focus: Play next, Open collection, and the next one highlighted.
- **Float: new collection page.** Opens on the next movie to watch. Decade buttons scroll to their first movie, **Hide watched** and three orders, and a panel about the movie in focus. Back after opening another collection from a movie returns to the right one.
- **Float: new Sports.** Scoreboard is a guide of the day: games by league on a time line, with a line for now, the selected game large on top, and a list when one league has too many at once. Scores follow by themselves every minute. Competitions shows 8 days at once instead of 4; a day with several games opens as a list, and each game has its Stream, Live stats, Audio and Details.
- **Float: new Settings.** A row of icons, one per section, and its options in two columns below. Everything works by remote, including account keys, the weather's place and moving streaming sites. Stopping someone's stream asks again.
- **Float: new startup.** The wordmark and a loading bar on one dark panel, which folds down into the dock; then the icons drop in and Home follows. The bar waits when Plex is slow. Any key or click goes straight to Home.
- **Float:** Settings › Display › Accent now changes Float's colours: Galaxy blue, Aubergine, Coral, Sand or Mist. Before, it had no effect in Float.
- **Float:** in a window wider than 16:9 the page is centred; before, all the spare width was on the right.
- **Float:** time and temperature in the upper right of every page except Home.
- **Float:** Settings › Dashboard UI opens the page with all the dashboards, also by remote. Search is gone from Float.
- **Float:** the small preview in the dashboard picker and in first-run setup shows the dock and the time card, with a new description.
- **Cinematic** Sports: the filters at the bottom line up with the page on the left again. Since v1.24.0 they were centered.
- Backdrops are no longer blurred a second time in the background. Only Float's old panels used that copy, but every dashboard paid for it in work and memory.

## v1.24.0 — 2026-12-24

- **PS5** opens a section menu with Up or a click on the current section. Browse without leaving the page, use Screensaver, Sleep timer or Theme, and press Back to close. Fixed missed first clicks and duplicate Back buttons in Settings.
- **Cinematic** keeps its letterbox bars across the full window. Remote navigation follows the displayed tab order. Sports uses filters and event links from the feed.
- **Scoreboard** shows leagues with games within seven days before or after today across all dashboards. Inactive league selections fall back to All sports.
- **Dashboard picker** now offers seven dashboards. Saved River configurations open Metro.
- **Builds** share compiled Slint bindings across the app, tests and examples. Cargo defaults to one build job to limit peak memory use.

## v1.23.0 — 2026-12-22

- **New dashboard UI: Googlebook** (`dashboard_ui = "googlebook"`, feature `ui-googlebook`). In the style of Material 3 Expressive: a navigation rail on the left, dark tonal surfaces with big rounded corners, expressive shapes (cookie, clover, squircle, flower, sunny) for icons and logos, and wavy progress lines. Teal (default) / Coral / Lavender / Sand accent options (`[display] googlebook_accent`).
  - **Home**: big Up next hero over the backdrop with wavy progress and Resume / Episodes / Trailer, plus Recent apps (4, in shapes), Tonight temperature line and a wavy Leaf ring.
  - **Apps**: A–Z list with each app's last-used time and a detail card with Open.
  - **Information**: scalloped current temperature, Tonight hourly bars with rain %, Next 5 days with advisory, and a tall Leaf battery pill with alert chips and Check now.
  - **Library & Browse all**: Movies / TV Series shelf list with arch-topped posters (up to 10 per shelf) and a details bar; Browse all with an A–Z keypad in shapes and a results list.
  - **Movie & Show**: hero with Cast & crew / Trailer & extras / Collection tabs; Show bottom sheet with season pills and a scrolling episode list (sized for 6 seasons × 22 episodes), the up-next episode shown on entry.
  - **Collections & Collection page**: stacked-card grid with details; release-year timeline with decade (and year) jumps, starting on the first unwatched movie.
  - **Sports**: Scoreboard and Competitions with league / event-type chips, a big live card, Upcoming and Final / Results.
  - **Settings**: section cards with shaped icons, the same options as the other UIs, and Quit tvdash asking first with Cancel focused.
  - **Startup & Picker**: "Shapes bloom to the rail" intro (`Skin::Googlebook`) and a Googlebook tile in the shared Dashboard picker.
- **Backdrops**: titles the server has no backdrop for now get one from TMDB (when a TMDB token is set) before falling back to the blurred poster.

## v1.22.0 — 2026-12-22

- Refreshed Orbit Home, Information, Sports, and the season and episode selector.
- Orbit Library shelves now show up to ten titles. Removed shelf counts, added mouse-wheel scrolling for cast and extras, and fixed Back navigation on title pages.
- College sports labels now use NCAAM and NCAAF across dashboards.
- Removed the Circular dashboard and its build feature. Existing Circular configurations open Orbit automatically.

## v1.21.1 — 2026-12-21

- **Cinematic Library › Browse all**: moved the letter filter strip below the **Movies · TV Series · Browse all** sub-tabs (`y: 200px`), tightened letter spacing to stay clear of the credits roll, and added a dark translucent pill backing with higher-contrast letter colors so the strip stays legible over light posters.
- **Circular UI**: removed `ui-circular` from default Cargo features (no longer selectable in default builds/RPMs; all Circular source code remains intact behind the opt-in `ui-circular` feature while design work continues). Fixed window rescaling (`CircState.rescale()`), intro progress animation/skip, and right-dial item counts on `library`, `browse`, and `collection`.

## v1.21.0 — 2026-12-21

- **New dashboard UI: Circular** (`dashboard_ui = "circular"`, feature `ui-circular`). Built around a large left-edge section dial, arcs, mirror right-edge dials, and wedge rings, with Mint (default) / Amber / Sky / Rose accent options (`[display] circular_accent`).
  - **Home v2**: full-screen Up Next backdrop behind the dial, large title + progress bar, Resume / Episodes (or Details for movies), Tonight summary, Recently played (4 posters with progress), and a 2×2 grid of the 4 most-recently-used apps.
  - **Apps**: curved app arc with icon + label click targets, mouse-wheel scrolling, and auto-sized long titles.
  - **Information**: circular weather ring with hourly vector weather icons inside the rim, outer temperatures, centered condition & high/low, rain window arc, Leaf charging arc (shown when charging/done), and 5-day forecast row.
  - **Library & Browse all**: facing dials (section dial left, poster dial right with focused poster on top), Movies / TV Series / Browse all tabs, letter arc, and Resume / From start / Details buttons.
  - **Movie & Show**: movie right-dial pages (Overview, Cast & crew, Trailer & extras, Collection hidden when not in a collection) with dynamic back label; show page with inner season ring (synced to `selected_season`, `Sp` for Specials) and outer episode wedge ring (all episodes rendered as wedges) plus episode summary and Trailer button.
  - **Collections & Collection page**: collection arc, release-order year dial, and Play / Details buttons with context-aware back navigation.
  - **Sports**: real `Scoreboard.choices` league pills wrapped neatly above live rings, plus Upcoming and Final / Results columns.
  - **Settings**: all 8 sections wired (Display with Dashboard UI picker / Accent / Time / Units / Screensaver / Startup, Accounts, Streaming sites, Sports & Ticker, Server, Diagnostics, What's new, and Quit tvdash).
  - **Startup & Picker**: Ring-becomes-the-dial startup intro (`Skin::Circular`) and shared Dashboard picker preview tile.

## v1.20.0 — 2026-12-20

- **New dashboard UI: Cinematic** (`dashboard_ui = "cinematic"`, feature `ui-cinematic`). Full-bleed backdrops behind big **Fraunces** serif title cards with **Inter** body text, amber/teal/red/violet accent options, and configurable backdrop motion (`off` / `gentle` / `lively`).
  - **Home**: title card with matched backdrop, progress bar, Resume / Details buttons, and weather / Leaf / New tonight footer (no sports on Home).
  - **Library & Browse all**: poster landing shelf with hover preview & backdrop swap, plus Browse all credits roll.
  - **Movie & Show**: movie detail with billing-block credits over a right-side scrim; show detail with vertical-scrolling episode list and expanded focused row.
  - **Collections & Collection**: 7-column vertical-scrolling grids with labels below posters, Roman numerals and watched ✓ badges on collection detail pages.
  - **Sports**: Scoreboard (separate score column + interactive live list) and Competitions (chronologically ordered with prominent league labels).
  - **Apps**: brand-colour backdrop with soft app logo and vertical-scrolling app list.
  - **Information**: 8 bundled day/night weather sky backdrops, Nissan Leaf silhouette & charging indicator, and 5-day forecast row.
  - **Settings**: all 10 categories wired (Display with Accent & Backdrop motion, Screensaver, Ticker, Accounts, Streaming sites, Server, Sports, Diagnostics, What's new, and Quit tvdash with confirmation).
  - **Startup & Picker**: Leader + Letterbox countdown intro (`Skin::Cinematic`) and shared Dashboard picker preview tile alongside Metro, PS5, Orbit, Float, GNOME, and River.
  - Merged `origin/development` (`v1.19.0`: River dashboard UI) cleanly alongside Cinematic.

## v1.19.0 — 2026-12-19
- **New River dashboard UI (`ui-river`, enabled in default features):**
  - Horizontal timeline layout centered around a glowing **Now** point, **Space Grotesk** typography, **Central Time (`America/Chicago`)** throughout, and a configurable **Accent** setting (`[display] river_accent`: Amber, Teal, Violet, or Rose).
  - **Sunrise** startup animation (`1500 ms` + `1400 ms`) and shared dashboard-picker tile preview.
  - **Tonight (Home):** Up Next, active playback, and weather along the timeline (no sports).
  - **Information:** 3-day / 72-hour temperature curve with forecast markers.
  - **Apps:** launch tiles ordered by last use.
  - **Sports:** live and upcoming games with league filters and competitions support.
  - **Library & Browse all:** lazy A–Z letter loading across large Plex libraries.
  - **Movie & Show pages:** Movie runtime ticks (10-minute fallback when chapters are missing) and folded Show seasons.
  - **Collections:** A–Z default ordering and collection release-year ranges.
  - **Settings & Accounts:** full River-styled Settings and account rows, plus empty states for offline/missing data.
- **Navigation & layout fixes (River):** aligned top-bar tab indices with `shell_tv::Tab`, wired `OK`/`Back` keys and live hero updates on `◀ ▶`, fixed poster/text and clock/label overlap issues, and kept titles untruncated.

## v1.18.2 — 2026-12-19
- **Three new trivia screensavers** join the existing four (Now showing, Guess the movie, Stack, Bounce):
  - **Redacted:** typed case file showing the Plex plot summary with character/cast/director names and title blacked out; bars lift in order without moving text, then the title types in, the stamp switches to `DECLASSIFIED`, and the poster clips on.
  - **Which came first?:** two movie posters face off; the years reveal and the older film gets a gold ring and `CAME FIRST` badge with the year gap.
  - **Common thread:** three framed posters in a gallery linked by a shared actor (top 3 billed), director, collection, or release year; three hints appear before a gold thread pins them together with the answer.
- **Screensaver picker:** updated to **two rows of four** for all seven screensavers, with Back after the last card.
- **Plex metadata & pool:** added `characters`, `directors`, and `collections` to `MediaExtra`, raised the Plex cast limit from 2 to 3, added per-face `LoadSaverPool` size (120 for Common thread, 40 for others), and added an `items_by_keys` fallback when random lists omit metadata.
- **Fix (GNOME):** the dash screensaver button now opens the screensaver overlay (`set_ambient(true)` before `start_ambient`).

## v1.18.1 — 2026-12-19
- **Removed Paper, Blades, Control Deck, and Car dash:** tvdash now runs one dashboard on one screen (the TV) across the five remaining UIs (**Metro**, **PS5**, **Orbit**, **Float**, and **GNOME**).
  - Removed the `ui-paper`, `ui-blades`, and `ui-deck` Cargo features, their UI files (`ui/paper/`, `ui/v3/`, `ui/deck/`, `ui/shared/car_dash.slint`), their Rust modules (`src/paper/`, `src/car_dash.rs`, `src/deck_nav.rs`, `src/bridge/deck.rs`), and their exclusive fonts (`NunitoSans-*.ttf`, `RobotoMono.ttf`).
  - Removed `Layout::Deck`, `LayoutSetting::{Auto, Deck}`, `DeckUnplugged`, `DmiInfo`, and the `deck_*` config keys.
- **Backwards-compatible configs:** existing configs with `dashboard_ui = "paper"` or `"blades"` load as **Metro**, `layout = "deck"` or `"auto"` load as **tv**, and old `deck_*` keys are ignored without error. `--layout deck` prints a note and falls back to `tv`.
- **Docs & packaging:** updated `docs/status.md`, `docs/new-screensaver/screensavers-build-spec.md`, and `GEMINI.md` feature list.

## v1.18.0 — 2026-12-15
- **Four new Plex screensavers replace the five old clock faces** across every TV dashboard UI (Metro, PS5, Orbit, Float, Paper, GNOME, Blades):
  - **Now showing** (default): a theater marquee with Tilt Neon clock and Plex server header, 98 chasing bulbs, Oswald title board rotating Up Next (60 s) and the two Just added movies (30 s) with live end-time (`Resume/Start now, out by …`), four poster cases (Just added + Start watching), and a ticket booth.
  - **Guess the movie**: a pixelated movie backdrop sharpens in four stages (`16×9` → `128×72` → sharp) while five clue cards (Year, Genre, Length, Rated, Starring) and letter tiles reveal over 95 s, preloading the next movie in the background.
  - **Stack**: a self-playing 12×19 falling-block game with 3–5 block pieces cut from movie posters (sized by runtime), a 3×5 block clock, Next movie preview, and a daily rows-cleared counter.
  - **Bounce**: the plain fixed-orange (`#ff9f5a`) tvdash TV logo bouncing smoothly off all four screen edges.
- **Screensaver picker & wake behavior:**
  - Settings › Display › **Screensaver** (and Control Deck `TV SCREENSAVER`) shows the four screensavers with thumbnail previews and a **Back** button. Existing configs with old face IDs load cleanly as `now-showing`.
  - Any key (including OK), click, or plain mouse movement closes the screensaver after a 1 s grace period without opening a movie.
  - Screensaver timers stop and separate saver image caches are freed immediately when the screensaver closes.
- **Control Deck Car dash fixes:** day theme now follows `Weather.is_day` (night without weather), the rain indicator lights when any of the next 8 hours has ≥ 50 % chance of precipitation, and the `"alert"` warning triangle icon now renders on both Car dash and Deck startup.

## v1.17.1 — 2026-12-14
- **Fix (GNOME Library):** hovering a poster on the Movies / TV Series shelves no longer shows the previous poster in Details. A shared landing path that counts posters from tile 4 (GNOME counts from 3) was overwriting Details about 0.3 s after each hover.
- **Fix (GNOME Browse all):** Details now follows the hovered result straight away, instead of waiting for the next screen refresh.
- **Fix (Ticker Strip over streaming apps):** the mouse wheel scrolls the site again. The shrunk page now scrolls inside itself, and switching Strip on or off keeps your place (back pill extension 1.5).

## v1.17.0 — 2026-12-13
- **GNOME Dashboard UI (`crates/app/ui/gnome/`, `DashboardUi::Gnome`, `ui-gnome` enabled by default):**
  - A libadwaita-style desktop: a black top bar (Activities, the section, clock, weather, Leaf charge), a **dash** of recent apps plus screensaver and sleep-timer tools, and a **workspace rail** of live layout thumbnails. Every section is a workspace; changing workspace slides the content area up or down.
  - Each page is a set of tiled windows: Home (What's On, Up next, Information), Apps, Information, Library and Browse all, Movie and Show pages over their backdrops, Collections and the Collection page with a side sheet, Sports (Scoreboard with live, upcoming and final widgets, plus a Competitions schedule) and Settings.
  - **Settings** is a quick-settings panel (Display pills and More settings tiles). Accounts, Streaming sites, Sports & Ticker, Server, Diagnostics and What's new open as windows with a `‹ Settings` back button. The red power button opens a GNOME-style **Quit tvdash?** dialog.
  - **Startup animation:** the logo with pulsing dots on black (held until Home is ready), then a sweep up through every workspace to Home as an outline climbs the rail. Then the top bar and dash slide in and Home's windows settle.
  - Mouse-first: hover focuses, click activates, the wheel scrolls lists and steps the rail. The remote works the same way. When there is no app history, the dash is filled at random.
- **Choose a dashboard picker (all UIs):** a Back button and rows of four.
- **Fix (all UIs):** league filter pills on the Sports scoreboard (`c:sport|league`) no longer empty the shared grouped scoreboard.
- **Windows installer:** `bundle.ps1 -Installer` also writes `dist\tvdash-<version>-windows-x64-setup.exe` (Inno Setup 6, `packaging/windows/tvdash.iss`). It installs for the current user without admin into the same folder as `install.ps1`, adds a Start menu entry (desktop shortcut and start-at-sign-in optional) and an uninstaller that keeps config and sign-ins.

## v1.16.0 — 2026-12-12
- **Ticker: Strip style (`[ticker] style = "float" | "strip"`):**
  - **Strip** shrinks the full-screen picture to the top 1008 px and draws a 72 px band under it (square badge, the same crawl, a 160 px clock cell). **Float** is the floating bar from v1.12.
  - Over Plex, libmpv renders at the shorter height; the picture only resizes on hide, style switch or video end, never when the HUD opens.
  - Over streaming apps the back pill shrinks the page instead (extension 1.4). A site whose player won't fit above the band falls back to Float until restart, and the pill says **Strip · not here**.
- **Ticker: style button in the playback controls:** the Plex HUD drops the −10s and +30s tiles (scrub the bar, or ← / → with the HUD closed) and gains a **Style** tile after Ticker. The back pill gets the same button. Both work while the ticker is hidden.
- **Settings › Ticker is its own section** in Metro, PS5, Orbit, Float, Paper and Blades. **Sports** keeps only the Show Sports tab toggle. The **STYLE** capsule replaces SPORTS TAB, and a **live preview** under the capsules follows every setting at once.
- **Windows: always Edge.** `[browser] binary = "auto"` picks Edge, then Chrome, never Brave. A profile Brave made is left alone, and Edge uses `<profile>-edge`. Edge is launched so it keeps the back pill on, and tvdash follows Edge's relaunched process so F12 still closes it.
- **The UI names the real browser** (Edge on Windows, Brave on Linux) in Settings, the Quit dialog and Apps. The pill's reload card links the right `://extensions` page.
- **Back pill: each version loads from its own folder** (`back-pill/<version>` next to the profile), so the browser can't keep running an old copy's background worker after an update.
- **One screen:** tvdash runs on the TV only (or Control Deck on a Steam Deck). `layout = "dual"` loads as TV only, and Dual leaves Settings and first-run setup. Metro's extra ticker outside the video is gone.
- **Fixes:** Paper's Settings › Accounts scrolls inside its frame when weather search results run long. Paper's Quit → confirm works by remote.

## v1.15.1 — 2026-12-11
- **Paper shows content art as-is:** posters, stills and backdrops (Home hero, Library, Browse all, Collections, Movie and Show bands) appear in full colour instead of through the black-on-paper halftone screen. Only the Apps placeholder block keeps the halftone.
- **Paper art is cropped around the picture (`crates/app/src/paper/crop.rs`):** the wide Home hero and Movie / Show bands no longer cut off heads. Each backdrop is cropped for its slot around its detail (edges, skin tones, upper part of the frame); in the bands, the subject is kept out from under the headline. Paper art images also anchor to the top when a slot has to crop further.
- **Metro is dark-only:** it no longer follows the Light / Dark / time-of-day theme (other UIs still do). Its Settings › Display **theme** row is now **accent**, and activating it cycles blue → lime → orange → pink.
- **Fix:** configs that still say `dashboard_ui = "classic"` (written before v1.15.0) load as Metro instead of failing to parse.

## v1.15.0 — 2026-12-10
- **Metro dashboard UI replaces Classic (`crates/app/ui/metro/`, `DashboardUi::Metro`):**
  - A new flat, typographic dashboard: a panorama of pages under a pivot header (home, apps, information, library, collections, sports, settings), Open Sans throughout, an accent colour from the Theme row, and an accent-wipe startup animation.
  - Home with live tiles (up next, weather, sports, information); Library, Browse all, Movie, Show, Collections and Collection pages; a Sports scoreboard and competitions list; Settings with a quit confirmation band.
  - Classic's UI files and dead code are gone; configs that ask for Classic open Metro.
- **Metro polish:**
  - The mouse wheel scrolls every Metro page, and focus scrolls lists so the focused row stays in view (Browse, Show, Movie, Collections, Collection, Sports, Settings › Accounts).
  - Movie pages open on **overview**. The Show page dims its backdrop for readable text and shows the focused episode's thumbnail, title and summary on the left.
  - Fixed layouts that spread or drifted out of view: Browse header, Collections grid, Collection info, Movie overview, Sports scoreboard (day nav, league filter and score columns), Settings rows whose focus outline was cut off.
  - **Settings › Accounts:** edit each account's key in place, plus **weather** rows to switch °C / °F and search for your location.
- Paper is in the dashboard picker alongside Metro, Blades, PS5, Orbit and Float; it follows Float in the Settings cycle.

## v1.14.0 — 2026-12-10
- **Paper Dashboard UI (`ui-paper` enabled by default alongside Classic, PS5, Orbit, Float, and Deck):**
  - Newsprint aesthetic: warm paper (`#EEE9DF`), black ink (`#141414`), one red (`#D7262B`), bundled Oswald and Roboto Mono fonts, sideways weekday printed down the left edge, 250 px header clock with red short date (`DEC 10`), square-marker menu, and ruled ink grid.
  - Pre-rendered black-on-paper halftone renderer (`crates/app/src/paper/halftone.rs`) for posters, stills, and art bands with zero per-frame work.
  - Full screen set (`crates/app/ui/paper/`): Home (`PaperCombo`), Apps (with black-ink app logos), Information (8-hour weather strip, 10-segment Leaf bar, 5-day forecast, red advisory), Library (Movies default, TV Series, Browse all A–Z), Movie, Show, Collections (3-poster stack with Plex poster in front), Collection (year gutter + `···` order/filter overlay), Sports (3-column Scoreboard + Competitions), Search, Settings + Quit confirmation, and P2 → P1 startup animation.

## v1.13.0 — 2026-12-09
- **Team logos in the ticker (`crates/app/src/ticker.rs`, `bridge/ticker.rs`, `shared/ticker_bar.slint`, `extras/back-pill/pill.js`):**
  - Scores show each team's ESPN logo (`SportsScoreboard.AwayLogoUrl` / `HomeLogoUrl`) on a light gray disc, then its score, instead of made-up initials. Every league has logos, college and soccer included.
  - Over Plex, logos come through the Sports scoreboard's logo cache; a team shows its initials until its logo loads, and the logo appears from the next loop. Over streaming apps the pill loads them from ESPN and falls back to the initials if a logo won't load.
- **Fix: full screen on YouTube (`extras/back-pill/guard.js`):** the ticker's full-screen guard made YouTube's full-screen button do nothing; `www.youtube.com` and `m.youtube.com` are now skipped. (If full screen still fails, check `brave://extensions` for a second, older copy of the extension loaded from `/usr/share/tvdash/back-pill` and remove it.)

## v1.12.0 — 2026-12-09
- **News & sports ticker (`crates/app/src/ticker.rs`, `crates/events/src/ticker.rs`, `[ticker]`):**
  - A floating bar 12 px above the bottom while you watch full screen: live scores (every live game, then finals for 30 minutes; delayed and suspended games marked) mixed with headlines from News, Kansas City, Your topics, Sports, Entertainment and Tech. Times are Central Time; a CT clock sits at the right.
  - **Over Plex** (`shared/ticker_bar.slint`, `TickerState`): mpv subtitles move up while it shows. **Over streaming apps** (back pill, `GET/POST /ticker`): new `guard.js` keeps sites' own full-screen mode from covering it; extension version 1.3.
  - The pill notices when Brave is still running an old copy of the extension's background worker after an update (it asks `worker.js` for its version) and shows a card saying how to reload the extension.
  - Hide or show it for the current video from the HUD's **Ticker** tile, the pill's **Ticker** button, **F8** (`[ticker] key`), or `tvdash --ticker toggle|show|hide|status`. It comes back for the next video unless the same series carries on within 15 minutes.
  - Polls only while something it covers is playing; `lead_leagues` (college football and men's college basketball) go first when not every game fits in one loop.
- **Settings › Sports & ticker (`shared/ticker_settings.slint`, `bridge/ticker.rs`):**
  - The Sports section is now **Sports & ticker** in Classic, Orbit, Float and PS5: seven source bubbles with live counts, a panel with the focused source's newest headlines, and capsules for **Show over**, **Skip in** (pick streaming sites), **Headlines from**, **Speed** and the **Sports tab**. Changes save at once.
- **Removed:** sports follows and sports alerts (Scoreboard's Conferences / Teams filters, Next Game on Home, the pill's alert card).

## v1.11.5 — 2026-12-08
- **Float UI polish (`crates/app/ui/float/home.slint`, `collections.slint`, `show.slint`, `panel.slint`, `theme.slint`):**
  - Progress bars on Up Next tiles, Collections and Show episode rows now fill from the left edge instead of growing out from the centre.
  - Quick / detail panel is more transparent (fill ~55% instead of ~92%) so the frosted backdrop shows through.
  - Quick / detail panel moved 30 px right (x 1280) for a 50 px right margin and more room beside the Up Next tiles.

## v1.11.4 — 2026-12-08
- **Release Rebuild:**
  - Version bump to `1.11.4` to rebuild the Fedora `.rpm` package for deployment.

## v1.11.3 — 2026-12-08
- **Control Deck Layout & Dashboard UI Switchers (`crates/app/ui/deck/settings.slint`, `bridge/display.rs`, `callbacks.rs`, `tv/dashboard_picker.slint`, `tv_nav.rs`):**
  - Added **Layout** (`AUTO | DUAL | TV | DECK`) and **TV Dashboard UI** (`Classic | PS5 | Orbit | Float`) controls to `01 · DISPLAY` in Control Deck Settings; picking a TV Dashboard UI also switches `Layout` to `TV` so the change takes effect immediately.
  - Added **Control Deck** to the Dashboard UI selector (`Display.dashboard-choices`) when running on a Steam Deck (`is_steam_deck`), so you can switch back to Control Deck from Classic, PS5, Orbit, or Float Settings.

## v1.11.2 — 2026-12-07
- **Control Deck Default Feature (`crates/app/Cargo.toml`):**
  - Enabled `ui-deck` in `default` features (`classic`, `ps5`, `orbit`, `float`, `deck`) so default and RPM builds include `DeckShell` instead of the blank stub when switching to Control Deck on Steam Deck.

## v1.11.1 — 2026-12-06
- **Float Startup Intro (`ui/float/intro.slint`, `ui/float/shell.slint`, `intro.rs`):**
  - Replaced the Now Bar startup intro with **Tab parade**: `FLOAT` wordmark letters rise one by one while one dot per nav tab pulses in sequence during `logo`/`hold`, then on `reveal` the dots drop to the nav bar, stretch into tabs sized from `FloatNav`'s labels and fonts, fill the frost capsule, and fade in the labels (`logo_len`: 2200 ms, `reveal_len`: 1700 ms).

## v1.11.0 — 2026-12-06
- **Steam Deck Control Deck Layout (`ui-deck`, `tvdash-core`, `layout.rs`, `deck_nav.rs`, `bridge/deck.rs`, `ui/deck/*`):**
  - Added `Layout::Deck`, `LayoutSetting::Deck`, `DeckUnplugged` (`pause` / `play_on_deck`), `DmiInfo` (`is_steam_deck`), and `decide_layout` (`--layout deck`, `[display] deck_ui_output`, `deck_content_output`, `deck_unplugged`).
  - Added the **Control Deck** 1280×800 hardware-panel UI behind `ui-deck` (Home with LCD readouts & Leaf `SegmentBattery`, Library Movies/TV/Collections, Movie/Show/Collection cream insert cards, Apps radio presets, Sports green stadium board, Settings owner's-manual card + Screens & Face pickers, and Ignition startup animation).
- **Car dash Screensaver (`car_dash.rs`, `ui/shared/car_dash.slint`, `clock_face_picker.slint`):**
  - Added **Car dash** (`car-dash`) as the fifth screensaver face across TV UIs (Up Next / Clock left gauge + Leaf battery right gauge + warning lights, night/day themes) and as the Control Deck screensaver during monitor playback.

## v1.10.1 — 2026-12-04
- **Leaf charging alerts fixed (`leaf.rs`, `bridge/info.rs`):**
  - Fixed the **charge done** toast often not showing: alerts are now checked on every 30 s tick as well as every My-Dashboard poll, and tracked in `AlertTracker` (`UiState`) instead of being read back from `InfoState.leaf-state`, so a stop time crossed between polls is still announced. Each alert fires once per session.
  - Added a **5-minute warning** toast (`Leaf almost done · stops in 5 m at 12:10 AM`, 30 s).
  - New toast text: `Leaf charging · stops at 12:10 AM` (was `Leaf · Leaf stop …`), `Leaf reached 85% · turn the charger off`, and `Leaf charge cancelled` (was `Leaf unplugged · —`; tvdash can't detect unplugging, only a session removed before its stop time). "Done" isn't announced for a charge that ended more than 10 min before tvdash saw it.
- **Leaf alert emails (`[email]`, `tvdash-widgets::email`, `Command::SendEmail`):**
  - The 5-minute warning and charge-done alerts can also be emailed over SMTP + STARTTLS (`lettre`, rustls/aws-lc-rs). Off until `username`, `password` and `to` are set; a failed send shows a toast. Gmail example:
    ```toml
    [email]
    smtp_host = "smtp.gmail.com"
    smtp_port = 587
    username = "you@gmail.com"     # the Gmail account
    password = "abcd efgh ijkl mnop"  # Google app password (needs 2-Step Verification)
    from = ""                       # empty = username
    to = "you@proton.me"
    leaf_alerts = true
    ```
  - Added `tvdash --email-test`: sends one test email with the `[email]` settings, prints the result (or the SMTP error), and exits; tvdash doesn't need to be running.

## v1.10.0 — 2026-12-04
- **Float Dashboard UI (`ui-float`, `tvdash-core`, `float/frost.rs`, `ui/float/*`, `tv_nav.rs`):**
  - Added **Float** (`dashboard_ui = "float"`, `Panels · Now Bar · pill nav`) to default features (`classic`, `ps5`, `orbit`, `float`), Settings › Display preview cards, Dashboard picker, and first-run setup, with bundled OFL **Manrope** font (`assets/fonts/Manrope.ttf`).
  - Added pre-blurred backdrop frost pipeline (`FloatFrost` global + `frost.rs` 240×135 blur cache) behind `FloatPanel` and the centred bottom `FloatNav` pill bar.
  - Built all Float screens: **Home** (hero + progress bar + Up Next + Quick Panel), **Apps** (4×2 grid + A–Z panel), **Information** (weather, 8h/5d, NWS advisory, Leaf charging), **Library** (Movies/TV Series + Browse all + index bar + Show & Movie pages), **Collections** (2×2 mosaics + decade/A–Z grouping), **Sports** (Scoreboard + Competitions), **Settings** (two-pane + grouped frost cards + Quit dialog), and **Startup Intro** (`nowbar` capsule morphing to bottom nav).
- **Leaf Charging Toasts (`bridge/info.rs`):**
  - Added state-transition toast notifications across all UIs when the Nissan Leaf starts charging (`idle → charging`), finishes charging (`charging → done`), or is unplugged (`charging → idle`).

## v1.9.1 — 2026-12-04
- **PS5 Home app row layout (`ui/ps5/home.slint`, `ui/ps5/row_tile.slint`):**
  - Fixed row tile `x` positioning so all tiles shift smoothly around whichever tile is focused (`16px` between unfocused tiles, `36px` on each side of the expanded `216px` focused tile), eliminating the gap after **What's On** and tile overlap when an app tile is focused.

## v1.9.0 — 2026-12-04
- **Blades off in default builds (`crates/app/Cargo.toml`):**
  - Switched `ui-blades` off in default features (`default = ["ui-classic", "ui-ps5", "ui-orbit"]`; code kept behind `--features ui-blades`).
- **Information section & Leaf charging (`tvdash-core`, `tvdash-widgets`, `leaf.rs`, `bridge/info.rs`, `ui/{orbit,tv,ps5}/info.slint`, `ui/shared/clock_screensaver.slint`):**
  - Added top-level **Information** tab/page after Apps (**Info** in Classic, with 48 px `TabBar`) in **Orbit**, **Classic**, and **PS5** using the Twin dials layout: current weather, 8-hour forecast with precipitation rings/bars, 5-day forecast, NWS advisory, and read-only Nissan Leaf charging progress polled from My-Dashboard (`[my_dashboard] url`, 60 s poll + 30 s tick + Diagnostics row).
  - Added the **Information** card on Home in Orbit, Classic (replacing the Clock tile, no time/temp), and PS5, plus Leaf charging status on the screensaver info strip.
  - Removed **Next Game** from Home in all UIs (**Just Added** fills the slot).
  - Removed the in-app **Software update** card (`updater.rs`, `SelfUpdate`, `[general] repo_dir`).

## v1.8.0 — 2026-12-02
- **Orbit Library · Spotlight (`ui/orbit/library.slint`, `ui/orbit/controls.slint`, `state.slint`, `orbit/library_rail.rs`, `bridge/library.rs`, `tv_nav.rs`):**
  - Replaced the Orbit Library 2C shelf rail, 3 × 2 grid, and detail card with the **Spotlight** landing: top shelf chips (**Continue Watching · Recently Added/Start Watching · Recently Released**), a 440 px round spotlight poster with fixed-height details, info chips, and action buttons (**Resume/Play · From start · Movie page** / **Show page**), and a centred bottom bubble row (up to 6 items).
  - Updated zone navigation (`sub-tabs ↔ shelf chips ↔ buttons ↔ bubble row`), `Back` order, hover/click focus, immediate spotlight text/poster updates on bubble focus, and remembered shelf/item per tab.

## v1.7.0 — 2026-12-02
- **In-app Self-Update & Source Build (`updater.rs`, `config.rs`, `state.slint`, `ui/{tv,v3,orbit,ps5}/settings.slint`, `packaging/windows/install.ps1`):**
  - Added a **Software update** card to **Settings › What's new** in **Classic**, **Blades**, **Orbit**, and **PS5** with **Check** (`git fetch` + commits behind) and **Build & update** (`git pull --ff-only` → `cargo build --release -j 2` → OS-specific install & relaunch for **Windows**, **Fedora**, and **Ubuntu/Debian**).
  - Added `[general] repo_dir` (optional; falls back to the workspace root and common checkout paths) and `-Relaunch` to `packaging/windows/install.ps1`.

## v1.6.3 — 2026-12-02
- **Player HUD Audio & Subtitles picker (`ui/tv/player_hud.slint`, `crates/player/src/mpv.rs`, `libmpv.rs`, `controller.rs`):**
  - Added an Audio and Subtitles track picker popover to the player HUD for switching audio and subtitle tracks during playback.

## v1.6.2 — 2026-12-02
- **PS5 Library landing hero buttons (`ui/ps5/library.slint`):**
  - Fixed **Play**, **From start** (Movies), and **Show page** (TV Series) in the Library landing hero box by wiring them to `LibraryLanding.focus.rating-key` (`Library.play-key` / `Library.open-show`) instead of the empty `Library.detail`.

## v1.6.1 — 2026-12-02
- **PS5 UI bug fixes (`ui/ps5/home.slint`, `ui/ps5/settings.slint`):**
  - Added spacing after the PS5 Home What's On tile so it doesn't crowd the first app tile to its right.
  - Added **Quit tvdash** (with two-click confirmation) to the PS5 Settings left rail.

## v1.6.0 — 2026-12-02
- **PS5 Movie page (`ui/ps5/movie.slint`, `shell.slint`, `tv_nav.rs`, `callbacks.rs`, `bridge/movie.rs`):**
  - Added `PsMovie` (Concept E · Poster hub): 2:3 poster with progress bar, kicker/title/chips/3-line summary on the backdrop, Play · From start · Trailer + `play-meta`, collection ring pill, and `Cast & crew` (8 across) / `Extras` (5 across) switch with vertical scrolling. Removed the four PS5 exceptions so OK on a movie in Library, Browse all, Collections, Search, and Watching now opens the Movie page.
- **PS5 Show page (`ui/ps5/show.slint`, `tv_nav.rs`):**
  - Redrew `PsShow` in the Library look: **Hub** (translucent glass hero, Seasons/Extras switch, 6-across season squares with `All N seasons` picker, cue pill) and **Episodes** (glass hero following `focused-episode`, season switch, 6-across landscape episode cards with `UP NEXT`, watched ticks, progress, and Continue to Season N card).
- **PS5 Startup Animation (`src/ps5/intro_frame.rs`, `src/intro.rs`, `ui/ps5/intro.slint`):**
  - Implemented the **Line-to-tile** startup animation with radial glow strip, wordmark, and line-to-square art morph.
- **PS5 & Orbit UI polish (`ui/ps5/`, `ui/orbit/home.slint`, `tv_nav.rs`):**
  - Reactivated `ui-ps5` in default builds, added yellow (`PsTheme.highlight`) focus/hover highlights across Home, Apps, Collections, Collection detail, Library, Sports, Movie, and Show, fixed progress bar left-alignment, put `Movies` before `TV Series` in Library, and removed the unused `···` / `⋯` Home hero button in Orbit and PS5.

## v1.5.1 — 2026-12-01
- **First-run setup is off for now (`src/setup/mod.rs` `ENABLED`):**
  - Fresh installs go straight to the dashboard, and **Run setup again** is gone from Settings › Display in **Classic**, **Blades**, **Orbit** and **PS5**. The design is being reworked in `docs/new concepts/first-run-setup/`; `tvdash --setup` still opens it for a look.
- **Screensaver clock shows seconds (`clock.rs`, `clock_face.rs`):**
  - All four faces (**Digital**, **Chronograph**, **Split-flap**, **Tape**) show seconds and update every second, whatever `[general] seconds` is set to. The dashboard clocks still follow that setting.

## v1.5.0 — 2026-11-30
- **First-run setup: scan, then walk (`src/setup/`, `ui/setup/`):**
  - A fresh install opens setup instead of the dashboard. tvdash first checks screens, mpv and the browser, Plex (signed in, or a server found on the network), the F12 remote key, your location (guessed from the time zone) and the extras, then walks you only through the steps that need you. **Pick your dashboard** (Classic, Blades or Orbit, plus the screensaver clock face) is always the last step, and finishing plays that dashboard's startup animation.
  - Steps: **Screens** (layout and which output is the TV), **Players**, **Plex** (code for plex.tv/link with a QR code), **Remote** (adds the GNOME F12 shortcut on Linux, then a key test), **Location** (confirm the guess with live weather, or type a ZIP code), **Units and clock**, plus info-only **Streaming apps** and **Extras** pages. Streaming sign-ins still happen the first time you open each app.
  - Every step except the last has **Do this later**; skipped steps show in amber on Settings › Display › **Run setup again**, which reopens setup in every UI. `tvdash --setup` shows it for one run.
  - Installs that were already signed in to Plex never see it (`[setup] done` is set quietly). The screensaver, sports alert cards and weather cards wait until setup finishes.
- **Windows: Edge first (`crates/player/src/browser.rs`):**
  - `[browser] binary = "auto"` now picks **Edge** (always installed; PlayReady allows 4K where the service does), then Brave, then Chrome. A tvdash profile Brave already uses stays on Brave, so existing sign-ins carry over. Edge is never started in kiosk mode, which would sign you out of every app.
- **Windows: F12 brings you back (`src/hotkey.rs`):**
  - tvdash registers F12 as a global hotkey that does what `tvdash --home` does, so a remote's Back key mapped to F12 works without extra setup.

## v1.4.1 — 2026-11-30
- **Orbit Settings parity (`ui/orbit/settings.slint`):**
  - **Display:** Added **Theme**, **Sleep warning**, and **Weather location** (search + result picker), plus dynamic scroll height per tab.
  - **Sites:** Added the full `Accounts.sites` list with `↑` / `↓` reorder, `Hide`/`Show`, and `Edit`.
  - **Sports:** Added the **Sports** left-rail tab (matching `tv_nav`'s 7-item rail) with **Starting soon**, **Final score**, **Alerts during video**, **Show Sports tab**, **Starred games** (`Unstar`), and **Followed teams**.
  - **Server, Diagnostics & What's new:** Added `Scan all`, full metrics summary, **Libraries**, **Activity** (`Stop`), **Services** health + **Files** paths, and `Dash.changelog` entries.
- **Blades Sites (`ui/v3/settings.slint`):**
  - Added `↑` / `↓` reorder buttons to each site row.

## v1.4.0 — 2026-11-30
- **Windows build (`docs/windows.md`, `packaging/windows/`):**
  - tvdash compiles, runs and installs on Windows 10/11: per-user `install.ps1` with Start menu entry, and `bundle.ps1`, which packs a USB-ready folder (`dist\tvdash-<version>-windows-x64\`) that runs in place or installs with `Install.cmd`.
  - Orbit symbol icons are drawn as SVG so they show on Windows.
- **Settings: show or hide the Sports tab (`[sports] show_tab`, off by default):**
  - When off, the Sports tab leaves the nav bar in **Classic**, **Blades**, **Orbit** and **PS5**, ‹ › skip it, and Home's Next game card is hidden. The toggle is under Settings › Sports (Classic, Blades, PS5) and Settings › Display (Orbit). Sports alerts keep their own settings.
- **Library: Movies first in Blades and Classic:**
  - The Library landing lists **Movies** before **TV Series**, as in Orbit, so Movies is the first, selected tab. PS5 is unchanged.
- **Orbit clock badge:**
  - A blue accent ring around the top-right clock keeps it visible on dark backdrops.

## v1.3.0 — 2026-11-29
- **Dual-screen TV idle suggestions (`ui/dual/tv_idle.slint`, `ui/tv.slint`, `idle_suggestions.rs`, `plex.rs`):**
  - Replaced the plain two-screen TV idle screen with `TvIdle` (1440p, display-only): 12 h clock + date/weather + hint header, a 6-slot deduplicated content suggestions row (`Up next` with accent ring, `Finish the season`, `Added this week`, `Popular here`, `Continue`, `New episode`), and an 8-app A–Z row with 24 h recent accent borders.
  - Added `PlexClient::recently_added_watched_episodes`, `Command::LoadIdleSuggestions`, and automatic refresh on dual-mode activation, playback/browser end, 15 min idle, poster/logo/weather/recent updates, plus per-minute burn-in drift.

## v1.2.0 — 2026-11-29
- **Clock screensaver (`ui/shared/clock/`, `clock_screensaver.slint`, `clock_face.rs`):**
  - Replaced the poster-wall screensaver (`TvAmbient` and `V3Ambient`) across **Classic**, **Blades**, **Orbit**, and **PS5** with SmartClock's Instrument-styled idle screen: selected clock face (`Digital`, `Chronograph`, `Split-flap`, `Tape`), date/week/zone header, weather + sleep timer info strip, 24 h day timeline with night-mode band and sleep-timer marker, per-minute burn-in drift, 2 s night-mode dimming, and restyled **Up Next** card.
- **Settings › Display › Screensaver clock (`clock_face_picker.slint`, `ui/*/settings.slint`, `tv_nav.rs`):**
  - Added **Screensaver clock** (shared 4-face live preview picker) and **Preview screensaver** rows in **Classic**, **Blades**, **Orbit**, and **PS5**, persisted under `[screensaver] clock_face` / `night_dim`.
- **Clean-up (`bridge/ambient.rs`, `Cargo.toml`):**
  - Removed the poster-wall renderer, library footer, old `ambient.slint` components, and the `tiny-skia` dependency.

## v1.1.2 — 2026-11-29
- **Hide Quick Switch (`ui/*/apps.slint`, `ui/*/settings.slint`, `tv_nav.rs`):**
  - Hid Quick Switch from Apps and Settings › Display across **Classic**, **Blades**, and **Orbit** (and updated `tv_nav.rs` focus rects/activation) while keeping **Last played**.

## v1.1.1 — 2026-11-28
- **Dual-screen playback stutter fix (`video.rs`, `tv_nav.rs`):**
  - Scoped `video::install`'s per-frame `request_redraw()` to `TvWindow` only in `dual` mode (and `LaptopWindow` only in `tv` mode), stopping `LaptopWindow` from VSync-blocking the UI thread on every video frame.

## v1.1.0 — 2026-11-27
- **2-screen (`dual`) mode (`main.rs`, `displays.rs`, `tv_nav.rs`, `ui/tv/settings.slint`, `ui/v3/settings.slint`, `ui/orbit/settings.slint`):**
  - Re-enabled `Automatic`, `Dual screen`, and `TV only` layout switching at startup, on display hotplug, and in Settings › Display across **Classic**, **Blades**, and **Orbit**.
  - In `dual` mode, the active dashboard UI runs on the laptop display while `TvWindow` (and streaming sites) play on the 2nd display.
- **Shared floating player dock (`ui/shared/dual_player_bar.slint`, `ui/laptop.slint`, `ui/tv/shell.slint`):**
  - Added a centered floating player control bar across **Classic**, **Blades**, **Orbit**, and **PS5** when playing in `dual` mode (or minimized video), with a scrubbable progress bar, `-10s`, `Play/Pause`, `+30s`, `Stop`, `Sub`, `Audio`, `Sleep`, `Next`, and `Restart`.

## v1.0.2 — 2026-11-27
- **Orbit Library landing: Shelf rail (`ui/orbit/library.slint`, `ui/orbit/controls.slint`, `orbit/library_rail.rs`, `bridge/library.rs`, `tv_nav.rs`):**
  - Replaced the hero/curve/dial Library landing in Orbit with the 3-column **Shelf rail → 3 × 2 poster grid → Detail card** layout (Concept 2C).
  - **Movies:** `Continue Watching`, `Recently Added`, `Recently Released`. **TV Series:** `Continue Watching` (one tile per show, segmented season rings when in `finish_season`), `Start Watching` (1–6 badges), `Recently Released`.
  - Added zone navigation (`rail ↔ grid ↔ card`), empty-shelf dimming/skipping, session-remembered shelf/cell per tab, and hover/click support. Classic, Blades, and PS5 Library landings remain unchanged.

## v1.0.1 — 2026-11-27
- **Classic Settings & Quick Switch polish (`ui/tv/settings.slint`, `ui/tv/shell.slint`, `tv_nav.rs`):**
  - Reformatted **Classic › Settings › Display** into a two-column grouped layout (`Appearance`, `Preferences`, `Weather location`, `Actions`), fixing the `tvdash <version>` overlap with `Quick switch`, weather search result collisions, and truncated labels.
  - Reformatted **Classic › Settings › Sites** into a 2-column card grid inside a full-width clipped viewport with D-pad/wheel scroll support so focus outlines and the 8th+ row never clip.
  - Shifted `TabBar` to `240px` on `quick_switch_picker` so `← Back` no longer overlaps `Home`.
- **Classic & Blades Apps (`ui/tv/apps.slint`, `ui/v3/apps.slint`, `tv_nav.rs`):**
  - Added **Last played** and **Quick Switch** (`Automatic` / `Custom`, `1–4` slot pills with brand badges, and **`Adjust in Settings ›`**) to **Classic Apps** (4-column grid + right sidebar) and **Blades Apps** (compact top strip above the 4-column grid).

## v1.0.0 — 2026-11-27
- **v1.0.0 release (`development`):**
  - Orbit Apps center logo (`220 × 84 px`), left-hand **Quick Switch** summary + **`Adjust in Settings ›`** link, and right-hand **Last played** app card (`ui/orbit/apps.slint`, `state.slint`, `bridge/home.rs`, `tv_nav.rs`).
  - Roadmap cleanup (`docs/status.md`): dropped HDMI-CEC and v4 ideas; **Skip intro** and **Sports alerts redesign** queued next.

## v0.1.83 — 2026-11-27
- **Orbit Apps & Quick Switch (`ui/orbit/apps.slint`, `tv_nav.rs`):**
  - Replaced the center dial text name with the focused app's centered logo (`220 × 84 px` with vertical padding, falling back to text only when `has-logo` is false) while keeping the **`OK · Open`** launch button.
  - Added the **Quick Switch** summary (`Automatic` / `Custom` + up to 4 active slots) and an **`Adjust in Settings ›`** pill in the blank left-hand area, reachable via `←` from the clock face or by click.
- **Docs (`docs/status.md`):**
  - Dropped HDMI-CEC and v4 ideas (Ollama, watch stats, Home Assistant, cross-service watchlist) from scope; noted **Skip intro** and **Sports alerts redesign** under **Next**.

## v0.1.82 — 2026-11-26
- **Orbit Library landing** (`ui/orbit/library.slint`):
  - The hero description sits in a glass box, and the time-left line above the title is hidden when it repeats the Play label (part-watched movies).
  - **Recently added** (and the other dial section titles) is now an accent-blue glass pill like **Continue watching**, which now lines up with the first row below it.

## v0.1.81 — 2026-11-26
- **Orbit Library landing** (`ui/orbit/library.slint`):
  - Library landing **Continue watching** / **Finish the season** rows now sit on glass pills running to the right edge, like Home's Up next rows.

## v0.1.80 — 2026-11-26
- **Orbit Library & Home polish** (`ui/orbit/library.slint`, `ui/orbit/shell.slint`):
  - The **Continue watching** / **Finish the season** label is now accent blue in a glass pill, so bright backdrop art can't wash it out.
  - Centred the ✦ and ☾ glyphs in the Screensaver and Sleep circles, and added **Screensaver** / **Sleep timer** hover labels.

## v0.1.79 — 2026-11-26
- **Movie page (`movie-page`):**
  - Added `PlexClient::movie_detail` (`/library/metadata/{key}`) with cast, crew (directors & writers, max 3), genres, content/audience rating, resolution/HDR/audio badges, collection tags, and `PlexClient::scrobble` (`/:/scrobble` / `/:/unscrobble`).
  - Added `crates/app/src/movie.rs` (`play_label` with live 1-minute "ends at" countdown and collection link builder), extended `Command::PlayExtra` to movie extras, and re-fetched movie details when returning from playback.
  - Added shared `MoviePageState`, `PersonData`, and `ExtraData` in `ui/state.slint` with `bridge/movie.rs` (persistent `VecModel`s, transcoded person photos with hashed-tint initials fallback).
  - Replaced OK-on-a-movie direct playback with `Library.open-movie` across Library, Browse all, Collection page, Search, and Watching now (Home What's On & Up Next unchanged; PS5 falls back to direct playback).
  - Built the **Movie page** in **Orbit** (`ui/orbit/movie.slint`, including `···` watched toggle), **Classic** (`ui/tv/movie.slint`, with scrolled state & sticky bar), and **Blades** (`ui/v3/movie.slint`, with left/right strips & segmented collection bar).
  - **Live-check fixes:** Movie and Show titles in all three UIs now shrink to fit (then wrap to two lines) instead of eliding, via a shared `FitTitle` (`ui/shared/fit_title.slint`); Classic backdrop scrims fade to the page colour instead of transparent black (no grey band on light themes); Blades shows the backdrop as a framed 16:9 card with **From start** / **Trailer** in the Cast & crew / Extras row; Orbit's play disc and progress rings are centred (also fixes the play disc on Home, Library and Show); a director who also wrote is one crew entry.
- **Quick switch picker:** Centred the **Automatic** card text and compacted the 5-column app grid so three rows clear the footer hint (`ui/shared/quick_switch_picker.slint`, `tv_nav.rs`).

## v0.1.78 — 2026-11-25
- **Quick switch (`feature/feature-pack-1`):**
  - Added `[tv] quick_switch` and `[tv] quick_switch_key` (`F9`) in `config.toml`, `GET/POST /quick` in the pill HTTP endpoint, a **Switch** button + full-screen Quick switch overlay in `extras/back-pill/`, and **Settings › Display › Quick switch** with a shared `QuickSwitchPicker` (Automatic 4 most recent, or Custom 1–4, excluding Google Meet).
- **Up Next at credits & shared Up Next card (`feature/feature-pack-1`):**
  - Read Plex `credits` markers (`includeMarkers=1`) and surface a shared `NextEpisodeCard` (`ui/shared/up_next_card.slint`, mounted once in `laptop.slint`) with a 10 s countdown, **Play now**, and **Watch credits**, replacing the per-UI modals in Classic and Blades and fixing the invisible Up Next prompt in Orbit.
- **Severe-weather alerts (`feature/feature-pack-1`):**
  - Polled NWS active alerts (`crates/widgets/src/nws.rs`, `[weather_alerts]`) for the saved location: full-screen **WeatherWarning** takeover + playback pause + persistent **WeatherBanner**, **WeatherCard** in the sports alert slot (with priority over sports alerts), Back pill `/weather` takeover & card over streaming apps, advisory line on Classic/Blades Home, and `--weather-test takeover|card|advisory|clear`.
- **Trailers & extras on the Show page (`feature/feature-pack-1`):**
  - Loaded Plex show extras (`/library/metadata/{key}/extras`) in the background, added a **Trailer** button and **Extras** tab on `ShowPageState` across Classic, Blades, and Orbit, and played extras via `Command::PlayExtra` without resume points or Up Next/sleep triggers.

## v0.1.77 — 2026-11-25
- **Orbit Library landing focus fix** (`crates/app/ui/state.slint`, `crates/app/ui/orbit/library.slint`, `crates/app/src/bridge/library.rs`):
  - Fixed the Orbit Library landing Play button, time-remaining label, progress ring, and `"Show page"` pill to follow the hovered/focused item in `LibraryLanding.focus` instead of staying pinned to `shelf1[0]`.

## v0.1.76 — 2026-11-25
- **Efficiency & parity, phase 1** (`Cargo.toml`, `crates/app/Cargo.toml`, `crates/app/build.rs`, `crates/app/src/bridge/`, `crates/app/src/callbacks.rs`, `crates/app/src/tv_nav.rs`, `crates/app/ui/`):
  - **Smaller release binary:** Added `[profile.release] strip = "symbols"`, cutting the release binary from ~100 MB to ~70 MB and the RPM from ~21.2 MB to ~18.0 MB.
  - **Faster idle & refreshes:** Reduced the Classic and Blades screensaver poster-wall drift from 30 fps (`33ms` / `0.4px`) to 15 fps (`66ms` / `0.8px`), cached decoded bundled league logos in a thread-local `OnceCell` (and matched `espn-championship` in Sports › Competitions), and skipped unchanged empty `NowPlaying` session refreshes.
  - **Screensaver & Settings focus fixes:** Fixed the Screensaver quick button so it starts ambient and sets `TvUi.ambient = true`, and updated `open_settings_display_focused_on_picker` to focus the Dashboard UI row per UI.
  - **UI Cargo features:** Added `ui-classic`, `ui-blades`, `ui-ps5`, and `ui-orbit` features with `@shell-*` library paths and stubs for single-UI dev builds; excluded `ui-ps5` from `default` features while its design is reworked (with fallback at startup without modifying `config.toml`).

## v0.1.75 — 2026-11-25
- **Orbit Ring ripple startup animation** (`crates/app/src/orbit/intro_frame.rs`, `crates/app/src/intro.rs`, `crates/app/ui/orbit/intro.slint`, `orbit/shell.slint`, `orbit/home.slint`, `shared/intro.slint`):
  - Replaced the Play-ring iris and clock blink in Orbit with the Ring ripple animation (up to 4 pulsing accent rings every 0.6 s, continuing through hold, traveller ring settling onto the 144 px clock badge with echo ripple, and staggered `IntroRise` entry on Home).
- **Orbit polish & bug fixes** (`orbit/shell.slint`, `orbit/library.slint`, `orbit/collection.slint`, `orbit/controls.slint`, `orbit/settings.slint`, `bridge/library.rs`, `tv_nav.rs`):
  - **Home quick circles:** Kept only **Screensaver** (`✦`, wired to `TvAmbient`) and **Sleep** (`☾`) at bottom-left.
  - **Library & Collections:** Removed `All genres` from Library › Browse all and added a `‹ Movies` / `‹ TV Series` back pill; fixed `ensure_collections_loaded` so Collections load directly and aren't cleared by TV shelf refreshes; on Collection detail, removed `Hide watched`, added poster and release-year bubbles per row.
  - **Settings:** Fixed `OrbitRow` `TouchArea` forwarding so **Startup animation › Preview** works, restored **Accounts** editing controls, and removed the **Sports** link.
- **Browse all: rotating 10 by default, load by letter** (`crates/media/src/plex.rs`, `crates/app/src/browse_rotation.rs`, `crates/core/src/state.rs`, `crates/app/src/controller.rs`, `bridge/browse.rs`, `bridge/library.rs`):
  - Removed the 1,000-item `section_items` full-library load and switched **All** to a repeat-free shuffled rotation (`Rotation` persisted in `state.toml`) fetching 10 items concurrently in `A–Z / 0–9` order with numeric-run sorting, while `#` and `A`–`Z` page to Plex's `totalSize` with 300 ms debounce, stale-reply dropping, and per-visit caching.
  - Switched **Start watching** to a weekly-cached `unstarted_random_shows` query.

## v0.1.74 — 2026-11-24
- **Orbit Library landing** (`orbit/library.slint`, `orbit/shell.slint`, `state.slint`, `tv_nav.rs`):
  - Made **Movies** the first pill on the left and the default Library selection (`Library.media-tab = "movies"`).
  - Restored content backdrop art on Library landing (Movies & TV Series, keeping `Browse all`, `Collections`, and `Show` without backdrops), and wired `LibraryLanding.focus-changed` on hover for Continue Watching and the bottom arc dial.
- **Sports › Competitions** (`crates/events/src/lib.rs`):
  - Filtered out matchups whose `StartsAtUtc` is more than 4 hours in the past unless actively in progress or delayed.

## v0.1.73 — 2026-11-24
- **Orbit Collection detail polish** (`orbit/collection.slint`, `bridge/library.rs`, `state.slint`):
  - Padded the `Flickable` viewport (`y: 200`, `width: 1092`, `10px` top row offset) so the first row's focus ring isn't clipped.
  - Moved the watched count (`X of Y watched`) out of the 260 px gold circle into the metadata line below the title, and displayed the collection's poster inside the circle.

## v0.1.72 — 2026-11-24
- **Orbit Home, Subpages & Intro polish** (`orbit/shell.slint`, `orbit/home.slint`, `orbit/intro.slint`, `orbit/settings.slint`, `tv_nav.rs`):
  - Shrunk the Orbit Home clock to `144px` to match subpages, moved Up Next and Just Added / Next Game up (`y: 185` / `y: 640`) for more Apps arc clearance, and restricted content backdrop images to the Home page.
  - Fixed Orbit Settings `Flickable` layout alignment (`y: 0`, `alignment: start`) and focus-ring padding (`12/10 px`) so section headers sit flush and focus rings never clip.
  - Centered `OrbitIntro` vertically and horizontally via a full-screen `VerticalLayout` and fixed the reveal clock-ring flash animation.
  - **Orbit Sports league logos & grey bubbles** (`assets/logos/leagues/`, `bridge/mod.rs`, `orbit/controls.slint`, `orbit/sports.slint`): Added bundled EFL Championship & white Premier League logo overrides (`78%` / `66%` bubble insets), `#3A3F4B` / `#464C59` `OrbitBubble` fills, monogram fallbacks, top bubble padding, and clean `·` separators.
- **Shared `Choose a dashboard` picker across all UIs** (`ui/tv/dashboard_picker.slint`, `ui/v3/`, `ui/ps5/`, `ui/orbit/`, `state.slint`, `callbacks.rs`, `tv_nav.rs`):
  - Replaced the inline Dashboard UI cards in **Blades**, **PS5**, and **Orbit** Settings with `Display.open-dashboard-picker()` opening the unified 4-tile `TvDashboardPicker` page.

## v0.1.71 — 2026-11-24
- **Orbit Dashboard UI (`orbit`)** (`crates/app/ui/orbit/`, `crates/app/src/orbit/`, `crates/app/src/bridge/`):
  - **Orbit: Storm grey background (`#2B313D`):** Replaced Orbit's near-black `#07070A` background with `#2B313D`, updated `muted` to `#9CA3AE`, `accent` to `#8FC1FF`, `row` to `#FFFFFF12` (with `#0B0A12B3` / `#1A202CD9` contrast backing on Home backdrop capsules), lifted glow middle stops, and removed the Orbit theme selector from `OrbitSettings`.
  - **Orbit Library › Browse all (`orbit/letters.rs`, `bridge/browse.rs`, `orbit/browse.slint`):** Added the 9-slot centered letter rail (`All · # · A–Z`, 300 ms debounced grid reload, wheel-stepped), 6-across 190 px `OrbitRing` poster grid (first 10 `A–Z` on `All`, full list per letter/`#`), `TV Series` / `Movies` switch, per-library persisted `Sort` (`A–Z`, `Z–A`, `Recently added`), and `Genre` filter.
  - **Orbit Home, Apps, Library & Collections polish:** Wired progress rings to `OrbitPlay` on Home and Library landing, unified full-brightness dials (`parent.width / 2` centering + subtle hover scale-up without overlap), removed `"More shelves"` and the Home dial label, fixed Sports Competitions/Scoreboard featured card to start on the first `"game"` row, fixed Collection click navigation (`push_show` / `push_collection`), `ORDER` header layout, and `watched_count` from `watched_keys`, mounted `TvPlayerHud` on Orbit full-screen video, and centered `OrbitIntro` vertically.
- **Classic: Choose a dashboard (UI picker)** (`crates/core/src/config.rs`, `crates/app/ui/tv/dashboard_picker.slint`, `crates/app/src/bridge/display.rs`, `crates/app/src/callbacks.rs`, `crates/app/src/tv_nav.rs`):
  - Replaced the Classic `Dashboard UI` toggle with the 4-tile **Choose a dashboard** sub-page (`DashboardUi::ALL`), direct `set_dashboard_ui`, shape previews, `✓ Current` / `OK · Switch to <name>` chips, and toast feedback.

## v0.1.70 — 2026-11-23
- **PS5 Dashboard UI (`ps5`)** (`crates/core/src/config.rs`, `crates/app/src/ps5/`, `crates/app/src/intro.rs`, `crates/app/src/tv_nav.rs`, `crates/app/ui/ps5/`):
  - Added `DashboardUi::Ps5` (`"ps5"`, `PS5 · header tabs · app row`) alongside **Classic** and **Blades** across `Settings › Display` in all UIs, `laptop.slint`, and `sports_alert.slint`.
  - Built the PS5 shell (`Ps5Shell`, `PsTheme`, `PsRowTile`, `PsPillButton`, `PsIconButton`, `PsSegmented`, `PsToggle`, `PsIntro`), header tabs + quick actions, and full page set (`PsHome`, `PsApps`, `PsLibrary`, `PsShow` + `PsSeasonPicker` with §5.1 stacking, `PsSports` + `PsBoxScore` + `PsCompetitions`, `PsCollections` + `PsCollection`, `PsSearch`, and `PsSettings`).

## v0.1.69 — 2026-11-23
- **Scrubbable video timeline** (`v3/player_hud.slint`, `tv/player_hud.slint`, `state.slint`, `callbacks.rs`, `bridge/home.rs`):
  - Added click/drag scrubbing on the playback HUD progress bar in both **Blades** and **Classic**, with a hover/drag scrub thumb, live bar preview, auto-hide timer pause while dragging, and `Dash.seek-fraction` → `Command::SeekTo` on release.

## v0.1.68 — 2026-11-23
- **Classic Home "Just Added" fallback tile** (`tv/home.slint`, `state.slint`, `bridge/home.rs`, `callbacks.rs`, `tv_nav.rs`):
  - When `Next Game` is not visible, the lower-right `486×290` slot on Classic Home now displays a **Just Added** card for the latest episode or movie added (`recently_added`), with poster, kind badge (`EPISODE` / `MOVIE` / `SERIES`), title, subtitle, meta, and OK/click playback.
  - Updated `"WHAT'S ON · …"` label color in `tv/home.slint` to `Theme.text-secondary` for contrast on light themes like Stone.

## v0.1.67 — 2026-11-23
- **Classic MediaTile layout** (`tv/tile.slint`, `tv/library.slint`, `tv_nav.rs`):
  - Updated Classic `MediaTile` to render the poster on top (without a bottom scrim) and the title + year/subtitle below the poster, matching **Blades** across Library Browse all, Collections, Collection detail, and Search.
  - Adjusted Classic Library Browse all card height to `300px` (`316px` row pitch) and fixed `"Browse all · On"` / active letter pill text to use `Theme.on-accent`.

## v0.1.66 — 2026-11-22
- **Blades Home Apps & Quick Actions swap** (`v3/home.slint`, `tv_nav.rs`):
  - Moved the 8-tile **Apps** area (`7` recent-first + `All apps ›`) into the right rail as a **2×4 stack** (`276px` tiles), and moved **Quick actions** (`Search`, `Screensaver`, `Sleep timer`, `Theme`) to a **1×4 bottom bar** (`349px` tiles), with updated D-pad spatial focus rects.
- **Blades Library Continue Watching margin** (`v3/library.slint`):
  - Adjusted `shelf1` (`Continue Watching` / `Finish the Season`) to `350px` cards at `366px` step (`1488px` right edge) so all 4 cards stay inside the `1532px` panel.

## v0.1.65 — 2026-11-22
- **Blades Apps header fix** (`v3/apps.slint`):
  - Added explicit `height: 52px * TvUi.u` to the **Apps** header `HorizontalLayout` so it stays at the top of the panel instead of being pushed to the bottom edge.
- **Classic Apps tile parity** (`tv/home.slint`, `tv/apps.slint`):
  - Removed app names from inside the Classic Home **APPS** tiles and centered the logos (`88% × 66%` wide / `70% × 54%` glyph).
  - Moved app names below each tile on the Classic **Apps** tab (`Theme.text-primary`) and centered the logos inside `328 × 164` tiles.

## v0.1.64 — 2026-11-22
- **Crunchyroll logo sizing**:
  - Cropped `assets/logos/crunchyroll.svg` (`viewBox="20 24 184 42"`) and set `crunchyroll` to `logo_wide = true` (`apps.rs`) so the icon fills tiles cleanly across both Blades and Classic.
- **Classic Home theme alignment** (`tv/home.slint`):
  - Switched Classic Home tiles (`WHAT'S ON`, `Search`, `Screensaver`, `Sleep`, `Theme`, `Clock`, `UP NEXT`, `Next Game`) from poster-hue tinting to `Theme.surface` / `Theme.surface-raised` so **Espresso**, **Aubergine**, **Stone**, and **Mist** match their selected theme palette.
- **Removed Kansas Light** (`ku-light` / `KuLight`):
  - Removed the Kansas Light theme option from Settings, theme cycling, and theme tokens (keeping `#[serde(alias = "ku-light")]` on `ThemeMode::Ku` for existing configs).
- **Blades Library 6-item shelf margin** (`v3/library.slint`):
  - Tuned `V3RankedShelf` (`230px` items, `244px` step) so all 6 ranked items on both TV and Movie landing pages fit cleanly within the `1532px` panel.

## v0.1.63 — 2026-11-22
- **All-app logos & local-only tile icons**:
  - Replaced boxed TMDB provider icons with cropped, transparent, pre-coloured SVGs for **Apple TV**, **Fandango at Home**, **Hulu**, **Netflix**, **Prime Video**, and **YouTube**, plus transparent PNG for **Disney+** (`#0B2E6B`, `logo-wide = true`) in `assets/logos/` and `brand.rs`.
  - Removed TMDB provider logo downloads from `watch.rs` so app tiles always use the bundled SVGs/PNG (or explicit `logo` file overrides in `config.toml`).
- **Collections layout fix** (`v3/collections.slint`, `v3/collection.slint`):
  - Tuned 7-column Collections grid (`190px` tiles, `210px` step) and 3-column Collection Detail grid (`324px` tiles, `344px` step) so cards stay within the Blades panel without spilling over the right edge.
- **Playback HUD "From start" button** (`v3/player_hud.slint`, `tv/player_hud.slint`, `tv_nav.rs`):
  - Added a **From start** control (tile `9`, `Dash.transport("restart")` → `Command::SeekTo(0)`) to both Blades and Classic player HUDs with D-pad navigation.

## v0.1.62 — 2026-11-22
- **App logos & tile sizing** (`brand.rs`, `apps.rs`, `config.rs`, `assets/logos/`):
  - Updated cropped pre-coloured SVGs and tile colours for **YouTube TV** (`#000000` / `#FFFFFF`), **YouTube Music** (`#FF0000` / `#FFFFFF`), **Tubi** (`#7408FF` / `#FFF200`), and **Google Meet** (`#000000` / `#FBBC04`).
  - Added `logo_box` (`"wide"` / `"glyph"`) on `StreamingSite` and `logo-wide` on `AppTile`, applying per-surface box sizing across Blades Home/Apps and Classic Home/Apps.
- **Kansas Light theme** (`theme.slint`, `v3/theme.slint`, `tint.rs`):
  - Replaced the Jayhawk Yellow canvas background with KU Crimson (`#E8000D`) and switched the highlight/accent/focus ring to Jayhawk Yellow (`#FFC82D`, dark `#0B192E` on-accent).
- **Blades Apps hover**:
  - Added hover border highlight and `TvUi.tile-hovered` sync to the **Blades** Apps page (`v3/apps.slint`) and Home Apps bar (`v3/home.slint`).
- **Classic Home polish** (`tv/home.slint`, `tv/tile.slint`):
  - Wrapped the **What's On** status line (`Stopped at …`) and reduced the **Theme** `ValueTile` font size (`value-size: 28px * TvUi.u`) so `"Kansas Dark"` / `"Kansas Light"` fit without eliding.

## v0.1.61 — 2026-11-22
- **Fixed memory growth: image caches are now bounded.**
  - Replaced unbounded `HashMap` image caches with fixed-capacity LRU `ImageCache`s (`image_cache.rs`): backdrops (40), posters (300), sports logos (200, decoded at ≤128×128), and Where to watch posters (120).
  - Added `Command::ForgetImages` so evicted keys are removed from controller `*_requested` sets and re-fetched when needed.
- **Scoreboard layout fix** across **Blades** (`v3/scoreboard_panel.slint`) and **Classic** (`tv/scoreboard_panel.slint`):
  - Replaced zero-height `Rectangle` column wrappers with `VerticalLayout` and switched Blades Scoreboard groups from `ListView` to `Flickable` so card backgrounds, borders, and group sections lay out without overlapping.

## v0.1.60 — 2026-11-22
- **Home & Apps redesign** across **Blades** and **Classic**:
  - Added the top-level **Apps** tab (`Home · Apps · Library · Collections · Sports · Settings`) with a case-insensitive A–Z grid of configured streaming apps (`apps.rs`, `v3/apps.slint`, `tv/apps.slint`).
  - Rebuilt **Home** around the **What's On** hero (`whats_on.rs`), **Up next** 4-card row (`up_next.rs`), **Next Game** card (`next_game.rs`), 4-row Quick Actions, and 8-tile **Apps** bar (7 recent-first via `recent.rs` + `All apps ›`), removing the Home transport bar, Last Played card, and Library quick action.
- **Sports Scoreboard redesign** across **Blades** (3-column cards) and **Classic** (2-column rows):
  - Shared `ScoreboardView` (`scoreboard_view.rs`) with sport-specific box score columns (`1 2 3 4 [OT]`, `1 2 3 [OT] [SO]`, `1st 2nd [OT]`, etc.), period/intermission status (`End 1st`, `Halftime`, `2nd Int`), leader emphasis, rank column, start-time ordering, simplified controls (`‹ date › · Today · filter · Refresh · freshness`), and pill D-pad focus.
  - Fixed per-game **Star** persistence and optimistic UI updates (`sports_watch.rs`, `bridge/mod.rs`), and enabled Home Next Game step 0 for followed/starred games.

## v0.1.59 — 2026-11-21
- Updated **Blades Home** (`v3/home.slint`) to remove Google Meet from the Quick Actions box and expand the **Streaming** grid to **6×2** (`i < 12`) so Crunchyroll and Google Meet appear there.
- Swapped the **Theme** and **Sleep** tile positions in **Classic Home** (`tv/home.slint`) so `Theme` has the wider `356×230` slot for longer theme names like `"Kansas Dark"` and `"Kansas Light"`.
- Updated **Google Meet** tile styling (`brand.rs`, `assets/logos/google-meet.svg`) to yellow (`#FBBC04` → `#F9AB00`) with dark ink (`#1F1F1F`).

## v0.1.58 — 2026-11-21
- Added red tile styling (`#C8102E` → `#A30B24`) and bundled SVG logo (`assets/logos/google-meet.svg`) for **Google Meet** (`brand.rs`).

## v0.1.57 — 2026-11-21
- Updated **Kansas Light** (`ku-light`) to use **Jayhawk Yellow** (`#FFC82D`) background, Signature Gray panels/cards, **KU Blue** Blades navigation strips, and **Crimson** (`#E8000D`) focus/highlights across both Classic (Top Tabs) and Blades; updated **Kansas Dark** (`ku`) with Signature Gray muted text and Jayhawk Yellow warnings.
- Centered **Tiles assemble** and **Blade swoosh** startup intro animations and started the intro timer after `laptop.show()` so the full animation plays cleanly.
- Updated Classic Home to a **2×6 Streaming Services** grid (adding **Crunchyroll** and **Google Meet** with `hold_sleep_timer = true`), moved **Sleep** into the bottom row, and gave **Screensaver** its own `"screensaver"` icon in both Classic and Blades.

## v0.1.56 — 2026-11-21
- Added **Startup Animation** (`[startup] intro = "on" | "off"`, `max_hold_secs = 6`): **Tiles assemble** for Classic/Tile hub and **Blade swoosh** for Blades, with hold progress line, key/click skip, and **Settings › Display** toggle + preview.
- Added **Kansas Light** (`ku-light`) alongside **Kansas Dark** (`ku`), with **KU Blue** navigation blades in Blades, soft KU Blue-tinted cards in Classic, and **KU Crimson** highlights.
- Added remote focus & OK toggling for matchup cards on **Scoreboard** in both Blades and Classic, improved starring responsiveness (`ToggleStar` updates UI immediately), and fixed `☆ Star` pill layout in Blades (`v3/events.slint`).

## v0.1.53 — 2026-11-21
- Added **Sports Alerts** (Starting soon & Final action cards) across tvdash (Home, video HUD, ambient screensaver) and Brave (`extras/back-pill` via `GET/POST /alerts`).
- Added read-only followed teams sync from `dbo.ResultFollows` (with offline cache), local **Starred games** (`sports-starred.json`) with ★ toggles on Scoreboard, **Settings › Sports** sub-tab (in Blades & Classic), Google Meet / `during_video` hold, Diagnostics stale-data warning, and `tvdash --alert-test soon|final` / `tvdash --alerts status`.

## v0.1.52 — 2026-11-21
- Applied the **Kansas** theme to Classic Home tiles (`tint.rs`) and updated both Classic and Blades to use **KU Crimson** (`#E8000D`) as the highlight/focus color.
- Replaced **Midnight** (`#0E1526`) with **Espresso** (`#1B140E`) across Classic and Blades.

## v0.1.51 — 2026-11-21
- Added the **Kansas** (University of Kansas Crimson & Blue) dark theme across both **Classic** and **Blades** (`ThemeMode::Ku`).

## v0.1.50 — 2026-11-21
- Fixed **Library** TV/Movie landing **Continue Watching** staleness: requested up to 30 items from Plex `/hubs/continueWatching/items`, triggered `refresh()` on `LoadLibraryShelves`, and reduced the `LibraryShelves` cache TTL from 30 minutes to 5 minutes.

## v0.1.49 — 2026-11-21
- Added **Sleep timer** across Classic, Blades, and two-screen layouts: Home Quick actions / tile, panel header chip, Player HUD control, Ambient footer, Settings › Display **Sleep warning** (`30 s` / `60 s` / `2 m`), **Still watching?** / **Episode finished** warning card (plus Brave pill-extension overlay), `tvdash --sleep` CLI, `GET/POST /sleep` HTTP endpoint, layout re-exec persistence (`state.json`), and `hold_sleep_timer` support for Google Meet.
- Added **Next ep** transport control to the Player HUD in both Classic and Blades, and added the **Up Next** episode prompt to Blades (`v3/shell.slint`).
- Fixed **Library → Browse all** poster loading for items beyond the first 48, and fixed the `#`/`A–Z` letter filter off-by-one in Blades (`v3/library.slint`).
- Fixed **Blades** Home **Screensaver** activation (`v3/shell.slint`) and added full account status/actions/inline editing to **Settings → Accounts** (`v3/settings.slint`).

## v0.1.48 — 2026-11-21
- Replaced the Home **Settings** tile (Classic & Blades) with **Google Meet** (`https://meet.google.com`).
- Replaced the old dark theme color with **Midnight** (`#0E1526`, default) and added **Aubergine** (`#1A1024`) as a selectable theme option across both Classic and Blades.

## v0.1.47 — 2026-11-20
- Fixed the horizontal gradient band across the Library hero backdrop in Blades (`v3/library.slint`) and Classic (`tv/focus_backdrop.slint`).

## v0.1.46 — 2026-11-20
- Added the **Blades** (`ui/v3/`) dashboard UI option alongside **Classic** (`TvShell`), switchable live under **Settings → Display → Dashboard UI** (`[display] dashboard_ui = "classic" | "blades"`), with bundled `Nunito Sans` font and Dark/Stone/Mist + Night Mode support.
- Updated **Library → Browse all** (in both Classic and Blades) to return only the first 10 A–Z titles on `"All"` with a status summary, and load the full per-library set when `#` or `A–Z` is selected.
- Removed **Shuffle** from Show and Collection detail pages.
- Added team logos and a separate event-type header line on **Sports → Scoreboard** and **Competitions** in Blades.

## v0.1.45 — 2026-11-20
- Changed the TV Series **Recently Released** 3rd shelf in `TvLibrary` to query TV series (`type=2`) by `originallyAvailableAt:desc` instead of individual episodes.
- Replaced the Phone Remote QR card in **Settings → Display** with the **Weather Location** lookup card.

## v0.1.44 — 2026-11-20
- Swapped the `Settings` and `Theme` tile fills on `TvHome` so `Settings` matches the bottom row (`Dash.tint.card`) and `Theme` aligns with the right-hand column (`Dash.tint.poster`).
- Moved the clock and date into the bottom-left **Weather / Time** tile on `TvHome` and dedicated the full tall left tile to Plex content details.
- Added a **Recently Released** (Top 6) 3rd shelf to `TvLibrary` for both TV Series (`RECENTLY RELEASED EPISODES`, opening the Show page) and Movies (`RECENTLY RELEASED`), with vertical shelf scrolling.
- Defaulted to **TV only** (`LayoutSetting::Tv`) and locked two-screen mode off in the UI/startup (still available via `--layout dual`).

## v0.1.43 — 2026-11-19
- Moved `FocusBackdrop` on `TvLibrary` below the top `TabBar` (`y: 118px` with a soft top fade) so navigation tabs and clock stay crisp and legible in Dark, Stone, and Mist themes.

## v0.1.42 — 2026-11-19
- Added **YouTube Music** brand styling + bundled SVG (`assets/logos/youtube-music.svg`) and replaced Crunchyroll in `default_streaming_sites()`.

## v0.1.41 — 2026-11-19
- Updated the Home hero tile (`On the TV` / `Currently Playing`) to use the `16:9` backdrop when available (falling back to the poster until prefetched) so widescreen artwork fits without cropping.
- Fixed `TvShow` mouse-wheel scrolling jumping back to the top when background `AppEvent`s triggered `tv_nav::sync`.

## v0.1.40 — 2026-11-19
- Added the **Sports** tab (`tvdash-events` crate + `tv/events.slint`) reading read-only from the `WebScraper` SQL Server database (`tiberius`), with GNOME Keyring password storage (`events_sql_password` / **Settings → Accounts → Sports · SQL Server**).
- Implemented **Sports → Competitions** (today through +3 days in Central time, schedule filter dropdown, day/league grouping, team logos/initials, TV/Radio, and `Stats`/`Video`/`Audio`/`Details` links opening in `tvdash`'s TV browser, 200/page).
- Implemented **Sports → Scoreboard** (yesterday through +7 days, `Show` filter for All sports / Top 25 / Leagues / Conferences / Teams, Final scores toggle, Live/Upcoming/Final groups, `LiveDetailsJson` period/baseball details, coverage/staleness warnings, and 5-minute auto-refresh).

## v0.1.39 — 2026-11-19
- Unified the dashboard UI around `TvShell` for both one-screen (`TV only`) and two-screen (`Two screens`) modes, removing the old dual-only Slint pages.
- Added **Sites** (`Accounts.sites` + `SiteEditorDialog`) and **Diagnostics** (`Diagnostics.rows` / `Diagnostics.paths`) tabs to `TvSettings`.
- Enabled embedded `libmpv` playback inside `TvWindow` (`tv.slint`) for two-screen mode, and added a bottom now-playing transport bar to `TvShell` with `-10s`, `Play/Pause`, `+30s`, `Stop`, `Subtitles`, and `Audio` controls.
- Fixed `TvShow` mouse-wheel scrolling (`TouchArea { scroll-event }` + smooth inner container, `ShowPageState.scrolled` updates, and exact episode-grid scroll clamping).

## v0.1.38 — 2026-11-19
- Fixed a re-entrant `RefCell` panic when opening the TV `Library` page by moving `tv_nav::sync` outside `bridge::STATE.with_borrow_mut` and guarding `ensure_library_loaded` with `try_borrow_mut`.

## v0.1.37 — 2026-11-19
- Triggered `LoadLibraryShelves` automatically on first entry to the TV `Library` tab so `Start watching` (top 6) and `Finish the season` load without needing to switch to `Movies` first.

## v0.1.36 — 2026-11-19
- Added a top-edge scrim to `FocusBackdrop` so the top `TabBar` stays legible over bright backdrops.
- Fetched posters for all 6 weekly `Start watching` picks on Library load so tiles beyond the first 48 alphabetical items populate immediately.

## v0.1.35 — 2026-11-19
- Fixed `TvAmbient` screensaver clock/date/weather `VerticalLayout` sizing so `AM/PM`, current date, and weather display cleanly at the bottom left.
- Added explicit preferred height to the `TvShow` season/episode metadata `VerticalLayout`s.

## v0.1.34 — 2026-11-19
- Fixed `TvLibrary` / `TvShow` backdrops painting over the top `TabBar` and clock/weather chrome in `TvShell`.
- Fixed `TvLibrary` `FocusInfo` layout stretching below the hero area into the numbered row.
- Added a `CONTINUE WATCHING` fallback in `TvLibrary` TV Series Shelf 1 when no active show is within 3 episodes of a season finale.

## v0.1.33 — 2026-11-19
- Redesigned TV Library landing (`TvLibrary` Option C): cross-fading `FocusBackdrop` + `FocusInfo`, live `Watching now` pill & overlay, 16:9 `Finish the season` / `Continue watching` Shelf 1, and weekly seeded-shuffle `Start watching` / `Recently added` Shelf 2 with bundled outlined rank numerals.
- Redesigned TV Show page (`TvShow`) with vertical scrolling: show backdrop + scrims, `Resume` / `From S1 · E1` / `Shuffle` action row, season selector, sticky `260×390` season column (with `SEASON N` / `SPECIALS` fallback and focused-episode details when scrolled), `468×263` 3-column episode grid with `UP NEXT` chip, watched tick, progress bar, dashed `Continue to ... ›` last slot, and `1728×76` sticky bar.
- Redesigned TV Screensaver (`TvAmbient`) with a `tiny-skia` pre-rendered 96-poster wall (`-10°` rotation, 0.42 opacity, seamless upward drift), vignettes, 260 px clock + date/weather, 3-state `Up next` block, library count footer, and ±8 px burn-in walk.

## v0.1.32 — 2026-11-19
- Switched the Collection detail page (`TvCollection`) to a 3-column vertical-scrolling grid scaled with `TvUi.u`.

## v0.1.31 — 2026-11-19
- Added Plex metadata poster artwork to Movie Collection tiles on the Collections tab.

## v0.1.30 — 2026-11-19
- Cleared `TvUi.video` before deleting OpenGL textures on playback switch/resize and always opened new playback full-screen (`video_full = true`).
- Capped eager `browse_items` poster fetching to 48 items and bounded `fetch_posters` to 4 concurrent downloads to prevent memory spikes.
- Enabled `hwdec = auto-safe` in `libmpv` for hardware-accelerated video decoding.

## v0.1.29 — 2026-11-18
- Added Jellyfin `Server URL` editing button in TV Settings › Accounts.
- Used downloaded TMDB service logos on Streaming Service tiles and fixed low-contrast fallback SVGs (Crunchyroll, Prime Video, Fandango at Home, Tubi, YouTube).
- Populated movie and episode descriptions (`summary`) in the left Home info tile and wrapped `Plex · CURRENTLY PLAYING` cleanly.

## v0.1.28 — 2026-11-18
- Removed the bottom-right `HintBar` overlay from the TV-only shell.

## v0.1.27 — 2026-11-18
- Reorganized the Home bottom row: moved Weather underneath the left Clock column, compacted `Last Played` beside `Settings`, and added a `Theme` quick-cycle tile under Screensaver.
- Relabeled the Home `UP NEXT` card badge/header to `CURRENTLY PLAYING`.

## v0.1.26 — 2026-11-18
- Replaced the Home Continue Watching grid with a 2×5 grid of all 10 Streaming Services (no scrolling).
- Added a wide `Last Played` tile (tracks last movie, TV series/episode, or streaming service) and a `Settings` quick-jump tile on Home.
- Replaced the `Services` top tab with `Collections` (5-column vertical grid of Movie Collections) and removed Collections from `Library › Movies`.

## v0.1.25 — 2026-11-18
- Fixed Plex Movie Collections deserialization (`smart` / `childCount` flexible parsing), aggregated collections across all movie library sections, logged fetch errors, and bumped the shelves cache key.

## v0.1.24 — 2026-11-18
- Replaced minimized in-tile video on Home with the static poster + play button overlay (pausing playback on Home and skipping minimized FBO renders).
- Added the Up Next modal popup (`Play Next` / `Back to Dashboard`) when a TV episode finishes in TV-only mode.

## v0.1.23 — 2026-11-18
- Paused in-window video when returning to the Home dashboard and overlaid a play icon over the paused frame in the Hero tile (resumes when returning to full screen).

## v0.1.22 — 2026-11-18
- Fixed Home & Library Continue Watching to include both movies and TV shows via `/hubs/continueWatching/items`, refresh shortly after playback starts, and cap to the 6 most recent items.
- Switched TV Show season episodes to a 3-column vertical-scrolling grid.

## v0.1.21 — 2026-11-18
- Fixed TV Library tile clicks so TV shows load `ShowPageState` (seasons & episodes) and movies/episodes play immediately instead of opening the hidden two-screen detail modal.
- Scaled TV Show detail page (`TvShow`) proportionally with `TvUi.u`.

## v0.1.20 — 2026-11-18
- Rebuilt TV-only Library with vertical-scrolling shelves (zero horizontal scroll), `Finish the Season` (TV Series only), `Collections` (Movies only), `Browse All` with an A–Z filter bar and 8-column vertical poster grid, and `TvUi.u` proportional scaling.

## v0.1.19 — 2026-11-18
- Added Weather Location Lookup (city search + selectable results) to TV-only Settings › Display.

## v0.1.18 — 2026-11-18
- Restored TV-only Settings sub-tabs (**Display**, **Accounts**, **Server**, **What's new**) in the v2 Tile Hub look and feel.
- Brought back the Phone Remote QR card in Settings › Display, account sign-in/token editing in Accounts, live server metrics/graphs/activity in Server, and scrollable changelog cards in What's new.
- Scaled Settings `ValueTile` and sub-tab elements proportionally with `TvUi.u`.

## v0.1.17 — 2026-11-18
- Smoothed minimized in-tile video playback by capping the FBO to 960×540 and disabling focus drop-shadow blur while minimized video is playing.
- Added Subtitles and Audio track toggles back to the TV-only Player HUD.
- Added AM/PM (12-hour mode) and current year to the Home Clock tile.

## v0.1.16 — 2026-11-18
- Capped focus tile expansion so the Hero tile no longer overlaps adjacent columns/rows when focused.
- Tightened spacing in the left Clock + Plex info tile, and renamed "All 10 services" to "View all services".
- Added live in-tile video playback in the Home Hero tile when starting from Continue Watching (click Hero for full screen).

## v0.1.15 — 2026-11-18
- Scaled TV-only hub proportionally to fill 1080p/1440p/4K screens edge-to-edge with aligned TabBar and HintBar.
- Changed TV-only Home Continue Watching to a 2×3 grid (6 items, no scrolling), added a dedicated Weather tile below Screensaver, and added Plex Up Next details to the left Clock tile.
- Scaled ServiceTile SVG logos proportionally (with white Disney+ SVG contrast fix and bold wordmark fallback).

## v0.1.14 — 2026-11-18
- Expanded TV-only Home and Services tiles to fill the full 1080p/1440p vertical canvas and added monitor fallback for 1440p/4K scaling.
- Made TV-only navigation mouse-friendly: pointer cursors, clickable Back pill on detail/Search pages, mouse wheel scrolling on panoramas, and mouse-move wake for Player HUD.

## v0.1.13 — 2026-11-18
- Overhauled TV-only layout to the v2 Tile Hub (top TabBar, spatial focus across mixed-size tiles, 1080p design scaling for 1440p/4K).
- Added brand-colored ServiceTiles with bundled SVG logos and last-3 recent service tracking on Home and Services.
- Added the Back-to-tvdash Brave extension (`extras/back-pill`) and `POST http://127.0.0.1:47800/home` endpoint.
- Rebuilt TV-only Library, Show, Collection, Search (6×6 keyboard), Settings, Player HUD, and Ambient screens.

## v0.1.12 — 2026-11-17
- Added Jellyfin Server URL editing in Settings › Accounts (both two-screen and TV-only) and unmasked URL inputs for Jellyfin and Tautulli.

## v0.1.11 — 2026-11-17
- Added a scannable Phone Remote QR code and LAN URL to Settings › Display in both TV-only and two-screen layouts.

## v0.1.10 — 2026-11-17
- Reactivated Jellyfin integration (Quick Connect, username/password, Continue Watching, Recently Added, Search, Playback, and Setup step).
- Fixed TV-only Settings › Accounts to show the live Plex/Jellyfin sign-in code and instructions, plus inline TMDB / Tautulli API key entry.

## v0.1.9 — 2026-11-17
- Added an Up Next ("Play Next" / "Cancel") popup when a TV episode finishes playing in both two-screen and TV-only layouts.
- Fixed end-of-episode completion reporting so Plex marks finished episodes as watched and keeps the show in Continue Watching / Up Next.

## v0.1.8 — 2026-11-17
- Added Movie Collections to TV-only Library (shelf + 10-foot detail view with sort, hide watched, up next, and shuffle) and made two-screen Collections horizontally scrollable.
- Removed unused Genre filters from Library.
- Split TV-only Settings into Display, Accounts, Server, and What's new tabs.
- Added this What's new / version log in Settings.

## v0.1.7 — 2026-11-17
- Replaced +/- 10s playback buttons with Start from beginning / From start in both two-screen and TV-only layouts.
- Added Play from start to the two-screen Confirm Playback popup.
- Fixed Library TV series episode lists carrying over from the previous show; now loads the initial season automatically.

## v0.1.6 — 2026-11-17
- Added Confirm Playback popup for Continue Watching.
- Fixed Settings › Server layout.
- Separated TV / Series and Movies in Library.

## v0.1.5 — 2026-11-16
- Alphabetical Browse All in Library ignoring leading articles ("The", "A", "An").

## v0.1.4 — 2026-11-16
- TV-only 10-foot Search, Library parity, HUD controls, Night mode, and local HTTP Phone Remote (:8765).
