//! The band: the instruments of the lofi style.
//!
//! The groove says what is played; this module makes the sound of it. The
//! keys are a recorded Rhodes electric piano and the drums a recorded kit,
//! played back by the sampler. For the three synthesised reading places,
//! the same groove plays on modelled tines and a rhythm box. The bass is
//! always synthesised. On top sits what gives the style its name: everything
//! passes through a worn tape — the pitch wobbles a little, the top end is
//! rolled off — and a record crackles underneath. That wear is made by
//! the `wear` module; the band says what goes on the tape and where the
//! record is heard from.
//!
//! The recordings are listed, with their licences, in
//! `assets/lofi/README.md`.

use crate::dsp::{Tone, Widen};
use crate::groove::{Drum, Event, Tape};
use crate::machines::Box1;
use crate::piano::{Piano, Table};
use crate::rng::Rng;
use crate::sample::{Hit, Sample, Sampler};
use crate::spatial::Pair;
use crate::tuning::Tuning;
use crate::wear::Wear;
use crate::DrumKit;
use std::f32::consts::TAU;
use std::sync::Arc;

/// The Rhodes notes that were recorded, by MIDI note, each played softly
/// and played firmly: a tine struck harder is not only louder, it barks.
/// Any other note is the nearest of these read faster or slower, never by
/// more than three semitones.
const RHODES: [(i32, &[u8], &[u8]); 9] = [
    (
        45,
        include_bytes!("../assets/lofi/rhodes_045_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_045_medium.wav"),
    ),
    (
        50,
        include_bytes!("../assets/lofi/rhodes_050_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_050_medium.wav"),
    ),
    (
        55,
        include_bytes!("../assets/lofi/rhodes_055_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_055_medium.wav"),
    ),
    (
        59,
        include_bytes!("../assets/lofi/rhodes_059_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_059_medium.wav"),
    ),
    (
        65,
        include_bytes!("../assets/lofi/rhodes_065_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_065_medium.wav"),
    ),
    (
        71,
        include_bytes!("../assets/lofi/rhodes_071_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_071_medium.wav"),
    ),
    (
        76,
        include_bytes!("../assets/lofi/rhodes_076_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_076_medium.wav"),
    ),
    (
        81,
        include_bytes!("../assets/lofi/rhodes_081_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_081_medium.wav"),
    ),
    (
        86,
        include_bytes!("../assets/lofi/rhodes_086_soft.wav"),
        include_bytes!("../assets/lofi/rhodes_086_medium.wav"),
    ),
];

/// A key struck at least this hard is played from the firm recording.
const FIRM_KEY: f32 = 0.27;

/// One drum recorded at three strengths, twice each. A drummer never hits
/// the same way twice; playing one recording over and over is what makes
/// a programmed beat sound like a machine.
type Takes = [[&'static [u8]; 2]; 3];

const KICK: Takes = [
    [
        include_bytes!("../assets/lofi/kick_1a.wav"),
        include_bytes!("../assets/lofi/kick_1b.wav"),
    ],
    [
        include_bytes!("../assets/lofi/kick_2a.wav"),
        include_bytes!("../assets/lofi/kick_2b.wav"),
    ],
    [
        include_bytes!("../assets/lofi/kick_3a.wav"),
        include_bytes!("../assets/lofi/kick_3b.wav"),
    ],
];
const SNARE: Takes = [
    [
        include_bytes!("../assets/lofi/snare_1a.wav"),
        include_bytes!("../assets/lofi/snare_1b.wav"),
    ],
    [
        include_bytes!("../assets/lofi/snare_2a.wav"),
        include_bytes!("../assets/lofi/snare_2b.wav"),
    ],
    [
        include_bytes!("../assets/lofi/snare_3a.wav"),
        include_bytes!("../assets/lofi/snare_3b.wav"),
    ],
];
const HAT: Takes = [
    [
        include_bytes!("../assets/lofi/hat_1a.wav"),
        include_bytes!("../assets/lofi/hat_1b.wav"),
    ],
    [
        include_bytes!("../assets/lofi/hat_2a.wav"),
        include_bytes!("../assets/lofi/hat_2b.wav"),
    ],
    [
        include_bytes!("../assets/lofi/hat_3a.wav"),
        include_bytes!("../assets/lofi/hat_3b.wav"),
    ],
];
const PEDAL: [&[u8]; 2] = [
    include_bytes!("../assets/lofi/pedal_a.wav"),
    include_bytes!("../assets/lofi/pedal_b.wav"),
];

/// How a drum is played: where its recordings start in the bank, the two
/// strengths at which the next harder recording takes over, where it sits
/// from left (`-1`) to right (`1`), and how loud it is against the others.
struct Seat {
    first: usize,
    harder: [f32; 2],
    pan: f32,
    level: f32,
}

/// Where the recordings of a drum are, and how it is played: `None` for a
/// drum the kit has no recording of, the clap, the open hat and the
/// cymbal, which are a rhythm box's own.
fn seat(drum: Drum) -> Option<Seat> {
    Some(match drum {
        Drum::Kick => Seat {
            first: 0,
            harder: [0.62, 0.76],
            pan: 0.0,
            level: 0.85,
        },
        // Below the first strength is the ghost note.
        Drum::Snare => Seat {
            first: 6,
            harder: [0.2, 0.42],
            pan: 0.1,
            level: 0.6,
        },
        Drum::Hat => Seat {
            first: 12,
            harder: [0.08, 0.135],
            pan: -0.3,
            level: 2.4,
        },
        // The pedal was recorded at one strength only.
        Drum::HatPedal => Seat {
            first: 18,
            harder: [f32::INFINITY; 2],
            pan: -0.3,
            level: 1.9,
        },
        Drum::Clap | Drum::Open | Drum::Crash => return None,
    })
}

/// The kit's recordings, in the order the seats count them.
fn kit() -> Vec<&'static [u8]> {
    [KICK, SNARE, HAT]
        .into_iter()
        .flatten()
        .flatten()
        .chain(PEDAL)
        .collect()
}

// Levels, set by measurement rather than by ear: together they put a full
// band near the level of the ambient style.
const KEYS_LEVEL: f32 = 0.85;
pub(crate) const DRUMS_LEVEL: f32 = 0.8;
const BASS_LEVEL: f32 = 0.6;

/// How much of the keys and of the drums reaches the reverberation.
const KEYS_SEND: f32 = 0.35;
pub(crate) const DRUMS_SEND: f32 = 0.08;

/// The chorus an electric piano is played through: each side is joined by
/// a copy of itself on a delay that drifts, the two sides a quarter turn
/// apart, so that the sound is doubled and moves between them.
struct Chorus {
    lines: [Box<[f32]>; 2],
    write: usize,
    turn: f32,
    sample_rate: f32,
}

impl Chorus {
    /// The delay each copy drifts around, how far it drifts, in seconds,
    /// and how many times a second.
    const DELAY: f32 = 0.009;
    const DEPTH: f32 = 0.0025;
    const RATE: f32 = 0.7;

    fn new(sample_rate: f32) -> Self {
        let size = ((Self::DELAY + Self::DEPTH) * sample_rate) as usize + 4;
        Self {
            lines: [0, 1].map(|_| vec![0.0; size].into_boxed_slice()),
            write: 0,
            turn: 0.0,
            sample_rate,
        }
    }

    /// One frame. `amount`, from `0` to `1`, is how much of the copies is
    /// heard beside the sound itself.
    fn tick(&mut self, input: (f32, f32), amount: f32) -> (f32, f32) {
        let size = self.lines[0].len();
        self.turn = (self.turn + Self::RATE / self.sample_rate).fract();
        let mut out = [input.0, input.1];
        for (side, dry) in [input.0, input.1].into_iter().enumerate() {
            let line = &mut self.lines[side];
            line[self.write] = dry;
            let swing = ((self.turn + 0.25 * side as f32) * TAU).sin();
            let back = (Self::DELAY + Self::DEPTH * swing) * self.sample_rate;
            let whole = back as usize;
            let between = back - whole as f32;
            let at = |frames: usize| line[(self.write + size - frames) % size];
            let copy = at(whole) + (at(whole + 1) - at(whole)) * between;
            // Two voices are louder than one: what is added is partly
            // taken back, so that a chorus is not a way to be louder.
            out[side] = (dry + 0.7 * amount * copy) / (1.0 + 0.3 * amount);
        }
        self.write = (self.write + 1) % size;
        (out[0], out[1])
    }
}

/// A plain synthesised bass: a sine with a little of its octave, a quick
/// rise and a slow fall.
pub(crate) struct Bass {
    tuning: Tuning,
    sample_rate: f64,
    phase: f64,
    step: f64,
    level: f32,
    /// The level the note is rising to, and how fast it then falls.
    peak: f32,
    rise: f32,
    fall: f32,
    hold: u32,
    low: f32,
    low_cut: f32,
    /// A note waiting for its moment: frames to wait, then its values.
    next: Option<(u32, f64, f32, f64)>,
}

impl Bass {
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self {
            tuning: Tuning::EQUAL,
            sample_rate,
            phase: 0.0,
            step: 0.0,
            level: 0.0,
            peak: 0.0,
            rise: (1.0 - (-1.0 / (0.012 * sample_rate)).exp()) as f32,
            fall: 1.0,
            hold: 0,
            low: 0.0,
            low_cut: (1.0 - (-std::f64::consts::TAU * 380.0 / sample_rate).exp()) as f32,
            next: None,
        }
    }

    pub(crate) fn play(&mut self, note: i32, velocity: f32, seconds: f64, late: f64) {
        let hz = 440.0 * 2f64.powf(f64::from(note - 69) / 12.0) * f64::from(self.tuning.bend(note));
        self.next = Some(((late * self.sample_rate) as u32, hz, velocity, seconds));
    }

    pub(crate) fn tick(&mut self) -> f32 {
        if let Some((wait, hz, velocity, seconds)) = self.next {
            if wait == 0 {
                self.step = hz / self.sample_rate;
                self.peak = velocity;
                self.hold = (seconds * self.sample_rate) as u32;
                // Down to a quarter by the end of the note.
                self.fall = 0.25f64.powf(1.0 / (seconds.max(0.05) * self.sample_rate)) as f32;
                self.next = None;
            } else {
                self.next = Some((wait - 1, hz, velocity, seconds));
            }
        }
        if self.hold > 0 {
            self.hold -= 1;
            self.level += (self.peak - self.level) * self.rise;
            self.peak *= self.fall;
        } else {
            // Let go: gone in a tenth of a second.
            self.level -= self.level * self.rise * 0.2;
            if self.level < 1e-5 {
                self.level = 0.0;
                self.low = 0.0;
                return 0.0;
            }
        }
        let angle = self.phase as f32 * TAU;
        let tone = angle.sin() + 0.35 * (2.0 * angle).sin() + 0.12 * (3.0 * angle).sin();
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        self.low += self.low_cut * (tone * self.level - self.low);
        self.low
    }
}

/// What the band adds to one frame.
/// How wide the band's stereo mix is made for loudspeakers; see the
/// machines'. Less is asked and less allowed: a small band recorded to
/// tape is a narrow sound, and that is part of what it is.
const STEREO_BREADTH: (f32, f32) = (-8.0, 1.4);

/// Where the band is heard from on headphones: the players in front, as
/// from two loudspeakers, and the record's crackle beside the ears.
///
/// The players are placed as the stereo mix they make, not one by one. A
/// written piece's machines are each one sound, and each has a place of
/// its own; the piano here is already a mix, every note set somewhere
/// between left and right. Its two sides placed apart were tried: a note
/// in the middle then reaches each ear twice, and the band measured 4 dB
/// down around 2 kHz and narrower than before. A pair leaves the middle
/// as it is.
struct Stage {
    players: Pair,
    record: Pair,
}

pub(crate) struct BandFrame {
    /// Straight to the listener.
    pub direct: (f32, f32),
    /// Into the reverberation.
    pub send: (f32, f32),
}

/// The recorded drum kit on its own, for whoever has drums to play: the
/// lofi band, and a written piece that asks for it.
pub(crate) struct Kit {
    drums: Sampler,
    /// Which of a drum's two takes was played last, per drum.
    last_take: [usize; 4],
}

impl Kit {
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self {
            drums: Sampler::new(decode(kit()), sample_rate),
            last_take: [0; 4],
        }
    }

    /// Plays one hit. `velocity` picks the recording as well as the
    /// loudness: a drum hit harder is another sound, not the same louder.
    pub(crate) fn play(&mut self, drum: Drum, velocity: f32, late: f64, level: f32) {
        let Some(seat) = seat(drum) else {
            return;
        };
        let strength = seat.harder.iter().filter(|at| velocity >= **at).count();
        // Never the same take twice running.
        let take = &mut self.last_take[drum as usize];
        *take = 1 - *take;
        self.drums.play(&Hit {
            sample: seat.first + 2 * strength + *take,
            speed: 1.0,
            gain: level * seat.level * velocity,
            pan: seat.pan,
            late,
            hold: 4.0,
            release: 0.05,
            from: 0.0,
            rise: 0.0,
            backwards: false,
        });
    }

    pub(crate) fn tick(&mut self, drift: f64) -> (f32, f32) {
        self.drums.tick(drift)
    }

    fn advance(&mut self, drift: f64) {
        self.drums.advance(drift);
    }
}

/// The recorded electric piano on its own, for whoever has notes for it:
/// the lofi band, and a generated part that asks for it.
pub(crate) struct Keys {
    keys: Sampler,
    tuning: Tuning,
}

impl Keys {
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self {
            keys: Sampler::new(
                decode(RHODES.into_iter().flat_map(|(_, soft, firm)| [soft, firm])),
                sample_rate,
            ),
            tuning: Tuning::EQUAL,
        }
    }

    /// Puts the piano in the piece's tuning: a recording is played a
    /// little faster or slower than its note on the keyboard asks.
    pub(crate) fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    /// Another piano of the same recordings, with notes of its own.
    pub(crate) fn another(&self) -> Self {
        Self {
            keys: self.keys.another(),
            tuning: self.tuning,
        }
    }

    /// Plays one note. `velocity` picks the recording as well as the
    /// loudness: a tine struck harder barks. `release` is the seconds the
    /// note takes to die away once let go.
    pub(crate) fn play(
        &mut self,
        note: i32,
        velocity: f32,
        seconds: f64,
        late: f64,
        release: f64,
        level: f32,
    ) {
        let (index, recorded) = RHODES
            .iter()
            .enumerate()
            .map(|(index, (recorded, _, _))| (index, *recorded))
            .min_by_key(|(_, recorded)| (recorded - note).abs())
            .expect("the Rhodes has recorded notes");
        self.keys.play(&Hit {
            sample: 2 * index + usize::from(velocity >= FIRM_KEY),
            speed: 2f64.powf(f64::from(note - recorded) / 12.0) * f64::from(self.tuning.bend(note)),
            gain: level * velocity,
            // Low notes to the left, high to the right, as from
            // the player's seat.
            pan: ((note - 64) as f32 / 30.0).clamp(-0.5, 0.5),
            late,
            hold: seconds,
            release,
            from: 0.0,
            rise: 0.0,
            backwards: false,
        });
    }

    pub(crate) fn tick(&mut self, drift: f64) -> (f32, f32) {
        self.keys.tick(drift)
    }

    fn advance(&mut self, drift: f64) {
        self.keys.advance(drift);
    }
}

/// How hard the engine's piano is struck for a note of the band, as a
/// keyboard counts it, from 1 to 127: the first number for a note of no
/// strength, and the second what a strength of 1 adds to it. The groove
/// counts a note's strength as the recorded piano's gain, and a piano
/// grows louder with the strike much faster than a gain does: struck in
/// proportion, the firm chords of « Attic » stood 8.5 dB above the piece
/// where they stand 5.4 on the recorded piano. So the strike is kept to
/// the middle of the keyboard's range. Set by measure, not by ear.
const GRAND_STRIKE: (f32, f32) = (44.0, 64.0);
/// The engine's piano beside the recorded one it takes the place of.
/// Set by measure on the keys of « Attic » played alone, so that over
/// three seeds the two are as loud in that section; not by ear.
const GRAND_LEVEL: f32 = 2.6;
/// How many notes of the piano may wait for their time at once. A note
/// of the band is late by a share of a step at most, so only the notes
/// of one chord ever wait together.
const WAITING: usize = 16;

/// A note of the piano that is not due yet.
#[derive(Clone, Copy)]
struct Late {
    /// Frames left before it is struck; `0` is an empty place.
    frames: u32,
    note: i32,
    velocity: f32,
    hold: f64,
}

/// The engine's own piano in the recorded one's place, for a groove that
/// asks for it. It is given the same notes. It is not read at the tape's
/// speed, having no recording to read, so the tape's wobble does not
/// reach it; the rest of the tape does, and the chorus. It stays in
/// equal temperament, as its table was measured.
struct Grand {
    piano: Box<Piano>,
    waiting: [Late; WAITING],
}

impl Grand {
    fn new(table: Arc<Table>, sample_rate: f64) -> Self {
        Self {
            piano: Box::new(Piano::new(table, sample_rate)),
            waiting: [Late {
                frames: 0,
                note: 0,
                velocity: 0.0,
                hold: 0.0,
            }; WAITING],
        }
    }

    /// Strikes a note `late` seconds from now. The piano has no clock of
    /// its own to wait by, so the note waits here.
    fn play(&mut self, note: i32, velocity: f32, hold: f64, late: f64, sample_rate: f32) {
        let velocity = (GRAND_STRIKE.0 + GRAND_STRIKE.1 * velocity).clamp(1.0, 127.0);
        let frames = (late.max(0.0) * f64::from(sample_rate)) as u32;
        let place = self.waiting.iter_mut().find(|late| late.frames == 0);
        match (frames, place) {
            // Due now, or no place left to wait in: struck at once.
            (0, _) | (_, None) => self.piano.play(note, velocity, hold),
            (frames, Some(place)) => {
                *place = Late {
                    frames,
                    note,
                    velocity,
                    hold,
                }
            }
        }
    }

    fn tick(&mut self) -> (f32, f32) {
        for late in self.waiting.iter_mut().filter(|late| late.frames > 0) {
            late.frames -= 1;
            if late.frames == 0 {
                self.piano.play(late.note, late.velocity, late.hold);
            }
        }
        let (left, right) = self.piano.tick();
        (GRAND_LEVEL * left, GRAND_LEVEL * right)
    }
}

#[derive(Default)]
struct Tine {
    tone: Tone,
    delay: u32,
    hold: u32,
    age: u32,
    level: f32,
    pan: f32,
}

/// The same groove events played without a sample bank. A fixed number of
/// tines is enough for the keys of several chords to ring over one another.
pub(crate) struct ReadingBand {
    keys: [Tine; 12],
    drums: [Box1; Drum::COUNT],
    active_keys: u16,
    active_drums: u8,
    rate: f32,
}

impl ReadingBand {
    pub(crate) fn new(mut rng: Rng, rate: f32) -> Self {
        Self {
            keys: Default::default(),
            drums: Drum::NAMED.map(|(_, drum)| Box1::new(drum, &mut rng, rate)),
            active_keys: 0,
            active_drums: 0,
            rate,
        }
    }

    pub(crate) fn play(&mut self, event: &Event) {
        match *event {
            Event::Key {
                note,
                velocity,
                seconds,
                late,
            } => {
                let index = self
                    .keys
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| a.level.total_cmp(&b.level))
                    .map(|(index, _)| index)
                    .unwrap();
                self.active_keys |= 1 << index;
                let hz = 440.0 * 2.0_f32.powf((note - 69) as f32 / 12.0);
                self.keys[index] = Tine {
                    tone: Tone::new(hz / self.rate),
                    delay: (late.max(0.0) * f64::from(self.rate)) as u32,
                    hold: (seconds * f64::from(self.rate)) as u32,
                    age: 0,
                    level: 0.53 * velocity,
                    pan: ((note - 64) as f32 / 30.0).clamp(-0.5, 0.5),
                };
            }
            Event::Drum {
                drum,
                velocity,
                late,
            } => {
                let gain = match drum {
                    Drum::Kick => 0.60,
                    Drum::Snare => 0.36,
                    _ => 0.26,
                };
                let index = drum.place();
                self.drums[index].play(gain * velocity, late, DrumKit::Dry);
                self.active_drums |= 1 << index;
            }
            Event::Bass { .. } => (),
        }
    }

    fn tick<const AUDIBLE: bool>(&mut self) -> ((f32, f32), (f32, f32)) {
        let mut keys = (0.0, 0.0);
        let mut active = self.active_keys;
        while active != 0 {
            let index = active.trailing_zeros() as usize;
            active &= active - 1;
            let key = &mut self.keys[index];
            if key.level < 0.00001 {
                self.active_keys &= !(1 << index);
                continue;
            }
            if key.delay != 0 {
                key.delay -= 1;
                continue;
            }
            if AUDIBLE {
                let attack = (key.age as f32 * (330.0 / self.rate)).min(1.0);
                let fundamental = key.tone.tick();
                let tine = fundamental * (1.34 - 0.45 * fundamental * fundamental);
                let sample = attack * sample_envelope(key, self.rate) * tine;
                keys.0 += sample * (1.0 - key.pan);
                keys.1 += sample * (1.0 + key.pan);
            } else {
                key.tone.advance();
                sample_envelope(key, self.rate);
            }
        }
        let mut drums = (0.0, 0.0);
        let mut active = self.active_drums;
        while active != 0 {
            let index = active.trailing_zeros() as usize;
            active &= active - 1;
            let drum = &mut self.drums[index];
            // Its noise, pitch and filter still need to reach the same tail
            // if a place change makes this strike audible mid-decay.
            let sample = drum.tick();
            if !drum.active() {
                self.active_drums &= !(1 << index);
            }
            if AUDIBLE {
                let pan = [0.0, 0.10, -0.26, 0.08, -0.18, 0.27][index];
                drums.0 += sample * (1.0 - pan);
                drums.1 += sample * (1.0 + pan);
            }
        }
        (keys, drums)
    }
}

fn sample_envelope(key: &mut Tine, rate: f32) -> f32 {
    let fall = if key.age < key.hold { 2.6 } else { 23.0 };
    key.age += 1;
    key.level *= 1.0 - fall / rate;
    key.level
}

pub(crate) struct Band {
    sample_rate: f32,
    keys: Keys,
    /// The engine's piano, when the groove plays its keys on it.
    grand: Option<Grand>,
    kit: Kit,
    bass: Bass,
    /// The tape the band is recorded on and the record it is pressed on,
    /// as worn as the groove says.
    wear: Wear,
    /// The piano's chorus, and how much of it the groove asks for.
    chorus: Chorus,
    keys_chorus: f32,
    /// Where the band is heard from, when the piece is for headphones.
    stage: Option<Stage>,
    /// What makes its stereo mix wider, when it is for loudspeakers.
    widen: Widen,
    /// As the machines' `widen_led`.
    pub(crate) widen_led: Option<f32>,
    /// How much of the tape's hiss and the record's crackle this band
    /// gives: all of it, or none for a band that plays one track of a
    /// piece whose surface another track holds.
    pub(crate) surface: f32,
}

/// Decodes embedded recordings. They are part of the crate, so one that
/// does not decode is a build mistake, caught by this module's tests.
fn decode(files: impl IntoIterator<Item = &'static [u8]>) -> Vec<Sample> {
    files
        .into_iter()
        .map(|bytes| Sample::from_wav(bytes).expect("an embedded sample is a valid WAV file"))
        .collect()
}

impl Band {
    /// Puts the piano and the bass in the piece's tuning.
    pub(crate) fn set_tuning(&mut self, tuning: Tuning) {
        self.keys.set_tuning(tuning);
        self.bass.tuning = tuning;
    }

    /// `piano` is the table of the engine's piano, for a groove whose
    /// keys are played on it; without one they are the recorded electric
    /// piano's.
    pub(crate) fn new(rng: Rng, sample_rate: f64, tape: Tape, piano: Option<Arc<Table>>) -> Self {
        let rate = sample_rate as f32;
        Self {
            grand: piano.map(|table| Grand::new(table, sample_rate)),
            wear: Wear::new(rng, rate, tape),
            chorus: Chorus::new(rate),
            keys_chorus: tape.chorus,
            sample_rate: rate,
            keys: Keys::new(sample_rate),
            kit: Kit::new(sample_rate),
            bass: Bass::new(sample_rate),
            stage: None,
            widen: Widen::new(STEREO_BREADTH.0, STEREO_BREADTH.1, rate),
            widen_led: None,
            surface: 1.0,
        }
    }

    /// Places the band around the listener, for headphones. Without this
    /// it plays in plain stereo, which is what loudspeakers want.
    pub(crate) fn for_headphones(&mut self) {
        let rate = f64::from(self.sample_rate);
        self.stage = Some(Stage {
            players: Pair::new(35.0, rate),
            record: Pair::new(90.0, rate),
        });
    }

    /// Hands one event of the groove to the instrument it is for.
    pub(crate) fn play(&mut self, event: &Event) {
        match *event {
            Event::Key {
                note,
                velocity,
                seconds,
                late,
            } => match &mut self.grand {
                Some(grand) => grand.play(note, velocity, seconds, late, self.sample_rate),
                None => self
                    .keys
                    .play(note, velocity, seconds, late, 0.4, KEYS_LEVEL),
            },
            Event::Bass {
                note,
                velocity,
                seconds,
                late,
            } => self.bass.play(note, velocity, seconds, late),
            Event::Drum {
                drum,
                velocity,
                late,
            } => self.kit.play(drum, velocity, late, DRUMS_LEVEL),
        }
    }

    /// Moves the tape and the record forward by `dt` seconds.
    pub(crate) fn control(&mut self, dt: f64) {
        self.wear.control(dt);
        // The piano is rendered a control block at a time.
        if let Some(grand) = &mut self.grand {
            grand.piano.control();
        }
    }

    /// One frame of the band. `heard` is how much of the piano, of the
    /// bass and of the drums is let through, each turned down before the
    /// tape and its share of the reverberation, so that a player heard
    /// alone is on a tape of its own. All at one, nothing is touched.
    /// How much the band's sum is widened at this frame.
    pub(crate) fn widened(&self) -> f32 {
        self.widen.more()
    }

    /// What the tape made of each side at this frame, as a ratio.
    pub(crate) fn taped(&self) -> [f32; 2] {
        self.wear.shape()
    }

    /// Has this band take the widening and the tape of the band that
    /// plays every player, of which it plays one.
    pub(crate) fn follow(&mut self, widened: f32, taped: [f32; 2]) {
        self.widen_led = Some(widened);
        self.wear.led = Some(taped);
    }

    #[cfg(test)]
    pub(crate) fn tick(&mut self, heard: [f32; 3]) -> BandFrame {
        self.tick_reading(heard, None)
    }

    pub(crate) fn tick_reading(
        &mut self,
        heard: [f32; 3],
        reading: Option<(&mut ReadingBand, f32)>,
    ) -> BandFrame {
        // The recordings are read at the tape's speed, which wobbles.
        let drift = self.wear.drift();
        let sampled = reading.as_ref().is_none_or(|(_, gain)| *gain < 1.0);
        let (mut keys, mut drums) = if sampled {
            let keys = match &mut self.grand {
                Some(grand) => grand.tick(),
                None => self.keys.tick(drift),
            };
            (keys, self.kit.tick(drift))
        } else {
            self.keys.advance(drift);
            self.kit.advance(drift);
            ((0.0, 0.0), (0.0, 0.0))
        };
        if let Some((players, gain)) = reading {
            if gain > 0.0 {
                let (tines, box_drums) = players.tick::<true>();
                if sampled {
                    let blend = |old: (f32, f32), new: (f32, f32)| {
                        (
                            old.0 * (1.0 - gain) + new.0 * gain,
                            old.1 * (1.0 - gain) + new.1 * gain,
                        )
                    };
                    keys = blend(keys, tines);
                    drums = blend(drums, box_drums);
                } else {
                    keys = tines;
                    drums = box_drums;
                }
            } else {
                players.tick::<false>();
            }
        }
        if self.keys_chorus > 0.0 {
            keys = self.chorus.tick(keys, self.keys_chorus);
        }
        let [heard_keys, heard_bass, heard_drums] = heard;
        let keys = (heard_keys * keys.0, heard_keys * keys.1);
        let drums = (heard_drums * drums.0, heard_drums * drums.1);
        let bass = heard_bass * (BASS_LEVEL * self.bass.tick());
        // The tape's hiss and the record's crackle are nobody's: they
        // stay as long as one player is heard, and go with the last.
        let anyone = self.surface * heard_keys.max(heard_bass).max(heard_drums);

        // The piano and the drums go on the tape. The bass stays off it:
        // a deep note is the loudest thing in the band, and squeezed with
        // the rest it is what gives way first: it was heard to break up.
        let worn = self.wear.tick([keys.0 + drums.0, keys.1 + drums.1]);
        let surface = [anyone * worn.surface[0], anyone * worn.surface[1]];
        let mut direct = [0.0f32; 2];
        let mut players = [0.0f32; 2];
        for side in 0..2 {
            let music = worn.music[side] + bass;
            direct[side] = music + surface[side];
            players[side] = music;
        }
        match &mut self.stage {
            Some(stage) => {
                let music = stage.players.tick(players[0], players[1]);
                let record = stage.record.tick(surface[0], surface[1]);
                direct = [music.0 + record.0, music.1 + record.1];
            }
            // For loudspeakers: the plain mix, widened if it is narrow.
            None => {
                let wide = match self.widen_led {
                    None => self.widen.tick(direct[0], direct[1]),
                    Some(more) => self.widen.led(direct[0], direct[1], more),
                };
                direct = [wide.0, wide.1];
            }
        }
        BandFrame {
            direct: (direct[0], direct[1]),
            send: (
                KEYS_SEND * keys.0 + DRUMS_SEND * drums.0,
                KEYS_SEND * keys.1 + DRUMS_SEND * drums.1,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// The tape as it was before it could be set: a slight wobble, a dull
    /// top, a crackle, and nothing else.
    const AS_BEFORE: Tape = Tape {
        wow: 1.0,
        saturation: 0.0,
        hiss: 0.0,
        crackle: 1.0,
        tone: 7_000.0,
        chorus: 0.0,
    };

    #[test]
    fn a_worn_tape_hisses_before_a_note_is_played_and_a_clean_one_does_not() {
        // A tape that is not driven is not in the way at all.
        let mut clean = Band::new(Rng::new(3), RATE, AS_BEFORE, None);
        let mut worn = Band::new(
            Rng::new(3),
            RATE,
            Tape {
                saturation: 0.5,
                hiss: 0.5,
                chorus: 0.5,
                ..AS_BEFORE
            },
            None,
        );
        // Before a note is played, a worn tape already hisses.
        let (mut quiet, mut hiss) = (0.0f32, 0.0f32);
        for _ in 0..4_800 {
            quiet += clean.tick([1.0; 3]).direct.0.abs();
            hiss += worn.tick([1.0; 3]).direct.0.abs();
        }
        assert_eq!(quiet, 0.0);
        assert!(hiss > 0.0 && hiss / 4_800.0 < 0.01, "{hiss}");
    }

    #[test]
    fn a_chorus_doubles_the_sound_and_moves_it_between_the_sides() {
        let mut chorus = Chorus::new(RATE as f32);
        let tone = |frame: usize| (frame as f32 * TAU * 440.0 / RATE as f32).sin();
        // None of it, and the sound passes as it is.
        for frame in 0..100 {
            let dry = tone(frame);
            assert_eq!(chorus.tick((dry, dry), 0.0), (dry, dry));
        }
        // With it, the two sides, fed the same, no longer are the same,
        // and neither is louder than what went in by much.
        let (mut apart, mut peak) = (0.0f32, 0.0f32);
        for frame in 0..96_000 {
            let dry = tone(frame);
            let (left, right) = chorus.tick((dry, dry), 1.0);
            apart += (left - right).abs();
            peak = peak.max(left.abs()).max(right.abs());
        }
        assert!(apart / 96_000.0 > 0.05, "{apart}");
        assert!(peak < 1.35, "{peak}");
    }

    fn loudest(band: &mut Band, seconds: f64) -> f32 {
        let mut peak = 0.0f32;
        for frame in 0..(seconds * RATE) as usize {
            if frame % 32 == 0 {
                band.control(32.0 / RATE);
            }
            let out = band.tick([1.0; 3]);
            for value in [out.direct.0, out.direct.1, out.send.0, out.send.1] {
                assert!(value.is_finite());
                peak = peak.max(value.abs());
            }
        }
        peak
    }

    #[test]
    fn every_embedded_recording_decodes() {
        let keys = decode(RHODES.into_iter().flat_map(|(_, soft, firm)| [soft, firm]));
        assert_eq!(keys.len(), 2 * RHODES.len());
        // Three strengths of two takes for three drums, and two pedals.
        assert_eq!(decode(kit()).len(), 20);
    }

    #[test]
    fn every_key_is_within_three_semitones_of_a_recorded_note() {
        for note in 45..=88 {
            let nearest = RHODES
                .iter()
                .map(|(recorded, _, _)| (recorded - note).abs())
                .min()
                .unwrap();
            assert!(nearest <= 3, "note {note} is {nearest} semitones away");
        }
    }

    #[test]
    fn the_keys_are_played_on_the_piano_when_the_band_is_given_one() {
        let clean = Tape {
            crackle: 0.0,
            ..AS_BEFORE
        };
        let key = |late: f64| Event::Key {
            note: 64,
            velocity: 0.3,
            seconds: 0.5,
            late,
        };
        let table = || crate::piano::shipped().expect("the shipped table");
        let heard = |band: &mut Band, seconds: f64| -> Vec<f32> {
            let mut out = Vec::new();
            for frame in 0..(seconds * RATE) as usize {
                if frame % 32 == 0 {
                    band.control(32.0 / RATE);
                }
                let (left, right) = band.tick([1.0; 3]).direct;
                out.push(left + right);
            }
            out
        };
        let loud = |heard: &[f32]| heard.iter().fold(0.0f32, |most, s| most.max(s.abs()));

        // The same note on either: it sounds, and it is not the same sound.
        let mut electric = Band::new(Rng::new(1), RATE, clean, None);
        let mut grand = Band::new(Rng::new(1), RATE, clean, Some(table()));
        electric.play(&key(0.0));
        grand.play(&key(0.0));
        let (recorded, played) = (heard(&mut electric, 1.0), heard(&mut grand, 1.0));
        assert!(
            loud(&played) > 0.02,
            "the piano is silent: {}",
            loud(&played)
        );
        assert!(loud(&played) < 1.0, "the piano peaks at {}", loud(&played));
        assert!(recorded != played);
        // And it stops.
        heard(&mut grand, 8.0);
        assert!(loud(&heard(&mut grand, 1.0)) < 0.01);

        // A note that is late waits for its time: nothing of it before.
        let mut late = Band::new(Rng::new(1), RATE, clean, Some(table()));
        late.play(&key(0.2));
        assert!(loud(&heard(&mut late, 0.19)) < 0.001);
        assert!(loud(&heard(&mut late, 0.5)) > 0.02);

        // More late notes than there are places to wait in: none is lost.
        let mut crowd = Band::new(Rng::new(1), RATE, clean, Some(table()));
        for _ in 0..WAITING + 4 {
            crowd.play(&key(0.2));
        }
        assert!(loud(&heard(&mut crowd, 0.5)) > 0.02);
    }

    #[test]
    fn each_instrument_sounds_when_played_and_stops_afterwards() {
        let events = [
            Event::Key {
                note: 64,
                velocity: 0.3,
                seconds: 0.5,
                late: 0.0,
            },
            Event::Bass {
                note: 38,
                velocity: 0.45,
                seconds: 0.5,
                late: 0.01,
            },
            Event::Drum {
                drum: Drum::Kick,
                velocity: 0.8,
                late: 0.0,
            },
            Event::Drum {
                drum: Drum::Hat,
                velocity: 0.15,
                late: 0.0,
            },
        ];
        for event in events {
            // A clean pressing, so that only the instrument is heard.
            let mut band = Band::new(
                Rng::new(1),
                RATE,
                Tape {
                    crackle: 0.0,
                    ..AS_BEFORE
                },
                None,
            );
            let quiet = {
                let mut silent = Band::new(Rng::new(1), RATE, AS_BEFORE, None);
                loudest(&mut silent, 1.0)
            };
            band.play(&event);
            let sounding = loudest(&mut band, 1.0);
            assert!(
                sounding > quiet + 0.01,
                "{event:?}: {sounding} against {quiet}"
            );
            assert!(sounding < 1.0, "{event:?} peaks at {sounding}");
            loudest(&mut band, 6.0);
            assert!(
                loudest(&mut band, 1.0) < quiet + 0.01,
                "{event:?} never stops"
            );
        }
    }

    /// The recording a drum hit of that strength would be played from.
    fn recording(band: &mut Band, drum: Drum, velocity: f32) -> usize {
        band.play(&Event::Drum {
            drum,
            velocity,
            late: 0.0,
        });
        let seat = seat(drum).expect("a drum the kit has a recording of");
        let strength = seat.harder.iter().filter(|at| velocity >= **at).count();
        seat.first + 2 * strength + band.kit.last_take[drum as usize]
    }

    #[test]
    fn a_harder_hit_uses_a_harder_recording_and_no_take_is_played_twice_running() {
        let mut band = Band::new(Rng::new(1), RATE, AS_BEFORE, None);
        for drum in [Drum::Kick, Drum::Snare, Drum::Hat] {
            let seat = seat(drum).expect("a drum the kit has a recording of");
            let soft = recording(&mut band, drum, seat.harder[0] * 0.5);
            let firm = recording(&mut band, drum, seat.harder[1] * 1.2);
            assert!(soft < seat.first + 2 && firm >= seat.first + 4, "{drum:?}");
            let again = recording(&mut band, drum, seat.harder[1] * 1.2);
            assert_ne!(firm, again, "{drum:?} repeated a take");
        }
        // Every seat points inside the kit.
        let size = kit().len();
        for drum in [Drum::Kick, Drum::Snare, Drum::Hat, Drum::HatPedal] {
            for velocity in [0.0, 0.1, 0.3, 0.5, 1.0] {
                assert!(recording(&mut band, drum, velocity) < size);
            }
        }
    }
}
