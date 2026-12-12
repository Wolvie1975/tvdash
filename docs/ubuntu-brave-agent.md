# Agent brief: tvdash doesn't find Brave on Ubuntu

For a coding agent working on the Ubuntu machine where tvdash is installed. Work through
the parts in order. Stop and report back after Part 1. Then do Part 2, and Part 3 only
after the user agrees.

## The problem

Brave is installed on this machine, but tvdash doesn't recognise it. Streaming sites
don't open, and the browser check says Brave is missing.

## How tvdash picks the browser (Linux)

- **Config:** `[browser] binary` in `~/.config/tvdash/config.toml`.
  - The Linux default is the literal command name `brave-browser`
    (`crates/core/src/config.rs`, the `binary:` default).
- **Resolution:** `resolve_binary()` in `crates/player/src/browser.rs`.
  - On Linux, `auto` (or empty) just becomes `brave-browser`. Nothing is searched.
  - Only Windows searches, for Edge, then Chrome (`find_windows_browser`), never Brave.
- **Presence check:** `find_program()` in `crates/app/src/setup/scan.rs`.
  - It looks next to the tvdash binary, then in each `PATH` directory.
  - It calls `dir.join(name).with_extension("")`, which strips anything after the last
    dot. So a Flatpak export named `com.brave.Browser` becomes `com.brave` and is never
    found, even when given as a full path. This is a bug.
- **Launch:** `Browser` in `crates/player/src/browser.rs`.
  - It runs `<binary> --user-data-dir=$HOME/.local/share/tvdash/browser --app=<url> --start-fullscreen --no-first-run`.
  - It also passes `--ozone-platform=x11` and `--window-position`, and loads the Back pill
    extension from `extras/back-pill` or `/usr/share/tvdash/back-pill`.
- **Log:** `~/.local/state/tvdash/tvdash.log`. The previous run's log is `tvdash.log.1`.

Brave's command name depends on how it was installed:

| Install source | Command | Notes |
|---|---|---|
| Brave's apt repo (brave.com/linux) | `brave-browser` (`/usr/bin/brave-browser`) | What tvdash expects; works today |
| Snap (Ubuntu App Center) | `brave` (`/snap/bin/brave`) | Sandboxed, see below |
| Flatpak | `com.brave.Browser` (`/var/lib/flatpak/exports/bin/` or `~/.local/share/flatpak/exports/bin/`) | Sandboxed, and hits the `find_program` dot bug |

Snap and Flatpak Brave are sandboxed. They often can't write to hidden folders in the
home folder, such as `~/.local/share/tvdash/browser`, and they often can't read
`/usr/share/tvdash/back-pill`. Even once tvdash finds them, sign-ins may not stick and the
Back pill may not load.

## Part 1: Diagnose (read-only)

Run these and report the output. Don't change anything yet.

```bash
which brave-browser brave google-chrome chromium 2>&1
ls -l /usr/bin/brave* /snap/bin/brave* 2>&1
snap list brave 2>&1
flatpak list --app 2>/dev/null | grep -i brave
grep -A4 '^\[browser\]' ~/.config/tvdash/config.toml
tvdash --version 2>&1 || dpkg -s tvdash 2>/dev/null | grep -i version
grep -i -E 'browser|brave' ~/.local/state/tvdash/tvdash.log | tail -20
```

Report:
- Which install source Brave came from.
- The exact command path.
- What `[browser] binary` is set to.
- The browser-related lines from the log.

## Part 2: Get it working on this machine

Pick the first option that fits, and confirm it with the user before changing anything
on the system.

1. **Recommended: Brave from its apt repo.** If Brave is a Snap or Flatpak, suggest
   installing the apt build, which gives `/usr/bin/brave-browser` with no sandbox
   limits. The steps are at https://brave.com/linux/. Removing the Snap or Flatpak
   afterwards is up to the user.
2. **Point tvdash at the existing install.** Set the full path in
   `~/.config/tvdash/config.toml`:
   ```toml
   [browser]
   binary = "/snap/bin/brave"
   
   Then restart tvdash, open a streaming site, and check:
   - the site opens full screen on the TV;3mmitt22!
   - a sign-in survives closing and reopening the site;
   - the Back pill appears.

   Report any of these that fail. For Flatpak, this doesn't work until the
   `find_program` bug in Part 3 is fixed.

When Brave asks to enable Widevine (DRM) on first use, say yes. Without it, streaming
sites won't play.

## Part 3: Code fix (only if the user agrees)

Make Linux `auto` search like Windows does.

- **Branch:** start from the latest `development`, or from
  `feature/disable-first-run-setup` if v1.5.1 isn't merged yet. Create a new branch, for
  example `bugfix/linux-browser-detect`.

**`resolve_binary` (`crates/player/src/browser.rs`).** On Linux, when the setting is
`auto` or `brave-browser` and `brave-browser` isn't on `PATH`, try these in order and
return the first one found:
1. `brave-browser`
2. `brave` (covers `/snap/bin/brave`)
3. the Brave Flatpak export: `/var/lib/flatpak/exports/bin/com.brave.Browser`, then
   `~/.local/share/flatpak/exports/bin/com.brave.Browser`
4. `google-chrome-stable`, then `google-chrome`

Leave out `chromium`: it often lacks Widevine (see the module docs). If nothing is
found, log a `warn!` naming `[browser] binary` and return `brave-browser` as today. A
full path the user set themselves always wins. The search needs a PATH lookup in the
player crate. Don't depend on the app crate: write a small helper, or move
`find_program` somewhere both crates can use.

**`find_program` (`crates/app/src/setup/scan.rs`).** Only add the `.exe` extension on
Windows. Never call `with_extension("")` on Linux, so dotted names like
`com.brave.Browser` survive.

**Tests.** Add unit tests next to the existing ones in `browser.rs` (see
`resolve_binary` and `detects_brave`):
- the search order;
- that a configured full path is returned unchanged;
- that a dotted name keeps its dots.

Don't change the Windows behaviour. Its tests must still pass.

## Project rules (from GEMINI.md and the user)

- **Cargo:** don't run `cargo test` or `cargo check` yourself unless the user says so.
  Give the user per-crate commands with `-j 2`, never `--workspace`:
  ```bash
  cargo test -j 2 -p tvdash-player
  cargo test -j 2 -p tvdash -- --test-threads=1
  cargo run -j 2 -- --windowed
  ```
- **Version:** every update batch bumps the version. Ask the user whether it's a patch
  (`1.5.2`) or a minor release. Then update:
  - `Cargo.toml` `[workspace.package] version`, and the `tvdash*` entries in `Cargo.lock`;
  - a new `## vX.Y.Z — YYYY-MM-DD` entry at the top of `CHANGELOG.md` (it feeds the
    in-app What's new);
  - `docs/status.md`, `docs/fedora-install.txt` and `releases/README.md`.
- **Git:** commit or push only when the user asks. Never commit on `development`
  directly.
