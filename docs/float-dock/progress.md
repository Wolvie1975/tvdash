# Float dock: progress

Last updated: Thursday, December 24, 2026.

Branch: `feature/float-dock`. The plan is [`float-dock-build-spec.md`](float-dock-build-spec.md); the commit order is in its §15.

## Start here

1. **Push**, if you want a copy off this computer: the latest commits exist only here until you run `git push`.
2. **Build commit 6**, the new Library.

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
| 9, second half | Information | `e965cbf` | Committed at your request |
| 5 | Longer Library shelves for Float, bigger poster cache | `Library shelves can be longer for Float` | Nothing to see yet |

## Left

| Spec commit | What | Needed first |
|---|---|---|
| 6 | Library: backdrop landing, See all, Browse all | – |
| 7 | Movie and Show pages | F2: does Plex return cast for a show? Check on the real server |
| 8 | Collections and collection page | – |
| 10 | Sports guide | F3, F4: league and game counts from the database |
| 11 | Settings: icon row, two columns | – |
| 12 | Startup: the panel folds into the dock | – |
| 13 | Remove the old nav and unused parts; picker previews | All of the above |

## Not checked yet

- [ ] The other dashboards. Only Float has been compiled since the Home work.
- [ ] Information: all 8 skies readable, an advisory, and Leaf charging, done, offline and unplugged. No look at it on screen has been reported yet.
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
- Library: Float already loads 60 titles per shelf, but its current page still shows 6, because its focus and scrolling don't hold for more. In commit 6, let `shelf_cap` in `crates/app/src/bridge/library.rs` return `FLOAT_SHELF_LIMIT` for Float.
- Leave `InfoState.hours` at 8 and `InfoState.days` at 5, because other dashboards loop over them. Float has its own lists.
- A page without targets gives focus to the dock (`float::sync`); Information does this without an advisory and Leaf.

## Different from the spec

- Start watching stays at 10 titles instead of up to 60: they are the week's picks, saved until Monday. Continue watching is at most 30, movies and TV together (Plex).
- Information's data is in `FloatState` (`info-…`), like Home's and Apps', not in a separate `FloatInfoState`.
- The forecast is fetched for 6 days instead of 5: "next 5 days, starting tomorrow" needs one more. Other dashboards still show 5 with today.
- Rain bars are to scale: 60 px is 100 %. In the picture 70 % already fills them.
- Apps was built before commits 5–8, and commit 9 is split in two.
- On Apps, the dimmed row that hints at more apps runs to y 862 (the dock's top edge) instead of 842.
