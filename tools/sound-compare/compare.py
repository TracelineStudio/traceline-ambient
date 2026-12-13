#!/usr/bin/env python3
"""Render two tracked revisions and measure aligned samples without listening."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import platform
import re
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
LEGACY_PIECES = Path("crates/ambient")
PACK = Path("target/catalog")
RATE, CHANNELS, MINUTES = 48_000, 2, 3
WINDOW, CLIP = 5, 15
FRAME_BYTES = CHANNELS * 4
PILOT = (
    ("Nebula VII", "nebula-7", 1),
    ("Shore", "shore", 6),
    ("Foundry", "foundry", 1),
)


def command(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, text=True).strip()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def score_inputs(tree, slug):
    root = PACK if (tree / PACK).is_dir() else LEGACY_PIECES
    candidates = [root / "pieces" / f"{slug}{ext}" for ext in (".tlscore", ".tlambient", ".txt")]
    if slug == "foundry":
        sketches = root / "sketches" if root == PACK else root / "pieces/sketches"
        candidates.append(sketches / "foundry.txt")
    score = next((path for path in candidates if (tree / path).is_file()), None)
    if score is None:
        raise ValueError(f"no score for {slug} in the revision or its pinned catalog")
    data = (tree / score).read_bytes()
    inputs = {"score": {"path": score.as_posix(), "sha256": digest(data)}, "album": None}
    # Match the notation loader: only an album line before the first block
    # can name the single companion, and its name ends at whitespace.
    for line in data.decode("utf-8").splitlines():
        line = line.strip()
        if line.startswith("["):
            break
        words = line.split()
        if words and words[0] == "album":
            if len(words) > 1 and not words[1].startswith("#"):
                album = score.parent / words[1]
                path = (tree / album).resolve()
                if not path.is_relative_to(tree):
                    raise ValueError(f"{score}: album must stay inside the revision")
                inputs["album"] = {"path": album.as_posix(), "sha256": digest(path.read_bytes())}
            break
    return inputs


def float_wav(path):
    # The renderer and our excerpts use the same fixed RIFF layout.
    data = path.read_bytes()
    if len(data) < 44 or data[:4] != b"RIFF" or data[8:16] != b"WAVEfmt ":
        raise ValueError(f"{path.name}: expected a renderer WAV")
    size, fmt, channels, rate, byte_rate, align, bits = struct.unpack_from("<IHHIIHH", data, 16)
    if size != 16 or fmt != 3 or bits != 32 or data[36:40] != b"data":
        raise ValueError(f"{path.name}: expected a 32-bit float renderer WAV")
    if (rate, channels) != (RATE, CHANNELS):
        raise ValueError(f"{path.name}: incomparable WAV: {rate} Hz, {channels} channels; "
                         f"expected {RATE} Hz, {CHANNELS} channels")
    count = len(data) - 44
    if (struct.unpack_from("<I", data, 4)[0] != len(data) - 8
            or struct.unpack_from("<I", data, 40)[0] != count
            or align != FRAME_BYTES or byte_rate != rate * align or count % align):
        raise ValueError(f"{path.name}: inconsistent WAV header or sample length")
    return memoryview(data)[44:]


def dbfs(square_mean):
    return 10 * math.log10(square_mean) if square_mean else None


def measure(before, after):
    frames = RATE * MINUTES * 60
    if len(before) != frames * FRAME_BYTES or len(after) != len(before):
        raise ValueError(f"incomparable WAV: expected {frames} frames on each side")
    identical = before == after
    energy = [0.0] * 4
    windows = []
    step = WINDOW * RATE * FRAME_BYTES
    for start in range(0, len(before), step):
        left_a = right_a = left_b = right_b = residual = 0.0
        a = struct.iter_unpack("<ff", before[start:start + step])
        b = a if identical else struct.iter_unpack("<ff", after[start:start + step])
        if identical:
            for al, ar in a:
                left_a += al * al
                right_a += ar * ar
            left_b, right_b = left_a, right_a
        else:
            for (al, ar), (bl, br) in zip(a, b):
                left_a += al * al
                right_a += ar * ar
                left_b += bl * bl
                right_b += br * br
                residual += (bl - al) ** 2 + (br - ar) ** 2
        for i, size in enumerate((left_a, right_a, left_b, right_b)):
            energy[i] += size
        if not identical:
            windows.append((residual, start // (RATE * FRAME_BYTES)))
    if not all(map(math.isfinite, energy)):
        raise ValueError("non-finite sample in render")
    levels = [dbfs(size / frames) for size in energy]
    channels = {}
    for i, name in enumerate(("left", "right")):
        a, b = levels[i], levels[i + 2]
        channels[name] = (a, b, b - a if a is not None and b is not None else None)
    ranked = [(start, dbfs(residual / (WINDOW * RATE * CHANNELS)))
              for residual, start in sorted(windows, key=lambda row: (-row[0], row[1]))]
    return identical, channels, ranked


def write_clip(path, samples, start):
    size = CLIP * RATE * FRAME_BYTES
    header = struct.pack("<4sI4s4sIHHIIHH4sI", b"RIFF", 36 + size, b"WAVE", b"fmt ",
                         16, 3, CHANNELS, RATE, RATE * FRAME_BYTES, FRAME_BYTES,
                         32, b"data", size)
    offset = start * RATE * FRAME_BYTES
    with path.open("wb") as out:
        out.write(header)
        out.write(samples[offset:offset + size])
    return digest(path.read_bytes())


def snapshot(revision, tree, toolchain, host):
    archive = tree.with_suffix(".tar")
    subprocess.run(["git", "archive", "--output", archive, revision], cwd=ROOT, check=True)
    tree.mkdir()
    subprocess.run(["tar", "-xf", archive, "-C", tree], check=True)
    archive.unlink()
    pack_tool = tree / "tools/score-pack.py"
    if pack_tool.is_file():
        subprocess.run([sys.executable, pack_tool, "--output", tree / PACK],
                       cwd=tree, check=True)
    target = tree / "target"
    subprocess.run(["cargo", f"+{toolchain}", "build", "--locked", "--release",
                    "--no-default-features", "--manifest-path", "crates/ambient/Cargo.toml",
                    "--example", "render",
                    "--target", host, "--target-dir", target], cwd=tree, check=True)
    binary = target / host / "release/examples/render"
    return binary.with_suffix(".exe") if sys.platform == "win32" else binary


def db(level):
    return "-inf" if level is None else f"{level:+.3f}"


def compare(revisions, work, output):
    toolchain = command("rustup", "show", "active-toolchain").split()[0]
    rustc = command("rustc", f"+{toolchain}", "-vV")
    host = re.search(r"^host: (.+)$", rustc, re.MULTILINE)[1]
    environment = {"platform": platform.platform(), "rustc": rustc,
                   "cargo": command("cargo", f"+{toolchain}", "--version"),
                   "target": host, "toolchain": toolchain}
    settings = {"profile": "release", "locked": True, "features": "none",
                "rate_hz": RATE, "channels": CHANNELS, "encoding": "float32",
                "minutes": MINUTES, "start_seconds": 0, "spatial": "stereo",
                "sounds": "built-in; no bank, piano table override or external recordings",
                "mastering": "off"}
    report = ["Sound comparison (measurements only)",
              f"Before: {revisions[0]}", f"After:  {revisions[1]}",
              "Both renders use the same host, toolchain and settings in this run.",
              json.dumps(environment, indent=2), json.dumps(settings, indent=2)]
    snapshots = {}
    for revision in dict.fromkeys(revisions):
        tree = work / revision
        snapshots[revision] = tree, snapshot(revision, tree, toolchain, host)
    for title, slug, seed in PILOT:
        report.extend(("", f"{title} (seed {seed})"))
        inputs, audio = [], []
        for side, revision in zip(("before", "after"), revisions):
            tree, binary = snapshots[revision]
            sources = score_inputs(tree, slug)
            path = output / f"{slug}-{side}.wav"
            args = ["--piece", sources["score"]["path"], "--seed", str(seed),
                    "--minutes", str(MINUTES), "--rate", str(RATE), "--bits", "32"]
            subprocess.run([binary, *args, "--out", path], cwd=tree, check=True)
            samples = float_wav(path)
            inputs.append(sources)
            audio.append(samples)
            report.append(f"  {side} render: {path.name}, samples SHA-256 {digest(samples)}")
            report.append(f"  {side} renderer arguments: {json.dumps(args)}")
            for role, source in sources.items():
                text = f"{source['path']} (SHA-256 {source['sha256']})" if source else "none"
                report.append(f"  {side} {role}: {text}")
        changed = [role for role in inputs[0] if inputs[0][role] != inputs[1][role]]
        if changed:
            report.append(f"  Inputs changed ({', '.join(changed)}); not an engine-only comparison.")
        else:
            report.append("  Score inputs unchanged; any difference is on the renderer/build side.")
        identical, channels, windows = measure(*audio)
        report.append("  Samples match bit for bit." if identical else "  Sample bits differ.")
        for name, (a, b, delta) in channels.items():
            change = f"{delta:+.3f} dB" if delta is not None else "undefined (silence)"
            report.append(f"  {name} RMS: {db(a)} -> {db(b)} dBFS; change {change}")
        if windows:
            report.append("  Ranked five-second windows (residual RMS, dBFS):")
            report.extend(f"    {start:3d}-{start + WINDOW:3d} s: {db(level)}"
                          for start, level in windows)
            start = max(0, min(windows[0][0] - (CLIP - WINDOW) // 2, MINUTES * 60 - CLIP))
            report.append(f"  Matched excerpts: {start}-{start + CLIP} s, original gain.")
            for side, samples in zip(("before", "after"), audio):
                clip = output / f"{slug}-clip-{side}.wav"
                report.append(f"    {clip.name} (WAV SHA-256 {write_clip(clip, samples, start)})")
    text = "\n".join(report) + "\n"
    (output / "report.txt").write_bytes(text.encode("utf-8"))
    (output / "listening.txt").write_text(
        f"Measurements: report.txt (SHA-256 {digest(text.encode('utf-8'))})\n"
        "Status: not listened to.\n\n"
        "For each listening verdict, name the piece, both WAV filenames, the time span,\n"
        "the listening setup and what you heard. The report identifies the exact\n"
        "revisions, inputs and WAVs; do not carry a verdict over to a different report.\n",
        encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", help="Git revision to render first")
    parser.add_argument("after", help="Git revision to compare with it")
    parser.add_argument("--name", required=True, help="new run directory name under target/ambient/sound-compare")
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]*", args.name):
        parser.error("--name must start with a letter or digit and use only letters, digits, - and _")
    parent = ROOT / "target/ambient/sound-compare"
    result = parent / args.name
    try:
        if result.exists():
            raise ValueError(f"{result} already exists; choose a fresh --name")
        revisions = [command("git", "rev-parse", "--verify", "--end-of-options", f"{ref}^{{commit}}")
                     for ref in (args.before, args.after)]
        parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=parent, prefix=".work-") as temporary:
            work = Path(temporary)
            output = work / "output"
            output.mkdir()
            compare(revisions, work, output)
            output.rename(result)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"sound comparison: {error}\n")
    print(result / "report.txt")


if __name__ == "__main__":
    main()
