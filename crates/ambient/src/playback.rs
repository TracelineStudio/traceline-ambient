//! Live playback: the engine, sent to the default sound output.
//!
//! The engine is moved into the audio callback and lives there alone, so
//! the callback takes no lock and shares nothing with the rest of the
//! program but three atomics. It renders at the device's own sample rate:
//! the piece is cast for that rate rather than resampled to it.

use crate::atmosphere::FIELDS;
use crate::finish::{Finish, Finisher};
use crate::{AmbientConfig, AmbientEngine, Atmosphere, Deck, Heard, Piece, SoundBank};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, I24};
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Frames rendered per pass inside one callback. A device asking for more
/// is served in several passes, so the callback never allocates.
const PASS_FRAMES: usize = 2048;

/// How much audio the sound system is asked to take at a time, in seconds.
///
/// A sound system's own choice is a few milliseconds, which suits an
/// instrument played live and leaves almost no slack: if the audio thread
/// is held up for that long, by anything, the output skips. This music
/// has no use for a quick response, so it asks for five times more and
/// gets five times the slack.
const BUFFER_SECONDS: f64 = 0.025;

/// Places the callbacks' loads are counted in: one for each hundredth of
/// the time budget, and a last one for a callback that took all of it or
/// more, which is one the output had to wait for.
const LOAD_PLACES: usize = 101;

/// How hard the audio thread has been working: the share of its time
/// budget each callback used, where `1.0` is as long as the audio it
/// produced. See [`Player::load`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    /// How many callbacks have been counted.
    pub callbacks: u64,
    /// The average: what rendering costs.
    pub mean: f32,
    /// Ninety-nine callbacks in a hundred used no more than this, to the
    /// nearest hundredth: how far the cost wanders.
    pub usual: f32,
    /// The single worst callback. One late wake-up of the audio thread
    /// sets it, whatever the engine was doing: on a busy machine it says
    /// more about the machine than about the music.
    pub worst: f32,
    /// How many callbacks took their whole budget or more. Each is a
    /// moment the output may have skipped.
    pub late: u64,
}

/// Seconds for a volume change to settle, so that none of them clicks.
const VOLUME_GLIDE_SECONDS: f64 = 0.03;

/// What [`Shared::go_to`] holds when no section is asked for.
const NOWHERE: u32 = u32::MAX;

/// What [`Shared::place`] holds for a piece with no sections.
const NO_PLACE: u64 = u64::MAX;

/// A section and a step as one number, for an atomic.
fn packed(place: Option<(usize, usize)>) -> u64 {
    match place {
        Some((section, step)) => ((section as u64) << 32) | (step as u64 & 0xFFFF_FFFF),
        None => NO_PLACE,
    }
}

/// The section and the step [`packed`] made one number of.
fn unpacked(place: u64) -> Option<(usize, usize)> {
    (place != NO_PLACE).then_some(((place >> 32) as usize, (place & 0xFFFF_FFFF) as usize))
}

/// Why playback could not start.
#[derive(Debug)]
pub enum PlaybackError {
    /// The system has no default sound output.
    NoOutputDevice,
    /// The output wants a sample format this player does not write.
    UnsupportedFormat(String),
    /// The sound system refused; its own message.
    Device(String),
}

impl fmt::Display for PlaybackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoOutputDevice => write!(f, "no default sound output"),
            Self::UnsupportedFormat(format) => write!(f, "unsupported sample format {format}"),
            Self::Device(message) => write!(f, "sound output: {message}"),
        }
    }
}

impl std::error::Error for PlaybackError {}

impl From<cpal::Error> for PlaybackError {
    fn from(error: cpal::Error) -> Self {
        Self::Device(error.to_string())
    }
}

/// Shared gain stays writable during preparation and the handoff to the first callback.
#[derive(Clone)]
pub struct VolumeControl(Arc<AtomicU32>);

impl VolumeControl {
    pub fn new(volume: f32) -> Self {
        Self(Arc::new(AtomicU32::new(volume_bits(volume))))
    }
    pub fn set(&self, volume: f32) {
        self.0.store(volume_bits(volume), Ordering::Release);
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Acquire))
    }
}

struct Shared {
    paused: AtomicBool,
    resume_epoch: AtomicU64,
    stopping: AtomicBool,
    /// The wanted volume, as the bits of an `f32`.
    volume: Arc<AtomicU32>,
    /// The wanted intensity, as the bits of an `f32`.
    intensity: AtomicU32,
    /// The wanted density, as the bits of an `f32`.
    density: AtomicU32,
    /// The wanted atmosphere, field by field as `f32` bits. Its fields are
    /// independent, so a read that straddles a write mixes two valid moods
    /// for one callback and is corrected by the next.
    atmosphere: [AtomicU32; FIELDS],
    /// Bumped after each atmosphere write, so the callback reads the
    /// fields only when they changed.
    atmosphere_version: AtomicU32,
    frames: AtomicU64,
    failed: AtomicBool,
    glitches: AtomicU64,
    /// The frame count when the first glitch was reported; `u64::MAX`
    /// while there has been none.
    first_glitch: AtomicU64,
    /// The largest share of its time budget one callback has used, in
    /// thousandths: 1000 means it took as long as the audio it produced.
    worst_load: AtomicU32,
    /// How many callbacks fell in each hundredth of their time budget,
    /// the last place holding all those at or over the whole of it.
    loads: [AtomicU32; LOAD_PLACES],
    /// The sum of every callback's load, in thousandths, for their mean.
    load_sum: AtomicU64,
    /// Frames the sound system asked for in its latest callback.
    buffer_frames: AtomicU32,
    /// A piece on its way to the audio thread, and afterwards the piece it
    /// took the place of, on its way back to be disposed of.
    handoff: Mutex<Option<Piece>>,
    /// Whether `handoff` holds a piece the audio thread has yet to take.
    piece_waiting: AtomicBool,
    /// An engine on its way to the audio thread, to be faded to.
    incoming: Mutex<Option<Incoming>>,
    /// Whether `incoming` holds an engine the audio thread has yet to
    /// take.
    engine_waiting: AtomicBool,
    /// The engine a finished fade replaced, on its way back to be
    /// disposed of.
    retired: Mutex<Option<AmbientEngine>>,
    /// Whether one piece is giving way to another right now.
    fading: AtomicBool,
    /// A finishing stage on its way to the audio thread, and afterwards
    /// the one it took the place of, on its way back to be disposed of.
    finishing: Mutex<Option<Finisher>>,
    /// Whether `finishing` holds one the audio thread has yet to take.
    finishing_waiting: AtomicBool,
    /// The sound system's latest report, fatal or not. Written from its
    /// error callback, never from the audio callback.
    report: Mutex<Option<String>>,
    /// Which of the piece's sounds are wanted, as [`Heard::bits`].
    heard: AtomicU64,
    /// Whether the piece is wanted to stay in its section.
    stays: AtomicBool,
    /// The section the piece is asked to go to, or [`NOWHERE`]. The audio
    /// thread takes it and leaves [`NOWHERE`] in its place.
    go_to: AtomicU32,
    /// Where the piece has got to, as [`packed`] makes it, and how many
    /// frames of it have been rendered: the engine's own count, which is
    /// the time in the piece whatever it was started from.
    place: AtomicU64,
    piece_frames: AtomicU64,
    position_version: AtomicU64,
}

/// An engine to fade to: how long the fade lasts, and the mood the engine
/// was built in, which becomes the player's own once it is taken.
struct Incoming {
    engine: Option<AmbientEngine>,
    seconds: f64,
    atmosphere: Atmosphere,
    intensity: f32,
    density: f32,
}

fn volume_bits(volume: f32) -> u32 {
    let volume = if volume.is_finite() { volume } else { 0.0 };
    volume.clamp(0.0, 1.0).to_bits()
}

impl Shared {
    fn new(piece: AmbientConfig, engine: &AmbientEngine, volume: f32) -> Self {
        Self::with_volume_control(piece, engine, VolumeControl::new(volume))
    }

    fn with_volume_control(
        piece: AmbientConfig,
        engine: &AmbientEngine,
        volume: VolumeControl,
    ) -> Self {
        // What the engine was built to do is what the player wants of it
        // until it is told otherwise.
        Self {
            paused: AtomicBool::new(false),
            resume_epoch: AtomicU64::new(0),
            stopping: AtomicBool::new(false),
            heard: AtomicU64::new(engine.heard().bits()),
            stays: AtomicBool::new(engine.stays()),
            go_to: AtomicU32::new(NOWHERE),
            place: AtomicU64::new(packed(engine.place())),
            piece_frames: AtomicU64::new(engine.frames_rendered()),
            position_version: AtomicU64::new(0),
            volume: volume.0,
            intensity: AtomicU32::new(piece.intensity.to_bits()),
            density: AtomicU32::new(piece.density.to_bits()),
            atmosphere: piece
                .atmosphere
                .to_array()
                .map(|value| AtomicU32::new(value.to_bits())),
            atmosphere_version: AtomicU32::new(0),
            frames: AtomicU64::new(0),
            failed: AtomicBool::new(false),
            glitches: AtomicU64::new(0),
            first_glitch: AtomicU64::new(u64::MAX),
            worst_load: AtomicU32::new(0),
            loads: std::array::from_fn(|_| AtomicU32::new(0)),
            load_sum: AtomicU64::new(0),
            buffer_frames: AtomicU32::new(0),
            handoff: Mutex::new(None),
            piece_waiting: AtomicBool::new(false),
            incoming: Mutex::new(None),
            engine_waiting: AtomicBool::new(false),
            retired: Mutex::new(None),
            fading: AtomicBool::new(false),
            finishing: Mutex::new(None),
            finishing_waiting: AtomicBool::new(false),
            report: Mutex::new(None),
        }
    }

    fn set_volume(&self, volume: f32) {
        self.volume.store(volume_bits(volume), Ordering::Relaxed);
    }

    /// Files one report from the sound system. Three kinds leave the stream
    /// playing — a rerouted output, a late buffer, a refused real-time
    /// priority — and are counted rather than treated as the end.
    fn record(&self, error: &cpal::Error) {
        match error.kind() {
            cpal::ErrorKind::DeviceChanged
            | cpal::ErrorKind::Xrun
            | cpal::ErrorKind::RealtimeDenied => {
                self.glitches.fetch_add(1, Ordering::Relaxed);
                let _ = self.first_glitch.compare_exchange(
                    u64::MAX,
                    self.frames.load(Ordering::Relaxed),
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
            }
            _ => self.failed.store(true, Ordering::Relaxed),
        }
        if let Ok(mut report) = self.report.lock() {
            *report = Some(error.to_string());
        }
    }
}

/// Words that, in the name of a sound output, say it is worn on the ears.
/// Lower case; in the languages a system may name its devices in.
const WORN: [&str; 16] = [
    "airpods",
    "headphone",
    "headset",
    "earphone",
    "earbud",
    "earpod",
    "écouteur",
    "ecouteur",
    "casque",
    "oreillette",
    "kopfhörer",
    "auricular",
    "cuffie",
    "beats",
    "buds",
    "in-ear",
];

/// Whether a sound output is worn on the ears, going by its name. A guess:
/// a system knows what its outputs are, and this only reads what it calls
/// them.
fn named_as_worn(name: &str) -> bool {
    let name = name.to_lowercase();
    WORN.iter().any(|word| name.contains(word))
}

/// A piece playing on the default sound output. Dropping it cuts the sound
/// at once; [`Player::stop`] fades it out first.
pub struct Player {
    stream: cpal::Stream,
    shared: Arc<Shared>,
    sample_rate: u32,
    start_position: PlaybackPosition,
}

/// One completed audio buffer's position in the piece, not device time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackPosition {
    pub frames: u64,
    pub place: Option<(usize, usize)>,
}

/// A window can capture the latest buffer at a key press without waiting
/// for its playback worker or rounding the displayed seconds.
#[derive(Clone)]
pub struct PositionReader {
    shared: Arc<Shared>,
    pub sample_rate: u32,
    /// Immutable position before any output callback, independent of a later reader snapshot.
    pub prepared: PlaybackPosition,
}

impl fmt::Debug for PositionReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PositionReader")
            .field("sample_rate", &self.sample_rate)
            .finish_non_exhaustive()
    }
}

impl PositionReader {
    pub fn pause(&self) {
        self.shared.paused.store(true, Ordering::Release);
    }

    pub fn resume(&self) {
        if self.shared.paused.load(Ordering::Acquire) {
            self.shared.resume_epoch.fetch_add(1, Ordering::Release);
            self.shared.paused.store(false, Ordering::Release);
        }
    }

    pub fn is_paused(&self) -> bool {
        self.shared.paused.load(Ordering::Acquire)
    }

    pub fn read(&self) -> PlaybackPosition {
        loop {
            let before = self.shared.position_version.load(Ordering::SeqCst);
            if before & 1 != 0 {
                continue;
            }
            let position = PlaybackPosition {
                frames: self.shared.piece_frames.load(Ordering::SeqCst),
                place: unpacked(self.shared.place.load(Ordering::SeqCst)),
            };
            if before == self.shared.position_version.load(Ordering::SeqCst) {
                return position;
            }
        }
    }
}

impl Player {
    pub fn position_reader(&self) -> PositionReader {
        PositionReader {
            shared: self.shared.clone(),
            sample_rate: self.sample_rate,
            prepared: self.start_position,
        }
    }

    /// Software pause keeps working when the output cannot pause its hardware.
    pub fn pause(&self) -> Result<(), PlaybackError> {
        self.position_reader().pause();
        Ok(())
    }

    pub fn resume(&self) -> Result<(), PlaybackError> {
        self.position_reader().resume();
        Ok(())
    }

    /// Casts the piece and starts playing it at full volume. The piece is
    /// cast for the default output's own sample rate: `config.sample_rate`
    /// is ignored.
    pub fn start(config: AmbientConfig) -> Result<Self, PlaybackError> {
        Self::begin(config, None, None)
    }

    /// Starts playing a written piece; see [`AmbientEngine::with_piece`].
    pub fn start_piece(config: AmbientConfig, piece: Piece) -> Result<Self, PlaybackError> {
        Self::begin(config, Some(piece), None)
    }

    /// Starts playing with a bank of sampled instruments for the parts
    /// that ask for one; see [`AmbientEngine::with_bank`].
    pub fn start_with_bank(
        config: AmbientConfig,
        piece: Option<Piece>,
        bank: SoundBank,
    ) -> Result<Self, PlaybackError> {
        Self::begin(config, piece, Some(bank))
    }

    /// Starts playing an engine built by the caller at full volume.
    /// See [`Player::start_engine_with_volume`] for a different starting
    /// volume and [`Player::fade_to`] to go on to play other engines.
    pub fn start_engine(
        config: AmbientConfig,
        build: impl FnOnce(AmbientConfig) -> AmbientEngine,
    ) -> Result<Self, PlaybackError> {
        Self::start_engine_with_volume(config, 1.0, build)
    }

    fn begin(
        config: AmbientConfig,
        written: Option<Piece>,
        bank: Option<SoundBank>,
    ) -> Result<Self, PlaybackError> {
        Self::start_engine(config, |cast| match (written, &bank) {
            (written, Some(bank)) => AmbientEngine::with_bank(cast, written, bank),
            (Some(written), None) => AmbientEngine::with_piece(cast, written),
            (None, None) => AmbientEngine::new(cast),
        })
    }

    /// Starts playing an engine built by the caller, at `volume` from the
    /// first sample. Values outside `0` (silent) to `1` (as rendered) are
    /// clamped; non-finite values start silent. Later changes made with
    /// [`Player::set_volume`] still glide.
    ///
    /// `config` says the mood the engine is built in. `build` receives it
    /// with the default output's own sample rate in place of the given one.
    ///
    /// ```no_run
    /// use traceline_score::{AmbientConfig, AmbientEngine, Player};
    ///
    /// let player = Player::start_engine_with_volume(
    ///     AmbientConfig::default(), 0.0, AmbientEngine::new,
    /// )?;
    /// player.set_volume(0.25);
    /// # Ok::<(), traceline_score::PlaybackError>(())
    /// ```
    pub fn start_engine_with_volume(
        config: AmbientConfig,
        volume: f32,
        build: impl FnOnce(AmbientConfig) -> AmbientEngine,
    ) -> Result<Self, PlaybackError> {
        Self::start_engine_with_latest_volume(config, build, || volume)
    }

    /// Reads initial gain after preparation and device construction, immediately
    /// before starting the stream, so a newer mute request is not queued behind a seek.
    pub fn start_engine_with_latest_volume(
        config: AmbientConfig,
        build: impl FnOnce(AmbientConfig) -> AmbientEngine,
        volume: impl FnOnce() -> f32,
    ) -> Result<Self, PlaybackError> {
        Self::open_engine(config, build, None, volume)
    }

    /// The callback reads the same gain cell as the controls, including requests
    /// arriving after device startup but before its first buffer.
    pub fn start_engine_with_shared_volume(
        config: AmbientConfig,
        volume: VolumeControl,
        build: impl FnOnce(AmbientConfig) -> AmbientEngine,
    ) -> Result<Self, PlaybackError> {
        Self::open_engine(config, build, Some(volume), || 0.0)
    }

    fn open_engine(
        config: AmbientConfig,
        build: impl FnOnce(AmbientConfig) -> AmbientEngine,
        volume_control: Option<VolumeControl>,
        volume: impl FnOnce() -> f32,
    ) -> Result<Self, PlaybackError> {
        let piece = config;
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(PlaybackError::NoOutputDevice)?;
        let supported = device.default_output_config()?;
        let format = supported.sample_format();
        let sizes = *supported.buffer_size();
        let mut config: cpal::StreamConfig = supported.into();
        // Ask for a long buffer where the device says which it accepts.
        if let cpal::SupportedBufferSize::Range { min, max } = sizes {
            let wanted = (BUFFER_SECONDS * f64::from(config.sample_rate)) as u32;
            config.buffer_size = cpal::BufferSize::Fixed(wanted.clamp(min, max));
        }

        let cast = AmbientConfig {
            sample_rate: config.sample_rate,
            ..piece
        };
        let engine = build(cast);
        let sample_rate = engine.sample_rate();
        let start_position = PlaybackPosition {
            frames: engine.frames_rendered(),
            place: engine.place(),
        };
        let shared_gain = volume_control.is_some();
        let shared = Arc::new(match volume_control {
            Some(control) => Shared::with_volume_control(piece, &engine, control),
            None => Shared::new(piece, &engine, 0.0),
        });

        let build = Build {
            device: &device,
            config,
            engine,
            shared: &shared,
        };
        let stream = match format {
            SampleFormat::F32 => build.stream::<f32>(),
            SampleFormat::I16 => build.stream::<i16>(),
            SampleFormat::U16 => build.stream::<u16>(),
            SampleFormat::I24 => build.stream::<I24>(),
            SampleFormat::I32 => build.stream::<i32>(),
            SampleFormat::F64 => build.stream::<f64>(),
            SampleFormat::I8 => build.stream::<i8>(),
            SampleFormat::U8 => build.stream::<u8>(),
            other => return Err(PlaybackError::UnsupportedFormat(other.to_string())),
        }?;
        if !shared_gain {
            shared.set_volume(volume());
        }
        stream.play()?;

        Ok(Self {
            stream,
            shared,
            sample_rate,
            start_position,
        })
    }

    /// The default sound output: its name, and whether it is worn on the
    /// ears, so that the piece may be placed around the listener. `None`
    /// if there is no output or it does not say what it is.
    ///
    /// Whether it is worn is what the sound system says where it says
    /// it, and otherwise a guess from the name. Wrong either way is
    /// possible: let the listener overrule it.
    pub fn output() -> Option<(String, bool)> {
        let device = cpal::default_host().default_output_device()?;
        let description = device.description().ok()?;
        let worn = matches!(
            description.device_type(),
            cpal::DeviceType::Headphones | cpal::DeviceType::Headset | cpal::DeviceType::Earpiece
        ) || named_as_worn(description.name());
        Some((description.name().to_string(), worn))
    }

    /// The device's sample rate, which the piece was cast for.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Sets the volume, from `0` (silent) to `1` (as rendered). The change
    /// glides over a few hundredths of a second.
    pub fn set_volume(&self, volume: f32) {
        self.shared.set_volume(volume);
    }

    /// Plays through the finishing a published render is given, so that
    /// what is heard is what will be heard: see the [`finish`](crate::finish)
    /// module. `measured` is how loud the music is as the engine gives
    /// it, in LUFS, and `gain` what brings it to the loudness wanted, in
    /// decibels; both come from a render made beforehand, since a piece
    /// that is playing cannot say how loud it will have been. `None`
    /// plays as the engine gives it again.
    ///
    /// The sound comes a few milliseconds later for it. As with a piece,
    /// the audio thread takes the stage when it can and frees nothing.
    pub fn set_finish(&self, finish: Option<(&Finish, f64, f64)>) {
        let stage = match finish {
            Some((settings, measured, gain)) => {
                Finisher::new(f64::from(self.sample_rate), settings, measured, gain)
            }
            // A stage that does nothing but for its few milliseconds.
            None => Finisher::new(
                f64::from(self.sample_rate),
                &Finish {
                    glue: 0.0,
                    ceiling: 0.0,
                    ..Finish::default()
                },
                0.0,
                0.0,
            ),
        };
        let dropped = match self.shared.finishing.lock() {
            Ok(mut slot) => slot.replace(stage),
            Err(_) => None,
        };
        self.shared.finishing_waiting.store(true, Ordering::Release);
        drop(dropped);
    }

    /// Puts another piece in place of the one being played, without a
    /// break in the sound; see [`AmbientEngine::replace_piece`]. It takes
    /// effect within a buffer or two. Does nothing if the player was not
    /// started with a piece.
    ///
    /// The audio thread never waits for this and never frees memory: it
    /// takes the new piece when it can, and leaves the old one here to be
    /// dropped on the caller's thread, by the next call or with the
    /// player.
    pub fn replace_piece(&self, piece: Piece) {
        if let Ok(mut handoff) = self.shared.handoff.lock() {
            // Whatever is here is dropped now, on this thread: the piece
            // that was replaced last time, or one never collected.
            *handoff = Some(piece);
            self.shared.piece_waiting.store(true, Ordering::Release);
        }
    }

    /// Fades to another engine over `seconds`, without a break in the
    /// sound: the two play together for the length of the fade; see
    /// [`Deck`]. The engine must be built for [`Player::sample_rate`];
    /// `mood` is the configuration it was built with, whose atmosphere,
    /// intensity and density become the player's own.
    ///
    /// The fade starts within a buffer or two, or as soon as the fade
    /// under way is over. An engine still waiting when another is given
    /// is dropped unheard: the last request wins.
    ///
    /// The audio thread never waits for this and never frees memory: the
    /// engine replaced is left to be dropped on the caller's thread, by
    /// the next call or by [`Player::collect`].
    pub fn fade_to(&self, engine: AmbientEngine, mood: AmbientConfig, seconds: f64) {
        self.collect();
        let waiting = Incoming {
            engine: Some(engine),
            seconds,
            atmosphere: mood.atmosphere,
            intensity: mood.intensity,
            density: mood.density,
        };
        // Whatever was waiting is taken out under the lock and dropped
        // after it, so the audio thread is never kept from the slot by a
        // free.
        let unheard = match self.shared.incoming.lock() {
            Ok(mut incoming) => {
                let unheard = incoming.replace(waiting);
                self.shared.engine_waiting.store(true, Ordering::Release);
                unheard
            }
            Err(_) => None,
        };
        drop(unheard);
    }

    /// Whether one piece is giving way to another right now, or an
    /// engine is waiting for its turn to come in.
    pub fn is_fading(&self) -> bool {
        self.shared.fading.load(Ordering::Relaxed)
            || self.shared.engine_waiting.load(Ordering::Acquire)
    }

    /// Disposes of the engine the last finished fade replaced. Call it
    /// now and then while playing a playlist: [`Player::fade_to`] does it
    /// too, but an engine is large, and there is no need to keep one
    /// until the next change.
    pub fn collect(&self) {
        let retired = match self.shared.retired.lock() {
            Ok(mut retired) => retired.take(),
            Err(_) => None,
        };
        drop(retired);
    }

    /// Changes the mood; see [`AmbientEngine::set_atmosphere`].
    pub fn set_atmosphere(&self, atmosphere: Atmosphere) {
        for (slot, value) in self.shared.atmosphere.iter().zip(atmosphere.to_array()) {
            slot.store(value.to_bits(), Ordering::Relaxed);
        }
        self.shared
            .atmosphere_version
            .fetch_add(1, Ordering::Release);
    }

    /// Changes the intensity, from `0` to `1`; see
    /// [`AmbientEngine::set_intensity`].
    pub fn set_intensity(&self, intensity: f32) {
        self.shared
            .intensity
            .store(intensity.to_bits(), Ordering::Relaxed);
    }

    /// Changes how full the piece is, from `0` to `1`; see
    /// [`AmbientEngine::set_density`].
    pub fn set_density(&self, density: f32) {
        self.shared
            .density
            .store(density.to_bits(), Ordering::Relaxed);
    }

    /// Frames sent to the device so far.
    pub fn frames_played(&self) -> u64 {
        self.shared.frames.load(Ordering::Relaxed)
    }

    /// Chooses which of the piece's sounds are heard; see
    /// [`AmbientEngine::set_heard`]. An engine faded to brings its own
    /// choice, which becomes the player's.
    pub fn set_heard(&self, heard: Heard) {
        self.shared.heard.store(heard.bits(), Ordering::Relaxed);
    }

    /// Which of the piece's sounds the player was last asked for.
    pub fn heard(&self) -> Heard {
        Heard::from_bits(self.shared.heard.load(Ordering::Relaxed))
    }

    /// Says whether the section being played is played again when it
    /// ends; see [`AmbientEngine::stay`].
    pub fn stay(&self, stays: bool) {
        self.shared.stays.store(stays, Ordering::Relaxed);
    }

    /// Goes to a section of a written piece, by its place among
    /// [`Piece::sections`]; see [`AmbientEngine::go_to`]. It is taken up
    /// within a buffer or two, and the section starts on the next step.
    /// A section the piece does not have is ignored.
    pub fn go_to(&self, section: usize) {
        if let Ok(section) = u32::try_from(section) {
            self.shared.go_to.store(section, Ordering::Relaxed);
        }
    }

    /// Where a written piece has got to, as of the latest buffer: the
    /// section, by its place among [`Piece::sections`], and the step of
    /// it. `None` for a piece with no sections.
    pub fn place(&self) -> Option<(usize, usize)> {
        unpacked(self.shared.place.load(Ordering::Relaxed))
    }

    /// How far into the piece the music is, in frames: the piece's own
    /// time, which starts where the piece was started from and not at
    /// zero, and starts again with a piece that is faded to.
    pub fn piece_frames(&self) -> u64 {
        self.shared.piece_frames.load(Ordering::Relaxed)
    }

    /// Whether the sound system has reported an error that ends the
    /// stream, such as its device disappearing. The player does not recover
    /// on its own: start a new one.
    pub fn has_failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    /// How many reports the stream has survived: a rerouted output, a late
    /// buffer, a refused real-time priority.
    pub fn glitches(&self) -> u64 {
        self.shared.glitches.load(Ordering::Relaxed)
    }

    /// How many frames had been sent when the first glitch was reported.
    pub fn first_glitch_at(&self) -> Option<u64> {
        let frames = self.shared.first_glitch.load(Ordering::Relaxed);
        (frames != u64::MAX).then_some(frames)
    }

    /// The largest share of its time budget any one callback has used:
    /// `1.0` means rendering took as long as the audio it produced, and a
    /// dropout is then certain. Well under that, a dropout is not the
    /// engine's doing.
    pub fn worst_load(&self) -> f32 {
        self.shared.worst_load.load(Ordering::Relaxed) as f32 / 1000.0
    }

    /// How hard the audio thread has been working since the start. The
    /// mean and the usual load are what to read; the worst alone is one
    /// moment.
    pub fn load(&self) -> Load {
        let counts: Vec<u64> = self
            .shared
            .loads
            .iter()
            .map(|place| u64::from(place.load(Ordering::Relaxed)))
            .collect();
        let callbacks: u64 = counts.iter().sum();
        // The first place under which ninety-nine in a hundred fall.
        let mut seen = 0;
        let usual = counts
            .iter()
            .position(|count| {
                seen += count;
                100 * seen >= 99 * callbacks
            })
            .unwrap_or(0);
        Load {
            callbacks,
            mean: if callbacks == 0 {
                0.0
            } else {
                self.shared.load_sum.load(Ordering::Relaxed) as f32 / callbacks as f32 / 1000.0
            },
            usual: (usual + 1) as f32 / 100.0,
            worst: self.worst_load(),
            late: counts[LOAD_PLACES - 1],
        }
    }

    /// Frames the sound system takes at a time, as seen in its latest
    /// callback; `0` before the first one.
    pub fn buffer_frames(&self) -> u32 {
        self.shared.buffer_frames.load(Ordering::Relaxed)
    }

    /// The sound system's latest report in its own words, whether or not
    /// it ended the stream.
    pub fn last_report(&self) -> Option<String> {
        self.shared.report.lock().ok()?.clone()
    }

    /// Fades out, then stops. Blocks for a sixth of a second.
    pub fn stop(self) {
        // Fading this stream must not mute the shared target of its replacement.
        self.shared.stopping.store(true, Ordering::Release);
        std::thread::sleep(Duration::from_millis(160));
        drop(self.stream);
    }
}

struct Build<'a> {
    device: &'a cpal::Device,
    config: cpal::StreamConfig,
    engine: AmbientEngine,
    shared: &'a Arc<Shared>,
}

impl Build<'_> {
    fn stream<T>(self) -> Result<cpal::Stream, cpal::Error>
    where
        T: SizedSample + FromSample<f32>,
    {
        let on_error = Arc::clone(self.shared);
        let mut render = Self::callback::<T>(self.config, self.engine, Arc::clone(self.shared));
        self.device.build_output_stream(
            self.config,
            move |data, _| render(data),
            move |error| on_error.record(&error),
            None,
        )
    }

    fn callback<T>(
        config: cpal::StreamConfig,
        engine: AmbientEngine,
        in_callback: Arc<Shared>,
    ) -> impl FnMut(&mut [T]) + Send + 'static
    where
        T: SizedSample + FromSample<f32>,
    {
        let channels = usize::from(config.channels).max(1);
        let glide =
            (1.0 - (-1.0 / (VOLUME_GLIDE_SECONDS * f64::from(config.sample_rate))).exp()) as f32;
        let mut deck = Deck::new(engine);
        let sample_rate = f64::from(config.sample_rate);
        let mut stereo = vec![0.0f32; PASS_FRAMES * 2];
        // The first buffer starts at the requested gain without a glide
        // from full volume, even if the device calls back immediately.
        let mut volume = None;
        let mut resume_epoch = 0;
        let mut finisher: Option<Finisher> = None;
        let mut intensity_bits = in_callback.intensity.load(Ordering::Relaxed);
        let mut density_bits = in_callback.density.load(Ordering::Relaxed);
        let mut heard_bits = in_callback.heard.load(Ordering::Relaxed);
        let mut stays = in_callback.stays.load(Ordering::Relaxed);
        let mut atmosphere_version = 0u32;

        move |data| {
            let began = std::time::Instant::now();
            let asked = data.len() / channels;
            if in_callback.paused.load(Ordering::Acquire) {
                data.fill(T::from_sample(0.0));
                in_callback
                    .frames
                    .fetch_add(asked as u64, Ordering::Relaxed);
                in_callback.loads[0].fetch_add(1, Ordering::Relaxed);
                return;
            }
            let epoch = in_callback.resume_epoch.load(Ordering::Acquire);
            if epoch != resume_epoch {
                volume = Some(0.0);
                resume_epoch = epoch;
            }
            let volume = volume
                .get_or_insert_with(|| f32::from_bits(in_callback.volume.load(Ordering::Acquire)));
            if in_callback.piece_waiting.load(Ordering::Acquire) {
                // Never wait for the lock: if the other thread holds
                // it, the piece is taken at the next callback.
                if let Ok(mut handoff) = in_callback.handoff.try_lock() {
                    if let Some(piece) = handoff.as_mut() {
                        deck.newest().replace_piece(piece);
                    }
                    in_callback.piece_waiting.store(false, Ordering::Release);
                }
            }
            if in_callback.engine_waiting.load(Ordering::Acquire) {
                if let Ok(mut incoming) = in_callback.incoming.try_lock() {
                    if let Some(waiting) = incoming.as_mut() {
                        // Taken only if the deck is free; otherwise it
                        // waits here for the next callback.
                        if deck.fade_to(&mut waiting.engine, waiting.seconds) {
                            // Its mood is now the player's: what is
                            // set from here on is set on it.
                            intensity_bits = waiting.intensity.to_bits();
                            density_bits = waiting.density.to_bits();
                            in_callback
                                .intensity
                                .store(intensity_bits, Ordering::Relaxed);
                            in_callback.density.store(density_bits, Ordering::Relaxed);
                            for (slot, value) in in_callback
                                .atmosphere
                                .iter()
                                .zip(waiting.atmosphere.to_array())
                            {
                                slot.store(value.to_bits(), Ordering::Relaxed);
                            }
                            atmosphere_version =
                                in_callback.atmosphere_version.load(Ordering::Acquire);
                            // So are what is heard of it, and whether
                            // it stays in a section. A section asked
                            // for was one of the piece that leaves.
                            heard_bits = deck.newest().heard().bits();
                            stays = deck.newest().stays();
                            in_callback.heard.store(heard_bits, Ordering::Relaxed);
                            in_callback.stays.store(stays, Ordering::Relaxed);
                            in_callback.go_to.store(NOWHERE, Ordering::Relaxed);
                            // Nothing is freed: the engine has left.
                            *incoming = None;
                            in_callback.engine_waiting.store(false, Ordering::Release);
                        }
                    }
                }
            }
            if deck.has_retired() {
                if let Ok(mut retired) = in_callback.retired.try_lock() {
                    deck.retire_into(&mut retired);
                }
            }
            in_callback
                .fading
                .store(deck.is_fading(), Ordering::Relaxed);
            if in_callback.finishing_waiting.load(Ordering::Acquire) {
                if let Ok(mut slot) = in_callback.finishing.try_lock() {
                    // The one that was playing goes back in its place.
                    std::mem::swap(&mut *slot, &mut finisher);
                    in_callback
                        .finishing_waiting
                        .store(false, Ordering::Release);
                }
            }
            let wanted = if in_callback.stopping.load(Ordering::Acquire) {
                0.0
            } else {
                f32::from_bits(in_callback.volume.load(Ordering::Acquire))
            };
            let bits = in_callback.intensity.load(Ordering::Relaxed);
            if bits != intensity_bits {
                intensity_bits = bits;
                deck.newest().set_intensity(f32::from_bits(bits));
            }
            let bits = in_callback.density.load(Ordering::Relaxed);
            if bits != density_bits {
                density_bits = bits;
                deck.newest().set_density(f32::from_bits(bits));
            }
            let bits = in_callback.heard.load(Ordering::Relaxed);
            if bits != heard_bits {
                heard_bits = bits;
                deck.newest().set_heard(Heard::from_bits(bits));
            }
            let wanted_to_stay = in_callback.stays.load(Ordering::Relaxed);
            if wanted_to_stay != stays {
                stays = wanted_to_stay;
                deck.newest().stay(stays);
            }
            let section = in_callback.go_to.swap(NOWHERE, Ordering::Relaxed);
            if section != NOWHERE {
                deck.newest().go_to(section as usize);
            }
            let version = in_callback.atmosphere_version.load(Ordering::Acquire);
            if version != atmosphere_version {
                atmosphere_version = version;
                let fields = std::array::from_fn(|index| {
                    f32::from_bits(in_callback.atmosphere[index].load(Ordering::Relaxed))
                });
                deck.newest().set_atmosphere(Atmosphere::from_array(fields));
            }
            for pass in data.chunks_mut(PASS_FRAMES * channels) {
                let frames = pass.len().div_ceil(channels);
                let rendered = &mut stereo[..frames * 2];
                deck.render(rendered);
                if let Some(finisher) = &mut finisher {
                    for pair in rendered.chunks_exact_mut(2) {
                        let (left, right) = finisher.tick(pair[0], pair[1]);
                        pair[0] = left;
                        pair[1] = right;
                    }
                }
                for (out, pair) in pass.chunks_mut(channels).zip(rendered.chunks_exact(2)) {
                    *volume += (wanted - *volume) * glide;
                    write_frame(out, pair[0] * *volume, pair[1] * *volume);
                }
                in_callback
                    .frames
                    .fetch_add(frames as u64, Ordering::Relaxed);
            }
            let newest = deck.newest();
            // Publish the musical place and frame count as one completed buffer.
            in_callback.position_version.fetch_add(1, Ordering::SeqCst);
            in_callback
                .place
                .store(packed(newest.place()), Ordering::SeqCst);
            in_callback
                .piece_frames
                .store(newest.frames_rendered(), Ordering::SeqCst);
            in_callback.position_version.fetch_add(1, Ordering::SeqCst);
            let budget = asked as f64 / sample_rate;
            let load = (began.elapsed().as_secs_f64() / budget * 1000.0) as u32;
            in_callback.worst_load.fetch_max(load, Ordering::Relaxed);
            in_callback.loads[(load as usize / 10).min(LOAD_PLACES - 1)]
                .fetch_add(1, Ordering::Relaxed);
            in_callback
                .load_sum
                .fetch_add(u64::from(load), Ordering::Relaxed);
            in_callback
                .buffer_frames
                .store(asked as u32, Ordering::Relaxed);
        }
    }
}

/// Lays one stereo frame onto one device frame: mixed down for a mono
/// output, on the first two channels of a wider one, the rest silent.
fn write_frame<T>(out: &mut [T], left: f32, right: f32)
where
    T: SizedSample + FromSample<f32>,
{
    match out {
        [] => {}
        [mono] => *mono = T::from_sample(0.5 * (left + right)),
        [first, second, rest @ ..] => {
            *first = T::from_sample(left);
            *second = T::from_sample(right);
            rest.fill(T::EQUILIBRIUM);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STARTUP: &str = "format 1\ntempo 120\n[start]\nbars 1\nkick: x... .... .... ....";
    const SAMPLES: usize = 512;

    fn startup() -> AmbientEngine {
        let mut engine =
            AmbientEngine::with_piece(AmbientConfig::default(), Piece::parse(STARTUP).unwrap());
        // Put the first device buffer past the engine's own fade-in.
        engine.warm_up(4.0);
        engine
    }

    fn callback(volume: f32) -> (Arc<Shared>, impl FnMut(&mut [f32])) {
        let engine = startup();
        let shared = Arc::new(Shared::new(AmbientConfig::default(), &engine, volume));
        let config = cpal::StreamConfig {
            sample_rate: engine.sample_rate(),
            channels: 2,
            buffer_size: cpal::BufferSize::Default,
        };
        let render = Build::callback(config, engine, Arc::clone(&shared));
        (shared, render)
    }

    fn buffer(mut render: impl FnMut(&mut [f32])) -> [f32; SAMPLES] {
        let mut output = [f32::NAN; SAMPLES];
        render(&mut output);
        output
    }

    #[test]
    fn fresh_score_callback_obeys_latest_mute_and_software_pause() {
        let piece =
            Piece::open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pieces/chapel.txt"))
                .unwrap();
        let config = AmbientConfig::default();
        let mut reference = AmbientEngine::with_piece(config, piece.clone());
        let mut positive = [0.0; 4096];
        reference.render(&mut positive);
        assert!(positive.iter().any(|sample| sample.abs() > 1e-10));
        let engine = AmbientEngine::with_piece(config, piece);
        let gain = VolumeControl::new(1.0);
        let shared = Arc::new(Shared::with_volume_control(config, &engine, gain.clone()));
        let reader = PositionReader {
            shared: shared.clone(),
            sample_rate: config.sample_rate,
            prepared: PlaybackPosition {
                frames: engine.frames_rendered(),
                place: engine.place(),
            },
        };
        let mut render = Build::callback::<f32>(
            cpal::StreamConfig {
                sample_rate: config.sample_rate,
                channels: 2,
                buffer_size: cpal::BufferSize::Default,
            },
            engine,
            shared.clone(),
        );
        gain.set(0.0);
        let mut output = [f32::NAN; 4096];
        render(&mut output);
        assert_eq!(output, [0.0; 4096]);
        let position = shared.piece_frames.load(Ordering::SeqCst);
        reader.pause();
        for _ in 0..3 {
            output.fill(f32::NAN);
            render(&mut output);
            assert_eq!(output, [0.0; 4096]);
            assert_eq!(shared.piece_frames.load(Ordering::SeqCst), position);
        }
        reader.resume();
        shared.set_volume(1.0);
        render(&mut output);
        assert!(shared.piece_frames.load(Ordering::SeqCst) > position);
        assert!(output.iter().any(|sample| sample.abs() > 1e-10));
        reader.pause();
        let paused = shared.piece_frames.load(Ordering::SeqCst);
        gain.set(0.0);
        reader.resume();
        render(&mut output);
        assert_eq!(output, [0.0; 4096]);
        assert!(shared.piece_frames.load(Ordering::SeqCst) > paused);
        gain.set(0.5);
        shared.stopping.store(true, Ordering::Release);
        render(&mut output);
        assert_eq!(gain.get(), 0.5);
    }

    #[test]
    fn startup_gain_applies_to_the_first_callback() {
        let full = buffer(callback(1.0).1);
        assert_eq!(
            full.map(f32::to_bits),
            buffer(|out| startup().render(out)).map(f32::to_bits)
        );
        assert!(full[0].abs() > 0.001, "the first sample must carry sound");

        for (requested, applied) in [
            (0.0, 0.0),
            (0.25, 0.25),
            (-0.5, 0.0),
            (1.5, 1.0),
            (f32::NAN, 0.0),
            (f32::INFINITY, 0.0),
            (f32::NEG_INFINITY, 0.0),
        ] {
            let output = buffer(callback(requested).1);
            for (index, (actual, original)) in output.into_iter().zip(full).enumerate() {
                assert_eq!(
                    actual,
                    original * applied,
                    "gain {requested}, sample {index}"
                );
            }
        }
    }

    #[test]
    fn startup_gain_does_not_skip_the_glide_for_later_changes() {
        let (shared, mut muted) = callback(0.0);
        let (_, mut full) = callback(1.0);
        assert_eq!(buffer(&mut muted), [0.0; SAMPLES]);
        buffer(&mut full);

        shared.set_volume(1.0);
        let output = buffer(&mut muted);
        let reference = buffer(&mut full);
        let gain = |index: usize| output[index] / reference[index];
        assert!(0.0 < gain(0) && gain(0) < 0.01);
        let last = gain(SAMPLES - 1);
        assert!(gain(0) < last && last < 1.0);
    }

    #[test]
    fn an_output_is_known_as_worn_by_what_it_is_called() {
        for worn in [
            "AirPods Pro de Mickaël",
            "External Headphones",
            "Écouteurs externes",
            "Casque Sony WH-1000XM5",
            "Jabra Headset",
            "Beats Studio Buds",
            "Kopfhörer",
        ] {
            assert!(named_as_worn(worn), "{worn}");
        }
        for not in [
            "MacBook Pro Speakers",
            "Haut-parleurs MacBook Pro",
            "LG UltraFine Display Audio",
            "Scarlett 2i2 USB",
            "",
        ] {
            assert!(!named_as_worn(not), "{not}");
        }
    }

    #[test]
    fn a_place_crosses_to_the_other_thread_as_one_number() {
        for place in [None, Some((0, 0)), Some((3, 47)), Some((1200, 65_535))] {
            assert_eq!(unpacked(packed(place)), place);
        }
    }

    #[test]
    fn a_mono_output_gets_the_mix_of_both_sides() {
        let mut out = [9.0f32];
        write_frame(&mut out, 0.5, -0.1);
        assert!((out[0] - 0.2).abs() < 1e-6);
    }

    #[test]
    fn a_wide_output_gets_stereo_in_front_and_silence_elsewhere() {
        let mut out = [9.0f32; 6];
        write_frame(&mut out, 0.5, -0.25);
        assert_eq!(out, [0.5, -0.25, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn integer_outputs_are_scaled_and_centred() {
        let mut signed = [0i16; 2];
        write_frame(&mut signed, 1.0, -1.0);
        assert!(signed[0] > 32_000 && signed[1] < -32_000);
        let mut unsigned = [0u16; 3];
        write_frame(&mut unsigned, 0.0, 0.0);
        assert_eq!(unsigned, [32_768; 3]);
    }
}
