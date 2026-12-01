# tvdash on Windows — Edge replaces Brave (decision, 2026-11-30)

**Decision:** on Windows, tvdash opens streaming apps in **Microsoft Edge** instead of Brave. Edge ships with Windows, so it's always there: no browser detection, no fallback chain, no "install a browser" step in setup. **Linux is unchanged: Brave.**

## Why Edge

- **Always installed** on Windows 10/11.
- **4K where the service allows it:** Edge plays DRM video through Microsoft PlayReady. Brave only has Widevine, which Netflix caps at 1080p on Windows.
- Same Chromium flags, DevTools protocol (CDP) and extension model as Brave, so the launch code, Back pill and close logic carry over almost unchanged.

## Launch

```text
msedge.exe --user-data-dir="%LOCALAPPDATA%\tvdash\edge" ^
  --remote-debugging-port=9222 --no-first-run ^
  --start-fullscreen --app="<service start URL>"
```

> **Never use `--kiosk`.** Edge's kiosk modes always run InPrivate, which deletes cookies and sign-ins when the window closes. tvdash would sign you out of every app each time it closes one.

- **Dedicated profile** (`--user-data-dir`): sign-ins persist and stay separate from your everyday Edge profile.
- **Closing:** CDP `Browser.close`, then wait for the process to exit (same as Brave).
- **Finding `msedge.exe`:** read the `App Paths\msedge.exe` registry key, falling back to `%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe`.

## Back to tvdash

- **Pill extension:** load it into the tvdash Edge profile once (`edge://extensions` → Developer mode → Load unpacked). Or force-install it with a per-user `ExtensionInstallForcelist` policy under `HKCU\Software\Policies\Microsoft\Edge`. Check early whether `--load-extension` still works in Edge; branded Chrome 137 dropped it.
- **F12 / remote key:** tvdash registers F12 itself with `RegisterHotKey`. This replaces the GNOME custom shortcut used on Linux.

## Config

```toml
[browser]
# Default depends on the platform: "msedge" on Windows, "brave-browser" on Linux.
binary = ""          # empty = platform default
profile_dir = ""     # empty = %LOCALAPPDATA%\tvdash\edge (Windows), ~/.local/share/tvdash/brave (Linux)
```

## Setup and Settings

- **Setup scan:** the Players line shows "mpv and Edge" on Windows and "mpv and Brave" on Linux.
- **"Better picture" hint (Windows only):** shown if hardware acceleration is off or the HEVC Video Extensions are missing. Both are needed for 4K.
- **Streaming sign-ins:** not part of setup. You sign in the first time you open each app (option 1, chosen 2026-11-30).

## Microsoft Store apps (later, optional)

Edge is the default for all ten apps. Real Store apps (Apple TV; possibly Disney+ and Prime Video) could later be an "Open with: Windows app / Edge" setting per app. Netflix, Hulu and Tubi's Store versions are just website wrappers, so Edge covers them. Notes on launching (`IApplicationActivationManager`), closing (`WM_CLOSE`, then `IPackageDebugSettings::TerminateAllProcesses`) and pausing (Windows media session API) are in the 2026-11-30 tvOS chat.
