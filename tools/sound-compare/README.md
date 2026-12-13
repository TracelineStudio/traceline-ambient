# Compare two revisions by sound

From the repository root, with Git, `tar`, Python 3.9 or later and the
Rust toolchain installed through `rustup`, run:

```sh
python3 tools/sound-compare/compare.py f6fb449 1ed1fee --name room-change
python3 tools/sound-compare/compare.py 1ed1fee 1ed1fee --name repeat
```

The first command compares the change that gave Shore an even room and
raised its score level. The second builds once and renders each score
separately twice. Use two locally available commits, tags or branches for
another comparison. Older revisions use their committed scores. Newer
revisions fetch and verify the music pack pinned by that revision. Use
revisions you trust: the tool runs their renderer and pack recipe. It uses the same active
Rust toolchain and host target for both builds, rather than switching to
the respective revisions' toolchains. Use a standard Cargo setup with no
revision-specific compiler or build overrides.

## Quick exact check

Use `--quick` instead of `--name` to check a change meant to preserve
sound. Both revisions must have the tracked fixtures and a compatible
`render` example. Install the toolchain and warm Cargo's dependency
cache for both revisions first (for example, run `cargo fetch --locked`
in each checkout with the same toolchain).

```sh
python3 tools/sound-compare/compare.py 34d4720 f4b0297 --quick
```

This mode builds each side independently, even for the same commit, in
a separate temporary source tree and target directory. Both builds use
the active toolchain and its host target, with `--locked --offline`, no
features and the release profile. The quick check does not stage the
music pack or use a SoundFont, external recording or mastering.

Each render takes the first 15 seconds (720,000 frames) at 48 kHz,
stereo IEEE Float32, with seed 1. It checks Morning window with the
companion named by the score, generated ambient, and Market arcade's
lofi groove. The written scores come from `crates/ambient/fixtures/` in
the respective commits, not the working tree.

Results go to standard output. Changed score or companion paths or
bytes are reported separately; that case's PCM is not compared. For
unchanged inputs, the tool checks the format and duration, rejects
empty, silent or non-finite renders, and reports an exact sample-bit
match or the first differing frame (zero-based), channel and sample
bits. It removes the temporary builds and audio on exit.

| Exit status | Meaning |
| --- | --- |
| 0 | All three cases match exactly |
| 1 | At least one case differs with unchanged inputs |
| 2 | Inputs changed and no comparable case differs |
| 3 | The check could not complete, such as a missing fixture, build failure or invalid render |

A quick match covers only these inputs, settings and the start of each
render. It is not a listening verdict or a substitute for the full
report.

## Full listening report recipe

| Score | Seed | Input |
| --- | --- | --- |
| Nebula VII | 1 | `nebula-7`, plus the album named by the score |
| Shore | 6 | `shore` |
| Foundry | 1 | `foundry`, or `pieces/sketches/foundry.txt` before it shipped |

Each render starts at zero and takes 180 seconds at 48 kHz, stereo,
32-bit IEEE float, with built-in sounds and no mastering. The tool uses
`render` with no Cargo features and supplies no SoundFont, piano table,
external recordings or headphone placement. The score's own effects and
levels still apply. The report records both commits, compiler, host,
renderer arguments and the SHA-256 of each score and companion file. A
change in either input's path or bytes is flagged as an input change, not
attributed to the engine. With unchanged inputs, a difference is on the
renderer or build side; the comparison does not locate the cause in code.

## Read the result

Open `target/ambient/sound-compare/room-change/report.txt`. The report
compares the float sample bits, not the WAV headers. It refuses an
unexpected format, sample rate, channel count or duration; it does not
resample, trim to fit or search for a different alignment. Treat exact
results as specific to that build setup. Cross-platform or cross-toolchain
hash differences alone are not regressions.

Left and right RMS levels cover the whole three minutes, in dBFS, with
separate after-minus-before changes in dB. For different sample bits, the
report ranks the 36 aligned five-second windows by RMS of `after - before`
across both channels. Ties put the earliest window first. The loudest
residual is where the samples differ most, not necessarily where a
listener would notice the largest change.

Each changed render has two 15-second WAVs at the original gain. They take
the same frames from the full renders, with five seconds on either side
of the strongest window when possible. Near either end the pair moves
inward to stay 15 seconds long. To hear the historical Shore comparison on
macOS:

```sh
cd target/ambient/sound-compare/room-change
afplay shore-clip-before.wav && afplay shore-clip-after.wav
```

Keep subjective notes in `listening.txt`, not in the measurements. Its
report hash links verdicts to the exact render inputs, engine revisions
and excerpt hashes. The tool starts it at **not listened to**; a measured
match or difference never becomes a verdict by itself.

The opt-in run has no CI job. Allow about 400 MiB for six full renders and
any excerpts, plus temporary build space. Files go under the ignored
`target/` directory. Do not commit the audio; remove a run directory when
you no longer need it.
