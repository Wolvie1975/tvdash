# Metro concepts (2026-12-10)

The design canvas these come from: https://claude.ai/artifact/UvukvM4dDzbzDCyiYd5Q1F (page **Metro**)

Each screen has a **`.png` picture** (1920 × 1080) and a **`.dc.html` file**, the markup of one 1920 × 1080 artboard. The `.dc.html` files are written for the design canvas, so they don't open as plain web pages: look at the `.png`, and read the markup for layout, sizes and colours: the styles are inline, and the sample data is in the `renderVals()` block at the bottom of each file. **Titles, scores, weather, times and dates in them are sample data.** Every board here is the **chosen** design for its screen.

| File | Screen | Concept | Spec |
|---|---|---|---|
| `MetroCombo.dc.html` / `MetroCombo.png` | Home | **B + A.** Pivot, What's On live tile over the Information and Just added tiles, up next list, 3 × 3 app tiles, the **Sports live tile** (only when Sports is on and a game is live), search / screensaver / sleep timer links | §7 |
| `MetroApps.dc.html` / `MetroApps.png` | Apps | A–Z in two columns with plain brand squares (no letters), Last played tile | §8.1 |
| `MetroInfo.dc.html` / `MetroInfo.png` | Information | Now, 5 days, Leaf tile + check now, next 8 hours, advisory bar | §8.2 |
| `MetroLibrary.dc.html` / `MetroLibrary.png` | Library · Movies | Sub-pivot `movies · tv series · browse all` (Movies default), shelf links, 6-across posters, detail | §8.3 |
| `MetroLibraryTV.dc.html` / `MetroLibraryTV.png` | Library · TV series | Start watching: numbered landscape tiles 1–6, detail | §8.3 |
| `MetroBrowse.dc.html` / `MetroBrowse.png` | Browse all · Movies | Accent letter jump grid + two-column list | §8.4 |
| `MetroBrowseTV.dc.html` / `MetroBrowseTV.png` | Browse all · TV series | Same, for shows | §8.4 |
| `MetroMovie.dc.html` / `MetroMovie.png` | Movie page | Item pivot overview / cast & crew / extras, buttons, collection tile | §8.5 |
| `MetroShow.dc.html` / `MetroShow.png` | Show page | Seasons as pivot items, up next, episode list | §8.6 |
| `MetroCollections.dc.html` / `MetroCollections.png` | Collections | Plex collection posters 8 across, title rotated up the left edge, accent count block | §8.7 |
| `MetroCollection.dc.html` / `MetroCollection.png` | Collection page | Poster + play next / play all, films under decade headings (with years) | §8.8 |
| `MetroSports.dc.html` / `MetroSports.png` | Sports · Scoreboard | Live / upcoming / final columns, league filter | §8.9 |
| `MetroSettings.dc.html` / `MetroSettings.png` | Settings · Display | Section list, the 7 Display options, quit tvdash | §9 |
| `StartupM3.dc.html` / `StartupM3.png` | Startup animation | **M3 · Accent wipe.** Accent panel with `tvdash`, then wipes left to reveal Home | §10 |

The startup board is an animation: its `.png` is a strip of six frames with their times; the timings are in the `@keyframes` and `animation:` styles in the markup, and the build spec gives them as a table.

The build spec is [`../metro-build-spec.md`](../metro-build-spec.md).

The `.png` pictures were rendered from the markup outside the canvas. Fonts and layout match; tiny details may differ from the canvas.
