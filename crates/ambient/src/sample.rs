//! Recorded sound: a sample, and a pool of voices that play samples back.
//!
//! Synthesis cannot make a struck tine or a snare drum sound like the real
//! thing; a recording can. A [`Sample`] is one recorded note or hit, and a
//! [`Sampler`] plays samples at any pitch by reading them faster or
//! slower, which is how one recorded note serves its neighbours on the
//! keyboard.
//!
//! Everything is allocated when the sampler is built. Playing a note is
//! writing a few numbers into a voice that was already there.

/// One recorded sound, mono.
pub(crate) struct Sample {
    frames: Box<[f32]>,
    /// The rate it was recorded at, in frames per second.
    rate: f64,
}

impl Sample {
    /// Reads a 16-bit PCM WAV file. Two channels are mixed down to one.
    pub(crate) fn from_wav(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err("not a WAV file");
        }
        let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let u32_at = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let (mut channels, mut rate) = (0usize, 0u32);
        let mut at = 12;
        while at + 8 <= bytes.len() {
            let size = u32_at(at + 4) as usize;
            let body = at + 8;
            let end = (body + size).min(bytes.len());
            match &bytes[at..at + 4] {
                b"fmt " if size >= 16 && end - body >= 16 => {
                    if u16_at(body) != 1 || u16_at(body + 14) != 16 {
                        return Err("only 16-bit PCM is read");
                    }
                    channels = usize::from(u16_at(body + 2));
                    rate = u32_at(body + 4);
                }
                b"data" => {
                    if !(1..=2).contains(&channels) || rate == 0 {
                        return Err("no usable format before the data");
                    }
                    let frames = bytes[body..end]
                        .chunks_exact(2 * channels)
                        .map(|frame| {
                            let sum: i32 = frame
                                .chunks_exact(2)
                                .map(|s| i32::from(i16::from_le_bytes([s[0], s[1]])))
                                .sum();
                            sum as f32 / (32_768.0 * channels as f32)
                        })
                        .collect();
                    return Ok(Self {
                        frames,
                        rate: f64::from(rate),
                    });
                }
                _ => {}
            }
            at = body + size + (size & 1);
        }
        Err("no audio data")
    }

    /// How long it lasts, in seconds.
    pub(crate) fn seconds(&self) -> f64 {
        self.frames.len() as f64 / self.rate
    }

    /// The rate it was recorded at, in frames per second.
    pub(crate) fn rate(&self) -> f64 {
        self.rate
    }

    /// Its frames, one after another.
    pub(crate) fn frames(&self) -> &[f32] {
        &self.frames
    }

    #[cfg(test)]
    pub(crate) fn from_frames(frames: Vec<f32>, rate: f64) -> Self {
        Self {
            frames: frames.into_boxed_slice(),
            rate,
        }
    }

    /// The sound at a fractional position, read through a curve that
    /// passes through the four nearest frames (a Hermite spline). Silence
    /// outside the recording.
    pub(crate) fn at(&self, position: f64) -> f32 {
        let whole = position as usize;
        let t = (position - whole as f64) as f32;
        let frame = |index: isize| -> f32 {
            usize::try_from(index)
                .ok()
                .and_then(|index| self.frames.get(index))
                .copied()
                .unwrap_or(0.0)
        };
        let base = whole as isize;
        let (a, b, c, d) = (
            frame(base - 1),
            frame(base),
            frame(base + 1),
            frame(base + 2),
        );
        let c1 = 0.5 * (c - a);
        let c2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
        let c3 = 0.5 * (d - a) + 1.5 * (b - c);
        ((c3 * t + c2) * t + c1) * t + b
    }
}

/// One note to play.
pub(crate) struct Hit {
    /// Which sample of the bank.
    pub sample: usize,
    /// How much faster than recorded to read it: `2` is an octave up.
    pub speed: f64,
    pub gain: f32,
    /// `-1` hard left, `1` hard right.
    pub pan: f32,
    /// Seconds to wait before sounding.
    pub late: f64,
    /// Seconds to hold before letting go; a sample that ends first simply
    /// ends.
    pub hold: f64,
    /// Seconds for the sound to die away once let go.
    pub release: f64,
    /// Seconds into the recording to start from.
    pub from: f64,
    /// Seconds the note takes to come in, and `0` for at once: a note
    /// that starts inside a recording clicks wherever the sound is not
    /// at rest, unless it is given a moment.
    pub rise: f64,
    /// Whether the note is read backwards: the stretch a note read
    /// forwards would have played before it was let go, its last frame
    /// first.
    pub backwards: bool,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    sample: usize,
    position: f64,
    step: f64,
    delay: u32,
    hold: u32,
    level: f32,
    /// Per-frame multiplier of `level` once the note is let go.
    fade: f32,
    left: f32,
    right: f32,
    /// How much of a note that takes a moment to come in is there, and
    /// how much more of it is each frame. Most are all there at once.
    risen: f32,
    rise: f32,
}

const VOICES: usize = u32::BITS as usize;

pub(crate) struct Sampler {
    /// The recordings, shared by every sampler made from this one.
    bank: std::sync::Arc<Vec<Sample>>,
    voices: [Voice; VOICES],
    active: u32,
    sample_rate: f64,
}

impl Sampler {
    pub(crate) fn new(bank: Vec<Sample>, sample_rate: f64) -> Self {
        Self {
            bank: std::sync::Arc::new(bank),
            voices: [Voice::default(); VOICES],
            active: 0,
            sample_rate,
        }
    }

    /// A sampler of recordings that are kept elsewhere too. Nothing is
    /// decoded or copied.
    pub(crate) fn sharing(bank: std::sync::Arc<Vec<Sample>>, sample_rate: f64) -> Self {
        Self {
            bank,
            voices: [Voice::default(); VOICES],
            active: 0,
            sample_rate,
        }
    }

    /// Another sampler of the same recordings, with notes of its own.
    /// Nothing is decoded or copied.
    pub(crate) fn another(&self) -> Self {
        Self {
            bank: self.bank.clone(),
            voices: [Voice::default(); VOICES],
            active: 0,
            sample_rate: self.sample_rate,
        }
    }

    /// Starts a note. If every voice is busy the quietest one is taken.
    pub(crate) fn play(&mut self, hit: &Hit) {
        let Some(sample) = self.bank.get(hit.sample) else {
            return;
        };
        let slot = self.active.trailing_ones() as usize;
        let slot = if slot < VOICES {
            slot
        } else {
            (0..VOICES)
                .min_by(|a, b| self.voices[*a].level.total_cmp(&self.voices[*b].level))
                .unwrap_or(0)
        };
        self.active |= 1 << slot;
        let angle = (hit.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let frames = |seconds: f64| (seconds.max(0.0) * self.sample_rate) as u32;
        self.voices[slot] = Voice {
            sample: hit.sample,
            // Read backwards, a note starts where it would have got to
            // by the time it was let go, and comes back from there.
            position: if hit.backwards {
                (hit.from.max(0.0) + (hit.hold + hit.release).max(0.0) * hit.speed) * sample.rate
            } else {
                hit.from.max(0.0) * sample.rate
            },
            step: if hit.backwards {
                -hit.speed * sample.rate / self.sample_rate
            } else {
                hit.speed * sample.rate / self.sample_rate
            },
            delay: frames(hit.late),
            hold: frames(hit.hold),
            level: hit.gain,
            // Down by 60 dB over the release.
            fade: 0.001f64.powf(1.0 / (hit.release.max(0.005) * self.sample_rate)) as f32,
            left: angle.cos(),
            right: angle.sin(),
            risen: if hit.rise > 0.0 { 0.0 } else { 1.0 },
            rise: (1.0 / (hit.rise.max(1e-6) * self.sample_rate)) as f32,
        };
    }

    /// One frame of everything playing. `drift` bends every pitch by that
    /// ratio, for the slow wobble of a tape.
    pub(crate) fn tick(&mut self, drift: f64) -> (f32, f32) {
        self.tick_voices::<true>(drift)
    }

    pub(crate) fn advance(&mut self, drift: f64) {
        self.tick_voices::<false>(drift);
    }

    fn tick_voices<const AUDIBLE: bool>(&mut self, drift: f64) -> (f32, f32) {
        let (mut left, mut right) = (0.0f32, 0.0f32);
        let mut active = self.active;
        // Slot order is part of the sum: leaving holes must not reorder notes.
        while active != 0 {
            let index = active.trailing_zeros() as usize;
            active &= active - 1;
            let voice = &mut self.voices[index];
            if voice.delay > 0 {
                voice.delay -= 1;
                continue;
            }
            let sample = &self.bank[voice.sample];
            let rising = voice.risen < 1.0;
            if rising {
                voice.risen += voice.rise;
            }
            if AUDIBLE {
                let value = sample.at(voice.position) * voice.level;
                let value = if rising {
                    value * voice.risen.min(1.0)
                } else {
                    value
                };
                left += value * voice.left;
                right += value * voice.right;
            }
            voice.position += voice.step * drift;
            if voice.hold > 0 {
                voice.hold -= 1;
            } else {
                voice.level *= voice.fade;
            }
            // A note is over where its recording is, at whichever end
            // it is read towards.
            let over = if voice.step < 0.0 {
                voice.position < 0.0
            } else {
                voice.position >= sample.frames.len() as f64
            };
            if over || voice.level < 1e-5 {
                self.active &= !(1 << index);
            }
        }
        (left, right)
    }
}

/// The bytes of a WAV file of 16-bit PCM, for the tests that need a
/// recording: its rate, its channels, and its samples one after another.
#[cfg(test)]
pub(crate) fn wav_bytes(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut bytes = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(channels.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * 2 * u32::from(channels)).to_le_bytes());
    bytes.extend((2 * channels).to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(data);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(channels: u16, samples: &[i16]) -> Vec<u8> {
        wav_bytes(44_100, channels, samples)
    }

    #[test]
    fn a_wav_file_is_read_and_two_channels_become_one() {
        let mono = Sample::from_wav(&wav(1, &[16_384, -16_384])).unwrap();
        assert_eq!(&*mono.frames, &[0.5, -0.5]);
        assert_eq!(mono.rate, 44_100.0);
        let stereo = Sample::from_wav(&wav(2, &[16_384, 0, 0, -16_384])).unwrap();
        assert_eq!(&*stereo.frames, &[0.25, -0.25]);
        assert!(Sample::from_wav(b"not a wav file at all").is_err());
    }

    /// Zero crossings, rising, in what the sampler plays for one second.
    fn pitch_of(speed: f64) -> usize {
        let rate = 48_000.0;
        // Two seconds of a 200 Hz sine recorded at the playback rate.
        let frames = (0..96_000)
            .map(|i| (i as f32 * 200.0 / 48_000.0 * std::f32::consts::TAU).sin())
            .collect();
        let mut sampler = Sampler::new(vec![Sample::from_frames(frames, rate)], rate);
        sampler.play(&Hit {
            sample: 0,
            speed,
            gain: 1.0,
            pan: 0.0,
            late: 0.0,
            hold: 10.0,
            release: 0.1,
            from: 0.0,
            rise: 0.0,
            backwards: false,
        });
        let mut crossings = 0;
        let mut before = 0.0f32;
        for _ in 0..48_000 {
            let (left, _) = sampler.tick(1.0);
            if before <= 0.0 && left > 0.0 {
                crossings += 1;
            }
            before = left;
        }
        crossings
    }

    #[test]
    fn reading_a_sample_faster_raises_its_pitch_in_proportion() {
        assert!((199..=201).contains(&pitch_of(1.0)));
        assert!((299..=301).contains(&pitch_of(1.5)));
        // An octave up reads the two seconds in one.
        assert!((399..=401).contains(&pitch_of(2.0)));
    }

    #[test]
    fn a_note_waits_holds_then_dies_away_and_frees_its_voice() {
        let rate = 1_000.0;
        let mut sampler = Sampler::new(vec![Sample::from_frames(vec![1.0; 5_000], rate)], rate);
        sampler.play(&Hit {
            sample: 0,
            speed: 1.0,
            gain: 0.5,
            pan: 0.0,
            late: 0.1,
            hold: 0.2,
            release: 0.1,
            from: 0.0,
            rise: 0.0,
            backwards: false,
        });
        let heard: Vec<f32> = (0..1_000).map(|_| sampler.tick(1.0).0).collect();
        assert!(heard[..100].iter().all(|s| *s == 0.0));
        assert!(heard[110..290].iter().all(|s| *s > 0.3));
        // The release takes the note 60 dB down in 0.1 s; the voice is freed a
        // little lower still.
        assert!(heard[500..].iter().all(|s| *s == 0.0));
        assert_eq!(sampler.active, 0);
    }

    #[test]
    fn a_note_may_start_inside_a_recording_and_comes_in_over_a_moment() {
        let rate = 1_000.0;
        // A second of nothing, then a second at full level.
        let mut frames = vec![0.0; 1_000];
        frames.extend(vec![1.0; 1_000]);
        let mut sampler = Sampler::new(vec![Sample::from_frames(frames, rate)], rate);
        let hit = |from: f64, rise: f64| Hit {
            sample: 0,
            speed: 1.0,
            gain: 1.0,
            pan: -1.0,
            late: 0.0,
            hold: 5.0,
            release: 0.1,
            from,
            rise,
            backwards: false,
        };
        // From where the recording starts, it is played as it was made:
        // its silence first, and its sound all at once.
        sampler.play(&hit(0.0, 0.0));
        let whole: Vec<f32> = (0..1_200).map(|_| sampler.tick(1.0).0).collect();
        assert!(whole[..999].iter().all(|s| *s == 0.0));
        assert!(whole[1_001..].iter().all(|s| *s == 1.0));
        // From inside it, the sound is there from the first frame. Given
        // three thousandths of a second to come in, no frame jumps to
        // full level; given none, the first does.
        let mut sampler = sampler.another();
        sampler.play(&hit(1.5, 0.003));
        let inside: Vec<f32> = (0..600).map(|_| sampler.tick(1.0).0).collect();
        assert!(inside[0] > 0.0 && inside[0] < 0.5, "{}", inside[0]);
        assert!(inside[..10].windows(2).all(|pair| pair[1] >= pair[0]));
        assert!(inside[5..499].iter().all(|s| *s == 1.0));
        // And it ends where the recording ends.
        assert!(inside[502..].iter().all(|s| *s == 0.0));
        sampler.play(&hit(1.5, 0.0));
        assert_eq!(sampler.tick(1.0).0, 1.0);
        // Past the end of it there is nothing to play.
        let mut sampler = sampler.another();
        sampler.play(&hit(7.0, 0.0));
        assert!((0..100).all(|_| sampler.tick(1.0) == (0.0, 0.0)));
    }

    #[test]
    fn a_note_read_backwards_is_the_same_stretch_last_frame_first() {
        let rate = 1_000.0;
        // Two seconds that climb, so that every frame is told apart.
        let frames: Vec<f32> = (0..2_000).map(|frame| frame as f32 / 2_000.0).collect();
        let sampler = Sampler::new(vec![Sample::from_frames(frames.clone(), rate)], rate);
        let heard = |backwards: bool, from: f64, speed: f64| -> Vec<f32> {
            let mut sampler = sampler.another();
            sampler.play(&Hit {
                sample: 0,
                speed,
                gain: 1.0,
                pan: -1.0,
                late: 0.0,
                hold: 0.3,
                release: 0.005,
                from,
                rise: 0.0,
                backwards,
            });
            (0..300).map(|_| sampler.tick(1.0).0).collect()
        };
        // Forwards from half a second in, it is frames 500 to 800.
        let forwards = heard(false, 0.5, 1.0);
        assert!((forwards[0] - frames[500]).abs() < 1e-6);
        assert!((forwards[299] - frames[799]).abs() < 1e-6);
        // Backwards, it starts where that note was let go and comes
        // back to where it started.
        let backwards = heard(true, 0.5, 1.0);
        assert!(
            (backwards[0] - frames[805]).abs() < 1e-6,
            "{}",
            backwards[0]
        );
        assert!((backwards[200] - frames[605]).abs() < 1e-6);
        assert!(backwards.windows(2).all(|pair| pair[1] < pair[0]));
        // Twice as fast, it comes back from twice as far.
        let fast = heard(true, 0.5, 2.0);
        assert!((fast[0] - frames[1_110]).abs() < 1e-6, "{}", fast[0]);
        // Read back past where the recording starts, it is over.
        let mut early = sampler.another();
        early.play(&Hit {
            sample: 0,
            speed: 1.0,
            gain: 1.0,
            pan: -1.0,
            late: 0.0,
            hold: 0.1,
            release: 5.0,
            from: 0.0,
            rise: 0.0,
            backwards: true,
        });
        let all: Vec<f32> = (0..6_000).map(|_| early.tick(1.0).0).collect();
        assert!(all[5_200..].iter().all(|s| *s == 0.0));
        assert_eq!(early.active, 0);
    }

    #[test]
    fn when_every_voice_is_busy_the_quietest_gives_way() {
        let rate = 1_000.0;
        let mut sampler = Sampler::new(vec![Sample::from_frames(vec![1.0; 9_000], rate)], rate);
        let hit = |gain: f32| Hit {
            sample: 0,
            speed: 1.0,
            gain,
            pan: 0.0,
            late: 0.0,
            hold: 5.0,
            release: 0.1,
            from: 0.0,
            rise: 0.0,
            backwards: false,
        };
        sampler.play(&hit(0.01));
        for _ in 1..VOICES {
            sampler.play(&hit(0.5));
        }
        sampler.play(&hit(0.7));
        assert!(sampler.voices.iter().all(|voice| voice.level >= 0.5));
    }
}
