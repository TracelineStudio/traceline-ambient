#!/bin/sh
set -eu
ndk=$1
target=$2
output=$3
case "$(uname -s)" in
    Darwin) host=darwin-x86_64 ;;
    Linux) host=linux-x86_64 ;;
    *) echo "Build with the macOS or Linux Android NDK." >&2; exit 1 ;;
esac
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/toolchains/llvm/prebuilt/$host/bin/aarch64-linux-android23-clang"
cargo build --locked --release --target aarch64-linux-android --target-dir "$target" \
    -p traceline-ambient-android
mkdir -p "$output/arm64-v8a"
cp "$target/aarch64-linux-android/release/libtraceline_ambient_android.so" "$output/arm64-v8a/"
