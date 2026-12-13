# Attic on a grid that changes: two ways to vary written chords

Two proposals, to choose from by ear, for what `attic-chords.md` left
first among the things not settled: written chords are the same every
time their section is played. The author heard them on 2026-11-30, in an
excerpt holding both and then *endings* as it plays, and kept *endings*.
The shipped piece is `pieces/attic.txt`, unchanged, whose band draws its
chords.

## What it answers

The author heard `attic-chords-degrees` on 2026-11-30 and found a written
grid convincing. Measured that day on the same sketch at seed 1, further
on than a first listening goes: from bar 33 to bar 112, ten sections
running are on the same eight bars, two, one, four, one. `join` and
`full` share their chords, and the place that may play `air` played
`full` both times.

## Nothing is built

A `chords` track has one version, and the reference says what to do
instead: « to change the harmony, write another section and let the
`play` line choose ». With chords written as degrees and a section taken
`like` another, a second section is three lines:

```text
play alone join|join-away full ...

[join]
bars 8
band keys bass hats:0.8
chords: 2:32 1:32 4:32 1:32

[join-away]
like join
chords: 2:32 1:32 4:32 5:32
```

Both sketches are read by the engine as it is. Measured, by a line added
to `groove.rs` for the time of a render and not kept: at seeds 1, 2 and
3, on each of the first 113 bars, the band is on the degree written for
the section played, and never on a chord it drew.

## The two

Each place of Attic's form offers two sections with the same players,
and one is played each time round. The place that plays `full` or `air`
offers four, so that the two keep an even chance.

| File | The second section of a place | What stays | By ear |
| --- | --- | --- | --- |
| `attic-chords-vary-whole.txt` | has another progression altogether | the players of each place | not kept |
| `attic-chords-vary-endings.txt` | has the same first four bars, and another close | how each section opens | kept |

The chords of *whole* are the four progressions the band of Attic draws
over its first sixty-four bars at seed 1. The second closes of *endings*
are written for the sketch: `join` closes at home, on the first degree,
or away, on the fifth; `air` stays on the fifth, or comes home.

## What they play

At seed 1 the two make the same picks, as far as their chords show, and
are the same samples over `alone`. The degrees of each section, two bars
each unless said:

| Bars | Place | `attic-chords-degrees` | *Whole* | *Endings* |
| --- | --- | --- | --- | --- |
| 9 to 16 | `join` | 2, 1, 4, 1 | 4, 2, 5 for four | 2, 1, 4, 5 |
| 17 to 24 | `full` | 2, 1, 4, 1 | 2, 1, 4, 1 | 2, 1, 4, 1 |
| 25 to 32 | `full` or `air` | 4, 2, 5 for four: `air` | 6 for four, 5 for four | 2, 1, 4, 5 |
| 33 to 40 | `join` | 2, 1, 4, 1 | 4, 2, 5 for four | 2, 1, 4, 5 |

Picks are even and independent, so a section may come several times
running: in *endings* at seed 1, seven of the eight sections from bar 9
to bar 72 close away.

## Where to listen

The excerpt the author heard was bars 9 to 32 of each at seed 1, *whole*
then *endings*: 78 seconds from 0:25.85, the three sections after
`alone`. A section begins every 26 seconds.

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/sketches/attic-chords-vary-whole.txt --bits 16 --from 0:25.85 --minutes 1.2973 --out target/ambient/sketches/attic-chords-vary-whole.wav
```

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/sketches/attic-chords-vary-endings.txt --bits 16 --from 0:25.85 --minutes 1.2973 --out target/ambient/sketches/attic-chords-vary-endings.wav
```

What a grid that changes is for is heard over more time than that. Each
sketch, for as long as it is left to play:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/attic-chords-vary-whole.txt
```

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/attic-chords-vary-endings.txt
```

## What is not settled

- **Whether a piece is written this way.** No shipped piece is. Landing
  is, a piece of its own, kept as a sketch. Attic took `phrase 8 cut` on
  2026-11-30, and its band still draws its chords.
- **The closes themselves.** Those of the sketch were written to try the
  idea, one for `join` and one for `air`, and were heard over a few
  minutes at one seed.
- **A pick cannot be weighted, nor kept from coming twice running.** The
  reference says so of every choice.
- **The writing.** One more section for each progression, and a place of
  four names to keep `full` and `air` even. An `or:` under `chords` would
  be shorter to write, and a second way to say what sections already say.
