# Train, underwater and laboratory listening sketches

Three paired sketches use the same scene, Ambient style, level 3, seed
and playback gain in each pair. A is the initial reading mix. B changes
one part of each place:

| Place | A | B |
| --- | --- | --- |
| `train` | Rail joints distinct from the roll | Joints 30% softer, same speed and roll |
| `sousmarin` | More pool reflection, same breath and bubbles | Less reflection, closer to open water |
| `laboratoire` | Glass above the two machine cycles | Glass 38% softer, same cycles |

From the repository root, render and listen to A and B at the same
volume while reading. Try both headphones and a small speaker. Listen
for whether the rails compete with the music, the water remains muffled
on the speaker, and the glass sounds odd without becoming a warning.

```sh
cargo build --release -p traceline-score --example reading_sketch \
  --features reading-sketch
for scene in train sousmarin laboratoire; do
  for level in 1 3 5; do
    target/release/examples/reading_sketch "$scene" ambient --intensity "$level" \
      | ffplay -autoexit -nodisp -f f32le -ch_layout stereo -ar 48000 -i -
  done
  target/release/examples/reading_sketch "$scene" ambient --intensity 3 --variant b \
    | ffplay -autoexit -nodisp -f f32le -ch_layout stereo -ar 48000 -i -
  target/release/examples/reading_sketch "$scene" ambient --intensity 3 --no-place \
    | ffplay -autoexit -nodisp -f f32le -ch_layout stereo -ar 48000 -i -
done
```

The nine 24-second level sketches keep `aiguillage`, `trompe`, `plongeon`,
`bulles` and `arc` at 2, 4, 6, 8 and 10 seconds on every take. `plain`
omits these markers without removing the place. `--no-place` also mutes
its direct and room signals, but keeps the same instruments, clock and
music. The example writes unnormalised stereo PCM. A/B and the music-only
witness are offline controls, not options for a reading app or a score.
