# The words of the notation, in one table

The sketches of a notation in one form say that its words are in tables
and not in its reader: see `notation-shore.md`, under *One form, as a
rule*. This is that table, written once. It is a sketch like the files
beside it: nothing in the engine reads it, and it is not a format.

The first four tables are what a reader has to be told, and no more. With
them and the six rules of the form, every shipped piece was written in one
form and back by two scripts that know no piece: what that showed is in
`notation-shore.md`, under *One form, passed over every piece*. The last
table is what the shipped pieces write, counted, as the main branch has
them at `60d7ba4`.

## The words that open a block

A block is a word, a name if it has one, and what it holds. A value is
given a name to be taken; an instance is there once and plays.

| Word | In format 1 | It is | It holds |
| --- | --- | --- | --- |
| `notes` | `[motif NAME]`, written in notes | a value | music, in notes |
| `degrees` | `[motif NAME]`, written in degrees | a value | music, in degrees |
| `lot` | `[backing NAME]` | a value | what a section holds |
| `sound` | `[sound NAME]`, in an album | a value | settings |
| `part` | `[sound NAME]` for a machine, `[part NAME]` for loops | an instance | settings |
| `drone` | `[drone]` | an instance | settings |
| `lofi` | `[lofi]`, `[lofi NAME]` | an instance | settings |
| `section` | `[NAME]` | an instance | what a section holds |

## The machines

A `part` that says `loops` is a part of loops, which the engine makes up,
whatever its name. Any other `part` sets the sound of a machine the engine
has, and bears its name:

| Machine | It plays |
| --- | --- |
| `sequence` | a line of single notes |
| `sequence2` | a second one |
| `bass` | a line of single notes |
| `lead` | a line of single notes |
| `lead2` | a second one |
| `pad` | chords |
| `strings` | chords |
| `drums` | its lines of hits |
| `drums.kick` | one of them, and so for each of the six |

## What takes a line of music

In a section or a lot, these words are given music. Every other word
there is given a setting. No shipped piece writes the last three drums'
lines, the pedal nor `again`: the sketches do, and the rows were added for
them.

| Word | In format 1 | Whose line | It takes |
| --- | --- | --- | --- |
| `sequence` | `sequence:` | the sequence's | pitches |
| `sequence2` | `sequence2:` | the second sequence's | pitches |
| `bass` | `bass:` | the bass's | pitches |
| `lead` | `lead:` | the lead's | pitches |
| `lead2` | `lead2:` | the second lead's | pitches |
| `pad` | `pad:` | the pad's | chords |
| `strings` | `strings:` | the strings' | chords |
| `chords` | `chords:` | the parts of loops' | chords |
| `arp` | `arp:` | the arpeggiator's | ranks |
| `drums.kick` | `kick:` | the drums' | hits |
| `drums.snare` | `snare:` | the drums' | hits |
| `drums.hat` | `hat:` | the drums' | hits |
| `drums.clap` | `clap:` | the drums' | hits |
| `drums.open` | `open:` | the drums' | hits |
| `drums.crash` | `crash:` | the drums' | hits |
| `pedal` | `pedal:` | the pedal of whatever has one | spans |
| `again` | `again:` | what is said again | spans |
| `or` | `or:` | the line above it | what that line takes |

A setting that moves through a section is written with ` > ` between its
values, `wind 0.7 > 0.35` or `lead.cutoff 500 > 2000`. Format 1 ends its
word on a colon; here the ` > ` says it.

## The words given a note

A note is written with a capital. These words are given one outside a
line of music.

| Word | Where | It is given |
| --- | --- | --- |
| `key` | the top of a piece | a note without its octave, and a scale |
| `tuning` | the top of a piece | a tuning, and the note it is built on |
| `register` | a part of loops | two notes |

## What changes a figure

After the name of a figure, in a line of pitches, in the order written.

| Word | It is given |
| --- | --- |
| `up` | a number of degrees |
| `down` | a number of degrees |
| `first` | a number of notes |
| `last` | a number of notes |
| `varied` | an amount |
| `busy` | an amount |
| `in` | a scale |
| `slower` | nothing |
| `faster` | nothing |
| `mirror` | nothing |
| `reversed` | nothing |
| `plain` | nothing |

## Every word, where the shipped pieces write it

The settings of the 31 files of `pieces/`, as they read in one form: 127
rows for 113 words. What takes a line of music is in the table above and
not here. A setting that moves is written with its machine, as it is in a
section.

| Word | Where | Times | Files | As in |
| --- | --- | --- | --- | --- |
| `format` | the top of a piece | 31 | 31 | `format 2` |
| `title` | the top of a piece | 29 | 29 | `title Attic` |
| `key` | the top of a piece | 27 | 27 | `key D dorian` |
| `tempo` | the top of a piece | 27 | 27 | `tempo 74` |
| `play` | the top of a piece | 25 | 25 | `play alone join full full\|air join` |
| `loop` | the top of a piece | 22 | 22 | `loop join` |
| `album` | the top of a piece | 13 | 13 | `album blazing-rides-album.txt` |
| `level` | the top of a piece | 9 | 9 | `level 0.6` |
| `air` | the top of a piece | 8 | 8 | `air 0.1` |
| `loose` | the top of a piece | 5 | 2 | `loose kick 0.06` |
| `wind-profile` | the top of a piece | 5 | 5 | `wind-profile whistle` |
| `uneven` | the top of a piece | 4 | 4 | `uneven 0.12` |
| `tuning` | the top of a piece | 3 | 3 | `tuning pythagorean` |
| `late` | the top of a piece | 2 | 1 | `late snare 0.14` |
| `swing` | the top of a piece | 1 | 1 | `swing 0.2` |
| `bars` | a section | 115 | 27 | `bars 8` |
| `echo` | a section | 79 | 20 | `echo 3` |
| `wind` | a section | 64 | 21 | `wind 0.12` |
| `parts` | a section | 53 | 9 | `parts` |
| `drone` | a section | 34 | 7 | `drone 0.4` |
| `like` | a section | 19 | 6 | `like ground` |
| `arp.octave` | a section | 8 | 3 | `arp.octave 1` |
| `tempo` | a section | 6 | 2 | `tempo 98` |
| `arp.vary` | a section | 4 | 3 | `arp.vary 0.15` |
| `band` | a section | 4 | 1 | `band keys` |
| `higher` | a section | 2 | 1 | `higher 2` |
| `arp.turn` | a section | 1 | 1 | `arp.turn 0.3` |
| `wind` | a section, moving | 41 | 18 | `wind 0.8 > 0.15` |
| `strings.level` | a section, moving | 25 | 16 | `strings.level 0.3 > 1.1` |
| `sequence.cutoff` | a section, moving | 24 | 8 | `sequence.cutoff 700 > 1300 > 700` |
| `lead.cutoff` | a section, moving | 15 | 8 | `lead.cutoff 1200 > 1900 > 1500` |
| `lead.reverb` | a section, moving | 13 | 7 | `lead.reverb 2 > 2` |
| `lead.strike` | a section, moving | 12 | 4 | `lead.strike 0.7 > 0.7` |
| `sequence.level` | a section, moving | 12 | 7 | `sequence.level 0 > 0 > 0.25 > 0.7` |
| `strings.tone` | a section, moving | 12 | 8 | `strings.tone 1400 > 2500` |
| `sequence.strike` | a section, moving | 8 | 3 | `sequence.strike 0.5 > 0.9` |
| `lead.level` | a section, moving | 7 | 4 | `lead.level 1.2 > 1.2` |
| `lead2.level` | a section, moving | 7 | 6 | `lead2.level 0.5 > 0.5` |
| `lead.swell` | a section, moving | 4 | 4 | `lead.swell 0.6 > 0.6` |
| `lead.vibrato` | a section, moving | 4 | 4 | `lead.vibrato 0.011 > 0.011` |
| `lead.vibrato_delay` | a section, moving | 4 | 4 | `lead.vibrato_delay 1 > 1` |
| `lead.still` | a section, moving | 3 | 3 | `lead.still 1 > 1` |
| `lead2.reverb` | a section, moving | 3 | 3 | `lead2.reverb 2 > 2` |
| `arp.fill` | a section, moving | 2 | 1 | `arp.fill 0.2 > 0.5 > 1` |
| `lead.chorus` | a section, moving | 2 | 1 | `lead.chorus 0 > 0.7` |
| `lead.vibrato_rate` | a section, moving | 2 | 2 | `lead.vibrato_rate 4.9 > 4.9` |
| `sequence.depth` | a section, moving | 2 | 2 | `sequence.depth 0.4 > 0.6 > 0.4` |
| `sequence.echo` | a section, moving | 2 | 1 | `sequence.echo 0 > 1` |
| `sequence.width` | a section, moving | 2 | 2 | `sequence.width 0.5 > 0.3 > 0.5` |
| `sequence2.strike` | a section, moving | 2 | 2 | `sequence2.strike 0.8 > 0.4` |
| `bass.level` | a section, moving | 1 | 1 | `bass.level 0 > 1 > 1` |
| `drums.level` | a section, moving | 1 | 1 | `drums.level 0.3 > 0.3` |
| `lead.closing` | a section, moving | 1 | 1 | `lead.closing 4 > 4` |
| `lead.depth` | a section, moving | 1 | 1 | `lead.depth 0 > 0.35` |
| `lead.detune` | a section, moving | 1 | 1 | `lead.detune 14 > 14` |
| `lead.echo` | a section, moving | 1 | 1 | `lead.echo 0 > 1.5` |
| `lead.glide` | a section, moving | 1 | 1 | `lead.glide 0.4 > 0.4` |
| `lead.rising` | a section, moving | 1 | 1 | `lead.rising 3 > 3` |
| `lead.voices` | a section, moving | 1 | 1 | `lead.voices 5 > 5` |
| `lead2.still` | a section, moving | 1 | 1 | `lead2.still 1 > 1` |
| `pad.level` | a section, moving | 1 | 1 | `pad.level 0.6 > 0.3` |
| `pad.scan` | a section, moving | 1 | 1 | `pad.scan 0.1 > 0.3` |
| `sequence.rate` | a section, moving | 1 | 1 | `sequence.rate 0.04 > 0.1 > 0.3` |
| `bars` | a lot | 7 | 6 | `bars 8` |
| `echo` | a lot | 2 | 2 | `echo 6` |
| `wind` | a lot | 2 | 2 | `wind 0.1` |
| `hold` | a part of loops | 45 | 11 | `hold 5 8` |
| `level` | a part of loops | 45 | 11 | `level 0.1` |
| `loop` | a part of loops | 45 | 11 | `loop 19 27` |
| `loops` | a part of loops | 45 | 11 | `loops 2` |
| `register` | a part of loops | 45 | 11 | `register G4 G5` |
| `release` | a part of loops | 45 | 11 | `release 1 1.5` |
| `instrument` | a part of loops | 41 | 10 | `instrument sampled tubular-bells or bowl` |
| `shyness` | a part of loops | 33 | 10 | `shyness 0.1` |
| `attack` | a part of loops | 17 | 6 | `attack 0.9 1.8` |
| `contour` | a part of loops | 16 | 9 | `contour wander` |
| `figure` | a part of loops | 16 | 9 | `figure phrase 3 4` |
| `spacing` | a part of loops | 16 | 9 | `spacing 1.6 3` |
| `brightness` | a part of loops | 8 | 5 | `brightness 0.7` |
| `grid` | a part of loops | 5 | 5 | `grid 16` |
| `notes` | a part of loops | 4 | 4 | `notes colour` |
| `vibrato` | a part of loops | 2 | 2 | `vibrato 7` |
| `breath` | a part of loops | 1 | 1 | `breath 0.5` |
| `cutoff` | a machine's sound | 60 | 23 | `cutoff 1100` |
| `level` | a machine's sound | 60 | 25 | `level 0.5` |
| `wave` | a machine's sound | 32 | 17 | `wave saw` |
| `opening` | a machine's sound | 30 | 19 | `opening 1.8` |
| `closing` | a machine's sound | 26 | 18 | `closing 0.8` |
| `detune` | a machine's sound | 26 | 18 | `detune 0` |
| `release` | a machine's sound | 21 | 16 | `release 0.3` |
| `sub` | a machine's sound | 18 | 18 | `sub 0.4` |
| `attack` | a machine's sound | 15 | 12 | `attack 0.04` |
| `resonance` | a machine's sound | 13 | 12 | `resonance 2` |
| `reverb` | a machine's sound | 13 | 5 | `reverb 1.3` |
| `rising` | a machine's sound | 12 | 10 | `rising 0.07` |
| `vibrato` | a machine's sound | 12 | 12 | `vibrato 0` |
| `instrument` | a machine's sound | 11 | 6 | `instrument sampled trumpet` |
| `still` | a machine's sound | 9 | 6 | `still 1` |
| `phaser` | a machine's sound | 8 | 8 | `phaser 0.09` |
| `strike` | a machine's sound | 8 | 3 | `strike 1` |
| `tone` | a machine's sound | 8 | 8 | `tone 1800` |
| `echo` | a machine's sound | 7 | 5 | `echo 0.3` |
| `glide` | a machine's sound | 7 | 7 | `glide 0.1` |
| `kit` | a machine's sound | 7 | 7 | `kit deep` |
| `depth` | a machine's sound | 6 | 4 | `depth 0.4` |
| `lfo` | a machine's sound | 6 | 4 | `lfo scan` |
| `rate` | a machine's sound | 6 | 4 | `rate 0.05` |
| `vowel` | a machine's sound | 6 | 6 | `vowel a` |
| `width` | a machine's sound | 5 | 5 | `width 0.3` |
| `drive` | a machine's sound | 4 | 2 | `drive 0.3` |
| `interval` | a machine's sound | 4 | 4 | `interval 12` |
| `voices` | a machine's sound | 4 | 4 | `voices 3` |
| `length` | a machine's sound | 3 | 2 | `length 0.97` |
| `noise` | a machine's sound | 3 | 3 | `noise 0.12` |
| `pwm` | a machine's sound | 3 | 3 | `pwm 0.25` |
| `swell` | a machine's sound | 3 | 3 | `swell 0.5` |
| `vibrato_delay` | a machine's sound | 3 | 3 | `vibrato_delay 0.9` |
| `scan` | a machine's sound | 2 | 2 | `scan 0.35` |
| `table` | a machine's sound | 2 | 2 | `table drawbars` |
| `track` | a machine's sound | 2 | 1 | `track 0.8` |
| `travel` | a machine's sound | 2 | 2 | `travel 0.3` |
| `chorus` | a machine's sound | 1 | 1 | `chorus 0.8` |
| `filter` | a machine's sound | 1 | 1 | `filter band` |
| `pump` | a machine's sound | 1 | 1 | `pump 0.3` |
| `layer` | the drone | 32 | 9 | `layer -12 2 0.07` |
| `instrument` | the drone | 5 | 5 | `instrument strings` |
| `phrase` | the lofi block | 1 | 1 | `phrase 8 cut` |

Ten words are written at more than one place: `attack`, `bars`, `echo`,
`instrument`, `level`, `loop`, `release`, `tempo`, `vibrato` and `wind`.
Two words of a block are a setting as well, `drone` in a section and
`notes` in a part of loops.

The 169 sketches beside this file that are pieces write 62 rows more, and
the two scripts read them all without a change: `shimmer` at the top of a
piece, twenty settings of a sound and two of the lofi block, `arp.octave`
and `like` in a lot, and 37 settings that move where the shipped pieces
only set them or do not have them, a `tempo`, `dull` and `thin` among
them.
