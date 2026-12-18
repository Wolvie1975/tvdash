# River concepts (2026-12-18)

The design canvas these come from: https://claude.ai/artifact/JucEsy6MpQLxabVKYSo2Uc (rows **3 · River** and **River · every section**).

Each screen has a **`.png` picture** (1920 × 1080) and a **`.dc.html` file**, the markup of one 1920 × 1080 artboard. The `.dc.html` files are written for the design canvas, so they don't open as plain web pages: look at the `.png`, and read the markup for layout, sizes and colours (all inline, in px). **Titles, scores, weather, times, counts and versions are sample data.** The PNGs were rendered with the accent at its default (amber; rose on Sports).

| File | Screen | Spec |
|---|---|---|
| `RiverHome` | Home — "Tonight": Up next at Now; new episode, weather, Leaf, days ahead along the line; no sports | §6.1 |
| `RiverInfo` | Information — the line follows the temperature | §6.2 |
| `RiverApps` | Apps — by last use; Not opened yet + Add site | §6.3 |
| `RiverSports` | Sports — schedule line, live game at Now, ★ followed, league filters | §6.4 |
| `RiverLibraryMovies` | Library · Movies landing | §6.5 |
| `RiverLibraryTV` | Library · TV Series landing | §6.5 |
| `RiverBrowseMovies` | Browse all · Movies — A→Z line, letter gates, A–Z strip | §6.6 |
| `RiverBrowseTV` | Browse all · TV Series | §6.6 |
| `RiverMovie` | Movie page — the runtime as the line, chapters, More like this | §6.7 |
| `RiverShow` | Show page — seasons and episodes as the line | §6.8 |
| `RiverCollections` | Collections — A→Z (default sort) | §6.9 |
| `RiverCollection` | Collection page — release years as the line | §6.10 |
| `RiverSettings` | Settings · Display | §7 |
| `RiverAccounts` | Settings · Accounts | §7 |
| `RiverPicker` | Shared "Choose a dashboard" picker with the River tile (shows the UI set after the planned removals and Cinematic) | §10 |
| `RiverCompetitions` | Sports › Competitions — events by date in type colours, type filter | §6.4.1 |
| `RiverSportsQuiet` | Sports — no games today: hollow Now point, next game | §6.4 |
| `RiverHomeEmpty` | Home — nothing up next: Just added at Now | §6.1, §6.11 |
| `RiverInfoNoLeaf` | Information — no Leaf | §6.2, §6.11 |
| `RiverIntro` | Startup animation storyboard (4 frames with timings) | §9 |
| `RiverIntroLive` | Startup animation, **animated** on a 5 s loop (open the `.dc.html`; the `.png` is the end frame) | §9 |
