# Android development progress

Updated 2026-12-26 on `development_android`. See the [build spec](android/android-build-spec.md)
and [external-display test plan](android-test-app-spec.md).

## Resume here

**Phase 0 is waiting on Pixel pairing.** All 15 host checks passed. Skip the installation
steps on this machine and go straight to [Verify the phone](#verify-the-phone).
ADB found no authorized device, so the phone's API level and ABI remain unverified.
The smoke APK has not run on the phone. The external-display test app has not been started.

After the phone check passes, record the result below and start the external-display test app.
The TV display mode, keyboard focus and unplug behavior still need hardware testing.

### Session notes for 2026-12-26

- Cleanup was committed as `9a7e4aa`. Phase 0 added the environment and smoke build scripts
  and removed the duplicate Cargo `[build]` section, retaining `jobs = 1`.
- Both smoke builds passed (2 min 42 s and 37 s). Gradle reported deprecations for a future
  major upgrade. The current build uses Gradle 9.9.4.
- Latest local APK is `~/Android/smoke.bQ5tIB9e/build/outputs/apk/debug/smoke-debug.apk`.
  Build logs are `~/Android/smoke-build.log` and `~/Android/smoke-recheck.log`.

## Phase 0 — Environment setup and validation

Repeat these checks on each Linux x86-64 development machine. Mark this phase complete
only after the host check, smoke build and phone check all pass.

### Current machine

- [x] Fedora 45, 15 GiB RAM, 23 GiB swap, about 307 GiB free on the project volume. Run one build at a time.
- [x] Temurin 21.0.13.1, Gradle 9.9.4 and Android command-line tools 24.0.
- [x] Rust 1.101.0, Cargo, rustup, `aarch64-linux-android` and cargo-ndk 4.1.2.
- [x] SDK platform 37.0, build tools 37.0.0, NDK 30.0.16248370 and platform tools 37.0.3 including ADB.
- [x] All 15 host checks passed, including a short FFmpeg H.264 and AAC encode.
- [x] The Compose + Rust debug APK built successfully. The signature and `lib/arm64-v8a/libsmoke.so` were verified.
- [ ] Pair the Pixel over wireless ADB and verify API 37 and ARM64. No authorized device was available at the last check.

### Prepare the host

Run commands from the repository root. The scripts use a separate toolchain under
`~/Android` by default. To use another installation with the same layout, set
`TVDASH_ANDROID_ROOT` before sourcing the environment. For manual commands in a new terminal:

```bash
source scripts/android-env.sh
```

This sets Java, SDK, NDK and Rust paths for this shell only. Leave the desktop shell unchanged.
On a new machine, extract the Linux x64 JDK into `~/Android/jdk-21`, Gradle into
`~/Android/gradle-9.9.4` and Google's command-line tools into `~/Android/Sdk/cmdline-tools/latest`.
Verify the vendor checksums before extracting. Install FFmpeg with libx264 and AAC for the display test video. Install rustup with the environment above active,
using the minimal stable profile and no shell profile changes. Then run:

```bash
rustup target add aarch64-linux-android
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo install cargo-ndk --version 4.1.2 --locked -j 1
```

Review the [Android SDK license](https://developer.android.com/studio/terms) before installation.
With the SDK terms accepted, install only the required packages:

```bash
for package in platform-tools platforms/android-37.0 build-tools/37.0.0 ndk/30.0.16248370; do
  android --no-metrics --sdk="$ANDROID_HOME" sdk install "$package" || break
done
./scripts/check-android-environment.sh
```

The check prints disk and memory information for review and exits nonzero on a missing tool or version mismatch.
Allow space for the expanded NDK and Gradle caches. Use a writable home directory and a running systemd user session.

### Build a disposable APK

```bash
./scripts/smoke-android.sh
```

The script creates a fresh `smoke.*` directory under the Android tools root. It builds a small
Rust JNI library, compiles a Compose activity with Android Gradle Plugin 9.5.3 and Compose compiler
2.2.10, and checks the APK signature and ARM64 library. The first run downloads Maven dependencies.
It prints the APK path and leaves the project available for inspection. It does not install the APK.
If launched manually, the screen should say “Rust returned 42”.

### Verify the phone

On the Pixel, tap **Build number** seven times in Settings › About phone if necessary.
Enable **Wireless debugging** in Developer options. Use the same Wi-Fi network for both devices.
Choose **Pair device with pairing code** and use the pairing port first. The connection port
is shown on the main Wireless debugging screen. Replace the IP and port placeholders below with the values on the phone.
Enter the code at the prompt and keep it out of logs.

```bash
source scripts/android-env.sh
adb pair IP:PAIRING_PORT
adb connect IP:CONNECTION_PORT
adb devices -l
./scripts/check-android-environment.sh --device
```

With multiple devices, export `ANDROID_SERIAL` for the intended Pixel. Once all checks pass,
record the results above and start the [external-display test app](android-test-app-spec.md).
Record actual TV behavior in `docs/android-test-results.md` before beginning the main app.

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
