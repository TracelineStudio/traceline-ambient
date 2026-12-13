//! Short reading cues, mixed independently of the music and its weather.

use crate::{groove::Drum, machines::Box1, place::CueTexture, rng::Rng, Atmosphere, DrumKit};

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
}

impl SoundEvent {
    pub const NAMED: [(&'static str, Self); 8] = [
        ("battement", Self::Battement),
        ("pluie_debut", Self::PluieDebut),
        ("pluie_fin", Self::PluieFin),
        ("cloche", Self::Cloche),
        ("craquement", Self::Craquement),
        ("porte", Self::Porte),
        ("pas", Self::Pas),
        ("alarme", Self::Alarme),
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

impl From<SoundEvent> for Shape {
    fn from(event: SoundEvent) -> Self {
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
        };
        Self {
            seconds,
            peak,
            hz,
            end_hz,
            metal,
            noise,
            kick,
            level,
        }
    }
}

struct Voice {
    drum: Box1,
    texture: CueTexture,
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
                age: 0,
                length: 0,
                peak: 0.0,
                level: 0.0,
                pan: 0.0,
            }),
            rng,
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
        let shape = Shape::from(event);
        let (brightness, _, space) = atmosphere.shading();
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
