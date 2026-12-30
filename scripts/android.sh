#!/bin/sh
# Пакет для Станций на Android (Яндекс Станция 1): dist/jarvis-plugin-android-arm64.zip.
# Собирается из исходников под aarch64-linux-android (bionic), остальной состав пакета —
# как у Linux-версии (plugin.json с arch: android-arm64, icon.svg, программа).
#
#   sh scripts/android.sh
#
# Нужен Android NDK r25 или новее (ANDROID_NDK_HOME или ANDROID_NDK_LATEST_HOME).
set -eu
cd "$(dirname "$0")/.."
ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:?нужен Android NDK r25 или новее: задайте ANDROID_NDK_HOME}}
bin=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
export ANDROID_NDK_HOME="$ndk" ANDROID_NDK_ROOT="$ndk" ANDROID_PLATFORM=android-23
export CC_aarch64_linux_android="$bin/aarch64-linux-android23-clang"
export CXX_aarch64_linux_android="$bin/aarch64-linux-android23-clang++"
export AR_aarch64_linux_android="$bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android23-clang"
rustup target list --installed | grep -qx aarch64-linux-android || rustup target add aarch64-linux-android
cargo build --locked --release --target aarch64-linux-android -p yandex-maps
python3 tests/package.py --android
mkdir -p dist
mv -f jarvis-plugin-android-arm64.zip dist/jarvis-plugin-android-arm64.zip
echo dist/jarvis-plugin-android-arm64.zip
