# Traceline Score

Traceline Score is an engine for embedding and playing music in any app,
from endless ambient pieces to fully written scores.

A tool for writing and playing music in plain text, as a Rust library
and a few command-line tools.

**[Listen to it](https://tracelinestudio.github.io/traceline-score-music/)**:
an album and seven pieces rendered by the engine, played in the browser,
each beside the text it is written in.

A piece is a text file. It can be written note by note and played on
modelled synthesisers, generated as loops that never line up twice, or
played by a lofi band with a tempo, and one piece can mix the three. The
engine plays it as you edit it, places it for headphones or loudspeakers,
strings pieces into playlists, and renders an album ready to publish. With
no piece at all it composes by itself from a seed.

The engine does not generate music with AI. It plays a piece from its
description, the text file that sets down its composition: its notes and
sections, its loops and its tempo. With no piece at all it follows its own
rules from a seed. How that text comes to be written is its author's
business: by hand, with the help of an AI, or one and then the other. And
no neural network makes the sound: an instrument is synthesised from
rules, read from a recording, or, for the piano, played from a model
measured on the recording of a real one.

It began as an endless ambient generator in the manner of Brian Eno's
[*Music for Airports*](https://reverbmachine.com/blog/deconstructing-brian-eno-music-for-airports/):
a handful of voices, each on a loop of its own length, the lengths sharing
no common measure, so that the whole does not come round again within a
listening lifetime. That method is still how a generated piece works.

It was written for [Traceline](https://github.com/TracelineWriter), a
writing environment, to give an author music to write to, and stands on its
own.

## What it does

- **Three kinds of piece, in one notation.** A *written* piece is set down
  note by note and played on modelled synthesisers of the 1970s kind. A
  *generated* piece is loops in the manner of ambient music. A *groove* is a
  lofi band with a tempo. A piece can mix them.
- **Playlists** that go from one piece to the next without a seam.
- **The same seed always plays the same music**, whatever the size of the
  buffers asked for.
- **Real-time safe.** `AmbientEngine::render` fills a buffer the caller
  owns; it never allocates, locks or blocks.
- **No dependencies** unless asked: the engine alone is arithmetic on its
  own buffers. Two optional features add one each.
- **Headphones or loudspeakers**: a binaural placement around the head, or
  plain stereo.
- **Atmospheres**: neutral, noir, thriller, scifi, forest, cave, fireside,
  tavern and action; each with its modes, its shading and a place made of rain, air, fire,
  drips or birdsong. Tavern uses moving filtered air for a distant murmur
  and a low fire. Action adds a tense drum pattern to free ambient loops.
- **Reading styles**: Folk spaces out plucked strings, and Pulse keeps
  time with a synthetic bass and a quiet rhythm box. Both are generated
  without new recordings. See the [matched sketches](crates/ambient/examples/scores/reading-palette.md).

## Use the Rust library

The [embedding guide](crates/ambient/docs/embedding.md) covers prepared
scores, reading sessions and offline playlists. The host owns the audio
stream and supplies text and assets to the engine.

For native hosts outside Rust, the [score C ABI](crates/bridge-common/README.md)
ships in the existing iOS and Android bridges, with Swift and
Kotlin-callable control and native rendering.

## Score filenames

Save new scores as `.tlscore` in your text editor. These plain UTF-8
`format 1` files open from Finder or Files in the installed player
without starting playback. Keep existing `.tlambient` and score `.txt`
filenames; both still work through the player's **Open…** dialog.
The command-line tools read scores regardless of their suffix.

Use your text editor's **Open** or **Open With** to edit a score. See
[the notation guide](crates/ambient/docs/notation.md#the-file) for optional
plain-text editor mapping. Playlists, companion albums, styles, bank
recipes and listening-note recovery files remain `.txt`.

## Android player

The [Kotlin debug APK](apps/android/README.md) plays the bundled Attic
score offline on ARM64 Android, with Play, Pause, Stop and sample credits.

## Desktop player

A standalone [GPUI player](crates/player/README.md) opens local scores,
shows elapsed time and section, and offers Play, Stop and Volume in a
charcoal-and-green window. It uses the existing engine and built-in
sounds. It does not edit scores or play playlists.

```bash
cargo run -p traceline-player
```

On macOS, build and install an app that opens without the source folder:

```bash
crates/player/install-macos.sh
```

It installs only in `~/Applications`, using Rust 1.100.0 and Xcode, without
requiring the optional Metal Toolchain component. The app needs Rust
1.100 or later and native desktop dependencies to build; see its
README for setup, uninstall instructions and validation limits. Building
the engine alone does not build the window or add its dependencies.

## iPhone player prototype

The [iPhone player](apps/ios/README.md) plays the shipped scores with
SwiftUI transport controls and the same Rust engine. It plays the Nebula
and Solstice albums and the multipart piece Blazing Rides in their
written order, or plays any shipped score on its own, including Four hours.
The optional general SoundFont is a Wi-Fi download in Settings;
built-in sounds work without it.

To build and install it with an existing development profile on an
already-paired iPhone:

```bash
apps/ios/install.sh --device '<iPhone hardware UDID>' \
  --profile '/path/to/existing-profile.mobileprovision'
```

Run `apps/ios/install.sh --dry-run` to build without signing or using a
phone. See the iPhone player guide for setup and Simulator builds.

## Listening

Rust 1.91 or later. Everything below is run from the root of this
repository.

Play what the engine composes by itself, and change the mood as it plays:

```bash
cargo run -p traceline-score --release --features playback --example play -- --seed 7 --atmosphere noir
```

Stage the [music catalog](#music-catalog), then play a score or playlist:

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece target/ambient/score-pack/pieces/nebula-1.txt
```

```bash
cargo run -p traceline-score --release --features playback --example play -- --playlist target/ambient/score-pack/playlists/evening.txt
```

A piece given with `--piece` is read again whenever its file is saved,
without a break in the sound: change a note, save, listen.

Render to a file instead of playing:

```bash
cargo run -p traceline-score --release --example render -- --piece target/ambient/score-pack/pieces/nebula-1.txt --minutes 5 --bits 16 --out target/ambient/nebula.wav
```

Each tool says what else it takes at the top of its source, under
`crates/ambient/examples/`.

To hear the shipped pieces without building anything, the
[music page](https://tracelinestudio.github.io/traceline-score-music/)
plays them, and
[traceline-score-music](https://github.com/TracelineStudio/traceline-score-music)
has the files, in FLAC, with how each was rendered.

## Music catalog

The [music catalog](https://github.com/TracelineStudio/traceline-score-music)
keeps the scores, playlists, composition sketches, credits and FLAC releases.
From the repository root, stage the verified catalog used in the examples:

```sh
python3 tools/score-pack.py
```

This checks a SHA-256 pin before writing `target/ambient/score-pack/`.
The first run downloads the archive; later runs can verify the cached
archive offline. Keep the pack's `pieces/`, `playlists/` and `sketches/`
paths intact and retain `LICENSE` and `CREDITS.md` when redistributing it.
The engine and desktop tests use local Apache-2.0 fixtures and need no
pack. The mobile build scripts use the same pin and embed the scores,
companions and credits they need; installed apps do not fetch music.

## Writing a piece

A piece is a text file. The whole of the format is in
[`crates/ambient/docs/notation.md`](crates/ambient/docs/notation.md)
([en français](crates/ambient/docs/notation.fr.md)); it is meant to be
enough for a person, or a language model given that text, to write a piece
the engine accepts. Playlists are in
[`playlist.md`](crates/ambient/docs/playlist.md)
([en français](crates/ambient/docs/playlist.fr.md)).

Where the settings come from, the ideas of electronic music the engine
rests on and what of each is built, is in
[`theory.md`](crates/ambient/docs/theory.md).

## Sampled instruments

With the `soundfont` feature a part can be played on a recorded instrument,
`instrument sampled cello`, read from a SoundFont (`.sf2`). The engine ships
no bank: it is handed one when it plays, and any General MIDI bank will do.
A piece that names a sampled instrument still plays without a bank, each
part then falling back on the nearest of the engine's own instruments.

A bank of our own is assembled from a recipe kept with the code, which
names its sources, their licences and what is taken from each. See the
[SoundFont distribution guide](crates/ambient/bank/README.md) for the
versioned package descriptor and how to verify its files. To build it:

```bash
crates/ambient/bank/fetch.sh
```

```bash
cargo run -p traceline-score --release --features playback,soundfont --example play -- --piece target/ambient/score-pack/pieces/chapel.txt --soundfont target/ambient/traceline-ambient.sf2
```

`--soundfont` can be given more than once: each bank after the first is
laid over those before it, and an instrument is played from the last that
holds it. This is how a piano recorded in more detail is added without
making the first bank heavier.

## As a library

```rust
use traceline_score::{AmbientConfig, AmbientEngine};

let config = AmbientConfig {
    seed: 7,
    sample_rate: 48_000,
    ..AmbientConfig::default()
};
let mut engine = AmbientEngine::new(config);

// Interleaved stereo: left, right, left, right.
let mut buffer = vec![0.0f32; 2 * 48_000];
engine.render(&mut buffer);
```

For a reading app, use `SoundEngine::prepare` to pair a control producer
with a real-time renderer. The [reading transport guide][reading] lists
exact scene, style and event names and shows how to schedule transitions
and silence. It generates music without touching a score. On iOS, the
[additive C bridge](crates/ios-bridge/README.md) provides the same transport.
The [Android bridge](crates/android-bridge/README.md) uses JNI for control
and native Float32 stereo rendering for an app-owned stream.

[reading]: crates/ambient/docs/reading.md

`Piece::open` reads a piece file and `AmbientEngine::with_piece` plays it.
The `playback` feature adds `Player`, which sends a piece to the default
sound output. `Player::start_engine_with_volume` sets the gain before the
first audio sample, including `0.0` for silence. The other ways to start
playback still start at full gain. Later changes with `Player::set_volume`
still glide.

| Feature | Adds | Depends on |
| --- | --- | --- |
| `playback` | `Player`, and the `play` tool | `cpal` |
| `soundfont` | sampled instruments, and the `bank` tool | `rustysynth` |

The crate is not published on crates.io yet.

## The tools

| Tool | Does |
| --- | --- |
| `play` | plays a piece or a playlist, with the mood under your fingers |
| `render` | writes a piece or a whole playlist to a WAV file |
| `check` | says whether some stretch of a piece stands far above the rest, whether a held note comes back, and where to listen in its harmony |
| `analyze` | measures WAV files side by side |
| `bank` | builds a bank of sampled instruments from its recipe |

The optional [sound comparison recipe](tools/sound-compare/README.md)
renders two revisions. Use the quick offline check for exact sample
matches on three fixtures, or the full report for matched excerpts to
listen to.

## Where things stand

The engine is young and judged by ear, one step at a time. What is built,
what was heard and what is left are in
[`crates/ambient/docs/roadmap.md`](crates/ambient/docs/roadmap.md). The
notation is at format 1 and still grows; the library's interface is not
stable.

## Licence

The engine, technical examples and local score fixtures use the Apache
License 2.0: see [`LICENSE`](LICENSE). The separate music catalog is
distributed under CC BY 4.0 with its own credits. The migration does not
change licenses already granted for earlier releases.

The recordings the engine ships, an electric piano and a drum kit for the
lofi style, keep their own licences (CC BY 4.0 and CC0). They are named in
[`NOTICE`](NOTICE), with their sources and the credit each asks for in
[`crates/ambient/assets/lofi/README.md`](crates/ambient/assets/lofi/README.md).
An application that ships the engine with those recordings must give that
credit.

The engine's piano holds no recording, but it is a table of numbers
measured on one, the Salamander Grand Piano by Alexander Holm (CC BY 3.0),
and drawn from it. It is named in `NOTICE` too, with its source and what
was changed in
[`crates/ambient/assets/piano/README.md`](crates/ambient/assets/piano/README.md),
and an application that ships the engine must give that credit as well.
