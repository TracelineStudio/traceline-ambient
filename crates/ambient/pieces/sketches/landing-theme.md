# Landing with a theme: three sketches of a melody over its head

Three proposals, to choose from by ear, for the eight bars of melody
Landing had not got. The author heard a minute of each on 2026-12-01 and
kept *line*. It stays a sketch, on the author's word of the day after,
and so does Landing, which writes it since: `landing.txt`, beside this
note.

The section of Landing that carries its chords is called `head`, as the
tune of a standard is, and nobody plays one there: the melody of the band
comes in with everyone and in the bridge, and it is a motif drawn afresh
for each pass. A theme written once is what a piece is known by.

## What the three share

Each is Landing as it was, without a theme, with a `lead` line in `head` and
in `head-away`: four bars that open the same way each time, and four that
close two ways, as the chords under them do. The theme is written once, as
three motifs, `theme`, `home` and `away`.

- **Where it plays.** Over the piano, the bass and the hat of the head:
  once in the four sections of a chorus, and first. With everyone and in
  the bridge the melody is still the band's.
- **What plays it.** The band's own electric piano, `instrument keys`.
- **How loud.** About three decibels under the band that plays under it.

Nothing was built for them: a section's own tracks play over the band.
No shipped piece writes one.

## The three

| File | The idea | Notes, in its eight bars | It sounds for | From, to | By ear |
| --- | --- | --- | --- | --- | --- |
| `landing-theme-call.txt` | a rising figure of three notes, held on the last, and its answer coming down: a bar to ask, a bar to answer, on each chord | 19, or 22 closing open | seven or eight tenths of the time | F4 to F5 | not kept |
| `landing-theme-line.txt` | one long phrase of few notes, each held: it climbs a third over the first chord and comes down by step | 17 | nine tenths or more | E4 to E5 | kept |
| `landing-theme-riff.txt` | short notes off the beat: a figure of a bar, said and said again a little changed | 30, or 35 closing open | seven or eight tenths | F4 to F5 | not kept |

*Call* holds an E over the first chord, its major seventh. *Line* closes
at home on the tonic, a fifth below where it began. *Riff* never plays on
the first beat of a bar until it closes.

## What was measured

On 2026-12-01:

- **The notes against the chords.** Every note is in the key. Every note
  held a beat or more is a note of the chord of its bar, its ninth or its
  thirteenth, but one in each theme, an eleventh over a minor chord for a
  beat: G over D minor in *call*, C over G minor in the two others. No
  note is said again within half a beat.
- **The band under the three is the same file**, to the bit, once the
  theme is muted: the themes are all that differs.
- **The theme against the band**: 3.4 dB under it for *call*, 3.0 for
  *line*, 2.5 for *riff*, over the sixteen bars of the files below.
- **`check` marks none.** The loudest five seconds stand 5.3, 5.5 and 5.3
  dB above the usual, against 5.2 for Landing; a piece is marked above 6.
  The longest note of *call*, 2.3 seconds, comes back by 0.8 dB, and that
  of *line*, 3.1 seconds, by 0.2; a line is marked above 2.

## What `check` found on the way

The sound of the theme is four lines, and each is there for a reason the
tool gave:

```text
[sound lead]
instrument keys
strike 0.8
level 0.6
vibrato 0
still 1
```

- **`level 0.6`.** Left at 1, the theme stood 3.5 to 4.3 dB above the
  band, and `check` marked the three sketches: 6.3 to 6.9 dB.
- **`still 1`.** In the room that moves, the long note of *call* fell and
  came back by 8.6 dB, and that of *line* by 4.3: heard as the note
  played again. Dry, it does not come back at all; in the room that
  holds still, by under a decibel.
- **`strike 0.8`.** Played as softly as a level of 0.6 has it, the long
  note of *call* came back by 2.4 dB even in the still room. Struck a
  little harder and kept at that level, by 0.8.
- **`vibrato 0`.** A lead wavers unless told otherwise, and a piano does
  not.

## Where to listen

What the author heard: a file a theme, one minute each, the four bars of
piano, then the theme closing open at 0:12, then the theme closing at
home at 0:36. They are in
`target/ambient/sketches/`: `landing-theme-call.wav`,
`landing-theme-line.wav` and `landing-theme-riff.wav`.

Left to the piece, the two closes come by chance and a chorus apart. To
hear them one after the other, each file was rendered for a minute from
its sketch with one line changed, and `loop head` taken out:

```text
play intro head-away head full full-away bridge bridge-turn
```

Each sketch as the piece would play it:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/landing-theme-call.txt
```

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/landing-theme-line.txt
```

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/landing-theme-riff.txt
```

## What Landing became

Landing, itself kept as a sketch, writes *line* since 2026-12-02, on the
author's word: three motifs, the sound of a `lead`, and a `lead` line in
`head` and in `head-away`. It is the same music as
`landing-theme-line.txt`. Measured that day, on whole renders of six
minutes at seeds 1 and 2:

- **It changes at 0:12**, bar 5, where the theme comes in.
- **The band is what it was.** With the theme muted, Landing is the same
  file as before, to the bit, at both seeds.
- **`check` does not mark it**: 5.5 dB, against 5.2 before, and its
  longest note comes back by 0.2 dB.

At seed 2 the theme closes open the first time it comes, at 0:12, and at
home the second, at 1:48. The first 2:15 of Landing at that seed:

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/sketches/landing.txt --seed 2 --bits 16 --minutes 2.25 --out target/ambient/sketches/landing.wav
```

## What is not settled

- **Landing as it plays.** The theme was heard for a minute, its two
  closes one after the other. In the piece it comes once a chorus, every
  96 seconds, and its closes by chance.
- **Where the theme plays.** Here in the head alone, a quarter of each
  chorus. It could come back with everyone, at the end of a chorus.
- **What plays it.** The electric piano that plays the chords under it.
  A struck instrument of the engine's, `vibes` or `marimba`, would stand
  apart from them.
- **Its level.** Set by measure, three decibels under the band. Whether
  that is a melody that sits in the band or one that is lost in it is for
  an ear to say.
- **The band's melody after it.** With everyone the band draws its own
  motif, which knows nothing of the theme.
