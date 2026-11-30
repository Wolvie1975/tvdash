# Fedora: sign-ins lost after restart

For the Claude Code session on the Fedora machine. Written from the Windows machine on
2026-11-30, which can't reproduce this. Findings from the Fedora machine are at the end.

## Problem

tvdash v1.3.0 (RPM) on Fedora forgets the Plex and Jellyfin sign-ins after a restart.
Signing in works, and it stays signed in until tvdash or the machine restarts. (TMDB,
Tautulli and the SQL password are typed in by hand, not signed into, and aren't checked at
startup.)

## Already checked (from Windows)

- Tokens are stored through the Secret Service API under the service name `tvdash`
  ([crates/core/src/secrets.rs](../crates/core/src/secrets.rs), `keyring` 4.2.0 in its
  `v1` mode). Since the project started, that file has only had keys added or removed. The
  storage code is unchanged, and the crate version is the same. v1.3.0 and the Windows port
  didn't touch sign-in on Linux.
- At startup, Plex needs both its token and `[plex] server_url` in
  `~/.config/tvdash/config.toml`. Jellyfin needs both its token and `[jellyfin] user_id`
  ([controller.rs](../crates/app/src/controller.rs), `init_plex` / `init_jellyfin`). If
  either is missing, the account shows as not set up.
- If a keyring read fails, tvdash logs `couldn't read from the keyring` (`read_secret`) and
  doesn't retry. A token that simply isn't there (`Ok(None)`) isn't logged at all, so no log
  lines doesn't rule the keyring out.
- Every launch runs a keyring self-test and logs `keyring self-test passed` or
  `keyring self-test failed` ([main.rs](../crates/app/src/main.rs)). A failed save at
  sign-in logs `couldn't store the … token in the keyring` and shows a toast.

## Suspected causes

1. **Automatic login is on.** The Login keyring is unlocked by the password typed at login,
   so with automatic login it stays locked and tvdash can't read the tokens.
2. **No persistent Login keyring, or the default is a session one.** Secrets saved there
   live in memory and are gone after logout or reboot.
3. **The config loses `server_url` / `user_id`**, so the token is never looked at.

## Please diagnose (don't change anything yet)

1. `tvdash --check-keyring`
2. `grep -i -E "keyring|signed in" ~/.local/state/tvdash/tvdash.log*`, plus
   `journalctl --user -b | grep -i tvdash`
3. `secret-tool search --all service tvdash`: report labels and attributes only. Never
   print or paste secret values.
4. `[plex] server_url` and `[jellyfin] user_id` in `~/.config/tvdash/config.toml`.
5. Whether automatic login is on (GDM: `/etc/gdm/custom.conf`, `AutomaticLoginEnable`).
6. Which keyrings exist and which is the default (`~/.local/share/keyrings/`).
7. Which process owns `org.freedesktop.secrets` (`busctl --user list`) and whether it's
   running by the time tvdash starts. How tvdash starts: the RPM only installs
   `/usr/share/applications/tvdash.desktop`; autostart exists only if
   `~/.config/autostart/tvdash.desktop` does.

Run steps 1–4 right after a restart, before signing in again, so the failure is visible.

## Then

Explain the cause and recommend a fix. Ask before changing any keyring, login or GDM
settings.

If the fix needs a change to tvdash itself (for example, retrying a locked keyring instead of
showing the account as signed out), describe it and report back. It can be made on either
machine.

## Findings (Fedora, 2026-11-30)

**Cause: no Secret Service daemon runs after login.** This isn't tvdash's code, and it
isn't causes 1–3.

- This machine uses **oo7** (`oo7-daemon`, `pam_oo7`), not gnome-keyring, which isn't
  installed. The keyring was migrated to `~/.local/share/keyrings/v1/login.keyring`, which
  was last written 2026-11-29 20:18 and is set up as the `login` collection with the alias
  `default`. It's persistent, so cause 2 is ruled out.
- This morning's `dnf upgrade --refresh` (07:19 CST) updated oo7 from
  `0.7.0~beta` to `0.7.3-3.fc45`. The new package starts the daemon only through a systemd
  user unit (`oo7-daemon.service`, `WantedBy=default.target`, alias
  `dbus-org.freedesktop.secrets.service`). That unit is **disabled**, and no
  `/usr/share/dbus-1/services/` file activates `org.freedesktop.secrets` on demand.
- So nothing owns `org.freedesktop.secrets`. At login, `pam_oo7` starts `oo7-daemon-login`,
  which logs `Timed out after 120s, no daemon connected`. In the previous boot,
  `oo7-daemon.service` started at login (09:52 on 11-29); in this boot it never did.
- tvdash logs `keyring self-test failed … No default store has been set` on every launch
  today. In `keyring` 4.2 v1 mode, this means connecting to the Secret Service failed. The
  failure is cached in a `LazyLock` for the life of the process, so tvdash can't recover
  without restarting. Saving at sign-in fails too (`couldn't store the Plex token`). The
  session only works because the token is kept in memory.
- Login is by password through GDM (`gdm-password`), with no automatic login set in
  `custom.conf`. Cause 1 is ruled out.
- Config is fine: `[plex] server_url` is set. `[jellyfin] user_id` is empty, which is
  expected if Jellyfin isn't signed in right now. Cause 3 is ruled out.
- Unrelated: `~/.config/autostart/tvdash.desktop` runs `~/.local/bin/tvdash`, which doesn't
  exist (the RPM installs `/usr/bin/tvdash`), so autostart is broken.

**Recommended fix (needs approval):** `systemctl --user enable --now oo7-daemon.service`,
then sign out and back in (or reboot). Existing tokens in `v1/login.keyring` may come back
without signing in again. Then fix the autostart `Exec` to `/usr/bin/tvdash`.

**Applied 2026-11-30 12:06:** the service is enabled and running and owns
`org.freedesktop.secrets`, and the autostart `Exec` now points to `/usr/bin/tvdash`. The
`login` collection stays locked until the next password login unlocks it.

**Verified after reboot (12:07):** the `login` collection is unlocked, tvdash started from
autostart and logged `keyring self-test passed`, and `--check-keyring` shows `plex_token`,
`tmdb_api_key` and `events_sql_password` set. Those are the tokens saved before the
upgrade. Fixed.

**Optional tvdash change:** when the self-test fails, show "Keyring unavailable" instead of
"Not set up", and include the reason. Retrying inside the same process would mean dropping
the `keyring` v1 wrapper and using `keyring-core` with `zbus-secret-service-keyring-store`
directly, because the v1 wrapper caches the first failure.
