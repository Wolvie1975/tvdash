# GNOME concepts (2026-12-13)

The design canvas these come from: https://claude.ai/artifact/UvukvM4dDzbzDCyiYd5Q1F (page **GNOME (workspaces)**)

Each screen has a **`.png` picture** (1920 × 1080) and a **`.dc.html` file**, the markup of one 1920 × 1080 artboard. The `.dc.html` files are written for the design canvas, so they don't open as plain web pages: look at the `.png`, and read the markup for layout, sizes and colours. The styles are inline, and the sample data is either inline or in the `renderVals()` block at the bottom of each file. **Titles, scores, weather, times, dates, cast, version numbers and app "last opened" times in them are sample data.** Every board here is the **chosen** design for its screen.

| File | Screen | Concept | Spec |
|---|---|---|---|
| `GnomeTiled.dc.html` / `.png` | Home | **C** · top bar, vertical dash (left), workspace rail (right); What's On window (left half) · Up next · Information, tiled | §5 |
| `GnomeAppsTiled.dc.html` / `.png` | Apps | **2** · A–Z list window + Last used window (big card, Open, Recent list) | §6.1 |
| `GnomeInfoTiled.dc.html` / `.png` | Information | **1** · Weather window (now, 5-day list, advisory under it) + Leaf window (ring, 75 / 85 / 100 % chips, Last checked · Alerts · Check now) | §6.2 |
| `GnomeLib1Movies.dc.html` / `.png` | Library · Movies | **1** · shelf window (Movies · TV Series · Browse all switcher, 3 shelves × 6) + Details window | §6.3 |
| `GnomeLib1TV.dc.html` / `.png` | Library · TV Series | Same; Start watching numbered 1–6 | §6.3 |
| `GnomeBrowse1.dc.html` / `.png` | Browse all · Movies | **1** · A–Z letter window · results grid · Details window; ‹ Library + Movies \| TV Series in the header | §6.4 |
| `GnomeBrowse1TV.dc.html` / `.png` | Browse all · TV Series | Same, TV Series switched on | §6.4 |
| `GnomeMovie3.dc.html` / `.png` | Movie page | **3** · backdrop replaces the wallpaper; title + buttons on it; bottom sheet (Cast & crew · Trailer & extras · Collection) | §6.5 |
| `GnomeShow1.dc.html` / `.png` | Show page | **1** · backdrop + bottom sheet: season grid (2 across, small posters) · episodes · selected episode | §6.6 |
| `GnomeShow1Seasons4.dc.html` / `.png` | Show page, 4 seasons | Same screen with True Detective (4 seasons) to show the season grid growing | §6.6 |
| `GnomeColl1.dc.html` / `.png` | Collections | **1** · poster grid (A–Z) + Details window; **Open collection above the movie list** | §6.7 |
| `GnomeCollPage3.dc.html` / `.png` | Collection page | **3, edited** · Plex collection poster fills the left side + side sheet by decade | §6.8 |
| `GnomeSports3.dc.html` / `.png` | Sports · Scoreboard | **3** · widgets on the wallpaper: league pills, live score widgets, Upcoming + Final lists | §6.9 |
| `GnomeSports3Comp.dc.html` / `.png` | Sports · Competitions | Same layout with event-type pills | §6.9 |
| `GnomeSettings2.dc.html` / `.png` | Settings · Display | **2** · quick-settings panel | §7 |
| `GnomePicker.dc.html` / `.png` | Choose a dashboard (shared) | The shared picker with the new **‹ Back** button and two rows of tiles (shared change, Part C) | §9 |
| `GnomeStartup23.dc.html` / `.png` | Startup animation | **G2 → G3** · logo + dots on black, then a sweep up through every workspace to Home | §8 |

The startup board is an animation: its `.png` is a strip of six frames with their times; the timings are in the `@keyframes` and `animation:` styles in the markup, and the build spec gives them as a table.

On the boards, the rail on the right shows six workspaces; with the Sports tab on it shows seven (the Sports boards), with slightly shorter thumbnails.

The build spec is [`../gnome-build-spec.md`](../gnome-build-spec.md).

The `.png` pictures were rendered from the markup outside the canvas and reduced to 256 colours. Fonts and layout match; gradients may show slight banding that the real UI won't have.
