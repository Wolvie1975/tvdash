# tvdash: remove Paper, Blades and Control Deck (with Car dash) — spec for a coding agent (2026-12-18)

**What it is:** a removal. Three dashboard UIs and everything that only they use come out of the codebase. tvdash then runs **one dashboard on one screen**, the TV, in one of the remaining UIs.

| Goes | What it is today |
|---|---|
| **Paper** (`ui-paper`, `"paper"`) | Newsprint UI: black ink on warm paper, huge clock, halftone art |
| **Blades** (`ui-blades`, `"blades"`, the `v3/` files) | Side-tab UI; not in the default build any more |
| **Control Deck** (`ui-deck`, `Layout::Deck`) | Steam Deck layout: UI on the Deck panel, content on an external monitor |
| **Car dash** | The Deck's screensaver and startup gauge (`car_dash.rs`, `shared/car_dash.slint`, the `CarDash` global) |

What stays: **Metro** (default), **PS5**, **Orbit**, **Float**, **GNOME**, and River and Cinematic on their own branches. The seven Plex screensavers (four shipped, three on `feature/trivia-screensavers`) are TV screensavers and are not touched.

- **Base:** `development` at `66cde59` (v1.18.0). **Branch:** `feature/remove-paper-blades-deck`. Line numbers are for `66cde59`.
- **Order with the other branches:** this one is independent of `feature/river-ui`, `feature/cinematic-ui` and `feature/trivia-screensavers`. Whichever lands second resolves small conflicts in the same lists (`DashboardUi`, `Cargo.toml` features, `build.rs`, `laptop.slint`, `intro.rs`, `tv_nav.rs`, the picker). The River and Cinematic specs already show the picker *after* this removal.
- Follow `GEMINI.md`: **don't run cargo yourself.** Give Jason the commands in §9 and wait for the results.

---

## 0. Decisions

| Topic | Decision |
|---|---|
| Scope | Remove Paper, Blades and Control Deck **completely**, Car dash included (Jason: "Completely. We're going to stick the dashboard on one screen now") |
| Saved configs | Never an error. `dashboard_ui = "paper"` or `"blades"` loads as **Metro**. `layout = "deck"` or `"auto"` loads as **tv**. Old `deck_*` keys are ignored |
| Running on a Steam Deck | tvdash starts in the normal TV layout like on any other PC (*default*) |
| Two-screen code (`Layout::Dual`, `ui/dual/`) | **Not touched** (*default*). It is already switched off and kept on purpose for a later feature (see the module doc in `crates/core/src/layout.rs`). Ask Jason before removing it |
| Shared code the removed UIs also used | Kept, with comments updated (e.g. `scoreboard_view.rs` is shared with Metro) |
| Version | Minor bump at the end (§8), as with the other removals |

---

## 1. Find first

| # | Question | Why |
|---|---|---|
| F1 | Does anything outside `ui/paper`, `ui/v3`, `ui/deck` import from them? Known: `laptop.slint` imports `V3Theme` and `PaperTheme` (lines 18, 26) for its background and font switch | Those imports go with the mounts |
| F2 | After deleting, does `grep -rn "paper\|blades\|deck\|car_dash\|CarDash\|DashGauge" crates/` return only Plex "On Deck" hits (`show_on_deck`, "On Deck" rows)? Those are Plex's *On Deck* and **stay** | The finish line for §3–§6 |
| F3 | Are `NunitoSans-*.ttf` (Blades) and `RobotoMono.ttf` (Paper) imported anywhere else? (At `66cde59`: no.) | Delete them only if not |
| F4 | Does any test fixture or `examples/snapshot.rs` render Blades, Paper or Deck? (`snapshot.rs` mentions Blades) | Update or drop those cases |

---

## 2. Config and core

`crates/core/src/config.rs`:

| Change | Detail |
|---|---|
| `DashboardUi` | Remove `Blades` and `Paper` from the enum, `ALL`, `as_str`, `name`, `sub`, `description`, `label`. Keep `#[serde(alias = "classic")]` on Metro and **add `"paper"` and `"blades"` as aliases of Metro** (`#[serde(alias = "classic", alias = "paper", alias = "blades")]`), and in `parse` (`"metro" \| "classic" \| "paper" \| "blades" => Self::Metro`) |
| `next()` | Metro → Ps5 → Orbit → Float → Gnome → Metro |
| `DisplayConfig` | Remove `deck_ui_output`, `deck_content_output`, `deck_unplugged` and `default_deck_ui_output` (lines ~154–166, ~961–963). Serde ignores unknown keys, so old configs still load: **check `DisplayConfig` has no `deny_unknown_fields`** |
| Tests | Update the `next()` and `parse` tests (~1328–1341). Replace `deck_display_config_round_trip` (~1428) with a test that a config containing `layout = "deck"`, `deck_ui_output = "eDP-1"` and `dashboard_ui = "paper"` loads as `tv` and `metro` with no error. Add `parse("blades") == Metro` |

`crates/core/src/layout.rs`:

| Change | Detail |
|---|---|
| `Layout` | Remove `Deck`. `parse`: `"tv" \| "dual" \| "deck" => Some(Self::Tv)` |
| `LayoutSetting` | Remove `Auto` and `Deck`; only `Tv` is left. Add serde aliases `"auto"` and `"deck"` to `Tv` (it already has `"dual"`), and the same in `parse` |
| Remove | `DeckUnplugged`, `DmiInfo`, `is_steam_deck`, `resolve_deck_content_output`, the Deck branches of `decide_layout` and their tests. With one setting left, `decide_layout` returns `Layout::Tv`; keep the function (callers stay simple) or inline it, whichever touches less |
| Module doc | Say the layout is always TV; keep the paragraph about `Dual` |

---

## 3. Build and features

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | Remove `ui-blades`, `ui-paper`, `ui-deck` and take them out of `default` → `["ui-metro", "ui-ps5", "ui-orbit", "ui-float", "ui-gnome"]` |
| `crates/app/build.rs` | Remove the three rows (`UI_BLADES`, `UI_PAPER`, `UI_DECK`) and their names from the "needs at least one" message |
| `ui/stubs/` | Delete `blades.slint`, `paper.slint`, `deck.slint` |
| `ui/laptop.slint` | Remove the imports (`V3Shell`/`V3Theme`, `PaperShell`/`PaperTheme`, `DeckShell`), their entries in the background / font switch, and the mounts on lines 66, 70 and 72. Every remaining mount drops `!DeckUi.active &&`. Line 65's catch-all condition drops `!= "blades"` |

---

## 4. Delete these files and folders

| Path | What |
|---|---|
| `crates/app/ui/paper/` | All 23 files |
| `crates/app/ui/v3/` | All 16 files (Blades) |
| `crates/app/ui/deck/` | All 14 files (Control Deck, its face picker and startup) |
| `crates/app/ui/shared/car_dash.slint` | Car dash screensaver and `DashGauge` |
| `crates/app/src/paper/` | `mod.rs`, `crop.rs`, `halftone.rs` |
| `crates/app/src/car_dash.rs` | Car dash refresh and weather flags |
| `crates/app/src/deck_nav.rs` | Deck navigation |
| `crates/app/src/bridge/deck.rs` | Deck wiring |
| `assets/fonts/NunitoSans-*.ttf` | Blades' font (F3) |
| `assets/fonts/RobotoMono.ttf`, `LICENSE-RobotoMono.txt` | Paper's mono font (F3) |

**Keep:** `Oswald.ttf` (Now showing uses it), `JetBrainsMono-*` (the clock picker and the ticker use it), `Inter-*`, `Manrope.ttf`, `OpenSans.ttf`.

---

## 5. Edit these files

### 5.1 Rust

| File | Change |
|---|---|
| `src/main.rs` | Remove `mod car_dash;`, `mod deck_nav;`, `mod paper;`. `--layout` takes `tv` only; `--layout deck` prints a one-line note ("Control Deck was removed; using tv") and carries on. Remove the `Layout::Deck` arm (~641–645). Update `USAGE` |
| `src/bridge/mod.rs` | Remove `pub mod deck;`, `car_dash_weather` (~244–248), and the `paper_backdrops` / `paper_heroes` caches (~168–171) with their `forget_images` handling |
| `src/bridge/library.rs` | In `on_backdrop` (~1957) remove the `smart_crop` lines and both Paper caches; remove the `paper_bd` reads (~503, ~2016) and the Paper art pushes they feed |
| `src/bridge/movie.rs` | Remove the `PaperArt` band crop (~405) |
| `src/bridge/home.rs` | Remove the Paper apps-block halftone (~255–262) and the `paper_heroes` lookup (~608) |
| `src/bridge/display.rs` | Remove the `DashboardUi::Paper` / `Blades` feature checks (~19) and the Control Deck picker entry (~46–53) |
| `src/callbacks.rs` | Remove `bridge::deck::wire` (line 56) and the `ui == "deck"` branch (~491–497) |
| `src/controller.rs` | Remove the `LayoutSetting::Deck => "Control Deck"` label (~1035). **Leave** `show_on_deck` and "On Deck" (Plex) alone |
| `src/displays.rs` | Remove `place_deck` (~390–397), the Deck branches in the layout switch (~249–262, ~290, ~354–359), and `DeckUi` / `DeckUnplugged` from the imports (lines 19, 25) |
| `src/layout.rs` | Remove `read_dmi`, `deck_content_monitor`, and the Deck arguments of `decide_for_host`; update its tests |
| `src/clock_face.rs` | Remove the Deck / Car dash refresh (lines 20–35) and the doc line about it; keep night dimming |
| `src/tv_nav.rs` | Remove `"deck" => Layout::Deck` (~193), `DeckUi.set_active` (~205), the Deck idle branch (~287–288; idle is the TV rule only), `paper_tile_rects` (~3305) and `blades_tile_rects` (~4061), and their arms in the `tile_rects()` dispatch and every other `"paper"` / `"blades"` string check |
| `src/intro.rs` | Remove `Skin::Blades`, `Skin::Paper`, their `From<DashboardUi>` arms and timings (~71, ~75, ~84, ~88). Switch the two tests that use `Skin::Blades` (~391, ~415) to `Skin::Metro` |
| `src/scoreboard_view.rs` | Keep. Change the doc lines that say "Blades and Classic" to "Metro" (lines 1, 321) |
| `examples/snapshot.rs` | Drop the Blades / Paper / Deck cases (F4) |

### 5.2 Slint

| File | Change |
|---|---|
| `ui/state.slint` | Remove the globals `PaperArt` (~1545), `DeckUi` (~1617), `DeckNowPlaying` (~1628), `CarDash` (~1650) and any Paper / Blades-only fields elsewhere in the file |
| `ui/app.slint` | Remove `CarDash` (and any other removed global) from the export list (line 8) |
| `ui/shared/dashboard_picker.slint` | Remove the `"paper"` and `"blades"` preview branches (~132, ~137, ~189, ~248). With five UIs left the picker still uses rows of four (C9 in the River spec) |
| `ui/setup/look.slint` | Remove the Blades and Paper previews (lines 11, 29, 73) |
| `ui/shared/ticker_settings.slint` | Comments only: drop "Paper" (lines 2, 26). If the "remote doesn't reach the pane" switch exists only for Paper, remove it |
| `ui/shared/up_next_card.slint` | Comment only (line 2): "Classic, Blades, and Orbit" → "every UI" |
| `ui/float/settings.slint`, `ui/gnome/settings.slint` | Remove the `choice.id == "paper"` colour arms (e.g. float line 265) |

---

## 6. Docs

- `docs/status.md`: list the UIs that remain; note the removal and the version.
- `docs/new-screensaver/screensavers-build-spec.md`: §8 (Steam Deck and the Car dash) no longer applies. Add a line under its change log: "Control Deck and the Car dash were removed in vX.Y (see `docs/remove-paper-blades-deck/`)".
- Older design notes that describe Paper, Blades or the Deck (`docs/tvdash-blades-ui.md`, `docs/tvdash-two-screen-build.md` and others under `docs/`) **stay as history**. Don't edit them.
- `README` or packaging text that names the removed UIs or `--layout deck`: update it.

---

## 7. What must still work

| Thing | Check |
|---|---|
| Old configs | `dashboard_ui = "paper"` / `"blades"` → Metro; `layout = "deck"` / `"auto"` → TV; `deck_*` keys ignored; no warning dialog |
| Settings › Display › Dashboard UI | Shows Metro, PS5, Orbit, Float, GNOME (each with its preview); cycling with `next()` never reaches a removed one |
| First-run setup | The look page offers the same five |
| Screensavers | All of them still open, close and dim at night in every UI; nothing refers to the Car dash |
| Plex "On Deck" | Continue watching / On Deck rows still load (F2) |
| Builds | Default features, and each UI alone (`--no-default-features --features ui-metro`, `ui-ps5`, `ui-orbit`, `ui-float`, `ui-gnome`) |

---

## 8. Commits

1. `Remove Paper` (UI, `src/paper/`, caches, picker / setup previews, intro skin, nav, font)
2. `Remove Blades` (UI, feature, intro skin, nav, picker / setup previews, font, snapshot)
3. `Remove Control Deck and the Car dash` (UI, layout enum and settings, config keys, displays, callbacks, `car_dash.rs`, `deck_nav.rs`, globals)
4. `Configs: old Paper, Blades and Deck settings load as Metro and TV` (aliases + tests)
5. `Docs: status and screensaver spec`
6. Version bump (**minor**), changelog, per `GEMINI.md`

## 9. Checks

```bash
cargo test -j 2 -p tvdash-core
cargo test -j 2 -p tvdash-media
cargo test -j 2 -p tvdash -- --test-threads=1
cargo build -j 2 -p tvdash
for ui in metro ps5 orbit float gnome; do cargo build -j 2 -p tvdash --no-default-features --features ui-$ui || break; done
grep -rn "paper\|blades\|car_dash\|CarDash\|DashGauge\|DeckUi\|Layout::Deck" crates/   # only Plex On Deck hits may remain (F2)
```

**For Jason on the TV:**

1. Start with a config that says `dashboard_ui = "paper"` and `layout = "deck"`: tvdash opens in Metro on the TV, no error.
2. Settings › Display › Dashboard UI lists exactly five UIs; switching between them works and survives a restart.
3. Screensaver preview in each UI; leave one running for 10 minutes.
4. Library › Continue watching still shows the Plex On Deck items.
5. The binary is smaller than v1.18.0's (note both sizes in the PR).

## 10. Done when

- [ ] No Paper, Blades, Control Deck or Car dash code, assets or features remain (F2 grep is clean).
- [ ] Old configs load without errors, as Metro on the TV.
- [ ] Every remaining UI builds alone and with default features; all tests pass.
- [ ] The dashboard picker and first-run setup offer the five remaining UIs.

## Change log

| Date | Change |
|---|---|
| 2026-12-18 | Spec written. Jason: remove Paper, Blades and Control Deck completely, Car dash included; one dashboard on one screen |
