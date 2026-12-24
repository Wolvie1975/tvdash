# Float dock: progress

Last updated: Wednesday, December 23, 2026, late evening.

Branch: `feature/float-dock`. The plan is [`float-dock-build-spec.md`](float-dock-build-spec.md); the commit order is in its §15.

## Start here tomorrow

1. **Run the full test set.** It hasn't been confirmed since the arrow test failed and was fixed, and Apps has new tests that have never run.
2. **Push**, if you want a copy off this computer: the latest commits exist only here until you run `git push`.
3. **Build Information** (spec §9), the other half of commit 9.

## Done

| Spec commit | What | Commit | Your verdict |
|---|---|---|---|
| 1 | Answers to the open questions | `39c941c` | – |
| 2 | Search removed, UI picker from Settings | `b5bcc95` | – |
| 3 | Icon dock, shelves, time bubble | `87d7c4f` | Looks good |
| – | Memory-capped Cargo commands in the docs | `f9e8ab9` | – |
| 4 | Home | `655e0f6` | Seen in a window |
| 4 | Home fixes: ▼ from the short time card; Up next art keeps its top | `db639d3` | Committed at your request |
| 9, first half | Apps | `7c1ad7b` | Looks good |

## Left

| Spec commit | What | Needed first |
|---|---|---|
| 9, second half | Information | – |
| 5 | Longer Library shelves for Float; raise the poster cache (`POSTER_CAP`) | – |
| 6 | Library: backdrop landing, See all, Browse all | Commit 5 |
| 7 | Movie and Show pages | F2: does Plex return cast for a show? Check on the real server |
| 8 | Collections and collection page | – |
| 10 | Sports guide | F3, F4: league and game counts from the database |
| 11 | Settings: icon row, two columns | – |
| 12 | Startup: the panel folds into the dock | – |
| 13 | Remove the old nav and unused parts; picker previews | All of the above |

## Not checked yet

- [ ] Full `tvdash` test run. The last one reported had 291 passed and 1 failed (`arrows_follow_the_spec`); that bug is fixed in `db639d3`, but the tests haven't been reported since.
- [ ] The other dashboards. Only Float has been compiled since the Home work.
- [ ] Home and Apps on the TV itself. The screenshots were from a window on the desktop.
- [ ] Apps with more than 4 cards + 8 others, so that it scrolls. The usual 12 apps fit without scrolling.

## Commands

Run one at a time, always with this prefix. Without it, a build can use up the memory and close VS Code.

Tests:

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash --no-default-features --features ui-float -- --test-threads=1
```

App in a window (leave out `--windowed` for the TV):

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo run -j 1 -p tvdash --no-default-features --features ui-float -- --windowed --layout tv
```

If a page still looks like the old one, that window is an older build: close it and run the command again.

## Notes for building the next page

- Follow `crates/app/src/float/apps.rs` or `home.rs`: the page lists `Target { id, rect }`, fills `FloatState`, and handles OK in `activate`.
- Then add the page to `IdPage`, `id_page`, `targets`, `activate_id`, `sync_page` and `page_key` in `crates/app/src/float/mod.rs`, and point its branches in `crates/app/src/tv_nav.rs` (`float_tile_rects`, `activate_tile`) there.
- `tv_nav::tile_rects` runs while `tv_nav`'s state is borrowed, so a page's target list must not call back into `tv_nav`. Read the app state with `try_borrow`.
- Information needs new data: 15 hourly points, day or night, and where Leaf stops on the time axis. Leave `InfoState.hours` at 8, because other dashboards loop over it.
- Information has no targets when there is no advisory and no Leaf. Focus then starts on the dock.

## Different from the spec

- Apps was built before commits 5–8, and commit 9 is split in two.
- On Apps, the dimmed row that hints at more apps runs to y 862 (the dock's top edge) instead of 842.
