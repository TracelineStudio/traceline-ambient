# The pedal song: original, lighter, and darker

These copies of [`piano-song-pedal.txt`](piano-song-pedal.txt) play the
same notes, timing, dynamics, pedal and room. Both hands use `instrument
piano`, the engine's own grand. None needs a bank, and the original score
still chooses its piano as before.

| Score | Strike, right / left | Line level, right / left | Piece level | EQ on both hands |
| --- | --- | --- | --- | --- |
| [Original grand](piano-song-pedal-grand.txt) | `0.62` / `0.45` | `1.8` / `1.8` | `3` | None |
| [Lighter touch](piano-song-pedal-soft.txt) | `0.55` / `0.40` | `1.97` / `1.97` | `4` | None |
| [Lighter touch with EQ](piano-song-pedal-soft-dark.txt) | `0.55` / `0.40` | `2` / `1.87` | `4` | `eq 1400`, `eq_gain -6` |

## Play or render

From the repository root, choose `grand`, `soft` or `soft-dark` for
`take`. Play each at the same output volume. Replace `--stereo` with
`--binaural` to select the headphone mix explicitly.

```sh
take=grand
score="crates/ambient/pieces/sketches/piano-song-pedal-$take.txt"
cargo run --locked -p traceline-ambient --release --features playback \
  --example play -- --seed 7 --stereo --piece "$score"
```

Render the first 47.25 seconds, including the closing pedal release, in
both modes. Do not pass a bank, `--piano`, or `--finish`.

```sh
out=target/ambient/pedal-listening
mkdir -p "$out"
for take in grand soft soft-dark; do
  score="crates/ambient/pieces/sketches/piano-song-pedal-$take.txt"
  cargo run --locked -p traceline-ambient --release --example render -- \
    --seed 7 --rate 48000 --minutes 0.7875 --piece "$score" \
    --out "$out/$take-stereo.wav"
  cargo run --locked -p traceline-ambient --release --example render -- \
    --seed 7 --rate 48000 --minutes 0.7875 --piece "$score" --binaural \
    --out "$out/$take-headphone.wav"
done
```

For level-matched listening clips, add 0.87 dB to the darker render
only. The lighter take already matches the original. This gain is for
the clips, not the scores. With FFmpeg:

```sh
for mode in stereo headphone; do
  for take in grand soft soft-dark; do
    gain=0
    if [ "$take" = soft-dark ]; then gain=0.87; fi
    ffmpeg -i "$out/$take-$mode.wav" -af "volume=${gain}dB" \
      -c:a aac -b:a 256k -movflags +faststart "$out/$take-$mode.m4a"
  done
done
```

The piano keeps its own placement in this score. The stereo and
headphone renders matched to the bit for each take. The decoded clips
all measured −22.46 LUFS, with true peaks at or below −5.66 dBTP.

## Try the recipe on another score

1. Copy the score and pin the piano lines to `instrument piano` in the
   copy. Keep a pinned version at the original touch for comparison.
2. Start with about 89% of each hand's effective strike. If a piano
   line has no `strike` or uses `strike 0`, its `level` sets the strike.
   When setting `strike` explicitly in that case, start comparison with
   the old effective strike and line `level 1`, then lower the strike.
   Leave note markings and any placement or room settings alone.
3. Render the same passage at the same seed and rate. Compare integrated
   loudness and true peak. Use the same `--solo` render for each hand
   before and after to check the gap between them. Adjust the whole
   score's `level` on a piano-only score, or adjust the piano line levels
   if there are other parts. If the hands lose different amounts, adjust
   them separately to restore the gap before matching the whole.
4. For a darker take, copy the lighter take and add `eq 1400` and
   `eq_gain -6` to each piano line. Measure again: the bell takes away
   some level, in different amounts for each hand. Do not exceed the
   score's level limits to match it. Use a constant gain on a comparison
   copy of the render for any remaining difference, and check true peak
   again. No gain, EQ or playback setting changes the original score.

Listen for how clearly the tune speaks above the left hand and what
remains when the pedal comes up. A loudness match does not choose a touch
or an EQ setting.
