#!/usr/bin/env bash
# Build a disposable Compose/JNI APK outside the desktop Cargo workspace.
set -euo pipefail
if [[ -z ${ANDROID_HOME:-} ]]; then
    source "$(dirname "$0")/android-env.sh"
fi
"$(dirname "$0")/check-android-environment.sh"
work=$(mktemp -d "${TVDASH_ANDROID_ROOT:-$HOME/Android}/smoke.XXXXXXXX")
echo "Smoke project: $work"
cd "$work"
mkdir -p src/main/java/dev/tvdash/smoke native/src
cat > native/Cargo.toml <<'TOML'
[package]
name = "smoke"
version = "0.1.0"
edition = "2024"
[lib]
crate-type = ["cdylib"]
TOML
cat > native/src/lib.rs <<'RS'
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_tvdash_smoke_MainActivity_answer(
    _env: *mut core::ffi::c_void, _activity: *mut core::ffi::c_void,
) -> i32 { 42 }
RS
(
    cd native
    systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
        cargo ndk -t arm64-v8a -P 37 -o ../src/main/jniLibs build --release -j 1
)
cat > settings.gradle.kts <<'KTS'
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "smoke"
KTS
cat > build.gradle.kts <<'KTS'
plugins {
    id("com.android.application") version "9.5.3"
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.10"
}
android {
    namespace = "dev.tvdash.smoke"
    compileSdk = 37
    buildToolsVersion = "37.0.0"
    ndkVersion = "30.0.16248370"
    defaultConfig { minSdk = 37; targetSdk = 37 }
    buildFeatures { compose = true }
}
dependencies {
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation(platform("androidx.compose:compose-bom:2025.05.01"))
    implementation("androidx.compose.foundation:foundation")
}
KTS
cat > gradle.properties <<'PROPS'
android.useAndroidX=true
org.gradle.jvmargs=-Xmx2g
kotlin.compiler.execution.strategy=in-process
PROPS
cat > src/main/AndroidManifest.xml <<'XML'
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application android:label="tvdash smoke">
        <activity android:name=".MainActivity" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN"/>
                <category android:name="android.intent.category.LAUNCHER"/>
            </intent-filter>
        </activity>
    </application>
</manifest>
XML
cat > src/main/java/dev/tvdash/smoke/MainActivity.kt <<'KOTLIN'
package dev.tvdash.smoke
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.text.BasicText
class MainActivity : ComponentActivity() {
    external fun answer(): Int
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        System.loadLibrary("smoke")
        val result = answer()
        setContent { BasicText("Rust returned $result") }
    }
}
KOTLIN
gradle --no-daemon --max-workers=1 assembleDebug
apk="$work/build/outputs/apk/debug/smoke-debug.apk"
unzip -Z1 "$apk" | grep -Fx 'lib/arm64-v8a/libsmoke.so'
"$ANDROID_HOME/build-tools/37.0.0/apksigner" verify "$apk"
echo "Verified $apk"
