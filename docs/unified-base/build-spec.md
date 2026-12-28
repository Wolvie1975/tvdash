# tvdash v1: unified base build spec

Started 2026-12-24 against `development` at `3038139` (v1.23.0). Updated the same day for `d7a3ec4` (v1.25.0), which has top menus and Float dock merged. **This grows as decisions are made** in [`decisions.md`](decisions.md).

**Goal:** Googlebook's way of working becomes the base for every dashboard. Googlebook's look goes away.

**Dashboards that stay:** Metro (default), PS5, Orbit, Float, Cinematic.
**Removed:** River, GNOME, Googlebook. Each one's saved setting opens Metro.

## Status

| Step | What | State | Depends on |
|---|---|---|---|
| 1 | Shared focus code (`nav/`) | **Built**, tests pass. Not checked on screen yet | Nothing |
| 2 | Shared Settings with big buttons | **Built** in the five dashboards that stay, tests pass. Not checked on screen yet | Step 1 |
| 3 | Remove River | **Done** (v1.24.0) | – |
| 4 | Remove GNOME | **Built** on `feature/remove-gnome`, tests pass. Not checked on screen yet | – |
| 5 | Remove Googlebook | **Built** on `feature/remove-googlebook`, tests pass. Not checked on screen yet | Steps 1 and 2 |
| 6 | Move the five dashboards onto the shared base | **Float built** on `feature/float-shared-focus`, **Cinematic** on `feature/cinematic-shared-focus`, **PS5** on `feature/ps5-shared-focus`, **Metro** on `feature/metro-shared-focus`, **Orbit** on `feature/orbit-shared-focus`. Tests pass. Float, Cinematic and Orbit not checked on screen yet | Steps 1 and 2 |
| 7 | One registry, shared text, split big files | **7a** to **7d** merged into `development`. Tests pass, none is checked on screen yet | Step 6, checked on the TV |

**Released in v1.26.0** on 2026-12-25: installed on the Fedora build host and confirmed working.

**Next:** the page-by-page TV check, which is all that's left of this plan. Steps 1, 2 and 4 to 7 are merged into `development`. Check them on the TV with [`tv-checklist.md`](tv-checklist.md).

## Ground rules

- Move code without changing how it looks or behaves. Bug fixes go in their own commits.
- One step per branch. Steps 1 and 2 are built on `feature/unified-base`, the branch that holds this spec. Later steps branch off `development` once it is merged.
- No new dashboards until step 7 is done.
- Follow `GEMINI.md`: Jason runs the Cargo builds and tests on the host, one job at a time.

---

## Step 1: Shared focus code

**Branch:** `feature/unified-base` (this one)

### What moves

From `crates/app/src/googlebook/mod.rs` to a new `crates/app/src/nav/mod.rs`:

| Now | Becomes |
|---|---|
| `Target { id, rect }` | `nav::Target`, same fields |
| `targets`, `focus`, `screen` and `start` in `GbRuntime` | `nav::FocusSet` |
| The keep-focus rules inside `sync` | `FocusSet::rebuild` |
| The arrow handling in `handle_key` | `FocusSet::step` |
| The lookup in `focus_id` | `FocusSet::focus_id` |
| `keep_visible` in `googlebook/settings.rs` | `nav::scroll::keep_visible` |

The rail, page titles, hero, trailer and shapes stay in Googlebook.

### Shape

```rust
// crates/app/src/nav/mod.rs
use crate::focus::{self, Dir, Rect};

pub mod scroll;

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: String,
    pub rect: Rect,
}

/// The focusable items on one page, and which one has focus.
#[derive(Default)]
pub struct FocusSet {
    screen: String,
    targets: Vec<Target>,
    focus: usize,
    start: String,
}

impl FocusSet {
    /// Replace the targets. Focus stays on the same id, unless the screen changed, the id is
    /// gone, or focus was still on the old start target and the start moved.
    pub fn rebuild(&mut self, screen: &str, targets: Vec<Target>, start: String) {
        let keep = (self.screen == screen)
            .then(|| self.focused_id().map(str::to_owned))
            .flatten()
            .filter(|id| !(*id == self.start && start != self.start))
            .filter(|id| targets.iter().any(|t| &t.id == id));
        let want = keep.unwrap_or_else(|| start.clone());
        self.focus = targets.iter().position(|t| t.id == want).unwrap_or(0);
        self.screen = screen.to_owned();
        self.start = start;
        self.targets = targets;
    }

    pub fn focused_id(&self) -> Option<&str> {
        self.targets.get(self.focus).map(|t| t.id.as_str())
    }

    /// `None` = no such target. `Some(true)` = focus moved.
    pub fn focus_id(&mut self, id: &str) -> Option<bool> {
        let i = self.targets.iter().position(|t| t.id == id)?;
        let moved = i != self.focus;
        self.focus = i;
        Some(moved)
    }

    /// The id that an arrow key would move to. Does not move focus.
    pub fn step(&self, dir: Dir) -> Option<&str> {
        let rects = self.rects();
        focus::next(&rects, self.focus, dir).map(|i| self.targets[i].id.as_str())
    }

    pub fn rects(&self) -> Vec<Rect> {
        self.targets.iter().map(|t| t.rect).collect()
    }
}
```

This was the sketch. The built version is `crates/app/src/nav/mod.rs`. `nav/scroll.rs` also replaces three copies of the same helper in Googlebook's `show.rs`, `collections.rs` and `sports.rs`.

### Tasks

1. Add `nav/mod.rs` and `nav/scroll.rs`, with tests.
2. Add `mod nav;` to `main.rs`.
3. Switch Googlebook to `FocusSet`. Its pages keep their own id names.
4. Float uses `nav::Target`, and its row movement is now `nav/rows.rs` (`Go::Dock` became `Go::Below`). Its focus moved in step 6; `tv_nav` only gets a copy of the number.

### Tests

- Focus stays on the same id when rows are added above it
- A missing id falls back to the start target
- A new screen starts on its start target
- Focus follows when the start target moves while a page loads
- An arrow with nothing in that direction returns `None`
- `keep_visible`: move the existing Googlebook test

### Done when

- [x] All existing Googlebook tests pass
- Googlebook was never checked by keyboard and mouse after the move. Step 5 removed it, so check Float instead
- [x] `nav/` doesn't mention any dashboard

---

## Step 2: Shared Settings with big buttons

**Branch:** `feature/unified-base`, with step 1

### What was built

- `src/settings/`: `mod.rs` (state, keys, actions, and each dashboard's screen area), `sections.rs` (the options), `list.rs` (places and scrolling), `rows.rs` (was `settings_rows.rs`)
- `ui/shared/settings.slint`: one `SettingsPage`. Each `shell.slint` passes a `SettingsStyle` with its colors, font, corners and icon backgrounds
- `src/model.rs`: updates a Slint list without rebuilding it. Moved out of Float
- The old pages in `ui/{metro,ps5,orbit,float,cinematic}/settings.slint` and `src/float/settings.rs` are deleted
- Googlebook kept its own page until step 5 removed it
- `settings_snapshots` in `src/bridge/tests.rs` saves pictures of the page: `SNAP_DIR=<folder> SNAP_UI=metro <test binary> --ignored settings_snapshots`

The rest of this step is the plan as it was written.

Googlebook's Settings becomes **the one Settings page for every dashboard**, Float dock included:

- **First screen:** eight big buttons, four across, each with an icon, a name and a one-line summary
- **Inside a section:** full-width rows with a switch, a value or buttons
- **Quit** asks first, with Cancel focused

Picture: `docs/googlebook/concepts/GbookSet3.png` (removed; in commit `22fe4c0`). Follow its layout, but with plain icon backgrounds.

| Card | Opens |
|---|---|
| Display | Dashboard UI, accent, screensaver, startup animation, time format, layout, sleep warning, clear recent apps |
| Accounts | Accounts, weather units and location |
| Streaming sites | Add and edit |
| Sports & Ticker | Show Sports, ticker options |
| Server | Scan libraries |
| Diagnostics | Service health |
| What's new | Release notes |
| Quit tvdash | Confirm |

### What moves

| From | To |
|---|---|
| `settings_rows.rs`: `Row`, the common rows and `activate`. Googlebook and Float already share it | `crates/app/src/settings/` |
| `googlebook/settings.rs`: `SECTIONS`, `section_rows`, `card_summary` and the rest of `activate` | `crates/app/src/settings/` |
| `ui/googlebook/settings.slint` | `ui/shared/settings.slint` |
| `GbSettings`, `GbSetCard`, `GbSetRow` | `SettingsPage`, `SettingsCard`, `SettingsRow` |

### What each dashboard supplies

- Colors, font and corner radius
- **Plain icon backgrounds** that suit it: a circle, square or rounded square in its own colors. Googlebook's cookie, clover and flower shapes don't come along
- The area of the screen the page may use. Googlebook's positions are fixed for its left rail, so they become relative to this area
- Its own extra rows, for example Cinematic's Backdrop motion

Everything else is shared, so a new setting is added once.

### Before building

Compare the shared list with every dashboard that stays, so nothing is lost. The Float dock spec ([`float-dock-build-spec.md`](../float-dock/float-dock-build-spec.md)), §11.2, and the page built from it (`float/settings.rs`) have a fuller list to check against, including hiding and reordering sites, and stopping streams. Check these first, since they are not in Googlebook's rows: **PS5's theme and accent**, **Cinematic's backdrop motion**, and **"Run setup again"** in PS5.

### Order

1. Move it while Googlebook still exists, so there is a working page to compare with.
2. Cinematic next. It has no clock format, temperature unit or weather location today.
3. Then PS5, which has no weather location.
4. Metro and Orbit.
5. Float. Its icon-row Settings (§11 of the Float dock spec) is built and shipped in v1.25.0, so this replaces a finished page: `float/settings.rs` and `ui/float/settings.slint`.

Delete each old settings page as it is replaced.

### Float dock

- The page must fit above the dock, between y 50 and y 842. The two rows of buttons are 636 high, so they fit. Lists inside a section need a shorter window than Googlebook's.
- Keep Float's accent color as one of its own extra rows. It sets the app theme, which the other dashboards use too.
- The dock's Settings shelf (Screensaver, Sleep timer, Dashboard UI, Quit tvdash) stays.

### Done when

- [x] All five dashboards open the same Settings page, in their own colors (from test pictures; not seen on the TV yet)
- [x] No dashboard has a settings page of its own
- [ ] Clock format, temperature unit and weather location work in all five
- [ ] Every button and row works by keyboard, remote and mouse

---

## Step 3: Remove River (done)

Done in `14e66b6`, as part of top menus (PR #34, v1.24.0). There was no separate `feature/remove-river` branch.

- The River code, UI, stub, `ui-river` feature, Space Grotesk font and `river_weather()` are gone
- `dashboard_ui = "river"` loads as Metro, and an old config that still has `river_accent` loads without an error. A test in `core/src/config.rs` covers both
- Searching `crates/` for "river" finds only the Metro alias and that test
- `docs/river/` was removed on 2026-12-26; it is still in git history

**Not checked yet:**

- [ ] The picker shows the remaining dashboards on screen, with no gap

---

## Step 4: Remove GNOME

**Branch:** `feature/remove-gnome`, on top of `feature/unified-base`

### What was built

- The shared parts have neutral names, as in the table below, in a commit of their own
- GNOME's code, pages, stub, feature, picker preview and startup animation are gone. So is what only GNOME used: the random app picks, the short date, and a few unread fields in `state.slint`
- `nav/scroll.rs` has `wheel()` (the wheel over a list or grid) and `nav/decades.rs` has the decade rows. **Nothing uses them yet**; they are for step 6. Focus in view was already in `nav::scroll::keep_visible`
- `focus_browse_item` in `bridge/library.rs` stayed for Googlebook. Step 5 removed it

The rest of this step is the plan as it was written.

> **Careful:** "gnome" in the code also means the **GNOME desktop** that tvdash runs on. Do not delete by searching for the word. Leave these alone: `displays.rs` (Mutter display settings), `setup/f12.rs` (the F12 shortcut), `portal.rs`, `hotkey.rs`, `secrets.rs`, `player/browser.rs` and `packaging/install.sh`.

### First: rename the shared parts

Orbit, Googlebook, Cinematic and Float use these, so they move before anything is deleted. Make this its own commit.

| Now | Becomes | Used by |
|---|---|---|
| `GnomeNav.hero-page` | `HomeState.hero-page` | Orbit, Googlebook, Cinematic (in `tv_nav.rs`), Float (`float/home.rs`) |
| `GnomeNav.preview-collection` | `Library.preview-collection` | Googlebook, Float (`float/collection.rs`, `float/collections.rs`) |
| `gnome_collection_order` in `callbacks.rs` | `collection_order` | Googlebook |

### Save for later

| Piece in `tv_nav.rs` | Goes to |
|---|---|
| `gnome_list_first` and the mouse wheel rules in `gnome_list_scroll` | `nav::scroll`, for lists and grids |
| `gnome_coll_rows` (decade grouping) and its tests | A shared helper, merged with Googlebook's version in step 5 |

If step 1 isn't done yet, move these into `nav/scroll.rs` anyway.

### Then remove

- `ui/gnome/`, `ui/stubs/gnome.slint` and the `ui-gnome` feature
- Every `gnome_*` function in `tv_nav.rs`, about 2,200 lines, and the branches that call them
- `GnomeNav`, `GnomeApp` and `GnomeCollRow` in `state.slint`, plus the code that fills them in `bridge/home.rs` and `clock.rs`
- `gnome_focus_shelf`, `gnome_focus_browse` and `gnome_focus` in `bridge/library.rs`, if nothing else calls them
- The picker preview, the startup animation, and the entries in `config.rs`, `laptop.slint`, `app.slint` and `setup/look.slint`

`gnome` loads as Metro, in **both** the serde aliases and `parse()`. Keep the Inter fonts. `docs/gnome/` was removed on 2026-12-26; it is still in git history.

### Tests

- `dashboard_ui = "gnome"` loads as Metro
- Orbit and Cinematic Home still show Episodes for a show and Details for a movie
- The F12 shortcut and choosing the TV output still work

### Done when

- [x] `GnomeNav` and the `gnome_*` functions are gone
- [x] The remaining "gnome" matches are the desktop or the Metro alias

### Design ideas kept on the list

Details panel that follows focus, season grid and live score widgets. None is part of this step.

---

## Step 5: Remove Googlebook

**Branch:** `feature/remove-googlebook`, on top of `feature/remove-gnome`

### What was built

- Moved first, in a commit of its own: `last_used` is in `format.rs`, and the list of decades is `nav::decades::decades`, which Float now uses instead of its own copy
- **Fonts:** only Googlebook loaded Inter Bold and ExtraBold, but the shared screens and other dashboards use those weights. `ui/theme.slint` loads them now
- Googlebook's code, pages, stub, feature, accent, picker preview and startup animation are gone. So is what only Googlebook used: the ticker panel in Settings, its helpers in `bridge/library.rs` and `bridge/info.rs`, `collection_order`, `Library.browse-status` and `tint-accent`
- `ui/shared/ticker_settings.slint` only had the "Skip the ticker in" list left, so it is now `ticker_skip.slint`
- Googlebook's buttons for each year of a big decade were not kept. They are in git before this step (`googlebook/collections.rs`) if step 6 wants them

The rest of this step is the plan as it was written. It waited for steps 1 and 2 to be in use by another dashboard.

### Save first

| Piece | Goes to | Used by |
|---|---|---|
| Focus code | `nav/` (step 1) | Everyone |
| Settings | `settings/` (step 2) | Everyone |
| `apps::last_used` ("2 h ago") | Shared text helpers | **Float calls it** (`float/apps.rs`, `float/mod.rs`), so removing it early breaks Float |
| Decade grouping | Shared, merged with GNOME's version | Collections pages |

### Then remove

- `src/googlebook/`, `ui/googlebook/`, the stub, `ui-googlebook`, `GooglebookAccent` and `googlebook_accent`
- The same registration points as River. `14e66b6` shows them all
- `googlebook` loads as Metro, in both the serde aliases and `parse()`

**Keep:** the Inter fonts, which other dashboards use. `docs/googlebook/` was kept at first, then removed on 2026-12-27. It is in commit `22fe4c0`.

---

## Step 6: Move the five dashboards

One branch per dashboard. For each: list its buttons as named targets, move what OK does from numbers to names, then delete its position tables from `tv_nav.rs`.

| Order | Dashboard | Why here |
|---|---|---|
| 1 | Float | It already lists named targets. Swap its own `Target` for the shared one, and decide whether `float/nav.rs` stays Float's or moves to `nav/` |
| 2 | Cinematic | Least navigation code of the five |
| 3 | PS5 | Straightforward grid pages |
| 4 | Metro | The default, so move it once the pattern is proven |
| 5 | Orbit | Rings need special arrow moves |

Details get written when each one starts.

### Float: what was built

Branch `feature/float-shared-focus`. Tests pass; not yet checked on screen.

- `src/dashboards.rs`: the `Dashboard` trait, with what a dashboard handles itself (its pages, keys, wheel, opening a collection). `tv_nav` asks for the current one instead of calling Float by name. The other four can move to it one at a time
- Float keeps its focus in `nav::FocusSet`, by name. `tv_nav` still keeps the stack of pages, and gets a copy of the focused number so Back can find it again
- Float's position tables and special cases are gone from `tv_nav.rs`
- `float/nav.rs` stays Float's: it is the poster grid's sizes and pills. The row movement was already shared, in `nav/rows.rs`
- A button without an action fails the tests. `float::press_all` presses OK on everything on a page, for every Float page with buttons
- Fixed on the way: the Library could open from the dock with nothing focused, and the arrows then did nothing
- Checked by sending the same 18,000 random steps to the old and new code. The only 15 that differed were that bug
- Left for step 7: `settings/mod.rs` still checks for Float by name, for its quit dialog and its screen area

### Cinematic: what was built

Branch `feature/cinematic-shared-focus`. Tests pass; not yet checked on screen.

- `src/cinematic/mod.rs` keeps the focus and decides where the arrows go. `pages.rs` lists what each page has and what OK does. The mouse uses the same actions, so a click and OK can't differ any more
- Before this, most buttons couldn't be reached by remote, and some that could did something else than they showed: OK on a Library poster changed the tab, and OK on a Show's first episodes could change the season. Now every button works by remote: tabs, letters, seasons, filters, "‹ Library", Trailer, From start, Play next, the order, Add site
- A page's list (posters, episodes, apps, games) keeps its selected item while a button has focus, and the title card stays about it. Going back into the list returns to it
- ▲ ▼ into a row of tabs, letters, seasons or filters go to the chosen one. Seasons and filters scroll when there are more than fit
- A Show opens on the next episode to watch, as `docs/cinematic/` says. Play in the Library plays; it used to open the title's page
- On a Movie, Show or Collection page ▲ ends at "‹ Library". It used to go to a menu that isn't shown there
- Clicking a day on Information opened an empty weather card, so days can't be clicked now. The hourly card from `docs/cinematic/` was never built
- Shared for the next ones: `FocusSet::settle` (where focus goes when a page opens or its list changes), which Float uses too, and default answers in the `Dashboard` trait
- Checked with `cinematic::tests::by_remote`, which also presses every button, and with 18,000 random steps in which focus was never lost. Float did exactly the same as before over its own 18,000
- `cinematic_snapshots` (ignored by default) draws every page as a picture

### PS5: what was built

Branch `feature/ps5-shared-focus`. Tests pass; not yet checked on screen.

- `src/ps5/mod.rs` keeps the focus and decides where the arrows go. `pages.rs` lists what each page has and what OK does. `menu.rs` is the page menu, moved out of `tv_nav.rs`. The mouse uses the same actions as OK
- `ui/ps5/state.slint` and `focus.slint` hold what every PS5 page shares: the focused button's name, the yellow ring, the click area and a list that keeps the focused item in view
- A collection's page focuses its movies, its order and "Hide watched", not only its two buttons. Opened from a movie, it starts on that movie
- Also reachable by remote now: the season list, the filter list on Sports, and the stream and stats links of each event
- Home starts on the tiles. OK on a tile does what its main button does
- ◀ ▶ along a Movie's tabs and the seasons over the episodes switch right away
- Pointing at something moves the focus there, so there's only ever one ring
- Fixed on the way: Delete in Search didn't delete, and "From S1 · E1" didn't start at the first episode
- "Watching now" in the Library is plain text for now. It opened a list that no dashboard draws, and that list then took every key
- Shared for the next ones: `FocusSet::by_rows` (▲ ▼ don't skip a row that has nothing straight above or below)
- Checked with `ps5::tests::by_remote`, which also presses every button, and with 18,000 random steps in which focus was never lost
- `ps5_snapshots` (ignored by default) draws every page as a picture

### Metro: what was built

Branch `feature/metro-shared-focus`. Tests pass; not yet checked on screen.

- `src/metro/mod.rs` keeps the focus and decides where the arrows go. `pages.rs` lists what each page has and what OK does. Metro's tile numbers, key handling and scrolling are out of `tv_nav.rs`, so only Orbit, Settings and the pickers still use numbers there
- `ui/metro/state.slint` and `focus.slint` hold what every Metro page shares, like PS5's. The list that keeps the focused item in view is now `ui/shared/focus_scroll.slint`, used by both
- The section names at the top work as before. Pages without them (Movie, Show, Collection, Search) have "‹ TVDASH · …", which is now a button: ▲ from the top reaches it
- Also reachable by remote now: a Movie's tabs, cast and extras, a Show's seasons, every game and league on the Scoreboard, and the links of each event
- Search shows all five groups of results, not only one, and a result opens beside the keys with its buttons
- A Movie's "···" is now "mark watched". Its Extras tab is only there when it has extras
- A collection opened from a movie starts on that movie. "play next" is only there when there is a next one
- Back from Browse all goes to the Library, not to Home
- A list goes back to its top after another sort, season or letter, and going up to the first item shows the heading above it too
- Checked with `metro::tests::by_remote`, which also presses every button, and with 18,000 random steps in which focus was never lost
- `metro_snapshots` (ignored by default) draws every page as a picture
- Not built: Competitions has no schedule filter or page buttons, so only its first page can be reached. A show's trailer isn't on its page. Library shelves show 6 titles, although the page has room for two rows ([`metro-build-spec.md`](../metro/metro-build-spec.md) §8.3 asks for rows that scroll)

### Orbit: what was built

Branch `feature/orbit-shared-focus`. Tests pass; not yet checked on screen.

- `src/orbit/mod.rs` keeps the focus and decides where the arrows go. `pages.rs` lists what each page has and what OK does. `wheel.rs` only draws a Show's rings, and `orbit_ring.rs` the games on Sports
- `tv_nav.rs` keeps the page stack, the menu, the pickers and Settings. `dashboards::current` always gives a dashboard now, so there is no old path left for one that hasn't moved
- `ui/orbit/state.slint` and `focus.slint` hold what every Orbit page shares, like Metro's
- The menu's white pill is the section you came from, and the ring around it is focus. ▲ from the top of a page goes to the menu, also on Movie, Show, Collection and Search, where "‹ Back" comes first
- Also reachable by remote now: a Movie's cast, crew and extras, the links below the game in the middle of Sports, the second list and the page buttons of Competitions, and the buttons of an open search result
- Movie's "···" menu is now a "Mark watched" pill. Collection has a "Hide watched" pill. A Show opens on the next episode to watch
- The Library's selected title has a fainter ring while something else has focus. ▼ from the shelf reaches the screensaver and sleep buttons, and "Watching now" is only text
- Search shows all five groups of results
- Checked with `orbit::tests::by_remote`, which also presses every button, and with 18,000 random steps in which focus was only gone where there is nothing to press: Information, and Collections without any. ▲ still goes to the menu there
- `orbit_snapshots` (ignored by default) draws every page as a picture

### Done when

- [x] `tv_nav.rs` has no dashboard names in it (its tests still name some)
- [x] No numbered button cases are left for the dashboards. The pickers still go by number
- [x] A test checks that every button on every page of all five does something: each dashboard's walk calls `press_all` on its pages

---

## Step 7: Registry, shared text and big files

Counted on 2026-12-25 at `1559899`. Four parts, each on its own branch and usable without the next one.

| Part | What | Branch | Size |
|---|---|---|---|
| 7a | One registry of dashboards | `feature/dashboard-registry` | Medium |
| 7b | Shared text | `feature/shared-words` | Small |
| 7c | Split the big files | `feature/split-files` | Large, but only moves |
| 7d | One copy of the focus code the pages share | `feature/page-focus` | Medium, optional |

### Before starting

- [ ] Check steps 1 to 6 on the TV, with [`tv-checklist.md`](tv-checklist.md)
- [x] Merge the stacked branches into `development`. 7c moves most of the app's code, so a fix made on an older branch afterwards would be hard to merge
- [x] Turn the random walk used in step 6 into a permanent test for all five dashboards: `src/walk.rs`. A short walk always runs, longer ones and a record to compare are set with `WALK_STEPS`, `WALK_SEED` and `WALK_OUT`

`feature/android` changes only `crates/app/Cargo.toml` under `crates/`, so it isn't in the way.

### 7a: One registry. What was built

- **`dashboards.rs`**: `ALL`, `of`, `current`, and an `Info` per dashboard with plain data. `Info` sits in the dashboard's own `mod.rs`. What a dashboard does is in the `Dashboard` trait: besides what it had, `wire`, `settings_rows`, `settings_ok`, `theme_name`, `ask_quit`, `dialog_open`, `on_minute`, `sports_changed` and `information`
- **`core`**: one table, `DASHBOARDS`, for ids, old ids, names and texts. `next` and `label` weren't used and are gone
- **Moved out of `orbit/`** to `bridge/`: `rings`, `library_rail` and `home_rows` (recently played and tonight). `LETTERS` is in `bridge/browse.rs`. `counts` never had anything in it and is gone
- **One preview** in `ui/shared/dash_preview.slint`, for the picker and first start
- **A test** in `dashboards.rs` searches the Rust and Slint source for dashboard names. The ticker's "float" style is the one exception
- What to add for another dashboard is in [`../new-dashboard.md`](../new-dashboard.md)

`Info` differs a little from the shape below: titles to load follow from the titles shown, and sports days is a yes or no.

### 7a: The plan

**Before:** a dashboard's name is checked all over the shared code. Adding or removing one means finding every place.

| Where | What depends on the dashboard |
|---|---|
| `core/src/config.rs` | `ALL`, `as_str`, `name`, `sub`, `description`, `parse`, `next`, and the old names twice (`serde` alias and `parse`) |
| `dashboards.rs`, `bridge/display.rs`, `intro.rs` | Which one is on screen, which are built in, which intro plays |
| `callbacks.rs` | Five `wire` calls. Float and Cinematic have no Search to open from an empty Home, and Float has none for a person's titles. PS5 opens a selected title differently |
| `shell_tv.rs` | The order of the menu (Cinematic) |
| `settings/mod.rs`, `settings/sections.rs` | The space Settings may use, theme names, extra rows, Float's quit question |
| `bridge/library.rs` | Titles per shelf, who uses the shelf rail, who uses `Browse` (11 checks) |
| `bridge/home.rs`, `bridge/movie.rs`, `controller.rs` | Page button while something plays, a Movie's first tab, days of sports to load |
| `ui/laptop.slint`, `ui/setup/look.slint`, `ui/shared/dashboard_picker.slint` | Background, font, shell, and two separate sets of preview drawings |

**Shape:** plain data for what differs, and the existing `Dashboard` trait for what it does.

```rust
// crates/app/src/dashboards.rs
pub struct Info {
    pub ui: DashboardUi,
    pub built_in: bool,               // cfg!(feature = "ui-…")
    pub tabs: &'static [Tab],
    pub settings_area: Rect,
    pub shelf: Shelf,                 // titles shown, titles to load, uses the rail
    pub movie_tab: &'static str,
    pub has_search: bool,
    pub sports_days: SportsDays,
}

pub trait Dashboard {
    fn info(&self) -> &'static Info;
    fn wire(&self, laptop: &LaptopWindow);
    fn settings_rows(&self, laptop: &LaptopWindow) -> Vec<Row>;
    // … what it has now
}

pub static ALL: [&(dyn Dashboard + Sync); 5] = [/* … */];
pub fn of(ui: DashboardUi) -> &'static dyn Dashboard;
```

- `Info` has to be data, not methods that read the window: `bridge` asks for it while its own state is borrowed, and `controller.rs` has no window at all
- Name, description and old names stay in `core`, in one table that `parse`, `next` and `serde` all use
- Fields are named after what they mean (`has_search`), never after a dashboard

**Tasks, one commit each**

1. `core`: one table for the names. Old names in one place
2. `dashboards.rs`: `Info`, `ALL` and `of`. Move `enabled_uis`, `Tab::order`, the Settings area and the `wire` calls onto it
3. Shelf sizes, `Browse`, first Movie tab, Search and sports days: replace each check in `bridge/`, `callbacks.rs` and `controller.rs`
4. Settings: theme names and extra rows go to their dashboard
5. Move what others use out of `orbit/`: `rings`, `letters`, `library_rail`, `counts`, and from `home` the recently played and tonight rows. Rename the bridge's `orbit_rail_*`, `orbit_cell_*` and `orbit_browse_*` to match
6. Slint: one `DashPreview` for the picker and first start

**Not possible in Slint:** choosing a shell from a list. `laptop.slint` keeps one line per dashboard for the shell, one for the background and one for the font. `build.rs`, the stub and the Cargo feature stay too.

**Found on the way, own commits**

- First start has no preview drawing for Cinematic, so its card is a black box. Task 6 fixes it
- An unknown `dashboard_ui` in the config file stops the whole file from loading, while `parse` falls back to Metro. Let both fall back

**Done when**

- [x] No dashboard name is checked outside its own folder, `dashboards.rs`, `core/src/config.rs` and `intro.rs`. A test searches the source for it
- [x] A new dashboard needs: its folder and stub, one entry in `core`, one in `dashboards.rs`, its Cargo feature and `build.rs` line, its lines in `laptop.slint`, an intro and a preview. This list goes in `docs/`
- [x] The walks give the same result as before (three walks of 6,000 steps in each dashboard). In Orbit one unused number differs: "added this week" is now cut to the 10 titles of a shelf, which is also the most that is ever loaded

### 7b: Shared text

**Built.** The first commit moved 73 texts to `Words`, in `ui/shared/words.slint`, and nothing changed on screen. The second made the texts in the table below the same, and added "No games on this day". `build.rs` makes Rust constants of the same file (`words::FROM_START`), instead of reading them from the window as planned below: many labels in Float are made where there is no window. The test that searches for them is in `src/words.rs`.

**Before:** about 60 texts were written out in two or more dashboards, and some meant the same but differed:

| Meaning | Texts before | Now |
|---|---|---|
| Play from the beginning | From start, From the start | From start |
| Seen | Watched, ✓ watched, ✓ Watched | ✓ Watched. Float's tags and Orbit's legend keep a plain "Watched" |
| No forecast, scores or schedule | "… unavailable" in PS5, Orbit and Cinematic only | … unavailable |
| No games | No games, No games on this day, no games today | No games on this day for scores, No games in Orbit's schedule |
| Being loaded | Loading, Loading…, Loading scores…, loading scoreboard… | Loading … with what it is |

**Shape:** a Slint global `Words` in `ui/shared/words.slint` with `out` properties, such as `Words.from-start`. Rust reads the same ones with `laptop.global::<Words>()`, so each text exists once. Metro and headings change the case themselves with `.to-lowercase()` and `.to-uppercase()`.

**Goes in:** a text used by two or more dashboards for the same thing: buttons, tabs, groups in Search, and what a page says when it's empty, loading or failed.
**Stays out:** a text only one dashboard has, hints about its own layout ("↑ ↓ letters"), and anything built with a number or time. Those belong in `format.rs`, where Orbit's own "left" texts can go too.

**Tasks**

1. Add `Words` and move the texts that are already the same. Test pictures must not change
2. Change the ones that differ, in a second commit, once the table above is agreed

**Done when**

- [x] No text from `Words` is written out in a dashboard. A test searches for them
- [x] The first commit changes no picture
- [x] The second changes only the texts in the table

### 7c: Split the big files

**Built.** Every file in the table is split. The largest are now `bridge/mod.rs` (about 1,090 lines, with `apply` and the state), the controller's end-to-end tests (910) and `saver/mod.rs` (850). Everything else is under 750. The code was moved by a script and compared line by line with the old files: only imports, visibility and module paths changed, and three headings with nothing left under them went.

- `on_command` moved to `controller/commands.rs` as it was. Its longer cases are not methods yet, as that would be a rewrite
- The screensavers' drawing went to new files next to their rules: `guess_ui.rs` next to `guess.rs`. Now showing has its own file
- The end-to-end tests of the controller must not run on a computer with tvdash signed in: they use the real keyring and sign out. Five of the eight fail, and already did before this

Only moves: no renames, no rewrites, one file per commit, so `git log --follow` and `git blame -C` still work. Aim for under about 800 lines. The tests go in their own file next to the code.

| Order | File | Lines | Into |
|---|---|---|---|
| 1 | `tv_nav.rs` | 1665 | `tv_nav/`: page stack and menu, keys, pickers, tests (about 600 lines) |
| 2 | `bridge/library.rs` | 1978 | shelves and rail, show page, collection, focus panel |
| 3 | `bridge/mod.rs` | 1550 | `apply` stays. Sports and the scoreboard go to `bridge/sports.rs` |
| 4 | `callbacks.rs` | 1661 | `callbacks/`: library, player, watch, accounts and setup, sleep |
| 5 | `controller.rs` | 5360 | `controller/`: library, playback, sites, accounts, sports, sleep, server, tests (about 1300 lines) |
| 6 | `ui/state.slint` | 1722 | `ui/state/`: one file per subject. `state.slint` exports them again, so the 124 files that import it don't change |
| 7 | `saver/mod.rs` | 2124 | one file per kind of screensaver, next to the ones that have one |
| 8 | `float/sports.rs`, `float/mod.rs` | 1539, 1224 | lanes and scoreboard; focus and drawing |

- `controller.rs` is one `impl` of about 3,500 lines. Rust allows several, so each new file gets `impl Controller { … }`. `on_command` is 634 lines with a case per command: it keeps the cases, and the longer ones become a method in the file for their subject
- Left alone: `media/plex.rs`, `core/config.rs`, `ticker.rs` and `setup/mod.rs`. Each is about one thing
- This doesn't make builds smaller. Memory goes to the generated Slint code, and a crate is compiled as one

**Done when**

- [x] The files above are split, and every commit builds
- [x] The number of tests is the same before and after (330 and 15 that only run when asked)

### 7d: One copy of the page focus code (optional)

Not in the original step 7. Step 6 left four dashboards (Metro, PS5, Orbit, Cinematic) with nearly the same code around `FocusSet`: `used`, `point_at`, `activate`, `current`, `wire`, `press_all`, and most of `sync` and `publish`. Fourteen function names are in all four, and a fix to one has to be made four times.

**Built**, for Metro, PS5 and Orbit instead of Metro and Cinematic. `nav::page::PageFocus<V>`, where `V` is the dashboard's list of pages, holds the focus, `fresh`, `selected`, `from_movie` and `results`. It does the keeping and restoring (`enter`, `land`, `used`), and finds the way into a list (`into_list`, `number`). A dashboard supplies its targets, where a page starts, what to fall back on, the arrows and what OK does.

- PS5's open lists and Orbit's rings needed no special case. Both hand over one id that focus should go to first (`want`), and keep the rest of their state next to `PageFocus`
- **Cinematic keeps its own.** Its list and buttons are separate, a selection lasts for one letter or season, and it's only remembered once the page was used. Sharing that would need options in the shared part
- Float keeps its own too, because its dock and guide work differently
- `wire`, `current` and `activate` stay in each dashboard: they name its own Slint global and pages

**Done when**

- [x] The walks give the same result as before
- [ ] The code is shorter in total. **Not reached:** the dashboards lost 83 lines of code, and the shared part has about as many. What it brings is one place to fix, with its own tests

### Order

7a first, because it changes what's in the files that 7c splits. Then 7b, 7d and 7c. If 7d is dropped, nothing else changes.

### Checks for every part

- The full test suite with all five dashboards, and a check with only one switched on
- The random walks compared with the ones from before the part
- Test pictures compared with the ones from before, except where a change is meant
- On the TV: every page of every dashboard once, after 7a and after 7d. After 7c, play something, open a streaming site, and sign in

### To decide

| Question | Suggestion |
|---|---|
| Is 7d part of this? | Yes. Start with Metro and Cinematic, and stop there if the others don't fit |
| The wording in 7b's table | As suggested there |
