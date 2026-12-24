# tvdash v1: unified base build spec

Started 2026-12-24 against `development` at `3038139` (v1.23.0). **This grows as decisions are made** in [`decisions.md`](decisions.md).

**Goal:** Googlebook's way of working becomes the base for every dashboard. Googlebook's look goes away.

**Dashboards that stay:** Metro (default), PS5, Orbit, Float, Cinematic.
**Being removed:** River, GNOME, Googlebook. Each one's saved setting opens Metro.

## Status

| Step | What | State | Depends on |
|---|---|---|---|
| 1 | Shared focus code (`nav/`) | **Ready to build** | Nothing. No overlap with the open branches |
| 2 | Shared Settings with big buttons | **Ready to build** | Step 1. Easier after 3 and 4, since there are fewer pages to replace |
| 3 | Remove River | **Ready to build** | Top menus merged |
| 4 | Remove GNOME | **Ready to build** | Top menus merged |
| 5 | Remove Googlebook | Drafted | Steps 1 and 2, and one other dashboard using both |
| 6 | Move the five dashboards onto the shared base | Order set, details per dashboard to come | Steps 1 and 2 |
| 7 | One registry, shared text, split big files | Not written | Step 6 |

**Suggested order:** 1, merge top menus, 3, 4, 2, 5, 6, 7. Float dock can carry on throughout; bring `development` into it after each step.

## Ground rules

- Move code without changing how it looks or behaves. Bug fixes go in their own commits.
- One step per branch. Step 1 is built on `feature/unified-base`, the branch that holds this spec. Later steps branch off `development` once step 1 is merged.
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

This is a sketch and has not been compiled.

### Tasks

1. Add `nav/mod.rs` and `nav/scroll.rs`, with tests.
2. Add `mod nav;` to `main.rs`.
3. Switch Googlebook to `FocusSet`. Its pages keep their own id names.
4. Leave Float alone here. `feature/float-dock` has its own `Target`; it switches over after that branch merges.

### Tests

- Focus stays on the same id when rows are added above it
- A missing id falls back to the start target
- A new screen starts on its start target
- Focus follows when the start target moves while a page loads
- An arrow with nothing in that direction returns `None`
- `keep_visible`: move the existing Googlebook test

### Done when

- [ ] All existing Googlebook tests pass
- [ ] Googlebook works the same by keyboard and mouse on every page
- [ ] `nav/` doesn't mention any dashboard

---

## Step 2: Shared Settings with big buttons

**Branch:** `feature/unified-settings`

Googlebook's Settings becomes **the one Settings page for every dashboard**, Float dock included:

- **First screen:** eight big buttons, four across, each with an icon, a name and a one-line summary
- **Inside a section:** full-width rows with a switch, a value or buttons
- **Quit** asks first, with Cancel focused

Picture: `docs/googlebook/concepts/GbookSet3.png`. Follow its layout, but with plain icon backgrounds.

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
| `googlebook/settings.rs`: `SECTIONS`, `Row`, `section_rows`, `card_summary`, `activate` | `crates/app/src/settings/` |
| `ui/googlebook/settings.slint` | `ui/shared/settings.slint` |
| `GbSettings`, `GbSetCard`, `GbSetRow` | `SettingsPage`, `SettingsCard`, `SettingsRow` |

### What each dashboard supplies

- Colors, font and corner radius
- **Plain icon backgrounds** that suit it: a circle, square or rounded square in its own colors. Googlebook's cookie, clover and flower shapes don't come along
- The area of the screen the page may use. Googlebook's positions are fixed for its left rail, so they become relative to this area
- Its own extra rows, for example Cinematic's Backdrop motion

Everything else is shared, so a new setting is added once.

### Before building

Compare the shared list with every dashboard that stays, so nothing is lost. The Float dock spec (`docs/float-dock/float-dock-build-spec.md` on `feature/float-dock`), §11.2, has a fuller list to check against, including hiding and reordering sites, and stopping streams. Check these first, since they are not in Googlebook's rows: **PS5's theme and accent**, **Cinematic's backdrop motion**, and **"Run setup again"** in PS5.

### Order

1. Move it while Googlebook still exists, so there is a working page to compare with.
2. Cinematic next. It has no clock format, temperature unit or weather location today.
3. Then PS5, which has no weather location.
4. Metro and Orbit.
5. Float, when Float dock is ready for it. This replaces §11 and commit 11 in the Float dock spec.

Delete each old settings page as it is replaced.

### Float dock

- The page must fit above the dock, between y 50 and y 842. The two rows of buttons are 636 high, so they fit. Lists inside a section need a shorter window than Googlebook's.
- Keep Float's accent color as one of its own extra rows.
- The dock's Settings shelf (Screensaver, Sleep timer, Dashboard UI, Quit tvdash) stays.

### Done when

- [ ] All five dashboards open the same Settings page, in their own colors
- [ ] No dashboard has a settings page of its own
- [ ] Clock format, temperature unit and weather location work in all five
- [ ] Every button and row works by keyboard, remote and mouse

---

## Step 3: Remove River

**Branch:** `feature/remove-river`, after `feature/top-menus` is merged.

### Delete

- `crates/app/src/river/` and `crates/app/ui/river/`, including the new `menu.slint`
- `crates/app/ui/stubs/river.slint`
- `assets/fonts/` Space Grotesk font and its license. Only River uses it

### Edit

| File | Change |
|---|---|
| `crates/app/Cargo.toml`, `build.rs` | Remove `ui-river` |
| `ui/app.slint`, `ui/laptop.slint` | Remove imports, exports, background, font and page |
| `ui/shared/dashboard_picker.slint` | Remove the preview |
| `core/src/config.rs` | Remove `River`, `RiverAccent` and `river_accent`. Add `river` to the names that load as Metro, in **both** the serde aliases and `parse()`. Fix the `next()` order |
| `tv_nav.rs`, `intro.rs`, `main.rs`, `callbacks.rs` | Remove River branches, including the menu added by top menus |
| `bridge/mod.rs` | Remove `river_weather()`. Nothing else uses it |
| `bridge/library.rs`, `bridge/display.rs` | Remove from the lists |
| `bridge/tests.rs` | Remove the two River tests. Keep the browse rules they check covered through another dashboard |
| `CHANGELOG.md`, `docs/status.md`, `GEMINI.md` | Update |

Keep `docs/river/` as history.

### Tests

- `dashboard_ui = "river"` loads as Metro
- An old config that still has `river_accent` loads without an error

### Done when

- [ ] Searching the code for "river" finds only the Metro alias and its test (and words that contain it, such as "driver")
- [ ] The picker shows the remaining dashboards, with no gap

---

## Step 4: Remove GNOME

**Branch:** `feature/remove-gnome`, after `feature/top-menus` is merged.

> **Careful:** "gnome" in the code also means the **GNOME desktop** that tvdash runs on. Do not delete by searching for the word. Leave these alone: `displays.rs` (Mutter display settings), `setup/f12.rs` (the F12 shortcut), `portal.rs`, `hotkey.rs`, `secrets.rs`, `player/browser.rs` and `packaging/install.sh`.

### First: rename the shared parts

Orbit, Googlebook, Cinematic and Float dock use these, so they move before anything is deleted. Make this its own commit.

| Now | Becomes | Used by |
|---|---|---|
| `GnomeNav.hero-page` | `HomeState.hero-page` | Orbit, Googlebook, Cinematic (in `tv_nav.rs`), Float dock |
| `GnomeNav.preview-collection` | `Library.preview-collection` | Googlebook, and Float dock's Collections page once it's built |
| `gnome_collection_order` in `callbacks.rs` | `collection_order` | Googlebook |

On Float dock, `float/home.rs` reads `GnomeNav`. Update it when `development` is brought into that branch.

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

`gnome` loads as Metro, in **both** the serde aliases and `parse()`. Keep the Inter fonts and `docs/gnome/`.

### Tests

- `dashboard_ui = "gnome"` loads as Metro
- Orbit and Cinematic Home still show Episodes for a show and Details for a movie
- The F12 shortcut and choosing the TV output still work

### Done when

- [ ] `GnomeNav` and the `gnome_*` functions are gone
- [ ] The remaining "gnome" matches are the desktop or the Metro alias

### Design ideas kept on the list

Details panel that follows focus, season grid and live score widgets. None is part of this step.

---

## Step 5: Remove Googlebook

**Branch:** `feature/remove-googlebook`. Not before steps 1 and 2 are in use by at least one other dashboard.

### Save first

| Piece | Goes to | Used by |
|---|---|---|
| Focus code | `nav/` (step 1) | Everyone |
| Settings | `settings/` (step 2) | Everyone |
| `apps::last_used` ("2 h ago") | Shared text helpers | **Float dock already calls it**, so removing it early breaks Float |
| Decade grouping | Shared, merged with GNOME's version | Collections pages |

### Then remove

- `src/googlebook/`, `ui/googlebook/`, the stub, `ui-googlebook`, `GooglebookAccent` and `googlebook_accent`
- The same registration points as River
- `googlebook` loads as Metro, in both the serde aliases and `parse()`

**Keep:** the Inter fonts, which other dashboards use, and `docs/googlebook/`. The v2 Android plan borrows Googlebook's look, so it needs those pictures.

---

## Step 6: Move the five dashboards

One branch per dashboard. For each: list its buttons as named targets, move what OK does from numbers to names, then delete its position tables from `tv_nav.rs`.

| Order | Dashboard | Why here |
|---|---|---|
| 1 | Float | Float dock already works this way. Swap its own `Target` for the shared one |
| 2 | Cinematic | Least navigation code of the five |
| 3 | PS5 | Straightforward grid pages |
| 4 | Metro | The default, so move it once the pattern is proven |
| 5 | Orbit | Rings need special arrow moves |

Details get written when each one starts.

### Done when

- [ ] `tv_nav.rs` has no dashboard names in it
- [ ] No numbered button cases are left
- [ ] A test checks that every button on every page of all five does something

---

## Step 7: Registry, shared text and big files

To be written after step 6.
