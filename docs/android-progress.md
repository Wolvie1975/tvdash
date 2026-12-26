# Android app: progress and next steps

Last updated 2026-12-23, branch `feature/android`. The full design is in [android-plan.md](android-plan.md); this file says where we stopped.

## Where things stand

- **No app code yet.** The plan is written and step 0 (tooling) is done.
- **Next:** the external-screen test app, the first part of step 1.
- Phone: base Pixel 11, Android 17. It shows a picture on a monitor over USB-C. Not yet known: whether that was mirroring or a desktop session.
- The phone has not been connected to this computer with `adb` yet.

## Pick up here

1. **Phone setup.** Settings > About phone, tap **Build number** seven times. Then Settings > System > Developer options, turn on **Wireless debugging** (the monitor uses the USB-C port).
2. **Pair it.** Under Wireless debugging choose "Pair device with pairing code", then:
   ```bash
   adb pair <ip>:<pairing port>      # asks for the code
   adb connect <ip>:<port>           # the port on the main Wireless debugging screen
   adb devices                       # should list the phone
   ```
3. **Build the test app** in `android/`: a test video on the monitor through `Presentation`, with controls on the phone. Check each of these:
   - Mirroring and desktop session (Settings > External Displays changes the choice)
   - Unplugging mid-video pauses and keeps the position; replugging moves it back
   - Locking the phone doesn't restart the video
   - It works in a release build
   - If `Presentation` fails in a desktop session, try a second activity with `ActivityOptions.launchDisplayId`
4. **Then finish step 1:** list Continue watching through Rust (UniFFI) and play one item.

Questions still open are at the end of the plan: gamepad or keyboard support in version 1, and which streaming services matter most.

## Tools on this machine

Everything is in `~/Android`, with paths set by `~/.bashrc.d/android.sh`. Open a new terminal (or restart VS Code) to pick them up.

| Tool | Version |
|---|---|
| JDK (Temurin) | 21 |
| Gradle | 9.9.4 |
| Android Gradle Plugin | 9.5.3 |
| SDK platform / build tools | 37.0 / 37.0.0 |
| NDK | 30.0.16248370 |
| `cargo-ndk` (in `~/.cargo/bin`) | 4.1.2 |

A throwaway Kotlin + Rust APK built with these settings. It was never run on the phone, and the project was temporary, so the parts worth keeping are here:

```kotlin
// app/build.gradle.kts. No separate Kotlin plugin was needed.
plugins { id("com.android.application") }   // version "9.5.3" in the root build file
android {
    compileSdk = 37
    buildToolsVersion = "37.0.0"
    ndkVersion = "30.0.16248370"            // not in the test; it warned it couldn't strip the .so without it
    defaultConfig { minSdk = 37; targetSdk = 37; ndk { abiFilters += "arm64-v8a" } }
}
```

```bash
cargo ndk -t arm64-v8a -P 37 -o ../app/src/main/jniLibs build --release
gradle assembleDebug
```

## Desktop builds: avoid the VS Code crash

VS Code closed twice on 2026-12-23 because `cargo test` compiled the app crate three times at once and used up RAM and swap. `.cargo/config.toml` now limits builds to one job.

- Don't pass `-j 2` or higher for the app crate. One copy needs up to about 13 GB of RAM + swap.
- Run one tvdash build at a time.
- To protect VS Code from a build that runs out of memory anyway:
  ```bash
  systemd-run --user --scope -p MemoryMax=7G -p MemorySwapMax=14G cargo test --workspace --locked
  ```

Details: [fedora-build-memory.md](fedora-build-memory.md).

## Done on this branch

- Slint 1.19 update. Full test run: 372 passed, 13 skipped by default (including the end-to-end tests), 1 failed.
- That failure was the back pill's `worker.js` reporting 1.4 instead of 1.5. Fixed, and the player crate's tests pass.
- Build limit, updated Fedora guide, and the Android plan.
