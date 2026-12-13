# The settings of a notation that does not exist yet

A proposal, to read beside `notation-kinds.md`. That note says what a line
is and what takes it; this one is about everything else a piece writes:
its settings. It lays the settings of format 1 in one table, to see what a
table of them would hold and where they disagree today.

What each setting means stays in `docs/notation.md`, and its bounds in the
code: this note repeats neither more than it must. Nothing reads it.

What is counted was counted on 2026-11-29 in the 25 pieces of `pieces/`
and the album of Nebula, by a script that is a check and is not kept.
Nothing was heard, and nothing needed to be: no rule here changes what a
piece plays.

The reader and the pieces are those of the main branch at commit
`2c593ea`, Solstice and its three parts among them.

## Where a setting is decided today

Format 1 reads 116 settings, counting a word once for each place it is
read in. They are decided in three ways.

| Where | How many | What it holds |
| --- | --- | --- |
| `Setting` in `piece.rs` | 37 | the numbers of a machine: the word, its bounds, and in `Sounds::slot` which machine has it |
| `TAPE_SETTINGS` in `notation.rs` | 6 | the tape of a groove: the word, its bounds, what it is called when it is missing |
| line by line in the reader | 73 | each its own lines of code: its bounds and its sentence |

The first is a table of settings already, and it is why a curve can be
written for any of the 37 and for nothing else but the wind: a curve asks
the table. The 73 others are 16 of the piece, 12 of a section, 17 of a
part, 2 of the drone, 6 words of a machine and 20 rules of a groove.

## What a row would hold

| Column | What it says | Where it is today |
| --- | --- | --- |
| The word | what is written | the table, or a line of the reader |
| Of what | its owner: the piece, a section, a kind of instrument, the echo, the wind, the drone | the block it is read in |
| Its value | one of the kinds below | the code that reads it |
| Its unit and bounds | hertz from 40 to 12000 | `Setting::range`, or the reader |
| What it is when left out | its default, which may differ from one instrument to the next | where each machine is made |
| Where it may be written | for the piece, in a section | fixed for each word |
| Whether it may move | follow a curve through a section | `Aim`: the wind and the 37 |
| Its sentence | what the reader says when it is wrong | the table, or the reader |

## The kinds of value

| Kind | Written | How many of the 116 |
| --- | --- | --- |
| a number | `620`, `0.18`, `8` | 73 |
| a range, one number or two | `22 41` | 7 |
| a word from a list | `triangle` | 11 |
| notes | `c3 c6` | 4 |
| names | `still stir walk` | 6 |
| a line | `x..x..x.` | 3 |
| choices with their weights | `2:3 5:1` | 3 |
| several of these on one line | `vibrato 8 5.5`, `layer -12 2 0.1` | 8 |
| words of one's own | `title Shore` | 1 |

A curve is not a kind of value. It is a number that moves, and any number
may be one if its owner can move it.

The eight lines that hold several things are `key`, `tuning`, `late`,
`loose`, `uneven`, a part's `vibrato` and `figure`, and a drone's `layer`.
The last says most: `layer -12 2 0.1` is semitones, cents and a level, which a
machine writes `interval`, `detune` and `level`. Three settings that have
words, written without them.

## The settings, by owner

### The piece

| Word | Value | Unit and bounds | Also written |
| --- | --- | --- | --- |
| `tempo` | a number | beats a minute, 20 to 300 | in a section; as a range in a groove |
| `level` | a number | 1 is as written, 0.25 to 4 | |
| `air`, `shimmer` | a number | a share, 0 to 1 | |
| `swing` | a number | a share of a step, 0 to 0.5 | as a range in a groove |
| `late`, `loose` | a track and a number | a share of a step, to 0.4 and to 0.3 | |
| `uneven` | a track and a number | a share of a note's strength, to 0.5 | |
| `wind-profile` | a word from a list | | |
| `key`, `tuning` | a note and a word | | |
| `play`, `loop`, `album` | names | | |
| `format`, `title` | a number, words | | |

### A section

| Word | Value | Unit and bounds | Moves |
| --- | --- | --- | --- |
| `bars` | a whole number | bars, 1 to 4096 | |
| `tempo` | a number | beats a minute, 20 to 300 | |
| `wind` | a number | a share, 0 to 1 | yes |
| `echo` | a number | steps, 0.25 to 16 | |
| `drone` | a number | 1 is as its layers say, 0 to 2 | |
| `parts`, `band` | names, each with a level | 1 is as written, 0 to 2 | |
| `arp.octave` | a whole number | octaves, -3 to 4 | |
| `arp.vary`, `arp.turn` | a number | a chance, 0 to 1 | |
| `arp.fill` | a number | a share, 0 to 1 | yes, in code of its own |
| `like` | a name | | |

### A machine

The 37 numbers, by unit. The six synthesisers have all but `tone`, `phaser`
and `pump`; the strings have `tone`, `phaser`, `level`, `echo` and
`reverb`; the drums have `level`, `echo`, `reverb`, `drive` and `pump`.
Every one may move.

| Unit | Words |
| --- | --- |
| hertz, or times a second | `cutoff`, `tone`, `vibrato_rate`, `rate`, `chorus_rate`, `phaser` |
| seconds | `attack`, `release`, `closing`, `rising`, `glide`, `vibrato_delay` |
| steps | `delay` |
| cents | `detune` |
| semitones | `interval` |
| a ratio | `vibrato`, `ratio`, `opening` |
| a share | `track`, `swell`, `bark`, `tine`, `width`, `pwm`, `noise`, `drive`, `chorus`, `depth`, `sub`, `pump` |
| 1 is the usual | `level`, `echo`, `reverb`, `chorus_depth` |
| none | `resonance`, `index`, `voices` |

And six words from a list, which no curve moves: `wave`, `filter`, `lfo`
and `vowel` on a synthesiser, `vowel` again on the strings, `kit` on the
drums, and `instrument` on a line of single notes, which says what plays
it in place of its synthesiser.

### A part of loops

| Unit | Words |
| --- | --- |
| seconds, as a range | `loop`, `hold`, `attack`, `release`, `spacing` |
| a level, 0 to 1 | `level` |
| 1 is as the instrument is made, 0 to 2 | `brightness`, `breath` |
| steps | `grid` |
| cents, then hertz | `vibrato` |
| none | `shyness`, `loops` |
| notes | `register` |
| a word from a list | `instrument`, `notes`, `contour`, `figure` |

None may move, and none is written in a section: a section says only how
much of a part it takes, in its `parts` line.

### The drone, and a groove

The drone has `instrument` and `layer`. A groove has 26 rules in six
blocks: chances, choices with their weights, a few lines, and the six
numbers of its tape. They are the rules of a player rather than the
settings of a sound, and nothing below asks them to change.

## Where one word is two things

| Word | In one place | In another |
| --- | --- | --- |
| `echo` | in a section, the time of the tape echo, in steps | on a machine, how much of it goes into the echo; the time of its own echo is `delay` |
| `loop` | for the piece, the section to return to | in a part, how long a loop lasts, in seconds |
| `level` | on a machine, 1 is its usual, to 2 | in a part, 0.1 is its usual, to 1; for the piece, to 4 |
| `vibrato` | on a machine, a ratio, its rate under `vibrato_rate` | in a part, cents, then its rate |
| `attack`, `release` | on a machine, seconds | in a part, a range of seconds |
| `tempo`, `swing` | for the piece, a number | in a groove, a range |

And two words for one thing: where a filter sits, in hertz, is `cutoff` on
a synthesiser and `tone` on the strings and on the tape. `instrument` is
the other way about, one word for one thing in three places, a part, the
drone and a line, each with its own list of who may play.

The pieces show what the two units of `vibrato` cost. A lead's is written
from 0.003 to 0.016, a part's 7 and 9. By the notation's own count 0.006 is
about ten cents: these are the same amounts, read as two kinds of number.

## A setting of a setting

Some settings belong to another one, and format 1 says so in three ways.

| Written | Which |
| --- | --- |
| with an underscore | `vibrato_rate`, `vibrato_delay`, `chorus_rate`, `chorus_depth` |
| with a dot | `arp.octave`, `arp.vary`, `arp.fill`, `arp.turn` |
| with nothing | `rate` and `depth`, the slow oscillator's; `ratio`, `index`, `bark` and `tine`, the `fm` wave's; `width` and `pwm`, the square's; `opening`, `closing`, `rising`, `track` and `resonance`, the filter's |

A table would say which setting each belongs to, once. How it is then
written is the notation's to choose; `sequence.arp.vary` in the sketch of
Tide is one answer.

## Where a setting may be written

Each word is read in one place, and what a piece wants to say elsewhere it
says by going round.

**A machine's number, for one section.** A section cannot set one; it can
only write a curve. Of the 167 curves in the pieces, 45 go from a value to
the same value: `lead.level: 1.2 > 1.2` in Mirage, a lead's vibrato, its
delay and its swell in four pieces of Nebula, the level and the
reverberation of a voice in eight sections of Solstice. They are settings
of a section, written as curves because nothing else is read there. One
setting is never written anywhere else: `vibrato_rate`.

**A section's number, for the piece.** `echo`, the wind and the
arpeggiator's settings are read in a section only. Nine pieces say the
same `echo` in several sections, Solstice in up to seven, and three say
`arp.octave 1` in every section that has an arpeggio. With one more each
for `tempo` and the wind, 31 lines say again what a line above them said.

**How it is played, for one section.** `swing`, `late`, `loose` and
`uneven` are read for the piece only. This is the roadmap's entry « How a
piece is played has no way of its own to be said ».

One rule would do for the three. **A setting is written where it holds:**
at the top it holds for the piece, in a section for that section, and the
nearer one wins. A number may then move, with `>`, if its owner can move
it.

Half of that needs nothing from the engine. A value in a section is a
curve that does not move, and a value for the piece is the same line in
every section: both unfold into what format 1 reads today, so a render can
be compared to the bit. The other half is the engine's to say. Today it
can move the wind and the 37 numbers of a machine, nothing of a part, no
word from a list, and nothing of how the piece is played. The table would
say so, row by row, and the reader would refuse the rest with a sentence.

## The rules, passed over the pieces

Format 2 is another version: a piece of format 1 goes on being read as it
is. What is counted here is what would be written otherwise in a piece
brought over.

| Rule | In the 26 files |
| --- | --- |
| One word is one thing | `echo`: 81 lines in a section, 5 lines and 3 curves on a machine. `loop`: 22 lines for the piece, 44 in a part. One of each pair takes another word |
| One word has one unit | `vibrato`: 11 lines and 4 curves as a ratio, 2 lines in cents. `level`: 48 lines on a machine and 44 in a part, on two scales |
| A setting of a section needs no curve | 45 curves of 167 become a line |
| A setting is said once where it holds for the piece | 31 lines go |
| A number is within its bounds | nothing refused: the reader checks it today |

Of the 37 numbers of a machine, the pieces write 29. The eight that no
piece writes are `ratio`, `index`, `bark` and `tine`, which came with the
`fm` wave, and `delay`, `chorus_rate`, `chorus_depth` and `pump`. Of the
three newest words, `wind-profile` is written by five pieces, a line's
`instrument` by the three parts of Solstice, and `uneven` by none.

## What this does not settle

- Which word of each pair changes, and to what. That is a choice of words,
  to make when the notation is written.
- Whether a part and a machine should share one scale of `level`. A part
  at 0.1 and a machine at 1 are both « as usual »: bringing them together
  is not a matter of writing, since the numbers are set by ear.
- What the engine should be able to move. A word from a list changed with
  the section, a part's own settings, the swing of one section: each is a
  change to the engine, to hear before it is a row.
- The defaults, which differ from one machine to the next and are not
  gathered here.
- Whether a groove's rules belong in the same table.
