# Cinematic concepts

Each board from the design canvas (https://claude.ai/artifact/JucEsy6MpQLxabVKYSo2Uc, rows **Cinematic · every section**) as `.dc.html` markup (inline px at 1920×1080) and a `.png` render. Text, times, scores and counts are sample data. Backdrops are placeholder gradients labelled "Backdrop · …" — the real backdrop is the focused item's art (spec §4.3).

| File | Screen | Spec |
|---|---|---|
| `CinemaHome` | Home — Up next title card, weather · Leaf · New tonight footer | §6.1 |
| `CinemaApps` | Apps — last opened app on its brand colour, apps by last use | §6.2 |
| `CinemaInfo` | Information — temperature left, the Leaf charging on the right, days row | §6.3 |
| `CinemaSports` | Sports — one live game + The game so far | §6.4 |
| `CinemaSportsBusy` | Sports — 2+ live games: Live now list | §6.4 |
| `CinemaSettings` | Settings › Display (Dashboard UI → shared picker) | §7 |
| `CinemaAccounts` | Settings › Accounts | §7 |
| `CinemaLibraryMovies` | Library › Movies landing, poster shelves | §6.5 |
| `CinemaLibraryTV` | Library › TV Series landing | §6.5 |
| `CinemaBrowseMovies` | Library › Browse all (Movies), credits roll A–Z | §6.6 |
| `CinemaBrowseTV` | Library › Browse all (TV Series) | §6.6 |
| `CinemaMovie` | Movie page — title card, billing-block credits, More like this | §6.7 |
| `CinemaShow` | Show page — seasons row, episode numerals, focused episode card | §6.8 |
| `CinemaCollections` | Collections landing, A–Z shelf of Plex collection covers | §6.9 |
| `CinemaCollection` | Collection page — films in release order with Roman numerals | §6.10 |
| `CinemaCompetitions` | Sports › Competitions — next event, Coming up, type filter | §6.4.1 |
| `CinemaSportsQuiet` | Sports — no games today: next game + This weekend | §6.4 |
| `CinemaHomeEmpty` | Home — nothing up next: Just added | §6.1, §6.11 |
| `CinemaInfoNoLeaf` | Information — no Leaf: Tonight, hour by hour | §6.3, §6.11 |
| `CinemaOpenLeaderLetterbox` | Startup animation **Leader + Letterbox**, animated on a 5 s loop (open the `.dc.html`; the `.png` is the end frame, `CinemaOpenLeaderLetterbox-frames.png` shows four key frames) | §9 |

The picker tile for Cinematic is shown on River's `RiverPicker` board (`docs/river/concepts/` on `feature/river-ui`).

The `.png` files are static: the startup animation (`CinemaOpenLeaderLetterbox`), the Leaf charging animation (`CinemaInfo`) and the live dot (`Sports`) only move in the `.dc.html` / on the canvas.
