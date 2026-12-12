# Reading cue sketches

The cues stay under the reader's attention rather than presenting each
sound in isolation. Compare them against the same music without cues:

| Second | Cue |
| --- | --- |
| 2 | `battement` |
| 4 | `pluie_debut` |
| 6 | `pluie_fin` |
| 8 | `cloche` |
| 10 | `craquement` |
| 12 | `porte` |
| 14 | `pas` |
| 16 | `alarme` |

A bright room and a darker one show whether the tint reads without making
an event too prominent. Each sketch keeps the same seed and intensity.
From the repository root, with `ffplay` available:

```sh
mkdir -p target/ambient
for pair in 'scifi ambient' 'grotte folk'; do
  set -- $pair
  for take in cues plain; do
    args=()
    if [ "$take" = plain ]; then args=(plain); fi
    cargo run -p traceline-ambient --release --example reading_sketch -- \
      "$1" "$2" "${args[@]}" > "target/ambient/$1-$take.f32"
    ffplay -autoexit -nodisp -f f32le -ch_layout stereo -ar 48000 \
      "target/ambient/$1-$take.f32"
  done
done
```
