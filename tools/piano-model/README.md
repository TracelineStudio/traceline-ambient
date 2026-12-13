# Piano model

A workbench, apart from the engine: it measures a recorded piano note by
note, looks for the few laws under what it measured, and plays the piano
back from them, to find out how much of a piano a small model can hold. It
also holds the test cards a piano is recorded from, and the tool that reads
such a recording.

Nothing here is part of the crate. What the engine takes from it is one
file, the table `table.py` writes. A copy of the one kept by ear is shipped
in `crates/ambient/assets/piano`, where it is the engine's own piano;
`play` and `render` are given another with `--piano`, and then play a
piano from it in place of the bank's.

**Where it stands.** Fifteen things have been heard: four on the phrase,
three in a piece, one from files of both, one on a run of high notes and in
the piece, one on the three highest notes of that run, one on three pieces
written for a piano, one on notes struck hard, two on low notes, and the
last on notes held long. The first
version crackled in its short notes, and
`c-tables-blow` no longer does since the blow is measured between the
partials (see `knock.py`). And `d-laws`, the piano played from
the laws alone, holds beside the recording, though some of its notes die
away sooner than they do there: some four hundred numbers, where the tables
it is drawn from hold forty-seven thousand.

That last remark was then measured, on the notes of the phrase. As a note
rings on, `d-laws` strays from the recording by 4 to 8 dB from the first
second on: its bass rings too long, and from the middle of the keyboard up
its notes are gone too soon. Two sketches answer it. `f-laws-first` tells
the fall of a partial another way and gives each of the first partials a
curve of its own: 570 numbers, and 2 to 6 dB from the recording, still
under it late in a note. `g-laws-strings` adds what each recorded string
keeps to itself, 750 numbers more, and stays 2 dB from the recording all
along, 9 at worst. Heard one after the other, `g` is the one of the two
that follows the recording as its notes ring on: the third thing heard.
How one of the first partials falls belongs to its string far more than to
its place on the keyboard: a second after the blow it varies by 7 dB from
one string to another, and by 1 from one strength to another on the same
string. `d-laws` is kept as it was heard.

One thing the measure says against `g`, and that no ear has said: it is
too bright. Between 4 and 8 kHz it holds 4 dB too much at the blow and
10 dB too much once the note rings, some forty decibels under the note,
where the tables hold what the recording does. The laws took a faint
partial for a louder and a longer one: they heard only the partials the
measure found, which are the loud ones; they counted a partial for more
the louder it came out; and a partial that fell out of hearing was taken
to stop falling there. `h-laws-faint` is `g` with its laws fitted again
without those three (see `fit_faint` in `laws.py`), 1 340 numbers.
Measured, the excess is gone and it is now a little dull: 4 dB under
between 2 and 4 kHz at the blow, 2 to 4 dB under above 2 kHz once the note
rings. Its notes ring on nearer the recording than those of `g`, 1 dB from
it where `g` is 2. By the distance printed with the sketches it is no
nearer than `g`. Heard after `g`, `h` was the one kept: the fourth thing
heard.

In the engine it is a trial, measured and heard: on two minutes of
`sketches/piano.txt`, after the same piece on the bank's piano, the table
of `h` holds beside it (2026-11-30), which is the fifth thing heard. The
table now writes `m-laws-blow` down for the 88 keys, and the engine
plays it note for note within 0.1 dB of what this workbench works out from
the same table, once a note has settled. Three things are not the sketch
that was heard: a note let go falls as fast as the bank lets it fall,
twice as fast as in the sketches; each key is tuned as the bank tunes it;
and the hammer's blow is the engine's own noise, as loud in each band. See
*Hearing it in a piece*.

Measured in the engine, the high partials of the low notes of `h` are too
faint at a firm blow: a piece is 9 dB under the bank's piano between 2 and
4 kHz. `i-laws-hammer` is `h` where the strength acts as a hammer does
(see `fit_hammer` in `laws.py`). It makes the whole note louder, and it
moves the corner above which the blow lets little through: 1 470 Hz at
middle C for a medium blow, a sixth higher for a step of strength firmer
and a third lower for a step softer. That is five numbers for the whole
piano, where each partial had a slope and a bend of its own, and 1 280 in
all. Its law is also moved to the level the partials above the first few
hold together, which is where the low notes were short. Measured in the
same piece it is 4 dB under the bank's piano between 2 and 4 kHz, and 3 dB
over it between 4 and 8 kHz where `h` is 2 dB under: every octave within
4 dB. Its notes ring on as those of `h` do, a decibel or two from the
recording. Heard after `h`, `i` is the one kept (2026-11-30): the sixth
thing heard.

Every sketch so far is one side of the piano, its left. `j-two-sides` is
`i` on both. The right side was not measured into tones of its own: a
microphone does not change how a string rings, so the right side is the
left's tones, each as much louder there and as far ahead in its swing as
the recording has it (see `sides.py`). That place is the same at every
strength, within 2 dB and three hundredths of a turn, and far from the
same from one partial to the next: from 13 dB softer on the right to 8 dB
louder, and turned any way. The first eight partials of each recorded key
have their place told one by one, as has their tone that lingers, which
does not sit where the first does; those above take the place of their
octave, a little off it, and a turn of their own: 950 numbers, which
makes 2 230 in all. Measured on the phrase, its two sides share as little
as the recording's: what they do not share is 1.8 dB under what they do,
for 2.2 dB there. A note sits within a decibel of where the recording has
it between the two sides, 3 at the worst, and the right side follows the
recording's 2 to 4 dB away as a note rings on, where the left is 1 to 2
away. In the engine it has been heard: on the same two minutes of
`sketches/piano.txt`, after the bank's piano, the table on two sides holds
beside it (2026-11-30), the seventh thing heard.

Measured, `i` is too bright above 4 kHz on the upper strings. Against the
recording, on the strings from A2 up and over the first half second of a
note, it holds 5 dB too much between 4 and 8 kHz in the middle of the
notes, 9 from A3 to G#4, and what it should under 4 kHz. Note by note it
sits 5 dB from the recording in that octave, and 11 for one note in ten.
Three things were found under it (see `fit_struck` and `fit_above` in
`laws.py`):

- The laws take the hammer to meet every string at 1/8.3 of its length.
  That is true of the low strings, up to F#2, and of two above them.
  Fourteen strings from A2 to F#6 are told worse with a comb there than
  with none, and the law digs a hole at their eighth partial that the
  string does not have: 15 to 19 dB under the measure on A4.
- The law of `i` lifts every partial above the fourth by 3 to 4 dB, for
  what such partials hold together: one line for the whole piano. Note by
  note, the partials of the upper strings hold about what the law gives
  them without it.
- Above its first partials a string is brighter or duller than its
  neighbours by 5 dB in the middle, in one group of partials and not in
  the next, and much the same at the strengths from 40 to 76. No curve
  along the keyboard says that.

`k-laws-struck` is `i` but for the partials above the fourth of the
strings from A2 up. There each recorded string says whether it shows the
hammer's place; the law of levels is fitted again and left at the partial
in the middle; and each recorded string says, half an octave of partials at
a time, how far what they hold together sits from that law. That is 212
numbers more, 1 490 for one side of the piano and 2 440 with the other. The
keys up to G2 are `i` to the sample, and so are the first four partials of
every key. Measured as `i` was, it holds 2 dB too much between 4 and 8 kHz
in the middle of the notes and nothing too much from A3 to G#4; note by
note it sits 3 dB from the recording there, 6.5 for one note in ten, and
1.3 dB from it between 2 and 4 kHz where `i` sits 3.

Heard after `i`, `k` is the one kept (2026-11-30): the eighth thing heard.
It was offered in three files that hold
the two one after the other: the phrase on two sides, the sketch piece in
the engine, and the upper hand of that piece after the bank's piano. Which
of them were listened to was not said.

Measured again, `k` is off in the upper third of the keyboard, where a note
is little more than its first partials. Against the recording, over its
first second, a note is 2 dB too soft at the medium strengths from G#4 to
G5, and 4 to 5 from G#5 to G6. At a firm blow it is 1 to 2 dB too loud from
G#4 to G5, and 3 to 7 above G#6 over its first half second. Two things were
found under it (see `fit_top` in `laws.py`):

- The level of such a partial does not follow the strength as a curve
  does: from one recorded strength to the next it goes up by anything from
  one decibel to fourteen.
- Its fall is told from its peak, which up there is a moment: the hammer's
  knock in the partial's band, or two strings that start together and then
  drift. A fall told from there begins with a tone that dies at once and
  takes most of the partial with it.

`l-laws-top` is `k` but for the first four partials of the strings from A4
up, which each recorded string tells for itself: how loud at each strength
it was recorded at, and one shape of fall for all of them, told by what the
partial holds over each stretch of the note from its first tenth of a second
on. Two strings are left to the laws, F#7 and C8: past the blow their
measured tones hold 7 and 15 dB less than the recording does, and a note
told from them is a tick with nothing after it. That is 37 partials and 295
numbers more. The keys up to G4 are `k` to the sample. Measured as `k` was,
on every key from G#4 up and at the strengths from 40 to 76, a note sits
0.7 to 1.4 dB from the recording over its first half second, where `k` sits
1.6 to 3.5; from G#5 to G6 it is still 1 to 2 dB over it between half a
second and a second.

Two things were heard first (2026-12-01), on a run of twelve notes from A4
to C8 at the medium strengths: the recording, then `k`, then `l`. On the
last two notes, G7 and C8, `k` was a little better: those are the two
strings `l` has since left to the laws, and it is now `k` there. And the
high notes of `k` die a little too soon. Heard again on that run with its
last two notes put so, and on the upper hand of the sketch piece in the
engine after the bank's piano, `l` is the one kept (2026-12-01): the ninth
thing heard.

One more thing was heard on that run: its last note, C8, the sound of a
string that hardly gets to ring, stays far from the recording. Measured on
that note at a medium strength, over its first sixth of a second, the
recording is a thud more than a tone: its loudest octave runs from 125 to
250 Hz and sits 11 dB over the octave the string sounds in. The sketch's
blow holds 9 dB too little there, and its tone is 3 dB too loud. The blow
is one line along the keyboard for each band, and on the last three strings
it is 9 to 15 dB off in one band or another.

A blow is not a line: it is the hammer, the key and the wood under one
string. Measured (see `fit_blows` in `laws.py`), from one strength to
another of the same string it stays within a decibel of itself, once the
strength is taken off; from one string to the next it sits 4 dB from the
line in a band, and 9 for one band in ten. `m-laws-blow` is `l` with, from
A4 up, each string's own blow: how much louder than the line in each band,
and how fast it falls there. That is 112 bands and 224 numbers more. The
keys up to G4 are `l` to the sample. Measured on the
strings from A4 up at the medium strengths, over the first 0.15 s, a band
of the sound sits 1.6 dB from the recording where it sits 3.0 in `l`, and
3.8 for one band in ten where it sits 8.2. On C8 the whole note is 0.4 dB
under the recording there, for 5.4 in `l`, and no band is more than 2 dB
from it.

Heard after `l` on the last three notes of that run, E7, G7 and C8, each
as the recording, then `l`, then `m`, `m` is the one kept (2026-12-01): the
tenth thing heard, and the piano the engine is given. The table says a
string's own blow in a line for each band, under each key that has one, and
the engine plays it: within 0.4 dB of what this workbench works out from
the table while the blow lasts, and within 0.1 dB once it is past. A table that
says nothing of it plays as it did, to the bit.

The eleventh thing was heard in music written for a piano (2026-12-02):
three short pieces in `target/ambient/score-pack/sketches`, a song in the
middle of the keyboard, a chorale low down and a tune at the top
(`piano-song.txt`, `piano-chorale.txt`, `piano-high.txt`). Each was
rendered on the table, and the first bars of the song on the recorded
electric piano, on the table and on the bank's piano at one loudness. The
author said that the piano holds on them; which of those files were heard
was not said. The table is since shipped with the engine as its own
piano, the one that stands in for a sampled piano where no bank has one.
Measured on those three pieces, it is 1.6 to 2.3 dB under the bank's
piano, and each octave of the sound is within 4 dB of it but for 5 dB more
between 4 and 8 kHz in the song.

The laws are told from the ten layers the bank keeps, up to a firm blow,
and `m` played a harder one as that blow made louder. The recording has
six layers more. Measured at the hardest, a string's first partials start
some 7 dB louder than at the firm blow, and its high ones 15 to 28: a
brighter note, and not only a louder one. `grid.py` now measures three of
those layers, 12, 14 and 16, apart from the others, and nothing that was
told before reads them (see `fit_hard` in `laws.py`). The gain of a
partial grows nearly as the strength does, so each recorded string says
one thing: how many dB a step of strength above the firm blow adds, as a
curve along its partials, some 3 dB for the first and 11 for the
sixteenth; and the blow grows by one number a band. That is 249 numbers
more. `n-laws-forte` is `m` up to a firm blow and that above it.

Heard on fifteen notes struck hard, ten along the keyboard at the hardest
layer and middle C from a medium blow up through the hard ones, each as
the recording, then `m`, then `n`, at the levels they have, `n` is the one
kept (2026-12-02): the twelfth thing heard. Measured on those notes, `n`
sits 5.8 dB from the recording and 1.0 dB over it, where `m` sits 8.6 dB
from it and 4.2 under; at the medium strengths `m` sits 5.7 to 5.9 dB
from the recording by the same measure. The table says it in one number
more a partial and a line a band of the blow, and the engine plays it. Up
to a firm blow the table of `n` is that of `m`, number for number.

The level the engine gives the table was set again the same day, by
measure. Note for note, on eleven keys at four strengths, the bank's piano
was 2.6 dB louder than the engine's: the level had been set on
`piano.txt` alone, whose long low notes the table holds longer than the
bank does, and that hid it. It is now 2 dB higher. The four pieces written
for a piano are as loud from the table as from the bank, within 0.4 dB,
and `piano.txt` is 2.2 dB louder from the table. What this file says
above of the table against the bank's piano, piece by piece, was measured
before that.

Measured note by note in the engine, the strings from A0 to D3 were 2 to
4 dB over the bank's piano at a firm blow, from the start of the note and
through it. Partial by partial against the recording, the first partials
of those strings are about right, and it is their eighth to twenty-third
that start 4 to 10 dB too loud, at every strength: `k` had put that right
from A2 up, each string telling its partials half an octave at a time, and
left the strings under it as they were. `o-laws-low` is `n` with the same
telling brought down to the lowest string. No law is new: the numbers were
fitted for every string, and not used under A2.

Heard on eight low notes, five along the bottom of the keyboard at a firm
blow, A1 at a medium one and struck hard, and E2, each as the recording,
then `n`, then `o`, the author found the low notes better in `o` and kept
it (2026-12-02): the thirteenth thing heard. And the lowest, A0, was heard
to stay different from the recording. Measured on the eight strings
recorded under A2, over four seconds, `o` sits 4.3 dB from the recording
at a firm blow where `n` sits 5.1, and 1.1 dB over it where `n` is 1.5:
it mends the colour of those notes more than their level. On A0 at a firm
blow `o` holds 7 to 9 dB too little between 1250 and 2500 Hz, all through
the note, where its forty-fifth partials and above lie: few of them are
found by the measure, and a group is brought down to those that are.

`p-laws-deep` is the answer to that last. A new script, `deep.py`, asks
each recorded string under A2 again without going through its partials:
for each group of them, how much the recording holds in the span the group
lies in against what `o` holds there, past the blow, at three strengths.
The group is moved by the middle of that, by 12 dB at the most, and left
alone where the strengths disagree by 6 dB or above the ninetieth
partial. On A0 at a firm blow `p` holds 3 dB too little between 1250 and
2500 Hz where `o` holds 7, and over the eight strings it sits 3.7 dB from
the recording where `o` sits 4.3.

Heard on eight of the lowest notes, as the recording, then `o`, then `p`,
the author found `p` better and kept it (2026-12-02): the fourteenth
thing heard. And not yet right: a vibration that does not belong was
heard as a note ends, one that sings a little.

What was first written here of that vibration was wrong: that once a low
note is let go the sketch stops falling and comes back. It came of a
measure taken at the very end of a file that was cut there. Measured
again on the whole sound, `p` follows the recording within 1 to 3 dB in
every band all through a note's dying away.

What the measure does find is a partial that dips and comes back while
the note is held. A partial that falls fast and then lingers is told as
two tones, and a law for the whole piano sets every such pair a fraction
of a hertz apart. Two tones apart beat: as the first falls to the level
of the second they cancel for a moment. On A1 at a firm blow the fifth
partial dips by 22 dB in `p` where the recording's does not move, the
sixth by 20 for 10, the twelfth by 12 for 4; F#1 and D#1 have such
partials too, and A0 and C1 none that was found. `o` and the sketches
before it do the same.

`q-laws-still` is `p` but for that. Each recorded string says which of
its partials were measured as two tones apart, at two strengths or more,
and by how much (see `fit_beats` in `laws.py`): those beat, as they were
measured to. Every other pair shares one frequency, a quarter turn
apart, so that the partial falls in two stages and does not dip. On A1
the fifth partial then dips by 2 dB, the sixth by 2 and the twelfth by 1.

Heard on six notes held three seconds, A1, F#1 and D#1 at a firm blow
and A2, middle C and A4 at a medium one, as the recording, then `p`, then
`q`, `q` is the one kept (2026-12-02): the fifteenth thing heard. Two
things the measure says of it. It stills more than the recording does in
places: the sixth partial of A1 swings 10 dB there and 2 in `q`, where
the measure had not told a beat that is real. And over those six notes
it is no nearer the recording than `p`, 4.1 dB for 4.0: what it mends
does not show in a mean.

One more thing was heard of `q`: on the very low notes it seems to die a
little too soon. Measured, a low note is as loud in `q` as in `p` all
through, within 0.3 dB, so `q` does not fall faster; and in both A1 falls
late a little faster than the recording, 2 dB under where it stood after
three seconds. A partial that no longer comes back may be what is heard:
that is a guess, and nothing was changed for it.

Two things are left as they are. A partial too faint to be kept at the
firm blow is not brought into the table for a hard one. And a hard note
falls as the firm one does: whether it falls faster was not looked at.

Run again that day, `laws.py` gave every law of before within
2e-9 of what it gave the day before, and not the same to the last
digit, with the same code and the same measures: the reason was not
found. Every file heard before and the table came out the same, to the
byte.

One thing the measure says of `m` is left as it is, since an ear chose it
so: on F#7, whose first partial is played from the laws, that partial is
10 dB too loud in its band over the first 0.15 s. Told by its string again,
with its own blow under it, it would sit where the recording has it.

That second remark was then measured, where the recording still sits well
over the level it settles at. From G#5 to G6, `k` is 3 dB under the
recording from the blow to one second, 5 between one second and one and a
half, and 7 from there to two. `l` is a decibel under it over the first
half second and 2 over it up to one second, then 5 and 3 under. The
measured tones themselves, played back, are 2 dB under the recording
between one second and one and a half, and 5 from there to two: the
recording holds something there that the partials do not tell, and what it
is was not looked into. Past two seconds the recording settles some 60 dB
under full scale, at a level that is the same at every strength: that is
not the string.

Three things that measure showed are left as they are, none of them heard.
From A1 to A2, `i` holds 4 dB more than the recording between 500 Hz and
1 kHz, and 1 to 4 more up to 2 kHz: it is left, since that half of the
keyboard was kept by ear. At the two softest strengths the law of levels is
far from some strings above their first partials, 10 to 25 dB on A3. And
between 8 and 16 kHz, from A3 up, the hammer's blow alone holds 5 to 7 dB
more than the whole recording does over the first tenth of a second, in
every sketch that has it.

What the phrase lets an ear judge is narrow: one side of the piano, from A1
to E5, at strengths from 40 to 76, without the pedal, each note let go by
the same fall whatever plays it. Nothing else is known to have been heard
there: not the notes alone, not `e-laws-drawn`, and of `j` and `k` only
what is said above. No ear has ranked the sketches, which a distance to the
recording does without saying how they sound. The cards have been played by
the piano of the bank only, never by a player piano nor by a generator.

## What it needs

`python3` with `numpy`, and nothing else. To measure the piano of the
bank, the source of the detailed bank, which `crates/ambient/bank/fetch.sh`
fetches with `detailed.txt` (see `AGENTS.md`). A worktree has no source of
its own: name the one to read with `AMBIENT_PIANO_SOURCE`.

Everything made goes under `target/ambient/piano-model/`. Only the cards
are kept here, in `cards/`.

## Measuring the piano of the bank

Run from the root of the repository, in this order. The top of each file
says what it does and why.

| Script | Makes | Takes |
| --- | --- | --- |
| `grid.py` | `measures/`: the partials of 30 keys at 6 strengths, and at 3 harder ones the bank does not keep, each as tones that die away | three minutes |
| `knock.py` | `knocks.json`: the hammer's blow, which the partials do not tell | seconds |
| `sides.py` | `sides.json`: the right side against the left, tone by tone | ten seconds |
| `laws.py` | `laws.json`: stiffness, levels, how partials fall, the blow, as curves along the keyboard, and what each string keeps to itself | two minutes |
| `deep.py` | `deep.json`: what each string under A2 is moved by, a group of partials at a time, from what the recording holds in its span | a minute |
| `piano.py` | `listen/`: the recording and twelve sketches, as notes alone and as a phrase; the recording and four of them on two sides; and the recording, `m` and `n` struck harder than a firm blow | ten minutes |
| `table.py` | `piano.txt`: the piano as the table the engine plays from, key by key; with `l`, `k` or `i`, a sketch kept before as `piano-l.txt`, `piano-k.txt` or `piano-i.txt` | ten seconds |

`measure.py` measures the notes it is given, and holds what the others
share. `sf2.py` reads the recordings out of the SoundFont, and `reduce.py`
brings a partial down to a few numbers.

The piano is the Salamander Grand Piano by Alexander Holm (CC BY 3.0). Only
one side of it is measured, the left, and of what is made from it one file
is kept in the repository: the table of the sketch kept by ear, in
`crates/ambient/assets/piano`, with the credit that licence asks for.

## Hearing it in a piece

`table.py` writes `target/ambient/piano-model/piano.txt`: for each key,
each partial as one tone or two, how its level answers to the strength,
the hammer's blow, and under a high key that key's own blow. It is some ten
times as long as the laws it is read
out of, so that the engine has nothing to work out when a key is struck.
It carries the credit of the piano it was measured on, which goes where
the table goes. The piano it writes down is `q-laws-still`, the sketch
kept by ear.

The engine's own piano is a copy of that file,
`crates/ambient/assets/piano/piano.txt`. It is not built with the crate,
since building it needs the recording: when another sketch is kept by ear,
the table is written again, copied there by hand, and the engine built
again. A piece that asks for a sampled piano is played from that copy
where no bank has a piano, and a piece may ask for it by its name,
`instrument piano`.

Stage the [pinned score pack](../../README.md#music-catalog) first. Then
play the same piece on the bank's piano and on the table from the root of
the repository:

```bash
cargo run -p traceline-score --release --features playback,soundfont --example play -- --piece target/ambient/score-pack/sketches/piano.txt --soundfont target/ambient/traceline-ambient.sf2 --soundfont target/ambient/traceline-ambient-detailed.sf2
```

```bash
cargo run -p traceline-score --release --features playback,soundfont --example play -- --piece target/ambient/score-pack/sketches/piano.txt --piano target/ambient/piano-model/piano.txt
```

As it starts, `play` says that a piano is played from the measured one.
The table holds the piano's two sides, as the files named `two-sides` play
them: the tones of the left side, and for each its place on the right. Its
laws are told up to a firm blow, and what a harder one adds is told beside
them, from three harder layers of the recording.

Measured on four minutes of that piece against the bank's piano, the table
is 0.6 dB under it in the middle of its moments: the engine's level was set
two sketches ago, and left. Its left side is half a decibel over the bank's
and its right side as much under. Its two sides share as little as the
bank's: what they do not share is 1.5 dB under what they do, for 0.9 dB
there, and 4.1 dB for a piano played in the middle, which is what the
engine's own widening makes of one. Octave by octave each side is within
5 dB of the bank's: 4 to 5 over under 125 Hz, and within 3 from there up.
On pieces of two keys each, an octave of the keyboard at a time, it is
within 4.5 dB, and leans as the bank's does: the low notes louder on the
left, the high ones on the right.

A sketch kept before is heard the same way, from a table of its own:
`python3 tools/piano-model/table.py l` writes `l-laws-top` to
`target/ambient/piano-model/piano-l.txt`, which `--piano` takes; `k` and
`i` write the two kept before it. With `--solo right,run` the upper hand of
the piece plays alone, which is where they differ. On that piece `m` and
`l` measure alike, to a tenth of a decibel in every octave: what `m`
changes is the first sixth of a second of a high note.

A table tells a partial's level by a slope and a bend, which the steps of
`l` are not: its table follows it within a decibel in the middle of the
notes, and is 3.4 dB off it at one strength of one string. On that upper
hand, against the bank's piano, the table of `l` is 1.8 and 1.5 dB under it
on its two sides where that of `k` is 1.2 and 0.6: its firm notes come down
by a decibel, to where the recording has them. On the two keys looked at,
the engine gives a note of the table 1 to 2 dB less against the bank's
piano than the workbench has it against the recording: its one level was
set on the whole piece, whose low notes the model holds longer than the
recording does.

Of `i` and `k`, measured on that hand against the bank's piano: `k` is 1 dB
under it between 2 and 4 kHz where `i` is 3 under, on the left, and 3.5 dB
over it between 4 and 8 kHz where `i` is 4 over; on the right both are
within a decibel or so. The piece mixes strings that `i` has too bright
with strings it has too dull, so that its octaves say little of either: on
pieces of two keys each, an octave of the keyboard at a time, `i` is 5 to
10 dB over the bank's piano above 2 kHz from D3 to D5, and `k` within 5 dB
of it.

## The test cards

A card is every situation the measure needs, played in one take: notes
alone at several strengths, left to ring and then let go. One instrument,
one room, microphones that do not move: everything is fixed but the note.

| Card | Lasts | Holds | For |
| --- | --- | --- | --- |
| `cards/full.mid` | 80 min | all 88 keys at six strengths, then the pedal, the letting go, keys struck again, chords, a phrase | a player piano |
| `cards/thirds.mid` | 34 min | one key in three, the same otherwise | a player piano, a shorter sitting |
| `cards/short.mid` | 3 min 20 | ten keys at three strengths, and the phrase | a generator |

Each opens with three short high notes, a clap that says where the card
starts in a recording. A card is its MIDI file and nothing else: what the
piano plays is what the reader reads. `card.py` is the recipe of the three,
and checks each file by reading it back. **A card that has been played is
not changed**: a recording is read with the card it was made from, so a new
card is given a new name.

`card.py` also writes `card/short-guide.wav`, the short card as plain
tones: what to play, and nothing of how a piano sounds. It is what a
generator is given to play again as a piano. With `--bank` it writes
`card/short-bank.wav`, the same card as the piano of the bank plays it.

**Recording one.** One take, the recorder started before the card; 48 kHz
and 24-bit WAV; nothing moved and no level touched between the first note
and the last; no note brought to a common level afterwards. The softest
strength a given player piano can play at all is to be tried on it: the
cards ask for 28.

**Reading one.**

```bash
python3 tools/piano-model/card_measure.py take.wav tools/piano-model/cards/thirds.mid
```

It finds the card in the recording, then each note near where it is due,
and measures the notes played alone. A real string is known by two things
together: its stiffness sits on a curve along the keyboard, and each of its
partials is told as dying tones to some twenty decibels. Plain tones give
themselves away on both: their stiffness lands anywhere, and they are told
to sixty. The pedal, the letting go, the keys struck again and the chords
are in the cards for later: nothing reads them yet.
