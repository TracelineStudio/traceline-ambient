# Nebula VII: two eight-bar sketches

Two proposals, not an approved change to the album. Each file keeps the
current piece and adds `candidate` just before the closing `breath`.
That section lasts eight bars: 24 seconds at 80 beats per minute.
The piece's D harmonic minor setting, sounds, original sections and quiet
ending remain. Neither sketch adds drums or a sequence.

- **A: different chords.** The melody is `far-air`, unchanged. Under it,
  D minor with a ninth goes to G minor with a seventh, B flat major with
  a seventh, then A with a seventh. Only the strings of the new section
  change; its new chord tones stay within D harmonic minor.
- **B: a reply.** The melody and strings are those of `far`, unchanged.
  A quieter, lower pipe answers in its four written one-beat rests.
  The last reply leaves half that beat empty. Releases and echo can still
  overlap: these are rests in the score, not claims of acoustic silence.

These are written and rendered proposals, not listening verdicts. Choose
by ear before using either section in `nebula-7.txt` or changing the
album's two passages per part. The extra section is 24 seconds of new
material, not a replacement for either passage.

## Compare the same eight bars

Run from the project root, with seed 1, plain stereo, 48 kHz and no bank.
Keep the same listening volume. The current `far` starts at 0:36; the
candidate in either sketch starts at 1:24. All commands below render the
same 24-second duration without finishing or loudness normalization.

```bash
cargo run -p traceline-score --release --example render -- \
  --piece crates/ambient/pieces/nebula-7.txt \
  --seed 1 --rate 48000 --bits 16 --from 0:36 --minutes 0.4 \
  --out target/ambient/nebula-vii-current.wav

for sketch in a b; do
  cargo run -p traceline-score --release --example render -- \
    --piece crates/ambient/pieces/sketches/nebula-vii-$sketch.txt \
    --seed 1 --rate 48000 --bits 16 --from 1:24 --minutes 0.4 \
    --out target/ambient/nebula-vii-$sketch.wav
done
```

The full arrangements share their first 84 seconds. The candidates enter
later than the current `far`, so the generated loops and reverberation
have different histories in these excerpts; they are musical auditions,
not a controlled measurement of chords alone. To hear the new section
live, including its approach and closing breath:

```bash
cargo run -p traceline-score --release --features playback \
  --example play -- --piece crates/ambient/pieces/sketches/nebula-vii-a.txt \
  --seed 1 --stereo --from 1:18
```

Use `nebula-vii-b.txt` for B. Listen for whether A supports the held pipe,
whether B leaves enough space, and whether the last reply feels too busy.

## Hear the ending into VIII

The three audition playlists retain two passages of VII and VIII and the
album's 12-second fade. They do not edit `playlists/nebula.txt`. They fix
both entries to seed 1 so the three auditions use the same loops.

```bash
cargo run -p traceline-score --release --features playback \
  --example play -- \
  --playlist crates/ambient/pieces/sketches/nebula-vii-current.playlist \
  --seed 1 --stereo
```

Use `nebula-vii-a.playlist` and `nebula-vii-b.playlist` for the alternatives.
Hear both passages and the quiet breath into VIII before choosing.
To export each audition instead:

```bash
for version in current a b; do
  cargo run -p traceline-score --release --example render -- \
    --playlist crates/ambient/pieces/sketches/nebula-vii-$version.playlist \
    --seed 1 --rate 48000 --bits 16 \
    --out target/ambient/nebula-vii-$version-into-viii.wav
done
```
