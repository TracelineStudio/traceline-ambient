# Composing electronic music — the theory behind the engine

The ideas of electronic music this engine rests on, each in a few lines,
with where it is found in the engine and what of it is not built. It is
background, for whoever writes a piece or adds a sound and wants to know
where a setting comes from.

How a piece is written is in [`notation.md`](notation.md). What is wanted
next is in [`roadmap.md`](roadmap.md), and so is what an ear has approved:
« built », here, says that something exists, never that it was heard and
found right.

- [Sound and time come first](#sound-and-time-come-first)
- [Ways of making a sound](#ways-of-making-a-sound)
- [The theory that is of use](#the-theory-that-is-of-use)
- [What recent music adds](#what-recent-music-adds)
- [Hearing it](#hearing-it)
- [Going further](#going-further)

## Sound and time come first

In electronic music the first material is timbre and time. Melody and
harmony come after. Three ideas founded it, and each is somewhere in the
engine.

**The sound object.** Pierre Schaeffer (*musique concrète*, 1948) composed
with sounds and not with notes: a sound is a thing with a shape of its
own, before it is a pitch held for a length.

In a piece file the sound is written beside the notes. A `[sound …]` block
says what a note is made of, and a curve moves one of its settings over a
section: `sequence.cutoff: 300 > 900`. The notation says of curves that
their slow movement « is most of what keeps sustained music alive ». A
`Place` goes further: rain, a fire and birdsong are heard for themselves,
with no note in them.

**One time, at several scales.** Karlheinz Stockhausen (*…wie die Zeit
vergeht…*, 1957) held that rhythm, pitch and timbre are one phenomenon at
different scales of time. A rhythm sped up becomes a note.

The engine has the same gesture at two scales. A synthesiser's slow
oscillator set to `pitch` bends a note a few times a second, and is heard
as a waver. The `fm` wave bends it many times a cycle, and the same
bending is heard as a colour: it is no longer a movement, it is what the
sound is made of.

**A system, not a score.** Brian Eno (*Discreet Music*, *Music for
Airports*) composed a system that produces the music. His best known
technique is tape loops whose lengths share no common measure, so that
they never line up the same way twice.

This is where the engine began, and how a generated piece still works:
each loop holds a little music and a long silence, no two loops are the
same length, and the harmony drifts under them one note at a time. A style
is a text file of rules, `styles/ambient.txt` or `styles/lofi.txt`, in
which nothing is a note. The seed is the piece: the same seed always plays
the same music.

## Ways of making a sound

| Technique | Principle | Where it comes from | In the engine |
| --- | --- | --- | --- |
| Additive | Pure tones summed, one a harmonic, each with a level of its own | the Hammond organ's drawbars; Risset's bells | the ambient voice (`voice`, `instrument`): six harmonics that open, close and waver apart. The measured piano (`piano`), on trial: each partial of a struck string as one tone or two that die away, from a table measured on a recorded piano |
| Subtractive | A rich oscillator, then a filter and envelopes | Moog, Roland; the « East Coast » | the synthesisers and the string ensemble of a written piece (`machines`): `saw`, `square` or `triangle` through a resonant filter that closes as the note dies. Wind and the places are noise through filters |
| FM | One oscillator bends the frequency of another; a ratio that is not a whole number gives a bell | Chowning (1973), the DX7 | `wave fm`, with its `ratio`, its `index` and its `tine` |
| West Coast | A simple wave made richer by folding it, then a low-pass gate | Buchla, Suzanne Ciani | not built. The `fm` wave goes the same way round: it starts pure, and harmonics are called up rather than taken away |
| Wavetable | A sweep from one wave shape to another | PPG, Serum, Vital | not built; on the roadmap |
| Granular | Clouds of grains of 1 to 100 ms | Gabor, Xenakis, Roads (*Microsound*) | not built as a source; on the roadmap, last. The `shimmer` makes its octave from grains of 85 ms |
| Physical modelling | Karplus-Strong, waveguides, modal resonators | Julius O. Smith; Rings and Elements, by Mutable Instruments | the modal kind only (`modal`): `marimba`, `vibes`, `kalimba`, `bowl` and a hand drum, each a table of modes and a mallet |
| Sampling | A recording read faster or slower | Schaeffer's tape; the SP-1200 and the MPC of hip hop, which lofi comes from | the electric piano and the drums of the lofi band (`sample`); any instrument of a SoundFont (`soundfont`) |
| Neural | A network that drives the synthesiser or stands in for it | DDSP (Magenta, 2020), RAVE (IRCAM, 2021) | none, on purpose: no network makes the sound or drives a synthesiser. The measured piano is a model whose numbers were fitted to recordings, by least squares and not by training a network |

The [code of Mutable Instruments](https://github.com/pichenettes/eurorack),
by Émilie Gillet, is open source and very readable: it is a good school of
signal processing.

## The theory that is of use

### Harmony that stands still

Modes, Dorian and Lydian above all, drones, chords built in fourths and
wide voicings: harmony that colours a moment instead of leading somewhere.
Lofi takes from jazz its « two-five-one », in chords of the seventh and
the ninth.

- A scale is seven consecutive steps on the chain of fifths, and the mode
  says where that window sits, from Lydian down to Phrygian. Moving it by
  one swaps exactly one note of the scale, which is why a drift is never
  heard as a chord change. This is `conductor`; an atmosphere says which
  modes it likes.
- The root never moves: it is what the `[drone]` holds.
- A chord of the lofi style is a root, a third, a fifth, a seventh and
  often a ninth, and its heaviest moves are the falling fifths, 2 to 5 and
  5 to 1. The tables are in `styles/lofi.txt`.
- Nothing builds chords in fourths. A written piece writes whatever chord
  it wants: `[d3 g3 c4 f4]`.

### Tuning and timbre go together

William Sethares (*Tuning, Timbre, Spectrum, Scale*) shows that how
consonant an interval is depends on the spectrum of the sound that plays
it. Hence the return of just intonation and of music between the keys: La
Monte Young, Kali Malone, Aphex Twin, and the tuning systems now built
into Ableton Live 12.

A `tuning` line puts the twelve notes on ratios built on one note: `just`,
`pythagorean` or `septimal`. The notation's own remark is Sethares's
point, met in a piece: a tuning is heard most in slow, held music under a
still sound, and least under a wide `detune`, which hides it.

The count of pure intervals does not settle it either. One shipped piece
was preferred on the keyboard's equal steps although the tuning gave each
of its chords a pure fifth; the roadmap has the whole of it.

Not built: an octave cut into more or fewer than twelve notes; a tuning
written as ratios in the piece; a tuning that follows the chords, as a
choir's does. A sampled instrument stays on the keyboard's steps.

### Rhythm

**Euclidean rhythms.** Godfried Toussaint
([2005](https://cgm.cs.mcgill.ca/~godfried/publications/banff.pdf))
showed that spreading a number of hits as evenly as possible over a number
of steps gives many of the world's rhythms from those two numbers. Three
hits in eight steps are the *tresillo*, `x..x..x.`; five in eight the
*cinquillo*, `x.xx.xx.`.

Not built: no setting takes two numbers and gives a pattern. A drum grid
is written by hand, and the tresillo is this:

```text
kick: x..x ..x. x..x ..x.
```

**Off the grid.** J Dilla placed his drums a little off the grid, each
with a lateness of its own. Dan Charnas takes it apart in *Dilla Time*.

This is built, as four settings:

| Setting | What it moves |
| --- | --- |
| `swing` | every second sixteenth, later: the lilt of the style |
| `late snare 0.12` | every note of one track, later: a player who drags |
| `loose` | a note, later still, by chance: a hand in time |
| `uneven` | a note, struck harder or softer, by chance: the same hand in strength |

A note is only ever later, never early: to have one track ahead, make the
others late.

### The ear

Masking and critical bands explain a mix: two sounds close in frequency
do not add up, one hides the other or they grate. And the sidechain, a
mixing tool, has become a way of composing.

- Two notes a semitone apart are heard as rough, well inside one critical
  band. So most loops of a generated piece are given five notes of the
  scale, of which no two are a semitone apart: any overlap of loops is
  consonant.
- `pump` makes the bass, the strings and the pad give way under each kick,
  by up to 14 dB, and come back before the next. A kick silenced by `level
  0` still pumps, which gives the breathing without the drum: the gesture
  alone, composed with.
- `spatial` places a voice around the head with the three cues the ears
  use: a sound reaches the near ear first, louder and brighter.
- `finish` measures loudness as broadcasters do: with the ear's weighting,
  and a gate that leaves the silences out.

## What recent music adds

**Reverberation is an instrument.** The shimmer of Brian Eno and Daniel
Lanois, tails that never die, the convolution of a recorded room.

The space of the engine is a network of delays sized for held notes
(`reverb`), and each synthesiser sets how much of itself goes into it.
`shimmer` sends the tail round again an octave higher, so that it
brightens as it dies. Not built: a tail that is held for ever, and
convolution.

**Imperfection is made.** The wow and flutter of tape (Boards of Canada),
saturation, and a recording that wears away as it plays (*The
Disintegration Loops*, William Basinski).

- `[lofi tape]` is what the band is heard through: `wow`, `saturation`,
  `hiss`, `crackle`, and a `tone` above which the tape gives less back.
- The ambient voice is never still: each of its harmonics wavers on its
  own and its pitch floats by a few cents.
- `loose` and `uneven`, above, are the same idea for a hand.

Not built: the flutter of a tape, faster than its wow; a tape for a
written piece with no band; anything that wears as the piece goes on.

**Sequences are permuted.** Caterina Barbieri (*Ecstatic Computation*)
draws a whole piece from one pattern, turned by rotation and by masking.

The arpeggiator does this to a motif written once:

| Setting | What it does to the motif |
| --- | --- |
| `arp.fill` | masks it: the weakest notes are left out first, in a fixed order, so that it grows from its frame outwards. A curve makes it travel |
| `arp.turn` | plays it upside down, or a rank higher or lower in the chord |
| `arp.vary` | moves one note to the rank beside it |

A motif may also be played `varied`, and the `play` line may choose
between sections. Not built: rotation, a motif begun from another of its
steps.

**Music written as text.** Live coding, with
[TidalCycles](https://tidalcycles.org/), [Strudel](https://strudel.cc/)
and [Sonic Pi](https://sonic-pi.net/), writes music in a text file and
changes it while it plays.

So does this project: a piece is a text file, and the player reads it
again whenever it is saved, without a break in the sound. The difference
is that a piece is a score and not a program. Nothing in it is run, which
is what lets it be read aloud without a manual and refused with a line
number.

**Expression note by note.** MPE, on the Osmose or the LinnStrument, gives
the keyboard a continuous gesture for each note.

A written note has one of three strengths and may slide into the next; on
the `fm` wave a harder strike is a brighter one. What moves while a note
is held is moved by a curve or a slow oscillator, for the whole track.
Nothing is written for the inside of one note.

**The loudness war is over.** Streaming services bring everything to
about −14 LUFS, so a record gains nothing by being flattened, and
dynamics are worth having again.

`render --finish` brings a render to −14 LUFS with one gain, the same from
the first second to the last, under a ceiling of −1 dB true peak. One gain
for a whole playlist is what keeps an album's quiet pieces quieter than
its loud ones. It is not in the engine: a piece played live is as loud as
its `level` makes it.

**Clean arithmetic.** Oscillators that do not fold back (polyBLEP),
saturation that does not either (ADAA), and filters with no delay in
their feedback (Vadim Zavalishin, *The Art of VA Filter Design*, free).

- The sawtooth's jump is replaced by a short curve either side, which is
  polyBLEP without the name. The ambient voice sums pure tones, which
  cannot fold back, and a high note of the `fm` wave is bent less.
- The one filter (`dsp`) is a state-variable filter in its trapezoidal
  form, the kind Zavalishin describes: it stays stable while its frequency
  is moved, which every curve on a `cutoff` relies on.
- Not built: what is driven is not guarded. The drive of a synthesiser,
  the wear of the tape and the engine's last soft stage may each fold
  back. It has not been measured: see « Folding back » in the roadmap.

## Hearing it

Each of these plays one idea, and most say at their top what to change to
hear the difference:

| Idea | File, under `crates/ambient/` |
| --- | --- |
| Loops that never line up twice | `styles/ambient.txt` |
| A band from tables: two-five-one, swing, worn tape | `styles/lofi.txt` |
| FM: bells, then keys with a tine | `pieces/sketches/fm-bells.txt`, `fm-keys-tine.txt` |
| Struck instruments made from their modes | `pieces/sketches/struck.txt` |
| One piece in four tunings | `pieces/sketches/tuning-equal.txt`, `-just`, `-pythagorean`, `-septimal` |
| A groove sat four ways against the grid | `pieces/sketches/feel-straight.txt`, `-snare`, `-bass`, `-loose` |
| A hand uneven in strength | `pieces/sketches/touch-hand.txt` |
| The pump | `pieces/sketches/pump.txt` |
| The shimmer | `pieces/sketches/shimmer.txt` |
| A motif masked and turned | `pieces/nebula-8.txt` |

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece crates/ambient/pieces/sketches/fm-bells.txt
```

## Going further

To read:

- Curtis Roads, *Composing Electronic Music: A New Aesthetic*, on how a
  composer thinks with these means.
- Miller Puckette,
  [*The Theory and Technique of Electronic Music*](https://msp.ucsd.edu/techniques.htm),
  free online.
- Dennis DeSantis,
  [*Making Music: 74 Creative Strategies for Electronic Music Producers*](https://makingmusic.ableton.com/),
  on what to do when a piece is stuck.
- David Toop, *Ocean of Sound*, for the history of ambient music.
- The taking apart of
  [*Music for Airports*](https://reverbmachine.com/blog/deconstructing-brian-eno-music-for-airports/)
  the engine started from.

To listen to: Hiroshi Yoshimura, Stars of the Lid, Autechre, Floating
Points, Nujabes.
