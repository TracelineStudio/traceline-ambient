# Landing: three sketches of a lofi piece written on a grid

Three proposals, to choose from by ear, for a second lofi piece: the
first whose band follows written chords from its first bar. The author
heard the three on 2026-11-30 and kept *major*. It shipped that day as
`pieces/landing.txt`, under the title the sketches had, and is kept as a
sketch since 2026-12-02, on the author's word: `landing.txt`, beside this
note.

A band that follows chords written as degrees was built on 2026-11-30 and
found convincing on a sketch of Attic; sections that close two ways were
kept the same day. No shipped piece was written that way: Attic's band
still draws its chords. These sketches are what the two were built for.

## What the three share

- **The band**, the lofi style's as it ships: an empty `[lofi]` block.
- **The tempo and the swing**: 80 and 0.16, where Attic is at 74 and 0.2.
- **The seven notes**, those of F major. Attic's are those of C major.
- **The form**, a tune with a bridge. After four bars of piano, a chorus
  of four sections of eight bars comes round for as long as the piece
  plays:

  | Section | Who plays | Its chords |
  | --- | --- | --- |
  | `intro`, four bars, once | the piano | the way in to the head |
  | `head` | the piano, the bass and a hat | the head |
  | `full` | everyone | the head |
  | `bridge` | the piano, the bass, a softer hat and the melody | its own |
  | `full` | everyone | the head |

- **Two closes for each section.** Each place of the form offers two
  sections that open on the same four bars and close two ways, and one is
  played each time round: the way the author kept, of two, on the sketch
  `attic-chords-vary-endings`.

Nothing was built for them: they are read by the engine as it is.

## The three

They differ by where home is among the seven notes, and so by their
chords. A chord is two bars unless said; the band adds a ninth as often
as its style says, where the scale gives a major one.

| File | Key | The head, and its two closes | The bridge, and its two closes | By ear |
| --- | --- | --- | --- | --- |
| `landing-major.txt` | F major | Fmaj7, Dm7, then Gm7 and C7 a bar each and Fmaj7; or Gm7, C7 | B♭maj7, Am7, then Gm7, C7; or Gm7 and C7 a bar each and Dm7 | kept |
| `landing-minor.txt` | D minor | Dm7, B♭maj7, then Fmaj7 and C7 a bar each and Dm7; or Fmaj7, C7 | Gm7, C7, then Fmaj7, B♭maj7; or Em7♭5, Am7 | not kept |
| `landing-lydian.txt` | B♭ lydian | B♭maj7 for four bars, then C7 and B♭maj7; or C7 for four | Gm7 for four bars, then Fmaj7 for four; or Fmaj7 and C7 | not kept |

- *Major* is the turnaround every standard is built on, one, six, two,
  five: the brightest, and the one with the most chords.
- *Minor* goes round the same chords from the other end, and its bridge
  is four chords a fourth apart: the darkest.
- *Lydian* has two long chords a step apart, and a chord every four bars
  where the others have one every two: the stillest.

## What plays

Measured on 2026-11-30, not heard, by a line added to `groove.rs` for the
time of a render and not kept, which printed the band's chord and its
notes on each bar:

- **The band is on the degree written**, on each of the first 104 bars of
  the three sketches at seed 1, and of *major* at seed 2, and never on a
  chord it drew. The notes it gives each degree are the chords named
  above.
- **The three make the same picks at seed 1.** The head closes open, then
  with everyone it closes at home; the bridge takes its first close; and
  the four sections of the head that follow, up to bar 68, close open.
  The second close of the bridge does not come in those 68 bars; in
  *major* at seed 2 it comes at bar 21.
- **`check` marks none.** Over three seeds and four minutes, the loudest
  five seconds stand 5.2 dB above the usual for *major*, 5.5 for *minor*
  and 5.0 for *lydian*; a piece is marked above 6. They are as loud as
  Attic within a decibel: -20.8, -21.1 and -20.3 LUFS, against -21.0.

## Where to listen

What the author heard: the first 1:48 of each at seed 1, a file a
sketch, and *major* as it plays. A file holds the four bars of piano,
then one chorus. The head begins at 0:12 and closes open; everyone
comes in at 0:36, on a head that closes at home; the bridge is at 1:00;
and the head with everyone comes back at 1:24, and closes open.

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/sketches/landing-major.txt --bits 16 --minutes 1.8 --out target/ambient/sketches/landing-major.wav
```

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/sketches/landing-minor.txt --bits 16 --minutes 1.8 --out target/ambient/sketches/landing-minor.wav
```

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/sketches/landing-lydian.txt --bits 16 --minutes 1.8 --out target/ambient/sketches/landing-lydian.wav
```

The three are not at the same level: over bars 5 to 28, *major* is 1.6
dB under *lydian*, and 1.3 under *minor*.

Each sketch, for as long as it is left to play:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/landing-major.txt
```

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/landing-minor.txt
```

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/landing-lydian.txt
```

## What the writing ran into

Each sketch wanted one thing the band cannot be given, which the roadmap
lists as left. Said by reading, not by ear:

- ***Minor* wanted a chord outside the key.** Its fifth degree is a minor
  chord, Am7. The close a minor tune leans on is A7, whose C sharp the
  key has not. A key of `d harmonic-minor` would give it, and a tonic
  with a major seventh, which is another piece.
- ***Lydian* wanted a bass on another note than the root.** Its sound is
  the second chord over the first one's bass, C7 over B flat. Here the
  bass moves up a step with the chord.
- ***Major* wanted a chord shorter than a bar**, mildly: the two and the
  five of its close are a bar each, where a turnaround often gives them
  two beats.

## What is not settled

- **What Landing is past what was heard.** It is the sketch the author
  kept, heard for under two minutes at one seed.
- **The tempo and the swing.** The three had the same, so that the
  chords alone were compared. Landing may want its own.
- **Where it is played.** No playlist names it.
- **The melody.** It was the band's alone, a motif drawn for each pass
  of the line. Landing has a theme over its head since 2026-12-02, one of
  three sketched and kept by ear: see `landing-theme.md`.
- **Chance.** A pick cannot be weighted, nor kept from coming twice
  running: at seed 1 the head closes open five times out of six in the
  first 68 bars.
- **The band's own settings**: its tape, its strikes, how often the
  melody answers. They are the style's, as in Attic.
