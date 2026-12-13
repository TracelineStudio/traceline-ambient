# Native score playback ABI

Use [TracelineScore.h](TracelineScore.h) to play a prepared, standalone
score in a host-owned stream. It does not schedule reading events,
resolve playlists, load SoundFonts, or open audio devices. Use the
versioned [reading transport][reading] when music follows reading state.
The [iOS player bridge][player] separately handles the app’s playlists,
pause fades and SoundFonts. For an offline playlist or a preloaded
bank, use the Rust API.

[reading]: TracelineReadingV1.h
[player]: ../ios-bridge/include/TracelinePlayerV1.h

## Control and audio ownership

1. Check `ta_score_abi_version()` and call `ta_score_v1_parse` on
   control. Pass the UTF-8 bytes and byte lengths, without a trailing
   NUL. Use `ta_score_v1_companion_name` to discover the exact album name
   before parsing. It scans the header without validating the score.
   Treat that name as untrusted input. Resolve it only within the score's
   authorized document context, not as an unrestricted path. Supply the
   exact name and the companion text if the score names one.
   The application locates and reads both documents;
   the library never opens them. Parsing returns an opaque score or a
   stable status with a line and message in storage you supply.
2. Negotiate the stream before starting callbacks. Confirm its actual
   rate, two channels, and interleaved Float32 format. Prepare a renderer
   with that rate, the full 64-bit seed and the chosen stereo placement.
   You can reuse the parsed score to prepare another renderer or retire
   it immediately. Preparing a renderer never borrows the score.
3. Give the callback the renderer and use `ta_score_v1_render` on its
   borrowed, writable output. Count capacity and length in stereo
   frames; each frame is two floats in left/right order. If a host
   negotiates planar output, render into bounded, preallocated stereo
   scratch and split it into the planes; don't allocate in the callback.
   An invalid buffer returns an error without writing or advancing the
   output clock. Handle stream errors on control, not by opening,
   closing, or reconfiguring the stream inside the callback.
4. Stop the host stream on control and exclude future callback entries.
   Drain all in-flight calls (including error callbacks that hold the
   context) before destroying the renderer and then releasing the host
   context. A stop request alone is not a drain. Reprepare at a new rate
   off callback if the host reconfigures its stream.

Each renderer has one caller at a time, **including** frame and end
queries. Query on the owning worker, in the callback, or when rendering
is stopped and drained; the queries are not cross-thread snapshots.
`ta_score_v1_over` marks the last musical step of a finite score, not
silence: let the tail ring if the host wants it. There is no shared
stream state or automatic stop. Invalid nonzero handles or false
capacities are not detectable. Read the header for pointer, alignment,
and diagnostics contracts.

## Keep the callback native

The existing [iOS XCFramework][ios] stages this header and imports it as
`TracelineScoreBridge`. Add the [Swift owner][swift] to your host. It
lends the renderer to a scoped stream run; it does not manage routing,
interruptions or conversion to planar buffers. Keep an owner on control and return from the borrow only
after the stream drains.

The existing [Android library][android] exports the same C entry
points. Kotlin calls `ScorePlayback` through JNI on control, or uses its
worker render method with one reusable direct buffer. Give a native
callback the renderer on setup and call the C export without entering
JNI. Keep audio focus, routing and stream ownership in the host.

[ios]: ../ios-bridge/README.md#standalone-score-playback-from-swift
[swift]: ../ios-bridge/swift/TracelineScore.swift
[android]: ../android-bridge/README.md#standalone-score-playback-from-kotlin

## Checks

From the repository root, build both bridges and run their Rust suites.
The shared Rust test checks exact same-target PCM and counts Rust heap
allocations, reallocations and frees during the C render call. It does
not compare PCM across different targets.

```sh
cargo test --locked -p traceline-ambient-ios -p traceline-ambient-android
cargo build --locked --release -p traceline-ambient-ios
clang -std=c11 -O2 -Wall -Wextra -Werror -I crates/bridge-common \
  crates/bridge-common/tests/score_host.c \
  target/release/libtraceline_ambient_ios.a -lm -o target/score-c-host
target/score-c-host crates/ambient/fixtures/pieces/morning.txt \
  crates/ambient/fixtures/pieces/shared.txt
```

Check the exported names in each release library against the versioned
headers and JNI declarations. Pass the built libraries, using `.dylib`
for the Android bridge on macOS, or `.so` on Linux and Android:

```sh
cargo build --locked --release -p traceline-ambient-ios -p traceline-ambient-android
python3 tools/test-native-exports.py ios target/release/libtraceline_ambient_ios.a
python3 tools/test-native-exports.py android target/release/libtraceline_ambient_android.dylib
```

The bridge guides list the downstream Swift, Kotlin and reading checks.
Their render probes do not open the system output or measure physical
playback. A simulator and a desktop JVM also don't establish callback
latency on a phone.
