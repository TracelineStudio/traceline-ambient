# A piano written as a piano: chords and a pedal

A proposal for a notation that does not exist yet, to judge by eye.
Nothing reads this file, and nothing here was heard: what is shown is how a
piece would be written, not how it would sound.

It comes of three sketches written for a piano alone on 2026-12-01,
`piano-song.txt`, `piano-chorale.txt` and `piano-high.txt`, beside this
file. They were written in format 1 as it is, and what follows is what
that cost.

## What writing a piano costs today

A written line plays one note at a time, so a piano is spread over the
five lines there are: `lead`, `lead2`, `sequence`, `sequence2` and `bass`.
And there is no pedal: a note rings for as long as it is written, and is
damped where it ends.

| Sketch | Bars | Notes | Rests written to keep five lines in step |
| --- | --- | --- | --- |
| the song | 13 | 127 | 44 |
| the chorale | 10 | 63 | 12 |
| high up | 15 | 126 | 49 |

Three things are written that a pianist would not write:

- **A chord is one note a line.** The chorale is four voices, so four
  lines, and a fifth for the octave under the bass. A chord of six notes
  cannot be written.
- **A broken chord is cut in two.** A left hand plays eight eighth notes
  a bar and the pedal holds them. Without a pedal each note must be held
  into the next by hand, and a line cannot hold a note while it plays
  another: the eight notes are shared between two lines, each resting
  where the other plays.
- **What rings is counted by hand.** The bass note of a bar is written a
  whole bar long, on a line of its own, because nothing else would keep
  it.

Four bars of the song, as they are written today:

```text
lead:      b4:6 a4:2 g4:4 d5:4 | e5:8 d5:4 b4:4 | c5:6 b4:2 a4:4 e5:4 | d5:12 -:4 |
lead2:     -:16 | -:16 | -:16 | -:4 a4:8 -:4 |
bass:      g2:16 | e2:16 | c3:16 | d3:16 |
sequence:  -:2 d3:4 b3:4 b3:4 d3:2 | -:2 b2:4 g3:4 g3:4 b2:2 | -:2 e3:4 c4:4 c4:4 e3:2 | -:2 f#3:4 d4:4 d4:4 f#3:2 |
sequence2: -:4 g3:4 d4:4 g3:4 | -:4 e3:4 b3:4 e3:4 | -:4 g3:4 e4:4 g3:4 | -:4 a3:4 f#4:4 a3:4 |
```

## Chords on a line

A line that an instrument plays may write a chord as the strings and the
pad do, its notes between square brackets and then its length:

```text
lead: [f4 a4]:8 [e4 g4]:8 | [d4 f4]:8 [d4 f4]:8 |
bass: [f2 c4]:8 [c3 c4]:8 | [d3 a3]:8 [bb2 bb3]:8 |
```

That is two bars of the chorale on two lines, a hand each, where it takes
four today.

| Rule | Why |
| --- | --- |
| A chord holds two to six notes, as on the strings | one size of chord in the notation |
| A mark of strength follows the chord and is for all of it: `[f4 a4]:8?` | a hand strikes a chord at one strength; a voice brought out is written on another line |
| Notes and chords mix on a line: `g4:4 [b3 d4 g4]:12` | a hand plays both |
| A chord is refused on a line that a synthesiser plays, with what to write | a synthesiser plays one note at a time: that is what the `pad` is for |
| So a line that writes a chord names an instrument that plays where there is no bank: `sampled piano or piano`, not `sampled piano` alone | a piece is read and played without a bank |

It is for every instrument a line may be given, not for the piano only:
the bank's instruments, the struck ones, the recorded electric piano. A
chord of bars on `vibes` is written the same.

No new line is proposed. Two lines named for the hands, `right` and
`left`, would read better in a piano piece and nowhere else, and a piece
would then have two ways to write the same notes.

## The pedal

The pedal is what the proposal turns on, and it is written three ways
below, to choose from. In all three it means the same thing.

**What it means.** While the pedal is down, a note whose key is let go is
not damped: it rings on as a string does, until the pedal comes up. It is
then damped as a note is today when its key is let go. A change of pedal
is the pedal lifted and put down again in one movement: what was ringing
stops, and what is struck at that moment is held.

**What it is not.** With the dampers off, the strings that were not
struck answer those that were: that wash is not in the model, and the
pedal proposed here does not add it. Nor a half pedal, nor the noise of
the pedal itself.

**Who takes it.** Every line played by an instrument that has keys: the
engine's piano, the bank's, the recorded electric piano. A line on a
synthesiser, the strings and the pad do not.

**What it costs the engine.** Nothing while rendering. The pedal is
written, so when a note starts the engine knows already when the pedal
that holds it comes up, and gives the note that length. A piano on a line
holds 24 notes at once; beyond that the one with the least left to live
gives way, as today.

A piece that writes no pedal plays as it did, to the bit.

### First spelling: a track of spans

A track named `pedal`, written as a line of notes is: `ped` and a length
is the pedal down for that long, `-` and a length is the pedal up. Two
`ped` in a row are a change of pedal.

```text
lead:  b4:6 a4:2 g4:4 d5:4 | e5:8 d5:4 b4:4 | c5:6 b4:2 a4:4 e5:4 | d5:4 a4:8 -:4 |
bass:  g2:2 d3:2 g3:2 b3:2 d4:2 b3:2 g3:2 d3:2 | e2:2 b2:2 e3:2 g3:2 b3:2 g3:2 e3:2 b2:2 |
bass:  c3:2 e3:2 g3:2 c4:2 e4:2 c4:2 g3:2 e3:2 | d3:2 f#3:2 a3:2 d4:2 f#4:2 d4:2 a3:2 f#3:2 |
pedal: ped:16 | ped:16 | ped:16 | ped:12 -:4 |
```

The same four bars and the same 45 notes, on two lines and the pedal: one
rest in the hands, where the five lines above write 14. The left hand is
one line of eighth notes, as a hand plays it, and the second voice of the
last bar is two notes of the right hand, the first held by the pedal.

- It is counted in steps and checked by the bar lines, as every line is.
- A short track repeats, as every track does: `pedal: ped:16` alone is
  the pedal changed on every bar, for the whole section.
- A pedal that changes with the harmony, twice in one bar, is
  `ped:8 ped:8`.

### Second spelling: a grid

A track named `pedal`, written as the drums are: one sign a step, `x`
where the pedal is put down, `_` while it stays down, `.` while it is up.

```text
pedal: x___ ____ ____ ____ | x___ ____ ____ ____ | x___ ____ ____ ____ | x___ ____ ____ .... |
```

- It shows the bar as the drums do, and a change of pedal is seen where
  it falls.
- It is long, and most of it says nothing: a pedal moves once or twice a
  bar.
- It cannot move between two steps, where a span can be `ped:4/3`.

### Third spelling: a setting of the section

No track: a line of the section says how often the pedal is changed, in
steps.

```text
[song]
bars 13
pedal 16
```

- It is one line for the commonest case, a pedal changed on every bar.
- It cannot follow a harmony that moves unevenly, nor leave a bar dry:
  the last bar above, where the pedal comes up for the silence, cannot be
  said.
- The first spelling says the same in as little, `pedal: ped:16`, and can
  say the rest.

## What is left out

- **A chord spread from the bottom.** The song ends on one, written note
  by note, each a little after the last. A sign for it is not proposed:
  with a pedal it is four short notes, `g2:2 d3:2 g3:2 b3:10`.
- **A strength for each note of a chord.** One strength a chord.
- **A pedal for one hand.** One pedal for the piece, as a piano has.
- **The strings that answer.** Said above: it is the model's, and would
  be measured on the workbench, not written in a piece.

## What was chosen

Two things were put to the author, by eye, on 2026-12-02.

1. Which of the three spellings the pedal takes: the first, a track of
   spans, `pedal: ped:16`.
2. Whether chords go on the lines there are, as proposed, or on lines of
   their own: nothing was said of it, and the proposal stands, chords on
   the lines there are.

Both were built that day as proposed: `docs/notation.md` says how they
are written, under *Chords on a line* and *The pedal*, and
`piano-song-pedal.txt`, beside this file, is the song written so. One
thing was settled in building that this note left open: a note let go
just as the pedal changes is not carried into the next pedal.

Heard since (2026-12-02): given the song as first written and then with
the pedal, in one file, the author kept the one with the pedal.
