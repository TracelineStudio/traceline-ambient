#!/usr/bin/env python3
"""Check that built native bridges expose only their versioned interfaces."""

import argparse
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
COMMON = ROOT / "crates/bridge-common"
PLAYER = ROOT / "crates/ios-bridge/include/TracelinePlayerV1.h"
JAVA = ROOT / "crates/android-bridge/java/org/traceline/ambient"


def expected_exports(bridge):
    headers = [COMMON / "TracelineScore.h", COMMON / "TracelineReadingV1.h"]
    if bridge == "ios":
        headers.append(PLAYER)
    expected = {
        name
        for header in headers
        for name in re.findall(
            r"\b(ta_score_abi_version|ta_(?:score|reading|player)_v1_\w+)\s*\(",
            header.read_text(encoding="utf-8"),
        )
    }
    if bridge == "android":
        for owner in ("ReadingSoundV1", "ScorePlayback"):
            source = (JAVA / f"{owner}.java").read_text(encoding="utf-8")
            expected.update(
                f"Java_org_traceline_ambient_{owner}_{method}"
                for method in re.findall(r"\bnative\s+\S+\s+(\w+)\s*\(", source)
            )
    return expected


def bridge_exports(library, nm):
    with library.open("rb") as file:
        elf = file.read(4) == b"\x7fELF"
    command = [nm] if nm else ["nm"]
    if nm is None and sys.platform == "darwin":
        # The archive also contains compiler-builtins Rust bitcode. Only
        # native objects can define the bridge's linkable C entry points.
        command = ["xcrun", "llvm-nm", "--no-llvm-bc"]
    if elf:
        command.append("--dynamic")
    output = subprocess.check_output(
        [*command, "--defined-only", "--extern-only", "--just-symbol-name", str(library)],
        text=True,
    )
    names = (line.strip().removeprefix("_") for line in output.splitlines())
    return {name for name in names if name.startswith(("ta_", "Java_org_traceline_"))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bridge", choices=("ios", "android"))
    parser.add_argument("libraries", type=Path, nargs="+")
    parser.add_argument("--nm", help="Use a target-specific symbol reader, such as the NDK's llvm-nm")
    args = parser.parse_args()
    expected = expected_exports(args.bridge)
    passed = True
    for library in args.libraries:
        actual = bridge_exports(library, args.nm)
        missing, unexpected = expected - actual, actual - expected
        if missing or unexpected:
            print(f"{library.name}: native export mismatch", file=sys.stderr)
            for label, names in (("missing", missing), ("unexpected", unexpected)):
                for name in sorted(names):
                    print(f"  {label}: {name}", file=sys.stderr)
            passed = False
        else:
            print(f"{library.name}: exactly {len(actual)} versioned bridge exports")
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
