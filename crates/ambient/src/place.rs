//! Place: where the music is heard — rain on a window, a fire, a cave.
//!
//! A [`Place`] is data, defined with the atmospheres: a level for each
//! texture. [`PlaceSound`] turns it into filtered noise and short chirps.
//! The reading transport can also supply a scene-specific place with its
//! own continuous synthesiser and bounded resonances.
//!
//! The textures share the music's clock and no key. Train joints follow
//! the style's grid; the other textures run freely.
//!
//! Two kinds of output leave this module, because the textures do not all
//! sit in the same space. Rain, air and fire are close and dry: they go
//! straight to the listener. Drips and birdsong are small sounds in a large
//! space: most of them goes to the reverberation.

use crate::atmosphere::{Place, Scene};
use crate::dsp::{triangle, Filter, Noise, Pink, Tone};
use crate::rng::Rng;
use std::f32::consts::TAU;

/// A slow sine, advanced at control rate.
struct Sway {
    phase: f32,
    rate: f32,
}

impl Sway {
    fn new(rng: &mut Rng, min_period: f64, max_period: f64) -> Self {
        Self {
            phase: rng.unit() as f32,
            rate: (1.0 / rng.range(min_period, max_period)) as f32,
        }
    }

    fn advance(&mut self, dt: f32) -> f32 {
        self.phase = (self.phase + self.rate * dt).fract();
        (self.phase * TAU).sin()
    }
}

/// A short sine chirp: a drip, or one note of a bird.
#[derive(Clone, Copy, Default)]
struct Chirp {
    /// Frames to wait before sounding.
    delay: u32,
    age: u32,
    length: u32,
    attack: u32,
    /// Frames during which the pitch still slides.
    slide: u32,
    phase: f32,
    step: f32,
    /// Per-frame multiplier of `step` while sliding.
    bend: f32,
    envelope: f32,
    /// Per-frame multiplier of the envelope once past the attack.
    decay: f32,
    left: f32,
    right: f32,
}

impl Chirp {
    fn idle(&self) -> bool {
        self.age >= self.length
    }

    fn tick(&mut self) -> (f32, f32) {
        if self.idle() {
            return (0.0, 0.0);
        }
        if self.delay > 0 {
            self.delay -= 1;
            return (0.0, 0.0);
        }
        if self.age < self.attack {
            self.envelope = (self.age + 1) as f32 / self.attack as f32;
        } else {
            self.envelope *= self.decay;
        }
        let sample = (self.phase * TAU).sin() * self.envelope;
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        if self.age < self.slide {
            self.step *= self.bend;
        }
        self.age += 1;
        (sample * self.left, sample * self.right)
    }
}

/// What the place adds to one frame.
pub(crate) struct PlaceFrame {
    /// Straight to the listener, already at its final level.
    pub direct: (f32, f32),
    /// Into the reverberation, alongside the music.
    pub send: (f32, f32),
}

const CHIRPS: usize = 12;

/// How fast a texture's level follows a change of place, per control tick:
/// about four seconds at any sample rate the engine accepts.
const LEVEL_GLIDE_SECONDS: f32 = 4.0;

// Set by measurement, not by ear: at level 1 each noise texture sits about
// 12 dB under the music (an RMS near 0.03 against 0.12). See the test
// `each_texture_sits_under_the_music`.
const RAIN_GAIN: f32 = 0.24;
const RAIN_DROP_GAIN: f32 = 0.29;
const AIR_GAIN: f32 = 0.4;
const FIRE_ROAR_GAIN: f32 = 0.165;
const FIRE_CRACKLE_GAIN: f32 = 0.2;
const CHIRP_DIRECT: f32 = 0.07;
const CHIRP_SEND: f32 = 0.9;

pub(crate) struct PlaceSound {
    reading: Option<ReadingPlace>,
    rng: Rng,
    sample_rate: f32,
    /// Where each level is heading, and where it is now.
    target: Place,
    /// Set by `hush`: no drip nor bird starts while the place goes.
    hushed: bool,
    now: Place,

    rain: [Pink; 2],
    rain_high: [Filter; 2],
    rain_low: [Filter; 2],
    rain_gust: Sway,
    rain_gain: f32,
    drop_ring: [Filter; 2],
    drop_hit: [f32; 2],

    air: [Pink; 2],
    air_band: [Filter; 2],
    air_drift: Sway,
    air_swell: Sway,
    air_gain: f32,

    roar: [Pink; 2],
    roar_low: [Filter; 2],
    flicker: f32,
    flicker_target: f32,
    crackle: Noise,
    crackle_band: [Filter; 2],
    crackle_level: [f32; 2],
    crackle_decay: f32,

    chirps: [Chirp; CHIRPS],
}

impl PlaceSound {
    pub(crate) fn new(mut rng: Rng, sample_rate: f64, place: Place) -> Self {
        let rate = sample_rate as f32;
        let place = place.held();
        let pair = |rng: &mut Rng| [Pink::new(rng), Pink::new(rng)];
        let filters = |hz: f32, q: f32| [Filter::new(hz, q, rate), Filter::new(hz, q, rate)];
        Self {
            reading: None,
            sample_rate: rate,
            target: place,
            hushed: false,
            now: place,
            rain: pair(&mut rng),
            rain_high: filters(600.0, 0.7),
            rain_low: filters(6_500.0, 0.7),
            rain_gust: Sway::new(&mut rng, 9.0, 17.0),
            rain_gain: 0.0,
            drop_ring: filters(3_800.0, 3.0),
            drop_hit: [0.0; 2],
            air: pair(&mut rng),
            air_band: filters(place.air_pitch, 0.7),
            air_drift: Sway::new(&mut rng, 21.0, 34.0),
            air_swell: Sway::new(&mut rng, 13.0, 23.0),
            air_gain: 0.0,
            roar: pair(&mut rng),
            roar_low: filters(300.0, 0.7),
            flicker: 0.7,
            flicker_target: 0.7,
            crackle: Noise::new(&mut rng),
            crackle_band: filters(2_800.0, 0.8),
            crackle_level: [0.0; 2],
            crackle_decay: 0.99,
            chirps: [Chirp::default(); CHIRPS],
            rng,
        }
    }

    pub(crate) fn for_reading(scene: Scene, seed: u64, rate: f64, intensity: f32) -> Self {
        let mut place = Self::new(
            Rng::new(seed ^ 0xC70A_5199_C46E_D539),
            rate,
            scene.atmosphere().place,
        );
        if scene.has_reading_place() {
            place.reading = Some(ReadingPlace::new(scene, seed, rate as f32, intensity));
        }
        place
    }

    #[cfg(feature = "reading-sketch")]
    pub(crate) fn set_sketch(&mut self, alternate: bool, no_place: bool) {
        if let Some(reading) = &mut self.reading {
            reading.alternate = alternate;
            reading.no_place = no_place;
        }
    }

    pub(crate) fn set_reading_intensity(&mut self, intensity: f32) {
        if let Some(reading) = &mut self.reading {
            reading.target = intensity;
        }
    }

    pub(crate) fn has_reading_place(&self) -> bool {
        self.reading.is_some()
    }

    pub(crate) fn train(&self) -> bool {
        self.reading
            .as_ref()
            .is_some_and(|p| p.scene == Scene::Train)
    }

    /// Changes the place. Each texture fades to its new level over a few
    /// seconds.
    pub(crate) fn set(&mut self, place: Place) {
        self.target = place.held();
        self.hushed = false;
    }

    /// Sends the place away for good, as when a piece is over: its
    /// textures fade as they do for any change, and no drip nor bird
    /// starts meanwhile. Without this a bird sang at full voice seconds
    /// after the last note, the level it is drawn against being still on
    /// its way down. `set` brings the place back.
    pub(crate) fn hush(&mut self) {
        self.target = Place::NONE.held();
        self.hushed = true;
    }

    fn seconds(&self, seconds: f64) -> u32 {
        (seconds * f64::from(self.sample_rate)) as u32
    }

    /// Whether something happening `per_second` times happens this tick.
    fn happens(&mut self, per_second: f32, dt: f32) -> bool {
        per_second > 0.0 && self.rng.unit() < f64::from(per_second * dt)
    }

    fn chirp(&mut self, chirp: Chirp) {
        if let Some(slot) = self.chirps.iter_mut().find(|slot| slot.idle()) {
            *slot = chirp;
        }
    }

    /// A chirp from `hz` sliding to `hz × ratio` over `slide` seconds.
    fn shaped(&mut self, hz: f64, ratio: f64, slide: f64, attack: f64, length: f64) -> Chirp {
        let rate = f64::from(self.sample_rate);
        let pan = self.rng.range(0.15, 0.85) * std::f64::consts::FRAC_PI_2;
        let tail = (length - attack).max(0.005);
        Chirp {
            delay: 0,
            age: 0,
            length: self.seconds(length).max(2),
            attack: self.seconds(attack).max(1),
            slide: self.seconds(slide),
            phase: 0.0,
            step: (hz / rate) as f32,
            bend: ratio.powf(1.0 / (slide * rate)) as f32,
            envelope: 0.0,
            // Down by 60 dB over the tail.
            decay: 0.001f64.powf(1.0 / (tail * rate)) as f32,
            left: pan.cos() as f32,
            right: pan.sin() as f32,
        }
    }

    fn drip(&mut self, level: f32, delay: f64) {
        let hz = self.rng.range(700.0, 1_600.0);
        let loudness = level * self.rng.range(0.9, 1.7) as f32;
        let mut chirp = self.shaped(hz, 2.2, 0.035, 0.002, 0.09);
        chirp.delay = self.seconds(delay);
        chirp.left *= loudness;
        chirp.right *= loudness;
        self.chirp(chirp);
    }

    fn birdsong(&mut self, level: f32) {
        let notes = 2 + self.rng.below(3);
        let centre = self.rng.range(2_200.0, 4_000.0);
        let mut at = self.rng.range(0.0, 0.2);
        for _ in 0..notes {
            let hz = centre * self.rng.range(0.85, 1.15);
            let ratio = if self.rng.unit() < 0.5 { 1.18 } else { 0.85 };
            let length = self.rng.range(0.06, 0.12);
            let loudness = level * self.rng.range(0.3, 0.5) as f32;
            let mut chirp = self.shaped(hz, ratio, length, length * 0.3, length);
            chirp.delay = self.seconds(at);
            chirp.left *= loudness;
            chirp.right *= loudness;
            self.chirp(chirp);
            at += self.rng.range(0.09, 0.17);
        }
    }

    /// Moves the slow parts forward by `dt` seconds and decides what
    /// happens during them. Called at control rate.
    pub(crate) fn control(&mut self, dt: f64) {
        if self.reading.is_some() {
            return;
        }
        let dt = dt as f32;
        let glide = (dt / LEVEL_GLIDE_SECONDS).min(1.0);
        let slide = |now: &mut f32, target: f32| {
            *now += (target - *now) * glide;
            if *now < 1e-4 && target == 0.0 {
                *now = 0.0;
            }
        };
        slide(&mut self.now.rain, self.target.rain);
        slide(&mut self.now.air, self.target.air);
        slide(&mut self.now.fire, self.target.fire);
        slide(&mut self.now.drips, self.target.drips);
        slide(&mut self.now.birds, self.target.birds);
        self.now.air_pitch += (self.target.air_pitch - self.now.air_pitch) * glide;

        let now = self.now;
        if now.rain > 0.0 {
            self.rain_gain = now.rain * (0.8 + 0.2 * self.rain_gust.advance(dt));
            if self.happens(30.0 * now.rain, dt) {
                let side = self.rng.below(2);
                self.drop_hit[side] += self.rng.range(0.2, 1.0) as f32;
            }
        }
        if now.air > 0.0 {
            let centre = now.air_pitch * (1.0 + 0.35 * self.air_drift.advance(dt));
            for band in &mut self.air_band {
                band.set(centre, 0.7, self.sample_rate);
            }
            self.air_gain = now.air * (0.7 + 0.3 * self.air_swell.advance(dt));
        }
        if now.fire > 0.0 {
            if self.happens(4.0, dt) {
                self.flicker_target = self.rng.range(0.45, 1.0) as f32;
            }
            self.flicker += (self.flicker_target - self.flicker) * (dt * 6.0).min(1.0);
            if self.happens(11.0 * now.fire, dt) {
                // Many faint crackles, a few sharp ones.
                let strength = (self.rng.unit().powi(3) * 0.9 + 0.1) as f32 * now.fire;
                let pan = self.rng.unit() as f32;
                self.crackle_level[0] += strength * (1.0 - pan);
                self.crackle_level[1] += strength * pan;
                let milliseconds = self.rng.range(2.0, 12.0) as f32;
                self.crackle_decay = (-1.0 / (milliseconds * 0.001 * self.sample_rate)).exp();
            }
        }
        if now.drips > 0.0 && !self.hushed && self.happens(0.3 * now.drips, dt) {
            self.drip(1.0, 0.0);
            if self.rng.unit() < 0.3 {
                let later = self.rng.range(0.15, 0.4);
                self.drip(0.5, later);
            }
        }
        if now.birds > 0.0 && !self.hushed && self.happens(0.13 * now.birds, dt) {
            self.birdsong(1.0);
        }
    }

    #[cfg(test)]
    pub(crate) fn tick(&mut self) -> PlaceFrame {
        self.tick_on(None)
    }

    /// One frame of the place. Parallel filter chains use a common index.
    #[allow(clippy::needless_range_loop)]
    pub(crate) fn tick_on(&mut self, step: Option<usize>) -> PlaceFrame {
        if let Some(reading) = &mut self.reading {
            return reading.tick(step);
        }
        let mut direct = [0.0f32; 2];
        let mut send = [0.0f32; 2];

        if self.now.rain > 0.0 {
            for side in 0..2 {
                let bed = self.rain_high[side].tick(self.rain[side].tick()).high;
                let bed = self.rain_low[side].tick(bed).low;
                let drop = self.drop_ring[side].tick(self.drop_hit[side]).band;
                self.drop_hit[side] = 0.0;
                direct[side] += self.rain_gain * (RAIN_GAIN * bed + RAIN_DROP_GAIN * drop);
            }
        }
        if self.now.air > 0.0 {
            for side in 0..2 {
                let band = self.air_band[side].tick(self.air[side].tick()).band;
                direct[side] += self.air_gain * AIR_GAIN * band;
            }
        }
        if self.now.fire > 0.0 {
            let spark = self.crackle.white();
            for side in 0..2 {
                let roar = self.roar_low[side].tick(self.roar[side].tick()).low;
                let crackle = self.crackle_band[side]
                    .tick(spark * self.crackle_level[side])
                    .band;
                self.crackle_level[side] *= self.crackle_decay;
                direct[side] += self.now.fire * self.flicker * FIRE_ROAR_GAIN * roar
                    + FIRE_CRACKLE_GAIN * crackle;
            }
        }
        // Drips and birds share the pool. A level sets how often they come,
        // not how loud, and the pool is always heard out: a texture that
        // fades away lets its last chirp ring.
        for chirp in &mut self.chirps {
            let (left, right) = chirp.tick();
            direct[0] += CHIRP_DIRECT * left;
            direct[1] += CHIRP_DIRECT * right;
            send[0] += CHIRP_SEND * left;
            send[1] += CHIRP_SEND * right;
        }

        PlaceFrame {
            direct: (direct[0], direct[1]),
            send: (send[0], send[1]),
        }
    }
}

#[derive(Default)]
struct Ring {
    tone: Tone,
    delay: u32,
    gain: f32,
    slope: f32,
    bend: f32,
    decay: f32,
}

impl Ring {
    fn strike(&mut self, rate: f32, hz: f32, gain: f32, delay: f32, seconds: f32, bend: f32) {
        *self = Self {
            tone: Tone::new((hz / rate).min(0.42)),
            delay: (rate * delay) as u32,
            gain,
            slope: 0.0,
            bend: bend / rate,
            decay: 1.0 - 4.0 / (rate * seconds),
        };
    }

    fn idle(&self) -> bool {
        self.gain < 0.00001
    }

    fn tick(&mut self, attack: f32) -> f32 {
        if self.delay != 0 {
            self.delay -= 1;
            return 0.0;
        }
        if self.idle() {
            return 0.0;
        }
        self.slope += (1.0 - self.slope) * attack;
        self.gain *= self.decay;
        self.tone.step *= 1.0 + self.bend;
        self.tone.tick() * self.slope * self.gain
    }
}

struct ReadingPlace {
    scene: Scene,
    #[cfg(feature = "reading-sketch")]
    alternate: bool,
    #[cfg(feature = "reading-sketch")]
    no_place: bool,
    noise: Noise,
    rng: Rng,
    rate: f32,
    target: f32,
    intensity: f32,
    beat_level: usize,
    low: f32,
    soft: f32,
    cycles: [f32; 2],
    hum: [Tone; 2],
    rings: [Ring; 4],
    next_spill: u32,
}

impl ReadingPlace {
    fn new(scene: Scene, seed: u64, rate: f32, intensity: f32) -> Self {
        let mut rng = Rng::new(seed ^ 0x86F8_C8AA_83E2_D573);
        Self {
            scene,
            #[cfg(feature = "reading-sketch")]
            alternate: false,
            #[cfg(feature = "reading-sketch")]
            no_place: false,
            noise: Noise::new(&mut rng),
            rng,
            rate,
            target: intensity,
            intensity,
            beat_level: (4.0 * intensity).round() as usize,
            low: 0.0,
            soft: 0.0,
            cycles: [0.0, 0.37],
            hum: [Tone::new(109.0 / rate), Tone::new(163.0 / rate)],
            rings: Default::default(),
            next_spill: (rate * 2.4).max(1.0) as u32,
        }
    }

    fn tick(&mut self, step: Option<usize>) -> PlaceFrame {
        #[cfg(feature = "reading-sketch")]
        if self.no_place {
            return PlaceFrame {
                direct: (0.0, 0.0),
                send: (0.0, 0.0),
            };
        }
        #[cfg(feature = "reading-sketch")]
        let alternate = self.alternate;
        #[cfg(not(feature = "reading-sketch"))]
        let alternate = false;
        let rate = self.rate;
        self.intensity += (self.target - self.intensity) * (4.0 / rate);
        let level = self.intensity;
        let raw = self.noise.white();
        let (body, room, colour, gain) = match self.scene {
            Scene::Train => {
                if let Some(step) = step {
                    if step.is_multiple_of(4) {
                        self.beat_level = (4.0 * self.target).round() as usize;
                    }
                    let spacing = [8, 8, 4, 4, 2][self.beat_level];
                    if step.is_multiple_of(spacing) {
                        let gap = 0.081 - 0.033 * level;
                        let joints = if alternate { 0.70 } else { 1.0 };
                        self.rings[0].strike(
                            rate,
                            116.0 + 48.0 * level,
                            joints * 0.024,
                            0.0,
                            0.16,
                            -0.5,
                        );
                        self.rings[1].strike(
                            rate,
                            178.0 + 63.0 * level,
                            joints * 0.018,
                            gap,
                            0.13,
                            -0.4,
                        );
                    }
                }
                if self.spill(7.5, 14.0) {
                    let hz = self.rng.range(380.0, 540.0) as f32;
                    self.rings[2].strike(rate, hz, 0.012, 0.0, 0.91, -0.35);
                }
                self.low += ((620.0 + 380.0 * level) / rate) * (raw - self.low);
                ((0.15 + 0.045 * level) * self.low, 0.14, 0.11, 1.0)
            }
            Scene::Sousmarin => {
                let breath = self.cycle(0, 0.16 + 0.17 * level);
                let wash = self.cycle(1, 0.23);
                let exhale = triangle((breath - 0.42).max(0.0) / 0.58);
                if self.spill(0.16 - 0.07 * level, 0.61 - 0.30 * level) && exhale > 0.19 {
                    self.bubbles(0.010 + 0.006 * level, 240.0, 590.0);
                }
                self.low += ((3750.0 - 2150.0 * level) / rate) * (raw - self.low);
                self.soft += (370.0 / rate) * (self.low - self.soft);
                let surf = (0.15 - 0.055 * level) * triangle(wash) * self.soft;
                let breath = (0.109 + 0.068 * level) * exhale * exhale * (self.low - self.soft);
                let room = if alternate { 0.27 } else { 0.66 - 0.20 * level };
                (surf + breath, room, 0.27, 1.24 + 0.42 * level)
            }
            Scene::Laboratoire => {
                let slow = self.cycle(0, 0.23 + 0.21 * level);
                let next = self.cycles[1];
                let fast = self.cycle(1, 0.41 + 0.48 * level);
                if fast < next {
                    self.bubbles(0.014 + 0.008 * level, 132.0, 264.0);
                }
                if self.spill(2.0 - 1.25 * level, 4.4 - 2.3 * level) {
                    let hz = self.rng.range(610.0, 915.0) as f32;
                    let glass = if alternate { 0.62 } else { 1.0 };
                    self.rings[2].strike(rate, hz, glass * 0.014, 0.0, 0.34, -0.01);
                    self.rings[3].strike(rate, hz * 1.39, glass * 0.009, 0.034, 0.19, -0.02);
                }
                self.low += (2200.0 / rate) * (raw - self.low);
                let sparks = triangle(((slow - 0.76).max(0.0) / 0.12).min(1.0));
                let hum = (0.017 + 0.009 * triangle(slow)) * self.hum[0].tick()
                    + (0.004 + 0.006 * triangle(fast)) * self.hum[1].tick();
                (hum + 0.04 * sparks * sparks * self.low, 0.24, 0.32, 0.59)
            }
            _ => unreachable!("only reading places have a reading texture"),
        };
        let [a, b, c, d] = self.rings.each_mut().map(|ring| ring.tick(430.0 / rate));
        let dry = gain * (body + a + b + c + d);
        let side = (gain * colour) * (a - b + c - d);
        PlaceFrame {
            direct: (dry + side, dry - side),
            send: (room * (dry - side), room * (dry + side)),
        }
    }

    fn spill(&mut self, min: f32, max: f32) -> bool {
        self.next_spill -= 1;
        if self.next_spill != 0 {
            return false;
        }
        self.next_spill =
            (self.rng.range(f64::from(min), f64::from(max)) as f32 * self.rate).max(1.0) as u32;
        true
    }

    fn cycle(&mut self, index: usize, hz: f32) -> f32 {
        let phase = self.cycles[index] + hz / self.rate;
        self.cycles[index] = if phase < 1.0 { phase } else { phase - 1.0 };
        self.cycles[index]
    }

    fn bubbles(&mut self, gain: f32, low: f64, high: f64) {
        // The lab needs its other two slots for glass. Underwater, any
        // free slot can join a cluster, but a new bubble never cuts a tail.
        let count = if self.scene == Scene::Sousmarin { 4 } else { 2 };
        let mut idle = self.rings[..count].iter_mut().filter(|ring| ring.idle());
        for index in 0..2 {
            let hz = self.rng.range(low, high) as f32;
            if let Some(ring) = idle.next() {
                ring.strike(self.rate, hz, gain, 0.055 * index as f32, 0.22, 1.9);
            }
        }
    }
}

/// The filtered air and sine chirps of a cue have their own noise stream;
/// playing a cue must never advance the weather's state.
pub(crate) struct CueTexture {
    noise: Pink,
    filter: Filter,
    phase: [f32; 2],
    step: (f32, f32),
    tone_gain: f32,
    noise_gain: f32,
}

impl CueTexture {
    pub(crate) fn new(
        rng: &mut Rng,
        rate: f32,
        hz: (f32, f32),
        tone_gain: f32,
        noise_gain: f32,
    ) -> Self {
        Self {
            noise: Pink::new(rng),
            filter: Filter::new((hz.0 + hz.1) / 2.0, 0.8, rate),
            phase: [0.0; 2],
            step: (hz.0 / rate, (hz.1 - hz.0) / rate),
            tone_gain,
            noise_gain,
        }
    }

    pub(crate) fn tick(&mut self, into: f32) -> f32 {
        let mut out = 0.0;
        if self.tone_gain != 0.0 {
            let step = self.step.0 + into * self.step.1;
            for (phase, ratio) in self.phase.iter_mut().zip([1.0, 2.41]) {
                *phase = (*phase + step * ratio).fract();
            }
            out +=
                self.tone_gain * ((self.phase[0] * TAU).sin() + 0.24 * (self.phase[1] * TAU).sin());
        }
        if self.noise_gain != 0.0 {
            out += self.noise_gain * self.filter.tick(self.noise.tick()).band;
        }
        out
    }
}

/// A reading scene changes the two signals sent to the mix, not the
/// levels held by a control tick. Old drops and sparks remain in the
/// outgoing signal until the last frame of the overlap.
pub(crate) struct PlaceFade {
    outgoing: PlaceSound,
    frames: u32,
    elapsed: u32,
}

impl PlaceFade {
    pub(crate) fn new(outgoing: PlaceSound, frames: u32) -> Self {
        Self {
            outgoing,
            frames,
            elapsed: 0,
        }
    }

    pub(crate) fn control(&mut self, dt: f64) {
        self.outgoing.control(dt);
    }

    pub(crate) fn enter(&self) -> f32 {
        self.elapsed as f32 / self.frames as f32
    }

    pub(crate) fn has_reading_place(&self) -> bool {
        self.outgoing.has_reading_place()
    }

    pub(crate) fn train(&self) -> bool {
        self.outgoing.train()
    }

    pub(crate) fn blend(&mut self, incoming: PlaceFrame, step: Option<usize>) -> PlaceFrame {
        let old = self.outgoing.tick_on(step);
        let enter = self.enter();
        let mix = |(l, r), (a, b)| (l * (1.0 - enter) + a * enter, r * (1.0 - enter) + b * enter);
        self.elapsed += 1;
        PlaceFrame {
            direct: mix(old.direct, incoming.direct),
            send: mix(old.send, incoming.send),
        }
    }

    pub(crate) fn done(&self) -> bool {
        self.elapsed == self.frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// RMS and peak of the direct signal, and RMS of the send, over
    /// `seconds` of a place heard alone.
    fn hear(place: Place, seconds: usize) -> (f32, f32, f32) {
        let mut sound = PlaceSound::new(Rng::new(5), RATE, place);
        let frames = seconds * RATE as usize;
        let (mut energy, mut peak, mut sent) = (0.0f64, 0.0f32, 0.0f64);
        for frame in 0..frames {
            if frame % 32 == 0 {
                sound.control(32.0 / RATE);
            }
            let out = sound.tick();
            for sample in [out.direct.0, out.direct.1] {
                assert!(sample.is_finite());
                energy += f64::from(sample * sample);
                peak = peak.max(sample.abs());
            }
            sent += f64::from(out.send.0 * out.send.0 + out.send.1 * out.send.1);
        }
        let rms = |sum: f64| (sum / (frames * 2) as f64).sqrt() as f32;
        (rms(energy), peak, rms(sent))
    }

    fn only(set: impl Fn(&mut Place)) -> Place {
        let mut place = Place::NONE;
        set(&mut place);
        place
    }

    #[test]
    fn underwater_bubbles_leave_the_previous_cluster_to_decay() {
        // At level 5, a cluster can start 90 ms after the preceding one.
        let mut close = ReadingPlace::new(Scene::Sousmarin, 7, RATE as f32, 1.0);
        let mut alone = ReadingPlace::new(Scene::Sousmarin, 7, RATE as f32, 1.0);
        for bed in [&mut close, &mut alone] {
            bed.bubbles(0.016, 240.0, 590.0);
            for _ in 0..(RATE * 0.09) as u32 {
                for ring in &mut bed.rings {
                    ring.tick(430.0 / RATE as f32);
                }
            }
        }
        close.bubbles(0.016, 240.0, 590.0);
        let mut tail = 0.0_f32;
        let mut extra = 0.0_f32;
        for _ in 0..(RATE * 0.1) as u32 {
            for index in 0..4 {
                let a = close.rings[index].tick(430.0 / RATE as f32);
                let b = alone.rings[index].tick(430.0 / RATE as f32);
                if index < 2 {
                    tail = tail.max(b.abs());
                    assert_eq!(a.to_bits(), b.to_bits());
                } else {
                    extra = extra.max(a.abs());
                }
            }
        }
        assert!(tail > 0.001 && extra > 0.001);
    }

    #[test]
    fn a_reading_scene_fades_the_decor_send_and_direct_signal_to_zero() {
        let place = Place {
            rain: 0.6,
            air: 0.3,
            fire: 0.5,
            ..Place::NONE
        };
        let make = || {
            let mut bed = PlaceSound::new(Rng::new(5), RATE, place);
            for i in 0..48_000 {
                if i % 32 == 0 {
                    bed.control(32.0 / RATE);
                }
                bed.tick();
            }
            bed.drip(0.7, 0.0);
            bed
        };
        let mut witness = make();
        let mut fade = PlaceFade::new(make(), 2400);
        let mut empty = PlaceSound::new(Rng::new(7), RATE, Place::NONE);
        for frame in 0..2400 {
            if frame % 32 == 0 {
                witness.control(32.0 / RATE);
                fade.control(32.0 / RATE);
            }
            let source = witness.tick();
            let mixed = fade.blend(empty.tick(), None);
            if frame == 0 || frame == 2399 {
                let left = 1.0 - frame as f32 / 2400.0;
                assert_eq!(
                    mixed.direct,
                    (source.direct.0 * left, source.direct.1 * left)
                );
                assert_eq!(mixed.send, (source.send.0 * left, source.send.1 * left));
                if frame == 2399 {
                    assert!(source.direct.0.abs() > 0.0001 && source.send.0.abs() > 0.0001);
                    println!(
                        "Last decor frame: dry {:.8} from {:.6}; wet send {:.8} from {:.6}",
                        mixed.direct.0, source.direct.0, mixed.send.0, source.send.0
                    );
                }
            }
        }
        assert!(fade.done());
        let rest = empty.tick();
        assert_eq!((rest.direct, rest.send), ((0.0, 0.0), (0.0, 0.0)));
    }

    #[test]
    fn nowhere_is_silent() {
        assert_eq!(hear(Place::NONE, 5), (0.0, 0.0, 0.0));
    }

    #[test]
    fn each_texture_sits_under_the_music() {
        // The music's own level is an RMS of about 0.12.
        let textures: [(&str, Place); 5] = [
            ("rain", only(|p| p.rain = 1.0)),
            ("air", only(|p| p.air = 1.0)),
            ("fire", only(|p| p.fire = 1.0)),
            ("drips", only(|p| p.drips = 1.0)),
            ("birds", only(|p| p.birds = 1.0)),
        ];
        for (name, place) in textures {
            let (rms, peak, sent) = hear(place, 60);
            println!("{name}: rms {rms:.4}, peak {peak:.3}, send rms {sent:.4}");
            assert!(rms > 0.0005, "{name} is inaudible: {rms}");
            assert!(rms < 0.05, "{name} drowns the music: {rms}");
            assert!(peak < 0.3, "{name} peaks at {peak}");
        }
    }

    #[test]
    fn a_texture_fades_in_and_out_rather_than_switching() {
        let mut sound = PlaceSound::new(Rng::new(5), RATE, Place::NONE);
        let loudest_over = |sound: &mut PlaceSound, seconds: f64| {
            let mut peak = 0.0f32;
            for frame in 0..(seconds * RATE) as usize {
                if frame % 32 == 0 {
                    sound.control(32.0 / RATE);
                }
                let out = sound.tick();
                peak = peak.max(out.direct.0.abs());
            }
            peak
        };
        sound.set(only(|p| p.rain = 1.0));
        let first = loudest_over(&mut sound, 0.2);
        let settled = {
            loudest_over(&mut sound, 20.0);
            loudest_over(&mut sound, 2.0)
        };
        assert!(first < settled * 0.3, "first {first}, settled {settled}");
        sound.set(Place::NONE);
        loudest_over(&mut sound, 60.0);
        assert_eq!(loudest_over(&mut sound, 1.0), 0.0);
    }
}
