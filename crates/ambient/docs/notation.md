# The piece notation — format 1

A *piece* is music written down note by note, in a plain text file, and
played back exactly by the engine on modelled synthesisers of the 1970s kind.
This document is the whole of the format: it is meant to be enough for a
person, or a language model given this text as its brief, to write a piece
that the engine accepts.

There are two other kinds of piece, which have no written notes at all:
see [Generated pieces](#generated-pieces) for loops in the manner of ambient
music, and [A groove](#a-groove-the-lofi-style) for a lofi band.

Version française : [`notation.fr.md`](notation.fr.md).

The [reading transport](reading.md) takes scene, style, intensity, seed,
silence and cue commands outside the format. They add no notation keywords
and do not alter how existing pieces are played. The [Android bridge][android]
accepts those same reading commands.

[android]: ../../android-bridge/README.md

- [Playing a piece](#playing-a-piece)
- [A first piece](#a-first-piece)
- [The file](#the-file)
- [Time](#time)
- [Notes](#notes)
- [Sections](#sections)
- [Tracks](#tracks)
- [The arpeggiator](#the-arpeggiator)
- [A piece that does not repeat](#a-piece-that-does-not-repeat)
- [Motifs](#motifs)
- [Sounds](#sounds)
- [Curves](#curves)
- [Generated pieces](#generated-pieces)
- [A groove: the lofi style](#a-groove-the-lofi-style)
- [How it is played](#how-it-is-played)
- [Limits](#limits)
- [Errors](#errors)
- [What the format cannot do yet](#what-the-format-cannot-do-yet)

## Playing a piece

Stage the [pinned music catalog][catalog] before playing its examples.

[catalog]: ../../../README.md#music-catalog

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece target/ambient/score-pack/pieces/nebula-1.txt
```

The player reads the file again every time it is saved, without a break in
the sound: change a note or a setting, save, and listen. It keeps its place in
the piece. If the new text is wrong, it shows the error and carries on with
the last version that was right.

To work on one place or one sound of a piece rather than hear it through,
type a line while it plays, or start the player with the flag of the same
name:

| Typed | Flag | What it does |
| --- | --- | --- |
| `from theme` | `--from theme` | Goes to a section at once: its first step is the next one played |
| `from 1:35` | `--from 1:35` | Goes to a time: the piece exactly as it is then, which takes a moment to work out, about a second for every half minute gone over |
| `loop`, `loop theme`, `loop off` | `--loop theme` | Plays the section the music is in again and again; goes to a section and stays there; moves on. Going to a time moves on too |
| `solo lead bass` | `--solo lead,bass` | Leaves those sounds alone |
| `mute drums` | `--mute drums` | Takes a sound out of what is heard |
| `all` | | Brings every sound back |
| `where` | | Says where the music is: the time, the section and the bar |

A sound is a machine (`strings`, `pad`, `sequence`, `sequence2`, `bass`,
`lead`, `lead2`, `drums`, `wind`), a line the piece declares or a
generated part by its name, `drone`, a player of the lofi band or
`place`; `solo` by itself lists those of the piece. The band's players are `keys`, its piano, which plays the chords
and the melody, `bass`, and `drums` with the hats; `band` is the three.
`bass` and `drums` are the bass and the drums whoever plays them, the
band or a machine. The drums go together, all six of them, and the
arpeggiator is the `sequence`. A player of the band is left out before
the tape: one heard alone is on a tape of its own, and the hiss and the
crackle stay as long as one of them is heard. A sound left out plays on unheard, and its echo and its share of the
reverberation go with it: let back in, it is where it would have been.

With `--loop`, a section goes round while its file is changed and saved,
which is how one is written. This `loop` is the player's and lasts as long
as it is asked for; the `loop` line of a piece says where the piece
returns to after its last section.

`--example render` with the same `--piece FILE` writes a WAV file instead,
and takes `--from TIME`, `--solo` and `--mute` as well: a passage, or one
sound of a piece, in a file of its own. `--stems FOLDER` writes every
sound of the piece at once, each to a file of its own in that folder, made
so that the files laid one over the other are the piece. In code, `Piece::parse(text)` reads
a piece, `AmbientEngine::with_piece` plays it, and `replace_piece` swaps
another in while it plays; `start_from`, `go_to`, `stay` and `set_heard`
are what the lines above call.

## A first piece

The smallest piece is one section holding one chord:

```piece
format 1
tempo 90

[only]
bars 2
strings: [c3 g3 e4]:32
```

It plays two bars of a C major chord on the strings, again and again.

## The file

Save a new score as `my-piece.tlscore` in your text editor. This plain
UTF-8 `format 1` file opens from Finder or Files in the installed player.
The suffix changes neither the notation nor the music, and the player
waits for Play. Existing `.tlambient` and score `.txt` files still open
manually.
The desktop player's Open dialog and the command-line tools accept any
suffix. Keep shipped filenames and album references unchanged. Renaming
or moving a score separates it from the desktop player's listening notes.
Playlists, companion albums, styles, bank recipes and note recovery files
keep `.txt`.

Finder and external iPhone opens limit how much the notation can expand.
If a score is too complex, the error points to where to simplify or split
it. Desktop **Open…** and command-line parsing keep their existing limits.

Use your text editor's **Open** or **Open With** to edit scores.
Optionally map `*.tlscore` and `*.tlambient` to plain text in your editor's
project settings. For example, merge this entry into a VS Code workspace's
`files.associations` setting (not into global settings for `.tla`, which
is also used by TLA+):

```json
"files.associations": {
  "*.tlscore": "plaintext",
  "*.tlambient": "plaintext"
}
```

The player does not create or save scores.

A piece is read line by line. Each line is one of:

| Line | Meaning |
| --- | --- |
| `# text` | A comment. A `#` also starts a comment in the middle of a line, when it begins a word |
| `format 1` | The version of this notation. Write it first |
| `title Some words` | The piece's title |
| `tempo 96` | Beats per minute for every section that does not give its own |
| `level 1.2` | How loud the piece is as a whole, from 0.25 to 4; 1 is as written. For pieces heard one after another, so that a quiet one is not lost beside a loud one. It comes before the limiter, which still keeps a piece turned up under the ceiling |
| `clip 4` | How many decibels of a peak are flattened instead of being answered by turning the whole mix down, from 0 to 9; 0, the default, flattens none. For a piece with drums that is turned up: without it the limiter turns everything down on each drum and lets go over half a second, and the music is heard to dip on every beat. A peak flattened for the few milliseconds it lasts is not heard as distortion; 3 or 4 are enough for most pieces, and past 6 the drums themselves begin to sound crushed. A piece with it is as loud at its peaks as one without |
| `wind-profile breeze` | One wind colour for a piece with sections: `classic` (the default), `breeze`, `gusts` or `whistle`. Write it once in the header, before any block |
| `air 0.3` | How much of the bed of air is laid under the piece, from 0, none, to 1, the default. The air is a faint noise between 400 Hz and 8 kHz that keeps held tones from sounding too clean. Under soft, dark instruments, sampled ones above all, nothing else is up there and it is heard as hiss: turn it down |
| `rise 0` | How many seconds the piece takes to rise from silence as it starts, from 0 to 30; 4 is the default. Music that drifts in wants the default. A piece whose first note is struck, a piano alone or a drum, wants `rise 0`: it then starts at once, and its first note is as loud as the next. It is only the start of the piece: a section asked for by name already comes in at once |
| `shimmer 0.5` | How much of the reverberation's tail climbs an octave and goes round again, from 0 to 1; 0, the default, is none. A tail then brightens as it dies instead of darkening: the glow over a slow chord. What is under 250 Hz does not climb. It is for the whole piece, and best under few, slow notes: over a busy passage it is a haze |
| `walls 1` | How much of the room's first echoes is heard, those of the walls nearest the sound, from 0 to 2; 0, the default, is none. The reverberation answers a sound a tenth of a second after it, with nothing before: a long tail behind an instrument that stands nowhere. The walls answer in between, and the instrument is then heard standing in the room, a few steps back. Every sound has them by its share of the `reverb`. It is for the whole piece |
| `room even` | Which room the reverberation is: `deep`, the default, or `even`. The usual room gives a held note back by what its pitch finds there, from 6 to 24 dB louder than it was sent, semitone by semitone: one long note of a pad can stand far out of a piece for as long as it lasts, and which note it is changes with the seed. The even room gives every held note back alike, within 3 dB, with a tail as long and, on the whole, as loud. Its tail is not made the same way and starts at once instead of a tenth of a second late: it is another room, to choose by ear. It is for the whole piece |
| `dip 0` | How much the piece keeps of the dip the engine cuts in the low middle of the mix, about 5 dB around 450 Hz: from 0, none, to 1, all of it. Sustained synthesisers pile up there, and the dip is what lets the bass sound deep under them; left unsaid, a piece has all of it, and a piece with a band none, its recorded piano living there. Recorded instruments, cellos, a string section, have their body there too: a piece written for them may ask for less |
| `key a minor` | The key, for a piece with generated parts or a band: see [Generated pieces](#generated-pieces) |
| `album file.txt` | The file this piece shares its motifs and its sounds with, beside it: see [An album](#an-album) |
| `tuning just d` | Where the twelve notes sit, and the note that is built on. Without it, the keyboard's equal steps: see [Tuning](#tuning) |
| `swing 0.2` | How late every second sixteenth falls, as a share of a step: see [A groove](#a-groove-the-lofi-style) |
| `late snare 0.12` | How late every note of one track falls, as a share of a step: a player who drags. One line a track: see [A groove](#a-groove-the-lofi-style) |
| `loose 0.05` | How much later still a note may fall, by chance, as a share of a step: hands, not a machine. For every track, or for the one named, as in `loose hat 0.1` |
| `uneven 0.15` | By what share of its written strength a note may be struck harder or softer, by chance: a hand, which never strikes twice alike. For every track, or for the one named, as in `uneven hat 0.3` |
| `play a b*2 c|d` | The order the sections are played in. Without it, each is played once, as written |
| `loop name` | The section to return to after the last one. Without it, the piece returns to its first section |
| `repeat no` | The piece ends after its last section, and what rings dies away: see [A long piece](#a-long-piece). `repeat yes` is what a piece does unless told |
| `[name]` | Starts a section |
| `[sound machine]` | Starts the settings of a machine |
| `[motif name]` | Starts a motif, a figure named to be played again: see [Motifs](#motifs) |
| `[backing name]` | Starts a backing, a section written to be taken and never played: see [Taking from another section](#taking-from-another-section) |
| `[part name]`, `[drone]` | Start a generated part, and the drone: see [Generated pieces](#generated-pieces) |
| `[lofi]`, `[lofi chords]`, … | Start a block of a groove's rules: see [A groove](#a-groove-the-lofi-style) |
| `key value` | A setting of the section or sound just started |
| `track: …` | A track of the section just started |
| `machine.setting: a > b` | A curve: a setting that moves during the section just started |

Blank lines are ignored. Keywords and track names are lower case. `format`,
`title`, `tempo`, `swing`, `late`, `loose`, `uneven`, `key`, `tuning`,
`play` and `loop` must come before the first section.
A piece needs at least one section, or one part, or a groove.

A file without a `format` line is read as format 1. A file that names
another format is refused, so always write the line: it is what will let a
later engine tell an old piece from a new one.

## Time

Time is counted in **steps**. A step is a sixteenth note, a **bar** has
sixteen steps, and a beat has four. The music is in four-four.

A duration is written after a colon: `a4:4` lasts four steps, a quarter
note. Without a colon a note lasts one step.

| Written | Lasts |
| --- | --- |
| `a4` or `a4:1` | A sixteenth note |
| `a4:2` | An eighth note |
| `a4:4` | A quarter note |
| `a4:8` | A half note |
| `a4:16` | A bar |
| `a4:32` | Two bars |

A rest is `-`, with a duration like a note: `-:4` is a quarter-note rest.

**Shorter than a step, and three to a beat.** A duration may be a part of
a step, written as a fraction: `a4:1/2` lasts half a step, a thirty-second
note, and `a4:4/3` a third of four steps, so that three of them fill a
beat: a triplet. A step is cut in 2, 3, 4, 6 or 12.

| Written | Lasts |
| --- | --- |
| `a4:1/2` | A thirty-second note: two to a step |
| `a4:1/4` | A sixty-fourth note |
| `a4:3/2` | A dotted sixteenth |
| `a4:4/3` | A triplet eighth: three to a beat |
| `a4:2/3` | A triplet sixteenth: six to a beat |
| `a4:8/3` | A triplet quarter: three to a half bar |

```text
sequence2: a2:1/2 a2:1/2 a2:1/2 a2:1/2 a2:2! a2:12 | a2:4/3 a2:4/3 a2:4/3 a2:12 |
```

A rest may be a part of a step as well, `-:1/2`, and a bar must still add
up to sixteen. The step stays what it is, a sixteenth note: an `echo`, a
`swing`, a drum grid and everything else that is counted in steps are not
changed by what a line writes shorter. A run of short notes on one pitch,
a roll, is written once as a motif and played `faster`: see
[Motifs](#motifs).

A bar line `|` is optional and it is checked: everything written before it
on that track must fill whole bars, or the piece is refused. Use bar lines:
they catch most mistakes of counting.

## Notes

A note is a letter from `a` to `g`, an optional `#` (sharp) or `b` (flat),
and an octave number. `c4` is middle C and `a4` is 440 Hz. Letters may be
upper or lower case.

| Written | Note |
| --- | --- |
| `c4` | Middle C |
| `f#3` | F sharp below middle C |
| `bb3` | B flat below middle C |
| `b3` | B natural below middle C |
| `a1` | A low bass note, 55 Hz |

A note may carry marks:

| Mark | Where | Meaning |
| --- | --- | --- |
| `!` | After the note and its duration: `a4:4!` | Accented |
| `?` | After the note and its duration: `a4:4?` | Soft |
| `~` | Before the note: `~a4:4` | The pitch slides into this note from the one before |

There are three strengths in all: soft, normal and accented. A slide and a
strength go together: `~a4:4!`.

A slide takes `glide` seconds, a setting of the sound (see
[Sounds](#sounds)). It needs a note to start from: after a rest, or on the
first note of a line, `~` has no effect. Use it sparingly, as a player would:
on a leap, or into the note a phrase comes to rest on. `~` may not stand
before a rest or a chord.

### Tuning

A keyboard cuts the octave into twelve equal steps. No interval in it but
the octave is a simple ratio, so every chord beats a little: its major
third is fourteen cents wider than the 5 to 4 that two voices settle on by
ear. A `tuning` line puts the twelve notes on ratios instead. The chords
near the note the tuning is built on then stand still, and those further
away pay for it: a fifth there may be narrow enough to be sour. It is
heard most in slow, held music under a still sound, and least under a wide
`detune`, which hides it.

```piece
format 1
tempo 60
tuning just d

[only]
bars 4
pad: [d3 a3 d4 f#4]:64
```

| Written | The twelve notes | It gives |
| --- | --- | --- |
| `equal` | the keyboard's equal steps: the default | every chord the same, in any key |
| `just` | thirds of 5 to 4 and fifths of 3 to 2 | chords at rest on the first, fourth and fifth degrees, in major and in minor; the fifths above the second degree and the minor seventh are a fifth of a semitone narrow |
| `pythagorean` | fifths of 3 to 2 and nothing else | open fifths and fourths at rest everywhere but one; thirds wider and harder than the keyboard's |
| `septimal` | `just`, with a minor third of 7 to 6 and a minor seventh of 7 to 4 | a minor seventh chord that is one harmonic series: both notes a third of a semitone low, strange and still |

The note after the name is the one the tuning is built on, without an
octave. It may be left out in a piece that has a `key`, whose tonic it then
is. That note stays where the keyboard has it, so a piece is at the same
pitch with a tuning as without: only the notes around it move.

The synthesisers, the strings, the pad, the struck instruments, the
generated parts and the drone, and the band's piano and bass all follow
it. A sampled instrument does not: a bank plays its notes where it
recorded them, and what stands in for it without a bank stays on the
keyboard too, so that a piece is in one tuning with a bank and without.
Nor does the `piano`: its strings are where they were measured. A tuning
saved into a file that is playing is taken up by the next note of the
machines and the band; loops keep the one they were cast in until the
piece is started again.

## Sections

A piece is a list of sections, played in the order they are written. After
the last one it returns to the section named by `loop`, and so never ends,
unless it says `repeat no`.
Sections before the loop point are heard once: use them for an introduction.

```piece
format 1
title Two sections
tempo 96
loop main

[sound lead]
glide 0.1
vibrato 0.008

[intro]
bars 4
wind 0.9
strings: [e3 b3 e4 g4]:64

[main]
bars 4
wind 0.2
strings: [e3 b3 e4 g4]:32 [c3 g3 c4 e4]:32
lead: b4:8 e5:4 d5:4 | b4:12 -:4 | c5:8 e5:4! ~g5:4 | e5:16? |
```

A section's name is free, without brackets, and must be unique. It may not
start with the word `sound`, `motif`, `part` or `lofi`, nor be `drone`. Its settings are:

| Setting | Meaning | Range | If absent |
| --- | --- | --- | --- |
| `bars 8` | The section's length. Required | 1 to 4096 | refused |
| `minutes 9` | The section's length in minutes, in place of `bars`: it is rounded to a whole number of bars at the section's tempo, which must then hold still. See [A long piece](#a-long-piece) | 0.05 to 600, and 4096 bars at most | its `bars` |
| `tempo 110` | Beats per minute for this section | 20 to 300 | the piece's `tempo`, or 100 |
| `tempo: 104 > 80` | The tempo moves through the section, slowing or quickening: see [A tempo that moves](#a-tempo-that-moves) | 20 to 300 | the tempo holds still |
| `wind 0.6` | Level of the wind. `wind: 0.9 > 0.2` makes it move: see [Curves](#curves) | 0 to 1 | 0 |
| `echo 3` | Time of the tape echo, in steps | 0.25 to 16 | 3 |
| `higher 2` | The section sounds that many semitones above where it is written, and with `lower 7` that many below: see [Another key for a passage](#another-key-for-a-passage) | 1 to 24 | where it is written |
| `key a minor` | The key what the engine makes up is in here, the loops, the drone and the band: see [A long piece](#a-long-piece). The note alone, `key a`, holds the tonic and lets the mode drift. It comes before the section's tracks | a note and a scale, or a note | the key of the piece |
| `atmosphere cave` | The mood the section is entered in: `neutral`, `noir`, `thriller`, `scifi`, `forest`, `cave`, `fireside`, `tavern` or `action` | | as it was |
| `intensity 0.7` | How dark it leans, set as the section is entered. `intensity: 0.3 > 0.8` makes it move | 0 to 1 | as it was |
| `density 0.4` | How full it is, set as the section is entered. `density: 0.2 > 0.7` makes it move | 0 to 1 | as it was |

`tavern` puts a low fire under moving filtered air, with no recorded
voices. `action` darkens the modes and fills out the background. Its own
rhythm is added only to generated ambient. Choose `folk` or `pulse`
without a score: via `Style` in Rust, `--style` in the tools or `style` in
a playlist. They are not new score blocks and do not change format 1.

The header chooses the colour, not the level. `classic`, or no
`wind-profile` line, keeps the original sweeping wind exactly. `breeze` is
broad, bright and steady; `gusts` is lower, with uneven surges and lulls;
`whistle` is a narrow drifting resonance in noise, not a tuned note.
The bed of air and the place sounds are separate and do not change.

A profile cannot be repeated, written inside a block, or used in a piece
without sections. Section levels and curves still control the same wind,
including its solo, mute, placement and reverberation. Saving a changed
profile in a player that already reloads the piece blends to it over a
quarter of a second, without restarting the piece. Curve points do not
restart that blend.

Three matched passages in `sketches/wind-breeze.txt`,
`wind-gusts.txt` and `wind-whistle.txt` differ only in their profile.
Compare them in the mix, then add `--solo wind` to hear the wind alone:

```bash
cargo run -p traceline-score --release --features playback \
    --example play -- \
    --piece target/ambient/score-pack/sketches/wind-breeze.txt
```

The wind rises or falls to its new level over about five seconds when a
section starts. An echo of 3 steps, a dotted eighth note, is the classic
setting; 6 is slower and more spacious.

### Taking from another section

Sections of one piece often share their backing: the same chords, the same
bass, the same drums, under a melody that changes. A section says so
rather than writing them again.

`like` takes a whole section, and what the section then writes changes
what was taken:

```text
[dawn]
bars 8
strings: [a2 e3 a3]:64 [f2 c3 f3]:64
bass: a1:64 f1:64
kick: x... .... x... ....

[day]
like dawn
lead: a4:16 c5:16 e5:32 | f5:32 e5:32
bass: a1:32 a1:32 f1:32 f1:32
```

`[day]` has dawn's length, its strings and its kick; its bass is its own,
and it adds a lead.

| Written | What it does |
| --- | --- |
| `like dawn` | The section starts as a copy of `dawn`: its length, its tempo, its wind and echo, its tracks, its curves and its arpeggiator's settings. It is the first line of the section |
| `like dawn without kick hat` | The same, leaving out the tracks named |
| a track or a curve written after it | Replaces the one taken, whole. A track taken is never added to |
| `bass: as dawn` | This one track is the bass of `dawn`, with its `or:` versions. The line comes first for that track; lines after it add to the track, as usual |

A section takes only from what is written **above** it in the file. A
taken track must still fit the section: a 4-bar bass taken into a 2-bar
section is refused, and in a longer section it repeats.

A motif played `varied` is varied again where it is taken: the two
sections do not make the same choices.

**A backing** is a section that is never played, written to be taken:

```text
[backing floor]
bars 8
strings: [a2 e3 a3]:64 [f2 c3 f3]:64
kick: x... .... x... ....
```

It holds whatever a section holds, is taken with `like floor` or
`kick: as floor`, and cannot be named in a `play` line. A backing and a
section cannot share a name. An [album](#an-album) may hold backings, which
is how the parts of an album share their chords and their drums.

### Another key for a passage

A section may sound higher or lower than it is written. `higher 2` moves
everything it plays two semitones up, a tone, and `lower 7` seven down, a
fifth. With `like`, a theme is lifted the last time it comes round in two
lines:

```text
[last]
like theme
higher 2
```

Every pitch of the section is moved: its notes and its motifs, its chords,
its bass, and the chords its arpeggiator reads. The drums are not, and the
mode is not: a section in D minor moved two semitones up is in E minor.
The number counts semitones, from 1 to 24, and a section says it once.

| Written | Where the section sounds |
| --- | --- |
| `higher 2` | A tone above where it is written |
| `lower 7` | A fifth below |
| `like dawn`, when `dawn` says `higher 2` | Where `dawn` sounds: a section taken with `like` comes with how far it is moved |
| `like dawn` then `higher 3` | Three semitones above where `dawn` sounds, five above where it is written |
| `like dawn` then `lower 2` | Where `dawn` is written |
| `bass: as dawn` | As `dawn` writes its bass: one track taken alone is not moved with the section it comes from, and the section that takes it says where it sounds |

The line comes anywhere in its section after `like`: what is written
before it and what is written after it are moved alike. A backing may be
moved, and every section like it starts from there.

A note moved outside the range c0 to c9 is refused. So is a moved section
that would leave behind what the engine makes up as it plays, which stays
in the key of the piece: with
[parts](#loops-beside-written-sections), a drone or a
[band](#a-band-under-written-sections), the section says `parts none`,
`drone 0` or `band none`. A `tuning` stays built on the note it names.

## Tracks

A track is a name, a colon, and what it plays. Thirteen tracks are played
as they are written:

| Track | Plays | Written as |
| --- | --- | --- |
| `strings` | Chords, on the string ensemble | Chords |
| `pad` | Chords, on a synthesiser of its own | Chords, or notes |
| `sequence` | A plucked synthesiser, with echo | Notes |
| `bass` | A bass synthesiser | Notes |
| `lead` | A singing synthesiser, with echo | Notes |
| `sequence2` | A second sequence, across from the first | Notes |
| `lead2` | A second lead, across from the first | Notes |
| `kick` | The rhythm box's bass drum | A grid |
| `snare` | Its snare | A grid |
| `hat` | Its hi-hat | A grid |
| `clap` | Its clap | A grid |
| `open` | Its hi-hat struck open, until the `hat` closes it | A grid |
| `crash` | Its cymbal | A grid |

A piece may declare more lines of notes, each under a name of its own:
see [Lines of the piece's own](#lines-of-the-pieces-own).

Two more are for the [arpeggiator](#the-arpeggiator), which works out its
notes from them: `arp`, its motif, and `chords`, a harmony for it to read.
And one holds no note: `pedal`, the pedal of whatever has one, written in
spans: see [The pedal](#the-pedal).

Three rules hold for every track:

- **A short track repeats.** A track shorter than its section starts again
  from its beginning until the section ends. A one-bar sequence is written
  once. If it does not divide the section evenly, its last repeat is cut.
- **A long track is refused.** A track may not be longer than its section.
- **A track may continue on several lines.** Writing `lead:` again in the
  same section adds to the same track; it does not start a second one.

### Notes: `sequence`, `bass`, `lead`

Notes and rests, one after another. Each of these machines plays one note at
a time. A line that is given an instrument may write chords as well: see
[Chords on a line](#chords-on-a-line).

`sequence2` and `lead2` are a second sequence and a second lead, written
the same way, with motifs and slides as the first have them. They are for
two lines of a kind: a figure split between two sequences, a lead that
answers another, a line a third below the melody.

```text
lead:  a4:8 c5:8 | -:16 |
lead2: -:16 | e5:8 c5:8 |
```

Each second stands across from its first, the second lead to the left and
the second sequence to the right, so that two lines can be told apart. It
is a synthesiser of its own: its notes do not cut the first's.

```text
sequence: d4:2! a4:2 d5:2 a4:2 f4:2 a4:2 d5:2 a4:2
lead: a4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |
```

### Lines of the piece's own

The tracks above are a fixed cast: two sequences, two leads, one bass. A
piece that needs another line declares it, under a name it chooses, in a
block of its own before its sections. It is then one more track, written
as notes:

```piece
format 1
tempo 100
key a minor

[line low]
like bass

[line weave]
like sequence
pan -0.6
cutoff 1400

[line hook]
pan 0.5
echo 0.6

[only]
bars 2
low: a1:8 a1:8 | f1:8 g1:8 |
weave: a3:2 c4:2 e4:2 a4:2 a3:2 c4:2 e4:2 a4:2 |
weave: f3:2 a3:2 c4:2 f4:2 g3:2 b3:2 d4:2 g4:2 |
hook: e5:6 d5:2 c5:8 | a4:8 b4:8 |
```

Three synthesisers, none of them one of the five, each in its place.

- **Its name** is one word of letters without accents, digits and
  dashes, 24 at most, that does not start with a digit and is not
  already a track, a machine or a sound of the engine's. A piece
  declares up to eight, and a section may write them all beside the
  thirteen tracks of the cast.
- **`like`** says which synthesiser the line is made as: `sequence`,
  `bass`, `lead` or `pad`, a lead if it is not said. It comes first in
  the block. The line starts from the usual settings of that machine,
  not from what the piece makes of it in a `[sound …]` block, has its
  length of note, and is as loud as it is with the same notes. A line
  `like pad` is a second pad: its chords swell in and die slowly, it
  gives way under the kick unless told, and it has the pad's `grind`,
  which drives its chord as one sound. It stands in one place, the one
  its `pan` says, where the pad spreads its notes over the two sides.
  For a second string machine, give a line `instrument ensemble`.
- **The rest of the block** is what a synthesiser's
  [`[sound …]` block](#sounds) takes: the filter, the wave, the
  envelopes, the slow oscillator, `drive`, `crush`, `downsample`, the
  chorus, a `cloud`, `level`, `echo`, `reverb`, `still`. Its `pan` is
  the middle, `0`, unless the block says where it stands. An
  `instrument` gives the line to an instrument, as it does
  [one of the five](#an-instrument-in-place-of-a-synthesiser): it is
  then out of the echo, and stands where the instrument puts it unless
  the block says a `pan`, which moves it to one side: what its two
  sides share goes there, and what sets them apart narrows on the way.
  Two lines on one instrument, one each side, are a part played twice,
  as a rhythm guitar is.
- **Its place in the mix** is set as a machine's is: `eq` and `eq_gain`
  are its equaliser, and `pump` is the share it takes of what the
  `pump` of `[sound drums]` asks. A line `like bass` takes all of it
  unless told, as the bass and the pad do, and the two others none. Both hold
  when an instrument plays the line. A `delay` gives it an echo of its
  own time, counted in steps as a machine's is, heard with the other
  echoes and shut with them.
- **A curve** moves any of them, written with the line's name:
  `hook.cutoff: 400 > 1600`. And the line is heard alone or left out by
  that name: `solo hook`.
- **It has a few notes to itself**, where a machine has one. A note
  rings on through its release under the next, and the line may write
  a [chord](#chords-on-a-line) of up to four notes; a fifth takes the
  place of the first. A line `like pad` has eight, so that a chord of
  six keeps a note each while the chord before dies away.
- **A slide**, `~`, carries the note before to the next, in the seconds
  its `glide` says: the one note travels, as a machine's does, and the
  others the line has ringing stay as they are. A line `like lead`
  glides unless told; the two others strike the note until given a
  `glide`.
- **For headphones** a line on a synthesiser of its own has a place
  around the listener, as a machine has: where its `pan` puts it, the
  middle straight ahead and `1` level with the right ear, and a curve
  on its `pan` carries it round. It is as loud there as between the two
  sides. A line `like pad` is heard from that one place too, where the
  pad is wide, and a line's cloud stays between the two sides. A line
  given an instrument is not placed, as
  [one of the five](#an-instrument-in-place-of-a-synthesiser) is not.
- **A recorded voice**, named by `spoken recording`, is one the line is
  [heard through](#a-line-through-a-recorded-voice) as one of the five
  is, by as much as its `vocoder` says, with its `bands`, its `follow`
  and its `consonants`. A line `like pad` then says its chords, which
  no machine can. A line given an instrument is not heard through one.

What such a line does not have yet: a `turn` is not told the steps, and
its slow oscillator keeps to its `rate`; and `late`, `loose` and
`uneven` cannot name it.

### Chords: `strings`

A chord is its notes between square brackets, then its duration. A chord
holds up to six notes.

```text
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
```

A rest `-` on the strings silences them. Without a rest, each chord is held
until the next one begins.

### Chords on a synthesiser: `pad`

The pad is written as the strings are, in chords of up to six notes, and
may also be given one note alone:

```text
pad: [a2 e3 a3 c4 e4]:32 [f2 c3 f3 a3 c4]:24 a4:8
```

It is not the strings with another sound. The strings are one machine with
one colour, a string ensemble. The pad is a synthesiser like the lead, set
in a `[sound pad]` block with every setting the lead has, and each note of
a chord is a whole synthesiser to itself: its own oscillators, its own
filter. A chord of four on a pad of three oscillators is twelve sawtooths
that never quite agree, which is what a pad is.

Three things differ from the strings:

- A chord sounds for its written length and is then let go. With a long
  `release` it dies away under the next chord, and for a moment both are
  heard. A rest is a rest: nothing is cut short by it.
- A note two chords share is struck again where it is, not doubled.
- The track may have several versions, with `or:`.

The pad sounds up to twelve notes at once, the dying ones included.

### Grids: `kick`, `snare`, `hat`

Six tracks are grids: these three, and `clap`, `open` and `crash`, which
come [after them](#three-more-drums-clap-open-crash). One character for
each step:

| Character | Meaning |
| --- | --- |
| `x` | A hit |
| `X` | An accented hit |
| `o` | A soft hit |
| `.` or `-` | Nothing |

Spaces and `|` are ignored in a grid, so group the steps as you like. Bar
lines are **not** checked in a grid: count sixteen characters to the bar.

```piece
format 1
title Pulse
tempo 110

[groove]
bars 4
echo 3
strings: [a2 e3 a3 c4]:32 [f2 c3 f3 a3]:32
sequence: a3 e4 a4 e4 c4 e4 a4 e4
bass: a1:8 a1:4 e2:4 | a1:8 a1:4 a2:4 | f1:8 f1:4 c2:4 | f1:8 f1:4 f2:4 |
kick:  x... .... x... ....
snare: .... x... .... x...
hat:   x.x. x.x. x.x. x.X.
```

**A roll, and three to a beat.** A group of characters between braces
takes the place of four of them, one beat, and its strokes share that beat
between them, however many they are. Three are three to a beat; eight are
a beat of strokes half a step long. A `.` in a group is a place left
silent, so a roll that ends a beat is written with the first places of
the beat empty:

```piece
format 1
title Fill
tempo 100

[turn]
bars 1
hat:   {xxx}{xxx}{xxx}{xxx}
snare: .... X... .... {x...xxxx}
kick:  x... ..x. x... ....
```

That hat plays three to a beat all through the bar, and the snare ends it
on a stroke and four more, twice as fast as the grid. A group holds 2, 3,
4, 6, 8, 12, 16, 24 or 48 places: what a beat divides into, a step being
cut in 2, 3, 4, 6 or 12. `X` and `o` mean in a group what they mean
outside one. A group is opened and closed on one line, and no bar line is
written inside it. Where a track drags, with `late` or `loose`, a stroke
shorter than a step is never as late as it is long: the next would take
its place.

**A roll that rises, or falls.** A `<` in a group makes the strokes after
it rise, evenly, from a soft one to an accented one; a `>` makes them
fall, from an accented one to a soft one. A roll that leads to a strong
beat rises to it; one that follows an accent falls away from it, as a
stick bounces; one written with neither is level, as a machine plays it.

```piece
format 1
title Swell
tempo 100

[turn]
bars 1
hat:   {>xxxxxx} x.x. x.x. x.x.
snare: .... X... .... {X...<xxxx}
kick:  x... ..x. x... ....
```

That hat opens the bar on six strokes that die away. The snare is struck
on its last beat as it is written, and the four strokes after the sign
climb to the next bar. From the sign on, a stroke takes its strength from
its place in the roll, whatever it is written: `x`, `X` and `o` are all a
stroke there, and a `.` is still silent, and is not counted. A group has
one sign at most, with two strokes or more after it. On the rhythm box a
harder stroke is louder and nothing else; on the recorded kit it is
another recording, and brighter as well.

### Three more drums: `clap`, `open`, `crash`

They are written as the three others are, grids with their groups.

- `clap` is hands that do not land together: a few bursts a hundredth of a
  second apart, then one tail. It doubles a snare, or takes its place.
- `open` is the hi-hat struck open. It rings until the `hat` is struck,
  which closes it at once: a hat is open or closed, not both. Write the
  open one on a half beat and the closed one after it, and the bar
  breathes.
- `crash` is a cymbal, struck once and left to ring for seconds. It opens
  a section. A cymbal that must ring for as long as it is written, play
  finer than a step or have a room of its own is the instrument
  `cymbal`, on a line of notes: see
  [Generated pieces](#generated-pieces).

```piece
format 1
title Three more
tempo 100

[turn]
bars 2
kick:  x... ..x. x... .... x... ..x. x... ....
snare: .... x... .... x... .... x... .... x...
clap:  .... x... .... x... .... x... .... x...
hat:   x.x. x.x. x.x. x... x.x. x.x. x.x. x...
open:  .... .... .... ..x. .... .... .... ..x.
crash: x... .... .... .... .... .... .... ....
```

These three are a rhythm box's. Each of the three boxes has its own,
long and low, cut short, or as usual; the recorded kit and the hand drum
have none, and a piece that asks one of them for a clap is given the
usual box's. They sit, drag and are struck unevenly as the others are,
with `late`, `loose` and `uneven`, and go where the drums go: into their
`drive`, their `crush`, their echo and their room, at their level.

## The arpeggiator

An arpeggio is a chord played one note at a time. Written out, it is the
same figure copied under every chord of the piece. The arpeggiator takes it
from two lines instead, the chords and the figure, and works out the notes:

```piece
format 1
title Arpeggio
tempo 96

[sound sequence]
cutoff 620
release 0.16

[only]
bars 8
echo 3
strings: [a2 e3 a3 c4]:32? [f2 c3 f3 a3]:32? [d3 a3 d4 f4]:32? [e3 b3 e4 g#4]:32?
arp: 1! 3 4 5 6 4 5 3 1 3 5 6 7 6 5 3
arp.octave 1
arp.vary 0.15
```

Here the whole arpeggio is the `arp` line. It plays on the same synthesiser
as the `sequence` track, so a section has one or the other, not both.

**The motif.** The `arp` line is written like a line of notes, with numbers
in place of note names. A number is a *rank* in the chord: 1 is its lowest
note, 2 the next note up, and so on. Past the top of the chord the ranks go
on into the next octave: over a chord of three different notes, 4 is the
lowest note an octave higher, and 7 the same two octaves higher. Everything
else is as for notes: `:2` for a duration, `-` for a rest, `!` and `?` for
strength, `~` for a slide, `|` for a checked bar line. A motif shorter than
its section repeats.

Notes doubled in a chord count once, and the chord is taken in close
position from its lowest note. Over `[a2 e3 a3 c4]` the ranks are a2, c3, e3,
then a3, c4, e4, and on upwards.

**The chords.** The arpeggiator reads the chords of the `strings` track: it
plays whatever chord the strings hold at that moment. To give it chords the
strings do not play, or to use it in a section without strings, write them
on a `chords` track. It is written like `strings`, makes no sound of its
own, and takes precedence over the strings for the arpeggiator. During a
rest in the chords the arpeggiator rests too.

**Its settings** are written in the section:

| Setting | Meaning | Range | If absent |
| --- | --- | --- | --- |
| `arp.octave 1` | How many octaves above its chords the arpeggiator plays. Negative is below | -3 to 4 | 0 |
| `arp.vary 0.15` | The chance, for each note, that it lands one rank above or below where it is written | 0 to 1 | 0 |
| `arp.turn 0.3` | The chance, each time the motif comes round, that it is turned: played upside down, or a rank higher or lower | 0 to 1 | 0 |
| `arp.fill 0.5` | The share of the motif that sounds; `arp.fill: 0.2 > 1` makes it travel through the section | 0 to 1 | 1 |

String chords are usually voiced low, so `arp.octave 1` is the common
setting.

With `arp.vary` above 0 the arpeggio no longer comes round the same twice,
which is what lets a short piece play for a long time without repeating.
Two things never vary, because they are what the ear holds on to: the first
note of the motif, and any note marked with `!`. A varied note is always
still a note of the chord. Which notes vary is decided by the seed the piece
is played with, so the same seed plays the same variations. Around 0.1 to
0.2 keeps the figure recognisable; much above 0.4 and it dissolves.

`arp.turn` changes the figure as a whole instead of one note. Each time the
motif comes round it may be played upside down, so that what climbed comes
down, or with every note a rank higher or lower, which moves it up or down
the chord. The first note and the accents stay where they are written, and
a section always opens on the motif as it is written.

`arp.fill` says how much of the motif sounds. At 1 it is whole. Lower, the
weakest notes are left out first: those between two half-beats, then those
between two beats, then those on a beat; the first note and the accents
always play. The order is fixed, so a motif that fills in grows from its
frame outwards and never flickers. Written as a curve, `arp.fill: 0.2 > 1`,
it travels through the section: a few notes at first, then the whole
figure, or the other way to thin out under a melody.

The sound of the arpeggiator is the `[sound sequence]` block, and a curve
such as `sequence.cutoff: 300 > 900` moves it as it would a written
sequence.

## A piece that does not repeat

A piece plays for ever, but written once it comes round the same every
time. Two things let it differ from one pass to the next: the order of its
sections, and several versions of a track. With the arpeggiator's
`arp.vary`, they are what makes a few lines of text last twenty minutes.

```piece
format 1
title Never twice
tempo 100
play intro main*2 main|rest
loop main

[intro]
bars 2
strings: [d3 a3 d4 f4]:32

[main]
bars 4
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
lead: a4:8 d5:8 | f5:12 -:4 |
or: d5:8 f5:8 | a5:12 -:4 |
or: -:16
kick: x... .... x... ....
or:   x... .... x.x. ....

[rest]
bars 4
wind 0.5
strings: [g2 d3 g3 bb3]:32 [a2 e3 a3 c#4]:32
```

**The order of the sections.** The `play` line lists the sections in the
order they are played, separated by spaces or commas:

- `main*2` plays a section twice in a row, or as many times as the number
  says, up to 64.
- `main|rest` is a choice: each time the piece reaches that place, one of
  the two is played. A choice may offer more than two, and may be repeated:
  `a|b|c*4`.
- `loop` names the section the piece returns to after the last place of the
  line: the first place that may play it.

Every section must appear in the `play` line: one that is never played is
refused, because it is more often a slip than a draft. Without a `play`
line, each section is played once in the order it is written, as before.

**Versions of a track.** An `or:` line under a track gives another version
of it. Each time the section starts, one version of each track is picked and
played for the whole of that pass:

- A track may have any number of versions, each written like the track
  itself. They need not be the same length.
- A version made of a rest, `or: -:16`, lets the track sit a pass out. This
  is the simplest way to thin a section now and then.
- To continue a version on a second line, write the track's name again: it
  continues the version being written.
- `sequence`, `bass`, `lead`, the six drums and `arp` may have versions.
  `strings` and `chords` have one: to change the harmony, write another
  section and let the `play` line choose.

**What decides.** Every pick is made by the seed the piece is played with.
The same seed makes the same picks in the same order, so a performance can
be heard again; another seed gives another. A piece that offers no choice,
no version and no `arp.vary` plays the same whatever the seed.

Picks are even and independent: with two versions each has one chance in
two every time, so the same one may well come twice running.

## Motifs

A *motif* is a figure written once, named, and played wherever it is wanted:
as it is, or changed. It is how a piece comes back to an idea without
copying it, and how the idea is heard again as something else: slower,
higher, upside down, or as its first two notes only.

```piece
format 1
title A theme and its echoes
tempo 100
key d minor

# The theme, written once.
[motif theme]
a4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |

# A bar of the sequence, in degrees of the scale: 1 is the tonic.
[motif pulse]
1:2! 5:2 1':2 5:2 3:2 5:2 1':2 5:2 |

[statement]
bars 4
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
sequence: pulse pulse pulse down 2 pulse down 2
lead: theme theme up 2

[echo]
bars 8
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
sequence: theme faster theme faster down 2
lead: theme slower
lead: theme mirror up 7 slower
```

A motif is a `[motif NAME]` block whose lines are notes, written as on any
track of notes: durations, rests, `!` and `?`, `~`, and bar lines, which are
checked. Its name is one word of letters; it cannot be a note such as `a4`
nor one of the words below. A motif is named before the first section that
plays it.

On a `sequence`, `bass` or `lead` track, a motif's name stands for its
notes. It takes its place in the line like a note: other notes, and other
motifs, may come before and after. The words that follow its name change how
it is played, in the order they are written:

| Words | What they do |
| --- | --- |
| `up 2`, `down 2` | move it by that many degrees of the scale: `up 7` is an octave. Not by semitones: a third stays a third of the key, major or minor as the key has it |
| `mirror` | turn it over around its first note: what rose a fourth falls a fourth |
| `reversed` | play it backwards, last note first, with the lengths in that order. Slides are dropped |
| `slower` | double every length |
| `faster` | halve every length: a sixteenth becomes a thirty-second, half a step. Refused only where half a note would be finer than a step can be cut, which is in 2, 3, 4, 6 or 12 |
| `first 2`, `last 2` | keep only that many of its notes, from the start or from the end |
| `plain` | play every note at its normal strength: the `!` and `?` it is written with are left out. For a motif marked for the place where it is sung as it is, and played elsewhere turned over, backwards or by another sound |
| `varied 0.3` | play it a little differently each time the section comes round; see below |
| `busy 0.8` | after `varied`: stray by adding notes (toward 1) or by taking them away (toward 0) |
| `in major` | play it in another scale, on the piece's own tonic: its degrees stay, the notes are that scale's; see below |

**Varied.** A motif followed by `varied` and a number is not played the
same twice. The number, from `0` to `1`, says how far it may stray: about
that share of its notes are changed, so `0.2` is a player who knows the
line and lets a note slip in, and `0.8` is close to an improvisation on it.
`0` plays it as written.

What changes is what a player does to a line known by heart:

- **ornaments**: a passing note between two notes that are apart, a grace
  note leaning on a note from the one beside it, a note of a beat or more
  struck twice, a turn to the neighbour and back. No note is ever said
  again faster than half a beat: in a quick line that is a stutter, not
  an ornament;
- **rhythm**: a note between two beats a step early or late, two notes
  tied into one, a weak note left out;
- **the ending**: the last note, moved to another note of the chord
  sounding there, read from the section's `chords` or `strings`, with a
  short note before it brought beside it;
- **the octave**: from `0.5` up, now and then the whole phrase an octave
  away. Never one note alone, which is heard as a line broken in two.

Some things never change: the first note, by which the motif is known;
its length, to the step; the scale, since every note added is one of its
degrees, which is why the piece must name its key; and the notes written
outside the scale, which were chosen. A note written on a beat is struck
on that beat: an ornament takes its time from the note before, and a
phrase never reaches its last note early or late. A slide stays between the two notes
it was written between, so an ending that is slid into is kept. And a note
is only added beside another when they are a tone apart at most: a scale
such as the harmonic minor has a wider step, which sounds out of tune when
a line walks across it.

A running figure, such as the pulse a sequence plays under a melody (notes all
shorter than a beat and no silence, whether they are of one length or fall in
a pattern such as three, three, two), is held closer: none of its notes moves
in time, none is struck twice, and it ends as it is written. It is dressed
with passing notes, silences and ties.

`busy` and a number, after the amount, say which way the motif strays.
`pulse varied 0.3 busy 0.9` mostly adds notes, among them notes of the
chord slipped in after a note of the figure; `busy 0.1` mostly takes notes
away, by a silence or a tie; at 1 nothing is ever taken away, at 0 nothing
is ever added. Left out, it is 0.5: one as readily as the other. The amount
still says how many notes are touched, so a talkative background is a high
`busy` with an amount to match.

`varied` comes after the other words, which are applied first:
`theme up 2 varied 0.3` is the theme a third higher, varied. The track then
has eight *takes* of the line, the one as written among them, and one is
picked for each pass, as with an `or:` line. The takes belong to the piece:
they are the same every time it is read, and the seed only chooses among
them, so a playlist entry with `vary no` plays the same takes in the same
order. They are drawn from the names of the section and of the track, not
from where these are written: adding a comment or moving a section changes
nothing, renaming the section gives it other takes.

**Degrees.** A motif may be written in degrees of the scale rather than in
notes: `1` is the tonic, `5` the fifth, up to `7`. A `'` after the number
raises it an octave and a `,` lowers it, as many times as wanted; a `+` or
a `-` raises or lowers it a semitone, for a note outside the scale: `7+` is
the leading note of a minor key. Degree 1 is the tonic in the octave of
middle C: in D minor, `1` is `d4`. A scale of five notes has five degrees
and one of six has six: `6` is refused in a pentatonic key, `1'` is still
the octave, and `up 5` is then what `up 7` is elsewhere.

Such a motif belongs to no key: it is played in the piece's own. The same
figure in a piece in F major is its bright version. This is also what makes
`pulse down 2` the same figure on another chord of the key, with no need to
write it again.

A piece that uses degrees, or that moves a motif with `up`, `down` or
`mirror`, or plays it `in` another scale, **must name its key**, with a
`key` line before the motif is played. A motif written in notes may be
slowed, quickened, reversed or cut down without one.

**In another scale.** A figure moved by degrees stays in the key, and some
chords are not in it. The chord on the fifth degree of a minor key is the
usual one: it is major, and its third is the leading note, which the
natural minor does not have. `in` and the name of a scale play the motif
in that scale, on the piece's own tonic, for that one place:

```text
key d minor

[motif pulse]
1:2! 5:2 1':2 5:2 3:2 5:2 1':2 5:2 |

[turn]
bars 2
strings: [d3 a3 d4 f4]:16 [a2 e3 a3 c#4]:16
sequence: pulse pulse down 3 in harmonic-minor
```

The second bar is the pulse on A with a C sharp in it, where `down 3`
alone would play C natural against the chord. The degrees are the same and
the tonic is the same; only the scale they are counted in changes, so `in`
may stand anywhere among the words. The same word turns a figure over to
the other side: `theme in major` in a minor piece is the theme with its
thirds raised, and `theme in phrygian` darkens it. The scales are those a
`key` line names. The one asked for must have as many notes as the key's,
since the fifth degree of five notes is not a fifth: a motif of a
seven-note key cannot be played `in pentatonic`. A motif played `varied`
strays within the scale it is played in.

**A roll.** Notes shorter than a step are tedious to write one by one, and
`faster` halves a sixteenth. A drum roll is then a motif of sixteenths on
one note, played `faster`: here half a bar of sixteenths makes a beat of
thirty-seconds, twice.

```text
key d minor

[motif roll]
5,,? 5,,? 5,,? 5,,? 5,, 5,, 5,, 5,,

[turn]
bars 1
sequence2: a2:4 a2:4 roll faster roll faster |
```

A note of the keyboard that is not in the scale is kept as the degree under
it, raised. It keeps its sharp as it moves, which is rarely what is wanted
far from home: write such a passage out.

### An album

Pieces that belong together, the parts of an album, share their motifs and
their sounds through a file. The file holds `[motif …]`, `[sound …]`,
`[line …]` and `[backing …]` blocks and nothing else: it has no sections,
and is not a piece.

```text
# album.txt
format 1

[motif theme]
a4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |

[sound lead]
cutoff 1700
glide 0.09
```

A piece names it with an `album` line, before its first block. For scores
opened from Finder, write the companion's filename only; the file must
resolve beside the piece:

```text
format 1
title Part two
key d minor
album album.txt

[sound lead]
cutoff 1200          # this part's lead is darker; its glide is the album's

[a]
bars 4
lead: theme theme up 2
```

The album is read where the piece names it, as if its lines were written
there. The piece then plays its motifs like its own, and may retouch a
sound for itself: what its own `[sound …]` block does not mention stays as
the album set it. A motif cannot be written in both. A piece names one
album, and an album names none.

[A line the album declares](#lines-of-the-pieces-own) is each of its
pieces', which a backing of the album may write as a piece does. It
counts among the twelve a piece has, whether the piece writes it or not.
A piece retouches it in a `[line …]` block of the same name: what the
block does not mention stays as the album set it, and it cannot say
`like` again, the album having said what the line is.

A motif of the album is in no key: each piece plays it in its own. The
same theme, moved up a third in a piece in the relative major, is its major
version; `pieces/nebula-3.txt` does exactly that with the theme of
`pieces/nebula-1.txt`, both reading `pieces/nebula-album.txt`.

An error in the album is reported at the piece's `album` line, with the
line of the album it is on. The desktop player watches the album as well
as the piece: save either and the change is heard. The iPhone player can
follow companion files for bundled scores, but not for scores opened from
Files or **Open…**. Choose a self-contained score for those opens.

## Sounds

A `[sound …]` block sets one machine for the whole piece. The machines are
`sequence`, `bass`, `lead`, `sequence2`, `lead2`, `pad`, `strings` and
`drums`, and each drum has a block of its own, by the name of its track.
It may stand
anywhere outside a section. Whatever it does not mention keeps its default.

The three synthesisers, `[sound sequence]`, `[sound bass]` and
`[sound lead]`, share the same settings. Each is a sawtooth wave through a
filter that opens when a note starts and closes as it dies.

| Setting | Meaning | Range | sequence | bass | lead |
| --- | --- | --- | --- | --- | --- |
| `cutoff` | Where the filter rests, in hertz. Higher is brighter | 40 to 12000 | 650 | 210 | 1500 |
| `opening` | How many times higher than `cutoff` the filter opens on a new note | 0 to 12 | 3.5 | 2.2 | 1.0 |
| `closing` | Seconds for the filter to close again | 0.005 to 10 | 0.11 | 0.3 | 0.7 |
| `rising` | Seconds for the filter to open when a note starts. 0 strikes it open at once, a pluck; a tenth of a second is the swell of a brass note; seconds are a sweep | 0 to 10 | 0 | 0 | 0 |
| `track` | How much the filter follows the note: at 1 it is an octave higher for a note an octave higher, and the sound is as bright at the top of the keyboard as at the bottom | 0 to 1 | 0 | 0 | 0 |
| `resonance` | How sharply the filter rings at its cutoff. 0.7 is flat | 0.5 to 8 | 1.7 | 1.0 | 1.3 |
| `attack` | Seconds for a note to rise | 0.001 to 5 | 0.002 | 0.004 | 0.03 |
| `release` | Seconds for a note to die away once let go | 0.01 to 10 | 0.07 | 0.12 | 0.3 |
| `glide` | Seconds a slide takes, into a note marked `~`. 0 jumps | 0 to 2 | 0 | 0 | 0.06 |
| `bend` | How far the pitch stands from the notes written, in semitones. 12 is an octave higher. It is for a curve: `lead.bend: 0 > 12` carries a held note up an octave through a section | -24 to 24 | 0 | 0 | 0 |
| `vibrato` | How far the pitch wavers on a held note, as a ratio. 0.006 is about ten cents | 0 to 0.05 | 0 | 0 | 0.006 |
| `vibrato_rate` | How many times a second it wavers. A player's is between 5 and 6; slower is a wide, old-fashioned waver | 0.5 to 12 | 5.2 | 5.2 | 5.2 |
| `vibrato_delay` | Seconds a note is held before its waver is all there. A long delay keeps the waver for the notes that last | 0 to 8 | 0.5 | 0.5 | 0.5 |
| `drift` | How unsteady the pitch is, as a voice's: it wanders a few cents either side of the note, slowly, and a note that is not slid into starts a little under and comes up. 0 is exactly on the note; 0.5 is a singer; 1 is unsure | 0 to 1 | 0 | 0 | 0 |
| `swell` | How much a held note swells and falls back, as a bow or a breath leans into it. 0 holds it level; 1 starts it at half its level and duller | 0 to 1 | 0 | 0 | 0 |
| `inhale` | For a `voice` wave: how loud the breath it draws before each phrase is. 0, and it draws none; 1 is a singer's, some twenty decibels under the phrase | 0 to 4 | 0 | 0 | 0 |
| `decay` | Seconds the level of a held note takes to fall to what `sustain` holds it at, counted from its start. It says nothing while `sustain` is 1 | 0.005 to 10 | 0.3 | 0.3 | 0.3 |
| `sustain` | The share of its level a note is held at once it has fallen. 1 holds all of it: the note does not fall while it is held. 0 lets it die away under the hand: a note struck, not held | 0 to 1 | 1 | 1 | 1 |
| `detune` | How far apart its two oscillators are tuned, in cents. A few cents make them beat slowly against each other, which gives the sound its body; 0 is one oscillator alone, thin and still | 0 to 50 | 0 | 0 | 8 |
| `voices` | How many oscillators are spread across the `detune`, a whole number. Two beat; seven no longer beat, they shimmer: a wall of them, for a broad pad or a lead that fills the room. Needs a `detune`, and is not used with an `interval` | 1 to 7 | 2 | 2 | 2 |
| `width` | For a square wave, the share of each cycle spent up. 0.5 is the hollow square; towards either end it thins and turns nasal | 0.05 to 0.95 | 0.5 | 0.5 | 0.5 |
| `pwm` | How far that width sways either side of where it is set, slowly: a pulse that moves | 0 to 0.45 | 0 | 0 | 0 |
| `ratio` | For the `fm` wave, how many times faster than the note the tone that bends it turns. 1 gives every harmonic, 2 the odd ones, a number between two whole ones a bell | 0.25 to 16 | 1 | 1 | 1 |
| `index` | For the `fm` wave, how far the note is bent, which is how bright it is. 0 is a pure tone, 1 a soft key, past 4 it clangs | 0 to 12 | 2 | 2 | 2 |
| `bark` | For the `fm` wave, how much of that brightness is the strike's alone and falls away over `closing` seconds. 0 holds it, as an organ; 1 rings down to a pure tone | 0 to 1 | 0.7 | 0.7 | 0.7 |
| `tine` | For the `fm` wave, how much of a tine is struck with the note: a ring high above it, gone twice as fast as the brightness falls. With it the sound is an electric piano | 0 to 1 | 0 | 0 | 0 |
| `scan` | For the `table` wave, where in its table it is read: 0 is its first shape, 1 its last, and a place between two shapes is the two mixed | 0 to 1 | 0 | 0 | 0 |
| `travel` | For the `table` wave, how far along its table a note carries the place as it opens, over `rising` seconds, and brings it back as it closes, over `closing`. 1 is the whole table further, -1 the whole table back | -1 to 1 | 0 | 0 | 0 |
| `interval` | How many semitones above the first oscillator the second is tuned: 12 an octave, 7 a fifth, -12 an octave below. Anything but 0 brings the second in | -24 to 24 | 0 | 0 | 0 |
| `noise` | How much noise is mixed in before the filter: the breath in a sound | 0 to 1 | 0 | 0 | 0 |
| `rate` | How many times a second the slow oscillator goes round, once `lfo` says what it moves. 0.05 is once every twenty seconds; 5 is a tremolo | 0.005 to 20 | 0.25 | 0.25 | 0.25 |
| `turn` | How many steps the slow oscillator takes to go round once, in place of `rate`: it then keeps time with the piece. 2 is twice a beat, 4 once a beat, 16 once a bar. 0 leaves its pace to `rate` | 0 to 64 | 0 | 0 | 0 |
| `depth` | How far the slow oscillator moves what it moves | 0 to 1 | 0.5 | 0.5 | 0.5 |
| `drive` | How hard the sound is driven after its filter: it thickens, then growls. 0 is clean | 0 to 1 | 0 | 0 | 0 |
| `crush` | How far the sound is crushed onto fewer levels than it has, as an early digital machine kept it: a grain on the sound, then steps, and tails that break off. 0 is whole; 1 keeps it to three bits | 0 to 1 | 0 | 0 | 0 |
| `downsample` | How far the sound is read fewer times a second than it moves: what it has above that pace folds back under it, as tones that belong to no note. 0 is whole; 1 reads it a thousand times a second | 0 to 1 | 0 | 0 | 0 |
| `chorus` | How much of a chorus it is given: copies of the sound that drift a little, either side of it | 0 to 1 | 0 | 0 | 0 |
| `echo` | How much of it goes into the tape echo. 1 is what the sequence and the lead send; 0 keeps it out | 0 to 2 | 1 | 0 | 1 |
| `reverb` | How much of it goes into the reverberation. 0 is close and dry; 2 is far away | 0 to 2 | 1 | 0 | 1 |
| `still` | How much of what it sends to the reverberation goes to a room that holds still. The room's lengths move, so that a long tail does not ring like metal; a long dark note that dies in it falls and comes back, and is heard to be played again. For a line of long slow notes: listen to its tails | 0 to 1 | 0 | 0 | 0 |
| `cloud` | How much of a cloud of grains is laid beside the sound: its last few seconds played back as many short pieces of it at once, spread about it. 1 is about as loud as a full chorus | 0 to 2 | 0 | 0 | 0 |
| `grain` | Seconds a grain of the cloud lasts. A quarter of a second or more blurs the notes into one another and moves slowly; under a tenth it flutters, and a few hundredths is a buzz | 0.02 to 1 | 0.25 | 0.25 | 0.25 |
| `scatter` | Seconds back in what the sound played, at the most, a grain is taken from. 0 is the sound as it is, a little late; seconds mix what was played with what is | 0 to 3 | 0.5 | 0.5 | 0.5 |
| `glitter` | The share of grains played twice as fast, an octave up: sparks above a chord | 0 to 1 | 0 | 0 | 0 |
| `freeze` | How much of what it holds the cloud's memory keeps: 0 takes in what is played, 1 holds what is there, and a chord goes on as a cloud after its notes have ended | 0 to 1 | 0 | 0 | 0 |
| `delay` | The time of an echo of its own, in steps. 0 is none: what it sends to the echo goes on the tape the piece shares | 0 to 16 | 0 | 0 | 0 |
| `chorus_rate` | How fast its chorus drifts, in turns a second | 0.05 to 8 | 0.4 | 0.4 | 0.4 |
| `chorus_depth` | How far its chorus drifts. 1 is its usual; more is seasick | 0 to 3 | 1 | 1 | 1 |
| `sub` | How much of a pure tone an octave below the note is added under it | 0 to 1 | 0 | 0.4 | 0 |
| `pump` | How much it gives way under the kick, as a share of what the `pump` of `[sound drums]` asks. 1 takes all of it, 0 plays through | 0 to 1 | 0 | 1 | 0 |
| `pan` | Where it stands between left and right: -1 is all to the left, 0 the middle, 1 all to the right. A sequence or a lead has it; the bass is in the middle and the pad on both sides, and neither can be moved. Left unsaid, each line is where it always was: the lead all but in the middle, the sequence leaning left, and a second line across from its first (`sequence2` at 0.22, `lead2` at -0.22). Wherever it stands a line is as loud. For headphones it is a place around the listener, 1 level with the right ear | -1 to 1 | -0.22 | none | 0.05 |
| `eq` | Where its equaliser sits, in hertz: the middle of one bell, about an octave and a half wide, that `eq_gain` raises or lowers. It makes room for another line where two pile up, or brings out what a line has there. The pad has one too. By itself it changes nothing | 40 to 12000 | 300 | 300 | 300 |
| `eq_gain` | How many decibels the bell adds around `eq`, or takes away if negative. At 0 the sound is not touched. The level of the line is not made up: a line dug is a little quieter | -12 to 12 | 0 | 0 | 0 |
| `level` | How loud the synthesiser is in the mix. 1 is its usual level, 0 silences it | 0 to 2 | 1 | 1 | 1 |
| `strike` | For a line that names an instrument: how hard it is played, apart from how loud it is. 1 is as hard as a `level` of 1 plays it. 0 sets nothing apart: the line is played as hard as its `level` says | 0 to 2 | 0 | 0 | 0 |
| `length` | How much of its written length a note sounds for. 1 joins it to the next note; 0.5 is half of it, and the rest a silence | 0.05 to 1 | 0.75 | 0.9 | 1 |
| `from` | For a line given a recording: how many seconds into it a note starts. See [A recording from outside](#a-recording-from-outside). For a line heard through a recorded voice: how many seconds into it a section starts | 0 to 3600 | 0 | 0 | 0 |
| `slices` | For a line given a recording: how many equal slices it is cut into, from where its notes start to its end. The note is then the slice. 0 cuts nothing | 0 to 64 | 0 | 0 | 0 |
| `vocoder` | How much of the line is heard through a recorded voice, which `spoken recording` names: the notes are the line's, and the voice says them. 0 is the line as written, 1 only what the voice lets through. See [A line through a recorded voice](#a-line-through-a-recorded-voice) | 0 to 1 | 0 | 0 | 0 |
| `bands` | For that voice: how many bands it and the line are cut into, a whole number. Six are a machine that talks; sixteen keep the vowels apart; thirty-two are finer, and nearer the line itself | 4 to 32 | 16 | 16 | 16 |
| `follow` | For that voice: seconds the level of a band takes to follow it. A hundredth is crisp and can rattle on a low voice; a tenth and more slurs the syllables into one another | 0.002 to 0.5 | 0.02 | 0.02 | 0.02 |
| `consonants` | For that voice: how much of its own top is let through beside the line, the hiss of an « s » and the breath of a « t », which no note can say. 0 lets none through | 0 to 2 | 0 | 0 | 0 |

`length` is how a line is articulated. Unless told, a sequence is
detached, each note let go at three quarters of its length, a bass a
little less so, and a lead sings: its notes are joined. Any of them can be
told otherwise: `length 1` on a sequence joins its notes as a lead's are,
which is what a line of long notes given to an instrument wants, and
`length 0.3` on a lead cuts every note short. It is the same on a
synthesiser and on an instrument, and a curve moves it:
`sequence.length: 0.3 > 1` goes from short to joined through a section,
each note taking what the curve says as it starts.

The `sub` of the bass is what gives a piece its depth: under a bass note
written `a1`, 55 Hz, it sounds at 27.5 Hz. It is felt on headphones and large
speakers and not reproduced by small ones, where only the note itself is
heard. Raise it for more weight, or set it to 0 for a lighter bass.

`bend` moves everything a synthesiser plays away from what is written,
by so many semitones, and is there for a curve to move. A note held
through a section climbs with it, smoothly: the way into a new section,
a chord that rises as the drums double.

```text
[climb]
bars 8
pad: [e3 b3 e4 g4]:128
pad.bend: 0 > 0 > 12
```

That chord holds for four bars and is an octave higher four bars later.
A curve lets go of a setting when its section ends: the next section is
back on its written notes, unless it starts a curve from where this one
ended. A bend is the same for every note of the synthesiser, short or
long, and the filter does not follow it.

A long note is where a synthesiser sounds most like a machine, and three
settings are for it. `vibrato_delay` is how long a note is held before
its waver has come in: at 0.5 every note of a beat or more wavers, at 1.5
only the notes a melody rests on do, as a singer's. `vibrato_rate` is how
fast it wavers. And `swell` makes a held note grow and fall back: it
starts under its level and duller, is at its fullest and brightest a
little past its middle, and comes back down before it is let go. Only a
note that lasts swells, all of it from two seconds on, so a melody of
short and long notes keeps its short ones as they were:

```text
[sound lead]
vibrato 0.012
vibrato_rate 4.8
vibrato_delay 1.2
swell 0.6
```

A held note keeps its level until it is let go, which is what an organ
does and not what a string struck or plucked does. `sustain` under 1 makes
it fall while it is held, to that share of its level, and `decay` is how
long it takes, from the start of the note. It is what gives a chord a
point: struck at its full level and at once on its way down, where a
level that holds is a block as loud at its end as at its start. The
filter's `closing` darkens a note as it goes; this takes it down. With a
slow `attack` the note rises towards a level already falling, and never
reaches the top: a note that strikes wants a short one. A note slid into
goes on falling from where the one before it had got to.

```text
[sound pad]
attack 0.002
decay 0.12
sustain 0.2
release 0.1
```

A synthesiser may be given a **vowel**: `vowel a`, `e`, `i`, `o` or `u`,
and `vowel off` to take it away. Its sound then passes through a mouth, the
three narrow bands of the vowel, and is a voice rather than a synthesiser:
`a` open and full, `o` round, `u` dark and closed, `e` and `i` thin and
bright. The filter comes first and still says how bright the voice is. A
vowel is a choice and not a number, so no curve moves it. It tells most on
a sound rich in harmonics: a sawtooth, several `voices`, a low or middle
note; a high note has too few harmonics to fill a mouth.

A voice may go **from vowel to vowel**: `vowel a o u` gives the first note
« a », the next « o », the next « u », and round again, up to eight. The
mouth moves from one to the next in a few hundredths of a second under a
note that starts while another sounds, as it does inside a word; after a
silence it is there as the note starts. Each pass of a section starts from
the first again, so the vowels fall on the same notes every time. `off`
is not one of them: it stands alone. The strings keep to one vowel. On the
pad, and on a line of the piece's own, which have a few notes to
themselves, each of those goes round for itself.

**`singer`** says who sings: `soprano`, `alto`, `tenor` or `bass`, and
`singer off`, the default, for no one. It needs a vowel. A singer has a
mouth of their own size, a tenor's being the one the vowels are written
for, a bass's larger and darker, an alto's and a soprano's smaller and
brighter. And a singer opens the mouth going up: the first band of the
vowel never stays under the note, it follows it, and the two above keep
their distance. Without that a note above the first band has nothing of
itself let through, which is the thin top of a bare vowel; with it a high
note keeps its body, and every vowel leans towards « a » at the top, as a
soprano's do. The mouth moves to its new shape as it does between two
vowels.

Neither makes a voice louder: a mouth is still tuned to each note. A voice
that rises in power is written with curves, as any line is: its `level`,
its `cutoff`, which is how open the throat is, and its `vibrato`.

```text
[sound lead]
voices 1
detune 0
vowel u o a
singer soprano
drift 0.5
noise 0.08
swell 0.4

[rise]
bars 8
lead.level: 0.45 > 1.3
lead.cutoff: 1400 > 5000
lead.vibrato: 0.003 > 0.012
```

All of that is a mouth laid on a synthesiser's sound: three slices of a
sawtooth. **`wave voice`** is nearer a voice, and is made for a vowel and
a singer:

- **Its cords** are a singer's and not an oscillator's. A sawtooth has all
  of its top however it is played; a voice sung softly has little above
  its note, and sung hard has all of it. How hard it sings is how loud the
  note is: its strength as written, soft, plain or accented, the `level`
  of the sound and a curve on it, and a `swell`. A note that starts
  from silence has its top a little after its body, in a fifth of a
  second, as a singer's does; a note linked to the one before does
  not, nor one that starts an instant after the last: it takes the
  silence of a breath. A voice that rises in
  power then needs no curve on its `cutoff`: leave the filter open, at
  8000 or more with an `opening` of 0, and move its `level`.
- **Its breath** is its `noise`, in puffs, one each time the cords open,
  and half as much again at its softest as at its hardest.
- **It breathes in before a phrase** if its sound says `inhale`. No
  one writes the breaths: once the piece is read, one is placed before
  every note that follows a silence of four tenths of a second or
  more, a fifth of a second long and over a tenth of a second before
  the note, as singers' are, measured. Detached notes are not each
  breathed before: their silences are too short. A breath is as loud
  before a soft phrase as before a loud one, and `inhale` says how
  loud; a curve may move it, from a value the sound sets above 0. A
  line the piece declares for itself breathes as one of the five does,
  unless an instrument plays it. A phrase that starts a piece has one
  only after a rest written before it.
- **Its pitch is never quite regular**: it trembles by a few cents, too
  little to be heard as a pitch, and its `vibrato` goes now a little
  faster and shallower, now slower and deeper. `drift` is still what has
  it wander and come up to a note.
- **Its notes are linked**: from a note still sounding its pitch
  travels to the next in a few hundredths of a second, a little past
  it and back, and its waver goes on, whether or not the note is marked as slid. Only a note that
  starts in silence is struck. A `glide` is still what a marked note
  takes.
- **Its mouth is whole**: five bands, one after the other as a throat, a
  mouth and lips are, each as wide as a singer's, in place of three
  slices side by side. Nothing is cut out between them, and a little
  air is let by above the last. The first is kept a third above the
  note at the least: on the note itself it would let that one harmonic
  through and little else, a flute. Above a high C it comes nearly
  onto the note all the same, as a soprano's does up there, where the
  octave above would otherwise sound over the note. On `a` the second rises a little
  with it, as a dropped jaw raises both; on the other vowels it stays
  where it is, and the note stands further above its second harmonic
  the higher it is, as measured on singers. A soprano's `a`, `o` and
  `u` have the first two bands that give the harmonics of nine women
  recorded, from G4 to G5. From E5 to G5 the second band of `o` and of
  `u` comes nearly onto the first, and the note stands far above
  its second harmonic at the top, as theirs does. And it rings near
  3 kHz whatever
  the vowel, far more the harder the note is sung and more the more
  open the vowel, as a singer does,
  and has more air above with it: sung softly it is dark. An
  `u` and an `o` leave next to nothing up there by themselves. They
  are the
  bands measured on singers of each voice, so a `singer` is no longer a
  size but a mouth of their own; the three highest of a tenor and of a
  bass sit close together near 3 kHz, the ring of a trained voice.
  Without a `singer` it is a tenor's. Without a `vowel` there is no
  mouth, and the wave is its cords alone.

Its `voices` and `detune` are several singers on one line. What the
other waves have for themselves, `width`, `ratio`, `scan`, says nothing
to it.

`[sound strings]` has five settings, and takes a `vowel` as well: with
one, the string machine is a choir. It may also name an instrument that
plays its chords in place of the machine: see
[The strings on an instrument](#the-strings-on-an-instrument).

| Setting | Meaning | Range | Default |
| --- | --- | --- | --- |
| `tone` | Where the strings' filter sits, in hertz. Higher is brighter | 40 to 12000 | 2500 |
| `phaser` | Sweeps of the phaser per second. Lower is slower and deeper | 0.01 to 5 | 0.14 |
| `level` | How loud the strings are in the mix. 1 is their usual level | 0 to 2 | 1 |
| `eq` | Where the strings' equaliser sits, in hertz: the middle of one bell, as a synthesiser has | 40 to 12000 | 300 |
| `eq_gain` | How many decibels the bell adds around `eq`, or takes away if negative. At 0 the strings are not touched | -12 to 12 | 0 |

A synthesiser also has a **shape**, which is most of what it sounds like
before anything is done to it. `wave` chooses it:

| `wave` | What it is | What it sounds like |
| --- | --- | --- |
| `saw` | every harmonic. The default | bright and full: strings, leads |
| `square` | the odd harmonics only | hollow, like a clarinet; with a `width` away from 0.5, thin and nasal |
| `triangle` | the odd harmonics, falling away fast | soft and round: a flute, a mellow bass |
| `sine` | no harmonic at all | a pure tone: a whistle, a sub-bass, a bell with an `interval` |
| `fm` | a pure tone whose pitch another pure tone bends, many times a cycle | struck things: an electric piano, bells, glass, a bass with metal in it |
| `table` | one cycle read from a row of shapes that are kin, anywhere between two of them | held things that move: a pad whose colour travels, a voice that opens, an organ filling out |
| `voice` | the cords of a singer: every harmonic, with its top let through the harder a note is sung, a breath, and a pitch that is never quite regular | a sung line, with a `vowel` and a `singer`: see above |

It is a choice and not a number, so no curve moves it. The settings that
go with it are numbers, and curves do move them: `sequence.width:
0.5 > 0.1` thins a square over a section.

- `width` and `pwm` are for a square wave. A width that sways is the sound
  of a pulse being swept, moving even on one held note.
- `table`, `scan` and `travel` are for the `table` wave. The other waves are one
  shape each, and what moves in them is a filter; a table is a row of
  eight shapes, each a little further than the last, and `scan` is the
  place it is read at. Moving it moves the harmonics themselves, each
  its own way, which no filter does: leave the filter open, with a high
  `cutoff` and an `opening` of 0, to hear only that. `scan` is a
  number, so a curve moves it, `pad.scan: 0 > 1` from one end of the
  table to the other through a section, and so does the slow
  oscillator, with `lfo scan`. Both move it for every note alike;
  `travel` is each note's own: it carries the place further as the
  note opens and brings it back as it closes, at the pace of `rising`
  and `closing`, so a chord of the pad opens and closes whatever the
  slow oscillator is doing under it. `table` names the row, and is a
  choice:

  | `table` | What its shapes are | What moving through it sounds like |
  | --- | --- | --- |
  | `formant` | a peak that climbs the harmonics, from the note to its twelfth. The default | a mouth that opens: it follows the note, so a chord opens as one voice |
  | `drawbars` | an organ's stops pulled out one after another, from the note alone to ten of them | an organ filling out, octave and fifth by octave and fifth |
  | `fold` | a pure tone folded over on itself, further and further | glassy and metallic: odd harmonics that rise and fall each at its own moment |

  A high note is read from a copy of its shape with fewer harmonics, so
  that none folds back into tones that belong to no note. Every shape
  is as loud as a sawtooth, so the level does not move with the place.
- `ratio`, `index`, `bark` and `tine` are for the `fm` wave. The other waves are
  full, and a filter takes harmonics away from them; this one starts
  pure, and bending it calls harmonics up. Which ones is the `ratio`:
  whole numbers give harmonics of the note, 1 all of them and 2 the odd
  ones; a number between two, 3.5 or 1.41, gives partials of no
  harmonic, which is what struck metal has. How many is the `index`. A
  note struck harder is bent further, so it is brighter and not only
  louder, and the `bark` says how much of the brightness dies with the
  strike. The filter still applies: set under the note, with `track 1`
  and a wide `opening`, it closes onto the note and takes it down with
  it, which is how a struck key dies away while it is held. Very high
  notes are bent less than is asked, down to not at all, so that nothing
  of them folds back into tones that belong to no note. The `tine` is a
  second tone struck with the note, bent by one fourteen times faster:
  its partials, thirteen and fifteen times the note, are a ring and not
  a pitch. It is heard past the filter, harder for a note struck harder,
  and is gone before the body has mellowed. A line of single notes on
  this wave wants `detune 0` and no `chorus`: a long note rings down to
  a pure tone, and two pure tones a few cents apart, or one and its
  chorused copy, cancel and come back, which is heard as the key pressed
  again before the note ends. A chord hides it, each of its notes coming
  back at another moment.
- `interval` tunes the second oscillator a number of semitones away from
  the first, which stays on the note. An octave thickens a sound; a fifth
  makes it an organ; two sines a twelfth or more apart ring like metal.
  With an interval, `detune` is how far the second strays from it: set it
  to 0 for two oscillators exactly in tune.
- `noise` is filtered with the rest, so it takes the colour of the sound it
  is in.

The four shapes are about as loud as one another, so that a sound keeps its
place in the mix when its shape changes.

The **filter** has a choice of its own, `filter`, which says what it lets
through:

| `filter` | What it lets through | What it sounds like |
| --- | --- | --- |
| `low` | what lies below the cutoff. The default | the usual filter: dark when closed, bright when open |
| `band` | what lies around the cutoff | thin and vocal, with neither bottom nor top; with resonance, a formant |
| `high` | what lies above the cutoff | a sound with its body taken out: a hiss, a thin top line |

How it moves when a note starts is `opening`, how far, `rising`, how long
it takes to get there, and `closing`, how long to come back. With `rising`
at 0 the filter is struck open and every note is a pluck; with a little it
swells, as a brass player's note does; with seconds it sweeps. A note slid
into does neither: it carries on from the note before.

Each synthesiser also has a **slow oscillator**, which moves one thing up
and down for as long as the piece plays, whatever the notes and the
sections do. `lfo` says what it moves:

| `lfo` | What it moves | At full `depth` | What it sounds like |
| --- | --- | --- | --- |
| `off` | nothing. The default | | |
| `cutoff` | where the filter rests | two octaves either side | a sound that opens and closes by itself: slowly, the breathing of a sequence; fast, a wobble |
| `pitch` | the pitch | a semitone either side | slowly, a drift out of tune and back; fast, a wide vibrato |
| `level` | the loudness | down to silence and back | a tremolo |
| `width` | the width of a square wave | from one end to the other | what `pwm` does, at a pace of your choosing |
| `scan` | where the `table` wave is read in its table | half the table either side of its `scan` | a colour that travels by itself: slowly, a pad that is never still; fast, a shimmer |

`rate` is how fast it goes round and `depth` how far it moves. Both are
numbers, so curves move them: `sequence.depth: 0 > 0.8` brings the
movement in over a section, and `lead.rate: 0.5 > 6` speeds a tremolo up.
`lfo` itself is a choice, and no curve moves it.

```text
[sound sequence]
lfo cutoff
rate 0.05
depth 0.6
```

That sequence opens and closes once every twenty seconds. The oscillator
does not start again with each note or each section, so a short motif
played round and round is never twice at the same place in it: the notes
repeat and the sound does not. `pieces/drift.txt` is a study of it.

The path it takes as it goes round is its **shape**, `lfo_shape`:

| `lfo_shape` | How it goes round | What it sounds like |
| --- | --- | --- |
| `sine` | round, with no corner: it rises and falls as a pendulum does. The default | a sway |
| `square` | at the top for half a turn, then at the bottom for the other | on the level, a sound let through and shut; on the filter, bright then dark; on the pitch, two notes in turn |
| `fall` | it jumps to the top and falls from there to the bottom | on the filter, a pluck said again every turn; on the level, a note struck and dying every turn |
| `rise` | it drops to the bottom and climbs from there to the top | on the level, a sound that gives way and comes back, as under a kick; on the filter, a sweep that starts over |
| `random` | a new place every turn, held for the turn | steps that lead nowhere: on the filter, a machine's chatter; on the pitch, a tune nobody wrote |

It is a choice, so no curve moves it. A shape with a corner is come round
over a few thousandths of a second, so that a level moved by it does not
click: the sound is brought down, not cut. What `random` draws is the
piece's own chance: the same piece steps the same way every time it is
played, and two synthesisers of it do not step alike.

`turn` counts the oscillator's pace in steps, in place of the turns a
second of `rate`: `turn 2` goes round twice a beat, `turn 4` once a beat,
`turn 16` once a bar, and `turn 3` every three sixteenths, across the
beat. It then **keeps time** with the piece, whatever the tempo, in a
section that has another tempo as well. And it no longer turns whatever
the sections do: it starts its turn again with each pass of a section, so
that the first step of a section finds it where the last pass did. A
`sine` is then at its top a quarter of a turn in; a `square` and a `fall`
are there at once.

```text
[sound bass]
lfo cutoff
lfo_shape fall
turn 2
depth 0.7
```

That bass is struck open twice a beat and closes each time, at any tempo.

`turn` is a number, and a curve moves it: `bass.turn: 4 > 0.5` has the
bass open faster and faster through a section, from once a beat to twice
a step. A curve holds for its section, so it is also how one section goes
round at another pace than the rest, `bass.turn: 2 > 2`, and how one
section alone keeps time in a piece whose oscillator otherwise keeps to
its `rate`. `turn 0`, the default, leaves the pace to `rate`, and nothing
goes round faster than four times a step.

Four settings are **effects**, and each synthesiser has its own:

- `drive` pushes the sound into saturation after its filter. A little
  thickens a bass or warms a lead; a lot growls. The sound stays about as
  loud as it was. What it does to the sound is a choice, `bite`:

  | `bite` | What the drive does | What it sounds like |
  | --- | --- | --- |
  | `soft` | rounds the peaks, after the filter. The default | thicker, then a growl |
  | `fuzz` | cuts the peaks flat before the filter | the oscillators of a note crushed into one another, and the filter shaping what came of it, as a loudspeaker does an amplifier's: the grain of it changes, not how bright it is |
  | `fold` | turns the peaks back on themselves, after the filter | metallic and much brighter, with harmonics that come and go as the filter moves |

  It is a choice and not a number, so no curve moves it, and it does
  nothing while `drive` is 0. A fuzz tells most on a sound of several
  oscillators, a `detune` or a few `voices`. On the pad each note of a
  chord is driven by itself: for the notes to grind against one another,
  as the strings of a guitar do in an amplifier, the pad has `grind`.
- `chorus` adds copies of the sound that drift a few milliseconds behind
  it, one to each side. It is what makes one oscillator sound like several
  and a narrow sound wide; on the pad it is the classic string-synthesiser
  shimmer.
- `echo` is how much of the sound goes into the tape echo. The sequence
  and the lead send 1 unless told; the bass and the pad send nothing. The
  echo's time is still the section's: there is one tape, and each machine
  says how much of itself is on it.
- `reverb` is how much goes into the reverberation, which is how far away
  the sound seems. At 0 a lead is close and dry, in front of the rest; at
  2 it is at the back of the hall.

Two more **wear** the sound, as the first digital machines wore what they
kept, each having only so much memory for it:

- `crush` keeps the sound to fewer levels than it has. A little is a
  grain that rides on it; more, and it is a staircase, with a hiss that
  follows the sound and stops when it does, and a tail that breaks off
  instead of dying away: what is quieter than half a level is nothing at
  all. At 0.25 the sound is kept to ten bits, at 0.5 to seven or eight,
  at 0.75 to five, at 1 to three.
- `downsample` reads the sound fewer times a second than it moves, and
  holds each reading till the next. What the sound has above half that
  pace is not lost: it folds back under it, as tones that belong to no
  note, and that go down when the note goes up. On a line it is a ring of
  metal over the notes; on a hat or a snare, a rasp. At 0.25 the sound is
  read eleven thousand times a second, at 0.5 five thousand, at 0.75 two
  thousand, at 1 a thousand.

Both come after the `drive` and before the sound's level, its chorus, its
echo and its room: what a sound is worn to does not change with how loud
it is mixed, and its repeats are those of the worn sound. The pad is worn
as a chord, all its notes together. Both are numbers, and curves move
them: `sequence.downsample: 0 > 0.7` wears a figure down through a
section.

A synthesiser may also be given a **cloud of grains**, with `cloud`, and
so may a line whose sound names an `instrument`: the cloud is then of the
viola or the harp that plays it. The
cloud remembers the last four seconds of what the sound played, and plays
them back as grains: short stretches, each `grain` seconds long and faded
in and out, about eight of them at any moment, each taken from up to
`scatter` seconds back and each leaning a little to one side. It is the
sound
with its time taken out: its colour stays, its notes run into one
another, with neither the repeats of an echo nor the tail of a room. The
sound itself stays where it is, and the cloud is spread wide beside it,
where the strings are, and goes into the reverberation with them.

`glitter` plays a share of the grains twice as fast, an octave up, at no
pulse. `freeze` holds the memory: at 1 the cloud takes in nothing new and
goes on with what it has, for as long as it is held, so a chord lasts
after its notes have ended and something else may be played over it. All
five are numbers, and curves move them. A curve lets go of a setting
when its section ends, so a hold that lasts takes a line in each section
it lasts through:

```text
[said]
bars 8
pad.freeze: 0 > 0 > 0 > 0 > 1
pad: [d3 a3 d4 f4]:64 | [bb2 f3 bb3 d4]:64

[held]
bars 16
pad.freeze: 1 > 1
lead: a4:32 f4:16 d5:16 | d5:24 c5:8 bb4:32
```

A cloud is run only while its sound asks for some of it, and starts
empty. Which grain starts when, and from where, is the piece's own
chance: the same piece is the same cloud every time.

Three more go with them. `delay` gives a synthesiser an echo of its own,
with its own time in steps: `delay 3` under a section whose `echo` is 6
has the lead's repeats come twice as fast as everything else's. Its
`echo` setting is then how much of it goes into that echo. `chorus_rate`
and `chorus_depth` are how fast and how far its chorus drifts: slow and
shallow is a width, fast and deep is a wobble.

The strings and the drums have part of this. `[sound strings]` has `echo`,
0 unless told, and `reverb`, 1. `[sound drums]` has `echo` and `reverb`,
both 0 unless told, so that the kick stays dry, and `drive`, which pushes
each drum into saturation. It has `crush` and `downsample` as well, which
wear each drum as a synthesiser's sound is worn: the drums of a machine
that kept each of them as a recording.

All of these are numbers, so curves move them: `lead.reverb: 0.3 > 2` walks a
lead away through a section, and `sequence.echo: 0 > 1` brings its repeats
in. `pieces/distance.txt` is a study of them.

`[sound sequence2]` and `[sound lead2]` have the same settings as the
first. Each starts from what the piece makes of its first, wherever the
blocks stand in the file, and changes only what it says:

```text
[sound lead]
cutoff 1600
detune 8

[sound lead2]
wave triangle
level 0.9
```

That second lead has the first's cutoff and detune, as a triangle and a
little softer. With no block of its own it is the first lead again, from
the other side. A curve moves one or the other: `lead.cutoff: 500 > 2000`
leaves the second lead where it is. `pieces/braid.txt` is a study of both.

`[sound pad]` has all of the settings above, the choices included, and
curves move its numbers as they do the others': `pad.cutoff: 800 > 2600`
opens a chord through a section. Where it starts from is not where the
lead does. Unless told, the pad is slow to come and slow to go:

| Setting | pad |
| --- | --- |
| `cutoff`, `opening`, `resonance` | 900, 1.2, 0.9 |
| `rising`, `closing` | 0.5, 2.5: the filter swells open and takes its time to close |
| `attack`, `release` | 0.35, 1.6 |
| `detune`, `voices` | 14, 3: three oscillators a note, well apart |
| `glide`, `vibrato`, `sub` | 0 |
| `echo`, `reverb` | 0, 1: into the reverberation, not into the echo |

Everything else is as the table gives it for the lead. A slow oscillator
on the pad turns for all its notes together, so a chord opens and closes
as one. `pieces/halo.txt` is a study of it.

The pad has one setting that no other machine has, `grind`, from 0 to 1
and 0 by default; a line the piece declares `like pad` has it too: how hard a chord is driven as one sound. A `drive`
bends each note by itself, and a chord of driven notes is still a clean
chord of them. Driven together, each note bends the others, and tones
are heard that none of them plays, their sums and their differences:
the grain of a chord of a guitar in an amplifier. What comes of it is
dulled as a loudspeaker dulls it, the more so the more it is driven. A
fifth, or a fifth and an octave, stays a chord; a third roughens, and
four notes close together are a growl.

```text
[sound pad]
grind 0.8
```

The chord is driven as if it were at its full level whatever its level
is, so one that dies away keeps its colour as it goes, and a `sustain`
or the pump under it is heard as it was. It is a number, and a curve
moves it. One note alone hardly changes.

`[sound drums]` has three. `level`, from 0 to 2 and 1 by default, is for the
drums as a whole. `kit` chooses what plays the grids: `box`, the default, is
the synthesised rhythm box; `deep` is that box long and low, a kick that
hums on under the bar and a snare that is more thud than crack; `dry` is
the box cut short, every drum over almost as it starts; `hard` is the box
struck hard, a kick that starts on a click and falls from high and a snare
that cracks; `gated` is the same strokes made big, a kick that holds and a
snare whose noise is held up for a sixth of a second and then shut, as a
room that a gate closes; `recorded` is a real kit, recorded soft, and the
sound of the lofi style; `hand` is a hand drum, whose `kick` is the low
stroke in the middle of the skin, whose `snare` is the high one on the rim,
and whose `hat` is the light one of the other hand. On the recorded kit a
soft hit (`o`) and an accent (`X`) are not the same hit quieter or louder
but another recording, as a drummer would play them. `kit` is not a number,
so no curve moves it. What hits in `hard` and in `gated` is the kick and the
snare, by what they are made of: neither is driven by itself, which `drive`
does to them as to the others, and their hat is the usual box's. The
`clap`, the `open` hat and the `crash` are the box's: `box`, `deep` and
`dry` each have their own, and under any other kit they are the usual
box's.

**A kit read from a bank.** `kit sampled power` takes the drums from a
kit of the bank of sampled instruments: a real kit, each drum recorded at
several strengths, so that a soft hit and an accent are other recordings
here too. A kit is named `standard`, `room`, `power`, `electronic`,
`jazz`, `brush` or `orchestra`, or by its number among a bank's kits,
from 0 to 127, as in `kit sampled 25`. It has all six drums, the clap,
the open hat and the cymbal with the rest, and a closed hat closes its
open one. Its drums go through what the drums go through: each has its
`level`, and all of them the `drive`, the `crush`, the echo and the room
of `[sound drums]`, and `pump` follows its kick.

As a sampled instrument does, such a kit needs a bank that holds it.
Without one, or with a bank that lacks that kit, the rhythm box plays,
`box` unless another kit is named after it: `kit sampled power hard` is
the `hard` box without a bank. A piece is never silent for want of one,
and `play` says as it starts which of the two plays. A drum set apart
may be read from a bank as well, a kick of one kit under the snare of
another: `kit sampled room` in `[sound snare]`.

```text
[sound drums]
kit sampled power hard
drive 0.4

[sound snare]
kit sampled room
```

**The rest of a kit, on a line.** A kit has more drums than the six that
have a grid: its toms, a ride cymbal, and others. A line plays them when
its instrument is the kit, `instrument sampled kit room`: each note is
then one of the kit's keys, a drum a key, and its length is not heard,
a drum being struck and left to ring. Every kit keeps the same drum on
the same key, as General MIDI lays them out. The toms, from the lowest
to the highest, are `f2`, `g2`, `a2`, `b2`, `c3` and `d3`; the ride
cymbal is `d#3` and its bell `f3`, a second cymbal `a3`, a splash `g3`.
A drum is struck as hard as the line's `strike` and the note say: a kit
is recorded to be struck hard, so `strike 0.8` is a fair start, an
accent (`!`) then landing on its hardest recordings. As with any
sampled instrument, `or` names what plays without a bank, a tom of the
engine's own:

```text
[sound lead2]
instrument sampled kit room or tom-deep
strike 0.8

[fill]
bars 1
lead2: -:12 d3! b2 a2 f2! |
```

**A drum set apart.** Each drum has a block of its own, by the name of
its track: `[sound kick]`, `[sound snare]`, `[sound hat]`, `[sound clap]`,
`[sound open]` and `[sound crash]`. It has two settings:

- `level`, from 0 to 2 and 1 by default, is how loud that drum is beside
  the others, under the level of the drums. It is a number, and a curve
  moves it: `open.level: 1 > 0.4` turns the open hat down through a
  section. It comes after what drives the drum and wears it, so a drum
  turned down is the same drum, quieter.
- `kit` takes that drum from another kit than the drums': a kick from the
  long low box under a snare of the usual one, a hat from the recorded
  kit over both. Without it a drum is of the drums' kit. The clap, the
  open hat and the cymbal are a box's, so theirs is neither `recorded`
  nor `hand`.

```text
[sound drums]
kit box
drive 0.4

[sound kick]
kit deep
level 1.2

[sound hat]
kit recorded
level 0.7
```

The rest is the drums', all of them together: one `drive`, one `crush`
and one `downsample`, one share of the echo and of the room. A drum has
none of those to itself.

`pump`, from 0 to 1 and 0 by default, makes the bass, the strings and the
pad give way under each kick and come back before the next: the breathing
of a groove mixed that way. At 1 they drop by 14 dB for a moment; at 0.3
it is felt more than heard. It follows the `kick` grid whatever the kit,
and a kick silenced by `level 0`, the drums' or its own, still pumps,
which gives the breathing without the drum. It is a number:
`drums.pump: 0 > 0.6` brings it in over a section.

Each synthesiser says how much of that it takes, with a `pump` of its
own: 1 for the bass and the pad unless told, all of it, and 0 for the
sequences and the leads, which play through the kick. `pump 1` in
`[sound sequence]` makes a riff breathe with the bass under it, and
`pump 0` in `[sound bass]` holds a bass still while the pad gives way.
What a line has already sent to the echo comes back as it was: its
repeats do not give way. The strings always take all of it, and one of
the five lines given an instrument takes none. A
[line of the piece's own](#lines-of-the-pieces-own) takes the share its
block says, whoever plays it.

Every machine thus has a `level`, and together they are the mix of the piece:
the balance between the strings, the sequence, the bass, the lead and the
drums. The wind has its own, the `wind` of each section. A level is a
multiplier: 0.5 is half as loud, about 6 dB less; 2 is twice as loud, about
6 dB more. Changed while the piece plays, a level glides to its new value.

### An instrument in place of a synthesiser

A line of single notes, `sequence`, `bass`, `lead`, `sequence2` or `lead2`,
is played by its synthesiser unless its sound block names an instrument.
The line is written as before, motifs and all; only what sounds it changes.

```piece
format 1
title A cello sings
tempo 72
key d minor

[motif theme]
5:6 1':2 3':4 2':4 | 1':12 -:4 |

[sound lead]
instrument sampled cello
level 1.2

[sound sequence]
instrument kalimba

[only]
bars 4
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
lead: theme theme down 2
sequence: d4:2 a4:2 d5:2 a4:2 f4:2 a4:2 d5:2 a4:2
```

| Written | What plays the line |
| --- | --- |
| `instrument sampled cello` | a sampled instrument, by its name or its General MIDI number, from the bank given with `--soundfont`: the names are those a part takes, under [Generated pieces](#generated-pieces) |
| `instrument sampled cello or vibes` | the same, and what plays when there is no bank |
| `instrument marimba`, `vibes`, `kalimba`, `bowl` | one of the engine's struck instruments |
| `instrument tom`, `tom-taut`, `tom-deep` | a tom, made the same way: each note of the line is a drum, low or high |
| `instrument snare`, `snare-deep` | a snare drum, a skin over wires |
| `instrument cymbal`, `cymbal-wash` | a cymbal: a long note is a crash |
| `instrument hat` | a closed hat, on a line of notes |
| `instrument keys` | the recorded electric piano of the lofi style |
| `instrument piano` | the engine's own piano: a grand measured note by note on a recording, and played from the table of its partials |
| `instrument ensemble` | a string machine of the line's own |
| `instrument recording break` | a recording the engine did not make, called by a name of the piece's own; its file is given with `--recording break=FILE.wav`: see [A recording from outside](#a-recording-from-outside) |
| `instrument synthesiser` | its own synthesiser: for a second lead or sequence, which otherwise takes the instrument of the first |

**A piece still plays without a bank.** A sampled instrument that cannot be
played, for want of a bank, of that instrument in it, or of the `soundfont`
feature, gives way to the instrument named after `or`; with none named, the
line is played by its synthesiser, set as its block sets it. Write the
block for both: the synthesiser is the piece's own version of the line. The
`play` example says at the start what plays each such line.

A line written for a piano says `instrument sampled piano or piano`: the
bank's piano where there is one, and the engine's own where there is none.

What the block says still counts, as far as an instrument can take it:

- `level` is the line's level, and a curve moves it: `lead.level: 0.6 > 1.2`.
  A note marked `!` or `?` is played harder or softer, which on a recorded
  or a struck instrument is brighter or duller and not only louder.
- `strike` says how hard the line is played, apart from its level: see
  below.
- `reverb` is its share of the reverberation.
- `vibrato` and `vibrato_rate` make it waver; on a sampled instrument the
  vibrato is the bank's own, deeper as the setting grows. The lead has one
  unless told otherwise: write `vibrato 0` for none.
- `attack` and `release` are the times a note of the `ensemble` takes to
  rise and to die away. A recorded note has its own.

**How hard, and how loud.** An instrument has no level of its own: a note
is as loud as it is played hard, and brighter with it. So the `level` of a
line on an instrument is how hard it is played, and nothing else. A line
cannot be made louder than its hardest note, and a note that is held does
not follow a curve: it was struck once.

`strike` sets the two apart. With it, `strike` is how hard the line is
played and `level` is how loud it is, its place in the mix, as a
synthesiser's is:

```text
[sound lead]
instrument sampled cello
strike 0.7
level 1.6
```

That cello is played softly, dark and close, and stands well forward. A
`strike` of 1 is as hard as a `level` of 1 plays the line, so `strike 1`
beside `level 1` changes nothing. On an instrument of the bank a note of
usual strength is played as hard as can be from a `strike` of 1.25, and an
accented one from 0.83: above that nothing more comes of it.

Both are numbers, and curves move them. `lead.strike: 0.6 > 1.2` plays
each note harder than the last. `lead.level: 0.4 > 1.6` turns the line up
as it goes, a held note with it: this is how a recorded note is made to
grow. Changed while the piece plays, a level glides to its new value, as a
synthesiser's does.

Without a `strike`, or with `strike 0`, a line is played as it always
was. And where the line falls back on its synthesiser, for want of a bank,
the strike is not used: a synthesiser's level is its place in the mix
already.

In a piece that names a [tuning](#tuning), a line that asks the bank for
its instrument stays on the keyboard's equal steps, as the bank is,
whatever plays it in the end: the instrument, the one named after `or`, or
the line's synthesiser. A piece is not in one tuning where there is a bank
and in another where there is none. A line given one of the engine's own
instruments follows the piece's tuning.

The equaliser is the block's too: `eq` and `eq_gain` raise or dig a bell
in what the instrument sounds, as they do in a synthesiser. A recorded
voice that is dull is opened this way.

The rest belongs to the synthesiser and does nothing to an instrument: the
filter, the wave, the vowel, the slow oscillator, drive, `crush`,
`downsample` and chorus. The
tape echo is the machines': a line on an instrument is not in it. A slide,
`~`, is played as a plain note. And the instrument is chosen for the whole
piece: saved while the piece plays, a change of instrument is refused, as a
change to the parts is, and the piece is played again to hear it.

### Chords on a line

A synthesiser plays one note at a time. An instrument holds several, and a
line that one plays may write a chord as the strings and the pad do, its
notes between square brackets and then its length:

```piece
format 1
tempo 60

[sound lead]
instrument sampled piano or piano

[sound bass]
instrument sampled piano or piano
length 1

[only]
bars 2
lead: [f4 a4]:8 [e4 g4]:8 | [d4 f4]:8 [d4 f4]:8? |
bass: [f2 c4]:8 [c3 c4]:8 | [d3 a3]:8 [bb2 bb3]:8 |
```

Two hands of a piano, each on a line: four voices in two lines.

- A chord holds up to six notes, each written once. They are struck
  together, and each is a note of the line like any other: `uneven` and
  `loose` move them one by one, as a hand does.
- A mark of strength follows the chord and is for all of it:
  `[d4 f4]:8?`. A voice to bring out is written on another line.
- Notes and chords mix on a line: `g4:4 [b3 d4 g4]:12`.
- A `~` does not stand before a chord.
- A chord is refused on a line that a synthesiser plays, or would play
  where there is no bank. The line names one of the engine's own
  instruments, or a sampled one and what stands in for it, as in
  `instrument sampled piano or piano`. The pad and the strings are where a
  synthesiser plays chords, and so is a
  [line of the piece's own](#lines-of-the-pieces-own), which has a few
  notes to itself: a sampled instrument on such a line needs no `or`,
  and its chords fall on the line's synthesiser where there is no bank.

### The strings on an instrument

The strings' chords are the string machine's, unless their sound block
names an instrument as a line's does. The chords are written as before, on
the `strings` track; only what sounds them changes.

```text
[sound strings]
instrument sampled choir or ensemble
strike 0.8
level 0.6
```

- Each chord is struck at once and held for as long as it is written, where
  the string machine holds one until the next. A rest lets it go.
- `level`, `strike` and `reverb` are what a line's are: without a `strike`
  the level is how hard the chords are played, and with one it is their
  place in the mix. Curves move them, as in `strings.level: 0.2 > 1`.
- At the same `level`, an instrument stands about where the string machine
  stood: a level the piece already gives its strings, or moves by a curve,
  still means what it meant. Give the block a `strike` and leave its level
  as it was.
- `eq` and `eq_gain` are their equaliser, whatever plays them.
- `tone`, `vowel`, the phaser and the share of the echo are the string
  machine's, and do nothing to an instrument.
- Without a bank the chords fall on the instrument named after `or`, and
  with none named on the string machine, set as its block sets it.
- It takes none of the five lines: a piece whose lines are all in use has
  its chords on an instrument all the same.

The pad is still a synthesiser's alone.

### The pedal

The pedal of a piano lifts its dampers: a note goes on ringing once its key
is let go, until the pedal comes up. A section writes it as a track of its
own, `pedal`, in spans: `ped` and a length is the pedal held down for that
long, and a rest is the pedal up.

```piece
format 1
tempo 66

[sound lead]
instrument sampled piano or piano

[sound bass]
instrument sampled piano or piano
length 1

[only]
bars 2
lead:  b4:6 a4:2 g4:4 d5:4 | d5:4 a4:8 -:4 |
bass:  g2:2 d3:2 g3:2 b3:2 d4:2 b3:2 g3:2 d3:2 | d3:2 f#3:2 a3:2 d4:2 f#4:2 d4:2 a3:2 f#3:2 |
pedal: ped:16 | ped:12 -:4 |
```

The left hand is one line of eighth notes, and the pedal holds them through
the bar. In the second bar the right hand plays a second voice under a note
the pedal is holding, and the pedal comes up for the last beat.

| Written | Meaning |
| --- | --- |
| `ped:16` | the pedal down for a bar |
| `ped:8 ped:8` | a change of pedal on the half bar: what was ringing stops, and what is struck there is held |
| `-:4` | the pedal up for a beat |
| `pedal: ped:16`, and nothing more | the pedal changed on every bar of the section: a short track repeats |

- While the pedal is down, a note whose key is let go rings on as its
  string does. It is damped when the pedal comes up, as it is without a
  pedal when its key is let go. A note let go just as the pedal changes is
  not carried into the next.
- It is a track like the others: counted in steps and parts of steps,
  checked by the bar lines, taken with `like` and `as` and left out with
  `without`. It has one version: an `or:` is refused.
- It is for what has a pedal: the engine's `piano`, the pianos and the
  electric pianos of a bank, and `keys`. A line on a synthesiser or on
  another instrument does not hear it, nor do the strings, the pad, the
  drums and the generated parts.
- It does not reach past its section: it comes up where the section ends.
- It falls on the step: `late`, `loose` and `uneven` do not move it.
- On the engine's `piano`, the strings that were not struck answer those
  that were for as long as the pedal is down, as a piano's do with its
  dampers off: quietly, and they stop where the pedal changes or comes
  up. A bank's piano and `keys` let their notes ring and do nothing else.
  There is no half pedal.

### A recording from outside

A line may also be given a recording the engine did not make: a beat
taken from a record, a word, a noise. The piece calls it by a name of its
own, and does not say where it is:

```text
[sound sequence]
instrument recording break
```

Whoever plays the piece gives the file that goes by that name, as a bank
is given: `--recording break=FILE.wav` on `play` and on `render`, once
for each recording the piece has. A name is one word of letters without
accents, digits, dashes and underscores, twenty-four at most. The file is
a WAV of 16-bit PCM, at any rate. Two channels are mixed down to one, and
it is heard from the middle.

**A piece still plays without it.** Nothing of the engine's can stand in
for a sound from outside: a line whose recording was not given is silent,
the rest of the piece plays as written, and the `play` example says at
the start which line is silent and what to pass. The piece file is read
all the same, with or without its recordings.

The notes of the line say how the recording is played.

- **The note is the pace.** Middle C, `c4`, reads the recording as it was
  made. A note above it reads faster, and so higher: `c5` is twice as
  fast, and over in half the time. A note below it reads slower and
  lower. The tuning of the piece does not move it.
- **Its length cuts it.** A note sounds for all its written length, where
  a sequence left to itself is detached, and has died away by the time it
  ends, so that nothing of what follows in the recording is heard under
  the next note: `release` is the seconds it takes to die, a hundredth at
  least. `length` shortens it, as it does any line. A recording that ends
  before its note simply ends.
- **`from` says where it starts**, in seconds into the recording, 0 unless
  told. Each note starts there again. A note that starts inside the
  recording comes in over the line's `attack`, a thousandth of a second
  at least: a cut at once clicks wherever the sound is not at rest. Keep
  it that short where the cut falls on a stroke, which a longer one would
  blunt. A note that starts where the recording does is what was made.

`from` is a number, and a curve moves it. A note takes the curve where it
starts: `sequence.from: 0.6 > 5.4` under sixteen notes starts each a
sixteenth of the way further into the recording than the one before, and
a curve that comes down plays those slices last first. No note starts at
the end of a section, where a curve ends: the last note of sixteen is at
fifteen sixteenths of the way.

```text
[sound sequence]
instrument recording break
from 0.6
attack 0.001
release 0.01

[again]
bars 2
sequence: c4:8 c4:8 | c4:4 c4:4 c4:2 c4:2 c4 c4 c4 c4 |
```

`level` is how loud it is: at 1, a note of usual strength plays the
recording as loud as it was made, and a note marked `!` or `?` plays it
louder or softer and no brighter. A recording has no hardness, so a
`strike` only turns it up or down as `level` does. `reverb` is its share
of the reverberation, a `cloud` laid beside it is made of grains of the
recording, and `vibrato` makes its pace waver as a tape's does; on a
lead, which has one unless told, write `vibrato 0`. It goes through what
the whole piece goes through on its way out.

**Slices.** `slices` cuts the recording into so many equal parts, from
where its notes start, which `from` says, to its end. The note is then
the slice, and no longer the pace: `c4` is the first, `c#4` the second,
each semitone up the next, and each is read as it was made. A note
that names no slice, below `c4` or past the last, is silent. A note
longer than its slice reads on into the next. Two bars cut into sixteen
are sixteen eighth notes, to be written in any order:

```text
[sound sequence]
instrument recording break
from 0.6
slices 16

[beat]
bars 2
sequence: c4:2 c4:2 d4:2 c#4:2 f4:2 d#4:2 d4:2 d#5:2 | c4:2 c#5:2 bb4:2 a4:2 c4:2 c4:2 d5:2 d#5:2 |
```

**Backwards.** A `~` before a note, which on a synthesiser is a slide,
reads the recording backwards for that note: the stretch the note would
have read forwards, its last moment first. `~d4:2` is the third slice
turned round, and `~c4:32` two bars of it from their end. It comes in
over the line's `attack`, as any note that starts inside a recording.

A [chord](#chords-on-a-line) on such a line reads the recording at as
many paces at once, or as many slices, and the [pedal](#the-pedal) does
nothing to it.

A recording has no tempo the engine knows: one made at the tempo of the
piece falls on its bars, and any other does not.
`crates/ambient/examples/scores/recording-break.txt` plays two bars of the engine's own
drums, rendered to a file, in each of these ways, and
`recording-slices.txt` cuts them into slices and turns some round.

### A line through a recorded voice

A synthesiser line may be heard through a voice that was recorded: the
line gives the pitch and the voice the articulation, so that the notes of
the line say what the voice said. It is a vocoder. The voice need not
sing, nor be in tune: nothing of its pitch is kept, only where its mouth
was, and when it was silent.

The sound block of the line names the recording, as a line that plays
one does, by a name of the piece's own:

```text
[sound lead]
wave saw
voices 7
detune 22
spoken recording lala
from 2

[break]
bars 8
lead: e4:4 g4:4 a4:8 | a4:2 g4:2 e4:4 d4:8 | …
lead.vocoder: 1 > 1
```

Its file is given in the same way: `--recording lala=FILE.wav` on `play`
and on `render`, a WAV of 16-bit PCM. `spoken off` takes the voice away
from a second line, which has its first's unless told.

[A line the piece declares](#lines-of-the-pieces-own) names its voice
in its own block, `[line choir]`, and its curve by its own name,
`choir.vocoder: 1 > 1`. Declared `like pad`, it is chords that the
voice says.

**A piece still plays without it.** A line whose voice was not given
sounds as it is written, whatever its `vocoder` says, and the `play`
example says so at the start, with what to pass.

- **`vocoder` is how much of the line the voice takes**, 0 unless told:
  a piece names its voice once, and a section that wants it writes a
  curve, `lead.vocoder: 1 > 1` to hold it there, `0 > 1` to bring it
  in. At 1 the line is silent wherever the voice is; in between, what
  is left of the line as written holds under it.
- **The voice starts with the section**, `from` seconds into its file,
  and starts there again each time a section starts: one that comes
  round says it again. A take spoken over a count-in and the bars of a
  passage is one stretch of sound that was made against those bars, and
  the section is what has bars: write the notes of the passage in one
  section as long as the take, and set `from` to where its first bar
  starts in the file. A curve gives a section another place in the same
  file, `lead.from: 18 > 18`: write the same value twice, since a place
  that moves reads the voice at another pace than it was made. A voice
  that ends before its section leaves the line silent.
- **The line should be bright and held.** The voice can only keep or
  take away what the line has: a sawtooth, or a wall of them with
  `voices 7`, has every harmonic to give, where a sine has one and says
  nothing. Open its `cutoff`, and join its notes, with `length 1`: the
  silences are then the voice's.
- **How loud the take was made does not count.** It is brought to one
  level where it speaks before it is followed, and the line through an
  open vowel is about as loud as the line as written.

`bands`, `follow` and `consonants` are in the [table](#sounds) above.
The voice comes before the rest of the sound: what the line is worn by,
its `level`, its place, its chorus, its echo and its share of the
reverberation are those of the line the voice shaped.

The engine reads no tempo from a recording: a voice spoken at the tempo
of the piece falls on its bars, and any other does not.
`sketches/vocoder.txt` plays a phrase as written, through a
voice, half through it, and in few bands, in many, and followed slowly.
Its voice is the engine's own, a synthesiser through a mouth, rendered
to a file by `vocoder-voice.txt`.

## Curves

A curve makes a setting move during a section instead of holding still: a
filter that opens over eight bars, a level that rises, a wind that dies
down. This slow movement is most of what keeps sustained music alive.

A curve is written in a section, as the setting it moves and the values it
travels through:

```text
sequence.cutoff: 300 > 900
strings.level: 0 > 1 > 0.6
wind: 0.9 > 0.2
```

- **What it moves** is a machine and one of its settings, joined by a dot:
  any setting of any `[sound …]` block, such as `lead.cutoff`,
  `bass.level`, `strings.tone` or `drums.level`, or of a `[line …]`
  block, by the line's name. `wind` alone moves the
  section's wind, `tempo` its [tempo](#a-tempo-that-moves), `dull` and
  `thin` what the whole piece is heard through, and `room` and `echoes`
  what comes back to it: [see below](#the-whole-piece-dulled-or-thinned).
  `intensity` and `density` move the mood of a piece that has loops or
  a band: see [A long piece](#a-long-piece).
- **Where it goes** is two or more values separated by `>`. The first is
  where the setting stands when the section starts, the last where it
  stands when the section ends, and it moves between them in straight
  lines.
- **More than two values** are spread evenly over the section. With three,
  the middle one is reached half way through. To hold a value before
  moving, write it twice: `300 > 300 > 900` stays at 300 for the first half
  and opens during the second.

Each value must be within the setting's range, and a section may have one
curve for each setting.

A curve holds for its section only. In a section that has no curve for a
setting, the setting is back at the value its `[sound …]` block gives it,
or its default. A filter left wide open at the end of one section therefore
closes at once when the next begins, unless the next starts a curve from
where the last one ended:

```piece
format 1
title Opening
tempo 100

[sound sequence]
cutoff 500

[rise]
bars 8
strings: [d3 a3 d4 f4]:64 [bb2 f3 bb3 d4]:64
sequence: d4:2 a4:2 d5:2 a4:2 f4:2 a4:2 d5:2 a4:2
sequence.cutoff: 300 > 1500
strings.level: 0.3 > 1
wind: 0.8 > 0.2

[fall]
bars 8
strings: [g2 d3 g3 bb3]:64 [a2 e3 a3 c#4]:64
sequence: g3:2 d4:2 g4:2 d4:2 bb3:2 d4:2 g4:2 d4:2
sequence.cutoff: 1500 > 500
```

Here the filter opens through the first section and closes through the
second, ending on the 500 its sound block gives it, so nothing jumps when
the piece comes round again.

A level set by a curve replaces the level of the sound block for that
section: it does not multiply it.

### The whole piece, dulled or thinned

Two curves have no machine before them, and are for everything the piece
sounds at once, its room and its echo with it: a passage heard as from
the next room, or as down a telephone, and then let open.

```text
[far]
bars 4
dull: 400 > 400 > 20000
thin: 500 > 20
```

- `dull` is the hertz above which the piece is taken away, from 100 to
  20000. At 20000 nothing is.
- `thin` is the hertz under which it is taken away, from 20 to 8000. At
  20 nothing is.

Both together leave what lies between them. Each is gentle, with no peak
where it cuts. A section that has no such curve hears the piece whole,
whatever the section before it did: the filter lets go over a few
hundredths of a second, so the change is a quick sweep and not a click.
To hold one still through a section, write its value twice:
`dull: 800 > 800`.

### The room and the echoes, shut

Two more curves have no machine before them. They say how much comes
back to the piece from its reverberation and from its echoes, the
tape's and each synthesiser's own, from 1, all of it and the default, to
0, none:

```text
[stop]
bars 1
room: 0 > 0
echoes: 0 > 0
```

What each sound sends there is not changed: these shut what comes back,
tails and all, for the whole piece at once. A bar with both at 0 is the
band close by and dry, where the bar before it rang; a curve from 0 to 1
lets the room back in. The change takes a few thousandths of a second,
so it does not click.

Shut, the room goes on unheard: let back, it is what it would have
been. So do the echoes, but what they would have sent to the room while
they were shut was not sent. A section that has no such curve hears all
of both.

### What was just heard, said again

A section may say again a slice of what was just heard: the whole piece
as it sounded, not one of its tracks. It writes it as a track of its own,
`again`, in spans: `x` and a length says again that many steps, and a rest
is the piece playing on.

```text
[fill]
bars 1
kick:  x...x...x...x...
again: -:8 x:4 x:2 x:2
```

- The first span of a run says the steps just before it: `x:4` on the
  third beat is the second beat again.
- A span that follows another without a gap says the start of that same
  slice, for its own length: `x:2 x:2` after it is the first half of that
  beat, twice. Shorter and shorter, a slice stutters.
- A span longer than its slice says it round again.
- The piece plays on underneath, unheard, and where the saying is over it
  is where it would have been: nothing is late.

What is said is what was heard, the room and the echo with it, and the
change into a slice and out of it is eased over a thousandth of a second
or so, so that it does not click. A slice is four seconds at most. The
track repeats as any track does, has one version, and takes no `!` or
`?`.

### A tempo that moves

`tempo` is a curve like the others. It is how a piece broadens before its
last chord, or presses on toward what follows:

```text
[close]
bars 4
tempo: 104 > 104 > 80
```

The section starts at 104 beats a minute, holds there for its first half
and has slowed to 80 by its end. Each value is a tempo, from 20 to 300.

The tempo is read a step at a time: each step is as long as a sixteenth
note is at the tempo the curve has reached. A bar that slows is longer
than the bar before it, and a note held through it lasts as long as the
steps it is written for. What is counted in steps slows or quickens with
it: the drums, a swing, the echo's time and a slow oscillator whose pace
is a `turn`. The tape echo follows as a tape does, its repeats bending in
pitch a little while its time changes.

A section whose tempo moves starts at the first value of its curve, and
says its tempo that way only: a `tempo` line written after the curve is
refused. Taken with `like`, the curve comes with the section, and a
`tempo` line or another curve takes its place. The next section starts at
its own tempo: to go on from where a curve ended, give it that tempo.

## Generated pieces

A piece need not be written note by note. A *generated* piece says who
plays, in which register and for how long, and the engine works the notes
out. It is the tape-loop method of Brian Eno's « Music for Airports »: each
loop holds a little music and a long silence, no two loops are the same
length, so they never line up the same way twice, and the harmony drifts
under them one note at a time. Such a piece has no tempo, no sections and no
end.

The ambient style the engine plays when it is given no piece is itself such
a file, [`styles/ambient.txt`](../styles/ambient.txt): copy it and change a
number to hear what the number does.

```piece
format 1
title Still water

# Long notes in the middle of the keyboard.
[part body]
loops 5
register c3 c6
notes consonant
level 0.14
loop 22 41
hold 2.5 6
attack 0.6 1.3
release 1.5 2.6

# Slow snippets of melody, three or four notes each.
[part phrase]
loops 2
figure phrase 3 4
contour wander
spacing 1.4 2.8
register c4 c6
level 0.11
shyness 0.3
loop 29 47
hold 0.9 1.8
attack 0.15 0.35
release 1.2 2

# The root, an octave under it, and its fifth.
[drone]
layer -12 2 0.1
layer 0 3 0.12
layer 7 4 0.07
```

A generated piece is made of `[part NAME]` blocks and, usually, one
`[drone]` block. With nothing else it has no tempo and no sections; it can
also have sections written over it, which is described
[further down](#loops-beside-written-sections).

Each loop of a part is cast once, when the piece starts: its length, its
note or phrase, where it sits between left and right. Where a setting takes
two numbers, they are the smallest and the largest value a loop may be
given, the smaller first; one number alone means every loop gets that value.

| Line of a part | Meaning | If left out |
| --- | --- | --- |
| `loops 5` | how many loops the part has, 1 to 32 | required |
| `register c3 c6` | the lowest and highest note the loops are given, at least an octave apart. A loop then plays the note nearest to its own that the harmony allows, which may lie outside by six semitones at most | required |
| `loop 22 41` | the length of a loop, in seconds | required |
| `hold 2.5 6` | how long a note is held, in seconds | required |
| `notes consonant` | `consonant`: the notes of the scale that never clash; `colour`: the two that bring tension | `consonant` |
| `level 0.14` | how loud, 0 to 1 | 0.1 |
| `shyness 0.3` | how readily the part falls silent when the piece is sparse; 0 plays almost always, 1 only when it is full | 0 |
| `attack 0.6 1.3` | the time a note takes to rise, in seconds | 0.6 1.3 |
| `release 1.5 2.6` | how quickly a note dies away once let go, in seconds | 1.5 2.6 |
| `figure phrase 3 4` | what a loop holds: `note`, one note, or `phrase` and its fewest and most notes, 2 to 8 | `note` |
| `spacing 1.4 2.8` | the time between two notes of a phrase, in seconds | required for a phrase |
| `contour wander` | the shape of a phrase: `wander` moves by small steps, `arpeggio` runs up or down the chord | `wander` |
| `grid 4` | beside written sections only: the steps a note waits for before it starts, 1 to 64. `4` puts every note on a beat, `2` on a half beat | none: the loop is free |
| `instrument flute` | what the part is played on: one of the fifteen instruments below, or `sampled` and the name of a recorded one | `pad` |
| `squeeze -30 3` | a compressor on the part as a whole: what passes the first number, a level in decibels from -60 to 0, comes out as many times less above it as the second says, from 1 to 20. It evens the notes of a recorded instrument, or two loops of which one plays lower than the other. A third number gives the part back that many decibels, 0 to 24, once evened. The `check` example says where each part stands in those decibels | none: the part is left as played |
| `touch 0.3` | how unevenly the notes are struck: each is softer or firmer than the part's level by up to that share of it, by chance, from 0 to 0.9. On a recorded instrument a softer note is also a darker one, as it is under a hand | 0: every note is struck alike |

**Instruments.** A part plays one instrument, named on its `instrument`
line. The first six are made by the engine for the part; the others are
players that exist elsewhere in the engine, to whom the part hands its
notes:

| Instrument | What it is | Good for |
| --- | --- | --- |
| `pad` | a soft tone whose colour opens slowly as the note is held. The default | the body of a piece |
| `strings` | bowed strings: every harmonic present and restless, with a slight vibrato | long notes, low and middle |
| `flute` | nearly a pure tone, with air in it and a slow vibrato | slow phrases, high |
| `reed` | a hollow tone, like a clarinet or a held organ stop | a second voice under the others |
| `glass` | a struck glass or a small bell: a pure tone under bright partials that are not in tune with it | a glint, high up |
| `pluck` | a plucked string, a harp or a kalimba: bright at once, then dark | phrases and arpeggios |
| `keys` | the electric piano of the lofi style, a recording | phrases; anything struck and warm |
| `piano` | a grand piano: measured note by note on a recording and played from the table of its partials, with no recording in it | what is written for a piano: phrases, slow low notes, a chord run through |
| `ensemble` | the string machine of the written pieces: wide and a little grainy | a body with more grain than `strings` |
| `sequence`, `bass`, `lead` | the three synthesisers of the written pieces, each with the patch the piece gives it in its `[sound]` block | a plucked line, a low voice, a singing one |
| `polysynth` | the pad of the written pieces, the synthesiser that plays chords, as `[sound pad]` sets it. It is not `pad`, which is the soft tone above | a body made of several oscillators a note, slow to come and to go; whatever the piece makes of its pad |
| `marimba` | wooden bars under a soft mallet: a round note, soon gone | phrases and arpeggios with a pulse in them |
| `vibes` | metal bars: the marimba's tuning, ringing on | slow phrases; a glint lower than `glass` |
| `kalimba` | a thumbed tine over a small box: a clear note under a high chirp | short figures, middle and high |
| `bowl` | a singing bowl: partials out of tune with one another, each beating slowly | one note now and then, low or middle, left to ring |
| `tom` | a tom: a skin under a stick. The note is the drum, low or high | a fill at the end of a bar; a low pulse |
| `tom-taut` | the same skin stretched by the blow: it starts a little above its pitch and comes down to it | the same, with more of the stroke in it |
| `tom-deep` | a deep skin that falls a long way, as the drum machines of the 1980s made theirs | a fill that is meant to be heard |
| `snare` | a snare drum: a small skin over wires that rattle after the blow | a backbeat with a room of its own; a roll |
| `snare-deep` | the same drum deeper: it rings longer, its wires looser and darker | a backbeat that fills the bar |
| `cymbal` | a cymbal: metal as the drum machines of the 1980s made it, set against recorded cymbals, bright when struck and darker as it dies. Written long it is a crash | a crash on the first beat, with a room of its own |
| `cymbal-wash` | a dark wash of noise: a cymbal heard from far off | a wash behind the rest |
| `hat` | a closed hat: the cymbal's metal from higher up, short, set against a recorded one | a hat finer than a grid's, with accents and a level of its own |

`glass` and `pluck` are **struck**: the note starts at once and dies away on
its own. For them `hold` is how long the note rings, and `attack` is not
used. The others are **held**: the note rises over its `attack`, lasts its
`hold`, and fades over its `release`. `keys` is struck too, but a recorded
note has its own length: `hold` is how long the key stays down. So it is
for `piano`: its note dies away as a string does, and is damped when the
key is let go. A louder part strikes it harder, which is brighter and not
only louder, up to the hardest a key can be struck: above a firm blow a
note gains far more in its high partials than in its first, as it does on
the piano it was measured on.

`marimba`, `vibes`, `kalimba` and `bowl` are struck as well, and made
another way: each is the few frequencies its bar, its tine or its bowl
rings at, woken by a blow. `hold` is how long a note rings, of which wood
takes little and a bowl a great deal; low notes ring longer than high ones.
A louder part is struck harder, which is brighter and not only louder. They
take `brightness`; `breath` and `vibrato` do nothing to them.

`tom`, `tom-taut` and `tom-deep` are made the same way, from the modes of
a round skin, which are not harmonics: a drum has a pitch one can hum,
and the note written is that pitch, so that a line of notes is a row of
toms, `e2` a floor tom and `f3` a high one. A skin struck is stretched by
the blow: `tom-taut` starts an eighth above its pitch at the most and
`tom-deep` half as high again, each coming down in a twentieth of a
second, further for a harder stroke. On a written line a tom is apart
from the three drums of the grids: it has its own level and its own share
of the reverberation.

`snare`, `snare-deep` and `cymbal-wash` add to the modes a noise that
goes on after the blow: the wires under a snare drum, which rattle for
longer than its skin rings, and a wash. `cymbal` and `hat` have no mode
and next to no noise: the modes of a plate are too many and too close to
be made one by one, and noise alone is heard as hiss. They are six square
waves at ratios nothing tuned would choose, multiplied two by two, with a
top that comes down as the sound dies. A cymbal keeps what is above
2.5 kHz, a hat what is above 6 kHz: a hat is not a cymbal written short,
which is darker than a hat and gone too soon. The colour of each and how
fast it falls are set against recordings, a cymbal for a note of two
bars.

The note written still sets the pitch, of the skin or of the metal: `f#3`
is a snare drum of the usual size, `a3` a cymbal and `c4` a hat. How long
a note is written is how long it rings, as for every struck instrument,
and for a cymbal that is the whole of it. A hat is as short as it can be
for any note under a fifth of a second, and rings on when written longer.
For a cymbal that only opens a section, the `crash` of the grids takes no
line; it is a wash of noise, not this metal. The instruments are for what
a grid cannot write. A snare on a line of its own can be far in the room
while the kick of the grid stays dry, and it can roll, in notes shorter
than a step, where a grid has one stroke a step.

A part can set its instrument, with three lines of its own:

| Line of a part | Meaning | If left out |
| --- | --- | --- |
| `brightness 0.5` | how bright the instrument is, from 0 to 2: under 1 is darker, over 1 brighter | 1, as the instrument is made |
| `breath 1.5` | how much air, bow or mallet is heard, from 0 to 2 | 1 |
| `vibrato 8 5.5` | a vibrato of the part's own: its depth in cents, 0 to 50, and if wanted its rate in hertz, 0.5 to 12. `vibrato 0` takes it away | the instrument's: the flute and the strings have one |

The players take them too, each in its own way. `brightness` turns up or
down what `keys`, `piano` and `ensemble` have above 800 Hz, and opens or
closes the filter of a synthesiser. `vibrato` bends the pitch of `keys` and
`ensemble`, and does nothing to `piano`; on a synthesiser it takes the
place of the patch's own, and its rate is the synthesiser's. `breath` is
for the first six only.

A synthesiser played by a part is the piece's: write a `[sound lead]` block
to shape it, as for a written track. It sounds up to four notes of the part
at once.

Whatever plays it, a part is placed around the listener for headphones.

**Sampled instruments.** A part can also be played on a real instrument,
recorded: `instrument sampled cello`. The recordings come from a
*SoundFont*, a bank of instruments in a file of its own (`.sf2`), which the
engine does not ship: it is handed one when it plays, with `--soundfont
FILE.sf2` on the examples.

```bash
cargo run -p traceline-score --release --features playback,soundfont --example play -- --piece target/ambient/score-pack/pieces/chapel.txt --soundfont path/to/a-bank.sf2
```

The names understood are `piano`, `electric-piano`, `harpsichord`, `celesta`, `glockenspiel`, `music-box`, `vibraphone`, `marimba`, `tubular-bells`, `organ`, `accordion`, `guitar`, `steel-guitar`, `double-bass`, `violin`, `viola`, `cello`, `contrabass`, `tremolo-strings`, `pizzicato`, `harp`, `timpani`, `string-section`, `short-strings`, `choir`, `trumpet`, `trombone`, `tuba`, `muted-trumpet`, `horn`, `oboe`, `english-horn`, `bassoon`, `clarinet`, `flute`, `pan-flute`, `warm-pad`, `halo-pad`, `crystal`. Any other instrument of a general bank is
asked for by its General MIDI number, from 0 to 127: `instrument sampled
105`.

A SoundFont can hold several instruments under one of those numbers, each
in a *bank* of its own, the first being General MIDI's. One in another bank
is written with the bank after a dot, from 1 to 127: `instrument sampled
48.2`.

`short-strings` is in no general bank. Our own makes it of the recordings
of its string section, played so that a short note speaks, and keeps it in
its bank 1 under the section's number, as `48.1`. A general bank lacks it,
and the stand-in plays.

A piece that names sampled instruments **still plays without a bank**. The
switch is automatic, part by part, in four cases: no bank was given, the
bank lacks that instrument, the bank cannot be played at the sample rate in
use, or the engine was built without the `soundfont` feature. The part is
then played by a *stand-in*, one of the engine's own instruments:

- the one the part names after `or`, as in `instrument sampled cello or
  ensemble`;
- otherwise the nearest by family: bowed strings on `strings`, harp and
  guitars on `pluck`, struck metal and wood on `glass`, pianos on `piano`,
  electric pianos and the harpsichord on `keys`, flutes on `flute`, reeds,
  brass and organs on `reed`, voices and pads on `pad`.

A piece file never depends on a bank to be read. The `play` example says, as
it starts, what plays each part, and which parts are stood in for.

Any general SoundFont will do. A bank of our own, a few well-chosen
instruments taken from several, is assembled by `crates/ambient/bank/fetch.sh`
from the recipe beside it, which says what is taken from where.

**A second bank, laid over the first.** `--soundfont` can be given more than
once. Each bank after the first is laid over those before it: an instrument
it holds is played from it, and every instrument it lacks is still played
from the ones under it. This is how an instrument recorded in more detail, a
piano above all, is added without making the first bank heavier: the piece
is written the same, `instrument sampled piano`, and plays with or without
the second bank.

```bash
cargo run -p traceline-score --release --features playback,soundfont --example play -- --piece path/to/a-piece.tlscore --soundfont target/ambient/traceline-ambient.sf2 --soundfont target/ambient/traceline-ambient-detailed.sf2
```

Ours is made from `crates/ambient/bank/detailed.txt`, as its first lines say.

`brightness` and `vibrato` act on a sampled instrument as on the other
players; its vibrato is the bank's own, deeper as the setting grows.
`attack` and `release` are the recording's, and `hold` is how long the note
is kept before it is let go.

**A loop must outlast its own music.** The music of a loop is its phrase,
its hold, and six times its release, which is what a note takes to fade to
nothing. If the longest music a part could be given is longer than its
shortest loop, the piece is refused with the two numbers, so that a loop
never starts again on top of itself. Short loops want short releases.

The drone is the root of the harmony held for the whole piece. Each `layer`
line is three numbers: semitones from the root (`-12` is an octave under,
`7` the fifth), a detune in cents that makes the layer beat slowly against
itself, and a level from 0 to 1. A drone has eight layers at most; a piece
without a `[drone]` block has none. A line `instrument strings` gives the
drone another instrument than the pad: `strings`, `flute` or `reed`, the
ones whose notes can be held for ever.

What the file does not say is decided when the piece is played. The seed
picks the key, the mode and every loop; the same seed gives the same piece.
The atmosphere and the intensity set how dark the mode is and how fast the
harmony moves, and the density how many loops play at once: this is what
`shyness` answers to.

A piece of loops alone is read once. The player does not reload it when
the file is saved: play it again to hear a change.

### Loops beside written sections

A piece may have both: parts and a drone, and sections with written tracks.
The loops then play through the whole piece, under and around what the
sections write, and each section says what it adds: nothing, a hat, a beat
and a bass. This is how an ambient piece takes on a small rhythm for a
while and lets it go.

```piece
format 1
title Loops and a beat
tempo 72
key a minor
play still walk

[part body]
loops 5
register c3 c6
loop 22 41
hold 2.5 6

[part glint]
loops 3
grid 4
register c6 e7
shyness 0.15
loop 23 37
hold 0.8 2
release 1.8 3

[drone]
layer -12 2 0.1
layer 0 3 0.12

[sound drums]
kit recorded
level 0.6

# The loops alone.
[still]
bars 16

# A soft beat and a bass: the glint steps back, the drone makes room, and
# the loops follow the chords, which nothing plays.
[walk]
bars 16
parts body:0.8 glint:0.4
drone 0.35
chords: [a2 c3 e3]:32 [f2 a2 c3]:32 [d2 f2 a2]:32 [e2 g2 b2]:32
kick: x.........x.....
hat: ..o...o...o...o.
bass: a1:10? -:6 | a1:10? -:6 | f1:10? -:6 | f1:10? -:6 | d2:10? -:6 | d2:10? -:6 | e2:10? -:6 | e2:10? -:6 |
```

Such a piece **must name its key**, with a `key` line at the top: written
notes are in a key, and loops left to find their own would be in another.
The key is a note and a scale, as in `key a minor` or `key f# dorian`; the
scales are listed under *Scales* below.
With a key, the harmony no longer drifts: the loops stay in that scale for
the whole piece, and the drone holds that root, unless a section names a
key of its own: see [A long piece](#a-long-piece). A piece of loops alone may
name its key too; it then stops drifting as well.

**Scales.** A key names one of these:

| Scale | Its notes, from C | What it is |
| --- | --- | --- |
| `lydian` | C D E F# G A B | major with a raised fourth: the brightest |
| `major` | C D E F G A B | |
| `mixolydian` | C D E F G A Bb | major with a flat seventh |
| `dorian` | C D Eb F G A Bb | minor with a bright sixth |
| `minor` | C D Eb F G Ab Bb | the natural minor |
| `phrygian` | C Db Eb F G Ab Bb | minor with a flat second: the darkest |
| `harmonic-minor` | C D Eb F G Ab B | minor with its leading note, so that the chord on the fifth is major |
| `melodic-minor` | C D Eb F G A B | minor with its sixth and seventh raised |
| `phrygian-dominant` | C Db E F G Ab Bb | a major chord over a flat second |
| `pentatonic` | C D E G A | five notes, none a semitone from another: nothing in it clashes |
| `minor-pentatonic` | C Eb F G Bb | the same five from their minor side |
| `whole-tone` | C D E F# G# A# | six notes a tone apart: no fifth, no way home |

The first six are the modes the harmony drifts among when a piece names no
key. Loops and motifs play any of the twelve. The band of a `[lofi]` block
builds its chords in thirds on seven notes, and is refused in a key of five
or six.

`pieces/mirage.txt` is a piece written for one of them, the Phrygian
dominant: its loops find their notes in the scale, one part is kept to its
three tense notes, and its written lines are motifs in degrees, moved with
the chords.

Two section settings say what the generated side does there:

| Setting | Meaning | If absent |
| --- | --- | --- |
| `parts body glint:0.4` | the parts that play in this section, by name; `all` and `none` are understood. A level after a colon, from 0 to 2, makes a part quieter or louder here: 1 is as the part says | all of them, as they say |
| `chords: [a2 c3 e3]:32` | the chords the section is in, spelled note by note or written as degrees of the key. Nothing plays this track: it says where the harmony is | the section's `strings`, if it has any |
| `drone 0.35` | the drone's level here, from 0 to 2, where 1 is as its layers say | 1 |

**The loops follow the chords.** Where a section writes chords, on a
`chords` track or else on its `strings`, a loop that comes round takes the
note of the chord nearest to its own, so that it never holds a note against
the bass. That note may lie outside the part's `register`, by six semitones
at most: the register says which notes the loops are given, and the nearest
note of the chord is taken wherever it is. A cello given the C at the bottom
of `register c2 c4` plays the B flat below it on a chord of B flat. Only the
parts on the `consonant` notes do this; a `colour` part keeps to the scale,
tension being what it is for. Where a section writes no chord, the loops
keep to the scale of the key.

**A loop reads the chords it will be held over.** A note already sounding
when the chord changes is not moved: it rings on over the new chord, as a
held note does on a piano. So a loop chooses with that in mind. Among the
notes of the chord it starts on, it leaves out those that would come to
stand a semitone from a note of a later chord without being one of its
notes: on F major, with C major a bar away, it takes the A or the C and not
the F, which would rub against the E. What counts is the time the note is
held, not the time it takes to die away. Where every note of the chord
would rub, the nearest is taken all the same.

A note that outlasts its section is read on into the section that follows.
Where the order offers a choice there, as in `play a b|c`, the section is
not drawn before its time: the loop reads each of those that may follow,
and takes a note that rubs against none of them.

**A chord by its degree.** On the `chords` track a chord may also be
written as a degree of the key, from 1, the tonic, to 7:
`chords: 1:32 6:32 4:32 5:32`. It is then the four notes that stand on
that degree, every other note of the scale: root, third, fifth and
seventh. In D dorian, `2` is E, G, B and D. Such a line holds in whatever
key the piece is put, and cannot leave it. It needs a `key` of seven
notes. Degrees and chords spelled note by note may share a line. The
strings and the pad are always spelled: they play what is written, and a
degree does not say where its notes sit.

**A part may land on the beat.** Loops know nothing of the tempo, and a
slow pad should not. But a part of short notes sounds loose over a beat:
give it a `grid`, and each of its notes waits for the next step of that
grid before it starts. The loop's own length does not change, so the part
still never repeats in step with the others.

A part left out of a section starts no new note there, and a level given
there is taken by the notes that start there; a note already
sounding dies away on its own, so nothing is cut at the boundary. The drone
takes about two and a half seconds to reach its new level. Where a section
writes a bass, turn the drone down: both sit on the same low notes.

Loops are slow, twenty seconds and more, so give such sections time:
sixteen bars rather than four. A track shorter than its section repeats,
which keeps a long section short to write.

When the file is saved while it plays, the sections are reloaded as for any
written piece. A change to the parts, the drone or the key is not: the
player says so and carries on, and the piece must be played again.

### A long piece

An hour of loops in one key and one mood is known to the ear long before
it ends: no detail comes back, and yet nothing changes. What makes a long
piece is a slower level above the loops, seasons of ten minutes or an
hour, each with its tonic, its mood and its voices. A section says all
three, and its length in minutes:

```piece
format 1
title Four seasons
tempo 60
key d dorian
play morning rain night back
loop morning

[part body]
loops 5
register c3 c6
loop 22 41
hold 2.5 6

[part glint]
loops 3
register c6 e7
shyness 0.15
loop 23 37
hold 0.8 2
release 1.8 3

# Heard a few times in the piece, and never on a beat of its own: a long
# loop that the tides often leave silent.
[part bowl]
loops 1
instrument bowl
register c2 c3
shyness 0.5
loop 700 1100
hold 30
release 3 4

[drone]
layer -12 2 0.1
layer 0 3 0.12

# The tonic is held and the mode drifts, as in a piece of loops alone.
[morning]
minutes 50
key d
atmosphere forest
density: 0.3 > 0.6 > 0.5
parts body glint

# A fifth up, darker, without the glint.
[rain]
minutes 70
key a
atmosphere noir
intensity: 0.4 > 0.8
parts body bowl

# One scale and no drift, for a stretch that stands still.
[night]
minutes 45
key f lydian
atmosphere cave
density 0.25
parts body:0.7 bowl

[back]
minutes 75
key d
atmosphere neutral
density: 0.3 > 0.7
```

**A key of its own.** `key a minor` in a section moves the harmony there
for as long as the section plays: the loops take their notes from that
scale as they come round, and a chord written as a degree is a degree of
that key. Nothing sounding is moved: a note held across the change rings
on, and the drone goes down, is moved to the new tonic once it is silent
and comes back, which takes some twenty seconds. A section that names no
key is in the key of the piece.

The note alone, `key a`, holds the tonic and gives the mode back to the
drift: the harmony then moves among the six modes as the atmosphere and
the intensity have it, as it does in a piece of loops with no key at all.
It is what a long season wants. A section that holds a tonic alone cannot
write degrees, which need a scale.

The `key` line comes before the section's tracks, which are read in it. A
motif written in degrees is read in that key too; a section taken with
`like` keeps the key it was written in. What is spelled note by note
stays where it is written, and a `tuning` stays built on the note it
names. Neighbouring keys make the gentlest change: a fifth apart, or
sharing most of their notes.

**A mood of its own.** `atmosphere`, `intensity` and `density` are what
the player is asked from the keyboard, said by the piece: the atmosphere
brings its modes, its shading and its place, rain or a fire; the
intensity leans the harmony darker; the density says how many loops play.
They are taken up once, as the section is entered, and what is left
unsaid stays as it was, so a mood asked from the keyboard stands until
the next section that names one. `intensity` and `density` may also be
[curves](#curves), and then move for the whole section: the slow tide of
a season.

**A length in minutes.** `minutes 50` takes the place of `bars`: the
section is that long, to the nearest bar at its tempo. A section is 4096
bars at most, which is four and a half hours at sixty beats a minute.

**A voice heard a few times.** A loop may last an hour. A part of one
long loop comes back on its own period; give it some `shyness` and the
tides leave it silent now and then, so that it does not come back like a
clock.

**An end.** A piece comes round for ever unless its header says `repeat
no`. It then ends after the last section of its order: no loop starts
again, the band stops, and the drone, the wind, the place and the air go
down over some twenty seconds while the last notes and the room die away.
Write the last section as an ending, its `density` falling to little, for
the piece to have thinned out before it lets go. `render` then makes the
whole piece, to the second its sound has died, without being told its
`--minutes`. A piece that ends has sections, and no `loop` line.

**Going far into it.** `--from 190:00` works out the piece as it is
there to the last bit, by playing all that comes before unheard: minutes
of waiting, three hours in. `--near 190:00` goes through it without
sounding anything, and plays only the last two minutes before the place:
the same section, the same key and mood, every loop as far into its turn,
in under a minute. It is not the same sound to the bit: a note held from
before those two minutes is missing, and a loop may take another note
than it would have.

## A groove: the lofi style

The third kind of piece is a *groove*: a small band, an electric piano, a
bass and a drum kit, all recorded and heard as from a worn tape. Nothing in
it is a note either. A groove says how the band behaves, and the engine
plays by those rules for as long as it is left to.

The lofi style the engine plays when asked for lofi is itself such a file,
[`styles/lofi.txt`](../styles/lofi.txt). A groove of your own need only say
what it changes: **whatever a groove leaves out is taken from that file.**

```piece
format 1
title Slow hours

# Slower than the shipped style, with a deeper swing, and a melody that
# only comes in when the piece is nearly full.
[lofi]
tempo 60 68
swing 0.2 0.26
melody 0.8

# Shorter phrases of longer chords, opening on the tonic or the sixth.
[lofi chords]
phrase 8
lasts 2:3 4:1
open 1:2 6:1

# Two ways of striking only: on the first beat and the third, or with the
# second one held back.
[lofi keys]
strike x.......x.......
strike x.........x.....
```

A groove is made of up to six blocks. Steps of the bar are written as a
grid of sixteen, like the drums of a written piece: `x` for a step that may
be played, `.` for the others. Degrees of the scale count from 1, the
tonic, so `2`, `5`, `1` is the « two-five-one » of jazz harmony. A *chance*
goes from 0, never, to 1, always. A *weight* says how often one choice is
taken against the others: of `1:3 6:2`, the first is taken three times in
five.

`[lofi]` is the pulse, and who plays:

| Line | Meaning |
| --- | --- |
| `tempo 64 84` | the slowest and fastest tempo a piece may be cast at; one number alone fixes it |
| `swing 0.12 0.26` | how late every second sixteenth falls, as a share of a step, 0 to 0.5: the lilt of the style |
| `bass 0.22` | how full the piece must be, from 0 to 1, for the bass to play |
| `hats 0.34` | the same for the hi-hat |
| `drums 0.46` | the same for the kick and the snare |
| `melody 0.6` | the same for the melody |

The keys always play. How full the piece is, is the density it is played
at, leaned by the atmosphere and the intensity.

`[lofi chords]` is the harmony:

| Line | Meaning |
| --- | --- |
| `phrase 16` | bars in a phrase of chords, 1 to 64, which it may run over; `phrase 16 cut` keeps it to them |
| `returns 0.4` | the chance that a finished phrase is played again rather than replaced |
| `ninths 0.6` | the chance that a chord keeps its ninth, where the scale gives it a major one |
| `open 1:3 6:2` | the degrees a phrase may open on, each with its weight |
| `lasts 2:6 1:1.2` | how many bars a chord may last, 1 to 16, each length with its weight |
| `from 2 to 5:4 1:0.5` | from a chord on one degree, the degrees the next may be built on, each with its weight. One line for each of the seven degrees |

A phrase is at least its bars. The band draws chords, each with a length
of its own, until they fill the phrase, and plays the last to its end:
where a chord lasts one, two or four bars, as in the shipped style, a
phrase runs over by one to three bars four or five times in ten. `cut`,
after the bars, cuts that last chord where the phrase ends: `phrase 8 cut`
is eight bars and no more. Write it where the phrases should open with
sections of as many bars.

`[lofi keys]` is the electric piano. It plays each chord one of two ways,
picked for the chord: it strikes it whole on a few steps of the bar, or
walks through its notes, one every two steps.

| Line | Meaning |
| --- | --- |
| `places g3 c#4 f4 a4 c#5` | where the chord's five notes sit on the keyboard, lowest first: root, third, fifth, seventh, ninth, each in the octave nearest its place |
| `strike x.....x.........` | one way of striking: the steps on which the chord may fall. One line for each way, 32 at most |
| `walk 1 2 3 4 3 2 3 4` | one way of walking: eight notes of the chord, 1 being its lowest. One line for each way, 32 at most |
| `instrument piano` | what the keys are played on: `keys`, the recorded electric piano, or `piano`, the engine's own. Left out, it is `keys` |

When a groove writes any `strike` line, the shipped style's are all
dropped, and the same goes for `walk`.

On `instrument piano` the band plays the same notes, at the same times,
on the engine's piano: a grand in place of an electric piano. It goes on
the same tape and through the same chorus. Two things do not follow it
there. The tape's wobble, `wow`, bends a recording as it is read, and the
piano is not a recording: it stays steady. And it stays in equal
temperament, whatever the piece's `tuning`. Its level beside the electric
piano's was set by measure, on one piece, and not by ear.

`[lofi bass]` has one line, `place c2`: the bass takes each chord's root
in the octave nearest that note.

`[lofi melody]` is the few notes played over the chords. The melody is a
motif of two to four notes, fixed for the phrase and bent to each chord. It
is stated on the first bar of every other chord and may be answered, more
softly, on the second.

| Line | Meaning |
| --- | --- |
| `register d4 b5` | the lowest and highest note of the melody, at least an octave apart |
| `steps x.xxx.xxx.xxx.x.` | the steps on which a melody note may fall, four at least |
| `answers 0.4` | the chance that the motif is answered |
| `answer 0.75` | how loud the answer is against the statement, 0 to 1 |

`[lofi tape]` is what the band is heard through: the tape it is recorded
on, the record it is pressed on, and the chorus of its piano. It is most of
what makes the style sound worn rather than clean.

| Line | Meaning | Shipped |
| --- | --- | --- |
| `wow 1` | how far the pitch wobbles, from 0 to 4: 0 is a perfect machine, 1 about a cent either way, more is a tired one | 1 |
| `saturation 0.35` | how hard the tape is driven, from 0 to 1: the piano and the drums are squeezed and thickened where they are loud; the bass is left clean | 0.35 |
| `hiss 0.25` | how much the tape hisses, from 0 to 1: heard in the silences, not over the music | 0.25 |
| `crackle 1` | how much the record crackles, from 0 to 3: 0 is a clean pressing | 1 |
| `tone 7000` | above this, in hertz, the tape gives less and less back: lower is duller. 1000 to 16000 | 7000 |
| `chorus 0.35` | how much chorus the piano is given, from 0 to 1: a copy of it on a delay that drifts, which doubles it and moves it between the two sides | 0.35 |

A clean recording is `saturation 0`, `hiss 0`, `crackle 0`, `chorus 0` and
`wow 0`; a tape left in the sun is `saturation 0.7`, `hiss 0.5`, `wow 2.5`
and `tone 4500`.

As for loops, what the file does not say is decided when the piece is
played: the seed picks the key, the tempo within its range and every chord;
the atmosphere and the intensity lean the mode. A groove is read once: play
it again to hear a change.

### A band under written sections

A piece may have a band *and* sections. The band then plays through the
whole piece, on the piece's own tempo, and each section says which players
it wants. This is how a lofi piece is given a form: it opens on the piano
alone, fills up, and breathes out again, where a groove alone only gets
fuller or emptier with the density.

```piece
format 1
title Up in the attic
tempo 74
swing 0.2
key d dorian
play alone join full

# The band is the lofi style's, with shorter phrases of chords.
[lofi chords]
phrase 8

# The piano alone.
[alone]
bars 8
wind 0.1
band keys

# The bass comes in, and a quiet hat.
[join]
bars 8
band keys bass hats:0.8

# Everyone.
[full]
bars 8
band all
```

Such a piece gives itself a band with at least one `[lofi …]` block; an
empty `[lofi]` is enough to take the shipped style's as it is. It **must
name its key**, like a piece with loops, and for the same reason. Its
`tempo` is the sections', so the tempo range of its `[lofi]` block is not
used.

One section setting says who plays:

| Setting | Meaning | If absent |
| --- | --- | --- |
| `band keys bass:0.8 hats` | the players of the band in this section: `keys`, `bass`, `hats`, `drums` (the kick and the snare) and `melody`; `all` and `none` are understood. A level after a colon, from 0 to 2, makes a player softer or louder here | all of them |

A player named in a section plays there, however full the piece is: the
entrances of the `[lofi]` block are for a groove alone. A player left out
stops at the bar line, and the others play exactly what they would have
played with it.

The section's own tracks play over the band: a written `lead`, `strings`,
a drum grid in place of the band's `drums`. Where a section writes no
chords, the loops of a piece that also has parts follow the band's.

**The chords.** Left to itself the band draws its chords, as a groove
does, and they pass under the sections: a section played again is not on
the chords it had. A section may write them instead, as degrees of the key
on its `chords` track:

```piece
format 1
tempo 74
key d dorian
play join air

[lofi]

[join]
bars 8
band keys bass hats:0.8
chords: 2:32 1:32 4:32 1:32

# The same band on other chords, the last one left open.
[air]
bars 8
band keys bass melody
chords: 4:32 2:32 5:64
```

The band then plays each bar on the degree written there. The bass takes
its root, the piano the notes the style places on it, and the melody is
bent to it. What a degree does not say stays the band's, as in a groove:
whether the chord has its ninth, whether the piano strikes it or walks
through it, the drums, the notes of the melody. Where the chords are
written, a phrase is one pass of their line: each time the line comes
round, the melody keeps its motif or takes another, as often as `returns`
says. `phrase`, `open`, `lasts` and `from` have no say there.

The band changes chord at the bar line: a chord written for it lasts whole
bars, or the piece is refused. And it follows degrees only. Under a chord
spelled note by note, as during a rest or in a section that writes no
chords, it plays chords of its own.

**Swing.** A piece may say `swing 0.2` at the top: every second sixteenth
then falls that share of a step late, on the written tracks and on the band
alike. From 0, straight, to 0.5; lofi sits between 0.12 and 0.26. Without
the line, a piece with a band swings as its band does, and a piece without
one does not swing. Any written piece may swing, band or not.

**Late and loose.** The swing moves every track alike. What makes a
groove sound played is that its tracks do not sit alike: the hat keeps
time, the snare leans back, the bass answers the kick rather than
striking with it. `late snare 0.12` makes every note of the snare fall
that share of a step after its place, from 0 to 0.4; write one line for
each track that drags. `loose 0.05` lets every note of the piece fall a
little later still, by chance, by up to that share of a step, from 0 to
0.3; `loose hat 0.1` sets it for one track. A step being a sixteenth
note, 0.1 at 90 beats a minute is seventeen milliseconds: a tenth is
felt, a quarter is heard.

```piece
format 1
tempo 86
swing 0.12
late snare 0.16
late bass 0.1
loose hat 0.08

[groove]
bars 1
bass:  d2:6 d2:2 -:4 a1:4
kick:  x... ..x. x... ....
snare: .... x... .... x...
hat:   x.x. x.x. x.x. x.xo
```

The tracks that can be moved are `sequence`, `sequence2`, `bass`, `lead`,
`lead2`, `pad`, `kick`, `snare`, `hat`, `clap`, `open` and `crash`; the
arpeggiator goes with the `sequence`. A note is only ever later, never
early: to have one track ahead, make the others late. Whatever is asked,
a note stays short of the next step. What is loose is drawn from the
seed, so a render is the same twice, and a track made loose changes
nothing of the others.

Where a line writes notes shorter than a step, what falls between two
sixteenths swings by its share: half as late as the second sixteenth if it
falls half way to it. And a note shorter than a sixteenth is never as late
as it is long, whatever `late` and `loose` ask: the note after it would
silence it.

**Uneven.** `loose` is a hand in time; `uneven` is the same hand in
strength. `uneven 0.15` lets every note of the piece be struck up to that
share harder or softer than it is written, by chance, from 0 to 0.5;
`uneven hat 0.3` sets it for one track. The three strengths a note is
written at stay what they are, and each is leant on a little more or a
little less every time. On a sound that changes with how hard it is
struck, the `fm` wave above all, it is heard as colour as much as
loudness: a chord played four times is four chords. A tenth is felt;
past a third, soft notes begin to go missing. It is drawn from the seed
apart from what is loose, so a track made uneven falls where it fell.

## How it is played

A few things the engine does with what is written, worth knowing when
writing:

- **Each synthesiser plays one note at a time.** A new note on `sequence`,
  `bass` or `lead` replaces the one before.
- **The lead joins its notes.** A lead note sounds for its whole written
  length, so two notes in a row with no rest between them are joined, with
  no gap. Put a rest between two notes to separate them.
- **The pitch slides only where it is marked.** A note starts on its pitch
  unless a `~` stands before it. The sequence and the bass have a `glide` of
  0 unless their sound says otherwise, so `~` does nothing on them by
  default.
- **A note slid into is the note before, carried on.** Its filter is not
  struck open again: on a synthesiser that glides, only a note of its own
  has an attack. A filter opening while the pitch travels is a wah, and is
  heard as a quack. Nor is it left where the note before let it fall, or a
  note slid into after a long one would arrive dull and stay behind the
  others: it is brought a little over half-way open, over a quarter of a
  second, as a player leans into a note.
- **The sequence and the bass are detached.** A sequence note sounds for
  three quarters of its written length, a bass note for nine tenths,
  unless its sound block gives it another `length`.
- **The strings swell.** A chord takes about a second and a half to rise and
  a little longer to fade under the next one. Very short chords are barely
  heard.
- **The echo follows the sequence and the lead** only, and answers from the
  opposite side.
- **Tempo changes at section boundaries** only.
- **The low middle of the mix is thinned.** The engine takes about 5 dB out
  around 450 Hz, where sustained synthesisers pile up, so that the bass
  sounds deep and the top open. A piece says how much of it it keeps
  with `dip`, in its header; where and how wide it is cut is the
  engine's. One line is dug or raised by itself with `eq` and
  `eq_gain`.
- **A narrow piece is widened, for loudspeakers.** A piece carried by a
  bass and a beat has most of its sound in the middle. The engine listens
  to how much of the sound the two sides do not share and, where that
  falls short of what records of this music have, turns it up: slowly,
  never the bass, and never what the two sides do share, so that one
  loudspeaker hears the same piece. A piece that is wide already, such as
  one built on an arpeggio and its echo, is left alone. For headphones
  this is not done: the sound is placed around the listener instead.

Some things are decided outside the file, when the piece is played: the
atmosphere adds its place (rain, a fire, birdsong) and sets how much
reverberation and brightness there is, and the seed sets the little that is
left to chance, such as where the phaser starts its sweep.

## Limits

| What | Limit |
| --- | --- |
| Notes | `c0` to `c9` |
| Notes in a chord | 6 |
| Notes a line on the `piano` holds at once | 24; past that the one with the least left to live gives way |
| Bars in a section | 4096 |
| Tempo | 20 to 300 beats per minute |
| Strengths of a note | 3: `?` soft, normal, `!` accented |
| Shortest note | a twelfth of a step; a step is a sixteenth note |
| Things starting on the same step, all tracks together | 32; more are dropped without a message |

## Errors

A piece that cannot be read is refused with the number of the line at fault
and a reason, for example:

```text
line 12: the bar before this | has 12 steps, not 16
line 9: the bar before this | has 15 1/2 steps, not 16
line 7: « h5 » is not a note: write a letter, an optional # or b, and an octave, as in f#3
line 4: the lead track of « theme » is 80 steps long, but the section has only 64 (4 bars)
```

The mistakes met most often:

- a bar that does not add up to sixteen steps;
- a track longer than its section, usually because `bars` is too small;
- a chord written on `lead`, or a single note written on `strings` without
  brackets;
- a mark written before the duration: `a4:4!`, not `a4!:4`;
- `h` used for B natural: write `b`;
- a section with no `bars` line.

## What the format cannot do yet

Format 1 is a first version. These are known gaps, kept here so that they
are not forgotten and so that a writer does not look for what is not there.

**Time and rhythm**

- A group in a drum grid fills one beat, no more and no less: three to
  *two* beats cannot be written, and a figure that crosses a beat is two
  groups. A rise or a fall is a group's own: it goes from a soft stroke
  to an accented one or back, no less far, and starts over with the next
  group. One that lasts two beats is written as a level group and a
  group that rises.
- A motif played `varied` is in whole steps: a variation moves and cuts
  notes by the step, and has nothing to say of a part of one.
- A step is cut in 2, 3, 4, 6 or 12 and in nothing else: no five to a
  beat.
- Four-four only: no other time signature.
- The swing is one for the whole piece, and so are `late`, `loose` and
  `uneven`: a section cannot sit differently from another, and no curve
  moves them. A note is moved later, never earlier. What is uneven is
  even-handed: nothing leans on the first beat of a bar more than on the
  others, as a player does. The strings cannot be moved or made uneven,
  and neither can the band of a groove, whose own lateness is the
  engine's.
- A tempo moves only as a curve does, in straight lines through its
  section and a step at a time. Nothing holds one note beyond its time,
  as a pause does, and a tempo does not go on moving into the next
  section. A tempo that moves has not been tried under the band of a
  groove.

**Movement over time**

- Curves are straight lines between evenly spaced values: no smooth bends,
  and no value placed at a chosen bar.
- A curve cannot run across two sections; it is written again in the next.
- A synthesiser has one slow oscillator, which moves one thing: not two
  things at once. Its shapes are the engine's five: none can be drawn,
  and a `square` is up for half its turn, no more and no less. Counted
  in steps, with `turn`, it starts again with each pass of a section and
  cannot run on across two; it counts even steps, and does not swing
  with the notes. A generated part that plays a synthesiser is not told
  the steps: its oscillator keeps to its `rate`. The strings and the
  drums have none.
- The echo's time cannot follow a curve.

**Writing**

- A motif is notes for a synthesiser: a chord progression, a drum grid or
  an arpeggio's motif cannot be named on its own. A section takes them
  from another, or from a backing, a whole track at a time.
- A motif cannot be made of other motifs, and a generated part cannot play
  one.
- A motif is moved by degrees only, not by semitones. It cannot be given
  other strengths than those it is written with: `plain` takes them away,
  and nothing puts others in their place. `in` changes its scale and not
  its tonic: only a whole section is played in another key, with
  `higher` or `lower`, and never one motif of it.
- A motif is turned over around its first note only: `mirror` cannot be
  given another note to turn around.
- A choice in the `play` line is between whole sections: places cannot be
  grouped, as in « a then b, or else c ».
- Picks are even: a version or a section cannot be made rarer than another,
  and nothing prevents the same one coming twice running.
- A version is picked for a whole pass of its section, not bar by bar.
- No chord names: `Dm` must be spelled `[d3 a3 d4 f4]`, or written as its
  degree on the `chords` track.
- A passage that is not a motif is transposed as a whole section or not
  at all. A section moved with `higher` or `lower` keeps its mode, and
  the loops, the drone and the band do not follow it: it must be without
  them. Nothing else puts a passage in another key: `key` is said once,
  for the piece. A synthesiser's `bend` moves
  all that it plays at once, and is for a curve.
- A note cannot be tied across the end of a section.
- Bar lines are not checked in drum grids.
- A chord on a line is struck at once and at one strength: no note of it
  is brought out, and nothing spreads it from the bottom. A chord that is
  spread is written note by note, under the pedal. A motif holds no chord.
- There is one pedal, for every line that has one: the two hands of a
  piano are not pedalled apart, and a pedal held across the end of a
  section comes up there.

**Sound**

- The machines are two sequences, two leads, one bass, one pad and one
  string machine. A piece declares up to twelve lines beside them, each
  a synthesiser like a sequence, a bass, a lead or the pad: none is a
  string machine unless an instrument plays it, and what such a line
  lacks is said [where it is declared](#lines-of-the-pieces-own). The
  pad cannot play a motif, and no note of it slides.
- There is one reverberation, which the machines share: a machine says
  how much of itself goes into it, not how long it lasts. A synthesiser
  may send its share to a room that holds still, `still`; the strings,
  the drums, the generated parts and the drone cannot. A still room
  does not make a long note motionless: each repeat of the echo adds to
  the note or takes from it as it arrives, and a room rings up for
  seconds before it settles. Less `echo` on the line is what is left to
  ask for. An echo of a
  machine's own repeats as the piece's does, with the same number of
  repeats and the same dulling. The strings have no chorus or drive of
  their own, and the drums share their effects. A generated part
  that plays a synthesiser has its `drive`, its `crush`, its
  `downsample` and its chorus, not its echo or its share of the
  reverberation.
- What wears a sound, `crush` and `downsample`, belongs to a
  synthesiser or to the drums: the strings are not worn, nor a line on
  a recorded instrument, nor a passage as a whole. Each goes by an
  amount, not by a number of bits or of readings a second. And nothing
  rounds the staircase of a sound read slowly, as the filter after an
  old converter did: it is the sound of a bare one.
- A sequence and a lead have a `pan`; nothing else is placed by the
  piece: the bass, the pad, the strings, the drums, the echo and a line
  given an instrument stand where the engine has them. A second line
  does not follow a first that is moved.
- A drum has a level and a kit of its own, and no more: the six share
  one `drive`, one wear, and one share of the echo and of the room. On
  the recorded kit a drum's level is taken as it is struck: a curve
  moves it from one stroke to the next, not through a stroke that
  rings. The clap, the open hat and the cymbal are the box's alone: the
  recorded kit and the hand drum have none. And no kit has a tom, a
  ride or a second cymbal: a tom is an instrument a line of notes is
  given, not a drum of a grid.
- Only three strengths of a note.
- Every note is one of the twelve of the keyboard: a `tuning` moves the
  twelve, but there is no note between two, and no tuning of one's own
  written as ratios. A tuning is for the whole piece and is built on one
  note: it does not follow the chords, as a choir's does, and a section
  cannot change it. Sampled instruments stay on the keyboard's equal
  steps.
- A slide has one length for the whole piece: one note cannot slide more
  slowly than another.
- The wind has one colour for the whole piece: a section cannot take
  another, so a whistle cannot be kept for one passage. And the four are
  not as loud as one another at the same `wind`: a colour changed wants
  its levels set again.
- A cloud of grains is made of its own sound's last four seconds, and
  of nothing else: not of a recording that no line plays, nor of another
  sound of the piece. The six synthesisers have one, and so has a line
  given an instrument, whatever it is, whose cloud is then of what that
  instrument plays; the strings, the drums and a generated part do
  not. Its grains
  are played as they were or an octave up, never slower nor backwards,
  and about eight at once, which cannot be set. Grains of a held note
  are that note many times over, and what they add up to rises and
  falls a little as one gives way to the next: slowly with long grains,
  as a flutter with short ones. It is laid beside the
  sound: to hear the cloud alone, hold it and let the sound stop.
- The `table` wave has three tables, and they are the engine's: a piece
  cannot draw its own, nor read one from a recording. A table has eight
  shapes of at most sixty-four harmonics. The place it is read at is
  one for all the oscillators of a note. A note carries it as it opens
  and closes, with `travel`, but how hard the note is struck does not
  move it.
- The drive is each note's own, and the strings have none. Only the pad,
  and a line `like pad`, drive a chord as one sound, with `grind`, and
  that has one curve and one loudspeaker, the engine's: nothing chooses
  how it bites or how dull it is. A part the engine composes on the
  pad's synthesiser has none. The drive has no cut flatter than `soft` after the filter:
  driven all the way, `soft` is all but flat already.
- The `fm` wave has one tone bending one other, and a tine. The tine is
  the engine's: its ratio, how far it is bent and how fast it dies
  cannot be set, only how much of it there is. A tone cannot bend
  itself.
- A synthesiser has one shape for both its oscillators and one filter,
  which opens and closes but cannot be held open for as long as a note
  lasts. The sway of a pulse's width has one pace.
- The rhythm box's drums come in five makes, `box`, `deep`, `dry`,
  `hard` and `gated`. A drum is taken from one or another as it is: none
  can be tuned, made longer or made shorter, and how long a gate holds a
  snare up cannot be set.
- `length` is for a line of single notes. The pad holds a chord for all
  its written length, and the strings until the next: neither can be
  detached, nor the drums cut short.
- A line given an instrument keeps to what an instrument can take: it has
  no tape echo and no slide, it is not placed for headphones as its
  synthesiser is, and its instrument cannot change from one section to the
  next. The pad cannot be given one, and the strings are given one for
  their chords only: it is struck at the usual strength, with no mark on
  a chord to play it harder or softer. Nor can a line be given one of
  the six instruments a loop makes for itself: `pad`, `strings`, `flute`,
  `reed`, `glass` or `pluck`.
- A recording from outside cannot be made longer or shorter without its
  pitch moving, and the engine does not know its tempo, so nothing fits
  it to the bars of a piece. Its slices are equal parts of what lies
  between where its notes start and its end: nothing finds the strokes
  in it, a slice has the pace it was made at, and there are sixty-four
  at most, of which a line reaches those its notes can name. A note is
  read forwards or backwards whole, at one pace: the pace does not move
  inside a note, so there is no scratch. It is one channel, in the
  middle, and a file of 16 bits. A generated part cannot be given one,
  nor the drum grids; `check` and the desktop player are not given
  recordings, and read such a line as silent.
- A voice shapes the synthesiser of a line of single notes: the pad, the
  strings, the drums and a generated part have none, nor has a line
  given an instrument, which its synthesiser no longer plays. It is one
  recording for a line, the same in every section, read from `from`
  seconds in each time a section starts and at the pace it was made:
  nothing places it later in a section than its start, cuts it into
  syllables or says them in another order. The bands are the engine's,
  spread evenly from a low voice to where consonants end, and as wide
  as they are apart: none can be tuned or turned up alone. The engine
  does not tell a consonant from a vowel: `consonants` lets through the
  top of the voice all the time it speaks. A number of bands moved by a
  curve starts every band from rest, which is heard. `check` and the
  desktop player are not given recordings, and hear such a line as
  written.
- For headphones every machine of a written piece has a place of its own
  around the head: the sequence to the left, the lead to the right, their
  echoes far on the other side, the strings wide, the drums as a kit seen
  from in front, and a wind that goes round. Those places are the
  engine's: a piece cannot choose them. The lofi band and the drone are
  placed as a whole, as from loudspeakers in front.
- The `play` example places the sound around the listener when the output
  is headphones and leaves it in plain stereo otherwise. It goes by what
  the output is called (« AirPods », « Headphones », « Casque »…), which is
  a guess: `--binaural` and `--stereo` overrule it. The engine itself does
  not look: whoever builds it says which it wants.

**The arpeggiator**

- One arpeggiator to a section, and only on the sequence's synthesiser.
- Chord notes only: it cannot play a passing note between two of them.
- A varied note moves by one rank, never further, and nothing else about the
  motif varies: not its rhythm, not its accents.
- No ready-made shapes such as « up » or « up and down »: the motif is
  always written.
- Its settings cannot follow a curve.

**Mixing written and generated music**

- A loop takes its note when it starts, and keeps it. It reads the chords
  it will be held over to choose one that lasts, but not the notes of the
  written lines: a note held under a melody may still stand a semitone
  from it. And before a choice of sections it keeps clear of them all: it
  may pass over a note that the section played would have left alone.
- A grid delays a note to a step; it does not swing it, and it cannot ask
  for a place in the bar, such as the second beat.
- A change of key from one section to the next is not prepared: a loop
  reads the chords it will be held over, and not the key that comes, so
  a note started just before the change rings on over the new key. The
  key at the top of such a piece must name a scale; only a section holds
  a tonic alone. A section's mood is taken up as it is entered, at once
  for the density and the intensity: only a curve makes them move slowly.
- A drone cannot be the only generated thing under written sections: a
  piece that has a drone must have a part, or it is refused.
- A section sets the level of a part, not its register or its density, and
  that level cannot follow a curve: it changes with the section.
- The band follows a chord written as a degree, and no other: one spelled
  note by note is followed by loops alone. So a section cannot give the
  band a chord outside the key, other notes than the scale stacks on a
  degree, or another note than the root for the bass; and a chord for the
  band lasts whole bars. Written chords are the same each time their
  section is played, a `chords` track having one version: for chords that
  change from one pass to the next, write a second section, `like` the
  first, with other chords, and let the `play` line choose between the
  two. Nothing writes notes for the electric piano.
- A section sets the level of a player, not what it plays: the keys cannot
  be told to strike rather than walk here, nor the drums to play half-time.
- The band's rules, like the parts, are not reloaded while the piece plays.

**Grooves**

- The drums' variations are not in the file: the kick on the first beat,
  the snare on the backbeat, and how often each extra hit falls are still
  built into the engine. So are the chances that the keys and the bass play
  a given step, and the shape of the melody's motif.
- The band cannot be changed: no other instrument, and no level for the
  keys, the bass or the drums.
- The key cannot be written, and the tape's wear, its wow and its crackle,
  cannot be set.
- A groove is not reloaded while it plays.

**Generated pieces**

- The pace of the harmony cannot be written: a piece names its key and
  stays in it, or leaves key, mode and drift to the seed, the atmosphere and
  the intensity.
- Sampled instruments need a bank the engine does not ship, and a build
  with the `soundfont` feature. Only general banks laid out as General MIDI
  are understood, in the SF2 format; the compressed SF3 is not read.
- A part has one sound setting for its sampled instrument and its stand-in
  alike: `brightness 0.7` is applied to whichever plays.
- The `level` of a part on a recorded or a struck instrument is how hard
  it is played, and nothing else: only a written line sets its `strike`
  apart.
- A sampled note falls on one of the twelve notes of the keyboard, and
  starts within a millisecond of its moment, not on its exact frame.
- An instrument cannot be made in the file: a part sets brightness, breath
  and vibrato, but not the harmonics or the partials themselves.
- `breath` does nothing on `keys`, `piano`, `ensemble` and the
  synthesisers, and a synthesiser's vibrato keeps its own rate.
- A part on a synthesiser shares the patch of the written track of the same
  name: the two cannot be set apart.
- The place of a loop between left and right cannot be chosen.
- The drone's slow swell cannot be set, and it has five rhythms of its own:
  beyond five layers, layers share them.
- Parts, drone and key are not reloaded while the piece plays.

**Tooling**

- Reloading keeps the place by section and step. If the sections before the
  playhead changed length, it does not land on the same music.
- A sound setting changed while a note is held is heard from the next note,
  not on the one sounding.
- More than 32 things starting on one step are dropped without a message.
