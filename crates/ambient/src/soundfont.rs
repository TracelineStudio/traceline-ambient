//! Sampled instruments: real ones, recorded, read from a SoundFont.
//!
//! A SoundFont is a bank of recordings of instruments, note by note, in a
//! file of its own. With the `soundfont` feature the engine can play a
//! generated part on any instrument of such a bank; the playing is done by
//! the `rustysynth` crate, and everything after it, the reverberation, the
//! placing around the listener, the mix, stays the engine's own.
//!
//! The engine ships no bank: one is handed to it when it is built. A piece
//! that names a sampled instrument still plays without one, or without
//! the feature: each instrument then falls back on the nearest of the
//! engine's own, so that a piece file never depends on a bank to be read.
//!
//! Instruments are named as General MIDI numbers them, which is how every
//! general bank is laid out: a number from 0 to 127, and for the common
//! ones a name.
//!
//! A SoundFont can hold several instruments under one of those numbers,
//! each in a *bank* of its own, the first being General MIDI's. One in
//! another bank is written with the bank after a dot, `48.1`. That is
//! where an instrument of our own making lives, one that no general bank
//! has: in the bank [`OURS`], under the number of the General MIDI
//! instrument it is made from. A general bank is then never asked for it
//! under the number of another: it lacks it, and the stand-in plays.
//!
//! A SoundFont keeps its drum kits in a bank apart, a whole kit under
//! each number and a drum on each key. A written piece may take its
//! drums from one, see [`RecordedDrum`]; without a bank that holds it,
//! the rhythm box plays them.

use crate::groove::Drum;
use crate::instrument::{Instrument, Label};
use crate::piano::Table;
use crate::piece::Played;
use crate::sample::Sample;
use std::sync::Arc;

/// The number of the piano, which a measured one is played in place of:
/// the piano of a SoundFont's first bank, which a piece names `piano`.
const PIANO: u16 = 0;

/// How hard an instrument is played for a part's level, as a MIDI
/// velocity: a part at the usual `0.1` is played mezzo-piano.
const STRIKE: f32 = 640.0;

/// The velocity a part's level strikes a sampled instrument at.
pub(crate) fn velocity(level: f32) -> i32 {
    (STRIKE * level).clamp(16.0, 120.0) as i32
}

/// How many instruments one bank of a SoundFont numbers. An instrument is
/// known here by a single number: this many times its bank, plus its
/// General MIDI program, counted from 0.
const PER_BANK: u16 = 128;

/// The bank of a SoundFont that instruments of our own making are written
/// in. A general bank may have a variation of its own there: this is one
/// number, to be changed here and the bank built again.
const OURS: u16 = 1;

/// The bank of a SoundFont that holds its drum kits: each of its numbers
/// is a whole kit, a drum to a key.
const KITS_BANK: u16 = 128;

/// The recorded kits a piece can ask for by name, with their number in
/// that bank. Any other can be asked for by number.
const KITS: [(&str, u8); 7] = [
    ("standard", 0),
    ("room", 8),
    ("power", 16),
    ("electronic", 24),
    ("jazz", 32),
    ("brush", 40),
    ("orchestra", 48),
];

/// The recorded kit a piece names, by its name or by its number, from 0
/// to 127.
pub(crate) fn kit(name: &str) -> Option<u8> {
    KITS.iter()
        .find(|(known, _)| *known == name)
        .map(|(_, number)| *number)
        .or_else(|| name.parse().ok().filter(|number| *number < 128))
}

/// The number a SoundFont holds a kit at, as an instrument's is: see
/// [`place`].
pub(crate) fn kit_number(kit: u8) -> u16 {
    number(KITS_BANK, u16::from(kit))
}

/// Whether a number is a kit's: a line may be given one, and its notes
/// are then the kit's keys, a drum each.
pub(crate) fn is_kit(number: u16) -> bool {
    place(number).0 == KITS_BANK
}

/// The name of a recorded kit, as a piece would write it.
pub(crate) fn kit_name(kit: u8) -> String {
    KITS.iter()
        .find(|(_, known)| *known == kit)
        .map_or_else(|| kit.to_string(), |(name, _)| (*name).to_string())
}

/// The names a piece can ask a recorded kit by, for a message that lists
/// them.
pub(crate) fn kit_names() -> String {
    KITS.map(|(name, _)| name).join(", ")
}

/// Whether a recorded kit can be played here: with a bank that holds it,
/// at that sample rate. Without, the kit the piece names beside it
/// plays, or the rhythm box. This is the one place that decides it: the
/// engine plays by it, and a piece reports by it.
pub(crate) fn kit_played(kit: u8, bank: Option<&SoundBank>, sample_rate: f64) -> bool {
    bank.is_some_and(|bank| bank.plays_at(sample_rate) && bank.has(kit_number(kit)))
}

/// The key every kit keeps a drum on.
#[cfg(feature = "soundfont")]
fn drum_key(drum: Drum) -> i32 {
    match drum {
        Drum::Kick => 36,
        Drum::Snare => 38,
        Drum::Clap => 39,
        Drum::Hat => 42,
        Drum::HatPedal => 44,
        Drum::Open => 46,
        Drum::Crash => 49,
    }
}

/// How hard a drum of a recorded kit is struck for a strength written
/// in a grid, as a MIDI velocity: a normal hit (`x`, written 0.6) is a
/// firm one, an accent the hardest a kit has, a soft one half as hard.
#[cfg(feature = "soundfont")]
fn drum_velocity(written: f32) -> i32 {
    (160.0 * written).clamp(8.0, 127.0) as i32
}

/// One drum of a recorded kit, read from a bank. A drum has a player of
/// its own, so that each keeps its level beside the others and is driven
/// and worn as a drum of the rhythm box is. Without the `soundfont`
/// feature there is none to make.
pub(crate) struct RecordedDrum {
    #[cfg(feature = "soundfont")]
    struck: sampled::Struck,
}

impl RecordedDrum {
    /// `None` if the kit cannot be played here: see [`kit_played`].
    pub(crate) fn new(kit: u8, bank: Option<&SoundBank>, sample_rate: f64) -> Option<Self> {
        if !kit_played(kit, bank, sample_rate) {
            return None;
        }
        #[cfg(feature = "soundfont")]
        {
            let struck = sampled::Struck::new(bank?, kit_number(kit), sample_rate)?;
            Some(Self { struck })
        }
        #[cfg(not(feature = "soundfont"))]
        {
            None
        }
    }

    /// Strikes the drum, at a strength written in a grid.
    pub(crate) fn strike(&mut self, drum: Drum, written: f32) {
        #[cfg(feature = "soundfont")]
        self.struck.strike(drum_key(drum), drum_velocity(written));
        #[cfg(not(feature = "soundfont"))]
        let _ = (drum, written);
    }

    /// Stops what rings at once: an open hat, when it is closed.
    pub(crate) fn choke(&mut self) {
        #[cfg(feature = "soundfont")]
        self.struck.choke();
    }

    /// Renders the next block. To be called once every control block.
    pub(crate) fn control(&mut self) {
        #[cfg(feature = "soundfont")]
        self.struck.control();
    }

    pub(crate) fn tick(&mut self) -> (f32, f32) {
        #[cfg(feature = "soundfont")]
        {
            self.struck.tick()
        }
        #[cfg(not(feature = "soundfont"))]
        {
            (0.0, 0.0)
        }
    }
}

/// The bank and the program a SoundFont holds an instrument at.
pub(crate) fn place(number: u16) -> (u16, u16) {
    (number / PER_BANK, number % PER_BANK)
}

/// The number of the instrument a SoundFont holds at a bank and a program.
pub(crate) const fn number(bank: u16, program: u16) -> u16 {
    PER_BANK * bank + program
}

/// The instruments a piece can ask for by name, with their number. Any
/// other can be asked for by number.
pub(crate) const PROGRAMS: [(&str, u16); 39] = [
    ("piano", 0),
    ("electric-piano", 4),
    ("harpsichord", 6),
    ("celesta", 8),
    ("glockenspiel", 9),
    ("music-box", 10),
    ("vibraphone", 11),
    ("marimba", 12),
    ("tubular-bells", 14),
    ("organ", 19),
    ("accordion", 21),
    ("guitar", 24),
    ("steel-guitar", 25),
    ("double-bass", 32),
    ("violin", 40),
    ("viola", 41),
    ("cello", 42),
    ("contrabass", 43),
    ("tremolo-strings", 44),
    ("pizzicato", 45),
    ("harp", 46),
    ("timpani", 47),
    ("string-section", 48),
    // Ours: the string section, made to speak on a short note.
    ("short-strings", number(OURS, 48)),
    ("choir", 52),
    ("trumpet", 56),
    ("trombone", 57),
    ("tuba", 58),
    ("muted-trumpet", 59),
    ("horn", 60),
    ("oboe", 68),
    ("english-horn", 69),
    ("bassoon", 70),
    ("clarinet", 71),
    ("flute", 73),
    ("pan-flute", 75),
    ("warm-pad", 89),
    ("halo-pad", 94),
    ("crystal", 98),
];

/// The instrument a piece names, by its name or by its number: a General
/// MIDI program from 0 to 127 and, when it is not in the first bank of a
/// SoundFont, its bank after a dot, from 1 to 127.
pub(crate) fn program(name: &str) -> Option<u16> {
    let known = PROGRAMS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, number)| *number);
    // A kit, for a line that plays its keys: « kit » and its name.
    if let Some(kit) = name.strip_prefix("kit ") {
        return self::kit(kit.trim()).map(kit_number);
    }
    known.or_else(|| {
        let (program, bank) = name.split_once('.').unwrap_or((name, "0"));
        let under = |text: &str| text.parse().ok().filter(|number| *number < PER_BANK);
        Some(number(under(bank)?, under(program)?))
    })
}

/// The name of an instrument, as a piece would write it: its name if it
/// has one, its number otherwise.
pub(crate) fn program_name(number: u16) -> String {
    let (bank, program) = place(number);
    PROGRAMS
        .iter()
        .find(|(_, known)| *known == number)
        .map_or_else(
            || match bank {
                0 => program.to_string(),
                // A kit, as a recipe takes it. It is never more than
                // 127: a program is under 128.
                KITS_BANK => format!("kit {}", kit_name(program as u8)),
                _ => format!("{program}.{bank}"),
            },
            |(name, _)| (*name).to_string(),
        )
}

/// What plays a part, once it is known whether there is a bank: the
/// instrument the part names, unless it is a sampled one that cannot be
/// played here. It then gives way to the stand-in the part chose, or to
/// the nearest of the engine's own. This is the one place that decides
/// it: the engine plays by it, and a piece reports by it.
pub(crate) fn played_by(
    instrument: Instrument,
    stand_in: Option<Instrument>,
    bank: Option<&SoundBank>,
    sample_rate: f64,
) -> Instrument {
    let Instrument::Sampled(program) = instrument else {
        return instrument;
    };
    let playable = bank.is_some_and(|bank| bank.plays(program, sample_rate));
    if playable {
        instrument
    } else {
        stand_in.unwrap_or_else(|| fallback(program))
    }
}

/// What plays a written line that names an instrument, once it is known
/// whether there is a bank; `None` is the line's own synthesiser. An
/// instrument of the engine's plays as asked. A sampled one plays if the
/// bank has it and can be played here; otherwise the line falls on the
/// stand-in the piece chose, or on its synthesiser, set as the piece sets
/// it: a line was written for that machine before it was given another.
pub(crate) fn line_played_by(
    played: Played,
    bank: Option<&SoundBank>,
    sample_rate: f64,
) -> Option<Instrument> {
    let Instrument::Sampled(program) = played.instrument else {
        return Some(played.instrument);
    };
    let playable = bank.is_some_and(|bank| bank.plays(program, sample_rate));
    if playable {
        Some(played.instrument)
    } else {
        played.stand_in
    }
}

/// Whether what plays a line has a pedal, and so lets a note ring for as
/// long as the piece's pedal holds it: the engine's piano, the recorded
/// electric piano, and the pianos of a bank, electric ones among them.
/// This is the one place that decides it.
pub(crate) fn pedalled(instrument: Instrument) -> bool {
    match instrument {
        Instrument::Piano | Instrument::Keys => true,
        Instrument::Sampled(number) => !is_kit(number) && place(number).1 < 6,
        _ => false,
    }
}

/// The engine's own instrument nearest to a sampled one, for when there
/// is no bank to play it from. General MIDI groups its programs in
/// families of eight, which is most of what this needs to know; one in
/// another bank is of the family of its program.
pub(crate) fn fallback(number: u16) -> Instrument {
    // A kit's keys are drums: a deep tom is the nearest to most of them.
    if is_kit(number) {
        return Instrument::named("tom-deep").unwrap_or(Instrument::Pluck);
    }
    match place(number).1 {
        // The pianos that have strings and a soundboard: the engine has
        // one of its own, measured on a grand.
        0..=3 => Instrument::Piano,
        // Electric pianos, the harpsichord and the clavinet.
        4..=7 => Instrument::Keys,
        // Struck metal, wood and glass.
        8..=15 => Instrument::Glass,
        // Organs and accordions.
        16..=23 => Instrument::Reed,
        // Guitars and basses.
        24..=39 => Instrument::Pluck,
        // Pizzicato, harp and timpani among the strings.
        45..=47 => Instrument::Pluck,
        // Solo strings and string sections.
        40..=51 => Instrument::Strings,
        // Voices.
        52..=54 => Instrument::Pad,
        55 => Instrument::Strings,
        // Brass and reeds.
        56..=71 => Instrument::Reed,
        // Flutes and pipes.
        72..=79 => Instrument::Flute,
        // Synthesiser leads.
        80..=87 => Instrument::Reed,
        // Synthesiser pads and effects.
        88..=103 => Instrument::Pad,
        // Plucked instruments of the world, bells, and the rest.
        _ => Instrument::Pluck,
    }
}

/// How loud a kit is when a line plays its keys, as a family is below.
/// Set by measurement on a general bank's toms: struck hard, `strike
/// 0.8`, they are as loud as the engine's own deep tom on that line.
#[cfg(feature = "soundfont")]
const KIT_ON_A_LINE: f32 = 1.2;

/// How long a drum of a kit rings at least when a line plays it,
/// however short its note is written: a drum is struck, not held.
#[cfg(feature = "soundfont")]
const KIT_RINGS: f64 = 4.0;

/// How loud a sampled instrument is against the others, by its family: a
/// struck or plucked note is mostly its dying away, and is given more so
/// that its part keeps its place. Measured on a general bank.
#[cfg(feature = "soundfont")]
pub(crate) fn family_level(number: u16) -> f32 {
    if is_kit(number) {
        return KIT_ON_A_LINE;
    }
    match place(number).1 {
        // Pianos.
        0..=7 => 2.0,
        // Struck metal and wood, guitars, basses, pizzicato and harp.
        8..=15 | 24..=39 | 45..=47 | 104..=127 => 3.0,
        // Synthesiser pads sit far back in most banks.
        88..=95 => 1.7,
        _ => 1.0,
    }
}

/// A bank of sampled instruments, read from a SoundFont file (`.sf2`),
/// with any number of others laid over it: see [`SoundBank::improved_by`].
/// It may also hold a piano that was measured and written down as a
/// table, see [`SoundBank::measured_piano`], and recordings from outside,
/// each under the name a piece calls it by: see [`SoundBank::recording`].
/// Cheap to clone: the recordings and the table are shared.
#[derive(Clone)]
pub struct SoundBank {
    /// The files this bank is made of, the first read at the bottom. An
    /// instrument is played from the last that holds it.
    #[cfg(feature = "soundfont")]
    fonts: Vec<std::sync::Arc<rustysynth::SoundFont>>,
    /// A measured piano, played in place of any piano of the files.
    piano: Option<Arc<Table>>,
    /// The recordings from outside, each under its name. One given again
    /// under a name is the one played.
    recordings: Vec<(Label, Arc<Vec<Sample>>)>,
}

impl SoundBank {
    /// Reads a bank from the bytes of a SoundFont file. The whole bank is
    /// kept in memory. Fails with a reason if the bytes are not a
    /// SoundFont this engine reads (SF2; the compressed SF3 is not), or if
    /// the engine was built without the `soundfont` feature.
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        #[cfg(feature = "soundfont")]
        {
            Self::read_from(bytes)
        }
        #[cfg(not(feature = "soundfont"))]
        {
            let _ = bytes;
            Err("this engine was built without sampled instruments: build it with the « soundfont » feature".into())
        }
    }

    /// Reads a bank without first making a second copy of the input file.
    /// Callers handling downloads must verify the bytes before parsing: the
    /// parser allocates from sizes in the file headers.
    #[cfg(feature = "soundfont")]
    pub fn read_from(mut reader: impl std::io::Read) -> Result<Self, String> {
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            rustysynth::SoundFont::new(&mut reader)
        }));
        match read {
            Ok(Ok(font)) => Ok(Self {
                fonts: vec![std::sync::Arc::new(font)],
                piano: None,
                recordings: Vec::new(),
            }),
            Ok(Err(error)) => Err(format!("not a SoundFont this engine reads: {error}")),
            Err(_) => Err("not a SoundFont this engine reads: the file is damaged".into()),
        }
    }

    /// Reads a bank from a file.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::read(&bytes).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// A bank of one instrument: a piano that was measured and written
    /// down as a table of its partials, which `tools/piano-model` makes
    /// from a recorded one. A part that asks for a sampled piano is then
    /// played from the table, by the engine itself: this needs no
    /// feature, and plays at any sample rate. Laid over another bank
    /// with [`SoundBank::improved_by`], it takes the place of that
    /// bank's piano and leaves it every other instrument. Fails with the
    /// line that is wrong if the text is not such a table.
    pub fn measured_piano(table: &str) -> Result<Self, String> {
        Ok(Self {
            #[cfg(feature = "soundfont")]
            fonts: Vec::new(),
            piano: Some(Arc::new(Table::read(table)?)),
            recordings: Vec::new(),
        })
    }

    /// Reads the table of a measured piano from a file.
    pub fn open_measured_piano(path: impl AsRef<std::path::Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Self::measured_piano(&text).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// A bank of one recording from outside, a beat, a word, a noise,
    /// under the name a piece calls it by, read from the bytes of a WAV
    /// file: 16-bit PCM, and two channels are mixed down to one. A line
    /// that asks for a recording of that name plays it; one that asks for
    /// a name no bank holds is silent, and the piece plays without it.
    /// This needs no feature, and plays at any sample rate. Laid over
    /// another bank with [`SoundBank::improved_by`], it adds its
    /// recording to what that bank holds. Fails with a reason if the
    /// name is not one a piece can write, or the bytes not such a file.
    pub fn recording(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let label = Label::new(name).ok_or_else(|| {
            format!(
                "« {name} » cannot name a recording: a name is letters without accents, digits and dashes, {} at most, as in « break »",
                Label::MOST
            )
        })?;
        let sample = Sample::from_wav(bytes).map_err(|why| {
            format!("not a recording this engine reads, a WAV file of 16-bit PCM: {why}")
        })?;
        Ok(Self {
            #[cfg(feature = "soundfont")]
            fonts: Vec::new(),
            piano: None,
            recordings: vec![(label, Arc::new(vec![sample]))],
        })
    }

    /// Reads a recording from a file, under the name a piece calls it by.
    pub fn open_recording(name: &str, path: impl AsRef<std::path::Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::recording(name, &bytes).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Whether the bank holds a recording under that name.
    pub fn has_recording(&self, name: &str) -> bool {
        Label::new(name).is_some_and(|label| self.recorded(label).is_some())
    }

    /// The recording a piece calls by that name, if the bank holds one:
    /// the last given under it.
    pub(crate) fn recorded(&self, label: Label) -> Option<&Arc<Vec<Sample>>> {
        self.recordings
            .iter()
            .rev()
            .find(|(held, _)| *held == label)
            .map(|(_, recorded)| recorded)
    }

    /// This bank with another laid over it: an instrument the other holds
    /// is played from the other, and every instrument it lacks is still
    /// played from this one. This is how a few instruments recorded in
    /// more detail, a piano above all, are added to a general bank without
    /// making one heavy file of the two. It can be done again: the last
    /// bank laid over is the first asked.
    #[must_use]
    pub fn improved_by(self, better: SoundBank) -> Self {
        let mut recordings = self.recordings;
        recordings.extend(better.recordings);
        #[cfg(feature = "soundfont")]
        {
            let mut fonts = self.fonts;
            fonts.extend(better.fonts);
            Self {
                fonts,
                piano: better.piano.or(self.piano),
                recordings,
            }
        }
        #[cfg(not(feature = "soundfont"))]
        {
            Self {
                piano: better.piano.or(self.piano),
                recordings,
            }
        }
    }

    /// The file an instrument is played from: the last laid over that
    /// holds it. A file asked for an instrument it lacks would play its
    /// first instead, usually a piano, without a word: better the
    /// stand-in. This is the one place that decides it.
    #[cfg(feature = "soundfont")]
    fn font(&self, number: u16) -> Option<&std::sync::Arc<rustysynth::SoundFont>> {
        let (bank, program) = place(number);
        self.fonts.iter().rev().find(|font| {
            font.get_presets().iter().any(|preset| {
                preset.get_bank_number() == i32::from(bank)
                    && preset.get_patch_number() == i32::from(program)
            })
        })
    }

    /// Whether a part can be played from this bank's files at that
    /// sample rate.
    fn plays_at(&self, sample_rate: f64) -> bool {
        cfg!(feature = "soundfont") && (16_000.0..=192_000.0).contains(&sample_rate)
    }

    /// The measured piano, if the bank holds one and that instrument is
    /// the piano. It is played before any piano of the files: it was
    /// handed over to be heard.
    pub(crate) fn measured(&self, program: u16) -> Option<&Arc<Table>> {
        self.piano.as_ref().filter(|_| program == PIANO)
    }

    /// Whether the bank plays that instrument at that sample rate, from
    /// its measured piano or from its files. This is the one place that
    /// decides it.
    pub(crate) fn plays(&self, program: u16, sample_rate: f64) -> bool {
        self.measured(program).is_some() || (self.plays_at(sample_rate) && self.has(program))
    }

    /// Whether the bank holds that instrument, in any of its files.
    pub(crate) fn has(&self, program: u16) -> bool {
        #[cfg(feature = "soundfont")]
        {
            self.font(program).is_some()
        }
        #[cfg(not(feature = "soundfont"))]
        {
            let _ = program;
            false
        }
    }
}

impl std::fmt::Debug for SoundBank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SoundBank")
    }
}

#[cfg(feature = "soundfont")]
pub(crate) use sampled::Sampled;

#[cfg(feature = "soundfont")]
mod sampled {
    use super::SoundBank;
    use rustysynth::{Synthesizer, SynthesizerSettings};

    /// Frames rendered at a time: the engine's control block, so that the
    /// sound does not depend on how the engine's caller cuts its buffers.
    pub(crate) const BLOCK: usize = 32;

    /// How many notes of a part may be held at once.
    const NOTES: usize = 24;

    /// How loud a sampled instrument is for a part, against the pad at the
    /// same level. Set by measurement on a general bank; banks differ, and
    /// so do instruments within one.
    const LEVEL: f32 = 2.0;

    /// One note being held.
    #[derive(Clone, Copy)]
    struct Held {
        /// Its key; `-1` is a free place.
        key: i32,
        /// The channel of the player it is on: see [`Sampled::play`].
        channel: i32,
        /// The frames left before it is let go.
        left: i64,
    }

    /// The channels of the player a note may be on: all but the one a
    /// bank keeps for its drums.
    fn channels() -> impl Iterator<Item = i32> {
        (0..Synthesizer::CHANNEL_COUNT as i32)
            .filter(|channel| *channel != Synthesizer::PERCUSSION_CHANNEL as i32)
    }

    /// How loud a drum of a recorded kit is, against the same drum of
    /// the rhythm box at the same level. Set by measurement on four kits
    /// of a general bank, a grid of kick, snare and hats with nothing
    /// driven: their strokes then peak where the box's do, and the four
    /// are within two decibels of one another.
    const KIT_LEVEL: f32 = 5.0;

    /// One drum of a recorded kit: a player of its own, which holds the
    /// whole kit and is struck on one drum's keys.
    pub(crate) struct Struck {
        synth: Synthesizer,
        left: [f32; BLOCK],
        right: [f32; BLOCK],
        at: usize,
    }

    impl Struck {
        /// `None` if the bank lacks the kit, or cannot be played at that
        /// sample rate.
        pub(crate) fn new(bank: &SoundBank, number: u16, sample_rate: f64) -> Option<Self> {
            let mut settings = SynthesizerSettings::new(sample_rate as i32);
            settings.enable_reverb_and_chorus = false;
            let mut synth = Synthesizer::new(bank.font(number)?, &settings).ok()?;
            let (variation, patch) = super::place(number);
            synth.process_midi_message(0, 0xB0, 0, i32::from(variation));
            synth.process_midi_message(0, 0xC0, i32::from(patch), 0);
            Some(Self {
                synth,
                left: [0.0; BLOCK],
                right: [0.0; BLOCK],
                at: BLOCK,
            })
        }

        /// Strikes a key. The stroke before it on that key is let go,
        /// as a skin struck again is: a kit lets it ring out or not.
        pub(crate) fn strike(&mut self, key: i32, velocity: i32) {
            self.synth.note_off(0, key);
            self.synth.note_on(0, key, velocity);
        }

        pub(crate) fn choke(&mut self) {
            self.synth.note_off_all(true);
        }

        /// Renders the next block. To be called once every [`BLOCK`]
        /// frames.
        pub(crate) fn control(&mut self) {
            self.synth.render(&mut self.left, &mut self.right);
            self.at = 0;
        }

        pub(crate) fn tick(&mut self) -> (f32, f32) {
            if self.at >= BLOCK {
                return (0.0, 0.0);
            }
            let frame = (
                KIT_LEVEL * self.left[self.at],
                KIT_LEVEL * self.right[self.at],
            );
            self.at += 1;
            frame
        }
    }

    /// One part played on a sampled instrument.
    pub(crate) struct Sampled {
        synth: Synthesizer,
        left: [f32; BLOCK],
        right: [f32; BLOCK],
        at: usize,
        level: f32,
        held: [Held; NOTES],
        /// Whether it is a kit, whose notes are drums.
        kit: bool,
    }

    impl Sampled {
        /// `None` if the bank lacks the instrument, or cannot be played
        /// at that sample rate.
        pub(crate) fn new(
            bank: &SoundBank,
            program: u16,
            vibrato_cents: f32,
            sample_rate: f64,
        ) -> Option<Self> {
            let mut settings = SynthesizerSettings::new(sample_rate as i32);
            // The engine has a reverberation of its own.
            settings.enable_reverb_and_chorus = false;
            let mut synth = Synthesizer::new(bank.font(program)?, &settings).ok()?;
            let (variation, patch) = super::place(program);
            // The modulation wheel is the vibrato a bank gives its
            // instruments.
            let wheel = (4.0 * vibrato_cents).clamp(0.0, 127.0) as i32;
            // Every channel is set alike: a note is on the first that
            // does not hold its key already.
            for channel in channels() {
                // A synthesiser starts in the first bank of its file: it
                // is told of another, and of nothing when there is none
                // to tell.
                if variation != 0 {
                    synth.process_midi_message(channel, 0xB0, 0, i32::from(variation));
                }
                synth.process_midi_message(channel, 0xC0, i32::from(patch), 0);
                synth.process_midi_message(channel, 0xB0, 1, wheel);
            }
            Some(Self {
                synth,
                left: [0.0; BLOCK],
                right: [0.0; BLOCK],
                at: BLOCK,
                level: LEVEL * super::family_level(program),
                kit: super::is_kit(program),
                held: [Held {
                    key: -1,
                    channel: 0,
                    left: 0,
                }; NOTES],
            })
        }

        /// Starts a note, held for `hold` seconds.
        ///
        /// A note said again while its key is still held is a note of its
        /// own: each of the two is let go when its own time is over. The
        /// player lets go of a key, not of one note on it, so the first
        /// of two notes on a key let go of both. A lead joins its notes,
        /// each held until a little after the next has started: of a note
        /// said twice on the bank's horns, the second was silent when it
        /// had hardly begun. And two loops of a part that met on a note
        /// both ended when the time of one was over. The player has
        /// channels, each of which lets go of its own keys: a key that is
        /// held on one is played on the next.
        pub(crate) fn play(&mut self, note: i32, level: f32, hold: f64, sample_rate: f64) {
            let key = note.clamp(0, 127);
            // A free place, or that of the note that has the least left
            // to live.
            let place = self
                .held
                .iter()
                .position(|held| held.key < 0)
                .unwrap_or_else(|| {
                    (0..NOTES)
                        .min_by_key(|index| self.held[*index].left)
                        .unwrap_or(0)
                });
            self.let_go(place);
            let taken = |channel: &i32| {
                self.held
                    .iter()
                    .any(|held| held.key == key && held.channel == *channel)
            };
            let channel = match channels().find(|channel| !taken(channel)) {
                Some(channel) => channel,
                // The key is held on every channel: of its notes, the
                // one nearest its end gives way.
                None => {
                    let nearest = (0..NOTES)
                        .filter(|index| self.held[*index].key == key)
                        .min_by_key(|index| self.held[*index].left)
                        .unwrap_or(place);
                    self.let_go(nearest);
                    self.held[nearest].channel
                }
            };
            self.synth.note_on(channel, key, super::velocity(level));
            let hold = if self.kit {
                hold.max(super::KIT_RINGS)
            } else {
                hold
            };
            self.held[place] = Held {
                key,
                channel,
                left: (hold * sample_rate) as i64,
            };
        }

        /// Lets go the note held in a place, if there is one.
        fn let_go(&mut self, place: usize) {
            let held = &mut self.held[place];
            if held.key >= 0 {
                self.synth.note_off(held.channel, held.key);
                held.key = -1;
            }
        }

        /// Renders the next block, and lets go the notes whose hold is
        /// over. To be called once every [`BLOCK`] frames.
        pub(crate) fn control(&mut self) {
            for place in 0..NOTES {
                if self.held[place].key < 0 {
                    continue;
                }
                self.held[place].left -= BLOCK as i64;
                if self.held[place].left <= 0 {
                    self.let_go(place);
                }
            }
            self.synth.render(&mut self.left, &mut self.right);
            self.at = 0;
        }

        pub(crate) fn tick(&mut self) -> (f32, f32) {
            if self.at >= BLOCK {
                return (0.0, 0.0);
            }
            let frame = (
                self.level * self.left[self.at],
                self.level * self.right[self.at],
            );
            self.at += 1;
            frame
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bank_holds_a_recording_under_the_name_a_piece_calls_it_by() {
        let wav = |level: i16| crate::sample::wav_bytes(8_000, 1, &[level; 80]);
        let bank = SoundBank::recording("break", &wav(16_384)).expect("a recording");
        assert!(bank.has_recording("break"));
        assert!(!bank.has_recording("word"));
        // It holds no instrument: a part that asks for one is stood in
        // for as it would be without a bank.
        assert!(!bank.plays(42, 48_000.0));
        // Laid over another, each keeps what it holds, and a recording
        // given again under a name is the one played.
        let word = SoundBank::recording("word", &wav(8_192)).expect("a recording");
        let louder = SoundBank::recording("break", &wav(32_767)).expect("a recording");
        let both = bank.clone().improved_by(word).improved_by(louder);
        assert!(both.has_recording("break") && both.has_recording("word"));
        let label = Label::new("break").expect("a name");
        let first = bank.recorded(label).expect("held");
        let last = both.recorded(label).expect("held");
        assert!(!Arc::ptr_eq(first, last));
        // A name a piece cannot write is refused, and so is a file that
        // is not a recording, each with what is read.
        for name in ["", "two words", "été", "a-name-far-too-long-to-be-written"] {
            let refused = SoundBank::recording(name, &wav(1)).unwrap_err();
            assert!(
                refused.contains("cannot name a recording"),
                "{name}: {refused}"
            );
        }
        let refused = SoundBank::recording("break", b"not a recording").unwrap_err();
        assert!(refused.contains("16-bit PCM"), "{refused}");
        let missing = SoundBank::open_recording("break", "no/such/file.wav").unwrap_err();
        assert!(missing.starts_with("no/such/file.wav: "), "{missing}");
    }

    #[test]
    fn every_named_instrument_has_a_program_and_a_stand_in() {
        for (index, (name, number)) in PROGRAMS.into_iter().enumerate() {
            assert_eq!(program(name), Some(number), "{name}");
            assert_eq!(program_name(number), name);
            // Two names for one program would be one name too many.
            for (other, same) in &PROGRAMS[index + 1..] {
                assert_ne!(number, *same, "{name} and {other}");
            }
            // The stand-in is one of the engine's own.
            assert!(
                !matches!(fallback(number), Instrument::Sampled(_)),
                "{name}"
            );
        }
        // Any program can be asked for by its number, and nothing else.
        assert_eq!(program("101"), Some(101));
        assert_eq!(program("128"), None);
        assert_eq!(program("kazoo"), None);
    }

    #[test]
    fn an_instrument_in_another_bank_is_numbered_with_its_bank_after_a_dot() {
        assert_eq!(program("48.2"), Some(2 * 128 + 48));
        assert_eq!(place(2 * 128 + 48), (2, 48));
        assert_eq!(program_name(2 * 128 + 48), "48.2");
        // The first bank needs no saying, and is not said back.
        assert_eq!(program("48.0"), Some(48));
        assert_eq!((place(48), program_name(105)), ((0, 48), "105".to_string()));
        for wrong in ["48.", ".1", "48.128", "128.1", "48.1.1", "cello.1"] {
            assert_eq!(program(wrong), None, "{wrong}");
        }
        // One of our own making is in our bank, under the number of the
        // instrument it is made from, and of its family.
        let short = program("short-strings").expect("ours");
        assert_eq!(place(short), (OURS, 48));
        assert_eq!(fallback(short), fallback(48));
        assert_eq!(program(&format!("48.{OURS}")), Some(short));
    }

    #[test]
    fn a_stand_in_is_of_the_family_of_what_it_stands_in_for() {
        for (name, stand_in) in [
            ("cello", Instrument::Strings),
            ("string-section", Instrument::Strings),
            ("harp", Instrument::Pluck),
            ("guitar", Instrument::Pluck),
            ("flute", Instrument::Flute),
            ("clarinet", Instrument::Reed),
            ("vibraphone", Instrument::Glass),
            // A piano is stood in for by the engine's own, and what is
            // struck but has no soundboard by the recorded electric one.
            ("piano", Instrument::Piano),
            ("electric-piano", Instrument::Keys),
            ("harpsichord", Instrument::Keys),
            ("warm-pad", Instrument::Pad),
            ("choir", Instrument::Pad),
        ] {
            assert_eq!(fallback(program(name).unwrap()), stand_in, "{name}");
        }
        for number in 0..128 {
            assert!(!matches!(fallback(number), Instrument::Sampled(_)));
        }
    }

    #[test]
    fn without_a_bank_a_part_is_played_by_the_stand_in_it_chose_or_the_nearest() {
        let cello = Instrument::Sampled(42);
        // No bank: the part's own choice first, the family's otherwise.
        assert_eq!(played_by(cello, None, None, 48_000.0), Instrument::Strings);
        assert_eq!(
            played_by(cello, Some(Instrument::Ensemble), None, 48_000.0),
            Instrument::Ensemble
        );
        // One of the engine's own is played as it is, whatever is said.
        assert_eq!(
            played_by(Instrument::Flute, Some(Instrument::Reed), None, 48_000.0),
            Instrument::Flute
        );
        assert_eq!(program_name(42), "cello");
        assert_eq!(program_name(105), "105");
    }

    /// A second and a half of what a part plays on the bank made for
    /// tests, at 32 kHz. A note is the frame it starts on, its key, and
    /// the seconds it is held for. Played as the engine plays one: a block
    /// is rendered, and the notes that start within it are told after.
    #[cfg(feature = "soundfont")]
    fn played(notes: &[(usize, i32, f64)]) -> Vec<f32> {
        const RATE: f64 = 32_000.0;
        let bank = SoundBank::read(&crate::bank::held_note()).expect("a SoundFont");
        let mut part = Sampled::new(&bank, 60, 0.0, RATE).expect("the bank's one instrument");
        let mut out = Vec::new();
        for frame in 0..48_000 {
            if frame % sampled::BLOCK == 0 {
                part.control();
            }
            for (_, key, hold) in notes.iter().filter(|(at, ..)| *at == frame) {
                part.play(*key, 0.1, *hold, RATE);
            }
            out.push(part.tick().0);
        }
        out
    }

    #[cfg(feature = "soundfont")]
    #[test]
    fn a_note_said_again_is_not_let_go_with_the_one_before_it() {
        // How loud a stretch is, between two times in seconds.
        let loud = |out: &[f32], from: f64, to: f64| -> f64 {
            let heard = &out[(from * 32_000.0) as usize..(to * 32_000.0) as usize];
            (heard.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        // A long note and a short one, joined as a lead joins its notes:
        // the first is held until a little after the second has started,
        // at nine tenths of a second.
        const SECOND: usize = 28_800;
        let moved = played(&[(0, 60, 0.918), (SECOND, 62, 0.306)]);
        let again = played(&[(0, 60, 0.918), (SECOND, 60, 0.306)]);
        // Once the first is let go, the second sounds as it does on
        // another key: the end of the first is not the end of both.
        let (other, same) = (loud(&moved, 1.0, 1.15), loud(&again, 1.0, 1.15));
        assert!(other > 1e-3, "{other}");
        assert!(same > 0.7 * other, "{same} {other}");
        // And it is let go when its own time is over.
        assert!(loud(&again, 1.3, 1.45) < 0.01 * other);
        // Whichever block the second note starts in, and so whether the
        // first runs out just before it or just after.
        for late in 0..sampled::BLOCK {
            let again = played(&[(late, 60, 0.9), (late + SECOND, 60, 0.3)]);
            let same = loud(&again, 1.0, 1.15);
            assert!(same > 0.7 * other, "{late}: {same} {other}");
        }
        // A key taken again long before its note is over, as two loops of
        // a part take one: the second is held for as long as it asks.
        let lapped = played(&[(0, 60, 0.6), (9_600, 60, 0.9)]);
        assert!(loud(&lapped, 0.8, 1.1) > 0.7 * other);
        assert!(loud(&lapped, 1.3, 1.45) < 0.01 * other);
        // And so is the first, when it is the longer of the two.
        let within = played(&[(0, 60, 1.2), (9_600, 60, 0.3)]);
        assert!(loud(&within, 0.8, 1.1) > 0.7 * other);
        assert!(loud(&within, 1.3, 1.45) < 0.01 * other);
        // More notes on one key than the player has channels: fifteen
        // short ones and a long one. The long one takes the channel of a
        // short one, which gives way, and is not let go with the others.
        let mut crowd: Vec<(usize, i32, f64)> = (0..15).map(|at| (at, 60, 0.3)).collect();
        crowd.push((15, 60, 0.9));
        let crowd = played(&crowd);
        assert!(loud(&crowd, 0.5, 0.8) > 0.7 * other);
        assert!(loud(&crowd, 1.0, 1.15) < 0.01 * other);
    }

    #[test]
    fn a_measured_piano_plays_the_piano_at_any_rate_and_nothing_else() {
        let bank = SoundBank::measured_piano(&crate::piano::small_table()).expect("a table");
        let piano = Instrument::Sampled(PIANO);
        let cello = Instrument::Sampled(42);
        // It needs no feature and no sample rate of its own.
        for rate in [8_000.0, 48_000.0] {
            assert_eq!(played_by(piano, None, Some(&bank), rate), piano);
            assert_eq!(
                played_by(cello, None, Some(&bank), rate),
                Instrument::Strings
            );
        }
        // Without it a piano is the engine's own, measured too: the one
        // it ships. A part may still choose another to stand in.
        assert_eq!(played_by(piano, None, None, 48_000.0), Instrument::Piano);
        assert_eq!(
            played_by(piano, Some(Instrument::Keys), None, 48_000.0),
            Instrument::Keys
        );
        // Laid under or over another bank, it is still there.
        let other = SoundBank::measured_piano(&crate::piano::small_table()).expect("a table");
        assert!(other.improved_by(bank.clone()).measured(PIANO).is_some());
        assert!(bank.measured(1).is_none());
        // What is not a table is refused, with the line that is wrong.
        let error = SoundBank::measured_piano("format 1\n").expect_err("refused");
        assert!(error.contains("line 1"), "{error}");
        let missing = SoundBank::open_measured_piano("/nowhere/at/all.txt").expect_err("refused");
        assert!(missing.contains("/nowhere/at/all.txt"), "{missing}");
    }

    #[test]
    fn what_is_not_a_soundfont_is_refused_with_a_reason() {
        let error = SoundBank::read(b"not a bank at all").expect_err("refused");
        assert!(!error.is_empty());
        let missing = SoundBank::open("/nowhere/at/all.sf2").expect_err("refused");
        assert!(missing.contains("/nowhere/at/all.sf2"), "{missing}");
    }
}
