# Adding a dashboard

What a new dashboard needs, in the order that keeps the build working. The examples call it `aurora`.

The shared code never asks which dashboard is on screen by name. What differs is in the dashboard's `Info` or its `Dashboard`, and a test in `crates/app/src/dashboards.rs` searches the source to keep it that way. If a new dashboard needs something none of the others do, add a field or a method there.

## Rust

1. **Name:** in `crates/core/src/config.rs`, a value in `DashboardUi` and an entry in `DASHBOARDS`: its id, name and the picker's texts. The order of `DASHBOARDS` is the picker's order. The id is saved in the config, so if it ever changes, the old one goes in `old_ids`.
2. **Code:** a folder `crates/app/src/aurora/` with a `pub struct Aurora` that implements `Dashboard`, `mod aurora;` in `main.rs`, and `&crate::aurora::Aurora` in `ALL` in `dashboards.rs`.
   - `Info` has the order of its menu, the room Settings may use, whether it has a Search page, and how its Library is filled. Every field is explained in `dashboards.rs`.
   - Pages list their targets, and `nav::page::PageFocus` keeps focus on them: it remembers where focus was, and finds it a place when a page changes. `src/metro/` is a good one to start from.
   - Full-screen art comes at the display's size by itself on Home, Movie and Show pages, and through `library_pages::art`. If the Library shows `LibraryLanding`'s backdrop full screen, return true from `library_backdrop`.
   - In Settings › Display it gets the app theme as a row. For its own accents, or its own names for the themes, use `settings_rows`, `settings_ok` and `theme_name`.
3. **Startup animation:** in `crates/app/src/intro.rs`, the skin with its timing. The drawing is in its shell.

## Slint

4. **Shell:** `crates/app/ui/aurora/shell.slint`, with a `theme.slint` for its colors and `state.slint` for its global. Export the global in `app.slint`.
5. **Stub:** `crates/app/ui/stubs/aurora.slint`, an empty shell for builds without it.
6. **`crates/app/ui/laptop.slint`:** the imports, its background and font, and the line that shows the shell. Slint can't pick a component from a list, so this one is by name. Also add its id to the line for Metro, which lists the others.
7. **Preview:** its shapes and background in `crates/app/ui/shared/dash_preview.slint`. The picker and the last step of setup both use it.

   **Texts** that other dashboards have too, such as "From start", come from `Words` in `crates/app/ui/shared/words.slint`. In Rust they are constants: `words::FROM_START`. A test in `src/words.rs` finds the ones written out again.

## Build

8. **Cargo feature:** `ui-aurora` in `crates/app/Cargo.toml`, also in `default`, and its line in `crates/app/build.rs`.

## Tests

9. `crates/app/src/walk.rs`: its buttons and a test. The walk presses keys and clicks in any order, and fails if focus gets lost.
10. Tests in its own folder. `src/orbit/tests.rs` has a walk with the remote and pictures of every page.

`dashboards.rs` checks that it is in `ALL` once and that its menu has every section.
