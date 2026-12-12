#!/usr/bin/env bash
set -euo pipefail

# Run from the repository root with JAVA_HOME pointing to a JDK.
: "${JAVA_HOME:?Set JAVA_HOME to a JDK}"
bridge=crates/android-bridge
include=crates/ios-bridge/include
out=${1:-target/ambient/android/host}
mkdir -p "$out"
out=$(cd "$out" && pwd)
case $(uname -s) in
    Darwin) platform=darwin; suffix=dylib; shared=(-dynamiclib) ;;
    Linux) platform=linux; suffix=so; shared=(-shared -fPIC) ;;
    *) echo "Run the host probe on macOS or Linux" >&2; exit 1 ;;
esac
lib=$(cd "${CARGO_TARGET_DIR:-target}/release" && pwd)
clang "${shared[@]}" -DJVM_HOST -std=c11 -O2 -Wall -Wextra -Werror \
    -I "$include" -I "$JAVA_HOME/include" -I "$JAVA_HOME/include/$platform" \
    "$bridge/tests/reading_host.c" -L "$lib" -Wl,-rpath,"$lib" \
    -ltraceline_ambient_android -lm -o "$out/libreading_host.$suffix"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -d "$out" \
    "$bridge/java/org/traceline/ambient/ReadingSound.java" "$bridge/tests/ReadingHost.java"
"$JAVA_HOME/bin/java" -Xcheck:jni -Djava.library.path="$lib:$out" -cp "$out" \
    org.traceline.ambient.ReadingHost
