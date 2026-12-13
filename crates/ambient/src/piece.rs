//! A written piece: music set down note by note, and the playhead that
//! reads it.
//!
//! The ambient and lofi styles are *rules*: nobody chose their notes. A
//! [`Piece`] is the opposite, a score. It says which note falls on which
//! step, section after section, and it is played back exactly. It comes
//! from a text file, read by `notation`; this module is what that text
//! means once read, and how it unfolds in time.
//!
//! Time is counted in **steps**, sixteenth notes, sixteen to the bar. A
//! piece is a list of **sections** played in order; each has a length in
//! bars and a set of **tracks**. A track shorter than its section repeats
//! to fill it, so a one-bar sequence is written once.
//!
//! Like the other composing modules this one makes no sound: it hands the
//! engine [`Event`]s and the machines play them.

use crate::atmosphere::Atmosphere;
use crate::conductor::Scale;
use crate::events::Events;
use crate::groove::Drum;
use crate::groove::{Rules, WrittenChord, PLAYERS};
use crate::instrument::{Instrument, Label};
use crate::rng::Rng;
use crate::score::Score;
use crate::soundfont::SoundBank;
use crate::tuning::Tuning;
use std::collections::BTreeMap;

/// Steps in a bar.
pub(crate) const BAR: usize = 16;

/// The most notes a chord of the strings may hold.
pub(crate) const CHORD: usize = 6;

/// Which of the three monophonic synthesisers plays a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    Sequence,
    Bass,
    Lead,
    /// A second sequence and a second lead, for the pieces that write
    /// two lines of a kind.
    Sequence2,
    Lead2,
    /// A line the piece declares for itself, under a name of its own: by
    /// its place among them, in the order the piece declares them.
    Named(u8),
}

/// How a track sits against the grid, in shares of a step: how late each
/// of its notes falls, as a player who drags does, and how much later
/// still a note may fall, by chance, as a hand that is not a machine's.
/// And how uneven that hand is: by what share of its written strength a
/// note may be struck harder or softer, by chance too.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Sits {
    pub(crate) late: f64,
    pub(crate) loose: f64,
    pub(crate) uneven: f64,
}

impl Sits {
    /// How many tracks sit on their own: the five lines, the pad, the
    /// six drums, and the lines a piece declares for itself. The strings
    /// change chord on the step, always.
    pub(crate) const TRACKS: usize = 12 + Layer::NAMED;

    /// The place of a line of notes among the tracks: the five first,
    /// and a piece's own after the drums.
    pub(crate) fn of_layer(layer: Layer) -> usize {
        match layer {
            Layer::Named(place) => 12 + usize::from(place),
            fixed => fixed.place(),
        }
    }

    /// The place of the pad.
    pub(crate) const PAD: usize = 5;

    /// The place of a drum. The hat closed with the foot is the hat.
    pub(crate) fn of_drum(drum: Drum) -> usize {
        6 + drum.place()
    }

    /// The furthest a note is ever moved from its step, swing and all,
    /// as a share of the step: short of the next one, where a machine
    /// that plays one note at a time would lose the note still waiting.
    const REACH: f64 = 0.9;

    /// When a note of this track falls: `late` seconds after its step by
    /// the swing and the band, and later by what the track asks. A track
    /// that asks nothing draws nothing from `chance`, and its notes are
    /// where they were.
    fn place(self, late: f64, step: f64, chance: &mut Rng) -> f64 {
        if self.late == 0.0 && self.loose == 0.0 {
            return late;
        }
        let loose = if self.loose > 0.0 {
            self.loose * chance.unit()
        } else {
            0.0
        };
        (late + (self.late + loose) * step).min(Self::REACH * step)
    }

    /// The softest a note is ever struck, however uneven the hand: it is
    /// still a note.
    const SOFTEST: f32 = 0.08;

    /// How hard a note of this track is struck: as it is written, and
    /// harder or softer by up to the share the track asks, by chance. A
    /// track that asks nothing draws nothing from `chance`, and its
    /// notes are as strong as they were.
    fn strike(self, velocity: f32, chance: &mut Rng) -> f32 {
        if self.uneven == 0.0 {
            return velocity;
        }
        let lean = self.uneven * (2.0 * chance.unit() - 1.0);
        (velocity * (1.0 + lean as f32)).clamp(Self::SOFTEST, 1.0)
    }
}

/// Something for the machines to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Event {
    /// The strings change chord; no notes means they fall silent. The
    /// string machine holds a chord until the next. An instrument that
    /// plays the strings holds it for `seconds`, its written length.
    Chord {
        notes: [i32; CHORD],
        count: usize,
        seconds: f64,
    },
    /// The pad plays these notes together, for a time.
    Stack {
        notes: [i32; CHORD],
        count: usize,
        velocity: f32,
        seconds: f64,
        late: f64,
    },
    Note {
        layer: Layer,
        note: i32,
        velocity: f32,
        seconds: f64,
        late: f64,
        /// Whether the pitch slides into this note from the one before.
        slide: bool,
        /// For how long the pedal holds the note once its key is let
        /// go, in seconds: `0` where the section writes no pedal, or
        /// has it up by then. An instrument that has a pedal lets the
        /// note ring that much longer; nothing else hears it.
        pedal: f64,
    },
    Drum {
        drum: Drum,
        velocity: f32,
        late: f64,
    },
    /// A voice draws breath before a phrase: `late` seconds after the
    /// step, for `seconds`.
    Breath {
        layer: Layer,
        seconds: f64,
        late: f64,
    },
    /// The wind rises or falls to this level, from `0` to `1`.
    Wind { level: f32 },
    /// The tape echo's time.
    Echo { seconds: f64 },
    /// How long a step lasts, in seconds, and how many have gone by in
    /// this pass of the section, `0` as it begins: what a machine's own
    /// echo counts its time in, and what a slow oscillator counted in
    /// steps keeps time by.
    Step { seconds: f64, into: f64 },
    /// A step changes length inside a section, whose tempo moves: its
    /// new length, in seconds. Nothing is counted again from it, as it
    /// is from a `Step`: a slow oscillator goes on from where it was.
    Pace { seconds: f64 },
    /// The pedal goes down on this step, or is changed, and stays down
    /// for `seconds`. A note already knows how long the pedal holds it;
    /// this is for an instrument whose strings answer under the pedal.
    Pedal { seconds: f64 },
}

/// The shape of a synthesiser's oscillators, which is most of what it
/// sounds like before anything is done to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wave {
    /// Every harmonic: bright and full, the sound of strings and leads.
    #[default]
    Saw,
    /// The odd harmonics only, or with a `width` other than a half some
    /// of the even ones: hollow at a half, thin and nasal as it narrows.
    Square,
    /// The odd harmonics again, falling away much faster: soft, a flute.
    Triangle,
    /// No harmonic at all: a pure tone.
    Sine,
    /// A pure tone whose pitch another pure tone bends, many times a
    /// cycle: frequency modulation. Its harmonics are not filtered out of
    /// a full wave but called up by the bending, the more the harder a
    /// note is struck, and they fall away as it rings: tines, bells,
    /// glass. See the `ratio`, `index` and `bark` of a patch.
    Fm,
    /// One cycle read from a row of shapes that are kin, anywhere
    /// between two of them: moving the place moves the harmonics
    /// themselves, with no filter. See the `table` and `scan` of a patch.
    Table,
    /// The cords of a singer, where the others are an oscillator: every
    /// harmonic, as a sawtooth has, with its top let through the harder
    /// a note is sung, a breath that takes its place when it is soft,
    /// and a pitch and a waver that are never quite regular. Given a
    /// vowel, its mouth is a whole one: see [`Singer::sung`].
    Voice,
}

impl Wave {
    pub(crate) const NAMED: [(&'static str, Self); 7] = [
        ("saw", Self::Saw),
        ("square", Self::Square),
        ("triangle", Self::Triangle),
        ("sine", Self::Sine),
        ("fm", Self::Fm),
        ("table", Self::Table),
        ("voice", Self::Voice),
    ];
}

/// The row of shapes the `table` wave is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Table {
    /// A peak that climbs the harmonics, from the note to its twelfth:
    /// a mouth that opens, tied to the note.
    #[default]
    Formant,
    /// An organ whose stops are pulled out one after another, from the
    /// note alone to all of them.
    Drawbars,
    /// A pure tone folded over on itself, further and further: odd
    /// harmonics that rise and fall each at its own moment, glassy.
    Fold,
}

impl Table {
    pub(crate) const NAMED: [(&'static str, Self); 3] = [
        ("formant", Self::Formant),
        ("drawbars", Self::Drawbars),
        ("fold", Self::Fold),
    ];
}

/// A vowel a sound can be given: what a mouth does to a voice. A throat
/// makes every harmonic; the mouth keeps three narrow bands of them, and
/// which three is the vowel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Vowel {
    /// None: the sound as its filter leaves it.
    #[default]
    Off,
    /// As in « father »: open and full.
    A,
    /// As in « bed ».
    E,
    /// As in « see »: thin and bright.
    I,
    /// As in « more »: round.
    O,
    /// As in « moon »: dark and closed.
    U,
}

impl Vowel {
    pub(crate) const NAMED: [(&'static str, Self); 6] = [
        ("off", Self::Off),
        ("a", Self::A),
        ("e", Self::E),
        ("i", Self::I),
        ("o", Self::O),
        ("u", Self::U),
    ];

    /// The three bands a mouth keeps for the vowel: where each is, in
    /// hertz, and how strong against the first. `None` for no vowel.
    pub(crate) fn formants(self) -> Option<[(f32, f32); 3]> {
        Some(match self {
            Self::Off => return None,
            Self::A => [(730.0, 1.0), (1090.0, 0.5), (2440.0, 0.25)],
            Self::E => [(530.0, 1.0), (1840.0, 0.4), (2480.0, 0.25)],
            Self::I => [(270.0, 1.0), (2290.0, 0.35), (3010.0, 0.25)],
            Self::O => [(570.0, 1.0), (840.0, 0.45), (2410.0, 0.15)],
            Self::U => [(300.0, 1.0), (870.0, 0.35), (2240.0, 0.12)],
        })
    }
}

/// How many vowels a voice may go round at the most: its first and
/// those after it.
pub(crate) const VOWELS_MOST: usize = 8;

/// Who sings, when a sound given a vowel is a singer's and not only a
/// sound through a mouth. A singer has a mouth of their own size, and
/// opens it as they go up: the first band of the vowel follows a note
/// that rises above it, which is where a soprano's power at the top
/// comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Singer {
    /// No one: the mouth is the three bands of the vowel, wherever the
    /// note is.
    #[default]
    Off,
    /// The highest voice, with the smallest mouth.
    Soprano,
    /// A low woman's voice.
    Alto,
    /// A high man's voice: the mouth the vowels were written for.
    Tenor,
    /// The lowest voice, with the largest mouth.
    Bass,
}

impl Singer {
    pub(crate) const NAMED: [(&'static str, Self); 5] = [
        ("off", Self::Off),
        ("soprano", Self::Soprano),
        ("alto", Self::Alto),
        ("tenor", Self::Tenor),
        ("bass", Self::Bass),
    ];

    /// How many times higher than written the bands of a vowel sit in
    /// this singer's mouth: a shorter mouth rings higher.
    pub(crate) fn mouth(self) -> f32 {
        match self {
            Self::Off | Self::Tenor => 1.0,
            Self::Soprano => 1.17,
            Self::Alto => 1.1,
            Self::Bass => 0.92,
        }
    }

    /// The five bands of a whole mouth for a vowel this singer sings,
    /// which the `voice` wave is given: where each is and how wide, in
    /// hertz. They are the formants measured on singers of each voice,
    /// as the tables of sung vowels give them; a tenor's stand for no
    /// one in particular. The first two bands of a soprano's « a »,
    /// « o » and « u » are not the tables': they are those that give
    /// the first harmonics of nine women recorded holding notes from
    /// G4 to G5, found by trying the mouth as it is shaped here
    /// against them. The tables' gave an « a » whose second harmonic
    /// stood 18 dB over the first at G4 and 10 at C5, where the
    /// singers' stands 5 over and level; and an « o » level with its
    /// first at C5 and E5, where theirs is 5 and 11 under. The three highest of a man's sit close
    /// together near 3 kHz, which is the ring a trained voice carries
    /// over an orchestra with. `None` for no vowel.
    pub(crate) fn sung(self, vowel: Vowel) -> Option<[(f32, f32); 5]> {
        let bands = |hertz: [f32; 5], wide: [f32; 5]| {
            let mut bands = [(0.0, 0.0); 5];
            for (band, pair) in bands.iter_mut().zip(hertz.into_iter().zip(wide)) {
                *band = pair;
            }
            Some(bands)
        };
        match (self, vowel) {
            (_, Vowel::Off) => None,
            (Self::Soprano, Vowel::A) => bands(
                [680.0, 1150.0, 2900.0, 3900.0, 4950.0],
                [136.0, 90.0, 120.0, 130.0, 140.0],
            ),
            (Self::Soprano, Vowel::E) => bands(
                [350.0, 2000.0, 2800.0, 3600.0, 4950.0],
                [60.0, 100.0, 120.0, 150.0, 200.0],
            ),
            (Self::Soprano, Vowel::I) => bands(
                [270.0, 2140.0, 2950.0, 3900.0, 4950.0],
                [60.0, 90.0, 100.0, 120.0, 120.0],
            ),
            (Self::Soprano, Vowel::O) => bands(
                [540.0, 920.0, 2830.0, 3800.0, 4950.0],
                [70.0, 184.0, 100.0, 130.0, 135.0],
            ),
            (Self::Soprano, Vowel::U) => bands(
                [325.0, 700.0, 2700.0, 3800.0, 4950.0],
                [50.0, 233.0, 170.0, 180.0, 200.0],
            ),
            (Self::Alto, Vowel::A) => bands(
                [800.0, 1150.0, 2800.0, 3500.0, 4950.0],
                [80.0, 90.0, 120.0, 130.0, 140.0],
            ),
            (Self::Alto, Vowel::E) => bands(
                [400.0, 1600.0, 2700.0, 3300.0, 4950.0],
                [60.0, 80.0, 120.0, 150.0, 200.0],
            ),
            (Self::Alto, Vowel::I) => bands(
                [350.0, 1700.0, 2700.0, 3700.0, 4950.0],
                [50.0, 100.0, 120.0, 150.0, 200.0],
            ),
            (Self::Alto, Vowel::O) => bands(
                [450.0, 800.0, 2830.0, 3500.0, 4950.0],
                [70.0, 80.0, 100.0, 130.0, 135.0],
            ),
            (Self::Alto, Vowel::U) => bands(
                [325.0, 700.0, 2530.0, 3500.0, 4950.0],
                [50.0, 60.0, 170.0, 180.0, 200.0],
            ),
            (Self::Off | Self::Tenor, Vowel::A) => bands(
                [650.0, 1080.0, 2650.0, 2900.0, 3250.0],
                [80.0, 90.0, 120.0, 130.0, 140.0],
            ),
            (Self::Off | Self::Tenor, Vowel::E) => bands(
                [400.0, 1700.0, 2600.0, 3200.0, 3580.0],
                [70.0, 80.0, 100.0, 120.0, 120.0],
            ),
            (Self::Off | Self::Tenor, Vowel::I) => bands(
                [290.0, 1870.0, 2800.0, 3250.0, 3540.0],
                [40.0, 90.0, 100.0, 120.0, 120.0],
            ),
            (Self::Off | Self::Tenor, Vowel::O) => bands(
                [400.0, 800.0, 2600.0, 2800.0, 3000.0],
                [40.0, 80.0, 100.0, 120.0, 120.0],
            ),
            (Self::Off | Self::Tenor, Vowel::U) => bands(
                [350.0, 600.0, 2700.0, 2900.0, 3300.0],
                [40.0, 60.0, 100.0, 120.0, 120.0],
            ),
            (Self::Bass, Vowel::A) => bands(
                [600.0, 1040.0, 2250.0, 2450.0, 2750.0],
                [60.0, 70.0, 110.0, 120.0, 130.0],
            ),
            (Self::Bass, Vowel::E) => bands(
                [400.0, 1620.0, 2400.0, 2800.0, 3100.0],
                [40.0, 80.0, 100.0, 120.0, 120.0],
            ),
            (Self::Bass, Vowel::I) => bands(
                [250.0, 1750.0, 2600.0, 3050.0, 3340.0],
                [60.0, 90.0, 100.0, 120.0, 120.0],
            ),
            (Self::Bass, Vowel::O) => bands(
                [400.0, 750.0, 2400.0, 2600.0, 2900.0],
                [40.0, 80.0, 100.0, 120.0, 120.0],
            ),
            (Self::Bass, Vowel::U) => bands(
                [350.0, 600.0, 2400.0, 2675.0, 2950.0],
                [40.0, 80.0, 100.0, 120.0, 120.0],
            ),
        }
    }
}

/// Which part of a sound a synthesiser's filter lets through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pass {
    /// What lies below the cutoff: the usual filter, dark when closed.
    #[default]
    Low,
    /// What lies around the cutoff: thin and vocal, a sound with neither
    /// its bottom nor its top.
    Band,
    /// What lies above the cutoff: a sound with its body taken out.
    High,
}

impl Pass {
    pub(crate) const NAMED: [(&'static str, Self); 3] = [
        ("low", Self::Low),
        ("band", Self::Band),
        ("high", Self::High),
    ];
}

/// What a synthesiser's drive does to the sound it is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bite {
    /// Rounds its peaks, after the filter: it thickens, then growls.
    #[default]
    Soft,
    /// Cuts its peaks flat before the filter: the oscillators of a note
    /// are crushed into one another, and the filter then shapes what
    /// came of it, as a loudspeaker does an amplifier's.
    Fuzz,
    /// Turns its peaks back on themselves, after the filter: metallic,
    /// with harmonics that come and go as the filter moves.
    Fold,
}

impl Bite {
    pub(crate) const NAMED: [(&'static str, Self); 3] = [
        ("soft", Self::Soft),
        ("fuzz", Self::Fuzz),
        ("fold", Self::Fold),
    ];
}

/// What a synthesiser's slow oscillator moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lfo {
    /// Nothing: the synthesiser has no slow oscillator.
    #[default]
    Off,
    /// Where the filter rests: a sound that opens and closes by itself.
    Cutoff,
    /// The pitch: a slow drift, or faster a wide vibrato.
    Pitch,
    /// The loudness: a tremolo.
    Level,
    /// The width of a square wave.
    Width,
    /// Where the `table` wave is read in its table.
    Scan,
}

impl Lfo {
    pub(crate) const NAMED: [(&'static str, Self); 6] = [
        ("off", Self::Off),
        ("cutoff", Self::Cutoff),
        ("pitch", Self::Pitch),
        ("level", Self::Level),
        ("width", Self::Width),
        ("scan", Self::Scan),
    ];
}

/// The path a synthesiser's slow oscillator takes as it goes round, from
/// the top of its swing to the bottom and back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoShape {
    /// Round, with no corner: it rises and falls as a pendulum does.
    #[default]
    Sine,
    /// At the top for half a turn, then at the bottom: one or the other,
    /// and nothing between.
    Square,
    /// It jumps to the top and falls from there to the bottom.
    Fall,
    /// It drops to the bottom and climbs from there to the top.
    Rise,
    /// A new place each turn, held for the turn: steps, at random.
    Random,
}

impl LfoShape {
    pub(crate) const NAMED: [(&'static str, Self); 5] = [
        ("sine", Self::Sine),
        ("square", Self::Square),
        ("fall", Self::Fall),
        ("rise", Self::Rise),
        ("random", Self::Random),
    ];
}

/// Where each line stands between left and right unless a piece says
/// otherwise, as a `pan`: the lead all but in the middle, a shade to the
/// right, the sequence leaning left without being left there, and a
/// second line of a kind across from the first. They are what an ear
/// settled; the mix has them as levels of its own, in `machines`.
/// Where a line's equaliser sits until a piece says, in hertz, and the
/// most decibels it may add or take away.
pub(crate) const EQ_HERTZ: f32 = 300.0;
pub(crate) const EQ_DECIBELS: f32 = 12.0;

pub(crate) const PAN_SEQUENCE: f32 = -0.22;
pub(crate) const PAN_LEAD: f32 = 0.05;
pub(crate) const PAN_SEQUENCE2: f32 = 0.22;
pub(crate) const PAN_LEAD2: f32 = -0.22;

/// How one of the monophonic synthesisers is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// Where the filter rests, in hertz.
    pub cutoff: f32,
    /// How many times higher than `cutoff` the filter opens when a note
    /// starts.
    pub opening: f32,
    /// Seconds for the filter to close again.
    pub closing: f32,
    /// Seconds for the filter to open when a note starts. `0` strikes it
    /// open at once, a pluck; a tenth of a second is the swell of a brass
    /// note; seconds are a sweep.
    pub rising: f32,
    /// How much the filter follows the note, from `0` to `1`: at `1` it
    /// is an octave higher for a note an octave higher, and a sound is as
    /// bright at the top of the keyboard as at the bottom.
    pub track: f32,
    /// Which part of the sound the filter lets through.
    pub filter: Pass,
    /// What its drive does to the sound: see [`Bite`].
    pub bite: Bite,
    /// How sharply the filter rings at its cutoff; `0.7` is flat.
    pub resonance: f32,
    /// Seconds for a note to rise.
    pub attack: f32,
    /// Seconds for a note to die away once let go.
    pub release: f32,
    /// Seconds to slide from one note to the next; `0` jumps.
    pub glide: f32,
    /// How far its pitch stands from the notes written, in semitones:
    /// `12` plays everything an octave higher. It is for a curve, which
    /// carries a held note up or down through a section.
    pub bend: f32,
    /// How far the pitch wavers once a note is held, as a ratio; `0.006`
    /// is about ten cents.
    pub vibrato: f32,
    /// How many times a second the pitch wavers; a player's is between
    /// five and six.
    pub vibrato_rate: f32,
    /// Seconds a note is held before its waver is all there: it comes in
    /// from nothing over that time, so a note shorter than it hardly
    /// wavers. A long delay keeps the waver for the notes that last.
    pub vibrato_delay: f32,
    /// How much a held note swells and falls back, as a bow or a breath
    /// leans into it: `0` holds it level, `1` starts it at half its level
    /// and half an octave duller, at its fullest past its middle. Only a
    /// note that lasts swells; a short one is played as it was.
    pub swell: f32,
    /// For a voice: how loud the breath it takes before a phrase is,
    /// `1` being a singer's as measured, some twenty decibels under the
    /// phrase. `0`, and it takes none. Where the breaths fall is the
    /// piece's business: see [`Breath`].
    pub inhale: f32,
    /// Seconds the level of a held note takes to fall from where it was
    /// struck to what `sustain` holds it at, counted from its start.
    pub decay: f32,
    /// The share of its level a note is held at once it has fallen: `1`,
    /// all of it, and the note does not fall while it is held; `0`, and
    /// it dies away under the hand, a note struck rather than held.
    pub sustain: f32,
    /// How much it gives way under the kick, as a share of what the
    /// drums' `pump` asks: `1`, all of it, as the bass and the pad do
    /// unless told; `0`, and it plays through, as the lines do.
    pub pump: f32,
    /// How hard a chord is driven as one sound, its notes together,
    /// from `0`, not at all, to `1`: the notes then grind against one
    /// another, as the strings of a guitar do in an amplifier, which no
    /// drive of each note by itself does. Only the pad, and a line made
    /// as the pad is, have a chord to drive; the rest keep it at `0`.
    pub grind: f32,
    /// How far apart its two oscillators are tuned, in cents. Two
    /// sawtooths a few cents apart beat slowly against each other, which
    /// is what gives a synthesiser its body; `0` is one oscillator alone.
    pub detune: f32,
    /// How many oscillators are spread across the detune: `2` is the
    /// pair that beats, up to `7` the wall of them that no longer beats
    /// but shimmers. A whole number.
    pub voices: f32,
    /// The vowel its sound is given, if any: a voice rather than a
    /// synthesiser.
    pub vowel: Vowel,
    /// The vowels it goes on to after that one, a note each, and round
    /// again: its mouth moves from one to the next. The first `Off` ends
    /// them, and with none it keeps to `vowel`.
    pub after: [Vowel; VOWELS_MOST - 1],
    /// Who sings, if its vowel is a singer's: see [`Singer`].
    pub singer: Singer,
    /// How unsteady its pitch is, from `0`, exactly on the note, to `1`:
    /// it wanders a few cents either side, slowly, and a note that is
    /// not slid into starts a little under and comes up, as a voice
    /// does.
    pub drift: f32,
    /// The shape of its oscillators.
    pub wave: Wave,
    /// For a square wave: the share of each cycle it spends up, from
    /// `0.05` to `0.95`. A half is the hollow square; towards either end
    /// it thins.
    pub width: f32,
    /// For the `fm` wave: how many times faster than the note the tone
    /// that bends it turns. A whole number gives the harmonics of the
    /// note, `1` all of them and `2` the odd ones; `14` is the tine of an
    /// electric piano; anything between two whole numbers is a bell.
    pub ratio: f32,
    /// For the `fm` wave: how far the note is bent, which is how bright
    /// it is. `0` is a pure tone; `1` a soft key; past `4` it clangs.
    pub index: f32,
    /// For the `fm` wave: how much of that brightness belongs to the
    /// strike alone, from `0` to `1`. It falls away as the filter closes,
    /// over `closing` seconds: at `0` the sound is as bright held as
    /// struck, an organ; at `1` it rings down to a pure tone.
    pub bark: f32,
    /// For the `fm` wave: how much of a tine is struck with the note,
    /// from `0`, none, to `1`. A second pure tone on the note, bent by one
    /// fourteen times faster: a ring high above the note at the strike,
    /// gone twice as fast as the brightness falls. The body with it is an
    /// electric piano; without, nearer an organ.
    pub tine: f32,
    /// For the `table` wave: the row of shapes it is read from.
    pub table: Table,
    /// For the `table` wave: where in its table it is read, from `0`,
    /// its first shape, to `1`, its last. A place between two shapes is
    /// the two mixed, so a curve or the slow oscillator moves it
    /// without a step.
    pub scan: f32,
    /// For the `table` wave: how far along its table a note carries the
    /// place as its filter opens, and brings it back as it closes, over
    /// `rising` and `closing` seconds. `1` is the whole table further,
    /// `-1` the whole table back; `0` leaves the place where it is set,
    /// the same for every note.
    pub travel: f32,
    /// How far that width sways either side of where it is set, slowly:
    /// the moving, chorused sound of a pulse whose width is swept.
    pub pwm: f32,
    /// How many semitones above the first oscillator the second is tuned:
    /// `12` an octave, `7` a fifth, `-12` an octave below. Anything but
    /// `0` brings the second oscillator in.
    pub interval: f32,
    /// How much noise is mixed in before the filter, from `0` to `1`: the
    /// breath in a sound.
    pub noise: f32,
    /// How hard the sound is driven after its filter, from `0`, clean, to
    /// `1`: it thickens, then growls.
    pub drive: f32,
    /// How far the sound is crushed onto fewer levels than it has, as an
    /// early digital machine kept it, from `0`, whole, to `1`: a grain on
    /// the sound, then steps, and tails that break off.
    pub crush: f32,
    /// How far the sound is read fewer times a second than it moves, from
    /// `0`, whole, to `1`: what it has above that pace folds back under
    /// it, as tones that belong to no note.
    pub downsample: f32,
    /// How much of a chorus it is given, from `0` to `1`: copies of the
    /// sound that drift a little, either side of it.
    pub chorus: f32,
    /// How much of it goes into the tape echo, `1` being what the
    /// sequence and the lead send.
    pub echo: f32,
    /// How much of it goes into the reverberation, `1` being what the
    /// sequence and the lead send.
    pub reverb: f32,
    /// How much of what it sends to the reverberation goes to a room
    /// whose lengths do not move, from `0`, none, to `1`, all of it. The
    /// room's lengths move so that a long tail does not ring like metal;
    /// a long dark note that dies in such a room falls and comes back
    /// with it, and is heard to be played again.
    pub still: f32,
    /// Where it stands between left and right in the stereo mix, from
    /// `-1`, all to the left, to `1`, all to the right, and around the
    /// listener for headphones. Each line has a place of its own unless
    /// a piece says otherwise: see [`PAN_SEQUENCE`] and those beside it.
    /// The bass is in the middle and the pad on both sides, whatever
    /// this says.
    pub pan: f32,
    /// Where its equaliser sits, in hertz: the middle of the one bell it
    /// has, about an octave and a half wide. It does nothing until
    /// `eq_gain` says how much.
    pub eq: f32,
    /// How many decibels that bell adds around `eq`, or takes away if
    /// negative. At `0` the sound is not touched.
    pub eq_gain: f32,
    /// How much of a cloud of grains is laid beside it, `1` being about
    /// as loud as a full chorus: its last few seconds played back as
    /// many short pieces of it at once, either side of it. The sound
    /// itself stays where it is.
    pub cloud: f32,
    /// Seconds a grain of that cloud lasts. A quarter of a second
    /// blurs the notes into one another and moves slowly; under a
    /// tenth it flutters, and a few hundredths is a buzz.
    pub grain: f32,
    /// Seconds back in what the sound played, at the most, a grain is
    /// taken from: `0` is the sound as it is now, a little late; seconds
    /// mix what was played with what is.
    pub scatter: f32,
    /// The share of grains played twice as fast, an octave up, from `0`
    /// to `1`: what glitters above a chord.
    pub glitter: f32,
    /// How much of what it holds the cloud's memory keeps, from `0`,
    /// which takes in what is played, to `1`, which holds what is there:
    /// a chord then goes on as a cloud after its notes have ended.
    pub freeze: f32,
    /// The time of an echo of its own, in steps. `0` is none: what it
    /// sends to the echo then goes on the tape the piece shares.
    pub delay: f32,
    /// How fast its chorus drifts, in turns a second, and how far, `1`
    /// being its usual.
    pub chorus_rate: f32,
    pub chorus_depth: f32,
    /// What its slow oscillator moves, if anything. It turns on its own,
    /// whatever the notes do, and whatever the sections do unless `turn`
    /// has it keep time with them.
    pub lfo: Lfo,
    /// The path it takes as it goes round.
    pub lfo_shape: LfoShape,
    /// How many times a second the slow oscillator goes round.
    pub rate: f32,
    /// How many steps it takes to go round once, in place of `rate`: it
    /// then keeps time with the piece, whatever the tempo, and starts
    /// its turn with each pass of a section. `0` leaves its pace to
    /// `rate`.
    pub turn: f32,
    /// How far it moves what it moves, from `0` to `1`: at `1` the filter
    /// two octaves either side, the pitch a semitone either side, the
    /// level down to silence, the width as far as it can go.
    pub depth: f32,
    /// How much of a pure tone an octave below the note is added under
    /// it, from `0` to `1`.
    pub sub: f32,
    /// How loud the synthesiser is in the mix: `1` is its usual level,
    /// `0` silences it, `2` doubles it.
    pub level: f32,
    /// How hard the line is played when an instrument plays it, apart
    /// from how loud it then is: `1` is as hard as a `level` of `1`
    /// plays it. At `0`, the default, nothing is set apart: the line is
    /// played as hard as its `level` says, and that is all its level
    /// does. A synthesiser has no use for it: its level is its place in
    /// the mix already.
    pub strike: f32,
    /// How much of its written length a note of the line sounds for,
    /// from `0.05` to `1`, where `1` joins it to the next. At `0`, the
    /// default, the line is as it is by itself: a sequence detached at
    /// three quarters, a bass at nine tenths, a lead joined.
    pub length: f32,
    /// The seconds into its recording that a note of the line starts
    /// from, for a line that is given one: `0`, the default, is where
    /// the recording starts. Nothing else has a use for it.
    pub from: f32,
    /// How many equal slices its recording is cut into, from where its
    /// notes start to its end, for a line that is given one: the note is
    /// then the slice, and not the pace. `0`, the default, cuts nothing.
    pub slices: f32,
    /// How much of the line is heard through the recorded voice its
    /// sound names, from `0` to `1`: the notes are the line's and the
    /// articulation the voice's. `0`, the default, is the line as it is
    /// written; so is any amount while no recording is given.
    pub vocoder: f32,
    /// How many bands the voice and the line are cut into for that, a
    /// whole number: few are a robot, many keep the vowels apart.
    pub bands: f32,
    /// Seconds the level of a band takes to follow the voice.
    pub follow: f32,
    /// How much of the top of the voice itself is let through beside
    /// the line: the noise of its consonants, which no band can say.
    pub consonants: f32,
    /// The recording whose voice shapes the line, by the name the piece
    /// calls it by, if its sound names one.
    pub(crate) spoken: Option<Label>,
    /// What plays the line in place of the synthesiser, if the piece
    /// names an instrument for it; see [`Played`].
    pub(crate) played: Option<Played>,
}

/// The instrument a written line is given in place of its synthesiser: a
/// sampled one, a struck one, the recorded piano, the string machine, or
/// a recording from outside. The line is still written as it was, and the
/// synthesiser, set as its block sets it, is what plays when a sampled
/// instrument cannot: with no bank, or none that holds it, unless the
/// piece names another stand-in. A recording has no stand-in: without its
/// file the line is silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Played {
    pub instrument: Instrument,
    /// What plays when a sampled instrument cannot, if the piece says.
    pub stand_in: Option<Instrument>,
}

impl Played {
    /// The tuning a line is in, given the piece's. A line that asks the
    /// bank for its instrument is on the keyboard's equal steps, as the
    /// bank is, whatever plays it in the end: the instrument, the one
    /// that stands in for it, or the line's own synthesiser. A piece is
    /// not in one tuning where there is a bank and in another where
    /// there is none. One of the engine's own follows the piece.
    pub(crate) fn tuning(line: Option<Self>, piece: Tuning) -> Tuning {
        match line {
            Some(Self {
                instrument: Instrument::Sampled(_),
                ..
            }) => Tuning::EQUAL,
            _ => piece,
        }
    }
}

impl Layer {
    /// The five lines, in the order of their place in a list of them.
    pub(crate) const ALL: [Self; 5] = [
        Self::Sequence,
        Self::Bass,
        Self::Lead,
        Self::Sequence2,
        Self::Lead2,
    ];

    /// The most lines a piece may declare for itself, beside the five.
    pub(crate) const NAMED: usize = 12;

    /// How many lines there are at most: the five and a piece's own.
    pub(crate) const MOST: usize = Self::ALL.len() + Self::NAMED;

    /// Every line a piece may have, in the order of their place: the
    /// five, then its own.
    pub(crate) const EVERY: [Self; Self::MOST] = [
        Self::Sequence,
        Self::Bass,
        Self::Lead,
        Self::Sequence2,
        Self::Lead2,
        Self::Named(0),
        Self::Named(1),
        Self::Named(2),
        Self::Named(3),
        Self::Named(4),
        Self::Named(5),
        Self::Named(6),
        Self::Named(7),
        Self::Named(8),
        Self::Named(9),
        Self::Named(10),
        Self::Named(11),
    ];

    /// The place of the line in a list of [`Layer::MOST`].
    pub(crate) fn place(self) -> usize {
        match self {
            Self::Sequence => 0,
            Self::Bass => 1,
            Self::Lead => 2,
            Self::Sequence2 => 3,
            Self::Lead2 => 4,
            Self::Named(place) => Self::ALL.len() + usize::from(place),
        }
    }

    /// The machine whose settings are the line's.
    pub(crate) fn machine(self) -> Machine {
        match self {
            Self::Sequence => Machine::Sequence,
            Self::Bass => Machine::Bass,
            Self::Lead => Machine::Lead,
            Self::Sequence2 => Machine::Sequence2,
            Self::Lead2 => Machine::Lead2,
            Self::Named(place) => Machine::Named(usize::from(place)),
        }
    }

    /// One of the five as a piece names it. A line of a piece's own has
    /// the name the piece gives it, which [`Sounds::name`] knows: here
    /// it is only « line ».
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Sequence => "sequence",
            Self::Bass => "bass",
            Self::Lead => "lead",
            Self::Sequence2 => "sequence2",
            Self::Lead2 => "lead2",
            Self::Named(_) => "line",
        }
    }
}

/// Which synthesiser a line is made as: what one of the five is, and
/// what a line of the piece's own says it is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Like {
    Sequence,
    Bass,
    Lead,
    /// The pad, which only a line of the piece's own can be like: a
    /// chord that swells in, with more notes to itself.
    Pad,
}

/// A line a piece declares for itself: the name it goes by, which
/// synthesiser it is made as, and how it is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Named {
    pub(crate) name: Label,
    pub(crate) like: Like,
    pub(crate) patch: Patch,
}

/// How the machines are set for a piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sounds {
    pub sequence: Patch,
    pub bass: Patch,
    pub lead: Patch,
    /// The second sequence and the second lead. A piece that does not set
    /// them has them as it has the first.
    pub sequence2: Patch,
    pub lead2: Patch,
    /// The lines the piece declares for itself, in the order it does.
    pub(crate) named: [Option<Named>; Layer::NAMED],
    /// The pad: the synthesiser that plays chords.
    pub pad: Patch,
    /// Where the strings' filter sits at middle brightness, in hertz.
    pub strings_tone: f32,
    /// Sweeps of the phaser per second.
    pub phaser: f32,
    /// The vowel the strings are given, if any: a choir rather than a
    /// string machine.
    pub strings_vowel: Vowel,
    /// How loud the strings are in the mix; `1` is their usual level.
    pub strings_level: f32,
    /// How hard the strings are played, apart from their level, where an
    /// instrument plays them: as a line's `strike` is. `0`, unset, leaves
    /// that to their level.
    pub strings_strike: f32,
    /// What plays the strings' chords in place of the string machine, if
    /// the piece names an instrument for them; see [`Played`].
    pub(crate) strings_played: Option<Played>,
    /// How loud the drums are in the mix; `1` is their usual level.
    /// How much of the strings goes into the echo, and into the
    /// reverberation, `1` being their usual.
    pub strings_echo: f32,
    pub strings_reverb: f32,
    /// The strings' equaliser, as a synthesiser has one: where its bell
    /// sits, in hertz, and the decibels it adds or takes away.
    pub strings_eq: f32,
    pub strings_eq_gain: f32,
    /// How much of the drums goes into the echo and into the
    /// reverberation, and how hard they are driven.
    pub drums_echo: f32,
    pub drums_reverb: f32,
    pub drums_drive: f32,
    /// How far each drum is crushed onto fewer levels, and read fewer
    /// times a second, as a synthesiser's sound is.
    pub drums_crush: f32,
    pub drums_downsample: f32,
    /// How far the bass and the pads give way under each kick, from `0`
    /// to `1`.
    pub drums_pump: f32,
    pub drums_level: f32,
    /// What plays the drum grids.
    pub drums_kit: DrumKit,
    /// How loud each drum is beside the others, `1` being its usual: the
    /// kick, the snare, the hat, the clap, the open hat and the cymbal.
    /// The level of the drums is over all of them.
    pub drum_levels: [f32; Drum::COUNT],
    /// The kit each drum is taken from, where a piece takes one from
    /// another kit than the drums': `None` is the drums' own.
    pub drum_kits: [Option<DrumKit>; Drum::COUNT],
    /// The recorded kit the drums are played from where a bank holds
    /// it, by its number among a bank's kits: `None` is none, and the
    /// kit above plays. With one and no bank, the kit above stands in.
    pub drums_sampled: Option<u8>,
    /// The same for each drum that is given a kit of its own, beside
    /// its place in `drum_kits`.
    pub drum_sampled: [Option<u8>; Drum::COUNT],
}

/// What plays the drum grids of a written piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrumKit {
    /// The synthesised rhythm box.
    #[default]
    Box,
    /// A real kit, recorded soft: the sound of the lofi style.
    Recorded,
    /// A hand drum, made from the modes of its skin: a low stroke for the
    /// kick, a high one for the snare, a light one for the hat.
    Hand,
    /// The rhythm box, long and low: a kick that hums on, a snare that is
    /// a thud.
    Deep,
    /// The rhythm box, dry: every drum cut short.
    Dry,
    /// The rhythm box, struck hard: a kick that starts on a click and
    /// falls from high, a snare that cracks.
    Hard,
    /// The same strokes, big: a kick that holds, and a snare whose noise
    /// is held up and then shut, as a room that a gate closes.
    Gated,
}

impl DrumKit {
    /// Its name, as a piece writes it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::Recorded => "recorded",
            Self::Hand => "hand",
            Self::Deep => "deep",
            Self::Dry => "dry",
            Self::Hard => "hard",
            Self::Gated => "gated",
        }
    }
}

/// One of the machines a piece can set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Machine {
    Sequence,
    Bass,
    Lead,
    Sequence2,
    Lead2,
    /// A line of the piece's own, by its place among them.
    Named(usize),
    Pad,
    Strings,
    Drums,
    /// One of the drums, by its place among them: it has a level and a
    /// kit of its own, and the rest is the drums'.
    Drum(usize),
}

impl Machine {
    pub(crate) const NAMED: [(&'static str, Self); 8] = [
        ("sequence", Self::Sequence),
        ("bass", Self::Bass),
        ("lead", Self::Lead),
        ("sequence2", Self::Sequence2),
        ("lead2", Self::Lead2),
        ("pad", Self::Pad),
        ("strings", Self::Strings),
        ("drums", Self::Drums),
    ];

    /// The machine a `[sound …]` block or a curve names: one of the
    /// eight, or a drum by the name of its track.
    pub(crate) fn named(name: &str) -> Option<Self> {
        let drum = Drum::NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, drum)| Self::Drum(drum.place()));
        Self::NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, machine)| *machine)
            .or(drum)
    }
}

/// One of the settings a machine may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Setting {
    Cutoff,
    Opening,
    Closing,
    Rising,
    Track,
    Resonance,
    Attack,
    Release,
    Glide,
    Bend,
    Vibrato,
    VibratoRate,
    VibratoDelay,
    Drift,
    Swell,
    Inhale,
    Decay,
    Sustain,
    Detune,
    Voices,
    Width,
    Ratio,
    Index,
    Bark,
    Tine,
    Scan,
    Travel,
    Pwm,
    Interval,
    Noise,
    Drive,
    Crush,
    Downsample,
    Chorus,
    Echo,
    Reverb,
    Still,
    Pan,
    Eq,
    EqGain,
    Cloud,
    Grain,
    Scatter,
    Glitter,
    Freeze,
    Delay,
    ChorusRate,
    ChorusDepth,
    Rate,
    Turn,
    Depth,
    Sub,
    Level,
    Strike,
    Length,
    From,
    Slices,
    Vocoder,
    Bands,
    Follow,
    Consonants,
    Tone,
    Phaser,
    Pump,
    Grind,
}

impl Setting {
    pub(crate) const NAMED: [(&'static str, Self); 65] = [
        ("cutoff", Self::Cutoff),
        ("opening", Self::Opening),
        ("closing", Self::Closing),
        ("rising", Self::Rising),
        ("track", Self::Track),
        ("resonance", Self::Resonance),
        ("attack", Self::Attack),
        ("release", Self::Release),
        ("glide", Self::Glide),
        ("bend", Self::Bend),
        ("vibrato", Self::Vibrato),
        ("vibrato_rate", Self::VibratoRate),
        ("vibrato_delay", Self::VibratoDelay),
        ("drift", Self::Drift),
        ("swell", Self::Swell),
        ("inhale", Self::Inhale),
        ("decay", Self::Decay),
        ("sustain", Self::Sustain),
        ("detune", Self::Detune),
        ("voices", Self::Voices),
        ("ratio", Self::Ratio),
        ("index", Self::Index),
        ("bark", Self::Bark),
        ("tine", Self::Tine),
        ("scan", Self::Scan),
        ("travel", Self::Travel),
        ("width", Self::Width),
        ("pwm", Self::Pwm),
        ("interval", Self::Interval),
        ("noise", Self::Noise),
        ("drive", Self::Drive),
        ("crush", Self::Crush),
        ("downsample", Self::Downsample),
        ("chorus", Self::Chorus),
        ("echo", Self::Echo),
        ("reverb", Self::Reverb),
        ("still", Self::Still),
        ("pan", Self::Pan),
        ("eq", Self::Eq),
        ("eq_gain", Self::EqGain),
        ("cloud", Self::Cloud),
        ("grain", Self::Grain),
        ("scatter", Self::Scatter),
        ("glitter", Self::Glitter),
        ("freeze", Self::Freeze),
        ("delay", Self::Delay),
        ("chorus_rate", Self::ChorusRate),
        ("chorus_depth", Self::ChorusDepth),
        ("rate", Self::Rate),
        ("turn", Self::Turn),
        ("depth", Self::Depth),
        ("sub", Self::Sub),
        ("level", Self::Level),
        ("strike", Self::Strike),
        ("from", Self::From),
        ("slices", Self::Slices),
        ("vocoder", Self::Vocoder),
        ("bands", Self::Bands),
        ("follow", Self::Follow),
        ("consonants", Self::Consonants),
        ("length", Self::Length),
        ("tone", Self::Tone),
        ("phaser", Self::Phaser),
        ("pump", Self::Pump),
        ("grind", Self::Grind),
    ];

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, setting)| *setting)
    }

    /// The range the setting must stay in.
    pub(crate) fn range(self) -> (f32, f32) {
        match self {
            Self::Cutoff | Self::Tone | Self::Eq => (40.0, 12_000.0),
            Self::EqGain => (-EQ_DECIBELS, EQ_DECIBELS),
            Self::Opening => (0.0, 12.0),
            Self::Closing => (0.005, 10.0),
            Self::Rising => (0.0, 10.0),
            Self::Track => (0.0, 1.0),
            Self::Resonance => (0.5, 8.0),
            Self::Attack => (0.001, 5.0),
            Self::Release => (0.01, 10.0),
            Self::Glide => (0.0, 2.0),
            Self::Bend => (-24.0, 24.0),
            Self::Vibrato => (0.0, 0.05),
            Self::VibratoRate => (0.5, 12.0),
            Self::VibratoDelay => (0.0, 8.0),
            Self::Swell | Self::Sustain | Self::Drift => (0.0, 1.0),
            Self::Inhale => (0.0, 4.0),
            Self::Decay => (0.005, 10.0),
            Self::Detune => (0.0, 50.0),
            Self::Voices => (1.0, 7.0),
            Self::Width => (0.05, 0.95),
            Self::Ratio => (0.25, 16.0),
            Self::Index => (0.0, 12.0),
            Self::Bark | Self::Tine | Self::Scan | Self::Still => (0.0, 1.0),
            Self::Travel | Self::Pan => (-1.0, 1.0),
            Self::Pwm => (0.0, 0.45),
            Self::Interval => (-24.0, 24.0),
            Self::Noise => (0.0, 1.0),
            Self::Drive | Self::Chorus | Self::Pump | Self::Grind => (0.0, 1.0),
            Self::Crush | Self::Downsample => (0.0, 1.0),
            Self::Echo | Self::Reverb | Self::Cloud => (0.0, 2.0),
            Self::Grain => (0.02, 1.0),
            Self::Scatter => (0.0, 3.0),
            Self::Glitter | Self::Freeze => (0.0, 1.0),
            Self::Delay => (0.0, 16.0),
            Self::ChorusRate => (0.05, 8.0),
            Self::ChorusDepth => (0.0, 3.0),
            Self::Rate => (0.005, 20.0),
            Self::Turn => (0.0, 64.0),
            Self::Depth => (0.0, 1.0),
            Self::Sub => (0.0, 1.0),
            Self::Level | Self::Strike => (0.0, 2.0),
            Self::Length => (0.05, 1.0),
            Self::From => (0.0, 3600.0),
            Self::Slices => (0.0, 64.0),
            Self::Vocoder => (0.0, 1.0),
            Self::Bands => (4.0, 32.0),
            Self::Follow => (0.002, 0.5),
            Self::Consonants => (0.0, 2.0),
            Self::Phaser => (0.01, 5.0),
        }
    }
}

impl Sounds {
    /// The kit a drum is taken from: its own where the piece gives it
    /// one, the drums' otherwise. A clap, an open hat and a cymbal are a
    /// rhythm box's: under a kit that has none of them, the recorded one
    /// or the hand drum, they are the usual box's.
    pub(crate) fn kit_of(&self, drum: Drum) -> DrumKit {
        let place = drum.place();
        let kit = self.drum_kits[place].unwrap_or(self.drums_kit);
        let boxed = matches!(drum, Drum::Clap | Drum::Open | Drum::Crash);
        if boxed && matches!(kit, DrumKit::Recorded | DrumKit::Hand) {
            DrumKit::Box
        } else {
            kit
        }
    }

    /// The recorded kit a drum is played from where a bank holds it:
    /// its own where the piece gives the drum a kit, the drums'
    /// otherwise. `None` is none: [`Sounds::kit_of`] plays.
    pub(crate) fn sampled_kit_of(&self, drum: Drum) -> Option<u8> {
        let place = drum.place();
        match self.drum_kits[place] {
            Some(_) => self.drum_sampled[place],
            None => self.drums_sampled,
        }
    }

    /// Whether a line is given a recording from outside to play.
    pub(crate) fn recorded(&self, layer: Layer) -> bool {
        matches!(
            self.patch(layer).played,
            Some(Played {
                instrument: Instrument::Recording(_),
                ..
            })
        )
    }

    /// How the synthesiser of a line is set.
    pub(crate) fn patch(&self, layer: Layer) -> &Patch {
        match layer {
            Layer::Sequence => &self.sequence,
            Layer::Bass => &self.bass,
            Layer::Lead => &self.lead,
            Layer::Sequence2 => &self.sequence2,
            Layer::Lead2 => &self.lead2,
            // One the piece did not declare is never asked for.
            Layer::Named(place) => self.named[usize::from(place)]
                .as_ref()
                .map_or(&self.lead, |line| &line.patch),
        }
    }

    /// The same, to set it.
    pub(crate) fn patch_mut(&mut self, layer: Layer) -> Option<&mut Patch> {
        Some(match layer {
            Layer::Sequence => &mut self.sequence,
            Layer::Bass => &mut self.bass,
            Layer::Lead => &mut self.lead,
            Layer::Sequence2 => &mut self.sequence2,
            Layer::Lead2 => &mut self.lead2,
            Layer::Named(place) => &mut self.named[usize::from(place)].as_mut()?.patch,
        })
    }

    /// Which synthesiser a line is made as: its own for one of the
    /// five, and for a line of the piece's own the one it says it is
    /// like.
    pub(crate) fn like(&self, layer: Layer) -> Like {
        match layer {
            Layer::Sequence | Layer::Sequence2 => Like::Sequence,
            Layer::Bass => Like::Bass,
            Layer::Lead | Layer::Lead2 => Like::Lead,
            Layer::Named(place) => {
                self.named[usize::from(place)].map_or(Like::Lead, |line| line.like)
            }
        }
    }

    /// The name a line goes by in the piece.
    pub(crate) fn name(&self, layer: Layer) -> &str {
        match layer {
            Layer::Named(place) => self.named[usize::from(place)]
                .as_ref()
                .map_or("", |line| line.name.as_str()),
            fixed => fixed.name(),
        }
    }

    /// Whether the piece has a line: each of the five always, and one
    /// of its own once it has declared it.
    pub(crate) fn has(&self, layer: Layer) -> bool {
        match layer {
            Layer::Named(place) => self.named[usize::from(place)].is_some(),
            _ => true,
        }
    }

    /// The lines the piece declares for itself.
    pub(crate) fn own(&self) -> impl Iterator<Item = (Layer, &Named)> {
        self.named
            .iter()
            .zip(0u8..)
            .filter_map(|(line, place)| Some((Layer::Named(place), line.as_ref()?)))
    }

    /// The line of the piece's own that goes by a name.
    pub(crate) fn line(&self, name: &str) -> Option<Layer> {
        self.own()
            .find(|(_, line)| line.name.as_str() == name)
            .map(|(layer, _)| layer)
    }

    /// The machine a `[sound …]` block or a curve names: one of the
    /// eight, a drum, or a line of the piece's own.
    pub(crate) fn machine(&self, name: &str) -> Option<Machine> {
        Machine::named(name).or_else(|| self.line(name).map(Layer::machine))
    }

    /// Where a machine keeps a setting, if it has it. This is the one
    /// place that says which machine has which setting: the notation and
    /// the curves both go through it.
    pub(crate) fn slot(&mut self, machine: Machine, setting: Setting) -> Option<&mut f32> {
        // The pad cannot be given an instrument: it has nothing to strike.
        // And it holds a chord for all its length, its release joining
        // one to the next.
        if machine == Machine::Pad
            && matches!(
                setting,
                Setting::Strike
                    | Setting::Length
                    | Setting::From
                    | Setting::Slices
                    | Setting::Vocoder
                    | Setting::Bands
                    | Setting::Follow
                    | Setting::Consonants
            )
        {
            return None;
        }
        // The bass is in the middle and the pad on both sides: neither
        // has a place to be moved from.
        if setting == Setting::Pan && matches!(machine, Machine::Bass | Machine::Pad) {
            return None;
        }
        // And only the pad has a chord to drive as one sound, with a
        // line the piece makes as the pad is.
        if setting == Setting::Grind {
            return match machine {
                Machine::Pad => Some(&mut self.pad.grind),
                Machine::Named(place) => {
                    let line = self.named.get_mut(place)?.as_mut()?;
                    (line.like == Like::Pad).then_some(&mut line.patch.grind)
                }
                _ => None,
            };
        }
        let patch = match machine {
            Machine::Sequence => &mut self.sequence,
            Machine::Bass => &mut self.bass,
            Machine::Lead => &mut self.lead,
            Machine::Sequence2 => &mut self.sequence2,
            Machine::Lead2 => &mut self.lead2,
            Machine::Named(place) => &mut self.named.get_mut(place)?.as_mut()?.patch,
            Machine::Pad => &mut self.pad,
            Machine::Strings => {
                return match setting {
                    Setting::Tone => Some(&mut self.strings_tone),
                    Setting::Phaser => Some(&mut self.phaser),
                    Setting::Level => Some(&mut self.strings_level),
                    Setting::Strike => Some(&mut self.strings_strike),
                    Setting::Echo => Some(&mut self.strings_echo),
                    Setting::Reverb => Some(&mut self.strings_reverb),
                    Setting::Eq => Some(&mut self.strings_eq),
                    Setting::EqGain => Some(&mut self.strings_eq_gain),
                    _ => None,
                }
            }
            Machine::Drums => {
                return match setting {
                    Setting::Level => Some(&mut self.drums_level),
                    Setting::Echo => Some(&mut self.drums_echo),
                    Setting::Reverb => Some(&mut self.drums_reverb),
                    Setting::Drive => Some(&mut self.drums_drive),
                    Setting::Crush => Some(&mut self.drums_crush),
                    Setting::Downsample => Some(&mut self.drums_downsample),
                    Setting::Pump => Some(&mut self.drums_pump),
                    _ => None,
                }
            }
            // A drum has its level. What it is driven by, worn to and
            // sent into is the drums', all of them together.
            Machine::Drum(place) => {
                return match setting {
                    Setting::Level => self.drum_levels.get_mut(place),
                    _ => None,
                }
            }
        };
        Some(match setting {
            Setting::Cutoff => &mut patch.cutoff,
            Setting::Opening => &mut patch.opening,
            Setting::Closing => &mut patch.closing,
            Setting::Rising => &mut patch.rising,
            Setting::Track => &mut patch.track,
            Setting::Resonance => &mut patch.resonance,
            Setting::Attack => &mut patch.attack,
            Setting::Release => &mut patch.release,
            Setting::Glide => &mut patch.glide,
            Setting::Bend => &mut patch.bend,
            Setting::Vibrato => &mut patch.vibrato,
            Setting::VibratoRate => &mut patch.vibrato_rate,
            Setting::VibratoDelay => &mut patch.vibrato_delay,
            Setting::Drift => &mut patch.drift,
            Setting::Swell => &mut patch.swell,
            Setting::Inhale => &mut patch.inhale,
            Setting::Decay => &mut patch.decay,
            Setting::Sustain => &mut patch.sustain,
            Setting::Detune => &mut patch.detune,
            Setting::Voices => &mut patch.voices,
            Setting::Width => &mut patch.width,
            Setting::Ratio => &mut patch.ratio,
            Setting::Index => &mut patch.index,
            Setting::Bark => &mut patch.bark,
            Setting::Tine => &mut patch.tine,
            Setting::Scan => &mut patch.scan,
            Setting::Travel => &mut patch.travel,
            Setting::Pwm => &mut patch.pwm,
            Setting::Interval => &mut patch.interval,
            Setting::Noise => &mut patch.noise,
            Setting::Drive => &mut patch.drive,
            Setting::Crush => &mut patch.crush,
            Setting::Downsample => &mut patch.downsample,
            Setting::Chorus => &mut patch.chorus,
            Setting::Echo => &mut patch.echo,
            Setting::Reverb => &mut patch.reverb,
            Setting::Still => &mut patch.still,
            Setting::Pan => &mut patch.pan,
            Setting::Eq => &mut patch.eq,
            Setting::EqGain => &mut patch.eq_gain,
            Setting::Cloud => &mut patch.cloud,
            Setting::Grain => &mut patch.grain,
            Setting::Scatter => &mut patch.scatter,
            Setting::Glitter => &mut patch.glitter,
            Setting::Freeze => &mut patch.freeze,
            Setting::Delay => &mut patch.delay,
            Setting::ChorusRate => &mut patch.chorus_rate,
            Setting::ChorusDepth => &mut patch.chorus_depth,
            Setting::Rate => &mut patch.rate,
            Setting::Turn => &mut patch.turn,
            Setting::Depth => &mut patch.depth,
            Setting::Sub => &mut patch.sub,
            Setting::Level => &mut patch.level,
            Setting::Strike => &mut patch.strike,
            Setting::Length => &mut patch.length,
            Setting::From => &mut patch.from,
            Setting::Slices => &mut patch.slices,
            Setting::Vocoder => &mut patch.vocoder,
            Setting::Bands => &mut patch.bands,
            Setting::Follow => &mut patch.follow,
            Setting::Consonants => &mut patch.consonants,
            Setting::Pump => &mut patch.pump,
            Setting::Tone | Setting::Phaser | Setting::Grind => return None,
        })
    }
}

/// The hertz the whole piece may be dulled above, and thinned under. At
/// the far end of each nothing is taken away: 20 000 dulls nothing, and
/// 20 thins nothing.
pub(crate) const DULLS: (f32, f32) = (100.0, 20_000.0);
pub(crate) const THINS: (f32, f32) = (20.0, 8_000.0);

/// What a curve moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aim {
    /// The section's wind.
    Wind,
    /// The section's tempo: the playhead reads it, step by step, and no
    /// machine is told.
    Tempo,
    /// How dark the piece leans, as the conductor hears it.
    Intensity,
    /// How full the piece is, as the conductor hears it.
    Density,
    /// What the whole piece is heard through: the hertz above which it is
    /// dulled, and the hertz under which it is thinned.
    Dull,
    Thin,
    /// How much comes back from the reverberation, and from the echoes,
    /// the tape's and each synthesiser's own: `1` all of it, `0` none.
    Room,
    Echoes,
    /// A setting of a machine.
    Sound(Machine, Setting),
}

/// A value that travels during a section: through its points, evenly
/// spaced from the section's first step to its last, in straight lines.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Curve {
    pub aim: Aim,
    pub points: Vec<f32>,
}

impl Curve {
    /// The value `progress` of the way through the section, from `0` to
    /// `1`.
    pub(crate) fn at(&self, progress: f64) -> f32 {
        let last = self.points.len() - 1;
        let along = progress.clamp(0.0, 1.0) * last as f64;
        let from = (along as usize).min(last);
        let to = (from + 1).min(last);
        let between = (along - from as f64) as f32;
        self.points[from] + (self.points[to] - self.points[from]) * between
    }
}

impl Default for Sounds {
    fn default() -> Self {
        // A short, plucked note whose filter snaps shut.
        let sequence = Patch {
            cutoff: 650.0,
            opening: 3.5,
            closing: 0.11,
            rising: 0.0,
            track: 0.0,
            filter: Pass::Low,
            bite: Bite::Soft,
            resonance: 1.7,
            attack: 0.002,
            release: 0.07,
            glide: 0.0,
            vibrato: 0.0,
            vibrato_rate: 5.2,
            vibrato_delay: 0.5,
            swell: 0.0,
            inhale: 0.0,
            decay: 0.3,
            sustain: 1.0,
            pump: 0.0,
            grind: 0.0,
            bend: 0.0,
            detune: 0.0,
            voices: 2.0,
            vowel: Vowel::Off,
            after: [Vowel::Off; VOWELS_MOST - 1],
            singer: Singer::Off,
            drift: 0.0,
            wave: Wave::Saw,
            width: 0.5,
            ratio: 1.0,
            index: 2.0,
            bark: 0.7,
            tine: 0.0,
            table: Table::Formant,
            scan: 0.0,
            travel: 0.0,
            pwm: 0.0,
            interval: 0.0,
            noise: 0.0,
            drive: 0.0,
            crush: 0.0,
            downsample: 0.0,
            chorus: 0.0,
            echo: 1.0,
            reverb: 1.0,
            still: 0.0,
            pan: PAN_SEQUENCE,
            eq: EQ_HERTZ,
            eq_gain: 0.0,
            cloud: 0.0,
            grain: 0.25,
            scatter: 0.5,
            glitter: 0.0,
            freeze: 0.0,
            delay: 0.0,
            chorus_rate: 0.4,
            chorus_depth: 1.0,
            lfo: Lfo::Off,
            lfo_shape: LfoShape::Sine,
            rate: 0.25,
            turn: 0.0,
            from: 0.0,
            slices: 0.0,
            vocoder: 0.0,
            bands: 16.0,
            follow: 0.02,
            consonants: 0.0,
            spoken: None,
            depth: 0.5,
            sub: 0.0,
            level: 1.0,
            strike: 0.0,
            length: 0.0,
            played: None,
        };
        // Singing: a soft start, a slide between notes, a waver.
        let lead = Patch {
            cutoff: 1_500.0,
            opening: 1.0,
            closing: 0.7,
            rising: 0.0,
            track: 0.0,
            filter: Pass::Low,
            bite: Bite::Soft,
            resonance: 1.3,
            attack: 0.03,
            release: 0.3,
            glide: 0.06,
            vibrato: 0.006,
            vibrato_rate: 5.2,
            vibrato_delay: 0.5,
            swell: 0.0,
            inhale: 0.0,
            decay: 0.3,
            sustain: 1.0,
            pump: 0.0,
            grind: 0.0,
            bend: 0.0,
            // The lead is the voice of a piece: it is given a body.
            detune: 8.0,
            voices: 2.0,
            vowel: Vowel::Off,
            after: [Vowel::Off; VOWELS_MOST - 1],
            singer: Singer::Off,
            drift: 0.0,
            wave: Wave::Saw,
            width: 0.5,
            ratio: 1.0,
            index: 2.0,
            bark: 0.7,
            tine: 0.0,
            table: Table::Formant,
            scan: 0.0,
            travel: 0.0,
            pwm: 0.0,
            interval: 0.0,
            noise: 0.0,
            drive: 0.0,
            crush: 0.0,
            downsample: 0.0,
            chorus: 0.0,
            echo: 1.0,
            reverb: 1.0,
            still: 0.0,
            pan: PAN_LEAD,
            eq: EQ_HERTZ,
            eq_gain: 0.0,
            cloud: 0.0,
            grain: 0.25,
            scatter: 0.5,
            glitter: 0.0,
            freeze: 0.0,
            delay: 0.0,
            chorus_rate: 0.4,
            chorus_depth: 1.0,
            lfo: Lfo::Off,
            lfo_shape: LfoShape::Sine,
            rate: 0.25,
            turn: 0.0,
            from: 0.0,
            slices: 0.0,
            vocoder: 0.0,
            bands: 16.0,
            follow: 0.02,
            consonants: 0.0,
            spoken: None,
            depth: 0.5,
            sub: 0.0,
            level: 1.0,
            strike: 0.0,
            length: 0.0,
            played: None,
        };
        Self {
            sequence,
            lead,
            // A second line of a kind stands across from the first.
            sequence2: Patch {
                pan: PAN_SEQUENCE2,
                ..sequence
            },
            lead2: Patch {
                pan: PAN_LEAD2,
                ..lead
            },
            named: [None; Layer::NAMED],
            // Round and dark.
            bass: Patch {
                cutoff: 210.0,
                opening: 2.2,
                closing: 0.3,
                rising: 0.0,
                track: 0.0,
                filter: Pass::Low,
                bite: Bite::Soft,
                resonance: 1.0,
                attack: 0.004,
                release: 0.12,
                glide: 0.0,
                vibrato: 0.0,
                vibrato_rate: 5.2,
                vibrato_delay: 0.5,
                swell: 0.0,
                inhale: 0.0,
                decay: 0.3,
                sustain: 1.0,
                pump: 1.0,
                grind: 0.0,
                bend: 0.0,
                detune: 0.0,
                voices: 2.0,
                vowel: Vowel::Off,
                after: [Vowel::Off; VOWELS_MOST - 1],
                singer: Singer::Off,
                drift: 0.0,
                wave: Wave::Saw,
                width: 0.5,
                ratio: 1.0,
                index: 2.0,
                bark: 0.7,
                tine: 0.0,
                table: Table::Formant,
                scan: 0.0,
                travel: 0.0,
                pwm: 0.0,
                interval: 0.0,
                noise: 0.0,
                drive: 0.0,
                crush: 0.0,
                downsample: 0.0,
                chorus: 0.0,
                echo: 0.0,
                reverb: 0.0,
                still: 0.0,
                pan: 0.0,
                eq: EQ_HERTZ,
                eq_gain: 0.0,
                cloud: 0.0,
                grain: 0.25,
                scatter: 0.5,
                glitter: 0.0,
                freeze: 0.0,
                delay: 0.0,
                chorus_rate: 0.4,
                chorus_depth: 1.0,
                lfo: Lfo::Off,
                lfo_shape: LfoShape::Sine,
                rate: 0.25,
                turn: 0.0,
                from: 0.0,
                slices: 0.0,
                vocoder: 0.0,
                bands: 16.0,
                follow: 0.02,
                consonants: 0.0,
                spoken: None,
                depth: 0.5,
                sub: 0.4,
                level: 1.0,
                strike: 0.0,
                length: 0.0,
                played: None,
            },
            // A chord that swells in and dies slowly: three oscillators a
            // note, well apart, and a filter that opens rather than
            // being struck.
            pad: Patch {
                cutoff: 900.0,
                opening: 1.2,
                closing: 2.5,
                rising: 0.5,
                track: 0.0,
                filter: Pass::Low,
                bite: Bite::Soft,
                resonance: 0.9,
                attack: 0.35,
                release: 1.6,
                glide: 0.0,
                vibrato: 0.0,
                vibrato_rate: 5.2,
                vibrato_delay: 0.5,
                swell: 0.0,
                inhale: 0.0,
                decay: 0.3,
                sustain: 1.0,
                pump: 1.0,
                grind: 0.0,
                bend: 0.0,
                detune: 14.0,
                voices: 3.0,
                vowel: Vowel::Off,
                after: [Vowel::Off; VOWELS_MOST - 1],
                singer: Singer::Off,
                drift: 0.0,
                wave: Wave::Saw,
                width: 0.5,
                ratio: 1.0,
                index: 2.0,
                bark: 0.7,
                tine: 0.0,
                table: Table::Formant,
                scan: 0.0,
                travel: 0.0,
                pwm: 0.0,
                interval: 0.0,
                noise: 0.0,
                drive: 0.0,
                crush: 0.0,
                downsample: 0.0,
                chorus: 0.0,
                echo: 0.0,
                reverb: 1.0,
                still: 0.0,
                pan: 0.0,
                eq: EQ_HERTZ,
                eq_gain: 0.0,
                cloud: 0.0,
                grain: 0.25,
                scatter: 0.5,
                glitter: 0.0,
                freeze: 0.0,
                delay: 0.0,
                chorus_rate: 0.4,
                chorus_depth: 1.0,
                lfo: Lfo::Off,
                lfo_shape: LfoShape::Sine,
                rate: 0.25,
                turn: 0.0,
                from: 0.0,
                slices: 0.0,
                vocoder: 0.0,
                bands: 16.0,
                follow: 0.02,
                consonants: 0.0,
                spoken: None,
                depth: 0.5,
                sub: 0.0,
                level: 1.0,
                strike: 0.0,
                length: 0.0,
                played: None,
            },
            strings_tone: 2_500.0,
            phaser: 0.14,
            strings_vowel: Vowel::Off,
            strings_level: 1.0,
            strings_strike: 0.0,
            strings_played: None,
            strings_echo: 0.0,
            strings_reverb: 1.0,
            strings_eq: EQ_HERTZ,
            strings_eq_gain: 0.0,
            drums_level: 1.0,
            drums_echo: 0.0,
            drums_reverb: 0.0,
            drums_drive: 0.0,
            drums_crush: 0.0,
            drums_downsample: 0.0,
            drums_pump: 0.0,
            drums_kit: DrumKit::Box,
            drum_levels: [1.0; Drum::COUNT],
            drum_kits: [None; Drum::COUNT],
            drums_sampled: None,
            drum_sampled: [None; Drum::COUNT],
        }
    }
}

/// What a mark on a track is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum What {
    Note {
        layer: Layer,
        note: i32,
        slide: bool,
    },
    Chord {
        notes: [i32; CHORD],
        count: usize,
        /// The degree of the key it was written as, `0` for the tonic,
        /// if it was written so and not note by note. The band follows
        /// such a chord, and builds its own notes on that degree.
        degree: Option<usize>,
    },
    /// Notes the pad plays together: a chord, or one note alone.
    Stack {
        notes: [i32; CHORD],
        count: usize,
    },
    Drum {
        drum: Drum,
    },
    /// A note of an arpeggiator's motif: not a pitch but a rank in
    /// whatever chord is sounding, `0` for its lowest note.
    Rank {
        rank: usize,
        slide: bool,
    },
    /// The pedal held down, for as long as the mark lasts. Two in a
    /// row are a change of pedal. It is never among the tracks that are
    /// played: a section keeps its pedal apart.
    Pedal,
    /// What was just heard, said again for as long as the mark lasts:
    /// the whole piece, not one sound of it. A section keeps it apart
    /// too.
    Again,
}

/// One thing written on a track: what, on which step, for how many steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mark {
    pub at: usize,
    pub steps: usize,
    pub velocity: f32,
    pub what: What,
}

/// An arpeggiator: a motif of ranks played over the chords of the moment.
///
/// It is the format's first *generated* track. The piece writes two
/// things, a harmony and a shape, and the notes are worked out as the
/// piece plays: each rank of the motif is looked up in the chord sounding
/// at that step. The same motif thus follows the chords, and with
/// `vary` above zero it does not come round quite the same twice.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Arp {
    /// The motif, in one version or several: marks whose `what` is a rank.
    pub motif: Line,
    /// The chords it reads, as a track of chord marks.
    pub harmony: Track,
    /// How many octaves above the chords it plays.
    pub octave: i32,
    /// The chance, from `0` to `1`, that a note of the motif lands one
    /// rank away from where it is written.
    pub vary: f32,
    /// How much of the motif sounds, from `0` to `1`, through the section:
    /// one value, or the points of a curve as a [`Curve`] has them. At
    /// `1` every note plays; lower, the weakest are left out first.
    pub fill: Vec<f32>,
    /// The chance, from `0` to `1`, each time the motif comes round, that
    /// it is turned: played upside down, or a rank higher or lower.
    pub turn: f32,
}

/// How the arpeggiator plays its motif this time round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    Written,
    /// Upside down: what climbed comes down.
    Mirrored,
    /// Every note a rank higher, or lower.
    Higher,
    Lower,
}

/// Whether a note of an arpeggiator's motif is one the ear holds on to:
/// its first note, and its accents. Those are played as they are written
/// whatever the arpeggiator is asked to do with the rest.
fn held_on_to(mark: &Mark) -> bool {
    mark.at == 0 || mark.velocity > 0.75
}

impl Arp {
    /// How much of the motif sounds `progress` of the way through the
    /// section.
    fn fill_at(&self, progress: f64) -> f32 {
        let last = self.fill.len() - 1;
        let along = progress.clamp(0.0, 1.0) * last as f64;
        let from = (along as usize).min(last);
        let to = (from + 1).min(last);
        self.fill[from] + (self.fill[to] - self.fill[from]) * (along - from as f64) as f32
    }

    /// Whether a note of the motif sounds when `fill` of it does. The
    /// notes held on to always do. The others leave in a fixed order, the
    /// weakest first: those between two half-beats, then those between
    /// two beats, then those on a beat, and in each kind the softest and
    /// the latest first. So a motif that fills in grows from its frame
    /// outwards, the same way every time, and never flickers.
    fn sounds(motif: &Track, mark: &Mark, fill: f32) -> bool {
        if fill >= 1.0 || held_on_to(mark) {
            return true;
        }
        let strength = |mark: &Mark| {
            let place = match mark.at % 4 {
                0 => 2,
                2 => 1,
                _ => 0,
            };
            (place, mark.velocity, std::cmp::Reverse(mark.at))
        };
        let own = strength(mark);
        let (mut stronger, mut others) = (0, 0);
        for other in motif.marks.iter().filter(|other| !held_on_to(other)) {
            others += 1;
            if strength(other) > own {
                stronger += 1;
            }
        }
        // It sounds when the share that does reaches down to it.
        (stronger as f32) < fill * others as f32
    }

    /// The rank a note of the motif is played at when the motif is
    /// turned. `span` is the lowest and the highest rank the motif
    /// writes: upside down, one takes the place of the other.
    fn turned(rank: usize, turn: Turn, span: (usize, usize)) -> usize {
        match turn {
            Turn::Written => rank,
            Turn::Mirrored => span.0 + span.1 - rank,
            Turn::Higher => rank + 1,
            Turn::Lower => rank.saturating_sub(1),
        }
    }

    fn chord_at(&self, step: usize) -> Option<(&[i32; CHORD], usize)> {
        chord_at(&self.harmony, step)
    }
}

/// The chord sounding on a step of a track of chords: the latest one
/// written at or before it, or the last of the track when the step falls
/// before the first. `None` during a rest.
fn chord_at(harmony: &Track, step: usize) -> Option<(&[i32; CHORD], usize)> {
    let at = step % harmony.length;
    let sounding = harmony
        .marks
        .iter()
        .rev()
        .find(|mark| mark.at <= at)
        .or(harmony.marks.last())?;
    match &sounding.what {
        What::Chord { notes, count, .. } if *count > 0 => Some((notes, *count)),
        _ => None,
    }
}

/// The note at `rank` on the ladder a chord makes: its distinct notes in
/// close position from its lowest one, then the same an octave up, and so
/// on. Rank 0 is the lowest note of the chord.
pub(crate) fn ladder(chord: &[i32], rank: usize) -> i32 {
    let lowest = chord.iter().copied().min().unwrap_or(60);
    let mut rungs = [0i32; CHORD];
    let mut count = 0;
    for note in chord {
        let above = (note - lowest).rem_euclid(12);
        if !rungs[..count].contains(&above) {
            rungs[count] = above;
            count += 1;
        }
    }
    let rungs = &mut rungs[..count.max(1)];
    rungs.sort_unstable();
    lowest + rungs[rank % rungs.len()] + 12 * (rank / rungs.len()) as i32
}

/// One line of music. It repeats every `length` steps.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Track {
    pub marks: Vec<Mark>,
    pub length: usize,
}

/// A track as the piece gives it: one version, or several to choose
/// from. Each time its section starts, one version is picked for that
/// pass, so that a section played again is not played the same.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    /// At least one.
    pub versions: Vec<Track>,
    /// How many takes each written version is given: `1` for a line
    /// played as it is written. A line with a motif played `varied` has
    /// more, and its versions are then the written ones, each followed by
    /// the takes the engine made of it: the written ones sit at the
    /// multiples of this number. Nothing is played by it; it is how a
    /// tool tells what was written from what was added.
    pub takes: usize,
}

impl Line {
    /// The version picked for this pass. A pick left over from a piece
    /// that had more versions falls back on one that exists.
    fn version(&self, picked: usize) -> &Track {
        &self.versions[picked % self.versions.len()]
    }
}

/// One place in the order a piece is played in: a section, or several
/// of which one is picked each time the place comes round.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slot {
    /// Indices of sections; at least one.
    pub choices: Vec<usize>,
}

/// The most tracks a section may hold, the arpeggiator not counted: the
/// strings, the pad, the five lines of single notes, the six drums, and
/// the lines a piece declares for itself. A playhead keeps a place for
/// each, and a track without one would not be played.
pub(crate) const LINES: usize = 13 + Layer::NAMED;

/// Where the harmony of what the engine makes up sits: a tonic, and a
/// scale it is held in. With no scale the tonic alone is held, and the
/// harmony drifts among the six modes as the mood has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Home {
    /// The tonic's pitch class, `0` for C.
    pub root: i32,
    pub scale: Option<Scale>,
}

/// A breath a voice takes before a phrase. No one writes it: it is
/// placed where a singer takes one, once the piece is read, on the
/// lines whose sound is a `voice` wave that asks for it with `inhale`.
///
/// Measured on 2026-12-03 in the 272 silences between two phrases of
/// 119 sung excerpts, by twenty singers: a breath lasts 0.20 s, 0.15
/// to 0.28 for most, and ends 0.11 s before the note. The silences
/// are 0.4 to 0.8 s long. How long a breath lasts hardly follows the
/// phrase to come, 0.20 of a correlation, so it is one length here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Breath {
    /// The line that takes it, and where its track is among the
    /// section's, and which version of it.
    pub layer: Layer,
    pub track: usize,
    pub version: usize,
    /// The step of that track it starts on, in the steps the section
    /// is counted in, and how long after it, in seconds.
    pub at: usize,
    pub late: f64,
}

impl Breath {
    /// How long a breath lasts, in seconds.
    pub(crate) const SECONDS: f64 = 0.2;
    /// The silence between its end and the note, in seconds.
    const BEFORE: f64 = 0.1;
    /// The shortest silence a breath is taken in, in seconds: under
    /// it a singer goes on, and detached notes are not each breathed
    /// before.
    const REST: f64 = 0.4;

    /// The breaths of one line on one track, which comes round every
    /// `track.length` steps of `step` seconds: one before each note
    /// that follows a silence long enough. The silence before the
    /// first note runs back through the end of the track, as the track
    /// does when it comes round.
    fn before(layer: Layer, track: &Track, step: f64, mut found: impl FnMut(usize, f64)) {
        let notes = || {
            track.marks.iter().filter(
                move |mark| matches!(mark.what, What::Note { layer: of, .. } if of == layer),
            )
        };
        let Some(last) = notes().map(|mark| mark.at + mark.steps).max() else {
            return;
        };
        let whole = track.length as f64 * step;
        // Where the line last stopped sounding, in steps from the
        // start of the track: before its first note, that is the end
        // of the pass before.
        let mut ended = last as f64 - track.length as f64;
        let mut starts: Vec<&Mark> = notes().collect();
        starts.sort_by_key(|mark| mark.at);
        for mark in starts {
            let silence = (mark.at as f64 - ended) * step;
            if silence >= Self::REST {
                let from = mark.at as f64 * step - Self::BEFORE - Self::SECONDS;
                let from = from.rem_euclid(whole);
                // On the step it reaches but for a rounding, not at the
                // very end of the one before.
                let at = ((from / step + 1e-9) as usize).min(track.length - 1);
                found(at, (from - at as f64 * step).max(0.0));
            }
            ended = ended.max((mark.at + mark.steps) as f64);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Section {
    pub name: String,
    /// The key what the engine makes up is in here, if the section says
    /// one of its own: the piece's otherwise.
    pub key: Option<Home>,
    /// The mood the section is entered in, where it says: an atmosphere,
    /// an intensity and a density, each left as it was found otherwise.
    pub atmosphere: Option<Atmosphere>,
    pub intensity: Option<f32>,
    pub density: Option<f32>,
    /// Its length, in the steps it is counted in: see `fine`.
    pub steps: usize,
    /// How many of the steps it is counted in make a sixteenth note: 1,
    /// unless something written in it is shorter than one. `steps`, and
    /// where and how long every mark of its tracks is, count those. What
    /// a piece says in steps of anything else, an echo's time, a swing,
    /// a grid, stays in sixteenths.
    pub fine: usize,
    /// Beats per minute.
    pub tempo: f64,
    pub wind: f32,
    /// The echo's time, in steps.
    pub echo: f64,
    pub tracks: Vec<Line>,
    /// What moves during the section.
    pub curves: Vec<Curve>,
    /// The section's arpeggiator, if it has one.
    pub arp: Option<Arp>,
    /// The chords the section is in, if it writes any: its `chords` track,
    /// or else its strings. The generated loops follow them.
    pub harmony: Option<Track>,
    /// Its pedal, if it writes one: the spans it is held down for. It
    /// repeats as a track does, and comes up where the section ends.
    pub pedal: Option<Track>,
    /// Where it says again what was just heard, if it writes that: the
    /// spans, each as long as the slice it says. It repeats as a track
    /// does.
    pub again: Option<Track>,
    /// The breaths its voices take, which no one writes: the piece
    /// places them once it is read, with [`Piece::breathe`].
    pub breaths: Vec<Breath>,
    /// How loud each of the piece's generated parts is here, by its place
    /// in the score: `0` is out, `1` as the part says. A part this does
    /// not reach plays as it says.
    pub parts: Vec<f32>,
    /// The drone's level in this section, `1` being as its layers say.
    pub drone: f32,
    /// How loud each player of the piece's lofi band is here, in the
    /// order of `groove::Player`: `0` sits out, `1` plays as usual.
    pub band: [f32; PLAYERS],
}

impl Section {
    /// How long it lasts: it is a whole number of sixteenth notes, each a
    /// quarter of a beat.
    fn seconds(&self) -> f64 {
        self.gliding(0, self.steps)
            .unwrap_or((self.steps / self.fine) as f64 * 15.0 / self.tempo)
    }

    /// The curve its tempo follows, if it moves.
    fn pace(&self) -> Option<&Curve> {
        self.curves.iter().find(|curve| curve.aim == Aim::Tempo)
    }

    /// Beats per minute on one of its steps: its tempo, or where its
    /// curve has brought that by then.
    pub(crate) fn tempo_at(&self, step: usize) -> f64 {
        match self.pace() {
            None => self.tempo,
            Some(curve) => f64::from(curve.at(step as f64 / self.steps as f64)),
        }
    }

    /// How long `steps` of its steps last from step `from` on, in
    /// seconds, where its tempo moves and no two steps last the same.
    /// `None` where it does not: every step is then as long as another,
    /// and whoever asks multiplies, as it did before a tempo could move.
    pub(crate) fn gliding(&self, from: usize, steps: usize) -> Option<f64> {
        let curve = self.pace()?;
        let (all, fine) = (self.steps as f64, self.fine as f64);
        let step = |at: usize| 15.0 / f64::from(curve.at(at as f64 / all)) / fine;
        Some((from..from + steps).map(step).sum())
    }

    /// The slice said again from a step, if one starts there: how many
    /// steps long it is, and whether it is the first of its run. The
    /// first says the steps just before it; one that follows another
    /// without a gap says the start of that same slice, for its own
    /// length.
    pub(crate) fn again_at(&self, step: usize) -> Option<(usize, bool)> {
        let again = self.again.as_ref().filter(|again| again.length > 0)?;
        let at = step % again.length;
        let said = |mark: &&Mark| matches!(mark.what, What::Again);
        let span = again.marks.iter().filter(said).find(|mark| mark.at == at)?;
        let follows = again
            .marks
            .iter()
            .filter(said)
            .any(|mark| mark.at + mark.steps == at);
        Some((span.steps, !follows))
    }

    /// How many steps the pedal holds a note that is struck on step
    /// `from` and whose key is let go `down` steps later: until the
    /// pedal that is down then comes up, counted from `from`. `None`
    /// where the section writes no pedal, or has it up as the key is let
    /// go. A key let go as the pedal changes is not caught by the next:
    /// the two hands of a change move together, and what was ringing
    /// stops there. The pedal does not reach past its section.
    pub(crate) fn pedalled(&self, from: usize, down: f64) -> Option<usize> {
        let pedal = self.pedal.as_ref()?;
        let let_go = from as f64 + down;
        // The pass of the pedal's track the key is let go in, and where
        // in it: at its very end rather than at the start of the next.
        let length = pedal.length as f64;
        let pass = ((let_go / length).ceil() - 1.0).max(0.0);
        let place = let_go - pass * length;
        let span = pedal.marks.iter().find(|mark| {
            matches!(mark.what, What::Pedal)
                && (mark.at as f64) < place
                && place <= (mark.at + mark.steps) as f64
        })?;
        let up = pass as usize * pedal.length + span.at + span.steps;
        Some(up.min(self.steps).saturating_sub(from))
    }

    /// The notes of the chord sounding on a step, as a set of pitch
    /// classes: bit `n` for the note `n` semitones above C. `0` when the
    /// section writes no chord there.
    pub(crate) fn chord_notes(&self, step: usize) -> u16 {
        let Some((notes, count)) = self
            .harmony
            .as_ref()
            .and_then(|harmony| chord_at(harmony, step))
        else {
            return 0;
        };
        notes[..count]
            .iter()
            .fold(0, |set, note| set | 1 << note.rem_euclid(12))
    }

    /// The chord the band is given on a step: the one sounding there, if
    /// the section wrote it as a degree of the key. `None` where the
    /// section writes no chord, a silence, or a chord spelled note by
    /// note, which the band does not follow: it then plays its own.
    pub(crate) fn written_at(&self, step: usize) -> Option<WrittenChord> {
        let harmony = self.harmony.as_ref()?;
        let at = step % harmony.length;
        let mut place = 0;
        for mark in &harmony.marks {
            let What::Chord {
                degree: Some(degree),
                ..
            } = mark.what
            else {
                continue;
            };
            if mark.at <= at && at < mark.at + mark.steps {
                return Some(WrittenChord {
                    degree,
                    place,
                    // The band is told on the sixteenths: where the
                    // section is counted finer, a chord has begun if it
                    // did since the sixteenth before.
                    begins: at - mark.at < self.fine,
                });
            }
            place += 1;
        }
        None
    }
}

/// The colour of a section's wind, chosen once for the piece.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum WindProfile {
    #[default]
    Classic,
    Breeze,
    Gusts,
    Whistle,
}

/// A note a line of a piece holds, set alone to be measured; see
/// [`Piece::held`].
#[derive(Debug, Clone)]
pub struct Held {
    /// The line that holds it: `lead`, `bass`, `sequence`…
    pub line: &'static str,
    /// How long the note sounds, in seconds.
    pub seconds: f64,
    /// When it starts in `piece`, in seconds.
    pub starts: f64,
    /// A piece that plays that note and nothing else.
    pub piece: Piece,
}

/// A chord that starts over a bass note it does not have; see
/// [`Piece::bass_off_chord`].
#[derive(Debug, Clone, PartialEq)]
pub struct OffChord {
    /// The section it is in.
    pub section: String,
    /// The bar the chord first starts in over that note, the first bar
    /// being 1.
    pub bar: usize,
    /// The bass note, as the notation writes it.
    pub bass: String,
    /// The chord, as the notation writes it.
    pub chord: String,
    /// How many times in the section that chord starts over that note.
    pub times: usize,
}

/// A note a take of a line adds, a semitone from a note another track
/// plays with it; see [`Piece::added_by_takes`].
#[derive(Debug, Clone, PartialEq)]
pub struct AddedNote {
    /// The section it is in.
    pub section: String,
    /// The bar the two notes first meet in, the first bar being 1.
    pub bar: usize,
    /// The line whose take adds the note: `lead`, `bass`…
    pub line: &'static str,
    /// The note added, as the notation writes it.
    pub note: String,
    /// The track it meets, `strings`, `bass`…, and the note of that
    /// track.
    pub against: (&'static str, String),
    /// Whether the note added is the upper of the two.
    pub above: bool,
    /// The longest the two sound together, in steps.
    pub steps: usize,
    /// The same in seconds, at the section's tempo.
    pub seconds: f64,
    /// In how many versions of the line the two meet, and how many
    /// versions a pass picks among.
    pub takes: (usize, usize),
}

/// A track that comes round again in its section, in one of the two ways
/// worth hearing; see [`Piece::comes_round`].
#[derive(Debug, Clone, PartialEq)]
pub struct ComesRound {
    /// The section it is in.
    pub section: String,
    /// The track: `kick`, `lead`, `strings`…
    pub track: &'static str,
    /// How long the track is, in bars.
    pub bars: f64,
    /// How long its section is, in bars.
    pub of: usize,
    /// The bar it comes round on, the first bar being 1: for a track cut
    /// short, the bar its last pass starts in.
    pub bar: usize,
    /// How many notes, chords or strokes it starts from there to the end
    /// of the section.
    pub plays: usize,
    /// Which of the two it is.
    pub how: Round,
}

/// How a track comes round; see [`Piece::comes_round`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Round {
    /// Its length does not divide its section's: its last pass is cut
    /// short, after this many bars of it.
    Cut { bars: f64 },
    /// It comes round once every other track of the section has started
    /// its last note, and plays.
    Alone,
}

/// Where the last thing a piece writes starts, when it is played through;
/// see [`Piece::ending`].
#[derive(Debug, Clone, PartialEq)]
pub struct Ending {
    /// When it starts, in seconds from the start of the piece.
    pub starts: f64,
    /// How long the piece lasts, played through as asked, in seconds.
    pub lasts: f64,
    /// The section it is in.
    pub section: String,
    /// The bar of the section it starts in, the first bar being 1.
    pub bar: usize,
    /// The track that plays it: `lead`, `strings`, `kick`…
    pub track: &'static str,
}

/// A section as it is played, when a piece is played through; see
/// [`Piece::played`].
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    /// The section's name.
    pub section: String,
    /// When it starts, in seconds from the start of the piece.
    pub starts: f64,
    /// How long it lasts, in seconds.
    pub seconds: f64,
    /// The sounds that start something written in it, by the names a
    /// listener asks for them with: `strings`, `pad`, `sequence`,
    /// `bass`, `lead`, `drums`…
    pub plays: Vec<&'static str>,
}

/// The track that starts something on an event, as a piece names it: a
/// note of a line or of the arpeggiator, a chord of the strings or of
/// the pad, a drum stroke. `None` for what starts nothing.
fn started(event: &Event) -> Option<&'static str> {
    match *event {
        Event::Note { layer, .. } => Some(layer.name()),
        Event::Stack { count, .. } if count > 0 => Some("pad"),
        Event::Chord { count, .. } if count > 0 => Some("strings"),
        Event::Drum { drum, .. } => Some(drum_name(drum)),
        _ => None,
    }
}

/// The names of the twelve notes, each black key with the sharp or the
/// flat the shipped pieces write it with.
const NOTE_NAMES: [&str; 12] = [
    "c", "c#", "d", "eb", "e", "f", "f#", "g", "g#", "a", "bb", "b",
];

/// A note as the notation writes it: `69` is `a4`.
pub(crate) fn note_name(note: i32) -> String {
    let class = NOTE_NAMES[note.rem_euclid(12) as usize];
    format!("{class}{}", note.div_euclid(12) - 1)
}

/// A chord as the notation writes it: its notes between brackets.
fn chord_name(notes: &[i32]) -> String {
    let names: Vec<String> = notes.iter().map(|note| note_name(*note)).collect();
    format!("[{}]", names.join(" "))
}

/// A note a take adds, sounding with a note of another track: the version
/// of the line it is in, how many steps the two last together, and the
/// step they start on.
struct Meeting {
    version: usize,
    steps: usize,
    start: usize,
}

/// What a track sounds for a while: a note, or the notes of a chord, from
/// one step of its section to another.
struct Sounded {
    /// The track, as a piece names it.
    track: &'static str,
    start: usize,
    /// The step it ends before.
    end: usize,
    notes: [i32; CHORD],
    count: usize,
}

impl Sounded {
    fn notes(&self) -> &[i32] {
        &self.notes[..self.count]
    }
}

/// What a track sounds through a section of `steps` steps: each of its
/// marks, as often as the track comes round, as the playhead plays them.
/// A note and a chord of the pad sound for their written length; the
/// strings hold a chord until the next mark of their track. Drums and
/// the ranks of an arpeggiator's motif are left out.
fn sounded(track: &Track, steps: usize) -> Vec<Sounded> {
    let mut found = Vec::new();
    if track.length == 0 || track.marks.is_empty() {
        return found;
    }
    for round in (0..steps).step_by(track.length) {
        for (index, mark) in track.marks.iter().enumerate() {
            let start = round + mark.at;
            if start >= steps {
                break;
            }
            let (name, notes, count, end) = match mark.what {
                What::Note { layer, note, .. } => {
                    let mut notes = [0; CHORD];
                    notes[0] = note;
                    (layer.name(), notes, 1, start + mark.steps)
                }
                What::Stack { notes, count } => ("pad", notes, count, start + mark.steps),
                What::Chord { notes, count, .. } => {
                    let next = track
                        .marks
                        .get(index + 1)
                        .map_or(track.length + track.marks[0].at, |next| next.at);
                    ("strings", notes, count, round + next)
                }
                What::Drum { .. } | What::Rank { .. } | What::Pedal | What::Again => continue,
            };
            if count > 0 {
                found.push(Sounded {
                    track: name,
                    start,
                    end: end.min(steps),
                    notes,
                    count,
                });
            }
        }
    }
    found
}

/// A drum's track, as a piece names it.
fn drum_name(drum: Drum) -> &'static str {
    match drum {
        Drum::Kick => "kick",
        Drum::Snare => "snare",
        Drum::Hat | Drum::HatPedal => "hat",
        Drum::Clap => "clap",
        Drum::Open => "open",
        Drum::Crash => "crash",
    }
}

/// The track as a piece names it, from what it plays: `None` for a track
/// of silence, and for the ranks of an arpeggiator's motif.
fn track_name(track: &Track) -> Option<&'static str> {
    track.marks.iter().find_map(|mark| match mark.what {
        What::Note { layer, .. } => Some(layer.name()),
        What::Stack { count, .. } if count > 0 => Some("pad"),
        What::Chord { count, .. } if count > 0 => Some("strings"),
        What::Drum { drum } => Some(drum_name(drum)),
        _ => None,
    })
}

/// The steps a track starts something on through a section of `steps`
/// steps, as often as it comes round: each note, each chord of the
/// strings or of the pad, each drum stroke. A silence starts nothing.
fn starts(track: &Track, steps: usize) -> Vec<usize> {
    let mut found = Vec::new();
    if track.length == 0 {
        return found;
    }
    for round in (0..steps).step_by(track.length) {
        for mark in &track.marks {
            let sounds = match mark.what {
                What::Note { .. } | What::Drum { .. } => true,
                What::Stack { count, .. } | What::Chord { count, .. } => count > 0,
                What::Rank { .. } | What::Pedal | What::Again => false,
            };
            if sounds && round + mark.at < steps {
                found.push(round + mark.at);
            }
        }
    }
    found
}

/// A written piece of music. Build one with [`Piece::parse`].
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub(crate) title: String,
    pub(crate) wind_profile: WindProfile,
    pub(crate) sections: Vec<Section>,
    /// The order the sections are played in.
    pub(crate) order: Vec<Slot>,
    /// The place in `order` played after the last one: the piece never
    /// ends.
    pub(crate) loop_from: usize,
    /// Whether the piece comes round after its last section, as every
    /// piece does unless it says `repeat no`: it then ends there.
    pub(crate) repeats: bool,
    pub(crate) sounds: Sounds,
    /// Its generated parts and its drone, whose notes are not written but
    /// cast when the piece starts. A piece with these and no sections is a
    /// generated piece; with sections, its loops play beside what is
    /// written.
    pub(crate) score: Option<Score>,
    /// The rules of its groove, for a piece with the lofi style's band,
    /// whose notes are worked out as it plays. With no sections the band
    /// plays alone; with sections, each says which players it wants.
    pub(crate) rules: Option<Rules>,
    /// How late every second sixteenth falls, as a share of a step, if
    /// the piece says: what is written then swings, and the band with it.
    pub(crate) swing: Option<f64>,
    /// The key the piece is in, if it says: the root's pitch class and the
    /// conductor's mode. The harmony then stays there.
    pub(crate) key: Option<(i32, Scale)>,
    /// How each track sits against the grid; see [`Sits`].
    pub(crate) sits: [Sits; Sits::TRACKS],
    /// Where each of the twelve notes sits: the keyboard's equal steps
    /// unless the piece names a tuning.
    pub(crate) tuning: Tuning,
    /// How loud the piece is as a whole, beside others: `1` as it is.
    pub(crate) level: f32,
    /// How many decibels of a peak are flattened rather than answered by
    /// turning the whole mix down: `0`, none, unless the piece says so.
    pub(crate) clip: f32,
    /// How much of the reverberation's tail climbs an octave and goes
    /// round again, from `0` to `1`: the shimmer.
    pub(crate) shimmer: f32,
    /// How much of the room's first echoes is heard, those of the walls
    /// nearest the sound, from `0`, none, to `2`.
    pub(crate) walls: f32,
    /// Whether the piece asks for the even room, which gives back every
    /// held note alike, in place of the usual one.
    pub(crate) even_room: bool,
    /// How much of the dip the engine cuts in the low middle of the mix
    /// the piece keeps, from `0`, none, to `1`, all of it; `None` where
    /// it says nothing, and the engine then decides by what plays.
    pub(crate) dip: Option<f32>,
    /// How much of the bed of air is laid under the piece, from `0`, none,
    /// to `1`, the engine's usual. Soft, dark instruments leave the top of
    /// the sound empty, and the air is then heard alone there, as hiss.
    pub(crate) air: f32,
    /// How many seconds the piece takes to rise from silence as it
    /// starts; `None` where it says nothing, and the engine's usual
    /// then holds. `0` is a piece that starts at once.
    pub(crate) rise: Option<f32>,
}

impl Piece {
    /// Places the breaths of the piece's voices: on each line, of the
    /// five or of the piece's own, whose sound is a `voice` wave with an
    /// `inhale`, one before every phrase, in every section and every
    /// version of its track.
    /// A piece with no such sound is left as it is. The tempo is the
    /// section's: where it moves, a breath is placed as if it did not.
    pub(crate) fn breathe(&mut self) {
        let sounds = self.sounds;
        for section in &mut self.sections {
            section.breaths.clear();
            let step = 15.0 / section.tempo / section.fine as f64;
            for layer in Layer::EVERY {
                let patch = sounds.patch(layer);
                if !sounds.has(layer) || patch.wave != Wave::Voice || patch.inhale <= 0.0 {
                    continue;
                }
                for (place, line) in section.tracks.iter().enumerate() {
                    for (version, track) in line.versions.iter().enumerate() {
                        let mut found = Vec::new();
                        Breath::before(layer, track, step, |at, late| found.push((at, late)));
                        section
                            .breaths
                            .extend(found.into_iter().map(|(at, late)| Breath {
                                layer,
                                track: place,
                                version,
                                at,
                                late,
                            }));
                    }
                }
            }
        }
    }

    /// Whether the piece ends after its last section, having said
    /// `repeat no`, where every other piece comes round for ever. It then
    /// lasts what [`Piece::pass_seconds`] says of one pass.
    pub fn ends(&self) -> bool {
        !self.repeats
    }

    /// How long the piece lasts when it is played through `passes` times:
    /// its sections in order once, and what comes after its loop point
    /// each time after that. `None` for a piece with no sections, which
    /// has no end to reach. Where the order offers a choice of sections,
    /// the first is counted.
    pub fn pass_seconds(&self, passes: u32) -> Option<f64> {
        let seconds = |slot: &Slot| self.sections[slot.choices[0]].seconds();
        if self.order.is_empty() || passes == 0 {
            return None;
        }
        let whole: f64 = self.order.iter().map(seconds).sum();
        let round: f64 = self.order[self.loop_from..].iter().map(seconds).sum();
        Some(whole + f64::from(passes - 1) * round)
    }

    /// The piece's title, empty if it gave none.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The longest note each line of the piece holds, for the lines that
    /// hold one of `least` seconds or more, each set alone in a piece of
    /// its own: the piece's sounds, its tuning and the echo of the
    /// section the note is in, and nothing else playing. It is how a tool
    /// hears what one held note of a line does, which no listening to the
    /// whole piece can say; see [`crate::levels::comes_back`].
    pub fn held(&self, least: f64) -> Vec<Held> {
        const LINES: [(Layer, &str); 5] = [
            (Layer::Sequence, "sequence"),
            (Layer::Bass, "bass"),
            (Layer::Lead, "lead"),
            (Layer::Sequence2, "sequence2"),
            (Layer::Lead2, "lead2"),
        ];
        let mut found = Vec::new();
        for (line, name) in LINES {
            // The longest note of the line, with the section it is in.
            let longest = self
                .sections
                .iter()
                .flat_map(|section| {
                    section
                        .tracks
                        .iter()
                        .flat_map(|track| &track.versions)
                        .flat_map(|version| &version.marks)
                        .filter_map(move |mark| match mark.what {
                            What::Note { layer, note, .. } if layer == line => {
                                // In the steps its section is counted in.
                                let seconds = section.gliding(mark.at, mark.steps).unwrap_or(
                                    mark.steps as f64 * 15.0 / section.tempo / section.fine as f64,
                                );
                                Some((seconds, section, *mark, note))
                            }
                            _ => None,
                        })
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((seconds, section, mark, _)) = longest else {
                continue;
            };
            if seconds < least {
                continue;
            }
            // Time for the engine to come in before the note, and for the
            // note to die after it, counted as its section is and made
            // up to a whole number of sixteenth notes.
            // Where the section's tempo moves, the note is set at the
            // tempo it starts in.
            let fine = section.fine;
            let tempo = section.tempo_at(mark.at);
            let step = 15.0 / tempo / fine as f64;
            let (before, after) = ((6.0 / step).ceil() as usize, (3.0 / step).ceil() as usize);
            let steps = (before + mark.steps + after).next_multiple_of(fine);
            let mut piece = self.clone();
            piece.sections = vec![Section {
                name: name.to_string(),
                steps,
                fine,
                tempo,
                wind: 0.0,
                echo: section.echo,
                tracks: vec![Line {
                    versions: vec![Track {
                        marks: vec![Mark { at: before, ..mark }],
                        length: steps,
                    }],
                    takes: 1,
                }],
                curves: Vec::new(),
                arp: None,
                harmony: None,
                pedal: None,
                again: None,
                breaths: Vec::new(),
                parts: Vec::new(),
                drone: 0.0,
                band: [0.0; PLAYERS],
                key: None,
                atmosphere: None,
                intensity: None,
                density: None,
            }];
            piece.order = vec![Slot { choices: vec![0] }];
            piece.loop_from = 0;
            piece.repeats = true;
            piece.score = None;
            piece.rules = None;
            piece.swing = None;
            piece.sits = [Sits::default(); Sits::TRACKS];
            piece.air = 0.0;
            found.push(Held {
                line: name,
                seconds: seconds
                    * held(
                        self.sounds.like(line),
                        self.sounds.patch(line).length,
                        self.sounds.recorded(line),
                    ),
                starts: before as f64 * step,
                piece,
            });
        }
        found
    }

    /// Where a chord starts over a bass note it does not have, and how
    /// many chord starts with a bass under them were looked at. The
    /// chords are the section's harmony, its `chords` track or else its
    /// strings; the bass is every version of it the piece writes, the
    /// takes of a varied bass left out. Only the step a chord starts on is
    /// looked at, not where the bass walks after it.
    ///
    /// It is something to listen for and not a fault: a bass under a
    /// chord that lacks it is how another chord is written, F under A
    /// minor being F major seventh. It is also what a chord changed and a
    /// bass forgotten look like.
    pub fn bass_off_chord(&self) -> (Vec<OffChord>, usize) {
        let mut found: Vec<OffChord> = Vec::new();
        let mut starts = 0;
        for section in &self.sections {
            let Some(harmony) = &section.harmony else {
                continue;
            };
            let chords = sounded(harmony, section.steps);
            let written = section
                .tracks
                .iter()
                .flat_map(|line| line.versions.iter().step_by(line.takes.max(1)));
            for version in written {
                let is_bass = |mark: &Mark| {
                    matches!(
                        mark.what,
                        What::Note {
                            layer: Layer::Bass,
                            ..
                        }
                    )
                };
                if !version.marks.iter().any(is_bass) {
                    continue;
                }
                let bass = sounded(version, section.steps);
                for chord in &chords {
                    let under = bass
                        .iter()
                        .find(|note| note.start <= chord.start && chord.start < note.end);
                    let Some(under) = under else {
                        continue;
                    };
                    starts += 1;
                    let note = under.notes[0];
                    if chord
                        .notes()
                        .iter()
                        .any(|of| (of - note).rem_euclid(12) == 0)
                    {
                        continue;
                    }
                    let (bass, chord_written) = (note_name(note), chord_name(chord.notes()));
                    // A section may be counted finer than a sixteenth.
                    let bar = chord.start / (BAR * section.fine) + 1;
                    let same = found.iter_mut().find(|off| {
                        off.section == section.name
                            && off.bass == bass
                            && off.chord == chord_written
                    });
                    match same {
                        Some(off) => {
                            off.times += 1;
                            off.bar = off.bar.min(bar);
                        }
                        None => found.push(OffChord {
                            section: section.name.clone(),
                            bar,
                            bass,
                            chord: chord_written,
                            times: 1,
                        }),
                    }
                }
            }
        }
        (found, starts)
    }

    /// The notes the takes of a varied line add a semitone from a note
    /// another track plays, where the two sound together for `least`
    /// steps or more. A semitone is the upper note a minor second or a
    /// minor ninth above the lower, whatever the octaves between them;
    /// the same two the other way up are a major seventh, which is not
    /// looked for.
    ///
    /// A take is the engine's: it slips passing notes of the piece's key
    /// between the written ones, and no one wrote them. So only what a
    /// take has and the version it is a take of has not is looked at, a
    /// note the take only says twice being the written one; and it is
    /// set against what the other tracks play as first written. The
    /// arpeggiator, the loops and the band are not read: their notes are
    /// worked out from the chords and the key.
    ///
    /// It is something to listen for. A take is one pass among several:
    /// what it adds is not heard by playing the piece once.
    pub fn added_by_takes(&self, least: usize) -> Vec<AddedNote> {
        let least = least.max(1);
        let mut found = Vec::new();
        for section in &self.sections {
            // What is asked and what is told are in sixteenth notes; the
            // section may be counted finer.
            let fine = section.fine;
            let first: Vec<Vec<Sounded>> = section
                .tracks
                .iter()
                .map(|line| sounded(&line.versions[0], section.steps))
                .collect();
            let from = found.len();
            for (index, line) in section.tracks.iter().enumerate() {
                if line.takes < 2 {
                    continue;
                }
                // For each pair, the note added and the note it meets on
                // which track: every meeting long enough.
                let mut met: BTreeMap<(i32, &'static str, i32), Vec<Meeting>> = BTreeMap::new();
                let mut name = "";
                for (number, take) in line.versions.iter().enumerate() {
                    if number % line.takes == 0 {
                        continue;
                    }
                    let written =
                        sounded(&line.versions[number - number % line.takes], section.steps);
                    for added in sounded(take, section.steps) {
                        name = added.track;
                        let is_written = written.iter().any(|note| {
                            note.notes() == added.notes()
                                && note.start < added.end
                                && added.start < note.end
                        });
                        if is_written {
                            continue;
                        }
                        let others = first
                            .iter()
                            .enumerate()
                            .filter(|(other, _)| *other != index)
                            .flat_map(|(_, sounds)| sounds);
                        for other in others {
                            let start = added.start.max(other.start);
                            let end = added.end.min(other.end);
                            if end < start + least * fine {
                                continue;
                            }
                            let note = added.notes[0];
                            for of in other.notes() {
                                let (low, high) = (note.min(*of), note.max(*of));
                                if (high - low).rem_euclid(12) == 1 {
                                    met.entry((note, other.track, *of)).or_default().push(
                                        Meeting {
                                            version: number,
                                            steps: end - start,
                                            start,
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
                for ((note, track, of), meetings) in met {
                    let steps = meetings.iter().map(|met| met.steps).max().unwrap_or(0);
                    let start = meetings.iter().map(|met| met.start).min().unwrap_or(0);
                    let mut versions: Vec<usize> = meetings.iter().map(|met| met.version).collect();
                    versions.sort_unstable();
                    versions.dedup();
                    found.push(AddedNote {
                        section: section.name.clone(),
                        bar: start / (BAR * fine) + 1,
                        line: name,
                        note: note_name(note),
                        against: (track, note_name(of)),
                        above: note > of,
                        steps: steps / fine,
                        seconds: section
                            .gliding(start, steps)
                            .unwrap_or((steps / fine) as f64 * 15.0 / section.tempo),
                        takes: (versions.len(), line.versions.len()),
                    });
                }
            }
            found[from..].sort_by_key(|added| added.bar);
        }
        found
    }

    /// The tracks that come round again in a way worth hearing. A track
    /// shorter than its section starts again until the section ends,
    /// which is how a pattern of one bar is written; two of the ways it
    /// does are said here.
    ///
    /// One is a track whose length does not divide its section's: its
    /// last pass is cut short. The other is a track that comes round once
    /// every other track of its section has started its last note, chord
    /// or stroke, and plays: from there on nothing new is heard but what
    /// it says again. The other tracks are counted in every version they
    /// may be played in, and the arpeggiator with them; a section with
    /// one track only is passed over, having nothing to fall silent. What
    /// is cast and not written, the loops, the band and the drone, is not
    /// read, and neither is the arpeggiator's motif, which is written to
    /// come round.
    ///
    /// Both are places to listen. A hat of one bar that goes on through
    /// the last bar of its section is written to; a grid written four
    /// bars long in a section of eight, whose strokes are heard a second
    /// time under a last chord as it dies, is a slip. What tells them
    /// apart is how long the track is beside its section, which is said.
    pub fn comes_round(&self) -> Vec<ComesRound> {
        let mut found = Vec::new();
        for section in &self.sections {
            let (steps, bar) = (section.steps, BAR * section.fine);
            // The step each line starts its last note on, whatever
            // version of it is picked.
            let mut last: Vec<Option<usize>> = section
                .tracks
                .iter()
                .map(|line| {
                    line.versions
                        .iter()
                        .flat_map(|version| starts(version, steps))
                        .max()
                })
                .collect();
            // The arpeggiator plays a note of its motif wherever a chord
            // sounds under it.
            last.push(section.arp.as_ref().and_then(|arp| {
                (0..steps).rev().find(|step| {
                    arp.chord_at(*step).is_some()
                        && arp.motif.versions.iter().any(|motif| {
                            let at = step % motif.length;
                            motif.marks.iter().any(|mark| mark.at == at)
                        })
                })
            }));
            for (index, line) in section.tracks.iter().enumerate() {
                let others = last
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != index)
                    .filter_map(|(_, start)| *start)
                    .max();
                let mut said = [false; 2];
                for version in line.versions.iter().step_by(line.takes.max(1)) {
                    let Some(track) = track_name(version) else {
                        continue;
                    };
                    let length = version.length;
                    if length >= steps {
                        continue;
                    }
                    let own = starts(version, steps);
                    let from = |step: usize| ComesRound {
                        section: section.name.clone(),
                        track,
                        bars: length as f64 / bar as f64,
                        of: steps / bar,
                        bar: step / bar + 1,
                        plays: own.iter().filter(|start| **start >= step).count(),
                        how: Round::Alone,
                    };
                    let left = steps % length;
                    if left > 0 && !said[0] {
                        said[0] = true;
                        found.push(ComesRound {
                            how: Round::Cut {
                                bars: left as f64 / bar as f64,
                            },
                            ..from(steps - left)
                        });
                    }
                    // The first pass of it that starts after the others
                    // have nothing left to start, and plays.
                    let alone = others.and_then(|others| {
                        (length..steps)
                            .step_by(length)
                            .filter(|pass| *pass > others)
                            .find(|pass| own.iter().any(|start| start >= pass))
                    });
                    if let (Some(pass), false) = (alone, said[1]) {
                        said[1] = true;
                        found.push(from(pass));
                    }
                }
            }
        }
        found
    }

    /// Where the last thing the piece writes starts, when an engine cast
    /// from `seed` plays it through `passes` times: the last note of a
    /// line or of the arpeggiator, chord of the strings or of the pad, or
    /// drum stroke. It is what a tool measures the end of a piece from:
    /// past it nothing written is struck, and what is heard is what was
    /// sounding, dying away. `None` for a piece with no sections, which
    /// has no end, and for one that writes no note.
    ///
    /// The seed picks the sections and the versions as it does when the
    /// piece is played, so this is the last note of that render. A note
    /// is counted from the step it is written on: a swing, or a track
    /// that drags, makes it later by less than a step. What is cast and
    /// not written, the loops, the band and the drone, is not read.
    pub fn ending(&self, passes: u32, seed: u64) -> Option<Ending> {
        let mut found = None;
        let lasts = self.through(passes, seed, |at, _, playhead, events| {
            let track = events.iter().filter_map(started).last();
            if let Some(track) = track {
                let (section, step) = playhead.sounding();
                let section = &self.sections[section];
                found = Some((at, section.name.clone(), step, section.fine, track));
            }
        })?;
        let (starts, section, step, fine, track) = found?;
        Some(Ending {
            starts,
            lasts,
            section,
            bar: step / (BAR * fine) + 1,
            track,
        })
    }

    /// The sections an engine cast from `seed` plays, in the order it
    /// plays them, when the piece is played through `passes` times: when
    /// each starts, how long it lasts, and which sounds start something
    /// written in it. It is how a tool cuts a render into the sections
    /// of the piece, to say how loud each line is in each. Empty for a
    /// piece with no sections.
    ///
    /// The seed picks the sections as it does when the piece is played,
    /// and each step is as long as the tempo makes it there, so a section
    /// whose tempo moves starts and ends where it is heard to. What is
    /// cast and not written, the loops, the band and the drone, is not
    /// read: such a sound may play in a section that does not name it
    /// here.
    pub fn played(&self, passes: u32, seed: u64) -> Vec<Passage> {
        let mut found: Vec<Passage> = Vec::new();
        self.through(passes, seed, |at, step, playhead, events| {
            let (section, place) = playhead.sounding();
            if place == 0 || found.is_empty() {
                found.push(Passage {
                    section: self.sections[section].name.clone(),
                    starts: at,
                    seconds: 0.0,
                    plays: Vec::new(),
                });
            }
            let playing = found.last_mut().expect("a section");
            playing.seconds += step;
            // The drums are one sound, whatever is struck.
            let sounds = events.iter().filter_map(|event| match event {
                Event::Drum { .. } => Some("drums"),
                event => started(event),
            });
            for sound in sounds {
                if !playing.plays.contains(&sound) {
                    playing.plays.push(sound);
                }
            }
        });
        found
    }

    /// Plays the piece through `passes` times as an engine cast from
    /// `seed` does, without a sound: `each` is given, for every step, the
    /// second it starts on, how long it lasts, the playhead that has
    /// just played it and what is written on it. Says how long the piece
    /// lasts, or `None` for a piece with no sections, which is not
    /// played.
    fn through(
        &self,
        passes: u32,
        seed: u64,
        mut each: impl FnMut(f64, f64, &Playhead, &Events<Event>),
    ) -> Option<f64> {
        let lasts = self.pass_seconds(passes)?;
        let mut playhead = Playhead::cast_from(seed);
        playhead.begin(self);
        let mut events = Events::new();
        let mut at = 0.0;
        // Half a step short of the end, so that a sum of steps a hair
        // under it does not play the first step of the next pass.
        while at + 0.5 * playhead.step_seconds(self) < lasts {
            let step = playhead.step_seconds(self);
            playhead.advance(self, &mut events);
            each(at, step, &playhead, &events);
            at += step;
        }
        Some(lasts)
    }

    /// Whether the piece is generated: made of parts whose loops are cast
    /// from the seed, or of a groove, rather than of sections written note
    /// by note.
    pub fn is_generated(&self) -> bool {
        self.sections.is_empty()
    }

    /// Whether the piece is a groove: the lofi style's band, playing by
    /// the rules the piece gives.
    pub fn is_groove(&self) -> bool {
        self.rules.is_some()
    }

    /// Whether this piece can take the place of `playing` without its
    /// loops being cast again: they are cast once, when a piece starts, so
    /// a change to the parts, the drone or the key is only heard by
    /// playing the piece again.
    pub fn keeps_loops_of(&self, playing: &Piece) -> bool {
        self.score == playing.score
            && self.key == playing.key
            && self.rules == playing.rules
            // A line's player is made once too, with the engine: what
            // plays it, and for a line of the piece's own, that it is
            // there and which synthesiser it is like.
            && Layer::EVERY.iter().all(|layer| {
                self.sounds.patch(*layer).played == playing.sounds.patch(*layer).played
                    && self.sounds.name(*layer) == playing.sounds.name(*layer)
                    && self.sounds.like(*layer) == playing.sounds.like(*layer)
            })
    }

    /// The generated parts of the piece: name and number of loops. Empty
    /// for a piece that is all written.
    pub fn parts(&self) -> Vec<(&str, usize)> {
        self.score
            .iter()
            .flat_map(|score| &score.parts)
            .map(|part| (part.name.as_str(), part.loops))
            .collect()
    }

    /// Whether preparing this piece may need an SF2. A recording named by
    /// a line is not a SoundFont program and must be provided separately.
    pub fn requests_soundfont(&self) -> bool {
        let sampled = |instrument| matches!(instrument, Instrument::Sampled(_));
        self.score
            .iter()
            .flat_map(|score| &score.parts)
            .any(|part| sampled(part.instrument))
            || Layer::EVERY.into_iter().any(|layer| {
                self.sounds.has(layer)
                    && self
                        .sounds
                        .patch(layer)
                        .played
                        .is_some_and(|played| sampled(played.instrument))
            })
            || self
                .sounds
                .strings_played
                .is_some_and(|played| sampled(played.instrument))
            || Drum::NAMED
                .into_iter()
                .any(|(_, drum)| self.sounds.sampled_kit_of(drum).is_some())
    }

    /// Who plays each generated part, in words: its name, the instrument
    /// it asks for as the piece writes it, and the instrument that plays
    /// it with this bank, or without one, at that sample rate. The two
    /// differ when a sampled instrument has to be stood in for. The
    /// written lines that name an instrument follow, each under the name
    /// of its line; one that names a recording the bank was not given is
    /// played by « nothing ».
    pub fn players(
        &self,
        bank: Option<&SoundBank>,
        sample_rate: u32,
    ) -> Vec<(&str, String, String)> {
        self.score
            .iter()
            .flat_map(|score| &score.parts)
            .map(|part| {
                let playing = crate::soundfont::played_by(
                    part.instrument,
                    part.stand_in,
                    bank,
                    f64::from(sample_rate),
                );
                (part.name.as_str(), part.instrument.name(), playing.name())
            })
            // Then the written lines that name an instrument.
            .chain(Layer::EVERY.into_iter().filter_map(|layer| {
                let played = self
                    .sounds
                    .patch(layer)
                    .played
                    .filter(|_| self.sounds.has(layer))?;
                let playing = match played.instrument {
                    Instrument::Recording(label)
                        if !bank.is_some_and(|bank| bank.recorded(label).is_some()) =>
                    {
                        "nothing".to_string()
                    }
                    _ => crate::soundfont::line_played_by(played, bank, f64::from(sample_rate))
                        .map_or_else(|| "its synthesiser".to_string(), Instrument::name),
                };
                Some((self.sounds.name(layer), played.instrument.name(), playing))
            }))
            // And the strings, if an instrument is to play their chords.
            .chain(self.sounds.strings_played.map(|played| {
                let playing =
                    crate::soundfont::line_played_by(played, bank, f64::from(sample_rate))
                        .map_or_else(|| "the string machine".to_string(), Instrument::name);
                ("strings", played.instrument.name(), playing)
            }))
            // And the drums, then each drum given a kit of its own,
            // where a kit read from a bank is asked for.
            .chain(
                std::iter::once(("drums", self.sounds.drums_kit, self.sounds.drums_sampled))
                    .chain(Drum::NAMED.into_iter().filter_map(|(track, drum)| {
                        let place = drum.place();
                        let kit = self.sounds.drum_kits[place]?;
                        Some((track, kit, self.sounds.drum_sampled[place]))
                    }))
                    .filter_map(|(name, stand_in, sampled)| {
                        let sampled = sampled?;
                        let asked = format!("sampled {}", crate::soundfont::kit_name(sampled));
                        let playing = if crate::soundfont::kit_played(
                            sampled,
                            bank,
                            f64::from(sample_rate),
                        ) {
                            asked.clone()
                        } else {
                            stand_in.name().to_string()
                        };
                        Some((name, asked, playing))
                    }),
            )
            .collect()
    }

    /// How far into its recording a note of a line starts, on a step of
    /// a section: what the line's sound block says, or the section's
    /// curve for it, which a note takes as it starts. A setting that
    /// followed the curve as the others do would be a moment behind,
    /// and the first note of a pass would start where the last pass
    /// left off.
    pub(crate) fn starts_from(&self, section: usize, step: usize, layer: Layer) -> f32 {
        let said = self.sounds.patch(layer).from;
        let Some(section) = self.sections.get(section) else {
            return said;
        };
        let aim = Aim::Sound(layer.machine(), Setting::From);
        let progress = step as f64 / section.steps as f64;
        section
            .curves
            .iter()
            .find(|curve| curve.aim == aim)
            .map_or(said, |curve| curve.at(progress))
    }

    /// The recordings from outside the piece asks for: the line that
    /// plays each, and the name it calls it by. Whoever plays the piece
    /// gives each its file; see [`SoundBank::recording`].
    pub fn recordings(&self) -> Vec<(&str, String)> {
        Layer::EVERY
            .into_iter()
            .filter(|layer| self.sounds.has(*layer))
            .filter_map(|layer| match self.sounds.patch(layer).played?.instrument {
                Instrument::Recording(label) => {
                    Some((self.sounds.name(layer), label.as_str().to_string()))
                }
                _ => None,
            })
            .collect()
    }

    /// The recorded voices the piece asks for: the line each shapes, and
    /// the name the piece calls it by. Whoever plays the piece gives each
    /// its file, as it does a recording a line plays; a line whose voice
    /// is not given sounds as it is written.
    pub fn voices(&self) -> Vec<(&str, String)> {
        Layer::EVERY
            .into_iter()
            .filter(|layer| self.sounds.has(*layer))
            .filter_map(|layer| {
                let label = self.sounds.patch(layer).spoken?;
                Some((self.sounds.name(layer), label.as_str().to_string()))
            })
            .collect()
    }

    /// The tracks a section of the piece writes something on, each by
    /// the name the piece gives it, with `arp` for an arpeggiator and
    /// `wind` for a wind that blows. A name may come more than once.
    pub(crate) fn written(&self) -> Vec<&'static str> {
        let mut found = Vec::new();
        for section in &self.sections {
            let tracks = section.tracks.iter().flat_map(|line| &line.versions);
            found.extend(tracks.filter_map(track_name));
            if section.arp.is_some() {
                found.push("arp");
            }
            let moved = section.curves.iter().any(|curve| {
                curve.aim == Aim::Wind && curve.points.iter().any(|point| *point > 0.0)
            });
            if section.wind > 0.0 || moved {
                found.push("wind");
            }
        }
        found
    }

    /// Its sections in order: name and length in seconds.
    pub fn sections(&self) -> Vec<(&str, f64)> {
        self.sections
            .iter()
            .map(|section| (section.name.as_str(), section.seconds()))
            .collect()
    }
}

/// Where the piece has got to.
pub(crate) struct Playhead {
    /// The place in the piece's order, and the section picked for it.
    slot: usize,
    section: usize,
    step: usize,
    /// Whether a section has been picked for the first place yet.
    begun: bool,
    /// Which version of each track was picked for this pass of the
    /// section, and of the arpeggiator's motif.
    picked: [usize; LINES],
    picked_motif: usize,
    /// How the arpeggiator plays its motif this time round.
    turn: Turn,
    /// The section and step being sounded: the ones `advance` last played.
    sounding: (usize, usize),
    /// Whether the section's wind and echo are still to be announced:
    /// true at its start, and again when the piece changes under it.
    announce: bool,
    /// The chance in what is generated rather than written.
    rng: Rng,
    /// The feel of what is written: how late every second sixteenth
    /// falls, as a share of a step, and how many seconds every note is
    /// held back so that it lands with a band that plays behind the beat.
    feel: (f64, f64),
    /// The chance in where a loose track's notes fall: a stream of its
    /// own, so that a track made loose changes nothing else of the piece.
    loose: Rng,
    /// The chance in how hard an uneven track's notes are struck: its
    /// own stream again, so that an uneven track falls where it fell.
    touch: Rng,
    /// Whether the section being played is played again when it ends,
    /// rather than left for the next: what a listener asks for to work on
    /// one section.
    stays: bool,
    /// Whether the next step opens a section gone to from elsewhere: what
    /// the section left was holding is then let go first.
    arrived: bool,
    /// Whether a piece that ends has played its last step, and whether
    /// what it was holding has been let go since.
    over: bool,
    let_go: bool,
}

/// How much of its written length a note joined to the next sounds for:
/// a little over all of it, so that a line sings without gaps and a slide
/// has a note to start from.
const JOINED: f64 = 1.02;

/// How much of its written length a note sounds for. `said` is what the
/// line's `length` says, and `0` if it says nothing: the sequence and the
/// bass are then detached and the lead is joined to the next note. A
/// length of `1` joins any line as the lead is joined.
///
/// A line given a recording is cut where its note ends: all of the note
/// unless the line says less, and nothing over. What a joined note has
/// over its length would be the start of what follows in the recording,
/// heard under the next note.
fn held(like: Like, said: f32, recorded: bool) -> f64 {
    if recorded {
        return if said > 0.0 {
            f64::from(said.min(1.0))
        } else {
            1.0
        };
    }
    if said >= 1.0 {
        JOINED
    } else if said > 0.0 {
        f64::from(said)
    } else {
        match like {
            Like::Sequence => 0.75,
            Like::Bass => 0.9,
            Like::Lead | Like::Pad => JOINED,
        }
    }
}

impl Playhead {
    #[cfg(test)]
    pub(crate) fn new() -> Self {
        Self::seeded(0)
    }

    /// The playhead of a piece played from `seed`: its share of chance is
    /// a stream of its own, taken from the seed without drawing from the
    /// one that casts the rest of the piece. An engine reads its piece
    /// with this one, and so does whoever asks what that engine will play.
    pub(crate) fn cast_from(seed: u64) -> Self {
        Self::seeded(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// A playhead whose share of chance comes from `seed`.
    pub(crate) fn seeded(seed: u64) -> Self {
        Self {
            slot: 0,
            section: 0,
            step: 0,
            begun: false,
            picked: [0; LINES],
            picked_motif: 0,
            turn: Turn::Written,
            sounding: (0, 0),
            announce: true,
            rng: Rng::new(seed),
            feel: (0.0, 0.0),
            loose: Rng::new(seed ^ 0x100_5E0F_7EE1),
            touch: Rng::new(seed ^ 0x7_0C8E_D0FF),
            stays: false,
            arrived: false,
            over: false,
            let_go: false,
        }
    }

    /// Whether a piece that ends has played its last step: nothing more
    /// is written, and the playhead stays where it is.
    pub(crate) fn over(&self) -> bool {
        self.over
    }

    /// Picks the section for the first place of the piece. Call it once
    /// before anything else; `advance` does it otherwise, but then the
    /// first step's tempo is asked for before the pick.
    pub(crate) fn begin(&mut self, piece: &Piece) {
        if !self.begun {
            self.begun = true;
            self.enter(piece, 0);
        }
    }

    /// Moves to a place in the order and picks its section. Chance is
    /// only drawn on where there is a choice, so a piece that offers none
    /// plays the same whatever the seed.
    fn enter(&mut self, piece: &Piece, slot: usize) {
        self.slot = slot;
        let choices = &piece.order[slot].choices;
        let pick = if choices.len() > 1 {
            self.rng.below(choices.len())
        } else {
            0
        };
        self.section = choices[pick];
        self.step = 0;
    }

    /// Which section is sounding, and how far through it the music is,
    /// from `0` to `1`. `into_step` is how far through the current step,
    /// also from `0` to `1`: with it the answer moves smoothly rather
    /// than a step at a time.
    /// Sets the swing and the delay of what is written; see `feel`.
    pub(crate) fn set_feel(&mut self, swing: f64, delay: f64) {
        self.feel = (swing, delay);
    }

    pub(crate) fn next(&self) -> (usize, usize) {
        (self.section, self.step)
    }

    /// The section and the step being sounded.
    pub(crate) fn sounding(&self) -> (usize, usize) {
        self.sounding
    }

    /// Says whether the section being played is played again when it
    /// ends. Let go, the playhead finishes the pass it is in and moves on
    /// as the piece is ordered.
    pub(crate) fn stay(&mut self, stays: bool) {
        self.stays = stays;
    }

    /// Whether the playhead has been told to stay in its section.
    pub(crate) fn stays(&self) -> bool {
        self.stays
    }

    /// Goes to a section, by its place among the piece's sections: the
    /// next step played is its first, and from there the piece goes on in
    /// its order. Returns `false`, and stays where it is, if the piece has
    /// no such section.
    ///
    /// Where the order plays the section more than once, this is the
    /// first of those places.
    pub(crate) fn go_to(&mut self, piece: &Piece, section: usize) -> bool {
        if section >= piece.sections.len() {
            return false;
        }
        self.begun = true;
        // Every section of a piece has a place in its order: one that
        // had none is refused when the piece is read.
        let offers = |slot: &Slot| slot.choices.contains(&section);
        if let Some(slot) = piece.order.iter().position(offers) {
            self.slot = slot;
        }
        self.section = section;
        self.step = 0;
        self.arrived = true;
        // Gone back into a piece that had ended, it plays on to its end.
        self.over = false;
        self.let_go = false;
        true
    }

    pub(crate) fn place(&self, piece: &Piece, into_step: f64) -> (usize, f64) {
        let (section, step) = self.sounding;
        let steps = piece.sections[section].steps as f64;
        (section, ((step as f64 + into_step) / steps).min(1.0))
    }

    /// Finds its place again in a piece that has just replaced the one it
    /// was reading: the same section and step where they still exist, the
    /// start of the nearest thing otherwise. The section's wind and echo
    /// are announced again, since they may have changed.
    pub(crate) fn rebase(&mut self, piece: &Piece) {
        if self.slot >= piece.order.len() {
            self.slot = piece.loop_from;
            self.step = 0;
        }
        // The section may no longer be one this place offers.
        let choices = &piece.order[self.slot].choices;
        if !choices.contains(&self.section) {
            self.section = choices[0];
            self.step = 0;
        }
        self.step %= piece.sections[self.section].steps;
        self.announce = true;
        if self.sounding.0 >= piece.sections.len() {
            self.sounding = (self.section, self.step);
        }
        self.sounding.1 %= piece.sections[self.sounding.0].steps;
    }

    /// How long the step about to be played lasts: a sixteenth note, or
    /// the part of one its section is counted in.
    pub(crate) fn step_seconds(&self, piece: &Piece) -> f64 {
        let section = &piece.sections[self.section];
        15.0 / section.tempo_at(self.step) / section.fine as f64
    }

    /// Plays one step: fills `out` with what is written on it, then moves
    /// on, to the next section when this one is over and back to the loop
    /// point after the last. Allocates nothing.
    pub(crate) fn advance(&mut self, piece: &Piece, out: &mut Events<Event>) {
        out.clear();
        self.begin(piece);
        if self.over {
            // The piece has ended: a chord held until the next one is
            // let go, once, and nothing else is said.
            if !std::mem::replace(&mut self.let_go, true) {
                out.push(Event::Chord {
                    notes: [0; CHORD],
                    count: 0,
                    seconds: 0.0,
                });
            }
            return;
        }
        if self.arrived {
            // A chord is held until the next one: nothing in a section
            // gone to from elsewhere says when the one before should end.
            self.arrived = false;
            out.push(Event::Chord {
                notes: [0; CHORD],
                count: 0,
                seconds: 0.0,
            });
        }
        self.sounding = (self.section, self.step);
        let section = &piece.sections[self.section];
        // A sixteenth note, which is what a swing, a lateness and an echo
        // are counted in; and the step the section itself is counted in,
        // which is shorter where something written in it is.
        let length = 15.0 / section.tempo_at(self.step);
        let fine = section.fine;
        let step = length / fine as f64;
        // How long a note written for so many steps lasts from here: so
        // many times this step, unless the tempo moves under it.
        let now = self.step;
        let lasting = |steps: usize| section.gliding(now, steps).unwrap_or(steps as f64 * step);
        // What a line's `length` says on this step: its sound block, or
        // the section's curve for it, which a note takes as it starts.
        let progress = self.step as f64 / section.steps as f64;
        let said = |layer: Layer| {
            let aim = Aim::Sound(layer.machine(), Setting::Length);
            section
                .curves
                .iter()
                .find(|curve| curve.aim == aim)
                .map_or(piece.sounds.patch(layer).length, |curve| curve.at(progress))
        };
        // Every second sixteenth is late: the swing. What falls between
        // two sixteenths is late by its share of that, so that notes
        // keep their order and a run of them stays even.
        let place = self.step % (2 * fine);
        let share = place.min(2 * fine - place) as f64 / fine as f64;
        let late = self.feel.1
            + if place == 0 {
                0.0
            } else {
                self.feel.0 * length * share
            };
        // A line holds one note that waits for its time, and the next
        // written takes its place. A note shorter than a sixteenth is
        // therefore never as late as it is long, or the one after it
        // would silence it.
        let within = |late: f64, mark: &Mark| {
            if mark.steps < fine {
                late.min(0.9 * mark.steps as f64 * step)
            } else {
                late
            }
        };
        if self.step == 0 {
            // A new pass of the section: pick a version of each track
            // that has several.
            for (picked, line) in self.picked.iter_mut().zip(&section.tracks) {
                if line.versions.len() > 1 {
                    *picked = self.rng.below(line.versions.len());
                }
            }
            if let Some(arp) = &section.arp {
                if arp.motif.versions.len() > 1 {
                    self.picked_motif = self.rng.below(arp.motif.versions.len());
                }
            }
        }
        if self.step == 0 || self.announce {
            self.announce = false;
            out.push(Event::Wind {
                level: section.wind,
            });
            out.push(Event::Echo {
                seconds: section.echo * length,
            });
            out.push(Event::Step {
                seconds: length,
                into: self.step as f64 / fine as f64,
            });
        } else if section.tempo_at(self.step - 1) != section.tempo_at(self.step) {
            // The tempo has moved since the step before: the echo and
            // whatever counts in steps are told the new length.
            out.push(Event::Echo {
                seconds: section.echo * length,
            });
            out.push(Event::Pace { seconds: length });
        }
        // For how long the section's pedal holds a note struck on this
        // step once its key is let go: the note is written for so many
        // steps, and its key stays down for that share of them. A note
        // joined to the next sounds a little over its length, and is
        // let go where it is written to end all the same: it is not
        // carried into a pedal that changes there.
        let pedalled = |steps: usize, share: f64| {
            section
                .pedalled(now, steps as f64 * share.min(1.0))
                .map_or(0.0, |up| (lasting(up) - lasting(steps) * share).max(0.0))
        };
        // The pedal put down on this step, for as long as it is written
        // and no further than its section.
        if let Some(pedal) = &section.pedal {
            let at = self.step % pedal.length;
            let down = pedal
                .marks
                .iter()
                .find(|mark| mark.at == at && matches!(mark.what, What::Pedal));
            if let Some(mark) = down {
                out.push(Event::Pedal {
                    seconds: lasting(mark.steps.min(section.steps - now)),
                });
            }
        }
        // The breaths its voices take on this step, each on the version
        // of its track picked for this pass.
        for breath in &section.breaths {
            let line = &section.tracks[breath.track];
            let picked = self.picked[breath.track] % line.versions.len();
            if breath.version == picked && breath.at == self.step % line.versions[picked].length {
                out.push(Event::Breath {
                    layer: breath.layer,
                    seconds: Breath::SECONDS,
                    late: breath.late,
                });
            }
        }
        for (line, picked) in section.tracks.iter().zip(self.picked) {
            let track = line.version(picked);
            let at = self.step % track.length;
            for mark in track.marks.iter().filter(|mark| mark.at == at) {
                let written = lasting(mark.steps);
                out.push(match mark.what {
                    What::Note { layer, note, slide } => {
                        let share = held(
                            piece.sounds.like(layer),
                            said(layer),
                            piece.sounds.recorded(layer),
                        );
                        Event::Note {
                            layer,
                            note,
                            velocity: piece.sits[Sits::of_layer(layer)]
                                .strike(mark.velocity, &mut self.touch),
                            seconds: written * share,
                            late: within(
                                piece.sits[Sits::of_layer(layer)].place(
                                    late,
                                    length,
                                    &mut self.loose,
                                ),
                                mark,
                            ),
                            slide,
                            pedal: pedalled(mark.steps, share),
                        }
                    }
                    What::Chord { notes, count, .. } => Event::Chord {
                        notes,
                        count,
                        seconds: written,
                    },
                    // The pad holds what it is given for all its length:
                    // its release joins one chord to the next.
                    What::Stack { notes, count } => Event::Stack {
                        notes,
                        count,
                        velocity: piece.sits[Sits::PAD].strike(mark.velocity, &mut self.touch),
                        seconds: written,
                        late: piece.sits[Sits::PAD].place(late, length, &mut self.loose),
                    },
                    // A drum holds one stroke that waits, as a line does a
                    // note: a stroke of a roll is never as late as it is
                    // long, or the next would take its place.
                    What::Drum { drum } => Event::Drum {
                        drum,
                        velocity: piece.sits[Sits::of_drum(drum)]
                            .strike(mark.velocity, &mut self.touch),
                        late: within(
                            piece.sits[Sits::of_drum(drum)].place(late, length, &mut self.loose),
                            mark,
                        ),
                    },
                    // A rank only means something to an arpeggiator, and
                    // the pedal is kept apart from the tracks.
                    What::Rank { .. } | What::Pedal | What::Again => continue,
                });
            }
        }
        if let Some(arp) = &section.arp {
            let motif = arp.motif.version(self.picked_motif);
            let at = self.step % motif.length;
            // Each time the motif comes round, it may be turned. A section
            // always opens on the motif as written.
            if at == 0 {
                self.turn = Turn::Written;
                if arp.turn > 0.0 && self.step > 0 && self.rng.unit() < f64::from(arp.turn) {
                    self.turn = [Turn::Mirrored, Turn::Higher, Turn::Lower][self.rng.below(3)];
                }
            }
            let fill = arp.fill_at(self.step as f64 / section.steps as f64);
            let span = motif
                .marks
                .iter()
                .filter_map(|mark| match mark.what {
                    What::Rank { rank, .. } => Some(rank),
                    _ => None,
                })
                .fold((usize::MAX, 0), |span, rank| {
                    (span.0.min(rank), span.1.max(rank))
                });
            for mark in motif.marks.iter().filter(|mark| mark.at == at) {
                let What::Rank { rank, slide } = mark.what else {
                    continue;
                };
                let Some((chord, count)) = arp.chord_at(self.step) else {
                    continue;
                };
                // The first note of the motif and its accents are what
                // the ear holds on to: those stay where they are written.
                let fixed = held_on_to(mark);
                if !Arp::sounds(motif, mark, fill) {
                    continue;
                }
                let mut rank = if fixed {
                    rank
                } else {
                    Arp::turned(rank, self.turn, span)
                };
                if arp.vary > 0.0 && !fixed && self.rng.unit() < f64::from(arp.vary) {
                    rank = if self.rng.unit() < 0.5 {
                        rank.saturating_sub(1)
                    } else {
                        rank + 1
                    };
                }
                let note = ladder(&chord[..count], rank) + 12 * arp.octave;
                if (12..=120).contains(&note) {
                    let share = held(
                        Like::Sequence,
                        said(Layer::Sequence),
                        piece.sounds.recorded(Layer::Sequence),
                    );
                    out.push(Event::Note {
                        layer: Layer::Sequence,
                        note,
                        velocity: piece.sits[Sits::of_layer(Layer::Sequence)]
                            .strike(mark.velocity, &mut self.touch),
                        seconds: lasting(mark.steps) * share,
                        late: within(
                            piece.sits[Sits::of_layer(Layer::Sequence)].place(
                                late,
                                length,
                                &mut self.loose,
                            ),
                            mark,
                        ),
                        slide,
                        pedal: pedalled(mark.steps, share),
                    });
                }
            }
        }
        self.step += 1;
        if self.step >= section.steps && self.stays {
            // The same section again: a new pass of it, with its
            // versions picked afresh.
            self.step = 0;
        } else if self.step >= section.steps {
            if !piece.repeats && self.slot + 1 >= piece.order.len() {
                // The last section of a piece that ends: the playhead
                // stays on its last step, and plays no more.
                self.step = section.steps - 1;
                self.over = true;
            } else {
                self.enter(piece, self.slot_after(piece));
            }
        }
    }

    /// The place in the order that follows the one the playhead is in:
    /// the next, or the loop point after the last.
    fn slot_after(&self, piece: &Piece) -> usize {
        if self.slot + 1 < piece.order.len() {
            self.slot + 1
        } else {
            piece.loop_from
        }
    }

    /// What may be played in the `seconds` that begin with the step about
    /// to be played: `each` is given every step that starts in them, as
    /// its section and its place in it.
    ///
    /// The section the playhead is in is read to its end. Past it, what
    /// follows is not always known: where the order offers a choice, the
    /// section is drawn only as its place is entered, and reading ahead
    /// must not draw it sooner. So every section that may follow is read,
    /// from its start: whoever asks hears of all that could be played,
    /// and of more than will be. It reads no further than that: a section
    /// is long beside anything that asks.
    ///
    /// Nothing is drawn and nothing moves: a piece plays the same whether
    /// or not this is asked. Allocates nothing.
    pub(crate) fn ahead<'a>(
        &self,
        piece: &'a Piece,
        seconds: f64,
        mut each: impl FnMut(&'a Section, usize),
    ) {
        // Before the first step no section has been picked for it.
        if !self.begun {
            return;
        }
        let coming = &piece.sections[self.section];
        let left = read_on(coming, self.step, seconds, &mut each);
        if self.stays {
            read_on(coming, 0, left, &mut each);
        } else {
            for choice in &piece.order[self.slot_after(piece)].choices {
                read_on(&piece.sections[*choice], 0, left, &mut each);
            }
        }
    }
}

/// Gives `each` the steps of a section that start within `seconds`, from
/// `step` on, and returns what is left of that time when the section is
/// over: nothing, or less, where it is not.
fn read_on<'a>(
    section: &'a Section,
    step: usize,
    seconds: f64,
    each: &mut impl FnMut(&'a Section, usize),
) -> f64 {
    let (mut step, mut left) = (step, seconds);
    while left > 0.0 && step < section.steps {
        each(section, step);
        // A step of the section: a sixteenth note, or the part of one it
        // is counted in, at the tempo the section has there.
        left -= 15.0 / section.tempo_at(step) / section.fine as f64;
        step += 1;
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIECE: &str = "
        tempo 120
        loop main

        [intro]
        bars 1
        wind 0.8
        strings: [d3 a3 f4]:16

        [main]
        bars 2
        wind 0.1
        echo 3
        sequence: d4 - a4 -
        lead: d5:8 ~f5:8 | a5:16
        kick: x...x...x...x...
    ";

    /// Every event of the first `steps` steps, with the step it fell on.
    fn play(piece: &Piece, steps: usize) -> Vec<(usize, Event)> {
        let mut playhead = Playhead::new();
        let mut events = Events::new();
        let mut heard = Vec::new();
        for step in 0..steps {
            playhead.advance(piece, &mut events);
            heard.extend(events.iter().map(|event| (step, *event)));
        }
        heard
    }

    /// The notes of a line in the first `steps` steps: the step each
    /// falls on, the note, how long its key is down and how long the
    /// pedal holds it after that, in seconds.
    fn notes_of(piece: &Piece, line: Layer, steps: usize) -> Vec<(usize, i32, f64, f64)> {
        play(piece, steps)
            .into_iter()
            .filter_map(|(step, event)| match event {
                Event::Note {
                    layer,
                    note,
                    seconds,
                    pedal,
                    ..
                } if layer == line => Some((step, note, seconds, pedal)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_chord_on_a_line_is_its_notes_struck_together() {
        let piece = Piece::parse(
            "tempo 120\n[sound lead]\ninstrument piano\n[a]\nbars 1\nlead: [a4 c5 e5]:8 g4:8",
        )
        .unwrap();
        // Three notes on the first step, each as long as the chord is
        // written, then the note that follows it: a step is an eighth of
        // a second, and the lead joins its notes.
        assert_eq!(
            notes_of(&piece, Layer::Lead, 16),
            [
                (0, 69, JOINED, 0.0),
                (0, 72, JOINED, 0.0),
                (0, 76, JOINED, 0.0),
                (8, 67, JOINED, 0.0)
            ]
        );
        // They are notes of the line like any other, and the section
        // holds no more tracks for them.
        assert_eq!(piece.sections[0].tracks.len(), 1);
    }

    #[test]
    fn the_playhead_says_when_the_pedal_goes_down_and_for_how_long() {
        let piece = Piece::parse(
            "tempo 120\n[sound lead]\ninstrument piano\n\
             [a]\nbars 2\nlead: a4:16 | g4:16 |\npedal: ped:16 | ped:12 -:4 |\n\
             [b]\nbars 1\nlead: a4:16\npedal: ped:12",
        )
        .expect("a piece with a pedal");
        let mut playhead = Playhead::new();
        let mut events = Events::new();
        let mut downs = Vec::new();
        for step in 0..48 {
            playhead.advance(&piece, &mut events);
            for event in events.iter() {
                if let Event::Pedal { seconds } = event {
                    downs.push((step, *seconds));
                }
            }
        }
        // A step is an eighth of a second. A change of pedal is said as
        // the pedal going down again; a pedal up is not said, since the
        // one before it said for how long it was down. In the second
        // section the pedal's track comes round after twelve steps, and
        // its second pass stops with the section.
        assert_eq!(downs, [(0, 2.0), (16, 1.5), (32, 1.5), (44, 0.5)]);
    }

    #[test]
    fn the_pedal_holds_a_note_until_it_comes_up() {
        let piece = |pedal: &str| {
            Piece::parse(&format!(
                "tempo 120\n[sound lead]\ninstrument piano\n[sound sequence]\ninstrument piano\n\
                 [a]\nbars 2\nlead: a4:4 c5:4 e5:6 -:2 | g4:14 b4:2 |\nsequence: d3:4 -:28\n{pedal}"
            ))
            .unwrap_or_else(|error| panic!("{pedal}: {error}"))
        };
        // Where each note of a line stops ringing, in steps from the
        // start of the section: when its key is let go and the pedal has
        // held it as long as it does. A step is an eighth of a second.
        let stops = |pedal: &str, line: Layer| -> Vec<f64> {
            notes_of(&piece(pedal), line, 32)
                .into_iter()
                .map(|(step, _, seconds, pedal)| step as f64 + (seconds + pedal) / 0.125)
                .collect()
        };
        let close = |found: Vec<f64>, wanted: &[f64]| {
            assert_eq!(found.len(), wanted.len(), "{found:?}");
            for (found, wanted) in found.iter().zip(wanted) {
                assert!((found - wanted).abs() < 1e-9, "{found} for {wanted}");
            }
        };
        // No pedal written: a note stops where its key is let go, which
        // for the lead is a little past where it is written to end.
        close(stops("", Layer::Lead), &[4.08, 8.08, 14.12, 30.28, 32.04]);
        // The pedal changed on the half bar, then up for the second bar.
        // The first note is let go a quarter of a bar in and rings to
        // the change. The second is let go as the pedal changes: it is
        // not caught by the next. The third is let go under the second
        // pedal and rings until it comes up. Nothing holds what is
        // played while the pedal is up.
        close(
            stops("pedal: ped:8 ped:8 | -:16 |", Layer::Lead),
            &[8.0, 8.08, 16.0, 30.28, 32.04],
        );
        // A line that lets its notes go early is held from there: the
        // sequence sounds three quarters of what it is written for.
        close(stops("", Layer::Sequence), &[3.0]);
        close(
            stops("pedal: ped:8 ped:8 | -:16 |", Layer::Sequence),
            &[8.0],
        );
        // A short track repeats: one bar of pedal is the pedal changed
        // on every bar, and the note that ends a bar is not carried
        // into the next.
        close(
            stops("pedal: ped:16", Layer::Lead),
            &[16.0, 16.0, 16.0, 32.0, 32.04],
        );
        // The pedal does not reach past its section: a span that would
        // is cut where the section ends.
        close(
            stops("pedal: ped:24", Layer::Lead),
            &[24.0, 24.0, 24.0, 32.0, 32.04],
        );
        // Where the pedal is, and that it is no track to be played.
        let held = piece("pedal: ped:8 ped:8 | -:16 |");
        let section = &held.sections[0];
        assert_eq!(section.tracks.len(), 2);
        assert_eq!(section.pedalled(0, 4.0), Some(8));
        assert_eq!(section.pedalled(4, 4.0), Some(4));
        assert_eq!(section.pedalled(8, 6.0), Some(8));
        assert_eq!(section.pedalled(16, 14.0), None);
        assert_eq!(piece("").sections[0].pedalled(0, 4.0), None);
    }

    #[test]
    fn a_piece_plays_what_is_written_where_it_is_written() {
        let piece = Piece::parse(PIECE).unwrap();
        assert_eq!(piece.sections().len(), 2);
        // 120 beats a minute: a step is an eighth of a second.
        assert_eq!(piece.sections()[0], ("intro", 2.0));
        let heard = play(&piece, 16);
        assert!(heard.contains(&(0, Event::Wind { level: 0.8 })));
        assert!(heard.contains(&(
            0,
            Event::Chord {
                notes: [50, 57, 65, 0, 0, 0],
                count: 3,
                // A bar at 120 to the minute, as it is written.
                seconds: 2.0,
            }
        )));
        // Nothing else is written in the intro.
        assert_eq!(heard.iter().filter(|(step, _)| *step > 0).count(), 0);
    }

    #[test]
    fn what_is_written_swings_and_waits_as_the_playhead_is_told() {
        let piece = Piece::parse("tempo 120\n[a]\nbars 1\nhat: xxxx").unwrap();
        let lates = |swing: f64, delay: f64| -> Vec<f64> {
            let mut playhead = Playhead::new();
            playhead.set_feel(swing, delay);
            let mut events = Events::new();
            let mut lates = Vec::new();
            for _ in 0..4 {
                playhead.advance(&piece, &mut events);
                lates.extend(events.iter().filter_map(|event| match event {
                    Event::Drum { late, .. } => Some(*late),
                    _ => None,
                }));
            }
            lates
        };
        // Straight unless told otherwise.
        assert_eq!(lates(0.0, 0.0), vec![0.0; 4]);
        // A step is an eighth of a second: every second one is late by
        // the swing's share of it, and all of them by the delay.
        assert_eq!(lates(0.2, 0.0), vec![0.0, 0.025, 0.0, 0.025]);
        assert_eq!(lates(0.2, 0.015), vec![0.015, 0.04, 0.015, 0.04]);
    }

    #[test]
    fn a_note_sounds_for_as_much_of_its_length_as_the_line_says() {
        // The seconds each note of a line sounds for, over a bar of
        // quarter notes at 120: a quarter is half a second.
        let sounds_for = |blocks: &str, tracks: &str, layer: Layer| -> Vec<f64> {
            let text = format!("tempo 120\n{blocks}\n[a]\nbars 1\n{tracks}");
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
            let mut playhead = Playhead::new();
            let mut events = Events::new();
            let mut seconds = Vec::new();
            for _ in 0..BAR {
                playhead.advance(&piece, &mut events);
                seconds.extend(events.iter().filter_map(|event| match event {
                    Event::Note {
                        layer: line,
                        seconds,
                        ..
                    } if *line == layer => Some(*seconds),
                    _ => None,
                }));
            }
            seconds
        };
        const LINES: &str = "sequence: a3:4 a3:4 a3:4 a3:4\n\
                             bass: a1:4 a1:4 a1:4 a1:4\n\
                             lead: a4:4 c5:4 e5:4 a5:4\n\
                             lead2: e4:4 e4:4 e4:4 e4:4";
        let close = |heard: &[f64], wanted: [f64; 4]| {
            assert_eq!(heard.len(), 4, "{heard:?}");
            for (heard, wanted) in heard.iter().zip(wanted) {
                assert!((heard - wanted).abs() < 1e-6, "{heard} for {wanted}");
            }
        };
        // Left alone: the sequence detached at three quarters, the bass
        // at nine tenths, the lead joined to the next note. To the bit,
        // since every piece written so far is played this way.
        assert_eq!(sounds_for("", LINES, Layer::Sequence), [0.5 * 0.75; 4]);
        assert_eq!(sounds_for("", LINES, Layer::Bass), [0.5 * 0.9; 4]);
        assert_eq!(sounds_for("", LINES, Layer::Lead), [0.5 * 1.02; 4]);
        // Said, it is the line's: a sequence joined as a lead is, a lead
        // cut to half, and no other line moved by it.
        let joined = "[sound sequence]\nlength 1";
        assert_eq!(sounds_for(joined, LINES, Layer::Sequence), [0.5 * 1.02; 4]);
        assert_eq!(sounds_for(joined, LINES, Layer::Bass), [0.5 * 0.9; 4]);
        let short = "[sound lead]\nlength 0.5";
        close(&sounds_for(short, LINES, Layer::Lead), [0.25; 4]);
        // The second lead is the first again, its length included.
        close(&sounds_for(short, LINES, Layer::Lead2), [0.25; 4]);
        // A curve moves it, and a note takes what the curve says as it
        // starts: a quarter, then seven sixteenths, and so on to the end.
        let curved = format!("{LINES}\nbass.length: 0.25 > 1");
        close(
            &sounds_for("", &curved, Layer::Bass),
            [0.125, 0.21875, 0.3125, 0.40625],
        );
        // The arpeggiator plays on the sequence, and is as long as it.
        let arp = "strings: [a2 e3 a3 c4]:16\narp: 1:4 2:4 3:4 4:4";
        assert_eq!(sounds_for("", arp, Layer::Sequence), [0.5 * 0.75; 4]);
        close(
            &sounds_for("[sound sequence]\nlength 0.5", arp, Layer::Sequence),
            [0.25; 4],
        );
    }

    #[test]
    fn the_longest_note_of_each_line_is_set_alone_to_be_measured() {
        let piece = Piece::parse(
            "tempo 60\nswing 0.2\nloose 0.1\n[sound lead]\ndetune 5\n[a]\nbars 2\necho 5\n\
             strings: [a2 e3 a3]:32\nlead: a4:4 c5:12 e5:8 -:8\nbass: a1:4 -:28\nkick: x...",
        )
        .unwrap();
        // At 60 a step is a quarter of a second: the lead holds three
        // seconds at the most, the bass one, which is not held at all.
        let held = piece.held(2.0);
        assert_eq!(held.len(), 1);
        let lead = &held[0];
        assert_eq!(lead.line, "lead");
        assert!((lead.seconds - 3.0 * 1.02).abs() < 1e-9);
        assert!(piece.held(4.0).is_empty());
        assert_eq!(piece.held(0.5).len(), 2);
        // The piece it is set in plays that note and nothing else, after
        // time enough for the engine to come in, with the sounds and the
        // echo it had, and on the grid.
        let alone = &lead.piece;
        assert_eq!(alone.sounds, piece.sounds);
        assert_eq!((alone.swing, alone.sits[2].loose), (None, 0.0));
        assert_eq!(alone.sections.len(), 1);
        assert_eq!(alone.sections[0].echo, 5.0);
        let mut playhead = Playhead::new();
        let mut events = Events::new();
        let mut notes = Vec::new();
        for step in 0..alone.sections[0].steps {
            playhead.advance(alone, &mut events);
            for event in events.iter() {
                match event {
                    Event::Note { note, .. } => notes.push((step, *note)),
                    Event::Wind { .. } | Event::Echo { .. } | Event::Step { .. } => {}
                    other => panic!("{other:?} in a piece of one note"),
                }
            }
        }
        // C above middle C, six seconds in.
        assert_eq!(notes, [(24, 72)]);
        assert!((lead.starts - 6.0).abs() < 1e-9);
    }

    #[test]
    fn an_uneven_track_is_struck_harder_and_softer_and_falls_where_it_fell() {
        let hits = |top: &str, drum: Drum| -> Vec<(f32, f64)> {
            let text = format!("tempo 120\n{top}\n[a]\nbars 1\nhat: xxxx\nsnare: oooo");
            let piece = Piece::parse(&text).unwrap();
            let mut playhead = Playhead::new();
            let mut events = Events::new();
            let mut hits = Vec::new();
            for _ in 0..64 {
                playhead.advance(&piece, &mut events);
                hits.extend(events.iter().filter_map(|event| match event {
                    Event::Drum {
                        drum: hit,
                        velocity,
                        late,
                    } if *hit == drum => Some((*velocity, *late)),
                    _ => None,
                }));
            }
            hits
        };
        // Written at one strength, the hat is struck at many: within a
        // quarter either side of it, above and below, and still on time.
        let plain = hits("tempo 120", Drum::Hat)[0].0;
        let uneven = hits("uneven hat 0.25", Drum::Hat);
        assert!(uneven
            .iter()
            .all(
                |(velocity, late)| (0.75 * plain..=1.25 * plain).contains(velocity) && *late == 0.0
            ));
        assert!(uneven.iter().any(|(velocity, _)| *velocity > 1.1 * plain));
        assert!(uneven.iter().any(|(velocity, _)| *velocity < 0.9 * plain));
        // The snare, which asks nothing, is as it was.
        assert_eq!(
            hits("uneven hat 0.25", Drum::Snare),
            hits("tempo 120", Drum::Snare)
        );
        // A loose track made uneven as well falls where it fell loose.
        let lates = |hits: Vec<(f32, f64)>| -> Vec<f64> { hits.iter().map(|hit| hit.1).collect() };
        assert_eq!(
            lates(hits("loose hat 0.2\nuneven hat 0.25", Drum::Hat)),
            lates(hits("loose hat 0.2", Drum::Hat))
        );
        // However uneven, a soft note is still a note and none is past
        // the hardest a note may be.
        let most = hits("uneven 0.5", Drum::Snare);
        assert!(most
            .iter()
            .all(|(velocity, _)| (0.08..=1.0).contains(velocity)));
    }

    #[test]
    fn the_strokes_of_a_group_fall_evenly_through_their_beat() {
        // At 120 a beat is half a second. A hat three to a beat, then
        // eight to a beat, then sixteen, over a kick on the beat.
        let played = |top: &str| {
            let hat = format!("{{xxx}}{{{}}}{{{}}}....", "x".repeat(8), "x".repeat(16));
            let text = format!("tempo 120\n{top}\n[a]\nbars 1\nhat: {hat}\nkick: x...");
            let piece = Piece::parse(&text).unwrap();
            let mut playhead = Playhead::new();
            playhead.set_feel(piece.swing.unwrap_or(0.0), 0.0);
            let fine = piece.sections[0].fine;
            let part = playhead.step_seconds(&piece);
            assert_eq!((fine, part), (12, 0.125 / 12.0));
            let mut events = Events::new();
            let (mut hats, mut kicks) = (Vec::new(), Vec::new());
            for step in 0..piece.sections[0].steps {
                playhead.advance(&piece, &mut events);
                for event in events.iter() {
                    // When each stroke is heard, in seconds: the part of
                    // a step it is written on, and how late it is.
                    match *event {
                        Event::Drum {
                            drum: Drum::Hat,
                            late,
                            ..
                        } => hats.push((step as f64 * part, late)),
                        Event::Drum { late, .. } => kicks.push((step as f64 * part, late)),
                        _ => {}
                    }
                }
            }
            (hats, kicks)
        };
        let near = |heard: f64, wanted: f64| (heard - wanted).abs() < 1e-9;
        let (hats, kicks) = played("");
        // Three in the first beat, a third of it apart; eight in the
        // second, a sixteenth of a second apart; sixteen in the third,
        // half of that apart. None of them late.
        assert_eq!(hats.len(), 27);
        for (stroke, (at, late)) in hats.iter().enumerate() {
            let wanted = match stroke {
                0..=2 => stroke as f64 * 0.5 / 3.0,
                3..=10 => 0.5 + (stroke - 3) as f64 * 0.0625,
                _ => 1.0 + (stroke - 11) as f64 * 0.03125,
            };
            assert!(near(*at, wanted) && *late == 0.0, "stroke {stroke}: {at}");
        }
        // The kick is where it was, on the beats.
        let on: Vec<f64> = kicks.iter().map(|kick| kick.0).collect();
        assert_eq!(on, [0.0, 0.5, 1.0, 1.5]);

        // A hat that drags by four tenths of a step, fifty thousandths
        // of a second. The strokes of a third of a beat and of half a
        // step drag as they are told. A stroke of a quarter of a step is
        // shorter than that: it is never as late as it is long, or the
        // next would take its place.
        let (hats, kicks) = played("late hat 0.4\nlate kick 0.4");
        let lates: Vec<f64> = hats.iter().map(|hat| hat.1).collect();
        assert!(lates[..11].iter().all(|late| near(*late, 0.4 * 0.125)));
        assert!(lates[11..].iter().all(|late| near(*late, 0.9 * 0.03125)));
        assert!(kicks.iter().all(|kick| near(kick.1, 0.4 * 0.125)));
    }

    #[test]
    fn a_chord_of_the_strings_says_how_long_it_is_written() {
        // What an instrument that plays the strings holds each chord for:
        // the string machine holds one until the next, and never asked.
        let piece = Piece::parse("tempo 120\n[a]\nbars 2\nstrings: [a2 e3 a3]:8 -:8 [f2 c3 f3]:16")
            .unwrap();
        let mut playhead = Playhead::cast_from(1);
        playhead.begin(&piece);
        let mut events = Events::new();
        let mut chords = Vec::new();
        for step in 0..32 {
            playhead.advance(&piece, &mut events);
            for event in events.iter() {
                if let Event::Chord { count, seconds, .. } = *event {
                    chords.push((step, count, seconds));
                }
            }
        }
        // Half a bar, a silence that falls where it is written, and a bar.
        assert_eq!(chords, [(0, 3, 1.0), (8, 0, 1.0), (16, 3, 2.0)]);
    }

    #[test]
    fn a_tempo_that_moves_gives_each_step_its_own_length() {
        const SLOWING: &str =
            "tempo 120\n[sound lead]\nlength 0.5\n[a]\nbars 1\ntempo: 120 > 60\nlead: a4:16\nhat: x...x...x...x...";
        // The length of each step of a pass, the length of the lead's
        // note, and how many times the echo and the machines are told
        // of a new length.
        let walk = |text: &str| {
            let piece = Piece::parse(text).unwrap();
            let mut playhead = Playhead::cast_from(1);
            playhead.begin(&piece);
            let mut events = Events::new();
            let (mut steps, mut note, mut echoes, mut paces) = (Vec::new(), 0.0, 0, 0);
            for _ in 0..16 {
                let step = playhead.step_seconds(&piece);
                steps.push(step);
                playhead.advance(&piece, &mut events);
                for event in events.iter() {
                    match *event {
                        Event::Note { seconds, .. } => note = seconds,
                        Event::Echo { .. } => echoes += 1,
                        // A sixteenth note, which this section counts in.
                        Event::Pace { seconds } => {
                            assert_eq!(seconds, step);
                            paces += 1;
                        }
                        _ => {}
                    }
                }
            }
            (piece.pass_seconds(1).unwrap(), steps, note, echoes, paces)
        };
        let (whole, steps, note, echoes, paces) = walk(SLOWING);
        // A sixteenth at 120 to the minute, each step longer than the
        // one before, and the last where the curve has got to by then.
        assert_eq!(steps[0], 0.125);
        assert!(steps.windows(2).all(|pair| pair[1] > pair[0]));
        assert!((steps[15] - 15.0 / 63.75).abs() < 1e-12);
        // The section lasts what its steps add up to, and the note
        // written for all of it sounds for half of that: it slows with
        // the bar it is in.
        let sum: f64 = steps.iter().sum();
        assert!((whole - sum).abs() < 1e-9, "{whole} against {sum}");
        assert!((note - 0.5 * sum).abs() < 1e-9, "{note} against {sum}");
        // The echo and what counts in steps are told on every step.
        assert_eq!((echoes, paces), (16, 15));
        // At a tempo that stays, a step is a step and nothing is told
        // but as the section begins.
        let (whole, steps, note, echoes, paces) = walk(&SLOWING.replace("tempo: 120 > 60\n", ""));
        assert_eq!(steps, [0.125; 16]);
        assert_eq!((whole, note), (2.0, 1.0));
        assert_eq!((echoes, paces), (1, 0));
    }

    #[test]
    fn every_track_a_section_can_hold_is_played() {
        // All thirteen of the cast at once, the drums written last, and
        // every line a piece may declare: with a place for eight only,
        // the two leads' second and the snare went unplayed without a
        // word.
        let own: String = (0..Layer::NAMED)
            .map(|n| format!("[line own{n}]\n"))
            .collect();
        let lines: String = (0..Layer::NAMED)
            .map(|n| format!("\nown{n}: a2:16"))
            .collect();
        let piece = Piece::parse(&format!(
            "tempo 120\n{own}[a]\nbars 1\nstrings: [a2 e3 a3]:16\npad: [a3 c4 e4]:16\n\
             sequence: a3:16\nsequence2: e3:16\nbass: a1:16\nlead: a4:16\nlead2: e4:16\n\
             kick: x\nhat: x\nsnare: x\nclap: x\nopen: x\ncrash: x{lines}",
        ))
        .unwrap();
        assert_eq!(piece.sections[0].tracks.len(), LINES);
        let heard = play(&piece, 1);
        let mut layers: Vec<Layer> = Vec::new();
        let mut drums: Vec<Drum> = Vec::new();
        let (mut chords, mut stacks) = (0, 0);
        for (_, event) in &heard {
            match event {
                Event::Note { layer, .. } => layers.push(*layer),
                Event::Drum { drum, .. } => drums.push(*drum),
                Event::Chord { count, .. } if *count > 0 => chords += 1,
                Event::Stack { .. } => stacks += 1,
                _ => {}
            }
        }
        assert_eq!((chords, stacks), (1, 1));
        assert_eq!(layers.len(), 5 + Layer::NAMED, "{layers:?}");
        for n in 0..Layer::NAMED {
            assert!(layers.contains(&Layer::Named(n as u8)), "own{n}");
        }
        for layer in [
            Layer::Sequence,
            Layer::Sequence2,
            Layer::Bass,
            Layer::Lead,
            Layer::Lead2,
        ] {
            assert!(layers.contains(&layer), "{layer:?}");
        }
        assert_eq!(drums.len(), 6, "{drums:?}");
        for drum in [
            Drum::Kick,
            Drum::Snare,
            Drum::Hat,
            Drum::Clap,
            Drum::Open,
            Drum::Crash,
        ] {
            assert!(drums.contains(&drum), "{drum:?}");
        }
    }

    #[test]
    fn a_section_counted_finer_keeps_its_time_and_its_sixteenths() {
        // At 120 a sixteenth is an eighth of a second. Four notes of
        // half a step, then one of fourteen steps; a hat on every step.
        let text = |top: &str, lead: &str| {
            format!("tempo 120\n{top}\n[sound lead]\nlength 0.5\n[a]\nbars 1\nlead: {lead}\nhat: x")
        };
        // What a pass of the bar plays: for each note and each hit, the
        // step the section counts it on, how late, and how long.
        let played = |top: &str, lead: &str| {
            let piece = Piece::parse(&text(top, lead)).unwrap();
            let mut playhead = Playhead::new();
            playhead.set_feel(piece.swing.unwrap_or(0.0), 0.0);
            let fine = piece.sections[0].fine;
            assert_eq!(playhead.step_seconds(&piece), 0.125 / fine as f64);
            let mut events = Events::new();
            let (mut notes, mut hits, mut echo) = (Vec::new(), Vec::new(), Vec::new());
            for step in 0..piece.sections[0].steps {
                playhead.advance(&piece, &mut events);
                for event in events.iter() {
                    match *event {
                        Event::Note { late, seconds, .. } => notes.push((step, late, seconds)),
                        Event::Drum { late, .. } => hits.push((step, late)),
                        Event::Echo { seconds } | Event::Step { seconds, .. } => echo.push(seconds),
                        _ => {}
                    }
                }
            }
            (fine, notes, hits, echo)
        };
        let fine_line = "a4:1/2 b4:1/2 c5:1/2 d5:1/2 e5:14";
        let (fine, notes, hits, echo) = played("", fine_line);
        assert_eq!(fine, 2);
        // The notes fall on every part of a step and sound for half of
        // what is written: a quarter of a sixteenth, then seven of them.
        let steps: Vec<usize> = notes.iter().map(|note| note.0).collect();
        assert_eq!(steps, [0, 1, 2, 3, 4]);
        assert_eq!(notes[0].2, 0.125 / 4.0);
        assert_eq!(notes[4].2, 7.0 * 0.125);
        // The hat is where it was, on the sixteenths, and what a piece
        // counts in steps is still counted in them: the echo's three,
        // and the step a machine's own echo goes by.
        let on: Vec<usize> = hits.iter().map(|hit| hit.0).collect();
        assert_eq!(on, (0..32).step_by(2).collect::<Vec<_>>());
        assert_eq!(echo, [3.0 * 0.125, 0.125]);

        // Swung, every second sixteenth is late by a fifth of one, and
        // what falls between two is late by its share: half of that.
        let (_, notes, hits, _) = played("swing 0.2", fine_line);
        let lates: Vec<f64> = notes.iter().map(|note| note.1).collect();
        let swing = 0.2 * 0.125;
        assert_eq!(lates, [0.0, 0.5 * swing, swing, 0.5 * swing, 0.0]);
        assert!(hits
            .iter()
            .all(|(step, late)| *late == [0.0, swing][step / 2 % 2]));
        // The same bar in whole steps swings as it always did.
        let (fine, notes, _, _) = played("swing 0.2", "a4 b4 c5 d5 e5:12");
        assert_eq!(fine, 1);
        let lates: Vec<f64> = notes.iter().map(|note| note.1).collect();
        assert_eq!(lates, [0.0, swing, 0.0, swing, 0.0]);

        // A line that drags by four tenths of a step: a note of half a
        // step is never as late as it is long, or the next would
        // silence it; a longer one drags as it is told.
        let (_, notes, hits, _) = played("late lead 0.4\nlate hat 0.4", fine_line);
        assert_eq!(notes[0].1, 0.4 * 0.125);
        let (_, notes, _, _) = played("late lead 0.4", "a4:1/4 b4:1/4 c5:1/2 e5:15");
        assert_eq!(notes[0].1, 0.9 * 0.125 / 4.0);
        assert_eq!(notes[2].1, 0.4 * 0.125);
        assert_eq!(notes[3].1, 0.4 * 0.125);
        assert!(hits.iter().all(|(_, late)| *late == 0.4 * 0.125));
    }

    #[test]
    fn a_track_that_drags_is_late_and_a_loose_one_is_never_early_nor_past_its_step() {
        let lates = |top: &str, drum: Drum| -> Vec<f64> {
            let text = format!("tempo 120\n{top}\n[a]\nbars 1\nhat: xxxx\nsnare: xxxx");
            let piece = Piece::parse(&text).unwrap();
            let mut playhead = Playhead::new();
            playhead.set_feel(piece.swing.unwrap_or(0.0), 0.0);
            let mut events = Events::new();
            let mut lates = Vec::new();
            for _ in 0..64 {
                playhead.advance(&piece, &mut events);
                lates.extend(events.iter().filter_map(|event| match event {
                    Event::Drum {
                        drum: hit, late, ..
                    } if *hit == drum => Some(*late),
                    _ => None,
                }));
            }
            lates
        };
        // A step is an eighth of a second. The snare drags by a tenth of
        // it; the hat, which asks nothing, stays on the grid.
        assert!(lates("late snare 0.1", Drum::Snare)
            .iter()
            .all(|late| *late == 0.0125));
        assert!(lates("late snare 0.1", Drum::Hat)
            .iter()
            .all(|late| *late == 0.0));
        // A loose track falls on its step or after it, by no more than it
        // says, and not twice at the same place.
        let loose = lates("loose hat 0.2", Drum::Hat);
        assert!(loose.iter().all(|late| (0.0..=0.025).contains(late)));
        assert!(loose.iter().any(|late| *late > 0.015) && loose.iter().any(|late| *late < 0.01));
        // Making the hat loose moves nothing of the snare.
        assert!(lates("loose hat 0.2", Drum::Snare)
            .iter()
            .all(|late| *late == 0.0));
        // With the widest swing, lateness and looseness, a note is still
        // short of the next step.
        let most = lates("swing 0.5\nlate hat 0.4\nloose hat 0.3", Drum::Hat);
        assert!(most.iter().all(|late| *late <= 0.9 * 0.125));
    }

    #[test]
    fn a_short_track_repeats_and_a_long_one_runs_its_course() {
        let piece = Piece::parse(PIECE).unwrap();
        let main: Vec<(usize, Event)> = play(&piece, 48)
            .into_iter()
            .filter(|(step, _)| (16..48).contains(step))
            .map(|(step, event)| (step - 16, event))
            .collect();
        let notes = |wanted: Layer| -> Vec<(usize, i32)> {
            main.iter()
                .filter_map(|(step, event)| match event {
                    Event::Note { layer, note, .. } if *layer == wanted => Some((*step, *note)),
                    _ => None,
                })
                .collect()
        };
        // Four steps written, thirty-two played: eight times round.
        let sequence = notes(Layer::Sequence);
        assert_eq!(sequence.len(), 16);
        assert_eq!(&sequence[..4], &[(0, 62), (2, 69), (4, 62), (6, 69)]);
        assert_eq!(notes(Layer::Lead), [(0, 74), (8, 77), (16, 81)]);
        // Only the note marked with a ~ is slid into.
        let slides: Vec<bool> = main
            .iter()
            .filter_map(|(_, event)| match event {
                Event::Note {
                    layer: Layer::Lead,
                    slide,
                    ..
                } => Some(*slide),
                _ => None,
            })
            .collect();
        assert_eq!(slides, [false, true, false]);
        let kicks = main
            .iter()
            .filter(|(_, event)| matches!(event, Event::Drum { .. }))
            .count();
        assert_eq!(kicks, 8);
        assert!(main.contains(&(0, Event::Echo { seconds: 0.375 })));
    }

    #[test]
    fn after_the_last_section_the_piece_returns_to_its_loop_point() {
        let piece = Piece::parse(PIECE).unwrap();
        // Intro once, then the two bars of main again and again.
        let winds: Vec<(usize, Event)> = play(&piece, 16 + 32 * 3)
            .into_iter()
            .filter(|(_, event)| matches!(event, Event::Wind { .. }))
            .collect();
        assert_eq!(
            winds,
            [
                (0, Event::Wind { level: 0.8 }),
                (16, Event::Wind { level: 0.1 }),
                (48, Event::Wind { level: 0.1 }),
                (80, Event::Wind { level: 0.1 }),
            ]
        );
    }

    #[test]
    fn a_playhead_keeps_its_place_when_the_piece_changes_under_it() {
        let piece = Piece::parse(PIECE).unwrap();
        let mut playhead = Playhead::new();
        let mut events = Events::new();
        // Into the second section, five steps in.
        for _ in 0..16 + 5 {
            playhead.advance(&piece, &mut events);
        }
        assert_eq!((playhead.section, playhead.step), (1, 5));

        // The same piece with another wind: the place is kept, and the
        // new wind is heard at once rather than at the next section.
        let windier = Piece::parse(&PIECE.replace("wind 0.1", "wind 0.6")).unwrap();
        playhead.rebase(&windier);
        assert_eq!((playhead.section, playhead.step), (1, 5));
        playhead.advance(&windier, &mut events);
        assert!(events
            .iter()
            .any(|event| *event == Event::Wind { level: 0.6 }));
        playhead.advance(&windier, &mut events);
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::Wind { .. })));

        // A piece that lost its second section: back to a place that
        // exists.
        let shorter = Piece::parse("[only]\nbars 1\nlead: a4:16").unwrap();
        playhead.rebase(&shorter);
        assert_eq!((playhead.section, playhead.step), (0, 0));

        // A section that became shorter than where the playhead stood.
        let mut playhead = Playhead::new();
        for _ in 0..16 + 20 {
            playhead.advance(&piece, &mut events);
        }
        let one_bar =
            Piece::parse(&PIECE.replace("bars 2", "bars 1").replace("| a5:16", "")).unwrap();
        playhead.rebase(&one_bar);
        assert_eq!((playhead.section, playhead.step), (1, 4));
    }

    #[test]
    fn a_curve_travels_through_its_points_in_straight_lines() {
        let curve = Curve {
            aim: Aim::Wind,
            points: vec![0.0, 1.0, 0.5],
        };
        // Three points: the middle one sits half way.
        assert_eq!(curve.at(0.0), 0.0);
        assert_eq!(curve.at(0.25), 0.5);
        assert_eq!(curve.at(0.5), 1.0);
        assert_eq!(curve.at(0.75), 0.75);
        assert_eq!(curve.at(1.0), 0.5);
        // Outside the section it holds its ends.
        assert_eq!(curve.at(-1.0), 0.0);
        assert_eq!(curve.at(2.0), 0.5);
    }

    #[test]
    fn every_machine_has_exactly_the_settings_the_notation_documents() {
        let mut sounds = Sounds::default();
        let has = |sounds: &mut Sounds, machine, setting| sounds.slot(machine, setting).is_some();
        for (_, setting) in Setting::NAMED {
            let synth = !matches!(setting, Setting::Tone | Setting::Phaser | Setting::Grind);
            for machine in [Machine::Sequence, Machine::Bass, Machine::Lead] {
                // The bass is in the middle: it has no place to be moved
                // from.
                let placed = setting != Setting::Pan || machine != Machine::Bass;
                assert_eq!(
                    has(&mut sounds, machine, setting),
                    synth && placed,
                    "{setting:?}"
                );
            }
            // The strike is for the instrument that may play their chords.
            let strings = matches!(
                setting,
                Setting::Tone
                    | Setting::Phaser
                    | Setting::Level
                    | Setting::Strike
                    | Setting::Echo
                    | Setting::Reverb
                    | Setting::Eq
                    | Setting::EqGain
            );
            assert_eq!(has(&mut sounds, Machine::Strings, setting), strings);
            let drums = matches!(
                setting,
                Setting::Level
                    | Setting::Echo
                    | Setting::Reverb
                    | Setting::Drive
                    | Setting::Crush
                    | Setting::Downsample
                    | Setting::Pump
            );
            assert_eq!(has(&mut sounds, Machine::Drums, setting), drums);
            // A drum has its level, and nothing else that is a number.
            for place in 0..Drum::COUNT {
                assert_eq!(
                    has(&mut sounds, Machine::Drum(place), setting),
                    setting == Setting::Level,
                    "{setting:?}"
                );
            }
        }
        // A drum is named as its track is, and is no other machine.
        for (place, (name, drum)) in Drum::NAMED.into_iter().enumerate() {
            assert_eq!(drum.place(), place);
            assert_eq!(Machine::named(name), Some(Machine::Drum(place)));
            assert_eq!(Sits::of_drum(drum), 6 + place);
        }
        assert_eq!(Machine::named("drums"), Some(Machine::Drums));
        assert_eq!(Machine::named("tom"), None);
    }

    #[test]
    fn the_playhead_knows_how_far_through_the_section_the_music_is() {
        let piece = Piece::parse(PIECE).unwrap();
        let mut playhead = Playhead::new();
        let mut events = Events::new();
        playhead.advance(&piece, &mut events);
        assert_eq!(playhead.place(&piece, 0.0), (0, 0.0));
        // The intro is sixteen steps: half way through its ninth.
        for _ in 0..8 {
            playhead.advance(&piece, &mut events);
        }
        assert_eq!(playhead.place(&piece, 0.5), (0, 8.5 / 16.0));
        // The last step of the intro is still the intro.
        for _ in 0..7 {
            playhead.advance(&piece, &mut events);
        }
        assert_eq!(playhead.place(&piece, 0.0).0, 0);
        playhead.advance(&piece, &mut events);
        assert_eq!(playhead.place(&piece, 0.0), (1, 0.0));
    }

    #[test]
    fn a_ladder_is_the_chord_in_close_position_octave_after_octave() {
        // A minor as the strings voice it: wide, with the root doubled.
        let chord = [45, 52, 57, 60];
        let rungs: Vec<i32> = (0..7).map(|rank| ladder(&chord, rank)).collect();
        // a2 c3 e3, then a3 c4 e4, then a4.
        assert_eq!(rungs, [45, 48, 52, 57, 60, 64, 69]);
        // One note is a ladder of octaves.
        assert_eq!(ladder(&[50], 2), 74);
    }

    const ARP: &str = "
        tempo 120
        [a]
        bars 4
        strings: [a2 e3 a3 c4]:32 [f2 c3 f3 a3]:32
        arp: 1! 3 2 3
        arp.octave 1
    ";

    fn arp_notes(piece: &Piece, seed: u64, steps: usize) -> Vec<(usize, i32)> {
        let mut playhead = Playhead::seeded(seed);
        let mut events = Events::new();
        let mut heard = Vec::new();
        for step in 0..steps {
            playhead.advance(piece, &mut events);
            heard.extend(events.iter().filter_map(|event| match event {
                Event::Note {
                    layer: Layer::Sequence,
                    note,
                    ..
                } => Some((step, *note)),
                _ => None,
            }));
        }
        heard
    }

    #[test]
    fn an_arp_plays_its_motif_on_whatever_chord_is_sounding() {
        let piece = Piece::parse(ARP).unwrap();
        let heard = arp_notes(&piece, 1, 64);
        // A note on every step: four in the motif, repeated.
        assert_eq!(heard.len(), 64);
        // Over A minor, an octave above the strings: a3 e4 c4 e4.
        assert_eq!(&heard[..4], &[(0, 57), (1, 64), (2, 60), (3, 64)]);
        // Over F, from step 32: f3 c4 a3 c4. Same shape, new chord.
        assert_eq!(&heard[32..36], &[(32, 53), (33, 60), (34, 57), (35, 60)]);
        // Without variation every pass is the same.
        assert_eq!(
            heard[..4].iter().map(|n| n.1).collect::<Vec<_>>(),
            heard[4..8].iter().map(|n| n.1).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_varied_arp_stays_on_the_chord_keeps_its_accents_and_follows_its_seed() {
        let piece = Piece::parse(&format!("{ARP}\narp.vary 0.5")).unwrap();
        let heard = arp_notes(&piece, 7, 32);
        assert_eq!(heard.len(), 32);
        // The accented first note of the motif never moves.
        assert!(heard.iter().step_by(4).all(|(_, note)| *note == 57));
        // Every note is still a note of A minor.
        assert!(heard
            .iter()
            .all(|(_, note)| [9, 0, 4].contains(&(note % 12))));
        // It does move: the passes are not all alike.
        let passes: Vec<Vec<i32>> = heard
            .chunks(4)
            .map(|p| p.iter().map(|n| n.1).collect())
            .collect();
        assert!(passes.iter().any(|pass| *pass != passes[0]));
        // The same seed plays the same variations; another seed, others.
        assert_eq!(heard, arp_notes(&piece, 7, 32));
        assert_ne!(heard, arp_notes(&piece, 8, 32));
    }

    #[test]
    fn an_arp_that_fills_in_grows_from_its_frame_and_keeps_what_it_has() {
        let heard = |fill: &str| -> Vec<usize> {
            let piece = Piece::parse(&format!("{ARP}\n{fill}")).unwrap();
            let steps = piece.sections[0].arp.as_ref().unwrap().motif.versions[0].length;
            arp_notes(&piece, 1, steps)
                .into_iter()
                .map(|(step, _)| step)
                .collect()
        };
        let whole = heard("arp.fill 1");
        assert_eq!(whole, heard(""));
        // Empty, only the notes held on to are left: the first at least.
        let frame = heard("arp.fill 0");
        assert!(!frame.is_empty() && frame.len() < whole.len(), "{frame:?}");
        assert_eq!(frame[0], 0);
        // Each fuller motif has every note of the sparser one.
        let mut before = frame;
        for fill in ["0.25", "0.5", "0.75", "1"] {
            let now = heard(&format!("arp.fill {fill}"));
            assert!(
                before.iter().all(|step| now.contains(step)),
                "{fill}: {now:?}"
            );
            assert!(now.len() >= before.len());
            before = now;
        }
        assert_eq!(before, whole);
    }

    #[test]
    fn a_turned_arp_keeps_its_steps_and_its_chord_and_opens_as_written() {
        let plain = Piece::parse(ARP).unwrap();
        let turned = Piece::parse(&format!("{ARP}\narp.turn 1")).unwrap();
        let steps = plain.sections[0].arp.as_ref().unwrap().motif.versions[0].length;
        let (plain, turned) = (
            arp_notes(&plain, 3, 4 * steps),
            arp_notes(&turned, 3, 4 * steps),
        );
        // The same steps sound, and the first time round the same notes.
        let places = |notes: &[(usize, i32)]| notes.iter().map(|note| note.0).collect::<Vec<_>>();
        assert_eq!(places(&plain), places(&turned));
        let first = plain.iter().filter(|note| note.0 < steps).count();
        assert_eq!(plain[..first], turned[..first]);
        assert_ne!(plain, turned);
        // Still notes of the chords: the same pitch classes are heard.
        let classes = |notes: &[(usize, i32)]| {
            let mut classes: Vec<i32> = notes.iter().map(|note| note.1.rem_euclid(12)).collect();
            classes.sort_unstable();
            classes.dedup();
            classes
        };
        assert_eq!(classes(&plain), classes(&turned));
    }

    #[test]
    fn an_arp_rests_while_its_chords_rest() {
        let piece = Piece::parse("[a]\nbars 2\nchords: [c3 e3 g3]:16 -:16\narp: 1 2 3 4").unwrap();
        let heard = arp_notes(&piece, 1, 32);
        assert_eq!(heard.len(), 16);
        assert!(heard.iter().all(|(step, _)| *step < 16));
    }

    /// The names of the sections played, pass after pass.
    fn sections_played(piece: &Piece, seed: u64, passes: usize) -> Vec<String> {
        let mut playhead = Playhead::seeded(seed);
        let mut events = Events::new();
        let mut names = Vec::new();
        while names.len() < passes {
            playhead.advance(piece, &mut events);
            if playhead.sounding.1 == 0 {
                names.push(piece.sections[playhead.sounding.0].name.clone());
            }
        }
        names
    }

    #[test]
    fn the_order_is_followed_and_a_choice_is_made_afresh_each_time_round() {
        let piece = Piece::parse(
            "play intro a*2 b|c
             loop a
             [intro]
             bars 1
             [a]
             bars 1
             [b]
             bars 1
             [c]
             bars 1",
        )
        .unwrap();
        let played = sections_played(&piece, 3, 31);
        assert_eq!(played[0], "intro");
        // After the intro: a, a, then b or c, for ever.
        for round in played[1..].chunks(3) {
            assert_eq!(&round[..2], ["a", "a"]);
            assert!(round[2] == "b" || round[2] == "c");
        }
        let (b, c) = (
            played.iter().filter(|name| *name == "b").count(),
            played.iter().filter(|name| *name == "c").count(),
        );
        assert!(
            b > 0 && c > 0,
            "ten rounds played b {b} times and c {c} times"
        );
        // The seed decides, and decides the same way twice.
        assert_eq!(played, sections_played(&piece, 3, 31));
        assert_ne!(played, sections_played(&piece, 4, 31));
    }

    #[test]
    fn what_is_to_come_is_read_past_the_end_of_a_section_without_drawing_it() {
        let piece = Piece::parse(
            "tempo 120
             play a b|c
             [a]
             bars 1
             [b]
             bars 1
             [c]
             bars 1",
        )
        .unwrap();
        // The steps that start in the time to come, by section and place.
        let ahead = |playhead: &Playhead, seconds: f64| {
            let mut read = Vec::new();
            playhead.ahead(&piece, seconds, |section, step| {
                read.push((section.name.as_str(), step));
            });
            read
        };
        let mut playhead = Playhead::seeded(3);
        let mut events = Events::new();
        // Before the first step no section is picked, and nothing is read.
        assert!(ahead(&playhead, 1.0).is_empty());
        // A step is an eighth of a second. Four steps into the section,
        // half a second is its next four, and no time at all is nothing.
        for _ in 0..4 {
            playhead.advance(&piece, &mut events);
        }
        let within = [("a", 4), ("a", 5), ("a", 6), ("a", 7)];
        assert_eq!(ahead(&playhead, 0.5), within);
        assert!(ahead(&playhead, 0.0).is_empty());
        // Two steps from its end, half a second goes past it: into both
        // of the sections that may follow, neither being picked yet.
        for _ in 4..14 {
            playhead.advance(&piece, &mut events);
        }
        let past = [("a", 14), ("a", 15), ("b", 0), ("b", 1), ("c", 0), ("c", 1)];
        assert_eq!(ahead(&playhead, 0.5), past);
        // Told to stay, what follows the section is the section.
        playhead.stay(true);
        let again = [("a", 14), ("a", 15), ("a", 0), ("a", 1)];
        assert_eq!(ahead(&playhead, 0.5), again);
        playhead.stay(false);
        // Its last step played, the section that follows is picked: that
        // one alone is read, from its start.
        for _ in 14..16 {
            playhead.advance(&piece, &mut events);
        }
        let picked = piece.sections[playhead.section].name.as_str();
        assert!(picked == "b" || picked == "c");
        assert_eq!(ahead(&playhead, 0.25), [(picked, 0), (picked, 1)]);
    }

    #[test]
    fn a_track_with_versions_plays_one_of_them_whole_each_pass() {
        let piece = Piece::parse(
            "[a]
             bars 1
             lead: a4:8 a4:8
             or: c5:8 c5:8
             or: -:16",
        )
        .unwrap();
        let mut playhead = Playhead::seeded(5);
        let mut events = Events::new();
        let mut passes: Vec<Vec<i32>> = Vec::new();
        for step in 0..16 * 40 {
            playhead.advance(&piece, &mut events);
            if step % 16 == 0 {
                passes.push(Vec::new());
            }
            for event in events.iter() {
                if let Event::Note { note, .. } = event {
                    passes.last_mut().unwrap().push(*note);
                }
            }
        }
        // Never a mixture: a pass is one version from start to end.
        for pass in &passes {
            assert!(
                *pass == [69, 69] || *pass == [72, 72] || pass.is_empty(),
                "a pass played {pass:?}"
            );
        }
        // All three are heard over forty passes.
        for wanted in [vec![69, 69], vec![72, 72], vec![]] {
            assert!(passes.contains(&wanted), "never played {wanted:?}");
        }
    }

    #[test]
    fn a_piece_that_offers_no_choice_plays_the_same_whatever_the_seed() {
        let piece = Piece::parse(PIECE).unwrap();
        let play = |seed: u64| {
            let mut playhead = Playhead::seeded(seed);
            let mut events = Events::new();
            let mut heard = Vec::new();
            for _ in 0..200 {
                playhead.advance(&piece, &mut events);
                heard.extend(events.iter().copied());
            }
            heard
        };
        assert_eq!(play(1), play(999));
    }

    const THREE: &str = "
        tempo 120
        [a]
        bars 1
        strings: [d3 a3 f4]:16
        [b]
        bars 1
        lead: a4:16
        [c]
        bars 1
        lead: c5:16
    ";

    /// The sections that start over the next `steps` steps, by name.
    fn started(playhead: &mut Playhead, piece: &Piece, steps: usize) -> Vec<String> {
        let mut events = Events::new();
        let mut names = Vec::new();
        for _ in 0..steps {
            playhead.advance(piece, &mut events);
            if playhead.sounding.1 == 0 {
                names.push(piece.sections[playhead.sounding.0].name.clone());
            }
        }
        names
    }

    #[test]
    fn a_playhead_told_to_stay_plays_its_section_again_until_it_is_let_go() {
        let piece = Piece::parse(THREE).unwrap();
        let mut playhead = Playhead::new();
        // Through the first section and four steps into the second.
        assert_eq!(started(&mut playhead, &piece, 16 + 4), ["a", "b"]);
        assert!(!playhead.stays());

        // Told to stay, it plays that section again and again.
        playhead.stay(true);
        assert!(playhead.stays());
        assert_eq!(started(&mut playhead, &piece, 16 * 3), ["b", "b", "b"]);
        assert_eq!((playhead.section, playhead.step), (1, 4));

        // Let go, it finishes the pass it is in and moves on as the piece
        // is ordered: nothing is cut short.
        playhead.stay(false);
        assert_eq!(started(&mut playhead, &piece, 16 * 2), ["c", "a"]);
    }

    #[test]
    fn a_playhead_goes_to_a_section_and_carries_on_from_there() {
        let piece = Piece::parse(THREE).unwrap();
        let mut playhead = Playhead::new();
        let mut events = Events::new();
        for _ in 0..5 {
            playhead.advance(&piece, &mut events);
        }
        assert_eq!(playhead.sounding(), (0, 4));

        // The next step played is the first of the section asked for.
        assert!(playhead.go_to(&piece, 2));
        playhead.advance(&piece, &mut events);
        assert_eq!(playhead.sounding(), (2, 0));
        let heard: Vec<Event> = events.iter().copied().collect();
        // What the section left was holding is let go, before anything
        // of the new one: its strings would ring on under a section
        // that writes none.
        let let_go = heard
            .iter()
            .position(|event| matches!(event, Event::Chord { count: 0, .. }));
        let note = heard
            .iter()
            .position(|event| matches!(event, Event::Note { note: 72, .. }));
        assert!(let_go.is_some() && note.is_some(), "{heard:?}");
        assert!(let_go < note, "{heard:?}");
        // Only once: the steps after it are the section's own.
        playhead.advance(&piece, &mut events);
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::Chord { .. })));

        // From there the piece goes on in its order: after the last
        // section, back to the first.
        assert_eq!(started(&mut playhead, &piece, 16), ["a"]);

        // A section that does not exist is nowhere to go.
        assert!(!playhead.go_to(&piece, 3));
        assert_eq!(playhead.section, 0);

        // Gone to and told to stay: that section, again and again.
        assert!(playhead.go_to(&piece, 1));
        playhead.stay(true);
        assert_eq!(started(&mut playhead, &piece, 16 * 3), ["b", "b", "b"]);
    }

    #[test]
    fn the_lines_are_listed_in_the_order_they_are_counted_in() {
        // The engine keeps a line's player at the place of its layer.
        for (place, layer) in Layer::ALL.into_iter().enumerate() {
            assert_eq!(layer.place(), place, "{}", layer.name());
        }
    }

    #[test]
    fn a_piece_says_what_plays_a_line_that_names_an_instrument() {
        let piece = Piece::parse(
            "key a minor\n[sound lead]\ninstrument sampled cello\n\
             [sound lead2]\ninstrument sampled cello or vibes\n\
             [sound bass]\ninstrument bowl\n\
             [part one]\ninstrument sampled harp\nloops 2\nregister c4 c6\nloop 10 13\nhold 1 2\nrelease 0.3 0.5\n\
             [a]\nbars 1\nlead: a4:16\nlead2: c5:16\nbass: a1:16\nsequence: a3:16",
        )
        .unwrap();
        // Without a bank: the part on its stand-in, each line on what it
        // chose, or on its synthesiser. A line that names nothing is not
        // listed.
        let players = piece.players(None, 48_000);
        let said: Vec<(&str, &str, &str)> = players
            .iter()
            .map(|(name, asked, playing)| (*name, asked.as_str(), playing.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                ("one", "sampled harp", "pluck"),
                ("bass", "bowl", "bowl"),
                ("lead", "sampled cello", "its synthesiser"),
                ("lead2", "sampled cello", "vibes"),
            ]
        );
        // The instrument of a line is cast with the engine: a piece that
        // changes it cannot take the place of the one playing.
        let other = Piece::parse(
            "key a minor\n[sound lead]\ninstrument sampled viola\n\
             [sound lead2]\ninstrument sampled cello or vibes\n\
             [sound bass]\ninstrument bowl\n\
             [part one]\ninstrument sampled harp\nloops 2\nregister c4 c6\nloop 10 13\nhold 1 2\nrelease 0.3 0.5\n\
             [a]\nbars 1\nlead: a4:16\nlead2: c5:16\nbass: a1:16\nsequence: a3:16",
        )
        .unwrap();
        assert!(!other.keeps_loops_of(&piece));
        assert!(piece.keeps_loops_of(&piece.clone()));
    }

    #[test]
    fn a_chord_that_starts_over_a_bass_note_it_lacks_is_found() {
        let read = |chords: &str, bass: &str| {
            Piece::parse(&format!("[a]\nbars 4\n{chords}\nbass: {bass}"))
                .unwrap()
                .bass_off_chord()
        };
        let two = "strings: [a2 c3 e3]:32 [f2 a2 c3]:32";
        // On the chord at each start: looked at, and nothing found.
        assert_eq!(read(two, "a1:32 f1:32"), (Vec::new(), 2));
        // Any note of the chord will do, in any octave.
        assert_eq!(read(two, "e2:32 c2:32"), (Vec::new(), 2));
        // Where the bass walks after the start is not looked at.
        assert_eq!(read(two, "a1:8 b1:8 a1:16 f1:8 g1:24"), (Vec::new(), 2));
        // A rest under the start of a chord: no bass to look at.
        assert_eq!(read(two, "a1:32 -:8 f1:24"), (Vec::new(), 1));
        // G under F, A and C.
        let off = |bar, times| OffChord {
            section: "a".to_string(),
            bar,
            bass: "g1".to_string(),
            chord: "[f2 a2 c3]".to_string(),
            times,
        };
        assert_eq!(read(two, "a1:32 g1:32"), (vec![off(3, 1)], 2));
        // The same under a harmony nothing plays.
        let silent = "chords: [a2 c3 e3]:32 [f2 a2 c3]:32";
        assert_eq!(read(silent, "a1:32 g1:32"), (vec![off(3, 1)], 2));
        // Tracks shorter than the section come round, as they are
        // played: the same chord over the same note is said once, with
        // how often and the first bar.
        let round = "strings: [a2 c3 e3]:16 [f2 a2 c3]:16";
        assert_eq!(read(round, "a1:16 g1:16"), (vec![off(2, 2)], 4));
        assert_eq!(read(round, "a1:16 f1:16 a1:16 g1:16"), (vec![off(4, 1)], 4));
        // A section that writes no chords is not looked at.
        let bare = Piece::parse("[a]\nbars 1\nbass: g1:16").unwrap();
        assert_eq!(bare.bass_off_chord(), (Vec::new(), 0));
    }

    #[test]
    fn a_note_a_take_adds_a_semitone_from_another_is_found() {
        let lead = |notes: &[(usize, usize, i32)]| Track {
            marks: notes
                .iter()
                .map(|(at, steps, note)| Mark {
                    at: *at,
                    steps: *steps,
                    velocity: 0.6,
                    what: What::Note {
                        layer: Layer::Lead,
                        note: *note,
                        slide: false,
                    },
                })
                .collect(),
            length: 16,
        };
        // An E and a G over a chord of C, and a second version that
        // slips something between them.
        let with = |second: &[(usize, usize, i32)], takes: usize| {
            let text = "tempo 100\n[a]\nbars 1\nstrings: [c3 g3 c4 e4]:16\nlead: e5:12 g5:4";
            let mut piece = Piece::parse(text).unwrap();
            let line = &mut piece.sections[0].tracks[1];
            line.versions.push(lead(second));
            line.takes = takes;
            piece
        };
        let passing = [(0, 6, 76), (6, 6, 77), (12, 4, 79)];
        // An F: a minor ninth above the E of the strings, for six steps.
        let found = with(&passing, 2).added_by_takes(4);
        assert_eq!(
            found,
            [AddedNote {
                section: "a".to_string(),
                bar: 1,
                line: "lead",
                note: "f5".to_string(),
                against: ("strings", "e4".to_string()),
                above: true,
                steps: 6,
                seconds: 0.9,
                takes: (1, 2),
            }]
        );
        // Not when a longer meeting is asked for.
        assert!(with(&passing, 2).added_by_takes(7).is_empty());
        // A second version the piece wrote is not a take.
        assert!(with(&passing, 1).added_by_takes(1).is_empty());
        // A take that only says the E twice adds nothing.
        let twice = [(0, 6, 76), (6, 6, 76), (12, 4, 79)];
        assert!(with(&twice, 2).added_by_takes(1).is_empty());
        // A B is a major seventh above the C of the strings, and an F
        // sharp a tone above their E: neither is looked for.
        for note in [71, 78] {
            let other = [(0, 6, 76), (6, 6, note), (12, 4, 79)];
            assert!(with(&other, 2).added_by_takes(1).is_empty(), "{note}");
        }
        // A note added under another is found as well: a B under the C.
        let under = with(&[(0, 6, 76), (6, 6, 47), (12, 4, 79)], 2).added_by_takes(4);
        assert_eq!(under.len(), 2, "{under:?}");
        assert!(under
            .iter()
            .all(|added| { added.note == "b2" && !added.above && added.against.0 == "strings" }));
        assert_eq!(
            [&under[0].against.1, &under[1].against.1],
            ["c3", "c4"],
            "{under:?}"
        );
    }

    #[test]
    fn a_track_that_comes_round_with_nothing_else_left_to_start_is_found() {
        let read = |section: &str| Piece::parse(section).unwrap().comes_round();
        // A last chord, a last note, and a kick written four bars long in
        // a section of eight: its three strokes are heard a second time.
        let close = "[close]\nbars 8\nstrings: [d3 a3 d4]:52 -:76\nlead: d4:44 -:84\n";
        let short = "kick: X.......x....... X............... ................ ................";
        let kick = [ComesRound {
            section: "close".to_string(),
            track: "kick",
            bars: 4.0,
            of: 8,
            bar: 5,
            plays: 3,
            how: Round::Alone,
        }];
        assert_eq!(read(&format!("{close}{short}")), kick);
        // A chord held under it to the end has still started nothing
        // since: the strokes come back under it as it dies.
        let held = close.replace(":52 -:76", ":128");
        assert_eq!(read(&format!("{held}{short}")), kick);
        // Written for all eight bars, the grid does not come round.
        assert!(read(&format!("{close}{short} {}", "................ ".repeat(4))).is_empty());
        // A pattern of a bar comes round the same way, and is said with
        // how short it is beside its section: that is what tells it from
        // a slip.
        let hat = read(&format!("{close}hat: x.x.x.x.x.x.x.x."));
        assert_eq!(hat.len(), 1);
        assert_eq!((hat[0].bars, hat[0].of, hat[0].bar), (1.0, 8, 2));
        assert_eq!((hat[0].plays, hat[0].how), (56, Round::Alone));
        // While another track still has a note to start, nothing is said:
        // here the lead's last note starts in the last bar.
        let busy = "[a]\nbars 4\nlead: d4:16 e4:16 f4:16 g4:16\nhat: x.x.x.x.x.x.x.x.";
        assert!(read(busy).is_empty());
        // Nor when the track comes round on the very step of that note.
        let together = "[a]\nbars 2\nlead: d4:16 e4:16\nkick: x...............";
        assert!(read(together).is_empty());
        // Two patterns that both go on to the end: neither is alone.
        let two = "[a]\nbars 4\nlead: d4:16 -:48\nkick: x.......x.......\nhat: x.x.x.x.x.x.x.x.";
        assert!(read(two).is_empty());
        // An arpeggiator plays for as long as its chords sound.
        let arp = "[a]\nbars 4\nchords: [a2 c3 e3]:64\narp: 1 2 3 2\nkick: x...............";
        assert!(read(arp).is_empty());
        // A track alone in its section has nothing to fall silent.
        assert!(read("[a]\nbars 4\nkick: x...............").is_empty());
        // A section counted finer than a sixteenth keeps its bars.
        let fine = "[a]\nbars 4\nlead: d4:4/3 e4:4/3 f4:4/3 -:60\nkick: x...............";
        let found = read(fine);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].bars, found[0].of, found[0].bar), (1.0, 4, 2));
        assert_eq!(found[0].plays, 3);
    }

    #[test]
    fn a_track_whose_length_does_not_divide_its_section_is_found() {
        let read = |section: &str| Piece::parse(section).unwrap().comes_round();
        // Three bars in a section of eight: the third pass is cut after
        // two bars, and starts two of the track's three notes.
        let found = read("[a]\nbars 8\nstrings: [a2 c3 e3]:16\nlead: d4:16 e4:16 f4:16");
        assert_eq!(
            found,
            [ComesRound {
                section: "a".to_string(),
                track: "lead",
                bars: 3.0,
                of: 8,
                bar: 7,
                plays: 2,
                how: Round::Cut { bars: 2.0 },
            }]
        );
        // A bar and a half in four bars, counted finer or not.
        for lead in ["d4:8 e4:16", "d4:8 e4:4/3 e4:4/3 e4:4/3 -:12"] {
            let found = read(&format!(
                "[a]\nbars 4\nstrings: [a2 c3 e3]:16\nlead: {lead}"
            ));
            assert_eq!(found.len(), 1, "{lead}: {found:?}");
            assert_eq!((found[0].bars, found[0].bar), (1.5, 4), "{lead}");
            assert_eq!(found[0].how, Round::Cut { bars: 1.0 }, "{lead}");
        }
        // Cut short, and alone when it comes round: said twice, since
        // they are two things to hear.
        let both = read("[a]\nbars 6\nlead: d4:16 -:80\nkick: x............... ................ ................ ................");
        let how: Vec<Round> = both.iter().map(|found| found.how).collect();
        assert_eq!(how, [Round::Cut { bars: 2.0 }, Round::Alone]);
        assert!(both.iter().all(|found| found.bar == 5 && found.plays == 1));
        // A length that divides the section's is only a pattern.
        assert!(read("[a]\nbars 8\nstrings: [a2 c3 e3]:16\nlead: d4:16 e4:16").is_empty());
    }

    #[test]
    fn the_last_thing_a_piece_writes_is_found_where_its_seed_plays_it() {
        // A bar of strings, then two bars at 120: the sequence comes
        // round to the end, and its last note is the last thing struck.
        let piece = Piece::parse(PIECE).unwrap();
        let once = piece.ending(1, 1).expect("a last note");
        assert_eq!(
            once,
            Ending {
                starts: 2.0 + 30.0 * 0.125,
                lasts: 6.0,
                section: "main".to_string(),
                bar: 2,
                track: "sequence",
            }
        );
        // Twice through: the piece comes back to its loop point, and the
        // last note is that much later.
        let twice = piece.ending(2, 1).unwrap();
        assert_eq!((twice.starts, twice.lasts), (9.75, 10.0));
        // A chord of the strings or of the pad, and a drum stroke, are
        // things written that start; a silence is not.
        let last = |tracks: &str| {
            let ending = Piece::parse(&format!("tempo 120\n[a]\nbars 2\n{tracks}"))
                .unwrap()
                .ending(1, 1)?;
            Some((ending.track, ending.starts))
        };
        assert_eq!(
            last("lead: d4:8 -:24\nstrings: [a2 c3 e3]:16 [f2 a2 c3]:8 -:8"),
            Some(("strings", 2.0))
        );
        assert_eq!(
            last("lead: d4:8 -:24\npad: [a2 c3 e3]:20 a3:4 -:8"),
            Some(("pad", 2.5))
        );
        assert_eq!(
            last("lead: d4:8 -:24\nkick: x............... ..x............."),
            Some(("kick", 2.25))
        );
        assert_eq!(
            last("lead: d4:8 -:8 e4:4/3 e4:4/3 e4:4/3 -:12"),
            Some(("lead", 2.0 + 8.0 / 3.0 * 0.125))
        );
        // The arpeggiator's notes are the sequence's.
        assert_eq!(
            last("chords: [a2 c3 e3]:24 -:8\narp: 1 2 3 2"),
            Some(("sequence", 23.0 * 0.125))
        );
        // Nothing written, nothing found; and a piece with no sections
        // has no end to be played to.
        assert_eq!(last("wind 0.5"), None);
        let cast = "[part body]\nloops 4\nregister c3 c6\nlevel 0.14\nloop 22 41\nhold 2.5 6\nattack 0.6 1.3\nrelease 1.5 2.6";
        assert_eq!(Piece::parse(cast).unwrap().ending(1, 1), None);
        // Where the order offers a choice, the seed picks as it does when
        // the piece is played: the ending is that of the section played.
        let choice = Piece::parse(
            "tempo 120
             play a b|c
             [a]
             bars 1
             lead: d4:16
             [b]
             bars 1
             lead: d4:4 -:12
             [c]
             bars 1
             kick: ........x.......",
        )
        .unwrap();
        let mut met = [false; 2];
        for seed in 0..16 {
            let ending = choice.ending(1, seed).unwrap();
            // What an engine cast from that seed plays second.
            let mut playhead = Playhead::cast_from(seed);
            let mut events = Events::new();
            for _ in 0..17 {
                playhead.advance(&choice, &mut events);
            }
            let played = &choice.sections[playhead.sounding().0].name;
            assert_eq!(&ending.section, played, "seed {seed}");
            let (track, starts) = if played == "b" {
                ("lead", 2.0)
            } else {
                ("kick", 3.0)
            };
            assert_eq!(
                (ending.track, ending.starts),
                (track, starts),
                "seed {seed}"
            );
            met[usize::from(played == "c")] = true;
        }
        assert_eq!(met, [true, true]);
    }

    #[test]
    fn the_sections_a_piece_plays_are_found_where_its_seed_plays_them() {
        // Two bars at 120, a bar at 60, and the first again: four
        // seconds each. A stroke of any drum is the drums.
        let piece = Piece::parse(
            "tempo 120
             play a b a
             [a]
             bars 2
             lead: d4:16 e4:16
             kick: x...............
             hat: ..x.............
             [b]
             tempo 60
             bars 1
             strings: [a2 c3 e3]:16
             bass: -:16",
        )
        .unwrap();
        let played = piece.played(1, 1);
        let said: Vec<(&str, f64, f64)> = played
            .iter()
            .map(|passage| (passage.section.as_str(), passage.starts, passage.seconds))
            .collect();
        assert_eq!(said, [("a", 0.0, 4.0), ("b", 4.0, 4.0), ("a", 8.0, 4.0)]);
        assert_eq!(played[0].plays, ["lead", "drums"]);
        // A track of silence plays nothing.
        assert_eq!(played[1].plays, ["strings"]);
        assert_eq!(played[2].plays, played[0].plays);
        // Twice through, the piece comes round from its loop point.
        assert_eq!(piece.played(2, 1).len(), 6);
        // A section played twice running is two sections played.
        let twice = Piece::parse("tempo 120\nplay a a\n[a]\nbars 1\nlead: d4:16").unwrap();
        let starts: Vec<f64> = twice.played(1, 1).iter().map(|p| p.starts).collect();
        assert_eq!(starts, [0.0, 2.0]);
        // Where the tempo moves, each step is as long as it is there:
        // the section that follows starts where the piece says the
        // first one ends.
        let moves = Piece::parse(
            "tempo 120\nplay a b\n[a]\nbars 2\ntempo: 120 > 60\nlead: d4:16 e4:16\n[b]\nbars 1\nlead: d4:16",
        )
        .unwrap();
        let played = moves.played(1, 1);
        assert!(played[0].seconds > 4.5, "{played:?}");
        assert!((played[1].starts - played[0].seconds).abs() < 1e-9);
        assert!(
            (played[1].starts + played[1].seconds - moves.pass_seconds(1).unwrap()).abs() < 0.01
        );
        // Where the order offers a choice, the seed picks as it does
        // when the piece is played.
        let choice = Piece::parse(
            "tempo 120\nplay a b|c\n[a]\nbars 1\nlead: d4:16\n[b]\nbars 1\nbass: d2:16\n[c]\nbars 1\nkick: x...............",
        )
        .unwrap();
        let mut met = [false; 2];
        for seed in 0..16 {
            let played = choice.played(1, seed);
            let ending = choice.ending(1, seed).unwrap();
            assert_eq!(played[1].section, ending.section, "seed {seed}");
            let plays = if ending.section == "b" {
                "bass"
            } else {
                "drums"
            };
            assert_eq!(played[1].plays, [plays], "seed {seed}");
            met[usize::from(ending.section == "c")] = true;
        }
        assert_eq!(met, [true, true]);
        // What is cast and not written has no sections to play.
        let cast = "[part body]\nloops 4\nregister c3 c6\nlevel 0.14\nloop 22 41\nhold 2.5 6\nattack 0.6 1.3\nrelease 1.5 2.6";
        assert!(Piece::parse(cast).unwrap().played(1, 1).is_empty());
    }
}
