//! The machines: the instruments of the cosmic style.
//!
//! This is the sound of mid-1970s electronic music, and every part of it
//! was a circuit before it was code, which is why it can be modelled
//! rather than recorded:
//!
//! - a **string ensemble** — sawtooth waves through a slow three-voice
//!   chorus — played through a **phaser**, the sweeping, hollow sound the
//!   style is known for;
//! - three **monophonic synthesisers**, each a sawtooth through a resonant
//!   filter that closes as the note dies: one for the sequence, one for
//!   the bass, one for the lead, which glides between notes and wavers;
//! - a **rhythm box** of synthesised drums;
//! - **wind**, noise through a filter that sweeps;
//! - a **tape echo** on the sequence and the lead.
//!
//! A written piece says what is played; nothing here decides a note.

use crate::band::{self, Kit};
use crate::cloud::{self, Cloud};
use crate::dsp::{Filter, Noise, Widen};
use crate::groove::Drum;
use crate::heard::{self, Heard};
use crate::modal::HandDrum;
use crate::piece::{
    Bite, DrumKit, Event, Layer, Lfo, LfoShape, Like, Pass, Patch, Played, Singer, Sounds, Table,
    Vowel, Wave, WindProfile,
};
use crate::piece::{PAN_LEAD, PAN_LEAD2, PAN_SEQUENCE, PAN_SEQUENCE2};
use crate::reading_score::ScoreTexture;
use crate::rng::Rng;
use crate::sample::Sample;
use crate::soundfont::SoundBank;
use crate::spatial::{Orbit, Pair};
use crate::tuning::Tuning;
use crate::vocoder::Vocoder;
use crate::wavetable::{waves, Waves};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

// Levels, set by measurement rather than by ear.
const PAD_LEVEL: f32 = 0.5;
/// How much of the sequence and of the lead each side of the plain stereo
/// mix takes: the side each leans to, and the other. Each pair has the
/// power of the 0.8 and 0.3 they replace, so neither voice is louder or
/// quieter for having moved.
const SEQUENCE_NEAR: f32 = 0.70;
const SEQUENCE_FAR: f32 = 0.49;
const LEAD_NEAR: f32 = 0.63;
const LEAD_FAR: f32 = 0.58;
/// The second lead: as far to the left as the sequence is.
const SECOND_NEAR: f32 = 0.70;
const SECOND_FAR: f32 = 0.49;
/// What a line that is given a `pan` of its own has in its two sides
/// together, as a power: what the pairs above have, so that a line is no
/// louder or quieter for having been moved.
const PANNED_POWER: f32 = 0.73;

/// How far round the listener a `pan` of `1` is for headphones, in
/// degrees: level with the right ear.
const PAN_DEGREES: f64 = 90.0;

/// How much of line `index` of [`SYNTHS`] the left side and the right
/// side take. A line left where it stands has the levels it always had;
/// one that is moved is shared between the sides at equal power. The
/// bass is in the middle and the pad is on both sides already.
fn sides(index: usize, pan: f32) -> (f32, f32) {
    let (usual, own) = match index {
        0 => (PAN_SEQUENCE, (SEQUENCE_NEAR, SEQUENCE_FAR)),
        2 => (PAN_LEAD, (LEAD_FAR, LEAD_NEAR)),
        3 => (PAN_SEQUENCE2, (SEQUENCE_FAR, SEQUENCE_NEAR)),
        4 => (PAN_LEAD2, (SECOND_NEAR, SECOND_FAR)),
        _ => return (0.5, 0.5),
    };
    if pan == usual {
        return own;
    }
    panned(pan)
}

/// How much of a line that stands at `pan` the left side and the right
/// side take: shared between them at equal power, and as much in all as
/// a line of the five has.
pub(crate) fn panned(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    let whole = PANNED_POWER.sqrt();
    (whole * angle.cos(), whole * angle.sin())
}

/// Where line `index` stands around the listener for headphones, in
/// degrees to the right of straight ahead.
fn bearing(index: usize, pan: f32) -> f64 {
    let (usual, own) = match index {
        0 => (PAN_SEQUENCE, SEQUENCE_AT),
        2 => (PAN_LEAD, LEAD_AT),
        3 => (PAN_SEQUENCE2, SEQUENCE2_AT),
        4 => (PAN_LEAD2, LEAD2_AT),
        _ => return 0.0,
    };
    if pan == usual {
        own
    } else {
        pan_degrees(pan)
    }
}

/// Where a line that stands at `pan` is around the listener, in degrees
/// to the right of straight ahead.
fn pan_degrees(pan: f32) -> f64 {
    PAN_DEGREES * f64::from(pan.clamp(-1.0, 1.0))
}

/// Where a line the piece declares for itself is heard from on
/// headphones, as a turn of an [`Orbit`]: where its `pan` puts it, as
/// one of the five that is moved. The machines do not play it, so
/// whoever does places it.
pub(crate) fn seat(pan: f32) -> f64 {
    (pan_degrees(pan) / 360.0).rem_euclid(1.0)
}

const SEQUENCE_LEVEL: f32 = 0.42;
const BASS_LEVEL: f32 = 0.55;
const LEAD_LEVEL: f32 = 0.5;
const DRUMS_LEVEL: f32 = 0.5;
const WIND_LEVEL: f32 = 0.22;
const ECHO_LEVEL: f32 = 0.5;

/// Seconds over which the wind goes when a listener leaves it out, and
/// comes back when it is let back in.
const HEARD_SECONDS: f32 = 0.03;

/// How much of each reaches the reverberation.
pub(crate) const PAD_SEND: f32 = 0.3;
pub(crate) const NOTES_SEND: f32 = 0.22;
const WIND_SEND: f32 = 0.3;

/// A sawtooth wave with its corners rounded just enough that it does not
/// fold back from above the highest frequency the sample rate can carry.
#[derive(Clone, Copy, Default)]
struct Saw {
    phase: f32,
    /// For the `fm` wave: where the tone that bends this one is in its
    /// own cycle.
    bender: f32,
}

impl Saw {
    fn tick(&mut self, step: f32) -> f32 {
        let t = self.phase;
        let mut value = 2.0 * t - 1.0;
        // The jump of the wave, replaced by a short curve either side.
        if t < step {
            let x = t / step;
            value -= x + x - x * x - 1.0;
        } else if t > 1.0 - step {
            let x = (t - 1.0) / step;
            value -= x * x + x + x + 1.0;
        }
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        value
    }

    /// One frame of the oscillator in a shape of the patch's choosing.
    /// `width` is, for a square wave, the share of the cycle spent up.
    ///
    /// The sawtooth is [`Saw::tick`], untouched. The square has its two
    /// jumps rounded the same way. The triangle and the sine have no jump
    /// to round. Each is scaled to be about as loud as the sawtooth, so
    /// that changing a sound's shape does not change its place in the mix.
    fn shaped(&mut self, step: f32, wave: Wave, width: f32) -> f32 {
        // The `voice` wave is a sawtooth here: what makes it a voice is
        // done to it afterwards, where a synthesiser plays it.
        if wave == Wave::Saw || wave == Wave::Voice {
            return self.tick(step);
        }
        let t = self.phase;
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        match wave {
            Wave::Saw | Wave::Voice => 0.0,
            Wave::Square => {
                // Up for `width` of the cycle, down for the rest, less
                // what that leaves it off-centre.
                let mut value = if t < width { 1.0 } else { -1.0 };
                value += rounding(t, step);
                value -= rounding((t - width).rem_euclid(1.0), step);
                SQUARE_LEVEL * (value - (2.0 * width - 1.0))
            }
            Wave::Triangle => 4.0 * (t - 0.5).abs() - 1.0,
            // Unbent, the `fm` wave is the pure tone it starts from; and
            // the `table` wave is read by [`Saw::read`], not here.
            Wave::Sine | Wave::Fm | Wave::Table => SINE_LEVEL * (t * TAU).sin(),
        }
    }

    /// One frame of the oscillator as a pure tone bent by another that
    /// turns `ratio` times faster: frequency modulation. `index` is how
    /// far it is bent, in radians, and so how many harmonics it has. It
    /// is the caller's to keep it within [`fm_room`].
    fn bent(&mut self, step: f32, ratio: f32, index: f32) -> f32 {
        let bend = index * (self.bender * TAU).sin();
        let value = (self.phase * TAU + bend).sin();
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        self.bender = (self.bender + step * ratio).fract();
        SINE_LEVEL * value
    }

    /// One frame of the oscillator read from a table of shapes, at
    /// `place` along it.
    fn read(&mut self, step: f32, waves: &Waves, table: Table, place: f32) -> f32 {
        let value = waves.read(table, place, step, self.phase);
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        value
    }

    /// One frame in the patch's shape, whichever it is, as `voicing`
    /// says it is made at this moment.
    fn voiced(&mut self, step: f32, wave: Wave, width: f32, voicing: &Voicing) -> f32 {
        match wave {
            Wave::Fm => self.bent(step, voicing.ratio, voicing.index),
            Wave::Table => self.read(step, voicing.waves, voicing.table, voicing.place),
            _ => self.shaped(step, wave, width),
        }
    }
}

/// What makes a wave at this moment, for the two that are not one fixed
/// shape: the ratio and the index of the `fm` wave, and the table of the
/// `table` wave with the place it is read at.
struct Voicing {
    ratio: f32,
    index: f32,
    waves: &'static Waves,
    table: Table,
    place: f32,
}

/// How far a slow oscillator at full depth moves the place a `table`
/// wave is read at, either side: half the table, so that from its middle
/// it goes from one end to the other.
const LFO_SCAN: f32 = 0.5;

/// The highest a partial of the `fm` wave may be, as a share of the
/// sample rate: a little under half of it, where nothing is carried.
const FM_TOP: f32 = 0.45;

/// The furthest a note may be bent, as an index, for none of what the
/// bending makes to pass the top of what the sample rate can carry.
/// `step` is the note's cycles a frame.
///
/// Bending makes partials either side of the note, `ratio` apart. How
/// many of them are strong enough to be heard grows with the index: the
/// index itself, and a few more that count for less as it grows, some
/// `2.4` times its power `0.27`. There is room for so many under the
/// top, and this is the index that fills it. A high note has less room
/// than a low one, down to none: it is then purer, a pure tone at the
/// last, rather than folded back into tones that belong to no note.
fn fm_room(step: f32, ratio: f32) -> f32 {
    let partials = (FM_TOP / step - 1.0) / ratio;
    if partials <= 0.0 {
        return 0.0;
    }
    // The index whose partials are that many, found by halving: what an
    // index needs only grows with it.
    let (mut low, mut high) = (0.0f32, partials);
    for _ in 0..12 {
        let index = 0.5 * (low + high);
        if index + 2.4 * index.powf(0.27) > partials {
            high = index;
        } else {
            low = index;
        }
    }
    low
}

/// The tine of the `fm` wave: how many times faster than the note the
/// tone that bends it turns, how far it is bent when struck at full
/// strength, and how loud it is at a `tine` of `1` beside the body.
/// Fourteen is the ratio the electric pianos of the 1980s gave theirs:
/// partials thirteen and fifteen times the note, a ring and not a pitch.
const TINE_RATIO: f32 = 14.0;
const TINE_INDEX: f32 = 0.9;
const TINE_LEVEL: f32 = 0.5;

/// How much of its brightness a note of the `fm` wave has when struck at
/// its softest, against a note struck at full strength: a tine struck
/// harder does not only ring louder, it barks.
const FM_TOUCH: f32 = 0.45;

/// What rounds a jump upwards at the start of a cycle, `t` being how far
/// into the cycle the oscillator is and `step` how far it moves a frame:
/// the same short curve either side as the sawtooth has.
fn rounding(t: f32, step: f32) -> f32 {
    if t < step {
        let x = t / step;
        x + x - x * x - 1.0
    } else if t > 1.0 - step {
        let x = (t - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// What a square wave and a sine are scaled by to be about as loud as a
/// sawtooth: a square is full strength all the time, a sawtooth is not.
const SQUARE_LEVEL: f32 = 0.6;
const SINE_LEVEL: f32 = 0.82;

/// The note a filter that follows the keyboard is set for: at middle C it
/// is where its cutoff says, higher above it and lower below.
const MIDDLE_C: f32 = 261.63;

/// A filter that opens over a time aims this far past fully open, and so
/// arrives: an approach that only ever halves the distance never does.
/// The time asked for is divided by the second number to make up for it.
const SWELL_AIM: f32 = 1.05;
const SWELL_REACH: f32 = 3.0;

/// How far down a note that swells starts and ends, at a swell of `1`:
/// half its level, six decibels under where it is fullest.
const BLOOM_DEPTH: f32 = 0.5;
/// Where in its length a note that swells is fullest: the power that puts
/// it at six tenths, a little past the middle.
const BLOOM_LATE: f32 = 1.357;
/// Seconds a note must last to take the whole of its patch's swell; a
/// shorter one takes less of it, in proportion, and a short one none to
/// speak of.
const BLOOM_LONG: f32 = 2.0;

/// What a band-pass filter's sound is scaled by: it lets through only
/// what is near its cutoff, and would otherwise be much the quietest of
/// the three.
const BAND_LEVEL: f32 = 1.6;

/// How loud the noise of a patch is at its fullest, against an
/// oscillator: at `1` there is about as much breath as tone.
const NOISE_LEVEL: f32 = 0.6;

/// How fast a pulse's width sways when a patch asks it to, in hertz.
const PWM_HERTZ: f32 = 0.42;
/// How far a slow oscillator at full depth moves each thing it may move:
/// the filter in octaves either side, the pitch as a ratio either side (a
/// semitone), and a pulse's width either side.
const LFO_OCTAVES: f32 = 2.0;
const LFO_BEND: f32 = 0.059_46;
const LFO_WIDTH: f32 = 0.45;
/// The lowest a slow oscillator brings a filter, in hertz.
const LFO_FLOOR: f32 = 30.0;
/// Seconds a slow oscillator takes to come to a new depth. A depth that
/// changed at once, where one section hands over to the next, would make
/// the sound jump to wherever the new depth puts it.
const LFO_EASE: f32 = 0.6;
/// Seconds the pitch takes to follow a `bend` that has moved.
const BEND_SLEW: f32 = 0.02;
/// The fewest steps a slow oscillator counted in steps takes to go round:
/// four turns to a sixteenth note.
const LFO_FASTEST: f32 = 0.25;
/// Seconds a slow oscillator takes to come round a corner of its shape.
/// A square, a fall, a rise and a step at random each jump from one
/// place to another, and a level moved by a jump clicks.
const LFO_CORNER: f32 = 0.004;
/// What a slow oscillator that steps at random draws its places from,
/// before the machine it belongs to makes it its own.
const LFO_CHANCE: u32 = 0x9E37_79B9;

fn hertz(note: i32) -> f32 {
    440.0 * 2f32.powf((note - 69) as f32 / 12.0)
}

/// The per-frame coefficient of a one-pole smoother with that time constant.
fn smoothing(seconds: f32, sample_rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

/// Seconds a level takes to glide to a new value in the mix, so that a
/// level changed while the piece plays is not heard to jump. A line that
/// an instrument plays glides in the same time.
pub(crate) const MIX_GLIDE_SECONDS: f32 = 0.05;

/// The pitch, in hertz, above which a synthesiser's note is treated as a
/// high one: the A above middle C. Below it nothing is changed.
const HIGH_FROM: f32 = 440.0;

/// How much a high note is leant back: its level follows the inverse of
/// its pitch to this power, which is 3 dB down an octave above
/// [`HIGH_FROM`] and 6 dB down two octaves above.
const HIGH_LEAN: f32 = 0.5;

/// How far the filter is brought back open on a note that is slid into,
/// where a note of its own is struck fully open, at `1`. Enough for the
/// note to stand with the others; not struck, so not a quack.
const SLID_OPEN: f32 = 0.55;

/// Seconds it takes to get there: several times longer than the slide
/// itself, so that the filter is not heard to move with the pitch.
const SLID_SECONDS: f32 = 0.25;

/// What two oscillators are scaled by to be as loud together as one
/// alone: they are not in step, so their powers add, not their sizes.
const TWO_AS_ONE: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// One note of the string ensemble: two sawtooths a little apart and a
/// third an octave above.
#[derive(Clone, Copy, Default)]
struct PadVoice {
    saws: [Saw; 3],
    steps: [f32; 3],
    level: f32,
    target: f32,
}

const PAD_VOICES: usize = 12;

/// The ensemble effect of a string machine: three copies of the sound on
/// delays that drift slowly and shiver quickly, a third of a turn apart.
struct Ensemble {
    line: Box<[f32]>,
    write: usize,
    slow: f32,
    fast: f32,
    sample_rate: f32,
}

impl Ensemble {
    fn new(sample_rate: f32) -> Self {
        Self {
            line: vec![0.0; (0.05 * sample_rate) as usize + 4].into_boxed_slice(),
            write: 0,
            slow: 0.0,
            fast: 0.0,
            sample_rate,
        }
    }

    fn tick(&mut self, input: f32) -> (f32, f32) {
        let size = self.line.len();
        self.line[self.write] = input;
        self.slow = (self.slow + 0.63 / self.sample_rate).fract();
        self.fast = (self.fast + 6.1 / self.sample_rate).fract();
        let mut taps = [0.0f32; 3];
        for (index, tap) in taps.iter_mut().enumerate() {
            let turn = index as f32 / 3.0;
            let seconds = 0.012
                + 0.0035 * ((self.slow + turn) * TAU).sin()
                + 0.0004 * ((self.fast + turn) * TAU).sin();
            let back = seconds * self.sample_rate;
            let whole = back as usize;
            let between = back - whole as f32;
            let at = |frames: usize| self.line[(self.write + size - frames) % size];
            *tap = at(whole) + (at(whole + 1) - at(whole)) * between;
        }
        self.write = (self.write + 1) % size;
        // The middle copy is shared only a little, which keeps the two
        // sides apart: a string machine fills the room.
        (
            0.72 * (taps[0] + 0.3 * taps[1]),
            0.72 * (taps[2] + 0.3 * taps[1]),
        )
    }
}

const PHASER_STAGES: usize = 6;

/// A phaser: six all-pass stages whose turning point sweeps slowly, mixed
/// with the sound itself so that notches travel up and down through it.
struct Phaser {
    state: [[f32; PHASER_STAGES]; 2],
    last: [f32; 2],
    turn: f32,
    /// Sweeps per second.
    rate: f32,
    coefficient: [f32; 2],
    sample_rate: f32,
}

impl Phaser {
    fn new(turn: f32, rate: f32, sample_rate: f32) -> Self {
        let mut phaser = Self {
            state: [[0.0; PHASER_STAGES]; 2],
            last: [0.0; 2],
            turn,
            rate,
            coefficient: [0.0; 2],
            sample_rate,
        };
        phaser.control(0.0);
        phaser
    }

    /// Moves the sweep forward; the two sides are a quarter turn apart.
    fn control(&mut self, dt: f32) {
        self.turn = (self.turn + self.rate * dt).fract();
        for (side, coefficient) in self.coefficient.iter_mut().enumerate() {
            let sweep = 0.5 + 0.5 * ((self.turn + 0.25 * side as f32) * TAU).sin();
            let hz = 400.0 * 2f32.powf(2.6 * sweep);
            let g = (PI * (hz / self.sample_rate).min(0.45)).tan();
            *coefficient = (g - 1.0) / (g + 1.0);
        }
    }

    // Left and right run the same chain on parallel arrays.
    #[allow(clippy::needless_range_loop)]
    fn tick(&mut self, left: f32, right: f32) -> (f32, f32) {
        let mut out = [left, right];
        for side in 0..2 {
            let a = self.coefficient[side];
            let dry = out[side];
            let mut value = dry + 0.55 * self.last[side];
            for z in &mut self.state[side] {
                let through = a * value + *z;
                *z = value - a * through;
                value = through;
            }
            self.last[side] = value;
            out[side] = 0.5 * (dry + value);
        }
        (out[0], out[1])
    }
}

/// How long an echo a sound has to itself is run once the sound no longer
/// asks for it, in seconds: its repeats fall to a fifth in a second or
/// so, and nothing is left of them long before this. It is fed nothing
/// meanwhile, so that what is on its tape dies away where
/// it was played: left as it was, it gave that back when the sound next
/// asked for its own time.
pub(crate) const ECHO_RINGS_SECONDS: f32 = 18.0;

/// A tape echo: each repeat a little duller than the last, bouncing from
/// one side to the other. Changing its time bends the pitch of what is
/// already on the tape, as on the machine.
pub(crate) struct Echo {
    lines: [Box<[f32]>; 2],
    write: usize,
    delay: f32,
    goal: f32,
    dull: [f32; 2],
    dulling: f32,
}

impl Echo {
    pub(crate) fn new(sample_rate: f32) -> Self {
        let size = (1.5 * sample_rate) as usize + 4;
        Self {
            lines: [0, 1].map(|_| vec![0.0; size].into_boxed_slice()),
            write: 0,
            delay: 0.4 * sample_rate,
            goal: 0.4 * sample_rate,
            dull: [0.0; 2],
            dulling: 1.0 - (-TAU * 3_000.0 / sample_rate).exp(),
        }
    }

    pub(crate) fn set_frames(&mut self, frames: f32) {
        self.goal = frames.clamp(16.0, self.lines[0].len() as f32 - 4.0);
    }

    // Left and right run the same chain on parallel arrays.
    #[allow(clippy::needless_range_loop, clippy::manual_memcpy)]
    pub(crate) fn tick(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.delay += (self.goal - self.delay) * 0.000_05;
        let size = self.lines[0].len();
        let whole = self.delay as usize;
        let between = self.delay - whole as f32;
        let mut heard = [0.0f32; 2];
        for side in 0..2 {
            let line = &self.lines[side];
            let at = |frames: usize| line[(self.write + size - frames) % size];
            let tap = at(whole) + (at(whole + 1) - at(whole)) * between;
            self.dull[side] += self.dulling * (tap - self.dull[side]);
            heard[side] = self.dull[side];
        }
        // Each side feeds the other: the repeats cross the room.
        self.lines[0][self.write] = left + 0.42 * heard[1];
        self.lines[1][self.write] = right + 0.42 * heard[0];
        self.write = (self.write + 1) % size;
        (heard[0], heard[1])
    }
}

/// A chorus: two copies of a sound, each a few milliseconds late by an
/// amount that drifts, one for each side. What comes out is the copies
/// alone; the sound itself stays where it is.
struct Chorus {
    line: Box<[f32]>,
    write: usize,
    turn: [f32; 2],
    sample_rate: f32,
}

/// How late each copy is at rest and how far that drifts, in seconds,
/// and how many times a second each drifts round. The two sides differ,
/// so that they never move together.
const CHORUS_LATE: [f32; 2] = [0.011, 0.017];
const CHORUS_DRIFT: f32 = 0.003;
const CHORUS_HERTZ: [f32; 2] = [0.33, 0.47];
/// The pace those are for: a chorus set faster or slower keeps the two
/// sides in the same proportion.
const CHORUS_USUAL: f32 = 0.4;
/// How loud the copies are against the sound, at full chorus.
const CHORUS_LEVEL: f32 = 0.7;

impl Chorus {
    fn new(sample_rate: f32) -> Self {
        Self {
            line: vec![0.0; (0.03 * sample_rate) as usize + 4].into_boxed_slice(),
            write: 0,
            turn: [0.0, 0.25],
            sample_rate,
        }
    }

    /// `rate` is how fast the copies drift, in turns a second, and
    /// `depth` how far, `1` being the usual.
    fn tick(&mut self, input: f32, rate: f32, depth: f32) -> (f32, f32) {
        let size = self.line.len();
        self.line[self.write] = input;
        let pace = rate / CHORUS_USUAL / self.sample_rate;
        let mut heard = [0.0f32; 2];
        for (side, out) in heard.iter_mut().enumerate() {
            self.turn[side] = (self.turn[side] + CHORUS_HERTZ[side] * pace).fract();
            let late = (CHORUS_LATE[side] + depth * CHORUS_DRIFT * (self.turn[side] * TAU).sin())
                * self.sample_rate;
            let whole = late as usize;
            let between = late - whole as f32;
            let at = |frames: usize| self.line[(self.write + size - frames) % size];
            *out = at(whole) + (at(whole + 1) - at(whole)) * between;
        }
        self.write = (self.write + 1) % size;
        (heard[0], heard[1])
    }
}

/// How much harder a sound driven all the way is pushed into its
/// saturation, and how much it is then turned down, so that driving a
/// sound changes its colour and not its place in the mix.
const DRIVE_PUSH: f32 = 7.0;
const DRIVE_EVEN: f32 = 0.9;
/// The same for a chord of the pad driven as one sound: how much of it
/// goes in, how much harder it is pushed when driven all the way, and
/// what it is turned back to, so that the chord stays where it stood in
/// the mix. And the hertz above which the loudspeaker after it lets
/// little through. Set by measuring the struck chords of one sketch.
const GRIND_IN: f32 = 0.5;
const GRIND_PUSH: f32 = 11.0;
const GRIND_OUT: f32 = 2.0;
const GRIND_EVEN: f32 = 0.6;
const GRIND_CONE: f32 = 3500.0;

/// How far the loudspeaker of a driven chord follows it in one frame.
fn cone_follow(rate: f32) -> f32 {
    1.0 - (-TAU * GRIND_CONE / rate).exp()
}

/// One side of a chord driven as one sound, `loud` being how loud its
/// loudest note is: pushed into the curve as if it were at its full
/// level and given its level back after, so that a chord that dies away
/// keeps its colour as it goes and does not come back up, as one pushed
/// harder into the curve would. Then dulled as a loudspeaker dulls an
/// amplifier, which `cone` remembers.
fn ground(side: f32, loud: f32, grind: f32, cone: &mut f32, follow: f32) -> f32 {
    let push = GRIND_IN * (1.0 + GRIND_PUSH * grind) / loud;
    let even = loud * GRIND_OUT / (1.0 + GRIND_EVEN * grind);
    let driven = even * (push * side).tanh();
    *cone += (driven - *cone) * follow;
    // The dullness comes in with the drive: a little of it leaves the
    // chord its top.
    driven + (*cone - driven) * grind.min(1.0)
}
/// The same two for a drive that cuts peaks flat before the filter, and
/// for one that turns them back: each is pushed as far as it takes to
/// be what it is, and turned down to stand where the soft one does. Set
/// by measuring one bass line on each.
const FUZZ_PUSH: f32 = 24.0;
const FUZZ_EVEN: f32 = 1.0;
const FOLD_PUSH: f32 = 9.0;
const FOLD_EVEN: f32 = 0.5;

/// How many oscillators a synthesiser has at most.
const UNISON: usize = 7;

/// How far each oscillator of a wall stands from its even place, as a
/// share of the gap between two. The outer two stay where they are, so
/// that the wall is as broad as the detune says.
const UNEVEN: [f32; UNISON] = [0.0, 0.29, -0.21, 0.13, -0.31, 0.19, -0.11];

/// Up to where the harmonics of a note are counted when a mouth is tuned
/// to it, in hertz: about where a synthesiser's filter leaves off.
const VOWEL_TOP: f32 = 5_000.0;

/// The most a mouth makes up for what it holds back. A note far under a
/// vowel's first band passes almost nothing, and is not brought back from
/// nothing: that would be the noise between its harmonics.
const VOWEL_MOST: f32 = 20.0;

/// How sharp the three bands of a vowel are.
const VOWEL_SHARPNESS: f32 = 9.0;

/// How loud a sound given a vowel is against the same sound without one:
/// three narrow bands let little of a sound through, and less of it for
/// the vowels whose first band sits above most notes. Set by measuring
/// the same chords and the same melody with each.
fn vowel_level(vowel: Vowel) -> f32 {
    2.6 * match vowel {
        Vowel::Off | Vowel::I => 1.0,
        Vowel::A | Vowel::O => 1.2,
        Vowel::E => 2.0,
        Vowel::U => 0.9,
    }
}

/// Seconds a singer's mouth takes to go most of the way from one shape
/// to the next: from a vowel to another, or opening after a note that
/// rises. About what a mouth takes between two vowels of a word.
const MOUTH_GLIDE: f32 = 0.07;

/// How many frames go by between two settings of a mouth that moves.
const MOUTH_EVERY: u32 = 8;

/// How many times higher than the band below it a band is kept at the
/// least, once a singer's first band has followed a note up: two bands
/// on one another would be one, twice as loud.
const MOUTH_APART: f32 = 1.25;

/// How near its shape a moving mouth is counted as there, in hertz.
const MOUTH_THERE: f32 = 0.5;

// The `voice` wave: what it takes from singing.
//
// A synthesiser on the `voice` wave is a singer alone: cords, which are
// a sawtooth under a top, then a whole mouth of five bands one after
// the other. Each rule below was taken from recordings of singers held
// beside the voice, or from what is written on singing, and each has
// one owner, named here; the figures and where they come from are on
// that owner. What the author's ear said of each is in the roadmap.
//
// How hard it sings. One number, the effort, from 0 to 1: the strength
// of the note, the level of the part and how far a swelling note has
// swollen. It is counted in `Mono::tick` and everything that follows
// strength is read from it.
//
// - While a note is held the effort is what the note was asked for,
//   not how loud it has got to: a note that brightens as it grows
//   louder starts as a flute's.
// - The top of a voice that starts from silence comes a little after
//   its body, and a silence as long as a breath takes it away again:
//   [`TOP_STARTS`], [`TOP_COMES`] and [`TOP_GOES`]. A note linked to
//   the one before, or let go for an instant, has little of it.
// - Sung softly a voice has little above its note, sung hard all of
//   it: the top over the cords, [`CORDS_SOFT`] to [`CORDS_OPEN`].
// - Sung softly it has more breath, and the breath comes in puffs, one
//   to each turn of the cords: [`BREATH_SOFT`].
// - Cords that barely close damp what rings above them: sung softly,
//   the bands of the mouth from the third up are blunter and the air
//   above them less, [`MOUTH_SOFT`], [`AIR_SOFT`] and [`AIR_HARD`], in
//   `Mouth::press`.
//
// The mouth, in `Mouth::shape`.
//
// - Its five bands are a singer's, by voice and by vowel:
//   `Singer::sung`.
// - Going up, a singer keeps the first band over the note, by opening
//   the mouth: [`MOUTH_OVER`], a little nearer on a high « u »:
//   [`over`]. A band on the note itself leaves one harmonic, a
//   flute's. Above a high C it comes onto the note all the same, as
//   a soprano's does, and the note stands over its octave:
//   [`OVER_TOP`].
// - A mouth opened so rings less: [`MOUTH_OPENED`].
// - On « a » the second band rises a little with the first; on the
//   other vowels it stays where it is, and the second harmonic falls
//   under the first as the note rises: [`follows`] and
//   [`MOUTH_FOLLOWED`].
// - The first two bands of a soprano's « a », « o » and « u » are
//   those that give the harmonics of singers recorded:
//   `Singer::sung`.
// - Two bands never sit on one another: [`MOUTH_APART`]. On « o » and
//   « u » the second comes nearly onto the first from E5 to G5, and
//   the note stands far over its second harmonic at the top, as
//   singers' does: [`nears`] and [`high`].
// - A singer has a ring near 3 kHz whatever the vowel, a peak with a
//   hollow under it, more of it the harder they sing and the more
//   open the vowel: [`RING_SHARP`], [`RING_SOFT`], [`RING_HARD`] and
//   [`RING_OPEN`].
// - A voice has a little air above its last band: [`MOUTH_AIR`].
// - The mouth moves from one vowel to the next; it does not jump.
//
// The pitch.
//
// - A voice never jumps from a note still sounding to the next. It
//   carries its pitch there in some 60 ms and goes a little past the
//   note before settling, whether or not the note is marked as slid
//   into; its waver goes on through the link, and the note is not
//   struck again: [`LINK_RATE`] and [`LINK_DAMPING`], in `Mono::tick`.
// - A note that starts from silence starts a little under and comes
//   up, and a held note wanders a few cents: the part's `drift`, with
//   [`SCOOP_CENTS`] and [`DRIFT_CENTS`].
// - A voice's pitch also sways two to four times a second, and it is
//   less steady under a waver than without one: [`SWAY_CENTS`] and
//   [`SWAY_WAVER`], in `Mono::unsteady`.
// - The top of a voice goes up and down with its waver, up as the
//   pitch goes up: [`WAVER_TOP`].
// - The waver is never quite regular, now faster, now slower, now
//   shallower, now deeper, each apart from the other, on a pitch that
//   trembles: [`VIBRATO_UNEVEN`],
//   [`VIBRATO_UNEVEN_DEPTH`] and [`TREMOR_CENTS`].
//
// What the piece decides, and the engine does not: how wide and how
// fast the waver is and how late it comes; which vowels, in what
// order; how fast a note comes up and lets go. A phrase ends in a
// silence written in the piece, where a singer breathes: a note
// written up to the next one is linked to it, however far the leap.
// Detached notes are written short, with a silence after each, and a
// sound that lets go at once.
//
// Measured on singers and not here: a waver that widens through a soft
// note; a note started from above as often as from under; a waver
// whose turns are not a pure curve; a pitch that
// leans the other way just before a note changes; a leap carried more
// slowly than a step. And the cords are not a pulse with a time shut
// and a time open, nothing says a consonant, and the vowels go round
// in an order where words would be written under the notes.

/// The cords of the `voice` wave. A sawtooth has every harmonic at full
/// strength however it is played; a voice sung softly has little above
/// its note and a voice sung hard has all of it. The sound is passed
/// under a top that stands [`CORDS_SOFT`] hertz above the note at no
/// effort, and at [`CORDS_OPEN`] hertz at full effort. The first was
/// 300 at first, and the author heard a flute in the low and middle
/// notes: a soft voice still has its harmonics up to two kilohertz or
/// so, where a flute has its note and little else.
const CORDS_SOFT: f32 = 1_600.0;
const CORDS_OPEN: f32 = 7_000.0;
/// How much of its effort a voice has in the first instant of a note
/// that starts from silence, how many seconds it takes to have it
/// all, and how many seconds of silence take it all away again. The
/// level of the note is not touched: its body is there as its
/// `attack` says, and its top comes after.
///
/// Measured on 35 loud held notes of nine singers: what they have
/// under 1.5 kHz is within 3 dB of what it will be after 0.11 s, what
/// they have from 2.5 to 4 kHz after 0.21 s; 20 ms in, the first is
/// 8 dB under and the second 16, and 80 ms in, 5 and 10. The voice
/// had both there in 25 ms. With these two its top is 14, 11, 7 and 3
/// dB under at 20, 40, 80 and 150 ms, and there in 0.15 s. Heard on
/// the syllables of an aria, against a top there at once: less of a
/// flute, and kept. A body that comes as slowly as theirs was heard
/// too, an `attack` of 0.08, and not kept.
///
/// It went with the age of the note first, and every syllable let go
/// before the next started dark again: three notes of 0.16 s, 0.05 s
/// apart, had 6 dB less from 2.5 to 4 kHz than the same note held, and
/// the author heard the first notes as a flute's still. A singer does
/// not start again from nothing between two syllables. The silence
/// that takes the top away is that of a breath, measured at 0.2 s and
/// more between two phrases.
const TOP_STARTS: f32 = 0.5;
const TOP_COMES: f32 = 0.2;
const TOP_GOES: f32 = 0.4;

/// How many times more breath a voice has at no effort than at full
/// effort, where it has what its `noise` says.
const BREATH_SOFT: f32 = 1.6;
/// What is uneven in a voice. Its mood is sent somewhere new every
/// [`MOOD_EVERY`] seconds and takes [`MOOD_SLOW`] to get there; its
/// waver goes that share faster or slower with it. How deep the waver
/// is moves by that share too, at the same moments and by a chance of
/// its own: one mood for both made every faster turn a narrower one,
/// a waver that tightens, which the author heard as too fast when a
/// held note ended. Measured turn by turn on nine singers, a faster
/// turn is hardly a narrower one, by -0.1 to -0.2 where 1 is always;
/// the voice had -0.87, and has -0.26. Its tremor is sent somewhere new every
/// [`TREMOR_EVERY`] seconds, and moves the pitch by that many cents
/// either side at the most: too little to be heard as a pitch, enough
/// for the sound not to stand still.
const MOOD_EVERY: f32 = 0.43;
const MOOD_SLOW: f32 = 0.3;
const VIBRATO_UNEVEN: f32 = 0.08;
const VIBRATO_UNEVEN_DEPTH: f32 = 0.35;
const TREMOR_EVERY: f32 = 0.023;
const TREMOR_SLOW: f32 = 0.012;
const TREMOR_CENTS: f32 = 5.0;
/// The sway of a voice: what its pitch does between its slow wander and
/// its waver, two to four times a second. It is sent somewhere new
/// every [`SWAY_EVERY`] seconds, takes [`SWAY_SLOW`] to get there, and
/// moves the pitch by [`SWAY_CENTS`] either side at the most at a
/// `drift` of `1`. And a voice that wavers is less steady than one
/// that does not: its wander and its sway are [`SWAY_WAVER`] times
/// wider for each part of the pitch its waver takes.
///
/// Measured on nine singers holding a note, the pitch split by how
/// fast it moves: under 2 turns a second it moves by 10 cents, and
/// from 2 to 4 by 9, where the voice had 3.3 and 3.6; sung with no
/// waver they have 4.3 and 3.9, the voice 2.0 and 1.0. A turn of their
/// waver is 5% longer or shorter than the next and 13 to 17% wider or
/// narrower, the voice's 3% and 8%. A pitch that still is a flute's.
/// With these a fifth wider, at the `drift` of 0.5 a piece gives a
/// singer, the voice had 11 and 9 to 12 under a waver, 5.1 and 3.7
/// without. Heard so, it was better; neither out of tune nor unsure,
/// said the author, and it could move a little less: it has 8 and 7
/// under a waver.
const SWAY_EVERY: f32 = 0.13;
const SWAY_SLOW: f32 = 0.055;
const SWAY_CENTS: f32 = 26.0;
const SWAY_WAVER: f32 = 25.0;
/// The top of a voice goes up and down with its waver. What the cords
/// give above [`WAVER_TOP_FROM`] times the note is that many times
/// stronger or weaker for each part the waver moves the pitch, so by
/// [`WAVER_TOP`] times 0.05 at the widest waver a piece can ask for.
///
/// Measured on nine singers holding a C5 loud, with a waver of 80 to 90
/// cents either side: what lies between 2.5 and 4 kHz moves by 2 dB
/// with it, up with the pitch on every vowel, and the voice's by 0.3
/// to 0.8; with this, by 1.8 to 2.1. The colour of a singer's note
/// breathes with her waver, and a flute's does not. It starts well
/// above the note because the first harmonic already moves as theirs
/// does, by 1 dB, as the note nears the first band of the mouth. Sung
/// softly, what lies up there is breath, in a singer as in the voice,
/// and nothing of this was measured.
const WAVER_TOP: f32 = 7.0;
const WAVER_TOP_FROM: f32 = 4.0;
/// What the chance of a voice's unevenness starts from.
const CORDS_CHANCE: u32 = 0x1B87_3593;

/// An unsteady pitch, at a `drift` of `1`: how many cents it wanders
/// either side of its note, how often it is sent somewhere else and how
/// slowly it goes there, in seconds; and how many cents under itself a
/// note starts, and the seconds it takes to come up. A singer holds a
/// note within a few cents and reaches it from below.
const DRIFT_CENTS: f32 = 14.0;
const DRIFT_EVERY: f32 = 0.31;
const DRIFT_SLOW: f32 = 0.25;
const SCOOP_CENTS: f32 = 45.0;
const SCOOP_SECONDS: f32 = 0.06;
/// What the chance of an unsteady pitch starts from.
const DRIFT_CHANCE: u32 = 0x6C8E_9CF5;

/// How a voice carries its pitch from one note to the next when the
/// first still sounds: as a weight on a spring goes to where it is
/// pulled, at [`LINK_RATE`] radians a second and damped by
/// [`LINK_DAMPING`], which takes it there in some 60 ms, a seventh of
/// the step past the note, and back. The two figures are those of a
/// published model of the pitch of sung notes (Saitou, Unoki and Akagi,
/// 2005), whose authors found that going past the note counts more for
/// the ear than any other movement of a singer's pitch.
///
/// Measured here on nine singers over 3246 links of scales and
/// arpeggios: the pitch goes from a fifth of the way to four fifths in
/// 40 to 50 ms whatever the length of the notes either side, and the
/// level dips by a decibel or two. A pitch that is on the next note at
/// once, under a level that does not move, is a flute's fingers; and
/// one that goes straight there and stops was heard by the author as
/// better, and too short.
const LINK_RATE: f32 = 34.8;
const LINK_DAMPING: f32 = 0.5422;

/// How many bands a mouth has at the most: three for a vowel laid on a
/// sound, five for the whole mouth of the `voice` wave.
const MOUTH_BANDS: usize = 5;

/// The sharpest a band of a whole mouth is. Its bands are as wide as a
/// singer's, a hundred hertz or so, which high up is sharper than a
/// filter set every few frames should be asked to ring.
const MOUTH_SHARPEST: f32 = 16.0;

/// The sharpest a band of a whole mouth is once it has followed a note
/// up. A band on the note itself lets that one harmonic through many
/// times stronger than the rest, the more so the sharper it is, and a
/// note with one harmonic is a flute's. A mouth opened that wide rings
/// less than one at rest.
const MOUTH_OPENED: f32 = 3.0;

/// How many times higher than the note the first band of a whole mouth
/// is kept at the least. On the note itself it lets the note through
/// far above its second harmonic, twenty decibels and more; a third
/// above, the two come out nearer one another, and the voice has a
/// body and a colour. A singer going up keeps the first band a little
/// over the note in the same way.
const MOUTH_OVER: f32 = 1.3;

/// How much of the rise of its first band a vowel's second band takes
/// when a whole mouth opens on a note above it, and the sharpest that
/// second band then is. A singer going up drops the jaw, and on « a »
/// the second band rises a little with the first.
///
/// It was all of the rise on « a » and « o » and two fifths on « u »,
/// from what is written on sopranos, and that made one sound of « a »
/// and « o » from E5 up. Measured on nine singers from G4 to G5, the
/// second harmonic of « o » falls under the first as the note rises,
/// 5 dB at C5, 11 at E5 and 16 at G5, as that of « u » does, where
/// that of « a » stays within 6: their second band stays where it is
/// on « o » and « u ». With the bands found for a soprano, the three
/// vowels are the singers' to within 3 dB from G4 to E5.
fn follows(vowel: Vowel) -> f32 {
    match vowel {
        Vowel::A => 0.2,
        _ => 0.0,
    }
}
const MOUTH_FOLLOWED: f32 = 6.0;

/// How high a note is in the stretch where a closed vowel changes, from
/// 0 at [`NEAR_FROM`] and under to 1 at [`NEAR_WHOLLY`] and over.
///
/// Measured on nine singers, the second harmonic of « o » and « u » is
/// 11 dB under the first at E5, as a second band left where it is
/// gives, then 16 and 23 under at G5, which it does not give: it left
/// both 9 under there. They change what they do between the two notes.
/// A second singer, one woman holding each vowel on each note, has the
/// same at G5, 14 and 19 under, and less still at E5.
fn high(hertz: f32) -> f32 {
    ((hertz - NEAR_FROM) / (NEAR_WHOLLY - NEAR_FROM)).clamp(0.0, 1.0)
}
const NEAR_FROM: f32 = 660.0;
const NEAR_WHOLLY: f32 = 780.0;

/// How many times higher than the note a vowel's first band is kept
/// in a whole mouth: [`MOUTH_OVER`], and on « u » [`OVER_CLOSED`] once
/// the note is [`high`]. With [`nears`] it puts the second harmonic of
/// « u » 23 dB under the first at G5 and A5, the singers' 23 at G5,
/// and leaves it 10 under at C5 and E5, where theirs is 10 and 11.
///
/// At the very top the band comes nearly onto the note, whatever the
/// vowel: [`OVER_TOP`], from [`TOP_FROM`] hertz to [`TOP_WHOLLY`]. A
/// third above the note, it left the octave above an F6 9 dB over the
/// note itself and level with a D6, where a soprano recorded in 1953
/// has it 8 and 9 dB under: a shrill sound, heard as not right at all.
/// What is written on sopranos says a resonance sits on the note up
/// there. With it the octave is 12, 17 and 11 dB under at D6, E6 and
/// F6, and a high C hardly moves, 8 under where it was 5 and hers is
/// 8 and more. Her E6 and anything above her F6 are not measured.
fn over(vowel: Vowel, hertz: f32) -> f32 {
    let over = match vowel {
        Vowel::U => MOUTH_OVER + (OVER_CLOSED - MOUTH_OVER) * high(hertz),
        _ => MOUTH_OVER,
    };
    let top = ((hertz - TOP_FROM) / (TOP_WHOLLY - TOP_FROM)).clamp(0.0, 1.0);
    over + (OVER_TOP - over) * top
}
const OVER_CLOSED: f32 = 1.2;
const OVER_TOP: f32 = 1.05;
const TOP_FROM: f32 = 1000.0;
const TOP_WHOLLY: f32 = 1320.0;

/// How many times higher than the first band the second is kept at
/// the least in a whole mouth, once the first has followed a note up:
/// [`MOUTH_APART`], and on « o » and « u » [`MOUTH_NEAR`], nearly on
/// it, once the note is [`high`]. The two bands then lift the note
/// together, and the second harmonic of « o » is 16 dB under the first
/// at G5 and A5, the singers' 16 at G5, where it stays 5 and 10 under
/// at C5 and E5, theirs 5 and 11.
///
/// Measured on women. Heard on a soprano with the two bands near from
/// the lowest note, against what it was, and kept; then heard coming
/// in between E5 and G5, against that, and kept. The other voices
/// take it unheard.
fn nears(vowel: Vowel, hertz: f32) -> f32 {
    match vowel {
        Vowel::O | Vowel::U => MOUTH_APART + (MOUTH_NEAR - MOUTH_APART) * high(hertz),
        _ => MOUTH_APART,
    }
}
const MOUTH_NEAR: f32 = 1.05;

/// The air of a whole mouth. Five bands one after the other let nothing
/// by above the last, and a voice has a little up there, which is most
/// of what tells it from a sound heard through a wall. That share of
/// what goes in above [`MOUTH_AIR_FROM`] hertz is added to what comes
/// out.
const MOUTH_AIR: f32 = 0.15;
const MOUTH_AIR_FROM: f32 = 6_000.0;

/// The ring of a whole mouth. A sung « u » or « o » keeps its first two
/// bands low, and five bands one after the other then leave next to
/// nothing above them: measured on the first sketch of the wave, what
/// lay between 2.5 and 4 kHz was 40 to 55 dB under the note, where a
/// recorded choir has it 15 to 27 dB under, and the author heard a flute
/// twice. A singer has a ring there whatever the vowel, and more of it
/// the harder they sing. It is one band, given what goes into the mouth
/// and added to what comes out: [`RING_SOFT`] of it at no effort,
/// [`RING_HARD`] at full effort.
///
/// It was first three times as wide, on the third band, and the author
/// still heard a flute on the low notes. Measured on nine singers
/// holding a C5 on « u » and on « o », there is a hollow near 2 kHz, 40
/// to 50 dB under the note, and then a peak between 3.1 and 3.7 kHz, 26
/// to 34 dB under sung loud; the voice had one slope from 1.5 kHz up,
/// 25 dB under, and no peak. A slope is a flute's and a peak a
/// singer's: the ring is narrow, between the third band and the
/// fourth, and grows as the square of the effort.
const RING_SHARP: f32 = 6.0;
const RING_SOFT: f32 = 0.05;
const RING_HARD: f32 = 2.4;
/// How open a vowel must be for its ring to be what those say: the
/// first band of the vowel times its second, in hertz squared. A more
/// open vowel rings more by as much, a closed one less.
///
/// The ring was the same on every vowel. Measured on nine singers
/// holding a C5 loud, what lies between 3 and 3.7 kHz stands 13 to 15
/// dB under the note on « a », 20 to 23 on « o » and 26 to 28 on
/// « u », where the voice had 23 to 31 on all three: a mouth lets the
/// more of its top out the more open it is, and the first two bands
/// say how open.
const RING_OPEN: f32 = 355_000.0;

/// What sung softly leaves of the sharpness of a whole mouth's bands
/// from the third up, and of its air. Measured on four singers swelling
/// a note, what they have near 3 kHz is 10 to 20 dB lower sung softly
/// than sung loud, against the note, where the mouth as first built
/// lost 2 to 5 dB: it had one colour however it sang. Cords that barely
/// close damp what rings above them.
const MOUTH_SOFT: f32 = 0.12;
const AIR_SOFT: f32 = 0.3;
/// How many times its air a whole mouth has at full effort: measured on
/// the same singers on « a », what they have above 6 kHz sung loud
/// stood 15 dB over what the mouth had. It was twice this at first,
/// and from 4 kHz: on « u » and « o » that filled the hollow they have
/// near 2 kHz.
const AIR_HARD: f32 = 6.0;

/// The least a whole mouth makes up for what it adds. Its bands follow
/// one another, and a note that sits on the first comes out many times
/// louder than it went in.
const MOUTH_LEAST: f32 = 0.02;

/// One band of a mouth: where it is, in hertz, how strong against the
/// first, and how sharp.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Band {
    hertz: f32,
    gain: f32,
    sharp: f32,
}

/// The mouth, which a sound is passed through to be given a vowel. Laid
/// on a synthesiser's sound it is three narrow bands side by side, which
/// keep three slices of the sound and nothing else. The `voice` wave has
/// a whole one: five bands one after the other, as the throat, the mouth
/// and the lips follow one another, each as wide as a singer's. Nothing
/// is cut out between them, and how strong each band comes out follows
/// from where the others are, as it does in a mouth.
struct Mouth {
    bands: [Filter; MOUTH_BANDS],
    level: f32,
    vowel: Vowel,
    /// Who sings, and the note they sing: a singer's mouth is of their
    /// size, and opens as the note rises above its first band.
    singer: Singer,
    note: f32,
    /// Whether it is a whole mouth, the `voice` wave's.
    whole: bool,
    /// Its bands, how many of them there are, and where each is going: a
    /// singer's mouth moves from one shape to the next, and is set
    /// again every few frames while it does.
    places: [Band; MOUTH_BANDS],
    aims: [Band; MOUTH_BANDS],
    count: usize,
    moving: bool,
    wait: u32,
    easing: f32,
    /// For a whole mouth: what goes in, under where its air starts, and
    /// how fast that follows.
    under: f32,
    airing: f32,
    /// For a whole mouth: its ring, and how much of it there is, which
    /// follows how hard the voice sings.
    ring: Filter,
    ringing: f32,
    /// How many times its ring the vowel has, by how open it is, and
    /// where that is going as the mouth moves.
    open: f32,
    open_aim: f32,
    /// For a whole mouth: what how hard it sings leaves of its high
    /// bands' sharpness, and how many times its air it has.
    soft: f32,
    airy: f32,
    sample_rate: f32,
}

impl Mouth {
    fn new(vowel: Vowel, singer: Singer, whole: bool, sample_rate: f32) -> Self {
        let mut mouth = Self {
            bands: [0; MOUTH_BANDS].map(|_| Filter::default()),
            level: 1.0,
            vowel: Vowel::Off,
            singer,
            note: 0.0,
            whole,
            places: [Band::default(); MOUTH_BANDS],
            aims: [Band::default(); MOUTH_BANDS],
            count: 0,
            moving: false,
            wait: 0,
            easing: smoothing(MOUTH_GLIDE, sample_rate / MOUTH_EVERY as f32),
            under: 0.0,
            airing: 1.0 - (-TAU * MOUTH_AIR_FROM / sample_rate).exp(),
            ring: Filter::default(),
            ringing: RING_SOFT,
            open: 1.0,
            open_aim: 1.0,
            soft: 1.0,
            airy: 1.0,
            sample_rate,
        };
        mouth.set(vowel, sample_rate);
        mouth
    }

    /// The bands of the mouth's vowel as its singer shapes them on a
    /// note at `hertz`, and how many they are. With no singer they are
    /// the vowel's three, as written. A singer's are moved by the size
    /// of their mouth, or for a whole mouth are that singer's own five.
    /// And a singer's first band is never under the note: above it a
    /// band passes nothing of a note, so a singer going up opens the
    /// mouth to keep the first band on the note itself, and whatever
    /// that would leave too close above it is moved up as well.
    fn shape(&self, hertz: f32) -> Option<([Band; MOUTH_BANDS], usize)> {
        let mut bands = [Band::default(); MOUTH_BANDS];
        let mut wide = [0.0f32; MOUTH_BANDS];
        let count = if self.whole {
            let formants = self.singer.sung(self.vowel)?;
            for (index, (hertz, width)) in formants.into_iter().enumerate() {
                bands[index].hertz = hertz;
                bands[index].gain = 1.0;
                wide[index] = width;
            }
            formants.len()
        } else {
            let formants = self.vowel.formants()?;
            let size = self.singer.mouth();
            for (index, (hertz, gain)) in formants.into_iter().enumerate() {
                bands[index] = Band {
                    hertz: hertz * size,
                    gain,
                    sharp: VOWEL_SHARPNESS,
                };
            }
            formants.len()
        };
        let mut opened = [false; MOUTH_BANDS];
        let mut followed = false;
        if self.whole && count > 1 {
            let rise = over(self.vowel, hertz) * hertz - bands[0].hertz;
            let follows = follows(self.vowel);
            if rise > 0.0 && follows > 0.0 {
                bands[1].hertz += follows * rise;
                followed = true;
            }
        }
        if self.whole || self.singer != Singer::Off {
            let mut floor = if self.whole {
                over(self.vowel, hertz) * hertz
            } else {
                hertz
            };
            // Only the second band may come nearer the first than the
            // others are kept from one another, and only in a whole
            // mouth.
            let mut apart = if self.whole {
                nears(self.vowel, hertz)
            } else {
                MOUTH_APART
            };
            for (band, opened) in bands[..count].iter_mut().zip(&mut opened) {
                if band.hertz < floor {
                    band.hertz = floor;
                    floor = band.hertz * apart;
                    apart = MOUTH_APART;
                    *opened = true;
                } else {
                    floor = 0.0;
                }
            }
        }
        if self.whole {
            for (index, ((band, width), opened)) in
                bands.iter_mut().zip(wide).zip(opened).enumerate()
            {
                let sharpest = if index == 1 && followed {
                    MOUTH_FOLLOWED
                } else if opened {
                    MOUTH_OPENED
                } else {
                    MOUTH_SHARPEST
                };
                band.sharp = (band.hertz / width.max(1.0)).min(sharpest);
            }
        }
        Some((bands, count))
    }

    /// Puts the bands where the mouth is going, at once.
    fn arrive(&mut self) {
        self.places = self.aims;
        self.moving = false;
        for index in 0..self.count {
            self.settle(index);
        }
        self.rings();
        self.open = self.open_aim;
    }

    /// Sets one band where it is. The bands of a whole mouth from the
    /// third up are less sharp the more softly it sings.
    fn settle(&mut self, index: usize) {
        let place = self.places[index];
        let sharp = if self.whole && index >= 2 {
            (place.sharp * self.soft).max(0.7)
        } else {
            place.sharp
        };
        self.bands[index].set(place.hertz, sharp, self.sample_rate);
    }

    /// Tells a whole mouth how hard the voice sings, from 0 to 1.
    fn press(&mut self, effort: f32) {
        self.ringing = self.open * (RING_SOFT + (RING_HARD - RING_SOFT) * effort * effort);
        self.airy = AIR_SOFT + (AIR_HARD - AIR_SOFT) * effort;
        let soft = MOUTH_SOFT + (1.0 - MOUTH_SOFT) * effort;
        if self.whole && (soft - self.soft).abs() > 0.005 {
            self.soft = soft;
            for index in 2..self.count {
                self.settle(index);
            }
        }
    }

    /// Puts the ring of a whole mouth between its third band and its fourth.
    fn rings(&mut self) {
        if self.whole && self.count > 3 {
            let between = 0.5 * (self.places[2].hertz + self.places[3].hertz);
            self.ring.set(between, RING_SHARP, self.sample_rate);
            if let Some(bands) = self.singer.sung(self.vowel) {
                self.open_aim = bands[0].0 * bands[1].0 / RING_OPEN;
            }
        }
    }

    /// Changes the vowel. The bands keep what rings in them, so that a
    /// vowel changed under a held note is not a click.
    fn set(&mut self, vowel: Vowel, sample_rate: f32) {
        self.vowel = vowel;
        self.sample_rate = sample_rate;
        self.level = vowel_level(vowel);
        if let Some((aims, count)) = self.shape(self.note) {
            self.aims = aims;
            self.count = count;
            self.arrive();
        }
    }

    /// Has a singer's mouth take `vowel` for a note at `hertz`. `joined`
    /// says a note is still sounding: the mouth then moves to its new
    /// shape, as it does inside a word; after a silence it is there as
    /// the note starts.
    fn sing(&mut self, vowel: Vowel, hertz: f32, joined: bool) {
        self.vowel = vowel;
        self.tune(hertz);
        if joined {
            self.moving = true;
        } else {
            self.arrive();
        }
    }

    /// Moves the bands a little nearer the shape the mouth is going to.
    fn travel(&mut self) {
        let mut there = true;
        for index in 0..self.count {
            let (mut place, aim) = (self.places[index], self.aims[index]);
            place.hertz += (aim.hertz - place.hertz) * self.easing;
            place.gain += (aim.gain - place.gain) * self.easing;
            place.sharp += (aim.sharp - place.sharp) * self.easing;
            there &= (aim.hertz - place.hertz).abs() < MOUTH_THERE;
            self.places[index] = place;
            self.settle(index);
        }
        self.rings();
        self.open += (self.open_aim - self.open) * self.easing;
        if there {
            self.arrive();
        }
    }

    /// Sets the mouth's level for one note at `hertz`, so that the note
    /// is as loud with the vowel as without. How much of a note a mouth
    /// lets through depends on where its harmonics fall against the
    /// bands: a note whose fundamental sits in the first band passes
    /// nearly whole, one well under it loses most of itself. A single
    /// level for all notes leaves a high line several decibels above a
    /// low one. This works it out for the note: the strength of each
    /// harmonic of a sawtooth, with and without the bands.
    ///
    /// It is also told where the mouth is going for that note: a
    /// singer's bands depend on it. With no singer they are where they
    /// were, and nothing moves.
    fn tune(&mut self, hertz: f32) {
        self.note = hertz;
        let Some((aims, count)) = self.shape(hertz) else {
            return;
        };
        self.aims = aims;
        self.count = count;
        let (mut plain, mut sung) = (0.0f32, 0.0f32);
        let mut harmonic = 1.0f32;
        while harmonic * hertz < VOWEL_TOP && harmonic < 64.0 {
            let strength = 1.0 / (harmonic * harmonic);
            plain += strength;
            if self.whole {
                // One band after the other: what each lets through of
                // the harmonic, multiplied.
                let mut passed = 1.0f32;
                for band in &aims[..count] {
                    let at = harmonic * hertz / band.hertz;
                    let (along, across) = (1.0 - at * at, at / band.sharp);
                    passed /= along * along + across * across;
                }
                sung += strength * passed;
            } else {
                // The three bands are added as they stand, and between
                // two of them they pull opposite ways and cancel: each
                // is kept as its two parts, and only their sum is
                // measured.
                let (mut real, mut imaginary) = (0.0f32, 0.0f32);
                for band in &aims[..count] {
                    let (centre, gain) = (band.hertz, band.gain);
                    let at = harmonic * hertz / centre;
                    let (along, across) = (1.0 - at * at, at / VOWEL_SHARPNESS);
                    let size = along * along + across * across;
                    real += gain * across * across / size;
                    imaginary += gain * across * along / size;
                }
                sung += strength * (real * real + imaginary * imaginary);
            }
            harmonic += 1.0;
        }
        if sung > 0.0 {
            let least = if self.whole { MOUTH_LEAST } else { 0.5 };
            self.level = (plain / sung).sqrt().clamp(least, VOWEL_MOST);
        }
    }

    /// The sound through the mouth; as it is when there is no vowel.
    ///
    /// The level is given to the sound as it goes in, not as it comes
    /// out. A note is tuned while the one before still rings in the
    /// bands, and a level laid over what comes out moved that ringing
    /// with it, at once: a step of a third of full scale in one sample,
    /// heard as a crack in a line sung without a breath. Going in, the
    /// new level is the new note's alone; what is left of the note before
    /// dies away at the level it had, and the bands, which cannot jump,
    /// carry the one into the other. A held note is the same either way.
    fn tick(&mut self, input: f32) -> f32 {
        if self.vowel == Vowel::Off {
            return input;
        }
        if self.moving {
            self.wait += 1;
            if self.wait >= MOUTH_EVERY {
                self.wait = 0;
                self.travel();
            }
        }
        let input = self.level * input;
        if self.whole {
            let mut sound = input;
            for band in &mut self.bands[..self.count] {
                sound = band.tick(sound).low;
            }
            self.under += (input - self.under) * self.airing;
            let ring = self.ring.tick(input).band / RING_SHARP;
            return sound + self.ringing * ring + self.airy * MOUTH_AIR * (input - self.under);
        }
        let mut sum = 0.0;
        for (band, place) in self.bands.iter_mut().zip(self.places).take(self.count) {
            // Each band at its own strength at its centre, whatever its
            // sharpness.
            sum += place.gain * band.tick(input).band / VOWEL_SHARPNESS;
        }
        sum
    }
}

/// How loud a breath drawn at an `inhale` of 1 is, before the level of
/// its sound: set so that it comes out some twenty decibels under the
/// phrase it is drawn for, which is what was heard and kept on
/// 2026-12-03, written by hand in a sketch. Singers measured the same
/// day are 27 dB under for those loud enough to be found.
const INHALE_LEVEL: f32 = 0.042;

/// The level of a sound under which its breath falls with it: a voice
/// turned down to nothing does not breathe.
const INHALE_UNDER: f32 = 0.1;

/// The shares of a breath spent coming up and dying away, with what
/// is left between them held: air drawn in rises slowly and stops
/// short.
const INHALE_RISE: f32 = 0.45;
const INHALE_FALL: f32 = 0.15;

/// Where the top of a breath is taken away, in hertz: it is air in a
/// throat, not a hiss.
const INHALE_TOP: f32 = 6_000.0;

/// The note a breath's mouth is shaped for: low enough that the mouth
/// is not opened for it, as it is under a high note.
const INHALE_NOTE: f32 = 65.0;

/// The breath a voice draws before a phrase: noise and no note, through
/// a mouth of its own, the singer's, open as on an « a ». The breaths
/// heard and kept on 2026-12-03 were all through that one shape.
/// It is apart from the note's own path, which is silent between two
/// phrases and is left so.
struct Inhale {
    mouth: Mouth,
    top: Filter,
    chance: u32,
    /// Frames before it starts, frames it has left, and frames it
    /// lasts in all. Nothing left, and there is no breath.
    wait: u32,
    left: u32,
    span: u32,
}

impl Inhale {
    fn new(singer: Singer, sample_rate: f32) -> Self {
        Self {
            mouth: Mouth::new(Vowel::Off, singer, false, sample_rate),
            top: Filter::new(INHALE_TOP, 0.5, sample_rate),
            chance: 0x9e37_79b9,
            wait: 0,
            left: 0,
            span: 0,
        }
    }

    /// One frame of it, before its level.
    fn tick(&mut self) -> f32 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 17;
        self.chance ^= self.chance << 5;
        let white = self.chance as f32 / 2_147_483_648.0 - 1.0;
        let through = 1.0 - self.left as f32 / self.span as f32;
        self.left -= 1;
        let ease = |share: f32| 0.5 - 0.5 * (std::f32::consts::PI * share.clamp(0.0, 1.0)).cos();
        let shape = ease(through / INHALE_RISE) * ease((1.0 - through) / INHALE_FALL);
        let dulled = self.top.tick(white).low;
        shape * self.mouth.tick(dulled)
    }
}

struct Mono {
    /// For the `fm` wave: the furthest the note sounding may be bent,
    /// and the furthest its tine may be; and the tine's own oscillator.
    fm_room: f32,
    tine_room: f32,
    tine: Saw,
    /// For the `table` wave: the tables it is read from.
    waves: &'static Waves,
    patch: Patch,
    /// Where the piece puts each of the twelve notes.
    tuning: Tuning,
    sample_rate: f32,
    saw: Saw,
    /// The second oscillator, and how far either side of the note the two
    /// are tuned, as a ratio.
    second: Saw,
    spread: f32,
    /// The oscillators beyond the first two, for a patch that asks for
    /// more voices.
    more: [Saw; UNISON - 2],
    mouth: Mouth,
    /// The breath a voice draws before a phrase.
    air: Inhale,
    filter: Filter,
    pitch: f32,
    goal: f32,
    high: f32,
    lean: f32,
    glide: f32,
    /// For a voice: how hard its pitch is pulled to a note that follows
    /// another, in radians a frame, and whether the note in hand is
    /// such a one.
    link: f32,
    linked: bool,
    /// How fast the pitch of a linked note is moving, in hertz a frame.
    carried: f32,
    level: f32,
    peak: f32,
    hold: u32,
    age: u32,
    /// Frames since the note in hand started, slid into or not, and how
    /// many it was written to last: where a note is in its own length,
    /// for the swell.
    since: u32,
    span: u32,
    open: f32,
    /// What the filter is brought up to after a slide, and how fast; see
    /// [`SLID_OPEN`].
    lift: f32,
    lifting: f32,
    /// Whether the filter is still on its way open after a note started,
    /// and how fast it gets there; see `Patch::rising`.
    swelling: bool,
    rise: f32,
    closing: f32,
    attack: f32,
    release: f32,
    /// How much of what a note loses while it is held it has yet to
    /// lose, from `1` as it is struck towards `0`, and by how much that
    /// shrinks each frame; see `Patch::decay`.
    falling: f32,
    decay: f32,
    waver: f32,
    under: f32,
    /// Where the sway of the pulse's width is in its cycle.
    sway: f32,
    /// How many times higher than the first the second oscillator is
    /// tuned, when the patch gives it an interval.
    above: f32,
    /// Where the slow oscillator is in its cycle, and how deep it goes
    /// at this moment, which follows the patch's depth without jumping.
    turn: f32,
    deep: f32,
    easing: f32,
    /// By what ratio every pitch is raised, which follows the patch's
    /// `bend` a little behind: a curve moves the bend in small jumps,
    /// and the pitch must not be heard to climb in steps.
    raised: f32,
    raising: f32,
    /// How many frames a step of the piece lasts, once the piece has
    /// said: what a slow oscillator counted in steps keeps time by.
    /// Until then, and for a part the engine composes, it is `0` and
    /// the oscillator keeps to its `rate`.
    step_frames: f32,
    /// Where the slow oscillator's swing is, a moment behind what its
    /// shape says, for the shapes that have a corner; and how fast it
    /// comes round one.
    eased: f32,
    cornering: f32,
    /// The place a slow oscillator that steps at random holds for this
    /// turn, and what it draws the next from.
    held: f32,
    chance: u32,
    /// The state of the noise mixed into the sound.
    hiss: u32,
    /// Which of its vowels the next note takes, for a voice that goes
    /// from one to another.
    sung: usize,
    /// An unsteady pitch: the chance it is drawn from, where it wanders
    /// to and where it is, from `-1` to `1`, how many frames until it is
    /// sent elsewhere, and how far under itself a note that has just
    /// started still is, from `1` to `0`; and how fast each moves.
    nerve: u32,
    wander_aim: f32,
    wander: f32,
    wander_wait: u32,
    scoop: f32,
    wandering: f32,
    arriving: f32,
    /// The cords of the `voice` wave: what is left of the sound under
    /// its top and how fast that follows; the chance its unevenness is
    /// drawn from; a mood that moves over seconds, from `-1` to `1`,
    /// which its waver follows, and a tremor many times faster, which
    /// its pitch does; for each, where it is going, how many frames
    /// until it is sent elsewhere, and how fast it goes.
    tilt: f32,
    tilting: f32,
    /// What of a voice's cords lies under twice its note, and how much
    /// of the rest its waver adds or takes away right now.
    body: f32,
    bodying: f32,
    shimmer: f32,
    cord_chance: u32,
    mood: f32,
    mood_aim: f32,
    mood_wait: u32,
    mooding: f32,
    /// How deep its waver is right now against what is asked, from
    /// `-1` to `1`: sent somewhere new when the mood is, and apart
    /// from it.
    girth: f32,
    girth_aim: f32,
    tremor: f32,
    tremor_aim: f32,
    tremor_wait: u32,
    trembling: f32,
    /// The sway of a voice, between its wander and its waver, and how
    /// many times wider its waver makes both: 1 for any other sound.
    swerve: f32,
    swerve_aim: f32,
    swerve_wait: u32,
    swerving: f32,
    lively: f32,
    /// How much of its top a voice has got to since it last was silent,
    /// from 0 to 1.
    come: f32,
    /// A note waiting for its moment: frames, hertz, loudness, frames held,
    /// and whether it is slid into.
    next: Option<(u32, f32, f32, u32, bool)>,
}

impl Mono {
    fn new(patch: Patch, sample_rate: f32) -> Self {
        Self {
            sample_rate,
            saw: Saw::default(),
            // Started elsewhere in its cycle, so the two never coincide.
            second: Saw {
                phase: 0.37,
                bender: 0.0,
            },
            // Half the detune each way, so the note stays where it is.
            spread: 2f32.powf(patch.detune / 2400.0),
            // Each started elsewhere in its cycle: a wall of oscillators
            // that began together would begin as one loud one.
            more: [0.71, 0.13, 0.54, 0.89, 0.26].map(|phase| Saw { phase, bender: 0.0 }),
            mouth: Mouth::new(
                patch.vowel,
                patch.singer,
                patch.wave == Wave::Voice,
                sample_rate,
            ),
            air: Inhale::new(patch.singer, sample_rate),
            filter: Filter::new(patch.cutoff, patch.resonance, sample_rate),
            pitch: 110.0,
            goal: 110.0,
            high: (HIGH_FROM / 110.0).min(1.0),
            lean: (HIGH_FROM / 110.0).min(1.0).powf(HIGH_LEAN),
            link: LINK_RATE / sample_rate,
            linked: false,
            carried: 0.0,
            glide: if patch.glide > 0.0 {
                smoothing(patch.glide, sample_rate)
            } else {
                1.0
            },
            level: 0.0,
            peak: 0.0,
            hold: 0,
            age: 0,
            since: 0,
            span: 0,
            open: 0.0,
            lift: 0.0,
            lifting: smoothing(SLID_SECONDS, sample_rate),
            swelling: false,
            rise: if patch.rising > 0.0 {
                smoothing(patch.rising / SWELL_REACH, sample_rate)
            } else {
                1.0
            },
            closing: (-1.0 / (patch.closing * sample_rate)).exp(),
            attack: smoothing(patch.attack, sample_rate),
            release: smoothing(patch.release, sample_rate),
            falling: 1.0,
            decay: (-1.0 / (patch.decay * sample_rate)).exp(),
            waver: 0.0,
            under: 0.0,
            sway: 0.0,
            above: 2f32.powf(patch.interval / 12.0),
            turn: 0.0,
            deep: patch.depth,
            easing: smoothing(LFO_EASE, sample_rate),
            raised: 2f32.powf(patch.bend / 12.0),
            raising: smoothing(BEND_SLEW, sample_rate),
            step_frames: 0.0,
            eased: 0.0,
            cornering: smoothing(LFO_CORNER, sample_rate),
            held: 0.0,
            chance: LFO_CHANCE,
            hiss: 0x2545_F491,
            sung: 0,
            nerve: DRIFT_CHANCE,
            wander_aim: 0.0,
            wander: 0.0,
            wander_wait: 0,
            scoop: 0.0,
            wandering: smoothing(DRIFT_SLOW, sample_rate),
            arriving: smoothing(SCOOP_SECONDS, sample_rate),
            tilt: 0.0,
            tilting: 1.0,
            body: 0.0,
            bodying: 1.0,
            shimmer: 0.0,
            cord_chance: CORDS_CHANCE,
            mood: 0.0,
            mood_aim: 0.0,
            mood_wait: 0,
            mooding: smoothing(MOOD_SLOW, sample_rate),
            girth: 0.0,
            girth_aim: 0.0,
            tremor: 0.0,
            tremor_aim: 0.0,
            tremor_wait: 0,
            trembling: smoothing(TREMOR_SLOW, sample_rate),
            swerve: 0.0,
            swerve_aim: 0.0,
            swerve_wait: 0,
            swerving: smoothing(SWAY_SLOW, sample_rate),
            lively: 1.0,
            come: 0.0,
            next: None,
            fm_room: 0.0,
            tine_room: 0.0,
            // Started elsewhere in its cycle than the body.
            tine: Saw {
                phase: 0.61,
                bender: 0.0,
            },
            waves: waves(),
            patch,
            tuning: Tuning::EQUAL,
        }
    }

    /// Gives the synthesiser a chance of its own, so that two of them
    /// stepping at random do not step alike.
    fn drawing(mut self, which: u32) -> Self {
        self.chance = LFO_CHANCE ^ which.wrapping_mul(0x85EB_CA6B);
        self.nerve = DRIFT_CHANCE ^ (which + 1).wrapping_mul(0x9E37_79B9);
        self.cord_chance = CORDS_CHANCE ^ (which + 1).wrapping_mul(0xC2B2_AE35);
        self.draw();
        self
    }

    /// Draws the place a slow oscillator that steps at random holds for
    /// its next turn, from `-1` to `1`.
    fn draw(&mut self) {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 17;
        self.chance ^= self.chance << 5;
        self.held = self.chance as f32 / 2_147_483_648.0 - 1.0;
    }

    /// Tells the synthesiser how many frames a step of the piece lasts,
    /// and how many steps have gone by in this pass of its section. A
    /// slow oscillator counted in steps is put where that many steps
    /// bring it, at the start of its turn as a pass begins; one that
    /// keeps to its `rate` is left where it is.
    ///
    /// A voice that goes from vowel to vowel starts again from its
    /// first as a pass begins: the vowels fall on the same notes each
    /// time a section comes round.
    fn keep_time(&mut self, step_frames: f32, into: f32) {
        self.step_frames = step_frames;
        if into == 0.0 {
            self.sung = 0;
        }
        if self.patch.turn > 0.0 {
            self.turn = (into / self.patch.turn.max(LFO_FASTEST)).fract();
            self.draw();
        }
    }

    /// Tells the synthesiser that a step of the piece now lasts so many
    /// frames, inside a section whose tempo moves. A slow oscillator
    /// counted in steps goes on from where it is, at the new pace.
    fn pace(&mut self, step_frames: f32) {
        self.step_frames = step_frames;
    }

    /// Changes how the synthesiser is set, while it plays.
    fn set_patch(&mut self, patch: Patch) {
        let fresh = Self::new(patch, self.sample_rate);
        self.glide = fresh.glide;
        self.closing = fresh.closing;
        self.attack = fresh.attack;
        self.release = fresh.release;
        self.decay = fresh.decay;
        self.spread = fresh.spread;
        self.above = fresh.above;
        self.rise = fresh.rise;
        let whole = patch.wave == Wave::Voice;
        if patch.vowel != self.patch.vowel
            || patch.singer != self.patch.singer
            || whole != self.mouth.whole
        {
            self.mouth.singer = patch.singer;
            self.mouth.whole = whole;
            self.mouth.set(patch.vowel, self.sample_rate);
            self.mouth.tune(self.goal);
        }
        self.air.mouth.singer = patch.singer;
        self.patch = patch;
    }

    /// Whether its mouth is a singer's, which moves: it has someone to
    /// sing, or more than one vowel.
    fn sings(&self) -> bool {
        self.patch.vowel != Vowel::Off
            && (self.patch.singer != Singer::Off
                || self.patch.after[0] != Vowel::Off
                || self.patch.wave == Wave::Voice)
    }

    /// The vowel the note that starts takes: the patch's, then each of
    /// those after it, and round again.
    fn vowel(&mut self) -> Vowel {
        let more = self
            .patch
            .after
            .iter()
            .take_while(|vowel| **vowel != Vowel::Off)
            .count();
        let place = self.sung.min(more);
        self.sung = (place + 1) % (more + 1);
        if place == 0 {
            self.patch.vowel
        } else {
            self.patch.after[place - 1]
        }
    }

    /// Draws a breath, `late` seconds from now and for `seconds`. A
    /// sound that asks for none draws none.
    fn inhale(&mut self, seconds: f64, late: f64) {
        let frames = |seconds: f64| (seconds.max(0.0) * f64::from(self.sample_rate)) as u32;
        let span = frames(seconds);
        if self.patch.inhale <= 0.0 || span == 0 {
            return;
        }
        self.air.mouth.sing(Vowel::A, INHALE_NOTE, false);
        self.air.wait = frames(late);
        self.air.left = span;
        self.air.span = span;
    }

    /// One frame: the note, and the breath drawn between two phrases.
    fn tick(&mut self, brightness: f32) -> f32 {
        let sung = self.sung_frame(brightness);
        if self.air.left == 0 {
            return sung;
        }
        // A breath is as loud before a soft phrase as before a loud
        // one, as singers' are, measured: what the level of the sound
        // will make of it is taken away beforehand.
        let level = self.patch.level.max(INHALE_UNDER);
        sung + INHALE_LEVEL * self.patch.inhale / level * self.air.tick()
    }

    /// Moves what is uneven in a voice by one frame: its mood, sent
    /// somewhere new a couple of times a second and slow to get there,
    /// and its tremor, sent somewhere new many times a second.
    fn humour(&mut self) {
        let mut draw = || {
            self.cord_chance ^= self.cord_chance << 13;
            self.cord_chance ^= self.cord_chance >> 17;
            self.cord_chance ^= self.cord_chance << 5;
            self.cord_chance as f32 / 2_147_483_648.0 - 1.0
        };
        if self.mood_wait == 0 {
            self.mood_aim = draw();
            self.girth_aim = draw();
            self.mood_wait = (MOOD_EVERY * self.sample_rate) as u32;
        } else {
            self.mood_wait -= 1;
        }
        if self.tremor_wait == 0 {
            self.tremor_aim = draw();
            self.tremor_wait = (TREMOR_EVERY * self.sample_rate) as u32;
        } else {
            self.tremor_wait -= 1;
        }
        if self.swerve_wait == 0 {
            self.swerve_aim = draw();
            self.swerve_wait = (SWAY_EVERY * self.sample_rate) as u32;
        } else {
            self.swerve_wait -= 1;
        }
        self.mood += (self.mood_aim - self.mood) * self.mooding;
        self.girth += (self.girth_aim - self.girth) * self.mooding;
        self.tremor += (self.tremor_aim - self.tremor) * self.trembling;
        self.swerve += (self.swerve_aim - self.swerve) * self.swerving;
    }

    /// By what ratio an unsteady pitch stands from its note right now.
    /// It wanders slowly either side, towards a place drawn again a few
    /// times a second, and a note just started is still on its way up.
    fn unsteady(&mut self) -> f32 {
        if self.wander_wait == 0 {
            self.nerve ^= self.nerve << 13;
            self.nerve ^= self.nerve >> 17;
            self.nerve ^= self.nerve << 5;
            self.wander_aim = self.nerve as f32 / 2_147_483_648.0 - 1.0;
            self.wander_wait = (DRIFT_EVERY * self.sample_rate) as u32;
        } else {
            self.wander_wait -= 1;
        }
        self.wander += (self.wander_aim - self.wander) * self.wandering;
        self.scoop -= self.scoop * self.arriving;
        // A voice sways as well, and both are wider under a waver; for
        // any other sound the sway is nothing and the width is one.
        let astray = (DRIFT_CENTS * self.wander + SWAY_CENTS * self.swerve) * self.lively;
        let cents = self.patch.drift * (astray - SCOOP_CENTS * self.scoop);
        // Near enough two to the power of that many twelve-hundredths
        // of an octave, for so few cents.
        1.0 + cents * (std::f32::consts::LN_2 / 1200.0)
    }

    /// Where the note in hand is in its swell, from 0 to 1, and how much
    /// of the patch's swell it takes: none for a short note, all of it
    /// for one of [`BLOOM_LONG`] seconds or more.
    fn bloom(&self) -> (f32, f32) {
        if self.patch.swell <= 0.0 || self.span == 0 {
            return (1.0, 0.0);
        }
        let through = (self.since as f32 / self.span as f32).min(1.0);
        // Fullest a little past the middle, as a bow or a breath is.
        let bloom = (std::f32::consts::PI * through.powf(BLOOM_LATE))
            .sin()
            .max(0.0);
        let long = (self.span as f32 / (BLOOM_LONG * self.sample_rate)).min(1.0);
        (bloom, self.patch.swell * long)
    }

    /// Starts a note. With `slide`, and if a note is still sounding, the
    /// pitch travels to the new note instead of jumping to it.
    fn play(&mut self, note: i32, velocity: f32, seconds: f64, late: f64, slide: bool) {
        let frames = |seconds: f64| (seconds.max(0.0) * f64::from(self.sample_rate)) as u32;
        self.next = Some((
            frames(late),
            hertz(note) * self.tuning.bend(note),
            velocity,
            frames(seconds),
            slide,
        ));
    }

    fn sung_frame(&mut self, brightness: f32) -> f32 {
        if let Some((wait, hz, velocity, hold, slide)) = self.next {
            if wait == 0 {
                // A note starts on pitch unless it is slid into, and there
                // is a note sounding to slide from.
                //
                // A voice never jumps from a note still sounding to the
                // next: it carries its pitch there, and its waver with
                // it, whether or not the note is marked.
                let sounding = self.level >= 0.01;
                self.linked = self.patch.wave == Wave::Voice && sounding && !slide;
                let slid = (slide || self.linked) && sounding;
                if !slid {
                    self.pitch = hz;
                    self.age = 0;
                }
                self.goal = hz;
                self.high = (HIGH_FROM / hz).min(1.0);
                self.lean = self.high.powf(HIGH_LEAN);
                if self.sings() {
                    let (vowel, joined) = (self.vowel(), self.level >= 0.01);
                    self.mouth.sing(vowel, hz, joined);
                } else {
                    self.mouth.tune(hz);
                }
                // A voice comes up to a note it does not slide into.
                if !slid {
                    self.scoop = 1.0;
                }
                self.peak = velocity;
                self.hold = hold;
                self.since = 0;
                self.span = hold;
                // A note slid into is the note before, carried on: its
                // filter is not struck open again. Opening it while the
                // pitch travels is a wah, and is heard as a quack. A
                // synthesiser set not to glide has nothing to carry on,
                // and strikes every note.
                if slid && (self.patch.glide > 0.0 || self.linked) {
                    // Nor does its level start to fall again: it goes
                    // on falling from where the note before left it.
                    //
                    // But its filter is not left where the note before let it
                    // fall either: after a long note the filter has all
                    // but closed, and the note slid into would arrive
                    // dull and stay behind the others. It is brought up
                    // slowly instead, as a player leans into a note.
                    self.lift = SLID_OPEN;
                } else if self.patch.rising > 0.0 {
                    // Not struck open but opened, from wherever it is: a
                    // swell rather than a pluck.
                    self.swelling = true;
                    self.lift = 0.0;
                    self.falling = 1.0;
                } else {
                    self.open = 1.0;
                    self.lift = 0.0;
                    self.falling = 1.0;
                }
                self.next = None;
            } else {
                self.next = Some((wait - 1, hz, velocity, hold, slide));
            }
        }
        // The slow oscillator turns whether a note sounds or not: it
        // belongs to the piece, not to the note. `swing` is where it is,
        // from -1 to 1, already scaled by its depth.
        let moved = self.patch.lfo;
        let swing = if moved == Lfo::Off {
            0.0
        } else {
            // Counted in steps it keeps the piece's time, whatever the
            // tempo; otherwise its own, in turns a second.
            let pace = if self.patch.turn > 0.0 && self.step_frames > 0.0 {
                1.0 / (self.patch.turn.max(LFO_FASTEST) * self.step_frames)
            } else {
                self.patch.rate / self.sample_rate
            };
            let turned = self.turn + pace;
            if turned >= 1.0 {
                self.draw();
            }
            self.turn = turned.fract();
            self.deep += (self.patch.depth - self.deep) * self.easing;
            // The round shape is where it is. The others have a corner,
            // and are followed a moment behind.
            let cornered = match self.patch.lfo_shape {
                LfoShape::Sine => None,
                LfoShape::Square => Some(if self.turn < 0.5 { 1.0 } else { -1.0 }),
                LfoShape::Fall => Some(1.0 - 2.0 * self.turn),
                LfoShape::Rise => Some(2.0 * self.turn - 1.0),
                LfoShape::Random => Some(self.held),
            };
            match cornered {
                None => self.deep * (self.turn * TAU).sin(),
                Some(place) => {
                    self.eased += (place - self.eased) * self.cornering;
                    self.deep * self.eased
                }
            }
        };
        // How far above the top of the middle register the note is: `1`
        // up to there, less and less above. Four things follow it, all to
        // keep a short high note from being a bleep: it rises more
        // slowly, its filter opens less, its two oscillators beat no
        // faster than lower down, and it is leant back in level.
        let high = self.high;
        if self.hold > 0 {
            self.hold -= 1;
            // A note held at less than its level falls to there from
            // where it was struck, and rises towards wherever that has
            // got to. One held at all of it is asked nothing more.
            let aim = if self.patch.sustain < 1.0 {
                self.falling *= self.decay;
                let kept = self.patch.sustain + (1.0 - self.patch.sustain) * self.falling;
                self.peak * kept
            } else {
                self.peak
            };
            self.level += (aim - self.level) * self.attack * high;
        } else {
            self.level -= self.level * self.release;
            if self.level < 1e-5 {
                self.level = 0.0;
                // A silent voice loses the top it had come to.
                self.come = (self.come - 1.0 / (TOP_GOES * self.sample_rate)).max(0.0);
                return 0.0;
            }
        }
        if self.linked {
            let pull = self.link * self.link * (self.goal - self.pitch);
            self.carried += pull - 2.0 * LINK_DAMPING * self.link * self.carried;
            self.pitch += self.carried;
        } else {
            self.carried = 0.0;
            self.pitch += (self.goal - self.pitch) * self.glide;
        }
        if self.swelling {
            // Aimed a little past fully open, so that it gets there in
            // the time asked rather than only ever nearer.
            self.open += (SWELL_AIM - self.open) * self.rise;
            if self.open >= 1.0 {
                self.open = 1.0;
                self.swelling = false;
            }
        } else {
            self.open *= self.closing;
            if self.lift > self.open {
                self.open += (self.lift - self.open) * self.lifting;
            }
            self.lift *= self.closing;
        }
        self.age = self.age.saturating_add(1);
        self.since = self.since.saturating_add(1);
        // The waver comes in once the note has been held a while.
        let onset = self.patch.vibrato_delay.max(0.01) * self.sample_rate;
        let held = (self.age as f32 / onset).min(1.0);
        self.waver = (self.waver + self.patch.vibrato_rate / self.sample_rate).fract();
        // The swell: where the note is in its own length, from 0 at its
        // ends to 1 past its middle, and how much of it this note takes.
        let (bloom, swell) = self.bloom();
        // A voice: how hard it sings right now, from 0 to 1, which is
        // its level as the note, the swell and the piece make it. And
        // its waver is a singer's, now a little faster, now slower,
        // now shallower, now deeper, on a pitch that trembles.
        let sung = self.patch.wave == Wave::Voice;
        let effort = if sung {
            self.humour();
            let leant = 1.0 - BLOOM_DEPTH * swell * (1.0 - bloom);
            // While the note is held it is as hard as it was asked for,
            // not as loud as it has got to: one whose colour follows
            // its level all the way up starts as a flute's.
            let strength = if self.hold > 0 {
                self.peak.max(self.level)
            } else {
                self.level
            };
            // And the top of a voice comes after its body once it has
            // been silent: it comes while a note sounds and goes while
            // none does, more slowly, so that a syllable let go for an
            // instant starts with nearly the top the last one had.
            let step = if self.level >= 0.01 {
                1.0 / (TOP_COMES * self.sample_rate)
            } else {
                -1.0 / (TOP_GOES * self.sample_rate)
            };
            self.come = (self.come + step).clamp(0.0, 1.0);
            let come = TOP_STARTS + (1.0 - TOP_STARTS) * self.come;
            (strength * self.patch.level * leant).clamp(0.0, 1.0) * come
        } else {
            0.0
        };
        let bend = if sung {
            let more = VIBRATO_UNEVEN * self.mood * self.patch.vibrato_rate / self.sample_rate;
            self.waver = (self.waver + more).rem_euclid(1.0);
            let deep = 1.0 - VIBRATO_UNEVEN_DEPTH * self.girth;
            self.lively = 1.0 + SWAY_WAVER * self.patch.vibrato * held;
            let astray = self.patch.vibrato * held * deep * (self.waver * TAU).sin();
            self.shimmer = WAVER_TOP * astray;
            let waver = 1.0 + astray;
            waver * (1.0 + TREMOR_CENTS * self.tremor * (std::f32::consts::LN_2 / 1200.0))
        } else if self.patch.vibrato == 0.0 {
            1.0
        } else {
            1.0 + self.patch.vibrato * held * (self.waver * TAU).sin()
        };
        let bend = if moved == Lfo::Pitch {
            bend * (1.0 + LFO_BEND * swing)
        } else {
            bend
        };
        let bend = if self.patch.drift > 0.0 {
            bend * self.unsteady()
        } else {
            bend
        };
        if sung && self.age % 8 == 1 {
            // The top of a voice: from just above the note when it is
            // sung softly up to [`CORDS_OPEN`] at full strength.
            let soft = self.pitch + CORDS_SOFT;
            let top = soft * (CORDS_OPEN / soft).max(1.0).powf(effort);
            self.tilting = 1.0 - (-TAU * top / self.sample_rate).exp();
            let from = WAVER_TOP_FROM * self.pitch;
            self.bodying = 1.0 - (-TAU * from / self.sample_rate).exp();
            self.mouth.press(effort);
        }
        if self.age % 8 == 1 {
            let hz = self.patch.cutoff * (1.0 + self.patch.opening * self.open * high) * brightness;
            // A note that swells brightens as it does, half an octave
            // either side at the most.
            let hz = if swell == 0.0 {
                hz
            } else {
                hz * (swell * (bloom - 0.5)).exp2()
            };
            // A filter that follows the note is as open, against the
            // note, at the top of the keyboard as at the bottom.
            let hz = if self.patch.track > 0.0 {
                (hz * (self.pitch / MIDDLE_C).powf(self.patch.track)).min(0.45 * self.sample_rate)
            } else {
                hz
            };
            let hz = if moved == Lfo::Cutoff {
                (hz * (LFO_OCTAVES * swing).exp2()).max(LFO_FLOOR)
            } else {
                hz
            };
            self.filter.set(hz, self.patch.resonance, self.sample_rate);
            if self.patch.wave == Wave::Fm {
                let step = self.pitch / self.sample_rate;
                self.fm_room = fm_room(step, self.patch.ratio);
                self.tine_room = fm_room(step, TINE_RATIO);
            }
        }
        // A patch that bends nothing asks nothing: its notes are where
        // they are written.
        let bend = if self.patch.bend != 0.0 || self.raised != 1.0 {
            let aim = 2f32.powf(self.patch.bend / 12.0);
            self.raised += (aim - self.raised) * self.raising;
            // Close enough is there: it does not creep for ever.
            if (self.raised - aim).abs() < 1e-6 {
                self.raised = aim;
            }
            bend * self.raised
        } else {
            bend
        };
        let step = self.pitch * bend / self.sample_rate;
        // The shape, and for a pulse its width, which may sway.
        let shape = self.patch.wave;
        let mut width = self.patch.width;
        if self.patch.pwm > 0.0 {
            self.sway = (self.sway + PWM_HERTZ / self.sample_rate).fract();
            width = (width + self.patch.pwm * (self.sway * TAU).sin()).clamp(0.05, 0.95);
        }
        if moved == Lfo::Width {
            width = (width + LFO_WIDTH * swing).clamp(0.05, 0.95);
        }
        // For the `fm` wave: how far the note is bent right now. All of
        // it at the strike, and what the patch's `bark` leaves of it as
        // the filter closes; more of it the harder the note was struck.
        let (ratio, index) = if shape == Wave::Fm {
            let touch = FM_TOUCH + (1.0 - FM_TOUCH) * self.peak.min(1.0);
            let rung = 1.0 - self.patch.bark * (1.0 - self.open.min(1.0));
            (
                self.patch.ratio,
                (self.patch.index * touch * rung).min(self.fm_room),
            )
        } else {
            (1.0, 0.0)
        };
        // For the `table` wave: where it is read right now, which the
        // slow oscillator may move, for every note alike, and each note
        // for itself as it opens and closes.
        let place = if moved == Lfo::Scan {
            self.patch.scan + LFO_SCAN * swing
        } else {
            self.patch.scan
        };
        let place = if self.patch.travel != 0.0 {
            place + self.patch.travel * self.open.min(1.0)
        } else {
            place
        };
        let voicing = Voicing {
            ratio,
            index,
            waves: self.waves,
            table: self.patch.table,
            place,
        };
        let wave = if self.patch.interval != 0.0 {
            // The second oscillator stands an interval above the first,
            // or below it: a fifth, an octave. The detune, if there is
            // one, is then all on the second, and the note stays the
            // first one's.
            let apart = 1.0 + (self.spread * self.spread - 1.0) * high;
            TWO_AS_ONE
                * (self.saw.voiced(step, shape, width, &voicing)
                    + self
                        .second
                        .voiced(step * self.above * apart, shape, width, &voicing))
        } else if self.patch.detune > 0.0 && self.patch.voices >= 2.5 {
            // A wall of them, spread evenly from one end of the detune to
            // the other. Two beat against each other; seven no longer
            // beat, they shimmer, each pair at its own pace. They are
            // brought closer above the middle register, as two are.
            let voices = (self.patch.voices.round() as usize).min(UNISON);
            let reach = (self.spread - 1.0) * high;
            let mut sum = 0.0;
            for (index, uneven) in UNEVEN.into_iter().enumerate().take(voices) {
                // From -1 to 1 across the wall, and not quite evenly:
                // evenly spaced, they would all come back together at
                // once, again and again, and pulse harder than two do.
                let even = 2.0 / (voices - 1) as f32;
                let off = if index + 1 == voices { 0.0 } else { uneven };
                let place = even * index as f32 - 1.0 + even * off;
                let tuned = step * (1.0 + place * reach);
                sum += match index {
                    0 => self.saw.voiced(tuned, shape, width, &voicing),
                    1 => self.second.voiced(tuned, shape, width, &voicing),
                    more => self.more[more - 2].voiced(tuned, shape, width, &voicing),
                };
            }
            // As loud as one, as two are.
            sum / (voices as f32).sqrt()
        } else if self.patch.detune > 0.0 && self.patch.voices >= 1.5 {
            // Two sawtooths a few cents either side of the note. They beat
            // slowly against each other, and that beating is the body of
            // the sound. A detune in cents beats twice as fast an octave
            // up: left alone, a slow swell in the middle of the keyboard
            // is a nervous flutter at the top, and a short high note is
            // nothing else. So above the middle register the two are
            // brought closer, and beat no faster than they did there.
            let spread = 1.0 + (self.spread - 1.0) * high;
            TWO_AS_ONE
                * (self.saw.voiced(step / spread, shape, width, &voicing)
                    + self.second.voiced(step * spread, shape, width, &voicing))
        } else {
            self.saw.voiced(step, shape, width, &voicing)
        };
        // The cords of a voice let less of their top through the more
        // softly they sing.
        let wave = if sung {
            self.tilt += (wave - self.tilt) * self.tilting;
            // And more of it as the waver takes the pitch up, less as
            // it brings it down.
            self.body += (self.tilt - self.body) * self.bodying;
            self.tilt + self.shimmer * (self.tilt - self.body)
        } else {
            wave
        };
        // The breath: noise, mixed in before the filter so that the
        // filter shapes it with the rest. A voice's comes in puffs, one
        // each time the cords open, and there is more of it the more
        // softly it sings.
        let wave = if self.patch.noise > 0.0 {
            self.hiss ^= self.hiss << 13;
            self.hiss ^= self.hiss >> 17;
            self.hiss ^= self.hiss << 5;
            let white = self.hiss as f32 / 2_147_483_648.0 - 1.0;
            if sung {
                let puff = 0.5 + 0.5 * (self.saw.phase * TAU).cos();
                let breathy = BREATH_SOFT + (1.0 - BREATH_SOFT) * effort;
                wave + NOISE_LEVEL * self.patch.noise * breathy * puff * white
            } else {
                wave + NOISE_LEVEL * self.patch.noise * white
            }
        } else {
            wave
        };
        // The sub: a pure tone an octave under the note, past the filter.
        self.under = (self.under + 0.5 * step).fract();
        let sub = if self.patch.sub == 0.0 {
            0.0
        } else {
            self.patch.sub * (self.under * TAU).sin()
        };
        // At equal strength a high note pierces: it is leant back a
        // little, as a player's hand does going up the keyboard.
        // A fuzz comes before the filter: the oscillators are cut flat
        // together, and the filter is given what came of it.
        let wave = if self.patch.bite == Bite::Fuzz && self.patch.drive > 0.0 {
            let push = 1.0 + FUZZ_PUSH * self.patch.drive;
            (push * wave).clamp(-1.0, 1.0) / (1.0 + FUZZ_EVEN * self.patch.drive)
        } else {
            wave
        };
        let passed = self.filter.tick(wave);
        let passed = match self.patch.filter {
            Pass::Low => passed.low,
            Pass::Band => BAND_LEVEL * passed.band,
            Pass::High => passed.high,
        };
        // The vowel comes after the filter: the filter is the throat,
        // which says how bright the voice is, and this is the mouth.
        let passed = self.mouth.tick(passed);
        // Driven: pushed into a curve that flattens its peaks, which
        // adds harmonics the filter had taken away.
        let passed = if self.patch.drive > 0.0 {
            let drive = self.patch.drive;
            match self.patch.bite {
                Bite::Soft => {
                    let push = 1.0 + DRIVE_PUSH * drive;
                    (push * passed).tanh() / (1.0 + DRIVE_EVEN * drive)
                }
                // Already driven, before the filter.
                Bite::Fuzz => passed,
                Bite::Fold => {
                    let push = 1.0 + FOLD_PUSH * drive;
                    (push * passed).sin() / (1.0 + FOLD_EVEN * drive)
                }
            }
        } else {
            passed
        };
        // A tremolo only ever takes away: full at the top of the swing,
        // down by the depth at the bottom, to silence at `1`.
        let tremolo = if moved == Lfo::Level {
            1.0 - 0.5 * (self.deep - swing)
        } else {
            1.0
        };
        // A swell only ever takes away, as a tremolo does: the note is
        // at its written level where it is fullest.
        let leant = 1.0 - BLOOM_DEPTH * swell * (1.0 - bloom);
        let lean = self.lean;
        // The tine: struck with the note and past the filter, which sits
        // under the note and would take it away. It dies twice as fast
        // as the brightness of the body falls, and a harder strike rings
        // it harder. A patch without one adds nothing, not even a zero.
        if shape == Wave::Fm && self.patch.tine > 0.0 {
            let touch = FM_TOUCH + (1.0 - FM_TOUCH) * self.peak.min(1.0);
            let rung = self.open.min(1.0);
            let index = (TINE_INDEX * touch).min(self.tine_room);
            let tine = self.tine.bent(step, TINE_RATIO, index);
            let tine = TINE_LEVEL * self.patch.tine * touch * rung * rung * tine;
            return (passed * lean + sub + tine * lean) * self.level * tremolo * leant;
        }
        (passed * lean + sub) * self.level * tremolo * leant
    }
}

/// One drum of the rhythm box, synthesised.
pub(crate) struct Box1 {
    sample_rate: f32,
    noise: Noise,
    band: Filter,
    phase: f32,
    age: u32,
    level: f32,
    wait: Option<(u32, f32)>,
    drum: Drum,
    /// Which box it is: the usual one, the long low one, the dry one, or
    /// one of the two that hit.
    kit: DrumKit,
    /// For the open hat: the frames until the closed hat falls and
    /// closes it, whether it is being closed, and how much of it is
    /// left once it is. A hat is open or closed, not both.
    closing: Option<u32>,
    closed: bool,
    left: f32,
    damping: f32,
}

/// How a drum of the rhythm box is made, for one of its variants: the
/// seconds its body takes to die, the pitch it falls to and the pitch it
/// falls from above that, in hertz, the seconds that fall takes, and how
/// loud it is beside the usual box.
struct Shape {
    fall: f32,
    hertz: f32,
    drop: f32,
    drop_fall: f32,
    level: f32,
}

/// The seconds after which a drum of the box is silent, whatever the box.
const BOX_SECONDS: f32 = 2.5;
/// A cymbal rings for longer than that: it is silent after so many times
/// the seconds it takes to die.
const CRASH_RINGS: f32 = 7.0;
/// A clap is hands that do not land together: bursts of noise this many
/// seconds apart, each this long in dying, for this long before the tail.
const CLAP_EVERY: f32 = 0.011;
const CLAP_BURST: f32 = 0.005;
const CLAP_SPREAD: f32 = 0.033;
/// The seconds an open hat takes to be damped once the closed one falls.
const HAT_CLOSES: f32 = 0.012;

/// What a box that hits adds to its kick and to its snare, and the other
/// boxes have none of. What a drum's own drive would add is not here: the
/// drive of the drums cuts a stroke flat already.
///
/// For a kick: how many hertz above its fall it starts, which is down at
/// once and is heard as the click of the beater, and the seconds its body
/// holds before it dies away. For a snare: how loud the stroke itself is,
/// a burst of noise that no filter rounds; and, where a gate holds the
/// drum up as a room would and then shuts it, the seconds until it shuts
/// and how loud the noise is held meanwhile. A snare held at nothing has
/// no gate.
struct Hit {
    snap: f32,
    hold: f32,
    held: f32,
}

/// The seconds the click of a kick takes to come down, and the stroke of
/// a snare to be over.
const SNAP_SECONDS: f32 = 0.002;
/// The seconds the tone of a snare that hits takes to settle on its
/// pitch, and how loud that tone is beside its noise.
const SNARE_SETTLES: f32 = 0.012;
const SNARE_TONE: f32 = 0.5;
/// How much of what is above its band the stroke of such a snare lets
/// through: the crack. What a gate holds up has none of it.
const SNARE_BRIGHT: f32 = 0.6;
/// The seconds a gate takes to shut.
const GATE_SHUTS: f32 = 0.012;

fn hit(kit: DrumKit, drum: Drum) -> Option<Hit> {
    let hit = |snap, hold, held| Some(Hit { snap, hold, held });
    match (kit, drum) {
        (DrumKit::Hard, Drum::Kick) => hit(2400.0, 0.02, 0.0),
        (DrumKit::Hard, Drum::Snare) => hit(0.5, 0.0, 0.0),
        (DrumKit::Gated, Drum::Kick) => hit(1600.0, 0.06, 0.0),
        (DrumKit::Gated, Drum::Snare) => hit(0.5, 0.16, 0.6),
        _ => None,
    }
}

fn shape(kit: DrumKit, drum: Drum) -> Shape {
    let shape = |fall, hertz, drop, drop_fall, level| Shape {
        fall,
        hertz,
        drop,
        drop_fall,
        level,
    };
    match (kit, drum) {
        // A clap, an open hat and a cymbal are noise, as the hat is, and
        // have no pitch to fall to: only the seconds their tail takes
        // to die, long, short or as usual, and how loud they are.
        // The levels are set by measure: a clap as loud as its box's
        // snare over its first tenth of a second, an open hat and a
        // cymbal a little over it, which ring where it does not.
        (DrumKit::Deep, Drum::Clap) => shape(0.14, 0.0, 0.0, 0.0, 1.1),
        (DrumKit::Dry, Drum::Clap) => shape(0.03, 0.0, 0.0, 0.0, 1.0),
        (_, Drum::Clap) => shape(0.07, 0.0, 0.0, 0.0, 1.0),
        (DrumKit::Deep, Drum::Open) => shape(0.4, 0.0, 0.0, 0.0, 0.6),
        (DrumKit::Dry, Drum::Open) => shape(0.09, 0.0, 0.0, 0.0, 0.8),
        (_, Drum::Open) => shape(0.22, 0.0, 0.0, 0.0, 0.7),
        (DrumKit::Deep, Drum::Crash) => shape(1.5, 0.0, 0.0, 0.0, 0.55),
        (DrumKit::Dry, Drum::Crash) => shape(0.35, 0.0, 0.0, 0.0, 0.65),
        (_, Drum::Crash) => shape(0.9, 0.0, 0.0, 0.0, 0.6),
        // Long and low: a kick that hums on under the bar, a snare that
        // is more thud than crack, a hat that breathes.
        (DrumKit::Deep, Drum::Kick) => shape(0.42, 37.0, 55.0, 0.06, 0.85),
        (DrumKit::Deep, Drum::Snare) => shape(0.13, 150.0, 0.0, 0.1, 0.9),
        (DrumKit::Deep, _) => shape(0.04, 0.0, 0.0, 0.0, 0.8),
        // Dry: every drum over almost as it starts.
        (DrumKit::Dry, Drum::Kick) => shape(0.055, 52.0, 120.0, 0.014, 1.15),
        (DrumKit::Dry, Drum::Snare) => shape(0.03, 220.0, 0.0, 0.02, 1.1),
        (DrumKit::Dry, _) => shape(0.008, 0.0, 0.0, 0.0, 1.1),
        // Struck hard: a kick that falls from high and fast, a snare
        // whose tone falls onto its pitch. What else makes them hit is
        // in `hit`; their other drums are the usual box's.
        (DrumKit::Hard, Drum::Kick) => shape(0.09, 50.0, 170.0, 0.022, 1.0),
        (DrumKit::Hard, Drum::Snare) => shape(0.055, 185.0, 120.0, 0.05, 0.7),
        // The same strokes, big: a kick that holds for longer and is
        // then soon gone, and a snare whose own noise is soon over,
        // under what the gate holds up.
        (DrumKit::Gated, Drum::Kick) => shape(0.07, 46.0, 150.0, 0.03, 1.0),
        (DrumKit::Gated, Drum::Snare) => shape(0.05, 170.0, 130.0, 0.07, 0.7),
        (_, Drum::Kick) => shape(0.12, 45.0, 85.0, 0.03, 1.0),
        (_, Drum::Snare) => shape(0.06, 190.0, 0.0, 0.04, 1.0),
        (_, _) => shape(0.018, 0.0, 0.0, 0.0, 1.0),
    }
}

impl Box1 {
    pub(crate) fn new(drum: Drum, rng: &mut Rng, sample_rate: f32) -> Self {
        // Where its noise is taken from, and how sharply: the body of a
        // snare, the narrower one of a clap, the top of a hat, and a
        // cymbal's, which starts lower than a hat's.
        let (hz, sharp) = match drum {
            Drum::Snare => (1_800.0, 0.8),
            Drum::Clap => (1_200.0, 1.8),
            Drum::Crash => (5_200.0, 0.9),
            _ => (7_000.0, 0.8),
        };
        Self {
            sample_rate,
            noise: Noise::new(rng),
            band: Filter::new(hz, sharp, sample_rate),
            phase: 0.0,
            age: u32::MAX,
            level: 0.0,
            wait: None,
            drum,
            kit: DrumKit::Box,
            closing: None,
            closed: false,
            left: 1.0,
            damping: (-1.0 / (HAT_CLOSES * sample_rate)).exp(),
        }
    }

    /// Closes the open hat, `late` seconds from now: the closed one has
    /// been struck, and a hat cannot be both.
    fn close(&mut self, late: f64) {
        self.closing = Some((late.max(0.0) * f64::from(self.sample_rate)) as u32);
    }

    pub(crate) fn play(&mut self, velocity: f32, late: f64, kit: DrumKit) {
        self.kit = kit;
        self.wait = Some((
            (late.max(0.0) * f64::from(self.sample_rate)) as u32,
            velocity,
        ));
    }

    fn rings(&self) -> f32 {
        if self.drum == Drum::Crash {
            CRASH_RINGS * shape(self.kit, self.drum).fall
        } else {
            BOX_SECONDS
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.wait.is_some() || self.age as f32 / self.sample_rate <= self.rings()
    }

    pub(crate) fn tick(&mut self) -> f32 {
        self.step::<true>()
    }

    pub(crate) fn advance(&mut self) {
        self.step::<false>();
    }

    fn step<const AUDIBLE: bool>(&mut self) -> f32 {
        if let Some((wait, velocity)) = self.wait {
            if wait == 0 {
                self.age = 0;
                self.level = velocity;
                self.phase = 0.0;
                self.wait = None;
                // Struck again, an open hat is open again.
                self.closed = false;
                self.left = 1.0;
            } else {
                self.wait = Some((wait - 1, velocity));
            }
        }
        let t = self.age as f32 / self.sample_rate;
        let rings = self.rings();
        if t > rings {
            return 0.0;
        }
        self.age += 1;
        let fall = |seconds: f32| (-t / seconds).exp();
        let shape = shape(self.kit, self.drum);
        // What is left of something that holds for a while and then
        // dies away.
        let after = |hold: f32, seconds: f32| (-(t - hold).max(0.0) / seconds).exp();
        let value = match (self.drum, hit(self.kit, self.drum)) {
            (Drum::Kick, None) => {
                // A sine that drops from a thud to a hum.
                let hz = shape.hertz + shape.drop * fall(shape.drop_fall);
                self.phase = (self.phase + hz / self.sample_rate).fract();
                if !AUDIBLE {
                    return 0.0;
                }
                (self.phase * TAU).sin() * fall(shape.fall)
            }
            (Drum::Kick, Some(hit)) => {
                // The same sine, which starts far above its fall, the
                // click, and holds before it dies.
                let hz = shape.hertz
                    + shape.drop * fall(shape.drop_fall)
                    + hit.snap * fall(SNAP_SECONDS);
                self.phase = (self.phase + hz / self.sample_rate).fract();
                if !AUDIBLE {
                    return 0.0;
                }
                (self.phase * TAU).sin() * after(hit.hold, shape.fall)
            }
            (Drum::Snare, None) => {
                self.phase = (self.phase + shape.hertz / self.sample_rate).fract();
                let noise = self.band.tick(self.noise.white()).band;
                if !AUDIBLE {
                    return 0.0;
                }
                noise * fall(shape.fall) + 0.3 * (self.phase * TAU).sin() * fall(shape.drop_fall)
            }
            (Drum::Snare, Some(hit)) => {
                // A tone that falls onto its pitch, under noise: the
                // stroke itself, the crack above the band, which dies
                // with it, and the band. A gate holds the band up and
                // then shuts the whole drum.
                let hz = shape.hertz + shape.drop * fall(SNARE_SETTLES);
                self.phase = (self.phase + hz / self.sample_rate).fract();
                let white = self.noise.white();
                let heard = self.band.tick(white);
                if !AUDIBLE {
                    return 0.0;
                }
                let struck = fall(shape.fall);
                let gate = if hit.held > 0.0 {
                    after(hit.hold, GATE_SHUTS)
                } else {
                    1.0
                };
                let tone = SNARE_TONE * (self.phase * TAU).sin() * fall(shape.drop_fall);
                let noise = heard.band * struck.max(hit.held)
                    + SNARE_BRIGHT * heard.high * struck
                    + hit.snap * white * fall(SNAP_SECONDS);
                (noise + tone) * gate
            }
            (Drum::Hat | Drum::HatPedal, _) => {
                let noise = self.band.tick(self.noise.white()).high;
                if !AUDIBLE {
                    return 0.0;
                }
                0.5 * noise * fall(shape.fall)
            }
            (Drum::Clap, _) => {
                // Bursts first, each struck anew, then one tail.
                let noise = self.band.tick(self.noise.white()).band;
                if !AUDIBLE {
                    return 0.0;
                }
                let hands = if t < CLAP_SPREAD {
                    (-(t % CLAP_EVERY) / CLAP_BURST).exp()
                } else {
                    (-(t - CLAP_SPREAD) / shape.fall).exp()
                };
                noise * hands
            }
            (Drum::Open, _) => {
                // The hat, left to ring, until the closed one falls.
                if let Some(wait) = self.closing {
                    if wait == 0 {
                        self.closing = None;
                        self.closed = true;
                    } else {
                        self.closing = Some(wait - 1);
                    }
                }
                if self.closed {
                    self.left *= self.damping;
                }
                let noise = self.band.tick(self.noise.white()).high;
                if !AUDIBLE {
                    return 0.0;
                }
                0.5 * noise * fall(shape.fall) * self.left
            }
            (Drum::Crash, _) => {
                // Noise from higher up than a snare's and lower than a
                // hat's: the splash of the stroke, gone at once, over a
                // wash that takes its time.
                let heard = self.band.tick(self.noise.white());
                if !AUDIBLE {
                    return 0.0;
                }
                let wash = 0.5 * heard.high + 0.3 * heard.band;
                wash * fall(shape.fall) + 0.4 * heard.band * fall(0.05)
            }
        };
        value * self.level * shape.level
    }
}

/// How far down the bass and the pads are brought under a kick at a
/// `pump` of `1`, and the seconds they take to duck and to come back.
const PUMP_DEPTH: f32 = 0.8;
const PUMP_DUCK_SECONDS: f32 = 0.004;
const PUMP_BACK_SECONDS: f32 = 0.16;

/// What makes the bass and the pads give way under the kick: it ducks at
/// each one and comes back before the next, which is the breathing of a
/// groove mixed that way.
struct Pump {
    sample_rate: f32,
    wait: Option<u32>,
    ducking: bool,
    /// How far ducked, from `0`, not at all, to `1`.
    duck: f32,
}

impl Pump {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            wait: None,
            ducking: false,
            duck: 0.0,
        }
    }

    fn play(&mut self, late: f64) {
        self.wait = Some((late.max(0.0) * f64::from(self.sample_rate)) as u32);
    }

    fn tick(&mut self) -> f32 {
        match self.wait {
            Some(0) => {
                self.ducking = true;
                self.wait = None;
            }
            Some(wait) => self.wait = Some(wait - 1),
            None => {}
        }
        if self.ducking {
            self.duck += (1.0 - self.duck) * smoothing(PUMP_DUCK_SECONDS, self.sample_rate);
            self.ducking = self.duck < 0.98;
        } else {
            self.duck -= self.duck * smoothing(PUMP_BACK_SECONDS, self.sample_rate);
        }
        self.duck
    }
}

/// How loud each machine is in the mix, as the piece sets it.
/// The six synthesisers of a piece, in the order of [`SYNTHS`].
fn synths(sounds: &Sounds) -> [Patch; SYNTHS] {
    [
        sounds.sequence,
        sounds.bass,
        sounds.lead,
        sounds.sequence2,
        sounds.lead2,
        sounds.pad,
    ]
}

fn delays(sounds: &Sounds) -> [f32; SYNTHS] {
    synths(sounds).map(|patch| patch.delay)
}

fn drifts(sounds: &Sounds) -> [(f32, f32); SYNTHS] {
    synths(sounds).map(|patch| (patch.chorus_rate, patch.chorus_depth))
}

/// How the cloud of each synthesiser is set.
fn shapes(sounds: &Sounds) -> [cloud::Shape; SYNTHS] {
    synths(sounds).map(|patch| cloud::Shape::of(&patch))
}

/// How many bits a sound is kept to at the two ends of `crush`. Twelve
/// are not heard to be fewer than all of them, so the least of it is
/// where it starts to tell; under three, a note played softly would be
/// nothing at all.
const CRUSH_BITS: (f32, f32) = (12.0, 3.0);
/// How many times a second a sound is read at the two ends of
/// `downsample`.
const DOWNSAMPLE_HERTZ: (f32, f32) = (24_000.0, 1_000.0);
/// How loud each kind of sound is when it is played at its usual
/// strength, before its level in the mix: a line, a chord of the pad, a
/// drum of the box, the recorded kit. The levels a sound is kept to are
/// counted against it, so that one `crush` wears them all alike, and a
/// level in the mix does not change what a sound is worn to.
const WORN_LINE: f32 = 1.0;
const WORN_CHORD: f32 = 3.0;
const WORN_DRUM: f32 = 0.5;
const WORN_KIT: f32 = 0.25;

/// A sound worn as an early digital machine wore it: read fewer times a
/// second than it moves, and kept to fewer levels than it has. Each is
/// what such a machine could afford, and each is heard: what a sound has
/// above half the pace it is read at folds back under it, as tones that
/// belong to no note, and a sound kept to a few levels is a staircase,
/// whose quiet end is nothing at all.
#[derive(Clone, Copy, Default)]
struct Worn {
    /// How far it is from one reading to the next, as a share of the
    /// time between two; the sound as it came in a frame ago; and the
    /// reading held.
    clock: f32,
    last: f32,
    kept: f32,
    /// Whether it was reading the sound a frame ago: one that starts
    /// reads the sound as it is, and counts from there.
    reading: bool,
}

impl Worn {
    /// One frame of `input`, crushed and read as often as `crush` and
    /// `downsample` say, each from `0` to `1`. `full` is how loud the
    /// sound usually is. With neither, the sound is not touched.
    fn tick(&mut self, input: f32, crush: f32, downsample: f32, full: f32, rate: f32) -> f32 {
        if crush <= 1e-4 && downsample <= 1e-4 {
            self.reading = false;
            return input;
        }
        let (most, fewest) = DOWNSAMPLE_HERTZ;
        let pace = if downsample > 1e-4 {
            most * (fewest / most).powf(downsample) / rate
        } else {
            1.0
        };
        // An engine that runs no faster than the pace asked for reads
        // every frame already.
        let read = if pace < 1.0 {
            if self.reading {
                let before = self.clock;
                self.clock += pace;
                if self.clock >= 1.0 {
                    self.clock -= 1.0;
                    // The reading falls between the last frame and this
                    // one, and is taken there: the same moments of the
                    // sound are read whatever rate the engine runs at.
                    let between = (1.0 - before) / pace;
                    self.kept = self.last + (input - self.last) * between;
                }
            } else {
                self.reading = true;
                self.clock = 0.0;
                self.kept = input;
            }
            self.kept
        } else {
            self.reading = false;
            input
        };
        self.last = input;
        if crush > 1e-4 {
            let bits = CRUSH_BITS.0 + (CRUSH_BITS.1 - CRUSH_BITS.0) * crush;
            let levels = (bits - 1.0).exp2() / full;
            (read * levels).round() / levels
        } else {
            read
        }
    }
}

/// The kit each drum is taken from, in the order of their places.
fn kits(sounds: &Sounds) -> [DrumKit; Drum::COUNT] {
    Drum::NAMED.map(|(_, drum)| sounds.kit_of(drum))
}

/// The synthesisers that have effects of their own, in the order their
/// amounts are kept: the sequence, the bass, the lead, the second
/// sequence, the second lead, the pad.
const SYNTHS: usize = 6;

/// The sounds that have an equaliser: those, then the strings.
const EQS: usize = SYNTHS + 1;

/// How wide the bell of an equaliser is, as the sharpness of its filter:
/// about an octave and a half.
pub(crate) const EQ_WIDTH: f32 = 1.0;

/// A line through its equaliser: the bell around the filter's frequency
/// raised or lowered. `depth` is the share taken out at its middle, and
/// less than nothing adds; at nothing the line is not touched, nor the
/// filter run.
pub(crate) fn equalised(filter: &mut Filter, line: f32, depth: f32) -> f32 {
    if depth == 0.0 {
        line
    } else {
        filter.dip(line, depth)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Mix {
    /// How much of each synthesiser goes into the echo and into the
    /// reverberation, and how much chorus each has: see [`SYNTHS`].
    echo: [f32; SYNTHS],
    reverb: [f32; SYNTHS],
    chorus: [f32; SYNTHS],
    /// How much of what each sends to the reverberation goes to the room
    /// that holds still.
    still: [f32; SYNTHS],
    /// How much of each the left side and the right side take: see
    /// [`sides`].
    sides: [(f32, f32); SYNTHS],
    /// The equaliser of each, and of the strings: where its bell sits,
    /// in hertz, and the share it takes out there, less than nothing
    /// where it adds.
    eq_hertz: [f32; EQS],
    eq: [f32; EQS],
    /// How much of a cloud of grains each has beside it.
    cloud: [f32; SYNTHS],
    /// How much each gives way under the kick, as a share of what the
    /// drums' pump asks.
    pump: [f32; SYNTHS],
    /// How far each is crushed onto fewer levels, and read fewer times a
    /// second; and the same for the drums.
    crush: [f32; SYNTHS],
    downsample: [f32; SYNTHS],
    /// How much of each line is heard through its recorded voice.
    vocoder: [f32; SYNTHS],
    drums_crush: f32,
    drums_downsample: f32,
    /// The same for the strings and the drums, and the drums' drive.
    strings_echo: f32,
    strings_reverb: f32,
    drums_echo: f32,
    drums_reverb: f32,
    drums_drive: f32,
    drums_pump: f32,
    /// How hard a chord of the pad is driven as one sound.
    pad_grind: f32,
    sequence2: f32,
    lead2: f32,
    pad: f32,
    strings: f32,
    sequence: f32,
    bass: f32,
    lead: f32,
    drums: f32,
    /// How loud each drum is beside the others.
    drum: [f32; Drum::COUNT],
}

/// The `pan` of each of [`SYNTHS`].
fn pans(sounds: &Sounds) -> [f32; SYNTHS] {
    [
        sounds.sequence,
        sounds.bass,
        sounds.lead,
        sounds.sequence2,
        sounds.lead2,
        sounds.pad,
    ]
    .map(|patch| patch.pan)
}

impl Mix {
    fn of(sounds: &Sounds) -> Self {
        let synths = [
            sounds.sequence,
            sounds.bass,
            sounds.lead,
            sounds.sequence2,
            sounds.lead2,
            sounds.pad,
        ];
        Self {
            echo: synths.map(|patch| patch.echo),
            reverb: synths.map(|patch| patch.reverb),
            chorus: synths.map(|patch| patch.chorus),
            still: synths.map(|patch| patch.still),
            sides: std::array::from_fn(|index| sides(index, synths[index].pan)),
            eq_hertz: std::array::from_fn(|index| {
                synths
                    .get(index)
                    .map_or(sounds.strings_eq, |patch| patch.eq)
            }),
            eq: std::array::from_fn(|index| {
                let decibels = synths
                    .get(index)
                    .map_or(sounds.strings_eq_gain, |patch| patch.eq_gain);
                1.0 - 10f32.powf(decibels / 20.0)
            }),
            cloud: synths.map(|patch| patch.cloud),
            pump: synths.map(|patch| patch.pump),
            crush: synths.map(|patch| patch.crush),
            downsample: synths.map(|patch| patch.downsample),
            vocoder: synths.map(|patch| patch.vocoder),
            drums_crush: sounds.drums_crush,
            drums_downsample: sounds.drums_downsample,
            strings_echo: sounds.strings_echo,
            strings_reverb: sounds.strings_reverb,
            drums_echo: sounds.drums_echo,
            drums_reverb: sounds.drums_reverb,
            drums_drive: sounds.drums_drive,
            drums_pump: sounds.drums_pump,
            pad_grind: sounds.pad.grind,
            sequence2: sounds.sequence2.level,
            lead2: sounds.lead2.level,
            pad: sounds.pad.level,
            strings: sounds.strings_level,
            sequence: sounds.sequence.level,
            bass: sounds.bass.level,
            lead: sounds.lead.level,
            drums: sounds.drums_level,
            drum: sounds.drum_levels,
        }
    }

    /// Whether any synthesiser is given a chorus, or sends the echo or
    /// the reverberation something other than the usual.
    fn has_effects(&self) -> bool {
        let usual = Mix::of(&Sounds::default());
        self.chorus.iter().any(|chorus| *chorus > 0.0)
            || self.still.iter().any(|still| *still > 0.0)
            || self.cloud.iter().any(|cloud| *cloud > 0.0)
            || self.echo != usual.echo
            || self.reverb != usual.reverb
            || (self.strings_echo, self.strings_reverb)
                != (usual.strings_echo, usual.strings_reverb)
            || (self.drums_echo, self.drums_reverb, self.drums_drive)
                != (usual.drums_echo, usual.drums_reverb, usual.drums_drive)
    }

    /// These levels with the machines a listener left out at nothing:
    /// what the mix then glides to. A machine's echo and its share of the
    /// reverberation are fed from its level, so they go with it.
    fn only(mut self, heard: Heard) -> Self {
        let levels = [
            (&mut self.strings, heard::STRINGS),
            (&mut self.pad, heard::PAD),
            (&mut self.sequence, heard::SEQUENCE),
            (&mut self.sequence2, heard::SEQUENCE2),
            (&mut self.bass, heard::BASS),
            (&mut self.lead, heard::LEAD),
            (&mut self.lead2, heard::LEAD2),
            (&mut self.drums, heard::DRUMS),
        ];
        for (level, place) in levels {
            if !heard.has(place) {
                *level = 0.0;
            }
        }
        self
    }

    /// Moves a little of the way towards `goal`.
    fn glide(&mut self, goal: &Mix, share: f32) {
        let step = |now: &mut f32, goal: f32| *now += (goal - *now) * share;
        for index in 0..SYNTHS {
            step(&mut self.echo[index], goal.echo[index]);
            step(&mut self.reverb[index], goal.reverb[index]);
            step(&mut self.chorus[index], goal.chorus[index]);
            step(&mut self.still[index], goal.still[index]);
            step(&mut self.sides[index].0, goal.sides[index].0);
            step(&mut self.sides[index].1, goal.sides[index].1);
            step(&mut self.cloud[index], goal.cloud[index]);
            step(&mut self.pump[index], goal.pump[index]);
            step(&mut self.crush[index], goal.crush[index]);
            step(&mut self.downsample[index], goal.downsample[index]);
            step(&mut self.vocoder[index], goal.vocoder[index]);
        }
        // A bell is moved at once and its depth glides.
        self.eq_hertz = goal.eq_hertz;
        for index in 0..EQS {
            step(&mut self.eq[index], goal.eq[index]);
        }
        step(&mut self.drums_crush, goal.drums_crush);
        step(&mut self.drums_downsample, goal.drums_downsample);
        step(&mut self.strings_echo, goal.strings_echo);
        step(&mut self.strings_reverb, goal.strings_reverb);
        step(&mut self.drums_echo, goal.drums_echo);
        step(&mut self.drums_reverb, goal.drums_reverb);
        step(&mut self.drums_drive, goal.drums_drive);
        step(&mut self.drums_pump, goal.drums_pump);
        step(&mut self.pad_grind, goal.pad_grind);
        step(&mut self.sequence2, goal.sequence2);
        step(&mut self.lead2, goal.lead2);
        step(&mut self.pad, goal.pad);
        step(&mut self.strings, goal.strings);
        step(&mut self.sequence, goal.sequence);
        step(&mut self.bass, goal.bass);
        step(&mut self.lead, goal.lead);
        step(&mut self.drums, goal.drums);
        for (level, goal) in self.drum.iter_mut().zip(goal.drum) {
            step(level, goal);
        }
    }
}

/// One note of the string machine as a generated part plays it: held for
/// a time and then let go, with a rise and a fall of its own.
#[derive(Clone, Copy, Default)]
struct StringNote {
    saws: [Saw; 3],
    steps: [f32; 3],
    level: f32,
    target: f32,
    gain: f32,
    /// Frames left before the note is let go.
    held: u64,
    rise: f32,
    fall: f32,
}

/// How loud the string machine is against a part's pad at the same level.
const STRING_MACHINE_LEVEL: f32 = 3.0;

/// The string machine on its own, for generated parts: the ensemble of a
/// written piece's `strings`, given single notes that come and go.
pub(crate) struct StringMachine {
    tuning: Tuning,
    notes: [StringNote; PAD_VOICES],
    tone: Filter,
    mouth: Mouth,
    ensemble: Ensemble,
    sample_rate: f32,
}

impl StringMachine {
    /// `vowel` is the piece's, for its strings: with one, a part played
    /// on the string machine is a choir, as the written strings are.
    pub(crate) fn new(sample_rate: f64, vowel: Vowel) -> Self {
        let rate = sample_rate as f32;
        Self {
            tuning: Tuning::EQUAL,
            notes: [StringNote::default(); PAD_VOICES],
            mouth: Mouth::new(vowel, Singer::Off, false, rate),
            tone: Filter::new(Sounds::default().strings_tone, 0.7, rate),
            ensemble: Ensemble::new(rate),
            sample_rate: rate,
        }
    }

    /// Puts the machine in the piece's tuning.
    pub(crate) fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    /// Starts a note: it rises over `attack` seconds, is held for `hold`,
    /// and falls over `release`. The quietest note gives way.
    pub(crate) fn play(&mut self, note: i32, gain: f32, hold: f64, attack: f64, release: f64) {
        // A note still held is not given up for a new one while another
        // has been let go: a note that has just begun is the quietest of
        // all, and going by loudness alone the next note took its voice.
        let quietest = (0..PAD_VOICES)
            .min_by(|a, b| {
                let held = |index: usize| self.notes[index].held > 0;
                held(*a)
                    .cmp(&held(*b))
                    .then(self.notes[*a].level.total_cmp(&self.notes[*b].level))
            })
            .unwrap_or(0);
        let step = hertz(note) * self.tuning.bend(note) / self.sample_rate;
        let voice = &mut self.notes[quietest];
        voice.steps = [step * 0.996, step * 1.004, step * 2.002];
        voice.target = 1.0;
        voice.gain = gain;
        voice.held = (hold * f64::from(self.sample_rate)) as u64;
        voice.rise = smoothing(attack.max(0.02) as f32, self.sample_rate);
        voice.fall = smoothing(release.max(0.05) as f32, self.sample_rate);
    }

    /// One frame. `bend` is the ratio by which every pitch is bent, for a
    /// vibrato; `1` leaves it.
    pub(crate) fn tick(&mut self, bend: f32) -> (f32, f32) {
        let mut strings = 0.0f32;
        for voice in &mut self.notes {
            if voice.held > 0 {
                voice.held -= 1;
            } else {
                voice.target = 0.0;
            }
            let rate = if voice.target > voice.level {
                voice.rise
            } else {
                voice.fall
            };
            voice.level += (voice.target - voice.level) * rate;
            if voice.level < 1e-5 {
                voice.level = 0.0;
                continue;
            }
            let wave = voice.saws[0].tick(voice.steps[0] * bend)
                + voice.saws[1].tick(voice.steps[1] * bend)
                + 0.4 * voice.saws[2].tick(voice.steps[2] * bend);
            strings += wave * voice.level * voice.gain;
        }
        let strings = self.tone.tick(0.2 * strings).low;
        let strings = self.mouth.tick(strings);
        let (left, right) = self.ensemble.tick(strings);
        (STRING_MACHINE_LEVEL * left, STRING_MACHINE_LEVEL * right)
    }
}

/// How many notes of a part a synthesiser can sound at once. The machine
/// of a written piece plays one; loops overlap, so a part is given a few.
const PART_SYNTH_NOTES: usize = 4;

/// How many notes the pad sounds at once. A chord is six at most; the
/// rest are for the chord before, still dying away under the new one.
const POLY_NOTES: usize = 12;
/// How loud one note of the pad is. Set so that a chord of four sits
/// where the string machine's does.
const POLY_LEVEL: f32 = 0.115;
/// How far to one side each of its notes sits, from `-1`, left, to `1`:
/// a chord is spread across the two speakers rather than piled in the
/// middle. And how much of that is heard: at `1` a note would be on one
/// side only.
const POLY_SEATS: [f32; POLY_NOTES] = [
    -0.5, 0.5, -1.0, 1.0, -0.2, 0.2, -0.8, 0.8, -0.35, 0.35, -0.65, 0.65,
];
const POLY_SPREAD: f32 = 0.5;

/// The pad: a synthesiser that plays several notes at once. Each note is
/// a whole synthesiser, set as the piece sets the pad.
struct Poly {
    tuning: Tuning,
    notes: [Mono; POLY_NOTES],
}

impl Poly {
    fn new(patch: Patch, sample_rate: f32) -> Self {
        Self {
            tuning: Tuning::EQUAL,
            notes: std::array::from_fn(|index| {
                // One chance for all of them: the pad's slow oscillator
                // is one, and steps for every note alike.
                let mut note = Mono::new(patch, sample_rate).drawing(5);
                // No two start at the same place in their cycle: the same
                // note played by two of them is two notes, not one louder.
                note.saw.phase = (0.137 * index as f32).fract();
                note.second.phase = (0.37 + 0.211 * index as f32).fract();
                // Nor do two wander together, where their pitch does.
                note.nerve ^= (index as u32 + 1).wrapping_mul(0x9E37_79B9);
                note.cord_chance ^= (index as u32 + 1).wrapping_mul(0xC2B2_AE35);
                note
            }),
        }
    }

    fn set_patch(&mut self, patch: Patch) {
        for note in &mut self.notes {
            note.set_patch(patch);
        }
    }

    /// The same for every note: the pad's slow oscillator turns for all
    /// of them together.
    fn keep_time(&mut self, step_frames: f32, into: f32) {
        for note in &mut self.notes {
            note.keep_time(step_frames, into);
        }
    }

    fn pace(&mut self, step_frames: f32) {
        for note in &mut self.notes {
            note.pace(step_frames);
        }
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
        for note in &mut self.notes {
            note.tuning = tuning;
        }
    }

    /// Plays `notes` together. A note already sounding is struck again
    /// where it is; the others take what is free, or failing that what
    /// has died away the most.
    fn play(&mut self, notes: &[i32], velocity: f32, seconds: f64, late: f64) {
        let mut taken = [false; POLY_NOTES];
        for &note in notes {
            let hz = hertz(note) * self.tuning.bend(note);
            let same = (0..POLY_NOTES).find(|&index| {
                !taken[index] && self.notes[index].level > 0.0 && self.notes[index].goal == hz
            });
            let index = same.unwrap_or_else(|| {
                (0..POLY_NOTES)
                    .filter(|&index| !taken[index])
                    .min_by(|&a, &b| {
                        let level = |index: usize| {
                            let note = &self.notes[index];
                            if note.next.is_some() || note.hold > 0 {
                                f32::MAX
                            } else {
                                note.level
                            }
                        };
                        level(a).total_cmp(&level(b))
                    })
                    .unwrap_or(0)
            });
            taken[index] = true;
            self.notes[index].play(note, velocity, seconds, late, false);
        }
    }

    fn tick(&mut self, brightness: f32) -> (f32, f32) {
        let (mut left, mut right) = (0.0f32, 0.0f32);
        for (note, seat) in self.notes.iter_mut().zip(POLY_SEATS) {
            let heard = note.tick(brightness);
            left += heard * (1.0 - POLY_SPREAD * seat);
            right += heard * (1.0 + POLY_SPREAD * seat);
        }
        (left, right)
    }
}

/// How loud each synthesiser is for a part, against the pad at the same
/// level: the sequence, the bass, the lead. Set by measurement.
const PART_SYNTH_LEVEL: [f32; 3] = [0.23, 0.25, 0.17];
/// The same for the pad, and how many notes a part has of it.
const PART_PAD_LEVEL: f32 = 0.11;
const PART_PAD_NOTES: usize = 8;

/// How loud one note is of a line a piece declares like the pad. Set by
/// measurement, so that such a line is as loud as the pad with the same
/// chord.
const LINE_PAD_LEVEL: f32 = 0.115;

/// One of the three synthesisers, for a generated part: the same machine
/// and the same patch as the written piece's, with a few notes to itself.
pub(crate) struct PartSynth {
    notes: Vec<Mono>,
    next: usize,
    level: f32,
    /// The chorus its sound asks for: how much, how fast, how far.
    chorus: Chorus,
    copies: (f32, f32, f32),
    /// What wears it, and how far its sound asks: onto fewer levels, and
    /// read fewer times a second.
    worn: Worn,
    wear: (f32, f32),
    /// How hard its chord is driven as one sound, for a line made as
    /// the pad is, with the loudspeaker after it and how far that
    /// follows in one frame. Nothing else has a `grind` to give it.
    grind: f32,
    cone: f32,
    cone_follow: f32,
    /// The recorded voice it is heard through, for a line the piece
    /// declares for itself that was given one: see [`Spoken`].
    spoken: Option<Spoken>,
    sample_rate: f32,
}

/// The recorded voice a line of the piece's own is heard through, as
/// one of the five is through its own in the machines: the vocoder,
/// how much of it there is, how much its sound asks for, and how fast
/// the one goes to the other, which is how fast the machines' mix does.
struct Spoken {
    voice: Box<Vocoder>,
    amount: f32,
    asked: f32,
    glide: f32,
}

impl PartSynth {
    pub(crate) fn new(sounds: &Sounds, layer: Layer, sample_rate: f64) -> Self {
        let rate = sample_rate as f32;
        let (patch, level) = match layer {
            Layer::Sequence => (sounds.sequence, PART_SYNTH_LEVEL[0] * SEQUENCE_LEVEL),
            Layer::Bass => (sounds.bass, PART_SYNTH_LEVEL[1] * BASS_LEVEL),
            Layer::Lead => (sounds.lead, PART_SYNTH_LEVEL[2] * LEAD_LEVEL),
            Layer::Sequence2 => (sounds.sequence2, PART_SYNTH_LEVEL[0] * SEQUENCE_LEVEL),
            Layer::Lead2 => (sounds.lead2, PART_SYNTH_LEVEL[2] * LEAD_LEVEL),
            // No part names a line of the piece's own.
            Layer::Named(_) => (*sounds.patch(layer), PART_SYNTH_LEVEL[2] * LEAD_LEVEL),
        };
        Self {
            notes: (0..PART_SYNTH_NOTES)
                .map(|_| Mono::new(patch, rate))
                .collect(),
            next: 0,
            level: level * patch.level,
            chorus: Chorus::new(rate),
            copies: (patch.chorus, patch.chorus_rate, patch.chorus_depth),
            worn: Worn::default(),
            wear: (patch.crush, patch.downsample),
            grind: patch.grind,
            cone: 0.0,
            cone_follow: cone_follow(rate),
            spoken: None,
            sample_rate: rate,
        }
    }

    /// A line a piece declares for itself: the synthesiser it says it is
    /// like, set as its own block sets it, with a few notes to itself.
    /// It is as loud as that machine is before its level in the mix,
    /// which whoever plays the line gives it, as it gives it its place.
    pub(crate) fn line(patch: Patch, like: Like, sample_rate: f64) -> Self {
        let rate = sample_rate as f32;
        let level = match like {
            Like::Sequence => SEQUENCE_LEVEL,
            // The bass is whole on each side, where a line that is
            // placed shares [`PANNED_POWER`] between the two: a line
            // like it, left in the middle, is as loud as it is.
            Like::Bass => BASS_LEVEL * (2.0 / PANNED_POWER).sqrt(),
            Like::Lead => LEAD_LEVEL,
            // So is the pad, whose notes are spread over the two sides.
            Like::Pad => LINE_PAD_LEVEL * (2.0 / PANNED_POWER).sqrt(),
        };
        // A line like the pad has the notes a part's pad has: they are
        // slow to die, and the next chord comes before the last is gone.
        let notes = if like == Like::Pad {
            PART_PAD_NOTES
        } else {
            PART_SYNTH_NOTES
        };
        Self {
            notes: (0..notes)
                .map(|index| {
                    let mut note = Mono::new(patch, rate);
                    if like == Like::Pad {
                        // No two start at the same place in their
                        // cycle: the same note on two of them is two
                        // notes, not one louder.
                        note.saw.phase = (0.137 * index as f32).fract();
                        note.second.phase = (0.37 + 0.211 * index as f32).fract();
                    }
                    note
                })
                .collect(),
            next: 0,
            level,
            chorus: Chorus::new(rate),
            copies: (patch.chorus, patch.chorus_rate, patch.chorus_depth),
            worn: Worn::default(),
            wear: (patch.crush, patch.downsample),
            grind: patch.grind,
            cone: 0.0,
            cone_follow: cone_follow(rate),
            spoken: None,
            sample_rate: rate,
        }
    }

    /// Sets the line again as its block, or a curve, now has it. Its
    /// level is not its own to keep.
    pub(crate) fn set_patch(&mut self, patch: Patch) {
        for note in &mut self.notes {
            note.set_patch(patch);
        }
        self.copies = (patch.chorus, patch.chorus_rate, patch.chorus_depth);
        self.wear = (patch.crush, patch.downsample);
        self.grind = patch.grind;
        if let Some(spoken) = &mut self.spoken {
            spoken.voice.set(&patch);
            spoken.asked = patch.vocoder;
        }
    }

    /// Gives the line the recorded voice its sound names, `take`, to be
    /// heard through as much as `patch` asks. Done once, before anything
    /// plays: this is where a recording is measured.
    pub(crate) fn spoken_by(&mut self, take: Arc<Vec<Sample>>, patch: &Patch) {
        self.spoken = Some(Spoken {
            voice: Box::new(Vocoder::new(take, patch, f64::from(self.sample_rate))),
            amount: patch.vocoder,
            asked: patch.vocoder,
            glide: smoothing(MIX_GLIDE_SECONDS, self.sample_rate),
        });
    }

    /// Puts its recorded voice where a pass of a section that started
    /// `seconds` ago has it: the voice starts again with the section.
    pub(crate) fn start_voice(&mut self, seconds: f64) {
        if let Some(spoken) = &mut self.spoken {
            spoken.voice.start(seconds);
        }
    }

    /// The pad, for a generated part: the patch the piece gives it, and
    /// more notes to itself than the others have, since its notes are
    /// slow to die and a part plays the next before the last is gone.
    pub(crate) fn pad(sounds: &Sounds, sample_rate: f64) -> Self {
        let rate = sample_rate as f32;
        Self {
            notes: (0..PART_PAD_NOTES)
                .map(|index| {
                    let mut note = Mono::new(sounds.pad, rate);
                    note.saw.phase = (0.137 * index as f32).fract();
                    note.second.phase = (0.37 + 0.211 * index as f32).fract();
                    note
                })
                .collect(),
            next: 0,
            level: PART_PAD_LEVEL * sounds.pad.level,
            chorus: Chorus::new(rate),
            copies: (
                sounds.pad.chorus,
                sounds.pad.chorus_rate,
                sounds.pad.chorus_depth,
            ),
            worn: Worn::default(),
            wear: (sounds.pad.crush, sounds.pad.downsample),
            // A part the engine composes on the pad's synthesiser has
            // none.
            grind: 0.0,
            cone: 0.0,
            cone_follow: cone_follow(rate),
            spoken: None,
            sample_rate: rate,
        }
    }

    /// Gives every note a vibrato of this depth, as a ratio, in place of
    /// the patch's.
    pub(crate) fn set_vibrato(&mut self, depth: f32) {
        for note in &mut self.notes {
            let mut patch = note.patch;
            patch.vibrato = depth;
            note.set_patch(patch);
        }
    }

    /// Puts the synthesiser in the piece's tuning.
    pub(crate) fn set_tuning(&mut self, tuning: Tuning) {
        for note in &mut self.notes {
            note.tuning = tuning;
        }
    }

    /// Starts a note on the synthesiser that played longest ago.
    pub(crate) fn play(&mut self, note: i32, velocity: f32, seconds: f64) {
        self.notes[self.next].play(note, velocity, seconds, 0.0, false);
        self.next = (self.next + 1) % self.notes.len();
    }

    /// Draws a breath, `late` seconds from now and for `seconds`: one
    /// singer has one mouth to breathe through, so the first of its
    /// notes draws it, whichever sings next.
    pub(crate) fn inhale(&mut self, seconds: f64, late: f64) {
        if let Some(first) = self.notes.first_mut() {
            first.inhale(seconds, late);
        }
    }

    /// Slides into a note from the one before: on the synthesiser that
    /// played last, whose pitch travels there if it still sounds, as a
    /// machine's does. The others ring on as they were.
    pub(crate) fn slide(&mut self, note: i32, velocity: f32, seconds: f64) {
        let last = (self.next + self.notes.len() - 1) % self.notes.len();
        self.notes[last].play(note, velocity, seconds, 0.0, true);
    }

    /// One frame, for each side. `tone`, around `1`, opens or closes
    /// the filters.
    pub(crate) fn tick(&mut self, tone: f32) -> (f32, f32) {
        let mut sum = 0.0;
        for note in &mut self.notes {
            sum += note.tick(tone);
        }
        // Through its recorded voice first, if it has one, as a line of
        // the five is: the voice is part of what the sound is.
        if let Some(spoken) = &mut self.spoken {
            spoken.amount += (spoken.asked - spoken.amount) * spoken.glide;
            sum = spoken.voice.tick(sum, spoken.amount);
        }
        // A chord driven as one sound, as the pad's is.
        if self.grind > 1e-4 {
            let loud = self
                .notes
                .iter()
                .fold(0.0f32, |loud, note| loud.max(note.level));
            if loud > 1e-4 {
                sum = ground(sum, loud, self.grind, &mut self.cone, self.cone_follow);
            }
        }
        // Worn before its level and its chorus, as the written line is.
        let (crush, downsample) = self.wear;
        let sum = self
            .worn
            .tick(sum, crush, downsample, WORN_LINE, self.sample_rate);
        let mono = self.level * sum;
        let (amount, rate, depth) = self.copies;
        if amount > 0.0 {
            let copies = self.chorus.tick(mono, rate, depth);
            (
                mono + CHORUS_LEVEL * amount * copies.0,
                mono + CHORUS_LEVEL * amount * copies.1,
            )
        } else {
            (mono, mono)
        }
    }
}

/// How loud the hand drum is against the rhythm box, set by measuring
/// the same grid on both.
const HAND_LEVEL: f32 = 0.85;

/// How hard the recorded kit is hit for a strength written in a grid.
/// The recordings were made at the strengths a drummer uses, which differ
/// by drum: a hat is barely touched where a kick is stamped. A normal hit
/// (`x`) lands on each drum's usual recording, a soft one (`o`) on the
/// one below and an accent (`X`) on the one above.
fn recorded_strength(drum: Drum, written: f32) -> f32 {
    /// The strength of a normal hit as the notation writes it.
    const WRITTEN_NORMAL: f32 = 0.6;
    let usual = match drum {
        Drum::Kick => 0.72,
        Drum::Snare => 0.4,
        Drum::Hat | Drum::HatPedal => 0.11,
        // The kit has no recording of these: the box plays them.
        Drum::Clap | Drum::Open | Drum::Crash => WRITTEN_NORMAL,
    };
    usual * written / WRITTEN_NORMAL
}

/// Where each machine is heard from on headphones. Every one has a place
/// of its own around the listener, as players in a room have, and the
/// wind does not stay still.
///
/// A machine placed alone reaches each ear once, so it keeps its colour:
/// only a mix heard from two places at once is hollowed out, which is why
/// the machines are placed one by one and not as the stereo mix they make.
struct Stage {
    sequence: Orbit,
    lead: Orbit,
    sequence2: Orbit,
    lead2: Orbit,
    /// The bass and the kick, straight ahead.
    centre: Orbit,
    snare: Orbit,
    hat: Orbit,
    strings: [Orbit; 2],
    echo: [Orbit; 2],
    wind: [Orbit; 2],
    /// The recorded kit is already mixed in stereo: it is heard as a
    /// whole, from in front.
    kit: Pair,
}

/// Where the machines stand, in degrees from straight ahead, to the right
/// when positive. The lead is all but straight ahead, a little to the
/// right, and the sequence a little to the left, as in stereo: the melody
/// is in front of the listener, not beside him. Each one's echo answers
/// from far on the other side; the strings are wide; the drums are a kit
/// seen from in front.
const SEQUENCE_AT: f64 = -20.0;
const LEAD_AT: f64 = 7.0;
/// The second sequence and the second lead, across from the first.
const SEQUENCE2_AT: f64 = 24.0;
const LEAD2_AT: f64 = -26.0;
const SNARE_AT: f64 = 14.0;
const HAT_AT: f64 = -30.0;
const STRINGS_AT: f64 = 58.0;
const ECHO_AT: f64 = 85.0;

/// The wind starts behind the listener, either side, and goes round: the
/// seconds each of its two halves takes for a turn. They go opposite
/// ways and at different paces, so that it is never in the same place
/// twice.
const WIND_AT: f64 = 125.0;
const WIND_TURN_SECONDS: (f64, f64) = (57.0, -73.0);

/// What each machine is scaled by when it is placed, so that it weighs
/// in the piece what it weighs in stereo. There, a machine is in both
/// sides at levels of its own (the hat at 1.2 and 0.8, the lead at 0.3
/// and 0.8); placed, each ear hears it according to where it stands. The
/// two do not come to the same loudness, and left alone the lead comes
/// out 2 dB up and the hat 3 dB down. Worked out from those levels and
/// from what each ear hears at each place.
const SEQUENCE_PLACED: f32 = 0.8;
/// And a line the piece declares for itself, which shares its power
/// between the two sides as a moved line does: see [`panned`].
pub(crate) const LINE_PLACED: f32 = SEQUENCE_PLACED;
const LEAD_PLACED: f32 = 0.8;
const AHEAD: f32 = 1.3;
const SNARE_PLACED: f32 = 1.2;
const HAT_PLACED: f32 = 1.35;
const STRINGS_PLACED: f32 = 0.92;
const ECHO_PLACED: f32 = 0.96;
const WIND_PLACED: f32 = 1.1;

/// What the machines are scaled by as a whole when they are placed, so
/// that the piece is as loud for headphones as it is in stereo. Set by
/// measurement.
const PLACED_LEVEL: f32 = 1.0;

impl Stage {
    /// `pans` says where the lines stand: see [`bearing`].
    fn new(pans: [f32; SYNTHS], sample_rate: f64) -> Self {
        let at = |degrees: f64| Orbit::new((degrees / 360.0).rem_euclid(1.0), 0.0, sample_rate);
        let moving = |degrees: f64, seconds: f64| {
            Orbit::new(
                (degrees / 360.0).rem_euclid(1.0),
                1.0 / seconds,
                sample_rate,
            )
        };
        Self {
            sequence: at(bearing(0, pans[0])),
            lead: at(bearing(2, pans[2])),
            sequence2: at(bearing(3, pans[3])),
            lead2: at(bearing(4, pans[4])),
            centre: at(0.0),
            snare: at(SNARE_AT),
            hat: at(HAT_AT),
            strings: [at(-STRINGS_AT), at(STRINGS_AT)],
            echo: [at(-ECHO_AT), at(ECHO_AT)],
            wind: [
                moving(-WIND_AT, WIND_TURN_SECONDS.0),
                moving(WIND_AT, WIND_TURN_SECONDS.1),
            ],
            kit: Pair::new(30.0, sample_rate),
        }
    }

    /// Puts the lines where `pans` says they stand. Each goes there
    /// over a moment, as anything placed does.
    fn place(&mut self, pans: [f32; SYNTHS]) {
        for (orbit, index) in [
            (&mut self.sequence, 0),
            (&mut self.lead, 2),
            (&mut self.sequence2, 3),
            (&mut self.lead2, 4),
        ] {
            orbit.face((bearing(index, pans[index]) / 360.0).rem_euclid(1.0));
        }
    }

    /// Moves what moves.
    fn advance(&mut self, dt: f64) {
        for wind in &mut self.wind {
            wind.advance(dt);
        }
    }
}

/// How wide the machines' stereo mix is made for loudspeakers: what its
/// two sides do not share against what they share, in decibels, and the
/// most it may be widened to get there. The records this music is
/// modelled on, Oxygène, Équinoxe, State Azure, sit between -4 and -7; a
/// written piece carried by a bass and a beat came out at -10, one built
/// on an arpeggio at -6. The first is widened and the second left alone.
///
/// The most it may be widened went up when the lead came to the middle
/// and the sequence nearer to it: those two were half of what the sides
/// did not share. What is widened now is the echo, the strings and the
/// drums, which is where the records get their width too.
const STEREO_BREADTH: (f32, f32) = (-6.5, 2.6);

/// What the machines add to one frame.
pub(crate) struct MachinesFrame {
    /// Straight to the listener.
    pub direct: (f32, f32),
    /// Into the reverberation.
    pub send: (f32, f32),
    /// Into the room that holds still, for the sounds that ask for it.
    pub still: (f32, f32),
}

pub(crate) struct Machines {
    /// Where the piece puts each of the twelve notes.
    tuning: Tuning,
    sample_rate: f32,
    brightness: f32,
    pad: [PadVoice; PAD_VOICES],
    pad_rise: f32,
    pad_fall: f32,
    pad_tone: Filter,
    pad_tone_hertz: f32,
    pad_mouth: Mouth,
    ensemble: Ensemble,
    phaser: Phaser,
    sequence: Mono,
    bass: Mono,
    lead: Mono,
    /// A chorus for each synthesiser, and whether the piece gives any of
    /// them effects other than the usual: until it does, the usual mix
    /// is made as it always was.
    chorus: [Chorus; SYNTHS],
    effects: bool,
    /// How each synthesiser's chorus drifts: its pace and its depth.
    drifts: [(f32, f32); SYNTHS],
    /// A cloud of grains for each synthesiser, and how each is set. One
    /// is run only while its sound asks for some of it.
    clouds: Option<[Cloud; SYNTHS]>,
    shapes: [cloud::Shape; SYNTHS],
    /// What wears each line, each side of the pad, each drum of the box
    /// and each side of the recorded kit, for the sounds that ask.
    worn: [Worn; SYNTHS - 1],
    worn_pad: [Worn; 2],
    worn_drums: [Worn; 5],
    /// The recorded voice that shapes each line, for the lines whose
    /// sound names one that was given: see [`Machines::spoken_by`].
    vocoders: [Option<Box<Vocoder>>; SYNTHS - 1],
    /// The clap, the open hat and the cymbal, which only a rhythm box
    /// has; whether the piece has played one yet, since until it has
    /// they are not run; and what wears each.
    more: [Box1; 3],
    more_awake: bool,
    worn_more: [Worn; 3],
    /// An echo for each synthesiser that asks for a time of its own, the
    /// time each asks for in steps, and how long a step is in seconds.
    own: [Echo; SYNTHS],
    delays: [f32; SYNTHS],
    /// For each of those echoes, how many frames it is still run once
    /// its synthesiser no longer asks for it: see [`ECHO_RINGS_SECONDS`].
    rings: [u32; SYNTHS],
    step_seconds: f32,
    /// How many steps have gone by in this pass of the section, and how
    /// much of a step a frame is: what puts a slow oscillator counted in
    /// steps in its place when it starts to count, or wakes.
    into: f64,
    step_turn: f64,
    /// The second sequence and the second lead, and whether the piece
    /// has played either yet: until it has, they are not run.
    sequence2: Mono,
    lead2: Mono,
    seconds_awake: bool,
    /// The pad, and whether the piece has played it yet: until it has,
    /// it is not run.
    poly: Poly,
    poly_awake: bool,
    drums: [Box1; 3],
    /// The recorded kit, and the kit each drum is taken from: the
    /// drums' unless the piece gives a drum its own.
    kit: Option<Kit>,
    kits: [DrumKit; Drum::COUNT],
    pump: Pump,
    /// How far the kick has what gives way under it ducked in the frame
    /// just made, for the sounds that give way outside the machines.
    duck: f32,
    /// The loudspeaker after a chord driven as one sound: where each
    /// side has got to, and how fast it follows.
    cone: [f32; 2],
    cone_follow: f32,
    /// The hand drum, for the pieces that ask for it.
    hand: HandDrum,
    echo: Echo,
    wind: [Noise; 2],
    wind_band: [Filter; 2],
    wind_turn: [f32; 2],
    wind_colours: [[Filter; 2]; 3],
    wind_profile: WindProfile,
    wind_weights: [f32; 4],
    wind_gust: f32,
    wind_level: f32,
    wind_goal: f32,
    wind_gain: f32,
    /// How much of the echoes comes back, the tape's and each
    /// synthesiser's own: `1` unless a section shuts them.
    echoes: f32,
    /// What a sound that is not one of the machines feeds the echo, for
    /// the next frame: a line the piece declares for itself.
    fed: Option<(f32, f32)>,
    /// And what such a line's echo of its own time gives back, kept
    /// where the line is played: heard with the machines' echoes.
    repeats: Option<(f32, f32)>,
    /// The drums that are played outside, from a recorded kit read in
    /// a bank: the box does not sound them, and each comes in with
    /// every frame, to be mixed, driven and worn as a drum is.
    outside: [bool; Drum::COUNT],
    recorded: Option<[(f32, f32); Drum::COUNT]>,
    worn_outside: [[Worn; 2]; Drum::COUNT],
    mix: Mix,
    mix_goal: Mix,
    mix_glide: f32,
    fixed_mix: bool,
    reading_texture: Option<ScoreTexture>,
    /// The equaliser of each of [`EQS`], a filter a side, and the hertz
    /// each was last set to.
    eqs: [[Filter; 2]; EQS],
    eq_hertz: [f32; EQS],
    /// Where they are heard from, when the piece is for headphones.
    stage: Option<Stage>,
    /// Where the piece has its lines stand, for a stage made later.
    pans: [f32; SYNTHS],
    /// What makes their stereo mix wider, when it is for loudspeakers.
    widen: Widen,
    /// For one track of a piece rendered in tracks: how much the whole
    /// piece is widened at this frame, which it is widened by too.
    pub(crate) widen_led: Option<f32>,
    /// Which machines are heard, and how much of the wind is let through
    /// as that changes: the others' levels glide with the mix.
    heard: Heard,
    wind_heard: f32,
}

impl Machines {
    #[cfg(test)]
    pub(crate) fn new(rng: Rng, sample_rate: f64, sounds: &Sounds) -> Self {
        Self::with_resources(rng, sample_rate, sounds, true)
    }

    pub(crate) fn with_resources(
        mut rng: Rng,
        sample_rate: f64,
        sounds: &Sounds,
        full: bool,
    ) -> Self {
        let rate = sample_rate as f32;
        Self {
            tuning: Tuning::EQUAL,
            sample_rate: rate,
            brightness: 0.5,
            pad: [PadVoice::default(); PAD_VOICES],
            pad_rise: smoothing(1.4, rate),
            pad_fall: smoothing(2.2, rate),
            pad_tone: Filter::new(sounds.strings_tone, 0.7, rate),
            pad_tone_hertz: sounds.strings_tone,
            pad_mouth: Mouth::new(sounds.strings_vowel, Singer::Off, false, rate),
            ensemble: Ensemble::new(rate),
            phaser: Phaser::new(rng.unit() as f32, sounds.phaser, rate),
            sequence: Mono::new(sounds.sequence, rate).drawing(0),
            bass: Mono::new(sounds.bass, rate).drawing(1),
            lead: Mono::new(sounds.lead, rate).drawing(2),
            chorus: std::array::from_fn(|_| Chorus::new(rate)),
            effects: Mix::of(sounds).has_effects() || delays(sounds).iter().any(|d| *d > 0.0),
            drifts: drifts(sounds),
            clouds: full.then(|| std::array::from_fn(|which| Cloud::new(rate, which as u64))),
            shapes: shapes(sounds),
            worn: [Worn::default(); SYNTHS - 1],
            worn_pad: [Worn::default(); 2],
            worn_drums: [Worn::default(); 5],
            vocoders: [const { None }; SYNTHS - 1],
            more_awake: false,
            worn_more: [Worn::default(); 3],
            own: std::array::from_fn(|_| Echo::new(rate)),
            delays: delays(sounds),
            rings: [0; SYNTHS],
            step_seconds: 0.125,
            into: 0.0,
            step_turn: 1.0 / (0.125 * sample_rate),
            sequence2: Mono::new(sounds.sequence2, rate).drawing(3),
            lead2: Mono::new(sounds.lead2, rate).drawing(4),
            seconds_awake: false,
            poly: Poly::new(sounds.pad, rate),
            poly_awake: false,
            drums: [
                Box1::new(Drum::Kick, &mut rng, rate),
                Box1::new(Drum::Snare, &mut rng, rate),
                Box1::new(Drum::Hat, &mut rng, rate),
            ],
            kit: full.then(|| Kit::new(sample_rate)),
            kits: kits(sounds),
            pump: Pump::new(rate),
            duck: 0.0,
            cone: [0.0; 2],
            cone_follow: cone_follow(rate),
            hand: HandDrum::new(rate),
            echo: Echo::new(rate),
            wind: [Noise::new(&mut rng), Noise::new(&mut rng)],
            wind_band: [0, 1].map(|_| Filter::new(600.0, 3.0, rate)),
            wind_turn: [rng.unit() as f32, rng.unit() as f32],
            // Made last of what the chance makes, so that everything
            // made before them is what it was.
            more: [
                Box1::new(Drum::Clap, &mut rng, rate),
                Box1::new(Drum::Open, &mut rng, rate),
                Box1::new(Drum::Crash, &mut rng, rate),
            ],
            wind_colours: std::array::from_fn(|_| std::array::from_fn(|_| Filter::default())),
            wind_profile: WindProfile::Classic,
            wind_weights: [1.0, 0.0, 0.0, 0.0],
            wind_gust: 1.0,
            wind_level: 0.0,
            wind_goal: 0.0,
            wind_gain: 0.0,
            echoes: 1.0,
            fed: None,
            repeats: None,
            outside: [false; Drum::COUNT],
            recorded: None,
            worn_outside: [[Worn::default(); 2]; Drum::COUNT],
            mix: Mix::of(sounds),
            mix_goal: Mix::of(sounds),
            mix_glide: smoothing(MIX_GLIDE_SECONDS, rate),
            fixed_mix: false,
            reading_texture: None,
            eqs: std::array::from_fn(|index| {
                let hertz = Mix::of(sounds).eq_hertz[index];
                [0, 1].map(|_| Filter::new(hertz, EQ_WIDTH, rate))
            }),
            eq_hertz: Mix::of(sounds).eq_hertz,
            stage: None,
            pans: pans(sounds),
            widen: Widen::new(STEREO_BREADTH.0, STEREO_BREADTH.1, rate),
            widen_led: None,
            heard: Heard::ALL,
            wind_heard: 1.0,
        }
    }

    /// Gives each line the recorded voice its sound names, from the
    /// bank that holds it. A line whose voice no bank holds has none,
    /// and sounds as it is written. Done once, before anything plays:
    /// this is where a recording is measured.
    pub(crate) fn spoken_by(mut self, sounds: &Sounds, bank: Option<&SoundBank>) -> Self {
        for (vocoder, layer) in self.vocoders.iter_mut().zip(Layer::ALL) {
            let patch = sounds.patch(layer);
            *vocoder = patch
                .spoken
                .and_then(|label| bank?.recorded(label))
                .map(|take| {
                    Box::new(Vocoder::new(
                        take.clone(),
                        patch,
                        f64::from(self.sample_rate),
                    ))
                });
        }
        self
    }

    pub(crate) fn start_wind_profile(&mut self, profile: WindProfile) {
        self.wind_profile = profile;
        self.wind_weights = std::array::from_fn(|i| f32::from(i == profile as usize));
    }

    pub(crate) fn set_wind_profile(&mut self, profile: WindProfile) {
        self.wind_profile = profile;
    }

    /// Chooses which machines are heard; see [`Heard`]. The others play
    /// on unheard, so that one let back in is where it would have been.
    /// How much the machines' sum is widened at this frame.
    pub(crate) fn widened(&self) -> f32 {
        self.widen.more()
    }

    /// A validated reading score cannot play both groups or curve its mix.
    pub(crate) fn use_reading_texture(&mut self, texture: ScoreTexture) {
        self.reading_texture = Some(texture);
        self.fixed_mix = true;
    }

    pub(crate) fn set_heard(&mut self, heard: Heard) {
        self.fixed_mix = false;
        self.heard = heard;
    }

    /// As `set_heard`, with nothing left of what is left out: for
    /// machines that start with it out, where `set_heard` fades it.
    pub(crate) fn hear_at_once(&mut self, heard: Heard) {
        self.set_heard(heard);
        if !heard.is_all() {
            self.mix = self.mix.only(heard);
        }
        self.wind_heard = if heard.has(heard::WIND) { 1.0 } else { 0.0 };
    }

    /// Places the machines around the listener, for headphones. Without
    /// this they play in plain stereo, which is what loudspeakers want.
    pub(crate) fn for_headphones(&mut self) {
        self.stage = Some(Stage::new(self.pans, f64::from(self.sample_rate)));
    }

    /// Rate and depth do not change tuning, envelopes, or oscillator phase.
    pub(crate) fn set_modulation(&mut self, sounds: &Sounds) {
        for (mono, layer) in [
            &mut self.sequence,
            &mut self.bass,
            &mut self.lead,
            &mut self.sequence2,
            &mut self.lead2,
        ]
        .into_iter()
        .zip(Layer::ALL)
        {
            let patch = sounds.patch(layer);
            mono.patch.rate = patch.rate;
            mono.patch.depth = patch.depth;
        }
    }

    /// Changes how the machines are set, while they play. Notes already
    /// sounding carry on; the new settings are heard from the next ones.
    pub(crate) fn set_sounds(&mut self, sounds: &Sounds) {
        // A slow oscillator that kept to its `rate` and is now counted
        // in steps was anywhere: it is put where the steps gone by in
        // this pass bring it. One already counted in steps is left to
        // turn, so that a pace moved by a curve is followed.
        let (frames, into) = (self.step_frames(), self.into as f32);
        for (mono, patch) in [
            (&mut self.sequence, sounds.sequence),
            (&mut self.bass, sounds.bass),
            (&mut self.lead, sounds.lead),
            (&mut self.sequence2, sounds.sequence2),
            (&mut self.lead2, sounds.lead2),
        ] {
            let counted = mono.patch.turn > 0.0;
            mono.set_patch(patch);
            if !counted && patch.turn > 0.0 {
                mono.keep_time(frames, into);
            }
        }
        for (vocoder, layer) in self.vocoders.iter_mut().zip(Layer::ALL) {
            if let Some(vocoder) = vocoder {
                vocoder.set(sounds.patch(layer));
            }
        }
        let counted = self.poly.notes[0].patch.turn > 0.0;
        self.poly.set_patch(sounds.pad);
        if !counted && sounds.pad.turn > 0.0 {
            self.poly.keep_time(frames, into);
        }
        self.pad_tone_hertz = sounds.strings_tone;
        if sounds.strings_vowel != self.pad_mouth.vowel {
            self.pad_mouth.set(sounds.strings_vowel, self.sample_rate);
        }
        self.phaser.rate = sounds.phaser;
        self.kits = kits(sounds);
        // The levels glide to their new values: a jump would click.
        self.mix_goal = Mix::of(sounds);
        self.fixed_mix = self.fixed_mix && self.mix_goal == self.mix;
        self.pans = pans(sounds);
        if let Some(stage) = &mut self.stage {
            stage.place(self.pans);
        }
        // Once a piece has asked for effects it keeps them, so that an
        // amount gliding back to the usual gets there.
        self.effects |= self.mix_goal.has_effects();
        self.drifts = drifts(sounds);
        self.shapes = shapes(sounds);
        self.delays = delays(sounds);
        self.effects |= self.delays.iter().any(|delay| *delay > 0.0);
        self.time_own_echoes();
    }

    /// Puts every machine in the piece's tuning. A note already sounding
    /// stays where it is: the next one is played in the new tuning. A
    /// line that asks the bank for its instrument keeps to the keyboard's
    /// equal steps on its synthesiser too, which is what plays it when
    /// there is no bank: see [`Played::tuning`].
    pub(crate) fn set_tuning(&mut self, tuning: Tuning, sounds: &Sounds) {
        self.tuning = tuning;
        for (mono, layer) in [
            &mut self.sequence,
            &mut self.bass,
            &mut self.lead,
            &mut self.sequence2,
            &mut self.lead2,
        ]
        .into_iter()
        .zip(Layer::ALL)
        {
            mono.tuning = Played::tuning(sounds.patch(layer).played, tuning);
        }
        self.poly.set_tuning(tuning);
    }

    /// How many frames a step of the piece lasts.
    fn step_frames(&self) -> f32 {
        self.step_seconds * self.sample_rate
    }

    /// Puts every slow oscillator counted in steps where this pass of
    /// the section has it.
    fn keep_time(&mut self) {
        let (frames, into) = (self.step_frames(), self.into as f32);
        for mono in [
            &mut self.sequence,
            &mut self.bass,
            &mut self.lead,
            &mut self.sequence2,
            &mut self.lead2,
        ] {
            mono.keep_time(frames, into);
        }
        self.poly.keep_time(frames, into);
    }

    /// Runs the second sequence and the second lead from now on. Not run
    /// until now, they were not turning either.
    fn wake_seconds(&mut self) {
        if !self.seconds_awake {
            self.seconds_awake = true;
            let (frames, into) = (self.step_frames(), self.into as f32);
            self.sequence2.keep_time(frames, into);
            self.lead2.keep_time(frames, into);
        }
    }

    /// Gives each echo a machine has to itself the time its sound asks.
    fn time_own_echoes(&mut self) {
        for (echo, delay) in self.own.iter_mut().zip(self.delays) {
            if delay > 0.0 {
                echo.set_frames(delay * self.step_seconds * self.sample_rate);
            }
        }
    }

    /// How far down the kick brings a sound that takes all of the pump,
    /// in the frame just made: `0` is not at all. A line played outside
    /// the machines gives way by its own share of it.
    pub(crate) fn duck(&self) -> f32 {
        self.duck
    }

    /// Feeds the echo what a sound outside the machines sends it, on
    /// each side: heard from the next frame on, with the echoes of the
    /// machines and through the same tape.
    /// Says which drums are played outside, from a recorded kit: the
    /// machines no longer sound them, and still follow their kick.
    pub(crate) fn drums_outside(&mut self, outside: [bool; Drum::COUNT]) {
        self.outside = outside;
    }

    /// Hands over this frame of each drum played outside, as its kit
    /// gives it: the machines put it at its level and through what the
    /// drums go through.
    pub(crate) fn feed_drums(&mut self, frames: [(f32, f32); Drum::COUNT]) {
        self.recorded = Some(frames);
    }

    pub(crate) fn feed_echo(&mut self, left: f32, right: f32) {
        self.fed = Some((left, right));
    }

    /// Takes the repeats of an echo kept outside the machines, one a
    /// line has in its own time: heard from the next frame on with the
    /// machines' echoes, at their level and shut with them.
    pub(crate) fn feed_repeats(&mut self, left: f32, right: f32) {
        self.repeats = Some((left, right));
    }

    /// How many frames an echo of so many steps is late by, at the
    /// tempo the machines are played at.
    pub(crate) fn echo_frames(&self, steps: f32) -> f32 {
        steps * self.step_frames()
    }

    /// Says how much of the echoes comes back, from `0` to `1`. What is
    /// fed to them is not changed: shut, they go on unheard, and are
    /// where they would have been when they are let back. What they
    /// would have sent to the reverberation is not sent while they are
    /// shut.
    pub(crate) fn set_echoes(&mut self, share: f32) {
        self.echoes = share;
    }

    /// Sets the level the wind rises or falls to, from `0` to `1`.
    pub(crate) fn set_wind(&mut self, level: f32) {
        self.wind_goal = level;
    }

    /// Hands one event of the piece to the machine it is for.
    pub(crate) fn play(&mut self, event: &Event) {
        // Whatever plays it, a kick is what the pump follows.
        if let Event::Drum {
            drum: Drum::Kick,
            late,
            ..
        } = *event
        {
            self.pump.play(late);
        }
        // And a closed hat closes the open one, whatever kit plays it.
        if let Event::Drum {
            drum: Drum::Hat | Drum::HatPedal,
            late,
            ..
        } = *event
        {
            if self.more_awake {
                self.more[1].close(late);
            }
        }
        match *event {
            Event::Chord { notes, count, .. } => {
                // The chord before fades out under the new one.
                for voice in &mut self.pad {
                    voice.target = 0.0;
                }
                for note in notes.into_iter().take(count) {
                    // A voice already given a note of this chord is not
                    // given another: it has barely begun to rise, so it
                    // is the quietest of all, and going by loudness alone
                    // every note of the chord landed on it. Once the
                    // twelve voices had all been used, a chord of four
                    // notes was one note.
                    let quietest = (0..PAD_VOICES)
                        .min_by(|a, b| {
                            let taken = |index: usize| self.pad[index].target > 0.0;
                            taken(*a)
                                .cmp(&taken(*b))
                                .then(self.pad[*a].level.total_cmp(&self.pad[*b].level))
                        })
                        .unwrap_or(0);
                    let step = hertz(note) * self.tuning.bend(note) / self.sample_rate;
                    let voice = &mut self.pad[quietest];
                    // Seven cents either side, and an octave above.
                    voice.steps = [step * 0.996, step * 1.004, step * 2.002];
                    voice.target = 1.0;
                    // Keep it from being taken again for this chord.
                    voice.level = voice.level.max(1e-4);
                }
            }
            Event::Stack {
                notes,
                count,
                velocity,
                seconds,
                late,
            } => {
                // Not run until now, it was not turning either.
                if !self.poly_awake {
                    self.poly_awake = true;
                    self.poly.keep_time(self.step_frames(), self.into as f32);
                }
                self.poly.play(&notes[..count], velocity, seconds, late);
            }
            // A synthesiser has no pedal: its note is as long as written.
            Event::Note {
                layer,
                note,
                velocity,
                seconds,
                late,
                slide,
                pedal: _,
            } => match layer {
                Layer::Sequence => self.sequence.play(note, velocity, seconds, late, slide),
                Layer::Bass => self.bass.play(note, velocity, seconds, late, slide),
                Layer::Lead => self.lead.play(note, velocity, seconds, late, slide),
                Layer::Sequence2 => {
                    self.wake_seconds();
                    self.sequence2.play(note, velocity, seconds, late, slide);
                }
                Layer::Lead2 => {
                    self.wake_seconds();
                    self.lead2.play(note, velocity, seconds, late, slide);
                }
                // A line of the piece's own is not one of the machines:
                // the engine plays it, and its notes do not come here.
                Layer::Named(_) => {}
            },
            // A breath is drawn by the voice that will sing. A line of
            // the piece's own has its synthesiser elsewhere, and draws
            // it there.
            Event::Breath {
                layer,
                seconds,
                late,
            } => match layer {
                Layer::Sequence => self.sequence.inhale(seconds, late),
                Layer::Bass => self.bass.inhale(seconds, late),
                Layer::Lead => self.lead.inhale(seconds, late),
                Layer::Sequence2 => {
                    self.wake_seconds();
                    self.sequence2.inhale(seconds, late);
                }
                Layer::Lead2 => {
                    self.wake_seconds();
                    self.lead2.inhale(seconds, late);
                }
                Layer::Named(_) => {}
            },
            // Each drum is played by the kit it is taken from: the
            // drums' own, unless the piece gives it another.
            Event::Drum {
                drum,
                velocity,
                late,
            } if !self.outside[drum.place()] => {
                let place = drum.place();
                match self.kits[place] {
                    // The recorded kit mixes its drums itself: a drum's
                    // level beside the others is given to its stroke.
                    DrumKit::Recorded => {
                        if let Some(kit) = &mut self.kit {
                            kit.play(
                                drum,
                                recorded_strength(drum, velocity),
                                late,
                                band::DRUMS_LEVEL * self.mix.drum[place],
                            );
                        }
                    }
                    DrumKit::Hand => self.hand.play(drum, velocity, late),
                    // One of the boxes: its three drums, or the clap,
                    // the open hat and the cymbal, which are not run
                    // until a piece plays one.
                    boxed => match place.checked_sub(3) {
                        None => self.drums[place].play(velocity, late, boxed),
                        Some(more) => {
                            self.more_awake = true;
                            self.more[more].play(velocity, late, boxed);
                        }
                    },
                }
            }
            // A drum played outside is struck there.
            Event::Drum { .. } => {}
            Event::Wind { level } => self.set_wind(level),
            Event::Echo { seconds } => self.echo.set_frames(seconds as f32 * self.sample_rate),
            // No machine has a pedal: the engine hands it to an instrument.
            Event::Pedal { .. } => {}
            Event::Step { seconds, into } => {
                self.step_seconds = seconds as f32;
                self.step_turn = 1.0 / (seconds * f64::from(self.sample_rate));
                self.into = into;
                // A recorded voice starts again with the section.
                for vocoder in self.vocoders.iter_mut().flatten() {
                    vocoder.start(into * seconds);
                }
                self.time_own_echoes();
                self.keep_time();
            }
            Event::Pace { seconds } => {
                self.step_seconds = seconds as f32;
                self.step_turn = 1.0 / (seconds * f64::from(self.sample_rate));
                self.time_own_echoes();
                let frames = self.step_frames();
                for mono in [
                    &mut self.sequence,
                    &mut self.bass,
                    &mut self.lead,
                    &mut self.sequence2,
                    &mut self.lead2,
                ] {
                    mono.pace(frames);
                }
                self.poly.pace(frames);
            }
        }
    }

    /// Moves the slow parts forward by `dt` seconds. `brightness`, from
    /// `0` to `1`, opens the filters.
    pub(crate) fn control(&mut self, dt: f64, brightness: f32) {
        if let Some(stage) = &mut self.stage {
            stage.advance(dt);
        }
        let dt = dt as f32;
        self.brightness = brightness;
        if self.reading_texture != Some(ScoreTexture::Lines) {
            self.phaser.control(dt);
            self.pad_tone.set(
                self.pad_tone_hertz * (0.45 + 1.1 * brightness),
                0.7,
                self.sample_rate,
            );
        }
        // The wind rises and falls over several seconds, and its pitch
        // wanders as it does.
        self.wind_level += (self.wind_goal - self.wind_level) * (dt / 5.0).min(1.0);
        for (side, band) in self.wind_band.iter_mut().enumerate() {
            let rate = [0.047, 0.031][side];
            self.wind_turn[side] = (self.wind_turn[side] + rate * dt).fract();
            let hz = 520.0 * 2f32.powf(1.7 * (self.wind_turn[side] * TAU).sin());
            band.set(hz, 3.0, self.sample_rate);
        }
        for side in 0..2 {
            let drift = (self.wind_turn[side] * TAU).sin();
            self.wind_colours[0][side].set(1800.0 + 250.0 * drift, 0.7, self.sample_rate);
            self.wind_colours[1][side].set(240.0 + 80.0 * drift, 1.1, self.sample_rate);
            self.wind_colours[2][side].set(
                1100.0 * 2f32.powf(0.45 * drift),
                12.0,
                self.sample_rate,
            );
        }
        let surge =
            0.5 + 0.25 * (TAU * self.wind_turn[0]).sin() + 0.25 * (TAU * self.wind_turn[1]).sin();
        self.wind_gust = 0.6 + 1.1 * surge * surge;
        let wind_heard = if self.heard.has(heard::WIND) {
            1.0
        } else {
            0.0
        };
        self.wind_heard += (wind_heard - self.wind_heard) * (dt / HEARD_SECONDS).min(1.0);
        self.wind_gain = WIND_LEVEL * self.wind_level * self.wind_heard;
    }

    /// One frame of the machines.
    pub(crate) fn tick(&mut self) -> MachinesFrame {
        self.into += self.step_turn;
        let pad = if self.reading_texture == Some(ScoreTexture::Lines) {
            (0.0, 0.0)
        } else {
            let mut strings = 0.0f32;
            for voice in &mut self.pad {
                let rate = if voice.target > voice.level {
                    self.pad_rise
                } else {
                    self.pad_fall
                };
                voice.level += (voice.target - voice.level) * rate;
                if voice.level < 1e-5 {
                    voice.level = 0.0;
                    continue;
                }
                let wave = voice.saws[0].tick(voice.steps[0])
                    + voice.saws[1].tick(voice.steps[1])
                    + 0.4 * voice.saws[2].tick(voice.steps[2]);
                strings += wave * voice.level;
            }
            let strings = self.pad_tone.tick(0.2 * strings).low;
            // With a vowel, the string machine is a choir: the same crowd
            // of sawtooths through a mouth, before the ensemble spreads it.
            let strings = self.pad_mouth.tick(strings);
            let (left, right) = self.ensemble.tick(strings);
            self.phaser.tick(left, right)
        };
        if !self.fixed_mix {
            let goal = if self.heard.is_all() {
                self.mix_goal
            } else {
                self.mix_goal.only(self.heard)
            };
            self.mix.glide(&goal, self.mix_glide);
            for (index, eq) in self.eqs.iter_mut().enumerate() {
                let hertz = self.mix.eq_hertz[index];
                if hertz != self.eq_hertz[index] {
                    self.eq_hertz[index] = hertz;
                    for side in eq {
                        side.set(hertz, EQ_WIDTH, self.sample_rate);
                    }
                }
            }
        }
        let mix = self.mix;
        let [eq_left, eq_right] = &mut self.eqs[SYNTHS];
        let pad = (
            equalised(eq_left, pad.0, mix.eq[SYNTHS]),
            equalised(eq_right, pad.1, mix.eq[SYNTHS]),
        );
        // Under a kick the strings give way, as much as the drums' `pump`
        // says, and each synthesiser takes the share of it that its own
        // sound says: all of it for the bass and the pad unless told,
        // none for the lines. See [`SYNTHS`] for their order.
        let duck = PUMP_DEPTH * mix.drums_pump * self.pump.tick();
        self.duck = duck;
        let give = 1.0 - duck;
        let gives = |synth: usize| 1.0 - duck * mix.pump[synth];
        let pad_level = give * PAD_LEVEL * mix.strings;
        let pad = (pad_level * pad.0, pad_level * pad.1);

        let tone = 0.6 + 0.8 * self.brightness;
        // The pad sits with the strings: across both sides, into the
        // reverberation as they are, and from their seats on headphones.
        let strings = pad;
        let rate = self.sample_rate;
        let poly = if self.poly_awake {
            let level = gives(5) * POLY_LEVEL * mix.pad;
            let poly = self.poly.tick(tone);
            // Driven as one sound: the notes of the chord are pushed
            // into the same curve together, so that each bends the
            // others, and what comes of it is dulled as a loudspeaker
            // dulls an amplifier. A pad that is not asked for it is
            // left as it is.
            let poly = if mix.pad_grind > 1e-4 {
                // By how loud the chord is, as its loudest note is.
                let loud = self
                    .poly
                    .notes
                    .iter()
                    .fold(0.0f32, |loud, note| loud.max(note.level));
                if loud > 1e-4 {
                    let follow = self.cone_follow;
                    let [left, right] = &mut self.cone;
                    (
                        ground(poly.0, loud, mix.pad_grind, left, follow),
                        ground(poly.1, loud, mix.pad_grind, right, follow),
                    )
                } else {
                    poly
                }
            } else {
                poly
            };
            // Worn as a chord, both sides read at the same moments.
            let (crush, downsample) = (mix.crush[5], mix.downsample[5]);
            let poly = (
                self.worn_pad[0].tick(poly.0, crush, downsample, WORN_CHORD, rate),
                self.worn_pad[1].tick(poly.1, crush, downsample, WORN_CHORD, rate),
            );
            let [eq_left, eq_right] = &mut self.eqs[5];
            let poly = (
                equalised(eq_left, poly.0, mix.eq[5]),
                equalised(eq_right, poly.1, mix.eq[5]),
            );
            (level * poly.0, level * poly.1)
        } else {
            (0.0, 0.0)
        };
        let pad = if self.poly_awake {
            (pad.0 + poly.0, pad.1 + poly.1)
        } else {
            pad
        };
        // Each line as its sound has it worn, before its level: what a
        // sound is worn to does not change with how loud it is mixed.
        let mut worn = |which: usize, line: f32| {
            let (crush, downsample) = (mix.crush[which], mix.downsample[which]);
            self.worn[which].tick(line, crush, downsample, WORN_LINE, rate)
        };
        // Before that, each line through its recorded voice, if it has
        // one: the voice is part of what the sound is. A line with none
        // is not touched.
        let vocoders = &mut self.vocoders;
        let mut spoken = |which: usize, line: f32| match &mut vocoders[which] {
            Some(vocoder) => vocoder.tick(line, mix.vocoder[which]),
            None => line,
        };
        // And after it, each through its equaliser.
        let [eq_sequence, eq_bass, eq_lead, eq_sequence2, eq_lead2, ..] = &mut self.eqs;
        let (sequence, lead, bass) = if self.reading_texture == Some(ScoreTexture::Strings) {
            (0.0, 0.0, 0.0)
        } else {
            let sequence = worn(0, spoken(0, self.sequence.tick(tone)));
            let sequence = equalised(&mut eq_sequence[0], sequence, mix.eq[0]);
            let sequence = gives(0) * SEQUENCE_LEVEL * mix.sequence * sequence;
            let lead = worn(2, spoken(2, self.lead.tick(tone)));
            let lead = equalised(&mut eq_lead[0], lead, mix.eq[2]);
            let lead = gives(2) * LEAD_LEVEL * mix.lead * lead;
            let bass = worn(1, spoken(1, self.bass.tick(1.0)));
            let bass = equalised(&mut eq_bass[0], bass, mix.eq[1]);
            let bass = gives(1) * BASS_LEVEL * mix.bass * bass;
            (sequence, lead, bass)
        };
        // The lead is all but in the middle, a shade to the right, and
        // the sequence leans left without being left there; the echo
        // answers each from the other side, which is where the width
        // comes from. Further apart, as they were, a whole album has its
        // melody in one ear and its accompaniment in the other.
        let notes = (
            mix.sides[0].0 * sequence + mix.sides[2].0 * lead,
            mix.sides[0].1 * sequence + mix.sides[2].1 * lead,
        );
        // A second line of a kind stands across from the first: the
        // second lead to the left where the first is a shade right, the
        // second sequence to the right. Two lines from one place are one
        // thick line; apart, each can be followed.
        let (sequence2, lead2) = if self.seconds_awake {
            let sequence2 = worn(3, spoken(3, self.sequence2.tick(tone)));
            let lead2 = worn(4, spoken(4, self.lead2.tick(tone)));
            let sequence2 = equalised(&mut eq_sequence2[0], sequence2, mix.eq[3]);
            let lead2 = equalised(&mut eq_lead2[0], lead2, mix.eq[4]);
            (
                gives(3) * SEQUENCE_LEVEL * mix.sequence2 * sequence2,
                gives(4) * LEAD_LEVEL * mix.lead2 * lead2,
            )
        } else {
            (0.0, 0.0)
        };
        let notes = if self.seconds_awake {
            (
                notes.0 + mix.sides[3].0 * sequence2 + mix.sides[4].0 * lead2,
                notes.1 + mix.sides[3].1 * sequence2 + mix.sides[4].1 * lead2,
            )
        } else {
            notes
        };
        // The hand drum sits where the box does: its low stroke with the
        // kick, its high one with the snare, its light one with the hat.
        let hand = self.hand.tick();
        let kick = self.drums[0].tick() + HAND_LEVEL * hand[0];
        let snare = self.drums[1].tick() + HAND_LEVEL * hand[1];
        let hat = self.drums[2].tick() + HAND_LEVEL * hand[2];
        let drums_level = DRUMS_LEVEL * mix.drums;
        // The recorded kit keeps its own seats; a hit of either kit that
        // is still ringing when the piece changes kit is left to finish.
        let kit = self.kit.as_mut().map_or((0.0, 0.0), |kit| kit.tick(1.0));
        let kit = (mix.drums * kit.0, mix.drums * kit.1);
        // Driven, each drum is pushed into saturation on its own, as a
        // synthesiser is.
        let (kick, snare, hat, kit) = if self.effects && mix.drums_drive > 1e-4 {
            let push = 1.0 + DRIVE_PUSH * mix.drums_drive;
            let even = 1.0 + DRIVE_EVEN * mix.drums_drive;
            let driven = |sound: f32| (push * sound).tanh() / even;
            (
                driven(kick),
                driven(snare),
                driven(hat),
                (driven(kit.0), driven(kit.1)),
            )
        } else {
            (kick, snare, hat, kit)
        };
        // Worn, each drum on its own as well, as a machine that kept
        // each of its drums as a recording wore it. The recorded kit has
        // its level by now, and is worn as it was before it.
        let (kick, snare, hat, kit) = {
            let (crush, downsample) = (mix.drums_crush, mix.drums_downsample);
            let whole = (WORN_KIT * mix.drums).max(1e-4);
            let mut worn = |which: usize, drum: f32, full: f32| {
                self.worn_drums[which].tick(drum, crush, downsample, full, rate)
            };
            (
                worn(0, kick, WORN_DRUM),
                worn(1, snare, WORN_DRUM),
                worn(2, hat, WORN_DRUM),
                (worn(3, kit.0, whole), worn(4, kit.1, whole)),
            )
        };
        // Each drum at its level beside the others, after what drives
        // it and wears it: a drum turned down is the same drum, quieter.
        let (kick, snare, hat) = (kick * mix.drum[0], snare * mix.drum[1], hat * mix.drum[2]);
        let drums = (
            drums_level * (kick + 0.8 * snare + 1.2 * hat) + kit.0,
            drums_level * (kick + snare + 0.8 * hat) + kit.1,
        );
        // The drums played outside, from a kit read in a bank: each is
        // driven and worn on its own and then put at its level, as a
        // drum of the box is. They come on both sides, as their kit
        // places them. With none, the drums are what they were, to the
        // bit.
        let outside = self.recorded.take().map(|frames| {
            let driven = self.effects && mix.drums_drive > 1e-4;
            let push = 1.0 + DRIVE_PUSH * mix.drums_drive;
            let even = 1.0 + DRIVE_EVEN * mix.drums_drive;
            let mut sum = (0.0f32, 0.0f32);
            for ((frame, level), worn) in frames.iter().zip(mix.drum).zip(&mut self.worn_outside) {
                let side = |sound: f32, worn: &mut Worn| {
                    let sound = if driven {
                        (push * sound).tanh() / even
                    } else {
                        sound
                    };
                    level
                        * worn.tick(
                            sound,
                            mix.drums_crush,
                            mix.drums_downsample,
                            WORN_DRUM,
                            rate,
                        )
                };
                let [left, right] = worn;
                sum.0 += side(frame.0, left);
                sum.1 += side(frame.1, right);
            }
            (drums_level * sum.0, drums_level * sum.1)
        });
        let drums = match outside {
            Some(outside) => (drums.0 + outside.0, drums.1 + outside.1),
            None => drums,
        };
        // The clap, the open hat and the cymbal, once a piece has played
        // one: driven and worn as the others are, the clap across from
        // the snare, the open hat where the closed one is, the cymbal on
        // the other side.
        let more = if self.more_awake {
            let mut heard = [0.0f32; 3];
            for (which, drum) in heard.iter_mut().enumerate() {
                let struck = self.more[which].tick();
                let struck = if self.effects && mix.drums_drive > 1e-4 {
                    let push = 1.0 + DRIVE_PUSH * mix.drums_drive;
                    (push * struck).tanh() / (1.0 + DRIVE_EVEN * mix.drums_drive)
                } else {
                    struck
                };
                let worn = self.worn_more[which].tick(
                    struck,
                    mix.drums_crush,
                    mix.drums_downsample,
                    WORN_DRUM,
                    rate,
                );
                *drum = worn * mix.drum[3 + which];
            }
            Some(heard)
        } else {
            None
        };
        let drums = match more {
            Some([clap, open, crash]) => (
                drums.0 + drums_level * (clap + 1.2 * open + 0.75 * crash),
                drums.1 + drums_level * (0.85 * clap + 0.8 * open + 1.15 * crash),
            ),
            None => drums,
        };
        // On headphones the clap stands with the snare, and the open hat
        // and the cymbal with the hat.
        let (snare, hat) = match more {
            Some([clap, open, crash]) => (snare + clap, hat + open + crash),
            None => (snare, hat),
        };

        // What the echo is fed, what the reverberation is sent, and the
        // chorus: as the mix has always had them, unless a sound asks
        // otherwise. Then each synthesiser gives each as much as its
        // sound says; the bass and the pad, which are in the middle or
        // on both sides already, go to both sides of each.
        // What the lines and the pad send to the room that holds still.
        let (mut held, mut held_pad) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
        let (fed, sent, pad, pad_sent, apart) = if self.effects {
            let dry = [sequence, bass, lead, sequence2, lead2];
            let near: [f32; 5] = std::array::from_fn(|index| mix.sides[index].0);
            let far: [f32; 5] = std::array::from_fn(|index| mix.sides[index].1);
            let (mut fed, mut sent, mut wet) = ((0.0, 0.0), (0.0, 0.0), (0.0f32, 0.0f32));
            let mut apart = (0.0f32, 0.0f32);
            let echo_rings = (ECHO_RINGS_SECONDS * self.sample_rate) as u32;
            for index in 0..5 {
                let into = (
                    near[index] * dry[index] * mix.echo[index],
                    far[index] * dry[index] * mix.echo[index],
                );
                if self.delays[index] > 0.0 {
                    // An echo of its own, in its own time; its repeats
                    // are heard with the others'.
                    let repeats = self.own[index].tick(into.1, into.0);
                    apart.0 += repeats.0;
                    apart.1 += repeats.1;
                    self.rings[index] = echo_rings;
                } else {
                    fed.0 += into.0;
                    fed.1 += into.1;
                    if self.rings[index] > 0 {
                        // No longer asked for: fed nothing, it gives
                        // back what is left on its tape.
                        self.rings[index] -= 1;
                        let repeats = self.own[index].tick(0.0, 0.0);
                        apart.0 += repeats.0;
                        apart.1 += repeats.1;
                    }
                }
                if mix.still[index] > 0.0 {
                    // Its share of the room, divided between the two.
                    let room = (
                        near[index] * dry[index] * mix.reverb[index],
                        far[index] * dry[index] * mix.reverb[index],
                    );
                    let moving = 1.0 - mix.still[index];
                    sent.0 += room.0 * moving;
                    sent.1 += room.1 * moving;
                    held.0 += room.0 * mix.still[index];
                    held.1 += room.1 * mix.still[index];
                } else {
                    sent.0 += near[index] * dry[index] * mix.reverb[index];
                    sent.1 += far[index] * dry[index] * mix.reverb[index];
                }
                if mix.chorus[index] > 1e-4 {
                    let (rate, depth) = self.drifts[index];
                    let copies = self.chorus[index].tick(dry[index], rate, depth);
                    wet.0 += CHORUS_LEVEL * mix.chorus[index] * copies.0;
                    wet.1 += CHORUS_LEVEL * mix.chorus[index] * copies.1;
                }
                if let Some(clouds) = self.clouds.as_mut().filter(|_| mix.cloud[index] > 1e-4) {
                    let grains = clouds[index].tick(dry[index], &self.shapes[index]);
                    wet.0 += mix.cloud[index] * grains.0;
                    wet.1 += mix.cloud[index] * grains.1;
                }
            }
            let into = (poly.0 * mix.echo[5], poly.1 * mix.echo[5]);
            if self.delays[5] > 0.0 {
                let repeats = self.own[5].tick(into.1, into.0);
                apart.0 += repeats.0;
                apart.1 += repeats.1;
                self.rings[5] = echo_rings;
            } else {
                fed.0 += into.0;
                fed.1 += into.1;
                if self.rings[5] > 0 {
                    self.rings[5] -= 1;
                    let repeats = self.own[5].tick(0.0, 0.0);
                    apart.0 += repeats.0;
                    apart.1 += repeats.1;
                }
            }
            // The strings and the drums go to both, as much as theirs say.
            fed.0 += strings.0 * mix.strings_echo + drums.0 * mix.drums_echo;
            fed.1 += strings.1 * mix.strings_echo + drums.1 * mix.drums_echo;
            sent.0 += drums.0 * mix.drums_reverb;
            sent.1 += drums.1 * mix.drums_reverb;
            if mix.chorus[5] > 1e-4 {
                let (rate, depth) = self.drifts[5];
                let copies = self.chorus[5].tick(0.5 * (poly.0 + poly.1), rate, depth);
                wet.0 += CHORUS_LEVEL * mix.chorus[5] * copies.0;
                wet.1 += CHORUS_LEVEL * mix.chorus[5] * copies.1;
            }
            if let Some(clouds) = self.clouds.as_mut().filter(|_| mix.cloud[5] > 1e-4) {
                let grains = clouds[5].tick(0.5 * (poly.0 + poly.1), &self.shapes[5]);
                wet.0 += mix.cloud[5] * grains.0;
                wet.1 += mix.cloud[5] * grains.1;
            }
            let pad_room = (poly.0 * mix.reverb[5], poly.1 * mix.reverb[5]);
            let pad_room = if mix.still[5] > 0.0 {
                held_pad = (pad_room.0 * mix.still[5], pad_room.1 * mix.still[5]);
                let moving = 1.0 - mix.still[5];
                (pad_room.0 * moving, pad_room.1 * moving)
            } else {
                pad_room
            };
            // The copies are spread wide, where the strings are.
            (
                fed,
                sent,
                (pad.0 + wet.0, pad.1 + wet.1),
                (
                    strings.0 * mix.strings_reverb + pad_room.0 + wet.0,
                    strings.1 * mix.strings_reverb + pad_room.1 + wet.1,
                ),
                apart,
            )
        } else {
            (notes, notes, pad, pad, (0.0, 0.0))
        };
        // And what a line of the piece's own feeds it, a frame late.
        let fed = match self.fed.take() {
            Some(outside) => (fed.0 + outside.0, fed.1 + outside.1),
            None => fed,
        };
        let echo = self.echo.tick(fed.1, fed.0);
        let echo = match self.repeats.take() {
            Some(outside) => (echo.0 + outside.0, echo.1 + outside.1),
            None => echo,
        };
        let echo = if self.effects {
            (
                ECHO_LEVEL * (echo.0 + apart.0),
                ECHO_LEVEL * (echo.1 + apart.1),
            )
        } else {
            (ECHO_LEVEL * echo.0, ECHO_LEVEL * echo.1)
        };
        // A section may shut them: all of them come back unless it does.
        let echo = if self.echoes < 1.0 {
            (self.echoes * echo.0, self.echoes * echo.1)
        } else {
            echo
        };

        // A bounded per-frame crossfade can be redirected during another reload.
        // Curve control never restarts it, and no filter is rebuilt on the audio thread.
        for (i, weight) in self.wind_weights.iter_mut().enumerate() {
            let goal = f32::from(i == self.wind_profile as usize);
            *weight += (goal - *weight).clamp(
                -1.0 / (0.25 * self.sample_rate),
                1.0 / (0.25 * self.sample_rate),
            );
        }
        let mut wind = [0.0f32; 2];
        if self.wind_gain > 1e-5 {
            for (side, sample) in wind.iter_mut().enumerate() {
                let noise = self.wind[side].white();
                let classic = self.wind_band[side].tick(noise).band;
                let breeze = 1.7 * self.wind_colours[0][side].tick(noise).band;
                let gusts = 2.8 * self.wind_gust * self.wind_colours[1][side].tick(noise).band;
                let whistle = 0.46 * self.wind_colours[2][side].tick(noise).band;
                let colour = if self.wind_weights[0] == 1.0 {
                    // Keep the original multiplication path bit-identical.
                    classic
                } else {
                    [classic, breeze, gusts, whistle]
                        .iter()
                        .zip(self.wind_weights)
                        .map(|(sample, weight)| sample * weight)
                        .sum()
                };
                *sample = self.wind_gain * colour;
            }
        }

        let direct = match &mut self.stage {
            // For loudspeakers: the plain mix, widened if it is narrower
            // than records of this music are.
            None => {
                let left = pad.0 + notes.0 + echo.0 + bass + drums.0 + wind[0];
                let right = pad.1 + notes.1 + echo.1 + bass + drums.1 + wind[1];
                match self.widen_led {
                    None => self.widen.tick(left, right),
                    Some(more) => self.widen.led(left, right, more),
                }
            }
            Some(stage) => {
                // Each from its own place; what each ear hears is the sum.
                let heard = [
                    stage.sequence.tick(SEQUENCE_PLACED * sequence),
                    stage.lead.tick(LEAD_PLACED * lead),
                    stage.centre.tick(AHEAD * (bass + drums_level * kick)),
                    stage.snare.tick(SNARE_PLACED * drums_level * snare),
                    stage.hat.tick(HAT_PLACED * drums_level * hat),
                    stage.strings[0].tick(STRINGS_PLACED * pad.0),
                    stage.strings[1].tick(STRINGS_PLACED * pad.1),
                    stage.echo[0].tick(ECHO_PLACED * echo.0),
                    stage.echo[1].tick(ECHO_PLACED * echo.1),
                    stage.wind[0].tick(WIND_PLACED * wind[0]),
                    stage.wind[1].tick(WIND_PLACED * wind[1]),
                    // The drums played outside stand where a kit does.
                    match outside {
                        Some(outside) => stage.kit.tick(kit.0 + outside.0, kit.1 + outside.1),
                        None => stage.kit.tick(kit.0, kit.1),
                    },
                ];
                let (mut left, mut right) = (0.0f32, 0.0f32);
                for (l, r) in heard {
                    left += l;
                    right += r;
                }
                if self.seconds_awake {
                    for (l, r) in [
                        stage.sequence2.tick(SEQUENCE_PLACED * sequence2),
                        stage.lead2.tick(SEQUENCE_PLACED * lead2),
                    ] {
                        left += l;
                        right += r;
                    }
                }
                (PLACED_LEVEL * left, PLACED_LEVEL * right)
            }
        };
        MachinesFrame {
            direct,
            send: (
                PAD_SEND * pad_sent.0
                    + NOTES_SEND * (sent.0 + echo.0)
                    + WIND_SEND * wind[0]
                    + band::DRUMS_SEND * kit.0,
                PAD_SEND * pad_sent.1
                    + NOTES_SEND * (sent.1 + echo.1)
                    + WIND_SEND * wind[1]
                    + band::DRUMS_SEND * kit.1,
            ),
            still: (
                PAD_SEND * held_pad.0 + NOTES_SEND * held.0,
                PAD_SEND * held_pad.1 + NOTES_SEND * held.1,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn loudest(machines: &mut Machines, seconds: f64) -> f32 {
        let mut peak = 0.0f32;
        for frame in 0..(seconds * RATE) as usize {
            if frame % 32 == 0 {
                machines.control(32.0 / RATE, 0.5);
            }
            let out = machines.tick();
            for value in [out.direct.0, out.direct.1, out.send.0, out.send.1] {
                assert!(value.is_finite());
                peak = peak.max(value.abs());
            }
        }
        peak
    }

    #[test]
    fn muted_reading_drums_resume_the_same_dry_tail() {
        // A reading fade can reveal a dry Lofi strike between grid steps.
        let rate = 48_000.0;
        let elapsed = (0.012 * rate) as usize;
        for (name, drum) in Drum::NAMED {
            let start = || {
                let mut voice = Box1::new(drum, &mut Rng::new(7), rate);
                voice.play(0.26, 0.003, DrumKit::Dry);
                voice
            };
            let (mut reference, mut muted) = (start(), start());
            for _ in 0..elapsed {
                reference.tick();
                muted.advance();
            }
            let mut peak = 0.0_f32;
            for _ in 0..elapsed {
                let want = reference.tick();
                peak = peak.max(want.abs());
                assert_eq!(muted.tick().to_bits(), want.to_bits(), "{name}");
            }
            assert!(peak > 0.001, "{name} tail was never heard");
        }
    }

    #[test]
    fn the_box_has_a_long_low_variant_and_a_dry_one() {
        // How much of a kick is left, as a share of its loudest, a
        // quarter of a second in, and how often it crosses zero.
        let kick = |drums_kit: DrumKit| {
            let sounds = Sounds {
                drums_kit,
                ..Sounds::default()
            };
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Drum {
                drum: Drum::Kick,
                velocity: 0.9,
                late: 0.0,
            });
            let heard: Vec<f32> = (0..(0.5 * RATE) as usize)
                .map(|_| machines.tick().direct.0)
                .collect();
            let peak = heard.iter().fold(0.0f32, |peak, v| peak.max(v.abs()));
            let late = heard[(0.25 * RATE) as usize..(0.3 * RATE) as usize]
                .iter()
                .fold(0.0f32, |peak, v| peak.max(v.abs()));
            let crossings = heard[(0.1 * RATE) as usize..(0.3 * RATE) as usize]
                .windows(2)
                .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
                .count();
            (late / peak, crossings)
        };
        let (usual, deep, dry) = (kick(DrumKit::Box), kick(DrumKit::Deep), kick(DrumKit::Dry));
        // The long one is still half there when the usual one is nearly
        // gone, and the dry one is gone.
        assert!(deep.0 > 0.4, "{deep:?}");
        assert!(usual.0 < 0.2 && usual.0 > 0.02, "{usual:?}");
        assert!(dry.0 < 0.02, "{dry:?}");
        // And it hums lower: fewer turns in the same time.
        assert!(deep.1 < usual.1, "{deep:?} against {usual:?}");
    }

    #[test]
    fn the_box_has_two_variants_that_hit() {
        // One stroke of a drum on a kit, frame by frame.
        let run = |kit: DrumKit, drum: Drum| -> Vec<f32> {
            let sounds = Sounds {
                drums_kit: kit,
                ..Sounds::default()
            };
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Drum {
                drum,
                velocity: 0.6,
                late: 0.0,
            });
            (0..(0.4 * RATE) as usize)
                .map(|frame| {
                    if frame % 32 == 0 {
                        machines.control(32.0 / RATE, 0.5);
                    }
                    let out = machines.tick();
                    assert!(out.direct.0.is_finite() && out.direct.0.abs() < 1.0);
                    out.direct.0
                })
                .collect()
        };
        let frames = |seconds: f64| (seconds * RATE) as usize;
        let peak = |heard: &[f32]| heard.iter().fold(0.0f32, |peak, v| peak.max(v.abs()));
        let loud = |heard: &[f32]| {
            (heard.iter().map(|s| f64::from(s * s)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        // How often a sound rises through silence, and how much it moves
        // from one frame to the next: what is high in it.
        let turns = |heard: &[f32]| {
            heard
                .windows(2)
                .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
                .count()
        };
        let moves = |heard: &[f32]| {
            let steps: Vec<f32> = heard.windows(2).map(|pair| pair[1] - pair[0]).collect();
            loud(&steps)
        };
        let usual = run(DrumKit::Box, Drum::Kick);
        for kit in [DrumKit::Hard, DrumKit::Gated] {
            let kick = run(kit, Drum::Kick);
            // A kick that hits starts on a click: it has turned several
            // times in four thousandths of a second, where the usual one
            // has not come round once.
            let click = frames(0.004);
            assert!(turns(&kick[..click]) >= 3, "{kit:?}");
            assert_eq!(turns(&usual[..click]), 0);
            // It is no louder at its loudest: it hits by what it is
            // made of.
            assert!(peak(&kick) < 1.06 * peak(&usual), "{kit:?}");
            // Its body holds where the usual one is already dying.
            let body = frames(0.015)..frames(0.03);
            assert!(peak(&kick[body.clone()]) > 0.97 * peak(&kick), "{kit:?}");
            assert!(peak(&usual[body]) < 0.92 * peak(&usual));
        }
        // The big one holds for longer than the hard one, and is then
        // gone sooner than the usual one.
        let (hard, gated) = (
            run(DrumKit::Hard, Drum::Kick),
            run(DrumKit::Gated, Drum::Kick),
        );
        let held = frames(0.045)..frames(0.06);
        assert!(peak(&gated[held.clone()]) > 0.97 * peak(&gated));
        assert!(peak(&hard[held]) < 0.85 * peak(&hard));
        let gone = frames(0.3)..frames(0.4);
        assert!(peak(&gated[gone.clone()]) < 0.5 * peak(&usual[gone]));

        // A snare that hits cracks: there is more high in its first
        // fiftieth of a second than in the usual one's, by far.
        let usual = run(DrumKit::Box, Drum::Snare);
        let (hard, gated) = (
            run(DrumKit::Hard, Drum::Snare),
            run(DrumKit::Gated, Drum::Snare),
        );
        let stroke = frames(0.02);
        for (kit, snare) in [(DrumKit::Hard, &hard), (DrumKit::Gated, &gated)] {
            assert!(
                moves(&snare[..stroke]) > 2.0 * moves(&usual[..stroke]),
                "{kit:?}"
            );
        }
        // The hard one is then as short as the usual one. The gate
        // holds the big one up for a sixth of a second, and shuts it:
        // it is twice as loud where the hard one is dying, and silent
        // where the usual one can still be heard.
        let up = frames(0.1)..frames(0.15);
        assert!(loud(&hard[up.clone()]) < 2.0 * loud(&usual[up.clone()]));
        assert!(loud(&gated[up.clone()]) > 2.0 * loud(&hard[up.clone()]));
        let shut = frames(0.23)..frames(0.3);
        assert!(loud(&gated[shut.clone()]) < 0.01 * loud(&gated[up]));
        assert!(loud(&gated[shut.clone()]) < 0.5 * loud(&usual[shut]));

        // What hits is the kick and the snare: the other drums of both
        // kits are the usual box's, to the sample.
        for kit in [DrumKit::Hard, DrumKit::Gated] {
            for drum in [Drum::Hat, Drum::Clap, Drum::Open, Drum::Crash] {
                assert_eq!(
                    run(kit, drum),
                    run(DrumKit::Box, drum),
                    "{drum:?} on {kit:?}"
                );
            }
        }
    }

    #[test]
    fn a_bend_carries_a_held_note_to_another_pitch_without_a_step() {
        let rate = 48_000.0;
        // The pitch of a stretch of one voice alone, near enough: how
        // often it rises through silence.
        let pitch = |sound: &[f32]| {
            let rises = sound
                .windows(2)
                .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
                .count();
            rises as f32 * rate / sound.len() as f32
        };
        let plain = Patch {
            wave: Wave::Sine,
            detune: 0.0,
            vibrato: 0.0,
            opening: 0.0,
            cutoff: 8000.0,
            ..Sounds::default().lead
        };
        let mut synth = Mono::new(plain, rate);
        synth.play(57, 0.6, 4.0, 0.0, false);
        let before: Vec<f32> = (0..24_000).map(|_| synth.tick(1.0)).collect();
        // The patch changed under a held note, as a curve changes it: an
        // octave up. The note gets there, and on the way no frame is far
        // from the one before, as a pitch that jumped would be.
        synth.set_patch(Patch {
            bend: 12.0,
            ..plain
        });
        let during: Vec<f32> = (0..9_600).map(|_| synth.tick(1.0)).collect();
        let after: Vec<f32> = (0..24_000).map(|_| synth.tick(1.0)).collect();
        assert!((pitch(&before) - 220.0).abs() < 4.0, "{}", pitch(&before));
        assert!((pitch(&after) - 440.0).abs() < 4.0, "{}", pitch(&after));
        let jump = |sound: &[f32]| {
            sound
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0f32, f32::max)
        };
        assert!(
            jump(&during) < 1.5 * jump(&after),
            "{} {}",
            jump(&during),
            jump(&after)
        );
        // A patch that bends nothing is the same note, to the bit.
        let mut straight = Mono::new(plain, rate);
        straight.play(57, 0.6, 4.0, 0.0, false);
        let same: Vec<f32> = (0..24_000).map(|_| straight.tick(1.0)).collect();
        assert_eq!(before, same);
    }

    #[test]
    fn a_chord_driven_as_one_sound_grinds_and_one_note_alone_hardly_changes() {
        // Two pure tones a fifth apart on the pad, or one of them alone,
        // and how much is heard at a pitch neither plays: the difference
        // of the two, an octave under the lower, which only two notes
        // bent by one curve make.
        let played = |grind: f32, notes: &[i32]| -> Vec<f32> {
            let mut sounds = Sounds::default();
            sounds.pad.grind = grind;
            sounds.pad.wave = Wave::Sine;
            sounds.pad.voices = 1.0;
            sounds.pad.detune = 0.0;
            sounds.pad.attack = 0.01;
            sounds.pad.opening = 0.0;
            sounds.pad.cutoff = 8000.0;
            sounds.pad.reverb = 0.0;
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            let mut chord = [0; crate::piece::CHORD];
            chord[..notes.len()].copy_from_slice(notes);
            machines.play(&Event::Stack {
                notes: chord,
                count: notes.len(),
                velocity: 0.8,
                seconds: 2.0,
                late: 0.0,
            });
            (0..48_000)
                .map(|_| {
                    let out = machines.tick().direct;
                    out.0 + out.1
                })
                .collect()
        };
        // How much of a sound is at one pitch.
        let at = |sound: &[f32], hz: f32| {
            let (mut sine, mut cosine) = (0.0f64, 0.0f64);
            for (frame, value) in sound.iter().enumerate() {
                let angle = f64::from(TAU * hz) * frame as f64 / RATE;
                sine += f64::from(*value) * angle.sin();
                cosine += f64::from(*value) * angle.cos();
            }
            ((sine * sine + cosine * cosine).sqrt() / sound.len() as f64) as f32
        };
        // A3 and E4, 220 and 329.63 Hz: their difference is 109.63.
        let between = 329.63 - 220.0;
        let clean = played(0.0, &[57, 64]);
        let ground = played(1.0, &[57, 64]);
        assert!(
            at(&ground, between) > 20.0 * at(&clean, between),
            "{} {}",
            at(&ground, between),
            at(&clean, between)
        );
        // And the chord stands about where it stood.
        let loudness =
            |sound: &[f32]| (sound.iter().map(|v| v * v).sum::<f32>() / sound.len() as f32).sqrt();
        let against = loudness(&ground[24_000..]) / loudness(&clean[24_000..]);
        assert!((0.5..2.0).contains(&against), "{against}");
        // Not asked for, it is the pad as it was, to the bit.
        assert_eq!(clean, played(0.0, &[57, 64]));
    }

    #[test]
    fn a_line_gives_way_under_a_kick_only_when_its_sound_says_so() {
        // A held note of the sequence, and a kick too quiet to be heard:
        // how loud the sequence is just after the kick, against before.
        let under_a_kick = |share: f32| {
            let mut sounds = Sounds {
                drums_pump: 1.0,
                drums_level: 0.0,
                ..Sounds::default()
            };
            sounds.sequence.pump = share;
            // A note that holds its level and its colour, so that only
            // the pump moves it.
            // And one with no echo: what it played before the kick
            // comes back after it, and that does not give way.
            sounds.sequence.opening = 0.0;
            sounds.sequence.length = 1.0;
            sounds.sequence.echo = 0.0;
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Note {
                layer: Layer::Sequence,
                note: 57,
                velocity: 0.8,
                seconds: 3.0,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            });
            let rms = |machines: &mut Machines, seconds: f64| {
                let frames = (seconds * RATE) as usize;
                let sum: f32 = (0..frames)
                    .map(|_| {
                        let out = machines.tick().direct;
                        out.0 * out.0 + out.1 * out.1
                    })
                    .sum();
                (sum / frames as f32).sqrt()
            };
            let before = rms(&mut machines, 1.0);
            machines.play(&Event::Drum {
                drum: Drum::Kick,
                velocity: 0.9,
                late: 0.0,
            });
            rms(&mut machines, 0.02);
            rms(&mut machines, 0.05) / before
        };
        // Told to take all of the pump, it is well under half of what it
        // is when it plays through the kick, as it does unless told; and
        // half of the pump is between the two.
        let (through, half, all) = (under_a_kick(0.0), under_a_kick(0.5), under_a_kick(1.0));
        assert!(all < 0.45 * through, "{all} {through}");
        assert!(all < half && half < through, "{all} {half} {through}");
    }

    #[test]
    fn the_bass_and_the_pads_give_way_under_a_kick_as_much_as_asked() {
        // A held bass note, and a kick too quiet to be heard: what is
        // measured is the bass alone, just after the kick and well after.
        let levels = |drums_pump: f32| {
            let sounds = Sounds {
                drums_pump,
                drums_level: 0.0,
                ..Sounds::default()
            };
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Note {
                layer: Layer::Bass,
                note: 45,
                velocity: 0.8,
                seconds: 3.0,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            });
            let rms = |machines: &mut Machines, seconds: f64| {
                let frames = (seconds * RATE) as usize;
                let sum: f32 = (0..frames)
                    .map(|_| {
                        let out = machines.tick().direct;
                        out.0 * out.0 + out.1 * out.1
                    })
                    .sum();
                (sum / frames as f32).sqrt()
            };
            let before = rms(&mut machines, 1.0);
            machines.play(&Event::Drum {
                drum: Drum::Kick,
                velocity: 0.9,
                late: 0.0,
            });
            rms(&mut machines, 0.02);
            let under = rms(&mut machines, 0.05);
            rms(&mut machines, 0.9);
            (before, under, rms(&mut machines, 0.3))
        };
        let (before, under, after) = levels(0.0);
        assert!((under / before - 1.0).abs() < 0.25, "{before} {under}");
        assert!((after / before - 1.0).abs() < 0.25, "{before} {after}");
        // At the most, the bass is well under half of itself under the
        // kick, and back a second later.
        let (before, under, after) = levels(1.0);
        assert!(under < 0.4 * before, "{before} {under}");
        assert!(after > 0.9 * before, "{before} {after}");
        // Half as much asked, about half as far down.
        let (before, under, _) = levels(0.5);
        assert!(
            under > 0.45 * before && under < 0.8 * before,
            "{before} {under}"
        );
    }

    #[test]
    fn a_drum_played_outside_is_not_sounded_and_what_it_hands_over_is_mixed() {
        let kick = Event::Drum {
            drum: Drum::Kick,
            velocity: 0.6,
            late: 0.0,
        };
        let mut outside = [false; Drum::COUNT];
        outside[Drum::Kick.place()] = true;
        // Struck, a drum played outside makes no more sound here than
        // no stroke at all, where the box's own is heard.
        let struck = |outside: Option<[bool; Drum::COUNT]>, played: bool| {
            let mut machines = Machines::new(Rng::new(1), RATE, &Sounds::default());
            if let Some(outside) = outside {
                machines.drums_outside(outside);
            }
            if played {
                machines.play(&kick);
            }
            loudest(&mut machines, 0.5)
        };
        assert_eq!(struck(Some(outside), true), struck(None, false));
        assert!(struck(None, true) > 10.0 * struck(None, false).max(1e-4));
        // What it hands over is heard, at the drum's level beside the
        // others.
        let handed = |level: f32| {
            let mut sounds = Sounds::default();
            sounds.drum_levels[Drum::Kick.place()] = level;
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.drums_outside(outside);
            let mut peak = 0.0f32;
            for frame in 0..(0.2 * RATE) as usize {
                if frame % 32 == 0 {
                    machines.control(32.0 / RATE, 0.5);
                }
                let mut frames = [(0.0, 0.0); Drum::COUNT];
                frames[Drum::Kick.place()] = (0.1, 0.1);
                machines.feed_drums(frames);
                peak = peak.max(machines.tick().direct.0.abs());
            }
            peak
        };
        let (full, half) = (handed(1.0), handed(0.5));
        assert!(full > 0.01, "{full}");
        assert!((half / full - 0.5).abs() < 0.05, "{half} against {full}");
    }

    #[test]
    fn a_grid_is_played_by_the_box_the_recorded_kit_or_the_hand_drum() {
        let hit = |drums_kit: DrumKit, velocity: f32| {
            let sounds = Sounds {
                drums_kit,
                ..Sounds::default()
            };
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            for drum in [Drum::Kick, Drum::Snare, Drum::Hat] {
                machines.play(&Event::Drum {
                    drum,
                    velocity,
                    late: 0.0,
                });
            }
            loudest(&mut machines, 0.5)
        };
        // Both are heard, neither clips, and an accent is louder than a
        // soft hit on either.
        for kit in [
            DrumKit::Box,
            DrumKit::Deep,
            DrumKit::Dry,
            DrumKit::Recorded,
            DrumKit::Hand,
        ] {
            let (soft, accent) = (hit(kit, 0.38), hit(kit, 0.9));
            assert!(soft > 0.02, "{kit:?}: a soft hit is lost at {soft}");
            assert!(accent > soft, "{kit:?}: {accent} against {soft}");
            assert!(accent < 1.0, "{kit:?}: {accent}");
        }
        // The strengths a grid writes land on three different recordings.
        for drum in [Drum::Kick, Drum::Snare, Drum::Hat] {
            let seat = |written| recorded_strength(drum, written);
            assert!(seat(0.38) < seat(0.6) && seat(0.6) < seat(0.9));
        }
    }

    #[test]
    fn every_chord_keeps_all_its_notes_however_many_came_before() {
        let mut machines = Machines::new(Rng::new(1), RATE, &Sounds::default());
        let chords = [
            [50, 57, 62, 65],
            [46, 53, 58, 62],
            [43, 50, 55, 58],
            [45, 52, 57, 61],
        ];
        // Sixteen chords, two bars each: long after the twelve voices
        // have all been used once, which is when a chord used to be left
        // with one note.
        for turn in 0..16 {
            let chord = chords[turn % 4];
            machines.play(&Event::Chord {
                notes: [chord[0], chord[1], chord[2], chord[3], 0, 0],
                count: 4,
                seconds: 0.0,
            });
            for frame in 0..220_000 {
                if frame % 32 == 0 {
                    machines.control(32.0 / RATE, 0.5);
                }
                machines.tick();
            }
            let sounding = machines
                .pad
                .iter()
                .filter(|voice| voice.level > 0.5)
                .count();
            assert_eq!(sounding, 4, "chord {turn}");
        }
        // The string machine a part plays keeps its notes too: one that
        // has just begun is not taken for the next.
        let mut strings = StringMachine::new(RATE, Vowel::Off);
        for round in 0..8 {
            for note in [50, 57, 62, 65] {
                strings.play(note + round, 0.5, 2.0, 0.5, 2.0);
                for _ in 0..2_400 {
                    strings.tick(1.0);
                }
            }
            let held = strings.notes.iter().filter(|note| note.held > 0).count();
            assert_eq!(held, 4, "round {round}");
            for _ in 0..144_000 {
                strings.tick(1.0);
            }
        }
    }

    #[test]
    fn a_wall_of_oscillators_shimmers_where_two_beat() {
        let rate = 48_000.0;
        let held = |voices: f32| -> Vec<f32> {
            let patch = Patch {
                detune: 16.0,
                voices,
                vibrato: 0.0,
                vibrato_rate: 5.2,
                vibrato_delay: 0.5,
                swell: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate);
            lead.play(57, 0.6, 5.0, 0.0, false);
            (0..192_000).map(|_| lead.tick(1.0)).collect()
        };
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
        };
        // Two oscillators beat: the loudness comes round to the same
        // place once a beat, for ever. At this note and this detune a
        // beat lasts a second, near enough. Seven, unevenly spread, never
        // come back to where they were. This is how far the loudness is,
        // a tenth of a second at a time, from what it was a beat before.
        let wandering = |samples: &[f32]| {
            let tenths: Vec<f32> = samples[48_000..].chunks(4_800).map(rms).collect();
            let apart: f32 = tenths.windows(11).map(|w| (w[10] - w[0]).abs()).sum();
            apart / tenths.iter().sum::<f32>()
        };
        let steadiness = |samples: &[f32]| {
            let tenths: Vec<f32> = samples[48_000..].chunks(4_800).map(rms).collect();
            let low = tenths.iter().copied().fold(f32::MAX, f32::min);
            low / tenths.iter().copied().fold(0.0, f32::max)
        };
        let (two, seven) = (held(2.0), held(7.0));
        assert!(
            wandering(&seven) > 2.0 * wandering(&two),
            "{} {}",
            wandering(&seven),
            wandering(&two)
        );
        // As loud as two, within 2 dB, and never out of bounds.
        let ratio = rms(&seven[48_000..]) / rms(&two[48_000..]);
        assert!((0.8..1.26).contains(&ratio), "{ratio}");
        assert!(seven
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() < 1.5));
        // One voice is one oscillator, whatever the detune; and the
        // default is the pair there always was.
        let one = held(1.0);
        assert!(steadiness(&one) > 0.97, "{}", steadiness(&one));
        assert_eq!(Sounds::default().lead.voices, 2.0);
    }

    #[test]
    fn a_note_sung_over_the_one_before_does_not_click() {
        // A line sung without a breath: each note starts while the one
        // before still rings in the mouth. The mouth is tuned to each
        // note, and the level of the new one must not be laid at once
        // over what is left of the old.
        let rate = 48_000.0;
        let patch = Patch {
            wave: Wave::Saw,
            voices: 3.0,
            detune: 5.0,
            vowel: Vowel::O,
            attack: 0.06,
            release: 0.5,
            ..Sounds::default().lead
        };
        let mut lead = Mono::new(patch, rate);
        // Sixteenths at 88 beats a minute.
        let step = 60.0 / 88.0 / 4.0;
        let mut sound: Vec<f32> = Vec::new();
        let mut starts = Vec::new();
        for (note, steps) in [(76, 6), (73, 2), (78, 3), (76, 3), (73, 2), (73, 6)] {
            let seconds = step * f64::from(steps);
            lead.play(note, 0.8, seconds, 0.0, false);
            starts.push(sound.len());
            sound.extend((0..(seconds * f64::from(rate)) as usize).map(|_| lead.tick(1.0)));
        }
        // The largest step from one sample to the next in a stretch.
        let largest = |from: usize, to: usize| {
            sound[from..to]
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0f32, f32::max)
        };
        for start in starts.into_iter().skip(1) {
            // Where the note begins, against the hundredth of a second
            // on either side of it: the sound as it is, note held.
            let jump = largest(start - 2, start + 3);
            let around = largest(start - 480, start - 2).max(largest(start + 3, start + 480));
            assert!(
                jump <= 1.5 * around,
                "a step of {jump} at {start}, among steps of {around}"
            );
        }
    }

    /// How much of a sound sits around `hertz`, against the whole of it.
    fn share_around(sound: &[f32], hertz: f32, rate: f32) -> f32 {
        let mut band = Filter::new(hertz, 4.0, rate);
        let around: f32 = sound.iter().map(|s| band.tick(*s).band.powi(2)).sum();
        let whole: f32 = sound.iter().map(|s| s * s).sum();
        (around / whole).sqrt()
    }

    #[test]
    fn the_second_band_of_a_closed_vowel_comes_near_the_first_at_the_top() {
        let rate = 48_000.0;
        let (e5, g5) = (659.26, 783.99);
        let mut mouth = Mouth::new(Vowel::O, Singer::Soprano, true, rate);
        mouth.sing(Vowel::O, g5, false);
        assert!((mouth.places[0].hertz - MOUTH_OVER * g5).abs() < 0.01);
        assert!((mouth.places[1].hertz - MOUTH_NEAR * MOUTH_OVER * g5).abs() < 0.01);
        // « u » keeps its first band nearer the note as well.
        mouth.sing(Vowel::U, g5, false);
        assert!((mouth.places[0].hertz - OVER_CLOSED * g5).abs() < 0.01);
        assert!((mouth.places[1].hertz - MOUTH_NEAR * OVER_CLOSED * g5).abs() < 0.01);
        // Above a high C the first band comes nearly onto the note,
        // whatever the vowel.
        for vowel in [Vowel::A, Vowel::U] {
            mouth.sing(vowel, 1396.9, false);
            assert!((mouth.places[0].hertz - OVER_TOP * 1396.9).abs() < 0.01);
        }
        // At E5 and under nothing of it is there yet.
        mouth.sing(Vowel::U, e5, false);
        assert!((mouth.places[0].hertz - MOUTH_OVER * e5).abs() < 0.01);
        assert!((mouth.places[1].hertz - MOUTH_APART * MOUTH_OVER * e5).abs() < 0.01);
        // An open vowel keeps its second band a third above the first,
        // and the third band of a closed one is kept as far as ever.
        mouth.sing(Vowel::A, 1046.5, false);
        assert!(mouth.places[1].hertz >= MOUTH_APART * mouth.places[0].hertz - 0.01);
        mouth.sing(Vowel::U, 2000.0, false);
        assert!(mouth.places[2].hertz >= MOUTH_APART * mouth.places[1].hertz - 0.01);
    }

    #[test]
    fn a_singer_opens_the_mouth_on_a_note_above_its_first_band() {
        let rate = 48_000.0;
        // The first band of « i » is at 270 Hz. With no singer it stays
        // there under a note at 880; a soprano's is on the note, and the
        // two above keep their distance.
        let mut plain = Mouth::new(Vowel::I, Singer::Off, false, rate);
        plain.sing(Vowel::I, 880.0, false);
        assert_eq!(plain.places[0].hertz, 270.0);
        let mut soprano = Mouth::new(Vowel::I, Singer::Soprano, false, rate);
        soprano.sing(Vowel::I, 880.0, false);
        assert_eq!(soprano.places[0].hertz, 880.0);
        assert!(soprano.places[1].hertz >= MOUTH_APART * 880.0);
        // Low down, her mouth is the vowel's, a little smaller.
        soprano.sing(Vowel::I, 220.0, false);
        assert!((soprano.places[0].hertz - 270.0 * Singer::Soprano.mouth()).abs() < 0.01);
        // A tenor's is the mouth the vowels are written for.
        let mut tenor = Mouth::new(Vowel::A, Singer::Tenor, false, rate);
        tenor.sing(Vowel::A, 110.0, false);
        assert_eq!(
            Some([0, 1, 2].map(|band| (tenor.places[band].hertz, tenor.places[band].gain))),
            Vowel::A.formants()
        );

        // Heard: the high note keeps its body with a singer, where the
        // bare mouth leaves little of the note itself.
        let sung = |singer: Singer| -> Vec<f32> {
            let patch = Patch {
                vowel: Vowel::I,
                singer,
                vibrato: 0.0,
                detune: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate);
            lead.play(81, 0.6, 1.0, 0.0, false);
            (0..48_000).map(|_| lead.tick(1.0)).skip(12_000).collect()
        };
        let (bare, soprano) = (sung(Singer::Off), sung(Singer::Soprano));
        let body = |sound: &[f32]| share_around(sound, 880.0, rate);
        assert!(
            body(&soprano) > 2.0 * body(&bare),
            "{} {}",
            body(&soprano),
            body(&bare)
        );
        // And is no louder for it: the mouth is tuned to the note.
        let rms =
            |sound: &[f32]| (sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32).sqrt();
        let ratio = rms(&soprano) / rms(&bare);
        assert!((0.3..3.0).contains(&ratio), "{ratio}");
    }

    #[test]
    fn a_voice_draws_a_breath_only_when_its_sound_asks() {
        let rate = 48_000.0;
        let voice = |inhale: f32| Patch {
            wave: Wave::Voice,
            vowel: Vowel::A,
            singer: Singer::Soprano,
            inhale,
            ..Sounds::default().lead
        };
        let breath = |inhale: f32| {
            let mut lead = Mono::new(voice(inhale), rate);
            lead.inhale(0.2, 0.05);
            (0..24_000).map(|_| lead.tick(1.0)).collect::<Vec<f32>>()
        };
        // Asked for nothing, it is silent to the bit.
        assert!(breath(0.0).iter().all(|sample| sample.to_bits() == 0));
        let drawn = breath(1.0);
        let loud = |from: usize, to: usize| {
            drawn[from..to].iter().map(|s| s * s).sum::<f32>() / (to - from) as f32
        };
        // Nothing before it is due, air while it lasts, and it is over
        // a little after its time, once its mouth has stopped ringing.
        assert!(drawn[..2_400].iter().all(|sample| *sample == 0.0));
        assert!(loud(4_800, 11_000) > 1e-7, "{}", loud(4_800, 11_000));
        assert!(loud(14_400, 24_000) < 1e-3 * loud(4_800, 11_000));
        // It rises slowly and stops short.
        assert!(loud(2_400, 4_000) < loud(9_000, 10_600));
        // Twice the breath is twice as loud, and no other sound.
        let twice = breath(2.0);
        assert!(drawn
            .iter()
            .zip(&twice)
            .all(|(one, two)| (2.0 * one - two).abs() < 1e-6));
    }

    #[test]
    fn a_voice_carries_its_pitch_to_a_note_that_follows_another() {
        let rate = 48_000.0;
        let after = |wave: Wave, frames: usize| -> f32 {
            let patch = Patch {
                wave,
                glide: 0.0,
                vibrato: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate);
            lead.play(57, 0.8, 1.0, 0.0, false);
            for _ in 0..24_000 {
                lead.tick(1.0);
            }
            lead.play(60, 0.8, 1.0, 0.0, false);
            for _ in 0..frames {
                lead.tick(1.0);
            }
            lead.pitch
        };
        let (from, to) = (hertz(57), hertz(60));
        // A millisecond in, a sawtooth is on the next note and a voice
        // has hardly left the first; most of a second in, it is there.
        assert_eq!(after(Wave::Saw, 48), to);
        let soon = after(Wave::Voice, 48);
        assert!(soon > from && soon < from + 0.1 * (to - from), "{soon}");
        // On the way it goes a little past the note, and comes back.
        let past = (2_000..8_000)
            .step_by(500)
            .map(|frames| after(Wave::Voice, frames))
            .fold(0.0f32, f32::max);
        assert!(past > to + 0.05 * (to - from), "{past}");
        assert!(past < to + 0.25 * (to - from), "{past}");
        assert!((after(Wave::Voice, 40_000) - to).abs() < 0.05);
    }

    #[test]
    fn the_voice_wave_is_brighter_sung_hard_and_has_a_whole_mouth() {
        let rate = 48_000.0;
        let sung = |wave: Wave, vowel: Vowel, singer: Singer, velocity: f32| -> Vec<f32> {
            let patch = Patch {
                wave,
                vowel,
                singer,
                vibrato: 0.0,
                detune: 0.0,
                cutoff: 9_000.0,
                opening: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate);
            lead.play(57, velocity, 2.0, 0.0, false);
            (0..72_000).map(|_| lead.tick(1.0)).skip(24_000).collect()
        };
        let rms =
            |sound: &[f32]| (sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32).sqrt();
        // The cords alone: the same note sung hard has more of its top
        // than sung softly, where a sawtooth has the same share of it
        // however it is played.
        let top = |sound: &[f32]| share_around(sound, 3_500.0, rate);
        let (soft, hard) = (
            sung(Wave::Voice, Vowel::Off, Singer::Off, 0.15),
            sung(Wave::Voice, Vowel::Off, Singer::Off, 0.95),
        );
        assert!(
            top(&hard) > 1.3 * top(&soft),
            "{} {}",
            top(&hard),
            top(&soft)
        );
        let (quiet, loud) = (
            sung(Wave::Saw, Vowel::Off, Singer::Off, 0.15),
            sung(Wave::Saw, Vowel::Off, Singer::Off, 0.95),
        );
        assert!((top(&loud) / top(&quiet) - 1.0).abs() < 0.05);

        // The ring of its mouth: on a « u », whose first two bands leave
        // next to nothing above them, there is still something near
        // 3 kHz, and more of it sung hard.
        let ring = |sound: &[f32]| share_around(sound, 2_800.0, rate);
        let (low, full) = (
            sung(Wave::Voice, Vowel::U, Singer::Soprano, 0.15),
            sung(Wave::Voice, Vowel::U, Singer::Soprano, 0.95),
        );
        assert!(ring(&low) > 0.02, "{}", ring(&low));
        assert!(
            ring(&full) > 1.5 * ring(&low),
            "{} {}",
            ring(&full),
            ring(&low)
        );

        // Its mouth is whole: five bands, a tenor's unless someone else
        // sings, the three highest close together near 3 kHz.
        let patch = Patch {
            wave: Wave::Voice,
            vowel: Vowel::A,
            ..Sounds::default().lead
        };
        let mut lead = Mono::new(patch, rate);
        lead.play(45, 0.6, 1.0, 0.0, false);
        lead.tick(1.0);
        assert!(lead.mouth.whole && lead.mouth.count == 5);
        assert_eq!(lead.mouth.places[0].hertz, 650.0);
        assert_eq!(lead.mouth.places[4].hertz, 3_250.0);
        // And the vowels are told apart through it, « i » bright and
        // « u » dark, and « a » open in the middle.
        let (a, i, u) = (
            sung(Wave::Voice, Vowel::A, Singer::Tenor, 0.8),
            sung(Wave::Voice, Vowel::I, Singer::Tenor, 0.8),
            sung(Wave::Voice, Vowel::U, Singer::Tenor, 0.8),
        );
        let bright =
            |sound: &[f32]| share_around(sound, 2_000.0, rate) / share_around(sound, 600.0, rate);
        assert!(
            bright(&i) > 2.0 * bright(&u),
            "{} {}",
            bright(&i),
            bright(&u)
        );
        let middle = |sound: &[f32]| share_around(sound, 1_000.0, rate);
        assert!(middle(&a) > 1.5 * middle(&i) && middle(&a) > 1.2 * middle(&u));
        // A voice is about as loud as the synthesiser it replaces, on a
        // low note and on a high one, a soprano's top included.
        let plain = rms(&sung(Wave::Saw, Vowel::Off, Singer::Off, 0.8));
        for (name, sound) in [("a", &a), ("i", &i), ("u", &u)] {
            let ratio = rms(sound) / plain;
            assert!((0.25..2.5).contains(&ratio), "{name}: {ratio}");
        }
        let patch = Patch {
            wave: Wave::Voice,
            vowel: Vowel::A,
            singer: Singer::Soprano,
            ..Sounds::default().lead
        };
        let mut high = Mono::new(patch, rate);
        high.play(86, 0.8, 2.0, 0.0, false);
        let high: Vec<f32> = (0..72_000).map(|_| high.tick(1.0)).skip(24_000).collect();
        assert!(high.iter().all(|sample| sample.is_finite()));
        let ratio = rms(&high) / plain;
        assert!((0.2..2.5).contains(&ratio), "{ratio}");
    }

    #[test]
    fn a_voice_does_not_stand_still_and_two_do_not_move_together() {
        let rate = 48_000.0;
        let patch = Patch {
            wave: Wave::Voice,
            vowel: Vowel::A,
            ..Sounds::default().lead
        };
        let held = |which: u32| {
            let mut lead = Mono::new(patch, rate).drawing(which);
            lead.play(57, 0.6, 4.0, 0.0, false);
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for _ in 0..(3.0 * rate) as usize {
                lead.tick(1.0);
                low = low.min(lead.mood);
                high = high.max(lead.mood);
                assert!(lead.mood.abs() <= 1.0 && lead.tremor.abs() <= 1.0);
                assert!(lead.girth.abs() <= 1.0);
            }
            (high - low, lead.mood, lead.waver)
        };
        let (moved, mood, waver) = held(2);
        assert!(moved > 0.2, "{moved}");
        let (_, other, elsewhere) = held(4);
        assert!((mood - other).abs() > 1e-3 && (waver - elsewhere).abs() > 1e-4);
        // Another wave has none of it.
        let mut saw = Mono::new(Sounds::default().lead, rate);
        saw.play(57, 0.6, 1.0, 0.0, false);
        for _ in 0..1_000 {
            saw.tick(1.0);
        }
        assert_eq!(
            (saw.cord_chance, saw.mood, saw.tilt),
            (CORDS_CHANCE, 0.0, 0.0)
        );
    }

    #[test]
    fn a_voice_goes_from_vowel_to_vowel_a_note_each() {
        let rate = 48_000.0;
        let mut after = [Vowel::Off; crate::piece::VOWELS_MOST - 1];
        after[0] = Vowel::I;
        let patch = Patch {
            vowel: Vowel::U,
            after,
            vibrato: 0.0,
            detune: 0.0,
            ..Sounds::default().lead
        };
        let mut lead = Mono::new(patch, rate);
        let second = rate as usize;
        let mut notes = Vec::new();
        for _ in 0..3 {
            // Joined: each note starts while the one before sounds.
            lead.play(45, 0.6, 1.5, 0.0, false);
            let note: Vec<f32> = (0..second).map(|_| lead.tick(1.0)).collect();
            notes.push(note);
        }
        // « u », then « i », then « u » again: dark, bright, dark.
        let bright = |sound: &[f32]| share_around(&sound[second / 2..], 2_300.0, rate);
        let (first, then, again) = (bright(&notes[0]), bright(&notes[1]), bright(&notes[2]));
        assert!(
            then > 2.0 * first && then > 2.0 * again,
            "{first} {then} {again}"
        );

        // The mouth moves there: a moment into the second note it is
        // between the two vowels, and later it has arrived.
        let mut lead = Mono::new(patch, rate);
        lead.play(45, 0.6, 1.5, 0.0, false);
        for _ in 0..second {
            lead.tick(1.0);
        }
        lead.play(45, 0.6, 1.5, 0.0, false);
        for _ in 0..(0.02 * rate) as usize {
            lead.tick(1.0);
        }
        let on_the_way = lead.mouth.places[1].hertz;
        assert!(on_the_way > 900.0 && on_the_way < 2_200.0, "{on_the_way}");
        for _ in 0..second {
            lead.tick(1.0);
        }
        assert_eq!(
            Some(
                [0, 1, 2].map(|band| (lead.mouth.places[band].hertz, lead.mouth.places[band].gain))
            ),
            Vowel::I.formants()
        );
        assert!(!lead.mouth.moving);

        // A pass that begins starts from the first vowel again.
        lead.keep_time(6_000.0, 0.0);
        assert_eq!(lead.vowel(), Vowel::U);
    }

    #[test]
    fn the_top_of_a_voice_goes_up_and_down_with_its_waver() {
        let rate = 48_000.0;
        let held = |wave: Wave, vibrato: f32| {
            let patch = Patch {
                wave,
                vibrato,
                vibrato_delay: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate).drawing(2);
            lead.play(69, 0.6, 4.0, 0.0, false);
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for _ in 0..(2.0 * rate) as usize {
                lead.tick(1.0);
                low = low.min(lead.shimmer);
                high = high.max(lead.shimmer);
            }
            (low, high)
        };
        // Any other sound, and a voice with no waver, has none of it.
        assert_eq!(held(Wave::Saw, 0.04), (0.0, 0.0));
        assert_eq!(held(Wave::Voice, 0.0), (0.0, 0.0));
        // A voice that wavers has as much either side, and no more
        // than the waver and its unevenness allow.
        let (low, high) = held(Wave::Voice, 0.04);
        let most = WAVER_TOP * 0.04 * (1.0 + VIBRATO_UNEVEN_DEPTH);
        assert!(high > 0.5 * most && high <= most, "{high}");
        assert!(low < -0.5 * most && low >= -most, "{low}");
    }

    #[test]
    fn the_top_of_a_voice_comes_after_a_note_starts() {
        let rate = 48_000.0;
        let patch = Patch {
            wave: Wave::Voice,
            level: 1.0,
            release: 0.01,
            ..Sounds::default().lead
        };
        let mut lead = Mono::new(patch, rate);
        lead.play(69, 1.0, 0.7, 0.0, false);
        let run = |lead: &mut Mono, seconds: f32| {
            for _ in 0..(seconds * rate) as usize {
                lead.tick(1.0);
            }
            lead.tilting
        };
        // How far the top over the cords is open: little at first, all
        // of it once the note has been held, and no more after that.
        let (first, held) = (run(&mut lead, 0.01), run(&mut lead, 0.4));
        assert!(first < 0.8 * held, "{first} against {held}");
        assert_eq!(run(&mut lead, 0.2), held);
        // A note linked to it starts with the top it had.
        lead.play(72, 1.0, 0.3, 0.0, false);
        assert!(run(&mut lead, 0.01) > 0.95 * held);
        // So does, nearly, one that starts an instant after it has
        // ended, and not one that starts after a breath.
        run(&mut lead, 0.35);
        lead.play(72, 1.0, 0.3, 0.0, false);
        assert!(run(&mut lead, 0.01) > 0.85 * held);
        run(&mut lead, 1.0);
        lead.play(72, 1.0, 0.3, 0.0, false);
        assert!(run(&mut lead, 0.01) < 0.8 * held);
    }

    #[test]
    fn a_voice_sways_and_is_less_steady_under_a_waver() {
        let rate = 48_000.0;
        let held = |wave: Wave, vibrato: f32| {
            let patch = Patch {
                wave,
                drift: 0.5,
                vibrato,
                vibrato_delay: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate).drawing(2);
            lead.play(69, 0.6, 4.0, 0.0, false);
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for _ in 0..(3.0 * rate) as usize {
                lead.tick(1.0);
                low = low.min(lead.swerve);
                high = high.max(lead.swerve);
            }
            (high - low, lead.lively)
        };
        // Any other sound has no sway, and is as steady as it was.
        assert_eq!(held(Wave::Saw, 0.04), (0.0, 1.0));
        // A voice sways within its bounds, without standing still.
        let (still, plain) = held(Wave::Voice, 0.0);
        assert!(still > 0.5 && still <= 2.0, "{still}");
        assert_eq!(plain, 1.0);
        // Under a waver it wanders and sways twice as far.
        let (_, wavering) = held(Wave::Voice, 0.04);
        assert!(
            (wavering - (1.0 + SWAY_WAVER * 0.04)).abs() < 0.001,
            "{wavering}"
        );
    }

    #[test]
    fn an_unsteady_pitch_stays_near_its_note_and_comes_up_to_it() {
        let rate = 48_000.0;
        let patch = Patch {
            drift: 1.0,
            vibrato: 0.0,
            ..Sounds::default().lead
        };
        let mut lead = Mono::new(patch, rate).drawing(2);
        lead.play(57, 0.6, 4.0, 0.0, false);
        lead.tick(1.0);
        // Just started, it is under its note by most of the scoop.
        let cents = |ratio: f32| 1200.0 * ratio.log2();
        let start = cents(lead.unsteady());
        assert!(
            start < -0.8 * SCOOP_CENTS && start > -SCOOP_CENTS - DRIFT_CENTS,
            "{start}"
        );
        // Held, it has come up, and wanders within its few cents
        // without standing still.
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for frame in 0..(4.0 * rate) as usize {
            lead.tick(1.0);
            if frame > (0.5 * rate) as usize {
                low = low.min(lead.wander);
                high = high.max(lead.wander);
            }
        }
        assert!(lead.scoop < 0.001);
        assert!(
            low >= -1.0 && high <= 1.0 && high - low > 0.2,
            "{low} {high}"
        );
        // Two lines do not wander together.
        let mut other = Mono::new(patch, rate).drawing(4);
        other.play(57, 0.6, 4.0, 0.0, false);
        for _ in 0..(4.0 * rate) as usize + 1 {
            other.tick(1.0);
        }
        assert!((other.wander - lead.wander).abs() > 1e-3);
        // With no drift nothing is drawn: the pitch is the note's.
        let mut steady = Mono::new(Sounds::default().lead, rate);
        steady.play(57, 0.6, 1.0, 0.0, false);
        for _ in 0..1_000 {
            steady.tick(1.0);
        }
        assert_eq!((steady.nerve, steady.wander), (DRIFT_CHANCE, 0.0));
    }

    #[test]
    fn a_vowel_keeps_three_bands_of_a_sound_and_each_vowel_its_own() {
        let rate = 48_000.0;
        let sung = |vowel: Vowel| -> Vec<f32> {
            let patch = Patch {
                vowel,
                cutoff: 4_000.0,
                opening: 0.0,
                vibrato: 0.0,
                vibrato_rate: 5.2,
                vibrato_delay: 0.5,
                swell: 0.0,
                decay: 0.3,
                sustain: 1.0,
                pump: 0.0,
                detune: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate);
            // A low note: its harmonics are close enough together to
            // fill every band of a mouth.
            lead.play(40, 0.6, 2.0, 0.0, false);
            (0..72_000).map(|_| lead.tick(1.0)).skip(24_000).collect()
        };
        // How much of the sound sits around `hertz`.
        let around = |sound: &[f32], hertz: f32| {
            let mut band = Filter::new(hertz, 4.0, rate);
            (sound
                .iter()
                .map(|s| band.tick(*s).band.powi(2))
                .sum::<f32>()
                / sound.len() as f32)
                .sqrt()
        };
        let rms =
            |sound: &[f32]| (sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32).sqrt();
        let (plain, a, i, u) = (
            sung(Vowel::Off),
            sung(Vowel::A),
            sung(Vowel::I),
            sung(Vowel::U),
        );
        // « i » is thin and bright, « u » dark: more around 2300 Hz in
        // the one, more around 800 in the other.
        let bright = |sound: &[f32]| around(sound, 2_300.0) / around(sound, 800.0);
        assert!(
            bright(&i) > 3.0 * bright(&u),
            "{} {}",
            bright(&i),
            bright(&u)
        );
        // « a » is open in the middle, where neither of them is.
        let middle = |sound: &[f32]| around(sound, 1_000.0) / rms(sound);
        assert!(middle(&a) > 1.5 * middle(&i) && middle(&a) > 1.2 * middle(&u));
        // A vowel is not a way to be much louder or to vanish.
        for (name, sound) in [("a", &a), ("i", &i), ("u", &u)] {
            let ratio = rms(sound) / rms(&plain);
            assert!((0.3..3.0).contains(&ratio), "{name}: {ratio}");
        }
        // A voice is as loud as the synthesiser it was, low or high:
        // the mouth is tuned to each note, since how much of a note it
        // lets through depends on where the note's harmonics fall.
        let note = |vowel: Vowel, note: i32| -> f32 {
            let patch = Patch {
                vowel,
                vibrato: 0.0,
                vibrato_rate: 5.2,
                vibrato_delay: 0.5,
                swell: 0.0,
                decay: 0.3,
                sustain: 1.0,
                pump: 0.0,
                detune: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate);
            lead.play(note, 0.6, 1.0, 0.0, false);
            let held: Vec<f32> = (0..48_000).map(|_| lead.tick(1.0)).skip(12_000).collect();
            rms(&held)
        };
        for vowel in [Vowel::A, Vowel::O] {
            for pitch in [45, 52, 57, 64, 69, 76, 81] {
                let ratio = note(vowel, pitch) / note(Vowel::Off, pitch);
                assert!((0.6..1.6).contains(&ratio), "{vowel:?} at {pitch}: {ratio}");
            }
        }
        // Without one, the mouth is not there at all.
        let mut mouth = Mouth::new(Vowel::Off, Singer::Off, false, rate);
        assert_eq!(mouth.tick(0.37), 0.37);
        // The strings take one too, and are then a choir.
        let chord = |vowel: Vowel| -> Vec<f32> {
            let mut strings = StringMachine::new(f64::from(rate), vowel);
            for note in [50, 57, 62, 65] {
                strings.play(note, 0.5, 3.0, 0.2, 0.5);
            }
            (0..96_000)
                .map(|_| strings.tick(1.0).0)
                .skip(24_000)
                .collect()
        };
        assert!(bright(&chord(Vowel::I)) > 2.0 * bright(&chord(Vowel::U)));
    }

    /// Rising zero crossings of a sawtooth of that pitch over one second,
    /// and the loudest it gets.
    fn saw(hz: f32) -> (usize, f32) {
        let mut saw = Saw::default();
        let (mut crossings, mut peak, mut before) = (0, 0.0f32, 0.0f32);
        for _ in 0..48_000 {
            let value = saw.tick(hz / 48_000.0);
            if before < 0.0 && value >= 0.0 {
                crossings += 1;
            }
            peak = peak.max(value.abs());
            before = value;
        }
        (crossings, peak)
    }

    #[test]
    fn the_sawtooth_keeps_its_pitch_and_its_size_from_low_to_high() {
        for hz in [55.0, 440.0, 3_520.0, 9_000.0] {
            let (crossings, peak) = saw(hz);
            assert!((crossings as f32 - hz).abs() <= 2.0, "{hz} Hz: {crossings}");
            // Rounding the corners takes more off the top the higher the
            // note; what matters is that it never overshoots.
            assert!((0.4..1.3).contains(&peak), "{hz} Hz peaks at {peak}");
        }
    }

    #[test]
    fn each_machine_sounds_when_played_and_stops_afterwards() {
        let events = [
            Event::Chord {
                notes: [50, 57, 62, 65, 0, 0],
                count: 4,
                seconds: 0.0,
            },
            Event::Note {
                layer: Layer::Sequence,
                note: 62,
                velocity: 0.6,
                seconds: 0.2,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            },
            Event::Note {
                layer: Layer::Bass,
                note: 38,
                velocity: 0.6,
                seconds: 0.4,
                late: 0.01,
                slide: false,
                pedal: 0.0,
            },
            Event::Note {
                layer: Layer::Lead,
                note: 74,
                velocity: 0.6,
                seconds: 0.8,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            },
            Event::Drum {
                drum: Drum::Kick,
                velocity: 0.8,
                late: 0.0,
            },
            Event::Drum {
                drum: Drum::Snare,
                velocity: 0.6,
                late: 0.0,
            },
            Event::Drum {
                drum: Drum::Hat,
                velocity: 0.4,
                late: 0.0,
            },
            Event::Wind { level: 1.0 },
        ];
        for event in events {
            let mut machines = Machines::new(Rng::new(1), RATE, &Sounds::default());
            machines.play(&event);
            let sounding = loudest(&mut machines, 8.0);
            assert!(sounding > 0.01, "{event:?}: silent ({sounding})");
            assert!(sounding < 1.0, "{event:?} peaks at {sounding}");
            // Let go of what is held, then wait for the tails.
            machines.play(&Event::Wind { level: 0.0 });
            for voice in &mut machines.pad {
                voice.target = 0.0;
            }
            loudest(&mut machines, 60.0);
            let after = loudest(&mut machines, 1.0);
            assert!(after < 0.002, "{event:?} never stops: {after}");
        }
    }

    #[test]
    fn the_phaser_and_the_echo_neither_grow_nor_blow_up_on_full_noise() {
        let mut machines = Machines::new(Rng::new(2), RATE, &Sounds::default());
        let mut noise = Noise::new(&mut Rng::new(3));
        let mut peak = 0.0f32;
        for frame in 0..(20.0 * RATE) as usize {
            if frame % 32 == 0 {
                machines.phaser.control(32.0 / RATE as f32);
            }
            let x = noise.white();
            let (l, r) = machines.phaser.tick(x, -x);
            let (el, er) = machines.echo.tick(x, -x);
            for value in [l, r, el, er] {
                assert!(value.is_finite());
                peak = peak.max(value.abs());
            }
        }
        assert!(peak < 6.0, "peak {peak}");
    }

    #[test]
    fn the_pitch_travels_only_into_a_note_marked_as_slid() {
        let rate = 48_000.0;
        // Half a second into an A, a note an octave up arrives.
        let after = |slide: bool, milliseconds: f32| {
            let mut lead = Mono::new(Sounds::default().lead, rate);
            lead.play(69, 0.6, 2.0, 0.0, false);
            for _ in 0..24_000 {
                lead.tick(1.0);
            }
            lead.play(81, 0.6, 2.0, 0.0, slide);
            for _ in 0..(milliseconds * rate / 1000.0) as usize {
                lead.tick(1.0);
            }
            lead.pitch
        };
        // Unmarked, it is on the new pitch at once.
        assert!((after(false, 1.0) - 880.0).abs() < 1.0);
        // Slid, it is still on its way after 20 ms and there after 400.
        let on_the_way = after(true, 20.0);
        assert!(on_the_way > 460.0 && on_the_way < 840.0, "{on_the_way}");
        assert!((after(true, 400.0) - 880.0).abs() < 2.0);

        // With nothing sounding there is nothing to slide from.
        let mut lead = Mono::new(Sounds::default().lead, rate);
        lead.play(81, 0.6, 1.0, 0.0, true);
        lead.tick(1.0);
        assert!((lead.pitch - 880.0).abs() < 1.0);
    }

    #[test]
    fn for_headphones_each_machine_is_heard_from_its_own_side() {
        // How loud each ear hears a machine playing alone.
        let ears = |event: Event| {
            let mut machines = Machines::new(Rng::new(1), RATE, &Sounds::default());
            machines.for_headphones();
            machines.play(&event);
            let (mut left, mut right) = (0.0f32, 0.0f32);
            for frame in 0..24_000 {
                if frame % 32 == 0 {
                    machines.control(32.0 / RATE, 0.5);
                }
                let out = machines.tick();
                left += out.direct.0 * out.direct.0;
                right += out.direct.1 * out.direct.1;
            }
            (left.sqrt(), right.sqrt())
        };
        let note = |layer| Event::Note {
            layer,
            note: 69,
            velocity: 0.6,
            seconds: 0.3,
            late: 0.0,
            slide: false,
            pedal: 0.0,
        };
        let drum = |drum| Event::Drum {
            drum,
            velocity: 0.6,
            late: 0.0,
        };
        // The sequence is to the left, heard by both ears: a place, not
        // a side of the headphones.
        let (left, right) = ears(note(Layer::Sequence));
        assert!(left > 1.15 * right && right > 0.3 * left, "{left} {right}");
        // The lead is in front, a shade to the right: the melody is not
        // in one ear.
        let (left, right) = ears(note(Layer::Lead));
        assert!(right > left && right < 1.15 * left, "{left} {right}");
        // The bass and the kick are straight ahead: the same in both.
        for event in [note(Layer::Bass), drum(Drum::Kick)] {
            let (left, right) = ears(event);
            assert!((left - right).abs() < 0.02 * left, "{left} {right}");
        }
        // The hat is to the left of the kit, the snare a little right.
        let (left, right) = ears(drum(Drum::Hat));
        assert!(left > right, "{left} {right}");
        let (left, right) = ears(drum(Drum::Snare));
        assert!(right > left, "{left} {right}");
        // Not placed, a machine is as it always was.
        let mut plain = Machines::new(Rng::new(1), RATE, &Sounds::default());
        assert!(plain.stage.is_none());
        plain.play(&note(Layer::Bass));
        let out = plain.tick();
        assert_eq!(out.direct.0, out.direct.1);
    }

    #[test]
    fn a_line_stands_where_its_pan_says_and_is_no_louder_for_it() {
        // One note of the lead, dry, and how loud each side has it.
        let sides_of = |pan: Option<f32>, headphones: bool| {
            let mut sounds = Sounds::default();
            sounds.lead.echo = 0.0;
            if let Some(pan) = pan {
                sounds.lead.pan = pan;
            }
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            if headphones {
                machines.for_headphones();
            }
            machines.play(&Event::Note {
                layer: Layer::Lead,
                note: 69,
                velocity: 0.6,
                seconds: 0.3,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            });
            let (mut left, mut right) = (0.0f32, 0.0f32);
            for frame in 0..(0.5 * RATE) as usize {
                if frame % 32 == 0 {
                    machines.control(32.0 / RATE, 0.5);
                }
                let out = machines.tick();
                left += out.direct.0 * out.direct.0;
                right += out.direct.1 * out.direct.1;
            }
            (left, right)
        };
        let usual = sides_of(None, false);
        // The place a line has unasked, written out, is that place.
        assert_eq!(usual, sides_of(Some(PAN_LEAD), false));
        // All the way to a side, the other has none of it.
        let (left, right) = sides_of(Some(-1.0), false);
        assert!(right < 1e-6 * left, "{left} {right}");
        let (left, right) = sides_of(Some(1.0), false);
        assert!(left < 1e-6 * right, "{left} {right}");
        // In the middle, as much in each.
        let (left, right) = sides_of(Some(0.0), false);
        assert!((left - right).abs() < 1e-3 * left, "{left} {right}");
        // And wherever it stands it weighs what it weighed.
        for pan in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            let (left, right) = sides_of(Some(pan), false);
            let ratio = (left + right) / (usual.0 + usual.1);
            assert!((0.97..1.03).contains(&ratio), "{pan}: {ratio}");
        }
        // For headphones it is a place around the listener: the far ear
        // still hears it.
        assert_eq!(sides_of(None, true), sides_of(Some(PAN_LEAD), true));
        let (left, right) = sides_of(Some(-1.0), true);
        assert!(left > 2.0 * right && right > 0.0, "{left} {right}");
        let (left, right) = sides_of(Some(1.0), true);
        assert!(right > 2.0 * left && left > 0.0, "{left} {right}");
    }

    /// How strong the `harmonic`-th harmonic of a 100 Hz oscillator is.
    fn harmonic(wave: Wave, width: f32, harmonic: usize) -> f32 {
        let mut oscillator = Saw::default();
        let (mut real, mut imaginary) = (0.0f32, 0.0f32);
        // A whole number of cycles: 480 frames each at 48 kHz.
        let frames = 48_000;
        for frame in 0..frames {
            let value = oscillator.shaped(100.0 / 48_000.0, wave, width);
            let angle = TAU * (harmonic * frame) as f32 / 480.0;
            real += value * angle.cos();
            imaginary += value * angle.sin();
        }
        2.0 * (real * real + imaginary * imaginary).sqrt() / frames as f32
    }

    /// How strong the tone at `hertz` is in a second of an oscillator at
    /// `note` hertz, bent at that ratio by as much as is asked and no
    /// more than there is room for.
    fn bent_at(note: f32, ratio: f32, index: f32, hertz: f32) -> f32 {
        let mut oscillator = Saw::default();
        let step = note / 48_000.0;
        let index = index.min(fm_room(step, ratio));
        let (mut real, mut imaginary) = (0.0f32, 0.0f32);
        let frames = 48_000;
        for frame in 0..frames {
            let value = oscillator.bent(step, ratio, index);
            let turns = f64::from(hertz) * frame as f64 / 48_000.0;
            let angle = TAU * turns.fract() as f32;
            real += value * angle.cos();
            imaginary += value * angle.sin();
        }
        2.0 * (real * real + imaginary * imaginary).sqrt() / frames as f32
    }

    #[test]
    fn a_bent_tone_has_the_partials_its_ratio_names_and_none_folded_back() {
        // Unbent, it is the pure tone.
        for n in 2..=6 {
            assert!(bent_at(100.0, 1.0, 0.0, 100.0 * n as f32) < 0.005);
        }
        // Bent by a tone at its own pitch, it has every harmonic.
        assert!(bent_at(100.0, 1.0, 2.0, 200.0) > 0.2);
        assert!(bent_at(100.0, 1.0, 2.0, 300.0) > 0.1);
        // By one twice as fast, the odd ones only. The third is what is
        // left of two partials that fall on it and partly cancel.
        assert!(bent_at(100.0, 2.0, 2.0, 300.0) > 0.1);
        assert!(bent_at(100.0, 2.0, 2.0, 200.0) < 0.005);
        // By one between two whole numbers, partials of no harmonic: a
        // bell. Here three and a half times the note above it.
        assert!(bent_at(100.0, 3.5, 2.0, 450.0) > 0.2);
        // A low note has room for all that is asked.
        assert!(fm_room(100.0 / 48_000.0, 1.0) > 12.0);
        // A high one has not. At 3 kHz, bent two and a half times
        // faster, the partials are 7.5 kHz apart: the third above the
        // note would be at 25.5 kHz, and come back at 22.5; the fourth
        // at 33 kHz, and come back at 15. Asked for the most, the tone
        // is bent only as far as leaves those unheard.
        let room = fm_room(3_000.0 / 48_000.0, 2.5);
        assert!((0.2..1.5).contains(&room), "{room}");
        assert!(bent_at(3_000.0, 2.5, 12.0, 10_500.0) > 0.1);
        for folded in [15_000.0, 7_500.0, 21_000.0] {
            let level = bent_at(3_000.0, 2.5, 12.0, folded);
            assert!(level < 0.01, "{folded} Hz: {level}");
        }
        // Higher still, there is no room at all: the pure tone.
        assert_eq!(fm_room(9_000.0 / 48_000.0, 14.0), 0.0);
    }

    #[test]
    fn a_table_wave_moves_its_harmonics_with_no_filter() {
        // How strong the harmonic `n` of a note of 220 Hz is on the
        // `table` wave, over a fifth of a second from `from` seconds in,
        // behind a filter left wide open.
        let strength = |scan: f32, lfo: Lfo, from: f32, n: u32| -> f32 {
            let patch = Patch {
                wave: Wave::Table,
                table: Table::Drawbars,
                scan,
                lfo,
                rate: 0.5,
                depth: 1.0,
                cutoff: 12_000.0,
                detune: 0.0,
                vibrato: 0.0,
                attack: 0.002,
                ..Sounds::default().lead
            };
            let mut mono = Mono::new(patch, RATE as f32);
            mono.play(57, 0.9, 8.0, 0.0, false);
            let skip = (from * RATE as f32) as usize;
            let frames = 9_600;
            let (mut real, mut imaginary) = (0.0f32, 0.0f32);
            for frame in 0..skip + frames {
                let value = mono.tick(1.0);
                if frame >= skip {
                    let turns = 220.0 * f64::from(n) * frame as f64 / RATE;
                    let angle = TAU * turns.fract() as f32;
                    real += value * angle.cos();
                    imaginary += value * angle.sin();
                }
            }
            2.0 * (real * real + imaginary * imaginary).sqrt() / frames as f32
        };
        // Where it is read is what it is: the note alone at one end of
        // the organ, its octave with it at the other.
        assert!(strength(0.0, Lfo::Off, 0.5, 2) < 0.002);
        assert!(strength(1.0, Lfo::Off, 0.5, 2) > 0.05);
        // The slow oscillator, once round in two seconds from the middle
        // of the table: at its top the last stops are out, at its bottom
        // they are in.
        let (top, bottom) = (
            strength(0.5, Lfo::Scan, 0.4, 16),
            strength(0.5, Lfo::Scan, 1.4, 16),
        );
        assert!(top > 0.02, "{top}");
        assert!(bottom < 0.1 * top, "{bottom} against {top}");
        // Left alone, the place stays where it is set: those stops are
        // in, at one moment as at the other.
        for from in [0.4, 1.4] {
            assert!(strength(0.5, Lfo::Off, from, 16) < 0.001);
        }
    }

    #[test]
    fn a_note_carries_the_place_of_its_table_as_it_opens_and_closes() {
        // The octave stop of the organ, in a note of 220 Hz that starts
        // on the note alone: how strong it is over a fifth of a second
        // from `from` seconds in.
        let octave = |travel: f32, from: f32| -> f32 {
            let patch = Patch {
                wave: Wave::Table,
                table: Table::Drawbars,
                scan: 0.0,
                travel,
                rising: 0.0,
                closing: 0.5,
                cutoff: 12_000.0,
                opening: 0.0,
                detune: 0.0,
                vibrato: 0.0,
                attack: 0.002,
                ..Sounds::default().lead
            };
            let mut mono = Mono::new(patch, RATE as f32);
            mono.play(57, 0.9, 8.0, 0.0, false);
            let skip = (from * RATE as f32) as usize;
            let frames = 9_600;
            let (mut real, mut imaginary) = (0.0f32, 0.0f32);
            for frame in 0..skip + frames {
                let value = mono.tick(1.0);
                if frame >= skip {
                    let turns = 440.0 * frame as f64 / RATE;
                    let angle = TAU * turns.fract() as f32;
                    real += value * angle.cos();
                    imaginary += value * angle.sin();
                }
            }
            2.0 * (real * real + imaginary * imaginary).sqrt() / frames as f32
        };
        // Struck, the stop is out; four seconds on, the note has closed
        // and it is back in.
        let (struck, later) = (octave(0.5, 0.0), octave(0.5, 4.0));
        assert!(struck > 0.05, "{struck}");
        assert!(later < 0.1 * struck, "{later} against {struck}");
        // A note that carries nothing stays on the note alone.
        assert!(octave(0.0, 0.0) < 0.002);
    }

    #[test]
    fn a_tine_rings_high_above_the_note_at_the_strike_and_is_gone_first() {
        // How strong the tone at `hertz` is in a stretch of a note of 220
        // Hz on the `fm` wave, from `from` seconds in, for a fifth of a
        // second.
        let ring = |tine: f32, wave: Wave, from: f32, hertz: f32| -> f32 {
            let patch = Patch {
                wave,
                tine,
                closing: 0.5,
                detune: 0.0,
                vibrato: 0.0,
                attack: 0.002,
                ..Sounds::default().lead
            };
            let mut mono = Mono::new(patch, RATE as f32);
            mono.play(57, 0.9, 4.0, 0.0, false);
            let skip = (from * RATE as f32) as usize;
            let frames = 9_600;
            let (mut real, mut imaginary) = (0.0f32, 0.0f32);
            for frame in 0..skip + frames {
                let value = mono.tick(1.0);
                if frame >= skip {
                    let turns = f64::from(hertz) * frame as f64 / RATE;
                    let angle = TAU * turns.fract() as f32;
                    real += value * angle.cos();
                    imaginary += value * angle.sin();
                }
            }
            2.0 * (real * real + imaginary * imaginary).sqrt() / frames as f32
        };
        // Thirteen times the note: 2860 Hz, where the tine rings and the
        // body, behind its filter, has all but nothing.
        let (struck, bare) = (
            ring(1.0, Wave::Fm, 0.0, 2_860.0),
            ring(0.0, Wave::Fm, 0.0, 2_860.0),
        );
        assert!(struck > 0.03, "{struck}");
        assert!(struck > 8.0 * bare, "{struck} against {bare}");
        // A second and a half on, it is gone, and the note is still there.
        let later = ring(1.0, Wave::Fm, 1.5, 2_860.0);
        assert!(later < 0.02 * struck, "{later} after {struck}");
        assert!(ring(1.0, Wave::Fm, 1.5, 220.0) > 0.05);
        // It belongs to the `fm` wave: another wave has none to strike.
        assert_eq!(
            ring(1.0, Wave::Sine, 0.0, 2_860.0),
            ring(0.0, Wave::Sine, 0.0, 2_860.0)
        );
    }

    #[test]
    fn each_shape_has_the_harmonics_that_make_it_what_it_is() {
        let of = |wave, n| harmonic(wave, 0.5, n);
        // A sawtooth has them all, each a little weaker than the last.
        assert!(of(Wave::Saw, 2) > 0.25 && of(Wave::Saw, 3) > 0.15);
        // A square has the odd ones only: that is why it is hollow.
        assert!(of(Wave::Square, 2) < 0.01 && of(Wave::Square, 4) < 0.01);
        assert!(of(Wave::Square, 3) > 0.15 && of(Wave::Square, 5) > 0.1);
        // A triangle too, but they fall away much faster.
        assert!(of(Wave::Triangle, 2) < 0.01);
        assert!(of(Wave::Triangle, 3) < 0.4 * of(Wave::Square, 3));
        // A sine has none.
        for n in 2..=6 {
            assert!(of(Wave::Sine, n) < 0.005, "harmonic {n}");
        }
        // Narrowed, a square gains the even harmonics it lacked, and is
        // still centred: nothing of it is a constant push on the filter.
        assert!(harmonic(Wave::Square, 0.2, 2) > 0.2);
        let mut oscillator = Saw::default();
        let mean = (0..48_000)
            .map(|_| oscillator.shaped(100.0 / 48_000.0, Wave::Square, 0.2))
            .sum::<f32>()
            / 48_000.0;
        assert!(mean.abs() < 0.01, "{mean}");
        // And they are about as loud as one another, within 3 dB.
        let loudness = |wave| {
            let mut oscillator = Saw::default();
            ((0..48_000)
                .map(|_| oscillator.shaped(100.0 / 48_000.0, wave, 0.5).powi(2))
                .sum::<f32>()
                / 48_000.0)
                .sqrt()
        };
        let saw = loudness(Wave::Saw);
        for wave in [Wave::Square, Wave::Triangle, Wave::Sine] {
            let ratio = loudness(wave) / saw;
            assert!((0.7..1.42).contains(&ratio), "{wave:?}: {ratio}");
        }
    }

    #[test]
    fn a_cloud_goes_on_after_its_note_once_its_memory_is_held() {
        // One note of the lead of a second, no echo and no room of its
        // own to carry it; then, half a second after it, the sound's
        // « freeze » is set or left. What reaches the listener between
        // the eighth second and the tenth.
        let after = |cloud: f32, freeze: f32| -> f32 {
            let lead = Patch {
                cloud,
                echo: 0.0,
                reverb: 0.0,
                release: 0.05,
                ..Sounds::default().lead
            };
            let sounds = Sounds {
                lead,
                ..Sounds::default()
            };
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Note {
                layer: Layer::Lead,
                note: 69,
                velocity: 0.6,
                seconds: 1.0,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            });
            let mut energy = 0.0f32;
            for frame in 0..480_000 {
                if frame % 32 == 0 {
                    machines.control(32.0 / RATE, 0.5);
                }
                if frame == 72_000 {
                    machines.set_sounds(&Sounds {
                        lead: Patch { freeze, ..lead },
                        ..Sounds::default()
                    });
                }
                let out = machines.tick().direct;
                assert!(out.0.is_finite() && out.0.abs() < 1.0);
                if frame >= 384_000 {
                    energy += out.0 * out.0 + out.1 * out.1;
                }
            }
            (energy / 96_000.0).sqrt()
        };
        // Held, the note is still there as grains; let go, the memory
        // has gone round and it is gone; and with no cloud there was
        // never anything.
        let (held, let_go, none) = (after(1.0, 1.0), after(1.0, 0.0), after(0.0, 1.0));
        assert!(held > 0.01, "{held}");
        assert!(let_go < 1e-4, "{let_go}");
        assert!(none < 1e-4, "{none}");
    }

    #[test]
    fn a_sound_is_driven_given_a_chorus_and_sent_to_the_echo_and_the_room() {
        // Driven, a pure tone gains the harmonics it did not have, and
        // stays about where it was in the mix.
        let rate = 48_000.0;
        let held = |drive: f32| -> Vec<f32> {
            let mut synth = Mono::new(
                Patch {
                    wave: Wave::Sine,
                    detune: 0.0,
                    vibrato: 0.0,
                    vibrato_rate: 5.2,
                    vibrato_delay: 0.5,
                    swell: 0.0,
                    decay: 0.3,
                    sustain: 1.0,
                    pump: 0.0,
                    cutoff: 8_000.0,
                    opening: 0.0,
                    drive,
                    ..Sounds::default().lead
                },
                rate,
            );
            synth.play(57, 0.6, 3.0, 0.0, false);
            (0..96_000).map(|_| synth.tick(1.0)).collect()
        };
        let at = |samples: &[f32], hertz: f32| {
            let (mut real, mut imaginary) = (0.0f32, 0.0f32);
            for (frame, value) in samples[48_000..].iter().enumerate() {
                let angle = TAU * hertz * frame as f32 / rate;
                real += value * angle.cos();
                imaginary += value * angle.sin();
            }
            (real * real + imaginary * imaginary).sqrt() / 24_000.0
        };
        let loud = |samples: &[f32]| {
            (samples[48_000..].iter().map(|s| s * s).sum::<f32>() / 48_000.0).sqrt()
        };
        let clean = held(0.0);
        assert!(at(&clean, 660.0) < 0.01 * at(&clean, 220.0));
        for drive in [0.3, 1.0] {
            let driven = held(drive);
            assert!(at(&driven, 660.0) > 0.05 * at(&driven, 220.0), "{drive}");
            let ratio = loud(&driven) / loud(&clean);
            assert!((0.7..1.42).contains(&ratio), "{drive}: {ratio}");
            assert!(driven.iter().all(|sample| sample.abs() < 1.5));
        }

        // One short note of the lead, then what is left of it: what goes
        // straight to the listener, and what is sent to the room.
        let note = |lead: Patch| {
            let sounds = Sounds {
                lead,
                ..Sounds::default()
            };
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Echo { seconds: 0.25 });
            machines.play(&Event::Note {
                layer: Layer::Lead,
                note: 69,
                velocity: 0.6,
                seconds: 0.1,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            });
            let frames: Vec<MachinesFrame> = (0..96_000)
                .map(|frame| {
                    if frame % 32 == 0 {
                        machines.control(32.0 / RATE, 0.5);
                    }
                    machines.tick()
                })
                .collect();
            let energy = |pick: &dyn Fn(&MachinesFrame) -> (f32, f32), from: usize, to: usize| {
                frames[from..to]
                    .iter()
                    .map(|frame| {
                        let (left, right) = pick(frame);
                        assert!(left.is_finite() && left.abs() < 1.0);
                        left * left + right * right
                    })
                    .sum::<f32>()
                    .sqrt()
            };
            (
                // The note itself, its repeats, and what the room is sent.
                energy(&|frame| frame.direct, 0, 12_000),
                energy(&|frame| frame.direct, 16_000, 60_000),
                energy(&|frame| frame.send, 0, 12_000),
                // How unlike the two sides are while the note sounds.
                energy(&|frame| (frame.direct.0 - frame.direct.1, 0.0), 0, 12_000),
            )
        };
        // Let go at once, so that what is heard later is the echo alone.
        let lead = Patch {
            release: 0.02,
            ..Sounds::default().lead
        };
        let usual = note(lead);
        assert!(usual.1 > 0.01 * usual.0, "the lead has an echo: {usual:?}");
        // Kept out of the echo, the note leaves nothing behind it.
        let dry = note(Patch { echo: 0.0, ..lead });
        assert!(dry.1 < 0.05 * usual.1, "{dry:?} {usual:?}");
        assert!((dry.0 / usual.0 - 1.0).abs() < 0.2);
        // Twice into the echo, twice the repeats.
        let wet = note(Patch { echo: 2.0, ..lead });
        assert!(wet.1 > 1.6 * usual.1, "{wet:?} {usual:?}");
        // Kept out of the room, nothing of it is sent there; twice in,
        // more is.
        let near = note(Patch {
            reverb: 0.0,
            echo: 0.0,
            ..lead
        });
        assert!(near.2 < 0.01 * usual.2, "{near:?} {usual:?}");
        let far = note(Patch {
            reverb: 2.0,
            ..lead
        });
        assert!(far.2 > 1.5 * usual.2, "{far:?} {usual:?}");
        // A chorus puts copies of the note either side, which the two
        // sides do not hear alike.
        let chorused = note(Patch {
            chorus: 1.0,
            ..lead
        });
        assert!(chorused.3 > 1.5 * usual.3, "{chorused:?} {usual:?}");
        // The bass has neither echo nor room unless it is given them.
        let bass = |bass: Patch| {
            let sounds = Sounds {
                bass,
                ..Sounds::default()
            };
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Note {
                layer: Layer::Bass,
                note: 45,
                velocity: 0.6,
                seconds: 0.2,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            });
            (0..24_000)
                .map(|frame| {
                    if frame % 32 == 0 {
                        machines.control(32.0 / RATE, 0.5);
                    }
                    machines.tick().send.0.abs()
                })
                .fold(0.0, f32::max)
        };
        let plain = Sounds::default().bass;
        assert!(bass(plain) < 1e-6);
        assert!(
            bass(Patch {
                reverb: 1.0,
                ..plain
            }) > 1e-3
        );
    }

    #[test]
    fn an_echo_of_its_own_a_chorus_set_and_effects_for_strings_and_drums() {
        // What is heard and what is sent, a tenth of a second at a time,
        // after one event.
        let run = |sounds: Sounds, event: Event| -> Vec<(f32, f32)> {
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            // A long tape for the piece, and steps an eighth of a second.
            machines.play(&Event::Echo { seconds: 1.2 });
            machines.play(&Event::Step {
                seconds: 0.125,
                into: 0.0,
            });
            machines.play(&event);
            let frames: Vec<MachinesFrame> = (0..96_000)
                .map(|frame| {
                    if frame % 32 == 0 {
                        machines.control(32.0 / RATE, 0.5);
                    }
                    let out = machines.tick();
                    assert!(out.direct.0.is_finite() && out.direct.0.abs() < 1.0);
                    out
                })
                .collect();
            frames
                .chunks(4_800)
                .map(|chunk| {
                    let energy = |pick: &dyn Fn(&MachinesFrame) -> (f32, f32)| {
                        chunk
                            .iter()
                            .map(|frame| pick(frame).0.powi(2) + pick(frame).1.powi(2))
                            .sum::<f32>()
                            .sqrt()
                    };
                    (energy(&|frame| frame.direct), energy(&|frame| frame.send))
                })
                .collect()
        };
        let note = Event::Note {
            layer: Layer::Lead,
            note: 69,
            velocity: 0.6,
            seconds: 0.05,
            late: 0.0,
            slide: false,
            pedal: 0.0,
        };
        let short = Patch {
            release: 0.02,
            ..Sounds::default().lead
        };
        let with = |lead: Patch| Sounds {
            lead,
            ..Sounds::default()
        };
        // On the piece's tape the first repeat is 1.2 seconds away; with
        // an echo of its own, two steps long, it comes a quarter of a
        // second after the note.
        let shared = run(with(short), note);
        let own = run(
            with(Patch {
                delay: 2.0,
                ..short
            }),
            note,
        );
        assert!(
            own[3].0 > 20.0 * shared[3].0,
            "{:?} {:?}",
            own[3],
            shared[3]
        );
        assert!(
            shared[12].0 > 5.0 * own[12].0,
            "{:?} {:?}",
            shared[12],
            own[12]
        );
        // A chorus set faster or deeper is another chorus.
        let chorus = |rate: f32, depth: f32| {
            run(
                with(Patch {
                    chorus: 1.0,
                    chorus_rate: rate,
                    chorus_depth: depth,
                    ..short
                }),
                Event::Note {
                    layer: Layer::Lead,
                    note: 69,
                    velocity: 0.6,
                    seconds: 1.5,
                    late: 0.0,
                    slide: false,
                    pedal: 0.0,
                },
            )
        };
        assert_ne!(chorus(0.4, 1.0), chorus(4.0, 1.0));
        assert_ne!(chorus(0.4, 1.0), chorus(0.4, 3.0));
        // The drums are sent to the room and driven only if asked.
        let kick = Event::Drum {
            drum: Drum::Kick,
            velocity: 0.8,
            late: 0.0,
        };
        let dry = run(Sounds::default(), kick);
        assert!(dry[0].1 < 1e-6);
        let roomy = run(
            Sounds {
                drums_reverb: 1.0,
                ..Sounds::default()
            },
            kick,
        );
        assert!(roomy[0].1 > 1e-3);
        assert!((roomy[0].0 / dry[0].0 - 1.0).abs() < 0.01);
        let driven = run(
            Sounds {
                drums_drive: 0.6,
                ..Sounds::default()
            },
            kick,
        );
        assert_ne!(driven[0].0, dry[0].0);
        let ratio = driven[0].0 / dry[0].0;
        assert!((0.5..2.0).contains(&ratio), "{ratio}");
        // The strings go to the echo only if asked: a chord let go leaves
        // repeats behind it.
        let chord = Event::Chord {
            notes: [57, 60, 64, 0, 0, 0],
            count: 3,
            seconds: 0.0,
        };
        let strings = |echo: f32| {
            let sounds = Sounds {
                strings_echo: echo,
                strings_reverb: 0.0,
                ..Sounds::default()
            };
            run(sounds, chord)
        };
        // Nothing of them in the room, and with the echo, something.
        assert!(strings(0.0)[10].1 < 1e-6);
        assert!(strings(1.0)[14].1 > 1e-4);
    }

    #[test]
    fn a_sound_is_worn_onto_fewer_levels_and_read_fewer_times_a_second() {
        // A second of a pure tone, as loud as a line usually is.
        let tone = |rate: f32| -> Vec<f32> {
            (0..rate as usize)
                .map(|frame| (TAU * 220.0 * frame as f32 / rate).sin())
                .collect()
        };
        let worn = |input: &[f32], crush: f32, downsample: f32, rate: f32| -> Vec<f32> {
            let mut wear = Worn::default();
            input
                .iter()
                .map(|sound| wear.tick(*sound, crush, downsample, WORN_LINE, rate))
                .collect()
        };
        let rate = 48_000.0;
        let whole = tone(rate);
        // With neither, it is the sound itself.
        assert_eq!(worn(&whole, 0.0, 0.0, rate), whole);

        // Crushed all the way it is kept to three bits: four levels each
        // side of nothing, a quarter of its usual loudness apart, and
        // never further than half of one from the sound.
        let crushed = worn(&whole, 1.0, 0.0, rate);
        let mut levels: Vec<i32> = crushed
            .iter()
            .map(|sound| {
                let level = sound * 4.0;
                assert!((level - level.round()).abs() < 1e-4, "{sound}");
                level.round() as i32
            })
            .collect();
        levels.sort_unstable();
        levels.dedup();
        assert_eq!(levels, (-4..=4).collect::<Vec<i32>>());
        for (sound, kept) in whole.iter().zip(&crushed) {
            assert!((sound - kept).abs() <= 0.1251, "{sound} kept as {kept}");
        }
        // The least of it is twelve bits: all but whole, and not whole.
        let grained = worn(&whole, 0.001, 0.0, rate);
        assert_ne!(grained, whole);
        for (sound, kept) in whole.iter().zip(&grained) {
            assert!((sound - kept).abs() < 2.5e-4);
        }
        // Its quiet end is nothing at all: what stays under half a level
        // is silence, and silence is silence.
        let quiet: Vec<f32> = whole.iter().map(|sound| 0.05 * sound).collect();
        assert!(worn(&quiet, 1.0, 0.0, rate).iter().all(|kept| *kept == 0.0));
        // Counted against a louder sound, the levels are further apart:
        // a chord is worn as a line is.
        let chord: Vec<f32> = whole.iter().map(|sound| WORN_CHORD * sound).collect();
        let mut wear = Worn::default();
        for (sound, kept) in chord.iter().zip(&crushed) {
            let worn = wear.tick(*sound, 1.0, 0.0, WORN_CHORD, rate);
            assert!((worn - WORN_CHORD * kept).abs() < 1e-4);
        }

        // Read a thousand times a second it holds each reading till the
        // next: a thousand values in the second, a tone of 220 Hz never
        // being twice at the same place a thousandth of a second apart.
        let held = worn(&whole, 0.0, 1.0, rate);
        let changes = held.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!((995..=1_000).contains(&changes), "{changes}");
        // And every value is one the sound had within that thousandth.
        for (frame, kept) in held.iter().enumerate().skip(48) {
            let near = &whole[frame - 48..=frame];
            let (low, high) = near
                .iter()
                .fold((f32::MAX, f32::MIN), |(low, high), sound| {
                    (low.min(*sound), high.max(*sound))
                });
            assert!((low - 1e-4..=high + 1e-4).contains(kept), "frame {frame}");
        }
        // The same moments of the sound are read whatever rate the engine
        // runs at: at twice the rate, the same values at the same times,
        // but for the one frame a reading lands on, a thousand times,
        // which falls one side of it or the other.
        let twice = worn(&tone(2.0 * rate), 0.0, 1.0, 2.0 * rate);
        let agree = (0..held.len())
            .filter(|frame| (held[*frame] - twice[2 * frame]).abs() < 2e-3)
            .count();
        assert!(agree >= 47_000, "{agree}");
        // A little of it reads the sound twenty-four thousand times a
        // second: at this rate, every other frame.
        let barely = worn(&whole, 0.0, 0.001, rate);
        let changes = barely.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!((23_000..=24_100).contains(&changes), "{changes}");
        // An engine that runs no faster than the reading asked for leaves
        // the sound as it is.
        let slow = tone(8_000.0);
        assert_eq!(worn(&slow, 0.0, 0.3, 8_000.0), slow);

        // Both together: read first, and what is read is crushed.
        let both = worn(&whole, 1.0, 1.0, rate);
        let changes = both.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(changes <= 1_000, "{changes}");
        assert!(both
            .iter()
            .all(|kept| (kept * 4.0 - (kept * 4.0).round()).abs() < 1e-4));

        // One that stops and starts again takes the sound as it then is,
        // not what it held when it stopped.
        let mut wear = Worn::default();
        for sound in &whole[..10_000] {
            wear.tick(*sound, 0.0, 1.0, WORN_LINE, rate);
        }
        assert_eq!(wear.tick(0.25, 0.0, 0.0, WORN_LINE, rate), 0.25);
        assert_eq!(wear.tick(-0.5, 0.0, 1.0, WORN_LINE, rate), -0.5);
    }

    #[test]
    fn the_machines_wear_a_line_a_chord_and_the_drums_when_asked() {
        // What is heard, frame by frame, for half a second after one
        // event.
        let run = |sounds: Sounds, event: Event| -> Vec<f32> {
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Step {
                seconds: 0.125,
                into: 0.0,
            });
            machines.play(&event);
            (0..24_000)
                .map(|frame| {
                    if frame % 32 == 0 {
                        machines.control(32.0 / RATE, 0.5);
                    }
                    let out = machines.tick();
                    assert!(out.direct.0.is_finite() && out.direct.0.abs() < 1.0);
                    out.direct.0
                })
                .collect()
        };
        let loud = |heard: &[f32]| {
            (heard.iter().map(|s| f64::from(s * s)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        // A sound worn is another sound, about as loud as it was.
        let about = |worn: &[f32], whole: &[f32]| {
            assert_ne!(worn, whole);
            let ratio = loud(worn) / loud(whole);
            assert!((0.7..1.4).contains(&ratio), "{ratio}");
        };
        // A lead with nothing of the echo or the room, so that what is
        // heard is the line.
        let dry = Patch {
            echo: 0.0,
            reverb: 0.0,
            ..Sounds::default().lead
        };
        let with = |lead: Patch| Sounds {
            lead,
            ..Sounds::default()
        };
        let note = Event::Note {
            layer: Layer::Lead,
            note: 57,
            velocity: 0.6,
            seconds: 0.4,
            late: 0.0,
            slide: false,
            pedal: 0.0,
        };
        let whole = run(with(dry), note);
        let crushed = Patch { crush: 1.0, ..dry };
        about(&run(with(crushed), note), &whole);
        let read = Patch {
            downsample: 0.8,
            ..dry
        };
        about(&run(with(read), note), &whole);
        // It is worn before its level in the mix: twice as loud, it is
        // the same sound twice as loud, on the same levels.
        let once = run(
            with(Patch {
                level: 0.5,
                ..crushed
            }),
            note,
        );
        let doubled = run(
            with(Patch {
                level: 1.0,
                ..crushed
            }),
            note,
        );
        for (quiet, loud) in once.iter().zip(&doubled) {
            assert!((2.0 * quiet - loud).abs() < 1e-5, "{quiet} {loud}");
        }

        // A chord of the pad.
        let chord = Event::Stack {
            notes: [57, 60, 64, 69, 0, 0],
            count: 4,
            velocity: 0.6,
            seconds: 0.4,
            late: 0.0,
        };
        let pad = |crush: f32, downsample: f32| {
            let pad = Patch {
                reverb: 0.0,
                crush,
                downsample,
                ..Sounds::default().pad
            };
            run(
                Sounds {
                    pad,
                    ..Sounds::default()
                },
                chord,
            )
        };
        about(&pad(1.0, 0.0), &pad(0.0, 0.0));
        about(&pad(0.0, 0.8), &pad(0.0, 0.0));

        // And each drum of the box, whether it is driven or not.
        let kick = Event::Drum {
            drum: Drum::Kick,
            velocity: 0.8,
            late: 0.0,
        };
        let drums = |crush: f32, downsample: f32, drive: f32| {
            run(
                Sounds {
                    drums_crush: crush,
                    drums_downsample: downsample,
                    drums_drive: drive,
                    ..Sounds::default()
                },
                kick,
            )
        };
        about(&drums(1.0, 0.0, 0.0), &drums(0.0, 0.0, 0.0));
        about(&drums(0.0, 0.8, 0.0), &drums(0.0, 0.0, 0.0));
        about(&drums(1.0, 0.0, 0.6), &drums(0.0, 0.0, 0.6));
        // A hat is mostly above what is read at that pace: read so few
        // times a second, most of it folds back.
        let hat = Event::Drum {
            drum: Drum::Hat,
            velocity: 0.8,
            late: 0.0,
        };
        let hats = |downsample: f32| {
            run(
                Sounds {
                    drums_downsample: downsample,
                    ..Sounds::default()
                },
                hat,
            )
        };
        assert_ne!(hats(0.8), hats(0.0));
    }

    #[test]
    fn each_drum_has_its_level_and_may_be_taken_from_another_kit() {
        // What is heard for half a second after one stroke of a drum.
        let run = |sounds: Sounds, drum: Drum| -> Vec<f32> {
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            machines.play(&Event::Drum {
                drum,
                velocity: 0.6,
                late: 0.0,
            });
            (0..(RATE / 2.0) as usize)
                .map(|frame| {
                    if frame % 32 == 0 {
                        machines.control(32.0 / RATE, 0.5);
                    }
                    machines.tick().direct.0
                })
                .collect()
        };
        let levels = |place: usize, level: f32| {
            let mut sounds = Sounds::default();
            sounds.drum_levels[place] = level;
            sounds
        };
        let kit = |drums: DrumKit| Sounds {
            drums_kit: drums,
            ..Sounds::default()
        };
        let taken = |drums: DrumKit, place: usize, from: DrumKit| {
            let mut sounds = kit(drums);
            sounds.drum_kits[place] = Some(from);
            sounds
        };
        let scaled = |quiet: &[f32], whole: &[f32], by: f32| {
            assert!(whole.iter().any(|sound| sound.abs() > 1e-3));
            for (quiet, whole) in quiet.iter().zip(whole) {
                assert!((quiet - by * whole).abs() < 1e-5, "{quiet} for {whole}");
            }
        };
        // Every drum, at half its level, is the same drum at half the
        // loudness, and the others are what they were, to the sample.
        let plain = Sounds::default();
        for (place, (_, drum)) in Drum::NAMED.into_iter().enumerate() {
            let whole = run(plain, drum);
            scaled(&run(levels(place, 0.5), drum), &whole, 0.5);
            assert!(run(levels(place, 0.0), drum)
                .iter()
                .all(|sound| *sound == 0.0));
            let other = Drum::NAMED[(place + 1) % Drum::COUNT].1;
            assert_eq!(run(levels(place, 0.5), other), run(plain, other));
        }
        // On the recorded kit too, which mixes its drums itself.
        let recorded = kit(DrumKit::Recorded);
        let mut quiet = recorded;
        quiet.drum_levels[1] = 0.5;
        scaled(&run(quiet, Drum::Snare), &run(recorded, Drum::Snare), 0.5);
        assert_eq!(run(quiet, Drum::Kick), run(recorded, Drum::Kick));

        // A drum given a kit is that kit's drum, and the others the
        // drums': a kick from the long low box under a snare of the
        // usual one, a hat from the recorded kit over both.
        let mixed = taken(DrumKit::Box, 0, DrumKit::Deep);
        assert_eq!(run(mixed, Drum::Kick), run(kit(DrumKit::Deep), Drum::Kick));
        assert_eq!(run(mixed, Drum::Snare), run(plain, Drum::Snare));
        assert_ne!(run(mixed, Drum::Kick), run(plain, Drum::Kick));
        let mixed = taken(DrumKit::Box, 2, DrumKit::Recorded);
        assert_eq!(run(mixed, Drum::Hat), run(recorded, Drum::Hat));
        assert_eq!(run(mixed, Drum::Kick), run(plain, Drum::Kick));
        let mixed = taken(DrumKit::Recorded, 1, DrumKit::Hand);
        assert_eq!(
            run(mixed, Drum::Snare),
            run(kit(DrumKit::Hand), Drum::Snare)
        );
        assert_eq!(run(mixed, Drum::Kick), run(recorded, Drum::Kick));
        // And a clap of the dry box under drums that are recorded.
        let mixed = taken(DrumKit::Recorded, 3, DrumKit::Dry);
        assert_eq!(run(mixed, Drum::Clap), run(kit(DrumKit::Dry), Drum::Clap));
        assert_ne!(run(mixed, Drum::Clap), run(recorded, Drum::Clap));
    }

    #[test]
    fn a_clap_an_open_hat_and_a_cymbal_are_the_boxs_whatever_the_kit() {
        // What is heard, frame by frame, after the strokes given: each a
        // drum and the seconds it is struck at.
        let run = |kit: DrumKit, strokes: &[(Drum, f64)], seconds: f32| -> Vec<f32> {
            let sounds = Sounds {
                drums_kit: kit,
                ..Sounds::default()
            };
            let mut machines = Machines::new(Rng::new(1), RATE, &sounds);
            for (drum, late) in strokes {
                machines.play(&Event::Drum {
                    drum: *drum,
                    velocity: 0.6,
                    late: *late,
                });
            }
            (0..(seconds * RATE as f32) as usize)
                .map(|frame| {
                    if frame % 32 == 0 {
                        machines.control(32.0 / RATE, 0.5);
                    }
                    let out = machines.tick();
                    assert!(out.direct.0.is_finite() && out.direct.0.abs() < 1.0);
                    out.direct.0
                })
                .collect()
        };
        let loud = |heard: &[f32]| {
            (heard.iter().map(|s| f64::from(s * s)).sum::<f64>() / heard.len() as f64).sqrt()
        };
        let frames = |seconds: f32| (seconds * RATE as f32) as usize;
        // Each is heard, on every kit: the three boxes have their own,
        // and the recorded kit and the hand drum, which have none, are
        // given the usual box's.
        for drum in [Drum::Clap, Drum::Open, Drum::Crash] {
            let usual = run(DrumKit::Box, &[(drum, 0.0)], 0.3);
            assert!(loud(&usual) > 1e-3, "{drum:?}");
            for kit in [DrumKit::Deep, DrumKit::Dry] {
                let other = run(kit, &[(drum, 0.0)], 0.3);
                assert!(loud(&other) > 1e-3, "{drum:?} on {kit:?}");
                assert_ne!(other, usual, "{drum:?} on {kit:?}");
            }
            for kit in [DrumKit::Recorded, DrumKit::Hand] {
                assert_eq!(run(kit, &[(drum, 0.0)], 0.3), usual, "{drum:?} on {kit:?}");
            }
        }
        // None is another of them, nor one of the three there were.
        let each: Vec<Vec<f32>> = [Drum::Snare, Drum::Hat, Drum::Clap, Drum::Open, Drum::Crash]
            .iter()
            .map(|drum| run(DrumKit::Box, &[(*drum, 0.0)], 0.3))
            .collect();
        for (index, one) in each.iter().enumerate() {
            for other in &each[index + 1..] {
                assert_ne!(one, other);
            }
        }
        // A clap is hands that do not land together: it starts three
        // times in its first thirtieth of a second before it dies away.
        let clap = run(DrumKit::Box, &[(Drum::Clap, 0.0)], 0.3);
        let (early, late) = (loud(&clap[..frames(0.033)]), loud(&clap[frames(0.2)..]));
        assert!(late < 0.2 * early, "{late} after {early}");
        // An open hat rings where a closed one is over.
        let (open, shut) = (
            run(DrumKit::Box, &[(Drum::Open, 0.0)], 0.3),
            run(DrumKit::Box, &[(Drum::Hat, 0.0)], 0.3),
        );
        let after = frames(0.1)..frames(0.2);
        assert!(loud(&open[after.clone()]) > 20.0 * loud(&shut[after.clone()]));
        // And the closed hat closes it: struck a twentieth of a second
        // on, the open one is all but gone a tenth of a second later,
        // where it would have rung, whatever kit the closed one is of.
        for kit in [DrumKit::Box, DrumKit::Recorded] {
            let closed = run(kit, &[(Drum::Open, 0.0), (Drum::Hat, 0.05)], 0.3);
            let alone = run(kit, &[(Drum::Hat, 0.05)], 0.3);
            let left: Vec<f32> = closed
                .iter()
                .zip(&alone)
                .map(|(both, hat)| both - hat)
                .collect();
            assert!(
                loud(&left[after.clone()]) < 0.05 * loud(&open[after.clone()]),
                "{kit:?}"
            );
            // Until it is closed, it rings as it did.
            assert!(loud(&left[..frames(0.04)]) > 0.9 * loud(&open[..frames(0.04)]));
        }
        // A cymbal rings for seconds, past where the box's other drums
        // are silent, and the long low box's for longer still.
        let crash = run(DrumKit::Box, &[(Drum::Crash, 0.0)], 4.0);
        assert!(loud(&crash[frames(2.6)..frames(3.0)]) > 1e-5);
        let deep = run(DrumKit::Deep, &[(Drum::Crash, 0.0)], 4.0);
        assert!(loud(&deep[frames(3.0)..]) > 3.0 * loud(&crash[frames(3.0)..]));
        // A piece that plays none of them does not run them.
        let mut machines = Machines::new(Rng::new(1), RATE, &Sounds::default());
        machines.play(&Event::Drum {
            drum: Drum::Hat,
            velocity: 0.6,
            late: 0.0,
        });
        assert!(!machines.more_awake);
        machines.play(&Event::Drum {
            drum: Drum::Clap,
            velocity: 0.6,
            late: 0.0,
        });
        assert!(machines.more_awake);
    }

    #[test]
    fn a_second_lead_and_a_second_sequence_stand_across_from_the_first() {
        // How loud each side is with one note held on `layer`.
        let sides = |layer: Layer, headphones: bool| {
            let mut machines = Machines::new(Rng::new(1), RATE, &Sounds::default());
            if headphones {
                machines.for_headphones();
            }
            assert!(!machines.seconds_awake);
            machines.play(&Event::Note {
                layer,
                note: 69,
                velocity: 0.6,
                seconds: 1.0,
                late: 0.0,
                slide: false,
                pedal: 0.0,
            });
            let (mut left, mut right) = (0.0f32, 0.0f32);
            for frame in 0..24_000 {
                if frame % 32 == 0 {
                    machines.control(32.0 / RATE, 0.5);
                }
                let out = machines.tick();
                assert!(out.direct.0.is_finite() && out.direct.0.abs() < 1.0);
                left += out.direct.0 * out.direct.0;
                right += out.direct.1 * out.direct.1;
            }
            (left.sqrt(), right.sqrt())
        };
        for headphones in [false, true] {
            let (left, right) = sides(Layer::Lead, headphones);
            assert!(right > left, "lead {headphones}: {left} {right}");
            let (left, right) = sides(Layer::Lead2, headphones);
            assert!(left > 1.1 * right, "lead2 {headphones}: {left} {right}");
            let (left, right) = sides(Layer::Sequence, headphones);
            assert!(left > right, "sequence {headphones}: {left} {right}");
            let (left, right) = sides(Layer::Sequence2, headphones);
            assert!(right > 1.1 * left, "sequence2 {headphones}: {left} {right}");
        }
        // A second line is as loud as the first.
        let loud = |layer| {
            let (left, right) = sides(layer, false);
            (left * left + right * right).sqrt()
        };
        let ratio = loud(Layer::Lead2) / loud(Layer::Lead);
        assert!((0.8..1.25).contains(&ratio), "{ratio}");
    }

    #[test]
    fn a_tuning_moves_the_notes_of_the_machines_and_the_equal_one_none() {
        let stack = Event::Stack {
            notes: [57, 61, 64, 69, 0, 0],
            count: 4,
            velocity: 0.6,
            seconds: 2.0,
            late: 0.0,
        };
        let goals = |tuning: Tuning| -> Vec<f32> {
            let mut machines = Machines::new(Rng::new(1), RATE, &Sounds::default());
            machines.set_tuning(tuning, &Sounds::default());
            machines.play(&stack);
            for _ in 0..4_800 {
                machines.tick();
            }
            let mut goals: Vec<f32> = machines.poly.notes.iter().map(|note| note.goal).collect();
            goals.retain(|goal| *goal > 200.0);
            goals.sort_by(f32::total_cmp);
            goals
        };
        // A major on the keyboard: its third is 1.26 above the A.
        let equal = goals(Tuning::EQUAL);
        assert_eq!(equal[0], 220.0);
        assert!((equal[1] / equal[0] - 1.2599).abs() < 1e-4);
        // In a just tuning on A the chord is 4 to 5 to 6 to 8.
        let just = goals(Tuning::named("just", 9).unwrap());
        assert_eq!(just[0], 220.0);
        for (goal, ratio) in just.iter().zip([1.0, 1.25, 1.5, 2.0]) {
            assert!((goal / 220.0 - ratio).abs() < 1e-5, "{goal} for {ratio}");
        }
    }

    #[test]
    fn the_pad_plays_every_note_of_a_chord_and_lets_the_one_before_die_under_it() {
        let mut machines = Machines::new(Rng::new(1), RATE, &Sounds::default());
        // Left alone, it is not there at all.
        assert!(!machines.poly_awake);
        let stack = |notes: [i32; 4]| Event::Stack {
            notes: [notes[0], notes[1], notes[2], notes[3], 0, 0],
            count: 4,
            velocity: 0.6,
            seconds: 2.0,
            late: 0.0,
        };
        let run = |machines: &mut Machines, frames: usize| -> Vec<(f32, f32)> {
            (0..frames)
                .map(|frame| {
                    if frame % 32 == 0 {
                        machines.control(32.0 / RATE, 0.5);
                    }
                    let out = machines.tick();
                    assert!(out.direct.0.is_finite() && out.direct.0.abs() < 1.0);
                    out.direct
                })
                .collect()
        };
        let sounding = |machines: &Machines| {
            let mut notes: Vec<u32> = machines
                .poly
                .notes
                .iter()
                .filter(|note| note.level > 0.05)
                .map(|note| note.goal.round() as u32)
                .collect();
            notes.sort_unstable();
            notes
        };
        // A minor, then F: every note of each is a note of its own.
        machines.play(&stack([57, 60, 64, 69]));
        let first = run(&mut machines, 72_000);
        assert_eq!(sounding(&machines), [220, 262, 330, 440]);
        // It is heard, on both sides, and not the same on each: the
        // notes of a chord are spread.
        let loud = |side: &dyn Fn(&(f32, f32)) -> f32| {
            (first[48_000..].iter().map(|f| side(f).powi(2)).sum::<f32>() / 24_000.0).sqrt()
        };
        assert!(loud(&|f| f.0) > 0.01 && loud(&|f| f.1) > 0.01);
        assert!(loud(&|f| f.0 - f.1) > 0.1 * loud(&|f| f.0));
        // The chord let go is still dying when the next one starts: for
        // a moment both are there.
        run(&mut machines, 28_000);
        machines.play(&stack([53, 57, 60, 65]));
        run(&mut machines, 12_000);
        let both = sounding(&machines);
        assert!(both.len() > 4, "{both:?}");
        run(&mut machines, 72_000);
        // A note the two chords share is struck again where it is, not
        // doubled. Many chords later every chord still has all its notes.
        for turn in 0..12 {
            machines.play(&stack(if turn % 2 == 0 {
                [57, 60, 64, 69]
            } else {
                [53, 57, 60, 65]
            }));
            run(&mut machines, 60_000);
            let held = machines
                .poly
                .notes
                .iter()
                .filter(|note| note.hold > 0)
                .count();
            assert_eq!(held, 4, "chord {turn}");
        }
        // Its level is a setting like the others'.
        let quiet = Sounds {
            pad: Patch {
                level: 0.0,
                ..Sounds::default().pad
            },
            ..Sounds::default()
        };
        let mut silent = Machines::new(Rng::new(1), RATE, &quiet);
        silent.play(&stack([57, 60, 64, 69]));
        assert!(run(&mut silent, 48_000)
            .iter()
            .all(|frame| frame.0.abs() < 1e-6));
    }

    #[test]
    fn a_slow_oscillator_moves_one_thing_and_turns_whatever_the_notes_do() {
        let rate = 48_000.0;
        let base = Patch {
            detune: 0.0,
            vibrato: 0.0,
            vibrato_rate: 5.2,
            vibrato_delay: 0.5,
            swell: 0.0,
            decay: 0.3,
            sustain: 1.0,
            pump: 0.0,
            cutoff: 600.0,
            opening: 0.0,
            depth: 1.0,
            ..Sounds::default().lead
        };
        // Four seconds of a held A, as the loudness of each tenth of a
        // second.
        let held = |patch: Patch| -> Vec<f32> {
            let mut synth = Mono::new(patch, rate);
            synth.play(57, 0.6, 4.0, 0.0, false);
            let samples: Vec<f32> = (0..192_000).map(|_| synth.tick(1.0)).collect();
            assert!(samples.iter().all(|sample| sample.abs() < 1.5));
            samples[48_000..]
                .chunks(4_800)
                .map(|chunk| (chunk.iter().map(|s| s * s).sum::<f32>() / 4_800.0).sqrt())
                .collect()
        };
        let range = |levels: &[f32]| {
            let high = levels.iter().copied().fold(0.0f32, f32::max);
            let low = levels.iter().copied().fold(f32::MAX, f32::min);
            high / low.max(1e-6)
        };
        // Left off, a held note is steady; and setting a rate and a depth
        // without saying what they move changes nothing at all.
        let still = held(base);
        assert!(range(&still) < 1.1, "{}", range(&still));
        assert_eq!(
            still,
            held(Patch {
                rate: 3.0,
                depth: 0.2,
                ..base
            })
        );
        // On the level it is a tremolo, down to silence at full depth.
        let tremolo = held(Patch {
            lfo: Lfo::Level,
            rate: 1.0,
            ..base
        });
        assert!(range(&tremolo) > 8.0, "{}", range(&tremolo));
        // On the filter the sound opens and closes, which is heard in a
        // sawtooth as louder and softer too.
        let swept = held(Patch {
            lfo: Lfo::Cutoff,
            rate: 1.0,
            ..base
        });
        assert!(range(&swept) > 1.5, "{}", range(&swept));
        // On the pitch the note is at times above and at times below.
        let crossings = |patch: Patch, from: usize| {
            let mut synth = Mono::new(patch, rate);
            synth.play(57, 0.6, 4.0, 0.0, false);
            let samples: Vec<f32> = (0..96_000).map(|_| synth.tick(1.0)).collect();
            samples[from..from + 9_600]
                .windows(2)
                .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
                .count()
        };
        let bent = Patch {
            lfo: Lfo::Pitch,
            rate: 1.0,
            wave: Wave::Sine,
            ..base
        };
        // A quarter of a second in, the swing is at its top; three
        // quarters in, at its bottom.
        assert!(crossings(bent, 7_200) > crossings(bent, 31_200) + 3);
        // And it does not start again with each note: two notes a moment
        // apart are not at the same place in the swing.
        let mut synth = Mono::new(
            Patch {
                lfo: Lfo::Level,
                rate: 1.0,
                release: 0.01,
                ..base
            },
            rate,
        );
        let note = |synth: &mut Mono| {
            synth.play(57, 0.6, 0.1, 0.0, false);
            let heard: Vec<f32> = (0..36_000).map(|_| synth.tick(1.0)).collect();
            (heard[..4_800].iter().map(|s| s * s).sum::<f32>() / 4_800.0).sqrt()
        };
        let first = note(&mut synth);
        let second = note(&mut synth);
        assert!(second < 0.5 * first, "{first} {second}");
        // A depth that changes is come to, not jumped to: at the bottom
        // of a full tremolo, taking the depth away does not bring the
        // note back at once.
        let deep = Patch {
            lfo: Lfo::Level,
            rate: 1.0,
            ..base
        };
        let mut synth = Mono::new(deep, rate);
        synth.play(57, 0.6, 4.0, 0.0, false);
        for _ in 0..36_000 {
            synth.tick(1.0);
        }
        synth.set_patch(Patch { depth: 0.0, ..deep });
        let just_after = (0..480).map(|_| synth.tick(1.0).abs()).fold(0.0, f32::max);
        for _ in 0..96_000 {
            synth.tick(1.0);
        }
        let later = (0..480).map(|_| synth.tick(1.0).abs()).fold(0.0, f32::max);
        assert!(just_after < 0.1 * later, "{just_after} {later}");
    }

    #[test]
    fn a_slow_oscillator_counted_in_steps_keeps_the_pieces_time() {
        let rate = 48_000.0;
        let base = Patch {
            wave: Wave::Sine,
            detune: 0.0,
            vibrato: 0.0,
            swell: 0.0,
            cutoff: 8_000.0,
            opening: 0.0,
            attack: 0.002,
            lfo: Lfo::Level,
            depth: 1.0,
            ..Sounds::default().lead
        };
        // How loud a held note is around a frame, a hundredth of a second
        // either side.
        let loud = |samples: &[f32], at: usize| {
            let around = &samples[at - 480..at + 480];
            (around.iter().map(|s| s * s).sum::<f32>() / around.len() as f32).sqrt()
        };
        // A tremolo that goes round in two steps, at a tempo where a step
        // is an eighth of a second: a quarter of a turn in it is at its
        // top, three quarters in at its bottom, and it is silent there.
        let counted = Patch { turn: 2.0, ..base };
        let step = 6_000.0;
        let mut synth = Mono::new(counted, rate);
        synth.keep_time(step, 0.0);
        synth.play(57, 0.6, 8.0, 0.0, false);
        let heard: Vec<f32> = (0..96_000).map(|_| synth.tick(1.0)).collect();
        for turn in 1..6 {
            let (top, bottom) = (turn * 12_000 + 3_000, turn * 12_000 + 9_000);
            assert!(
                loud(&heard, bottom) < 0.05 * loud(&heard, top),
                "turn {turn}"
            );
        }
        // Its `rate` is not asked: another changes nothing at all.
        let mut other = Mono::new(
            Patch {
                rate: 7.0,
                ..counted
            },
            rate,
        );
        other.keep_time(step, 0.0);
        other.play(57, 0.6, 8.0, 0.0, false);
        assert!((0..96_000).all(|frame| other.tick(1.0) == heard[frame]));
        // At another tempo it goes round in two of that tempo's steps,
        // and a pass that begins brings it back to the start of its turn:
        // here a third of the way through one.
        for _ in 0..4_000 {
            synth.tick(1.0);
        }
        synth.keep_time(3_000.0, 0.0);
        let faster: Vec<f32> = (0..48_000).map(|_| synth.tick(1.0)).collect();
        for turn in 1..6 {
            let (top, bottom) = (turn * 6_000 + 1_500, turn * 6_000 + 4_500);
            assert!(
                loud(&faster, bottom) < 0.05 * loud(&faster, top),
                "turn {turn}"
            );
        }
        // Told a step has gone by, it is half-way round, on its way down.
        let mut late = Mono::new(counted, rate);
        late.keep_time(step, 1.0);
        late.play(57, 0.6, 8.0, 0.0, false);
        let heard: Vec<f32> = (0..48_000).map(|_| late.tick(1.0)).collect();
        assert!(loud(&heard, 15_000) < 0.05 * loud(&heard, 21_000));
        // Nothing turns faster than four times a step.
        let mut fastest = Mono::new(Patch { turn: 0.25, ..base }, rate);
        let mut faster_still = Mono::new(Patch { turn: 0.01, ..base }, rate);
        for synth in [&mut fastest, &mut faster_still] {
            synth.keep_time(step, 0.0);
            synth.play(57, 0.6, 2.0, 0.0, false);
        }
        assert!((0..48_000).all(|_| fastest.tick(1.0) == faster_still.tick(1.0)));

        // One that keeps to its rate is not moved by the steps: told the
        // time or not, it plays the same to the sample. Nor is one
        // counted in steps that no piece has told how long a step is,
        // as in a part the engine composes: it keeps to its rate too.
        let free = Patch { rate: 1.3, ..base };
        let mut told = Mono::new(free, rate);
        let mut untold = Mono::new(free, rate);
        let mut uncounted = Mono::new(Patch { turn: 2.0, ..free }, rate);
        for synth in [&mut told, &mut untold, &mut uncounted] {
            synth.play(57, 0.6, 8.0, 0.0, false);
        }
        for frame in 0..96_000 {
            if frame % 12_000 == 5_000 {
                told.keep_time(step, 0.0);
            }
            let heard = untold.tick(1.0);
            assert_eq!(told.tick(1.0), heard);
            assert_eq!(uncounted.tick(1.0), heard);
        }
    }

    #[test]
    fn a_slow_oscillator_goes_round_in_the_shape_it_is_given() {
        let rate = 48_000.0;
        let base = Patch {
            wave: Wave::Sine,
            detune: 0.0,
            vibrato: 0.0,
            swell: 0.0,
            cutoff: 8_000.0,
            opening: 0.0,
            attack: 0.002,
            lfo: Lfo::Level,
            rate: 1.0,
            depth: 1.0,
            ..Sounds::default().lead
        };
        // Six seconds of a held A under a tremolo that goes round once a
        // second, and how loud it is around a moment of them.
        let held = |shape: LfoShape, which: u32| -> Vec<f32> {
            let patch = Patch {
                lfo_shape: shape,
                ..base
            };
            let mut synth = Mono::new(patch, rate).drawing(which);
            synth.play(57, 0.6, 6.0, 0.0, false);
            (0..288_000).map(|_| synth.tick(1.0)).collect()
        };
        let loud = |samples: &[f32], seconds: f32| {
            let at = (seconds * rate) as usize;
            let around = &samples[at - 2_400..at + 2_400];
            (around.iter().map(|s| s * s).sum::<f32>() / around.len() as f32).sqrt()
        };
        // A square is at the top for half a turn and at the bottom for
        // the other: all of the note, then none of it.
        let square = held(LfoShape::Square, 0);
        for turn in 1..5 {
            let turn = turn as f32;
            let (up, down) = (loud(&square, turn + 0.25), loud(&square, turn + 0.75));
            assert!(down < 0.01 * up, "{down} against {up}");
            // Flat while it is up.
            let ratio = loud(&square, turn + 0.1) / loud(&square, turn + 0.4);
            assert!((0.95..1.05).contains(&ratio), "{ratio}");
        }
        // It comes round its corner over a moment: the note is not cut,
        // which would click. No step from one sample to the next is much
        // larger where it shuts than a pure tone makes by itself.
        let largest = |samples: &[f32]| {
            samples
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0f32, f32::max)
        };
        let alone = largest(&square[60_000..66_000]);
        let shutting = largest(&square[71_000..73_000]);
        assert!(shutting < 1.3 * alone, "{shutting} against {alone}");
        // A fall starts at the top and comes down; a rise does the
        // other.
        let fall = held(LfoShape::Fall, 0);
        let rise = held(LfoShape::Rise, 0);
        for turn in 1..5 {
            let turn = turn as f32;
            let (early, middle, late) = (turn + 0.1, turn + 0.5, turn + 0.9);
            assert!(loud(&fall, early) > 1.5 * loud(&fall, middle));
            assert!(loud(&fall, middle) > 1.5 * loud(&fall, late));
            assert!(loud(&rise, late) > 1.5 * loud(&rise, middle));
            assert!(loud(&rise, middle) > 1.5 * loud(&rise, early));
        }
        // At random it holds one place for a turn and takes another for
        // the next: level within a turn, and not the same from turn to
        // turn.
        let random = held(LfoShape::Random, 0);
        let turns: Vec<f32> = (1..6)
            .map(|turn| loud(&random, turn as f32 + 0.5))
            .collect();
        for (index, level) in turns.iter().enumerate() {
            let turn = index as f32 + 1.0;
            let (early, late) = (loud(&random, turn + 0.2), loud(&random, turn + 0.8));
            assert!((early / late - 1.0).abs() < 0.05, "{early} {late}");
            assert!((early / level - 1.0).abs() < 0.05);
        }
        let (high, low) = (
            turns.iter().copied().fold(0.0f32, f32::max),
            turns.iter().copied().fold(f32::MAX, f32::min),
        );
        assert!(high > 1.5 * low, "{turns:?}");
        // The chance is the synthesiser's own: the same every time it is
        // played, and not another synthesiser's.
        assert_eq!(random, held(LfoShape::Random, 0));
        assert_ne!(random, held(LfoShape::Random, 1));
        // The round shape, which is what there was, is what there is.
        let sine = held(LfoShape::Sine, 0);
        assert!(loud(&sine, 2.75) < 0.05 * loud(&sine, 2.25));
        let ratio = loud(&sine, 2.1) / loud(&sine, 2.4);
        assert!((0.9..1.1).contains(&ratio), "{ratio}");
    }

    #[test]
    fn a_second_oscillator_at_an_interval_a_swaying_width_and_noise_are_heard() {
        let rate = 48_000.0;
        let held = |patch: Patch| -> Vec<f32> {
            let mut synth = Mono::new(patch, rate);
            synth.play(57, 0.6, 3.0, 0.0, false);
            (0..96_000).map(|_| synth.tick(1.0)).collect()
        };
        let base = Patch {
            wave: Wave::Sine,
            detune: 0.0,
            vibrato: 0.0,
            vibrato_rate: 5.2,
            vibrato_delay: 0.5,
            swell: 0.0,
            decay: 0.3,
            sustain: 1.0,
            pump: 0.0,
            cutoff: 8_000.0,
            opening: 0.0,
            ..Sounds::default().lead
        };
        // How much of a held A at 220 Hz is at `hertz`.
        let at = |samples: &[f32], hertz: f32| {
            let (mut real, mut imaginary) = (0.0f32, 0.0f32);
            for (frame, value) in samples[48_000..].iter().enumerate() {
                let angle = TAU * hertz * frame as f32 / rate;
                real += value * angle.cos();
                imaginary += value * angle.sin();
            }
            (real * real + imaginary * imaginary).sqrt() / 24_000.0
        };
        // One sine is one tone; with an interval of an octave there are
        // two, and the note is still the lower one.
        let one = held(base);
        let two = held(Patch {
            interval: 12.0,
            ..base
        });
        assert!(at(&one, 440.0) < 0.02 * at(&one, 220.0));
        assert!(at(&two, 440.0) > 0.5 * at(&two, 220.0));
        // A fifth above is at one and a half times the note.
        let fifth = held(Patch {
            interval: 7.0,
            ..base
        });
        assert!(at(&fifth, 329.63) > 0.5 * at(&fifth, 220.0));
        // Noise is something no tone accounts for.
        let breathy = held(Patch { noise: 0.5, ..base });
        assert!(at(&breathy, 1_234.5) > 20.0 * at(&one, 1_234.5));
        assert!(breathy.iter().all(|sample| sample.abs() < 1.5));
        // A width that sways changes the sound from one moment to the
        // next; one that does not, does not.
        let pulse = Patch {
            wave: Wave::Square,
            ..base
        };
        let moves = |samples: &[f32]| (at(&samples[..72_000], 440.0) - at(samples, 440.0)).abs();
        let still = held(pulse);
        let swept = held(Patch { pwm: 0.3, ..pulse });
        assert!(moves(&swept) > 10.0 * moves(&still).max(1e-5));
        // Changed while it plays, the interval follows.
        let mut synth = Mono::new(base, rate);
        synth.set_patch(Patch {
            interval: 12.0,
            ..base
        });
        assert_eq!(synth.above, 2.0);
    }

    #[test]
    fn a_filter_lets_through_the_bottom_the_middle_or_the_top() {
        let rate = 48_000.0;
        // A low A held, through a filter set at 1 kHz that does not move.
        let held = |filter: Pass| -> Vec<f32> {
            let patch = Patch {
                filter,
                cutoff: 1_000.0,
                opening: 0.0,
                resonance: 0.9,
                detune: 0.0,
                vibrato: 0.0,
                vibrato_rate: 5.2,
                vibrato_delay: 0.5,
                swell: 0.0,
                ..Sounds::default().lead
            };
            let mut synth = Mono::new(patch, rate);
            synth.play(45, 0.6, 3.0, 0.0, false);
            (0..96_000).map(|_| synth.tick(1.0)).collect()
        };
        // How much of it is at one harmonic of the 110 Hz note.
        let at = |samples: &[f32], harmonic: f32| {
            let (mut real, mut imaginary) = (0.0f32, 0.0f32);
            for (frame, value) in samples[48_000..].iter().enumerate() {
                let angle = TAU * 110.0 * harmonic * frame as f32 / rate;
                real += value * angle.cos();
                imaginary += value * angle.sin();
            }
            (real * real + imaginary * imaginary).sqrt() / 24_000.0
        };
        let (low, band, high) = (held(Pass::Low), held(Pass::Band), held(Pass::High));
        // The note itself, at 110 Hz; around the cutoff, at 990; far
        // above it, at 4400. A sawtooth's own harmonics fall as they go
        // up, so each filter is judged against the others.
        let shape = |samples: &[f32]| (at(samples, 1.0), at(samples, 9.0), at(samples, 40.0));
        let (l, b, h) = (shape(&low), shape(&band), shape(&high));
        // The low-pass keeps the note and loses the top.
        assert!(l.0 > 4.0 * b.0 && l.0 > 10.0 * h.0, "{l:?} {b:?} {h:?}");
        assert!(l.2 < 0.3 * h.2);
        // The high-pass keeps the top and loses the note.
        assert!(h.2 > 2.0 * b.2);
        // The band-pass has less of the bottom than the one and less of
        // the top than the other, and around the cutoff more than both.
        assert!(b.0 < 0.3 * l.0 && b.2 < 0.5 * h.2, "{b:?}");
        assert!(b.1 > l.1 && b.1 > h.1, "{l:?} {b:?} {h:?}");
        for samples in [&low, &band, &high] {
            assert!(samples
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() < 1.5));
        }
    }

    #[test]
    fn a_filter_is_struck_open_or_opens_over_a_time_and_may_follow_the_note() {
        let rate = 48_000.0;
        let lead = Sounds::default().lead;
        // How open the filter is, milliseconds after a note starts.
        let open_at = |rising: f32, milliseconds: usize| {
            let mut synth = Mono::new(Patch { rising, ..lead }, rate);
            synth.play(69, 0.6, 4.0, 0.0, false);
            for _ in 0..milliseconds * 48 {
                synth.tick(1.0);
            }
            synth.open
        };
        // Struck: fully open at once. This is every sound there was.
        assert!(open_at(0.0, 1) > 0.99);
        // Opened over a fifth of a second: barely there after a
        // millisecond, half-way or so at a third of the time, fully open
        // by the time asked, and closing after.
        assert!(open_at(0.2, 1) < 0.05);
        let third = open_at(0.2, 67);
        assert!(third > 0.4 && third < 0.85, "{third}");
        assert!(open_at(0.2, 210) > 0.95);
        assert!(open_at(0.2, 1_500) < open_at(0.2, 210));
        // A filter that follows the note: two octaves up, the same sound
        // is as bright against its own pitch, where one that does not
        // follow has lost its top.
        let brightness = |track: f32, note: i32| {
            let patch = Patch {
                track,
                cutoff: 400.0,
                opening: 0.0,
                detune: 0.0,
                vibrato: 0.0,
                vibrato_rate: 5.2,
                vibrato_delay: 0.5,
                swell: 0.0,
                ..lead
            };
            let mut synth = Mono::new(patch, rate);
            synth.play(note, 0.6, 3.0, 0.0, false);
            let out: Vec<f32> = (0..72_000).map(|_| synth.tick(1.0)).collect();
            let hertz = 440.0 * 2f32.powf((note - 69) as f32 / 12.0);
            let at = |harmonic: f32| {
                let (mut real, mut imaginary) = (0.0f32, 0.0f32);
                for (frame, value) in out[24_000..].iter().enumerate() {
                    let angle = TAU * hertz * harmonic * frame as f32 / rate;
                    real += value * angle.cos();
                    imaginary += value * angle.sin();
                }
                (real * real + imaginary * imaginary).sqrt()
            };
            at(3.0) / at(1.0)
        };
        let fixed = brightness(0.0, 81) / brightness(0.0, 57);
        let following = brightness(1.0, 81) / brightness(1.0, 57);
        assert!(fixed < 0.5, "{fixed}");
        assert!(following > 0.8, "{following}");
        // Changed while it plays, the time to open follows.
        let mut synth = Mono::new(lead, rate);
        assert_eq!(synth.rise, 1.0);
        synth.set_patch(Patch {
            rising: 0.5,
            ..lead
        });
        assert!(synth.rise < 0.001);
    }

    #[test]
    fn two_oscillators_give_a_note_a_body_and_none_changes_nothing() {
        let rate = 48_000.0;
        // A second of an A held on the lead, with its oscillators that
        // far apart.
        let held = |detune: f32| -> Vec<f32> {
            let patch = Patch {
                detune,
                vibrato: 0.0,
                vibrato_rate: 5.2,
                vibrato_delay: 0.5,
                swell: 0.0,
                ..Sounds::default().lead
            };
            let mut lead = Mono::new(patch, rate);
            lead.play(69, 0.6, 3.0, 0.0, false);
            (0..96_000).map(|_| lead.tick(1.0)).collect()
        };
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
        };
        // How much the loudness moves from one tenth of a second to the
        // next, once the note has settled: the least over the most.
        let steadiness = |samples: &[f32]| {
            let tenths: Vec<f32> = samples[48_000..].chunks(4_800).map(rms).collect();
            let low = tenths.iter().copied().fold(f32::MAX, f32::min);
            let high = tenths.iter().copied().fold(0.0, f32::max);
            low / high
        };
        let (one, two) = (held(0.0), held(8.0));
        assert!(two
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() < 1.5));
        // One oscillator is a still sound; two beat against each other.
        assert!(steadiness(&one) > 0.97, "{}", steadiness(&one));
        assert!(steadiness(&two) < 0.9, "{}", steadiness(&two));
        // As loud as one alone, within 2 dB over the whole note.
        let ratio = rms(&two[48_000..]) / rms(&one[48_000..]);
        assert!((0.8..1.26).contains(&ratio), "{ratio}");
        // The lead has a body unless a piece takes it away; the sequence
        // and the bass are one oscillator, as they were.
        let defaults = Sounds::default();
        assert!(defaults.lead.detune > 0.0);
        assert_eq!((defaults.sequence.detune, defaults.bass.detune), (0.0, 0.0));
        // Changed while it plays, the spread follows.
        let mut lead = Mono::new(defaults.lead, rate);
        lead.set_patch(Patch {
            detune: 0.0,
            ..defaults.lead
        });
        assert_eq!(lead.spread, 1.0);
    }

    #[test]
    fn a_high_note_is_leant_back_and_does_not_flutter() {
        let rate = 48_000.0;
        let lead = Patch {
            vibrato: 0.0,
            vibrato_rate: 5.2,
            vibrato_delay: 0.5,
            swell: 0.0,
            decay: 0.3,
            sustain: 1.0,
            pump: 0.0,
            // Wide open, so that the filter says nothing of the pitch.
            cutoff: 12_000.0,
            opening: 0.0,
            ..Sounds::default().lead
        };
        // How far a note has risen a hundredth of a second in, against
        // where it settles: a high note comes in rounder than a low one.
        let risen = |note: i32| {
            let mut synth = Mono::new(lead, rate);
            synth.play(note, 0.6, 4.0, 0.0, false);
            for _ in 0..480 {
                synth.tick(1.0);
            }
            synth.level / 0.6
        };
        assert!((risen(57) - risen(69)).abs() < 1e-6);
        assert!(risen(81) < 0.8 * risen(69), "{} {}", risen(81), risen(69));
        // Two seconds of a held note, once it has settled.
        let held = |patch: Patch, note: i32| -> Vec<f32> {
            let mut synth = Mono::new(patch, rate);
            synth.play(note, 0.6, 4.0, 0.0, false);
            (0..144_000).map(|_| synth.tick(1.0)).skip(48_000).collect()
        };
        let rms = |samples: &[f32]| {
            (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
        };
        let decibels = |ratio: f32| 20.0 * ratio.log10();
        // Up to the A above middle C nothing is touched; an octave above
        // it a note is 3 dB down, two octaves above, 6.
        let (low, middle) = (rms(&held(lead, 57)), rms(&held(lead, 69)));
        assert!(
            decibels(middle / low).abs() < 1.0,
            "{}",
            decibels(middle / low)
        );
        let above = decibels(rms(&held(lead, 81)) / middle);
        assert!((-4.0..-2.0).contains(&above), "{above}");
        let top = decibels(rms(&held(lead, 93)) / middle);
        assert!((-7.5..-4.5).contains(&top), "{top}");

        // How many times a second the two oscillators beat: the swells of
        // the loudness, counted over the two seconds.
        let beats = |note: i32| {
            let samples = held(lead, note);
            let levels: Vec<f32> = samples.chunks(480).map(rms).collect();
            let mean = levels.iter().sum::<f32>() / levels.len() as f32;
            let rises = levels
                .windows(2)
                .filter(|pair| pair[0] < mean && pair[1] >= mean)
                .count();
            rises as f32 / 2.0
        };
        // Two a second on the A, and no faster two octaves up, where a
        // detune left in cents would beat eight times a second.
        let (middle, top) = (beats(69), beats(93));
        assert!((1.0..=3.0).contains(&middle), "{middle}");
        assert!(top <= middle + 1.0, "{top} against {middle}");
    }

    #[test]
    fn a_held_note_swells_and_wavers_as_its_patch_says() {
        let rate = 48_000.0;
        // The loudest sample of each tenth of a note of four seconds.
        let tenths = |patch: Patch, seconds: f64| {
            let mut synth = Mono::new(patch, rate);
            synth.play(69, 0.6, seconds, 0.0, false);
            let tenth = (seconds * f64::from(rate) / 10.0) as usize;
            (0..10)
                .map(|_| (0..tenth).fold(0.0f32, |peak, _| peak.max(synth.tick(1.0).abs())))
                .collect::<Vec<f32>>()
        };
        // A sound that neither closes nor wavers, so that only the swell
        // moves it.
        let level = Patch {
            opening: 0.0,
            vibrato: 0.0,
            ..Sounds::default().lead
        };
        let swelled = Patch {
            swell: 1.0,
            ..level
        };
        let flat = tenths(level, 4.0);
        let grown = tenths(swelled, 4.0);
        // It starts well under the note held level, is fullest past its
        // middle, and has come back down by its end. Fullest, its level
        // is the note's own; its peaks stand a little higher only
        // because it is brighter there.
        assert!(grown[1] < 0.75 * flat[1], "{grown:?} against {flat:?}");
        let fullest = (0..10)
            .max_by(|a, b| grown[*a].total_cmp(&grown[*b]))
            .unwrap();
        assert!((5..=7).contains(&fullest), "{grown:?}");
        assert!(
            grown[fullest] <= 1.1 * flat[fullest],
            "{grown:?} against {flat:?}"
        );
        assert!(grown[9] < 0.8 * grown[fullest], "{grown:?}");
        // A short note takes next to none of it.
        let short = tenths(level, 0.25);
        let short_swelled = tenths(swelled, 0.25);
        assert!(
            short_swelled[5] > 0.9 * short[5],
            "{short_swelled:?} against {short:?}"
        );
        // The waver: with a delay of two seconds it is half in after one,
        // and the rate is the patch's.
        let late = Patch {
            vibrato: 0.01,
            vibrato_delay: 2.0,
            vibrato_rate: 4.0,
            ..level
        };
        let mut synth = Mono::new(late, rate);
        synth.play(69, 0.6, 4.0, 0.0, false);
        for _ in 0..48_000 {
            synth.tick(1.0);
        }
        // Four turns in a second: back where it started.
        assert!(synth.waver < 0.01 || synth.waver > 0.99, "{}", synth.waver);
        assert_eq!(synth.age, 48_000);
    }

    #[test]
    fn a_drive_that_folds_is_brighter_and_a_fuzz_is_another_sound() {
        let rate = 48_000.0;
        // Half a second of a low note, driven all the way, and how much
        // of it is above 4 kHz, roughly, against the whole.
        let driven = |bite: Bite| -> Vec<f32> {
            let patch = Patch {
                bite,
                drive: 1.0,
                vibrato: 0.0,
                ..Sounds::default().lead
            };
            let mut synth = Mono::new(patch, rate);
            synth.play(45, 0.6, 1.0, 0.0, false);
            (0..24_000).map(|_| synth.tick(1.0)).collect()
        };
        let loudness =
            |sound: &[f32]| (sound.iter().map(|v| v * v).sum::<f32>() / sound.len() as f32).sqrt();
        let top = |sound: &[f32]| {
            let ease = 1.0 - (-TAU * 4000.0 / rate).exp();
            let mut low = 0.0f32;
            let high: Vec<f32> = sound
                .iter()
                .map(|value| {
                    low += (value - low) * ease;
                    value - low
                })
                .collect();
            loudness(&high) / loudness(sound)
        };
        let (soft, fuzz, fold) = (driven(Bite::Soft), driven(Bite::Fuzz), driven(Bite::Fold));
        assert!(
            top(&fold) > 1.5 * top(&soft),
            "{} {}",
            top(&fold),
            top(&soft)
        );
        // The three stand about as loud as one another.
        for other in [&fuzz, &fold] {
            let against = loudness(other) / loudness(&soft);
            assert!((0.6..1.6).contains(&against), "{against}");
        }
        assert_ne!(soft, fuzz);
        // A sound that is not driven is the same whatever the drive
        // would have done to it.
        let clean = |bite: Bite| -> Vec<f32> {
            let patch = Patch {
                bite,
                ..Sounds::default().lead
            };
            let mut synth = Mono::new(patch, rate);
            synth.play(45, 0.6, 1.0, 0.0, false);
            (0..4800).map(|_| synth.tick(1.0)).collect()
        };
        assert_eq!(clean(Bite::Soft), clean(Bite::Fuzz));
        assert_eq!(clean(Bite::Soft), clean(Bite::Fold));
    }

    #[test]
    fn a_note_held_under_its_level_falls_to_there_and_no_further() {
        let rate = 48_000.0;
        // The peak of each twentieth of a second of one note, held for a
        // second.
        let twentieths = |patch: Patch| -> Vec<f32> {
            let mut synth = Mono::new(patch, rate);
            synth.play(57, 0.6, 1.0, 0.0, false);
            (0..20)
                .map(|_| (0..2400).fold(0.0f32, |peak, _| peak.max(synth.tick(1.0).abs())))
                .collect()
        };
        // A sound that neither closes nor wavers, so that only its level
        // moves it.
        let level = Patch {
            opening: 0.0,
            vibrato: 0.0,
            attack: 0.002,
            ..Sounds::default().lead
        };
        let held = twentieths(level);
        // The time to fall says nothing while the note is held at all of
        // its level: it is the same note, to the bit.
        let same = twentieths(Patch {
            decay: 0.01,
            ..level
        });
        assert_eq!(held, same);
        // Held at a quarter, it is struck nearly as hard, is most of the
        // way down after a tenth of a second, and stays at a quarter.
        let struck = twentieths(Patch {
            decay: 0.05,
            sustain: 0.25,
            ..level
        });
        assert!(struck[0] > 0.8 * held[0], "{struck:?} against {held:?}");
        assert!(struck[2] < 0.4 * held[2], "{struck:?} against {held:?}");
        for at in 10..20 {
            let share = struck[at] / held[at];
            assert!((0.2..0.3).contains(&share), "{share} at {at}");
        }
        // Held at nothing, it has died away under the hand.
        let gone = twentieths(Patch {
            decay: 0.05,
            sustain: 0.0,
            ..level
        });
        assert!(gone[10] < 0.01 * held[10], "{gone:?}");
    }

    #[test]
    fn a_note_slid_into_does_not_strike_its_filter_open_again() {
        let rate = 48_000.0;
        // How open the filter is just after a second note arrives, half a
        // second into the first.
        let open_after = |patch: Patch, slide: bool| {
            let mut synth = Mono::new(patch, rate);
            synth.play(69, 0.6, 2.0, 0.0, false);
            for _ in 0..24_000 {
                synth.tick(1.0);
            }
            let before = synth.open;
            synth.play(81, 0.6, 2.0, 0.0, slide);
            for _ in 0..48 {
                synth.tick(1.0);
            }
            (before, synth.open)
        };
        let lead = Sounds::default().lead;
        // By then the filter is well on its way to closing on the first
        // note.
        let (before, struck) = open_after(lead, false);
        assert!(before < 0.6, "{before}");
        // A note of its own strikes it open again.
        assert!(struck > 0.9, "{struck}");
        // A note slid into carries on from where the filter was: within a
        // millisecond it has barely moved. This is what keeps a slide
        // from sounding like a quack.
        let (before, carried) = open_after(lead, true);
        assert!((carried - before).abs() < 0.02, "{carried} after {before}");
        // But it is not left to close: after a long note the filter has
        // all but shut, and a note slid into from there is brought back
        // up, slowly, to stand with the others.
        let slid_from_a_long_note = |slide: bool, milliseconds: usize| {
            let mut synth = Mono::new(lead, rate);
            synth.play(69, 0.6, 4.0, 0.0, false);
            for _ in 0..96_000 {
                synth.tick(1.0);
            }
            let before = synth.open;
            synth.play(81, 0.6, 4.0, 0.0, slide);
            let mut steepest = 0.0f32;
            for _ in 0..milliseconds * 48 {
                let was = synth.open;
                synth.tick(1.0);
                steepest = steepest.max(synth.open - was);
            }
            (before, synth.open, steepest)
        };
        let (before, after, steepest) = slid_from_a_long_note(true, 400);
        assert!(before < 0.1, "{before}");
        assert!(after > 0.25 && after < SLID_OPEN, "{after}");
        // It never jumps: a struck note opens its filter in one frame,
        // this one by a ten-thousandth of the way at a time.
        assert!(steepest < 0.001, "{steepest}");
        assert!(slid_from_a_long_note(false, 1).2 > 0.9);
        // With nothing sounding, a slide is a note like any other.
        let mut alone = Mono::new(lead, rate);
        alone.play(81, 0.6, 1.0, 0.0, true);
        alone.tick(1.0);
        assert!(alone.open > 0.9);
        // A synthesiser set not to glide strikes every note: the sequence
        // keeps its pluck even on a note marked as slid.
        let sequence = Sounds::default().sequence;
        assert_eq!(sequence.glide, 0.0);
        assert!(open_after(sequence, true).1 > 0.9);
    }

    #[test]
    fn a_level_of_zero_silences_its_machine_and_a_change_glides() {
        let note = Event::Note {
            layer: Layer::Lead,
            note: 74,
            velocity: 0.6,
            seconds: 4.0,
            late: 0.0,
            slide: false,
            pedal: 0.0,
        };
        let mut muted = Sounds::default();
        muted.lead.level = 0.0;
        let mut machines = Machines::new(Rng::new(1), RATE, &muted);
        machines.play(&note);
        assert!(loudest(&mut machines, 1.0) < 1e-6);

        // Turned up while the note is held, it comes in without a jump:
        // no frame differs from the one before by more than a soft note
        // moves in one frame.
        machines.set_sounds(&Sounds::default());
        let (mut before, mut jump, mut peak) = (0.0f32, 0.0f32, 0.0f32);
        for frame in 0..(1.0 * RATE) as usize {
            if frame % 32 == 0 {
                machines.control(32.0 / RATE, 0.5);
            }
            let out = machines.tick().direct.0;
            jump = jump.max((out - before).abs());
            peak = peak.max(out.abs());
            before = out;
        }
        assert!(peak > 0.05, "the lead never came in: {peak}");
        // The left side has nearly twice the lead it had when the lead
        // leaned right, and moves that much more from frame to frame.
        assert!(jump < 0.1, "the lead jumped in by {jump}");
    }
}
