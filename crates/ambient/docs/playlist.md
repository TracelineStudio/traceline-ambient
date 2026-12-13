# Playlists — format 1

A piece never ends on its own, and stopping one cuts the sound. A *playlist*
says which pieces are played, for how long each, and how slowly one gives way
to the next. It is a text file, written like a piece.

Version française : [`playlist.fr.md`](playlist.fr.md). The pieces themselves
are described in [`notation.md`](notation.md).

## Playing a playlist

Stage the [pinned music catalog][catalog] before playing its playlists.

[catalog]: ../../../README.md#music-catalog

```bash
cargo run -p traceline-score --release --features playback --example play -- --playlist target/ambient/score-pack/playlists/evening.txt
```

Each entry plays for its minutes, then the next comes in. At any moment you
can move on yourself, by typing:

| Line typed | What it does |
| --- | --- |
| `n` or `next` | goes to the next entry |
| `p`, `prev` or `back` | goes to the previous one |
| `go forest` or `go 3` | goes to the entry of that name, or of that number counted from 1 |
| `forest` | the same, by the name alone |

A change asked for while another is under way waits for it to finish; asked
for twice, only the last one is made. Everything the player understands for
one piece still works: an atmosphere's name, the intensity, `d` and a
density, `v` and a volume. They act on the entry that plays, and the next
entry comes in with its own.

`--example render --playlist FILE --minutes M` writes the playlist to a WAV
file instead, moving on by the clock.

## The file

```text
format 1
title An evening of writing
fade 45        # seconds one piece takes to give way to the next
minutes 8      # how long each plays, unless it says otherwise

[cloister]
piece ../pieces/cloister.txt

# The engine's own ambient style, by a fire.
[embers]
style ambient
atmosphere fireside
density 0.6

[attic]
piece ../pieces/attic.txt
minutes 5
fade 30
```

Before the first entry:

| Line | Meaning | If absent |
| --- | --- | --- |
| `format 1` | the version of this format. Write it first | read as format 1 |
| `title Some words` | the playlist's title | none |
| `fade 45` | seconds a piece takes to give way to the next, 0 to 600 | 30 |
| `minutes 8` | how long each entry plays, 0.1 to 1440 | 8 |
| `repeat no` | whether the first entry follows the last: `yes` or `no` | `yes` |
| `vary no` | whether an entry is other music each time it comes round: `yes` or `no` | `yes` |

An entry starts with its name between brackets, free and unique, and says
what it plays with exactly one of:

| Line | Meaning |
| --- | --- |
| `piece ../pieces/shore.txt` | a piece file, as a path from the playlist's own folder |
| `style ambient` | one of the engine's own styles, `ambient`, `lofi`, `folk` or `pulse`, with no file |

and may set:

| Line | Meaning | If absent |
| --- | --- | --- |
| `minutes 5` | how long this entry plays | the playlist's |
| `passes 2` | instead of `minutes`, for a written piece: how many times it is played through, 1 to 64. The entry is then left at the piece's own end: see below | by the clock |
| `fade 30` | seconds of the fade that brings *this* entry in | the playlist's |
| `atmosphere forest` | the mood it is played in: `neutral`, `noir`, `thriller`, `scifi`, `forest`, `cave`, `fireside`, `tavern` or `action` | the player's |
| `intensity 0.7` | from 0 to 1 | the player's |
| `density 0.6` | how full it is, from 0 to 1 | the player's |
| `seed 7` | the chance it is cast from, the same every time the entry comes round | the player's seed, the entry's place and how many times it has come round: no two entries, and no two passes, are the same music |

A `#` starts a comment where it begins a word. A piece file that is missing
or wrong is refused when the playlist is read, with the entry's name, before
anything is played.

## Leaving a piece at its end

By the clock, an entry is left wherever its minutes run out, in the middle
of a phrase if it falls there, and the next one fades in over it. That
suits music with no beginning or end. It does not suit written pieces
heard one after another, the parts of an album: two parts at different
tempos sound together for the whole fade, and a part is cut where it
happens to be.

`passes` leaves a written piece at its own end instead. The piece is
played through as many times as asked, its sections in order once and what
follows its loop point each time after, and the fade to the next entry is
timed to end exactly as the piece does. The next entry therefore comes in
over the piece's last section, and the piece is gone before it would start
again.

So give such a piece a last section made to be left: no drums, the wind
rising. Give the next one a first section that can be come into, and keep
the `fade` shorter than both: about twelve seconds, where a playlist of
ambient pieces takes forty. `playlists/nebula.txt` is written that way.

**A playlist that ends.** With `repeat no`, a playlist whose last entry
counts in passes ends with it: the last piece goes down to silence as it
reaches its end, over as long as it came in, and nothing follows. The
player then says the playlist is over and stops. The renderer writes it
whole, to its end, without being told how long it is:

```text
cargo run -p traceline-score --release --example render -- \
    --playlist target/ambient/score-pack/playlists/nebula.txt --bits 16 \
    --out target/ambient/album/Nebula.wav
```

`--bits 16` writes the file every player reads; without it the file is in
32-bit float. A playlist that repeats, or whose last entry is left by the
clock, has no end: it is rendered for the `--minutes` asked.

Add `--finish` to a render that is to be published. It brings the whole to
the loudness streaming services play at, -14 LUFS, keeps every peak under
-1 decibel, and leans gently on the loudest passages:

```text
cargo run -p traceline-score --release --example render -- \
    --playlist target/ambient/score-pack/playlists/nebula.txt --bits 16 --finish \
    --out target/ambient/album/Nebula.wav
```

`--loudness -16` aims elsewhere, `--ceiling -2` lowers the peaks further,
and `--glue` says how much the loud passages are leaned on, from `0`, not
at all, to `1`; it is `0.5` unless said. The render is made three times,
since the loudness of the whole has to be known before its first note is
written, so it takes three times as long. One gain serves the whole file:
finished as one playlist, an album keeps its quiet pieces quieter than its
loud ones, where each piece finished alone would come out as loud as the
others. The command ends by saying what it did; a limiter that went down
more than a few decibels means the loudness asked is more than the music
can give without being squeezed. `--example analyze` measures any WAV file
the same way.

Music with drums finished louder than that is where the limiter goes down
most: it turns the whole mix down for each drum, and the music is heard to
dip on every beat. `--clip 3` flattens up to three decibels of a peak
instead, for the few milliseconds it lasts, and leaves the limiter what
passes that. It is `0`, nothing flattened, unless said.

`--example play` takes `--finish` and `--loudness` too, to hear a piece or
a playlist as it will be published. It first renders the music in silence
to hear how loud it is, a playlist that ends in whole, which takes a
moment; the gain it finds is kept while the music plays, so a change made
to a piece's file is heard louder or quieter as it was made.

## The same entry, other music

Generated music need not repeat, and a playlist that comes round does not:
each time an entry is played it is cast from another seed. A piece of loops
is then in another key, with other loops and other phrases; a written piece
keeps its notes and varies by the choices it leaves open, its versions and
its sections picked by chance; the lofi style takes another tempo and other
chords. The first time round is always the same for a given player's seed.

An entry that names its `seed` is the same music every time, and `vary no`
at the top fixes every entry at once. That is what places want in a
role-playing game: coming back to the tavern should be coming back to its
music.

## How a change is made unheard

The two pieces overlap for the length of the fade, and they do not trade
places: the one that arrives is there before the one that leaves has gone.
An entry's minutes are counted from the moment it starts to come in to the
moment the next one does, so the fade is part of both.

- **The arriving piece comes in already playing.** It has been run unheard
  for a while, so its loops are going and its room is full: twenty-five
  seconds for a piece of loops, which takes its time to gather, three for a
  piece that has a beginning worth hearing. It rises on an S-shaped curve,
  too slowly at first to be noticed, and is at its level six tenths of the
  way through the fade.
- **The leaving piece sinks at a steady rate**, in decibels, from a fifth of
  the way in to the end: under a decibel a second for a fade of forty-five
  seconds. A steady background, wind or a fire, is what the ear follows in
  a fade. Sunk evenly, and under music that has already arrived, it recedes
  without a moment when it gives way and leaves a hole.
- **The piece that leaves is thinned out**: its loops are asked to fall
  silent one after another, so that by six tenths of the fade it starts no
  new note. Two harmonies are thus never fully heard together. A written
  piece has no loops to thin: it simply sinks.
- **The two are never too loud together.** For a moment both are near their
  level; should they reach too high, they are held down at once and let
  back up slowly.

Forty-five seconds is a good length: it leaves the two pieces time to settle
into one another. A short fade, a dozen seconds, is heard as a change.

## For a role-playing game

A playlist is also a set of scenes. Give each entry the name of a place or a
moment, a long `minutes` so that nothing changes by itself, `repeat no`, and
`vary no` so that each place keeps its music:
the game master types a name and the music follows the table.
[`playlists/adventure.txt`](https://github.com/TracelineStudio/traceline-score-music/blob/c3cc3eac0d56b634d95b11770dda4d815e846df8/playlists/adventure.txt) is written that way.

## What playlists cannot do yet

- Two pieces in different keys do overlap for the length of the fade. The
  thinning hides most of it; nothing makes the arriving piece take the key
  of the one that leaves.
- Tempos are not matched either: two pieces with a beat drift against each
  other while both are heard.
- A change waits for nothing musical: it starts when it is asked for, not
  at the end of a phrase or a section.
- No random order, and no entry made rarer than another.
- A fade has one shape; it cannot be made straight, or held half-way.
- Two pieces of very different loudness are not evened out: going from a
  loud one to a quiet one is still heard as getting quieter, only slowly.
- The player's keys are the only way in: nothing else can ask for a change
  yet, such as a game or the application.
- The playlist file is not reloaded while it plays.
- Every entry is played from its beginning: coming back to a place does not
  take it up where it was left.
