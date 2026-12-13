# A notation after format 1: Shore written three ways

Three proposals for how a piece could be written once the notation has
general rules. They are not a format and not an approved change. Nothing
reads these files: there is no parser for them, and the engine does not
know them. They were neither heard nor measured, only written and read.
The piece that plays is still `pieces/shore.txt`.

Each file says the music of Shore as it ships, with its comments, but for
two lines at the end of `drift`, marked « not in Shore today ». Those two
show what format 1 cannot say, and replace its `drone 0.6`.

Two more files try one of the three, *definitions*, on pieces that ask
more of it: `notation-mirage-definitions.txt` and
`notation-tide-definitions.txt`. What they showed is further down, under
[Mirage](#definitions-tried-on-mirage) and
[Tide](#definitions-tried-on-tide).

A last one, `notation-solstice-sounds.txt`, tries a sound that has a name,
on the first part of Solstice, and `notation-instruments.txt` writes out
what an instrument says of itself. Both are under
[Solstice](#sounds-with-a-name-tried-on-solstice).
`notation-solstice-forms.txt` is that sketch again with the writing brought
to one form, as a rule: see
[one form](#one-form-as-a-rule-tried-on-solstice).
`notation-mirage-degrees.txt` is Mirage in that form, with a word of its
own for a block of degrees: see
[the word of a block](#the-word-of-a-block-says-its-alphabet-tried-on-mirage).
`notation-nebula-album.txt` is the album of Nebula with the same two
words: see [the album](#the-two-words-tried-on-the-album-of-nebula).
`notation-words.md` is the table of words the one form reads beside its
rules, written once and passed over every piece: see
[every piece](#one-form-passed-over-every-piece).

What a piece is made of, whatever the writing, is in two notes beside this
one. `notation-kinds.md` has the kinds of thing a piece holds, what each
instrument takes and what may be done to a line. `notation-settings.md`
has its settings: what each is, where it may be written and whether it may
move. Both were passed over the 25 shipped pieces, to see what their rules
would refuse.

The sketches of Shore, Mirage and Tide, and what was measured of them
below, are of commit `b0e91b6`. The main branch has moved since: Tide now
has a `wind-profile gusts` line and Mirage a `tuning just` line that the
sketches do not have, and the two were not measured again.
`notation-mirage-degrees.txt`, written after, is of the main branch at
`860d885` and has that line. `notation-nebula-album.txt` is of the main
branch at `f0c9ab1`.

The two sketches of Solstice were written of the main branch at `2c593ea`,
and brought to it as it is at `c14d1ca`, after the piece had changed: its
lead has `detune 0` where it had 7, and `still 1`, a setting that was not
there. What is measured of them below is of that state. The two notes and
`notation-instruments.txt` are of `2c593ea` still, and count nothing the
engine has gained since, `still` among it.

They answer the roadmap's entry « How a piece is played has no way of its
own to be said », and two kinds of gap among those `notation.md` lists
under *What the format cannot do yet*: a progression or a way of playing
cannot be named, and a piece has one bass and one kit.

## What all three say

The rules are the same in the three files. Only the way they are written
differs.

- **A part is declared, whoever plays it.** The bass and the kit are parts
  as `body` is: what format 1 writes `[sound bass]` is a part played on
  the bass synthesiser. A piece that wants a second bass declares one and
  writes a line for it in a section.
- **How it is played has a name.** The four `late` and `loose` lines are a
  feel called `hands`, written once and taken by the piece.
- **A progression has a name.** The four chords are `round`, and `walk`
  and `drift` take them without writing them again.
- **A setting holds where it is written, and may follow a curve.** At the
  end of `drift`, a line of the feel is written again for that section
  alone, and moves through it; so does the level of the drone.
- **A line of notes and a drum grid are as they are today.** Three signs
  on a note, one character a step.

## The three

| File | The idea | What it asks of the writer |
| --- | --- | --- |
| `notation-shore-lines.txt` | Format 1 with its rules made general: blocks in brackets, one setting a line | Nothing new to learn; a block and a section still look alike, and a section stays flat |
| `notation-shore-outline.txt` | No brackets: a block opens with a word, and what belongs to it stands under it, further in | Spaces at the start of a line mean something, and a slip there changes what a line belongs to |
| `notation-shore-definitions.txt` | One form for everything named: `let`, a kind, braces; a figure may take a note | Braces and brackets to close, and one name for one thing: a section and a motif cannot share theirs |

Written lines, comments and blank lines not counted: 77 in the shipped
piece, 84 in *lines*, 90 in *outline*, 96 in *definitions*. This is a
count, and says nothing of which reads best.

## Where to look

- **The top of the file.** How the piece's own settings and the names it
  takes are brought in: lines before the first block, a `piece` block, or
  lines before the first `let`.
- **`walk`.** The three drums and their kit: named alone, standing under
  the kit, or written `drums.kick`. And the bass: eight bars written out,
  or `tread(a1)*2 tread(f1)*2 tread(d2)*2 tread(e2)*2`.
- **The end of `drift`.** The two lines that are not in Shore: a curve
  after a colon, a feel opened again under the section, or a feel named
  again with what changes of it between braces.

## Where they differ in what they can say

Less than it looks. Only *definitions* writes a figure that takes a note,
`tread(root)`, and says a figure twice with `*2`, which is why its bass is
one short line. The other two write the bass out. `*2` could be given to
either of them, since the `play` line has it already.

But format 1 has that figure already, under another spelling: a motif
written in degrees and moved with `up` and `down`. With `tread` written
`1,,,:10? -:6 |` and `held` written `1,,,:14? -:2 | -:16 |`, the two bass
lines of Shore are:

```text
bass: tread tread tread down 2 tread down 2 tread up 3 tread up 3 tread up 4 tread up 4
bass: held held down 2 held up 3 held up 4
```

Measured on 2026-11-29, not heard: two minutes of `walk` and `drift` with
the bass written this way and with the bass written out, seed 1, 48 kHz,
16 bits, are the same file to the bit. So `tread(a1)` names the note where
the motif says how far to move. What it adds is a note that belongs to no
key, and a slot that is seen where the figure is written.

An editor with graphics can show such a figure and the places that take
it, as it would a clip and its copies, for as long as a figure is a shape
with a slot: something written is put in, and nothing is worked out. Past
that, a
condition, a count or a sum, a notation is a program, and an editor no longer
knows what to draw. None of the three goes there.

## What none of them settles

- In a section, `parts body:0.8 phrase` now names only the parts that
  loop, since the bass is a part too and plays when it has a line. The
  word no longer says what the line does.
- `body:0.8` is a share of the part's own level, and `drone 0.35` a share
  of the drone's; `bass.cutoff` in a section is the cutoff itself. One
  rule for where a setting holds must say which of the two a section
  writes.
- Whether a feel changed in a section is the named feel with a line
  replaced, as *outline* and *definitions* write it, or a line laid over
  whatever feel the piece has, as *lines* writes it.
- With one kit, whether `hat` alone is still understood in `late hat` and
  `loose hat`, as all three assume.
- What becomes of the pieces written in format 1: read as they are for
  ever, or rewritten by a tool.

## Definitions, tried on Mirage

`notation-mirage-definitions.txt` is Mirage written in *definitions*, with
two rules changed since Shore was first written in it. A name may be used
above the place it is given, so the piece opens on its order and no longer
reads from the bottom up. And a `let` stands at the start of a line and
nowhere else, so that a block left open is found at the next `let`, with
the line it was opened on. `notation-shore-definitions.txt` was brought in
line with both.

Measured on 2026-11-29, not heard. A script unfolded the sketch into
format 1: the result has the 198 written lines of the shipped piece, in
the same order, and five minutes of each, seed 1, 48 kHz, 16 bits, are the
same file to the bit. The script read this one sketch and is not kept: it
was a check, not a converter.

What held:

- **The words that change a motif are written as today.** `up 1`,
  `faster`, `mirror`, `reversed`, `varied 0.3 busy 0.7`: nothing in Mirage
  asked for a slot that takes a note.
- **Three sections on one backing are short.** `road`, `melisma` and
  `solo` each wrote fifteen lines of chords, sequence, bass and drums,
  the same but for one line of the sequence. They write four:
  `chords: turn`, `sequence: run(…)`, `bass: stride`, `drums: strokes`.
  The three sections go from 66 written lines to 33.
- **What format 1 cannot name has a name.** A progression, `turn`, which
  five sections are in; a figure made of a figure, `stride`; a kit's bar
  with its other versions, `strokes`.
- **A section sets a setting.** `lead.level 1.2`, where format 1 writes
  `lead.level: 1.2 > 1.2`, a curve that goes nowhere.

What it cost, or showed is not settled:

- **The whole file is not shorter.** 205 written lines against 198: what
  the sections lose, the closing braces and an `instrument` line for each
  sound take back. It is shorter where the music is and longer where
  things are declared. This is a count.
- **One name for one thing.** Mirage has a motif and a section both called
  `call`. With one form for every name they cannot be, and the section is
  `statement` in the sketch.
- **A name is not only a name.** The takes of a varied motif are drawn
  from the names of its section and of its track. A part called `pipe`
  rather than `lead`, or another name for a section that varies
  something, is another piece to the ear. The sketch keeps the names of
  the tracks, and `statement` varies nothing. Rewriting the shipped
  pieces must keep their names, or the takes must be drawn from something
  that is kept.
- **The slot took a figure, not a note.** `run(second)` is given
  `ostinato up 1` on the road and `ostinato-f` under a melody. Nothing is
  worked out, but « a slot takes a note » did not last one piece. What a
  slot may take is to be said: a note, or anything a line of notes holds.
- **`varied` inside a named figure.** `run` holds `varied`. Its takes
  must be drawn where the figure is played, not where it is written:
  that is what gives the shipped piece, and it is a rule to state.
- **`*2` after words.** The four `ostinato faster` of `crossing` are
  written out: `ostinato faster*4` does not say what is said four times.
  It wants brackets around what is repeated, or no `*` after such words.
- **A kind more.** `beat`, the three grids of a kit under one name, was
  not in Shore. The kinds are now `feel`, `chords`, `notes`, `beat`,
  `part` and `section`, and the drone. Each thing a piece wants to name
  is a word more, and the list needs an owner.
- **Two units under one word.** Once a sound is a part, `vibrato 9`, the
  ney's, in cents, and `vibrato 0.007`, the lead's, a ratio, are settings
  of the same kind of block. So are `level 0.1`, a loop's, from 0 to 1,
  and `level 0.9`, a synthesiser's, where 1 is its usual. In format 1
  they never meet, a `[part]` and a `[sound]` being two kinds of block.

Mirage has no arpeggiator: its `contour arpeggio` is the shape of a loop.
Tide has one, and is tried next.

## Definitions, tried on Tide

`notation-tide-definitions.txt` is Tide written the same way, for what
neither Shore nor Mirage has: the arpeggiator, a track with several
versions of several lines each, and the string machine.

Measured on 2026-11-29, not heard, as for Mirage: unfolded by a script,
the sketch has the 63 written lines of the shipped piece, in the same
order, and five minutes of each, seed 1, 48 kHz, 16 bits, are the same
file to the bit.

What held:

- **The arpeggio has an owner.** It is written `sequence.arp:`, as a drum
  is written `drums.kick:`: a part, and what that part does. Format 1 has
  one arpeggiator, the sequence's by rule; here the line says whose it
  is, and a second part could have its own.
- **A setting is said once, where it holds.** Tide writes `arp.octave 1`
  in each of its three sections. The sketch writes it in the sequence's
  part, and no section says it again.
- **A version has a name.** The voice of `flow` has three versions, two
  of four lines each. In format 1 an `or:` line ends one version and
  begins the next, whose other lines go back to `lead:`. Here it is
  `lead: voice`, `or: voice-higher`, `or: -:16`.
- **A figure on a note sits inside a bar.** The bass is
  `pull(e1)*2 | pull(c2)*2 | pull(g1)*2 | pull(d2)*2 |`, its bar lines
  checked as they are today.

What it cost, or showed is not settled:

- **It is longer.** 81 written lines against 63. Tide says little twice:
  four chords in two sections, one arpeggio in two. Where a piece does
  not repeat itself, *definitions* only adds its braces, its `let` lines
  and an `instrument` line for each sound.
- **Ranks and degrees are written alike.** `1! 3 4 5` is ranks of a chord
  for the arpeggiator and degrees of a scale in a motif. With a name, the
  kind says which: `ranks`, a kind more. Written in place, as in `ebb`,
  only the `.arp` of the line says so.
- **Three names joined by dots.** `sequence.arp.vary 0.18` is a part,
  what it does, and a setting of that.
- **The same chords, softer, are written again.** `rise` plays the four
  chords of `current` with `?` on each. Nothing says « current, softly »,
  as nothing in format 1 plays a motif softer than it is written.
- **Two words that each mean two things.** A track called `strings` is
  the string machine, which as an instrument is `ensemble`; the
  instrument `strings` is bowed strings, another sound. The same goes for
  `pad`, a synthesiser of chords as a track and a soft tone as an
  instrument, the synthesiser being `polysynth`. Format 1 keeps the two
  apart by where they are written. Once a sound is a part with an
  `instrument` line, a writer who means the string machine writes
  `instrument strings` and gets the other.

Not tried in any of the three: `like` and a backing, which the parts of
Nebula use; an album; a groove; `arp.turn` and `arp.fill`; a tempo of a
section's own.

## Sounds with a name, tried on Solstice

`notation-solstice-sounds.txt` is the first part of Solstice, in
*definitions* as `notation-kinds.md` asks for it: a value is given with
`let`, and a part or a section is written under its own word. It was
chosen for its voice. One viola sings both sisters, and in four sections
it is heard from far off, which format 1 says with two curves that do not
move.

**Measured, on 2026-12-01.** Unfolded into format 1 by a script, the
sketch gives 216 lines for the 219 written lines of
`pieces/solstice-1.txt`, in the same order. The case of a note's letter
apart, 214 are the piece's own. Two are the theme, which the sketch has in
notes and the piece in degrees: see *Notes in capitals* below. The three
it does not give are the piece's `[sound lead2]` block, which sets
`detune 0` and `still 1` on the second lead. The reader starts a second
lead from the first, which has both, so the block sets what is set
already.

Three renders say the same: the shipped piece, the piece without that
block, and the sketch unfolded. Eighteen minutes of each, in which the
piece is played through and most of the way round again, with seed 1 at
48 kHz and 16 bits, are identical to the bit. They were rendered without a
bank, so the stand-ins played. Nothing was heard. The script is a check
and is not kept. The sketch was first measured on 2026-11-29, of the piece
as it was at `2c593ea`: 215 lines for 215, and five minutes identical.

**What held.**

- *A sound is a value.* `let voice = sound { … }` is given once and two
  parts take it: `part lead { sound voice }`, `part lead2 { sound voice
  }`. Format 1 says the same by a rule, that a second lead starts from
  the first.
- *The piece moved, and the sketch moved in one place.* Between the two
  measures the voice lost its second oscillator and gained `still 1`. In
  the piece that is two lines of `[sound lead]`, and a block of three for
  the second lead that says them again. In the sketch it is two lines of
  `voice`, and the parts are as they were.
- *A sound taken with what changes of it is a sound.* `let far = voice {
  reverb 2 / level 0.44 }`, and a section says `lead.sound far`. Eight
  curves that do not move become four lines, and the far voice has a
  name. The prayer, less deep, is `lead.sound far { reverb 1.8 }`.
- *A lot.* The backing is `let march = lot { … }`, and four sections take
  it with `like`. What is left out is named by its part: `without bass
  drums`, where format 1 names the kick and the snare.
- *A figure that waits for a figure*, a second time after Mirage:
  `close(theme mirror)` is the plain close of either voice.
- *Values and instances apart.* Six things are given with `let`: a theme,
  two figures, two sounds, a lot. Parts, sections and the drone have their
  own word.

**What it cost.**

- *It is longer again*: 248 lines against 219. The braces that close 11
  parts and 12 sections are most of it.
- *A part has its sound in two ways*, by a name or written in the part.
  The sketch keeps the name for what is taken twice; nothing in the
  writing says so.
- *A value and a section took one name without meaning to.* `voice` is
  the sound and a section of the piece. The two lists of names allow it,
  as they allow `call` in Mirage, and it was done here without noticing.
- *Which lines of a sound the viola takes is not on the page.* `voice`
  names a viola and then sets a filter, which only the synthesiser that
  stands in for it has. The reader has to know that a recorded instrument
  takes the level, the reverberation and the vibrato, and no more.
- *A section may only give a part a sound that differs by what can move.*
  `far` changes two numbers. One that changed a `wave` would have to be
  refused, with a sentence, and the reader cannot tell which without a
  table.

The last two are why `notation-instruments.txt` is there. It writes out,
for the drums, the string machine and a recorded instrument, what each
takes, what can be set on it, what it is when left out and whether a curve
may move it; and for the recorded one, what it needs and who plays without
it. With that table the two costs are a sentence from the reader. It says
nothing of how a sound is made: an instrument added to the engine, or
brought from outside it, would say that much and no more.

**Not tried.** A sound shared by the pieces of an album, as Nebula's are;
a sound whose making is written in the piece, wired from oscillators and
filters; the declaration of a synthesiser, which was 34 numbers and 4
words at `2c593ea`.

## One form, as a rule, tried on Solstice

`notation-solstice-forms.txt` is the sketch above again, with the same
names in the same order, and the writing brought to one form. A reader of
it knows five things and not one word:

1. An instruction is a word and what it is given, on one line: `bars 16`.
2. A block is an instruction that ends on `{`, and holds what comes until
   its `}`: `section vigil {`.
3. A word may say whose it is, with a dot: `lead.sound`, `drums.kick`.
4. What a block holds is said by its word: instructions, or, in a line of
   music, music.
5. In a line of music a thing is an event, a name, or a name and what it
   waits for between parentheses; the words after it change it.

The words are in tables beside the reader, not in it. A sixth rule, for
comments, was added after: see
[comments](#comments-and-the-way-back-to-a-file).

| The sketch before | This one | The rule behind it |
| --- | --- | --- |
| `let theme = notes { … }` | `notes theme { … }` | a block is a word, a name, and what it holds |
| `let far = voice { reverb 2 }` | `sound far { like voice / reverb 2 }` | no braces after a name: `like` takes a sound as it takes a lot |
| `lead: theme first 3` | `lead theme first 3` | a part that plays is a word like another |
| `lead.sound far { reverb 1.8 }` | `lead.sound far`, then `lead.reverb 1.8` | a setting is written where it holds, and the nearer wins |

**Measured, on 2026-12-01.** A script of some thirty lines that knows the
five rules, and no word, reads the whole sketch into a tree. With the
tables of words beside it, the sketch unfolds into the same text as the
sketch before it, and what is said there of the theme and of the second
lead's block holds here. Eighteen minutes rendered without a bank, with
seed 1 at 48 kHz and 16 bits, are identical to the bit. Nothing was heard.
The script is a check and is not kept.

What that reader makes of a section, printed as lists, which is what a tool
would hand an editor:

```text
(section vigil
  (bars 16)
  (echo 6)
  (wind 0.25)
  (parts cellos:0.8 body reed bell:0.8 flame:0.6)
  (chords [A2 E3 A3 C4]:128 [F2 C3 F3 A3]:128)
  (lead.sound far)
  (lead -:96 theme first 3 -:145)
  (or -:16))
```

**What the rule gave.**

- *A word the engine gains is a row in a table.* Nothing in the reader
  names `bars`, `section` or `lead`.
- *Three writings are gone*: `let` and its `=`, the colon after a part,
  and braces after a name. Each was a second way to say something.
- *A value and an instance are told apart by their word*, `notes`, `sound`
  and `lot` on one side, `part`, `section` and `drone` on the other. It is
  what `notation-kinds.md` asked, without `let`.
- *The file is a tree to a tool*, and each line of it a list.
- *It is no longer than the sketch before it*: 250 lines for 248, and
  4,377 characters of writing for 4,438. The shipped piece is 219 lines
  and 4,259 characters.

**Where the rule strains.**

- *A line of music is not an instruction.* Inside `notes theme { … }` a
  line begins on an event, not on a word. The reader takes `E5:7` for a
  word and no harm comes of it, since the block's own word says what it
  holds, but the fourth rule is an exception: the one that keeps notes
  written as notes.
- *`or` leans on the line above it.* What it means is in the instruction
  before it, and the tree does not show that it belongs to the lead. An
  editor that moves lines has to know.
- *A part cannot take a section's word for its name.* With no colon,
  `wind`, `drone`, `echo`, `parts`, `bars`, `chords`, `like` and `or` are
  taken. And nothing marks, to the eye, the lines that hold music: whether
  that reads worse is for the eye to say. With its notes in capitals, as
  the sketch now has them, a line that holds notes shows; one that holds
  names alone, `lead2 theme mirror`, does not.
- *What a word is given has writings of its own*: `parts cellos:0.8 body`,
  `layer -12 2 0.07`, `instrument sampled viola or lead`, a curve
  `0.7 > 0.35`. The form stops at the word, and each of these is a small
  notation that the table of its word has to describe.
- *The dot does two jobs.* `lead.sound` is a setting of a part and
  `drums.kick` an entry of one. Only the tables tell them apart.
- *`voice` is still a sound and a section.* It now shows at a glance, each
  standing after its word.

**Not tried.** A part opened again inside a section, `lead { … }`, in
place of the dot; names for what a word is given, as `layer` would need.
The tree written back to a file was tried after, with the comments.

## Notes in capitals, and a theme in notes

Both sketches of Solstice write a note with a capital, `E5` and `Bb2`, and
the theme in notes where the piece has it in degrees. Neither is new to
the engine: format 1 reads a note's letter in either case, and a motif in
notes is turned over and cut as one in degrees is.

**Measured, on 2026-12-01.** The theme written in notes in a copy of the
piece renders as the shipped piece does, identical to the bit over the
eighteen minutes above, where it is played `mirror`, cut with `first` and
closed. So do the sketches unfolded. Nothing was heard.

**Why a theme in notes.**

- *`5:7` is two numbers*, a degree and a length, and nothing tells the eye
  which is which. `E5:7` does. Ranks and degrees were found to be written
  alike on Tide; these are the same digits a third time.
- *The piece has to say its notes in a comment*, « E F E and a fall to
  C », since its digits do not show them.
- *A theme in degrees is spelt again in another key.* The lion is
  `3:6 1:2 5:6 4:2` in the second part, in C mixolydian, and
  `5:6 3:2 7:6 6:2` in the third, in A phrygian. In notes both are E C G
  F, an octave apart.

Degrees keep what they are for: a figure known by its place in the scale,
as a pulse played `down 2` on another chord, or one that takes the colour
of whatever key it is played in. A theme in degrees follows the `key`
line; in notes it stays where it is written.

**Why a capital.**

- *The flat.* The shipped pieces write 111 flats, and every one is `bb`.
  `Bb2` reads at once.
- *A note stands out* from the names and the words of a line, which are in
  small letters. Were the capital a rule, a name could not be taken for a
  note.
- *`key A phrygian`* does not read as an article.

It costs a key held down for every note, and a second meaning for the
case of a letter: a capital is a hard hit in a drum grid, and says nothing
in a note.

**Tried after.** A word of its own for a block of degrees, `degrees pulse
{ … }` beside `notes theme { … }`: the sketches of Solstice have no figure
in degrees left, and it is tried on Mirage, below.

## The word of a block says its alphabet, tried on Mirage

`notation-mirage-degrees.txt` is Mirage in the one form, its notes in
capitals, with a word for a block of degrees. Ranks have had theirs since
the sketch of Tide, `ranks { … }`. With `degrees` beside `notes`, the word
of a block of music says which alphabet it holds, whatever the alphabet.

The rule it tries:

- `degrees` holds degrees of the scale, and `notes` holds notes of the
  keyboard.
- The line a part plays in a section is in notes.
- Either may hold the name of a figure. A figure in degrees may stand
  among notes, where the key makes notes of it. A figure in notes may not
  stand among degrees.
- What a block of degrees waits for, between parentheses, is in degrees.

So `degrees` is a promise: the block belongs to no key, and the reader can
hold it to that.

```text
degrees ground { 1,,:6 1,,:2 -:2 5,,,:2 1,,:4 | }

degrees stride {
    ground ground
    ground up 1 ground up 1
    ground ground
    ground down 1 ground down 1
}

section night {
    bars 8
    wind 0.3 > 0.5
    parts bed:0.6 ney:0.7 glass:0.7
    bass E2:12? -:4 | -:16 | -:16 | -:16 |
}
```

**Measured, on 2026-12-01.** Unfolded into format 1 by a script, the
sketch gives the 199 written lines of `pieces/mirage.txt` as it is at
`860d885`, in the same order, the case of a note's letter apart. Ten
minutes of each, in which the piece is played through and round again,
rendered with seed 1 at 48 kHz and 16 bits, are identical to the bit.
Nothing was heard.

The script holds every line of music to its alphabet. It finds no fault in
the sketch. In three copies made wrong on purpose it names the note among
degrees, the degree on a part's line, and the figure in notes among
degrees. It is a check and is not kept.

**What held.**

- *The word names what the pieces already do.* Of the 80 motifs of the
  shipped pieces, 34 are in degrees and 46 in notes, and none has both.
  The reader of today takes a motif that mixes them, and refuses a degree
  written on a track.
- *In Mirage the two never meet.* Its seven named figures are in degrees
  and hold 33 of them; the 67 pitches its sections write out are notes.
  What comes back is in degrees, and what is said once is in notes.
- *A number is a pitch under one word only.* In a section `first 3` and
  `up 2` cannot be read as degrees, and `5:6` cannot be written there.
- *`ground up 1` reads as it plays* under `degrees stride`: a degree up.

**Where it strains.**

- *A block of names has no alphabet to show.* `stride` and `run(second)`
  hold figures and words, and not one degree. They are under `degrees`
  because what they are made of is: the rule decides it, and the eye does
  not see it.
- *Among degrees a bare number is a degree or what a word is given.*
  `ground up 1 ground up 1`: there are seven such numbers in the sketch,
  and only the table of words tells which they are. Among notes there is
  no doubt. Format 1 does not meet it, since a motif holds no name and no
  word.
- *`up` counts degrees wherever it is written.* `lead call up 7` is on a
  line of notes, and its 7 is seven degrees. The count belongs to the
  word, not to the block.
- *Two words where format 1 has one.* A figure that changes alphabet, as
  the theme of Solstice did, changes word. And a motif that mixes notes
  and degrees, which the reader takes today, has no word here; no shipped
  piece has one.

**Not tried.** A block of `notes` in this piece, which names nothing in
notes: that half of the rule is in the sketches of Solstice. A figure in
degrees that waits for a pitch, as `step(root)` waits for a note there.
The figures of an album, where the promise would matter most: tried
after, below.

## The two words, tried on the album of Nebula

`notation-nebula-album.txt` is `pieces/nebula-album.txt` in the one form,
its notes in capitals, each figure under the word of its alphabet. An
album holds what has a name and plays nothing, figures, lots and sounds:
every block of it is a value, and it has no part and no section.

**Measured, on 2026-12-02.** Unfolded into format 1 by a script, the
sketch gives the 87 written lines of the album as it is at `f0c9ab1`, in
the same order, the case of a note's letter apart. The nine pieces that
read the album were rendered with the shipped album and with the sketch
unfolded, seed 1 at 48 kHz and 16 bits, without a bank: the first two for
eight minutes and the seven others for two. Each pair is identical to the
bit. Nothing was heard. The script is a check and is not kept.

**What the words say of the album.** Two of its 35 figures are in
degrees, `pulse` and `ground`, and 33 are in notes. The album's comments
say so already, in sentences: the pulse is « written in degrees of the
scale », the ground « in degrees, so that it follows the chords », the
walk « in notes, and is played where it is written ». They also name a
key for three groups of melodies, A minor, D Lydian and G Dorian, which
nothing else in the file says.

**The two alphabets do two jobs.** Counted over the shipped pieces, each
time a part's line names a figure:

| A figure | Played as written | Moved by degrees |
| --- | --- | --- |
| in degrees | 162 | 376 |
| in notes | 133 | 10 |

A figure in degrees is moved seven times in ten, with `up`, `down`,
`mirror` or `in`: it follows the chords. A figure in notes stays where it
is written. The ten times one is moved are all in Nebula. Four move a
melody within the key it was written in, `ask up 1` twice and `theme
mirror up 7` twice. Six take a melody of the album into the key of
another piece, which is what the album is for.

**Those six are where the word would change something.** A figure in
notes that is moved is read in the key of the piece that moves it:

| Figure | Written in | Played | The notes as moved | Written in degrees |
| --- | --- | --- | --- | --- |
| `theme` | D minor | `up 2` in F major | C F A G F | the same, with no word |
| `answer` | D minor | `up 2` in F major | A F D E F | the same, with no word |
| `lull` | A minor | `up 3` in D minor | A F A D C A | the same, with `up 7` |
| `hush` | A minor | `up 3` in D minor | Bb F Bb D C F | the same, with `up 7` |
| `rise` | A minor | `up 3` in D minor | A C F **F** D C | A C F **E** D C, with `up 7` |
| `settle` | A minor | `up 3` in D minor | G C **F** D C | G C **E** D C, with `up 7` |

`rise` and `settle` have a B, which is not a note of D minor. The reader
keeps it as the B flat under it, raised; three degrees up that is an E
raised, an F, where the figure a fourth higher has an E. In the eighth
piece `settle` plays that F over the chord of C, whose third is E, and the
comment of the section says « a fourth higher ». This is a measure of the
notes played, by a short render of each figure alone.

Heard on 2026-12-02, on an excerpt of the section as it was and then a
fourth higher: the author chose the E. The eighth piece now writes those
two phrases out, which is what `notation.md` advises for a passage with a
note outside the scale. The sketch and the counts above are of the pieces
as they were at `f0c9ab1`, before that.

**Where it strains.**

- *A melody is in notes so as not to follow the key.* The answer has a C,
  and the first piece sings it in D harmonic minor, whose seventh is C
  sharp: its `key` line is there for the pulse, « what the motifs below
  are moved by ». In degrees the answer would follow the key and sharpen.
  The word `degrees` cannot be given to a melody that two scales share.
- *One melody is wanted both ways.* The third piece plays the theme
  `up 2`, its major version, and plays it as written, « in the minor it
  was written in ». In notes the second needs no word and the first needs
  one; in degrees it would be the other way round. The word says which the
  name means, and the other is still said by hand.
- *A figure in degrees comes at the height of the key, not of the piece.*
  Degree 1 is the tonic in the octave of middle C, so the cradle written
  in degrees is sung a fifth lower in D minor than in A minor, where the
  eighth piece wants it a fourth higher: `up 7` is still to be written.
- *The key a figure in notes was written in is said nowhere* but in a
  comment, and it is what a piece needs to know before moving it.

**Not tried.** The cradle written in degrees, in the album and in the two
pieces that sing it. A way for a figure in notes to say its key. How a
piece takes the sounds of the album and retouches them, and how it takes
one line of a lot, which format 1 writes `strings: as round`.

## Comments, and the way back to a file

The sketches had comments from the first, written with `#` as format 1
writes them, and no rule said what they are: the reader of the checks
above drops them before it reads. In the shipped pieces they are close to
one line in three, 1,447 of 4,869, beside 2,999 written lines. They hold
what the notation does not say: 31 of them carry a date, and 70 say « by
ear » or « heard ». A tool that writes a piece back and loses them loses
what the ear settled.

A sixth rule, added to `notation-solstice-forms.txt`:

6. A `#` that begins a word opens a comment, to the end of the line:
   `F#3` is a note. Whoever reads the file keeps its comments. One written
   above an instruction or a block, with no empty line between, belongs to
   it; one at the end of a line, to that line.

Lines of comment with an empty line after them stand apart: they belong to
the place, as a heading does, and to no instruction.

**Measured, on 2026-12-02.** A script that knows the six rules and no
word reads each of the three sketches in one form into a tree, comments
included, and writes the tree back. The writer knows the layout, four
spaces a depth, and nothing of the file. All three come back byte for
byte.

| Sketch | Comment lines above a thing | Standing apart | At the end of a line |
| --- | --- | --- | --- |
| `notation-solstice-forms.txt` | 59 | 40 | 0 |
| `notation-mirage-degrees.txt` | 67 | 22 | 0 |
| `notation-nebula-album.txt` | 66 | 20 | 1 |

Three changes were then made in a tree and written back:

- *A section moved*, `night` before `solo` in Mirage: the file has the
  same lines in another order, and the three lines of comment above the
  section went with it.
- *A value changed*, the reverberation of `far` in Solstice: one line
  differs.
- *A value changed before a comment*, the `glide` of the album's lead:
  one line differs, and its comment is still at its end.

The scripts are checks and are not kept.

**What held.**

- *Format 1's rule tells a comment from a sharp.* No `G#2` of Mirage's
  chords, and no `C#4` of the album's, is taken for a comment.
- *The layout is the depth.* No sketch needs its indentation kept: the
  writer makes it again.
- *A comment at the end of a line is back.* The album has one, after its
  `glide 0.09`. The sketch had moved it to a line of its own for want of a
  rule, and writes it as the album does again.

**Where it strains.**

- *A comment above the first of a group speaks of the group.* The
  seventeen lines above `theme` in the album are about its four phrases,
  and the three that follow have none: move `theme` and they go with it,
  move `answer` and nothing does.
- *What stands apart is decided by an empty line.* An empty line slipped
  between a comment and its block takes the comment from it, and nothing
  shows.
- *The tree keeps what a hand aligned.* Ten words are set apart from what
  they are given by more than a space, in the drum lines of Solstice and
  Mirage, so that the hits fall under each other, and the comment at the
  end of a line has its column. The tree holds those gaps as written: a
  writer that laid the file out again would lose them.
- *A comment is still prose.* The key a figure in notes was written in,
  and the day an ear chose it, are in comments: the tree carries them and
  reads nothing in them.

**Not tried.** A line of music cut into its things, so that one note
could be changed in the tree: it is held as a word and what follows. The
26 comments at the end of a line in the shipped pieces, read from format
1. A comment inside a block of music, between two of its lines.

## One form, passed over every piece

The one form had been written for three files, each by a script that knew
its piece. Here it is passed over all of them by two scripts that know no
piece: one writes a format 1 file in one form, the other writes it back.
What they know of the words they read from a table, `notation-words.md`:
the words that open a block, the machines, what takes a line of music,
and the three words given a note outside one.

The writing is literal. Nothing is named that format 1 does not name. A
motif becomes `notes` or `degrees` by what it holds, a backing a `lot`, a
section a `section`; a track loses its colon, a drum's line is
`drums.kick`, and a note has a capital.

**Measured, on 2026-12-02**, on the main branch at `0b99347`.

| The files | How many | Read into a tree, and written back as they are | Back in format 1, byte for byte |
| --- | --- | --- | --- |
| `pieces/`: 29 pieces and 2 albums | 31 | 31 | 31 |
| The sketches that are pieces | 127 | 127 | 127 |

A file that comes back byte for byte, its comments with it, is the file
the engine read: nothing was rendered, and nothing was heard. The scripts
are checks and are not kept; the table is.

In one form the 31 files have 376 blocks: 133 sections, 125 parts, 46
figures in notes and 45 in degrees, 10 sounds, 9 drones, 7 lots and a
block of the lofi style. 81 of the 91 figures are on one line. They hold
763 lines of music and 221 settings that move, and 1,495 comments, of
which 915 lines stand above a thing, 554 apart and 26 at the end of a
line. They are 214 written lines longer, 3,219 for 3,005, and 1,332
characters: the lines that close a block.

**Passed again, on 2026-12-02**, on the main branch at `60d7ba4`, 84
commits on. The 31 files of `pieces/` come back as before, and the table
has every word they write: none was gained. The sketches that are pieces
are now 169, and write 62 rows the shipped pieces do not have, where they
wrote 46. All were read with no change but one, a new line of music:
`again`, which says again a slice of what was just heard, in spans. One
row was added for it, and the 169 come back. The counts below are of
`0b99347`.

**What held.**

- *Six rules read every file.* No written line of format 1 holds a brace,
  and no file asked for a seventh rule.
- *The reader acts on few words.* Eight open a block, seventeen take a
  line of music, three are given a note. The 113 others, 127 rows with
  their places, pass as a word and what it is given: the scripts do not
  know them.
- *No motif holds notes and degrees.* 91 in the shipped files and 84 in
  the sketches are one or the other.
- *A word the engine gains is a row.* The sketches write what no shipped
  piece does. Their 46 settings more were read with no change. Three more
  drums, a drum's own sound and the pedal were not: eight sketches did not
  come back. Five rows were added to the table, and one rule to the
  scripts, that a drum has one name where it plays and where its sound is
  set, `drums.kick` for `kick:` and `[sound kick]`. The eight came back.

**What the pieces showed.**

- *A part of loops may bear a machine's name.* Chapel and Cloister have a
  `[part strings]`. The table first told a machine by its name, and those
  two files did not come back. A part of loops is told by its `loops`,
  which it must have.
- *A line in a section is not always in notes.* The band follows chords
  written as degrees of the key, `chords 6:64 4:32 5:32`: no shipped piece
  does it, and 49 of the 91 `chords` lines of the sketches do. The rule
  tried on Mirage, that a number is never a pitch in a section, does not
  hold for that line.
- *The capital of a note is taken where a chord has a name.* One sketch,
  `attic-chords-names.txt`, which nothing reads, writes its chords as a
  chart does and says itself that `G7` and `G9` are notes as well. With a
  capital for every note there is no case left to tell them apart. It is
  the one file that did not come back, and is not counted above.
- *Ten words are written at more than one place*, and are not the same
  thing at each: `loop` is the section a piece returns to and the lengths
  of a part's loops, `level` is a piece's, a part's and a sound's. Two
  words that open a block are settings as well, `drone` in a section and
  `notes` in a part of loops. The reader takes a word in its place and is
  not troubled; an eye may be.
- *The dot has three jobs*: 122 lines of the drums, 13 settings of the
  arpeggiator, 180 settings that move.
- *A line of music that goes on is several instructions.* 277 times an
  entry is written again on the next line to continue it, and 21 lines
  are an `or`: the tree has them as neighbours, and only the table of
  entries says they are one line, or another way to play the line above.
- *65 of the 221 settings that move do not*: `lead.still 1 > 1`. The
  literal writing keeps them. Format 1 tells a setting that moves by its
  colon; here ` > ` does, and a setting written once where it holds could
  not be told from one that cannot move without the table.
- *What a word is given has its own notation*, which the tree holds as
  one string: the order of `play` in 25 files, the parts and their shares
  in 52 lines, what `like` takes and leaves out in 19, the 32 layers of
  the drones, the 35 lines taken `as` another.
- *12 names in 9 files are a figure and a section or a part*, `theme`
  and `call` among them, the figures of an album counted with the piece
  that reads it.

**Not tried.** The five playlists, which are another format. A line of
music cut into its things. Anything past the literal: the settings that
do not move written as settings, a sound given a name, a figure that
waits for one. The other columns of the table, what each word is given,
its bounds and whether it may move: `notation-settings.md` has them for
an older state of the engine.

## The trials, counted

Written lines, comments and blank lines not counted. A count, which says
nothing of which reads best.

| Piece | Shipped | *Definitions* | Where it is shorter |
| --- | --- | --- | --- |
| Shore | 77 | 96 | the two bass lines |
| Mirage | 198 | 205 | three sections on one backing, 66 lines to 33 |
| Mirage, in one form | 199 | 206 | the same; 177 characters fewer than the line above |
| The album of Nebula | 87 | 58 | a figure and its name on one line; 99 characters more |
| Every file of `pieces/`, literally | 3,005 | 3,219 | nowhere: nothing is named that was not |
| Tide | 63 | 81 | the versions of the voice, in their section |
| Solstice | 219 | 248 | the far voice, eight curves to four lines |
| Solstice, in one form | 219 | 250 | the same; 61 characters fewer than the line above |

*Definitions* is shorter where a piece says something twice and longer
everywhere else. Most of what the trials found is not about the way of
writing: a name that feeds the takes, two units under one word, two
meanings for `strings` and for `pad`, ranks beside degrees, whose
arpeggio it is, a level that is a share here and a value there. Any
notation with the rules at the top of this note meets them, and they are
settled in the table of settings and the model the notation is read
into, before a word of it is chosen.

## To hear the pieces

There is nothing to play among the sketches. The pieces they are written
from:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece target/ambient/score-pack/pieces/shore.txt
```

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece target/ambient/score-pack/pieces/mirage.txt
```
