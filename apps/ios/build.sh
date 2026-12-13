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
python3 "$root/tools/score-pack.py" --layout ios --output "$output/Catalog"
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
    cargo build --locked --release -p traceline-ambient-ios --target "$target"
done

work=$(mktemp -d "$output/package.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
headers="$work/Headers"
mkdir -p "$headers"
cp "$root/crates/ios-bridge/include/"* "$headers/"
cp "$root/crates/bridge-common/"Traceline{Score,ReadingV1}.h "$headers/"
cat >> "$headers/module.modulemap" <<'MODULE'

module TracelineScoreBridge {
    header "TracelineScore.h"
    export *
}

module TracelineReadingBridge {
    header "TracelineReadingV1.h"
    export *
}
MODULE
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
xcodegen generate --spec "$app/project.yml"
