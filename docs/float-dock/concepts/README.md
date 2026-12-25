# Float dock concepts

The chosen boards from the design canvas https://claude.ai/artifact/Se9Lmb8SFsmJhAMAEJebpg: one picture (`.png`, 1920 × 1080) and the board's markup (`.dc.html`, every element inline-styled in px at 1920 × 1080) per screen. The spec is [`../float-dock-build-spec.md`](../float-dock-build-spec.md).

- Titles, times, scores, weather and counts are **sample data**. Posters and backdrops are placeholder drawings. App and team logos are coloured initials.
- The scenery behind Settings, Collections, Sports and Apps is a placeholder too. The spec says what goes there.
- Where a picture and the spec disagree, **the spec wins** (see its §0.2).
- The `.dc.html` files use the canvas runtime, so they don't open on their own in a browser. Read them for exact sizes, colours and icon paths.

| File (`.png` + `.dc.html`) | Screen | Spec |
|---|---|---|
| `FloatHome` | Home, dock closed | §3, §4 |
| `FloatHome-dock-open` | Home, dock open on Library | §3.3 |
| `FloatLibrary-movies` | Library · Movies | §5.1 |
| `FloatLibrary-tv` | Library · TV Series | §5.1 |
| `FloatLibrary-see-all` | Library · See all | §5.2 |
| `FloatBrowse-all` | Browse all · All (10 random picks) | §5.3 |
| `FloatBrowse-letter` | Browse all · one letter | §5.3 |
| `FloatMovie` | Movie page | §6.1 |
| `FloatShow` | Show page (Grimm, 6 seasons) | §6.2 |
| `FloatCollections` | Collections | §7.1 |
| `FloatCollection` | One collection | §7.2 |
| `FloatApps` | Apps | §8 |
| `FloatInformation` | Information | §9 |
| `FloatScoreboard` | Sports · Scoreboard | §10.1 |
| `FloatCompetitions` | Sports · Competitions | §10.2 |
| `FloatSettings` | Settings | §11 |
| `FloatStart` | Startup (loops 8 s; the PNG is the end frame) | §12 |
| `FloatStart-frames.png` | Startup frames, left to right, top to bottom: 0.6 · 1.6 · 2.3 / 2.7 · 3.1 · 3.35 / 3.6 · 3.9 · 4.3 / 4.7 · 5.1 · 6.5 s | §12 |
