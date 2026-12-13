# What `check` could say of the harmony of a written piece

A proposal. It comes from a question: should a piece name the principle
of harmony it obeys, with a keyword or a genre? The answer given was no. A
written piece's notes are its harmony, and what a tool can do is say what
it reads in them. This note tries that on the shipped pieces, to see what
each thing it could say would mark. Nothing reads it.

Built since, the same day: the bass under a chord and what a take adds
are in `examples/check.rs`, which gives the counts below. The three other
things were left. The two questions put to an ear were answered too: see
the end.

What is counted was counted on 2026-11-30 in the pieces of `pieces/`, at
commit `ecda723`, by a measurement that reads each piece with the engine's
own reader and is not kept. Nothing was heard. Two sketches beside this
note set down what most wants hearing: `check-harmony-horizon.txt` and
`check-harmony-joy.txt`.

## What was read

- Of the 25 pieces, 23 write sections, 110 of them. Chapel and Cloister
  are loops alone and have no written note.
- 21 of the 23 name a key. Lantern and Tide name none.
- 31 of the 110 sections write no chords, neither on `chords` nor on the
  strings: nothing can be said of a line against a harmony there.

A note of a line is taken to sound for its written length, and a chord of
the strings until the next. Each line is read as first written; the takes
of a line played `varied` are read apart. The arpeggiator, the loops and
the band were not read: their notes are worked out from the chords and the
key, not written.

« A semitone above » means the upper note a minor second or a minor ninth
above the lower, whatever the octaves between them. It is the interval the
harmony books of jazz ask a melody not to rest on, over a note of the
chord. The same two notes the other way up are a major seventh, which
every major seventh chord has, and are not counted.

## Five things it could say

| It could say | In the shipped pieces | What it is worth |
| --- | --- | --- |
| the bass is off the chord where a chord starts | never: 0 of 255 chord starts, in 16 pieces | a guard, silent today |
| a take adds a note a semitone above one that sounds | 28 pairs in 8 pieces, 4 of them held a beat or more | it marks what nobody wrote |
| the key, against what is written | 139 of 5 386 notes outside it, all in 8 pieces of Nebula | a line of reading for each piece |
| two written notes sound a semitone apart | 71 pairs in 9 pieces, 6 of them held half a bar | a list to listen from, when asked |
| a line sits a semitone above a chord nothing plays | 11 pairs, 10 of them in Mirage | nothing: it says what the scale is |

A pair is two notes of two tracks in one section, counted once however
often they meet.

### The bass under a chord

At each place a chord of the section's harmony starts, the bass note
sounding there was looked up. In 255 chord starts, across the 16 pieces
that have both, it is always a note of the chord.

A rule every shipped piece keeps makes a quiet guard: it says nothing
today, and speaks the day a chord is changed and the bass under it is
forgotten. It is not a fault either: F under a chord of A minor is how F
major seventh is written. Only the start of a chord was looked at, not
where the bass walks after it.

### What a take adds

A line played `varied` is given eight takes, the first as written, and a
pass picks one. The others add passing notes, taken from the key the piece
names, and may move the last note to another note of the chord. These
notes are the engine's: no one wrote them.

Counted: a note a take has and the written line has not, a semitone above
a note another track plays, for two steps or more. A note the take only
says twice is not counted: its pitch is the written one. There are 28 such
pairs, in Mirage (6) and in Nebula I (10), II (2), IV (2), V (1), VI (2),
VII (1) and VIII (4). 24 last two steps, between a quarter and four tenths
of a second. Four last a beat or more:

| Piece | Section, bar | The take adds | Over | For | In |
| --- | --- | --- | --- | --- | --- |
| Nebula V | `horizon`, 3 | F5 | the E4 of the strings' C chord | 6 steps, 0.90 s | 1 take of 8 |
| Nebula VI | `joy`, 6 | G5 | the F♯3 of the strings' B minor | 4 steps, 0.58 s | 2 takes of 8 |
| Mirage | `solo`, 1 and 14 | F6, F4 | the E2 of the bass | 4 steps, 0.68 s | not counted take by take |

- **Mirage** adds nothing the piece does not do: the line as written holds
  the same F over the same E, and a take moves it an octave.
- **Nebula V.** The F is a note of G Dorian, slipped in between an E and a
  G. The chord under it holds that E.
- **Nebula VI** is the one where two things disagree. The piece names A
  minor and turns major halfway, as its first lines say; `joy` is in A
  major. A take takes its passing note from the key the piece names, and
  so plays G natural in a tune that sings G sharp two bars before. The
  piece already knows of it for another track: it writes its sequence out
  in notes because, in its own words, « its chords are not of the key the
  piece names ». Its lead is varied all the same.

A take is picked by chance, so a place in one take of eight is not heard
by playing the piece once. The two sketches write the takes out:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/check-harmony-horizon.txt
```

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/check-harmony-joy.txt
```

The first plays `written` then `take`. The second plays `written`, `take`
and `raised`, which is the take with its one G made sharp: nothing in the
engine plays that. Add `--loop take --solo lead,strings` to stay on one
and hear the lead over the strings alone.

Each `take` was checked against the engine's: the same notes, on the same
steps, for the same lengths, over the same backing. One thing differs. A
take strikes the notes it adds at eight tenths of a plain note's strength,
which the notation cannot write. The sketches write them soft, a little
softer than a take plays them: 0.38 for 0.48.

### The key, against what is written

Thirteen of the 21 pieces that name a key write every note in it. The
eight others are Nebula's:

| Piece | The key it names | Written outside it | Of what sounds, the key holds |
| --- | --- | --- | --- |
| Nebula I | D harmonic minor | C natural, 2 notes of 399 | 99.8 % |
| Nebula II | D harmonic minor | C natural, 15 of 253 | 94.9 % |
| Nebula III | F major | C sharp, 2 of 65 | 97.5 % |
| Nebula IV | D harmonic minor | C natural, 5 of 474 | 99.7 % |
| Nebula VI | A minor | F sharp 52, G sharp 24, C sharp 17, of 560 | 84.6 % |
| Nebula VII | D harmonic minor | C natural, 2 of 99 | 99.6 % |
| Nebula VIII | D minor | C sharp, 14 of 445 | 95.3 % |
| Nebula, the run | D minor | C sharp, 6 of 183 | 95.2 % |

The notes are counted as first written, a line that repeats counted once.
The last column weighs each note by how long it sounds.

The D minor of the album has two sevenths. Four parts name the harmonic
minor and write C natural; two name the natural minor and write C sharp.
A key names one scale, and neither is wrong. Nebula VI is another matter:
one note in six is outside the key, because half the piece is in A major.

No other scale on the same tonic holds a piece much better: 3.4 points at
most, for the run in the harmonic minor. So the reading is no advice to
rename a key. What it is for is the paragraph above: the key is what the
engine draws from when it adds a note. Where a section leaves the key and
something in it is varied, the two can meet. `joy` is that place.

Lantern and Tide name no key. Their bass is mostly on A and on G; A
harmonic minor holds 99.0 % of what Lantern sounds, and G major all of
Tide.

### Two written notes a semitone apart

| The longest they meet for | Pairs | Pieces |
| --- | --- | --- |
| a step or more | 83 | 10 |
| two steps or more | 71 | 9 |
| a beat or more | 26 | 7 |
| half a bar or more | 6 | 3 |

Thirteen pieces have none. In the others the pairs follow the scale. Every
scale a piece can name has a note a semitone above another, but the two
pentatonic ones and the whole-tone:

- **Solstice**, parts one and three, in A Phrygian: all 15 pairs are F
  over E. Part two, in C Mixolydian: all 4 are F over E.
- **Mirage**, in E Phrygian dominant: 13 of 17 are F over E, the others A
  over G sharp and C over B. These are the three semitones of its scale.
- **Nebula II, VIII and the run**, in D minor: D over C sharp, B flat over
  A, F over E.
- **Braid**: B flat over A, three times. **Nebula VI**: A over G sharp.

The six held longest are all on the chord of A major in D minor: D over
its C sharp four times, B flat over its A twice. The first is a fourth
held over the third of the dominant, the second its flat ninth: both are
ordinary tensions on that chord. Nebula VIII has four of the six, in bar 7
of `rise` and bar 4 of `chase`:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/nebula-8.txt --loop rise --solo lead,strings
```

A mark here would mark what the pieces are made of. As a list it says
where the tension of a piece is, which is worth having when a passage is
being written, and worth nothing as a verdict.

### A line above a chord nothing plays

Where a section writes its harmony on a `chords` track, nothing plays it.
Counted: a note of a line a semitone above a note of such a chord, for a
beat or more. Eleven pairs: ten in Mirage, one in Solstice.

Mirage's chord is E, G sharp and B, and its scale E F G♯ A B C D. F, A and
C each sit a semitone above a note of the chord: three of the four notes
of the scale that are not in it. The count says what the scale is, and
nothing of the line. Dropped.

### Tried and dropped

A second relation was tried: a note of the key a major seventh above its
neighbour outside the key, as C natural over the C sharp of a chord. It
was meant to find a take contradicting a chord. It found none of those,
written or added, and found instead G sharp over A in Nebula VI: a leading
note over its tonic. Dropped.

The rules of counterpoint were not tried. The pieces write their chords as
blocks, on purpose.

## What it would print

Made from the counts above, to show the shape. The first table has a row
for every piece; the lists under it are only printed when there is
something in them.

```text
Harmony, as written. Nothing here is a fault: it says where to listen.

piece           key                outside the key   bass off the chord
nebula-5.txt    g dorian           none              0 of 12
nebula-6.txt    a minor            93 of 560         0 of 16     f# g# c#
nebula-8.txt    d minor            14 of 445         0 of 34     c#
tide.txt        none               -                 0 of 8

Added by a take, a semitone above a note that sounds, for a beat or more:

piece           section  bar  line  adds  over           for     takes
nebula-5.txt    horizon    3  lead  f5    strings e4     0.90 s  1 of 8
nebula-6.txt    joy        6  lead  g5    strings f#3    0.58 s  2 of 8

2 marked. In nebula-6.txt the section is not in the key the piece names:
a take draws from the key.
```

The pairs as written would be a third list, printed with `--tension`.

## What it would take

- The reading belongs in `piece`, beside `Piece::held`, as one function
  that gives what meets what; `check` prints it. Nothing is rendered for
  it, so it costs no time beside the levels.
- A take must be told from a version written with `or:`. The reader knows
  which is which when it makes the takes; the piece does not keep it.
- A note is held as a number, so G sharp and A flat are one. The report
  spells a note as the key would.
- Nothing fails by default. As `--back` does for a held note, a flag could
  make the bass guard end the command with an error.

## What an ear is asked

1. In `check-harmony-horizon.txt`, bar 3 of `take`: is the F a passing
   note, or a wrong one?
2. In `check-harmony-joy.txt`, bar 6: `take` or `raised`?

If `raised` is the one, the notation lacks a word, and it is not a genre:
a `key` for a section, whose default is the key of the piece, so that
every piece plays as it does. `notation.md` already lists it among what
the format cannot do: the harmony cannot change key from one section to
the next. This reading found one place where that is heard, or is not.

## What it answered

The second was heard on 2026-11-30, and the author kept `take`: the G
natural. It was heard from two renders of the engine, the take and the
same take with its G made sharp, alike to the sample until that note,
with the notes a take adds at the strength a take gives them and not the
softer one the sketch has to write.

So the notation lacks nothing for this, and what `check` says of that bar
is a place to listen and no more.

The first was heard the same day, the same way: the take, and the same
take without its F, alike to the sample until the F. The author heard a
passing note. Nothing asks for a rule in how a take is made.
