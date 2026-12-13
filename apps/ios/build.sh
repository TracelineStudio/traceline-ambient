#!/usr/bin/env bash
set -euo pipefail

app=$(cd -- "$(dirname -- "$0")" && pwd)
root=$(cd -- "$app/../.." && pwd)
cd "$root"

# Keep the minimum OS in step with project.yml for both Rust targets.
export IPHONEOS_DEPLOYMENT_TARGET=17.0
export CARGO_TARGET_DIR="$root/target/ios-rust"
output="$app/Generated"
mkdir -p "$output"
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
    cargo build --locked --release -p traceline-ambient-ios --target "$target"
done

headers="$root/crates/ios-bridge/include"
work=$(mktemp -d "$output/package.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
xcodebuild -create-xcframework \
    -library "$CARGO_TARGET_DIR/aarch64-apple-ios/release/libtraceline_ambient_ios.a" \
    -headers "$headers" \
    -library "$CARGO_TARGET_DIR/aarch64-apple-ios-sim/release/libtraceline_ambient_ios.a" \
    -headers "$headers" \
    -output "$work/TracelineAmbient.xcframework"
rm -rf -- "$output/TracelineAmbient.xcframework"
mv "$work/TracelineAmbient.xcframework" "$output/"

# Keep attribution with its source notices, including links, licences and edits.
for document in NOTICE crates/ambient/assets/lofi/README.md crates/ambient/assets/piano/README.md; do
    cat "$document"
    printf '\n\n'
done > "$output/SampleCredits.txt"
# Keep the paths authored in each playlist, without shipping other playlists
# or the sketches directory.
rm -rf -- "$output/pieces" "$output/playlists"
mkdir -p "$output/pieces" "$output/playlists"
shopt -s nullglob
cp crates/ambient/pieces/*.{tlscore,tlambient,txt} "$output/pieces/"
cp crates/ambient/playlists/{nebula,solstice,blazing-rides}.txt "$output/playlists/"
xcodegen generate --spec "$app/project.yml"
