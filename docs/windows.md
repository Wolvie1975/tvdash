# tvdash on Windows

Windows 10/11, x64. The app is the same as on Fedora;
this page covers what's different.

## Build and install

1. **Toolchain** (once): Rust and the Visual Studio C++ Build Tools.

   ```powershell
   winget install Rustlang.Rustup
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```

2. **mpv runtime** (once): from [shinchiro's mpv builds](https://github.com/shinchiro/mpv-winbuild-cmake/releases)
   take the plain `x86_64` archives (`-v3` needs an AVX2 CPU) and extract them with Windows' `tar`:

   ```powershell
   tar -xf mpv-x86_64-<date>-git-<hash>.7z     -C .vendor\mpv       # mpv.exe
   tar -xf mpv-dev-x86_64-<date>-git-<hash>.7z -C .vendor\mpv-dev   # libmpv-2.dll
   ```

   `.vendor\` is git-ignored.

3. **Build and install** for the current user (no admin):

   ```powershell
   cargo build --release -j 2
   powershell -ExecutionPolicy Bypass -File .\packaging\windows\install.ps1             # or -Autostart
   powershell -ExecutionPolicy Bypass -File .\packaging\windows\install.ps1 -Uninstall  # remove
   ```

   It installs to `%LOCALAPPDATA%\Programs\tvdash` (`tvdash.exe`, `libmpv-2.dll`, `mpv.exe`,
   `back-pill\`) and adds a Start menu entry.

## Update

The Start menu runs the installed copy, not `target\release`, so a new build does nothing
until you install it. Quit tvdash (Settings › Quit tvdash), then from the project folder:

```powershell
git pull                  # if the changes came from elsewhere
cargo build --release -j 2
powershell -ExecutionPolicy Bypass -File .\packaging\windows\install.ps1
```

Skip `cargo build` if the release build is already current. Config, sign-ins and the browser
profile are kept. There's no auto-update.

## Copy to a USB drive or another PC

```powershell
cargo build --release -j 2
powershell -ExecutionPolicy Bypass -File .\packaging\windows\bundle.ps1        # add -Zip for a .zip, -Installer for a setup.exe
```

This writes `dist\tvdash-<version>-windows-x64\` (about 300 MB) with `tvdash.exe`, the mpv
runtime, `back-pill\`, `Install.cmd`/`Uninstall.cmd` and a `README.txt`. Copy the folder over.
On the other PC, double-click `tvdash.exe` to run it in place (straight off the USB drive
works), or `Install.cmd` to install it like `install.ps1` does. Config, the browser profile
and sign-ins are stored on that PC, not in the folder.

With `-Installer` it also writes `dist\tvdash-<version>-windows-x64-setup.exe`, a regular Windows
installer built with Inno Setup 6 (`winget install JRSoftware.InnoSetup`). It installs for the
current user (no admin) into `%LOCALAPPDATA%\Programs\tvdash`, the same place as `install.ps1`,
so it upgrades either kind of install. It adds a Start menu entry, optionally a desktop shortcut
and start-at-sign-in, and an uninstaller under Installed apps that keeps config and sign-ins.
It isn't code-signed: if SmartScreen warns, click "More info" > "Run anyway".

## Development

For development, `.\packaging\windows\dev-setup.ps1` copies the mpv runtime next to
`target\debug` and `target\release`, then `cargo run -j 2 -- --windowed` works as on Fedora.
Debug builds keep a console window; release builds don't.

## Where things live

| What | Fedora | Windows |
|---|---|---|
| Config | `~/.config/tvdash/config.toml` | `%APPDATA%\tvdash\config\config.toml` |
| Log | `~/.local/state/tvdash/tvdash.log` | `%LOCALAPPDATA%\tvdash\tvdash.log` |
| Browser profile | `~/.local/share/tvdash/browser` | `%LOCALAPPDATA%\tvdash\browser` |
| Sign-ins | GNOME Keyring (`tvdash`) | Windows Credential Manager (`tvdash`) |
| `tvdash --home` and the running app | `$XDG_RUNTIME_DIR/tvdash.sock` | named pipe `\\.\pipe\tvdash-<user>` |
| mpv IPC (two-screen mode) | `$XDG_RUNTIME_DIR/tvdash-mpv.sock` | named pipe `\\.\pipe\tvdash-mpv-<user>` |

A config copied from Fedora works, but set these again:

- `[display] tv_output` / `laptop_output`: Windows names outputs `\\.\DISPLAY1`, `\\.\DISPLAY2`…
  (the log's `available monitor` lines list them). Left at the Linux names, tvdash picks
  the built-in panel for the laptop and the other output for the TV by itself: it asks
  Windows which outputs are internal.
- `[browser] binary`: `auto` (the Windows default) picks Edge, then Chrome, never Brave.
  The Linux default `brave-browser` also means `auto` on Windows. A path you type in is used
  as given (the log warns if it's Brave).
- If the tvdash profile was made by Brave, Edge leaves it alone and uses
  `~/AppData/Local/tvdash/browser-edge` instead: sign in to each streaming app once more.
- `[browser] profile_dir`: `~/AppData/Local/tvdash/browser`.

## What's different

- **System theme:** read from Windows' app dark/light setting (checked every 10 s).
- **Screen stays on** during playback through a display-required power request.
- **Closing the browser:** `taskkill /PID` (Chrome saves cookies and sign-ins on it), then
  `taskkill /F /T` for anything left after 5 s.
- **Back-to-tvdash pill:** loaded with `--load-extension`. Edge 158 honours it, but only with
  `--disable-features=msTieUnpackedExtensionsToDevMode` (tvdash adds it), or it switches the pill off
  after a profile's first start. Google Chrome 137+ ignores the flag, and a later Edge may too. If the pill doesn't show in Edge, load it once from
  `edge://extensions` › Developer mode › Load unpacked › the `back-pill` folder next to `tvdash.exe`.
- **F12:** tvdash registers F12 as a global hotkey (`RegisterHotKey`); it does what `tvdash --home`
  does. If another program already owns F12, the log says so.
- **Display changes** are polled every 5 s (no Mutter signal on Windows).

## Not done yet

- Testing streaming sites on Windows. (Two screens, laptop + TV, is switched off: tvdash runs on the TV only.)
