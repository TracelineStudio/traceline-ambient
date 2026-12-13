//! Music made from plain text.
//!
//! A piece is a text file. It can be written note by note and played on
//! modelled synthesisers, generated as loops that never line up twice, or
//! played by a lofi band with a tempo, and one piece can mix the three.
//! The engine plays it, places it for headphones or loudspeakers, strings
//! pieces into playlists, and with no piece at all composes by itself
//! from a seed.
//!
//! The engine does not generate music with AI: it plays a piece from its
//! text file, which sets down its composition, and with no piece it
//! follows its own rules from a seed. How that text is written is its
//! author's business, by hand or with the help of an AI. No neural
//! network makes the sound: an instrument is synthesised from rules, read
//! from a recording, or played from a model measured on recordings.
//!
//! It began as an endless ambient generator, and that method is still how
//! a generated piece works. It is the tape-loop one of Brian Eno's
//! [*Music for Airports*](https://reverbmachine.com/blog/deconstructing-brian-eno-music-for-airports/):
//! a handful of voices, each repeating one note and a silence on a loop of
//! its own length. The lengths share no common measure, so the combined
//! pattern does not come round again within a listening lifetime.
//!
//! # Where things are decided
//!
//! The crate is split so that *what is played* never mixes with *how it
//! sounds*. Some modules compose; they hold no audio code and read as
//! rules and data:
//!
//! | To change… | Edit | It holds |
//! | --- | --- | --- |
//! | who plays, in which register, for how long | `score`, `styles/ambient.txt` | a generated piece's parts and drone; the ambient style is that file |
//! | chords, drum patterns, melody, tempo | `groove`, `styles/lofi.txt` | how a groove is played; the lofi style's tables are that file |
//! | the reading patterns and Folk's modal preference | `reading` | the timing and notes for Folk, Pulse and ambient Action |
//! | what each instrument of a part is made of | `instrument` | the palette, as a table |
//! | who plays a part that is not played by a voice, a written line given an instrument, or a line a piece declares for itself | `outboard` | the recorded piano, the measured one, the string machine, a synthesiser, a struck or a sampled instrument, a recording from outside |
//! | sampled instruments and recorded drum kits, read from a SoundFont | `soundfont` | the bank, the names, the stand-in for each when there is no bank, a kit's drums, and the table of a measured piano and the recordings from outside a bank may hold |
//! | making a bank of our own from several SoundFonts | `bank`, `bank/recipe.txt` | what is taken from where, and the tool that assembles it |
//! | pieces that follow one another without a seam | `playlist` | the playlist file, and the fade from one piece to the next |
//! | a piece set down note by note, and the lines it declares beside the five | `piece`, `notation` | the written score, and the text it is read from |
//! | which notes are allowed, when voices enter and leave | `conductor` | the harmony and its slow drift |
//! | where each of the twelve notes sits | `tuning` | the tunings a piece may name, as ratios to its tonic |
//! | the moods on offer | `atmosphere` | presets: liked modes, shading, place |
//!
//! The rest makes sound and decides nothing musical:
//!
//! | Module | Is |
//! | --- | --- |
//! | `voice` | the ambient instrument: harmonics that move, a breath, a floating pitch |
//! | `band`, `sample` | the lofi instruments: recorded electric piano and drums, a bass; `sample` also reads a recording a piece is given |
//! | `wear` | what a recording is heard through: a tape's wobble, dulled top, squeeze and hiss, a record's crackle |
//! | `machines` | a written piece's instruments: string ensemble and phaser, synthesisers, rhythm box, wind, tape echo |
//! | `cloud` | a cloud of grains: a sound's last seconds played back as many short pieces of it, and held |
//! | `vocoder` | a recorded voice that shapes a line: the line's notes give the pitch, the voice the articulation |
//! | `wavetable` | the `table` wave of those synthesisers: the rows of shapes, and how one is read between two |
//! | `piano` | the engine's own piano: a grand played from a table of its partials, which `tools/piano-model` writes and `assets/piano` holds; and its free strings, which answer under the pedal |
//! | `place` | rain, air, fire, drips and birdsong, from noise |
//! | `reverb` | the space |
//! | `spatial` | placement around the head, for headphones |
//! | `engine` | the clock and the mixing desk |
//! | `sound`, `cue` | reading transport, frames, overlaps and short scene-tinted cues |
//! | `heard` | which of a piece's sounds are heard: one alone, or all but one |
//! | `finish` | what a render is given before it is published: loudness, glue, flattened peaks, a limiter |
//! | `dsp`, `rng` | shared parts: noise, a filter, the seeded chance |
//! | `playback` | the sound card, behind the `playback` feature |
//!
//! Dependencies run one way: the composing modules know nothing of the
//! sounding ones, and only `engine` knows both.
//!
//! # Using it
//!
//! [`AmbientEngine::render`] fills a buffer the caller owns; it never
//! allocates, locks or blocks, so it can be called from a real-time audio
//! callback. The output is a pure function of the seed, the sample rate
//! and the changes of mood made along the way, whatever the size of the
//! blocks it is asked for.
//!
//! What the piece is about is data: an [`Atmosphere`] names the modes it
//! likes, how it is shaded, and a [`Place`]; an intensity from 0 to 1
//! leans it darker and fuller. All of it can change while the piece plays.
//! A generated piece has a [`Style`]: ambient's free loops, lofi's band,
//! Folk's spaced plucks or Pulse's straight bass rhythm. A [`Scene`] maps
//! a reading app's names to atmospheres without renaming score keywords.
//!
//! A piece can also be *written*: [`Piece::parse`] reads a score from
//! text, note by note and section by section, and
//! [`AmbientEngine::with_piece`] plays it on synthesisers of the 1970s
//! kind. See the `notation` module for how such a text is written.
//!
//! [`Spatial::Binaural`] places each voice on a slow orbit around the
//! listener's head, for headphones.
//!
//! The optional `playback` feature adds `Player`, which sends a piece to
//! the default sound output. It is the only part with a dependency.

mod atmosphere;
mod band;
pub mod bank;
mod cloud;
mod conductor;
mod cue;
mod dsp;
mod engine;
mod events;
pub mod finish;
mod groove;
mod heard;
mod instrument;
pub mod levels;
mod machines;
mod modal;
mod notation;
mod outboard;
mod piano;
mod piece;
mod place;
#[cfg(feature = "playback")]
mod playback;
mod playlist;
mod reading;
mod reverb;
mod rng;
mod sample;
mod score;
mod sound;
mod soundfont;
mod spatial;
mod tuning;
mod variation;
mod vocoder;
mod voice;
mod wavetable;
mod wear;

pub use atmosphere::{Atmosphere, Place, Scene};
pub use cue::SoundEvent;
pub use engine::{AmbientConfig, AmbientEngine, PartLevel, Spatial, Style, Tracks};
pub use heard::Heard;
pub use notation::PieceError;
pub use piece::{
    AddedNote, Bite, ComesRound, DrumKit, Ending, Held, Lfo, LfoShape, OffChord, Pass, Passage,
    Patch, Piece, Round, Singer, Sounds, Table, Vowel, Wave,
};
#[cfg(feature = "playback")]
pub use playback::{Load, PlaybackError, PlaybackPosition, Player, PositionReader, VolumeControl};
pub use playlist::{Deck, Playlist, PlaylistEnd, PlaylistRun};
pub use rng::seed_from_text;
pub use sound::{
    intensity_from_level, Intensity, SoundControl, SoundEngine, SoundError, SoundState, Transition,
};
pub use soundfont::SoundBank;

#[cfg(test)]
fn catalog_root() -> std::path::PathBuf {
    std::env::var_os("AMBIENT_SCORE_PACK")
        .expect("set AMBIENT_SCORE_PACK to the verified pack from tools/score-pack.py")
        .into()
}
