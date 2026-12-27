# Source this in an Android terminal. Keep Fedora's desktop toolchain separate.
tvdash_android_root=${TVDASH_ANDROID_ROOT:-"$HOME/Android"}
export JAVA_HOME="$tvdash_android_root/jdk-21"
export ANDROID_HOME="$tvdash_android_root/Sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/30.0.16248370"
export CARGO_HOME="$tvdash_android_root/cargo"
export RUSTUP_HOME="$tvdash_android_root/rustup"
export PATH="$JAVA_HOME/bin:$tvdash_android_root/gradle-9.9.4/bin:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$CARGO_HOME/bin:$PATH"
unset tvdash_android_root
