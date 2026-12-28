# tvdash v1: decision log

Started 2026-12-24. Goal: a unified base instead of one-offs. The build spec is [`build-spec.md`](build-spec.md). A step goes in there once its decision is made here.

v2 (Android) is separate and lives on `feature/android`.

## Decided

| # | Date | Decision |
|---|---|---|
| 1 | 2026-12-24 | v1 stays the desktop TV app. Android is v2 and separate |
| 2 | 2026-12-24 | Clean up the code so it is unified instead of one-off |
| 3 | 2026-12-24 | Keep a build spec and this log as we go |
| 4 | 2026-12-24 | **Remove River.** A saved `river` setting opens Metro. Merge top menus first, since it adds a River menu. **Done** in v1.24.0 (`14e66b6`) |
| 5 | 2026-12-24 | **Remove Googlebook** as a dashboard. **Done** on `feature/remove-googlebook` |
| 6 | 2026-12-24 | **Keep Googlebook's Settings page** with its big buttons |
| 7 | 2026-12-24 | **Keep Googlebook's unified code** as the base for the other dashboards |
| 8 | 2026-12-24 | **The big-button Settings is universal.** Every dashboard uses it, Float dock included. This replaces Float dock's icon-row Settings, which has since shipped in v1.25.0 |
| 9 | 2026-12-24 | **Plain icon backgrounds** in the shared Settings, not Googlebook's shapes |
| 10 | 2026-12-24 | **Remove GNOME.** Shared parts are renamed and moved out first. **Done** on `feature/remove-gnome` |

**Dashboards that stay:** Metro, PS5, Orbit, Float, Cinematic.

Because of 6 and 7, Googlebook is removed only after those parts have been moved out and another dashboard uses them.

## Open

| # | Question | Notes |
|---|---|---|
| Q3 | Jellyfin code: keep or remove? | **Answered 2026-12-27: removed.** Plex is the only media server |
| Q4 | Any unpushed changes beyond Float dock and top menus? | Matters if they touch `tv_nav.rs` |
| Q8 | Do any of the GNOME design ideas below get used? | Not needed for the cleanup |

## Closed

| # | Question | Outcome |
|---|---|---|
| Q5 | Finish Float dock before the shared base, or start without it? | Float dock was finished first. It was merged into `development` on 2026-12-24 (PR #35, v1.25.0) |

## Worth saving from GNOME

**Shared code, move out before GNOME is removed.** Orbit, Googlebook, Cinematic and Float use `GnomeNav.hero-page`. Googlebook and Float also use `preview-collection`.

- Home item type and collection preview, under a neutral name
- Scrolling lists: keep the focused row in view, mouse wheel, rows and grids
- Decade grouping (Googlebook has its own version, so merge the two)
- Text field that hands the arrow keys back to the remote

**Design ideas for other dashboards, none chosen yet**

- Details panel that follows focus
- Season grid, two across
- Live score widgets

**Goes with GNOME:** workspace rail, left dash, window frames, workspace startup animation.
