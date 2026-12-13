//! Small signal-processing parts shared by the voices and the place: noise
//! sources and one filter.

use crate::rng::Rng;

/// A low-cost sine approximation for short resonances and quiet tones.
#[derive(Default)]
pub(crate) struct Tone {
    phase: f32,
    pub(crate) step: f32,
}

impl Tone {
    pub(crate) fn new(step: f32) -> Self {
        Self { phase: 0.0, step }
    }

    pub(crate) fn tick(&mut self) -> f32 {
        let x = 2.0 * self.phase - 1.0;
        let y = 4.0 * x * (1.0 - x.abs());
        self.advance();
        y + 0.225 * (y * y.abs() - y)
    }

    pub(crate) fn advance(&mut self) {
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
    }
}

pub(crate) fn triangle(t: f32) -> f32 {
    1.0 - (2.0 * t - 1.0).abs()
}

/// White noise from a 32-bit xorshift: cheap enough to run per frame.
pub(crate) struct Noise(u32);

impl Noise {
    pub(crate) fn new(rng: &mut Rng) -> Self {
        Self((rng.next_u64() as u32) | 1)
    }

    pub(crate) fn white(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as i32 as f32 / 2_147_483_648.0
    }
}

/// White noise tilted to equal energy per octave (Paul Kellet's economy
/// filter), which is what wind and rain sound like.
pub(crate) struct Pink {
    noise: Noise,
    state: [f32; 3],
}

impl Pink {
    pub(crate) fn new(rng: &mut Rng) -> Self {
        Self {
            noise: Noise::new(rng),
            state: [0.0; 3],
        }
    }

    pub(crate) fn tick(&mut self) -> f32 {
        let white = self.noise.white();
        let s = &mut self.state;
        s[0] = 0.997_65 * s[0] + white * 0.099_046;
        s[1] = 0.963 * s[1] + white * 0.296_516_4;
        s[2] = 0.57 * s[2] + white * 1.052_691_3;
        0.2 * (s[0] + s[1] + s[2] + white * 0.1848)
    }
}

/// Below this frequency a stereo sound is left as narrow as it is: the
/// bass belongs in the middle, and loudspeakers do not place it anyway.
const WIDE_ABOVE: f32 = 200.0;

/// Seconds over which the breadth of a sound is taken, and over which
/// the widening follows it: slow, so that it is a setting that finds
/// itself and not something heard to move.
const WIDTH_SECONDS: f32 = 4.0;

/// Makes a stereo sound as wide as it should be, for loudspeakers.
///
/// A stereo sound is what its two sides share, the middle, and what they
/// do not, which is what is heard as breadth. This turns up the second
/// and leaves the first alone, so the sound is the same heard on one
/// loudspeaker, and wider on two.
///
/// How much it turns it up is not fixed: pieces differ. One built on an
/// arpeggio and its echo is wide as it is; one carried by a bass and a
/// beat is narrow, because those are in the middle. So it listens to how
/// much breadth there is against the middle, and widens only what falls
/// short of a mark, up to a limit. It never narrows.
pub(crate) struct Widen {
    /// How much breadth is wanted against the middle, as a ratio of
    /// energies, and the most the sound may be widened to get it.
    wanted: f32,
    most: f32,
    /// How much is being added to what the two sides do not share: `0.4`
    /// makes it 1.4 times what it was.
    more: f32,
    low: f32,
    split: f32,
    /// The energy of the middle and of the breadth, of late.
    middle: f32,
    breadth: f32,
    follow: f32,
}

impl Widen {
    /// `wanted` is the breadth to reach against the middle, in decibels,
    /// a negative number; `most` how many times wider the sound may be
    /// made to reach it. A `most` of `1` changes nothing.
    pub(crate) fn new(wanted: f32, most: f32, sample_rate: f32) -> Self {
        Self {
            wanted: 10f32.powf(wanted / 10.0),
            most: most.max(1.0),
            more: 0.0,
            low: 0.0,
            split: 1.0 - (-std::f32::consts::TAU * WIDE_ABOVE / sample_rate).exp(),
            middle: 0.0,
            breadth: 0.0,
            follow: 1.0 - (-1.0 / (WIDTH_SECONDS * sample_rate)).exp(),
        }
    }

    /// How much is being added to the breadth just now; see
    /// [`Widen::led`].
    pub(crate) fn more(&self) -> f32 {
        self.more
    }

    /// Widens a sound by as much as another was: `more` is what the
    /// widening of the whole it is a part of read at this frame. The
    /// parts of a sound widened this way add up to the sound widened.
    pub(crate) fn led(&mut self, left: f32, right: f32, more: f32) -> (f32, f32) {
        let side = 0.5 * (left - right);
        self.low += self.split * (side - self.low);
        let more = more * (side - self.low);
        (left + more, right - more)
    }

    pub(crate) fn tick(&mut self, left: f32, right: f32) -> (f32, f32) {
        let middle = 0.5 * (left + right);
        let side = 0.5 * (left - right);
        self.low += self.split * (side - self.low);
        let high = side - self.low;
        self.middle += self.follow * (middle * middle - self.middle);
        self.breadth += self.follow * (high * high - self.breadth);
        // How many times wider would reach the mark, kept within bounds.
        let needed = if self.breadth > 1e-12 {
            (self.wanted * self.middle / self.breadth).sqrt()
        } else {
            self.most
        };
        let aim = needed.clamp(1.0, self.most) - 1.0;
        self.more += self.follow * (aim - self.more);
        let more = self.more * high;
        (left + more, right - more)
    }
}

/// A state-variable filter in its trapezoidal form, which stays stable
/// while its frequency is moved.
#[derive(Default)]
pub(crate) struct Filter {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    s1: f32,
    s2: f32,
}

/// Low-pass, band-pass and high-pass of the same input.
pub(crate) struct Bands {
    pub(crate) low: f32,
    pub(crate) band: f32,
    pub(crate) high: f32,
}

impl Filter {
    pub(crate) fn new(hz: f32, q: f32, sample_rate: f32) -> Self {
        let mut filter = Self::default();
        filter.set(hz, q, sample_rate);
        filter
    }

    pub(crate) fn set(&mut self, hz: f32, q: f32, sample_rate: f32) {
        let g = (std::f32::consts::PI * (hz / sample_rate).min(0.45)).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// The input with a dip cut into it around the filter's frequency:
    /// `depth` is how much is taken out at the centre, `0` nothing and `1`
    /// all of it. The filter's `q` sets how wide the dip is.
    pub(crate) fn dip(&mut self, input: f32, depth: f32) -> f32 {
        let centre = self.k * self.tick(input).band;
        input - depth * centre
    }

    pub(crate) fn tick(&mut self, input: f32) -> Bands {
        let v3 = input - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        Bands {
            low: v2,
            band: v1,
            high: input - self.k * v1 - v2,
        }
    }
}

/// Seconds a line's compressor takes to answer a note that starts, and
/// to let go once it has passed. Slow enough to leave the start of a
/// plucked note as it is, fast enough to be back before the next one.
const SQUEEZE_ATTACK_SECONDS: f32 = 0.01;
const SQUEEZE_RELEASE_SECONDS: f32 = 0.25;

/// A compressor for one line: what passes its threshold comes out so
/// many times less above it, and what stays under it is left exactly as
/// it is. It evens the notes of a recorded instrument, which are not all
/// as loud as each other.
///
/// It follows the louder of the two sides, so the line does not lean to
/// one side when it is turned down.
pub(crate) struct Squeeze {
    threshold: f32,
    /// What is taken from each decibel above the threshold.
    slope: f32,
    /// What the line is given back once evened, its loud notes being
    /// lower than they were.
    back: f32,
    level: f32,
    attack: f32,
    release: f32,
    /// The least it let through of what passed the threshold so far.
    least: f32,
}

impl Squeeze {
    /// `decibels` is the threshold, under the engine's full level,
    /// `ratio` how many times less the line passes it, and `back` the
    /// decibels it is given once evened.
    pub(crate) fn new(decibels: f32, ratio: f32, back: f32, sample_rate: f32) -> Self {
        let rate = |seconds: f32| 1.0 - (-1.0 / (seconds * sample_rate)).exp();
        Self {
            threshold: 10f32.powf(decibels / 20.0),
            slope: 1.0 - 1.0 / ratio,
            back: 10f32.powf(back / 20.0),
            level: 0.0,
            attack: rate(SQUEEZE_ATTACK_SECONDS),
            release: rate(SQUEEZE_RELEASE_SECONDS),
            least: 1.0,
        }
    }

    /// The most it has turned the line down so far, in decibels, what it
    /// gives back left aside.
    pub(crate) fn taken(&self) -> f64 {
        -20.0 * f64::from(self.least).log10()
    }

    pub(crate) fn tick(&mut self, left: f32, right: f32) -> (f32, f32) {
        let peak = left.abs().max(right.abs());
        let rate = if peak > self.level {
            self.attack
        } else {
            self.release
        };
        self.level += (peak - self.level) * rate;
        if self.level <= self.threshold {
            return (left * self.back, right * self.back);
        }
        let kept = (self.threshold / self.level).powf(self.slope);
        self.least = self.least.min(kept);
        let gain = self.back * kept;
        (left * gain, right * gain)
    }
}

/// Flattens what passes `knee` so that nothing passes `ceiling`, and
/// leaves the rest exactly as it is.
///
/// Under the knee the sound is untouched. Above it the curve bends, with
/// no corner where it starts, towards the ceiling, which it nears and
/// never reaches. A peak a few milliseconds long that is flattened this
/// way is not heard as distortion; turning the whole mix down for it is
/// heard, as a dip after every drum.
pub fn flatten(sample: f32, knee: f32, ceiling: f32) -> f32 {
    let size = sample.abs();
    if size <= knee {
        return sample;
    }
    let room = ceiling - knee;
    (knee + room * ((size - knee) / room).tanh()).copysign(sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_sound_is_widened_to_the_mark_and_a_wide_one_left_alone() {
        let rate = 48_000.0;
        let tone =
            |hertz: f32, frame: usize| (frame as f32 * hertz / rate * std::f32::consts::TAU).sin();
        // Thirty seconds of a tone in the middle and another, `breadth`
        // times as strong, on the left only; what comes out in the last
        // five: the breadth against the middle, in decibels, and the
        // middle itself.
        let heard = |breadth: f32, most: f32| {
            let mut widen = Widen::new(-7.0, most, rate);
            let (mut middle, mut side) = (0.0f64, 0.0f64);
            let mut kept = Vec::new();
            for frame in 0..30 * 48_000 {
                let centre = tone(330.0, frame);
                let off = breadth * tone(1_700.0, frame);
                let (l, r) = widen.tick(centre + off, centre);
                if frame >= 25 * 48_000 {
                    middle += f64::from(0.25 * (l + r) * (l + r));
                    side += f64::from(0.25 * (l - r) * (l - r));
                    kept.push(0.5 * (l + r));
                }
            }
            (10.0 * (side / middle).log10(), kept)
        };
        // Narrow, and allowed to be widened: it comes to the mark.
        let (plain, untouched) = heard(0.3, 1.0);
        assert!(plain < -15.0, "{plain}");
        let (widened, middle) = heard(0.3, 3.0);
        assert!((widened + 7.0).abs() < 1.0, "{widened}");
        // The middle is not touched: one loudspeaker hears the same.
        for (was, is) in untouched.iter().zip(&middle) {
            assert!((was - is).abs() < 1e-5);
        }
        // Narrower than the limit can reach: widened as far as allowed.
        let (limited, _) = heard(0.3, 1.5);
        assert!(
            (limited - plain - 3.5).abs() < 0.3,
            "{limited} from {plain}"
        );
        // Wide already: left as it is, never narrowed.
        let (wide, _) = heard(2.0, 1.0);
        let (still, _) = heard(2.0, 3.0);
        assert!(
            wide > -7.0 && (still - wide).abs() < 0.05,
            "{still} from {wide}"
        );
        // A sound in the middle has no breadth to turn up.
        let mut widen = Widen::new(-7.0, 3.0, rate);
        for frame in 0..48_000 {
            let x = tone(440.0, frame);
            assert_eq!(widen.tick(x, x), (x, x));
        }
    }

    #[test]
    fn the_filter_splits_a_signal_into_three_bands_that_stay_bounded() {
        let mut filter = Filter::new(1_000.0, 0.7, 48_000.0);
        let mut noise = Noise(12345);
        for frame in 0..48_000 {
            // Sweep it while it runs: the form must stay stable.
            if frame % 32 == 0 {
                filter.set(200.0 + frame as f32 * 0.2, 0.7, 48_000.0);
            }
            let bands = filter.tick(noise.white());
            for value in [bands.low, bands.band, bands.high] {
                assert!(value.is_finite() && value.abs() < 8.0);
            }
        }
    }

    /// How loud a sine of that pitch comes out of a dip, as a ratio.
    #[test]
    fn a_squeeze_evens_what_passes_its_threshold_and_leaves_the_rest() {
        // A held level, long enough for the compressor to settle on it.
        let settled = |squeeze: &mut Squeeze, level: f32| {
            (0..48_000).fold(0.0, |_, _| squeeze.tick(level, -level).0)
        };
        let decibels = |ratio: f32| 20.0 * ratio.log10();
        // Above -20 dB, three times less: 12 dB over come out 4 dB over.
        let mut squeeze = Squeeze::new(-20.0, 3.0, 0.0, 48_000.0);
        let quiet = 10f32.powf(-30.0 / 20.0);
        assert_eq!(settled(&mut squeeze, quiet), quiet);
        let loud = 10f32.powf(-8.0 / 20.0);
        let out = decibels(settled(&mut squeeze, loud));
        assert!((out + 16.0).abs() < 0.1, "{out}");
        // The two sides are turned down alike.
        let (left, right) = squeeze.tick(loud, -loud);
        assert_eq!(left, -right);
        // What it is given back is given to all of it, loud or not.
        let mut back = Squeeze::new(-20.0, 3.0, 6.0, 48_000.0);
        let raised = decibels(settled(&mut back, quiet) / quiet);
        assert!((raised - 6.0).abs() < 0.01, "{raised}");
        let out = decibels(settled(&mut back, loud));
        assert!((out + 10.0).abs() < 0.1, "{out}");
    }

    fn through_a_dip(hz: f32) -> f32 {
        let rate = 48_000.0;
        let mut filter = Filter::new(450.0, 0.8, rate);
        let mut peak = 0.0f32;
        for frame in 0..48_000 {
            let input = (frame as f32 * hz / rate * std::f32::consts::TAU).sin();
            let output = filter.dip(input, 0.44);
            if frame > 24_000 {
                peak = peak.max(output.abs());
            }
        }
        peak
    }

    #[test]
    fn a_dip_takes_out_its_centre_and_leaves_the_rest() {
        // 0.44 out of 1 at the centre: 5 dB down.
        assert!((through_a_dip(450.0) - 0.56).abs() < 0.02);
        // Three octaves either side it is all but untouched.
        assert!(through_a_dip(56.0) > 0.97);
        assert!(through_a_dip(3_600.0) > 0.97);
    }

    #[test]
    fn a_flattened_peak_stays_under_the_ceiling_and_the_rest_is_untouched() {
        // Under the knee, to the bit.
        for sample in [0.0f32, 0.1, -0.3, 0.5] {
            assert_eq!(flatten(sample, 0.5, 0.7), sample);
        }
        // Above it: under the ceiling however large, the same either
        // side of zero, and never out of order.
        let mut last = 0.5f32;
        for step in 1..400 {
            let sample = 0.5 + step as f32 * 0.01;
            let out = flatten(sample, 0.5, 0.7);
            assert!(out < 0.7 + 1e-6 && out >= last, "{sample} {out}");
            assert_eq!(flatten(-sample, 0.5, 0.7), -out);
            last = out;
        }
        // No corner at the knee: just above it the slope is still one.
        let just = flatten(0.501, 0.5, 0.7);
        assert!((just - 0.501).abs() < 1e-5, "{just}");
    }
}
