# AGENTS.md

The operating guide for coding agents working on Traceline Score.
`.claude/CLAUDE.md` imports this file rather than copying it; other tools
read it directly. There is one copy of shared knowledge, on purpose.

Keep this file to what is useful in almost every session. Everything else
is a pointer: see *Where to look next*.

## What this is

A tool for writing and playing music in plain text, in Rust: pieces
written note by note, generated as loops, or played by a lofi band, and
music the engine composes by itself from a seed. The engine is
`crates/ambient` (`traceline-score`), with its tools as examples. A
standalone GPUI desktop player lives in `crates/player`; its README owns
its setup, controls and checks. The workspace defaults to the engine.
The top of `crates/ambient/src/lib.rs` is the map of the modules and says
which one
to edit for what; read it before looking for where something is decided.

## The work is judged by ear

The author listens and decides. A measure says what changed; it never says
that something sounds right.

- Say plainly what was heard, what was only measured, and what is neither.
  `docs/roadmap.md` keeps that distinction entry by entry: keep it true
  when you change something it describes.
- What an ear settled is not undone by a measure. The list is at the top
  of the roadmap, under *Where things stand*.
- A new melody or sound is proposed as several sketches to choose from, in
  `pieces/sketches/`, not as one finished answer.
- When a change wants hearing, give the exact command that plays it.

## Conventions

- Reply in French when the author writes in French. Everything written
  into the repository is in English: code, comments, identifiers, commit
  messages, documentation. The notation and playlist documents exist in
  both languages (`notation.md` and `notation.fr.md`, `playlist.md` and
  `playlist.fr.md`): a change to one is made in the other in the same
  commit.
- The prose of comments, error messages and documents is plain and says
  why. Follow the voice already there.
- An error from the notation's parser names the line, says what is wrong
  and what to write instead.
- Commit only when asked, push only when asked. Commit messages follow
  `type(ambient): what changed`, in the imperative.
- Do not credit an AI with a commit or a pull request: no co-author
  trailer naming one, no « Generated with » footer.
- Never name another piece of software in a commit message or in a
  comment in the code, except a dependency the code calls.
- Markdown is hand-wrapped at 80 columns; table rows stay on one line.
- Prefer current dependency versions. The engine itself has none, on
  purpose: a new dependency goes behind a feature, as `cpal` and
  `rustysynth` do.

## Invariants

These hold everywhere, and tests pin most of them.

- **Rendering never allocates, locks or blocks.** `AmbientEngine::render`
  is called from a real-time audio callback.
- **The output is a pure function** of the seed, the sample rate and the
  changes of mood made along the way, whatever the size of the blocks
  asked for. A change that is not meant to alter the sound must leave a
  render identical to the bit: check it by rendering before and after.
- **What is played never mixes with how it sounds.** The composing modules
  hold no audio code and know nothing of the sounding ones; only `engine`
  knows both.
- **A piece file never depends on anything outside it to be read.** A
  sampled instrument falls back on a stand-in without a bank; `soundfont`
  holds the one place that decides who plays a part.
- **The notation is versioned** (`format 1`). A new setting has a default
  that leaves every existing piece sounding as it did.
- **One owner per decision.** Before adding a helper, a constant or a
  second way to decide something, find where it is decided now.

## Setting up from nothing

A fresh clone holds the code, technical examples, fixtures and recipes. Everything below is run from the root of the repository, and
everything it makes lands under `target/ambient/`.

**The toolchain.** Rust through `rustup`: `rust-toolchain.toml` picks the
stable channel with `rustfmt` and `clippy`, and the workspace asks for Rust
1.91 or later. The engine alone needs nothing else. The `playback` feature
talks to the sound card: on Linux it needs the ALSA headers
(`libasound2-dev` on Debian and Ubuntu); on macOS and Windows nothing.

**Check the clone.** No bank is needed for this:

```bash
cargo test -p traceline-score
```

**The banks of sampled instruments.** The binary files are not kept in
Git. The recipes under `crates/ambient/bank/` name each source, where it
is fetched, its size and SHA-256, its licence, and what is taken from it.
`fetch.sh` needs `curl` and `tar`, fetches the sources that are missing
into `target/ambient/bank-sources/`, and builds the bank. A source already
there is not fetched again, and the builder refuses a file that is not the
one the recipe means.

The general bank, a download of 216 MB for a bank of 145 MB:

```bash
crates/ambient/bank/fetch.sh
```

It writes `target/ambient/traceline-ambient.sf2`, with the full upstream
notice in the bank and in a `.notices.txt` beside it. The general bank
has a [versioned package descriptor and distribution guide][bank-guide];
preparing the package does not publish it. The detailed bank is not in
that package.

[bank-guide]: crates/ambient/bank/README.md

The detailed bank, laid over the first when a piece is played. Its one
source is 1.3 GB once unpacked, for a bank of 780 MB: build it only when
the detailed piano is wanted.

```bash
crates/ambient/bank/fetch.sh crates/ambient/bank/detailed.txt target/ambient/bank-sources target/ambient/traceline-ambient-detailed.sf2
```

Once the sources are there, a bank is made again after a change to its
recipe by the same command, without fetching anything. To see what a
SoundFont holds, and so what a recipe can take from it:

```bash
cargo run -p traceline-score --release --features soundfont --example bank -- --list target/ambient/bank-sources/MuseScore_General.sf2
```

**Hear that it works.** Stage the pinned music catalog with
`python3 tools/score-pack.py`. Then play a piece on sampled instruments,
with both banks:

```bash
cargo run -p traceline-score --release --features playback,soundfont --example play -- --piece target/ambient/score-pack/pieces/chapel.txt --soundfont target/ambient/traceline-ambient.sf2 --soundfont target/ambient/traceline-ambient-detailed.sf2
```

As it starts, `play` says what plays each part: a part « played by »
something else than it asks for means the bank is missing, lacks that
instrument, or the build lacks the `soundfont` feature.

**The album.** Nothing rendered is stored either. The album is one
playlist rendered twice, for loudspeakers and for headphones; the MP3
needs `lame`:

```bash
cargo run -p traceline-score --release --example render -- --playlist target/ambient/score-pack/playlists/nebula.txt --bits 16 --out target/ambient/album/Nebula.wav
```

```bash
cargo run -p traceline-score --release --example render -- --playlist target/ambient/score-pack/playlists/nebula.txt --bits 16 --binaural --out target/ambient/album/Nebula-binaural.wav
```

```bash
lame --quiet -V 0 target/ambient/album/Nebula.wav target/ambient/album/Nebula.mp3
```

Two sessions building in the same clone share `target/`: one may rebuild a
tool without the feature the other needs. Copy the binary you rely on, or
give each session its own clone.

## Build and test

Run from the root of the repository.

```bash
cargo test -p traceline-score --features soundfont
```

```bash
cargo clippy -p traceline-score --all-targets --features soundfont,playback
```

- The suite renders audio, and is built optimised so that it takes about
  half a minute. Tests live in the module they test: run that module's
  while working, as in `cargo test -p traceline-score notation::`, and
  the whole suite before handing over.
- Tests marked `ignored` are measurements, run by hand with
  `-- --ignored --nocapture` when a number is wanted.
- Some tests need a general SoundFont, which is not in the repository,
  and pass by doing nothing without it. Name one with `AMBIENT_SOUNDFONT`,
  as in `AMBIENT_SOUNDFONT=target/ambient/bank-sources/MuseScore_General.sf2`.
- `check` says whether a piece has a stretch standing far above the rest,
  whether a held note of one of its lines falls and comes back, as two
  tones nearly alike do, and where to listen in its harmony: a chord
  that starts over a bass note it lacks, a note a take adds a semitone
  from another. It says which tracks come round again once the others
  have nothing left to start, or with their last pass cut short, and,
  as a number and no mark, how long the piece rings after its last
  note; `--playlist FILE` gives that number for an album as it ends.
  It gives each generated part's level where its `squeeze` sits, in
  the decibels a threshold is counted in.
  Last, and slowest, it plays each line alone and gives a table of how
  loud the whole and each line are in each section played. Under it,
  it marks the melody (`lead`, or `--melody NAME`) where it falls from
  one section to the next, a line that plays far under the loudest of
  its section, and a click on a line that is not struck. `--soundfont
  FILE.sf2` has it hear a piece's recorded instruments, where without
  it each is heard as what stands in for it, which the table says: a
  bank's instrument is not as loud as its stand-in. Run it on a piece
  you changed.
- Pull requests run the engine tests and the desktop player's unit tests.
  The player also runs clippy; its native playback probe is run by hand.
  See `crates/player/README.md` for its gate and native window journey.

## Files that are not in the repository

Everything made by the tools goes under `target/ambient/`, which git
ignores: renders, albums, the banks and their sources, listening notes.
Banks are hundreds of megabytes: never commit one, nor any audio that is
not a shipped asset. A recording added to `assets/`, or anything drawn
from one as the piano's table is, needs its source, its licence and its
credit in the README beside it, and in `NOTICE`.

## Where to look next

| Topic | Owner |
| --- | --- |
| Which module decides what | the top of `crates/ambient/src/lib.rs` |
| The piece format | `crates/ambient/docs/notation.md` |
| Playlists | `crates/ambient/docs/playlist.md` |
| What is built, heard and left | `crates/ambient/docs/roadmap.md` |
| What each tool takes | the top of each file in `crates/ambient/examples/` |
| The bank of sampled instruments | `crates/ambient/bank/recipe.txt`, `detailed.txt` |
| The shipped recordings, the piano's table and their licences | the README in each folder of `crates/ambient/assets/` |

## Maintaining this file

Keep it for what almost every session needs. Do not repeat what the code
already shows; point to the file that owns it. Prefer rewriting an entry
to adding one.
