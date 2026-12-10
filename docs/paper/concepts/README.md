# Paper concepts (2026-12-10)

The design canvas these come from: https://claude.ai/artifact/UvukvM4dDzbzDCyiYd5Q1F (page **Paper**)

Each screen has a **`.png` picture** (1920 × 1080) and a **`.dc.html` file**, the markup of one 1920 × 1080 artboard. The `.dc.html` files are written for the design canvas, so they don't open as plain web pages: look at the `.png`, and read the markup for layout, sizes and colours: the styles are inline, and the sample data is in the `renderVals()` block at the bottom of each file. **Titles, scores, weather, times and dates in them are sample data.** Every board here is the **chosen** design for its screen.

| File | Screen | Concept | Spec |
|---|---|---|---|
| `PaperCombo.dc.html` / `PaperCombo.png` | Home | **A + B's clock / date / menu.** Huge clock, DEC 09 in red, WEDNESDAY sideways, marker menu, now showing, up next, information, just added, apps, actions | §5 |
| `PaperApps.dc.html` / `PaperApps.png` | Apps | Two-column ruled A–Z list (black ink, no brand colours) + last played | §6.1 |
| `PaperInfo.dc.html` / `PaperInfo.png` | Information | Weather now + 8-hour strip, Leaf 68% + 10-segment bar, 5 days, red advisory | §6.2 |
| `PaperLibrary.dc.html` / `PaperLibrary.png` | Library · Movies | View / shelf markers (Movies default), 4-across halftone posters, detail | §6.3 |
| `PaperLibraryTV.dc.html` / `PaperLibraryTV.png` | Library · TV series | Start watching: numbered halftone prints 1–6 | §6.3 |
| `PaperBrowse.dc.html` / `PaperBrowse.png` | Browse all · Movies | Key grid, giant red letter, two-column ruled list | §6.4 |
| `PaperBrowseTV.dc.html` / `PaperBrowseTV.png` | Browse all · TV series | Same, for shows | §6.4 |
| `PaperMovie.dc.html` / `PaperMovie.png` | Movie page | Halftone art band with the headline overlapping it, details, cast & crew | §6.5 |
| `PaperShow.dc.html` / `PaperShow.png` | Show page | Art band, season markers, up next, two-column episode list | §6.6 |
| `PaperCollections.dc.html` / `PaperCollections.png` | Collections | Ruled index with big counts + fixed-size **3-poster stack** (Plex poster in front) | §6.7 |
| `PaperCollection.dc.html` / `PaperCollection.png` | Collection page | Poster + decade gutter timeline (years on every row) | §6.8 |
| `PaperSports.dc.html` / `PaperSports.png` | Sports · Scoreboard | Menu with 7 items; LIVE / TONIGHT / FINAL columns | §6.9 |
| `PaperSettings.dc.html` / `PaperSettings.png` | Settings · Display | Section markers, the 7 Display options, quit | §7 |
| `StartupP21.dc.html` / `StartupP21.png` | Startup animation | **P2 → P1.** WEDNESDAY slams up, the grid prints, clock and date stamp, halftone steps in | §8 |

The startup board is an animation: its `.png` is a strip of six frames with their times; the timings are in the `@keyframes` and `animation:` styles in the markup, and the build spec gives them as a table.

The build spec is [`../paper-build-spec.md`](../paper-build-spec.md).

The `.png` pictures were rendered from the markup outside the canvas. Fonts and layout match; tiny details may differ from the canvas.
