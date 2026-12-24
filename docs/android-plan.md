# tvdash on Android: plan

Written 2026-12-23 on `feature/android`. Status: **proposed, no code yet**.

**Target:** one phone, a base Pixel 11 running Android 17 (API 37), arm64, sideloaded. No Play Store, tablets, Android TV or older versions.

## What to build

One app with two modes:

1. **Player (first).** The phone runs its own tvdash. Plug it into any TV or monitor over USB-C: the dashboard and video fill that screen, and the phone becomes the remote. With nothing plugged in, it all works on the phone.
2. **Companion (second).** On the home network, the same app browses the library and controls the tvdash already running on the TV machine.

**Decided**
- Version 1 is for the home network. Using it while travelling comes later, and the design shouldn't block it.
- Plain HTTP with a pairing token is acceptable for the companion at home.
- The look borrows Googlebook's colours and shapes.

**In version 1:** Plex and Jellyfin sign-in; Home with Up next and Continue watching; library, search, movie and show pages; playback with resume, tracks and next episode; the external screen; companion controls.

**Not in version 1:** the other dashboard styles, screensavers, sports, ticker, weather, Leaf, sleep timer on the phone's own playback, downloads.

## Main choice: Kotlin on top, Rust underneath

Build the screens in **Kotlin with Jetpack Compose**, play video with **Media3 (ExoPlayer)**, and call the existing Rust crates through **UniFFI**.

The Slint UI doesn't carry over:
- The external screen has to show something different from the phone. Slint's Android backend (1.19.1) has exactly one window: `create_window_adapter` always returns the same one.
- Video needs Android's own decoder and a video surface on the external screen. The desktop's mpv drawing code is tied to desktop OpenGL.
- The dashboards are landscape designs, 800 × 480 at minimum, with much of their logic in `crates/app` next to the mpv, browser and display code.

The cost is a second UI codebase: a new page on the desktop won't appear on the phone by itself.

| Part | On the phone |
|---|---|
| `crates/media` | Reuse: Plex and Jellyfin clients |
| `crates/core` models and config types | Reuse. File paths and secrets need Android handling. |
| `crates/discover`, `widgets`, `events` | Later, as features are added |
| `crates/player`, `crates/app` | No. They run mpv, a browser and the desktop windows. |

New pieces:
- **`crates/mobile`**: a `cdylib` exposing a small API to Kotlin (sign in, rows, search, details, stream, progress, companion client).
- **`crates/remote`**: companion request and response types, shared with the desktop app.
- **`android/`**: the Gradle project.

`members = ["crates/*"]` would add `crates/mobile` to desktop `--workspace` builds, so set `default-members` to the desktop crates.

## The external screen

| Situation | External screen | Phone |
|---|---|---|
| Nothing connected | – | Full app and video |
| Connected | Dashboard, then full-screen video | Remote: navigation pad, seek bar, tracks, volume |
| Unplugged during playback | – | Pauses and keeps its place; tap to continue on the phone |

- Use Android's `Presentation`, a window made for content on a second display. It closes by itself when that display goes away.
- Keep the player in a media session service, not in either screen, so plugging in or locking the phone doesn't restart the video.
- Some phones start a **desktop session** on the external screen instead of mirroring. How `Presentation` behaves there is the biggest unknown, so test it first. The fallback is a second activity launched on that display.
- The phone's USB-C port must support video output. Android Authority reports that Pixel 8 and newer do desktop mode over USB-C, and the Pixel 11 was confirmed on a monitor on 2026-12-23.
- On connecting, Pixels ask whether to mirror or start a desktop session (changeable in Settings > External Displays). Test `Presentation` with both choices.
- Scale the layout to the external screen's size and test at 1080p and 4K.
- Keyboard and gamepad support on the external screen can follow later.

### Streaming sites

Netflix and similar services can't play inside tvdash. Tiles would open their Android apps instead, ideally on the external screen. Some may refuse that or show a black picture, so this is best effort, after the player works.

## Playback

`stream_url` in both clients returns the **original file**, which suits mpv because it plays nearly everything. A phone won't:

- Check the file's formats against what the phone can decode, and ask the server to convert when it can't. DTS and TrueHD audio, and image-based or heavily styled subtitles, are the likely trouble spots.
- This needs a new call in `crates/media` that returns a stream suited to a list of supported formats and a maximum bitrate. The bitrate limit is also what travelling needs.
- `report_progress` can be reused, so resume points stay in step with the desktop. Jellyfin's always reports `DirectStream`, so it needs the real play method.

## Companion: desktop changes

[`home_cmd.rs`](../crates/app/src/home_cmd.rs) already serves a few commands, but only on `127.0.0.1:47800` and with no authentication. **Don't open that port to the network.** Add a second listener:

- Off by default, with a switch in Settings.
- Every request needs a token. Pair by scanning a QR code or typing a code shown on the TV (`qrcode` is already a dependency). Store only a hash, and let Settings revoke a phone.
- Accept a short list of actions, not the whole `Command` enum, which also covers sign-outs, stored secrets and arbitrary URLs.
- Never expose it to the internet. It's plain HTTP.

| Endpoint | Purpose |
|---|---|
| `POST /v1/pair` | Swap the code for a token. Short expiry, limited attempts. |
| `GET /v1/state`, `GET /v1/events` | What's playing, tracks, sleep timer, site tiles; once, or pushed on change |
| `POST /v1/play` | Play an item by source and ID |
| `POST /v1/control` | Pause, resume, seek, stop, previous/next, tracks, volume |
| `POST /v1/open` | Open a configured streaming site, or go Home |
| `POST /v1/sleep` | Set, extend or cancel the TV's sleep timer |

## Travelling, later

- **Reaching the servers.** `crates/media` already tries Plex's local, remote and relay addresses in turn. Jellyfin needs a VPN such as Tailscale, or an HTTPS address.
- **Slow Wi-Fi.** Uses the bitrate limit above, with a quality setting.
- **No Wi-Fi.** Downloads to the phone, with progress synced afterwards. A sizeable feature of its own.
- **Hotel TVs.** USB-C to HDMI avoids casting over hotel Wi-Fi.

To keep this open, version 1 shouldn't assume a server address is local or that a server is always reachable.

## Other Android details

- **Local network access.** Apps targeting API 37 can't reach local addresses until the user grants `ACCESS_LOCAL_NETWORK`. This covers Jellyfin, local Plex and the companion. Ask on first run and handle a refusal.
- **Unencrypted HTTP.** Android blocks it by default for Media3's standard network code, so a plain-HTTP Jellyfin address needs an explicit network security setting.
- **Certificates.** The Rust HTTP stack uses `rustls-platform-verifier`, which needs a small Kotlin component and a setup call before the first HTTPS request.
- **Secrets.** Use `keyring` 4's Android store, or pass tokens in from Kotlin storage backed by the Android Keystore. Settle this in step 1.
- **Files.** `core` finds its folders with `directories` and `XDG_STATE_HOME`; pass in the app's private folder instead.

## Steps

0. **Tooling. Done 2026-12-23.** JDK 21, Gradle 9.9.4, SDK platform 37.0, build tools 37.0.0 and NDK 30.0.16248370 are in `~/Android`, with paths set in `~/.bashrc.d/android.sh`; `cargo-ndk` 4.1.2 is in `~/.cargo/bin`. A throwaway Kotlin + Rust APK builds with Android Gradle Plugin 9.5.3. Set `ndkVersion` in the real project, or Gradle can't strip the Rust library. The phone does output video over USB-C.
1. **Proof on the phone.** A bare app that lists Continue watching through Rust, plays one item, and moves the video to an external screen while the phone shows controls.
   *Done when* that works in a **release** build, including unplugging and replugging mid-video. No design work before this passes.
2. **Player on the phone.** Sign-in, Home, library, search, details, playback with resume and tracks, server conversion for unsupported files.
   *Done when* a film started on the desktop resumes on the phone, and the other way round.
3. **External screen.** The landscape dashboard and phone-as-remote.
   *Done when* an evening's viewing works from the phone plugged into a TV.
4. **Companion.** Desktop listener with tests for pairing, bad tokens, revoked phones and refused actions; then the app's companion mode.
   *Done when* the phone can control the TV machine, and a request without a token can't.
5. **Finish.** Streaming app tiles, icon, error screens, signed APK, `packaging/android.sh`, `docs/android.md`.
6. **Travel.** Quality setting, remote Jellyfin, then downloads.

Step 4 needs only step 2, so it can move ahead of step 3.

## Still to answer

1. On the external screen, is the phone the only remote, or should a gamepad or keyboard work in version 1?
2. Which streaming services matter most there?

## References

- [Android: Presentation](https://developer.android.com/reference/android/app/Presentation)
- [Android: connected displays](https://developer.android.com/develop/adaptive-apps/guides/support-connected-displays)
- [Android: local network permission](https://developer.android.com/privacy-and-security/local-network-permission)
- [Android 17: changes for apps targeting it](https://developer.android.com/about/versions/17/behavior-changes-17)
- [Media3 ExoPlayer: getting started](https://developer.android.com/media/media3/exoplayer/hello-world)
- [rustls-platform-verifier](https://docs.rs/crate/rustls-platform-verifier/0.7.0/source/README.md)
- [android-native-keyring-store](https://docs.rs/android-native-keyring-store)
