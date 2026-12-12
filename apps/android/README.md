# Traceline Player for Android

This standalone Kotlin prototype opens on **Attic**, stopped. Tap **Play**
to hear the bundled score, **Pause** to keep your place and **Play** to
resume. **Stop** discards queued audio and starts the next Play from the
beginning. Leaving the foreground stops and releases playback. **Sample
credits** identifies the built-in recordings; the APK also carries the
full notices. No sound bank, network connection or account is needed.

## Build and play

On macOS or Linux, install JDK 21, the Android SDK Platform 36, Build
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
pinned Android Gradle plugin supplies Kotlin; Gradle packages the score
and credits from their canonical repository files and cross-compiles the
shared Rust library without optional playback or SoundFont features.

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
at the track's rate, and alternates between rendering a reusable direct
buffer and writing its pending bytes. Nonblocking writes allow the
worker to handle commands even when the track's queue is full. Pause
retains both the track's queued frames and any unwritten part of the
current block. Close ends the loop before releasing the track and the
opaque Rust handle. No JNI call or write runs on the UI thread.

## Emulator check

Use a disposable ARM64 API 36 emulator. In its settings, enable airplane
mode and turn off Wi-Fi. Build with the same debug key used for the app:

```sh
apps/android/gradlew -p apps/android --no-daemon :app:assembleDebugAndroidTest
adb install -r apps/android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
adb shell am instrument -w org.traceline.player.test/org.traceline.player.PlayerProbe
```

Expect `Player probe passed`. The probe opens the credits, checks actual
`AudioTrack` state and playback-head position across Pause and Stop,
then closes six activities that have played frames. It checks bad JNI
buffer metadata and writes two seconds of pre-output PCM. The probe
only requires app and test APKs; it does not depend on a sound bank.

For bit-for-bit comparison, build the separate engine-only renderer for
the same target and release profile. `NDK_BIN` is the Android NDK LLVM
prebuilt `bin` directory on the build host:

```sh
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android23-clang"
cargo build --locked --release --target aarch64-linux-android \
  -p traceline-ambient-android --example attic_pcm
out=target/ambient/android-proof
mkdir -p "$out"
probe=$(adb shell mktemp -d /data/local/tmp/attic.XXXXXX | tr -d '\r')
adb push target/aarch64-linux-android/release/examples/attic_pcm \
  crates/ambient/pieces/attic.txt "$probe/"
adb shell chmod 700 "$probe/attic_pcm"
adb exec-out "$probe/attic_pcm" "$probe/attic.txt" 48000 1 2 > "$out/rust.f32le"
adb exec-out run-as org.traceline.player cat files/attic-jni.f32le > "$out/jni.f32le"
cmp "$out/rust.f32le" "$out/jni.f32le"
adb shell rm -rf "$probe"
```

The comparison is before Android's mixer or speakers. The playback head
shows that the emulator consumed frames; it is not a measurement of
physical-device latency or a listening judgement.
