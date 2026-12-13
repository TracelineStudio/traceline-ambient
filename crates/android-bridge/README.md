# Android reading bridge

The app owns the stream. Kotlin calls `org.traceline.ambient.ReadingSound`
from a serialized control thread; the app's native callback calls
`ta_sound_render` directly on the same session. The reading API has no
JNI render method. The library has no audio output or Oboe/AAudio
dependency.
The [reading transport guide][reading] is the canonical list of eight
scenes, four styles and eight events. The bridge adds no aliases.

[reading]: ../ambient/docs/reading.md

## Written reading music from Kotlin

Keep the score handle and session control on the app's serialized
producer. The app loads the text and passes its UTF-8 bytes:

```kotlin
try {
    val score = ReadingSound.parseScore(text.encodeToByteArray(), 7L)
    try {
        val accepted = ReadingSound.applyScore(session, score, false,
            "phrase", outputFrame)
        // Negative values are the same transport statuses as applyState.
    } finally {
        ReadingSound.destroyScore(score)
    }
} catch (error: ReadingSound.ScoreException) {
    // Report error.line (0 for a whole-score error) and error.message.
}
```

Alternatively `createScore(rate, score, silence)` opens a fresh session.
Return to a scene with `applyState`. The C callback calls the same
`ta_sound_render` as before and never calls JNI. An accepted command owns
its prepared deck independently of the score handle. Stop and drain
before destroying the session on control.

## Control from Kotlin

Package the [Java declaration](java/org/traceline/ambient/ReadingSound.java)
with the app and preserve its binary class name and native method names
when shrinking (`-keep class org.traceline.ambient.ReadingSound { *; }`).
The class loads `libtraceline_ambient_android.so`. The Java declarations
are directly callable from Kotlin.

```kotlin
import org.traceline.ambient.ReadingSound

// Negotiate the stream first, without starting callbacks.
val seed = ReadingSound.seedFromUtf8("4f2a91".encodeToByteArray())
val handle = ReadingSound.create(rateHz, "scifi", "ambient", 3, seed, false)
check(handle != 0L)
// Give this handle to the app's native stream context before starting it.
val frame = ReadingSound.applyState(
    handle, "taverne", "folk", 4, seed, false, "immediate", ReadingSound.NEXT
)
if (frame >= 0) ReadingSound.trigger(handle, "cloche", frame)
```

| Call | Contract |
| --- | --- |
| `create(rate, scene, style, intensity, seed, silence)` | Returns a handle, or `0` for invalid input. Rate is the negotiated Hz value (8000–384000); intensity is 1–5. Construction can allocate. |
| `applyState(handle, scene, style, intensity, seed, silence, transition, frame)` | Submits the entire state; returns the accepted output frame or a negative status. |
| `trigger(handle, event, frame)` | Queues a cue; returns the accepted output frame or a negative status. |
| `nextFrame(handle)`, `missedCues(handle)` | Snapshots of the frame clock and the cumulative number of accepted but suppressed cues. Zero for a null handle. |
| `seedFromUtf8(bytes)` | Exact UTF-8 bytes; empty and embedded NUL are valid. Throws `IllegalArgumentException` on null or malformed input. `Long` preserves all 64 seed bits, not a signed seed range. |
| `intensityFromLevel(level)` | Returns 0, 0.25, 0.5, 0.75 or 1 for 1–5; otherwise −1. |
| `destroy(handle)` | Frees the session on control after drain; `0` is a no-op. Do not retain, invent or reuse a nonzero handle. |

Use a nonnegative frame or `NEXT` (−1) for the first unclaimed frame at
publication. Accepted frames are nonnegative. The frame streams and
retry rules are the same as in Rust and C; state uses a different stream
from cues. Same-frame states precede cues. `phrase` waits for the next
boundary before its 250 ms crossfade; `lente` uses four outgoing bars;
`immediate` uses 50 ms starting at the accepted frame. `silence` fades
for 30 ms before freezing the transport and resumes from that position,
unless a new musical target has been submitted. The frame clock advances
in silence. See the [reading transport guide][reading] for all guarantees.

| JNI result | Corresponding C status | Meaning |
| --- | --- | --- |
| ≥ 0 | `TA_SOUND_OK` (0) | Accepted frame. |
| −1 | `TA_SOUND_INVALID` (−1) | Invalid arguments; includes unknown or null names and frames below −1. |
| −2 | `TA_SOUND_BUSY` (1) | Target pending or fading, publication contention, or no free deck slot for a replacement in a session that has accepted a score. The request is not queued. |
| −3 | `TA_SOUND_FULL` (2) | Cue or silence queue full. |
| −4 | `TA_SOUND_LATE` (3) | Timestamp already claimed or outside the supported clock range. |
| −5 | `TA_SOUND_OUT_OF_ORDER` (4) | Timestamp precedes an accepted command in its stream. |

If both decks are frozen, waiting in silence does not free a slot.
Resume with the last accepted target, changing only `silence` to `false`.
Let the fade finish, then retry the replacement with `NEXT` or another
available output frame.

The native bridge does not validate the lifetime of a nonzero handle.
Only the app can stop its stream and exclude future calls. Never use a
Java object reference as the native session pointer. Pass the handle to
your stream setup through JNI outside the callback, then keep it in your
native context (convert from `jlong` through `uint64_t` and `uintptr_t`).

## Native render and stop

Use the shared [C/C++ header][header]. Link the `.so` or resolve its render
symbol before starting the stream. Negotiate exactly two interleaved
Float32 channels (`oboe::AudioFormat::Float` or `AAUDIO_FORMAT_PCM_FLOAT`)
and confirm the actual format, channel count and sample rate after open.
Use that rate at creation. Recreate the session off callback for a
reconfigured stream; don't render a stereo buffer into another format.

[header]: ../ios-bridge/include/TracelineReadingSound.h

```cpp
// Oboe method on the app's callback class:
oboe::DataCallbackResult onAudioReady(oboe::AudioStream*, void* audioData,
                                    int32_t numFrames) override;
// AAudio callback; userData points to the app's native stream context:
aaudio_data_callback_result_t callback(AAudioStream*, void* userData,
                                       void* audioData, int32_t numFrames);
// Both call the same C ABI:
int32_t ta_sound_render(TASound*, float* stereo, uint32_t frames,
                        uint32_t capacity_frames);
```

Reject negative frame counts before converting to `uint32_t`. Use
`capacity_frames = frames` when the callback buffer supplies exactly
that many stereo pairs. These parameters count **frames**, not floats
or bytes. Each frame is two writable, aligned floats in left/right
order; the storage can be uninitialized. The borrow is exclusive to the
render call and must not alias the session. A successful call writes
exactly `2 * frames` floats and retains nothing. Zero frames with a
non-null, aligned pointer is valid. Invalid capacity, null pointers,
misalignment or sizes that cannot form a Rust slice return
`TA_SOUND_INVALID` without touching the buffer or advancing the clock.
The bridge cannot verify the storage behind a pointer or a false capacity.

There is one render caller at a time; it can overlap the serialized
producer. The render path does not attach to the JVM, allocate, acquire
a lock or wait. If metadata is invalid, report it from control and
return the callback's stop result (`Stop` / `AAUDIO_CALLBACK_RESULT_STOP`);
do not try a second render or write into an invalid buffer. Do not use
stream-control APIs from the audio or error callback. Hand error handling
to the control thread. To tear down:

1. Stop submitting commands and request stream stop on control.
2. Wait on control for stop and close to finish; stop requests alone are
   not a drain. Ensure that no data callback is in flight or can reenter,
   including during disconnect or error recovery.
3. Once control calls are also drained, destroy the session exactly once
   and discard the handle. Keep the stream context alive until any error
   callbacks that can access it are done as well.

## Build and check

From the repository root, with an installed NDK (r29) and Rust toolchain:

```sh
export ANDROID_NDK_HOME=/path/to/sdk/ndk/29.0.14206865
rustup target add aarch64-linux-android armv7-linux-androideabi
cargo install --locked cargo-ndk --version 4.1.2
cargo ndk --platform 21 -t arm64-v8a -t armeabi-v7a \
  -o target/ambient/android/jniLibs \
  build --release --locked -p traceline-ambient-android
```

The bridge can link at API 21. The app must select a stream API available
on the device; AAudio starts at API 26. Inspect each `.so` with the NDK's
`llvm-readelf -h --dyn-syms --wide`; look for the matching `Machine`,
`Java_org_traceline_ambient_ReadingSound_*` and `ta_sound_render`.

```sh
cargo test --locked -p traceline-ambient-android
cargo build --locked --release -p traceline-ambient-android
JAVA_HOME=/path/to/jdk crates/android-bridge/tests/host.sh
```

The desktop JVM probe calls JNI and renders through the loaded library's
native symbol. It checks the PCM of a session scheduled from Java against
a C-scheduled one, including real musical changes with all three fades.
It compares jumps at both fade boundaries against uninterrupted signals
and verifies that an abrupt splice can exceed each boundary limit. The Rust
tests compare C against direct Rust, count heap operations around the C
export and check rejection of a misaligned pointer. None of these checks
imply bit-identical PCM across CPUs or Android ABIs.

With a disposable Android runtime, build and run the same C probe as a
standalone native process. Set `NDK_BIN` to the NDK LLVM prebuilt `bin`
directory and select the target runtime with `ANDROID_SERIAL`. For ARM64:

```sh
libs=target/ambient/android/jniLibs/arm64-v8a
"$NDK_BIN/aarch64-linux-android21-clang" -std=c11 -O2 -Wall -Wextra -Werror \
  -I crates/ios-bridge/include crates/android-bridge/tests/reading_host.c \
  -L "$libs" -ltraceline_ambient_android -lm -o "$libs/reading_host"
probe=$(adb shell mktemp -d /data/local/tmp/reading.XXXXXX | tr -d '\r')
adb push "$libs/reading_host" "$libs/libtraceline_ambient_android.so" "$probe/"
adb shell "cd $probe && chmod 700 reading_host && LD_LIBRARY_PATH=. ./reading_host"
adb shell "rm -rf $probe"
```

For ARMv7, use `armv7a-linux-androideabi21-clang`, `armeabi-v7a` and a
runtime that supports 32-bit ARM processes. Compilation and export
inspection are not execution. This reading bridge probe uses no audio
stream and establishes neither a physical-device callback deadline nor
acoustic continuity. The score player has its own output check below.

## Score playback in the Android player

The same shared library also exports three separate JNI methods for
`org.traceline.player.ScoreNative`, used by the [Kotlin player][player].
These do not open a reading session or change the reading ABI above.

- `create(utf8, rate, seed)` parses a self-contained score at 8000–384000
  Hz and returns an opaque handle, or `0` for invalid input. `Long` is
  the seed's full 64-bit bit pattern. Construction may allocate.
- `render(handle, buffer, frames)` renders from the start of the buffer,
  irrespective of Java position and limit. Success returns `frames` and
  writes exactly two interleaved Float32 samples per frame, in native
  byte order. Invalid handles (`0`), negative counts, non-direct buffers,
  misalignment and insufficient capacity return `-1` without rendering.
- `destroy(handle)` frees the handle and returns `true`; `0` returns
  `false` without doing anything.

Only the owning worker may call these methods on a session. Supply a
live handle and a writable, aligned `ByteBuffer.allocateDirect` buffer,
not an alias of the engine or a read-only view. JNI cannot establish the
lifetime of a nonzero handle or require Java buffer ownership. The
worker must finish using both before freeing either; the native bridge
keeps neither a JVM reference nor a pointer to the buffer after return.
The player's Stop discards this session; Play from stopped creates a
fresh engine with the same score and seed.

[player]: ../../apps/android/README.md

The standalone native `reading_host` also accepts `--reading-budget
SCENARIO BLOCK [lines|strings]`. Run `scene`, `score`, `scene-scene`, `scene-score` and
`score-score` separately at 128 and 256 frames on the physical Android
hardware. Run each score scenario once with `lines` and once with
`strings`. The test works without audio output; its callback timings and
peak RSS do not qualify the app mixer, and an emulator does not qualify
an e-ink reader.
Repeat the three overlap scenarios with `--reading-budget-live` to time
live synthesis against its own scene–scene reference.

## Standalone score playback from Kotlin

The same shared library exports the [versioned score C ABI][score-abi].
Use the canonical `crates/bridge-common/TracelineScore.h` with either
Android ABI. Package the [Java declarations][score-java] alongside your
Kotlin code and preserve their binary class and native method names
when shrinking (`-keep class org.traceline.ambient.ScorePlayback { *; }`).

```kotlin
val utf8 = text.encodeToByteArray()
val name = ScorePlayback.companionName(utf8)
val shared = name?.let { host.loadCompanion(it) }
val renderer = ScorePlayback.parse(utf8, name?.encodeToByteArray(), shared).use {
    it.prepare(rateHz, seed, ScorePlayback.Placement.STEREO)
}
renderer.use {
    it.withUnsafeNativeHandle { handle ->
        // Register handle on native control. The callback calls
        // ta_score_v1_render without attaching to the VM or calling JNI.
        host.runAndDrain(handle)
    }
}
```

The host supplies `loadCompanion` and `runAndDrain`. Treat the queried
name as untrusted text. Resolve it only within the score's authorized
document context, not as an unrestricted path. A name query reads no
files and does not validate notation. A `ScorePlayback.ScoreException`
from parsing or preparing carries the status, line and message. A closed
owner rejects further calls, and closing it again is a no-op. The unsafe
borrow rejects other renderer operations while active. Stop and drain
the native stream before returning from it, even on errors.

To pull from a worker instead, allocate a direct `ByteBuffer` once, set
its byte order to `ByteOrder.nativeOrder()` and reuse it with
`renderer.renderOnWorker`. Rendering writes from the start of the buffer,
ignoring position and limit. Check status and join the worker before
closing the renderer. Kotlin preserves the seed's 64 bits in `Long`.

Use the existing Android build commands above. To check Kotlin control
and worker rendering on a desktop JVM with a JDK and `kotlinc`:

```sh
cargo build --locked --release -p traceline-ambient-android
crates/android-bridge/tests/score-host.sh
```

The probe compares worker PCM with a native callback on the same host,
and joins the native thread before destruction. It does not claim that
Android audio output or any emulator/device timing has been tested.

[score-abi]: ../bridge-common/README.md
[score-java]: java/org/traceline/ambient/ScorePlayback.java
