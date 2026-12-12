//! Place: where the music is heard — rain on a window, a fire, a cave.
//!
//! A [`Place`] is data, defined with the atmospheres: a level for each
//! texture. [`PlaceSound`] turns it into sound. Everything here is made of filtered noise and short sine
//! chirps, which is the material plain synthesis renders most believably:
//! rain *is* noise, where a piano is not.
//!
//! The textures are independent of the music. They share its clock, so they
//! are as reproducible as the notes, but they follow no key and no beat.
//!
//! Two kinds of output leave this module, because the textures do not all
//! sit in the same space. Rain, air and fire are close and dry: they go
//! straight to the listener. Drips and birdsong are small sounds in a large
//! space: most of them goes to the reverberation.

use crate::atmosphere::Place;
use crate::dsp::{Filter, Noise, Pink};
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

    /// One frame of the place.
    // Left and right run the same chain on parallel arrays: an index reads
    // more plainly than a five-way zip.
    #[allow(clippy::needless_range_loop)]
    pub(crate) fn tick(&mut self) -> PlaceFrame {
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

    pub(crate) fn blend(&mut self, incoming: PlaceFrame) -> PlaceFrame {
        let old = self.outgoing.tick();
        let enter = self.elapsed as f32 / self.frames as f32;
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
            let mixed = fade.blend(empty.tick());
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
