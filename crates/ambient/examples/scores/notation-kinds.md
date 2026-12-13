# The kinds of a notation that does not exist yet

A proposal, to read beside `notation-shore.md`. That note tries three ways
of writing a piece; this one says what a piece is made of whatever the
writing: what kinds of thing it holds, what each place takes, and what may
be done to each. Nothing reads it.

Its rules were then passed over the 25 pieces of `pieces/`, to see what
they would refuse of what plays today. What is counted below was counted on
2026-11-29 by a script that reads format 1 the way `notation.rs` does, far
enough to say what each line holds. The script is a check and is not kept.
Nothing here was heard, and nothing needed to be: no rule changes what a
piece plays.

The pieces and the reader are those of the main branch at commit
`2c593ea`, Solstice and its three parts among them.

## Format 1 has kinds already

`notation.rs` gives each track a `Kind`, by its name: notes, chords, a
stack, a harmony, ranks, a grid. What a line may hold follows from the
track it is written on, and the reader refuses the rest with a sentence.

What it lacks is the other half. Only a line of notes can be given a name,
and only a named line can be changed: a motif is played higher, slower,
backwards. Chords, ranks and drums are written where they are played,
every time. The kinds below are the same ones, with that half given to all
of them.

## Two sorts of names

A piece names two sorts of thing, and they do not behave alike.

| | A value | An instance |
| --- | --- | --- |
| What it is | a line, a lot, a feel | a part, a section |
| How often | used as often as wanted | there once |
| A slot | may wait for a note or a line | never |
| Its name | is never heard | is heard |
| Written | `let name = …` | `part name { … }`, `section name { … }` |

The name of an instance is heard because the takes of a line played
`varied` are drawn from the names of the section and of the track. This is
what format 1 does, and it is the right owner: chance belongs to the place
where a line is played, never to the line.

That gives the rule the rest leans on. **The lines of a value, put in place
of its name, play the same.** A value can then be named, unfolded, moved to
an album or dragged in an editor, and nothing is heard of it. « Definitions
» wrote both sorts with `let`; they should be written apart, as its
`drone { … }` already is.

**In the shipped pieces.** Format 1 keeps one list of names for motifs,
one for sections and backings, one for parts. Ten names are a motif and a
section at once, in seven pieces: `call` in Mirage, and nine in the Nebula
pieces, whose motifs are the album's (`air`, `pulse`, `theme`, `dance`,
`turn`, `horizon`, `line`, `rise` twice). One more, `chime` in Nebula III,
is a motif and a part.

- With one list for everything, eleven names in eight pieces change. A
  section that is renamed gets other takes, so the piece is heard to
  change.
- With two lists, values and instances, nothing changes and nothing is
  refused. A place always knows which sort it takes: `play` takes
  sections, a line takes values.

Two lists, then. The cost is that `call` still means two things in Mirage,
as it does today.

## A line, over an alphabet

Notes, chords, ranks and drums are one kind: a **line**, events one after
another, each with its length. Only the alphabet changes.

| Alphabet | Written | Format 1 writes it on | It needs |
| --- | --- | --- | --- |
| pitch | a note, `a4`, or a degree of the scale, `5`, `7+`, `1'` | `sequence`, `sequence2`, `bass`, `lead`, `lead2`; degrees in a motif only | the key, once it is in degrees or moved |
| rank | `1` to `24`, 1 being the lowest note of the chord | `arp` | the chords sounding |
| chord | `[d3 a3 f4]` | `strings`, `pad`, `chords` | nothing |
| hit | `x`, `X`, `o`, `.` | `kick`, `snare`, `hat` | nothing |

What is the same in every alphabet is written the same: a length, `:4`; a
silence, `-`; a bar line, `|`; and `!` or `?` for a stronger or a softer
event, where the hits have `X` and `o`.

Notes and degrees are one alphabet with two writings, as the reader already
has it: a motif written in notes is brought to degrees as soon as it is
moved. The 79 motifs of the pieces are 45 in notes and 34 in degrees, and
none mixes the two.

A rank and a degree are written alike. Nothing has to tell them apart as
long as a place takes one alphabet: the place says which. The day a bass
is wanted on « the lowest note of each chord », a pitch entry takes ranks
too, and the writing needs a mark.

## What each instrument takes

An instrument says what it takes: its **entries**, each for one alphabet.
A line in a section is then checked by one rule, its alphabet against the
entry.

| Instrument | Entry | Takes | Format 1 writes |
| --- | --- | --- | --- |
| sequence | its own | pitches | `sequence:` |
| sequence | `arp` | ranks | `arp:` |
| bass, lead | its own | pitches | `bass:`, `lead:` |
| a sampled or a struck instrument, the keys | its own | pitches | a line that names it: `instrument sampled viola` under `[sound lead]` |
| ensemble | its own | chords, or pitches | `strings:`; a line that names it |
| polysynth | its own | chords, a note alone being a chord of one | `pad:` |
| drums | `kick`, `snare`, `hat` | hits | `kick:`, `snare:`, `hat:` |
| a section | `chords` | chords: the harmony, which nothing plays | `chords:` |
| a part of loops | none | nothing: it follows the section's harmony | |

With that, `sequence.arp:` is no special case: it is an entry, as
`drums.kick:` is. And a second sequence or a second kit is a second
instance, where format 1 has `sequence2` and `lead2` by name.

Format 1 has taken a step this way already. A line of single notes may
name the instrument that plays it, in its `[sound]` block: a sampled one, a
struck one, the keys or an ensemble, in place of its synthesiser. The word
before the colon is then the name of a line more than of a machine. Four
lines do it, all in Solstice: `lead` is a viola in its first and last
parts and a horn in the second, and `lead2` is a horn in the last.

Three rules of format 1 stay, each the engine's and each an entry's own:

- the sequence plays one of its two entries in a section, not both;
- an arpeggio needs chords: the section's harmony, or else those an
  ensemble plays. All eight sections with an arpeggio read the strings;
- chords have one version: an `or:` is refused under `strings` and
  `chords`.

## What may be done to a line

An operation takes a line and gives a line, so what it gives can stand
wherever a line can, and be changed again. Format 1 has every one below but
`*2`, and most of them for motifs only.

| Written | What it does | Holds for | Its length | Format 1 |
| --- | --- | --- | --- | --- |
| `a b` | one after the other | lines of one alphabet | the sum | every track; a motif among notes |
| `a*2` | said twice | any line | twice | no: the name is written again |
| `or:` | another version, one picked for each pass | any entry but chords | each its own | every track but `strings` and `chords` |
| `a?`, `a!` | softer, stronger | any line | the same | a written note or chord, never a name |
| `reversed` | backwards | any line | the same | motifs |
| `slower`, `faster` | every length doubled, halved | any line | twice, half; `faster` refused on an odd length | motifs |
| `first 2`, `last 2` | its first or last events that sound | any line | shorter | motifs |
| `up 2`, `down 2`, `mirror` | moved or turned over, by degrees of the scale | pitches | the same | motifs |
| `varied 0.3`, `busy 0.8` | played a little differently each pass | pitches | the same | motifs, drawn where they are played |

The words bind to the name on their left, in the order written, as today.
A group is written between parentheses: `(ostinato up 1)*2`.

« Holds for any line » is what the model allows, not what was heard. No
piece has a row of chords backwards or a drum pattern at half speed, since
neither can be written. Moving ranks is what `arp.turn` does by chance;
moving chords by degrees of the scale is not in the engine. Both are left
out of the table until one is wanted.

**In the shipped pieces.** A motif is played 595 times, 136 of them as
written. The words, by use: `down` 292, `varied` 146, `busy` 68, `first`
33, `up` 26, `faster` 24, `slower` 21, `mirror` 13, `reversed` 5, `last` 1.
`varied` is the last word every time, as the notation asks and the reader
does not check.

## What a name would say once

A motif holds notes and nothing else: it cannot hold a motif, and nothing
but notes can be one. This is what the pieces write again for want of a
name, counted inside each piece. The backing of the Nebula album is counted
once, not with each of the nine pieces that read it.

| Alphabet | Versions written | Different ones | Written again |
| --- | --- | --- | --- |
| hits | 81 | 58 | 23 |
| pitches | 195 | 148 | 47 |
| chords | 46 | 40 | 6 |
| ranks | 13 | 9 | 4 |
| the pad's chords | 4 | 2 | 2 |

Of the 47 lines of pitches written again, 38 are made of motifs only: a
line of motifs is the thing with no name. And chords are named already, by
the long way round. A track is taken `as` another's 35 times, 29 of them
the strings, and 26 from the backing of the Nebula album, `round`, which is
there to hold four chords and their bass. `strings: as round` is a named
line of chords; `strings: round` says it.

A **lot** is the second thing a name may hold: lines put by entry, which
is what a backing is. A section is a lot with a length, and what it writes
replaces what it takes, entry by entry, as `like` does today. Solstice is
where that is used: it has the two other backings, `march` and `sun`, and
all seven `like` lines of the pieces, four of them `without bass kick
snare`.

## Lengths

Every line has a length known when it is read, and the words above say
what becomes of it. Format 1 checks three things: a bar line on a track of
notes, ranks or chords and in a motif; `faster` on an odd length; and that
no version is longer than its section. A bar line in a drum pattern is
skipped unread.

| In the 25 pieces | |
| --- | --- |
| Versions written | 339, in 110 sections and three backings |
| Of a whole number of bars | all |
| Coming round a whole number of times in their section | all |
| Drum patterns | 81: 71 of one bar, 5 of two, 5 of eight; none with a bar line |
| Arpeggios | 13, all of one bar |
| Lines of pitches | from 1 to 16 bars; 144 of 195 are 8 bars |
| Tracks whose versions differ in length | 6: a voice of 16 bars or 1, five times in Solstice; of 8 or 1 in Tide's `flow` |

So two rules could be added and refuse nothing: a line is whole bars, and
it comes round whole in its section. Only the first half of that should
be: a bar line is right wherever it is written, drum patterns included.
Three bars against four, or a pattern of twelve steps against sixteen, is
music no piece has tried. A rule would forbid it before anyone has heard
it.

## Settings

The values a setting takes are few: a number with its unit and its bounds,
two numbers for a range, a curve of numbers, a word from a list, a note, a
name. The settings themselves are laid out in `notation-settings.md`, with
what a table of them would hold. What follows is the short of it: where one
word is two things today.

| Word | Where | What it is there |
| --- | --- | --- |
| `level` | the piece; a sound; a part; `drone` and `parts` in a section | 0.25 to 4; 0 to 2; 0 to 1; 0 to 2 |
| `echo` | a section; a sound | the time of the tape echo, in steps; how much goes into it |
| `loop` | the piece; a part | the section to return to; the length of a loop, in seconds |
| `attack`, `release` | a sound; a part | seconds; a range of seconds |
| `vibrato` | a sound; a part | a ratio; cents, then hertz |

A curve is written for 30 things across the pieces: the wind, `arp.fill`
and 28 settings of the machines. The wind has one most often (33 times),
then the filter of the sequence (24), the level of the strings (16) and
the filter of the lead (15). Nothing else can have one. And `arp.octave 1` is
said in each of the eight sections that have an arpeggio, in three pieces:
eight lines where three would do.

## The rules, passed over the pieces

| Rule | Refused in the 25 pieces |
| --- | --- |
| A line is over one alphabet, and fits its entry | nothing |
| A motif is in notes or in degrees | nothing |
| `varied` is the last word | nothing |
| A bar line is right wherever it is written | nothing |
| A line is whole bars and comes round whole | nothing; not to be a rule |
| A value and an instance may share a name | nothing |
| One list of names for everything | 11 names, in 8 pieces |

Every piece of format 1 passes. That is no surprise for the first row,
which the tracks already enforce, and it is the point of the others: the
kinds ask nothing of a piece that it does not already do, and what they add
is on the other side, what may be named and changed.

## What this does not settle

- Whether `reversed`, `slower`, `first` sound like anything on chords, ranks
  and hits. They can be read; none was written, none was heard.
- Ranks beside degrees, once a place takes both.
- Whether the name of a section should go on feeding its takes, or the
  section be given a word of its own for that.
- A lot taken by an album. `notation-solstice-sounds.txt` writes one for
  the first part of Solstice, and it unfolds into the piece; the backing
  that nine pieces of Nebula share has not been tried.
- Which word changes where one word is two things: see
  `notation-settings.md`.
