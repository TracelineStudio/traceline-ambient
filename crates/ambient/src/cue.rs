//! Short reading cues, mixed independently of the music and its weather.

use crate::{
    dsp::{triangle, Filter, Noise, Tone},
    groove::Drum,
    machines::Box1,
    place::CueTexture,
    rng::Rng,
    Atmosphere, DrumKit,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundEvent {
    Battement,
    PluieDebut,
    PluieFin,
    Cloche,
    Craquement,
    Porte,
    Pas,
    Alarme,
    Aiguillage,
    Trompe,
    Plongeon,
    Bulles,
    Arc,
}

impl SoundEvent {
    pub const NAMED: [(&'static str, Self); 13] = [
        ("battement", Self::Battement),
        ("pluie_debut", Self::PluieDebut),
        ("pluie_fin", Self::PluieFin),
        ("cloche", Self::Cloche),
        ("craquement", Self::Craquement),
        ("porte", Self::Porte),
        ("pas", Self::Pas),
        ("alarme", Self::Alarme),
        ("aiguillage", Self::Aiguillage),
        ("trompe", Self::Trompe),
        ("plongeon", Self::Plongeon),
        ("bulles", Self::Bulles),
        ("arc", Self::Arc),
    ];

    pub fn named(name: &str) -> Option<Self> {
        Self::NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, event)| *event)
    }
}

struct Shape {
    seconds: f32,
    peak: f32,
    hz: f32,
    end_hz: f32,
    metal: f32,
    noise: f32,
    kick: f32,
    level: f32,
}

impl Shape {
    fn legacy(event: SoundEvent) -> Option<Self> {
        use SoundEvent::*;
        let (seconds, peak, hz, end_hz, metal, noise, kick, level) = match event {
            Battement => (0.32, 0.04, 55.0, 40.0, 0.0, 0.0, 0.90, 0.062),
            PluieDebut => (0.72, 0.76, 1950.0, 2450.0, 0.0, 1.0, 0.0, 0.056),
            PluieFin => (0.82, 0.08, 2350.0, 1150.0, 0.0, 1.0, 0.0, 0.056),
            Cloche => (0.95, 0.02, 440.0, 440.0, 0.76, 0.06, 0.0, 0.038),
            Craquement => (0.15, 0.04, 1600.0, 850.0, 0.10, 0.90, 0.0, 0.057),
            Porte => (0.58, 0.36, 210.0, 77.0, 0.24, 0.65, 0.23, 0.047),
            Pas => (0.23, 0.11, 265.0, 110.0, 0.0, 0.76, 0.26, 0.047),
            Alarme => (0.43, 0.13, 610.0, 870.0, 0.90, 0.05, 0.0, 0.035),
            _ => return None,
        };
        Some(Self {
            seconds,
            peak,
            hz,
            end_hz,
            metal,
            noise,
            kick,
            level,
        })
    }
}

struct ReadingCue {
    event: SoundEvent,
    tones: [Tone; 3],
    noise: Noise,
    filter: Filter,
}

impl ReadingCue {
    fn new(event: SoundEvent, rng: &mut Rng, rate: f32, brightness: f32) -> Self {
        use SoundEvent::*;
        let hz = match event {
            Aiguillage => [143.0, 181.0, 122.0],
            Trompe => [218.0, 277.0, 439.0],
            Plongeon => [187.0, 318.0, 460.0],
            Bulles => [268.0, 452.0, 613.0],
            Arc => [823.0, 1253.0, 1640.0],
            _ => unreachable!("legacy cues keep their own texture"),
        };
        let pitch = brightness * rng.range(0.94, 1.06) as f32;
        let filter = match event {
            Plongeon => 650.0,
            Arc => 1900.0,
            _ => 420.0,
        };
        Self {
            event,
            tones: hz.map(|hz| Tone::new(hz * pitch / rate)),
            noise: Noise::new(rng),
            filter: Filter::new(filter * pitch, 0.8, rate),
        }
    }

    fn seconds(&self) -> f32 {
        use SoundEvent::*;
        match self.event {
            Aiguillage => 0.46,
            Trompe => 1.05,
            Plongeon => 0.87,
            Bulles => 0.53,
            Arc => 0.34,
            _ => unreachable!(),
        }
    }

    fn tick(&mut self, t: f32) -> f32 {
        use SoundEvent::*;
        let pulse = |start: f32, width: f32, rise: f32| {
            let phase = ((t - start) / width).clamp(0.0, 1.0);
            let gain = (phase / rise).min((1.0 - phase) / (1.0 - rise));
            gain * gain
        };
        let tones = if self.event == Arc {
            [0.0; 3]
        } else {
            self.tones.each_mut().map(Tone::tick)
        };
        let mut noise = || self.filter.tick(self.noise.white());
        let cluster = |starts: [f32; 3], widths: [f32; 3]| {
            (0..3)
                .map(|i| pulse(starts[i], widths[i], 0.15) * tones[i])
                .sum::<f32>()
        };
        match self.event {
            Aiguillage => {
                0.032 * cluster([0.0, 0.21, 0.53], [0.29, 0.33, 0.43])
                    + 0.051 * noise().band * pulse(0.0, 0.59, 0.17)
            }
            Trompe => {
                0.027
                    * pulse(0.0, 1.0, 0.31)
                    * (0.61 * tones[0] + 0.32 * tones[1] + 0.09 * tones[2])
            }
            Plongeon => {
                0.055 * pulse(0.0, 0.5, 0.13) * noise().low
                    + 0.018 * cluster([0.14, 0.35, 0.57], [0.42, 0.40, 0.38])
            }
            Bulles => 0.023 * cluster([0.0, 0.25, 0.45], [0.49, 0.38, 0.48]),
            Arc => {
                0.075
                    * noise().band
                    * pulse(0.0, 1.0, 0.27)
                    * (0.55 + 0.45 * triangle((t * 6.7).fract()))
            }
            _ => unreachable!(),
        }
    }
}

struct Voice {
    drum: Box1,
    texture: CueTexture,
    reading: Option<ReadingCue>,
    age: u32,
    length: u32,
    peak: f32,
    level: f32,
    pan: f32,
}

impl Voice {
    fn tick(&mut self) -> [f32; 2] {
        if self.age == self.length {
            return [0.0; 2];
        }
        let t = self.age as f32 / self.length as f32;
        if let Some(reading) = &mut self.reading {
            let sample = reading.tick(t);
            self.age += 1;
            return [sample * (1.0 - self.pan), sample * (1.0 + self.pan)];
        }
        let slope = if t < self.peak {
            t / self.peak
        } else {
            (1.0 - t) / (1.0 - self.peak)
        };
        let gain = slope * slope * self.level;
        let sample = (self.drum.tick() + self.texture.tick(t)).clamp(-1.0, 1.0) * gain;
        self.age += 1;
        [sample * (1.0 - self.pan), sample * (1.0 + self.pan)]
    }
}

pub(crate) struct Cues {
    voices: [Voice; 4],
    rng: Rng,
    reading_rng: Rng,
    rate: f32,
}

impl Cues {
    pub(crate) fn new(rate: u32, seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0xD4EA_C129_EF73_A0E3);
        let rate = rate as f32;
        Self {
            voices: std::array::from_fn(|_| Voice {
                drum: Box1::new(Drum::Kick, &mut rng, rate),
                texture: CueTexture::new(&mut rng, rate, (100.0, 100.0), 0.0, 0.0),
                reading: None,
                age: 0,
                length: 0,
                peak: 0.0,
                level: 0.0,
                pan: 0.0,
            }),
            rng,
            reading_rng: Rng::new(seed ^ 0xC273_7957_2DF4_D02D),
            rate,
        }
    }

    pub(crate) fn trigger(&mut self, event: SoundEvent, atmosphere: Atmosphere) -> bool {
        let Some(voice) = self
            .voices
            .iter_mut()
            .find(|voice| voice.age == voice.length)
        else {
            return false;
        };
        let (brightness, _, space) = atmosphere.shading();
        let Some(shape) = Shape::legacy(event) else {
            let cue = ReadingCue::new(event, &mut self.reading_rng, self.rate, brightness);
            voice.age = 0;
            voice.length = (self.rate * cue.seconds() * (0.85 + 0.15 * space)) as u32;
            voice.pan = self.reading_rng.range(-0.15, 0.15) as f32 * space;
            voice.reading = Some(cue);
            return true;
        };
        voice.reading = None;
        let pitch = brightness * self.rng.range(0.94, 1.06) as f32;
        voice.texture = CueTexture::new(
            &mut self.rng,
            self.rate,
            (pitch * shape.hz, pitch * shape.end_hz),
            shape.metal,
            shape.noise,
        );
        voice.drum.play(shape.kick, 0.0, DrumKit::Deep);
        voice.age = 0;
        voice.length = (self.rate * shape.seconds * (0.85 + 0.15 * space)) as u32;
        voice.peak = shape.peak;
        voice.level = shape.level;
        voice.pan = self.rng.range(-0.15, 0.15) as f32 * space;
        true
    }

    pub(crate) fn mix(&mut self, out: &mut [f32; 2]) {
        let mut cue = [0.0f32; 2];
        for voice in &mut self.voices {
            let frame = voice.tick();
            cue[0] += frame[0];
            cue[1] += frame[1];
        }
        for (sample, added) in out.iter_mut().zip(cue) {
            if added != 0.0 {
                *sample = (*sample + added).clamp(-1.0, 1.0);
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        for voice in &mut self.voices {
            voice.age = voice.length;
        }
    }
}
