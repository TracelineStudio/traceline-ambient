# Reading palette sketches

The scene comparison keeps ambient and seed 7: neutral, then a low fire
and an indistinct murmur in tavern, then the darker, syncopated action.
The style comparison keeps tavern and seed 7: ambient, then spaced plucks
at 72 BPM, then a steady synthetic bass with quiet drums at 96 BPM.

Play the matched playlists from the repository root:

```sh
cargo run -p traceline-ambient --release --features playback --example play -- --playlist crates/ambient/pieces/sketches/reading-scenes.txt
cargo run -p traceline-ambient --release --features playback --example play -- --playlist crates/ambient/pieces/sketches/reading-styles.txt
```

To compare exact positions without a playlist fade, render each setting
from the same starting point:

```sh
mkdir -p target/ambient
for scene in neutral tavern action; do
  cargo run -p traceline-ambient --release --example render -- --seed 7 --style ambient --atmosphere "$scene" --minutes 0.3 --out "target/ambient/reading-$scene.wav"
done
for style in ambient folk pulse; do
  cargo run -p traceline-ambient --release --example render -- --seed 7 --style "$style" --atmosphere tavern --minutes 0.3 --out "target/ambient/reading-$style.wav"
done
```

Folk in Action keeps the dark harmony but uses the same spaced arpeggio:

```sh
cargo run -p traceline-ambient --release --features playback --example play -- --seed 7 --style folk --atmosphere action
```

The results are proposals for listening. The level, timing and continuity
checks describe the samples; they do not choose a sound.
