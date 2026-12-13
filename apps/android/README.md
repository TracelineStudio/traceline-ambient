# Traceline Player for Android

This standalone Kotlin prototype opens on **Attic**, stopped. Tap **Play**
to hear the bundled score, **Pause** to keep your place and **Play** to
resume. **Stop** discards queued audio and starts the next Play from the
beginning. Leaving the foreground stops and releases playback. **Sample
credits** identifies the built-in recordings; the APK also carries the
full notices. No sound bank, network connection or account is needed.

## Build and play

On macOS or Linux, install Python 3, JDK 21, the Android SDK Platform 36,
Build
Tools 36.0.0, NDK `30.0.16248370` and Android Platform Tools. Set
`ANDROID_HOME` to the SDK and `JAVA_HOME` to the JDK. From the repository
root:

```sh
rustup target add aarch64-linux-android
export ANDROID_USER_HOME="$PWD/target/ambient/android-user"
apps/android/gradlew -p apps/android --no-daemon :app:assembleDebug
```

This selects a separate Android preferences directory for the local debug
key. The wrapper checks the pinned Gradle distribution checksum. The
pinned Android Gradle plugin supplies Kotlin. Gradle verifies the pinned
CC BY 4.0 pack and bundles Attic and its `MusicCredits/`, plus the engine
and instrument notices. This fetch is build-time only. Gradle also
cross-compiles the shared Rust library without optional playback or
SoundFont features.

The APK is `apps/android/app/build/outputs/apk/debug/app-debug.apk`.
To hear it, select a disposable ARM64 Android emulator with
`ANDROID_SERIAL`, then run:

```sh
adb install -r apps/android/app/build/outputs/apk/debug/app-debug.apk
adb shell am start -n org.traceline.player/.MainActivity
```

Tap **Play**. Android 6.0 (API 23) is the build minimum. The prototype is
ARM64 only; it has no release signing flow, catalog, file picker or
background playback.

## How playback is owned

The foreground activity submits transport commands to one worker. That
worker opens a streaming stereo Float32 `AudioTrack`, creates the score
through the versioned `ScorePlayback` adapter at the track's rate, and
alternates between rendering a reusable direct
buffer and writing its pending bytes. Nonblocking writes allow the
worker to handle commands even when the track's queue is full. Pause
retains both the track's queued frames and any unwritten part of the
current block. Close discards pending commands and ends the loop before
releasing the track and the opaque Rust handle. A replacement waits for
that cleanup on the same executor, not on the UI thread.

## Emulator check

Use a disposable ARM64 API 36 emulator. In its settings, enable airplane
mode and turn off Wi-Fi. Build with the same debug key used for the app:

```sh
apps/android/gradlew -p apps/android --no-daemon :app:assembleDebugAndroidTest
adb install -r apps/android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
```

The probe opens the credits, checks actual `AudioTrack` state and position,
compares the PCM accepted by the track across Pause and Stop, and closes
six playing activities, including a relaunch requested during cleanup.
It also writes two seconds of pre-output PCM through the versioned worker.

For bit-for-bit comparison with a separate engine-only renderer, run the
following from the repository root in Bash. `NDK_BIN` is the Android NDK
LLVM prebuilt `bin` directory on the build host:

```bash
(
  set -euo pipefail
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android23-clang"
  cargo build --locked --release --target aarch64-linux-android \
    -p traceline-ambient-android --example attic_pcm
  python3 tools/score-pack.py
  out=$(mktemp -d target/ambient/android-proof.XXXXXX)
  adb shell run-as org.traceline.player rm -f files/attic-jni.f32le
  adb shell am instrument -w -r org.traceline.player.test/org.traceline.player.PlayerProbe \
    | tee "$out/instrumentation.txt"
  grep -Fq 'Player probe passed' "$out/instrumentation.txt"
  grep -Fq 'INSTRUMENTATION_CODE: -1' "$out/instrumentation.txt"
  probe=$(adb shell mktemp -d /data/local/tmp/attic.XXXXXX | tr -d '\r')
  trap 'adb shell rm -rf "$probe"' EXIT
  adb push target/aarch64-linux-android/release/examples/attic_pcm \
    target/ambient/score-pack/pieces/attic.txt "$probe/"
  adb shell chmod 700 "$probe/attic_pcm"
  adb shell -T "$probe/attic_pcm" "$probe/attic.txt" 48000 1 2 > "$out/rust.f32le"
  adb shell -T run-as org.traceline.player cat files/attic-jni.f32le > "$out/jni.f32le"
  cmp "$out/rust.f32le" "$out/jni.f32le"
  python3 - "$out/jni.f32le" <<'PYPCM'
import math
from pathlib import Path
import struct
import sys

pcm = Path(sys.argv[1]).read_bytes()
assert len(pcm) == 768_000, "Expected two seconds of stereo Float32 at 48 kHz"
samples = [sample for (sample,) in struct.iter_unpack("<f", pcm)]
assert all(math.isfinite(sample) for sample in samples), "Non-finite PCM"
peak = max(map(abs, samples))
assert peak > 0, "Silent PCM"
print(f"Identical stereo PCM: {len(samples) // 2} frames, peak {peak:.6f}")
PYPCM
)
```

The comparison is before Android's mixer or speakers. The playback head
shows that the emulator consumed frames; it is not a measurement of
physical-device latency or a listening judgement.
