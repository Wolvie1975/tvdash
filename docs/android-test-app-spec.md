# tvdash v2: Android test app, build spec for a coding agent

Written 2026-12-24. Branch: `development_android`. Folder: `android/`.

**What it is:** a small, plain Android app that answers one question: can the phone run the TV and its own screen at the same time, the way v2 needs? It plays one test video on the TV while the phone shows something else.

**What it isn't:** tvdash. No Plex, no Rust, no Metro or Float styling. Plain text and default buttons are right. It is kept only until the answers are in.

- The v2 plan is `claude/tvdash-v2-android-plan.md` in the tvOS project. It wins over `docs/android-plan.md` where they disagree.
- Tools and phone pairing: `docs/android-progress.md`.

---

## 0. Before you start

### 0.1 Validate the development machine

Complete [Phase 0](android-progress.md) on `development_android` before creating `android/`.
The temporary smoke APK is separate from this test app.

### 0.2 Rules

- Follow `GEMINI.md`. Don't run Cargo. This stage has no Rust, so there is nothing for Cargo to do.
- Don't change anything under `crates/`, `assets/`, `packaging/` or the root `Cargo.toml`.
- Give Jason the Gradle and `adb` commands to run. You can't see the TV or the phone, so **never report a test as passed**. Jason fills in section 6.
- Don't add libraries beyond section 1.2.
- One commit per step in section 7.

---

## 1. Project

### 1.1 Settings

| Setting | Value |
|---|---|
| Application ID | `io.github.wolvie1975.tvdash.test` (separate from the real app, so both can be installed later) |
| App name | `tvdash test` |
| `compileSdk`, `minSdk`, `targetSdk` | 37 |
| Build tools | 37.0.0 |
| Android Gradle Plugin / Gradle / JDK | 9.5.3 / 9.9.4 / 21 |
| ABI | No native code, so no NDK or ABI settings |
| Release build | `isMinifyEnabled = true`, signed with the **debug** key so it installs without setup |

Commit the Gradle wrapper. Add to the root `.gitignore`:

```text
/android/.gradle/
/android/build/
/android/app/build/
/android/local.properties
/android/app/src/main/res/raw/test_video.mp4
```

### 1.2 Libraries

- Jetpack Compose (through the BOM), `activity-compose`, `lifecycle-runtime-compose`
- Media3 `media3-exoplayer`, `media3-session`, `media3-ui-compose`: 1.11.0 or the newest stable version, the same for all three

Phase 0 compiled Compose with AGP 9.5.3 and `org.jetbrains.kotlin.plugin.compose` 2.2.10. Use AGP’s built-in Kotlin support and keep the Compose compiler version aligned with Kotlin when upgrading.

### 1.3 Test video

Jason makes it once. It isn't committed.

```bash
mkdir -p android/app/src/main/res/raw
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=30 \
  -f lavfi -i sine=frequency=440:beep_factor=4:sample_rate=48000 \
  -t 300 -c:v libx264 -preset veryfast -crf 30 -pix_fmt yuv420p \
  -c:a aac -b:a 96k android/app/src/main/res/raw/test_video.mp4
```

Five minutes, about 80 MB, with a running time code in the picture, so a restart or a lost position is easy to see. If `libx264` is missing on Fedora, use `-c:v libopenh264 -b:v 2M` in place of `-c:v libx264 -preset veryfast -crf 30`.

---

## 2. Parts

| Part | What it does |
|---|---|
| `PlaybackService` | A Media3 `MediaSessionService`. **Owns the only ExoPlayer.** No activity ever creates or releases a player |
| `PhoneActivity` | The launcher activity. Always on the phone. Shows one of two screens (section 4) |
| `TvActivity` | Full screen on the TV: the video and a few controls (section 3) |
| `TvPresentation` | The same TV screen, shown with `android.app.Presentation`. Used only when chosen in the test menu |
| `DisplayWatcher` | Listens for the TV and holds the one shared `StateFlow<TvState>` |
| `NoticeWatcher` | A `NotificationListenerService` for the default Messages and Phone apps. Logs the app, sender, number of messages and whether the text is readable. **Never logs the text itself** |
| `EventLog` | The last 200 events, each with a time. Shown on the phone and written to logcat under the tag `tvtest` |

### 2.1 Finding the TV

- Use `DisplayManager.displays` and `registerDisplayListener`. The TV is the first display whose ID isn't `Display.DEFAULT_DISPLAY`.
- Log each display's ID, name, size, refresh rate and flags when it appears, changes or goes away.
- React to the display only. **Never** to whether a keyboard or mouse is connected.
- Desktop mode and mirroring may report displays differently. Log what you get; don't guess.

```kotlin
sealed interface TvState {
    data object None : TvState
    data class Connected(val displayId: Int, val width: Int, val height: Int) : TvState
}
```

### 2.2 Opening the TV screen

```kotlin
fun openTv(context: Context, displayId: Int) {
    val intent = Intent(context, TvActivity::class.java)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    val options = ActivityOptions.makeBasic().setLaunchDisplayId(displayId)
    context.startActivity(intent, options.toBundle())
}
```

`TvActivity` in the manifest:

| Attribute | Value | Why |
|---|---|---|
| `exported` | `false` | Only this app opens it |
| `taskAffinity` | `.tv` | Its own task, separate from the phone's |
| `launchMode` | `singleTask` | Never two copies |
| `excludeFromRecents` | `true` | It shouldn't be reopened from the phone |
| `resizeableActivity` | `true` | Desktop mode uses windows |
| `configChanges` | `density\|fontScale\|keyboard\|keyboardHidden\|navigation\|orientation\|screenLayout\|screenSize\|smallestScreenSize\|touchscreen\|uiMode` | A display change shouldn't rebuild the screen |

Hide the system bars with `WindowInsetsControllerCompat`. In desktop mode, check whether it really fills the TV or stays in a window with a title bar, and log its size.

### 2.3 When the TV goes away

Android **moves** an activity to the phone when its display disconnects. It doesn't close it. Left alone, the TV screen would land on top of the phone's own screen. So:

1. `DisplayWatcher` reports the TV gone: pause, save the position, set `TvState.None`.
2. `TvActivity` finishes itself when the state is `None`, or when it finds it is on `Display.DEFAULT_DISPLAY`.
3. `PhoneActivity` changes from the information display to the phone screen, with **Resume** showing the saved position.
4. Reconnecting opens `TvActivity` again at the same position, **paused**.

Cover both orders: the display event can arrive before or after the activity is moved.

### 2.4 One player, two places

- Each screen connects to the service with a `MediaController`.
- Only one screen shows the video at a time: the TV when connected, else the phone. Remove the picture from the old one before giving it to the new one.
- **Never** stop, re-prepare or recreate the player to move it. Log `player created` once; seeing it twice in one session is a failure.
- Log every move with the position before and after.

---

## 3. TV screen

- Video full screen. A bar along the bottom with **−10 s**, **Play / Pause**, **+30 s** and the position.
- Under it, one line of live information: window size, whether the window has focus, the last key, the last click position.
- The bar hides after 4 seconds without input while playing, and comes back on any key or mouse movement.

| Input | Does |
|---|---|
| Space, Enter on Play | Play or pause |
| ◀ ▶ | −10 s, +30 s while the bar is hidden; moves between buttons while it shows |
| Esc, Back | Hides the bar. Must not close the app |
| Mouse over a button | Same look as keyboard focus |
| Click | Same as Enter |

Keep the screen on while it is showing.

---

## 4. Phone screen

### 4.1 Connected: information display

- Black background, large text: `minutes left`, `ends at`, the clock, and a counter that goes up once a second. A frozen counter means the phone screen has stopped.
- Nothing on it reacts to a tap, except a small **Test menu** button in the corner.
- Keep the screen on only while connected.

### 4.2 Not connected: phone player

The video, **Resume / Pause**, the position, and the **Test menu** button.

### 4.3 Test menu

| Item | What it does |
|---|---|
| TV method | **Activity** (default) or **Presentation**. Applies the next time the TV screen opens |
| Reopen TV screen | Closes and opens it again |
| Event log | The last 200 lines, and **Copy** |
| Other apps | Section 5 |
| Texts and calls | Opens Android's notification access page. Shows the count of unread texts and missed calls it can see, and **Show a label on the TV in 10 seconds**, with "Display over other apps" |
| Self-check | Phone model, Android version, displays, `player created` count, build type |

---

## 5. Other apps on the TV

v2 opens the real streaming apps. This page tests whether they agree to play on the TV.

- List the ones installed. Each has **Open on TV** and **Open on phone**.
- Open with `packageManager.getLaunchIntentForPackage(...)`, plus `FLAG_ACTIVITY_NEW_TASK` and, for the TV, `setLaunchDisplayId`. Catch and log every exception.
- A text field with **Open link on TV** and **Open link on phone**, for channel links like `https://tv.youtube.com/watch/…`.

| App | Package (confirm on the phone first) |
|---|---|
| YouTube TV | `com.google.android.apps.youtube.unplugged` |
| YouTube | `com.google.android.youtube` |
| Netflix | `com.netflix.mediaclient` |
| ESPN | `com.espn.score_center` |
| Prime Video | `com.amazon.avod.thirdpartyclient` |
| Apple TV | `com.apple.atve.androidtv.appletv` |
| Disney+ | `com.disney.disneyplus` |

These names are from memory. Ask Jason to run this and correct the table before you use it:

```bash
adb shell pm list packages | grep -iE 'youtube|netflix|espn|avod|apple|disney'
```

Each package also needs a `<package>` line under `<queries>` in the manifest, or Android hides it from the app.

---

## 6. Tests

Jason runs these on the **release** build and fills in the results. Do the whole table twice: once with the TV set to **mirror**, once to **desktop** (Settings > External Displays).

**Hardware:** Pixel 11, USB-C adapter with HDMI and power pass-through, Bluetooth keyboard and mouse, the Vizio TV.

| # | Test | Pass when | Mirror | Desktop |
|---|---|---|---|---|
| 1 | Connect the TV with the app open | The TV shows the video screen and the phone shows the information display | | |
| 2 | Play for 10 minutes | Smooth on the TV. The phone's counter never stops | | |
| 3 | Size | The video fills the whole TV, with no title bar or borders | | |
| 4 | Keyboard | Every key in section 3 works on the TV, and nothing happens on the phone | | |
| 5 | Mouse | It moves and clicks on the TV. Clicking there doesn't change the phone | | |
| 6 | Tap the phone, then use the keyboard | Keys still go to the TV, or one click on the TV brings them back. Note which | | |
| 7 | Unplug while playing | It pauses. The phone shows Resume at the same time code | | |
| 8 | Resume on the phone, then plug back in | It returns to the TV at the same time code, paused | | |
| 9 | Unplug and replug five times | Same result every time. `player created` is still 1 | | |
| 10 | Lock the phone while connected | Note what the TV does. After unlocking, the video hasn't restarted | | |
| 11 | Open the app with the TV already connected | Same as test 1 | | |
| 12 | Turn the TV off and on while playing | It pauses and the position isn't lost. Log the display and the power (`EXTRA_PLUGGED`) for 60 seconds: **the display goes, the power stays**. Note how long each takes. Then switch the TV to another input and back, and note the same | | |
| 12b | Turn the TV off while YouTube TV or Netflix plays on it | Note whether it lands on the phone and keeps playing, and whether `MediaSessionManager` can pause it | | |
| 13 | Sound | It comes out of the TV when connected, and the phone when not | | |
| 14 | Charging | The phone's charge doesn't drop during test 2 | | |
| 15 | On-screen keyboard | With the Bluetooth keyboard still paired and the TV unplugged, tapping the link field shows the phone's keyboard. Note if it doesn't | | |
| 16 | Tests 1 to 9 with **Presentation** | Note anything better or worse than Activity | | |

**Texts and calls.** Turn on notification access first. Ask someone to send the texts.

| # | Test | Note | Result |
|---|---|---|---|
| 17 | Three texts in one chat, then one in another | The count says 4. Note which chats are RCS (encrypted) and which are SMS | |
| 18 | Read one chat in Messages | The count drops | |
| 19 | A missed call | It counts 1, with the name | |
| 20 | Label over YouTube TV, then Netflix, on the TV | It shows on the TV, not the phone, and the video keeps playing | |
| 21 | Open Messages on the TV | It opens there, and the keyboard types in it | |
| 22 | An incoming call while connected | Whether the ringing and the voice come from the TV or the phone | |

**Other apps.** With the TV connected, use **Open on TV** for each and start a video:

| App | Opens on | Picture | Sound | Keyboard and mouse work |
|---|---|---|---|---|
| YouTube TV | | | | |
| YouTube TV, channel link | | | | |
| Netflix | | | | |
| ESPN | | | | |
| Prime Video | | | | |
| Apple TV | | | | |
| Disney+ | | | | |

For Netflix, also note the Widevine level in App Settings > Playback Specification. L1 is the one you want.

---

## 7. Commits, in order

1. `Android test app: project that builds and installs`
2. `Android test app: player service and phone screen`
3. `Android test app: find the TV and open a screen on it`
4. `Android test app: move the video on unplug and replug`
5. `Android test app: keyboard and mouse on the TV`
6. `Android test app: Presentation, for comparison`
7. `Android test app: open other apps on the TV`
8. `Android test app: count texts and calls`

After commit 3, **stop** and let Jason try it on the TV. If nothing shows there, the rest is wasted work.

### Commands for Jason

```bash
cd android
./gradlew assembleDebug            # while building
./gradlew assembleRelease          # for the tests
adb install -r app/build/outputs/apk/release/app-release.apk
adb logcat -s tvtest
```

Use **wireless** debugging: the TV adapter takes the USB-C port. Close other tvdash builds first, since memory is tight on this machine.

---

## 8. What the results decide

| Result | What it means for v2 |
|---|---|
| Tests 1 to 9 pass with Activity, in either mode | Build v2 on `TvActivity`. Record which TV setting it needs |
| Only Presentation passes | Use Presentation. Check tests 4 to 6 carefully, since v2 depends on the keyboard and mouse |
| It works in only one TV setting | Fine. First-run setup tells you which one to choose |
| The keyboard keeps going to the phone | Stop and rethink the controls before designing more of the TV side |
| Neither method passes | Stop. The two-screen idea needs another approach |
| Some apps refuse the TV | v2 still works. Those tiles need another plan while connected |
| The power goes too when the TV is turned off (test 12) | tvdash can't tell it from unplugging. Ask Jason whether to quit in both cases or in neither |
| Channel links work | The Scoreboard's YouTube TV buttons can open the right channel |
| The text count is wrong for RCS | Show "new texts" without a number |
| The label doesn't show over other apps | Over those apps, only the phone shows texts |
| Locking the phone turns the TV off | The information display must keep the phone unlocked while connected |

## 9. Done when

- [ ] All tables in section 6 are filled in, from the release build
- [ ] The results and the event log are saved as `docs/android-test-results.md`
- [ ] `docs/android-progress.md` says what was chosen: Activity or Presentation, mirror or desktop
- [ ] `player created` stays at 1 through every unplug
- [ ] Nothing outside `android/`, `docs/` and `.gitignore` changed

## References

- [Android: support connected displays](https://developer.android.com/develop/adaptive-apps/guides/support-connected-displays)
- [Android: Presentation](https://developer.android.com/reference/android/app/Presentation)
- [Media3 releases](https://developer.android.com/jetpack/androidx/releases/media3)
