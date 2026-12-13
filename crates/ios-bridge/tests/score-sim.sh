#!/usr/bin/env bash
set -euo pipefail

# Run from the repository root after apps/ios/build.sh, with a booted simulator.
: "${SIMULATOR_UDID:?Set SIMULATOR_UDID to a booted simulator}"
common=crates/bridge-common
out=${1:-target/ambient/ios/score-sim}
mkdir -p "$out"
out=$(cd "$out" && pwd)
slice=apps/ios/Generated/TracelineAmbient.xcframework/ios-arm64-simulator
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
target=arm64-apple-ios17.0-simulator
clang=(xcrun --sdk iphonesimulator clang -target "$target" -isysroot "$sdk"
    -std=c11 -O2 -Wall -Wextra -Werror -I "$slice/Headers")
"${clang[@]}" "$common/tests/score_host.c" "$slice/libtraceline_ambient_ios.a" -o "$out/score-c"
"${clang[@]}" -c "$common/tests/score_callback.c" -o "$out/score-callback.o"
xcrun --sdk iphonesimulator swiftc -target "$target" -sdk "$sdk" -I "$slice/Headers" \
    -import-objc-header "$common/tests/score_callback.h" \
    crates/ios-bridge/{swift/TracelineScore,tests/ScorePlaybackProbe}.swift \
    "$out/score-callback.o" "$slice/libtraceline_ambient_ios.a" -o "$out/score-swift"
fixtures="$PWD/crates/ambient/fixtures/pieces"
for probe in score-c score-swift; do
    xcrun simctl spawn "$SIMULATOR_UDID" "$out/$probe" "$fixtures/morning.txt" "$fixtures/shared.txt"
done
