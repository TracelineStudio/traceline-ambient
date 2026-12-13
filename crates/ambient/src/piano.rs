//! The measured piano: a grand piano played from a table of its partials.
//!
//! A struck string is heard as partials that die away, each at its own
//! pace. A table says, key by key, where each partial sits, how loud it
//! starts and how it falls: as one tone, or as two that sit a fraction of
//! a hertz apart, one falling fast and one lingering, which is how a note
//! of a piano falls and why it slowly beats. Over them comes the hammer's
//! blow: a short noise, mostly low. The table tells it band by band for
//! the whole keyboard, and may tell a key's own beside that: the hammer,
//! the key and the wood under one string do not sit on a line.
//!
//! `tools/piano-model` measures a recorded piano and writes such a table.
//! The engine ships one, in `assets/piano`, which is its own piano: the
//! instrument a piece names `piano`, and what stands in for a sampled
//! piano where no bank has one. Another table may be handed to the engine
//! in a bank ([`crate::SoundBank::measured_piano`]): a part that asks for
//! a sampled piano is then played from that one.
//!
//! The piano has two sides, as the recording it was measured on has. A
//! microphone does not change how a string rings: the right side is the
//! same tones, each as much louder there and as far ahead in its swing
//! as the table says, and those places are far from the same from one
//! tone to the next, which is what the breadth of a recorded piano is
//! made of. A table that says nothing of them is a piano in the middle.
//!
//! The laws of a table are told up to a firm blow, the firmest a bank
//! keeps. A table may say what a harder one adds beside them: how much
//! louder each partial and each band of the blow is for a step of
//! strength above it, the high partials far more than the first, which
//! is a brighter note and not only a louder one. A table that says
//! nothing of it plays that firm blow made louder, which is what the
//! bank does with its own.

use crate::dsp::{Filter, Noise};
use crate::rng::Rng;
use std::f64::consts::TAU;
use std::sync::{Arc, OnceLock};

/// The table the engine ships: see the README beside it for what it was
/// measured on and the credit that goes with it.
pub(crate) const SHIPPED: &str = include_str!("../assets/piano/piano.txt");

/// The engine's own piano, read once, the first time a piece asks for
/// it: never while rendering, since a player is made before it plays. A
/// test says the table is read; were it not, there would be no piano
/// and whoever asked for one would fall back on something else.
pub(crate) fn shipped() -> Option<Arc<Table>> {
    static READ: OnceLock<Option<Arc<Table>>> = OnceLock::new();
    READ.get_or_init(|| Table::read(SHIPPED).ok().map(Arc::new))
        .clone()
}

/// The first line of a table this engine reads.
const HEADING: &str = "measured-piano 1";

/// The lowest key of a piano, and how many it has.
const LOWEST: i32 = 21;
const KEYS: usize = 88;

/// The most partials a key may hold, and the most bands the blow may.
const PARTIALS: usize = 96;
const BANDS: usize = 12;

/// The strength the table tells its tones at, and a step of strength: the
/// level of a partial, and the blow's, bend with the steps away from it.
const MEDIUM: f32 = 48.0;
const STEP: f32 = 24.0;

/// The softest and the firmest blow that were measured.
const SOFTEST: f32 = 13.0;
const FIRMEST: f32 = 76.0;

/// A partial under this level, in decibels, is not played.
const UNHEARD: f32 = -100.0;

/// The slowest a tone may fall, in decibels a second.
const SLOWEST: f32 = 0.05;

/// Where a tone sits between the two sides: how much louder it is on the
/// right than on the left, in decibels, and by what share of a turn it is
/// ahead there. A tone told with neither is the same on both.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    right: f32,
    ahead: f32,
}

/// One tone of a partial that lingers after the first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Linger {
    /// How far under the partial it starts, in decibels.
    under: f32,
    /// How fast it falls, in decibels a second.
    pace: f32,
    /// How many hertz from the first tone it sits.
    apart: f32,
    /// Whether it starts a quarter turn after the first (`1`) or before.
    turn: f32,
    place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Partial {
    hertz: f32,
    /// Its level at the medium strength, in decibels, and how that rises
    /// and bends with the steps of strength.
    level: f32,
    rise: f32,
    bend: f32,
    /// How fast it falls, in decibels a second.
    pace: f32,
    /// How much louder a step of strength above the firmest blow makes
    /// it, in decibels: `0` in a table that tells nothing above it.
    harder: f32,
    /// Where its first tone sits between the two sides.
    place: Place,
    linger: Option<Linger>,
}

/// One band of the hammer's blow.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    from: f32,
    to: f32,
    /// Its level at middle C and the medium strength, in decibels; what
    /// an octave up adds, a step of strength, and that step's bend.
    level: f32,
    octave: f32,
    strength: f32,
    bend: f32,
    /// How fast it falls, in decibels a second.
    falls: f32,
    /// How much louder it is on the right, in decibels, and how much of
    /// it the two sides share: `1` is the same noise on both.
    right: f32,
    shared: f32,
    /// How much louder a step of strength above the firmest blow makes
    /// it, in decibels: `0` in a table that tells nothing above it.
    harder: f32,
}

/// What a key keeps of a band of the blow to itself: how much louder it
/// is there than the band says for the whole keyboard, in decibels, and
/// how fast it falls, in decibels a second.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Own {
    louder: f32,
    falls: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Key {
    /// How fast a note let go falls, in decibels a second.
    let_go: f32,
    partials: Vec<Partial>,
    /// Its own blow, band by band as the table's blow has them: a band
    /// it says nothing of is the keyboard's.
    own: [Option<Own>; BANDS],
}

/// A piano written down as a table: what `tools/piano-model` measures.
#[derive(Debug, PartialEq)]
pub(crate) struct Table {
    /// By how many decibels a second every tone falls faster for a step
    /// of strength.
    firmer: f32,
    blow: Vec<Band>,
    /// The 88 keys, from the lowest.
    keys: Vec<Key>,
}

impl Table {
    /// Reads a table from its text. An error names the line, says what is
    /// wrong with it and what was expected there.
    pub(crate) fn read(text: &str) -> Result<Self, String> {
        let mut lines = text
            .lines()
            .enumerate()
            .map(|(index, line)| (index + 1, line.trim()))
            .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'));
        match lines.next() {
            Some((_, HEADING)) => {}
            Some((number, line)) => {
                return Err(format!(
                    "line {number}: « {line} » is not a table of a measured piano this engine reads: it begins with « {HEADING} »"
                ));
            }
            None => {
                return Err(format!(
                    "an empty file is not a table of a measured piano: it begins with « {HEADING} »"
                ));
            }
        }
        let mut table = Self {
            firmer: 0.0,
            blow: Vec::new(),
            keys: vec![Key::default(); KEYS],
        };
        // The key the partials being read belong to.
        let mut key: Option<usize> = None;
        let mut seen = [false; KEYS];
        for (number, line) in lines {
            let mut words = line.split_whitespace();
            let first = words.next().unwrap_or_default();
            let numbers = |words: std::str::SplitWhitespace| -> Result<Vec<f32>, String> {
                words
                    .map(|word| {
                        word.parse::<f32>()
                            .ok()
                            .filter(|value| value.is_finite())
                            .ok_or_else(|| format!("line {number}: « {word} » is not a number"))
                    })
                    .collect()
            };
            match first {
                "firmer" => {
                    let values = numbers(words)?;
                    let [firmer] = values[..] else {
                        return Err(format!(
                            "line {number}: « firmer » is followed by one number, the decibels a second a step of strength adds"
                        ));
                    };
                    table.firmer = firmer;
                }
                "blow" => {
                    let values = numbers(words)?;
                    // A blow that says nothing of its two sides is the
                    // same on both.
                    let (band, right, shared) = match values[..] {
                        [from, to, level, octave, strength, bend, falls] => {
                            ((from, to, level, octave, strength, bend, falls), 0.0, 1.0)
                        }
                        [from, to, level, octave, strength, bend, falls, right, shared] => (
                            (from, to, level, octave, strength, bend, falls),
                            right,
                            shared,
                        ),
                        _ => {
                            return Err(format!(
                                "line {number}: « blow » is followed by seven numbers: from and to in hertz, its level, what an octave and a step of strength add, the bend, and how fast it falls; and by two more for its two sides, how much louder on the right and how much of it they share"
                            ));
                        }
                    };
                    let (from, to, level, octave, strength, bend, falls) = band;
                    if !(0.0..=1.0).contains(&shared) {
                        return Err(format!(
                            "line {number}: the two sides of a blow share from nothing of it to all of it: write that from 0 to 1"
                        ));
                    }
                    if from <= 0.0 || to <= from || falls <= 0.0 {
                        return Err(format!(
                            "line {number}: a band of the blow goes from a frequency up to a higher one, and falls: write them in hertz and in decibels a second, above zero"
                        ));
                    }
                    if table.blow.len() == BANDS {
                        return Err(format!(
                            "line {number}: the blow has more than {BANDS} bands, which is the most this engine plays"
                        ));
                    }
                    table.blow.push(Band {
                        from,
                        to,
                        level,
                        octave,
                        strength,
                        bend,
                        falls,
                        right,
                        shared,
                        harder: 0.0,
                    });
                }
                "harder" => {
                    let values = numbers(words)?;
                    let [from, harder] = values[..] else {
                        return Err(format!(
                            "line {number}: « harder » is followed by two numbers: where a band of the blow starts in hertz, and how many decibels a step of strength above the firmest blow adds to it"
                        ));
                    };
                    let Some(band) = table
                        .blow
                        .iter_mut()
                        .find(|band| (band.from - from).abs() < 0.5)
                    else {
                        return Err(format!(
                            "line {number}: no band of the blow starts at {from} Hz: « harder » names a band by where it starts, as a « blow » line above it does"
                        ));
                    };
                    band.harder = harder;
                }
                "key" => {
                    let values = numbers(words)?;
                    let [which, let_go] = values[..] else {
                        return Err(format!(
                            "line {number}: « key » is followed by its number and by how fast a note let go falls, in decibels a second"
                        ));
                    };
                    let highest = LOWEST + KEYS as i32 - 1;
                    let index = which as i32 - LOWEST;
                    if which.fract() != 0.0 || !(0..KEYS as i32).contains(&index) {
                        return Err(format!(
                            "line {number}: a piano has the keys {LOWEST} to {highest}, 60 being middle C: « {which} » is not one of them"
                        ));
                    }
                    if let_go <= 0.0 {
                        return Err(format!(
                            "line {number}: a note let go falls: write how fast in decibels a second, above zero"
                        ));
                    }
                    let index = index as usize;
                    if seen[index] {
                        return Err(format!("line {number}: the key {which} is told twice"));
                    }
                    seen[index] = true;
                    table.keys[index].let_go = let_go;
                    key = Some(index);
                }
                "own" => {
                    let values = numbers(words)?;
                    let [from, louder, falls] = values[..] else {
                        return Err(format!(
                            "line {number}: « own » is followed by three numbers: where a band of the blow starts in hertz, how much louder this key is there in decibels, and how fast it falls in decibels a second"
                        ));
                    };
                    let Some(key) = key else {
                        return Err(format!(
                            "line {number}: « own » tells the blow of one key: write « key », its number and how fast it is let go before it"
                        ));
                    };
                    let Some(band) = table
                        .blow
                        .iter()
                        .position(|band| (band.from - from).abs() < 0.5)
                    else {
                        return Err(format!(
                            "line {number}: no band of the blow starts at {from} Hz: « own » names a band by where it starts, as a « blow » line above the keys does"
                        ));
                    };
                    if falls <= 0.0 {
                        return Err(format!(
                            "line {number}: a key's own blow falls: write how fast in decibels a second, above zero"
                        ));
                    }
                    if table.keys[key].own[band].is_some() {
                        return Err(format!(
                            "line {number}: this key's own blow from {from} Hz is told twice"
                        ));
                    }
                    table.keys[key].own[band] = Some(Own { louder, falls });
                }
                _ => {
                    let mut values = numbers(line.split_whitespace())?;
                    let Some(key) = key else {
                        return Err(format!(
                            "line {number}: a partial belongs to a key: write « key », its number and how fast it is let go before its partials"
                        ));
                    };
                    // A partial is told in an odd count of numbers. One
                    // more, at the end, is how much louder a step of
                    // strength above the firmest blow makes it.
                    let harder = match values.len() {
                        6 | 8 | 10 | 14 => values.pop().unwrap_or(0.0),
                        _ => 0.0,
                    };
                    // Five numbers or nine tell a partial in the middle;
                    // seven or thirteen give each of its tones a place
                    // between the two sides.
                    let (partial, place, linger) = match values[..] {
                        [hertz, level, rise, bend, pace] => {
                            ((hertz, level, rise, bend, pace), Place::default(), None)
                        }
                        [hertz, level, rise, bend, pace, right, ahead] => (
                            (hertz, level, rise, bend, pace),
                            Place { right, ahead },
                            None,
                        ),
                        [hertz, level, rise, bend, pace, under, slow, apart, turn] => (
                            (hertz, level, rise, bend, pace),
                            Place::default(),
                            Some(Linger {
                                under,
                                pace: slow,
                                apart,
                                turn,
                                place: Place::default(),
                            }),
                        ),
                        [hertz, level, rise, bend, pace, right, ahead, under, slow, apart, turn, slow_right, slow_ahead] => {
                            (
                                (hertz, level, rise, bend, pace),
                                Place { right, ahead },
                                Some(Linger {
                                    under,
                                    pace: slow,
                                    apart,
                                    turn,
                                    place: Place {
                                        right: slow_right,
                                        ahead: slow_ahead,
                                    },
                                }),
                            )
                        }
                        _ => {
                            return Err(format!(
                                "line {number}: a partial is five numbers, or nine where a second tone lingers, and seven or thirteen with the place of each tone between the two sides, and one more for what a blow harder than the firmest adds; this line has {}",
                                values.len()
                            ));
                        }
                    };
                    let (hertz, level, rise, bend, pace) = partial;
                    if hertz <= 0.0 || pace <= 0.0 {
                        return Err(format!(
                            "line {number}: a partial sits at a frequency and falls: write its hertz and its decibels a second above zero"
                        ));
                    }
                    if let Some(linger) = linger {
                        if linger.under < 0.0 || linger.pace <= 0.0 || linger.turn.abs() != 1.0 {
                            return Err(format!(
                                "line {number}: a tone that lingers starts under the partial, falls, and starts a quarter turn after the first tone (1) or before it (-1)"
                            ));
                        }
                    }
                    if table.keys[key].partials.len() == PARTIALS {
                        return Err(format!(
                            "line {number}: this key has more than {PARTIALS} partials, which is the most this engine plays"
                        ));
                    }
                    table.keys[key].partials.push(Partial {
                        hertz,
                        level,
                        rise,
                        bend,
                        pace,
                        harder,
                        place,
                        linger,
                    });
                }
            }
        }
        if !seen.iter().any(|seen| *seen) {
            return Err(
                "this table of a measured piano tells no key: nothing could be played from it"
                    .into(),
            );
        }
        Ok(table)
    }
}

/// Frames rendered at a time: the engine's control block, so that the
/// sound does not depend on how the engine's caller cuts its buffers.
const BLOCK: usize = 32;

/// How many notes of a part may sound at once.
const NOTES: usize = 24;

/// The most tones a note is made of: two a partial.
const TONES: usize = 2 * PARTIALS;

/// How loud the measured piano is, so that it takes the place of the
/// bank's piano at the level the bank's has. Set by measurement, on the
/// four pieces written for a piano among the sketches: each is as loud
/// played from the table as from the bank the table was measured on,
/// within half a decibel. Note for note the bank is 0.7 dB louder still.
/// And `sketches/piano.txt`, whose long low notes the table holds
/// longer than the bank does, is then 2 dB louder from the table: this
/// level was first set on that piece alone, 2 dB lower.
const LEVEL: f32 = 1.23;

/// Seconds over which a note's tones come in, and its blow: a string
/// does not start from nothing in no time.
const TONES_IN: f64 = 0.002;
const BLOW_IN: f64 = 0.003;

/// How long the blow's noise is, in seconds: every band of it is far
/// gone by then.
const BLOW_SECONDS: f64 = 1.5;

/// A tone under this is taken away: it is far under anything heard, and
/// numbers this small are slow to work with.
const TONE_GONE: f64 = 1e-7;

/// A note let go is over once it is this far down.
const NOTE_GONE: f32 = 1e-5;

/// The seed of the stream the blow's noise is drawn from.
const GRAIN: u64 = 0x5EED_0F4A_3AA0;

/// The two sections of a filter that passes everything up to its
/// frequency flat and falls by 24 dB an octave above: their resonances.
const STEEP: [f32; 2] = [0.541_196_1, 1.306_563];

/// A decibel, as the natural logarithm counts.
const NEPER: f64 = std::f64::consts::LN_10 / 20.0;

/// One note: its tones, each a point turning and closing in on the
/// centre, and its blow.
struct Note {
    re: [f64; TONES],
    im: [f64; TONES],
    /// What a frame turns each tone by, and shrinks it by.
    cos: [f64; TONES],
    sin: [f64; TONES],
    /// What each tone is on the right: so much of where its point is
    /// across, and so much of where it is up or down.
    across: [f64; TONES],
    up: [f64; TONES],
    tones: usize,
    /// Each band of the blow: how loud it is now, on the left and on the
    /// right, and what a frame leaves of it.
    band: [f32; BANDS],
    band_right: [f32; BANDS],
    fall: [f32; BANDS],
    /// Where in the noise the blow is, and how many frames of it are left.
    grain: usize,
    blow_left: usize,
    /// Frames since the strike.
    age: usize,
    /// Frames before the note is let go.
    held: i64,
    /// What a frame leaves of the note once it is let go, and what
    /// remains of it so far.
    let_go: f32,
    remains: f32,
    live: bool,
}

impl Note {
    fn silent() -> Self {
        Self {
            re: [0.0; TONES],
            im: [0.0; TONES],
            cos: [0.0; TONES],
            sin: [0.0; TONES],
            across: [1.0; TONES],
            up: [0.0; TONES],
            tones: 0,
            band: [0.0; BANDS],
            band_right: [0.0; BANDS],
            fall: [0.0; BANDS],
            grain: 0,
            blow_left: 0,
            age: 0,
            held: 0,
            let_go: 0.0,
            remains: 0.0,
            live: false,
        }
    }

    /// Adds the next block of the note to `out`, its left side and its
    /// right. `mix` says, for each band of the blow, how much of the
    /// right's noise is the left's and how much is another.
    fn render(
        &mut self,
        out: &mut [[f32; BLOCK]; 2],
        noise: &Grain,
        mix: &[(f32, f32); BANDS],
        tones_in: usize,
        blow_in: usize,
    ) {
        let count = self.tones;
        let mut tones = [(0.0f64, 0.0f64); BLOCK];
        for sum in &mut tones {
            let points = self.re[..count].iter().zip(&self.im[..count]);
            let sides = self.across[..count].iter().zip(&self.up[..count]);
            *sum = (
                self.re[..count].iter().sum(),
                points
                    .zip(sides)
                    .map(|((re, im), (across, up))| across * re + up * im)
                    .sum(),
            );
            let turning = self.re[..count]
                .iter_mut()
                .zip(&mut self.im[..count])
                .zip(self.cos[..count].iter().zip(&self.sin[..count]));
            for ((re, im), (cos, sin)) in turning {
                let turned = *re * cos - *im * sin;
                *im = *re * sin + *im * cos;
                *re = turned;
            }
        }
        let [left, right] = out;
        for ((left, right), sum) in left.iter_mut().zip(right).zip(tones) {
            let mut value = (sum.0 as f32, sum.1 as f32);
            if self.age < tones_in {
                let coming = come_in(self.age, tones_in);
                value = (coming * value.0, coming * value.1);
            }
            if self.blow_left > 0 {
                // The right's other noise is the same noise, half its
                // length further on.
                let other = (self.grain + noise.frames / 2) % noise.frames;
                let mut blow = (0.0, 0.0);
                let bands = self.band.iter_mut().zip(&mut self.band_right);
                for (band, ((level, level_right), fall)) in bands.zip(self.fall).enumerate() {
                    let here = noise.at(band, self.grain);
                    let (shared, rest) = mix[band];
                    blow.0 += *level * here;
                    blow.1 += *level_right * (shared * here + rest * noise.at(band, other));
                    *level *= fall;
                    *level_right *= fall;
                }
                if self.age < blow_in {
                    let coming = come_in(self.age, blow_in);
                    blow = (coming * blow.0, coming * blow.1);
                }
                value = (value.0 + blow.0, value.1 + blow.1);
                self.grain = (self.grain + 1) % noise.frames;
                self.blow_left -= 1;
            }
            if self.held > 0 {
                self.held -= 1;
            } else {
                self.remains *= self.let_go;
            }
            *left += self.remains * value.0;
            *right += self.remains * value.1;
            self.age += 1;
        }
        // Take away the tones that are gone, the last in the place of each.
        let mut index = 0;
        while index < self.tones {
            if self.re[index].abs() + self.im[index].abs() < TONE_GONE {
                self.tones -= 1;
                let last = self.tones;
                self.re[index] = self.re[last];
                self.im[index] = self.im[last];
                self.cos[index] = self.cos[last];
                self.sin[index] = self.sin[last];
                self.across[index] = self.across[last];
                self.up[index] = self.up[last];
            } else {
                index += 1;
            }
        }
        if self.remains < NOTE_GONE || (self.tones == 0 && self.blow_left == 0) {
            self.live = false;
        }
    }
}

/// How much of a sound that comes in over `over` frames is there at
/// `age`: half a cosine, from nothing to all of it.
fn come_in(age: usize, over: usize) -> f32 {
    0.5 - 0.5 * (std::f32::consts::PI * age as f32 / over as f32).cos()
}

/// The noise the blows are made of: the same noise heard through each
/// band of the blow, each as loud as the others.
struct Grain {
    /// Band after band, `frames` of each.
    noise: Vec<f32>,
    frames: usize,
}

impl Grain {
    fn new(bands: &[Band], sample_rate: f64) -> Self {
        let rate = sample_rate as f32;
        let frames = ((BLOW_SECONDS * sample_rate) as usize).max(1);
        // The filters ring before they settle: that much is thrown away.
        let settle = (0.25 * sample_rate) as usize;
        let mut noise = Vec::with_capacity(bands.len() * frames);
        for band in bands {
            let start = noise.len();
            // A band the sample rate cannot hold is silent.
            if band.from >= 0.45 * rate {
                noise.resize(start + frames, 0.0);
                continue;
            }
            let mut white = Noise::new(&mut Rng::new(GRAIN));
            let mut above = STEEP.map(|q| Filter::new(band.from, q, rate));
            let mut below = STEEP.map(|q| Filter::new(band.to, q, rate));
            for frame in 0..settle + frames {
                let mut value = white.white();
                for filter in &mut above {
                    value = filter.tick(value).high;
                }
                for filter in &mut below {
                    value = filter.tick(value).low;
                }
                if frame >= settle {
                    noise.push(value);
                }
            }
            // Each band as loud as the others: the table says how loud
            // each is in a note.
            let power = noise[start..]
                .iter()
                .map(|v| f64::from(*v).powi(2))
                .sum::<f64>()
                / frames as f64;
            let even = if power > 0.0 {
                (1.0 / power.sqrt()) as f32
            } else {
                0.0
            };
            for value in &mut noise[start..] {
                *value *= even;
            }
        }
        Self { noise, frames }
    }

    fn at(&self, band: usize, frame: usize) -> f32 {
        self.noise
            .get(band * self.frames + frame)
            .copied()
            .unwrap_or(0.0)
    }
}

/// How hard a key is struck for a velocity, as the table counts it, and
/// how loud the note then is over what the table says: a SoundFont
/// player makes a note louder as the square of its velocity, and the
/// table was measured on recordings played that way.
fn struck(velocity: f32) -> (f32, f32) {
    let reach = (velocity.clamp(SOFTEST, FIRMEST) - MEDIUM) / STEP;
    (reach, (velocity / 127.0).powi(2))
}

/// How many steps of strength above the firmest blow a key is struck:
/// none up to it. What the table says a harder blow adds is counted in
/// these, and a table that says nothing of it adds nothing.
fn over(velocity: f32) -> f32 {
    (velocity.min(127.0) - FIRMEST).max(0.0) / STEP
}

/// The last key that has a damper, 60 being middle C: the strings above
/// it ring whether the pedal is down or not, and the table has them so.
const LAST_DAMPED: i32 = 89;

/// How many partials of a string answer under the pedal, from its first,
/// and the frequency above which none does, in hertz.
const ANSWERING: usize = 8;
const ANSWERS_UP_TO: f32 = 8000.0;

/// A partial that falls faster than this, in decibels a second, does not
/// answer: it would only say again what it is given.
const ANSWERS_UNDER: f32 = 20.0;

/// How loud the strings that answer are. It is not measured: the
/// recording the table is drawn from has no note played with the pedal
/// down. It was chosen by ear among none, this and 10 dB more, on four
/// bars of `sketches/piano-song-pedal.txt` with no reverberation:
/// there the answer is 24 dB under the piano.
const ANSWER: f32 = 0.166;

/// Seconds over which the answer dies as the pedal comes up, or changes.
const DAMPED_IN: f64 = 0.08;

/// A string's answer under this is nothing: numbers this small are slow
/// to work with.
const ANSWER_GONE: f32 = 1e-30;

/// How many of the answering strings are worked out side by side: their
/// number is made a multiple of this, with strings that say nothing.
const ABREAST: usize = 8;

/// The strings that answer while the pedal is down. With the dampers
/// off, every string is free, and the sound of the notes played sets
/// ringing those that have a partial where it has one. Each partial of
/// each damped string is a point that turns at its frequency and closes
/// in on the centre as fast as the table says that partial falls; what
/// the piano sounds pushes it. They are given the piano's sound and not
/// the keys struck, so a string struck answers itself too, which a
/// piano's does not. A piano has one set of strings, whatever the number
/// of lines that play it: the engine keeps one of these for a piece and
/// gives it what all of them sound. There are some five hundred of them
/// for each side, so they are kept in the smaller numbers: a note's own
/// tones are told to the sample, and these are an answer far under it.
pub(crate) struct Answer {
    /// What a frame turns each point by, and shrinks it by.
    cos: Vec<f32>,
    sin: Vec<f32>,
    /// How loud each is once it rings as loud as what pushes it.
    gain: Vec<f32>,
    /// Where each point is, for the left side and for the right.
    re: [Vec<f32>; 2],
    im: [Vec<f32>; 2],
    /// Whether any string of a side holds anything: strings that are
    /// given nothing under the pedal have nothing to work out.
    ringing: [bool; 2],
    /// Frames the pedal stays down for, and those over which the answer
    /// dies as it comes up.
    down: usize,
    damped_in: usize,
    /// Frames since the strings were last looked over for those that
    /// have died away.
    since: usize,
}

impl Answer {
    pub(crate) fn new(table: &Table, sample_rate: f64) -> Self {
        let mut answer = Self {
            cos: Vec::new(),
            sin: Vec::new(),
            gain: Vec::new(),
            re: [Vec::new(), Vec::new()],
            im: [Vec::new(), Vec::new()],
            ringing: [false; 2],
            down: 0,
            damped_in: ((DAMPED_IN * sample_rate) as usize).max(1),
            since: 0,
        };
        let damped = (LAST_DAMPED - LOWEST + 1) as usize;
        for key in table.keys.iter().take(damped) {
            for (index, partial) in key.partials.iter().take(ANSWERING).enumerate() {
                // A free string rings for as long as its partial lingers.
                let pace = partial.linger.map_or(partial.pace, |linger| linger.pace);
                let hertz = f64::from(partial.hertz);
                if partial.hertz >= ANSWERS_UP_TO
                    || hertz >= 0.45 * sample_rate
                    || hertz <= 0.0
                    || pace > ANSWERS_UNDER
                {
                    continue;
                }
                let shrink = (-NEPER * f64::from(pace.max(SLOWEST)) / sample_rate).exp();
                let turn = TAU * hertz / sample_rate;
                answer.cos.push((shrink * turn.cos()) as f32);
                answer.sin.push((shrink * turn.sin()) as f32);
                // A steady tone at the partial's own frequency is answered
                // as loud as it is, and the higher partials of a string
                // answer less than its first.
                answer
                    .gain
                    .push((2.0 * (1.0 - shrink) / (shrink * (index + 1) as f64)) as f32);
            }
        }
        // Filled up with strings that turn nothing and say nothing.
        let count = answer.gain.len().next_multiple_of(ABREAST);
        answer.cos.resize(count, 0.0);
        answer.sin.resize(count, 0.0);
        answer.gain.resize(count, 0.0);
        for side in 0..2 {
            answer.re[side] = vec![0.0; count];
            answer.im[side] = vec![0.0; count];
        }
        answer
    }

    /// The pedal goes down, or is changed, and stays down for `seconds`:
    /// the dampers fall on what was ringing, and for that long the
    /// strings that are not struck answer those that are.
    pub(crate) fn press(&mut self, seconds: f64, sample_rate: f64) {
        self.still();
        self.down = (seconds.max(0.0) * sample_rate) as usize;
    }

    /// What the free strings answer to a frame of the piano, on its two
    /// sides: to be added to it. Nothing while the pedal is up.
    pub(crate) fn tick(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.down == 0 {
            return (0.0, 0.0);
        }
        // The answer dies over the last of the pedal's time.
        let loud = ANSWER * (self.down as f32 / self.damped_in as f32).min(1.0);
        let mut answered = [0.0f32; 2];
        for (side, given) in [left, right].into_iter().enumerate() {
            // Nothing given and nothing ringing: nothing to answer.
            if !self.ringing[side] && given == 0.0 {
                continue;
            }
            self.ringing[side] = true;
            // The strings side by side: none waits for another, so
            // several are worked out at once.
            let mut sums = [0.0f32; ABREAST];
            let (re, _) = self.re[side].as_chunks_mut::<ABREAST>();
            let (im, _) = self.im[side].as_chunks_mut::<ABREAST>();
            let (cos, _) = self.cos.as_chunks::<ABREAST>();
            let (sin, _) = self.sin.as_chunks::<ABREAST>();
            let (gain, _) = self.gain.as_chunks::<ABREAST>();
            let points = re.iter_mut().zip(im);
            let turns = cos.iter().zip(sin).zip(gain);
            for ((re, im), ((cos, sin), gain)) in points.zip(turns) {
                for at in 0..ABREAST {
                    let turned = re[at] * cos[at] - im[at] * sin[at] + given;
                    im[at] = re[at] * sin[at] + im[at] * cos[at];
                    re[at] = turned;
                    sums[at] += gain[at] * im[at];
                }
            }
            answered[side] = loud * sums.iter().sum::<f32>();
        }
        // Now and then, the strings that have died away are put at rest.
        self.since += 1;
        if self.since >= BLOCK {
            self.since = 0;
            for side in 0..2 {
                let mut ringing = false;
                for (re, im) in self.re[side].iter_mut().zip(&mut self.im[side]) {
                    if re.abs() + im.abs() < ANSWER_GONE {
                        (*re, *im) = (0.0, 0.0);
                    } else {
                        ringing = true;
                    }
                }
                self.ringing[side] = ringing;
            }
        }
        self.down -= 1;
        if self.down == 0 {
            self.still();
        }
        (answered[0], answered[1])
    }

    /// The dampers are on every string: none rings.
    fn still(&mut self) {
        for side in 0..2 {
            self.re[side].fill(0.0);
            self.im[side].fill(0.0);
            self.ringing[side] = false;
        }
    }
}

/// One part played on the measured piano.
pub(crate) struct Piano {
    table: Arc<Table>,
    notes: Vec<Note>,
    grain: Grain,
    /// For each band of the blow, how much of the right's noise is the
    /// left's, and how much is another.
    mix: [(f32, f32); BANDS],
    /// The block being read: the left side and the right.
    out: [[f32; BLOCK]; 2],
    at: usize,
    sample_rate: f64,
    tones_in: usize,
    blow_in: usize,
}

impl Piano {
    pub(crate) fn new(table: Arc<Table>, sample_rate: f64) -> Self {
        let grain = Grain::new(&table.blow, sample_rate);
        let mut mix = [(1.0, 0.0); BANDS];
        for (mix, band) in mix.iter_mut().zip(&table.blow) {
            *mix = (
                band.shared,
                (1.0 - band.shared * band.shared).max(0.0).sqrt(),
            );
        }
        Self {
            table,
            notes: (0..NOTES).map(|_| Note::silent()).collect(),
            grain,
            mix,
            out: [[0.0; BLOCK]; 2],
            at: BLOCK,
            sample_rate,
            tones_in: ((TONES_IN * sample_rate) as usize).max(1),
            blow_in: ((BLOW_IN * sample_rate) as usize).max(1),
        }
    }

    /// Strikes a key, held for `hold` seconds. `velocity` is how hard, as
    /// a keyboard counts it: from 1 to 127.
    pub(crate) fn play(&mut self, note: i32, velocity: f32, hold: f64) {
        let key = note.clamp(LOWEST, LOWEST + KEYS as i32 - 1);
        let told = &self.table.keys[(key - LOWEST) as usize];
        // A free place, or that of the note with the least left to live.
        let Some(place) =
            self.notes
                .iter_mut()
                .min_by_key(|note| if note.live { note.held } else { i64::MIN })
        else {
            return;
        };
        let (reach, louder) = struck(velocity);
        let over = over(velocity);
        let rate = self.sample_rate;
        let faster = self.table.firmer * reach;
        let mut tones = 0;
        for partial in &told.partials {
            let level = partial.level
                + partial.rise * reach
                + partial.bend * reach * reach
                + partial.harder * over;
            // Not heard, or too high for this sample rate to hold.
            if level < UNHEARD || f64::from(partial.hertz) >= 0.45 * rate {
                continue;
            }
            let loud = f64::from(louder) * 10f64.powf(f64::from(level) / 20.0);
            let mut tone = |hertz: f64, pace: f32, re: f64, im: f64, side: Place| {
                let shrink = (-NEPER * f64::from(pace.max(SLOWEST)) / rate).exp();
                let turn = TAU * hertz / rate;
                // On the right the tone is as much louder as its place
                // says, and that share of a turn ahead.
                let louder = 10f64.powf(f64::from(side.right) / 20.0);
                let ahead = TAU * f64::from(side.ahead);
                place.across[tones] = louder * ahead.cos();
                place.up[tones] = -louder * ahead.sin();
                place.re[tones] = re;
                place.im[tones] = im;
                place.cos[tones] = shrink * turn.cos();
                place.sin[tones] = shrink * turn.sin();
                tones += 1;
            };
            // The first tone starts from nothing, on its way up.
            match partial.linger {
                None => tone(
                    f64::from(partial.hertz),
                    partial.pace + faster,
                    0.0,
                    -loud,
                    partial.place,
                ),
                Some(linger) => {
                    let share = 10f64.powf(-f64::from(linger.under) / 10.0);
                    tone(
                        f64::from(partial.hertz),
                        partial.pace + faster,
                        0.0,
                        -loud * (1.0 - share).max(0.0).sqrt(),
                        partial.place,
                    );
                    // The one that lingers starts a quarter turn from
                    // it: the two together start as loud as the table
                    // says, whichever way they go on to beat.
                    tone(
                        f64::from(partial.hertz + linger.apart),
                        linger.pace + faster,
                        f64::from(linger.turn) * loud * share.sqrt(),
                        0.0,
                        linger.place,
                    );
                }
            }
        }
        place.tones = tones;
        let octaves = (key - 60) as f32 / 12.0;
        place.band = [0.0; BANDS];
        place.band_right = [0.0; BANDS];
        place.fall = [0.0; BANDS];
        for (index, band) in self.table.blow.iter().enumerate() {
            let mut level = band.level
                + band.octave * octaves
                + band.strength * reach
                + band.bend * reach * reach
                + band.harder * over;
            let mut falls = band.falls;
            // Where the key has a blow of its own, that one.
            if let Some(own) = told.own[index] {
                level += own.louder;
                falls = own.falls;
            }
            place.band[index] = louder * 10f32.powf(level / 20.0);
            place.band_right[index] = louder * 10f32.powf((level + band.right) / 20.0);
            place.fall[index] = 10f32.powf(-falls / 20.0 / rate as f32);
        }
        // Each key has a stretch of the noise of its own.
        place.grain = (key as usize * 7919) % self.grain.frames;
        place.blow_left = if self.table.blow.is_empty() {
            0
        } else {
            self.grain.frames
        };
        place.age = 0;
        place.held = (hold * rate) as i64;
        place.let_go = 10f32.powf(-told.let_go / 20.0 / rate as f32);
        place.remains = 1.0;
        place.live = true;
    }

    /// The table this piano plays: what its free strings are told from.
    pub(crate) fn table(&self) -> &Arc<Table> {
        &self.table
    }

    /// Renders the next block. To be called once every [`BLOCK`] frames.
    pub(crate) fn control(&mut self) {
        self.out = [[0.0; BLOCK]; 2];
        for note in self.notes.iter_mut().filter(|note| note.live) {
            note.render(
                &mut self.out,
                &self.grain,
                &self.mix,
                self.tones_in,
                self.blow_in,
            );
        }
        self.at = 0;
    }

    pub(crate) fn tick(&mut self) -> (f32, f32) {
        if self.at >= BLOCK {
            return (0.0, 0.0);
        }
        let frame = (LEVEL * self.out[0][self.at], LEVEL * self.out[1][self.at]);
        self.at += 1;
        frame
    }
}

/// A table small enough to read, for the tests here and elsewhere: every
/// key with two partials, the second as two tones, and one band of blow,
/// each with its place between the two sides.
#[cfg(test)]
pub(crate) fn small_table() -> String {
    let mut text = format!(
        "{HEADING}\n# A table for the tests.\nfirmer 1\nblow 315 630 -40 0 6 0 60 -2 0.5\n"
    );
    for key in LOWEST..LOWEST + KEYS as i32 {
        let hertz = 440.0 * 2f64.powf(f64::from(key - 69) / 12.0);
        text += &format!(
            "key {key} 80\n{hertz} -20 6 -1 4 3 0.25\n{} -30 8 0 20 -6 0.1 10 2 0.5 1 4 0.6\n",
            2.0 * hertz
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// `seconds` of a piano, from a note struck at its start: its left
    /// side.
    fn played(table: &str, note: i32, velocity: f32, hold: f64, seconds: f64) -> Vec<f32> {
        both(table, note, velocity, hold, seconds).0
    }

    /// The same, on its two sides.
    fn both(
        table: &str,
        note: i32,
        velocity: f32,
        hold: f64,
        seconds: f64,
    ) -> (Vec<f32>, Vec<f32>) {
        let table = Arc::new(Table::read(table).expect("a table"));
        let mut piano = Piano::new(table, RATE);
        piano.play(note, velocity, hold);
        (0..(seconds * RATE) as usize)
            .map(|frame| {
                if frame % BLOCK == 0 {
                    piano.control();
                }
                piano.tick()
            })
            .unzip()
    }

    fn decibels(sound: &[f32]) -> f64 {
        let power = sound.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / sound.len() as f64;
        10.0 * power.max(1e-30).log10()
    }

    #[test]
    fn a_table_is_read_and_a_wrong_line_is_named() {
        let table = Table::read(&small_table()).expect("a table");
        assert_eq!(table.firmer, 1.0);
        assert_eq!(table.blow.len(), 1);
        assert_eq!(table.keys.len(), KEYS);
        let a4 = &table.keys[(69 - LOWEST) as usize];
        assert_eq!(a4.let_go, 80.0);
        assert_eq!(a4.partials[0].hertz, 440.0);
        assert_eq!(a4.partials[0].linger, None);
        assert_eq!(
            a4.partials[0].place,
            Place {
                right: 3.0,
                ahead: 0.25
            }
        );
        assert_eq!(
            a4.partials[1].linger,
            Some(Linger {
                under: 10.0,
                pace: 2.0,
                apart: 0.5,
                turn: 1.0,
                place: Place {
                    right: 4.0,
                    ahead: 0.6
                }
            })
        );
        assert_eq!((table.blow[0].right, table.blow[0].shared), (-2.0, 0.5));
        // A table that says nothing of the two sides is a piano in the
        // middle.
        let middle = Table::read("measured-piano 1\nblow 315 630 -40 0 6 0 60\nkey 60 80\n440 -20 6 -1 4\n880 -30 8 0 20 10 2 0.5 1\n").expect("a table");
        let c4 = &middle.keys[(60 - LOWEST) as usize];
        assert_eq!(c4.partials[0].place, Place::default());
        assert_eq!(
            c4.partials[1].linger.map(|linger| linger.place),
            Some(Place::default())
        );
        assert_eq!((middle.blow[0].right, middle.blow[0].shared), (0.0, 1.0));
        // A key may have a blow of its own in a band, and the others have
        // the keyboard's.
        let own = Table::read("measured-piano 1\nblow 80 160 -40 0 6 0 60\nblow 315 630 -40 0 6 0 60\nkey 60 80\nown 315 6 120\nkey 62 80\n").expect("a table");
        let c4 = &own.keys[(60 - LOWEST) as usize];
        assert_eq!(c4.own[0], None);
        assert_eq!(
            c4.own[1],
            Some(Own {
                louder: 6.0,
                falls: 120.0
            })
        );
        assert_eq!(own.keys[(62 - LOWEST) as usize].own, [None; BANDS]);
        // Comments and empty lines are skipped, and still counted.
        for (text, line, about) in [
            ("", "", "empty file"),
            ("format 1\n", "line 1", "measured-piano 1"),
            ("measured-piano 1\n", "", "no key"),
            (
                "measured-piano 1\n\n# said\n440 -20 6 -1 4\n",
                "line 4",
                "belongs to a key",
            ),
            ("measured-piano 1\nkey 20 80\n", "line 2", "21 to 108"),
            (
                "measured-piano 1\nkey 60 80\nkey 60 80\n",
                "line 3",
                "twice",
            ),
            ("measured-piano 1\nkey 60 0\n", "line 2", "above zero"),
            (
                "measured-piano 1\nkey 60 80\n440 -20 6\n",
                "line 3",
                "this line has 3",
            ),
            (
                "measured-piano 1\nkey 60 80\n440 -20 6 -1\n",
                "line 3",
                "this line has 4",
            ),
            (
                "measured-piano 1\nblow 315 630 -40 0 6 0 60 0 2\n",
                "line 2",
                "from 0 to 1",
            ),
            (
                "measured-piano 1\nkey 60 80\n440 -20 six -1 4\n",
                "line 3",
                "« six » is not a number",
            ),
            (
                "measured-piano 1\nkey 60 80\n440 -20 6 -1 4 10 2 0.5 2\n",
                "line 3",
                "quarter turn",
            ),
            ("measured-piano 1\nfirmer\n", "line 2", "one number"),
            (
                "measured-piano 1\nblow 315 630 -40 0 6 0 60\nown 315 6 120\n",
                "line 3",
                "the blow of one key",
            ),
            (
                "measured-piano 1\nblow 315 630 -40 0 6 0 60\nkey 60 80\nown 315 6\n",
                "line 4",
                "three numbers",
            ),
            (
                "measured-piano 1\nblow 315 630 -40 0 6 0 60\nkey 60 80\nown 630 6 120\n",
                "line 4",
                "no band of the blow starts at 630 Hz",
            ),
            (
                "measured-piano 1\nblow 315 630 -40 0 6 0 60\nkey 60 80\nown 315 6 0\n",
                "line 4",
                "above zero",
            ),
            (
                "measured-piano 1\nblow 315 630 -40 0 6 0 60\nkey 60 80\nown 315 6 120\nown 315 3 90\n",
                "line 5",
                "told twice",
            ),
            (
                "measured-piano 1\nblow 630 315 -40 0 6 0 60\n",
                "line 2",
                "higher one",
            ),
        ] {
            let error = Table::read(text).expect_err(about);
            assert!(
                error.contains(line) && error.contains(about),
                "{about}: {error}"
            );
        }
    }

    #[test]
    fn a_note_is_the_tones_its_table_tells_to_the_sample() {
        // No blow: the tones alone, against what the table says of them
        // worked out another way. On the right the first partial is 3 dB
        // louder and a quarter turn ahead; the second 6 dB softer and a
        // tenth ahead, and its tone that lingers 4 dB louder and six
        // tenths ahead.
        let table = "measured-piano 1\nfirmer 1\nkey 69 80\n440 -20 6 -1 4 3 0.25\n880 -30 8 0 20 -6 0.1 10 2 0.5 1 4 0.6\n";
        let hold = 0.25;
        for velocity in [30.0f32, 48.0, 72.0, 100.0] {
            let (left, right) = both(table, 69, velocity, hold, 0.5);
            // A blow harder than the firmest measured is that one, louder.
            let reach = f64::from((velocity.min(FIRMEST) - MEDIUM) / STEP);
            let louder = f64::from(LEVEL) * f64::from(velocity / 127.0).powi(2);
            // A tone at a level, a pace and a pitch, so many quarter
            // turns from the first and so much of a turn ahead.
            let tone =
                |level: f64, pace: f64, hertz: f64, quarter: f64, ahead: f64, seconds: f64| {
                    louder
                        * 10f64.powf(level / 20.0)
                        * (-NEPER * pace * seconds).exp()
                        * (TAU * hertz * seconds - TAU / 4.0 + quarter * TAU / 4.0 + ahead * TAU)
                            .cos()
                };
            let share = 10f64.powf(-1.0);
            let held = (hold * RATE) as usize;
            let first = -20.0 + 6.0 * reach - reach * reach;
            let second = -30.0 + 8.0 * reach;
            for (side, heard) in [left, right].iter().enumerate() {
                // Where the three tones sit on this side.
                let places = if side == 0 {
                    [(0.0, 0.0); 3]
                } else {
                    [(3.0, 0.25), (-6.0, 0.1), (4.0, 0.6)]
                };
                let mut worst = 0.0f64;
                let mut loudest = 0.0f64;
                for (frame, heard) in heard.iter().enumerate() {
                    let seconds = frame as f64 / RATE;
                    let mut told = tone(
                        first + places[0].0,
                        4.0 + reach,
                        440.0,
                        0.0,
                        places[0].1,
                        seconds,
                    ) + (1.0 - share).sqrt()
                        * tone(
                            second + places[1].0,
                            20.0 + reach,
                            880.0,
                            0.0,
                            places[1].1,
                            seconds,
                        )
                        + share.sqrt()
                            * tone(
                                second + places[2].0,
                                2.0 + reach,
                                880.5,
                                1.0,
                                places[2].1,
                                seconds,
                            );
                    // It comes in over two milliseconds, and once let go
                    // falls by eighty decibels a second.
                    let coming = (TONES_IN * RATE) as usize;
                    if frame < coming {
                        told *=
                            0.5 - 0.5 * (std::f64::consts::PI * frame as f64 / coming as f64).cos();
                    }
                    if frame >= held {
                        told *= 10f64.powf(-80.0 / 20.0 / RATE * (frame - held + 1) as f64);
                    }
                    worst = worst.max((f64::from(*heard) - told).abs());
                    loudest = loudest.max(told.abs());
                }
                assert!(loudest > 1e-3, "{velocity}, side {side}: nothing told");
                assert!(
                    worst < 1e-4 * loudest,
                    "{velocity}, side {side}: off by {worst} of {loudest}"
                );
            }
        }
    }

    #[test]
    fn the_blow_is_as_loud_as_the_table_says_and_stays_in_its_band() {
        // A key with nothing but its blow.
        let table = "measured-piano 1\nblow 315 630 -40 0 6 0 60\nkey 60 80\n";
        let sound = played(table, 60, 48.0, 2.0, 0.5);
        let (from, to) = ((0.01 * RATE) as usize, (0.21 * RATE) as usize);
        // What a noise at -40 dB that falls by 60 dB a second holds
        // between those two moments.
        let fallen = (from..to)
            .map(|frame| 10f64.powf(-60.0 / 10.0 * frame as f64 / RATE))
            .sum::<f64>()
            / (to - from) as f64;
        let told = 20.0 * (f64::from(LEVEL) * f64::from(48.0f32 / 127.0).powi(2)).log10() - 40.0
            + 10.0 * fallen.log10();
        let heard = decibels(&sound[from..to]);
        assert!((heard - told).abs() < 1.5, "{heard} against {told}");
        // Heard through a filter well above the band, little is left.
        let mut above = STEEP.map(|q| Filter::new(2_500.0, q, RATE as f32));
        let high: Vec<f32> = sound
            .iter()
            .map(|value| {
                above
                    .iter_mut()
                    .fold(*value, |value, filter| filter.tick(value).high)
            })
            .collect();
        assert!(decibels(&high[from..to]) < heard - 30.0);
        // A firmer blow is louder by what the table says a step adds,
        // over what its velocity alone makes it.
        let firm = played(table, 60, 72.0, 2.0, 0.5);
        let more = decibels(&firm[from..to]) - heard;
        let told = 6.0 + 40.0 * f64::from(72.0f32 / 48.0).log10();
        assert!((more - told).abs() < 0.01, "{more} against {told}");
        // A blow that says nothing of its two sides is the same on both.
        let (left, right) = both(table, 60, 48.0, 2.0, 0.5);
        assert_eq!(left, right);
        // A key with a blow of its own in that band is as much louder
        // there as it says, and falls as fast as it says; the key beside
        // it, which says nothing, has the keyboard's to the sample.
        let own =
            "measured-piano 1\nblow 315 630 -40 0 6 0 60\nkey 60 80\nown 315 9 120\nkey 61 80\n";
        let mine = played(own, 60, 48.0, 2.0, 0.5);
        let fallen = (from..to)
            .map(|frame| 10f64.powf(-120.0 / 10.0 * frame as f64 / RATE))
            .sum::<f64>()
            / (to - from) as f64;
        let told = 20.0 * (f64::from(LEVEL) * f64::from(48.0f32 / 127.0).powi(2)).log10() - 31.0
            + 10.0 * fallen.log10();
        let heard = decibels(&mine[from..to]);
        assert!((heard - told).abs() < 1.5, "{heard} against {told}");
        let plain = "measured-piano 1\nblow 315 630 -40 0 6 0 60\nkey 60 80\nkey 61 80\n";
        assert_eq!(
            played(own, 61, 48.0, 2.0, 0.5),
            played(plain, 61, 48.0, 2.0, 0.5)
        );
    }

    #[test]
    fn the_two_sides_of_a_blow_share_what_the_table_says() {
        // How alike two sounds are: 1 the same, 0 nothing in common.
        let alike = |a: &[f32], b: &[f32]| {
            let dot = |a: &[f32], b: &[f32]| {
                a.iter()
                    .zip(b)
                    .map(|(a, b)| f64::from(*a) * f64::from(*b))
                    .sum::<f64>()
            };
            dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
        };
        let (from, to) = ((0.01 * RATE) as usize, (0.21 * RATE) as usize);
        for (shared, louder) in [(1.0, 6.0), (0.5, -3.0), (0.0, 0.0)] {
            let table = format!(
                "measured-piano 1\nblow 315 630 -40 0 6 0 60 {louder} {shared}\nkey 60 80\n"
            );
            let (left, right) = both(&table, 60, 48.0, 2.0, 0.5);
            let (left, right) = (&left[from..to], &right[from..to]);
            // As much louder on the right as the table says.
            let more = decibels(right) - decibels(left);
            assert!(
                (more - louder).abs() < 1.0,
                "{shared}: {more} against {louder}"
            );
            // And as much of it shared: all of it is the same noise, none
            // of it another stretch of that noise.
            let both = alike(left, right);
            assert!((both - shared).abs() < 0.15, "{both} against {shared}");
        }
    }

    #[test]
    fn the_piano_is_silent_until_played_and_falls_silent_again() {
        let table = Arc::new(Table::read(&small_table()).expect("a table"));
        let mut piano = Piano::new(table, RATE);
        let next = |piano: &mut Piano, frames: usize| -> Vec<f32> {
            (0..frames)
                .map(|frame| {
                    if frame % BLOCK == 0 {
                        piano.control();
                    }
                    piano.tick().0
                })
                .collect()
        };
        assert!(next(&mut piano, 4_800).iter().all(|value| *value == 0.0));
        piano.play(60, 60.0, 0.5);
        let ringing = next(&mut piano, 24_000);
        assert!(decibels(&ringing) > -60.0);
        // Let go, a note is a hundred decibels down within two seconds,
        // and then it is nothing at all.
        next(&mut piano, 96_000);
        assert!(next(&mut piano, 4_800).iter().all(|value| *value == 0.0));
        // More notes than there are places: the oldest give way, and
        // nothing breaks.
        for note in 0..3 * NOTES as i32 {
            piano.play(30 + note, 60.0, 4.0);
            next(&mut piano, BLOCK);
        }
        assert!(next(&mut piano, 4_800)
            .iter()
            .all(|value| value.is_finite()));
        // A key off the piano is the nearest one on it.
        piano.play(200, 60.0, 0.1);
        piano.play(-5, 60.0, 0.1);
        assert!(next(&mut piano, 4_800)
            .iter()
            .all(|value| value.is_finite()));
    }

    #[test]
    fn the_free_strings_answer_under_the_pedal_and_stop_as_it_comes_up() {
        let table = Arc::new(Table::read(&small_table()).expect("a table"));
        // Two seconds of a note let go after a quarter of one.
        let (left, right) = both(&small_table(), 57, 60.0, 0.25, 2.0);
        let answered = |seconds: Option<f64>| -> Vec<f32> {
            let mut answer = Answer::new(&table, RATE);
            if let Some(seconds) = seconds {
                answer.press(seconds, RATE);
            }
            left.iter()
                .zip(&right)
                .map(|(left, right)| answer.tick(*left, *right).0)
                .collect()
        };
        // The pedal put down for a second as the note is struck: the
        // strings answer, well under the note.
        let answer = answered(Some(1.0));
        let under = decibels(&answer[..12_000]) - decibels(&left[..12_000]);
        assert!((-40.0..-10.0).contains(&under), "{under} dB");
        // They ring on once the key is let go and the note is gone: by
        // then they are most of what is heard.
        assert!(decibels(&answer[36_000..43_000]) > decibels(&left[36_000..43_000]));
        // The pedal up, the dampers are on them: nothing at all.
        assert!(answer[48_000..].iter().all(|value| *value == 0.0));
        // Nor with a pedal that is never down, or down for no time.
        assert!(answered(None).iter().all(|value| *value == 0.0));
        assert!(answered(Some(0.0)).iter().all(|value| *value == 0.0));
    }

    /// A measurement, run by hand: how loud a few notes of the table on
    /// this machine are as they ring on, to set beside what the tool that
    /// wrote the table says of the same notes. Name the table with
    /// `AMBIENT_PIANO`.
    #[test]
    #[ignore]
    fn the_table_on_this_machine_note_by_note() {
        let Ok(path) = std::env::var("AMBIENT_PIANO") else {
            eprintln!("no table named with AMBIENT_PIANO: nothing measured");
            return;
        };
        let text = std::fs::read_to_string(&path).expect("the table named is a file");
        println!("key velocity: level in dB at 0.1 s, 0.5 s, 1 s and 2 s");
        for (key, velocity) in [
            (33, 48.0),
            (45, 48.0),
            (57, 40.0),
            (60, 48.0),
            (64, 48.0),
            (69, 60.0),
            (74, 76.0),
            (76, 48.0),
        ] {
            let sound = played(&text, key, velocity, 3.0, 2.2);
            let levels: Vec<String> = [0.1, 0.5, 1.0, 2.0]
                .iter()
                .map(|at| {
                    let (from, to) = (((at - 0.1) * RATE) as usize, ((at + 0.1) * RATE) as usize);
                    format!("{:6.1}", decibels(&sound[from..to]))
                })
                .collect();
            println!("{key:3} {velocity:3}: {}", levels.join(" "));
        }
    }

    #[test]
    fn a_rate_too_low_for_a_partial_leaves_it_out() {
        // At 8 kHz the highest key's partials cannot be held: the note
        // is its blow and no more, and nothing folds back.
        let table = Arc::new(Table::read(&small_table()).expect("a table"));
        let mut piano = Piano::new(table, 8_000.0);
        piano.play(108, 60.0, 1.0);
        assert_eq!(
            piano
                .notes
                .iter()
                .find(|note| note.live)
                .map(|note| note.tones),
            Some(0)
        );
        piano.play(60, 60.0, 1.0);
        assert!(piano.notes.iter().any(|note| note.live && note.tones == 3));
    }
    #[test]
    fn a_blow_harder_than_the_firmest_adds_what_the_table_says() {
        // One key, one partial of 440 Hz and no blow: told as it was,
        // and told with 6 dB more for a step of strength above the firm
        // blow.
        let table = |partial: &str| format!("{HEADING}\nfirmer 0\nkey 69 80\n{partial}\n");
        let plain = table("440 -20 0 0 4");
        let hard = table("440 -20 0 0 4 6");
        let loud = |sound: &[f32]| {
            (sound.iter().map(|sample| sample * sample).sum::<f32>() / sound.len() as f32).sqrt()
        };
        // Up to the firm blow the two are one note, to the sample.
        for velocity in [40.0, FIRMEST] {
            assert_eq!(
                played(&hard, 69, velocity, 1.0, 0.5),
                played(&plain, 69, velocity, 1.0, 0.5)
            );
        }
        // A step above it, the note is 6 dB louder than the firm blow
        // made louder; half a step, 3 dB; and nothing is added past the
        // hardest a key can be struck.
        for (velocity, added) in [(FIRMEST + STEP, 6.0), (FIRMEST + STEP / 2.0, 3.0)] {
            let gain = loud(&played(&hard, 69, velocity, 1.0, 0.5))
                / loud(&played(&plain, 69, velocity, 1.0, 0.5));
            assert!(
                (20.0 * gain.log10() - added).abs() < 0.05,
                "{velocity}: {gain}"
            );
        }
        let past =
            loud(&played(&hard, 69, 140.0, 1.0, 0.5)) / loud(&played(&hard, 69, 127.0, 1.0, 0.5));
        assert!((past - (140.0f32 / 127.0).powi(2)).abs() < 0.001, "{past}");
        // The blow is told the same way, a band at a time, and a band
        // that is not of the table is refused with its line.
        let blow = format!("{HEADING}\nfirmer 0\nblow 315 630 -40 0 0 0 60\nharder 315 5\nkey 69 80\n440 -200 0 0 4\n");
        let bare = blow.replace("harder 315 5\n", "");
        let gain = loud(&played(&blow, 69, FIRMEST + STEP, 1.0, 0.05))
            / loud(&played(&bare, 69, FIRMEST + STEP, 1.0, 0.05));
        assert!((20.0 * gain.log10() - 5.0).abs() < 0.05, "{gain}");
        assert_eq!(
            played(&blow, 69, FIRMEST, 1.0, 0.05),
            played(&bare, 69, FIRMEST, 1.0, 0.05)
        );
        for (wrong, said) in [
            ("harder 100 5", "no band of the blow starts at 100 Hz"),
            ("harder 315", "« harder » is followed by two numbers"),
        ] {
            let error = Table::read(&blow.replace("harder 315 5", wrong)).expect_err(wrong);
            assert!(error.contains("line 4") && error.contains(said), "{error}");
        }
        // The table the engine ships says it for every partial.
        let shipped = Table::read(SHIPPED).expect("the shipped table");
        assert!(shipped
            .keys
            .iter()
            .all(|key| key.partials.iter().all(|partial| partial.harder > 0.0)));
        assert!(shipped.blow.iter().any(|band| band.harder > 0.0));
    }

    #[test]
    fn the_table_the_engine_ships_is_read_and_its_keys_sound() {
        // It is the engine's own piano: were it not read, there would be
        // none, and what asks for one would fall back on something else.
        assert_eq!(Table::read(SHIPPED).err(), None);
        assert!(shipped().is_some());
        // It says what it was measured on, which the licence of that
        // recording asks of whoever ships something drawn from it.
        assert!(SHIPPED.contains("Salamander Grand Piano by Alexander Holm"));
        assert!(SHIPPED.contains("CC BY 3.0"));
        // From the lowest key to the highest, a note sounds, stays
        // bounded, and is softer a second on than as it is struck.
        for note in [LOWEST, 60, LOWEST + KEYS as i32 - 1] {
            let heard = played(SHIPPED, note, 60.0, 0.3, 1.5);
            assert!(heard.iter().all(|sample| sample.is_finite()), "{note}");
            let loud = |from: f64, to: f64| {
                let cut = &heard[(from * RATE) as usize..(to * RATE) as usize];
                (cut.iter().map(|sample| sample * sample).sum::<f32>() / cut.len() as f32).sqrt()
            };
            let (struck, later) = (loud(0.0, 0.2), loud(1.2, 1.5));
            assert!(struck > 1e-4 && struck < 1.0, "{note}: {struck}");
            assert!(later < 0.5 * struck, "{note}: {struck} then {later}");
        }
    }
}
