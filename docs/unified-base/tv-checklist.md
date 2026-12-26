# TV checklist: steps 1 to 7d

For checking the unified base on the TV. Tests already press every button on made-up data. This is for what they can't see: real posters and feeds, how it looks from the couch, the real remote, and playback.

Start it from the repo:

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo run -j 1 -p tvdash -- --windowed --layout tv
```

Leave out `--windowed` for the TV itself. If something is wrong, note the dashboard, the page and the keys you pressed.

**Short on time?** Do part 1, then Orbit, Cinematic and Float in part 3. PS5 and Metro have already had a first look.

## 1. Once, in any dashboard

- [ ] Switch through all five in Settings › Display. River, GNOME and Googlebook are gone from the list
- [ ] Restart: the dashboard you chose is still there
- [ ] Play something, pause, seek, press Back. It returns to the page you came from
- [ ] Open a streaming site and come back
- [ ] The screensaver starts and any key ends it
- [ ] The sleep timer can be set and cancelled
- [ ] Step 7a: every dashboard has a drawing in Settings › Display, and also on the last page of "Run setup again" (Cinematic's was black)
- [ ] Step 7a: after switching from another dashboard to Float, "See all" in its Library is still a long list
- [ ] Step 7b: the changed texts fit: "From start" on a Cinematic movie, "✓ watched" on a Metro movie, "✓ Watched" in a Cinematic show's episodes, and "Loading scores…" in Orbit's Sports
- [ ] Metro and PS5 Sports say it when scores or the schedule are loading, failed or empty. To see a failure, disconnect the TV computer from the network and press Refresh. OK on the tab tries again
- [ ] Step 7c, only moved code: play something, open a streaming site, sign out and in again, and let each screensaver run once
- [ ] Step 7d, in Metro, PS5 and Orbit: open every page once. Focus starts in a sensible place, and Back returns to where you were
- [ ] F12 still brings tvdash up, and the TV output can still be chosen

## 2. In every dashboard

| Check | Metro | PS5 | Orbit | Float | Cinematic |
|---|---|---|---|---|---|
| There is always exactly one highlight (Information in Orbit has none) | [ ] | [ ] | [ ] | [ ] | [ ] |
| You can get from the page to the menu and back | [ ] | [ ] | [ ] | [ ] | [ ] |
| Back from a movie or show lands on the poster you opened | [ ] | [ ] | [ ] | [ ] | [ ] |
| Holding ▼ in a long list scrolls along, and the highlight stays in view | [ ] | [ ] | [ ] | [ ] | [ ] |
| Movie: Play, From start, cast, extras and the collection all open | [ ] | [ ] | [ ] | [ ] | [ ] |
| Show: another season loads its episodes, and OK plays the highlighted one | [ ] | [ ] | [ ] | [ ] | [ ] |
| A collection opened from a movie starts on that movie | [ ] | [ ] | [ ] | [ ] | [ ] |
| Browse all: another letter, sort, and Movies / TV | [ ] | [ ] | [ ] | [ ] | [ ] |
| Sports: scores and competitions load, and OK opens the right game | [ ] | [ ] | [ ] | [ ] | [ ] |
| Settings: all eight buttons open, and nothing is cut off | [ ] | [ ] | [ ] | [ ] | [ ] |
| Settings: clock format, temperature unit and weather place change the page | [ ] | [ ] | [ ] | [ ] | [ ] |
| The mouse moves the same highlight, and the wheel scrolls | [ ] | [ ] | [ ] | [ ] | [ ] |

## 3. Per dashboard

**Orbit** (not seen on a screen yet)

- [ ] Apps: the arrows go round the clock face the way they point, and ▶ from the right side reaches "Last played"
- [ ] Show: ▲ ▼ go round a ring, ◀ goes to the seasons, ▶ into the episodes. It feels natural
- [ ] Sports: ▲ ▼ turn the games in the middle, ▶ reaches the links and the lists
- [ ] Movie: the buttons next to Play fit on one line, also with long times
- [ ] Library: the fainter ring on the selected title is clear enough
- [ ] Search: an open result's buttons are inside its panel

**Cinematic** (not seen on a screen yet)

- [ ] The title card stays about the selected poster while you're on a button
- [ ] Seasons and filters scroll when there are more than fit
- [ ] ▲ on a Movie, Show or Collection ends at "‹ Library"

**Float** (not seen on a screen since the move)

- [ ] ▼ reaches the dock and opens each section's shelf
- [ ] Settings fits above the dock, and Quit asks first
- [ ] Apps still say when they were last used

**PS5**

- [ ] The page menu opens from the top of the page, and closes on what you chose
- [ ] The season list and the Sports filter list open, and Back closes them
- [ ] Search: Delete deletes, and "Show in Library" opens the show

**Metro**

- [ ] The highlight on Library's tabs no longer touches the section names
- [ ] "‹ TVDASH · …" can be reached with ▲ on a Movie, Show, Collection and Search
- [ ] Scoreboard: every game and league can be reached

## Already known

- "Watching now" in the PS5 and Orbit Library is only text
- Metro's Competitions shows only its first page
- First start has no preview drawing for Cinematic. Fixed in step 7
