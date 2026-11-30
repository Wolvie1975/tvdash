# Fedora: sign-ins lost after restart

For the Claude Code session on the Fedora machine. Written from the Windows machine on
2026-11-30, which can't reproduce this.

## Problem

tvdash v1.3.0 (RPM) on Fedora forgets every account sign-in (Plex, Jellyfin, etc.) after a
restart. Signing in works, and it stays signed in until tvdash or the machine restarts.

## Already checked (from Windows)

- Tokens live in GNOME Keyring via the Secret Service API, service name `tvdash`
  ([crates/core/src/secrets.rs](../crates/core/src/secrets.rs), `keyring` crate v4). That
  code and the crate version haven't changed since the project started. v1.3.0 and the
  Windows port didn't touch sign-in on Linux.
- If a keyring read fails at startup, tvdash logs `couldn't read from the keyring`
  (`read_secret` in [crates/app/src/controller.rs](../crates/app/src/controller.rs)) and
  shows the account as signed out. It doesn't retry later.
- So the likely cause is the keyring on this machine, not tvdash's code.

## Suspected causes

1. **Automatic login is on.** The Login keyring is unlocked by the password typed at login,
   so with automatic login it stays locked and tvdash can't read the tokens.
2. **No persistent Login keyring, or the default is a session one.** Secrets saved there
   live in memory and are gone after logout or reboot.

## Please diagnose (don't change anything yet)

1. `tvdash --check-keyring`
2. `grep -i keyring ~/.local/state/tvdash/tvdash.log ~/.local/state/tvdash/tvdash.log.1`
3. `secret-tool search --all service tvdash`: report labels and attributes only. Never
   print or paste secret values.
4. Whether GDM automatic login is on (`/etc/gdm/custom.conf`, `AutomaticLoginEnable`).
5. Which keyrings exist and which is the default (`~/.local/share/keyrings/`, the
   `default` file).
6. How tvdash starts (autostart `.desktop` file or systemd user unit), and whether
   `gnome-keyring-daemon` is running and unlocked by the time it does.

Run steps 1–3 right after a restart, before signing in again, so the failure is visible.

## Then

Explain the cause and recommend a fix. Ask before changing any keyring, login or GDM
settings.

If the fix needs a change to tvdash itself (for example, retrying a locked keyring instead of
showing the account as signed out), describe it and report back. It can be made on either
machine.
