# Beam on TV

[Remote controls and startup options](../running.md#beam-in-tv-mode) · [Build spec and TV checklist](beam-build-spec.md#to-check-on-the-tv)

The pictures below come from the app's offscreen tests. They use sample data and color
blocks for artwork. The [design references](screens/) show the intended artwork.

## Home, Apps and Information

![Home with the clock and rays, the Apps grid and Information while charging](pages/home.jpg)

## Library and title pages

![Library, Browse all, Movie and Show](pages/library.jpg)

## Collections

![Collection tray, year selector and decade selector](pages/collections.jpg)

## Sports and Settings

![Scoreboard, Competitions, Settings and Display](pages/sports-settings.jpg)

## Startup

![The rotating tray, artwork reveal, unfolding rays and Home](pages/opening.jpg)

## Reproducing the checks

Use the [memory limits in the build spec](beam-build-spec.md#memory-capped-commands).
The Beam tests run with the Cargo feature `ui-beam`. The two `walk::beam` tests
exercise the remote, pointer and wheel with the shared Sports setting on and off.
Set `WALK_SEED` and `WALK_STEPS` to repeat a longer run.

To capture the page pictures, set `SNAP_DIR` to an existing directory and run the
ignored `beam::tests::` tests with one test thread. For the shared Settings pictures,
run `bridge::tests::settings_snapshots` with `SNAP_UI=beam`. The Home test compares
the final opening frame with the unanimated page pixel by pixel.
