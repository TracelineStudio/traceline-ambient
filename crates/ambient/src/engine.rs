//! The engine: the clock and the mixing desk.
//!
//! It composes nothing. The score says who plays, the conductor says which
//! notes and when, the atmosphere says in what mood; the engine asks them,
//! frame by frame, and mixes what the voices answer. Everything in this
//! file is about *how it sounds together*: levels, the reverberation send,
//! the bed of air, the fade-in.

use crate::atmosphere::{Atmosphere, Place};
use crate::band::{Band, Bass, ReadingBand};
use crate::cloud::{self, Cloud};
use crate::conductor::{nearest_to_hold, rubbing, Conductor, Notes};
use crate::dsp::{flatten, Filter, Pink, Squeeze};
use crate::events::Events;
use crate::groove::Drum;
use crate::groove::{self, Groove, Keyboard, Rules, StepClock};
use crate::heard::{self, Heard};
use crate::instrument::Instrument;
use crate::machines::{
    equalised, Box1, Echo, Machines, ECHO_RINGS_SECONDS, EQ_WIDTH, MIX_GLIDE_SECONDS,
};
use crate::outboard::PartPlayer;
use crate::piece::{
    Aim, DrumKit, Event, Home, Layer, Like, Patch, Piece, Played, Playhead, Sounds, CHORD,
};
use crate::piece::{DULLS, THINS};
use crate::place::{PlaceFade, PlaceSound};
use crate::reading;
use crate::reading_score::{ReadingScore, ScoreTexture};
use crate::reverb::{Early, Reverb, Shimmer};
use crate::rng::Rng;
use crate::score::{self, LoopVoiceSpec, Score};
use crate::soundfont::{self, RecordedDrum, SoundBank};
use crate::spatial::{Orbit, Pair};
use crate::tuning::Tuning;
use crate::voice::{midi_to_hz, LoopVoice, Sustained};
use std::{fmt, mem::MaybeUninit, ops::RangeInclusive};

const SAMPLE_RATES: RangeInclusive<u32> = 8_000..=384_000;

/// Frames between two updates of the slow state. Counted from the first
/// frame ever rendered, never from the start of a block, which is what
/// makes the output independent of how the caller slices it.
const CONTROL_FRAMES: u64 = 32;

/// The level of the bed of air under everything: faint noise between 400 Hz
/// and 8 kHz that swells and ebbs. Held tones alone are too clean to sound
/// recorded. The band rolls off at 8 kHz because above it noise reads as
/// hiss rather than as air.
const AIR_LEVEL: f32 = 0.075;

/// How much of the voices is heard directly, and how much of the
/// reverberation's answer.
const DRY: f32 = 0.7;
const WET: f32 = 0.28;

/// How long the sound takes to rise from silence as it starts, unless a
/// piece says its own; see `Piece::rise`.
const FADE_IN_SECONDS: f64 = 4.0;

/// How much of the bed of air is kept under a band.
const BAND_AIR: f32 = 0.4;

/// The most the reverberation may come back louder than what it is fed,
/// as a ratio of energies: 14.5 dB, what it returns of a held note on
/// average. It was 17 dB, followed over three seconds and turned down by
/// ten decibels at the most: a low held note on a resonance, which then
/// came back up to 28 dB louder, was through before the return had moved,
/// and was still over once it had. The reverberation's lines have since
/// been respaced and the worst is 21 dB: see
/// `how_unevenly_low_held_notes_come_back` in its tests for the measure.
///
/// A reverberation answers held tones unevenly. A note that sits on one of
/// its resonances comes back many times louder than its neighbour, so a
/// piece whose root lands on one was up to 10 dB louder than another, and
/// near clipping. The engine therefore follows the energy going in and the
/// energy coming out over several seconds, and turns the return down when
/// it passes this ceiling. It never turns it up: a passage that draws
/// little reverberation is left as dry as it is.
const RETURN_CEILING: f32 = 28.0;

/// The dip cut into the low middle of the mix: its centre in hertz, how
/// wide it is, and how much it takes out at the centre (0.44 is 5 dB).
///
/// Sustained synthesisers pile their energy up between 250 and 700 Hz,
/// where it crowds the bass below and veils the top above. Records of
/// this music are far leaner there than a plain sum of the voices; taking
/// some of it out is what lets the bass sound deep and the mix open. The
/// lofi band, built on a recorded piano that lives in that range, is left
/// alone. A piece may say how much of it it keeps, with `dip`: recorded
/// instruments have their body there too.
const SCOOP_HERTZ: f32 = 450.0;

/// How sharp the filters are that a section hears the whole piece
/// through, with no peak where they cut, and the seconds they take to
/// get a third of the way to where they are asked to be.
const WHOLE_WIDTH: f32 = 0.707;

/// The seconds of what was just heard that are kept for a section that
/// says a slice of it again: a slice may be half of them long. And the
/// frames a change between saying again and playing on is eased over.
const AGAIN_KEPT_SECONDS: f64 = 8.0;
const AGAIN_EASES: u32 = 64;
const WHOLE_SECONDS: f64 = 0.02;

/// The seconds what comes back from the room and from the echoes takes
/// to get a third of the way to where a section asks it to be.
const BACK_SECONDS: f64 = 0.004;
const SCOOP_WIDTH: f32 = 0.8;
const SCOOP_DEPTH: f32 = 0.44;

/// The level a peak may not pass before the last, soft stage of the
/// output. A peak that would is turned down, with what surrounds it,
/// rather than left to be flattened: a flattened peak is distortion, a
/// lowered one is not. Most of the music never reaches it.
const LIMIT: f32 = 0.85;

/// Seconds for the limiter to let go once a peak has passed.
const LIMIT_RELEASE_SECONDS: f64 = 0.5;

/// Where a flattened peak starts to bend, as a share of the ceiling.
///
/// A piece with drums asks, with `clip`, for the other answer to a peak:
/// what is turned down with a drum's peak is the whole mix, for half a
/// second, and with a drum on every beat the music is heard to dip on
/// every beat. A drum's peak lasts a few milliseconds, and flattened for
/// that long it is not heard as distortion. So up to `clip` decibels of
/// a peak are flattened, the limiter answering only what passes that, and
/// under this knee nothing is touched at all, where the soft stage of a
/// piece without `clip` colours everything a little.
const FLATTEN_KNEE: f32 = 0.75;

/// The level the limiter lets a peak reach when `clip` decibels of it are
/// to be flattened: its usual limit when there are none.
fn reach(clip: f32) -> f32 {
    LIMIT * 10f32.powf(clip / 20.0)
}

/// How much of the tail, an octave up, goes back into the reverberation at
/// a `shimmer` of `1`. The reverberation gives back a held sound some five
/// times as large as it is fed, so that this is a tail that climbs for a
/// few octaves as it dies, and not one that grows.
const SHIMMER_FEED: f32 = 0.16;

/// How loud the room's first echoes are at a `walls` of `1`, beside the
/// reverberation's answer: some 12 dB under a sound that sends a quarter
/// of itself, which is a wall a few steps away.
const EARLY_LEVEL: f32 = 2.0;

/// Seconds over which the two energies are followed.
const RETURN_SECONDS: f64 = 1.0;

/// The furthest the return may be turned down.
const RETURN_FLOOR: f32 = 0.15;

/// Seconds the drone takes to reach the level a new section asks for.
const DRONE_SECTION_SECONDS: f64 = 2.5;
/// How far down the drone has gone, of its level, when it is moved to
/// another tonic: low enough for the move to be unheard.
const DRONE_MOVED: f32 = 0.01;
/// How long the air takes to go down once a piece has ended, in seconds:
/// what the drone takes, so that the two leave together.
const OVER_SECONDS: f64 = DRONE_SECTION_SECONDS;

/// Seconds really played before a place gone near to; see `start_near`.
/// Long enough for a held chord and for the rooms to fill.
const NEAR_SECONDS: f64 = 120.0;

/// Seconds over which a sound left out goes, and one let back in comes
/// back: at once to the ear, and without the click of a switch.
const HEARD_SECONDS: f64 = 0.03;

/// Seconds over which a piece gone straight to comes in; see
/// [`AmbientEngine::start_from`].
const ARRIVE_SECONDS: f64 = 0.1;

/// How much of the drone reaches the reverberation.
const DRONE_SEND: f32 = 0.25;

/// Below this frequency, in hertz, the reverberation is fed less and less.
const SEND_CUT_HERTZ: f64 = 180.0;

/// How fast the mix follows a change of atmosphere, per frame: a shading
/// that jumped would click.
const SHADING_GLIDE: f32 = 0.0002;

/// What kind of music the piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    /// No pulse: loops of different lengths over a drone.
    #[default]
    Ambient,
    /// A tempo and a band: electric piano, bass, drums, a little melody,
    /// through a worn tape.
    Lofi,
    /// A sparse arpeggio on plucked strings, with no recorded instruments.
    Folk,
    /// A straight beat on a synthesised bass and rhythm box.
    Pulse,
}

impl Style {
    /// Exact names for a generated style, in the app, tools or a playlist.
    pub const NAMED: [(&'static str, Self); 4] = [
        ("ambient", Self::Ambient),
        ("lofi", Self::Lofi),
        ("folk", Self::Folk),
        ("pulse", Self::Pulse),
    ];

    /// The generated style that answers to this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, style)| *style)
    }
}

/// The lofi style's players and where they are in the bar.
struct Lofi {
    groove: Groove,
    band: Band,
    reading_band: Option<ReadingBand>,
    events: Events<crate::groove::Event>,
    /// The frame at which the next step falls.
    clock: StepClock,
    /// Whether a written piece keeps the time: the band then plays on the
    /// piece's steps, and each section says who plays.
    driven: bool,
}

/// Players of the four-bar reading grid. Ambient uses only its Action
/// strikes; its free-running loops keep their own time.
enum ReadingVoice {
    Ambient,
    Folk(Box<[LoopVoice; 3]>),
    Pulse(Bass),
}

struct Reading {
    clock: StepClock,
    step: usize,
    step_seconds: f64,
    action: bool,
    drums: [Box1; 2],
    voice: ReadingVoice,
}

impl Reading {
    fn new(style: Style, atmosphere: Atmosphere, mut rng: Rng, rate: f64) -> Option<Self> {
        let (tempo, voice) = match style {
            Style::Ambient => (reading::AMBIENT_TEMPO, ReadingVoice::Ambient),
            Style::Lofi => return None,
            Style::Folk => {
                let strings = Box::new(std::array::from_fn(|index| {
                    LoopVoice::new(
                        &LoopVoiceSpec {
                            loop_index: 0,
                            part: 0,
                            grid: 0,
                            instrument: Instrument::Pluck,
                            stand_in: None,
                            brightness: 0.9,
                            breath: 0.1,
                            vibrato: None,
                            target: 60.0,
                            notes: Notes::Consonant,
                            level: 0.15,
                            shyness: 0.0,
                            period_seconds: 1.0,
                            offset: 0.0,
                            hold_seconds: 0.42,
                            attack_seconds: 0.008,
                            release_seconds: 0.15,
                            detune_cents: 2.0,
                            pan: [-0.20, 0.16, -0.07][index],
                            orbit: None,
                            seed: rng.next_u64(),
                        },
                        rate,
                    )
                }));
                (reading::FOLK_TEMPO, ReadingVoice::Folk(strings))
            }
            Style::Pulse => (reading::PULSE_TEMPO, ReadingVoice::Pulse(Bass::new(rate))),
        };
        Some(Self {
            clock: StepClock::default(),
            step: 0,
            step_seconds: groove::step_seconds(tempo),
            action: atmosphere == Atmosphere::ACTION,
            drums: [Drum::Kick, Drum::Hat].map(|drum| Box1::new(drum, &mut rng, rate as f32)),
            voice,
        })
    }

    fn set_atmosphere(&mut self, atmosphere: Atmosphere) -> Atmosphere {
        self.action = atmosphere == Atmosphere::ACTION;
        if matches!(self.voice, ReadingVoice::Folk(_)) {
            reading::folk_harmony(atmosphere)
        } else {
            atmosphere
        }
    }

    fn control(&mut self, dt: f64, brightness: f32) {
        if let ReadingVoice::Folk(strings) = &mut self.voice {
            for string in strings.iter_mut() {
                string.control(dt, brightness);
            }
        }
    }

    fn tick(
        &mut self,
        frame: u64,
        rate: f64,
        conductor: &Conductor,
        skimming: bool,
        heard: [f32; 3],
    ) -> (f32, f32) {
        if self.clock.due(frame) {
            let step = self.step;
            if !skimming {
                let hits = match &mut self.voice {
                    ReadingVoice::Ambient if self.action => reading::action_hits(step),
                    ReadingVoice::Ambient => [0.0; 2],
                    ReadingVoice::Folk(strings) => {
                        if let Some((voice, degree, touch)) = reading::folk_note(step) {
                            let note = conductor.harmony().note(48, degree);
                            let gain = 0.65 + 0.35 * conductor.fullness() as f32;
                            strings[voice].start(note, rate, touch * gain);
                        }
                        [0.0; 2]
                    }
                    ReadingVoice::Pulse(bass) => {
                        if let Some((degree, touch)) = reading::pulse_note(step) {
                            let note = conductor.harmony().note(36, degree);
                            let gain = 0.10 + 0.065 * conductor.fullness() as f32;
                            bass.play(note, touch * gain, 2.1 * self.step_seconds, 0.0);
                        }
                        reading::pulse_hits(step)
                    }
                };
                for (drum, gain) in self.drums.iter_mut().zip(hits) {
                    if gain > 0.0 {
                        drum.play(gain, 0.0, DrumKit::Dry);
                    }
                }
            }
            self.step = (step + 1) % reading::PHRASE_STEPS;
            self.clock.advance(self.step_seconds * rate);
        }
        if skimming {
            return (0.0, 0.0);
        }
        let drums = heard[2] * self.drums.iter_mut().map(Box1::tick).sum::<f32>();
        match &mut self.voice {
            ReadingVoice::Ambient => (drums, drums),
            ReadingVoice::Folk(strings) => strings.iter_mut().fold((0.0, 0.0), |(l, r), string| {
                let (a, b) = string.tick();
                (l + heard[0] * a, r + heard[0] * b)
            }),
            ReadingVoice::Pulse(bass) => {
                let mono = drums + heard[1] * bass.tick();
                (mono, mono)
            }
        }
    }
}

/// The note a loop plays now. On a written chord, the consonant voices
/// take the chord's notes, so that a loop never holds a note against the
/// bass, and among them one that will not rub against the chords it is
/// held over, `rubbed` being the notes that would; the colour voices keep
/// to the scale, tension being what they are for. Where no chord is
/// written, the conductor's harmony decides alone.
fn note_for(conductor: &Conductor, chord: u16, rubbed: u16, voice: &LoopVoice) -> i32 {
    if chord != 0 && voice.notes == Notes::Consonant {
        nearest_to_hold(voice.target, chord, rubbed)
    } else {
        conductor.note_for(voice.target, voice.notes)
    }
}

/// The notes that would rub against a chord to come while a loop holds the
/// note it starts now: what [`note_for`] keeps a consonant voice from.
///
/// A loop takes its note once and holds it, for seconds, while a section
/// may change chord every bar: a note of the chord of the moment was heard
/// to stand a semitone from the next one, a cello's F taken on D minor
/// and held under A minor. So the steps the note lasts are read ahead:
/// `seconds` is how long it is still held when the next step is played,
/// nothing or less if it is let go before.
///
/// Where the note outlasts its section, every section that may follow is
/// read: see [`Playhead::ahead`]. Allocates nothing: this is asked on the
/// audio path, once a note.
fn rubbed_ahead(written: &Written, seconds: f64) -> u16 {
    let mut rubbed = 0;
    written
        .playhead
        .ahead(&written.piece, seconds, |section, step| {
            rubbed |= rubbing(section.chord_notes(step));
        });
    rubbed
}

/// How long a loop holds a note before it lets it go, in frames.
fn held_frames(voice: &LoopVoice, sample_rate: f64) -> f64 {
    (voice.attack_seconds + voice.hold_seconds) * sample_rate
}

/// How hard a loop strikes one of its notes beside the part's level: by
/// chance, softer or firmer by up to `touch` of it. The chance is the
/// seed's, the loop's and the note's count, and nothing else's: a part
/// that asks for a touch moves no other draw of the piece.
fn touched(touch: f32, seed: u64, index: usize, struck: u32) -> f32 {
    if touch == 0.0 {
        return 1.0;
    }
    let mut rng = Rng::new(seed ^ ((index as u64 + 1) << 32) ^ u64::from(struck));
    1.0 + touch * rng.range(-1.0, 1.0) as f32
}

/// What an engine decides of its whole sound in one frame, and nothing
/// of one sound alone: how far the reverberation's return is turned
/// down, how much the machines and the band are widened, and what the
/// limiter and the stage after it made of each side. An engine that
/// plays one sound of the piece and takes these from the engine that
/// plays them all gives that sound's share of the piece: the shares add
/// up to it.
#[derive(Clone, Copy)]
struct Lead {
    return_gain: f32,
    machines_widened: f32,
    band_widened: f32,
    band_taped: [f32; 2],
    /// What each side came out as, over what it went in as.
    shape: (f32, f32),
}

impl Default for Lead {
    fn default() -> Self {
        Self {
            return_gain: 1.0,
            machines_widened: 0.0,
            band_widened: 0.0,
            band_taped: [1.0; 2],
            shape: (1.0, 1.0),
        }
    }
}

/// What the last stages made of each side of a frame, as a ratio. A side
/// too near silence to divide by is given the limiter's own gain, which
/// is what the ratio tends to there.
fn shape(before: (f32, f32), after: (f32, f32), gain: f32) -> (f32, f32) {
    let side = |before: f32, after: f32| {
        if before.abs() > 1e-9 {
            after / before
        } else {
            gain
        }
    };
    (side(before.0, after.0), side(before.1, after.1))
}

/// Starts a loop's note on whatever plays its part: the voice itself, or
/// the player the part hands its notes to.
fn sound(
    voice: &mut LoopVoice,
    note: i32,
    gain: f32,
    sample_rate: f64,
    players: &mut [Option<PartPlayer>],
) {
    if voice.outboard.is_none() {
        voice.start(note, sample_rate, gain);
    } else if let Some(Some(player)) = players.get_mut(voice.part) {
        player.play(
            note,
            voice.note_level * gain,
            voice.hold_seconds,
            voice.attack_seconds,
            voice.release_seconds,
        );
    }
}

/// How loud a loop starts its note for the loops of its own part that are
/// already sounding: at its own level alone, and softer by the square
/// root of how many they then are, so that a part's loops share its level
/// rather than add to it.
///
/// Loops are cast with lengths that share no measure, so now and then
/// several of a part sound together. A part of long low notes, bowed
/// strings or a pad, then swelled to the loudest thing in its piece:
/// Cloister reached -10 dB for five seconds against a median of -20, its
/// strings alone being eight of those decibels. With this, five notes
/// together are under four decibels above one, where they were seven.
///
/// It is settled as a note starts and never after: a note already held is
/// not turned down when others join it, so nothing is heard to pump. And
/// it counts a part's own loops only: two parts meeting is the piece.
fn among(voices: &[LoopVoice], ringing: &[u64], index: usize, frame: u64) -> f32 {
    let part = voices[index].part;
    let sounding = voices
        .iter()
        .zip(ringing)
        .enumerate()
        .filter(|(other, (voice, until))| *other != index && voice.part == part && **until > frame)
        .count();
    shared(sounding)
}

/// A note's share of its part's level when `sounding` other loops of the
/// part are already heard.
fn shared(sounding: usize) -> f32 {
    1.0 / ((sounding + 1) as f32).sqrt()
}

/// The frame by which a note a loop starts now is over: risen, held and
/// died away.
fn rings_until(voice: &LoopVoice, frame: u64, sample_rate: f64) -> u64 {
    let seconds = voice.attack_seconds + voice.hold_seconds + voice.release_seconds;
    frame + (seconds * sample_rate) as u64
}

/// How hard an instrument is played for a line's note: the level a part
/// would have to ask for, for a note of usual strength on a line at its
/// usual level. Set by measurement, so that a line given an instrument of
/// the bank keeps about the place its synthesiser had in the mix.
const LINE_LEVEL: f32 = 0.25;

/// How much of what an instrument sounds for the strings is let through,
/// beside what a line's is. Their chords are several notes at once, and
/// their level was written for the string machine: a piece that moves it
/// by a curve must still mean what it meant. Set by measurement, on the
/// bank's choir struck at 0.8, so that strings given an instrument keep
/// about the place the string machine had in the mix.
const CHORDS_TRIM: f32 = 0.27;

/// A note of a line waiting for its frame: how many frames away it is,
/// its pitch, how hard it is played and for how many seconds, and
/// whether it is slid into from the note before.
type Waiting = (u32, i32, f32, f64, bool);

/// A written line that an instrument plays in place of its synthesiser.
struct LinePlayer {
    player: PartPlayer,
    /// The notes waiting for their moment, as a note of a synthesiser
    /// does when the piece swings: for each, the frames left to wait,
    /// the note, its strength, and how long it is held, in seconds. A
    /// line holds as many as a chord has notes. What a later step writes
    /// takes the place of whatever still waits.
    next: [Option<Waiting>; CHORD],
    /// Whether what plays the line has a pedal, and so lets a note ring
    /// for as long as the piece's pedal holds it.
    pedal: bool,
    /// What the line's sound block says of it that an instrument can
    /// take: its level, how hard it is struck if that is set apart, its
    /// share of the reverberation, and the times a note takes to rise
    /// and to die away.
    level: f32,
    strike: f32,
    /// How much of what the instrument sounds is let through, on its way
    /// to what [`LinePlayer::asked`] says.
    gain: f32,
    reverb: f32,
    /// How much of that share goes to the room that holds still.
    still: f32,
    /// The cloud of grains laid beside it, as a synthesiser has one: how
    /// much of it is asked for, how much there is on its way there, and
    /// how it is set.
    cloud: Option<Cloud>,
    clouded: f32,
    clouding: f32,
    shape: cloud::Shape,
    attack: f64,
    release: f64,
    /// Its place among the sounds that can be left out, and how much of
    /// it is let through as that changes.
    place: u32,
    heard: f32,
    /// How much of it is let through beside all that: all of it for a
    /// line, and [`CHORDS_TRIM`] for the strings.
    trim: f32,
    /// For a line the piece declares for itself, played by a synthesiser
    /// of its own: how much of it each side takes, which is its place,
    /// and how much of it is fed to the echo. `None` for an instrument,
    /// which stands where it puts itself.
    own: Option<((f32, f32), f32)>,
    /// For such a line, the echo it has to itself, and the time its
    /// sound asks of it in steps: at `0` it is not run, and the line
    /// feeds the machines' echo.
    echo: Option<Echo>,
    delay: f32,
    /// How much of such a line reaches the reverberation at a `reverb`
    /// of `1`: what a machine like it sends.
    send: f32,
    /// How many frames that echo is still run once it is no longer
    /// asked for: see [`ECHO_RINGS_SECONDS`].
    ringing: u32,
    /// For such a line, where it is heard from when the piece is for
    /// headphones: around the listener, where its `pan` puts it. `None`
    /// for loudspeakers, where it stands between the two sides.
    around: Option<Orbit>,
    /// Whether the piece declares the line for itself, under a name of
    /// its own: only such a line moves the instrument that plays it.
    declared: bool,
    /// For an instrument on such a line, moved from where it puts
    /// itself by the block's `pan`: how much of its middle each side
    /// takes, and how much of its width is kept. `None` at a `pan` of 0,
    /// where it is not touched.
    stands: Option<(f32, f32, f32)>,
    /// The equaliser its sound block gives it, whoever plays it; and,
    /// for a line the piece declares for itself, the giving way under
    /// the kick that the five have in the machines' mix.
    mixed: Mixed,
}

/// What the machines' mix does to one of the five, kept by a line that
/// is not mixed there: an equaliser on each side, and for a line of the
/// piece's own its share of the pump.
struct Mixed {
    sample_rate: f32,
    /// Whether it gives way under the kick here, as a line of the
    /// piece's own does. An instrument on one of the five, or on the
    /// strings, never did, and does not.
    gives: bool,
    eq: [Filter; 2],
    hertz: f32,
    /// The share its equaliser is asked to take out at its middle, less
    /// than nothing to add, and where that has got to.
    depth: f32,
    dipping: f32,
    /// The share of the drums' pump it is asked to take, and where that
    /// has got to.
    pump: f32,
    pumping: f32,
}

impl Mixed {
    /// An equaliser at `hertz` raised by `gain` decibels, and a share
    /// `pump` of the pump if it `gives`, with nothing to glide from.
    fn new(hertz: f32, gain: f32, pump: f32, gives: bool, sample_rate: f32) -> Self {
        let mut mixed = Self {
            sample_rate,
            gives,
            eq: [0, 1].map(|_| Filter::new(hertz, EQ_WIDTH, sample_rate)),
            hertz,
            depth: 0.0,
            dipping: 0.0,
            pump: 0.0,
            pumping: 0.0,
        };
        mixed.set(hertz, gain, pump);
        mixed.dipping = mixed.depth;
        mixed.pumping = mixed.pump;
        mixed
    }

    fn set(&mut self, hertz: f32, gain: f32, pump: f32) {
        if hertz != self.hertz {
            self.hertz = hertz;
            for side in &mut self.eq {
                side.set(hertz, EQ_WIDTH, self.sample_rate);
            }
        }
        self.depth = 1.0 - 10f32.powf(gain / 20.0);
        self.pump = if self.gives { pump } else { 0.0 };
    }

    /// One frame of the line through its equaliser, and brought down as
    /// far as `duck`, how far the kick has the mix ducked, asks of it.
    /// A line that asks for neither comes out as it went in, to the bit.
    fn tick(&mut self, (left, right): (f32, f32), duck: f32, glide: f32) -> (f32, f32) {
        self.dipping += (self.depth - self.dipping) * glide;
        self.pumping += (self.pump - self.pumping) * glide;
        let [eq_left, eq_right] = &mut self.eq;
        let left = equalised(eq_left, left, self.dipping);
        let right = equalised(eq_right, right, self.dipping);
        let gives = 1.0 - duck * self.pumping;
        (gives * left, gives * right)
    }
}

impl LinePlayer {
    fn set(&mut self, patch: &Patch) {
        self.level = patch.level;
        self.strike = patch.strike;
        self.reverb = patch.reverb;
        self.still = patch.still;
        self.clouded = patch.cloud;
        self.shape = cloud::Shape::of(patch);
        self.attack = f64::from(patch.attack);
        self.release = f64::from(patch.release);
        self.player.cut_into(patch.slices);
        if self.own.is_some() {
            self.own = Some((crate::machines::panned(patch.pan), patch.echo));
            self.delay = patch.delay;
            self.player.set_patch(patch);
            if let Some(orbit) = &mut self.around {
                orbit.face(crate::machines::seat(patch.pan));
            }
        }
        self.mixed.set(patch.eq, patch.eq_gain, patch.pump);
        self.stands = (self.declared && self.own.is_none() && patch.pan != 0.0)
            .then(|| Self::stood(patch.pan));
    }

    /// Where an instrument stands once moved to `pan`. What its two
    /// sides share, its middle, is shared between them at equal power,
    /// and as much in all as when it is left alone; what sets them
    /// apart, its width, narrows as it goes to one side, where there is
    /// no room for it.
    fn stood(pan: f32) -> (f32, f32, f32) {
        let pan = pan.clamp(-1.0, 1.0);
        let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        let whole = std::f32::consts::SQRT_2;
        (whole * angle.cos(), whole * angle.sin(), 1.0 - pan.abs())
    }

    /// What the strings' sound block says that an instrument can take,
    /// for the one that plays their chords.
    fn set_chords(&mut self, sounds: &Sounds) {
        self.level = sounds.strings_level;
        self.strike = sounds.strings_strike;
        self.reverb = sounds.strings_reverb;
        self.mixed
            .set(sounds.strings_eq, sounds.strings_eq_gain, 0.0);
    }

    /// How hard the line is played. An instrument has no level of its
    /// own: a note struck harder is louder, and brighter with it. So
    /// unless the piece sets the strike apart, the line's level is how
    /// hard it is struck, and nothing else.
    fn struck(&self) -> f32 {
        if self.strike > 0.0 {
            self.strike
        } else {
            self.level
        }
    }

    /// How much of what the instrument sounds is to be let through: the
    /// line's level once its strike is set apart, so that it is a place
    /// in the mix as a synthesiser's is; all of it until then, the level
    /// having been spent on the strike.
    fn asked(&self) -> f32 {
        // A synthesiser is struck as its notes are written, and its
        // level is its place in the mix, as a machine's is.
        if self.strike > 0.0 || self.own.is_some() {
            self.level
        } else {
            1.0
        }
    }
}

/// Where a line stands among the sounds that can be left out.
fn heard_place(layer: Layer) -> u32 {
    match layer {
        Layer::Sequence => heard::SEQUENCE,
        Layer::Bass => heard::BASS,
        Layer::Lead => heard::LEAD,
        Layer::Sequence2 => heard::SEQUENCE2,
        Layer::Lead2 => heard::LEAD2,
        Layer::Named(_) => Heard::line(layer),
    }
}

/// A written piece being played, and the machines that play it.
/// How many strokes of a recorded kit may wait at once for their
/// moment: a stroke waits when it is played late, for a step.
const STROKES: usize = 16;

struct Written {
    piece: Piece,
    reading_score: bool,
    playhead: Playhead,
    machines: Machines,
    /// For each line, in the order of [`Layer::EVERY`], the instrument
    /// that plays it in place of its synthesiser, if the piece names one
    /// that can be played here. A line the piece declares for itself has
    /// no machine: it always has a player here, a synthesiser of its own
    /// if it names no instrument. Each is kept apart from the engine: a
    /// player holds a cloud, and thirteen of them in a row are more than
    /// an engine made on a thread's stack has room for.
    lines: [Option<Box<LinePlayer>>; Layer::MOST],
    /// The instrument that plays the strings' chords in place of the
    /// string machine, if the piece names one that can be played here.
    chords: Option<Box<LinePlayer>>,
    /// The drums played from a recorded kit, each by its place: those
    /// the piece asks for that the bank holds. The machines mix them.
    /// And their strokes still to come, with the frames each waits.
    kit: [Option<Box<RecordedDrum>>; Drum::COUNT],
    strokes: [Option<(i64, Drum, f32)>; STROKES],
    /// The free strings of the engine's piano, which answer under the
    /// pedal to every line that plays it: one piano, whatever the number
    /// of hands. None where no line is played by it.
    answer: Option<crate::piano::Answer>,
    events: Events<crate::piece::Event>,
    next_step: f64,
    /// How many frames the step being sounded lasts; `0` before the first.
    step_frames: f64,
    /// Whether the machines are away from the piece's own settings because
    /// a curve moved them: they are then set again on every control tick,
    /// and once more after the last curve, to bring them home.
    curved: bool,
}

/// How voices are placed around the listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spatial {
    /// Each voice holds a fixed place between left and right. Sounds right
    /// on loudspeakers and on headphones.
    #[default]
    Stereo,
    /// Each voice slowly circles the listener's head. For headphones only:
    /// on loudspeakers it merely colours the sound.
    Binaural,
}

/// What the host negotiated for a score renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSpec {
    sample_rate: u32,
    seed: u64,
    spatial: Spatial,
}

/// The host requested a sample rate the score renderer does not support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSpecError {
    /// Requested frames per second.
    pub sample_rate: u32,
}

impl fmt::Display for RenderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "sample rate {} Hz is not supported: use {}–{} Hz",
            self.sample_rate,
            SAMPLE_RATES.start(),
            SAMPLE_RATES.end()
        )
    }
}

impl std::error::Error for RenderSpecError {}

impl RenderSpec {
    /// Validates the output rate in Hz without clamping or allocating.
    pub fn new(sample_rate: u32, seed: u64, spatial: Spatial) -> Result<Self, RenderSpecError> {
        if !SAMPLE_RATES.contains(&sample_rate) {
            return Err(RenderSpecError { sample_rate });
        }
        Ok(Self {
            sample_rate,
            seed,
            spatial,
        })
    }

    /// Negotiated output frames per second.
    pub fn sample_rate(self) -> u32 {
        self.sample_rate
    }

    /// The exact 64-bit seed, without narrowing or hashing.
    pub fn seed(self) -> u64 {
        self.seed
    }

    /// Fixed stereo placement or binaural placement for headphones.
    pub fn spatial(self) -> Spatial {
        self.spatial
    }

    pub(crate) fn config(self) -> AmbientConfig {
        AmbientConfig {
            sample_rate: self.sample_rate,
            seed: self.seed,
            spatial: self.spatial,
            ..AmbientConfig::default()
        }
    }
}

impl TryFrom<(u32, u64, Spatial)> for RenderSpec {
    type Error = RenderSpecError;

    fn try_from((sample_rate, seed, spatial): (u32, u64, Spatial)) -> Result<Self, Self::Error> {
        Self::new(sample_rate, seed, spatial)
    }
}

/// What defines a piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmbientConfig {
    /// The piece itself: the same seed always plays the same music.
    pub seed: u64,
    /// The kind of music. The atmosphere, the intensity and the density
    /// mean the same in every style.
    pub style: Style,
    /// Frames per second of the output; clamped to 8 000 – 384 000.
    pub sample_rate: u32,
    /// How the piece is placed in space. The notes are the same either way.
    pub spatial: Spatial,
    /// The mood the piece starts in.
    pub atmosphere: Atmosphere,
    /// From `0` (calm, bright, sparse) to `1` (tense, dark, full); `0.5`
    /// leaves the atmosphere as it is.
    pub intensity: f32,
    /// How full the piece is, from `0` (the drone and a note now and then)
    /// to `1` (every loop playing, phrases and arpeggio included); `0.5`
    /// lets the piece's own tides decide.
    pub density: f32,
}

impl Default for AmbientConfig {
    fn default() -> Self {
        Self {
            seed: 1,
            style: Style::default(),
            sample_rate: 48_000,
            spatial: Spatial::default(),
            atmosphere: Atmosphere::default(),
            intensity: 0.5,
            density: 0.5,
        }
    }
}

/// An endless piece of ambient music, rendered on demand.
pub struct AmbientEngine {
    sample_rate: f64,
    frame: u64,
    conductor: Conductor,
    voices: Vec<LoopVoice>,
    /// The drone's layers, each with its place in the mix, its level as it
    /// glides, and the level it glides towards.
    drone: Vec<Sustained>,
    drone_gain: Vec<f32>,
    drone_level: Vec<f32>,
    drone_target: Vec<f32>,
    /// The tonic the drone is tuned on, as a pitch class, how far from it
    /// each layer sits, and the tuning they are placed in: what it takes
    /// to move the drone when a section names another key.
    drone_root: i32,
    drone_notes: Vec<i32>,
    drone_tuning: Tuning,
    /// The key the piece names, and the one the harmony was last moved
    /// to: a section may name its own.
    piece_home: Option<Home>,
    home: Option<Home>,
    /// The section whose mood was last taken up, as it was entered.
    mood_section: Option<usize>,
    /// Whether a piece that ends has played its last step, and how much
    /// of the air is left since: it goes down over a few seconds.
    over: bool,
    over_air: f32,
    /// Set while the piece is gone through unsounded; see `start_near`.
    skimming: bool,
    /// The place the mood asks for, kept for a piece gone back into
    /// after its end.
    place_asked: Place,
    /// For each part, the player it hands its notes to, if it has one.
    players: Vec<Option<PartPlayer>>,
    /// Where the drone and the air are heard from, when the piece is for
    /// headphones: the drone in front, the air behind.
    around: Option<(Pair, Pair)>,
    /// Whether loops and a drone play beside a written piece's machines.
    mixed: bool,
    /// How loud the section being played makes each part; `0` lets it
    /// start no note.
    part_gain: Vec<f32>,
    /// For each loop, the frame its latest note is over by: how the
    /// engine knows how many loops of a part are sounding when one more
    /// starts.
    ringing: Vec<u64>,
    /// The notes of the chord a written section is on, as a set of pitch
    /// classes; `0` where nothing is written, and the loops keep to the
    /// scale.
    chord: u16,
    /// The drone's level as the section asks, gliding to its target.
    drone_section: f32,
    drone_section_target: f32,
    air: [Pink; 2],
    air_high: [Filter; 2],
    air_low: [Filter; 2],
    air_gain: f32,
    brightness: f32,
    /// The atmosphere's brightness and space, as the mix currently has
    /// them, and where they are heading.
    shading: [f32; 2],
    shading_target: [f32; 2],
    shading_frames: u32,
    place: PlaceSound,
    place_fade: Option<PlaceFade>,
    lofi: Option<Lofi>,
    reading: Option<Reading>,
    written: Option<Written>,
    #[cfg(test)]
    probe: [f64; 5],
    /// The note each loop started last, for the tests that ask what a
    /// loop played.
    #[cfg(test)]
    played: Vec<i32>,
    /// The low end held back from the reverberation, per side, and the
    /// coefficient of the filter that finds it.
    send_low: [f32; 2],
    send_cut: f32,
    /// A second room, whose lengths do not move, for the sounds that ask
    /// for one: a long dark note that dies in the first falls and comes
    /// back with it. Its send loses its lowest octaves as the other's
    /// does. It is left alone until a sound has sent it something, and
    /// then run for good, for its tail.
    still: Reverb,
    still_low: [f32; 2],
    still_awake: bool,
    /// The energy sent to the reverberation and the energy it returns,
    /// both followed slowly, and the gain that keeps the second under its
    /// ceiling.
    sent: f32,
    returned: f32,
    return_gain: f32,
    /// What the engine decided of the whole sound in the frame it just
    /// made, and, for one track of a piece rendered in tracks, what the
    /// whole piece decided, which the track then takes as its own.
    lead: Lead,
    led: Option<Lead>,
    /// The room's first echoes, and how much of them the piece asks
    /// for: `0`, none, unless it writes `walls`.
    early: Early,
    walls: f32,
    return_follow: f32,
    scoop: [Filter; 2],
    scoop_depth: f32,
    /// What it is for a piece that says nothing of it: all of it under
    /// synthesisers, none under a band.
    scoop_usual: f32,
    /// What the whole piece is heard through where a section asks: the
    /// hertz it is dulled above and thinned under, where each is now on
    /// its way there, and a filter a side for each. At rest at the far
    /// ends, neither is run.
    whole_asked: (f32, f32),
    whole: (f32, f32),
    whole_dull: [Filter; 2],
    whole_thin: [Filter; 2],
    /// How much comes back from the reverberation and from the echoes
    /// where a section asks, and where each is now on its way there: all
    /// of both unless one does.
    back_asked: (f32, f32),
    back: (f32, f32),
    /// What was just heard, kept so that a section may say a slice of it
    /// again: the last seconds of each side, and where the next frame is
    /// written. Empty for a piece that never asks.
    kept: [Box<[f32]>; 2],
    kept_at: usize,
    /// The slice a step asks to be said again from now: its frames, and
    /// whether it is the first of its run.
    again_asked: Option<(usize, bool)>,
    /// The slice being said: where it starts in what was heard, how long
    /// it is, how far into it the saying is, and the frames left to say.
    again: Option<(usize, usize, usize, usize)>,
    /// The slice of the run being said, for the next of the run to say
    /// the start of it again: where it starts and how long it is.
    again_run: (usize, usize),
    /// The frames since the last change between saying again and playing
    /// on, and the frame last heard: a change is eased from it, so that
    /// it does not click.
    again_eased: u32,
    again_last: (f32, f32),
    /// The limiter's memory of the latest peak, and how fast it forgets.
    crest: f32,
    crest_release: f32,
    /// How loud the piece asks to be as a whole; see `Piece::level`.
    level: f32,
    /// The level the limiter lets a peak reach, and whether what passes
    /// the ceiling from there is flattened; see `Piece::clip`.
    reach: f32,
    flattens: bool,
    /// How much the piece asks its reverberation to shimmer, what climbs
    /// the octave, and what it gave last to be sent round again.
    shimmer: f32,
    /// How much of the bed of air the piece asks for; see `Piece::air`.
    air_asked: f32,
    climb: Shimmer,
    climbed: (f32, f32),
    reverb: Reverb,
    /// Which of the piece's sounds are heard, and how much of each is
    /// let through as that changes: the drone, the band and the place,
    /// then each generated part.
    heard: Heard,
    heard_rest: [f32; 5],
    heard_parts: Vec<f32>,
    /// The compressor of each part that asks for one, and what the part
    /// has played in the frame being made, which it is given whole.
    squeezes: Vec<Option<Squeeze>>,
    /// How unevenly each part strikes its notes, the notes each loop has
    /// started, and what the chance of it is drawn from.
    touches: Vec<f32>,
    struck: Vec<u32>,
    touch_seed: u64,
    squeezed: Vec<(f32, f32)>,
    /// What each part measures where its compressor sits, once
    /// [`AmbientEngine::measure_parts`] asked for it; empty until then.
    part_meters: Vec<PartMeter>,
    /// Whether any of those is still on its way to where it should be.
    heard_moving: bool,
    heard_glide: f32,
    /// How far a line's level moves each frame towards where it is asked
    /// to be.
    line_glide: f32,
    /// The frames left of the way in of a piece gone straight to, and
    /// how many that way is.
    arriving: u32,
    arrive_frames: u32,
    /// How many frames a piece takes to rise from silence when it starts.
    fade_in_frames: f64,
}

/// Under this a part is not playing, as far as its level goes: 60 dB
/// under the engine's full level.
const PART_SOUNDS_ABOVE: f32 = 0.001;

/// The level of one part as it goes, before anything is done to it.
#[derive(Clone, Default)]
struct PartMeter {
    loudest: f32,
    /// The energy and the count of the frames in which it sounded.
    energy: f64,
    frames: u64,
}

impl PartMeter {
    fn hear(&mut self, level: f32) {
        self.loudest = self.loudest.max(level);
        if level > PART_SOUNDS_ABOVE {
            self.energy += f64::from(level * level);
            self.frames += 1;
        }
    }
}

/// How loud one generated part is where a `squeeze` sits: all its loops
/// together, before its compressor and before the mix. In decibels under
/// the engine's full level, which is what a `squeeze` counts its
/// threshold in.
#[derive(Debug, Clone, PartialEq)]
pub struct PartLevel {
    /// The highest it reached.
    pub loudest: f64,
    /// What it is while it sounds, taken together; minus infinity for a
    /// part that never played.
    pub usual: f64,
    /// For a part that has a compressor, the most it was turned down.
    pub taken: Option<f64>,
}

impl AmbientEngine {
    /// Prepares an owned score renderer on the control thread, using an
    /// optional preloaded bank. No file is opened, and the renderer does
    /// not borrow the score text or the bank.
    ///
    /// Pass a validated [`RenderSpec`] or `(rate_hz, seed, spatial)` to
    /// validate the rate in the same call. Conversion errors are returned
    /// before building the engine. As with the legacy constructors, this
    /// allocates and does not recover from allocator failure. Missing
    /// instruments use the usual fallbacks; see [`Piece::players`].
    pub fn prepare_piece<S: TryInto<RenderSpec>>(
        spec: S,
        piece: Piece,
        bank: Option<&SoundBank>,
    ) -> Result<Self, S::Error> {
        Ok(Self::build(
            spec.try_into()?.config(),
            Some(piece),
            bank,
            None,
        ))
    }

    /// Casts the piece. Every allocation the engine will ever make happens
    /// here.
    pub fn new(config: AmbientConfig) -> Self {
        Self::build(config, None, None, None)
    }

    /// Plays a piece read from a file. A written piece brings its own
    /// machines and the style is then its own; a generated one brings the
    /// parts and the drone of the ambient style, in place of those the
    /// engine ships with. Either way the atmosphere still sets its place,
    /// its space and its brightness, and the seed what is left to chance.
    pub fn with_piece(config: AmbientConfig, piece: Piece) -> Self {
        Self::build(config, Some(piece), None, None)
    }

    pub(crate) fn with_reading_piece(rate: u32, score: &ReadingScore) -> Self {
        Self::build(
            AmbientConfig {
                sample_rate: rate,
                seed: score.seed,
                ..AmbientConfig::default()
            },
            Some((*score.piece).clone()),
            None,
            Some(score.texture),
        )
    }

    /// As [`AmbientEngine::new`] or [`AmbientEngine::with_piece`], with a
    /// bank of sampled instruments for the parts that ask for one. Without
    /// a bank, or at a sample rate the bank cannot be played at, such a
    /// part falls back on the nearest of the engine's own instruments.
    pub fn with_bank(config: AmbientConfig, piece: Option<Piece>, bank: &SoundBank) -> Self {
        Self::build(config, piece, Some(bank), None)
    }

    fn build(
        config: AmbientConfig,
        piece: Option<Piece>,
        bank: Option<&SoundBank>,
        texture: Option<ScoreTexture>,
    ) -> Self {
        let reading_score = texture.is_some();
        // A generated piece is the ambient style with a score of its own.
        // A written piece with parts keeps its machines and has loops and
        // a drone beside them.
        let key = piece.as_ref().and_then(|piece| piece.key);
        let level = piece.as_ref().map_or(1.0, |piece| piece.level);
        let clip = piece.as_ref().map_or(0.0, |piece| piece.clip);
        let shimmer = piece.as_ref().map_or(0.0, |piece| piece.shimmer);
        // What was just heard is kept only for a piece that says some of
        // it again: every other is left exactly as it was.
        let says_again = piece
            .as_ref()
            .is_some_and(|piece| piece.sections.iter().any(|section| section.again.is_some()));
        let kept_frames = if says_again {
            (AGAIN_KEPT_SECONDS * config.sample_rate as f64) as usize
        } else {
            0
        };
        let walls = piece.as_ref().map_or(0.0, |piece| piece.walls);
        let even_room = piece.as_ref().is_some_and(|piece| piece.even_room);
        let dip = piece.as_ref().and_then(|piece| piece.dip);
        let tuning = piece.as_ref().map_or(Tuning::EQUAL, |piece| piece.tuning);
        let air_asked = piece.as_ref().map_or(1.0, |piece| piece.air);
        let rise = piece.as_ref().and_then(|piece| piece.rise);
        // The patches a part's synthesiser takes, if a part plays one.
        let sounds = piece.as_ref().map(|piece| piece.sounds).unwrap_or_default();
        let mixed = piece
            .as_ref()
            .is_some_and(|piece| piece.score.is_some() && !piece.is_generated());
        // A groove is the lofi style with rules of its own. Under written
        // sections its band plays beside the machines.
        let rules = piece.as_ref().and_then(|piece| piece.rules.clone());
        let banded = rules.is_some() && piece.as_ref().is_some_and(|piece| !piece.is_generated());
        let (score, piece, style) = match piece {
            Some(piece) if piece.is_generated() && rules.is_some() => {
                (Score::ambient(), None, Style::Lofi)
            }
            Some(mut piece) if piece.is_generated() => match piece.score.take() {
                Some(score) => (score, None, Style::Ambient),
                None => (Score::ambient(), None, Style::Ambient),
            },
            Some(piece) => (
                piece.score.clone().unwrap_or_else(Score::ambient),
                Some(piece),
                config.style,
            ),
            None => (Score::ambient(), None, config.style),
        };
        let sample_rate = f64::from(
            config
                .sample_rate
                .clamp(*SAMPLE_RATES.start(), *SAMPLE_RATES.end()),
        );
        // Whether everything is placed around the listener, for headphones.
        let binaural = config.spatial == Spatial::Binaural;
        let mut rng = Rng::new(config.seed);
        let atmosphere = if piece.is_none() && style == Style::Folk {
            reading::folk_harmony(config.atmosphere)
        } else {
            config.atmosphere
        };
        let conductor = Conductor::new(
            Rng::new(rng.next_u64()),
            score.loop_count(),
            atmosphere,
            config.intensity,
        );
        let mut conductor = conductor;
        conductor.set_density(config.density);
        // A written piece with no parts of its own is cast all the same,
        // for the chance it draws, and nobody hears that cast. It is drawn
        // as the nearest mode would draw it: what such a piece sounds like
        // then depends on its notes, and not on what its key is called.
        let unheard = piece.as_ref().is_some_and(|piece| piece.score.is_none());
        if let Some((root, scale)) = key {
            conductor.pin(root, if unheard { scale.kin() } else { scale });
        }
        let (brightness, _, space) = config.atmosphere.shading();
        // Its own stream of chance, so the textures never shift the notes.
        let place = PlaceSound::new(
            Rng::new(rng.next_u64()),
            sample_rate,
            config.atmosphere.place,
        );

        // The loops are cast in every style, so that a seed's harmony and
        // chance are the same whichever way it is played; only the ambient
        // style gives them voices.
        let mut cast = score::cast(&mut rng, &conductor, binaural, &score);
        if let (true, Some((root, scale))) = (unheard, key) {
            conductor.pin(root, scale);
        }
        // A sampled instrument the bank cannot play here, or with no bank
        // at all, gives way to its stand-in. The stand-in is then on the
        // keyboard's equal steps whatever the piece's tuning, as the bank
        // would have been: a piece is not in one tuning where there is a
        // bank and in another where there is none.
        let mut tunings = Vec::with_capacity(cast.len());
        for spec in &mut cast {
            tunings.push(if matches!(spec.instrument, Instrument::Sampled(_)) {
                Tuning::EQUAL
            } else {
                tuning
            });
            spec.instrument =
                soundfont::played_by(spec.instrument, spec.stand_in, bank, sample_rate);
        }
        let generated = if piece.is_some() { None } else { Some(style) };
        let voices: Vec<LoopVoice> = match generated {
            _ if mixed => cast
                .iter()
                .map(|spec| LoopVoice::new(spec, sample_rate))
                .collect(),
            Some(Style::Ambient) => cast
                .iter()
                .map(|spec| LoopVoice::new(spec, sample_rate))
                .collect(),
            _ => Vec::new(),
        };
        let mut voices = voices;
        for (voice, tuning) in voices.iter_mut().zip(&tunings) {
            voice.tuning = *tuning;
        }
        // The player of each part that hands its notes to one. They are
        // made from the first loop of the part, which carries its settings.
        let mut players: Vec<Option<PartPlayer>> = Vec::new();
        if !voices.is_empty() {
            for part in 0..score.parts.len() {
                let player = cast
                    .iter()
                    .zip(&tunings)
                    .find(|(spec, _)| spec.part == part)
                    .and_then(|(spec, tuning)| Some((spec.instrument.outboard()?, spec, *tuning)))
                    .map(|(outboard, spec, tuning)| {
                        // One piano's recordings serve them all.
                        let keys = players.iter().flatten().find_map(PartPlayer::keys);
                        let mut player =
                            PartPlayer::new(outboard, spec, &sounds, keys, bank, sample_rate);
                        player.set_tuning(tuning);
                        player
                    });
                players.push(player);
            }
        }
        let band_seed = rng.next_u64();
        let groove_seed = rng.next_u64();
        let lofi = (generated == Some(Style::Lofi) || banded).then(|| Lofi {
            band: {
                let tape = rules
                    .as_ref()
                    .map_or_else(|| Rules::lofi().tape, |rules| rules.tape);
                // The keys on the engine's piano, where the groove says
                // so. Its table is read, a test says so: were it not,
                // the recorded piano would play rather than leave the
                // keys silent.
                let piano = rules
                    .as_ref()
                    .filter(|rules| rules.keyboard == Keyboard::Piano)
                    .and_then(|_| crate::piano::shipped());
                let mut band = Band::new(Rng::new(band_seed), sample_rate, tape, piano);
                band.set_tuning(tuning);
                if binaural {
                    band.for_headphones();
                }
                band
            },
            groove: Groove::new(Rng::new(groove_seed), rules.unwrap_or_else(Rules::lofi)),
            reading_band: None,
            events: Events::new(),
            clock: StepClock::default(),
            driven: banded,
        });
        let machines_seed = rng.next_u64();
        let written = piece
            .map(|piece| Written {
                lines: Layer::EVERY.map(|layer| {
                    // A line the piece does not declare is not there.
                    if !piece.sounds.has(layer) {
                        return None;
                    }
                    let patch = piece.sounds.patch(layer);
                    let instrument = patch
                        .played
                        .and_then(|played| soundfont::line_played_by(played, bank, sample_rate));
                    // One of the five with no instrument is its machine's;
                    // a line of the piece's own has a synthesiser here.
                    let own = instrument.is_none();
                    if own && !matches!(layer, Layer::Named(_)) {
                        return None;
                    }
                    let player = match instrument {
                        Some(instrument) => PartPlayer::line(
                            instrument.outboard()?,
                            patch,
                            &piece.sounds,
                            bank,
                            sample_rate,
                        ),
                        None => PartPlayer::own(patch, piece.sounds.like(layer), sample_rate),
                    };
                    let mut player = player;
                    // A synthesiser of the line's own is heard through
                    // the recorded voice its block names, if the bank
                    // holds it: without it the line sounds as written.
                    if let Some(take) = patch
                        .spoken
                        .filter(|_| own)
                        .and_then(|label| bank?.recorded(label))
                    {
                        player.spoken_by(take.clone(), patch);
                    }
                    let mut line = Box::new(LinePlayer {
                        player,
                        own: own.then_some(((0.0, 0.0), 0.0)),
                        echo: own.then(|| Echo::new(sample_rate as f32)),
                        delay: 0.0,
                        send: if piece.sounds.like(layer) == Like::Pad {
                            crate::machines::PAD_SEND
                        } else {
                            crate::machines::NOTES_SEND
                        },
                        ringing: 0,
                        around: (own && binaural).then(|| {
                            Orbit::new(crate::machines::seat(patch.pan), 0.0, sample_rate)
                        }),
                        mixed: Mixed::new(
                            patch.eq,
                            patch.eq_gain,
                            patch.pump,
                            matches!(layer, Layer::Named(_)),
                            sample_rate as f32,
                        ),
                        declared: matches!(layer, Layer::Named(_)),
                        stands: None,
                        next: [None; CHORD],
                        pedal: instrument.is_some_and(soundfont::pedalled),
                        level: 1.0,
                        strike: 0.0,
                        gain: 1.0,
                        reverb: 1.0,
                        still: 0.0,
                        // Apart from the six a piece's synthesisers have.
                        cloud: (!reading_score).then(|| {
                            Cloud::new(sample_rate as f32, 16 + heard_place(layer) as u64)
                        }),
                        clouded: 0.0,
                        clouding: 0.0,
                        shape: cloud::Shape::of(patch),
                        attack: 0.0,
                        release: 0.0,
                        place: heard_place(layer),
                        heard: 1.0,
                        trim: 1.0,
                    });
                    line.set(patch);
                    // It starts where it is asked to be: nothing fades in.
                    line.gain = line.asked();
                    line.clouding = line.clouded;
                    line.player.set_tuning(Played::tuning(patch.played, tuning));
                    Some(line)
                }),
                chords: piece.sounds.strings_played.and_then(|played| {
                    let instrument = soundfont::line_played_by(played, bank, sample_rate)?;
                    let mut chords = Box::new(LinePlayer {
                        player: PartPlayer::chords(
                            instrument.outboard()?,
                            &piece.sounds,
                            bank,
                            sample_rate,
                        ),
                        next: [None; CHORD],
                        pedal: false,
                        level: 1.0,
                        strike: 0.0,
                        gain: 1.0,
                        reverb: 1.0,
                        still: 0.0,
                        cloud: None,
                        clouded: 0.0,
                        clouding: 0.0,
                        shape: cloud::Shape::of(&piece.sounds.pad),
                        attack: 0.0,
                        release: 0.0,
                        place: heard::STRINGS,
                        heard: 1.0,
                        trim: CHORDS_TRIM,
                        own: None,
                        echo: None,
                        delay: 0.0,
                        send: 1.0,
                        ringing: 0,
                        around: None,
                        mixed: Mixed::new(
                            piece.sounds.strings_eq,
                            piece.sounds.strings_eq_gain,
                            0.0,
                            false,
                            sample_rate as f32,
                        ),
                        declared: false,
                        stands: None,
                    });
                    chords.set_chords(&piece.sounds);
                    chords.gain = chords.asked();
                    chords
                        .player
                        .set_tuning(Played::tuning(Some(played), tuning));
                    Some(chords)
                }),
                kit: Drum::NAMED.map(|(_, drum)| {
                    let kit = piece.sounds.sampled_kit_of(drum)?;
                    RecordedDrum::new(kit, bank, sample_rate).map(Box::new)
                }),
                strokes: [None; STROKES],
                machines: {
                    let mut machines = Machines::with_resources(
                        Rng::new(machines_seed),
                        sample_rate,
                        &piece.sounds,
                        !reading_score,
                    )
                    .spoken_by(&piece.sounds, bank);
                    machines.drums_outside(Drum::NAMED.map(|(_, drum)| {
                        piece
                            .sounds
                            .sampled_kit_of(drum)
                            .is_some_and(|kit| soundfont::kit_played(kit, bank, sample_rate))
                    }));
                    if let Some(texture) = texture {
                        machines.use_reading_texture(texture);
                    }
                    machines.start_wind_profile(piece.wind_profile);
                    machines.set_tuning(tuning, &piece.sounds);
                    if binaural {
                        machines.for_headphones();
                    }
                    machines
                },
                answer: None,
                playhead: Playhead::cast_from(config.seed),
                events: Events::new(),
                next_step: 0.0,
                step_frames: 0.0,
                curved: false,
                reading_score,
                piece,
            })
            .map(|mut written| {
                written.playhead.begin(&written.piece);
                // One set of free strings for every line on the engine's
                // piano, told from the table that piano plays.
                written.answer = written
                    .lines
                    .iter()
                    .flatten()
                    .find_map(|line| line.player.piano_table())
                    .map(|table| crate::piano::Answer::new(table, sample_rate));
                written
            });
        let drone_root = conductor.root();
        let drone_notes: Vec<i32> = score.drone.iter().map(|layer| layer.interval).collect();
        let piece_home = key.map(|(root, scale)| Home {
            root,
            scale: Some(scale),
        });
        let root = score::drone_root(drone_root);
        let drone: Vec<Sustained> = score
            .drone
            .iter()
            .map(|layer| {
                let note = root + layer.interval;
                let hz = midi_to_hz(note) * f64::from(tuning.bend(note));
                Sustained::new(
                    &mut rng,
                    hz,
                    layer.detune_cents,
                    sample_rate,
                    score.drone_instrument,
                )
            })
            .collect();
        let drone_voicing = score.drone_instrument.voicing().level;
        let drone_gain: Vec<f32> = score
            .drone
            .iter()
            .map(|layer| layer.level * drone_voicing)
            .collect();
        let layers = drone.len();
        let air = [Pink::new(&mut rng), Pink::new(&mut rng)];
        let air_high = [400.0, 400.0].map(|hz| Filter::new(hz, 0.7, sample_rate as f32));
        let air_low = [8_000.0, 8_000.0].map(|hz| Filter::new(hz, 0.6, sample_rate as f32));

        // The dip is for sustained synthesisers: a band, built on a recorded
        // piano that lives where it is cut, is left whole.
        let scoop_usual = if generated == Some(Style::Lofi) || banded {
            0.0
        } else {
            SCOOP_DEPTH
        };
        Self {
            sample_rate,
            frame: 0,
            conductor,
            ringing: vec![0; voices.len()],
            struck: vec![0; voices.len()],
            #[cfg(test)]
            played: vec![0; voices.len()],
            voices,
            drone,
            drone_gain,
            drone_level: vec![0.0; layers],
            drone_root,
            drone_notes,
            drone_tuning: tuning,
            piece_home,
            home: piece_home,
            mood_section: None,
            over: false,
            over_air: 1.0,
            skimming: false,
            place_asked: config.atmosphere.place,
            drone_target: vec![0.0; layers],
            players,
            around: binaural.then(|| (Pair::new(50.0, sample_rate), Pair::new(130.0, sample_rate))),
            mixed,
            part_gain: vec![1.0; score.parts.len()],
            chord: 0,
            // Beside written sections the drone comes in from nothing, at
            // the level the first of them asks for.
            drone_section: if mixed { 0.0 } else { 1.0 },
            drone_section_target: 1.0,
            air,
            air_high,
            air_low,
            air_gain: AIR_LEVEL,
            brightness: 0.5,
            shading: [brightness, space],
            shading_target: [brightness, space],
            shading_frames: 0,
            place,
            place_fade: None,
            lofi,
            reading: generated.and_then(|style| {
                Reading::new(style, config.atmosphere, Rng::new(groove_seed), sample_rate)
            }),
            written,
            #[cfg(test)]
            probe: [0.0; 5],
            send_low: [0.0; 2],
            send_cut: (1.0 - (-std::f64::consts::TAU * SEND_CUT_HERTZ / sample_rate).exp()) as f32,
            sent: 0.0,
            returned: 0.0,
            return_gain: 1.0,
            lead: Lead::default(),
            led: None,
            early: Early::new(sample_rate),
            walls,
            scoop: [0, 1].map(|_| Filter::new(SCOOP_HERTZ, SCOOP_WIDTH, sample_rate as f32)),
            whole_asked: (DULLS.1, THINS.0),
            whole: (DULLS.1, THINS.0),
            whole_dull: [0, 1].map(|_| Filter::new(DULLS.1, WHOLE_WIDTH, sample_rate as f32)),
            whole_thin: [0, 1].map(|_| Filter::new(THINS.0, WHOLE_WIDTH, sample_rate as f32)),
            back_asked: (1.0, 1.0),
            back: (1.0, 1.0),
            kept: [0, 1].map(|_| vec![0.0; kept_frames].into_boxed_slice()),
            kept_at: 0,
            again_asked: None,
            again: None,
            again_run: (0, 0),
            again_eased: AGAIN_EASES,
            again_last: (0.0, 0.0),
            // The electric piano lives where the scoop digs.
            scoop_depth: dip.map_or(scoop_usual, |dip| SCOOP_DEPTH * dip),
            scoop_usual,
            crest: 0.0,
            level,
            reach: reach(clip),
            flattens: clip > 0.0,
            shimmer,
            air_asked,
            climb: Shimmer::new(sample_rate),
            climbed: (0.0, 0.0),
            crest_release: (1.0 - (-1.0 / (LIMIT_RELEASE_SECONDS * sample_rate)).exp()) as f32,
            return_follow: (1.0 - (-1.0 / (RETURN_SECONDS * sample_rate)).exp()) as f32,
            reverb: {
                let mut reverb = Reverb::new(sample_rate);
                reverb.set_even(even_room);
                reverb
            },
            still: {
                let mut still = Reverb::new(sample_rate);
                still.set_sway(0.0, true);
                still.set_even(even_room);
                still
            },
            still_low: [0.0; 2],
            still_awake: false,
            heard: Heard::ALL,
            heard_rest: [1.0; 5],
            heard_parts: vec![1.0; score.parts.len()],
            squeezes: score
                .parts
                .iter()
                .map(|part| {
                    part.squeeze.map(|(decibels, ratio, back)| {
                        Squeeze::new(decibels, ratio, back, sample_rate as f32)
                    })
                })
                .collect(),
            squeezed: vec![(0.0, 0.0); score.parts.len()],
            touches: score.parts.iter().map(|part| part.touch).collect(),
            touch_seed: config.seed,
            part_meters: Vec::new(),
            heard_moving: false,
            heard_glide: (1.0 - (-1.0 / (HEARD_SECONDS * sample_rate)).exp()) as f32,
            line_glide: (1.0 - (-1.0 / (f64::from(MIX_GLIDE_SECONDS) * sample_rate)).exp()) as f32,
            arriving: 0,
            arrive_frames: (ARRIVE_SECONDS * sample_rate) as u32,
            // Never less than a frame: a piece that starts at once is at
            // its full level from its second frame, and nothing is
            // divided by zero.
            fade_in_frames: (rise.map_or(FADE_IN_SECONDS, f64::from) * sample_rate).max(1.0),
        }
    }

    /// Puts another piece in place of the one being played, keeping the
    /// place: the same section and step where they still exist. What is
    /// left in `piece` afterwards is the piece that was playing, for the
    /// caller to dispose of: this neither allocates nor frees, so it may
    /// be called from the audio thread. Returns `false`, and leaves
    /// `piece` alone, if the engine is not playing a written piece or if
    /// `piece` is a generated one: its loops are cast once, at the start.
    pub fn replace_piece(&mut self, piece: &mut Piece) -> bool {
        if piece.is_generated() {
            return false;
        }
        let Some(written) = &mut self.written else {
            return false;
        };
        if !piece.keeps_loops_of(&written.piece) {
            return false;
        }
        std::mem::swap(&mut written.piece, piece);
        // A piece saved with an again track it did not have is given
        // what it needs to keep what is heard: this is not the audio
        // callback, and may allocate.
        let says_again = written
            .piece
            .sections
            .iter()
            .any(|section| section.again.is_some());
        if says_again && self.kept[0].is_empty() {
            let kept = (AGAIN_KEPT_SECONDS * self.sample_rate) as usize;
            self.kept = [0, 1].map(|_| vec![0.0; kept].into_boxed_slice());
            self.kept_at = 0;
        }
        self.level = written.piece.level;
        self.reach = reach(written.piece.clip);
        self.flattens = written.piece.clip > 0.0;
        self.shimmer = written.piece.shimmer;
        self.walls = written.piece.walls;
        self.reverb.set_even(written.piece.even_room);
        self.still.set_even(written.piece.even_room);
        self.scoop_depth = written
            .piece
            .dip
            .map_or(self.scoop_usual, |dip| SCOOP_DEPTH * dip);
        self.air_asked = written.piece.air;
        written.playhead.rebase(&written.piece);
        written.machines.set_sounds(&written.piece.sounds);
        written
            .machines
            .set_wind_profile(written.piece.wind_profile);
        for (line, layer) in written.lines.iter_mut().zip(Layer::EVERY) {
            if let Some(line) = line {
                line.set(written.piece.sounds.patch(layer));
            }
        }
        if let Some(chords) = &mut written.chords {
            chords.set_chords(&written.piece.sounds);
        }
        // A tuning saved into the file is heard from the next note on,
        // on the machines and the band; the loops keep the one they
        // were cast in.
        written
            .machines
            .set_tuning(written.piece.tuning, &written.piece.sounds);
        for (line, layer) in written.lines.iter_mut().zip(Layer::EVERY) {
            if let Some(line) = line {
                let played = written.piece.sounds.patch(layer).played;
                line.player
                    .set_tuning(Played::tuning(played, written.piece.tuning));
            }
        }
        if let Some(chords) = &mut written.chords {
            let played = written.piece.sounds.strings_played;
            chords
                .player
                .set_tuning(Played::tuning(played, written.piece.tuning));
        }
        if let Some(lofi) = &mut self.lofi {
            lofi.band.set_tuning(written.piece.tuning);
        }
        // The new piece's curves, or their absence, take over at once.
        written.curved = true;
        true
    }

    /// Whether a band plays: the lofi style's, or a written piece's
    /// machines. The loops and the drone then stay out.
    fn has_band(&self) -> bool {
        self.lofi.is_some() || self.written.is_some()
    }

    /// The rate the engine was cast for, after clamping.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate as u32
    }

    /// Whether a piece that ends, having said `repeat no`, has played its
    /// last step. Nothing more starts then: what sounds dies away, and
    /// the drone, the wind, the place and the air go down with it over a
    /// few seconds. A piece that comes round is never over.
    pub fn over(&self) -> bool {
        self.over
    }

    /// Frames rendered since the piece began.
    pub fn frames_rendered(&self) -> u64 {
        self.frame
    }

    /// Changes the mood while the piece plays. The harmony walks to the new
    /// atmosphere's modes one note at a time and the shading glides, so
    /// nothing is heard to switch.
    pub fn set_atmosphere(&mut self, atmosphere: Atmosphere) {
        let harmony = self
            .reading
            .as_mut()
            .map_or(atmosphere, |reading| reading.set_atmosphere(atmosphere));
        self.conductor.set_atmosphere(harmony);
        let (brightness, _, space) = atmosphere.shading();
        self.shading_target = [brightness, space];
        self.place_asked = atmosphere.place;
        self.place.set(atmosphere.place);
    }

    pub(crate) fn prepare_reading_scene(&mut self, scene: crate::Scene, seed: u64, intensity: f32) {
        if scene.has_reading_place() {
            self.place = PlaceSound::for_reading(scene, seed, self.sample_rate, intensity);
        }
        if let Some(lofi) = &mut self.lofi {
            lofi.reading_band = Some(ReadingBand::new(
                Rng::new(seed ^ 0xD85A_B18C_8E0C_A47B),
                self.sample_rate as f32,
            ));
        }
    }

    #[cfg(feature = "reading-sketch")]
    pub(crate) fn set_reading_sketch(&mut self, alternate: bool, no_place: bool) {
        self.place.set_sketch(alternate, no_place);
    }

    pub(crate) fn glide_atmosphere(
        &mut self,
        atmosphere: Atmosphere,
        place: PlaceSound,
        frames: u32,
    ) {
        let old = std::mem::replace(&mut self.place, place);
        self.set_atmosphere(atmosphere);
        self.shading_frames = frames;
        self.place_fade = Some(PlaceFade::new(old, frames));
    }

    pub(crate) fn finish_reading_scene_fade(&mut self) {
        self.shading = self.shading_target;
        self.shading_frames = 0;
        self.place_fade = None;
    }

    pub(crate) fn start_under_transport_fade(&mut self) {
        self.fade_in_frames = 1.0;
    }

    pub(crate) fn at_reading_phrase_start(&self) -> bool {
        if let Some(written) = &self.written {
            let (section, step) = written.playhead.next();
            let fine = written.piece.sections[section].fine;
            return self.frame != 0
                && self.frame as f64 >= written.next_step
                && step.is_multiple_of(reading::PHRASE_STEPS * fine);
        }
        self.frame != 0
            && if let Some(lofi) = &self.lofi {
                lofi.clock.due(self.frame) && lofi.groove.at_phrase_start()
            } else {
                self.reading
                    .as_ref()
                    .is_some_and(|grid| grid.step == 0 && grid.clock.due(self.frame))
            }
    }

    pub(crate) fn reading_four_bars(&self) -> u32 {
        if let Some(written) = &self.written {
            let (section, _) = if self.frame as f64 >= written.next_step {
                written.playhead.next()
            } else {
                written.playhead.sounding()
            };
            let tempo = written.piece.sections[section].tempo;
            return (960.0 / tempo * self.sample_rate).round() as u32;
        }
        let step = self
            .lofi
            .as_ref()
            .map(|lofi| lofi.groove.step_seconds())
            .or_else(|| self.reading.as_ref().map(|grid| grid.step_seconds))
            .unwrap_or_else(|| groove::step_seconds(reading::AMBIENT_TEMPO));
        (step * reading::PHRASE_STEPS as f64 * self.sample_rate).round() as u32
    }

    /// Changes the intensity while the piece plays; see
    /// [`AmbientConfig::intensity`]. It acts at the next loop points and
    /// harmonic drifts, never on a sounding note.
    pub fn set_intensity(&mut self, intensity: f32) {
        self.conductor.set_intensity(intensity);
        self.place.set_reading_intensity(intensity);
    }

    /// Changes how full the piece is while it plays; see
    /// [`AmbientConfig::density`]. Like the intensity, it acts as each
    /// loop comes round, so a move of the dial is heard over the next half
    /// minute rather than at once.
    pub fn set_density(&mut self, density: f32) {
        self.conductor.set_density(density);
    }

    /// Runs the piece for `seconds` without anyone hearing it, so that
    /// what is heard next is a piece already playing: its loops going,
    /// its room full. Never allocates.
    pub fn warm_up(&mut self, seconds: f64) {
        let mut unheard = [0.0f32; 1024];
        let mut frames = (seconds.max(0.0) * self.sample_rate) as u64;
        while frames > 0 {
            let count = frames.min(unheard.len() as u64 / 2) as usize;
            self.render(&mut unheard[..2 * count]);
            frames -= count as u64;
        }
    }

    /// How full the piece is asked to be, from `0` to `1`.
    pub fn density(&self) -> f32 {
        self.conductor.density()
    }

    /// Goes straight to `seconds` into the piece: what is heard next is,
    /// to the last bit, what a listener there from the start hears then.
    /// It comes in over a tenth of a second rather than at once, so that
    /// it does not click.
    ///
    /// Nothing is skipped: the piece is run that far unheard, which takes
    /// a small share of the time gone over, about a thirtieth where it
    /// was measured. An engine only goes forward, so a time already past
    /// leaves it as it is; to go back, build another. Never allocates.
    pub fn start_from(&mut self, seconds: f64) {
        let already = self.frame as f64 / self.sample_rate;
        if seconds > already {
            self.warm_up(seconds - already);
            self.arriving = self.arrive_frames;
        }
    }

    /// Goes near `seconds` into the piece, quickly: the same section, key
    /// and mood, the loops where they are in their turns and the harmony
    /// where it has drifted to, as for a listener there from the start,
    /// but not the same sound to the bit as `start_from` gives.
    ///
    /// The piece is gone through unsounded, which is what is quick, up to
    /// two minutes before the place asked; those two minutes are then run
    /// as `start_from` runs them, so that what rings there has been
    /// played. A note started earlier than that and still held is
    /// missing, and what is drawn while a note sounds has not been, so a
    /// loop may take another note than it would have. For a piece of
    /// hours, where `start_from` takes minutes. Never allocates.
    pub fn start_near(&mut self, seconds: f64) {
        let already = self.frame as f64 / self.sample_rate;
        self.skim(seconds - NEAR_SECONDS - already);
        self.start_from(seconds);
    }

    /// Goes through a piece that ends, unsounded, and says after how many
    /// seconds its last step has been played; `None` for a piece that
    /// comes round. The engine is left there with nothing ringing: build
    /// another to hear the end.
    pub fn ends_after(&mut self) -> Option<f64> {
        let ends = self.written.as_ref()?.piece.ends();
        if !ends {
            return None;
        }
        while !self.written.as_ref()?.playhead.over() {
            self.skim(1.0);
        }
        Some(self.frame as f64 / self.sample_rate)
    }

    /// Runs the piece for `seconds` with nothing sounding.
    fn skim(&mut self, seconds: f64) {
        self.skimming = true;
        let mut left = (seconds.max(0.0) * self.sample_rate) as u64;
        while left > 0 {
            let idle = self.idle_frames().min(left);
            if idle == 0 {
                self.next_frame();
                left -= 1;
            } else {
                for voice in &mut self.voices {
                    voice.count(idle);
                }
                self.frame += idle;
                left -= idle;
            }
        }
        self.skimming = false;
    }

    /// How many frames from this one hold nothing to decide: no control,
    /// no loop coming round, no step. Gone through unsounded, they are
    /// counted at once.
    fn idle_frames(&self) -> u64 {
        let into = self.frame % CONTROL_FRAMES;
        if into == 0 {
            return 0;
        }
        // A step is played on the first frame at or past its time.
        let before = |step: f64| (step - self.frame as f64).ceil().max(0.0) as u64;
        let mut idle = CONTROL_FRAMES - into;
        for voice in &self.voices {
            idle = idle.min(voice.frames_to_loop_point());
        }
        if let Some(lofi) = self.lofi.as_ref().filter(|lofi| !lofi.driven) {
            idle = idle.min(before(lofi.clock.next));
        }
        if let Some(reading) = &self.reading {
            idle = idle.min(before(reading.clock.next));
        }
        if let Some(written) = &self.written {
            idle = idle.min(before(written.next_step));
        }
        idle
    }

    /// Where a written piece has got to: the section being played, by its
    /// place among [`Piece::sections`], and the step of it, sixteen to a
    /// bar. `None` for a piece with no sections.
    pub fn place(&self) -> Option<(usize, usize)> {
        self.written.as_ref().map(|written| {
            // A section may be counted finer than it is told here.
            let (section, step) = written.playhead.sounding();
            (section, step / written.piece.sections[section].fine)
        })
    }

    /// Goes to a section of a written piece, by its place among
    /// [`Piece::sections`]: its first step is the next one played, and
    /// from there the piece goes on in its order. Notes that are sounding
    /// are left to end, and a chord held by the strings is let go.
    ///
    /// This is a move within the piece as it plays, and costs nothing:
    /// the loops, the room and the echo carry on from where they were,
    /// so it is not the piece as it would be had it been heard up to
    /// there. For that, see [`AmbientEngine::start_from`].
    ///
    /// A piece sent to a section before it has played anything starts
    /// there, and comes in over a tenth of a second rather than over the
    /// four a piece takes to rise from silence: whoever asks for a
    /// section wants to hear its first bar.
    ///
    /// Returns `false` if the piece has no such section. Never allocates.
    pub fn go_to(&mut self, section: usize) -> bool {
        let gone = self
            .written
            .as_mut()
            .is_some_and(|written| written.playhead.go_to(&written.piece, section));
        if gone && self.frame == 0 {
            self.fade_in_frames = self.fade_in_frames.min(ARRIVE_SECONDS * self.sample_rate);
        }
        gone
    }

    /// Says whether the section being played is played again when it
    /// ends, rather than left for the next: for working on one section.
    /// Let go, the piece finishes the pass it is in and moves on. Does
    /// nothing for a piece with no sections.
    pub fn stay(&mut self, stays: bool) {
        if let Some(written) = &mut self.written {
            written.playhead.stay(stays);
        }
    }

    /// Whether the piece has been told to stay in its section.
    pub fn stays(&self) -> bool {
        self.written
            .as_ref()
            .is_some_and(|written| written.playhead.stays())
    }

    /// Chooses which of the piece's sounds are heard; see [`Heard`]. What
    /// is left out is silenced, with its echo and its share of the
    /// reverberation, and nothing else changes: the piece goes on as it
    /// would, and a sound let back in is where it would have been. Never
    /// allocates.
    pub fn set_heard(&mut self, heard: Heard) {
        self.heard = heard;
        self.heard_moving = true;
        if let Some(written) = &mut self.written {
            written.machines.set_heard(heard);
        }
    }

    /// As [`AmbientEngine::set_heard`], with nothing left of what is left
    /// out: for an engine that starts with it out, where `set_heard`
    /// fades it over a moment.
    fn hear_at_once(&mut self, heard: Heard) {
        self.heard = heard;
        if let Some(written) = &mut self.written {
            written.machines.hear_at_once(heard);
        }
        let glide = std::mem::replace(&mut self.heard_glide, 1.0);
        self.glide_heard();
        self.heard_glide = glide;
    }

    /// Has the engine measure each generated part from now on, where its
    /// compressor sits: see [`AmbientEngine::part_levels`]. It changes
    /// nothing of what is rendered. Allocates: call it before rendering.
    pub fn measure_parts(&mut self) {
        self.part_meters = vec![PartMeter::default(); self.squeezed.len()];
    }

    /// What each generated part has measured since
    /// [`AmbientEngine::measure_parts`], in the order the piece writes
    /// them; empty if it was never asked. Allocates.
    pub fn part_levels(&self) -> Vec<PartLevel> {
        let decibels = |level: f64| 20.0 * level.log10();
        self.part_meters
            .iter()
            .zip(&self.squeezes)
            .map(|(meter, squeeze)| PartLevel {
                loudest: decibels(f64::from(meter.loudest)),
                usual: decibels((meter.energy / meter.frames.max(1) as f64).sqrt()),
                taken: squeeze.as_ref().map(Squeeze::taken),
            })
            .collect()
    }

    /// Makes one frame as [`AmbientEngine::render`] does, and then one of
    /// each of `tracks`, engines made as this one was and each told to
    /// let one sound through: every track takes from this engine what it
    /// decided of the whole sound, so that the tracks add up to it.
    fn frame_in_tracks(
        &mut self,
        tracks: &mut [AmbientEngine],
        out: &mut [(f32, f32)],
    ) -> (f32, f32) {
        let live = self.next_frame();
        self.lead.return_gain = self.return_gain;
        if let Some(written) = &self.written {
            self.lead.machines_widened = written.machines.widened();
        }
        if let Some(lofi) = &self.lofi {
            self.lead.band_widened = lofi.band.widened();
            self.lead.band_taped = lofi.band.taped();
        }
        for (track, out) in tracks.iter_mut().zip(out) {
            track.led = Some(self.lead);
            if let Some(written) = &mut track.written {
                written.machines.widen_led = Some(self.lead.machines_widened);
            }
            if let Some(lofi) = &mut track.lofi {
                lofi.band
                    .follow(self.lead.band_widened, self.lead.band_taped);
            }
            let live = track.next_frame();
            *out = track.said_again(live);
        }
        self.said_again(live)
    }

    /// Which of the piece's sounds are heard.
    pub fn heard(&self) -> Heard {
        self.heard
    }

    /// Moves how much of each sound is let through a little of the way
    /// to where [`AmbientEngine::set_heard`] put it.
    fn glide_heard(&mut self) {
        let glide = self.heard_glide;
        let mut moving = false;
        let mut step = |now: &mut f32, heard: bool| {
            let goal = if heard { 1.0 } else { 0.0 };
            *now += (goal - *now) * glide;
            // There, to the bit: a sound that is heard is not touched.
            if (goal - *now).abs() < 1e-4 {
                *now = goal;
            } else {
                moving = true;
            }
        };
        let rest = [
            heard::DRONE,
            heard::PLACE,
            heard::KEYS,
            heard::BAND_BASS,
            heard::BAND_DRUMS,
        ];
        for (now, place) in self.heard_rest.iter_mut().zip(rest) {
            step(now, self.heard.has(place));
        }
        for (part, now) in self.heard_parts.iter_mut().enumerate() {
            step(now, self.heard.part(part));
        }
        let heard = self.heard;
        for line in self.written.iter_mut().flat_map(|written| {
            written
                .lines
                .iter_mut()
                .flatten()
                .chain(&mut written.chords)
        }) {
            step(&mut line.heard, heard.has(line.place));
        }
        self.heard_moving = moving;
    }

    /// Fills caller-owned interleaved Float32 stereo (left, right), in
    /// `[-1, 1]`, at [`Self::sample_rate`] frames per second. The output
    /// is borrowed only for this call. Never allocates, frees, locks or
    /// blocks. A trailing odd sample is silenced without rendering a frame.
    pub fn render(&mut self, out: &mut [f32]) {
        self.render_into(out, |sample, value| *sample = value);
    }

    /// Like [`Self::render`] for storage that does not yet hold valid floats.
    /// Writes every element, including a trailing odd sample.
    pub fn render_uninit(&mut self, out: &mut [MaybeUninit<f32>]) {
        self.render_into(out, |sample, value| {
            sample.write(value);
        });
    }

    fn render_into<T>(&mut self, out: &mut [T], write: impl Fn(&mut T, f32)) {
        let (stereo, spare) = out.as_chunks_mut::<2>();
        for [left, right] in stereo {
            let live = self.next_frame();
            let (l, r) = self.said_again(live);
            write(left, l);
            write(right, r);
        }
        if let Some(sample) = spare.first_mut() {
            write(sample, 0.0);
        }
    }

    fn control(&mut self) {
        self.conductor
            .advance(CONTROL_FRAMES as f64 / self.sample_rate);
        let dt = CONTROL_FRAMES as f64 / self.sample_rate;
        // Gone through unsounded, a piece moves on in what it decides:
        // where it is, its harmony, its mood. What shapes a sound is
        // left as it was, and catches up once the piece is played.
        let sounded = !self.skimming;
        if sounded {
            self.place.control(dt);
            if let Some(fade) = &mut self.place_fade {
                fade.control(dt);
            }
            if let Some(lofi) = &mut self.lofi {
                lofi.band.control(dt);
            }
        }
        // The atmosphere of a section just entered, if it names one.
        let mut entered = None;
        if let Some(written) = &mut self.written {
            // Follow the section's curves: each says where a setting is
            // now, between the piece's own settings and the machines.
            let into_step = if written.step_frames > 0.0 {
                let left = written.next_step - self.frame as f64;
                (1.0 - left / written.step_frames).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (section, progress) = written.playhead.place(&written.piece, into_step);
            let playing = &written.piece.sections[section];
            for (index, gain) in self.part_gain.iter_mut().enumerate() {
                *gain = playing.parts.get(index).copied().unwrap_or(1.0);
            }
            self.drone_section_target = playing.drone;
            // A section may be in a key of its own: the harmony is moved
            // there as the section is reached, and back as it is left.
            let home = playing.key.or(self.piece_home);
            if home != self.home {
                self.home = home;
                if let Some(home) = home {
                    self.conductor.settle(home.root, home.scale);
                }
            }
            // And in a mood of its own, taken up once as it is entered:
            // what the listener asks afterwards stands until the next.
            if self.mood_section != Some(section) {
                self.mood_section = Some(section);
                entered = playing.atmosphere;
                if let Some(intensity) = playing.intensity {
                    self.conductor.set_intensity(intensity);
                }
                if let Some(density) = playing.density {
                    self.conductor.set_density(density);
                }
            }
            let curves = &written.piece.sections[section].curves;
            // A section that says nothing of it hears the piece whole.
            self.whole_asked = (DULLS.1, THINS.0);
            // And all that comes back from its room and its echoes.
            self.back_asked = (1.0, 1.0);
            if !curves.is_empty() || written.curved {
                let mut sounds = written.piece.sounds;
                for curve in curves {
                    let value = curve.at(progress);
                    match curve.aim {
                        Aim::Wind => written.machines.set_wind(value),
                        Aim::Dull => self.whole_asked.0 = value,
                        Aim::Thin => self.whole_asked.1 = value,
                        Aim::Room => self.back_asked.0 = value,
                        Aim::Echoes => self.back_asked.1 = value,
                        // The playhead counts its steps by it; no
                        // machine has a tempo to set.
                        Aim::Tempo => {}
                        Aim::Intensity => self.conductor.set_intensity(value),
                        Aim::Density => self.conductor.set_density(value),
                        Aim::Sound(machine, setting) => {
                            if let Some(slot) = sounds.slot(machine, setting) {
                                *slot = value;
                            }
                        }
                    }
                }
                if sounded {
                    if written.reading_score {
                        written.machines.set_modulation(&sounds);
                    } else {
                        written.machines.set_sounds(&sounds);
                        for (line, layer) in written.lines.iter_mut().zip(Layer::EVERY) {
                            if let Some(line) = line {
                                line.set(sounds.patch(layer));
                            }
                        }
                        if let Some(chords) = &mut written.chords {
                            chords.set_chords(&sounds);
                        }
                    }
                    written.curved = !curves.is_empty();
                } else {
                    // The sounds are owed their settings: given at the
                    // first control that is played.
                    written.curved = true;
                }
            }
            // A piece that ends has played its last step: no loop starts
            // again, and the drone and the wind go down as they do when a
            // section asks them to.
            self.over = written.playhead.over();
            if self.over {
                self.part_gain.fill(0.0);
                self.drone_section_target = 0.0;
                written.machines.set_wind(0.0);
            }
            if sounded {
                let brightness = (self.conductor.brightness() * self.shading[0]).min(1.0);
                written.machines.control(dt, brightness);
            }
        }
        if self.over {
            // The place and the air leave with the rest.
            self.place.hush();
            self.over_air += (0.0 - self.over_air) * (dt / OVER_SECONDS).min(1.0) as f32;
        } else if self.over_air < 1.0 {
            // Gone back into the piece: they are asked for again.
            self.over_air = 1.0;
            self.place.set(self.place_asked);
        }
        if let Some(atmosphere) = entered {
            self.set_atmosphere(atmosphere);
        }
        // The whole piece's filters follow what is asked, by ratio, so
        // that a jump from one section to the next is a quick sweep and
        // not a click.
        // What comes back follows what is asked over a few thousandths
        // of a second: shut at once it would click.
        if self.back != self.back_asked {
            let follow = (dt / BACK_SECONDS).min(1.0) as f32;
            let near = |now: f32, asked: f32| {
                let next = now + follow * (asked - now);
                if (next - asked).abs() < 1e-4 {
                    asked
                } else {
                    next
                }
            };
            self.back = (
                near(self.back.0, self.back_asked.0),
                near(self.back.1, self.back_asked.1),
            );
            if let Some(written) = &mut self.written {
                written.machines.set_echoes(self.back.1);
            }
        }
        if self.whole != self.whole_asked {
            let follow = (dt / WHOLE_SECONDS).min(1.0) as f32;
            let near = |now: f32, asked: f32| {
                let next = now * (asked / now).powf(follow);
                if (next / asked - 1.0).abs() < 1e-3 {
                    asked
                } else {
                    next
                }
            };
            self.whole = (
                near(self.whole.0, self.whole_asked.0),
                near(self.whole.1, self.whole_asked.1),
            );
            let rate = self.sample_rate as f32;
            for side in 0..2 {
                self.whole_dull[side].set(self.whole.0, WHOLE_WIDTH, rate);
                self.whole_thin[side].set(self.whole.1, WHOLE_WIDTH, rate);
            }
        }
        self.brightness = self.conductor.brightness();
        let shade = self.shading[0];
        let voice_brightness = ((0.2 + 0.55 * self.brightness) * shade).min(1.0);
        if sounded {
            if let Some(reading) = &mut self.reading {
                reading.control(dt, voice_brightness);
            }
        }
        for voice in self.voices.iter_mut().filter(|_| sounded) {
            voice.control(dt, voice_brightness);
        }
        for player in self.players.iter_mut().flatten().filter(|_| sounded) {
            player.control(dt, voice_brightness);
        }
        for line in self
            .written
            .iter_mut()
            .flat_map(|written| {
                written
                    .lines
                    .iter_mut()
                    .flatten()
                    .chain(&mut written.chords)
            })
            .filter(|_| sounded)
        {
            line.player.control(dt, voice_brightness);
        }
        for drum in self
            .written
            .iter_mut()
            .flat_map(|written| written.kit.iter_mut().flatten())
            .filter(|_| sounded)
        {
            drum.control();
        }
        let drone_brightness = ((0.25 + 0.35 * self.brightness) * shade).min(1.0);
        for layer in self.drone.iter_mut().filter(|_| sounded) {
            layer.control(dt as f32, drone_brightness);
        }
        // A drone asked for another tonic goes down first, is moved once
        // it is silent, and comes back: a held note is never slid.
        let root = self.conductor.root();
        let moving = root != self.drone_root;
        let section_target = if moving {
            0.0
        } else {
            self.drone_section_target
        };
        self.drone_section +=
            (section_target - self.drone_section) * (dt / DRONE_SECTION_SECONDS).min(1.0) as f32;
        if moving && self.drone_section < DRONE_MOVED {
            let low = score::drone_root(root);
            for (layer, interval) in self.drone.iter_mut().zip(&self.drone_notes) {
                let note = low + interval;
                let hz = midi_to_hz(note) * f64::from(self.drone_tuning.bend(note));
                layer.retune(hz, self.sample_rate);
            }
            self.drone_root = root;
        }
        for (index, target) in self.drone_target.iter_mut().enumerate() {
            // Beside written sections the drone breathes less deeply.
            let swell = if self.mixed {
                self.conductor.steady_drone_level(index)
            } else {
                self.conductor.drone_level(index)
            };
            *target = swell * self.drone_section;
        }
        // The air breathes with the drone's highest layer, and takes the
        // atmosphere's brightness.
        self.air_gain =
            AIR_LEVEL * self.air_asked * shade * (0.6 + 0.8 * self.conductor.drone_level(3));
        if self.over_air < 1.0 {
            self.air_gain *= self.over_air;
        }
        if self.has_band() {
            // A band brings its own grain; the air only fills in behind it.
            self.air_gain *= BAND_AIR;
        }
    }

    /// The frame to be heard: the one just made, or, where a section
    /// says a slice of what was just heard again, that slice in its
    /// place. The piece plays on underneath, unheard, and is where it
    /// would have been when the saying is over. A piece that never asks
    /// keeps nothing and is given back its frame untouched.
    fn said_again(&mut self, live: (f32, f32)) -> (f32, f32) {
        let kept = self.kept[0].len();
        if kept == 0 {
            return live;
        }
        if let Some((frames, first)) = self.again_asked.take() {
            // The first of a run says the frames just before it; one
            // that follows says the start of that same slice.
            if first || self.again_run.1 == 0 {
                let length = frames.clamp(1, kept / 2);
                self.again_run = ((self.kept_at + kept - length) % kept, length);
            }
            let (from, length) = self.again_run;
            self.again = Some((from, length, 0, frames.max(1)));
            self.again_eased = 0;
        }
        // The last frame of a slice is said as it was: what follows it
        // is what is eased.
        let mut over = false;
        let out = match &mut self.again {
            Some((from, length, at, left)) => {
                let index = (*from + *at % *length) % kept;
                *at += 1;
                *left -= 1;
                over = *left == 0;
                (self.kept[0][index], self.kept[1][index])
            }
            None => live,
        };
        let out = if self.again_eased < AGAIN_EASES {
            self.again_eased += 1;
            let ease = self.again_eased as f32 / AGAIN_EASES as f32;
            (
                self.again_last.0 + ease * (out.0 - self.again_last.0),
                self.again_last.1 + ease * (out.1 - self.again_last.1),
            )
        } else {
            out
        };
        if over {
            self.again = None;
            self.again_eased = 0;
        }
        self.again_last = out;
        self.kept[0][self.kept_at] = out.0;
        self.kept[1][self.kept_at] = out.1;
        self.kept_at = (self.kept_at + 1) % kept;
        out
    }

    fn next_frame(&mut self) -> (f32, f32) {
        if self.frame.is_multiple_of(CONTROL_FRAMES) {
            self.control();
        }
        if self.heard_moving {
            self.glide_heard();
        }
        let [heard_drone, heard_place, heard_band @ ..] = self.heard_rest;
        let line_glide = self.line_glide;

        let follow = if self.shading_frames == 0 {
            SHADING_GLIDE
        } else {
            1.0 / self.shading_frames as f32
        };
        for (now, target) in self.shading.iter_mut().zip(self.shading_target) {
            *now += (target - *now) * follow;
        }
        self.shading_frames = self.shading_frames.saturating_sub(1);
        let space = self.shading[1];

        let (mut left, mut right) = (0.0f32, 0.0f32);

        for index in 0..self.voices.len() {
            let voice = &mut self.voices[index];
            // A part the section leaves out starts no new note; one that
            // is sounding is left to die away.
            let gain = self.part_gain[voice.part];
            let plays = voice.at_loop_point()
                && gain > 0.0
                && self
                    .conductor
                    .loop_plays(voice.loop_index, voice.notes, voice.shyness);
            if plays && voice.grid > 0 && self.written.is_some() {
                // Its note waits for the grid: see where steps are played.
                voice.waiting = true;
            } else if plays {
                let rubbed = self.written.as_ref().map_or(0, |written| {
                    // The next step falls on a frame to come, or on this
                    // one, where it is played after the loops.
                    let let_go = self.frame as f64 + held_frames(voice, self.sample_rate);
                    rubbed_ahead(written, (let_go - written.next_step) / self.sample_rate)
                });
                let note = note_for(&self.conductor, self.chord, rubbed, voice);
                // Only now, when a note starts, is the part's crowd counted.
                let crowd = among(&self.voices, &self.ringing, index, self.frame);
                let voice = &mut self.voices[index];
                self.ringing[index] = rings_until(voice, self.frame, self.sample_rate);
                #[cfg(test)]
                {
                    self.played[index] = note;
                }
                let touch = touched(
                    self.touches[voice.part],
                    self.touch_seed,
                    index,
                    self.struck[index],
                );
                self.struck[index] = self.struck[index].wrapping_add(1);
                if !self.skimming {
                    sound(
                        voice,
                        note,
                        gain * crowd * touch,
                        self.sample_rate,
                        &mut self.players,
                    );
                }
            }
            if self.skimming {
                continue;
            }
            let voice = &mut self.voices[index];
            let heard = self.heard_parts[voice.part];
            let (l, r) = voice.tick();
            if self.squeezes[voice.part].is_some() {
                // A part that is evened is evened as a whole: its loops
                // are gathered first.
                let whole = &mut self.squeezed[voice.part];
                whole.0 += l;
                whole.1 += r;
            } else {
                left += heard * l;
                right += heard * r;
                if !self.part_meters.is_empty() {
                    let whole = &mut self.squeezed[voice.part];
                    whole.0 += l;
                    whole.1 += r;
                }
            }
        }
        let metered = !self.part_meters.is_empty();
        let sounding = (!self.skimming).then_some(&mut self.players);
        for (part, (player, heard)) in sounding
            .into_iter()
            .flatten()
            .zip(&self.heard_parts)
            .enumerate()
        {
            if let Some(player) = player {
                let (l, r) = player.tick();
                if self.squeezes[part].is_some() {
                    let whole = &mut self.squeezed[part];
                    whole.0 += l;
                    whole.1 += r;
                } else {
                    left += heard * l;
                    right += heard * r;
                    if metered {
                        let whole = &mut self.squeezed[part];
                        whole.0 += l;
                        whole.1 += r;
                    }
                }
            }
        }
        for (meter, whole) in self.part_meters.iter_mut().zip(&mut self.squeezed) {
            meter.hear(whole.0.abs().max(whole.1.abs()));
        }
        for ((squeeze, whole), heard) in self
            .squeezes
            .iter_mut()
            .zip(&mut self.squeezed)
            .zip(&self.heard_parts)
        {
            if let Some(squeeze) = squeeze {
                let (l, r) = squeeze.tick(whole.0, whole.1);
                left += heard * l;
                right += heard * r;
            }
            *whole = (0.0, 0.0);
        }

        // A band has a bass of its own: the drone stays out of it, unless
        // the piece wrote one for it.
        let drone_layers = if self.skimming || (self.has_band() && !self.mixed) {
            0
        } else {
            self.drone.len()
        };
        let (mut drone_left, mut drone_right) = (0.0f32, 0.0f32);
        for (index, layer) in self.drone.iter_mut().enumerate().take(drone_layers) {
            let level = &mut self.drone_level[index];
            *level += (self.drone_target[index] - *level) * 0.002;
            let (a, b) = layer.tick();
            let gain = *level * self.drone_gain[index];
            drone_left += gain * (a + 0.6 * b);
            drone_right += gain * (b + 0.6 * a);
        }
        let (drone_left, drone_right) = (heard_drone * drone_left, heard_drone * drone_right);

        // What goes to the reverberation is not the whole mix. A reverb
        // answers a held low tone with an arbitrary phase in each ear,
        // which pulls the bass out of the centre and can set the two sides
        // against each other. So the drone sends only a little, and the
        // send loses its lowest octaves.
        let mut still_send = (0.0f32, 0.0f32);
        let mut band = (0.0f32, 0.0f32);
        let mut band_send = (0.0f32, 0.0f32);
        let mut place_step = None;
        let mut heard_band = heard_band;
        let new_synthetic = self.place.has_reading_place();
        let mut synthetic = f32::from(new_synthetic);
        let mut train = f32::from(self.place.train());
        if let Some(fade) = &self.place_fade {
            let enter = fade.enter();
            let old_synthetic = fade.has_reading_place();
            synthetic = synthetic * enter + f32::from(old_synthetic) * (1.0 - enter);
            train = train * enter + f32::from(fade.train()) * (1.0 - enter);
        }
        if train != 0.0 {
            heard_band[2] *= 1.0 - 0.59 * train;
        }
        if let Some(lofi) = &mut self.lofi {
            if !lofi.driven && lofi.clock.due(self.frame) {
                place_step = Some(lofi.groove.next_step());
                let harmony = self.conductor.harmony();
                let fullness = self.conductor.fullness();
                lofi.groove.advance(&harmony, fullness, &mut lofi.events);
                if !self.skimming {
                    for event in lofi.events.iter() {
                        lofi.band.play(event);
                        // Both timbres follow the same notes even while one
                        // is silent: a fade can start between two attacks.
                        if let Some(players) = &mut lofi.reading_band {
                            players.play(event);
                        }
                    }
                }
                lofi.clock
                    .advance(lofi.groove.step_seconds() * self.sample_rate);
            }
            if !self.skimming {
                // Each player is turned down inside the band, before its
                // tape.
                let frame = lofi.band.tick_reading(
                    heard_band,
                    lofi.reading_band
                        .as_mut()
                        .map(|players| (players, synthetic)),
                );
                band = frame.direct;
                band_send = frame.send;
            }
        }
        if let Some(written) = &mut self.written {
            if self.frame as f64 >= written.next_step {
                let seconds = written.playhead.step_seconds(&written.piece);
                // What is written swings as the piece says, or as its band
                // does, and waits for a band that plays behind the beat.
                let band = self.lofi.as_ref().filter(|lofi| lofi.driven);
                let swing = written
                    .piece
                    .swing
                    .or(band.map(|lofi| lofi.groove.swing()))
                    .unwrap_or(0.0);
                let delay = if band.is_some() { groove::LEAD } else { 0.0 };
                written.playhead.set_feel(swing, delay);
                written
                    .playhead
                    .advance(&written.piece, &mut written.events);
                // The first note a step writes for a line takes the place
                // of whatever still waits there; the others of its chord
                // wait beside it.
                let mut first = [true; Layer::MOST];
                // Gone through unsounded, a step is counted and no one
                // is told of its notes.
                let told = if self.skimming { 0 } else { usize::MAX };
                for event in written.events.iter().take(told) {
                    // A note of a line that an instrument plays goes to
                    // it, and its synthesiser is not told.
                    if let Event::Note {
                        layer,
                        note,
                        velocity,
                        seconds,
                        late,
                        pedal,
                        slide,
                    } = *event
                    {
                        if let Some(line) = &mut written.lines[layer.place()] {
                            let wait = (late.max(0.0) * self.sample_rate) as u32;
                            if std::mem::take(&mut first[layer.place()]) {
                                line.next = [None; CHORD];
                            }
                            // Under the pedal the note rings on once its
                            // key is let go, if what plays it has one.
                            let held = if line.pedal { seconds + pedal } else { seconds };
                            if let Some(free) = line.next.iter_mut().find(|slot| slot.is_none()) {
                                *free = Some((wait, note, velocity, held, slide));
                            }
                            // Where it starts in a recording is taken as
                            // the note is: the step it is written on.
                            let (section, step) = written.playhead.sounding();
                            let from = written.piece.starts_from(section, step, layer);
                            line.player.start_from(f64::from(from));
                            // And a note marked as a slide is one read
                            // backwards, on a recording.
                            line.player.read_backwards(slide);
                            continue;
                        }
                    }
                    // A breath goes the same way: to the line's own
                    // synthesiser, or nowhere if an instrument plays it.
                    if let Event::Breath {
                        layer,
                        seconds,
                        late,
                    } = *event
                    {
                        if let Some(line) = &mut written.lines[layer.place()] {
                            line.player.inhale(seconds, late);
                            continue;
                        }
                    }
                    // The pedal is for the piano's free strings, which
                    // answer under it: no machine has one.
                    if let Event::Pedal { seconds } = *event {
                        if let Some(answer) = &mut written.answer {
                            answer.press(seconds, self.sample_rate);
                        }
                        continue;
                    }
                    // A chord of the strings goes to the instrument
                    // that plays them, if there is one, and the string
                    // machine is not told: struck at the usual strength,
                    // and held for as long as it is written.
                    if let Event::Chord {
                        notes,
                        count,
                        seconds,
                    } = *event
                    {
                        if let Some(chords) = &mut written.chords {
                            chords.next = [None; CHORD];
                            for (slot, note) in chords.next.iter_mut().zip(&notes[..count]) {
                                *slot = Some((0, *note, 1.0, seconds, false));
                            }
                            continue;
                        }
                    }
                    // A drum of a recorded kit is struck here, when its
                    // moment comes; the machines are told all the same,
                    // for what follows the kick. A closed hat closes the
                    // open one.
                    if let Event::Drum {
                        drum,
                        velocity,
                        late,
                    } = *event
                    {
                        if matches!(drum, Drum::Hat | Drum::HatPedal) {
                            if let Some(open) = &mut written.kit[Drum::Open.place()] {
                                open.choke();
                            }
                        }
                        if written.kit[drum.place()].is_some() {
                            let wait = (late * self.sample_rate) as i64;
                            if let Some(slot) = written.strokes.iter_mut().find(|s| s.is_none()) {
                                *slot = Some((wait, drum, velocity));
                            }
                        }
                    }
                    // A recorded voice starts again with the section,
                    // for a line of the piece's own as for a machine.
                    if let Event::Step { seconds, into } = *event {
                        for line in written.lines.iter_mut().flatten() {
                            line.player.start_voice(into * seconds);
                        }
                    }
                    written.machines.play(event);
                }
                // The loops follow the chord this step is on, and those
                // that waited for the grid start with it.
                let (section, step) = written.playhead.sounding();
                let playing = &written.piece.sections[section];
                self.chord = playing.chord_notes(step);
                // A slice of what was just heard, said again from here.
                if let Some((steps, first)) = playing.again_at(step).filter(|_| !self.skimming) {
                    let frames = (steps as f64 * seconds * self.sample_rate) as usize;
                    self.again_asked = Some((frames, first));
                }
                // The band plays the same step, with the players the
                // section asks for. It counts sixteenths: where the
                // section is counted finer, it plays on those only.
                let fine = playing.fine;
                // Once a piece has ended nothing plays its last step
                // again: not the band, not a loop that waited for it.
                let over = written.playhead.over();
                let band = self.lofi.as_mut().filter(|lofi| lofi.driven && !over);
                if let Some(lofi) = band {
                    if step.is_multiple_of(fine) {
                        lofi.groove.follow(
                            playing.tempo_at(step),
                            swing,
                            step / fine,
                            playing.band,
                            playing.written_at(step),
                        );
                        let harmony = self.conductor.harmony();
                        let fullness = self.conductor.fullness();
                        lofi.groove.advance(&harmony, fullness, &mut lofi.events);
                        if !self.skimming {
                            for event in lofi.events.iter() {
                                lofi.band.play(event);
                            }
                        }
                    }
                    // Where the section writes no chord, the loops follow
                    // the band's.
                    if self.chord == 0 {
                        self.chord = lofi.groove.chord_notes();
                    }
                }
                for index in 0..self.voices.len() {
                    let voice = &mut self.voices[index];
                    if voice.waiting && !over && step.is_multiple_of(voice.grid * fine) {
                        voice.waiting = false;
                        let gain = self.part_gain[voice.part];
                        if gain > 0.0 {
                            // The step just played is this one: the next
                            // falls when it is over.
                            let held = held_frames(voice, self.sample_rate);
                            let rubbed = rubbed_ahead(written, held / self.sample_rate - seconds);
                            let note = note_for(&self.conductor, self.chord, rubbed, voice);
                            let crowd = among(&self.voices, &self.ringing, index, self.frame);
                            let voice = &mut self.voices[index];
                            self.ringing[index] = rings_until(voice, self.frame, self.sample_rate);
                            #[cfg(test)]
                            {
                                self.played[index] = note;
                            }
                            let touch = touched(
                                self.touches[voice.part],
                                self.touch_seed,
                                index,
                                self.struck[index],
                            );
                            self.struck[index] = self.struck[index].wrapping_add(1);
                            if !self.skimming {
                                sound(
                                    voice,
                                    note,
                                    gain * crowd * touch,
                                    self.sample_rate,
                                    &mut self.players,
                                );
                            }
                        }
                    }
                }
                written.step_frames = seconds * self.sample_rate;
                written.next_step += written.step_frames;
            }
        }
        if let Some(reading) = &mut self.reading {
            if reading.clock.due(self.frame) {
                place_step = Some(reading.step);
            }
            let out = reading.tick(
                self.frame,
                self.sample_rate,
                &self.conductor,
                self.skimming,
                heard_band,
            );
            if out != (0.0, 0.0) {
                band = (band.0 + out.0, band.1 + out.1);
                band_send = (band_send.0 + 0.16 * out.0, band_send.1 + 0.16 * out.1);
            }
        }
        if self.skimming {
            // Everything that decides what is played next has been done:
            // none of what sounds is run.
            self.frame += 1;
            return (0.0, 0.0);
        }
        if let Some(written) = &mut self.written {
            // The drums of a recorded kit first: the machines mix them
            // with this frame. A piece that has none is not slowed.
            if written.kit.iter().any(Option::is_some) {
                for slot in &mut written.strokes {
                    match *slot {
                        Some((wait, drum, velocity)) if wait <= 0 => {
                            if let Some(struck) = &mut written.kit[drum.place()] {
                                struck.strike(drum, velocity);
                            }
                            *slot = None;
                        }
                        Some((wait, drum, velocity)) => *slot = Some((wait - 1, drum, velocity)),
                        None => {}
                    }
                }
                let mut frames = [(0.0, 0.0); Drum::COUNT];
                for (frame, drum) in frames.iter_mut().zip(&mut written.kit) {
                    if let Some(drum) = drum {
                        *frame = drum.tick();
                    }
                }
                written.machines.feed_drums(frames);
            }
            // Beside whatever a lofi band already put there.
            let frame = written.machines.tick();
            band = (band.0 + frame.direct.0, band.1 + frame.direct.1);
            band_send = (band_send.0 + frame.send.0, band_send.1 + frame.send.1);
            still_send = frame.still;
            // What the lines of the piece's own feed the echo, which is
            // the machines': it takes it with the next frame.
            let mut fed: Option<(f32, f32)> = None;
            // And what the echoes they have to themselves give back.
            let mut repeats: Option<(f32, f32)> = None;
            let echo_rings = (f64::from(ECHO_RINGS_SECONDS) * self.sample_rate) as u32;
            // How far the kick has the mix ducked in this frame: a line
            // of the piece's own gives way by its share of it.
            let duck = written.machines.duck();
            // What the lines on the engine's piano sound together, for
            // its free strings to answer; and of those lines, the share
            // of the rooms of the one that sends most.
            let mut piano = (0.0f32, 0.0f32);
            let mut piano_rooms = (0.0f32, 0.0f32);
            for line in written
                .lines
                .iter_mut()
                .flatten()
                .chain(&mut written.chords)
            {
                let struck = line.struck();
                for slot in &mut line.next {
                    match *slot {
                        Some((0, note, velocity, seconds, slide)) => {
                            if line.own.is_some() {
                                line.player.play_written(note, velocity, seconds, slide);
                            } else {
                                line.player.play(
                                    note,
                                    LINE_LEVEL * velocity * struck,
                                    seconds,
                                    line.attack,
                                    line.release,
                                );
                            }
                            *slot = None;
                        }
                        Some((wait, note, velocity, seconds, slide)) => {
                            *slot = Some((wait - 1, note, velocity, seconds, slide));
                        }
                        None => {}
                    }
                }
                let (l, r) = line.player.tick();
                // Through its equaliser, and a line of the piece's own
                // under the kick, as one of the five is in the machines.
                let (l, r) = line.mixed.tick((l, r), duck, line_glide);
                // A level glides, as a machine's does in the mix. Where
                // no strike is set apart it stays at one, and the line
                // is what it was, to the bit.
                line.gain += (line.asked() - line.gain) * line_glide;
                let through = line.heard * line.gain * line.trim;
                let (l, r) = (through * l, through * r);
                // What is heard of it from one place, for headphones.
                let whole = 0.5 * (l + r);
                // A synthesiser of the line's own stands where its block
                // puts it, and feeds the echo as a machine does.
                let (l, r) = match line.own {
                    Some((sides, echo)) => {
                        let (l, r) = (sides.0 * l, sides.1 * r);
                        match &mut line.echo {
                            // An echo of its own, in its own time, as
                            // a machine has: its repeats are heard with
                            // the others'.
                            Some(own) if line.delay > 0.0 || line.ringing > 0 => {
                                let into = if line.delay > 0.0 {
                                    own.set_frames(written.machines.echo_frames(line.delay));
                                    line.ringing = echo_rings;
                                    (echo * l, echo * r)
                                } else {
                                    // No longer asked for: it is fed
                                    // nothing, and gives back what is
                                    // left on its tape.
                                    line.ringing -= 1;
                                    (0.0, 0.0)
                                };
                                let back = own.tick(into.1, into.0);
                                repeats = Some((
                                    repeats.map_or(0.0, |all: (f32, f32)| all.0) + back.0,
                                    repeats.map_or(0.0, |all: (f32, f32)| all.1) + back.1,
                                ));
                            }
                            _ => {}
                        }
                        // With no time of its own it feeds the echo all
                        // the machines share.
                        if line.delay <= 0.0 && echo > 0.0 {
                            fed = Some((
                                fed.map_or(0.0, |fed: (f32, f32)| fed.0) + echo * l,
                                fed.map_or(0.0, |fed: (f32, f32)| fed.1) + echo * r,
                            ));
                        }
                        (l, r)
                    }
                    // An instrument stands where it puts itself, unless
                    // its line moves it.
                    None => match line.stands {
                        Some((left, right, width)) => {
                            let middle = 0.5 * (l + r);
                            let apart = 0.5 * width * (l - r);
                            (left * middle + apart, right * middle - apart)
                        }
                        None => (l, r),
                    },
                };
                // For headphones such a line is heard from its place
                // around the listener, as a machine is. What it feeds
                // the echo and the rooms is what it is between the two
                // sides, taken above, as a machine's is.
                let heard = match &mut line.around {
                    Some(orbit) => orbit.tick(crate::machines::LINE_PLACED * whole),
                    None => (l, r),
                };
                band = (band.0 + heard.0, band.1 + heard.1);
                if line.player.piano_table().is_some() {
                    piano = (piano.0 + l, piano.1 + r);
                    if line.reverb >= piano_rooms.0 {
                        piano_rooms = (line.reverb, line.still);
                    }
                }
                // Its share of the room: an instrument's as its block
                // says, and a synthesiser's as much as a machine sends.
                let room = if line.own.is_some() {
                    line.send * line.reverb
                } else {
                    line.reverb
                };
                if line.still > 0.0 {
                    let moving = room * (1.0 - line.still);
                    let held = room * line.still;
                    band_send = (band_send.0 + moving * l, band_send.1 + moving * r);
                    still_send = (still_send.0 + held * l, still_send.1 + held * r);
                } else {
                    band_send = (band_send.0 + room * l, band_send.1 + room * r);
                }
                // Its cloud, if it asks for one: its own last seconds as
                // grains, beside it and into the room, as a synthesiser's
                // are. One that asks for none is not run.
                line.clouding += (line.clouded - line.clouding) * line_glide;
                if let Some(cloud) = line.cloud.as_mut().filter(|_| line.clouding > 1e-4) {
                    let grains = cloud.tick(0.5 * (l + r), &line.shape);
                    let grains = (line.clouding * grains.0, line.clouding * grains.1);
                    band = (band.0 + grains.0, band.1 + grains.1);
                    band_send = (band_send.0 + grains.0, band_send.1 + grains.1);
                }
            }
            if let Some((left, right)) = fed {
                written.machines.feed_echo(left, right);
            }
            if let Some((left, right)) = repeats {
                written.machines.feed_repeats(left, right);
            }
            // Under the pedal the piano's free strings answer what its
            // lines sound, and are heard and sent to the rooms as they
            // are. With the pedal up nothing is added, and a piece that
            // writes none is what it was, to the bit.
            if let Some(answer) = &mut written.answer {
                let (l, r) = answer.tick(piano.0, piano.1);
                if (l, r) != (0.0, 0.0) {
                    let (reverb, still) = piano_rooms;
                    let moving = reverb * (1.0 - still);
                    let held = reverb * still;
                    band = (band.0 + l, band.1 + r);
                    band_send = (band_send.0 + moving * l, band_send.1 + moving * r);
                    still_send = (still_send.0 + held * l, still_send.1 + held * r);
                }
            }
        }

        let mut place = self.place.tick_on(place_step);
        if let Some(fade) = &mut self.place_fade {
            place = fade.blend(place, place_step);
            if fade.done() {
                self.place_fade = None;
            }
        }
        let place_send = (heard_place * place.send.0, heard_place * place.send.1);
        let place_direct = (heard_place * place.direct.0, heard_place * place.direct.1);
        let mut send = [
            left + place_send.0 + band_send.0 + DRONE_SEND * drone_left,
            right + place_send.1 + band_send.1 + DRONE_SEND * drone_right,
        ];
        for (sample, low) in send.iter_mut().zip(&mut self.send_low) {
            *low += self.send_cut * (*sample - *low);
            *sample -= *low;
        }
        // What climbed an octave out of the tail goes round again, beside
        // what is sent: counted as sent, so that the guard below holds
        // the two together.
        // The room's first echoes, of what is sent and not of what
        // climbed: heard beside the reverberation's answer, and left out
        // of what the guard below counts.
        let early = if self.walls > 0.0 {
            let echoes = self.early.tick(send[0], send[1]);
            let level = EARLY_LEVEL * self.walls;
            (level * echoes.0, level * echoes.1)
        } else {
            (0.0, 0.0)
        };
        send[0] += self.climbed.0;
        send[1] += self.climbed.1;
        let (wet_left, wet_right) = self.reverb.tick(send[0], send[1]);
        let sent = send[0] * send[0] + send[1] * send[1];
        // The room that holds still, once a sound has asked for it: what
        // it returns is heard with the other's, and counted with it.
        if still_send != (0.0, 0.0) {
            self.still_awake = true;
        }
        let (wet_left, wet_right, sent) = if self.still_awake {
            let mut still = [still_send.0, still_send.1];
            for (sample, low) in still.iter_mut().zip(&mut self.still_low) {
                *low += self.send_cut * (*sample - *low);
                *sample -= *low;
            }
            let wet = self.still.tick(still[0], still[1]);
            (
                wet_left + wet.0,
                wet_right + wet.1,
                sent + still[0] * still[0] + still[1] * still[1],
            )
        } else {
            (wet_left, wet_right, sent)
        };
        self.sent += self.return_follow * (sent - self.sent);
        self.returned +=
            self.return_follow * (wet_left * wet_left + wet_right * wet_right - self.returned);
        // Nothing to go by until the reverberation has something to return.
        if let Some(led) = self.led {
            self.return_gain = led.return_gain;
        } else if self.returned > 1e-9 {
            let wanted = (RETURN_CEILING * self.sent / self.returned)
                .sqrt()
                .clamp(RETURN_FLOOR, 1.0);
            self.return_gain += self.return_follow * (wanted - self.return_gain);
        }
        #[cfg(test)]
        let raw = (wet_left, wet_right);
        let (wet_left, wet_right) = (self.return_gain * wet_left, self.return_gain * wet_right);
        self.climbed = if self.shimmer > 1e-4 {
            let feed = SHIMMER_FEED * self.shimmer;
            let up = self.climb.tick(wet_left, wet_right);
            (feed * up.0, feed * up.1)
        } else {
            (0.0, 0.0)
        };
        #[cfg(test)]
        {
            let square = |l: f32, r: f32| f64::from(l * l + r * r);
            self.probe[4] += square(WET * raw.0, WET * raw.1);
            self.probe[0] += square(DRY * drone_left, DRY * drone_right);
            self.probe[1] += square(send[0], send[1]);
            self.probe[2] += square(wet_left, wet_right);
        }
        let mut air = [0.0f32; 2];
        for (side, sample) in air.iter_mut().enumerate() {
            let band = self.air_high[side].tick(self.air[side].tick()).high;
            *sample = heard_place * self.air_gain * self.air_low[side].tick(band).low;
        }
        // For headphones the drone is heard from in front and the air
        // from behind; what goes to the reverberation was taken above,
        // before either was placed.
        let (drone_left, drone_right, air) = match &mut self.around {
            None => (drone_left, drone_right, air),
            Some((front, behind)) => {
                let drone = front.tick(drone_left, drone_right);
                let air = behind.tick(air[0], air[1]);
                (drone.0, drone.1, [air.0, air.1])
            }
        };
        left += drone_left + air[0] + band.0;
        right += drone_right + air[1] + band.1;
        let fade = (self.frame as f64 / self.fade_in_frames).min(1.0) as f32;
        let fade = fade * fade;
        self.frame += 1;
        #[cfg(test)]
        {
            self.probe[3] += f64::from(DRY * DRY * (left * left + right * right));
        }
        // A section may shut the room: what comes back from the
        // reverberation is then turned down, its first walls with it. A
        // piece that never does is the same sum as it always was.
        let (wet_left, wet_right, early) = if self.back.0 < 1.0 {
            let back = self.back.0;
            (
                back * wet_left,
                back * wet_right,
                (back * early.0, back * early.1),
            )
        } else {
            (wet_left, wet_right, early)
        };
        let mut left = fade * (DRY * left + WET * space * wet_left + place_direct.0);
        let mut right = fade * (DRY * right + WET * space * wet_right + place_direct.1);
        // Added apart, so that a piece without them is the same sum as
        // it always was.
        if self.walls > 0.0 {
            left += fade * WET * space * early.0;
            right += fade * WET * space * early.1;
        }
        // What a section hears the whole piece through, where it asks:
        // dulled above a frequency, thinned under another. A piece that
        // asks for neither is not passed through either.
        let (left, right) = if self.whole.0 < DULLS.1 {
            (
                self.whole_dull[0].tick(left).low,
                self.whole_dull[1].tick(right).low,
            )
        } else {
            (left, right)
        };
        let (left, right) = if self.whole.1 > THINS.0 {
            (
                self.whole_thin[0].tick(left).high,
                self.whole_thin[1].tick(right).high,
            )
        } else {
            (left, right)
        };
        // The piece's own level comes before the limiter, which then
        // keeps a piece turned up under the ceiling like any other.
        let left = self.level * self.scoop[0].dip(left, self.scoop_depth);
        let right = self.level * self.scoop[1].dip(right, self.scoop_depth);

        // The limiter: it follows the loudest of the two sides, at once on
        // the way up and slowly on the way down, and turns both down by
        // what it takes to keep that under the ceiling.
        if let Some(led) = self.led {
            // One track of a piece: turned down and bent as the whole
            // is at this frame, so that the tracks add up to it.
            return (led.shape.0 * left, led.shape.1 * right);
        }
        let before = (left, right);
        let loudest = left.abs().max(right.abs());
        self.crest = if loudest > self.crest {
            loudest
        } else {
            self.crest + (loudest - self.crest) * self.crest_release
        };
        let gain = if self.crest > self.reach {
            self.reach / self.crest
        } else {
            1.0
        };
        let (left, right) = if self.flattens {
            // The same ceiling as the soft stage gives a piece without
            // `clip`, so that neither stands above the other.
            let ceiling = LIMIT.tanh();
            let knee = FLATTEN_KNEE * ceiling;
            (
                flatten(left * gain, knee, ceiling),
                flatten(right * gain, knee, ceiling),
            )
        } else {
            ((left * gain).tanh(), (right * gain).tanh())
        };
        if self.arriving == 0 {
            self.lead.shape = shape(before, (left, right), gain);
            return (left, right);
        }
        // A piece gone straight to comes in over a moment. This is the
        // last thing done to the sound, so that nothing before it, the
        // limiter least of all, knows the piece was not heard till now.
        let along = 1.0 - self.arriving as f32 / self.arrive_frames.max(1) as f32;
        self.arriving -= 1;
        let rise = along * along * (3.0 - 2.0 * along);
        self.lead.shape = shape(before, (rise * left, rise * right), rise * gain);
        (rise * left, rise * right)
    }
}

/// A piece rendered in tracks: the whole of it, and each of its sounds
/// in a track of its own, made together so that the tracks add up to
/// the whole. A track carries its sound's own share of the echo and of
/// the reverberation.
///
/// One sound rendered alone goes alone through what is done to the
/// whole sound, the limiter and the widening, and so is not its share
/// of the piece. Here every track is turned down, bent and widened as
/// the whole is, frame by frame.
pub struct Tracks {
    whole: AmbientEngine,
    names: Vec<String>,
    alone: Vec<AmbientEngine>,
    frame: Vec<(f32, f32)>,
}

impl Tracks {
    /// `make` builds the engine the piece is rendered with, and is called
    /// once for the whole and once for each track: the engines must be
    /// alike. `names` are the sounds, as [`Heard::only`] takes them; each
    /// is a track.
    ///
    /// # Errors
    ///
    /// A name the piece does not have is refused, with the names it has.
    pub fn new(
        piece: Option<&Piece>,
        names: &[&str],
        mut make: impl FnMut() -> AmbientEngine,
    ) -> Result<Self, String> {
        // The hiss of the band's tape and the crackle of its record are
        // nobody's: they go on the track of the first player of the band,
        // and on no other.
        let mut surface = 1.0;
        let alone = names
            .iter()
            .map(|name| {
                let mut engine = make();
                let heard = Heard::only(piece, &[name])?;
                engine.hear_at_once(heard);
                if let Some(lofi) = &mut engine.lofi {
                    lofi.band.surface = surface;
                    if heard.band() {
                        surface = 0.0;
                    }
                }
                Ok(engine)
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            whole: make(),
            names: names.iter().map(|name| (*name).to_string()).collect(),
            frame: vec![(0.0, 0.0); alone.len()],
            alone,
        })
    }

    /// The sounds, in the order of their tracks.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Does to the whole and to every track what `each` does to one
    /// engine: where to start from, say.
    pub fn each(&mut self, mut each: impl FnMut(&mut AmbientEngine)) {
        each(&mut self.whole);
        self.alone.iter_mut().for_each(each);
    }

    /// Fills `whole` as [`AmbientEngine::render`] does, and each of
    /// `tracks` with one sound, in the order of [`Tracks::names`]. Every
    /// buffer is as long as `whole`.
    ///
    /// # Panics
    ///
    /// If there are not as many buffers as tracks, or one is shorter
    /// than `whole`.
    pub fn render(&mut self, whole: &mut [f32], tracks: &mut [Vec<f32>]) {
        assert_eq!(tracks.len(), self.alone.len(), "one buffer for each track");
        for (at, frame) in whole.chunks_exact_mut(2).enumerate() {
            let (left, right) = self.whole.frame_in_tracks(&mut self.alone, &mut self.frame);
            frame[0] = left;
            frame[1] = right;
            for (track, (left, right)) in tracks.iter_mut().zip(&self.frame) {
                track[2 * at] = *left;
                track[2 * at + 1] = *right;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lofi_reading_timbres_both_sustain_keys_between_attacks() {
        // The approved reading fade must not stop a held Lofi chord while
        // only its timbre changes. Keep the same harmony on both solo runs.
        use crate::Scene;
        let rate = 8_000u32;
        let r = rate as usize;
        let seed = crate::seed_from_text("4f2a91");
        let config = AmbientConfig {
            seed,
            sample_rate: rate,
            style: Style::Lofi,
            atmosphere: Atmosphere::TAVERN,
            ..AmbientConfig::default()
        };
        let player = |scene| {
            let mut engine = AmbientEngine::new(config);
            engine.prepare_reading_scene(scene, seed, 0.5);
            engine.hear_at_once(Heard::only(None, &["keys"]).unwrap());
            engine
        };
        let taken = |engine: &mut AmbientEngine, frames| {
            let mut out = vec![0.0; frames * 2];
            engine.render(&mut out);
            out
        };
        let rms = |pcm: &[f32]| (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32).sqrt();
        let (old, new) = (Scene::Taverne, Scene::Train);
        let mut keys = player(old);
        let actual_step = keys.lofi.as_ref().unwrap().groove.step_seconds() * f64::from(rate);
        let frames = 8 * r;
        let recorded = taken(&mut keys, frames);
        let synthetic = taken(&mut player(new), frames);
        let fade = r / 20;
        let keep = r / 50;
        let (at, floor) = (4..40)
            .filter_map(|step| {
                // Measure at the back of a step, but finish before the next
                // grid line, so a newly struck note cannot rescue the fade.
                let end = ((step + 1) as f64 * actual_step).floor() as usize - 2;
                if end >= frames {
                    return None;
                }
                let at = end - fade - keep;
                let range = 2 * (at + fade)..2 * end;
                let floor = rms(&recorded[range.clone()]).min(rms(&synthetic[range]));
                Some((at, floor))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(floor > 0.015, "unusable held-chord witness: {floor}");
        for (from, to, witness) in [(old, new, &synthetic), (new, old, &recorded)] {
            let mut engine = player(from);
            taken(&mut engine, at);
            engine.glide_atmosphere(
                Atmosphere::TAVERN,
                PlaceSound::for_reading(to, seed, f64::from(rate), 0.5),
                fade as u32,
            );
            let got = taken(&mut engine, fade + keep);
            let post = rms(&got[2 * fade..]);
            let held = rms(&witness[2 * (at + fade)..2 * (at + fade + keep)]);
            assert!(
                post > 0.72 * held,
                "{from:?} to {to:?}: {post} vs uninterrupted {held}"
            );
            assert!(engine.place_fade.is_none());
            println!("{from:?} to {to:?}: chord after fade RMS {post:.6}, solo witness {held:.6}");
        }
    }

    #[test]
    fn folk_uses_major_modes_unless_action_owns_the_harmony() {
        // Check the conductor the players actually take their notes from.
        let config = AmbientConfig {
            seed: 7,
            sample_rate: 8_000,
            style: Style::Folk,
            atmosphere: Atmosphere::TAVERN,
            ..AmbientConfig::default()
        };
        let mut folk = AmbientEngine::new(config);
        assert_eq!(folk.conductor.harmony().scale[2], 4);
        let action = AmbientEngine::new(AmbientConfig {
            atmosphere: Atmosphere::ACTION,
            ..config
        });
        assert_eq!(action.conductor.harmony().scale[2], 3);
        folk.set_atmosphere(Atmosphere::ACTION);
        folk.skim(50.0);
        assert_eq!(folk.conductor.harmony().scale[2], 3);
        folk.set_atmosphere(Atmosphere::TAVERN);
        folk.skim(50.0);
        assert_eq!(folk.conductor.harmony().scale[2], 4);
    }

    #[test]
    fn the_tracks_of_a_piece_add_up_to_it_and_leave_it_as_it_is() {
        // Drums past the limiter over a chord that gives way under them
        // and a melody; the lofi band, on one tape; what the engine
        // composes by itself.
        const LOUD: &str = "tempo 120\nlevel 3\n[sound strings]\nlevel 0.3\n[sound drums]\nlevel 2\n[a]\nbars 2\nstrings: [a2 e3 a3]:32\nlead: a4:8 c5:8 e5:16\nkick: x.......x....... x...x...x...x...";
        let written = Piece::parse(LOUD).unwrap_or_else(|error| panic!("{error}"));
        for (piece, style) in [
            (Some(written), Style::Ambient),
            (None, Style::Lofi),
            (None, Style::Ambient),
        ] {
            let config = AmbientConfig {
                seed: 5,
                style,
                sample_rate: 32_000,
                ..AmbientConfig::default()
            };
            let make = || match piece.clone() {
                Some(piece) => AmbientEngine::with_piece(config, piece),
                None => AmbientEngine::new(config),
            };
            let names: Vec<String> = match &piece {
                Some(piece) => Heard::used(piece),
                None => Heard::names(None),
            };
            let names: Vec<&str> = names
                .iter()
                .map(String::as_str)
                .filter(|name| *name != "band")
                .collect();
            let mut tracks = Tracks::new(piece.as_ref(), &names, make).unwrap();
            let mut whole = vec![0.0f32; 2 * 32_000 * 8];
            let mut alone = vec![vec![0.0f32; whole.len()]; names.len()];
            tracks.render(&mut whole, &mut alone);

            // The whole is the piece as it is rendered without tracks.
            let mut plain = vec![0.0f32; whole.len()];
            make().render(&mut plain);
            assert!(whole == plain, "{style:?}: the whole is not the piece");

            // More than one track sounds, and together they are the
            // whole, to what adding numbers up loses.
            let sounding = alone
                .iter()
                .filter(|track| track.iter().any(|sample| sample.abs() > 1e-3))
                .count();
            assert!(sounding > 1, "{style:?}: {sounding} of {names:?}");
            let (mut apart, mut energy) = (0.0f64, 0.0f64);
            for (at, sample) in whole.iter().enumerate() {
                let sum: f32 = alone.iter().map(|track| track[at]).sum();
                apart += f64::from(sum - sample).powi(2);
                energy += f64::from(*sample).powi(2);
            }
            assert!(
                energy > 0.0 && apart < 1e-10 * energy,
                "{style:?}: {apart} of {energy}"
            );
        }
    }

    #[test]
    fn the_loops_of_a_part_share_its_level_rather_than_add_to_it() {
        // Alone, a loop plays at its own level.
        assert_eq!(shared(0), 1.0);
        // Each one that starts while others sound is softer than the
        // last, and none is silenced.
        let gains: Vec<f32> = (0..6).map(shared).collect();
        assert!(gains.windows(2).all(|pair| pair[1] < pair[0]));
        assert!(gains[5] > 0.4);
        // Five notes that have piled up are under four decibels above
        // one, in power, where five at full level are seven.
        let together: f32 = gains[..5].iter().map(|gain| gain * gain).sum();
        assert!(10.0 * together.log10() < 4.0, "{together}");
    }

    #[test]
    fn a_piece_with_drums_may_have_its_peaks_flattened_and_not_dip_on_them() {
        // A held chord, quiet, and a kick every two bars, turned up until
        // the kick alone is well past the limiter.
        const LOUD: &str = "tempo 120\nlevel 3\n[sound strings]\nlevel 0.3\n[sound drums]\nlevel 2\n[a]\nbars 2\nstrings: [a2 e3 a3]:32\nkick: x............... ................";
        let render = |text: &str, block: usize| -> Vec<f32> {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            let config = AmbientConfig {
                sample_rate: 32_000,
                ..AmbientConfig::default()
            };
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0f32; 2 * 32_000 * 8];
            for chunk in out.chunks_mut(2 * block) {
                engine.render(chunk);
            }
            out
        };
        // How far the level between two kicks moves from one stretch to
        // the next, against the same piece played too quietly for any
        // limiter: a limiter that turns down for a kick lets go slowly,
        // and the chord swells back before the next one.
        let quiet = render(&LOUD.replace("level 3", "level 0.25"), 4096);
        let swing = |out: &[f32]| -> f64 {
            let level = |sound: &[f32]| {
                (sound.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / sound.len() as f64)
                    .sqrt()
            };
            // From a fifth of a second after the kick at four seconds,
            // when it is down to its tail, to just before the next, in
            // sixteenths of a second. The limiter takes half a second to
            // let go of a peak this size.
            let alone = 2 * 32_000 * 4 + 2 * 6_000..2 * 32_000 * 8 - 2 * 2_000;
            let ratios: Vec<f64> = out[alone.clone()]
                .chunks_exact(4_000)
                .zip(quiet[alone].chunks_exact(4_000))
                .map(|(loud, quiet)| 20.0 * (level(loud) / level(quiet)).log10())
                .collect();
            ratios.iter().copied().fold(f64::MIN, f64::max)
                - ratios.iter().copied().fold(f64::MAX, f64::min)
        };
        let turned = render(LOUD, 4096);
        let flattened = render(&format!("clip 9\n{LOUD}"), 4096);
        assert!(
            swing(&turned) > 0.5,
            "{} {}",
            swing(&turned),
            swing(&flattened)
        );
        assert!(
            swing(&flattened) < 0.05,
            "{} {}",
            swing(&flattened),
            swing(&turned)
        );
        // The ceiling is the one every piece has.
        let peak = flattened.iter().fold(0.0f32, |peak, v| peak.max(v.abs()));
        assert!(peak <= LIMIT.tanh() + 1e-6, "{peak}");
        // It is the same whatever the size of the blocks asked for, and
        // `clip 0` is no `clip` at all.
        assert_eq!(flattened, render(&format!("clip 9\n{LOUD}"), 61));
        assert_eq!(turned, render(&format!("clip 0\n{LOUD}"), 4096));
        // It is a number of decibels, from none to nine.
        let wrong = Piece::parse(&format!("clip 20\n{LOUD}")).unwrap_err();
        assert!(wrong.message.contains("clip"), "{wrong}");
    }

    #[test]
    fn a_piece_says_how_loud_it_is_beside_others() {
        const QUIET: &str = "tempo 100\n[a]\nbars 2\nstrings: [a2 e3 a3]:32\nlead: a4:8 c5:8 e5:16";
        let loudness = |text: &str| -> f64 {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            let config = AmbientConfig {
                sample_rate: 32_000,
                ..AmbientConfig::default()
            };
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0f32; 2 * 32_000 * 4];
            engine.render(&mut out);
            (out.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / out.len() as f64).sqrt()
        };
        let as_written = loudness(QUIET);
        let halved = loudness(&format!("level 0.5\n{QUIET}"));
        // Well under the limiter, half the level is half the sound.
        assert!(as_written > 0.0);
        assert!(
            (halved / as_written - 0.5).abs() < 0.03,
            "{halved} {as_written}"
        );
        // It is a number between a quarter and four.
        let wrong = Piece::parse(&format!("level 9\n{QUIET}")).unwrap_err();
        assert!(wrong.message.contains("level"), "{wrong}");
    }

    /// Low enough to keep debug-build tests quick; the engine's logic does
    /// not depend on the rate.
    const RATE: u32 = 8_000;

    fn piece(seed: u64, spatial: Spatial) -> AmbientEngine {
        AmbientEngine::new(AmbientConfig {
            seed,
            sample_rate: RATE,
            spatial,
            ..AmbientConfig::default()
        })
    }

    fn render(seed: u64, seconds: usize, block_frames: usize) -> Vec<f32> {
        render_as(Spatial::Stereo, seed, seconds, block_frames)
    }

    fn render_as(spatial: Spatial, seed: u64, seconds: usize, block_frames: usize) -> Vec<f32> {
        let mut engine = piece(seed, spatial);
        let mut out = vec![0.0; seconds * RATE as usize * 2];
        for block in out.chunks_mut(block_frames * 2) {
            engine.render(block);
        }
        out
    }

    #[test]
    fn wind_profiles_keep_classic_blocks_mute_and_reload_contracts() {
        // The accepted wind plan requires classic compatibility and the same
        // routing and reload contract for each new colour, in both placements.
        let sketch = include_str!("../fixtures/pieces/wind.txt");
        let omitted = sketch.replace("wind-profile breeze\n", "");
        for spatial in [Spatial::Stereo, Spatial::Binaural] {
            let play = |text: &str, block: usize, heard: Heard, reload: bool| {
                let config = AmbientConfig {
                    seed: 7,
                    sample_rate: RATE,
                    spatial,
                    ..AmbientConfig::default()
                };
                let mut engine = AmbientEngine::with_piece(config, Piece::parse(text).unwrap());
                engine.set_heard(heard);
                let mut out = vec![0.0; 12 * RATE as usize * 2];
                let (first, last) = out.split_at_mut(6 * RATE as usize * 2);
                for chunk in first.chunks_mut(block * 2) {
                    engine.render(chunk);
                }
                if reload {
                    let position = engine.written.as_ref().unwrap().playhead.sounding();
                    let mut changed =
                        Piece::parse(&text.replace("wind-profile breeze", "wind-profile whistle"))
                            .unwrap();
                    assert!(engine.replace_piece(&mut changed));
                    assert_eq!(
                        engine.written.as_ref().unwrap().playhead.sounding(),
                        position
                    );
                }
                for chunk in last.chunks_mut(block * 2) {
                    engine.render(chunk);
                }
                out
            };
            let classic = play(&omitted, 4096, Heard::ALL, false);
            assert_eq!(
                classic,
                play(&sketch.replace("breeze", "classic"), 97, Heard::ALL, false)
            );
            let no_wind = Heard::ALL.without(Heard::only(None, &["wind"]).unwrap());
            let silent = play(
                &omitted
                    .replace("wind: 0.6 > 0.6", "wind 0")
                    .replace("wind: 0.6 > 0.3", "wind 0"),
                4096,
                Heard::only(None, &["wind"]).unwrap(),
                false,
            );
            for name in ["breeze", "gusts", "whistle"] {
                let zero = sketch
                    .replace("breeze", name)
                    .replace("wind: 0.6 > 0.6", "wind 0")
                    .replace("wind: 0.6 > 0.3", "wind 0");
                assert_eq!(
                    silent,
                    play(&zero, 97, Heard::only(None, &["wind"]).unwrap(), false)
                );
            }
            let muted_classic = play(&omitted, 4096, no_wind, false);
            let mut solos = Vec::new();
            for name in ["breeze", "gusts", "whistle"] {
                let text = sketch.replace("breeze", name);
                let mix = play(&text, 4096, Heard::ALL, false);
                assert_eq!(mix, play(&text, 97, Heard::ALL, false));
                assert_ne!(mix, classic);
                let solo = play(&text, 4096, Heard::only(None, &["wind"]).unwrap(), false);
                assert_eq!(
                    solo,
                    play(&text, 97, Heard::only(None, &["wind"]).unwrap(), false)
                );
                assert!(solo.iter().any(|s| s.abs() > 0.001));
                assert!(mix.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
                let muted = play(&text, 4096, no_wind, false);
                // Mute glides in from ALL at startup, leaving a short room tail.
                assert!(muted[6 * RATE as usize * 2..]
                    .iter()
                    .zip(&muted_classic[6 * RATE as usize * 2..])
                    .all(|(a, b)| (a - b).abs() < 0.00001));
                assert!(muted.iter().any(|s| s.abs() > 0.001));
                solos.push(solo);
            }
            assert!(solos[0] != solos[1] && solos[0] != solos[2] && solos[1] != solos[2]);
            let changed = play(sketch, 4096, Heard::ALL, true);
            assert_eq!(changed, play(sketch, 97, Heard::ALL, true));
            let unchanged = play(sketch, 4096, Heard::ALL, false);
            let cut = 6 * RATE as usize * 2;
            assert_eq!(changed[..cut], unchanged[..cut]);
            assert_ne!(changed[cut..], unchanged[cut..]);
            assert!(changed[cut..cut + 2]
                .iter()
                .zip(&unchanged[cut..cut + 2])
                .all(|(a, b)| (a - b).abs() < 0.001));
        }
    }

    #[test]
    fn a_seed_is_a_piece_whatever_the_block_size() {
        let whole = render(42, 12, 12 * RATE as usize);
        assert_eq!(whole, render(42, 12, 64));
        assert_eq!(whole, render(42, 12, 477));
    }

    #[test]
    fn two_seeds_are_two_pieces() {
        assert_ne!(render(1, 8, 4096), render(2, 8, 4096));
    }

    #[test]
    fn minutes_of_music_stay_audible_bounded_and_finite() {
        for seed in [3, 77] {
            let out = render(seed, 240, 1024);
            assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            // Past the fade-in, no ten-second stretch is silent.
            let window = 10 * RATE as usize * 2;
            for (index, chunk) in out[window..].chunks_exact(window).enumerate() {
                let rms = (chunk.iter().map(|s| s * s).sum::<f32>() / window as f32).sqrt();
                assert!(rms > 0.01, "seed {seed}, window {index}: rms {rms}");
                assert!(rms < 0.5, "seed {seed}, window {index}: rms {rms}");
            }
        }
    }

    #[test]
    fn binaural_is_the_same_piece_placed_differently() {
        let binaural = render_as(Spatial::Binaural, 42, 90, 4096);
        assert_eq!(binaural, render_as(Spatial::Binaural, 42, 90, 61));
        assert!(binaural.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        let stereo = render(42, 90, 4096);
        assert_ne!(binaural, stereo);
        // Same notes at the same moments: the two renderings rise and fall
        // together, second by second.
        let loudness = |out: &[f32]| -> Vec<f32> {
            out.chunks_exact(RATE as usize * 2)
                .map(|second| second.iter().map(|s| s * s).sum::<f32>().sqrt())
                .collect()
        };
        for (a, b) in loudness(&binaural).iter().zip(loudness(&stereo)).skip(5) {
            assert!((0.5..2.0).contains(&(a / b)), "binaural {a}, stereo {b}");
        }
    }

    #[test]
    fn mood_changes_mid_piece_are_exact_bounded_and_heard() {
        let play = |block_frames: usize, change: bool| {
            let mut engine = piece(9, Spatial::Stereo);
            let mut out = vec![0.0; 60 * RATE as usize * 2];
            let (before, after) = out.split_at_mut(10 * RATE as usize * 2);
            for block in before.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            if change {
                engine.set_atmosphere(Atmosphere::CAVE);
                engine.set_intensity(1.0);
            }
            for block in after.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let changed = play(4096, true);
        // The same changes at the same frame give the same music.
        assert_eq!(changed, play(100, true));
        assert!(changed.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert_ne!(changed, play(4096, false));
    }

    fn lofi(seed: u64, density: f32, seconds: usize, block_frames: usize) -> Vec<f32> {
        let mut engine = AmbientEngine::new(AmbientConfig {
            seed,
            style: Style::Lofi,
            sample_rate: RATE,
            density,
            ..AmbientConfig::default()
        });
        let mut out = vec![0.0; seconds * RATE as usize * 2];
        for block in out.chunks_mut(block_frames * 2) {
            engine.render(block);
        }
        out
    }

    #[test]
    fn lofi_is_exact_bounded_audible_and_another_piece_than_ambient() {
        let whole = lofi(42, 0.9, 40, 40 * RATE as usize);
        assert_eq!(whole, lofi(42, 0.9, 40, 64));
        assert_eq!(whole, lofi(42, 0.9, 40, 477));
        assert!(whole.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert_ne!(whole, render(42, 40, 4096));
        let window = 10 * RATE as usize * 2;
        for chunk in whole[window..].chunks_exact(window) {
            let rms = (chunk.iter().map(|s| s * s).sum::<f32>() / window as f32).sqrt();
            assert!((0.01..0.5).contains(&rms), "rms {rms}");
        }
    }

    #[test]
    fn a_fuller_lofi_piece_is_louder_and_busier() {
        let energy = |out: &[f32]| out.iter().map(|s| f64::from(s * s)).sum::<f64>();
        let sparse = lofi(5, 0.05, 60, 4096);
        let full = lofi(5, 1.0, 60, 4096);
        assert!(energy(&full) > 1.5 * energy(&sparse));
    }

    const WRITTEN: &str = "
        tempo 120
        [a]
        bars 4
        wind 0.5
        strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
        sequence: d4 a4 d5 a4 f4 a4 d5 a4
        bass: d2:8 d2:8
        lead: a4:8 d5:8 | c5:16
        kick: x...x...x...x...
        snare: ....x.......x...
        hat: x.x.x.x.x.x.x.x.
    ";

    fn written(seconds: usize, block_frames: usize) -> Vec<f32> {
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let piece = Piece::parse(WRITTEN).unwrap();
        let mut engine = AmbientEngine::with_piece(config, piece);
        let mut out = vec![0.0; seconds * RATE as usize * 2];
        for block in out.chunks_mut(block_frames * 2) {
            engine.render(block);
        }
        out
    }

    fn seconds_of(mut engine: AmbientEngine, seconds: usize) -> Vec<f32> {
        let mut out = vec![0.0; seconds * RATE as usize * 2];
        for block in out.chunks_mut(512) {
            engine.render(block);
        }
        out
    }

    #[test]
    fn the_ambient_style_is_a_file_and_played_from_it_sounds_the_same() {
        let config = AmbientConfig {
            seed: 11,
            sample_rate: RATE,
            // A generated piece is ambient whatever style is asked for.
            style: Style::Lofi,
            ..AmbientConfig::default()
        };
        let style = Piece::parse(include_str!("../styles/ambient.txt")).unwrap();
        let from_file = seconds_of(AmbientEngine::with_piece(config, style), 20);
        let built_in = AmbientConfig {
            style: Style::Ambient,
            ..config
        };
        assert_eq!(from_file, seconds_of(AmbientEngine::new(built_in), 20));
    }

    #[test]
    fn the_lofi_style_is_a_file_and_a_groove_of_ones_own_is_another_piece() {
        let config = AmbientConfig {
            seed: 6,
            sample_rate: RATE,
            density: 0.9,
            ..AmbientConfig::default()
        };
        let built_in = AmbientConfig {
            style: Style::Lofi,
            ..config
        };
        // A groove is lofi whatever style is asked for.
        let style = Piece::parse(include_str!("../styles/lofi.txt")).unwrap();
        let from_file = seconds_of(AmbientEngine::with_piece(config, style), 20);
        let shipped = seconds_of(AmbientEngine::new(built_in), 20);
        assert_eq!(from_file, shipped);

        let own = "[lofi]\ntempo 120\nswing 0\n[lofi keys]\nstrike x...x...x...x...";
        let piece = || Piece::parse(own).unwrap();
        let out = seconds_of(AmbientEngine::with_piece(config, piece()), 20);
        assert_ne!(out, shipped);
        assert!(out.iter().all(|sample| sample.abs() <= 1.0));
        let rms = (out.iter().map(|s| f64::from(s * s)).sum::<f64>() / out.len() as f64).sqrt();
        assert!(rms > 0.01, "silent: {rms}");
        // Like loops, it is read once.
        let mut engine = AmbientEngine::with_piece(config, piece());
        assert!(!engine.replace_piece(&mut piece()));
    }

    #[test]
    fn for_headphones_everything_is_placed_and_keeps_its_level() {
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| f64::from(s * s)).sum::<f64>() / samples.len() as f64).sqrt()
        };
        let render = |spatial: Spatial, style: Style, piece: Option<&str>, block: usize| {
            let config = AmbientConfig {
                seed: 4,
                style,
                spatial,
                sample_rate: RATE,
                density: 0.9,
                ..AmbientConfig::default()
            };
            let mut engine = match piece {
                Some(text) => AmbientEngine::with_piece(config, Piece::parse(text).unwrap()),
                None => AmbientEngine::new(config),
            };
            let mut out = vec![0.0; 20 * RATE as usize * 2];
            for chunk in out.chunks_mut(block * 2) {
                engine.render(chunk);
            }
            out
        };
        // A written piece's machines and the lofi band, which had no place
        // of their own, and the ambient style, whose drone had none.
        for (name, style, piece) in [
            ("machines", Style::Ambient, Some(WRITTEN)),
            ("band", Style::Lofi, None),
            ("drone", Style::Ambient, None),
        ] {
            let plain = render(Spatial::Stereo, style, piece, 512);
            let placed = render(Spatial::Binaural, style, piece, 512);
            assert_ne!(placed, plain, "{name}: nothing was placed");
            assert!(placed.iter().all(|sample| sample.abs() <= 1.0), "{name}");
            // Breadth is not paid for in level: within a decibel and a half.
            let ratio = rms(&placed) / rms(&plain);
            assert!((0.84..1.19).contains(&ratio), "{name}: {ratio}");
            // And it is the same sound however the buffer is cut.
            assert_eq!(
                placed,
                render(Spatial::Binaural, style, piece, 61),
                "{name}"
            );
        }
    }

    #[test]
    fn the_band_follows_the_chords_a_section_writes_as_degrees() {
        // Two chords of two bars each, which at 120 are four seconds: the
        // sixth degree of D dorian, then the fourth.
        const GRID: &str = "format 1
            tempo 120
            key d dorian
            [lofi]
            [only]
            bars 4
            chords: 6:32 4:32";
        let config = AmbientConfig {
            seed: 2,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let set = |classes: &[i32]| classes.iter().fold(0u16, |set, class| set | 1 << class);
        let (sixth, fourth, ninth) = (set(&[11, 2, 5, 9]), set(&[7, 11, 2, 5]), set(&[9]));
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(GRID).unwrap());
        let mut second = vec![0.0; RATE as usize * 2];
        // The chord the band is on, a second into each chord, twice round.
        let mut heard = Vec::new();
        for at in 0..16 {
            engine.render(&mut second);
            if at % 4 == 0 {
                heard.push(engine.lofi.as_ref().unwrap().groove.chord_notes());
            }
        }
        // B, D, F and A, to which the scale gives no ninth the band would
        // play; then G, B, D and F, with their ninth or without.
        assert_eq!((heard[0], heard[2]), (sixth, sixth));
        for chord in [heard[1], heard[3]] {
            assert!(chord == fourth || chord == fourth | ninth, "{chord:#b}");
        }

        // It is another piece than the same band left to draw its chords,
        // and the same one whatever the size of the blocks.
        let render = |text: &str, frames: usize| {
            let mut engine = AmbientEngine::with_piece(config, Piece::parse(text).unwrap());
            let mut out = vec![0.0; 8 * RATE as usize * 2];
            for block in out.chunks_mut(frames * 2) {
                engine.render(block);
            }
            out
        };
        let led = render(GRID, 512);
        assert_ne!(led, render(&GRID.replace("chords: 6:32 4:32", ""), 512));
        assert_eq!(led, render(GRID, 37));

        // A degree changed in a file saved while it plays is taken at the
        // next bar line: here a second into the first chord, which the
        // band is on the tonic of two seconds later.
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(GRID).unwrap());
        engine.render(&mut second);
        let mut saved = Piece::parse(&GRID.replace("6:32", "1:32")).unwrap();
        assert!(engine.replace_piece(&mut saved));
        engine.render(&mut second);
        engine.render(&mut second);
        let (tonic, chord) = (
            set(&[2, 5, 9, 0]),
            engine.lofi.as_ref().unwrap().groove.chord_notes(),
        );
        assert!(chord == tonic || chord == tonic | set(&[4]), "{chord:#b}");
    }

    #[test]
    fn a_band_plays_under_written_sections_as_each_section_asks() {
        const BAND: &str = "format 1
            tempo 120
            key d dorian
            loop rest
            [lofi]
            [play]
            bars 4
            band all
            [rest]
            bars 16
            band none";
        let config = AmbientConfig {
            seed: 2,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let render = |text: &str| {
            let piece = Piece::parse(text).unwrap();
            seconds_of(AmbientEngine::with_piece(config, piece), 30)
        };
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| f64::from(s * s)).sum::<f64>() / samples.len() as f64).sqrt()
        };
        let at = |second: usize| second * RATE as usize * 2;
        // Four bars at 120 are eight seconds of band, then it sits out.
        let out = render(BAND);
        let (playing, resting) = (rms(&out[at(1)..at(8)]), rms(&out[at(20)..at(30)]));
        assert!(playing > 0.02, "the band is not heard: {playing}");
        assert!(
            resting < playing / 8.0,
            "it did not stop: {resting} against {playing}"
        );
        assert!(out.iter().all(|sample| sample.abs() <= 1.0));
        // Written tracks play over it, and the machines do not silence it.
        let over = render(&BAND.replace("band all", "band all\nlead: a4:8 c5:8"));
        assert_ne!(over[..at(8)], out[..at(8)]);
        assert!(rms(&over[at(1)..at(8)]) > 0.8 * playing);
        // The swing is heard.
        assert_ne!(
            render(&BAND.replace("tempo 120", "tempo 120\nswing 0.4")),
            out
        );

        // Who plays is reloaded; the band's rules are another piece.
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(BAND).unwrap());
        let mut same = Piece::parse(&BAND.replace("band none", "band keys")).unwrap();
        assert!(engine.replace_piece(&mut same));
        let mut other = Piece::parse(&BAND.replace("[lofi]", "[lofi]\nswing 0.1")).unwrap();
        assert!(!engine.replace_piece(&mut other));
    }

    #[test]
    fn a_part_can_be_handed_to_the_recorded_piano_or_the_string_machine() {
        let piece = |lines: &str| {
            format!(
                "format 1
                key a minor
                [part one]
                {lines}
                loops 8
                register c4 c6
                level 0.14
                loop 10 13
                hold 1.5 3
                attack 0.2 0.5
                release 0.6 1
                [drone]
                {drone}
                layer 0 2 0.1",
                drone = if lines.contains("drone:") {
                    "instrument reed"
                } else {
                    ""
                },
                lines = lines.replace("drone:", "")
            )
        };
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        let render = |lines: &str| {
            let piece = Piece::parse(&piece(lines)).unwrap_or_else(|error| panic!("{error}"));
            seconds_of(AmbientEngine::with_piece(config, piece), 40)
        };
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| f64::from(s * s)).sum::<f64>() / samples.len() as f64).sqrt()
        };
        let pad = render("instrument pad");
        for other in [
            "instrument keys",
            "instrument ensemble",
            "instrument sequence",
            "instrument bass",
            "instrument lead",
            "instrument polysynth",
            // Their own settings reach the players too.
            "instrument keys\nbrightness 0.3",
            "instrument keys\nvibrato 15 5",
            "instrument ensemble\nbrightness 2",
            "instrument lead\nbrightness 0.5",
            // The part's own settings, and the drone's instrument.
            "instrument strings\nbrightness 0.3",
            "instrument flute\nvibrato 20 6",
            "instrument flute\nbreath 2",
            "instrument pad\ndrone:",
            // A compressor on the part as a whole, loops or player.
            "instrument pad\nsqueeze -40 4",
            "instrument keys\nsqueeze -40 4",
            // Notes struck unevenly, on the loops or on a player.
            "instrument pad\ntouch 0.5",
            "instrument keys\ntouch 0.5",
        ] {
            let out = render(other);
            assert_ne!(out, pad, "{other} changed nothing");
            assert!(out.iter().all(|sample| sample.abs() <= 1.0), "{other}");
            // Each keeps the part's place in the mix, within 6 dB.
            let ratio = rms(&out) / rms(&pad);
            assert!((0.5..2.0).contains(&ratio), "{other}: {ratio}");
        }
        // An evened part is quieter where it was loud, and given back
        // what it asks for.
        let squeezed = rms(&render("instrument keys\nsqueeze -40 4"));
        assert!(squeezed < rms(&render("instrument keys")));
        assert!(squeezed < rms(&render("instrument keys\nsqueeze -40 4 6")));
        // A touch is the seed's: the same piece is the same render, and
        // the notes fall where they fell, each only struck otherwise.
        assert_eq!(
            render("instrument keys\ntouch 0.5"),
            render("instrument keys\ntouch 0.5")
        );
        for (index, struck) in [(0, 0), (0, 1), (3, 0), (7, 250)] {
            assert_eq!(touched(0.0, 3, index, struck), 1.0);
            let touch = touched(0.5, 3, index, struck);
            assert!((0.5..=1.5).contains(&touch) && touch != 1.0, "{touch}");
            assert_eq!(touch, touched(0.5, 3, index, struck));
        }
        assert_ne!(touched(0.5, 3, 0, 0), touched(0.5, 3, 0, 1));
        assert_ne!(touched(0.5, 3, 0, 0), touched(0.5, 3, 1, 0));
        assert_ne!(touched(0.5, 3, 0, 0), touched(0.5, 4, 0, 0));
        // A part is measured where its compressor sits, which changes
        // nothing of what is heard, and only a part that has one says
        // how far it was turned down.
        for lines in ["instrument keys", "instrument pad\nsqueeze -40 4"] {
            let piece = Piece::parse(&piece(lines)).unwrap();
            let mut engine = AmbientEngine::with_piece(config, piece);
            assert!(engine.part_levels().is_empty());
            engine.measure_parts();
            let mut out = vec![0.0f32; 2 * 40 * RATE as usize];
            engine.render(&mut out);
            assert_eq!(out, render(lines), "{lines}");
            let [level] = &engine.part_levels()[..] else {
                panic!("one part");
            };
            assert!(
                level.usual < level.loudest && level.loudest < 0.0,
                "{level:?}"
            );
            assert!(level.usual > -60.0, "{level:?}");
            match level.taken {
                // Four times less above -40 dB: three quarters of what
                // the part's loudest passes it by, or a little less.
                Some(taken) => {
                    let most = 0.75 * (level.loudest + 40.0);
                    assert!(taken > 0.5 * most && taken <= most + 0.01, "{level:?}");
                }
                None => assert!(!lines.contains("squeeze")),
            }
        }
        // The same setting on the same instrument is not a rounding: dark
        // and bright are two renders.
        assert_ne!(
            render("instrument keys\nbrightness 0.3"),
            render("instrument keys\nbrightness 2")
        );
        // For headphones a player's part is placed around the head, like
        // a voice's: the two ears then hear it differently.
        let binaural = AmbientConfig {
            spatial: Spatial::Binaural,
            ..config
        };
        let placed = seconds_of(
            AmbientEngine::with_piece(binaural, Piece::parse(&piece("instrument keys")).unwrap()),
            40,
        );
        assert_ne!(placed, render("instrument keys"));
        assert!(placed.iter().all(|sample| sample.abs() <= 1.0));
        // A piece's own patch reaches the part that plays its synthesiser.
        let patched = format!("{}\n[sound lead]\ncutoff 300", piece("instrument lead"));
        let patched = seconds_of(
            AmbientEngine::with_piece(config, Piece::parse(&patched).unwrap()),
            40,
        );
        assert_ne!(patched, render("instrument lead"));
        // And the pad's own reaches the part that plays the pad.
        let patched = format!(
            "{}\n[sound pad]\ncutoff 300\nvoices 1",
            piece("instrument polysynth")
        );
        let patched = seconds_of(
            AmbientEngine::with_piece(config, Piece::parse(&patched).unwrap()),
            40,
        );
        assert_ne!(patched, render("instrument polysynth"));
    }

    /// A piece of one part on `instrument`, and a drone.
    fn one_part(instrument: &str) -> Piece {
        one_part_in(instrument, "tuning equal")
    }

    /// The same piece with a line more at its top, such as a tuning.
    fn one_part_in(instrument: &str, top: &str) -> Piece {
        let text = format!(
            "format 1
            key a minor
            {top}
            [part one]
            instrument {instrument}
            loops 8
            register c4 c6
            level 0.14
            loop 10 13
            hold 1.5 3
            attack 0.2 0.5
            release 0.6 1
            [drone]
            layer 0 2 0.1"
        );
        Piece::parse(&text).unwrap_or_else(|error| panic!("{instrument}: {error}"))
    }

    #[test]
    fn a_sound_in_the_still_room_dies_without_coming_back() {
        // One dark note of eight seconds, deep in the room, and how far
        // it falls and comes back while it is held.
        let back = |sound: &str| -> f64 {
            let text = format!(
                "tempo 60\n[sound lead]\ncutoff 700\nopening 0\ndetune 0\nvibrato 0\n\
                 echo 0\nreverb 1.3\n{sound}\n[a]\nbars 4\nlead: -:24 g4:32 -:8"
            );
            let piece = Piece::parse(&text).unwrap();
            let config = AmbientConfig {
                sample_rate: RATE,
                ..AmbientConfig::default()
            };
            let heard = seconds_of(AmbientEngine::with_piece(config, piece), 15);
            crate::levels::comes_back(&heard, RATE, 6.5, 13.5)
        };
        let moving = back("level 1");
        let still = back("still 1");
        assert!(moving > 2.0, "{moving}");
        assert!(still < 1.0, "{still}");
        // Half in each is between the two.
        let half = back("still 0.5");
        assert!(
            half < moving && half > still,
            "{half} between {still} and {moving}"
        );
    }

    #[test]
    fn a_stand_in_stays_on_the_keyboard_as_the_bank_would_in_a_tuning() {
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        let heard = |instrument: &str, top: &str| {
            seconds_of(
                AmbientEngine::with_piece(config, one_part_in(instrument, top)),
                20,
            )
        };
        // The engine's own strings follow the piece's tuning.
        assert_ne!(
            heard("strings", "tuning just"),
            heard("strings", "tuning equal")
        );
        // Standing in for a sampled cello, the same strings do not: the
        // drone, on the tonic, is where it was, and so is every note.
        assert_eq!(
            heard("sampled cello", "tuning just"),
            heard("sampled cello", "tuning equal")
        );
        // So does a stand-in that hands its notes to a player.
        assert_eq!(
            heard("sampled vibraphone or vibes", "tuning just"),
            heard("sampled vibraphone or vibes", "tuning equal")
        );
        assert_ne!(
            heard("vibes", "tuning just"),
            heard("vibes", "tuning equal")
        );
    }

    #[test]
    fn without_a_bank_a_sampled_part_is_played_by_its_stand_in() {
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        // Sample for sample what the piece would be had it named the
        // engine's own instrument: no bank, no difference.
        for (sampled, own) in [
            ("sampled cello", "strings"),
            ("sampled harp", "pluck"),
            ("sampled vibraphone", "glass"),
            ("sampled 73", "flute"),
            ("sampled electric-piano", "keys"),
            // The part's own choice goes before the family's.
            ("sampled cello or ensemble", "ensemble"),
            ("sampled flute or reed", "reed"),
        ] {
            let stood_in = seconds_of(AmbientEngine::with_piece(config, one_part(sampled)), 20);
            let named = seconds_of(AmbientEngine::with_piece(config, one_part(own)), 20);
            assert_eq!(stood_in, named, "{sampled}");
        }
    }

    #[test]
    fn with_a_measured_piano_a_piano_part_is_played_from_it_whatever_the_block_size() {
        let bank =
            SoundBank::measured_piano(&crate::piano::small_table()).expect("a table of a piano");
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        let render = |instrument: &str, bank: Option<&SoundBank>, block_frames: usize| {
            let piece = one_part(instrument);
            let mut engine = match bank {
                Some(bank) => AmbientEngine::with_bank(config, Some(piece), bank),
                None => AmbientEngine::with_piece(config, piece),
            };
            let mut out = vec![0.0; 20 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        // It needs no feature, and plays at a rate no SoundFont is played
        // at: the piece says its piano is played as asked.
        let piano = one_part("sampled piano");
        assert_eq!(piano.players(Some(&bank), RATE)[0].2, "sampled piano");
        assert_eq!(piano.players(None, RATE)[0].2, "piano");
        let measured = render("sampled piano", Some(&bank), 512);
        assert!(measured.iter().all(|sample| sample.is_finite()));
        // Not the stand-in: the table.
        assert_ne!(measured, render("sampled piano", None, 512));
        // It is rendered in blocks of its own: the engine's caller may
        // cut its buffers as it likes.
        assert_eq!(measured, render("sampled piano", Some(&bank), 64));
        assert_eq!(measured, render("sampled piano", Some(&bank), 477));
        // It does not disturb a part that asks nothing of it.
        assert_eq!(
            render("sampled cello", Some(&bank), 512),
            render("sampled cello", None, 512)
        );
        assert_eq!(render("pad", Some(&bank), 512), render("pad", None, 512));
    }

    #[test]
    fn without_a_bank_a_piano_part_is_played_by_the_piano_the_engine_ships() {
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        let render = |instrument: &str, bank: Option<&SoundBank>, block_frames: usize| {
            let piece = one_part(instrument);
            let mut engine = match bank {
                Some(bank) => AmbientEngine::with_bank(config, Some(piece), bank),
                None => AmbientEngine::with_piece(config, piece),
            };
            let mut out = vec![0.0; 20 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        // The engine's own piano is an instrument a part may name, and
        // it is what stands in for a sampled piano where no bank has
        // one: the piece says so, and the two are one render.
        let own = render("piano", None, 512);
        assert!(own.iter().all(|sample| sample.is_finite()));
        assert!(own.iter().any(|sample| sample.abs() > 0.001));
        assert_eq!(one_part("sampled piano").players(None, RATE)[0].2, "piano");
        assert_eq!(render("sampled piano", None, 512), own);
        // Whatever the size of the blocks.
        assert_eq!(own, render("piano", None, 64));
        assert_eq!(own, render("piano", None, 477));
        // It is the table the engine ships: handed over in a bank, as a
        // table made on the workbench is, the same table plays the same.
        let handed = SoundBank::measured_piano(crate::piano::SHIPPED).expect("the shipped table");
        assert_eq!(render("sampled piano", Some(&handed), 512), own);
        // A part that chose the recorded electric piano to stand in
        // still has it.
        let chosen = render("sampled piano or keys", None, 512);
        assert_ne!(chosen, own);
        assert_eq!(chosen, render("keys", None, 512));
    }

    /// The bank the trial was made with, if this machine has it: it is
    /// 200 MB and not in the repository, so the tests that need it pass
    /// by doing nothing where it is absent.
    #[cfg(feature = "soundfont")]
    fn bank() -> Option<SoundBank> {
        let path = std::env::var("AMBIENT_SOUNDFONT").unwrap_or_else(|_| {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../target/ambient/soundfonts/MuseScore_General.sf2"
            )
            .to_string()
        });
        std::path::Path::new(&path)
            .exists()
            .then(|| SoundBank::open(&path).expect("the bank on this machine is a SoundFont"))
    }

    /// A grid of drums, under a block that names their kit.
    fn drummed(kit: &str) -> Piece {
        Piece::parse(&format!(
            "tempo 120\n[sound drums]\n{kit}\n[a]\nbars 2\nkick: x...x...x...x...\nsnare: ....x.......x...\nhat: x.x.x.x.x.x.x.x.\nopen: ..............x.\ncrash: x...............\n"
        ))
        .expect("a piece")
    }

    #[test]
    fn without_a_bank_a_recorded_kit_is_the_kit_that_stands_in_for_it() {
        let render = |kit: &str| {
            let config = AmbientConfig {
                seed: 3,
                sample_rate: RATE,
                ..AmbientConfig::default()
            };
            let mut engine = AmbientEngine::with_piece(config, drummed(kit));
            let mut out = vec![0.0; 4 * RATE as usize * 2];
            engine.render(&mut out);
            out
        };
        assert!(render("kit sampled power") == render("kit box"));
        assert!(render("kit sampled power hard") == render("kit hard"));
        assert!(render("kit hard") != render("kit box"));
    }

    #[cfg(feature = "soundfont")]
    #[test]
    fn with_a_bank_the_drums_are_a_recorded_kit_whatever_the_block_size() {
        let Some(bank) = bank() else {
            eprintln!("no SoundFont on this machine: nothing checked");
            return;
        };
        const BANK_RATE: u32 = 32_000;
        let config = AmbientConfig {
            seed: 3,
            sample_rate: BANK_RATE,
            ..AmbientConfig::default()
        };
        let render = |kit: &str, bank: Option<&SoundBank>, block_frames: usize| {
            let mut engine = match bank {
                Some(bank) => AmbientEngine::with_bank(config, Some(drummed(kit)), bank),
                None => AmbientEngine::with_piece(config, drummed(kit)),
            };
            let mut out = vec![0.0; 4 * BANK_RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| f64::from(s * s)).sum::<f64>() / samples.len() as f64).sqrt()
        };
        let kit = render("kit sampled power", Some(&bank), 512);
        assert!(kit == render("kit sampled power", Some(&bank), 37));
        // It is another sound than the box, as loud within a few
        // decibels, and one kit is not another.
        let boxed = render("kit box", Some(&bank), 512);
        assert!(kit != boxed);
        let against = rms(&kit) / rms(&boxed);
        assert!((0.3..3.0).contains(&against), "{against}");
        assert!(kit != render("kit sampled room", Some(&bank), 512));
        // A drum given another kit is played from that one.
        let mixed = "kit sampled power\n[sound snare]\nkit sampled room";
        let mixed = render(mixed, Some(&bank), 512);
        assert!(mixed != kit && mixed != boxed);
        assert_eq!(
            drummed("kit sampled power").players(Some(&bank), BANK_RATE),
            vec![(
                "drums",
                "sampled power".to_string(),
                "sampled power".to_string()
            )]
        );
        // A kit the bank lacks is the kit that stands in for it.
        assert!(render("kit sampled 127", Some(&bank), 512) == boxed);
    }

    #[cfg(feature = "soundfont")]
    #[test]
    fn with_a_bank_a_sampled_part_is_played_from_it_whatever_the_block_size() {
        let Some(bank) = bank() else {
            eprintln!("no SoundFont on this machine: nothing checked");
            return;
        };
        // A bank is played from 16 kHz up: these tests' own rate is under
        // it, where a sampled part is played by its stand-in.
        const BANK_RATE: u32 = 32_000;
        let config = AmbientConfig {
            seed: 3,
            sample_rate: BANK_RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        let render = |instrument: &str, bank: Option<&SoundBank>, block_frames: usize| {
            let piece = one_part(instrument);
            let mut engine = match bank {
                Some(bank) => AmbientEngine::with_bank(config, Some(piece), bank),
                None => AmbientEngine::with_piece(config, piece),
            };
            let mut out = vec![0.0; 20 * BANK_RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| f64::from(s * s)).sum::<f64>() / samples.len() as f64).sqrt()
        };
        // A general bank has the instruments the pieces name, and a piece
        // then reports them as played from it.
        assert!(bank.has(42) && bank.has(46) && bank.has(73));
        let cello = one_part("sampled cello or ensemble");
        assert_eq!(
            cello.players(Some(&bank), BANK_RATE),
            vec![(
                "one",
                "sampled cello".to_string(),
                "sampled cello".to_string()
            )]
        );
        assert_eq!(cello.players(Some(&bank), RATE)[0].2, "ensemble");
        assert_eq!(cello.players(None, BANK_RATE)[0].2, "ensemble");
        let pad = render("pad", Some(&bank), 512);
        for instrument in ["sampled cello", "sampled harp", "sampled flute"] {
            let out = render(instrument, Some(&bank), 512);
            // Not the stand-in: the bank.
            assert_ne!(out, render(instrument, None, 512), "{instrument}");
            assert!(out.iter().all(|sample| sample.abs() <= 1.0), "{instrument}");
            // It keeps the part's place in the mix, within 6 dB.
            let ratio = rms(&out) / rms(&pad);
            assert!((0.5..2.0).contains(&ratio), "{instrument}: {ratio}");
            // The bank is rendered in blocks of its own: the engine's
            // output must not depend on how its caller cuts the buffer.
            assert_eq!(out, render(instrument, Some(&bank), 64), "{instrument}");
            assert_eq!(out, render(instrument, Some(&bank), 477), "{instrument}");
        }
        // A bank does not disturb a piece that asks nothing of it, and at
        // a rate it cannot be played at the stand-in takes over.
        assert_eq!(pad, render("pad", None, 512));
        let low = AmbientConfig {
            sample_rate: RATE,
            ..config
        };
        assert_eq!(
            seconds_of(
                AmbientEngine::with_bank(low, Some(one_part("sampled cello")), &bank),
                5
            ),
            seconds_of(AmbientEngine::with_piece(low, one_part("strings")), 5)
        );
    }

    #[test]
    fn a_generated_piece_of_its_own_plays_and_is_not_swapped_in_by_reload() {
        // More layers than the conductor has swells, and a single part.
        let text = "format 1
            [part bells]
            loops 4
            register c5 c7
            loop 6 9
            hold 0.3 0.6
            attack 0.02 0.05
            release 0.4 0.8
            level 0.3
            [drone]
            layer -24 1 0.05
            layer -12 2 0.05
            layer 0 3 0.05
            layer 7 4 0.05
            layer 12 2 0.05
            layer 19 3 0.05
            layer 24 2 0.05";
        let config = AmbientConfig {
            seed: 4,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let piece = || Piece::parse(text).unwrap();
        let out = seconds_of(AmbientEngine::with_piece(config, piece()), 30);
        assert!(out.iter().all(|sample| sample.abs() <= 1.0));
        let rms = (out.iter().map(|s| f64::from(s * s)).sum::<f64>() / out.len() as f64).sqrt();
        assert!(rms > 0.005, "silent: {rms}");
        assert_ne!(out, seconds_of(AmbientEngine::new(config), 30));

        // Its loops are cast once: neither engine takes it in mid-flight.
        let mut generated = AmbientEngine::with_piece(config, piece());
        assert!(!generated.replace_piece(&mut piece()));
        let mut written = AmbientEngine::with_piece(config, Piece::parse(WRITTEN).unwrap());
        assert!(!written.replace_piece(&mut piece()));
    }

    #[test]
    fn loops_play_beside_written_sections_as_each_section_asks() {
        const PARTS: &str = "format 1
            tempo 120
            key a minor
            loop quiet
            [part bells]
            loops 6
            register c5 c7
            loop 3 4
            hold 0.2 0.4
            attack 0.02 0.05
            release 0.2 0.4
            level 0.3
            [drone]
            layer 0 2 0.2
            [loud]
            bars 4
            [quiet]
            bars 16
            parts none
            drone 0";
        let config = AmbientConfig {
            seed: 9,
            sample_rate: RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        let render = |text: &str, seconds| {
            let piece = Piece::parse(text).unwrap();
            seconds_of(AmbientEngine::with_piece(config, piece), seconds)
        };
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| f64::from(s * s)).sum::<f64>() / samples.len() as f64).sqrt()
        };
        // Four bars at 120 are eight seconds: the loops and the drone
        // play, then the next section asks for neither and they die away.
        let out = render(PARTS, 30);
        let at = |second: usize| second * RATE as usize * 2;
        let (loud, quiet) = (rms(&out[at(2)..at(8)]), rms(&out[at(22)..at(30)]));
        assert!(loud > 0.01, "the loops are not heard: {loud}");
        assert!(
            quiet < loud / 8.0,
            "they did not stop: {quiet} against {loud}"
        );

        // The harmony is the key the piece names, whatever the seed drew:
        // in another key the same piece is other notes.
        assert_ne!(out, render(&PARTS.replace("a minor", "c major"), 30));

        // A part's level in a section is heard, and so is a grid: both
        // make another render, and neither breaks its bounds.
        let quieter = render(&PARTS.replace("bars 4", "bars 4\nparts bells:0.25"), 8);
        let without = render(&PARTS.replace("bars 4", "bars 4\nparts none"), 8);
        let heard = |samples: &[f32]| rms(&samples[at(2)..at(8)]);
        // The drone plays in all three: the bells are what differs.
        let (full, quarter, none) = (heard(&out), heard(&quieter), heard(&without));
        assert!(
            none < quarter && quarter < 0.85 * full,
            "{none} {quarter} {full}"
        );
        let gridded = render(&PARTS.replace("loops 6", "loops 6\ngrid 4"), 30);
        assert_ne!(gridded, out);
        assert!(rms(&gridded[at(2)..at(8)]) > 0.01);
        assert!(gridded.iter().all(|sample| sample.abs() <= 1.0));
        // On a written chord the loops take its notes: other notes than
        // the scale alone gives them.
        let chords = "bars 4\nchords: [f3 a3 c4]:64";
        let followed = render(&PARTS.replace("bars 4", chords), 8);
        assert_ne!(followed[..at(8)], out[..at(8)]);

        // A section's own lines are reloaded; other loops are another piece.
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(PARTS).unwrap());
        let mut same = Piece::parse(&PARTS.replace("drone 0", "drone 0.5")).unwrap();
        assert!(engine.replace_piece(&mut same));
        let mut other = Piece::parse(&PARTS.replace("loops 6", "loops 5")).unwrap();
        assert!(!engine.replace_piece(&mut other));
    }

    #[test]
    fn a_written_piece_is_exact_bounded_and_audible_and_loops_for_ever() {
        // Four bars at 120 last eight seconds: forty seconds is five times
        // through.
        let whole = written(40, 40 * RATE as usize);
        assert_eq!(whole, written(40, 64));
        assert_eq!(whole, written(40, 477));
        assert!(whole.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        let window = 8 * RATE as usize * 2;
        for chunk in whole[window..].chunks_exact(window) {
            let rms = (chunk.iter().map(|s| s * s).sum::<f32>() / window as f32).sqrt();
            assert!((0.01..0.5).contains(&rms), "rms {rms}");
        }
    }

    #[test]
    fn no_seed_is_much_louder_than_another_or_near_clipping() {
        let mut levels = Vec::new();
        for seed in 1..=8 {
            let out = render(seed, 60, 4096);
            let peak = out.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
            let energy = out.iter().map(|s| f64::from(s * s)).sum::<f64>() / out.len() as f64;
            let level = 10.0 * energy.log10();
            println!("seed {seed}: {level:.1} dBFS, peak {peak:.2}");
            // The limiter's ceiling, after the soft stage: tanh(0.85) is 0.69.
            assert!(peak <= 0.7, "seed {seed} peaks at {peak}");
            levels.push(level);
        }
        let loudest = levels.iter().copied().fold(f64::MIN, f64::max);
        let quietest = levels.iter().copied().fold(f64::MAX, f64::min);
        assert!(
            loudest - quietest < 4.0,
            "levels run from {quietest:.1} to {loudest:.1} dBFS"
        );
    }

    /// How far the reverberation's answer to a held note stands above the
    /// note itself, in decibels, before the guard on the return has a say:
    /// `track` holds `note` alone for sixteen seconds, and the last ten are
    /// measured.
    fn return_over_note(track: &str, note: &str) -> f64 {
        let note = match track {
            "strings" => format!("[{note}]"),
            _ => note.to_owned(),
        };
        let text = format!("tempo 60\n[a]\nbars 4\n{track}: {note}:64");
        let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{error}"));
        let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
        let mut out = vec![0.0f32; 2 * 48_000];
        for _ in 0..6 {
            engine.render(&mut out);
        }
        let before = engine.probe;
        for _ in 0..10 {
            engine.render(&mut out);
        }
        let after = engine.probe;
        10.0 * ((after[4] - before[4]) / (after[3] - before[3])).log10()
    }

    #[test]
    #[ignore = "a measure, printed"]
    fn how_far_a_held_note_s_return_stands_above_it() {
        const NAMES: [&str; 12] = [
            "c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b",
        ];
        for track in ["pad", "strings", "lead", "bass"] {
            for octave in 2..5 {
                let answers: Vec<f64> = NAMES
                    .iter()
                    .map(|name| return_over_note(track, &format!("{name}{octave}")))
                    .collect();
                println!("{track} {octave}: {answers:.0?}");
            }
        }
    }

    #[test]
    fn a_piece_says_how_long_it_takes_to_rise() {
        const HELD: &str = "tempo 60\n[a]\nbars 4\nlead: a3:16";
        let heard = |text: &str| {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
            let mut out = vec![0.0f32; 2 * 48_000 * 6];
            engine.render(&mut out);
            out
        };
        let energy = |out: &[f32], from: usize, to: usize| -> f64 {
            out[2 * 48_000 * from..2 * 48_000 * to]
                .iter()
                .map(|&sample| f64::from(sample * sample))
                .sum()
        };
        let usual = heard(HELD);
        // Not said, it is the engine's usual.
        assert_eq!(usual, heard(&format!("rise 4\n{HELD}")));
        // A piece that starts at once is, in its first second, what the
        // usual one only is once it has risen: the same note is held.
        let at_once = heard(&format!("rise 0\n{HELD}"));
        assert!(at_once.iter().all(|sample| sample.is_finite()));
        let (first, later) = (energy(&at_once, 0, 1), energy(&usual, 4, 5));
        println!("first second at once {first:.4}, fifth of the usual {later:.4}");
        assert!(first > 0.5 * later, "{first} {later}");
        assert!(energy(&usual, 0, 1) < 0.05 * later);
        // Once both have risen they are as loud as each other.
        let (one, other) = (energy(&usual, 5, 6), energy(&at_once, 5, 6));
        assert!((one / other - 1.0).abs() < 0.02, "{one} {other}");
        let error = Piece::parse(&format!("rise 40\n{HELD}")).unwrap_err();
        assert!(error.message.contains("rise"), "{error}");
    }

    #[test]
    fn a_piece_says_how_much_air_is_laid_under_it() {
        // One low soft note: what is bright in the render is the air.
        const LOW: &str = "tempo 60\n[sound lead]\ncutoff 300\nopening 0\n[a]\nbars 4\nlead: a2:16";
        // The render, and the energy of what is above 2 kHz or so.
        let heard = |text: &str| {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
            let mut out = vec![0.0f32; 2 * 48_000 * 20];
            engine.render(&mut out);
            let (mut under, mut top) = (0.0f32, 0.0f64);
            for frame in out.chunks_exact(2).skip(48_000 * 10) {
                under += 0.25 * (frame[0] - under);
                top += f64::from((frame[0] - under) * (frame[0] - under));
            }
            (out, top)
        };
        let usual = heard(LOW);
        // Not said, it is the engine's usual.
        assert_eq!(usual.0, heard(&format!("air 1\n{LOW}")).0);
        // A quarter asked is a quarter laid: a sixteenth of the energy
        // the air brings.
        let quarter = heard(&format!("air 0.25\n{LOW}"));
        let none = heard(&format!("air 0\n{LOW}"));
        let (all, some) = (usual.1 - none.1, quarter.1 - none.1);
        println!(
            "usual {:.6}, a quarter {:.6}, none {:.6}",
            usual.1, quarter.1, none.1
        );
        assert!(none.1 < usual.1, "{} {}", none.1, usual.1);
        assert!(some > all / 24.0 && some < all / 10.0, "{some} {all}");
        // And it is a setting of the piece, said where its level is.
        let error = Piece::parse(&format!("air 2\n{LOW}")).expect_err("refused");
        assert!(error.message.contains("air"), "{error}");
    }

    #[test]
    fn a_piece_keeps_as_much_of_the_dip_as_it_says() {
        // A held note of the pad on A4, 440 Hz, where the dip is cut.
        const HELD: &str = "tempo 60\n[sound pad]\nreverb 0\n[a]\nbars 4\npad: [a4]:64";
        let heard = |text: &str| {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
            let mut out = vec![0.0f32; 2 * 48_000 * 10];
            engine.render(&mut out);
            out
        };
        let loud = |out: &[f32]| out.iter().map(|s| f64::from(s * s)).sum::<f64>();
        let plain = heard(HELD);
        // Unsaid, and said in full, it is the dip a piece always had.
        assert_eq!(plain, heard(&format!("dip 1\n{HELD}")));
        // With none of it the note is louder, and half of it is between.
        let (none, half) = (
            loud(&heard(&format!("dip 0\n{HELD}"))),
            loud(&heard(&format!("dip 0.5\n{HELD}"))),
        );
        let plain = loud(&plain);
        println!("dip 1 {plain:.3}, 0.5 {half:.3}, 0 {none:.3}");
        assert!(none > 1.5 * plain, "{plain} {none}");
        assert!(
            half > 1.15 * plain && none > 1.15 * half,
            "{plain} {half} {none}"
        );
    }

    #[test]
    fn walls_change_what_is_heard_and_do_not_make_a_piece_louder() {
        const SHORT: &str = "tempo 120\n[sound lead]\nrelease 0.01\nreverb 1\n\
                             echo 0\n[a]\nbars 2\nlead: a3:1 -:31";
        let heard = |text: &str| {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
            let mut out = vec![0.0f32; 2 * 48_000 * 5];
            engine.render(&mut out);
            out
        };
        let plain = heard(SHORT);
        // None asked is none at all.
        assert_eq!(plain, heard(&format!("walls 0\n{SHORT}")));
        let walled = heard(&format!("walls 1\n{SHORT}"));
        assert!(walled != plain);
        // The second pass, past the rise a piece comes in over.
        let loud = |out: &[f32]| {
            out[2 * 48_000 * 4..]
                .iter()
                .map(|s| f64::from(s * s))
                .sum::<f64>()
        };
        let whole = (loud(&plain), loud(&walled));
        println!("whole {:.5} {:.5}", whole.0, whole.1);
        // They place the sound; they do not make the piece louder.
        assert!(whole.1 < 1.25 * whole.0, "{} {}", whole.0, whole.1);
    }

    #[test]
    fn a_piece_gets_the_even_room_only_by_asking() {
        const SHORT: &str = "tempo 120\n[sound lead]\nrelease 0.01\nreverb 1\n\
                             echo 0\n[a]\nbars 2\nlead: a3:1 -:31";
        let heard = |text: &str| {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
            let mut out = vec![0.0f32; 2 * 48_000 * 5];
            engine.render(&mut out);
            out
        };
        let plain = heard(SHORT);
        assert_eq!(plain, heard(&format!("room deep\n{SHORT}")));
        assert!(plain != heard(&format!("room even\n{SHORT}")));
        let error = Piece::parse(&format!("room big\n{SHORT}")).unwrap_err();
        assert!(error.to_string().contains("expected deep"), "{error}");
    }

    #[test]
    fn a_line_s_equaliser_moves_its_bell_and_leaves_the_rest() {
        // A low sawtooth held: a harmonic at 220 Hz and others far above.
        const HELD: &str = "tempo 60\n[sound lead]\nreverb 0\necho 0\nvibrato 0\n\
                            detune 0\n[a]\nbars 4\nlead: a2:64";
        let heard = |eq: &str| {
            let text = HELD.replace("reverb 0", &format!("reverb 0\n{eq}"));
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
            let mut out = vec![0.0f32; 2 * 48_000 * 12];
            engine.render(&mut out);
            out
        };
        // How loud the render is around a frequency, in decibels, once
        // the piece has come in.
        let around = |out: &[f32], hertz: f32| {
            let mut filter = crate::dsp::Filter::new(hertz, 12.0, 48_000.0);
            let mut sum = 0.0f64;
            for frame in out[2 * 48_000 * 6..].chunks_exact(2) {
                sum += f64::from(filter.tick(frame[0]).band).powi(2);
            }
            10.0 * sum.log10()
        };
        let plain = heard("");
        // Where a bell sits changes nothing until it is given a depth.
        assert_eq!(plain, heard("eq 220"));
        assert_eq!(plain, heard("eq 220\neq_gain 0"));
        let dug = heard("eq 220\neq_gain -9");
        let raised = heard("eq 220\neq_gain 6");
        let (low, high) = (around(&plain, 220.0), around(&plain, 1760.0));
        let fell = low - around(&dug, 220.0);
        let rose = around(&raised, 220.0) - low;
        assert!((7.5..10.0).contains(&fell), "dug by {fell} dB");
        assert!((4.5..7.0).contains(&rose), "raised by {rose} dB");
        // Three octaves above, next to nothing has moved.
        for out in [&dug, &raised] {
            let moved = (around(out, 1760.0) - high).abs();
            assert!(moved < 1.0, "moved by {moved} dB at 1760 Hz");
        }
        // The strings and the pad have theirs.
        const CHORD: &str = "tempo 60\n[sound strings]\nlevel 1\n[sound pad]\nlevel 1\n\
                             [a]\nbars 4\nstrings: [a2 e3]:64\npad: [a2 e3]:64";
        let chord = |text: String| {
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
            let mut out = vec![0.0f32; 2 * 48_000 * 12];
            engine.render(&mut out);
            around(&out, 220.0)
        };
        let usual = chord(CHORD.to_string());
        let strings =
            chord(CHORD.replace("[sound strings]", "[sound strings]\neq 220\neq_gain -12"));
        let pad = chord(CHORD.replace("[sound pad]", "[sound pad]\neq 220\neq_gain -12"));
        assert!(strings < usual - 0.5, "strings {strings} of {usual}");
        assert!(pad < usual - 0.5, "pad {pad} of {usual}");
    }

    #[test]
    fn a_piece_that_shimmers_has_a_tail_that_climbs_and_does_not_grow() {
        // A dark lead, so that what is bright in the render is the tail.
        const DARK: &str = "tempo 60\n[sound lead]\ncutoff 500\nopening 0\nreverb 2\n[a]\nbars 4\nlead: a3:16 -:16 e4:16 -:16";
        // The level of the whole, of what is above 700 Hz or so and of
        // what is above 4 kHz or so, over twenty seconds, and the loudest
        // sample.
        let heard = |text: &str| {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), piece);
            let mut out = vec![0.0f32; 2 * 48_000 * 20];
            engine.render(&mut out);
            let (mut low, mut whole, mut high, mut peak) = (0.0f32, 0.0f64, 0.0f64, 0.0f32);
            let (mut under, mut top) = (0.0f32, 0.0f64);
            for frame in out.chunks_exact(2) {
                low += 0.09 * (frame[0] - low);
                whole += f64::from(frame[0] * frame[0]);
                high += f64::from((frame[0] - low) * (frame[0] - low));
                under += 0.42 * (frame[0] - under);
                top += f64::from((frame[0] - under) * (frame[0] - under));
                peak = peak.max(frame[0].abs());
            }
            (whole, high, peak, out, top)
        };
        let plain = heard(DARK);
        // None asked is none at all.
        assert_eq!(plain.3, heard(&format!("shimmer 0\n{DARK}")).3);
        let bright = heard(&format!("shimmer 1\n{DARK}"));
        println!(
            "whole {:.4} > {:.4}, high {:.5} > {:.5}, peak {:.2}",
            plain.0, bright.0, plain.1, bright.1, bright.2
        );
        assert!(bright.1 > 1.5 * plain.1, "{} {}", plain.1, bright.1);
        // It is light and not a whistle: with the top of what climbs left
        // open, this was six and a half times, and it hurt.
        println!("top {:.5} > {:.5}", plain.4, bright.4);
        assert!(bright.4 < 4.0 * plain.4, "{} {}", plain.4, bright.4);
        assert!(bright.0 < 2.0 * plain.0, "{} {}", plain.0, bright.0);
        assert!(bright.2 <= 0.7);
    }

    /// Diagnosis, not a check: how loud each part of the mix is, seed by
    /// seed. Run with `--release --ignored --nocapture`.
    #[test]
    #[ignore]
    fn survey_of_levels_by_seed() {
        let decibels = |sum: f64, n: usize| 10.0 * (sum / n as f64).max(1e-12).log10();
        println!("seed root mode   total   drone    send     wet   wet/send  peak");
        for seed in 1..=16 {
            let mut engine = AmbientEngine::new(AmbientConfig {
                seed,
                ..AmbientConfig::default()
            });
            let root = engine.conductor.root();
            let frames = 150 * 48_000;
            let mut out = vec![0.0f32; 2 * 4096];
            let (mut total, mut done, mut peak) = (0.0f64, 0usize, 0.0f32);
            while done < frames {
                engine.render(&mut out);
                peak = out.iter().fold(peak, |peak, s| peak.max(s.abs()));
                total += out.iter().map(|s| f64::from(s * s)).sum::<f64>();
                done += 4096;
            }
            let probe = engine.probe;
            println!(
                "{seed:>4} {root:>4} {:>4} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1} {peak:>6.2}",
                engine.conductor.harmony().scale[2],
                decibels(total, done * 2),
                decibels(probe[0], done * 2),
                decibels(probe[1], done * 2),
                decibels(probe[2], done * 2),
                decibels(probe[2], done * 2) - decibels(probe[1], done * 2),
            );
        }
    }

    /// A note a loop sounded, in frames: when it started, when it was let
    /// go, and when it had died away.
    struct Sounded {
        part: usize,
        colour: bool,
        note: i32,
        from: u64,
        held: u64,
        over: u64,
    }

    /// A note of a written line, in frames.
    struct Said {
        layer: Layer,
        note: i32,
        from: u64,
        until: u64,
    }

    /// What a written piece was found to play: the notes of its loops and
    /// of its lines, and the frames where its chord and its section
    /// changed.
    struct Listened {
        sounded: Vec<Sounded>,
        said: Vec<Said>,
        chords: Vec<(u64, u16)>,
        sections: Vec<(u64, usize)>,
    }

    /// Plays a written piece for `frames`, a frame at a time, and notes
    /// what it plays as it does.
    fn listen(engine: &mut AmbientEngine, frames: u64) -> Listened {
        let rate = engine.sample_rate;
        let mut heard = Listened {
            sounded: Vec::new(),
            said: Vec::new(),
            chords: vec![(0, 0)],
            sections: Vec::new(),
        };
        let mut ringing = engine.ringing.clone();
        let mut next_step = engine.written.as_ref().expect("written").next_step;
        for _ in 0..frames {
            let frame = engine.frame;
            engine.next_frame();
            let written = engine.written.as_ref().expect("written");
            if written.next_step != next_step {
                next_step = written.next_step;
                let (section, _) = written.playhead.sounding();
                if heard.sections.last().map(|last| last.1) != Some(section) {
                    heard.sections.push((frame, section));
                }
                if heard.chords.last().map(|last| last.1) != Some(engine.chord) {
                    heard.chords.push((frame, engine.chord));
                }
                for event in written.events.iter() {
                    if let Event::Note {
                        layer,
                        note,
                        seconds,
                        late,
                        ..
                    } = *event
                    {
                        let from = frame + (late.max(0.0) * rate) as u64;
                        let until = from + (seconds * rate) as u64;
                        heard.said.push(Said {
                            layer,
                            note,
                            from,
                            until,
                        });
                    }
                }
            }
            for (index, voice) in engine.voices.iter().enumerate() {
                let over = engine.ringing[index];
                if over == ringing[index] {
                    continue;
                }
                ringing[index] = over;
                heard.sounded.push(Sounded {
                    part: voice.part,
                    colour: voice.notes == Notes::Colour,
                    note: engine.played[index],
                    from: frame,
                    held: over - (voice.release_seconds * rate) as u64,
                    over,
                });
            }
        }
        heard
    }

    /// Plays a piece for `seconds` and fails if a loop holds a note against
    /// a chord that comes after the one it started on: a semitone from one
    /// of its notes, without being one of them. Returns how many times a
    /// note was held over a change of chord, and the chords that were
    /// played.
    fn held_against_no_later_chord(text: &str, seed: u64, seconds: u64) -> (usize, Vec<u16>) {
        let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
        let config = AmbientConfig {
            seed,
            sample_rate: RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        let mut engine = AmbientEngine::with_piece(config, piece);
        let frames = seconds * u64::from(RATE);
        let heard = listen(&mut engine, frames);
        let mut crossed = 0;
        for note in &heard.sounded {
            for (at, &(from, chord)) in heard.chords.iter().enumerate() {
                let until = heard.chords.get(at + 1).map_or(frames, |next| next.0);
                // The chords it is held on after the one it started on.
                if from <= note.from || from >= note.held.min(until) {
                    continue;
                }
                crossed += 1;
                let class = note.note.rem_euclid(12);
                let of_it = chord & (1 << class) != 0;
                let beside = [class + 11, class + 1]
                    .iter()
                    .any(|other| chord & (1 << (other % 12)) != 0);
                assert!(
                    of_it || !beside,
                    "seed {seed}: note {} started at {} is held against {chord:012b} from {from}",
                    note.note,
                    note.from,
                );
            }
        }
        (crossed, heard.chords.iter().map(|chord| chord.1).collect())
    }

    /// Loops whose notes outlast a bar, for pieces that change chord.
    const HELD_LONG: &str = "format 1
        tempo 120
        key c major
        [part pad]
        loops 6
        register c4 c6
        loop 6 9
        hold 2 3
        attack 0.02 0.05
        release 0.2 0.4
        level 0.3";

    #[test]
    fn a_loop_does_not_take_a_note_it_would_hold_against_the_next_chord() {
        // Two chords a bar each: from F major into C major an F comes to
        // stand against the E, and from C major into F major an E against
        // the F. Each chord has notes that stand against nothing in the
        // other.
        let piece = format!("{HELD_LONG}\n[long]\nbars 32\nchords: [f3 a3 c4]:16 [c4 e4 g4]:16");
        for (text, seed) in [
            (piece.clone(), 9),
            (piece.replace("loops 6", "loops 6\ngrid 4"), 4),
        ] {
            // Short of the section's end, where it starts again.
            let (crossed, _) = held_against_no_later_chord(&text, seed, 56);
            // The piece does put notes across a change of chord.
            assert!(crossed > 10, "seed {seed}: {crossed}");
        }
    }

    #[test]
    fn a_loop_reads_on_into_the_sections_that_may_follow() {
        // One chord a section, so that a note is only ever held over a
        // change of chord where it is held into the next section. After
        // F major comes C major or E minor, by chance: the A alone
        // stands against nothing in either, the C being a semitone from
        // the B of E minor.
        let sections = "[a]\nbars 2\nchords: [f3 a3 c4]:32
            [b]\nbars 2\nchords: [c4 e4 g4]:32
            [c]\nbars 2\nchords: [e4 g4 b4]:32";
        let piece =
            format!("{HELD_LONG}\n{sections}").replace("key c major", "key c major\nplay a b|c");
        for (text, seed) in [
            (piece.clone(), 9),
            (piece.replace("loops 6", "loops 6\ngrid 4"), 4),
        ] {
            let (crossed, chords) = held_against_no_later_chord(&text, seed, 56);
            assert!(crossed > 10, "seed {seed}: {crossed}");
            // Both of the sections that may follow did.
            let (c_major, e_minor) = (1 | 1 << 4 | 1 << 7, 1 << 4 | 1 << 7 | 1 << 11);
            assert!(chords.contains(&c_major) && chords.contains(&e_minor));
        }
    }

    /// Diagnosis, not a check: where, in the three parts of Solstice, a
    /// note a loop plays stands a semitone from the chord its section is
    /// on or from a note a written line plays over it, and where a note of
    /// the drone does. Each part is played once through with the seed the
    /// album gives it, at the renderer's own rate, so that a time printed
    /// here is a time to go to in the player.
    ///
    /// It says where to listen and nothing of how it sounds: a section may
    /// be written for that very clash, as the storm is. Run with
    /// `--release --ignored --nocapture`.
    #[test]
    #[ignore = "a measure, printed"]
    fn where_a_generated_note_stands_a_semitone_from_the_chord_or_a_line() {
        const NAMES: [&str; 12] = [
            "c", "db", "d", "eb", "e", "f", "gb", "g", "ab", "a", "bb", "b",
        ];
        // The shortest stretch that gets a line of its own, in seconds.
        const WORTH_A_LINE: f64 = 0.5;
        let class = |note: i32| NAMES[note.rem_euclid(12) as usize];
        let name = |note: i32| format!("{}{}", class(note), note.div_euclid(12) - 1);
        let has = |chord: u16, note: i32| chord & (1 << note.rem_euclid(12)) != 0;
        // The notes of a chord a semitone from a note that is not in it.
        let beside = |chord: u16, note: i32| -> Vec<&str> {
            let near = [note + 11, note + 1].into_iter();
            let near = near.filter(|other| has(chord, *other)).map(class);
            if has(chord, note) {
                Vec::new()
            } else {
                near.collect()
            }
        };
        let spelled = |chord: u16| -> String {
            let notes = (0..12).filter(|note| has(chord, *note)).map(class);
            notes.collect::<Vec<_>>().join(" ")
        };

        for (file, seed) in [
            ("solstice-1.txt", 1),
            ("solstice-2.txt", 2),
            ("solstice-3.txt", 3),
        ] {
            let piece = Piece::open(crate::catalog_root().join("pieces").join(file))
                .unwrap_or_else(|error| panic!("{file}: {error}"));
            let seconds = piece.pass_seconds(1).expect("a piece with sections");
            let config = AmbientConfig {
                seed,
                ..AmbientConfig::default()
            };
            let rate = f64::from(config.sample_rate);
            let frames = (seconds * rate) as u64;
            let mut engine = AmbientEngine::with_piece(config, piece);

            let Listened {
                sounded,
                said,
                chords,
                sections,
            } = listen(&mut engine, frames);

            let piece = &engine.written.as_ref().expect("written").piece;
            let parts = &piece.score.as_ref().expect("parts").parts;
            let clock = |frame: u64| {
                let seconds = frame as f64 / rate;
                format!("{}:{:04.1}", (seconds / 60.0) as u32, seconds % 60.0)
            };
            let section_at = |frame: u64| {
                let found = sections.iter().rev().find(|(from, _)| *from <= frame);
                &piece.sections[found.map_or(0, |found| found.1)]
            };
            let together = |a: (u64, u64), b: (u64, u64)| {
                a.1.min(b.1).saturating_sub(a.0.max(b.0)) as f64 / rate
            };
            let spans = |at: usize| {
                let until = chords.get(at + 1).map_or(frames, |next| next.0);
                (chords[at].0, until.min(frames))
            };
            let print = |rows: &mut Vec<(u64, String)>| {
                rows.sort_by_key(|row| row.0);
                for (at, row) in rows.iter() {
                    println!("    {:>7}  {row}", clock(*at));
                }
                if rows.is_empty() {
                    println!("    nothing");
                }
            };

            let held: f64 = sounded
                .iter()
                .map(|note| together((note.from, note.held), (0, frames)))
                .sum();
            println!(
                "\n{file}, seed {seed}: {} played, {} notes from the loops, held {held:.0} s in all",
                clock(frames),
                sounded.len(),
            );

            println!("  a loop against the chord: outside it, a semitone from one of its notes");
            let mut rows = Vec::new();
            let (mut held, mut dying, mut shorter) = (0.0, 0.0, 0);
            for note in &sounded {
                for (at, &(from, chord)) in chords.iter().enumerate() {
                    let near = beside(chord, note.note);
                    let span = spans(at);
                    let here = together((note.from, note.held), span);
                    let after = together((note.held, note.over), span);
                    if near.is_empty() || here + after == 0.0 {
                        continue;
                    }
                    held += here;
                    dying += after;
                    if here < WORTH_A_LINE {
                        shorter += 1;
                        continue;
                    }
                    let start = note.from.max(from);
                    let how = match (from > note.from, note.colour) {
                        (true, _) => "held over the change of chord",
                        (false, true) => "from its start, a colour",
                        (false, false) => "from its start",
                    };
                    rows.push((
                        start,
                        format!(
                            "{:<11} {:<7} {:<4} against {:<5} of [{}]: held {here:.1} s, dying {after:.1} s, {how}",
                            section_at(start).name,
                            parts[note.part].name,
                            name(note.note),
                            near.join(" "),
                            spelled(chord),
                        ),
                    ));
                }
            }
            print(&mut rows);
            println!("    in all: held {held:.1} s, dying {dying:.1} s; {shorter} stretches under {WORTH_A_LINE} s held are not listed");

            println!("  a loop against a written line: a semitone apart, whatever the octave");
            let mut rows = Vec::new();
            let (mut held, mut shorter) = (0.0, 0);
            for note in &sounded {
                for line in &said {
                    let apart = (note.note - line.note).rem_euclid(12);
                    let here =
                        together((note.from, note.held), (line.from, line.until.min(frames)));
                    if !matches!(apart, 1 | 11) || here == 0.0 {
                        continue;
                    }
                    held += here;
                    if here < WORTH_A_LINE {
                        shorter += 1;
                        continue;
                    }
                    let start = note.from.max(line.from);
                    rows.push((
                        start,
                        format!(
                            "{:<11} {:<7} {:<4} against {} {:<4}: together {here:.1} s",
                            section_at(start).name,
                            parts[note.part].name,
                            name(note.note),
                            line.layer.name(),
                            name(line.note),
                        ),
                    ));
                }
            }
            print(&mut rows);
            println!("    in all: {held:.1} s; {shorter} stretches under {WORTH_A_LINE} s are not listed");

            // The drone is held where its layers put it, which need not be
            // the tonic: the finale's is on the fifth alone.
            let root = score::drone_root(engine.conductor.root());
            let layers = &piece.score.as_ref().expect("parts").drone;
            let mut drone: Vec<i32> = layers
                .iter()
                .map(|layer| (root + layer.interval).rem_euclid(12))
                .collect();
            drone.sort_unstable();
            drone.dedup();
            let on: Vec<&str> = drone.iter().map(|note| class(*note)).collect();
            println!("  the drone, on {}, against the chord", on.join(" "));
            let mut rows = Vec::new();
            for (at, &(from, chord)) in chords.iter().enumerate() {
                let section = section_at(from);
                let span = spans(at);
                if section.drone <= 0.0 || span.1 <= span.0 {
                    continue;
                }
                for &note in &drone {
                    let near = beside(chord, note);
                    if near.is_empty() {
                        continue;
                    }
                    rows.push((
                        from,
                        format!(
                            "{:<11} {:<2} against {:<5} of [{}]: {:.1} s, the drone at {}",
                            section.name,
                            class(note),
                            near.join(" "),
                            spelled(chord),
                            together(span, span),
                            section.drone,
                        ),
                    ));
                }
            }
            print(&mut rows);
        }
    }

    #[test]
    fn a_piece_replaced_while_playing_carries_on_from_the_same_place() {
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let play = |block_frames: usize, replace: bool| {
            let mut engine = AmbientEngine::with_piece(config, Piece::parse(WRITTEN).unwrap());
            let mut out = vec![0.0; 24 * RATE as usize * 2];
            let (before, after) = out.split_at_mut(5 * RATE as usize * 2);
            for block in before.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            if replace {
                // The same piece an octave lower on the lead, and slower.
                let changed = WRITTEN
                    .replace("lead: a4:8 d5:8 | c5:16", "lead: a3:8 d4:8 | c4:16")
                    .replace("tempo 120", "tempo 96");
                let mut piece = Piece::parse(&changed).unwrap();
                assert!(engine.replace_piece(&mut piece));
                // What comes back is the piece that was playing.
                assert_eq!(piece, Piece::parse(WRITTEN).unwrap());
            }
            for block in after.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let replaced = play(4096, true);
        assert_eq!(replaced, play(100, true));
        assert!(replaced.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        let unchanged = play(4096, false);
        let cut = 5 * RATE as usize * 2;
        // Identical until the change, different after it.
        assert_eq!(replaced[..cut], unchanged[..cut]);
        assert_ne!(replaced[cut..], unchanged[cut..]);

        // An engine that plays no written piece has nothing to replace.
        let mut generated = piece(1, Spatial::Stereo);
        let mut other = Piece::parse(WRITTEN).unwrap();
        assert!(!generated.replace_piece(&mut other));
        assert_eq!(other, Piece::parse(WRITTEN).unwrap());
    }

    #[test]
    fn an_instrument_plays_the_strings_in_place_of_the_string_machine() {
        // Two chords of half a bar, each followed by half a bar of
        // silence, on the string machine and on a vibraphone, which the
        // engine has of its own and needs no bank for.
        const CHORDS: &str = "[a]\nbars 2\nstrings: [a3 c4 e4]:8 -:8 [f3 a3 c4]:8 -:8";
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let play = |block: &str, block_frames: usize| {
            // No bed of air: what is silent here is silent.
            let piece = Piece::parse(&format!("tempo 120\nair 0\n{block}\n{CHORDS}")).unwrap();
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0; 16 * RATE as usize * 2];
            for chunk in out.chunks_mut(block_frames * 2) {
                engine.render(chunk);
            }
            out
        };
        let machine = play("", 4096);
        let vibes = play("[sound strings]\ninstrument vibes", 4096);
        // Exact whatever the block size, and another sound altogether.
        assert_eq!(vibes, play("[sound strings]\ninstrument vibes", 97));
        assert_ne!(vibes, machine);
        // How loud a render is over a stretch, in seconds.
        let loud = |samples: &[f32], from: f64, to: f64| {
            let stretch = &samples
                [(from * f64::from(RATE)) as usize * 2..(to * f64::from(RATE)) as usize * 2];
            (stretch.iter().map(|s| f64::from(s * s)).sum::<f64>() / stretch.len() as f64).sqrt()
        };
        // The vibraphone is struck where each chord is written, well past
        // the fade-in: on the third time round, each chord stands over
        // what is left of the one before, just before it.
        for chord in [8.0, 10.0] {
            let (before, after) = (
                loud(&vibes, chord - 0.2, chord - 0.02),
                loud(&vibes, chord, chord + 0.2),
            );
            assert!(after > 2.0 * before, "at {chord}: {after} after {before}");
        }
        // Turned down to nothing, the strings are silent on an
        // instrument as they are on the machine: nothing else plays them.
        let silent = play("[sound strings]\ninstrument vibes\nstrike 1\nlevel 0", 4096);
        assert!(loud(&silent, 8.0, 12.0) < 0.05 * loud(&vibes, 8.0, 12.0));
    }

    #[test]
    fn a_tempo_that_moves_is_kept_by_what_counts_in_steps() {
        // A bass under a tremolo that goes round once a beat, in two
        // bars that slow from 120 to the minute to 60: all of the note a
        // quarter of the way through each beat, none of it three
        // quarters through, wherever the beats have got to.
        const SLOWING: &str = "
            tempo 120
            [sound bass]
            wave sine
            cutoff 4000
            opening 0
            sub 0
            release 0.02
            lfo level
            turn 4
            depth 1
            length 1
            [slowing]
            bars 2
            tempo: 120 > 60
            bass: a2:32
        ";
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let play = |block_frames: usize| {
            let mut engine = AmbientEngine::with_piece(config, Piece::parse(SLOWING).unwrap());
            let mut out = vec![0.0; 20 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let slowing = play(4096);
        // Exact whatever the block size.
        assert_eq!(slowing, play(97));
        let loud = |seconds: f64| {
            let at = (seconds * f64::from(RATE)) as usize * 2;
            let near = (0.01 * f64::from(RATE)) as usize * 2;
            let around = &slowing[at - near..at + near];
            (around.iter().map(|s| f64::from(s * s)).sum::<f64>() / around.len() as f64).sqrt()
        };
        // When each step starts: after the steps before it, each a
        // sixteenth at the tempo the curve has reached by then.
        let mut starts = vec![0.0];
        for step in 0..32 {
            let tempo = 120.0 - 60.0 * f64::from(step) / 32.0;
            starts.push(starts[step as usize] + 15.0 / tempo);
        }
        // Slower than two bars at 120, quicker than two at 60.
        let round = starts[32];
        assert!(4.0 < round && round < 8.0, "{round}");
        // On the third time round, well past the fade-in: every beat.
        for beat in 0..8 {
            let (full, none) = (starts[4 * beat + 1], starts[4 * beat + 3]);
            let (top, bottom) = (loud(2.0 * round + full), loud(2.0 * round + none));
            assert!(bottom < 0.1 * top, "beat {beat}: {bottom} against {top}");
        }
    }

    #[test]
    fn a_slow_oscillator_counted_in_steps_follows_the_tempo_and_the_sections() {
        // A bass under a tremolo that goes round once a beat: all of the
        // note a quarter of the way through each beat, none of it three
        // quarters through. The second section is half as fast again,
        // and three bars long, which the tremolo does not divide evenly
        // at its other pace: a turn in three steps.
        const KEPT: &str = "
            tempo 120
            [sound bass]
            wave sine
            cutoff 4000
            opening 0
            sub 0
            release 0.02
            lfo level
            turn 4
            depth 1
            length 1
            [even]
            bars 2
            bass: a2:32
            [odd]
            bars 1
            tempo 180
            bass: a2:16
            bass.turn: 3 > 3
        ";
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let play = |text: &str, block_frames: usize| {
            let mut engine = AmbientEngine::with_piece(config, Piece::parse(text).unwrap());
            let mut out = vec![0.0; 16 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let kept = play(KEPT, 4096);
        // Exact whatever the block size.
        assert_eq!(kept, play(KEPT, 97));
        // How loud the piece is around a time, a hundredth of a second
        // either side.
        let loud = |samples: &[f32], seconds: f64| {
            let at = (seconds * f64::from(RATE)) as usize * 2;
            let near = (0.01 * f64::from(RATE)) as usize * 2;
            let around = &samples[at - near..at + near];
            (around.iter().map(|s| f64::from(s * s)).sum::<f64>() / around.len() as f64).sqrt()
        };
        // The two sections last four seconds and one and a third. On the
        // third time round, well past the fade-in: every beat of the
        // first, at half a second a beat.
        let round = 2.0 * (4.0 + 4.0 / 3.0);
        for beat in 0..8 {
            let start = round + 0.5 * f64::from(beat);
            let (top, bottom) = (loud(&kept, start + 0.125), loud(&kept, start + 0.375));
            assert!(bottom < 0.1 * top, "beat {beat}: {bottom} against {top}");
        }
        // And the second, where a step is a twelfth of a second and a
        // turn three of them: it starts its turn with the section, though
        // the first section left it elsewhere, and keeps that tempo's
        // time.
        let step = 1.0 / 12.0;
        for turn in 0..5 {
            let start = round + 4.0 + 3.0 * step * f64::from(turn);
            let (top, bottom) = (
                loud(&kept, start + 0.75 * step),
                loud(&kept, start + 2.25 * step),
            );
            assert!(bottom < 0.15 * top, "turn {turn}: {bottom} against {top}");
        }

        // A piece whose oscillator keeps to its rate, and is counted in
        // steps for one section only, is in time from that section's
        // first step: the oscillator was anywhere when it began.
        let borrowed = KEPT.replace("turn 4\n", "rate 1.7\n").replace(
            "bass: a2:32\n",
            "bass: a2:32\n            bass.turn: 4 > 4\n",
        );
        assert_ne!(borrowed, KEPT);
        let borrowed = play(&borrowed, 4096);
        for beat in 0..8 {
            let start = round + 0.5 * f64::from(beat);
            let (top, bottom) = (
                loud(&borrowed, start + 0.125),
                loud(&borrowed, start + 0.375),
            );
            assert!(bottom < 0.1 * top, "beat {beat}: {bottom} against {top}");
        }
    }

    #[test]
    fn a_curve_moves_a_setting_through_its_section_and_lets_go_after_it() {
        // Two sections of two bars: the lead's filter opens during the
        // first, and the second says nothing about it.
        const CURVED: &str = "
            tempo 120
            [rise]
            bars 2
            lead: a4:32
            lead.cutoff: 300 > 3000
            lead.level: 0.5 > 1.5
            wind: 0.0 > 1.0
            [rest]
            bars 2
            lead: a4:32
        ";
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let play = |text: &str, block_frames: usize| {
            let mut engine = AmbientEngine::with_piece(config, Piece::parse(text).unwrap());
            let mut out = vec![0.0; 16 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            (out, engine)
        };
        let (curved, engine) = play(CURVED, 4096);
        // Exact whatever the block size, bounded, and not the same music
        // as without the curves.
        assert_eq!(curved, play(CURVED, 97).0);
        assert!(curved.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        let plain: String = CURVED
            .lines()
            .filter(|line| !line.contains('>'))
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(curved, play(&plain, 4096).0);

        // Sixteen seconds is the two sections twice over: the engine ends
        // in the second, where no curve holds the machines.
        let written = engine.written.as_ref().unwrap();
        assert!(!written.curved);

        // A filter that opens on a held note lets more of it through. With
        // a curve that keeps it shut for a bar and opens it over the next,
        // the second bar is far louder than the first. Measured on the
        // second time round, past the fade-in.
        let opening = "
            tempo 120
            [rise]
            bars 2
            lead: a4:32
            lead.cutoff: 100 > 100 > 3000
            [rest]
            bars 2
        ";
        let (opened, _) = play(opening, 4096);
        let energy = |samples: &[f32]| samples.iter().map(|s| f64::from(s * s)).sum::<f64>();
        let second = RATE as usize * 2;
        let (first_bar, second_bar) = (
            energy(&opened[8 * second..10 * second]),
            energy(&opened[10 * second..12 * second]),
        );
        assert!(
            second_bar > 3.0 * first_bar,
            "first bar {first_bar}, second bar {second_bar}"
        );
    }

    #[test]
    fn an_odd_trailing_sample_is_silenced() {
        let mut out = [9.0f32; 5];
        piece(1, Spatial::Stereo).render(&mut out);
        assert_eq!(out[4], 0.0);
    }

    /// How loud a stretch of sound is, as one number.
    fn level_of(samples: &[f32]) -> f64 {
        (samples.iter().map(|s| f64::from(s * s)).sum::<f64>() / samples.len() as f64).sqrt()
    }

    /// `seconds` of an engine, the first two left out: by then whatever
    /// was asked of it before it started has settled.
    fn settled(engine: &mut AmbientEngine, seconds: usize) -> Vec<f32> {
        let mut out = vec![0.0; seconds * RATE as usize * 2];
        engine.render(&mut out);
        out.split_off(2 * RATE as usize * 2)
    }

    #[test]
    fn a_sound_asked_for_alone_is_heard_alone_and_the_piece_goes_on_as_it_would() {
        let piece = Piece::parse(WRITTEN).unwrap();
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let play = |heard: Heard| {
            let mut engine = AmbientEngine::with_piece(config, piece.clone());
            engine.set_heard(heard);
            assert_eq!(engine.heard(), heard);
            let level = level_of(&settled(&mut engine, 10));
            (level, engine.place())
        };
        let only = |names: &[&str]| Heard::only(Some(&piece), names).unwrap();
        let (all, place) = play(Heard::ALL);
        let (lead, lead_place) = play(only(&["lead"]));
        let (rest, _) = play(Heard::ALL.without(only(&["lead"])));
        let (drums, _) = play(only(&["drums"]));
        let (wind, _) = play(only(&["wind"]));
        let (nothing, nowhere) = play(Heard::NONE);

        // Each is heard, and is less than the whole.
        for (name, level) in [
            ("lead", lead),
            ("rest", rest),
            ("drums", drums),
            ("wind", wind),
        ] {
            assert!(level > all / 50.0, "{name} alone is lost: {level} of {all}");
            assert!(
                level < 0.95 * all,
                "{name} alone is the whole: {level} of {all}"
            );
        }
        // With everything left out there is nothing: no echo of what is
        // not heard, no room it rings in.
        assert!(nothing < all / 300.0, "{nothing} of {all}");
        // And the piece is in the same place whatever is heard of it.
        assert_eq!(place, lead_place);
        assert_eq!(place, nowhere);
        assert!(place.is_some());
    }

    #[test]
    fn everything_heard_is_the_piece_untouched() {
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(WRITTEN).unwrap());
        engine.set_heard(Heard::ALL);
        let mut out = vec![0.0; 6 * RATE as usize * 2];
        engine.render(&mut out);
        assert_eq!(out, written(6, 4096));
    }

    #[test]
    fn the_parts_the_drone_the_band_and_the_place_are_each_left_out_too() {
        // A generated piece: loops, a drone, and the air of its place.
        let play = |style: Style, heard: Heard| {
            let mut engine = AmbientEngine::new(AmbientConfig {
                seed: 4,
                style,
                sample_rate: RATE,
                density: 0.9,
                ..AmbientConfig::default()
            });
            engine.set_heard(heard);
            level_of(&settled(&mut engine, 14))
        };
        let only = |names: &[&str]| Heard::only(None, names).unwrap();
        let all = play(Style::Ambient, Heard::ALL);
        let drone = play(Style::Ambient, only(&["drone"]));
        let loops = play(
            Style::Ambient,
            Heard::ALL.without(only(&["drone", "place"])),
        );
        let nothing = play(Style::Ambient, Heard::NONE);
        assert!(drone > all / 50.0 && drone < 0.95 * all, "{drone} of {all}");
        assert!(loops > all / 50.0 && loops < 0.95 * all, "{loops} of {all}");
        assert!(nothing < all / 300.0, "{nothing} of {all}");

        // A groove: its band by one name.
        let all = play(Style::Lofi, Heard::ALL);
        let band = play(Style::Lofi, only(&["band"]));
        let without = play(Style::Lofi, Heard::ALL.without(only(&["band"])));
        assert!(band > all / 2.0, "{band} of {all}");
        assert!(without < all / 5.0, "{without} of {all}");

        // And each of its players by its own: heard alone it is there
        // and is less than the band, left out the band is less for it.
        for player in ["keys", "bass", "drums"] {
            let alone = play(Style::Lofi, only(&[player, "place"]));
            let rest = play(Style::Lofi, Heard::ALL.without(only(&[player])));
            assert!(alone > without * 1.5, "{player}: {alone} over {without}");
            assert!(alone < 0.95 * all, "{player}: {alone} of {all}");
            // The drums are strokes: they weigh little in the level.
            assert!(rest < 0.995 * all, "without {player}: {rest} of {all}");
        }
    }

    #[test]
    fn going_straight_to_a_time_is_the_piece_as_it_is_then() {
        let config = AmbientConfig {
            seed: 3,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let second = RATE as usize * 2;
        for piece in [Some(Piece::parse(WRITTEN).unwrap()), None] {
            let build = || match piece.clone() {
                Some(piece) => AmbientEngine::with_piece(config, piece),
                None => AmbientEngine::new(config),
            };
            // Heard from the start.
            let mut from_the_start = vec![0.0; 9 * second];
            build().render(&mut from_the_start);

            // Gone straight to its seventh second.
            let mut engine = build();
            engine.start_from(7.0);
            assert_eq!(engine.frames_rendered(), 7 * u64::from(RATE));
            let mut from_there = vec![0.0; 2 * second];
            for block in from_there.chunks_mut(2 * 300) {
                engine.render(block);
            }
            // It comes in from nothing, over a moment, so that it does
            // not click...
            assert!(from_there[0].abs() < 1e-3 && from_there[1].abs() < 1e-3);
            // ...and from then on it is, to the last bit, what a listener
            // there from the start hears.
            let quarter = second / 4;
            assert_eq!(
                from_there[quarter..],
                from_the_start[7 * second + quarter..],
                "written: {}",
                piece.is_some()
            );
            assert!(level_of(&from_there[quarter..]) > 0.0);

            // An engine only goes forward: a time already past is where
            // it is.
            engine.start_from(1.0);
            assert_eq!(engine.frames_rendered(), 9 * u64::from(RATE));
        }
    }

    #[test]
    fn an_engine_goes_to_a_section_stays_in_it_and_says_where_it_is() {
        // Three sections of one bar, two seconds each.
        let text = "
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
        let config = AmbientConfig {
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(text).unwrap());
        let play = |engine: &mut AmbientEngine, seconds: f64| {
            let mut out = vec![0.0; (seconds * f64::from(RATE)) as usize * 2];
            engine.render(&mut out);
        };
        assert_eq!(engine.place(), Some((0, 0)));
        play(&mut engine, 1.0);
        assert_eq!(engine.place(), Some((0, 7)));

        // Gone to: the section starts on the next step, an eighth of a
        // second away at the most.
        assert!(engine.go_to(2));
        play(&mut engine, 0.1);
        assert_eq!(engine.place(), Some((2, 0)));

        // Told to stay, it is still there three passes later.
        assert!(!engine.stays());
        engine.stay(true);
        assert!(engine.stays());
        play(&mut engine, 6.0);
        assert_eq!(engine.place().map(|(section, _)| section), Some(2));

        // Let go, it moves on: after the last section, the first.
        engine.stay(false);
        play(&mut engine, 2.0);
        assert_eq!(engine.place().map(|(section, _)| section), Some(0));

        // There is no fourth section to go to.
        assert!(!engine.go_to(3));

        // A piece sent to a section before it has played anything starts
        // there at once: its first bar is not lost to the slow rise a
        // piece comes in with.
        let first_bar = |go: bool| {
            let mut engine = AmbientEngine::with_piece(config, Piece::parse(text).unwrap());
            if go {
                assert!(engine.go_to(1));
            }
            let mut out = vec![0.0; RATE as usize * 2];
            engine.render(&mut out);
            (level_of(&out), engine.place().map(|(section, _)| section))
        };
        let (rising, started_in) = first_bar(false);
        let (at_once, gone_to) = first_bar(true);
        assert_eq!((started_in, gone_to), (Some(0), Some(1)));
        assert!(at_once > 8.0 * rising, "{at_once} against {rising}");

        // A piece with no sections is nowhere, and has nowhere to go.
        let mut generated = piece(1, Spatial::Stereo);
        assert_eq!(generated.place(), None);
        assert!(!generated.go_to(0));
        generated.stay(true);
        assert!(!generated.stays());
    }

    #[test]
    fn a_piano_line_sounds_its_chords_together_and_rings_under_the_pedal() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // Four bars at 120 to the minute, eight seconds. Two bars of
        // silence, while the engine comes in; then something short on
        // the first beat of the third, and nothing after it. No room
        // and no air, so that what is heard later is the note itself.
        const PIANO: &str = "[sound lead]\ninstrument piano\nreverb 0";
        const PEDAL: &str = "pedal: -:32 | ped:16 | -:16 |";
        let render = |sound: &str, lead: &str, pedal: &str, block_frames: usize| {
            let text = format!(
                "format 1\ntempo 120\nair 0\n{sound}\n[a]\nbars 4\nlead: -:32 {lead}\n{pedal}"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0; 8 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        // How loud a stretch is, counted from where the note is struck.
        let frames = |seconds: f64| ((4.0 + seconds) * f64::from(RATE)) as usize * 2;
        let loud = |out: &[f32], from: f64, to: f64| level_of(&out[frames(from)..frames(to)]);

        // A chord is its notes together: more than one of them alone.
        let one = render(PIANO, "a3:4 -:28", "", 512);
        let chord = render(PIANO, "[a3 c4 e4]:4 -:28", "", 512);
        assert!(chord.iter().all(|sample| sample.is_finite()));
        assert!(loud(&one, 0.0, 0.5) > 0.001, "{}", loud(&one, 0.0, 0.5));
        assert!(loud(&chord, 0.0, 0.5) > 1.3 * loud(&one, 0.0, 0.5));
        // Whatever the size of the blocks.
        assert_eq!(chord, render(PIANO, "[a3 c4 e4]:4 -:28", "", 64));

        // A short note: its key is let go a quarter of a second in, and
        // a second in it is gone. Under the pedal it rings on, as the
        // string does, until the pedal comes up with the bar; then it is
        // damped as it was without one.
        let dry = render(PIANO, "a3:2 -:30", "", 512);
        let held = render(PIANO, "a3:2 -:30", PEDAL, 512);
        assert!(loud(&held, 1.0, 1.5) > 20.0 * loud(&dry, 1.0, 1.5));
        assert!(loud(&held, 2.8, 3.3) < 0.05 * loud(&held, 1.0, 1.5));
        // While the key is down the two are the same note, but for the
        // piano's free strings, which answer under the pedal from the
        // strike on, far under the note.
        let answer: Vec<f32> = held[frames(0.0)..frames(0.2)]
            .iter()
            .zip(&dry[frames(0.0)..frames(0.2)])
            .map(|(held, dry)| held - dry)
            .collect();
        assert!(level_of(&answer) > 0.0);
        assert!(level_of(&answer) < 0.2 * loud(&dry, 0.0, 0.2));
        assert_eq!(held[..frames(0.0)], dry[..frames(0.0)]);
        assert_eq!(held, render(PIANO, "a3:2 -:30", PEDAL, 64));

        // A synthesiser has no pedal: the line is what it was, to the bit.
        assert_eq!(
            render("", "a3:2 -:30", PEDAL, 512),
            render("", "a3:2 -:30", "", 512)
        );
    }

    /// A written piece of three lines, with these sound blocks before it.
    fn lines(blocks: &str) -> Piece {
        let text = format!(
            "format 1\ntempo 120\nswing 0.2\n{blocks}\n[a]\nbars 2\n\
             strings: [a2 e3 a3]:32\n\
             lead: a4:4 c5:4 e5:8 | d5:3 c5:5 a4:8 |\n\
             lead2: e5:8 c5:8 | a4:16 |\n\
             bass: a1:8 e2:8 | a1:16 |"
        );
        Piece::parse(&text).unwrap_or_else(|error| panic!("{blocks}: {error}"))
    }

    #[test]
    fn a_line_that_names_an_instrument_is_played_by_it() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let render = |blocks: &str, block_frames: usize| {
            let mut engine = AmbientEngine::with_piece(config, lines(blocks));
            let mut out = vec![0.0; 12 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let synthesisers = render("", 512);
        // A sampled instrument with no bank: the line is its synthesiser
        // still, sample for sample, and so is a line that takes it back.
        assert_eq!(
            render("[sound lead]\ninstrument sampled cello", 512),
            synthesisers
        );
        assert_eq!(
            render(
                "[sound lead]\ninstrument sampled cello\n[sound lead2]\ninstrument synthesiser",
                512
            ),
            synthesisers
        );
        // One of the engine's own plays it at once, bank or no bank, and
        // so does the stand-in a sampled instrument names.
        let vibes = render(
            "[sound lead]\ninstrument vibes\n[sound lead2]\ninstrument synthesiser",
            512,
        );
        assert_ne!(vibes, synthesisers);
        assert_eq!(
            render(
                "[sound lead]\ninstrument sampled cello or vibes\n[sound lead2]\ninstrument synthesiser",
                512
            ),
            vibes
        );
        // Whatever the size of the blocks it is asked for, swing and all.
        for blocks in [
            "[sound lead]\ninstrument vibes",
            "[sound bass]\ninstrument bowl\n[sound lead]\ninstrument keys",
            "[sound lead]\ninstrument ensemble\n[sound lead2]\ninstrument marimba",
        ] {
            let whole = render(blocks, 512);
            assert_ne!(whole, synthesisers, "{blocks}");
            assert_eq!(whole, render(blocks, 64), "{blocks}");
            assert_eq!(whole, render(blocks, 477), "{blocks}");
            assert!(whole
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
        }
    }

    #[test]
    fn a_section_says_a_slice_of_what_was_just_heard_again() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // A bar of two seconds: its second half says again the quarter
        // of a second... the beat before it, then half of that, twice.
        let render = |again: &str, block_frames: usize| {
            let text = format!(
                "format 1\ntempo 120\n[a]\nbars 1\n\
                 lead: a4:4 c5:4 e5:4 g5:4\nbass: a1:8 e2:8\n\
                 kick: x...x...x...x...\nhat: x.x.x.x.x.x.x.x.\n{again}"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{again}: {error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0; 10 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out.chunks(2).map(|frame| frame[0]).collect::<Vec<f32>>()
        };
        let frames = |seconds: f64| (seconds * f64::from(RATE)) as usize;
        let plain = render("", 512);
        let said = render("again: -:8 x:4 x:2 x:2", 512);
        // The fourth bar starts six seconds in. Its first half is the
        // piece as it is, to the sample, once the change from the bar
        // before has been eased.
        let eased = AGAIN_EASES as usize;
        assert!(said[frames(6.0) + eased..frames(7.0)] == plain[frames(6.0) + eased..frames(7.0)]);
        // Its third beat is its second said again: what was heard half a
        // second before.
        assert!(said[frames(7.0) + eased..frames(7.5)] == said[frames(6.5) + eased..frames(7.0)]);
        assert!(said[frames(7.0) + eased..frames(7.5)] != plain[frames(7.0) + eased..frames(7.5)]);
        // Then the first half of that beat, twice: a slice that follows
        // another says the start of the same one.
        for start in [7.5, 7.75] {
            assert!(
                said[frames(start) + eased..frames(start + 0.25)]
                    == said[frames(6.5) + eased..frames(6.75)],
                "{start}"
            );
        }
        // The piece played on underneath: where the saying is over it is
        // where it would have been, to the sample.
        assert!(said[frames(8.0) + eased..frames(9.0)] == plain[frames(8.0) + eased..frames(9.0)]);
        // No frame of a change jumps further than the music does.
        let step = |heard: &[f32]| {
            heard
                .windows(2)
                .fold(0.0f32, |most, pair| most.max((pair[1] - pair[0]).abs()))
        };
        assert!(
            step(&said[frames(6.0)..frames(9.0)]) < 1.5 * step(&plain[frames(6.0)..frames(9.0)])
        );
        // Whatever the size of the blocks it is asked for.
        assert!(said == render("again: -:8 x:4 x:2 x:2", 64));
        assert!(said == render("again: -:8 x:4 x:2 x:2", 477));
        assert!(said.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    #[test]
    fn an_instrument_on_a_line_of_its_own_stands_where_its_pan_says() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // A bar of two seconds, a note a beat, on the engine's vibes,
        // dry and with no air under it.
        let play = |pan: &str, curve: &str, block_frames: usize| {
            let text = format!(
                "format 1\ntempo 120\nair 0\n[line own]\ninstrument vibes\nreverb 0\n{pan}\n[a]\nbars 1\nown: a3:4 c4:4 e4:4 a4:4\n{curve}"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{pan}: {error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0; 8 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let render = |pan: &str, block_frames: usize| play(pan, "", block_frames);
        // How loud each side is from the fifth second on, once the piece
        // has come in.
        let sides = |out: &[f32]| {
            let heard = &out[5 * RATE as usize * 2..];
            let loud = |side: usize| {
                let sum: f64 = heard
                    .chunks(2)
                    .map(|frame| f64::from(frame[side] * frame[side]))
                    .sum();
                (sum / (heard.len() / 2) as f64).sqrt()
            };
            (loud(0), loud(1))
        };
        let both = |(left, right): (f64, f64)| (left * left + right * right).sqrt();

        // Left unsaid, or said to be the middle, it stands where the
        // instrument puts itself: nothing is touched, to the bit.
        let alone = render("", 512);
        assert!(render("pan 0", 512) == alone);
        let middle = sides(&alone);
        assert!(both(middle) > 0.001, "{middle:?}");

        // To one side it is there and all but gone from the other, and
        // as loud in all as in the middle, to a decibel.
        for (pan, side) in [("pan -1", 0), ("pan 1", 1)] {
            let (left, right) = sides(&render(pan, 512));
            let (near, far) = if side == 0 {
                (left, right)
            } else {
                (right, left)
            };
            assert!(near > 10.0 * far, "{pan}: {left} {right}");
            let ratio = both((left, right)) / both(middle);
            assert!((0.89..1.12).contains(&ratio), "{pan}: {ratio}");
        }
        // Part of the way, it leans.
        let (left, right) = sides(&render("pan -0.5", 512));
        assert!(left > 1.5 * right && right > 0.1 * left, "{left} {right}");

        // A curve moves it, and the output does not depend on the size
        // of the blocks asked for.
        let swept = play("", "own.pan: -1 > 1", 512);
        assert!(swept != alone);
        assert!(swept == play("", "own.pan: -1 > 1", 37));
        assert!(swept.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    #[test]
    fn a_line_of_the_piece_s_own_slides_and_has_an_echo_of_its_own_time() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let rate = RATE as usize;
        // Eight seconds of a piece at two seconds a bar, with only the
        // track named heard, and no air under it.
        let play = |block: &str, track: &str, notes: &str, block_frames: usize| {
            let text = format!("tempo 120\nair 0\n{block}\n[a]\nbars 1\n{track}: {notes}");
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
            let heard =
                Heard::only(Some(&piece), &[track]).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(heard);
            let mut out = vec![0.0f32; 2 * rate * 8];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };

        // A note an octave above the one before, slid into or struck: how
        // many times the left side crosses nothing in its first thirty
        // thousandths of a second, in the fourth bar.
        let plain = "wave triangle\ncutoff 8000\nvibrato 0\ndetune 0\nreverb 0\necho 0";
        let crossings = |block: &str, track: &str, notes: &str| {
            let out = play(&format!("{block}\n{plain}"), track, notes, 512);
            let from = 7 * rate;
            let left: Vec<f32> = out[2 * from..2 * (from + 3 * rate / 100)]
                .chunks_exact(2)
                .map(|frame| frame[0])
                .collect();
            left.windows(2)
                .filter(|pair| pair[0] * pair[1] < 0.0)
                .count()
        };
        let slid = crossings("[line own]", "own", "a3:8 ~a4:8");
        let lead = crossings("[sound lead]", "lead", "a3:8 ~a4:8");
        let struck = crossings("[sound lead]", "lead", "a3:8 a4:8");
        // Struck, the lead is on its pitch at once: 440 turns a second.
        assert!((24..=28).contains(&struck), "struck: {struck}");
        // Slid into, the line's note is still on its way there, as far
        // along as the lead's.
        assert!(slid + 4 < struck && slid >= 13, "slid: {slid} of {struck}");
        assert!(slid.abs_diff(lead) <= 2, "{slid} {lead}");
        // Told not to glide, it strikes the note, on the synthesiser
        // that played the one before.
        let still = crossings("[line own]\nglide 0", "own", "a3:8 ~a4:8");
        assert!(still.abs_diff(struck) <= 1, "{still} {struck}");
        // One short note a bar into an echo: how loud the left side and
        // the right are together around so many steps after it, in the
        // fourth bar, a step being an eighth of a second.
        let short = "release 0.02\nreverb 0\necho 1";
        let around = |out: &[f32], steps: usize| {
            let from = 6 * rate + steps * rate / 8 - rate / 50;
            out[2 * from..2 * (from + rate / 10)]
                .iter()
                .map(|sample| f64::from(sample * sample))
                .sum::<f64>()
                .sqrt()
        };
        let echoed = |block: &str, track: &str, delay: &str| {
            play(
                &format!("{block}\n{short}\n{delay}"),
                track,
                "a4:1 -:15",
                512,
            )
        };
        let three = echoed("[line own]", "own", "delay 3");
        let six = echoed("[line own]", "own", "delay 6");
        // The first repeat is where the line's own time puts it.
        assert!(around(&three, 3) > 4.0 * around(&six, 3), "at three steps");
        assert!(around(&six, 6) > 2.0 * around(&three, 6), "at six steps");
        // As late and as loud as the lead's own, to a fifth.
        let lead = echoed("[sound lead]", "lead", "delay 3");
        let ratio = around(&three, 3) / around(&lead, 3);
        assert!((0.8..1.25).contains(&ratio), "{ratio}");
        // With no time of its own it is on the machines' echo, as it was.
        let shared = echoed("[line own]", "own", "");
        assert_ne!(shared, three);
        // Whatever the size of the blocks asked for.
        let again = play(
            &format!("[line own]\n{short}\ndelay 3"),
            "own",
            "a4:1 -:15",
            97,
        );
        assert_eq!(three, again);
    }

    #[test]
    fn a_line_of_the_piece_s_own_is_like_the_pad() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let rate = RATE as usize;
        // Twelve seconds of a chord a bar, on the pad or on a line of
        // the piece's own, heard alone and dry, with no air under it.
        let play = |block: &str, track: &str, notes: &str, block_frames: usize| {
            let text = format!(
                "tempo 120\nair 0\n{block}\nreverb 0\necho 0\n[a]\nbars 2\n{track}: {notes}"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
            let heard =
                Heard::only(Some(&piece), &[track]).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(heard);
            let mut out = vec![0.0f32; 2 * rate * 12];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        // How loud the two sides are together from so many seconds in,
        // for so many.
        let loud = |out: &[f32], from: usize, seconds: usize| {
            out[2 * from * rate..2 * (from + seconds) * rate]
                .iter()
                .map(|sample| f64::from(sample * sample))
                .sum::<f64>()
                .sqrt()
        };
        const CHORDS: &str = "[a3 c4 e4]:16 [f3 a3 c4]:16";
        let pad = play("[sound pad]\nlevel 1", "pad", CHORDS, 512);
        let own = play("[line own]\nlike pad", "own", CHORDS, 512);
        // With the same chords it is as loud as the pad, to a decibel
        // and a half.
        let ratio = loud(&own, 4, 8) / loud(&pad, 4, 8);
        assert!((0.84..1.19).contains(&ratio), "{ratio}");
        // It swells in as the pad does, where a line like the sequence
        // is there at once: the first twentieth of a second of a note
        // after a silence, against the same half a second later.
        let onset = |block: &str| {
            let out = play(block, "own", "a3:8 -:24", 512);
            let window = |from: usize| {
                out[2 * from..2 * from + rate / 10]
                    .iter()
                    .map(|sample| f64::from(sample * sample))
                    .sum::<f64>()
                    .sqrt()
            };
            window(8 * rate) / window(8 * rate + rate / 2)
        };
        let swelled = onset("[line own]\nlike pad");
        let struck = onset("[line own]\nlike sequence");
        assert!(
            swelled < 0.3 && struck > 2.0 * swelled,
            "{swelled} {struck}"
        );
        // Whatever the size of the blocks asked for.
        assert_eq!(own, play("[line own]\nlike pad", "own", CHORDS, 97));
        // A chord of six has a note each, and the chord before rings on.
        let six = play(
            "[line own]\nlike pad",
            "own",
            "[a2 e3 a3 c4 e4 a4]:16 -:16",
            512,
        );
        assert!(six.iter().all(|sample| sample.is_finite()));
        // It has the pad's grind: its chord driven as one sound is
        // another sound, about where it stood, whatever the blocks.
        const DRIVEN: &str = "[line own]\nlike pad\ngrind 0.8";
        let driven = play(DRIVEN, "own", CHORDS, 512);
        assert_ne!(driven, own);
        let ratio = loud(&driven, 4, 8) / loud(&own, 4, 8);
        assert!((0.5..2.0).contains(&ratio), "{ratio}");
        assert_eq!(driven, play(DRIVEN, "own", CHORDS, 97));
    }

    #[test]
    fn for_headphones_a_line_of_the_piece_s_own_is_heard_from_its_place() {
        let rate = RATE as usize;
        // Eight seconds of a line heard alone and dry, with no air under
        // it, for loudspeakers or for headphones.
        let play = |spatial: Spatial, block: &str, track: &str, more: &str, frames: usize| {
            let config = AmbientConfig {
                seed: 5,
                spatial,
                sample_rate: RATE,
                ..AmbientConfig::default()
            };
            let text = format!(
                "tempo 120\nair 0\n{block}\nreverb 0\necho 0\n[a]\nbars 2\n\
                 {track}: a3:2 c4:2 e4:2 a4:2 e4:2 c4:2 a3:2 e3:2 a3:2 c4:2 e4:2 a4:2 e4:2 c4:2 a3:2 e3:2\n{more}"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
            let heard =
                Heard::only(Some(&piece), &[track]).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(heard);
            let mut out = vec![0.0f32; 2 * rate * 8];
            for block in out.chunks_mut(frames * 2) {
                engine.render(block);
            }
            out
        };
        // How loud each ear is from so many seconds in, for so many.
        let ears = |out: &[f32], from: usize, seconds: usize| {
            let mut sums = [0.0f64; 2];
            for frame in out[2 * from * rate..2 * (from + seconds) * rate].chunks(2) {
                sums[0] += f64::from(frame[0] * frame[0]);
                sums[1] += f64::from(frame[1] * frame[1]);
            }
            (sums[0].sqrt(), sums[1].sqrt())
        };
        let both = |out: &[f32]| {
            let (left, right) = ears(out, 2, 6);
            (left * left + right * right).sqrt()
        };
        const OWN: &str = "[line own]\nlike sequence";
        let own = |pan: &str, spatial: Spatial| {
            play(spatial, &format!("{OWN}\npan {pan}"), "own", "", 512)
        };
        // Placed, it is not what it is between the two sides, and it is
        // as loud, to a decibel and a half.
        for pan in ["0", "0.5", "-1"] {
            let (plain, placed) = (own(pan, Spatial::Stereo), own(pan, Spatial::Binaural));
            assert_ne!(placed, plain, "pan {pan}");
            let ratio = both(&placed) / both(&plain);
            assert!((0.84..1.19).contains(&ratio), "pan {pan}: {ratio}");
        }
        // Each ear hears it as it hears the sequence moved to the same
        // place, which the machines put there.
        let line = ears(&own("0.5", Spatial::Binaural), 2, 6);
        let machine = ears(
            &play(
                Spatial::Binaural,
                "[sound sequence]\npan 0.5",
                "sequence",
                "",
                512,
            ),
            2,
            6,
        );
        for (ear, ratio) in [line.0 / machine.0, line.1 / machine.1]
            .into_iter()
            .enumerate()
        {
            assert!((0.84..1.19).contains(&ratio), "ear {ear}: {ratio}");
        }
        // To the right it is the right ear that hears it most, and to
        // the left the left one.
        let (left, right) = ears(&own("1", Spatial::Binaural), 2, 6);
        assert!(right > 1.5 * left, "{left} {right}");
        let (left, right) = ears(&own("-1", Spatial::Binaural), 2, 6);
        assert!(left > 1.5 * right, "{left} {right}");
        // A curve carries it from one side to the other.
        let swept = play(Spatial::Binaural, OWN, "own", "own.pan: -1 > 1", 512);
        let (left, right) = ears(&swept, 0, 1);
        assert!(left > right, "{left} {right}");
        let (left, right) = ears(&swept, 3, 1);
        assert!(right > left, "{left} {right}");
        // Whatever the size of the blocks asked for.
        assert!(swept == play(Spatial::Binaural, OWN, "own", "own.pan: -1 > 1", 37));
    }

    #[test]
    fn an_echo_of_its_own_time_dies_away_where_it_was_played() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let rate = RATE as usize;
        // Two bars of two seconds, played again and again. In the first
        // a short note a beat before the end, into an echo of two steps
        // that a curve gives the sound for that bar alone; the second
        // is empty.
        for (block, track) in [("[sound lead]", "lead"), ("[line own]", "own")] {
            let text = format!(
                "tempo 120\nair 0\n{block}\nrelease 0.02\nreverb 0\necho 1\n\
                 [a]\nbars 1\n{track}: -:12 a4:1 -:3\n{track}.delay: 2 > 2\n\
                 [b]\nbars 1\n{track}: -:16"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
            let heard =
                Heard::only(Some(&piece), &[track]).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(heard);
            let mut out = vec![0.0f32; 2 * rate * 12];
            engine.render(&mut out);
            // How loud the half second from so many seconds in is.
            let loud = |seconds: usize| {
                out[2 * seconds * rate..2 * seconds * rate + rate]
                    .iter()
                    .map(|sample| f64::from(sample * sample))
                    .sum::<f64>()
                    .sqrt()
            };
            // The repeats go on into the empty bar, where they die
            // away; and when the first bar comes round again, before
            // its note, there is next to nothing left of them. An echo
            // stopped where its curve ends would be silent in the empty
            // bar and give its tape back here.
            let (tail, again) = (loud(6), loud(8));
            assert!(tail > 1e-3, "{track}: no tail, {tail}");
            assert!(tail > 8.0 * again, "{track}: {tail} then {again}");
        }
    }

    #[test]
    fn a_line_of_the_piece_s_own_has_an_equaliser_and_gives_way_under_the_kick() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let rate = RATE as usize;
        // Twelve seconds of a piece, with only the lines named heard.
        let play = |text: &str, only: &[&str], block_frames: usize| {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"));
            let heard = Heard::only(Some(&piece), only).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(heard);
            let mut out = vec![0.0f32; 2 * rate * 12];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };

        // A low sawtooth held on a line of the piece's own: a harmonic
        // at 220 Hz and others far above.
        let held = |eq: &str| {
            let text = format!(
                "tempo 60\n[line own]\nreverb 0\necho 0\nvibrato 0\ndetune 0\n{eq}\n\
                 [a]\nbars 4\nown: a2:64"
            );
            play(&text, &["own"], 512)
        };
        // How loud a render is around a frequency, in decibels, once the
        // piece has come in.
        let around = |out: &[f32], hertz: f32| {
            let mut filter = Filter::new(hertz, 12.0, RATE as f32);
            let mut sum = 0.0f64;
            for frame in out[2 * rate * 6..].chunks_exact(2) {
                sum += f64::from(filter.tick(frame[0]).band).powi(2);
            }
            10.0 * sum.log10()
        };
        let plain = held("");
        // Where a bell sits changes nothing until it is given a depth.
        assert_eq!(plain, held("eq 220"));
        assert_eq!(plain, held("eq 220\neq_gain 0"));
        let dug = held("eq 220\neq_gain -9");
        let raised = held("eq 220\neq_gain 6");
        let (low, high) = (around(&plain, 220.0), around(&plain, 1760.0));
        let fell = low - around(&dug, 220.0);
        let rose = around(&raised, 220.0) - low;
        assert!((7.5..10.0).contains(&fell), "dug by {fell} dB");
        assert!((4.5..7.0).contains(&rose), "raised by {rose} dB");
        for out in [&dug, &raised] {
            let moved = (around(out, 1760.0) - high).abs();
            assert!(moved < 1.0, "moved by {moved} dB at 1760 Hz");
        }
        // Whatever the size of the blocks asked for.
        assert_eq!(dug, {
            let text = "tempo 60\n[line own]\nreverb 0\necho 0\nvibrato 0\ndetune 0\n\
                        eq 220\neq_gain -9\n[a]\nbars 4\nown: a2:64";
            play(text, &["own"], 97)
        });

        // A held note over a kick on each beat, the drums asking for
        // all of the pump: on the bass, or on a line like it.
        let under = |block: &str, track: &str| {
            let text = format!(
                "tempo 120\n[sound drums]\npump 1\n{block}\n[a]\nbars 2\n\
                 {track}: a1:32\nkick: x...x...x...x... x...x...x...x..."
            );
            let out = play(&text, &[track], 512);
            // How loud the line is in the tenth of a second after each
            // kick, and in the tenth before the next.
            let loud = |from: usize| {
                let mut sum = 0.0f64;
                for beat in 12..22 {
                    let start = beat * rate / 2 + from;
                    for frame in out[2 * start..2 * (start + rate / 10)].chunks_exact(2) {
                        sum += f64::from(frame[0] * frame[0] + frame[1] * frame[1]);
                    }
                }
                sum.sqrt()
            };
            loud(rate / 100) / loud(rate * 4 / 10)
        };
        let dry = "reverb 0\necho 0";
        // A line like the bass takes all of the pump unless told, as the
        // bass does, and falls as far under the kick.
        let bass = under(&format!("[sound bass]\n{dry}"), "bass");
        let own = under(&format!("[line own]\nlike bass\n{dry}"), "own");
        assert!(bass < 0.5, "the bass falls to {bass}");
        assert!((own / bass - 1.0).abs() < 0.15, "{own} {bass}");
        // Told to take none, it stays where it is; and a line like the
        // lead takes none unless told.
        let none = under(&format!("[line own]\nlike bass\npump 0\n{dry}"), "own");
        assert!((none - 1.0).abs() < 0.1, "{none}");
        let half = under(&format!("[line own]\nlike bass\npump 0.5\n{dry}"), "own");
        assert!(own < half && half < none, "{own} {half} {none}");
        // Whoever plays it: given an instrument, the line still gives
        // way by the share its block says.
        let played = |pump: &str| {
            under(
                &format!("[line own]\ninstrument ensemble\n{pump}\n{dry}"),
                "own",
            )
        };
        let (through, given) = (played("pump 0"), played("pump 1"));
        assert!(given < 0.6 * through, "{given} {through}");
    }

    #[test]
    fn an_instrument_on_one_of_the_five_or_on_the_strings_has_its_equaliser() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let rate = RATE as usize;
        // Twelve seconds of a low note held by the string machine, on
        // the lead and then as the strings' chord, heard alone.
        let held = |block: &str, track: &str, eq: &str, block_frames: usize| {
            let text = format!(
                "tempo 60\n[sound {block}]\ninstrument ensemble\nreverb 0\n{eq}\n\
                 [a]\nbars 4\n{track}"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
            let heard =
                Heard::only(Some(&piece), &[block]).unwrap_or_else(|error| panic!("{error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(heard);
            let mut out = vec![0.0f32; 2 * rate * 12];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let around = |out: &[f32], hertz: f32| {
            let mut filter = Filter::new(hertz, 12.0, RATE as f32);
            let mut sum = 0.0f64;
            for frame in out[2 * rate * 6..].chunks_exact(2) {
                sum += f64::from(filter.tick(frame[0]).band).powi(2);
            }
            10.0 * sum.log10()
        };
        for (block, track) in [("lead", "lead: a2:64"), ("strings", "strings: [a2 e3]:64")] {
            let plain = held(block, track, "", 512);
            assert!(plain.iter().any(|s| *s != 0.0), "{block} is silent");
            // Where a bell sits changes nothing until it is given a depth:
            // a piece written before renders as it did.
            assert_eq!(plain, held(block, track, "eq 220\neq_gain 0", 512));
            let raised = held(block, track, "eq 220\neq_gain 6", 512);
            let rose = around(&raised, 220.0) - around(&plain, 220.0);
            assert!((4.5..7.0).contains(&rose), "{block} raised by {rose} dB");
            let moved = (around(&raised, 1760.0) - around(&plain, 1760.0)).abs();
            assert!(moved < 1.0, "{block} moved by {moved} dB at 1760 Hz");
            // Whatever the size of the blocks asked for.
            assert_eq!(raised, held(block, track, "eq 220\neq_gain 6", 97));
        }
    }

    #[test]
    fn a_piece_declares_lines_of_its_own() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // A bar of two seconds, a note a beat: on a line the piece
        // declares, or on the track `notes` names.
        let piece = |block: &str, notes: &str| {
            let text =
                format!("format 1\ntempo 120\n{block}\n[a]\nbars 1\n{notes}: a3:4 c4:4 e4:4 a4:4");
            Piece::parse(&text).unwrap_or_else(|error| panic!("{block}: {error}"))
        };
        let play = |piece: Piece, heard: Heard, block_frames: usize| {
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(heard);
            let mut out = vec![0.0; 8 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let render = |block: &str, notes: &str| play(piece(block, notes), Heard::ALL, 512);
        // How loud each side is from the fifth second on, once the piece
        // has come in.
        let sides = |out: &[f32]| {
            let heard = &out[5 * RATE as usize * 2..];
            let loud = |side: usize| {
                let sum: f64 = heard
                    .chunks(2)
                    .map(|frame| f64::from(frame[side] * frame[side]))
                    .sum();
                (sum / (heard.len() / 2) as f64).sqrt()
            };
            (loud(0), loud(1))
        };
        let both = |out: &[f32]| {
            let (left, right) = sides(out);
            (left * left + right * right).sqrt()
        };
        // What the piece sounds with its line turned all the way down.
        let air = both(&render("[sound lead]\nlevel 0", "lead"));

        // A line like a machine is as loud as the machine is, to a
        // decibel and a half, with the same notes.
        for like in ["lead", "bass", "sequence"] {
            let own = both(&render(&format!("[line own]\nlike {like}"), "own"));
            let machine = both(&render("", like));
            assert!(machine > 5.0 * air, "{like}: {machine} {air}");
            let ratio = own / machine;
            assert!((0.84..1.19).contains(&ratio), "{like}: {ratio}");
        }

        // It stands where its block puts it.
        let dry = "echo 0\nreverb 0";
        let (left, right) = sides(&render(&format!("[line own]\npan -1\n{dry}"), "own"));
        assert!(left > 5.0 * right, "{left} {right}");
        let (left, right) = sides(&render(&format!("[line own]\npan 1\n{dry}"), "own"));
        assert!(right > 5.0 * left, "{left} {right}");
        let (left, right) = sides(&render(&format!("[line own]\n{dry}"), "own"));
        assert!((left / right - 1.0).abs() < 0.05, "{left} {right}");

        // Its share of the echo and of the room are its own.
        let wet = both(&render("[line own]\necho 1.5\nreverb 2", "own"));
        let bare = both(&render(&format!("[line own]\n{dry}"), "own"));
        assert!(wet > 1.15 * bare, "{wet} {bare}");

        // A setting of its block is heard, and a curve moves it.
        let dark = both(&render("[line own]\ncutoff 200\nopening 0", "own"));
        assert!(dark < 0.7 * bare.max(wet), "{dark}");
        let text = "format 1\ntempo 120\n[line own]\n[a]\nbars 1\nown: a3:4 c4:4 e4:4 a4:4\n";
        let moved = |curve: &str| {
            let piece = Piece::parse(&format!("{text}{curve}")).unwrap_or_else(|e| panic!("{e}"));
            both(&play(piece, Heard::ALL, 512))
        };
        assert!(moved("own.level: 0 > 0") < 1.2 * air);
        assert!(moved("own.level: 1 > 1") > 5.0 * air);

        // It is left out and heard alone by its name.
        let two = || {
            Piece::parse(&format!("{text}bass: a1:16")).unwrap_or_else(|error| panic!("{error}"))
        };
        let only = |names: &[&str]| Heard::only(Some(&two()), names).unwrap();
        let alone = both(&play(two(), only(&["own"]), 512));
        let without = both(&play(two(), Heard::ALL.without(only(&["own"])), 512));
        let bass = both(&play(two(), only(&["bass"]), 512));
        assert!(alone > 5.0 * air && bass > 5.0 * air);
        assert!((without / bass - 1.0).abs() < 0.02, "{without} {bass}");

        // One that is declared and given nothing to play changes
        // nothing: the piece is what it is without it, to the sample.
        assert!(render("[line own]\nlike bass", "lead") == render("", "lead"));

        // Whatever the size of the blocks it is asked for.
        let whole = render("[line own]\npan -0.4", "own");
        assert!(play(piece("[line own]\npan -0.4", "own"), Heard::ALL, 37) == whole);
    }

    #[test]
    fn a_section_shuts_the_room_and_the_echoes() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // Two sections of a bar of two seconds each: a short note far in
        // the room and in the echo, then nothing but what comes back.
        let render = |curves: &str, block_frames: usize| {
            let text = format!(
                "format 1\ntempo 120\nplay a b\n[sound lead]\necho 1\nreverb 2\n\
                 [a]\nbars 1\necho 3\nlead: a4:2 -:14\n{curves}\n\
                 [b]\nbars 1\necho 3\nlead: e5:2 -:14"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{curves}: {error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0; 12 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out.chunks(2).map(|frame| frame[0]).collect::<Vec<f32>>()
        };
        let frames = |seconds: f64| (seconds * f64::from(RATE)) as usize;
        let loud = |heard: &[f32]| {
            (heard.iter().map(|s| f64::from(s * s)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        let whole = render("", 512);
        // The third pass of the first section starts eight seconds in:
        // its note has died away a second later, and the rest is what
        // comes back.
        let (note, tail) = (frames(8.0)..frames(8.2), frames(9.2)..frames(9.9));
        let second = frames(10.3)..frames(11.9);
        let both = render("room: 0 > 0\nechoes: 0 > 0", 512);
        let dry = render("room: 0 > 0", 512);
        let unrepeated = render("echoes: 0 > 0", 512);
        // What the piece sounds with no lead at all: its air, which
        // what is left once both are shut is no louder than.
        let air = render("room: 0 > 0\nechoes: 0 > 0\nlead.level: 0 > 0", 512);
        // With both shut the note is still there, and a second after it
        // nothing follows it; each alone leaves the other's share.
        assert!(loud(&both[note.clone()]) > 0.7 * loud(&whole[note.clone()]));
        assert!(loud(&whole[tail.clone()]) > 3.0 * loud(&air[tail.clone()]));
        assert!(loud(&both[tail.clone()]) < 1.1 * loud(&air[tail.clone()]));
        for one in [&dry, &unrepeated] {
            assert!(loud(&one[tail.clone()]) < 0.95 * loud(&whole[tail.clone()]));
            assert!(loud(&one[tail.clone()]) > 1.5 * loud(&both[tail.clone()]));
        }
        // A curve brings the room back through the section.
        let back = render("room: 0 > 0 > 1\nechoes: 0 > 0", 512);
        assert!(
            loud(&back[frames(9.4)..frames(9.9)]) > 1.5 * loud(&both[frames(9.4)..frames(9.9)])
        );
        // Shut, the room went on unheard: the section after says nothing,
        // and hears what the piece would have had there, to the sample.
        // The echoes went on too, but what they would have sent to the
        // room was not sent: the room after them is not what it was.
        assert!(dry[second.clone()] == whole[second.clone()]);
        assert!(unrepeated[second.clone()] != whole[second.clone()]);
        // Left whole, nothing is changed: to the sample.
        assert!(render("room: 1 > 1\nechoes: 1 > 1", 512) == whole);
        // Whatever the size of the blocks it is asked for.
        let moved = "room: 1 > 0\nechoes: 0 > 1";
        let blocks = render(moved, 512);
        assert!(blocks == render(moved, 64));
        assert!(blocks == render(moved, 477));
        assert!(blocks.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    #[test]
    fn a_section_hears_the_whole_piece_dulled_or_thinned() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // Two sections of a bar of two seconds each: the first may say
        // what the piece is heard through, the second says nothing.
        let render = |curves: &str, block_frames: usize| {
            let text = format!(
                "format 1\ntempo 120\nplay a b\n[a]\nbars 1\n\
                 lead: a4:4 c5:4 e5:8\nbass: a1:8 e2:8\n\
                 kick: x...x...x...x...\nhat: x.x.x.x.x.x.x.x.\n{curves}\n\
                 [b]\nbars 1\nlead: a4:4 c5:4 e5:8\nbass: a1:8 e2:8\n\
                 kick: x...x...x...x...\nhat: x.x.x.x.x.x.x.x."
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{curves}: {error}"));
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0; 12 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out.chunks(2).map(|frame| frame[0]).collect::<Vec<f32>>()
        };
        let frames = |seconds: f64| (seconds * f64::from(RATE)) as usize;
        let loud = |heard: &[f32]| {
            (heard.iter().map(|s| f64::from(s * s)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        // What is high in a sound, and what is low: how much it moves
        // from one frame to the next, and what a slow follower keeps.
        let high = |heard: &[f32]| {
            let steps: Vec<f32> = heard.windows(2).map(|pair| pair[1] - pair[0]).collect();
            loud(&steps)
        };
        let low = |heard: &[f32]| {
            let mut kept = 0.0f32;
            let followed: Vec<f32> = heard
                .iter()
                .map(|sample| {
                    kept += 0.05 * (sample - kept);
                    kept
                })
                .collect();
            loud(&followed)
        };
        let whole = render("", 512);
        // The third pass of the first section, eight seconds in, and of
        // the second, ten seconds in.
        let (first, second) = (frames(8.2)..frames(9.8), frames(10.5)..frames(11.9));

        // Dulled above 300 Hz, three quarters of the top of the section
        // are taken away and its bottom is left.
        let dulled = render("dull: 300 > 300", 512);
        assert!(high(&dulled[first.clone()]) < 0.35 * high(&whole[first.clone()]));
        assert!(low(&dulled[first.clone()]) > 0.7 * low(&whole[first.clone()]));
        // Thinned under 1500 Hz, it is the other way round.
        let thinned = render("thin: 1500 > 1500", 512);
        assert!(low(&thinned[first.clone()]) < 0.25 * low(&whole[first.clone()]));
        assert!(high(&thinned[first.clone()]) > 0.5 * high(&whole[first.clone()]));
        // A curve opens it through the section: duller at its start
        // than at its end.
        let opened = render("dull: 200 > 3500", 512);
        let (start, end) = (frames(8.1)..frames(8.6), frames(9.4)..frames(9.9));
        let share = |heard: &[f32], span: std::ops::Range<usize>| {
            high(&heard[span.clone()]) / high(&whole[span])
        };
        assert!(share(&opened, start) < 0.5 * share(&opened, end));
        // The section after it says nothing, and hears the piece whole
        // again: to the sample, once the filter has let go.
        for heard in [&dulled, &thinned, &opened] {
            assert_eq!(heard[second.clone()], whole[second.clone()]);
        }
        // At the far end of each nothing is taken away, and nothing is
        // changed: to the sample.
        assert_eq!(render("dull: 20000 > 20000\nthin: 20 > 20", 512), whole);
        // Whatever the size of the blocks it is asked for.
        let both = "dull: 400 > 3000\nthin: 20 > 600";
        let blocks = render(both, 512);
        assert_eq!(blocks, render(both, 64));
        assert_eq!(blocks, render(both, 477));
        assert!(blocks.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    #[test]
    fn a_line_given_a_recording_plays_it_at_the_pace_of_its_notes() {
        // A recording at the tests' rate: so many seconds of nothing,
        // then so many of a tone of 200 Hz at half of full scale.
        let tone = |silent: f64, seconds: f64| {
            let rate = f64::from(RATE);
            let nothing = vec![0i16; (silent * rate) as usize];
            let sound = (0..(seconds * rate) as usize).map(|frame| {
                (16_384.0 * (std::f64::consts::TAU * 200.0 * frame as f64 / rate).sin()) as i16
            });
            let samples: Vec<i16> = nothing.into_iter().chain(sound).collect();
            SoundBank::recording("tone", &crate::sample::wav_bytes(RATE, 1, &samples))
                .expect("a recording")
        };
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // A bar of two seconds, on the second sequence alone.
        let piece = |settings: &str, notes: &str| {
            let text = format!(
                "format 1\ntempo 120\n[sound sequence2]\ninstrument recording tone\n\
                 length 1\nrelease 0.01\nreverb 0\n{settings}\n[a]\nbars 1\nsequence2: {notes}"
            );
            Piece::parse(&text).unwrap_or_else(|error| panic!("{settings} {notes}: {error}"))
        };
        // The left side of ten seconds of it.
        let render = |piece: Piece, bank: Option<&SoundBank>, block_frames: usize| {
            let mut engine = match bank {
                Some(bank) => AmbientEngine::with_bank(config, Some(piece), bank),
                None => AmbientEngine::with_piece(config, piece),
            };
            let mut out = vec![0.0; 10 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out.chunks(2).map(|frame| frame[0]).collect::<Vec<f32>>()
        };
        let frames = |seconds: f64| (seconds * f64::from(RATE)) as usize;
        let loud = |heard: &[f32]| {
            (heard.iter().map(|s| f64::from(s * s)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        // How often the sound rises through silence in a second.
        let pitch = |heard: &[f32]| {
            let rises = heard
                .windows(2)
                .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
                .count();
            rises as f64 * f64::from(RATE) / heard.len() as f64
        };
        let whole = tone(0.0, 2.0);
        // The fourth bar starts six seconds in: half a second of it.
        let bar = frames(6.1)..frames(6.6);
        // What the engine sounds by itself while the line rests: the air
        // of the piece, which a silent line is no louder than.
        let rest = render(piece("", "-:16"), Some(&whole), 512);
        let silent = |heard: &[f32], span: std::ops::Range<usize>| {
            loud(&heard[span.clone()]) < 1.2 * loud(&rest[span])
        };

        // Middle C reads the recording as it was made, and an octave up
        // twice as fast: the same tone an octave higher.
        let made = render(piece("", "c4:16"), Some(&whole), 512);
        assert!(loud(&made[bar.clone()]) > 20.0 * loud(&rest[bar.clone()]));
        assert!((pitch(&made[bar.clone()]) - 200.0).abs() < 4.0);
        let above = render(piece("", "c5:16"), Some(&whole), 512);
        assert!((pitch(&above[bar.clone()]) - 400.0).abs() < 8.0);
        // Read twice as fast, its two seconds are over in one.
        let after = frames(7.2)..frames(7.9);
        assert!(silent(&above, after.clone()));
        assert!(!silent(&made, after));

        // A note's length cuts it: a quarter note is half a second of it.
        let cut = render(piece("", "c4:4 -:12"), Some(&whole), 512);
        assert!(loud(&cut[frames(6.1)..frames(6.4)]) > 0.9 * loud(&made[bar.clone()]));
        assert!(silent(&cut, frames(6.7)..frames(7.9)));

        // A note starts where the recording does, its silence included,
        // unless the line says how far into it.
        let late = tone(1.0, 2.0);
        let from_its_start = render(piece("", "c4:16"), Some(&late), 512);
        assert!(silent(&from_its_start, bar.clone()));
        let from_inside = render(piece("from 1", "c4:16"), Some(&late), 512);
        assert!(loud(&from_inside[bar.clone()]) > 0.9 * loud(&made[bar.clone()]));
        // A curve moves it: of two notes in a bar, the first starts in
        // the silence and the second a second in, where the tone is.
        let moved = render(
            piece("", "c4:8 c4:8\nsequence2.from: 0 > 2"),
            Some(&late),
            512,
        );
        assert!(silent(&moved, frames(6.1)..frames(6.9)));
        assert!(loud(&moved[frames(7.1)..frames(7.9)]) > 0.9 * loud(&made[bar.clone()]));

        // Without its file the line is silent, and so it is with a bank
        // that holds another: the piece is read, and played as it is
        // with the line at rest, to the sample.
        let asked = piece("", "c4:16");
        assert_eq!(asked.recordings(), [("sequence2", "tone".to_string())]);
        assert_eq!(asked.players(None, RATE)[0].2, "nothing");
        assert_eq!(asked.players(Some(&whole), RATE)[0].2, "recording tone");
        let other = SoundBank::recording("word", &crate::sample::wav_bytes(RATE, 1, &[9_000; 64]))
            .expect("a recording");
        assert_eq!(asked.players(Some(&other), RATE)[0].2, "nothing");
        for bank in [None, Some(&other)] {
            assert_eq!(render(piece("", "c4:16"), bank, 512), rest);
        }

        // A cloud laid beside it is made of grains of the recording, and
        // of nothing where there is no recording.
        let clouded = render(piece("cloud 1.5", "c4:4 -:12"), Some(&whole), 512);
        assert!(!silent(&clouded, frames(7.0)..frames(7.9)));
        assert!(clouded.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert_eq!(render(piece("cloud 1.5", "c4:4 -:12"), None, 512), rest);

        // Whatever the size of the blocks it is asked for.
        let curved = || piece("from 0.25", "c4:6 c5:2 c3:8\nsequence2.from: 0 > 1");
        let blocks = render(curved(), Some(&late), 512);
        assert_eq!(blocks, render(curved(), Some(&late), 64));
        assert_eq!(blocks, render(curved(), Some(&late), 477));
        assert!(blocks.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    #[test]
    fn a_line_is_heard_through_a_recorded_voice_when_one_is_given() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // A voice that says four syllables in a bar of two seconds, and
        // a recording of nothing at all.
        let take = |frames: &[f32]| {
            let samples: Vec<i16> = frames.iter().map(|s| (32_767.0 * s) as i16).collect();
            SoundBank::recording("lala", &crate::sample::wav_bytes(RATE, 1, &samples))
                .expect("a recording")
        };
        let voice = take(&crate::vocoder::said(RATE, 4.0, 130.0, 2.0));
        // Two sections of one bar, the lead holding a note through each.
        let piece = |settings: &str, curves: &str| {
            let text = format!(
                "format 1\ntempo 120\n[sound lead]\nreverb 0\necho 0\nvibrato 0\n{settings}\n\
                 [a]\nbars 1\nlead: a3:16\n{curves}\n[b]\nbars 1\nlead: a3:16"
            );
            Piece::parse(&text).unwrap_or_else(|error| panic!("{settings} {curves}: {error}"))
        };
        // The left side of eight seconds of it.
        let render = |piece: Piece, bank: Option<&SoundBank>, block_frames: usize| {
            let mut engine = match bank {
                Some(bank) => AmbientEngine::with_bank(config, Some(piece), bank),
                None => AmbientEngine::with_piece(config, piece),
            };
            let mut out = vec![0.0; 8 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out.chunks(2).map(|frame| frame[0]).collect::<Vec<f32>>()
        };
        let frames =
            |from: f64, to: f64| (from * f64::from(RATE)) as usize..(to * f64::from(RATE)) as usize;
        let loud = |heard: &[f32]| {
            (heard.iter().map(|s| f64::from(s * s)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        let written = render(piece("", ""), None, 512);

        // Without its file the line sounds as it is written, to the
        // sample, and so it does with a bank that holds another, or
        // with its file and no amount asked for: the piece is read and
        // played all the same.
        let asked = piece("spoken recording lala\nvocoder 1", "");
        // A second lead takes after the first in this too.
        assert_eq!(
            asked.voices(),
            [("lead", "lala".to_string()), ("lead2", "lala".to_string())]
        );
        let other = SoundBank::recording("word", &crate::sample::wav_bytes(RATE, 1, &[9_000; 64]))
            .expect("a recording");
        for bank in [None, Some(&other)] {
            let heard = render(piece("spoken recording lala\nvocoder 1", ""), bank, 512);
            assert_eq!(heard, written);
        }
        let none = render(piece("spoken recording lala", ""), Some(&voice), 512);
        assert_eq!(none, written);
        let bare = render(piece("vocoder 1\nbands 8", ""), Some(&voice), 512);
        assert_eq!(bare, written);

        // With it the line speaks: there where the voice does, and all
        // but gone between two syllables, where the written line holds.
        let spoken = render(asked, Some(&voice), 512);
        let (said, between) = (frames(2.6, 2.75), frames(2.93, 2.99));
        assert!(loud(&written[between.clone()]) > 0.5 * loud(&written[said.clone()]));
        assert!(loud(&spoken[said.clone()]) > 0.25 * loud(&written[said.clone()]));
        assert!(loud(&spoken[between.clone()]) < 0.15 * loud(&spoken[said.clone()]));
        assert!(spoken.iter().all(|s| s.is_finite() && s.abs() <= 1.0));

        // The voice starts again with each section. The recording lasts
        // two bars: left to run on, it would be over by the third, and
        // the line with it. And `from` is where a section starts in it:
        // a voice a quarter of a second in falls silent sooner.
        let (third, rest) = (frames(4.6, 4.75), frames(4.93, 4.99));
        assert!(loud(&spoken[third.clone()]) > 0.25 * loud(&written[third.clone()]));
        assert!(loud(&spoken[rest]) < 0.15 * loud(&spoken[third]));
        let later = render(
            piece("spoken recording lala\nvocoder 1\nfrom 0.25", ""),
            Some(&voice),
            512,
        );
        assert!(loud(&later[frames(2.12, 2.2)]) < 0.15 * loud(&spoken[frames(2.12, 2.2)]));

        // A curve brings the voice in for one section: the other is the
        // line as written, once the amount has glided back.
        let one = render(
            piece("spoken recording lala", "lead.vocoder: 1 > 1"),
            Some(&voice),
            512,
        );
        assert!(loud(&one[between.clone()]) > 0.5 * loud(&written[between]));
        assert!(loud(&one[frames(0.93, 0.99)]) < 0.15 * loud(&one[frames(0.6, 0.75)]));

        // Whatever the size of the blocks it is asked for.
        let curved = || {
            piece(
                "spoken recording lala\nconsonants 0.5\nbands 12",
                "lead.vocoder: 0 > 1\nlead.follow: 0.01 > 0.1",
            )
        };
        let blocks = render(curved(), Some(&voice), 512);
        assert_eq!(blocks, render(curved(), Some(&voice), 64));
        assert_eq!(blocks, render(curved(), Some(&voice), 477));
        assert!(blocks.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert_ne!(blocks, written);
    }

    #[test]
    fn a_line_of_the_piece_s_own_is_heard_through_a_recorded_voice() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // A voice that says four syllables in a bar of two seconds.
        let samples: Vec<i16> = crate::vocoder::said(RATE, 4.0, 130.0, 2.0)
            .iter()
            .map(|s| (32_767.0 * s) as i16)
            .collect();
        let voice = SoundBank::recording("lala", &crate::sample::wav_bytes(RATE, 1, &samples))
            .expect("a recording");
        // Two sections of one bar, a line holding a note or a chord
        // through each, heard alone and dry.
        let piece = |block: &str, track: &str, notes: &str, curves: &str| {
            let text = format!(
                "format 1\ntempo 120\nair 0\n{block}\nreverb 0\necho 0\nvibrato 0\n\
                 [a]\nbars 1\n{track}: {notes}\n{curves}\n[b]\nbars 1\n{track}: {notes}"
            );
            Piece::parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"))
        };
        // Both sides of eight seconds of it.
        let render = |piece: Piece, bank: Option<&SoundBank>, block_frames: usize| {
            let mut engine = match bank {
                Some(bank) => AmbientEngine::with_bank(config, Some(piece), bank),
                None => AmbientEngine::with_piece(config, piece),
            };
            let mut out = vec![0.0; 8 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let frames = |from: f64, to: f64| {
            2 * (from * f64::from(RATE)) as usize..2 * (to * f64::from(RATE)) as usize
        };
        let loud = |heard: &[f32]| {
            (heard.iter().map(|s| f64::from(s * s)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        let own = |settings: &str, curves: &str| {
            piece(
                &format!("[line hook]\nlike lead\n{settings}"),
                "hook",
                "a3:16",
                curves,
            )
        };
        let written = render(own("", ""), None, 512);

        // The piece says which voice the line asks for, by its name.
        let asked = || own("spoken recording lala\nvocoder 1", "");
        assert_eq!(asked().voices(), [("hook", "lala".to_string())]);
        // Without its file the line sounds as it is written, to the
        // sample, and so it does with its file and no amount asked for.
        assert_eq!(render(asked(), None, 512), written);
        let none = render(own("spoken recording lala", ""), Some(&voice), 512);
        assert_eq!(none, written);

        // With it the line speaks: there where the voice does, and all
        // but gone between two syllables, where the written line holds.
        let spoken = render(asked(), Some(&voice), 512);
        let (said, between) = (frames(2.6, 2.75), frames(2.93, 2.99));
        assert!(loud(&written[between.clone()]) > 0.5 * loud(&written[said.clone()]));
        assert!(loud(&spoken[said.clone()]) > 0.25 * loud(&written[said.clone()]));
        assert!(loud(&spoken[between.clone()]) < 0.15 * loud(&spoken[said.clone()]));
        assert!(spoken.iter().all(|s| s.is_finite() && s.abs() <= 1.0));

        // It speaks as loud as the lead does through the same voice, to
        // a decibel and a half.
        let lead = render(
            piece(
                "[sound lead]\nspoken recording lala\nvocoder 1",
                "lead",
                "a3:16",
                "",
            ),
            Some(&voice),
            512,
        );
        let ratio = loud(&spoken[frames(2.0, 8.0)]) / loud(&lead[frames(2.0, 8.0)]);
        assert!((0.84..1.19).contains(&ratio), "{ratio}");

        // The voice starts again with each section: the recording lasts
        // two bars, and left to run on it would be over by the third.
        let (third, rest) = (frames(4.6, 4.75), frames(4.93, 4.99));
        assert!(loud(&spoken[third.clone()]) > 0.25 * loud(&written[third.clone()]));
        assert!(loud(&spoken[rest]) < 0.15 * loud(&spoken[third]));

        // A curve brings the voice in for one section: the other is the
        // line as written, once the amount has glided back.
        let one = render(
            own("spoken recording lala", "hook.vocoder: 1 > 1"),
            Some(&voice),
            512,
        );
        assert!(loud(&one[between.clone()]) > 0.5 * loud(&written[between.clone()]));
        assert!(loud(&one[frames(0.93, 0.99)]) < 0.15 * loud(&one[frames(0.6, 0.75)]));

        // A line like the pad says its chords, which no machine can.
        let chords = |settings: &str| {
            piece(
                &format!("[line hook]\nlike pad\npump 0\n{settings}"),
                "hook",
                "[a3 c4 e4]:16",
                "",
            )
        };
        let sung = render(
            chords("spoken recording lala\nvocoder 1"),
            Some(&voice),
            512,
        );
        let held = render(chords(""), Some(&voice), 512);
        assert!(loud(&held[between.clone()]) > 0.5 * loud(&held[said.clone()]));
        assert!(loud(&sung[between]) < 0.15 * loud(&sung[said]));
        assert!(sung.iter().all(|s| s.is_finite() && s.abs() <= 1.0));

        // Whatever the size of the blocks it is asked for.
        let curved = || {
            own(
                "spoken recording lala\nconsonants 0.5\nbands 12",
                "hook.vocoder: 0 > 1\nhook.follow: 0.01 > 0.1",
            )
        };
        let blocks = render(curved(), Some(&voice), 512);
        assert_eq!(blocks, render(curved(), Some(&voice), 64));
        assert_eq!(blocks, render(curved(), Some(&voice), 477));
        assert!(blocks.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert_ne!(blocks, written);
    }

    #[test]
    fn a_line_on_an_instrument_has_a_cloud_as_a_synthesiser_has() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let render = |blocks: &str, block_frames: usize| {
            let mut engine = AmbientEngine::with_piece(config, lines(blocks));
            let mut out = vec![0.0; 12 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let vibes = "[sound lead]\ninstrument vibes";
        let bare = render(vibes, 512);
        // A cloud it does not ask for is not there, whatever else of a
        // cloud is set.
        assert_eq!(
            render(&format!("{vibes}\ngrain 0.4\nscatter 2\nglitter 0.5"), 512),
            bare
        );
        // Asked for, it is heard, and it is the same whatever the size
        // of the blocks.
        let clouded = format!("{vibes}\ncloud 1\ngrain 0.3\nscatter 1.5");
        let whole = render(&clouded, 512);
        assert_ne!(whole, bare);
        assert_eq!(whole, render(&clouded, 64));
        assert_eq!(whole, render(&clouded, 477));
        assert!(whole
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
        let energy = |sound: &[f32]| sound.iter().map(|sample| sample * sample).sum::<f32>();
        // The vibes are one sound among several: the whole is a little
        // more than it was, by what the cloud adds.
        assert!(energy(&whole) > 1.01 * energy(&bare));
    }

    #[test]
    fn a_line_on_an_instrument_is_left_out_and_set_like_its_synthesiser() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let loudness = |blocks: &str, heard: Heard| -> f64 {
            let mut engine = AmbientEngine::with_piece(config, lines(blocks));
            engine.set_heard(heard);
            let out = seconds_of(engine, 8);
            (out.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / out.len() as f64).sqrt()
        };
        let piece = lines("");
        let only = |name: &str| Heard::only(Some(&piece), &[name]).expect("a sound of the piece");
        // The second lead starts from the first: it is given its own
        // synthesiser back, and its own level.
        const VIBES: &str =
            "[sound lead]\ninstrument vibes\n[sound lead2]\ninstrument synthesiser\nlevel 1";
        // Alone, it is heard; left out, nothing of it is.
        let alone = loudness(VIBES, only("lead"));
        assert!(alone > 1e-3, "{alone}");
        let without = loudness(VIBES, Heard::ALL.without(only("lead")));
        let silent = loudness(&format!("{VIBES}\n[sound lead]\nlevel 0"), Heard::ALL);
        assert!((without - silent).abs() < 1e-4, "{without} {silent}");
        // Its level is the line's: half the level, half the sound.
        let halved = loudness(&format!("{VIBES}\n[sound lead]\nlevel 0.5"), only("lead"));
        assert!(
            halved < 0.75 * alone && halved > 0.25 * alone,
            "{halved} {alone}"
        );
    }

    /// How far two renders are from one another, as a share of the
    /// loudest sample of the first.
    fn apart(a: &[f32], b: impl Iterator<Item = f32>) -> f32 {
        let peak = a.iter().fold(0.0f32, |peak, v| peak.max(v.abs()));
        let most = a
            .iter()
            .zip(b)
            .fold(0.0f32, |most, (a, b)| most.max((a - b).abs()));
        most / peak
    }

    #[test]
    fn a_line_s_strike_is_set_apart_from_its_level() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let piece = lines("");
        let lead = Heard::only(Some(&piece), &["lead"]).expect("a sound of the piece");
        // The lead alone, on the vibraphone: struck harder it is brighter,
        // which is what tells a strike from a level. The second lead
        // starts from the first: it is given its own synthesiser back,
        // and its own level.
        let alone = |settings: &str| -> Vec<f32> {
            let blocks = format!(
                "[sound lead]\ninstrument vibes\n{settings}\n[sound lead2]\ninstrument synthesiser\nlevel 1"
            );
            let mut engine = AmbientEngine::with_piece(config, lines(&blocks));
            engine.set_heard(lead);
            seconds_of(engine, 8)
        };
        let plain = alone("level 1");
        // No strike, or a strike of nothing, sets nothing apart.
        assert_eq!(alone("level 1\nstrike 0"), plain);
        // Struck as hard as its level struck it, it is the same line.
        assert_eq!(alone("level 1\nstrike 1"), plain);
        // Once the strike is said, the level is a place in the mix: half
        // the level is the same sound at half, sample for sample. Asked
        // quietly, where the engine's last, soft stage bends nothing.
        let quiet = alone("level 0.4\nstrike 1");
        let halved = alone("level 0.2\nstrike 1");
        let as_struck = apart(&quiet, halved.iter().map(|v| 2.0 * v));
        // Without it, half the level is a softer strike: another sound.
        let softer = alone("level 0.2");
        let as_level = apart(&alone("level 0.4"), softer.iter().map(|v| 2.0 * v));
        assert!(as_struck < 0.02, "{as_struck}");
        assert!(as_level > 0.1, "{as_level}");
        // And the strike moves the sound without the level: struck half
        // as hard at a level of one, it is what half the level alone was.
        assert_eq!(alone("level 1\nstrike 0.5"), alone("level 0.5"));
    }

    #[test]
    fn a_note_shorter_than_a_step_sounds_where_and_as_long_as_it_is_written() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // One sequence alone, struck and let go at once, and what the
        // engine says of its place as it plays. At 60 a step is a
        // quarter of a second. The notes come after half a bar of
        // silence: a piece fades in as it starts.
        let render = |line: &str, block_frames: usize| {
            let text = format!(
                "format 1\ntempo 60\n[sound sequence]\nattack 0.001\nrelease 0.01\n\
                 echo 0\nreverb 0\nlength 1\n[a]\nbars 1\nsequence: -:8 {line}"
            );
            let piece = Piece::parse(&text).expect("the piece is read");
            let alone = Heard::only(Some(&piece), &["sequence"]).expect("a sound of the piece");
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(alone);
            let mut out = vec![0.0; 4 * RATE as usize * 2];
            let mut places = Vec::new();
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
                places.push(engine.place().expect("a written piece").1);
            }
            (out, places)
        };
        // Where a sound starts and stops: the frames that are not silent.
        let sounding = |out: &[f32]| -> (usize, usize) {
            let heard = |frame: &&[f32]| frame[0].abs() + frame[1].abs() > 1e-4;
            let frames: Vec<&[f32]> = out.chunks(2).collect();
            let first = frames.iter().position(heard).expect("a sound");
            let last = frames.iter().rposition(heard).expect("a sound");
            (first, last)
        };
        let step = RATE as usize / 4;
        let near = |frames: usize, wanted: usize| frames.abs_diff(wanted) < step / 10;
        // The same note of half a step, on the step and half a step
        // after it: it starts an eighth of a second later, and lasts as
        // long.
        let (on, places) = render("a3:1/2 -:1/2 -:7", 64);
        let (after, _) = render("-:1/2 a3:1/2 -:7", 64);
        let (on, after) = (sounding(&on), sounding(&after));
        assert!(near(after.0 - on.0, step / 2), "{on:?} {after:?}");
        assert!(near(after.1 - after.0, on.1 - on.0), "{on:?} {after:?}");
        // And it is half the note of a whole step.
        let (whole, plain) = render("a3 -:7", 64);
        let whole = sounding(&whole);
        assert!(
            near(on.0, 8 * step) && near(whole.0, on.0),
            "{on:?} {whole:?}"
        );
        assert!(near(whole.1 - on.1, step / 2), "{on:?} {whole:?}");
        // The engine says where it is in sixteenths, sixteen to the bar,
        // however fine the section is counted: as for the plain one.
        assert_eq!(places.iter().max(), Some(&15));
        assert_eq!(places, plain);
        // Three notes to a beat, each a third of four steps: three
        // sounds a third of a second apart, however the blocks are cut.
        let thirds = "a3:2/3 -:2/3 a3:2/3 -:2/3 a3:2/3 -:2/3 -:4";
        let (triplet, _) = render(thirds, 64);
        assert_eq!(render(thirds, 500).0, triplet);
        // From the first to the end of the third: two thirds of a beat,
        // and a note of two thirds of a step.
        let (first, last) = sounding(&triplet);
        let note = (on.1 - on.0) + step / 6;
        assert!(
            near(last - first, 2 * 4 * step / 3 + note),
            "{first} {last}"
        );
    }

    #[test]
    fn a_line_on_an_instrument_holds_its_notes_as_long_as_its_length_says() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // One note of a bar, four seconds, on a string machine of the
        // sequence's own that is let go at once; and nothing else heard,
        // the bed of air least of all.
        let render = |length: &str, block_frames: usize| {
            let text = format!(
                "format 1\ntempo 60\n[sound sequence]\ninstrument ensemble\n\
                 attack 0.02\nrelease 0.02\nreverb 0\n{length}\n\
                 [a]\nbars 2\nsequence: a3:16 -:16"
            );
            let piece = Piece::parse(&text).expect("the piece is read");
            let alone = Heard::only(Some(&piece), &["sequence"]).expect("a sound of the piece");
            let mut engine = AmbientEngine::with_piece(config, piece);
            engine.set_heard(alone);
            let mut out = vec![0.0; 4 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        // How loud the last quarter of the note is, against its middle.
        let tail = |out: &[f32]| -> f64 {
            let loudness = |from: f64, to: f64| -> f64 {
                let frames = |seconds: f64| (seconds * f64::from(RATE)) as usize * 2;
                let heard = &out[frames(from)..frames(to)];
                (heard.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / heard.len() as f64)
                    .sqrt()
            };
            loudness(3.3, 3.9) / loudness(1.0, 2.5)
        };
        // A sequence lets a note go at three quarters of its length, on
        // an instrument too: the last quarter is all but silent.
        let detached = render("", 512);
        assert!(tail(&detached) < 0.1, "{}", tail(&detached));
        // Said as it is by itself, it is the same line, to the bit.
        assert_eq!(render("length 0.75", 512), detached);
        // Told to hold, it holds to the end.
        let held = render("length 1", 512);
        assert!(tail(&held) > 0.5, "{}", tail(&held));
        // Whatever the size of the blocks it is asked for.
        assert_eq!(held, render("length 1", 64));
        assert_eq!(held, render("length 1", 477));
    }

    #[test]
    fn a_held_note_grows_with_its_level_once_its_strike_is_set_apart() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // One note of sixteen seconds on a string machine of the line's
        // own, and a level that rises through it.
        let text = |strike: &str| {
            format!(
                "format 1\ntempo 60\n[sound lead]\ninstrument ensemble\n{strike}\n\
                 [a]\nbars 4\nlead: a3:64\nlead.level: 0.2 > 1.6"
            )
        };
        let render = |strike: &str, block_frames: usize| {
            let piece = Piece::parse(&text(strike)).expect("the piece is read");
            let mut engine = AmbientEngine::with_piece(config, piece);
            let mut out = vec![0.0; 16 * RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        let loudness = |out: &[f32], from: usize, to: usize| -> f64 {
            let heard = &out[from * RATE as usize * 2..to * RATE as usize * 2];
            (heard.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        // A level is how hard a note is struck: once the note is held,
        // nothing of it moves.
        let struck = render("", 512);
        let (early, late) = (loudness(&struck, 2, 6), loudness(&struck, 10, 14));
        assert!(late < 1.3 * early, "{early} {late}");
        // With the strike apart, the level is the mix's, and the note
        // grows as it rises.
        let grown = render("strike 1", 512);
        let (early, late) = (loudness(&grown, 2, 6), loudness(&grown, 10, 14));
        assert!(late > 2.0 * early, "{early} {late}");
        // Whatever the size of the blocks it is asked for.
        assert_eq!(grown, render("strike 1", 64));
        assert_eq!(grown, render("strike 1", 477));
    }

    #[cfg(feature = "soundfont")]
    #[test]
    fn with_a_bank_a_line_is_played_from_it_whatever_the_block_size() {
        let Some(bank) = bank() else {
            eprintln!("no SoundFont on this machine: nothing checked");
            return;
        };
        const BANK_RATE: u32 = 32_000;
        let config = AmbientConfig {
            seed: 5,
            sample_rate: BANK_RATE,
            ..AmbientConfig::default()
        };
        let render = |blocks: &str, bank: Option<&SoundBank>, block_frames: usize| {
            let mut engine = match bank {
                Some(bank) => AmbientEngine::with_bank(config, Some(lines(blocks)), bank),
                None => AmbientEngine::with_piece(config, lines(blocks)),
            };
            let mut out = vec![0.0; 8 * BANK_RATE as usize * 2];
            for block in out.chunks_mut(block_frames * 2) {
                engine.render(block);
            }
            out
        };
        const CELLO: &str = "[sound lead]\ninstrument sampled cello";
        let synthesisers = render("", Some(&bank), 512);
        // A bank does not disturb a piece that asks nothing of it.
        assert_eq!(synthesisers, render("", None, 512));
        let cello = render(CELLO, Some(&bank), 512);
        assert_ne!(cello, synthesisers);
        assert_eq!(cello, render(CELLO, Some(&bank), 64));
        assert_eq!(cello, render(CELLO, Some(&bank), 477));
        // And the piece says so.
        assert_eq!(
            lines(CELLO).players(Some(&bank), BANK_RATE),
            [
                (
                    "lead",
                    "sampled cello".to_string(),
                    "sampled cello".to_string()
                ),
                (
                    "lead2",
                    "sampled cello".to_string(),
                    "sampled cello".to_string()
                ),
            ]
        );
    }

    #[cfg(feature = "soundfont")]
    #[test]
    fn with_a_bank_a_recorded_line_has_a_level_once_its_strike_is_set_apart() {
        let Some(bank) = bank() else {
            eprintln!("no SoundFont on this machine: nothing checked");
            return;
        };
        const BANK_RATE: u32 = 32_000;
        let config = AmbientConfig {
            seed: 5,
            sample_rate: BANK_RATE,
            ..AmbientConfig::default()
        };
        let piece = lines("");
        let lead = Heard::only(Some(&piece), &["lead"]).expect("a sound of the piece");
        let alone = |settings: &str| -> Vec<f32> {
            let blocks = format!(
                "[sound lead]\ninstrument sampled cello\n{settings}\n[sound lead2]\ninstrument synthesiser\nlevel 1"
            );
            let mut engine = AmbientEngine::with_bank(config, Some(lines(&blocks)), &bank);
            engine.set_heard(lead);
            let mut out = vec![0.0; 8 * BANK_RATE as usize * 2];
            for block in out.chunks_mut(512) {
                engine.render(block);
            }
            out
        };
        // Struck as hard as its level struck it, it is the same line.
        assert_eq!(alone("level 1\nstrike 1"), alone("level 1"));
        // A recorded note is as loud as it is struck, and no harder than
        // the engine strikes: turned up without a strike, a line comes
        // to a stop. With one, twice the level is twice the sound.
        let quiet = alone("level 0.2\nstrike 1");
        let doubled = alone("level 0.4\nstrike 1");
        let as_struck = apart(&doubled, quiet.iter().map(|v| 2.0 * v));
        assert!(as_struck < 0.02, "{as_struck}");
    }

    #[cfg(feature = "soundfont")]
    #[test]
    fn with_a_bank_a_note_said_again_on_a_recorded_line_is_heard_like_any_other() {
        let Some(bank) = bank() else {
            eprintln!("no SoundFont on this machine: nothing checked");
            return;
        };
        const BANK_RATE: u32 = 32_000;
        let config = AmbientConfig {
            seed: 5,
            sample_rate: BANK_RATE,
            ..AmbientConfig::default()
        };
        // A lead alone on the bank's horns, with no room around it. A
        // lead joins its notes: each is held until a little after the
        // next has started. At 100 a step is 0.15 s; the notes come
        // after a bar of silence, a piece fading in as it starts.
        let render = |line: &str| -> Vec<f32> {
            let text = format!(
                "format 1\ntempo 100\n[sound lead]\ninstrument sampled horn\n\
                 echo 0\nreverb 0\n[a]\nbars 3\nlead: -:16 {line}"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{line}: {error}"));
            let alone = Heard::only(Some(&piece), &["lead"]).expect("a sound of the piece");
            let mut engine = AmbientEngine::with_bank(config, Some(piece), &bank);
            engine.set_heard(alone);
            let mut out = vec![0.0; 6 * BANK_RATE as usize * 2];
            for block in out.chunks_mut(512) {
                engine.render(block);
            }
            out
        };
        // How loud the line is from one step to another, counted from
        // its first note.
        let loud = |out: &[f32], from: f64, to: f64| -> f64 {
            let frames = |step: f64| ((16.0 + step) * 0.15 * f64::from(BANK_RATE)) as usize * 2;
            let heard = &out[frames(from)..frames(to)];
            (heard.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        // A long note and a short one. The second half of the short one
        // is as loud said again as on the next note of the scale: it was
        // 8 dB under and then silent, let go with the note before it.
        let moved = render("d4:6 e4:2 -:24");
        let again = render("d4:6 d4:2 -:24");
        let (other, same) = (loud(&moved, 7.0, 8.0), loud(&again, 7.0, 8.0));
        assert!(other > 1e-3, "{other}");
        assert!(same > 0.7 * other, "{same} {other}");
        // Up to the second note the two are one line.
        let until = (16.0 + 6.0) * 0.15 * f64::from(BANK_RATE);
        assert_eq!(again[..until as usize * 2], moved[..until as usize * 2]);
        // A held note and a triplet on it: three strokes, where the last
        // two were 25 dB down.
        let triplet = render("a4:12 a4:4/3 a4:4/3 a4:4/3 -:16");
        let strokes = [12.0, 12.0 + 4.0 / 3.0, 12.0 + 8.0 / 3.0]
            .map(|start| loud(&triplet, start + 0.5, start + 4.0 / 3.0));
        for stroke in strokes {
            assert!(stroke > 0.5 * strokes[0], "{strokes:?}");
        }
    }

    #[test]
    fn a_line_that_asks_the_bank_is_on_the_keyboard_whatever_plays_it() {
        let config = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        // A piece of one line, in a tuning or on the keyboard's equal
        // steps: its notes, C and E among them, are not where a just
        // tuning on A puts them.
        let lead = |blocks: &str, tuning: &str| {
            let text = format!(
                "format 1\ntempo 120\nkey a minor\ntuning {tuning}\n{blocks}\n\
                 [a]\nbars 2\nlead: a4:4 c5:4 e5:8 | d5:3 c5:5 a4:8 |"
            );
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{blocks}: {error}"));
            seconds_of(AmbientEngine::with_piece(config, piece), 8)
        };
        // Its own synthesiser follows the piece, and so does one of the
        // engine's instruments.
        assert_ne!(lead("", "just"), lead("", "equal"));
        const VIBES: &str = "[sound lead]\ninstrument vibes";
        assert_ne!(lead(VIBES, "just"), lead(VIBES, "equal"));
        // Asked of the bank, the line is where the bank would put it:
        // on its synthesiser, with no bank, as on what stands in for it.
        const CELLO: &str = "[sound lead]\ninstrument sampled cello";
        assert_eq!(lead(CELLO, "just"), lead(CELLO, "equal"));
        const STOOD: &str = "[sound lead]\ninstrument sampled cello or vibes";
        assert_eq!(lead(STOOD, "just"), lead(STOOD, "equal"));
        // And that synthesiser is the one the piece sets, on the
        // keyboard: the line as it is with no instrument and no tuning.
        assert_eq!(lead(CELLO, "just"), lead("", "equal"));
    }

    /// Two sections of sixteen seconds, the second in a key of its own,
    /// over loops short enough to come round within either.
    const TWO_KEYS: &str = "format 1
        tempo 120
        key c major
        [part body]
        loops 4
        register c3 c6
        loop 2 4
        hold 0.3
        attack 0.05
        release 0.2
        [drone]
        layer -12 2 0.1
        layer 7 4 0.07
        [home]
        bars 8
        [away]
        bars 8
        key f# major";

    #[test]
    fn a_piece_that_does_not_repeat_ends_and_falls_silent() {
        let config = AmbientConfig {
            seed: 4,
            sample_rate: RATE,
            density: 1.0,
            atmosphere: Atmosphere::FOREST,
            ..AmbientConfig::default()
        };
        let ending = TWO_KEYS.replace("key c major", "key c major\nrepeat no");
        let build = |text: &str| AmbientEngine::with_piece(config, Piece::parse(text).unwrap());
        let second = 2 * RATE as usize;

        // Two sections of sixteen seconds: it is over once the second
        // has been played, and not before.
        let mut engine = build(&ending);
        let mut heard = vec![0.0; 31 * second];
        engine.render(&mut heard);
        assert!(!engine.over());
        assert!(level_of(&heard[30 * second..]) > 1e-3);
        let mut after = vec![0.0; 40 * second];
        engine.render(&mut after);
        assert!(engine.over());
        // It stays where it ended, and everything goes: the loops, the
        // drone, the place and the air, without a bump on the way down.
        assert_eq!(engine.place().map(|(section, _)| section), Some(1));
        let levels: Vec<f64> = after.chunks(5 * second).map(level_of).collect();
        assert!(
            levels.windows(2).skip(1).all(|pair| pair[1] < pair[0]),
            "{levels:?}"
        );
        assert!(after[39 * second..]
            .iter()
            .all(|sample| sample.abs() < 1e-4));

        // Where its last step falls is found without sounding it.
        let end = build(&ending).ends_after().unwrap();
        assert!((32.0..=33.0).contains(&end), "{end}");

        // A piece that says nothing comes round, and is never over.
        let mut round = build(TWO_KEYS);
        round.render(&mut after);
        round.render(&mut after);
        assert!(!round.over());
        assert!(level_of(&after[39 * second..]) > 1e-3);
        assert_eq!(build(TWO_KEYS).ends_after(), None);
    }

    #[test]
    fn going_near_a_time_is_the_piece_where_it_is_then() {
        let config = AmbientConfig {
            seed: 4,
            sample_rate: RATE,
            density: 0.6,
            ..AmbientConfig::default()
        };
        let second = 2 * RATE as usize;
        for piece in [Some(Piece::parse(TWO_KEYS).unwrap()), None] {
            let build = || match piece.clone() {
                Some(piece) => AmbientEngine::with_piece(config, piece),
                None => AmbientEngine::new(config),
            };
            // Far enough for most of the way to be gone through unsounded.
            let seconds = 3.0 * NEAR_SECONDS + 7.0;
            let mut exact = build();
            exact.start_from(seconds);
            let mut near = build();
            near.start_near(seconds);

            // The same frame, the same section and step, the same key,
            // and every loop as far into its turn.
            assert_eq!(near.frames_rendered(), exact.frames_rendered());
            assert_eq!(near.place(), exact.place());
            assert_eq!(near.conductor.root(), exact.conductor.root());
            let turns = |engine: &AmbientEngine| -> Vec<u64> {
                let voices = engine.voices.iter();
                voices.map(LoopVoice::frames_to_loop_point).collect()
            };
            assert_eq!(turns(&near), turns(&exact));

            // What is heard there is as loud, without being the same to
            // the bit.
            let (mut a, mut b) = (vec![0.0; 20 * second], vec![0.0; 20 * second]);
            exact.render(&mut a);
            near.render(&mut b);
            let ratio = level_of(&b) / level_of(&a);
            assert!((0.7..1.4).contains(&ratio), "{ratio}");
            assert_eq!(turns(&near), turns(&exact));
            assert_eq!(near.place(), exact.place());
        }
    }

    #[test]
    fn a_section_in_a_key_of_its_own_takes_the_loops_and_the_drone_there() {
        let config = AmbientConfig {
            seed: 4,
            sample_rate: RATE,
            // Every loop plays each time it comes round.
            density: 1.0,
            ..AmbientConfig::default()
        };
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(TWO_KEYS).unwrap());
        let mut second = vec![0.0; RATE as usize * 2];
        let mut run = |engine: &mut AmbientEngine, seconds: usize| {
            for _ in 0..seconds {
                engine.render(&mut second);
            }
        };
        let in_scale = |engine: &AmbientEngine| {
            let mut allowed = engine.conductor.allowed(Notes::Consonant);
            allowed.extend(engine.conductor.allowed(Notes::Colour));
            engine
                .played
                .iter()
                .all(|note| allowed.contains(&note.rem_euclid(12)))
        };
        // At home: C, the loops in its scale, the drone on it.
        run(&mut engine, 8);
        assert_eq!((engine.conductor.root(), engine.drone_root), (0, 0));
        assert!(in_scale(&engine));
        // Eight seconds into the other section every loop has come round
        // and taken a note of F sharp major; the drone is still on its
        // way down, and has not been moved under a sounding note.
        run(&mut engine, 16);
        assert_eq!(engine.conductor.root(), 6);
        assert!(in_scale(&engine), "{:?}", engine.played);
        assert_eq!(engine.drone_root, 0);
        // By the end of the section it has gone down and been moved.
        run(&mut engine, 7);
        assert_eq!(engine.drone_root, 6);
        // And the piece comes home with its first section.
        run(&mut engine, 9);
        assert_eq!(engine.conductor.root(), 0);
        assert!(in_scale(&engine));

        // It is the same sound however the buffer is cut, and another
        // than the piece that stays at home.
        let render = |text: &str, frames: usize| {
            let mut engine = AmbientEngine::with_piece(config, Piece::parse(text).unwrap());
            let mut out = vec![0.0; 36 * RATE as usize * 2];
            for block in out.chunks_mut(frames * 2) {
                engine.render(block);
            }
            out
        };
        let moved = render(TWO_KEYS, 512);
        assert_eq!(moved, render(TWO_KEYS, 61));
        let stays = TWO_KEYS.replace("key f# major", "");
        assert_ne!(moved, render(&stays, 512));
        // A key that is the piece's own changes nothing at all.
        let said = TWO_KEYS.replace("key f# major", "key c major");
        assert_eq!(render(&said, 512), render(&stays, 512));
    }

    #[test]
    fn a_part_played_by_the_pad_follows_a_section_into_its_key() {
        // The same loops handed to the pad of the written pieces: the
        // notes are the loops', so they are in the key of the section.
        let text = TWO_KEYS.replace("loops 4", "loops 4\n instrument polysynth");
        let config = AmbientConfig {
            seed: 4,
            sample_rate: RATE,
            density: 1.0,
            ..AmbientConfig::default()
        };
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(&text).unwrap());
        let mut second = vec![0.0; RATE as usize * 2];
        for _ in 0..24 {
            engine.render(&mut second);
        }
        assert_eq!(engine.conductor.root(), 6);
        let mut allowed = engine.conductor.allowed(Notes::Consonant);
        allowed.extend(engine.conductor.allowed(Notes::Colour));
        assert!(
            engine
                .played
                .iter()
                .all(|note| allowed.contains(&note.rem_euclid(12))),
            "{:?}",
            engine.played
        );
        // And the pad is heard playing them.
        assert!(second.iter().any(|sample| sample.abs() > 1e-4));
    }

    #[test]
    fn a_section_is_entered_in_the_mood_it_names() {
        let text = TWO_KEYS
            .replace(
                "key f# major",
                "atmosphere cave\n intensity 0.9\n density: 0.2 > 0.8",
            )
            .replace("[home]", "[home]\n density 0.3");
        let config = AmbientConfig {
            seed: 4,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let mut engine = AmbientEngine::with_piece(config, Piece::parse(&text).unwrap());
        let mut second = vec![0.0; RATE as usize * 2];
        engine.render(&mut second);
        assert_eq!(engine.conductor.density(), 0.3);
        let neutral = engine.shading_target;
        // What is asked while a section plays stands until the next.
        engine.set_density(0.6);
        engine.render(&mut second);
        assert_eq!(engine.conductor.density(), 0.6);
        // A second into the other section: the cave, and a density that
        // has only begun to rise.
        for _ in 0..15 {
            engine.render(&mut second);
        }
        let (brightness, _, space) = Atmosphere::CAVE.shading();
        assert_eq!(engine.shading_target, [brightness, space]);
        assert_ne!(engine.shading_target, neutral);
        assert!((0.2..0.3).contains(&engine.conductor.density()));
        for _ in 0..14 {
            engine.render(&mut second);
        }
        assert!(engine.conductor.density() > 0.7);
        // The first section says its density again, and no atmosphere:
        // the cave stays.
        for _ in 0..2 {
            engine.render(&mut second);
        }
        assert_eq!(engine.conductor.density(), 0.3);
        assert_eq!(engine.shading_target, [brightness, space]);
    }

    /// How loud one sound of a piece is in each section it plays, played
    /// through once at `rate`, and when it clicks: what the `check`
    /// example measures of a line.
    fn alone(piece: &Piece, sound: &str, rate: u32) -> (Vec<f64>, Vec<f64>) {
        let config = AmbientConfig {
            sample_rate: rate,
            ..AmbientConfig::default()
        };
        let passages = piece.played(1, config.seed);
        let lasts = passages
            .last()
            .map_or(0.0, |last| last.starts + last.seconds);
        let mut engine = AmbientEngine::with_piece(config, piece.clone());
        engine.set_heard(Heard::only(Some(piece), &[sound]).expect("a sound of the piece"));
        let mut meter = crate::finish::Meter::new(f64::from(rate));
        let mut clicks = crate::levels::Clicks::new(f64::from(rate));
        let mut block = [0.0f32; 1024];
        for _ in 0..(lasts * f64::from(rate)) as usize / 512 {
            engine.render(&mut block);
            meter.hear(&block);
            clicks.hear(&block);
        }
        let levels = passages
            .iter()
            .map(|passage| meter.between(passage.starts, passage.starts + passage.seconds))
            .collect();
        (levels, clicks.found().to_vec())
    }

    #[test]
    fn a_melody_that_falls_and_a_line_that_is_not_heard_are_found_section_by_section() {
        use crate::levels::{falls, under};
        // A refrain and a verse of eight seconds each, the same notes in
        // both. The verse turns the lead down, and the second lead is
        // written far under the rest all along.
        let piece = Piece::parse(
            "format 1
             tempo 120
             [sound lead2]
             level 0.02
             [refrain]
             bars 4
             lead: a4:8 c5:8 e5:8 d5:8 c5:8 a4:8 e5:8 a4:8
             lead2: e4:16 d4:16 c4:16 e4:16
             bass: a2:16 f2:16 c2:16 e2:16
             [verse]
             bars 4
             lead.level: 0.4 > 0.4
             lead: a4:8 c5:8 e5:8 d5:8 c5:8 a4:8 e5:8 a4:8
             bass: a2:16 f2:16 c2:16 e2:16",
        )
        .unwrap();
        let played = piece.played(1, 1);
        assert_eq!(played.len(), 2);
        let lines = ["lead", "lead2", "bass"];
        let heard: Vec<Vec<f64>> = lines
            .iter()
            .map(|line| alone(&piece, line, RATE).0)
            .collect();
        // A line plays in a section when it starts something there.
        let levels = |line: usize| -> Vec<Option<f64>> {
            (0..played.len())
                .map(|at| {
                    played[at]
                        .plays
                        .contains(&lines[line])
                        .then_some(heard[line][at])
                })
                .collect()
        };
        // The lead falls by some eight decibels into the verse, which
        // is what turning it down to 0.4 does; the bass stays, but for
        // the piece fading in under the refrain.
        let lead = falls(&levels(0))[0].expect("the lead plays in both");
        assert!((6.0..10.0).contains(&lead), "{lead}");
        let bass = falls(&levels(2))[0].expect("the bass plays in both");
        assert!(bass.abs() < 2.0, "{bass}");
        // The second lead rests in the verse: it does not fall into it.
        assert_eq!(falls(&levels(1)), [None]);
        // And in the refrain it is far under the loudest line, where
        // the lead and the bass are within reach of each other.
        let refrain: Vec<Option<f64>> = (0..lines.len()).map(|line| levels(line)[0]).collect();
        let found = under(&refrain);
        let (by, loudest) = found[1].expect("the second lead plays");
        assert!(by > 25.0 && loudest != 1, "{found:?}");
        assert!(
            found[0].unwrap().0 < 12.0 && found[2].unwrap().0 < 12.0,
            "{found:?}"
        );
    }

    #[test]
    fn a_line_sung_over_its_own_notes_is_heard_alone_without_a_click() {
        // A lead of three sawtooths on a vowel, its notes joined: each
        // starts while the one before still rings in the mouth. A level
        // laid at once over what rings there is a click at every note,
        // which is what the tool that listens for them would say.
        let piece = Piece::parse(
            "format 1
             tempo 88
             [sound lead]
             wave saw
             voices 3
             detune 5
             vowel o
             attack 0.06
             release 0.5
             [a]
             bars 4
             lead: e5:6 c#5:2 f#5:3 e5:3 c#5:2 c#5:6 e5:6 c#5:2 f#5:3 e5:3 c#5:2 c#5:6 e5:10 c#5:10",
        )
        .unwrap();
        // At the rate a piece is rendered at: a step from one sample to
        // the next is what it is at that rate.
        let (levels, clicks) = alone(&piece, "lead", 48_000);
        assert!(levels[0] > -40.0, "{levels:?}");
        assert!(clicks.is_empty(), "{clicks:?}");
    }
}
