#!/usr/bin/env bash
set -euo pipefail

# Run from the repository root with the host bridge already built in release.
: "${JAVA_HOME:?Set JAVA_HOME to a JDK}"
bridge=crates/android-bridge
common=crates/bridge-common
out=${1:-target/ambient/android/score-host}
mkdir -p "$out"
out=$(cd "$out" && pwd)
case $(uname -s) in
    Darwin) platform=darwin; suffix=dylib; shared=(-dynamiclib) ;;
    Linux) platform=linux; suffix=so; shared=(-shared -fPIC) ;;
    *) echo "Run the host probe on macOS or Linux" >&2; exit 1 ;;
esac
lib=$(cd "${CARGO_TARGET_DIR:-target}/release" && pwd)
clang "${shared[@]}" -std=c11 -O2 -Wall -Wextra -Werror -pthread \
    -I "$common" -I "$common/tests" -I "$JAVA_HOME/include" -I "$JAVA_HOME/include/$platform" \
    "$bridge/tests/score_callback_jni.c" "$common/tests/score_callback.c" \
    -L "$lib" -Wl,-rpath,"$lib" -ltraceline_ambient_android -o "$out/libscore_callback_probe.$suffix"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -d "$out" \
    "$bridge/java/org/traceline/ambient/ScorePlayback.java"
runtime=(-include-runtime)
classpath="$out"
if [[ -n ${KOTLIN_RUNTIME:-} ]]; then
    runtime=(-no-stdlib -no-reflect)
    classpath="$classpath:$KOTLIN_RUNTIME"
fi
"${KOTLINC:-kotlinc}" -cp "$classpath" "$bridge/tests/ScorePlaybackProbe.kt" \
    "${runtime[@]}" -d "$out/score-probe.jar"
fixtures=crates/ambient/fixtures/pieces
"$JAVA_HOME/bin/java" -Xcheck:jni -Djava.library.path="$lib:$out" \
    -cp "$classpath:$out/score-probe.jar" org.traceline.ambient.ScorePlaybackProbe \
    "$fixtures/morning.txt" "$fixtures/shared.txt"
