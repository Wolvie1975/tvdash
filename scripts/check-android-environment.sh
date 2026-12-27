#!/usr/bin/env bash
# Check tools only by default. --device additionally starts ADB and checks the phone.
set -uo pipefail
case ${1:-} in
    ''|--device) ;;
    *) echo "Usage: $0 [--device]" >&2; exit 2 ;;
esac
if [[ -z ${ANDROID_HOME:-} ]]; then
    source "$(dirname "$0")/android-env.sh"
fi
failures=0
check() {
    local label=$1
    shift
    if "$@" >/dev/null 2>&1; then
        echo "OK    $label"
    else
        echo "FAIL  $label"
        ((failures+=1))
    fi
}
version() {
    local pattern=$1 output
    shift
    output=$("$@" 2>&1) && grep -Eq "$pattern" <<<"$output"
}
echo "SDK   $ANDROID_HOME"
df -h . "$HOME" | awk '!seen[$1]++'
free -h
check 'JDK 21 (JAVA_HOME)' version '^javac 21([.]|$)' "${JAVA_HOME:-}/bin/javac" -version
check 'Java 21 on PATH' version 'version "21[."]' java -version
# Gradle writes native libraries even for --version.
cache=$(mktemp -d) || exit 1
trap 'rm -rf -- "$cache"' EXIT
GRADLE_USER_HOME="$cache" check 'Gradle 9.9.4' version '^Gradle 9\.9\.4$' gradle --version
check 'Android SDK manager' command -v sdkmanager
check 'Android platform 37' test -s "$ANDROID_HOME/platforms/android-37.0/android.jar"
for tool in aapt2 apksigner zipalign; do
    check "Build tools 37.0.0 ($tool)" test -x "$ANDROID_HOME/build-tools/37.0.0/$tool"
done
check 'NDK 30.0.16248370 ARM64 compiler' "${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/30.0.16248370}/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android37-clang" --version
check 'Rust compiler' rustc --version
check 'Cargo' command -v cargo
check 'Rust ARM64 standard library' version '^aarch64-linux-android$' rustup target list --installed
check 'cargo-ndk 4.1.2' version '4\.1\.2$' cargo ndk --version
check 'ADB' adb version
check 'FFmpeg H.264 + AAC test video' ffmpeg -v error -f lavfi -i testsrc2=size=64x64 \
    -f lavfi -i sine=frequency=440:beep_factor=4:sample_rate=48000 \
    -t 0.1 -c:v libx264 -c:a aac -f null -
if [[ ${1:-} == --device ]]; then
    if version '^device$' adb get-state; then
        echo 'OK    Authorized ADB device'
        check 'Android API 37' version '^37$' adb shell getprop ro.build.version.sdk
        check 'ARM64 ABI' version 'arm64-v8a' adb shell getprop ro.product.cpu.abilist
    else
        echo 'FAIL  Select one authorized phone with adb devices -l and ANDROID_SERIAL. API and ABI checks skipped.'
        ((failures+=1))
    fi
fi
if ((failures)); then
    echo "$failures checks failed. See docs/android-progress.md."
    exit 1
fi
echo 'All requested checks passed.'
