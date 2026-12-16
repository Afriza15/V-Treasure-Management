#!/usr/bin/env bash
# Builds the VTM APK. Needs: rustup, cargo-ndk, Android SDK + NDK (ANDROID_HOME / ANDROID_NDK_HOME), JDK 17, gradle.
set -euo pipefail
cd "$(dirname "$0")"

rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
command -v cargo-ndk >/dev/null || cargo install cargo-ndk

# 1. Rust -> libvtm_app.so for each ABI
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o android/app/src/main/jniLibs build --release -p vtm-app --lib

# 2. Signing key (created once; KEEP IT - updates must be signed with the same key)
if [ ! -f vtm-release.jks ]; then
  read -rsp "Choose a keystore password: " PW; echo
  keytool -genkeypair -v -keystore vtm-release.jks -alias vtm -keyalg RSA -keysize 4096 -validity 10000 \
    -storepass "$PW" -keypass "$PW" -dname "CN=VTM"
  export VTM_KEYSTORE_PASSWORD="$PW"
else
  read -rsp "Keystore password: " VTM_KEYSTORE_PASSWORD; echo
  export VTM_KEYSTORE_PASSWORD
fi
export VTM_KEYSTORE="$PWD/vtm-release.jks" VTM_KEY_ALIAS=vtm

# 3. APK
(cd android && gradle assembleRelease)
echo "APK: android/app/build/outputs/apk/release/app-release.apk"
