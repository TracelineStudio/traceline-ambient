# Attic with phrases of eight bars and no more

Two ways to keep a phrase of chords to its bars were proposed on
2026-11-30, for one thing found while the band was taught to follow
written chords. The author heard them that day, one after the other on a
reel, and kept one: *cut*. Attic writes it since that day. This note
says what was wrong, what was compared, what Attic became, and what is
left.

## What is wrong

Attic asked its band for `phrase 8`, « so that the chords come round
within a section », and each of its sections is eight bars. But a phrase
is at least its bars, not exactly: the band draws chords of one, two or
four bars until they fill the phrase, and plays the last to its end.

Measured on 2026-11-30, on the first phrase drawn at each of 10 000
seeds, by `how_often_a_phrase_runs_over_its_bars`:

| Phrase asked for | Its bars exactly | Over by 1 | Over by 2 | Over by 3 |
| --- | --- | --- | --- | --- |
| 8 bars, as Attic | 6076 | 2622 | 876 | 426 |
| 16 bars, as the lofi style | 5137 | 3474 | 804 | 585 |

A phrase that runs over, played again as four in ten are, runs over
again. From the first of them, the sections of Attic no longer opened on
a phrase. Of its first eleven sections, 84 bars, as it was:

| Seed | Sections that open on a phrase | Sections that open inside a chord |
| --- | --- | --- |
| 1, the seed `play` and `render` take | 9 | 1 |
| 2 | 1 | 4 |
| 3 | 4 | 4 |

The others opened on a chord that is not the first of its phrase.

## The two that were compared

Both were a word after the bars of the `phrase` line, in `[lofi chords]`.
Without a word a phrase is drawn and played as before.

| | It wrote | The chord that would run over | A phrase closed on | Now |
| --- | --- | --- | --- | --- |
| *Cut* | `phrase 8 cut` | is cut where the phrase ends | a short chord, often one bar, before the turn | kept, and written in Attic; the reference says it |
| *Held* | `phrase 8 held` | was not played: the chord before it was held to the end | a longer chord | not kept, and taken out of the engine: the word is refused |

## What was heard

A reel of three takes, 26 seconds each: bars 5 to 12 of Attic as it
ships, of *cut* and of *held*, around the line where `join` begins and the
bass and the hat come in. The author kept *cut*.

Seed 24 was picked among sixty for the reel: its first phrase runs over
by a bar, and all three versions then played that same phrase again, so
that what differed was how the phrase ended and where it began again, and
little else. The phrase is the sixth degree for two bars, the second for
one, the seventh for two, the third for two, then the second for two:
nine bars.

| | Attic | *Cut* | *Held* |
| --- | --- | --- | --- |
| Bar 8 | the second degree begins | the second degree, for this bar only | the third degree, held a third bar |
| Bar 9, the bass comes in | on the other bar of that chord | on the first chord of the phrase, the sixth degree | the same |
| Bar 10 | the phrase begins again, a bar after the bass | its second bar | its second bar |

Measured on the reel: *cut* was Attic to the sample up to the line, and
*held* up to the bar before it; the bass played the first beat of bar 9
in all three. After the line each band draws for itself, and the bass,
which rests on a first beat eight times in a hundred, rested on bar 11 in
Attic's take and on bar 12 in *cut*'s.

The second take can be made again from Attic as it is, 26 seconds from
0:12.87, and the first from the same file with `phrase 8` and no word
after it:

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/attic.txt --seed 24 --bits 16 --from 0:12.87 --minutes 0.4325 --out target/ambient/sketches/attic-phrase-24-cut.wav
```

And the first 2:12, forty bars, for what comes after. A section begins
every 26 seconds: `join` at 0:26, `full` at 0:52. Attic as it was played
its nine bars twice, so `full` opened on the last chord of the second
pass, and the section after it inside a chord. As it is, it plays its
eight bars over each of the first three sections.

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/attic.txt --seed 24 --bits 16 --minutes 2.2 --out target/ambient/sketches/attic-phrase-24-cut-opening.wav
```

Two seeds not to judge by. At seed 2 the bass of *cut* happens to rest on
the first beat of bar 9, and comes in a bar late for a reason that is not
the phrase. At seed 3 Attic as it was and *cut* are both on the second
degree for the three bars across the line.

## What moves, and what does not

Measured on 2026-11-30, not heard:

- **With `cut`, every section opens on a phrase**: each of the first
  eleven, at seeds 1, 2 and 3. A line added to `groove.rs` for the time
  of a render, and not kept, printed the band's chord on each bar.
- **Without the word nothing moves.** Before Attic wrote it, 58 renders,
  the 25 shipped pieces, the sketches `veranda` and `feel-loose` and the
  two styles at seeds 1 and 2, a minute and a half each at 48 kHz and 16
  bits, were the same files to the bit before the change and after.
- **From where a phrase is cut, the piece is another one**: not the same
  chords a bar earlier, but other chords, other strikes and other drums.
  The band draws as it goes, and what it draws next depends on when it
  draws it. So Attic cannot be compared with what it was note for note
  past that point.

## What Attic became

Attic writes `phrase 8 cut` since 2026-11-30, on the author's word after
the reel, whose first two takes are Attic before and after at seed 24.
The author also heard, before it was committed, bars 69 to 78 at the
default seed, as Attic was and then as it is. Measured that day, and not
heard further on:

- **One render of the 58 changes**: Attic at seed 2. Attic at seed 1 is
  the same over that minute and a half.
- **At its default seed Attic is what it was, to the bit, until bar 73**,
  3:53. Its first phrase to run over began at bar 65: the second degree
  held a fourth bar, and the first degree came at bar 74. Now the second
  degree lasts three bars and a new phrase opens at bar 73, on the sixth.
- **In the two playlists that play it**, where it is cast from other
  seeds: the tavern of `adventure` changes at 1:18, its bar 25, and
  `evening` at 30:23, soon after Attic begins there.
- **`check` does not mark it.** Over three seeds and four minutes, its
  loudest five seconds stand 5.4 dB above the usual, against 4.7 before;
  a piece is marked above 6.

Attic as it was is the same file with `phrase 8` and no word after it.
Bars 69 to 78 of Attic as it is, at its default seed, 32 seconds from
3:40.44:

```bash
cargo run -p traceline-score --release --example render -- --piece crates/ambient/pieces/attic.txt --bits 16 --from 3:40.44 --minutes 0.5405 --out target/ambient/sketches/attic-cut-after.wav
```

## What is not settled

- **What Attic is past bar 78**, at its default seed, and in the two
  playlists: measured to differ, not heard.
- **Whether the lofi style writes the word.** Its phrases of sixteen bars
  run over one time in two.
- **The chord a phrase closes on.** The sketch does not choose it: it is
  the one the moves happened to reach. A phrase that closed on a chord
  that leads back to its first would be another proposal.
- **A written grid for Attic.** The author heard the sketch
  `attic-chords-degrees` on 2026-11-30 and found a written grid
  convincing. Attic took the word and not a grid; where a section writes
  its chords the band draws no phrase, and `phrase` has no say.
