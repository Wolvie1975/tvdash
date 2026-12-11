# Blueprint concepts (2026-12-10)

The design canvas these come from: https://claude.ai/artifact/UvukvM4dDzbzDCyiYd5Q1F (page **Blueprint**)

Each screen has a **`.png` picture** (1920 × 1080) and a **`.dc.html` file**, the markup of one 1920 × 1080 artboard. The `.dc.html` files are written for the design canvas, so they don't open as plain web pages: look at the `.png`, and read the markup for layout, sizes and colours: the styles are inline, and the sample data is in the `renderVals()` block at the bottom of each file. **Titles, scores, weather, times and dates in them are sample data.** Every board here is the **chosen** design for its screen, except `Blueprint.dc.html`, which `BlueprintControllerHome.dc.html` replaces for Home.

| File | Screen | Concept | Spec |
|---|---|---|---|
| `BlueprintControllerHome.dc.html` (no `.png` yet) | **Home (controller-first, 2026-12-11; replaces `Blueprint` for Home)** | Section markers on the hero buttons, LB / RB on the tabs, LT / RT on the progress line, title block with the controller legend, key plan and D-pad routes. From https://claude.ai/artifact/AeQhsgHGaofVKz7RKPbgKr | §4.7, §5 |
| `Blueprint.dc.html` / `Blueprint.png` | Home (original, superseded) | Detail 1 still + dimension-line progress, hero, Schedule 2 register, app legend, title block | §5 (before 2026-12-11) |
| `BlueprintApps.dc.html` / `BlueprintApps.png` | Apps | Schedule A register + focused app detail | §6.1 |
| `BlueprintInfo.dc.html` / `BlueprintInfo.png` | Information | Weather dial, Leaf ring, 8-hour elevation bars (hatched when rain), 5-day schedule, advisory note | §6.2 |
| `BlueprintLibrary.dc.html` / `BlueprintLibrary.png` | Library · Movies | View / shelf boxes (Movies default), 5-across posters with cell tags, detail table, title block | §6.3 |
| `BlueprintLibraryTV.dc.html` / `BlueprintLibraryTV.png` | Library · TV series | Start watching: numbered stills 1–6 | §6.3 |
| `BlueprintBrowse.dc.html` / `BlueprintBrowse.png` | Browse all · Movies | **Register D** + key grid + detail callout with dimension lines (not a poster grid) | §6.4 |
| `BlueprintBrowseTV.dc.html` / `BlueprintBrowseTV.png` | Browse all · TV series | Same, for shows | §6.4 |
| `BlueprintMovie.dc.html` / `BlueprintMovie.png` | Movie page | Hero + cast & crew / trailer & extras switch, cast schedule, collection callout | §6.5 |
| `BlueprintShow.dc.html` / `BlueprintShow.png` | Show page | Season schedule, up next box, Register E episodes | §6.6 |
| `BlueprintCollections.dc.html` / `BlueprintCollections.png` | Collections | Schedule K register + fixed-size **3-poster stack** (Plex poster in front) | §6.7 |
| `BlueprintCollection.dc.html` / `BlueprintCollection.png` | Collection page | Register K-01 with decade bands (years on every row) | §6.8 |
| `BlueprintSports.dc.html` / `BlueprintSports.png` | Sports · Scoreboard | View + league key, Live / Upcoming / Final schedules | §6.9 |
| `BlueprintSettings.dc.html` / `BlueprintSettings.png` | Settings · Display | Index register, Schedule S-01 with the 7 Display options, quit | §7 |
| `StartupB31.dc.html` / `StartupB31.png` | Startup animation | **B3 → B1.** Dimension-line sweep with the REV stamp, then the line-work draws in and text fades in | §8 |

The startup board is an animation: its `.png` is a strip of six frames with their times; the timings are in the `@keyframes` and `animation:` styles in the markup, and the build spec gives them as a table.

The build spec is [`../blueprint-build-spec.md`](../blueprint-build-spec.md).

The `.png` pictures were rendered from the markup outside the canvas. Fonts and layout match; tiny details may differ from the canvas.
