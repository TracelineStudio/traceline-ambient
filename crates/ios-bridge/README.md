# iOS bridge

`TracelinePlayerBridge` declares the iOS app's `ta_player_v1_*`
operations for playback, playlist handoffs and banks. The separate
`TracelineReadingBridge` module exposes [TracelineReadingV1.h][reading-h].
See the [reading transport](../ambient/docs/reading.md) for names,
ordering, fade durations and queue status. `TA_READING_V1_INVALID`
covers invalid arguments, unknown names and invalid UTF-8.
`ta_reading_v1_create` returns `NULL` on bad input. `TA_READING_V1_NEXT`
requests the first unclaimed output frame.

[reading-h]: ../bridge-common/TracelineReadingV1.h

Create and destroy on a serialized producer, which also publishes
commands and reads frame and cue counts. Only the audio callback calls
`ta_reading_v1_render`, with borrowed, aligned, interleaved Float32 stereo
storage. Sizes and capacities are stereo frames, not floats or bytes.
Stop and drain the callback before destroying the handle. The bridge
neither opens an audio device nor owns a callback buffer.

## Written reading music from Swift

Import `TracelineReadingBridge` and keep preparation on the serialized
control producer. For example, when a scene session is already running:

```swift
let utf8 = Array(scoreText.utf8) // supplied by the app
var score: OpaquePointer?
var line: UInt32 = 0
var message = [UInt8](repeating: 0, count: 512)
let parsed = utf8.withUnsafeBufferPointer { bytes in
    message.withUnsafeMutableBufferPointer { diagnostic in
        ta_reading_v1_score_parse(bytes.baseAddress, bytes.count, 7, &score,
                                  &line, diagnostic.baseAddress, diagnostic.count)
    }
}
if parsed == TA_READING_V1_OK, let score {
    defer { ta_reading_v1_score_destroy(score) }
    var accepted: UInt64 = 0
    let status = "phrase".withCString {
        ta_reading_v1_apply_score(session, score, 0, $0, outputFrame, &accepted)
    }
    // Handle status as for ta_reading_v1_apply_state; accepted is valid on success.
} else if parsed == TA_READING_V1_SCORE_ERROR {
    let reason = String(decoding: message.prefix { $0 != 0 }, as: UTF8.self)
    // Give line and reason to the caller. The playing session is unchanged.
}
```

`ta_reading_v1_create_score(rate, score, silence)` can also start a session.
Use `ta_reading_v1_apply_state` to return to a scene. Keep calling
`ta_reading_v1_render` from the callback. An accepted command keeps its
resources even after the preparation handle is released. Stop and drain
the callback before calling `ta_reading_v1_destroy` on control.

## Local C and simulator checks

From the repository root on Apple silicon with Xcode and the Rust iOS
targets installed, run the tests that do not need the music catalog:

```sh
cargo test --locked -p traceline-ambient-ios
cargo test --locked -p traceline-score --test reading_sound -- --nocapture
```

The catalog pass also checks transitions with Shapes and Drift, including
which tempo the listener hears when a fade starts. Stage the verified pack
and give Cargo its absolute path so each test can find it:

```sh
python3 tools/score-pack.py
AMBIENT_SCORE_PACK="$PWD/target/ambient/score-pack" \
  cargo test --locked -p traceline-score catalog_ -- --ignored --nocapture
```

Build and run the native probes:

```sh
cargo build --locked --release -p traceline-ambient-ios
xcrun --sdk macosx clang -std=c11 -O2 -Wall -Wextra -Werror \
  -I crates/bridge-common crates/ios-bridge/tests/reading_sound.c \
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
  -I crates/bridge-common crates/ios-bridge/tests/reading_sound.c \
  target/aarch64-apple-ios-sim/release/libtraceline_ambient_ios.a \
  -o target/reading-c-sim
xcrun simctl spawn "$SIMULATOR_UDID" "$PWD/target/reading-c-sim" --budget
```

The Rust bridge suite calls the `ta_reading_v1_render` C export with a
misaligned raw pointer and checks that it rejects the buffer without
writing samples or advancing the frame counter. The native C probe uses
only aligned or null buffer pointers: C does not define conversion to a
misaligned `float *`.

Use a booted simulator you can use for tests. This native executable does
not require an app install, signing identity or provisioning profile.
The budget probe times the bridge callback in an alternating ambient and
lofi overlap with cues. It compares tail latency with a 128-frame period
at 48 kHz. A simulator timing is not a deadline measurement on a phone.

To measure written playback with the same native entry point, pass
`--reading-budget SCENARIO BLOCK [lines|strings]` to the release C probe. Run each of
`scene`, `score`, `scene-scene`, `scene-score`, and `score-score` at both
128 and 256 frames in separate processes at 48 kHz. Run each score
scenario once with `lines` and once with `strings`. The probe prints
its callback percentiles, maximum, overrun count and process peak RSS.
Repeat the three overlap scenarios with `--reading-budget-live` to time
live synthesis against its own scene–scene reference. The
[reading guide](../ambient/docs/reading.md) describes the matched place
rows and their `--place PLACE STYLE` arguments.
For iPhone qualification use a disposable device runner linked against
the same static library, not the simulator. The probe does not run
inside the reading app or use the system audio output.

## Standalone score playback from Swift

The existing XCFramework build also includes the [versioned score C
ABI][score-abi] in the `TracelineScoreBridge` module. This module is
independent of the iOS player and reading transport. Add
[`TracelineScore.swift`](swift/TracelineScore.swift) to your host target:

```swift
let name = try TracelineScore.companionName(in: text)
let companion = try name.map { ($0, try host.loadCompanion(named: $0)) }
let score = try TracelineScore(text, companion: companion)
let renderer = try score.prepare(rateHz: rate, seed: seed)
try renderer.withUnsafeNativeHandle { handle in
    // Register the handle in a native stream context before starting.
    // The callback calls ta_score_v1_render. Stop and drain the stream
    // before leaving this scope, even on a stream error.
    try host.runAndDrain(handle)
}
```

Treat the discovered name as untrusted text. `host.loadCompanion`
resolves it only within the score's authorized document context, not as
an unrestricted path. `host.runAndDrain` is the application's stream
code. The wrapper does not ship audio output. Keep the final reference on
control so `deinit` never runs on audio. A `TracelineScoreError` gives
status, line and message; line zero means the error applies to the whole
input. Omit `companion` for a self-contained score.

Build the existing XCFramework, then run the packaged C and Swift
consumers on a booted simulator without signing or installing an app:

```sh
apps/ios/build.sh
SIMULATOR_UDID=... crates/ios-bridge/tests/score-sim.sh
```

The Swift probe uses a native thread to simulate a final in-flight
callback and joins it before releasing ownership. This tests adapter
lifetime, not the behavior of an audio device or system stream.

[score-abi]: ../bridge-common/README.md
