# Attic with a chord grid: three ways to write what the band follows

Three proposals for one thing format 1 could not do when they were
written, which `notation.md` listed under *What the format cannot do
yet*: « a section cannot write the chords the band should follow ».

One of them, *degrees*, was built on 2026-11-30, and its file plays what
it writes. The two others are read by eye, and the engine does not follow
them. The author listened to *degrees* that day and found it convincing:
see *What is not settled*. Nothing else here was heard. The shipped piece
is still `pieces/attic.txt`, unchanged, whose band draws its chords.

The idea is that of Band-in-a-Box, a program that plays a band from a
chord chart: the writer says the harmony, bar by bar, and a style says how
it is played. Format 1 had the two ends of that, a piece written note by
note and a band that draws its own chords from the seed, and not the
middle.

Each file is Attic as it ships, at commit `ecda723`, with a `chords` line
in each of its four sections, and an empty `[lofi]` block where Attic has
`[lofi chords]` and `phrase 8`, which has nothing left to ask. The three
differ by those four lines and by their opening comment.

## What all three say

- **The band follows the section's harmony**, as loops already do: its
  `chords` track, which nothing plays. The bass takes the root of each
  chord, the piano its notes, and the melody is bent to it.
- **A section that writes no chords is played as today**: the band draws
  its own there. A piece of format 1 then sounds as it did. One shipped
  piece has a band, Attic, and none of its sections writes chords or
  strings.
- **How a chord is played stays the band's**: struck or walked, the
  drums, the notes of the melody. A grid says where the harmony is and
  for how long.
- **A section has chords of its own.** Left to the band it has not: see
  below.

## The three

| File | A chord is written | What it asks of the writer | What it leaves to the band |
| --- | --- | --- | --- |
| `attic-chords-spelled.txt` | `[b3 d4 f4 a4]:64`, its notes, as format 1 writes any chord | nothing new: the lowest note is the root | how it is struck or walked |
| `attic-chords-degrees.txt` | `6:64`, a degree of the key | to count in the key, and to stay in it | the notes on the degree, a ninth or none, and where they sit |
| `attic-chords-names.txt` | `Bm7b5:64`, a root and what is built on it | the names, and a list of them that is yet to be made | where the notes sit |

## Where to look

- **`alone`.** The same eight bars, written the three ways: fourteen
  notes, three degrees, or three names.
- **`join` and `full`.** They are on the same four chords, but for a ninth
  on the tonic the first time it comes in `full`. Spelled and named, the
  ninth is written, so the line is written twice. In degrees the ninth is
  the band's, and `full` says `chords: as join`.
- **`G7` and `G9`**, in *names*. In format 1 a letter and a digit are a
  note, in capitals or not: the G of the seventh octave, and of the
  ninth.

## What was built: degrees

Of the three, the author chose *degrees* to begin with. How it is written
is in `notation.md`, § *A band under written sections*. What had to be
decided to build it was decided by reading, not by ear, and each of
these can still be heard to be wrong:

- **A degree is a chord on the `chords` track**, for whoever reads that
  track: the band, the loops, an arpeggiator. It is the four notes the
  band stacks there, root, third, fifth and seventh. The strings and the
  pad are still spelled.
- **The band takes a written chord at the bar line.** In a piece with a
  band, a chord of the `chords` track that begins inside a bar is
  refused, rather than passed over in silence: the day the band learns
  to change inside a bar, no piece will sound otherwise for it.
- **The ninth, the strike or the walk, the drums and the melody's notes
  are drawn as before**, chord by chord and bar by bar.
- **A phrase is one pass of the line.** Each time the line comes round,
  the melody keeps its motif or takes another, as often as `returns`
  says: four times in ten in the shipped style. `returns 1` is one motif
  for the whole piece.
- **The band draws no phrase where the chords are written.** Everything
  it draws after comes out otherwise: at one seed, the sketch and Attic
  have the same chords for thirty-two bars and not the same drums.
- **A chord spelled note by note is not followed by the band**, as
  before: *spelled* is not built. The band plays chords of its own under
  it, as it does during a rest or in a section that writes none.
- **A degree saved into a file that is playing** is taken at the next bar
  line.

Measured on 2026-11-30, not heard:

- Nothing shipped moved. 58 renders, the 25 shipped pieces, two sketches
  and the two styles at seeds 1 and 2, a minute and a half each at 48 kHz
  and 16 bits, are the same files to the bit before the change and after.
- The sketch plays what it writes. A line added to `groove.rs` for the
  time of a render, and not kept, printed the band's chord on each of the
  first 64 bars at seed 1: every bar is on the degree written for it, and
  every section opens on its first chord each time it is played. The
  ninth comes and goes: the tonic has it nine times out of twelve there.

## What Attic plays, left to its band

Measured on 2026-11-30, not heard, the same way: the chord of every bar
for seeds 1, 2 and 3, four and a half minutes each, 84 bars.

At seed 1, the seed `play` and `render` take unless told otherwise, the
first thirty-two bars are these, and they are what the three files write:

| Bars | Section | Degrees, and bars of each | In D dorian |
| --- | --- | --- | --- |
| 1 to 8 | `alone` | 6 for four, 4 for two, 5 for two | Bm7b5, G9, Am9 |
| 9 to 16 | `join` | 2, 1, 4, 1, two each | Em7, Dm7, G7, Dm9 |
| 17 to 24 | `full` | the same phrase, come back | Em7, Dm9, G7, Dm9 |
| 25 to 32 | `air`, picked over `full` | 4 for two, 2 for two, 5 for four | G9, Em7, Am9 |

Two things it showed, which are the case for a grid as much as the
sketches are:

- **A section has no chords of its own.** At seed 1 `join` is on 2, 1, 4,
  1 the first time, and on 4, 2, 5 the two times after. The form of Attic
  is written; its harmony passes under it.
- **A phrase is at least its eight bars, not eight.** Chords are drawn
  until they fill the phrase, and the last is played to its end. Attic
  asks for `phrase 8` « so that the chords come round within a section »,
  which holds for as long as the seed gives phrases of exactly eight
  bars. A phrase of nine is drawn at bar 65 at seed 1, at bar 25 at seed
  3, and at the first bar at seed 2. From the section after it, a
  section seldom opens on a phrase: it opens on a chord further into the
  phrase, or inside one. `attic-phrase.md` counts them, and says which of
  two ways to keep a phrase to its bars the author kept.

And of the two sketches that are not built, read by the engine:

- *Spelled* is read, since nothing in it is new, and its band ignores the
  `chords` lines. Two minutes of it, seed 1, 48 kHz, 16 bits, are the
  same file to the bit with its four `chords` lines and without them.
  With Attic's `phrase 8` put back, they are Attic to the bit.
- *Names* is refused at its first `chords` line: « Bm7b5 » « is not a
  chord ».

## Where they differ in what they can say

- **Leaving the key.** A spelled chord and a named one may hold a note the
  key has not: `A7` before `Dm7`, with its C sharp. A degree cannot. This
  is also where the engine has the most to learn: its melody is bent to a
  chord by way of the scale, and a chord out of the scale has none.
- **The ninth, and any note above the root.** A degree leaves them to the
  band. The two others say them, and say them again each time.
- **Where the hands are.** Only *spelled* says it. That cuts both ways:
  the chords Shore writes for its loops, `[a2 c3 e3]`, are three low
  notes, right for saying where the harmony is and poor as a piano's
  chord. If the written notes are the piano's, one line cannot serve both.
- **The root, when it is not the lowest note.** A name can say it, `F/A`.
  A spelled chord cannot tell F over A from an A minor chord with a
  sixth. A degree has no way to say it.
- **Another key.** A line of degrees holds when the `key` line changes.
  The two others are written again.

In the words of `notation-kinds.md`, these are three writings of one
alphabet, the chord, as a note and a degree are two writings of a pitch.
A `chords` track now takes two of them, on one line if need be.

## Steps or bars

All three write a length as format 1 does, in steps: `:32` is two bars. A
chart is read in bars. The same line of `join`, both ways:

```text
chords: Em7:32 Dm7:32 G7:32 Dm9:32
chords: | Em7 | % | Dm7 | % | G7 | % | Dm9 | % |
```

The second needs a rule format 1 has not: a chord with no length fills
its bar, or shares it with the others written there, and `%` is the bar
before, again. Today a note with no length lasts one step, on every
track.

## What is not settled

- **The same chords every time.** Attic loops on `join full full|air
  join` for as long as it is left to, and its harmony does not come
  round. With a grid it comes round every four sections, 104 seconds,
  but for the choice between `full` and `air`. A `chords` track has one
  version: an `or:` is refused under it. Heard on 2026-11-30: asked
  whether sections that open on their own chords are worth a harmony
  that comes round the same every 104 seconds, the author found the
  sketch convincing. Chords that change from one pass to the next need
  nothing built: the notation's way is another section and a choice in
  the `play` line, and `attic-chords-vary.md` proposes two sketches that
  take it.
- **A chord shorter than a bar.** Refused for the band, not built.
- **What the writer says of how a chord is played.** Band-in-a-Box
  writes it on the chord: a rest, a chord struck once and left, a chord
  played early, and which players it does not concern. None of the three
  tries it, and the roadmap wants nothing of the kind note by note.
- **The names.** Which are understood, who owns the list, and how `G7`
  is told from the note where a track takes both, as the pad does.
- **Whether Attic itself takes a grid.** That is the author's to say, by
  ear, and these four lines are one seed's chords, not chosen ones.

## To hear it

The sketch, on the chords it writes:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/attic-chords-degrees.txt --seed 1
```

Attic, whose band draws the same chords over its first thirty-two bars at
that seed, 1:44, and then goes on to others:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/attic.txt --seed 1
```

The two are not on the same footing bar for bar: the same chords, and
other strikes, other drums and another motif, since the band of the
sketch draws no phrase. What to listen for is further on: whether
sections that open on their own chords, the same each time, are worth
the harmony that no longer moves.
