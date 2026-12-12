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
for scene in scifi grotte; do
  case "$scene" in scifi) style=ambient ;; grotte) style=folk ;; esac
  for take in cues plain; do
    set --
    if [ "$take" = plain ]; then set -- plain; fi
    cargo run -p traceline-ambient --release --example reading_sketch -- \
      "$scene" "$style" "$@" > "target/ambient/$scene-$take.f32"
    ffplay -autoexit -nodisp -f f32le -ch_layout stereo -ar 48000 \
      "target/ambient/$scene-$take.f32"
  done
done
```
