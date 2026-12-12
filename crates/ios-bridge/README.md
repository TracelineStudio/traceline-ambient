# iOS bridge

`include/TracelineAmbient.h` declares the existing score and playlist
calls and the separate `ta_sound_*` generated reading session. See the
[reading transport](../ambient/docs/reading.md) for names, ordering, fade
durations and queue status. `TA_SOUND_INVALID` covers invalid arguments,
unknown names and invalid UTF-8. `ta_sound_create` returns `NULL` on bad
input. `TA_SOUND_NEXT` requests the first unclaimed output frame.

Create and destroy on a serialized producer, which also publishes
commands and reads frame and cue counts. Only the audio callback calls
`ta_sound_render`, with borrowed, aligned, interleaved Float32 stereo
storage. Sizes and capacities are stereo frames, not floats or bytes.
Stop and drain the callback before destroying the handle. The bridge
neither opens an audio device nor owns a callback buffer.

## Local C and simulator checks

From the repository root on Apple silicon with Xcode and the Rust iOS
targets installed:

```sh
cargo test --locked -p traceline-ambient-ios
cargo test --locked -p traceline-ambient --test reading_sound -- --nocapture
cargo build --locked --release -p traceline-ambient-ios
xcrun --sdk macosx clang -std=c11 -O2 -Wall -Wextra -Werror \
  -I crates/ios-bridge/include crates/ios-bridge/tests/reading_sound.c \
  target/release/libtraceline_ambient_ios.a -o target/reading-c-host
./target/reading-c-host --budget

rustup target add aarch64-apple-ios aarch64-apple-ios-sim
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build --locked --release \
    -p traceline-ambient-ios --target "$target"
done
sim_sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
xcrun --sdk iphonesimulator clang -target arm64-apple-ios17.0-simulator \
  -isysroot "$sim_sdk" -std=c11 -O2 -Wall -Wextra -Werror \
  -I crates/ios-bridge/include crates/ios-bridge/tests/reading_sound.c \
  target/aarch64-apple-ios-sim/release/libtraceline_ambient_ios.a \
  -o target/reading-c-sim
xcrun simctl spawn "$SIMULATOR_UDID" "$PWD/target/reading-c-sim" --budget
```

The Rust bridge suite calls the `ta_sound_render` C export with a
misaligned raw pointer and checks that it rejects the buffer without
writing samples or advancing the frame counter. The native C probe uses
only aligned or null buffer pointers: C does not define conversion to a
misaligned `float *`.

Use a booted simulator you can use for tests. This native executable does
not require an app install, signing identity or provisioning profile.
The budget probe times the bridge callback in an alternating ambient and
lofi overlap with cues. It compares tail latency with a 128-frame period
at 48 kHz. A simulator timing is not a deadline measurement on a phone.
