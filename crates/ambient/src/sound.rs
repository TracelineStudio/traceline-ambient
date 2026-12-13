//! Frame-addressed transport for reading music.

use crate::{
    cue::Cues, place::PlaceSound, AmbientConfig, AmbientEngine, Atmosphere, ReadingScore, Scene,
    SoundEvent, Style,
};
use std::{
    cell::UnsafeCell,
    collections::VecDeque,
    mem::MaybeUninit,
    ptr,
    sync::{
        atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicU8, Ordering::*},
        Arc,
    },
};

/// A reading intensity on the five-point scale. Changes are taken up
/// by each player at its next decision, not on notes already sounding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Intensity(u8);

impl Intensity {
    pub const fn new(level: i32) -> Option<Self> {
        if level >= 1 && level <= 5 {
            Some(Self(level as u8))
        } else {
            None
        }
    }

    pub const fn as_unit(self) -> f32 {
        (self.0 - 1) as f32 * 0.25
    }
}

/// Maps exactly 1 through 5 to 0, 0.25, 0.5, 0.75 and 1.
pub fn intensity_from_level(level: i32) -> Option<f32> {
    Intensity::new(level).map(Intensity::as_unit)
}

/// The generated reading music and its output gate. Does not read scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundState {
    pub scene: Scene,
    pub style: Style,
    pub intensity: Intensity,
    pub seed: u64,
    pub silence: bool,
}

/// The music and output gate for a reading session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingState {
    pub source: SoundSource,
    pub silence: bool,
}

/// Written scores have their own fixed seed, without a scene style or intensity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundSource {
    Scene {
        scene: Scene,
        style: Style,
        intensity: Intensity,
        seed: u64,
    },
    Score(ReadingScore),
}

impl From<SoundState> for ReadingState {
    fn from(state: SoundState) -> Self {
        Self {
            source: SoundSource::Scene {
                scene: state.scene,
                style: state.style,
                intensity: state.intensity,
                seed: state.seed,
            },
            silence: state.silence,
        }
    }
}

#[derive(Clone, Copy)]
enum Target {
    Scene(SoundState),
    Score(u64),
}

impl Target {
    fn replaces(self, current: Self) -> bool {
        match (self, current) {
            (Self::Scene(next), Self::Scene(old)) => {
                next.style != old.style || next.seed != old.seed
            }
            (Self::Score(next), Self::Score(old)) => next != old,
            _ => true,
        }
    }

    fn score_id(self) -> u64 {
        match self {
            Self::Scene(_) => 0,
            Self::Score(id) => id,
        }
    }

    fn atmosphere(self) -> Atmosphere {
        match self {
            Self::Scene(state) => state.scene.atmosphere(),
            Self::Score(_) => Atmosphere::NEUTRAL,
        }
    }
}

impl ReadingState {
    fn target(&self, id: u64) -> Target {
        match self.source {
            SoundSource::Scene {
                scene,
                style,
                intensity,
                seed,
            } => Target::Scene(SoundState {
                scene,
                style,
                intensity,
                seed,
                silence: self.silence,
            }),
            SoundSource::Score(_) => Target::Score(id),
        }
    }

    fn seed(&self) -> u64 {
        match &self.source {
            SoundSource::Scene { seed, .. } => *seed,
            SoundSource::Score(score) => score.seed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundError {
    Busy,
    Full,
    Late,
    OutOfOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    Phrase,
    Lente,
    Immediate,
}

impl Transition {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "phrase" => Some(Self::Phrase),
            "lente" => Some(Self::Lente),
            "immediate" => Some(Self::Immediate),
            _ => None,
        }
    }
}

const INDEX_BITS: u32 = 5;
const SLOTS: usize = 1 << INDEX_BITS;
const MASK: u64 = SLOTS as u64 - 1;
const FRAME_SHIFT: u32 = 3 * INDEX_BITS;
const FRAME_TICK: u64 = 1 << FRAME_SHIFT;
const LAST_FRAME: u64 = (u64::MAX >> FRAME_SHIFT) - 1;

struct Timed<T> {
    frame: u64,
    value: T,
}

struct Lane<T, const SHIFT: u32> {
    slots: [UnsafeCell<MaybeUninit<Timed<T>>>; SLOTS],
    read: AtomicU8,
}

// The sole producer writes only unpublished slots. The sole consumer reads
// only published slots and releases each slot after moving its payload out.
unsafe impl<T: Send, const SHIFT: u32> Sync for Lane<T, SHIFT> {}

impl<T, const SHIFT: u32> Lane<T, SHIFT> {
    fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| UnsafeCell::new(MaybeUninit::uninit())),
            read: AtomicU8::new(0),
        }
    }

    fn write(gate: u64) -> usize {
        ((gate >> SHIFT) & MASK) as usize
    }

    fn next(slot: usize) -> usize {
        (slot + 1) & (SLOTS - 1)
    }

    // Advancing the frame and publishing the write index compete on one
    // atomic. A successful submission cannot miss its frame even if the
    // callback advances while the producer is filling the slot.
    fn submit(
        &self,
        gate: &AtomicU64,
        at: Option<u64>,
        after: u64,
        value: T,
    ) -> Result<u64, SoundError> {
        let mut seen = gate.load(Acquire);
        let index = Self::write(seen);
        let next = Self::next(index);
        if next == usize::from(self.read.load(Acquire)) {
            return Err(SoundError::Full);
        }
        let slot = self.slots[index].get();
        let mut value = Some(value);
        for _ in 0..8 {
            let first = seen >> FRAME_SHIFT;
            let frame = at.unwrap_or(first);
            let error = if frame < first || frame > LAST_FRAME {
                Some(SoundError::Late)
            } else if frame < after {
                Some(SoundError::OutOfOrder)
            } else {
                None
            };
            if let Some(error) = error {
                if value.is_none() {
                    // The slot was written but never published.
                    unsafe { (*slot).assume_init_drop() };
                }
                return Err(error);
            }
            unsafe {
                if let Some(value) = value.take() {
                    (*slot).write(Timed { frame, value });
                } else {
                    (*slot).assume_init_mut().frame = frame;
                }
            }
            let publish = (seen & !(MASK << SHIFT)) | ((next as u64) << SHIFT);
            match gate.compare_exchange(seen, publish, AcqRel, Acquire) {
                Ok(_) => return Ok(frame),
                Err(actual) => seen = actual,
            }
        }
        // Bounded publication also lets a control-side cue be sent without
        // waiting for an audio callback that is already running.
        unsafe { (*slot).assume_init_drop() };
        Err(if at.is_some_and(|frame| frame < seen >> FRAME_SHIFT) {
            SoundError::Late
        } else {
            SoundError::Busy
        })
    }

    fn front(&self, gate: u64) -> Option<&Timed<T>> {
        let index = usize::from(self.read.load(Relaxed));
        (index != Self::write(gate))
            .then(|| unsafe { (*self.slots[index].get()).assume_init_ref() })
    }

    fn pop(&self, gate: u64) -> Option<Timed<T>> {
        let index = usize::from(self.read.load(Relaxed));
        if index == Self::write(gate) {
            return None;
        }
        let item = unsafe { (*self.slots[index].get()).assume_init_read() };
        self.read.store(Self::next(index) as u8, Release);
        Some(item)
    }

    fn take_due(&self, gate: u64) -> Option<T> {
        if self.front(gate)?.frame == gate >> FRAME_SHIFT {
            return self.pop(gate).map(|item| item.value);
        }
        None
    }
}

struct Change {
    order: u64,
    target: Target,
    silence: bool,
    transition: Transition,
    prepared: Option<Box<Deck>>,
    place: Option<PlaceSound>,
}

struct Shared {
    gate: AtomicU64,
    music: Lane<Change, 0>,
    mute: Lane<(u64, bool), INDEX_BITS>,
    busy: AtomicBool,
    transitioning: AtomicBool,
    started: AtomicU64,
    active_score: AtomicU64,
    cues: Lane<SoundEvent, { 2 * INDEX_BITS }>,
    missed: AtomicU64,
    retired: [AtomicPtr<Deck>; 4],
}

impl Shared {
    fn retire(&self, engine: Box<Deck>) {
        let raw = Box::into_raw(engine);
        for slot in &self.retired {
            if slot
                .compare_exchange(ptr::null_mut(), raw, Release, Relaxed)
                .is_ok()
            {
                return;
            }
        }
        // A submission drains these slots before a new change can retire
        // anything. One change can retire at most its pending and outgoing decks.
        unreachable!("retirement capacity exceeds the number of decks in flight");
    }

    fn recycle(&self) -> usize {
        let mut freed = 0;
        for slot in &self.retired {
            let raw = slot.swap(ptr::null_mut(), Acquire);
            if !raw.is_null() {
                drop(unsafe { Box::from_raw(raw) });
                freed += 1;
            }
        }
        freed
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.recycle();
        while self.music.pop(*self.gate.get_mut()).is_some() {}
    }
}

/// The serialized producer for a reading stream. Hold on the control side.
pub struct SoundControl {
    shared: Arc<Shared>,
    rate: u32,
    last: ReadingState,
    last_target: Target,
    // Exact text stays on control for the active deck and submitted targets.
    scores: [Option<(u64, ReadingScore)>; 3],
    last_frame: u64,
    last_cue: u64,
    deck_plan: Option<u64>,
    // The last music command may start after the snapshot if it was armed
    // by its own silence flag or by a later unmute in the separate lane.
    armed_music: Option<u64>,
    music_order: u64,
    // A prepared, rendering or retired deck keeps its slot until control
    // destroys it. Pure scene sessions keep their original admission rules.
    resident: usize,
    has_score: bool,
    order: u64,
    #[cfg(test)]
    before_credit: Option<Box<dyn FnOnce() + Send>>,
}

impl SoundControl {
    /// First output frame not yet claimed by the renderer.
    pub fn next_frame(&self) -> u64 {
        self.shared.gate.load(Acquire) >> FRAME_SHIFT
    }

    /// Prepares and publishes a target at the first unclaimed frame.
    pub fn apply_state(
        &mut self,
        state: &SoundState,
        transition: Transition,
    ) -> Result<u64, SoundError> {
        self.apply_reading_state(&(*state).into(), transition)
    }

    /// Publishes for an exact output frame. Prepare with enough lead time.
    pub fn apply_state_at(
        &mut self,
        frame: u64,
        state: &SoundState,
        transition: Transition,
    ) -> Result<u64, SoundError> {
        self.apply_reading_state_at(frame, &(*state).into(), transition)
    }

    /// Prepares and publishes a scene or written score on the control side.
    pub fn apply_reading_state(
        &mut self,
        state: &ReadingState,
        transition: Transition,
    ) -> Result<u64, SoundError> {
        self.submit(state, transition, None)
    }

    /// Publishes a reading state for an exact output frame.
    pub fn apply_reading_state_at(
        &mut self,
        frame: u64,
        state: &ReadingState,
        transition: Transition,
    ) -> Result<u64, SoundError> {
        self.submit(state, transition, Some(frame))
    }

    /// Publishes a cue at the first unclaimed frame, without preparing a deck.
    pub fn trigger(&mut self, event: SoundEvent) -> Result<u64, SoundError> {
        self.submit_cue(None, event)
    }

    /// Publishes a cue at an exact frame on the same output clock.
    pub fn trigger_at(&mut self, frame: u64, event: SoundEvent) -> Result<u64, SoundError> {
        self.submit_cue(Some(frame), event)
    }

    fn submit_cue(&mut self, at: Option<u64>, event: SoundEvent) -> Result<u64, SoundError> {
        let frame = self
            .shared
            .cues
            .submit(&self.shared.gate, at, self.last_cue, event)?;
        self.last_cue = frame;
        Ok(frame)
    }

    /// Number of accepted cues suppressed by silence or the four-voice limit.
    pub fn missed_cues(&self) -> u64 {
        self.shared.missed.load(Relaxed)
    }

    fn submit(
        &mut self,
        state: &ReadingState,
        transition: Transition,
        at: Option<u64>,
    ) -> Result<u64, SoundError> {
        self.resident -= self.shared.recycle();
        if at.is_some_and(|frame| frame < self.next_frame() || frame > LAST_FRAME) {
            return Err(SoundError::Late);
        }
        if at.unwrap_or_else(|| self.next_frame()) < self.last_frame {
            return Err(SoundError::OutOfOrder);
        }
        if state == &self.last {
            return Ok(at.unwrap_or_else(|| self.next_frame()));
        }
        let same_music = state.source == self.last.source;
        let (active, stable) = if same_music {
            (0, false)
        } else {
            if !self.last.silence && self.shared.transitioning.load(Acquire) {
                return Err(SoundError::Busy);
            }
            #[cfg(test)]
            if let Some(interleave) = self.before_credit.take() {
                interleave();
            }
            self.shared
                .busy
                .compare_exchange(false, true, AcqRel, Acquire)
                .map_err(|_| SoundError::Busy)?;
            // The released credit accounts for the previous publication.
            // After this snapshot only that target or ours can start.
            let stable = self
                .armed_music
                .is_none_or(|order| self.shared.started.load(Acquire) > order);
            (self.shared.active_score.load(Acquire), stable)
        };
        let target = if same_music {
            self.last_target
        } else if let SoundSource::Score(score) = &state.source {
            let known = self
                .scores
                .iter()
                .flatten()
                .find(|(_, known)| known == score);
            Target::Score(known.map_or(self.order + 2, |(id, _)| *id))
        } else {
            state.target(0)
        };
        let result = if same_music {
            self.shared.mute.submit(
                &self.shared.gate,
                at,
                self.last_frame,
                (self.order, state.silence),
            )
        } else {
            // Cancelling back to the active score needs no deck, but only
            // if a previously accepted unmute cannot start another one.
            let cancelling = stable && active != 0 && target.score_id() == active;
            let new_deck = !cancelling
                && (target.replaces(self.last_target)
                    || self
                        .deck_plan
                        .is_some_and(|order| self.shared.started.load(Acquire) <= order));
            if new_deck && (self.has_score || target.score_id() != 0) {
                // The callback may have retired a deck while we got credit.
                self.resident -= self.shared.recycle();
                if self.resident >= 2 {
                    self.shared.busy.store(false, Release);
                    return Err(SoundError::Busy);
                }
            }
            let prepared = new_deck.then(|| {
                self.resident += 1;
                Deck::build(state, self.rate, true)
            });
            // A deferred scene-only command may still replace the place
            // even when its scene matches the producer's previous target.
            let place = if let Target::Scene(scene) = target {
                Some(PlaceSound::for_reading(
                    scene.scene,
                    scene.seed,
                    f64::from(self.rate),
                    scene.intensity.as_unit(),
                ))
            } else {
                None
            };
            let result = self.shared.music.submit(
                &self.shared.gate,
                at,
                self.last_frame,
                Change {
                    order: self.order,
                    target,
                    silence: state.silence,
                    transition,
                    prepared,
                    place,
                },
            );
            if result.is_ok() && new_deck {
                self.deck_plan = Some(self.order);
            }
            if result.is_err() {
                self.resident -= usize::from(new_deck);
                self.shared.busy.store(false, Release);
            }
            result
        };
        if let Ok(frame) = result {
            self.last_frame = frame;
            if !same_music {
                self.music_order = self.order;
                self.armed_music = (!state.silence).then_some(self.order);
                self.has_score |= target.score_id() != 0;
                let requested = target.score_id();
                let previous = self.last_target.score_id();
                // The old request can start during publication, so retain it
                // as well as the active snapshot and the just-published target.
                for slot in &mut self.scores {
                    if slot
                        .as_ref()
                        .is_some_and(|(id, _)| ![active, previous, requested].contains(id))
                    {
                        *slot = None;
                    }
                }
                if let SoundSource::Score(score) = &state.source {
                    if !self.scores.iter().flatten().any(|(id, _)| *id == requested) {
                        let empty = self
                            .scores
                            .iter_mut()
                            .find(|slot| slot.is_none())
                            .expect("at most two previous score identities");
                        *empty = Some((requested, score.clone()));
                    }
                }
            } else if !state.silence {
                self.armed_music = Some(self.music_order);
            }
            self.last = state.clone();
            self.last_target = target;
            self.order += 1;
        }
        result
    }
}

/// The single audio consumer. Drop it on the control side after stopping audio.
pub struct SoundEngine {
    shared: Arc<Shared>,
    current: Box<Deck>,
    active: Target,
    pending: Option<Change>,
    owns_credit: bool,
    volume: Volume,
    cues: Cues,
    outgoing: Option<Box<Deck>>,
    use_reserve: bool,
    rate: u32,
    fade: u32,
    elapsed: u32,
}

struct Volume {
    gain: f32,
    from: f32,
    silent: bool,
    elapsed: u32,
    frames: u32,
}

impl Volume {
    fn new(rate: u32, silent: bool) -> Self {
        let frames = (rate * 3 + 50) / 100;
        let gain = f32::from(!silent);
        Self {
            gain,
            from: gain,
            silent,
            elapsed: frames,
            frames,
        }
    }

    fn target(&mut self, silent: bool) {
        if silent != self.silent {
            self.from = self.gain;
            self.silent = silent;
            self.elapsed = 0;
        }
    }

    fn advance(&mut self) {
        if self.elapsed < self.frames {
            self.elapsed += 1;
            let into = self.elapsed as f32 / self.frames as f32;
            self.gain = self.from + (f32::from(!self.silent) - self.from) * into;
        }
    }
}

fn immediate_frames(rate: u32) -> u32 {
    (rate + 10) / 20
}

struct ScoreFrame {
    pcm: [f32; 2],
    phrase: bool,
    four_bars: u32,
}

struct Deck {
    engine: AmbientEngine,
    // Only a written score is independent of later atmosphere and intensity changes.
    ahead: VecDeque<ScoreFrame>,
}

impl Deck {
    fn build(state: &ReadingState, rate: u32, replacing: bool) -> Box<Self> {
        let engine = match &state.source {
            SoundSource::Scene {
                scene,
                style,
                intensity,
                seed,
            } => {
                let mut engine = AmbientEngine::new(AmbientConfig {
                    sample_rate: rate,
                    style: *style,
                    atmosphere: scene.atmosphere(),
                    seed: *seed,
                    intensity: intensity.as_unit(),
                    ..AmbientConfig::default()
                });
                engine.prepare_reading_scene(*scene, *seed, intensity.as_unit());
                engine
            }
            SoundSource::Score(score) => AmbientEngine::with_reading_piece(rate, score),
        };
        let mut deck = Box::new(Self {
            engine,
            ahead: VecDeque::new(),
        });
        if replacing {
            deck.engine.start_under_transport_fade();
        }
        if matches!(state.source, SoundSource::Score(_)) {
            // A replacement may enter and immediately leave in consecutive fades.
            let frames = immediate_frames(rate) as usize * if replacing { 2 } else { 1 };
            deck.ahead.reserve_exact(frames);
            for _ in 0..frames {
                deck.prepare_frame();
            }
        }
        deck
    }

    fn prepare_frame(&mut self) {
        let phrase = self.engine.at_reading_phrase_start();
        let four_bars = self.engine.reading_four_bars();
        let mut pcm = [0.0; 2];
        self.engine.render(&mut pcm);
        self.ahead.push_back(ScoreFrame {
            pcm,
            phrase,
            four_bars,
        });
    }

    fn frame(&mut self, spend: bool) -> [f32; 2] {
        if let Some(frame) = self.ahead.pop_front() {
            // Refill only a slot just consumed; storage stays with the retired deck.
            if !spend {
                self.prepare_frame();
            }
            frame.pcm
        } else {
            let mut pcm = [0.0; 2];
            self.engine.render(&mut pcm);
            pcm
        }
    }

    fn at_phrase(&self) -> bool {
        self.ahead.front().map_or_else(
            || self.engine.at_reading_phrase_start(),
            |frame| frame.phrase,
        )
    }

    fn four_bars(&self) -> u32 {
        self.ahead
            .front()
            .map_or_else(|| self.engine.reading_four_bars(), |frame| frame.four_bars)
    }
}

impl SoundEngine {
    /// Prepares the initial state and returns a control producer and a
    /// renderer. Rates outside 8,000–384,000 Hz are rejected. Move the
    /// renderer to the audio thread and keep control off that thread.
    pub fn prepare(rate: u32, state: SoundState) -> Option<(SoundControl, Self)> {
        Self::prepare_reading(rate, state.into())
    }

    /// Prepares the matched offline variants used by the listening example.
    #[cfg(feature = "reading-sketch")]
    #[doc(hidden)]
    pub fn prepare_sketch(
        rate: u32,
        state: SoundState,
        alternate: bool,
        no_place: bool,
    ) -> Option<(SoundControl, Self)> {
        let (control, mut audio) = Self::prepare(rate, state)?;
        audio.current.engine.set_reading_sketch(alternate, no_place);
        Some((control, audio))
    }

    /// Prepares either a scene or a validated score; move only the renderer
    /// to the callback. Drop it on control after stopping the callback.
    pub fn prepare_reading(rate: u32, state: ReadingState) -> Option<(SoundControl, Self)> {
        if !(8_000..=384_000).contains(&rate) {
            return None;
        }
        let current = Deck::build(&state, rate, false);
        let target = state.target(1);
        let scores = [
            match &state.source {
                SoundSource::Score(score) => Some((1, score.clone())),
                _ => None,
            },
            None,
            None,
        ];
        let cues = Cues::new(rate, state.seed());
        let volume = Volume::new(rate, state.silence);
        let shared = Arc::new(Shared {
            gate: AtomicU64::new(0),
            busy: AtomicBool::new(false),
            transitioning: AtomicBool::new(false),
            started: AtomicU64::new(0),
            active_score: AtomicU64::new(target.score_id()),
            mute: Lane::new(),
            cues: Lane::new(),
            missed: AtomicU64::new(0),
            music: Lane::new(),
            retired: std::array::from_fn(|_| AtomicPtr::new(ptr::null_mut())),
        });
        Some((
            SoundControl {
                shared: shared.clone(),
                rate,
                last: state,
                last_target: target,
                scores,
                last_frame: 0,
                last_cue: 0,
                deck_plan: None,
                armed_music: None,
                music_order: 0,
                resident: 1,
                has_score: target.score_id() != 0,
                order: 0,
                #[cfg(test)]
                before_credit: None,
            },
            Self {
                shared,
                current,
                active: target,
                pending: None,
                owns_credit: false,
                volume,
                cues,
                outgoing: None,
                use_reserve: false,
                rate,
                fade: 0,
                elapsed: 0,
            },
        ))
    }

    fn release_credit(&mut self) {
        if self.owns_credit {
            self.owns_credit = false;
            self.shared.busy.store(false, Release);
        }
    }

    fn finish_fade(&mut self) {
        if let Some(old) = self.outgoing.take() {
            self.shared.retire(old);
        }
        self.fade = 0;
        if self.pending.is_none() {
            self.shared.transitioning.store(false, Release);
            self.release_credit();
        }
    }

    fn accept(&mut self, change: Change) {
        self.owns_credit = true;
        self.shared.transitioning.store(true, Release);
        self.volume.target(change.silence);
        let id = change.target.score_id();
        if id != 0 && id == self.active.score_id() {
            // A muted request that never started may be cancelled without
            // disturbing either deck of the current (possibly frozen) fade.
            if let Some(unused) = self.pending.take().and_then(|pending| pending.prepared) {
                self.shared.retire(unused);
            }
            if let Some(unused) = change.prepared {
                self.shared.retire(unused);
            }
            self.shared.started.store(change.order + 1, Release);
            if self.fade == 0 {
                self.finish_fade();
            }
            return;
        }
        if let Some(unused) = self
            .pending
            .replace(change)
            .and_then(|pending| pending.prepared)
        {
            self.shared.retire(unused);
        }
    }

    fn start(&mut self, change: Change) {
        let frames = match change.transition {
            Transition::Phrase => (self.rate + 2) / 4,
            Transition::Lente => self.current.four_bars(),
            Transition::Immediate => immediate_frames(self.rate),
        };
        let replacing = change.target.replaces(self.active);
        if let Some(incoming) = change.prepared {
            if replacing {
                self.use_reserve = change.transition == Transition::Immediate;
                self.outgoing = Some(std::mem::replace(&mut self.current, incoming));
                self.fade = frames;
            } else {
                self.shared.retire(incoming);
            }
        }
        if let Target::Scene(next) = change.target {
            if let Target::Scene(old) = self.active {
                if !replacing && next.scene != old.scene {
                    self.current.engine.glide_atmosphere(
                        next.scene.atmosphere(),
                        change.place.unwrap(),
                        frames,
                    );
                    self.fade = frames;
                }
            }
            self.current.engine.set_intensity(next.intensity.as_unit());
        }
        self.active = change.target;
        self.shared
            .active_score
            .store(self.active.score_id(), Release);
        self.shared.started.store(change.order + 1, Release);
        self.elapsed = 0;
        if self.fade == 0 {
            self.finish_fade();
        }
    }

    fn frame(&mut self) -> [f32; 2] {
        let gate = self.shared.gate.fetch_add(FRAME_TICK, AcqRel);
        let mut music = self.shared.music.take_due(gate);
        while let Some((order, silent)) = self.shared.mute.take_due(gate) {
            if music.as_ref().is_some_and(|change| change.order < order) {
                self.accept(music.take().unwrap());
            }
            self.volume.target(silent);
        }
        if let Some(change) = music {
            self.accept(change);
        }
        if self.volume.gain == 0.0
            && !self.volume.silent
            && self.pending.is_some()
            && self.fade != 0
        {
            // A new target can replace a frozen overlap only at zero gain.
            if matches!(self.active, Target::Scene(_)) {
                self.current.engine.finish_reading_scene_fade();
            }
            self.finish_fade();
        }
        if !self.volume.silent
            && self.fade == 0
            && self.pending.as_ref().is_some_and(|change| {
                change.transition != Transition::Phrase || self.current.at_phrase()
            })
        {
            let change = self.pending.take().unwrap();
            self.start(change);
        }
        let mut missed = 0;
        while let Some(event) = self.shared.cues.take_due(gate) {
            if self.volume.silent || !self.cues.trigger(event, self.active.atmosphere()) {
                missed += 1;
            }
        }
        if missed != 0 {
            self.shared.missed.fetch_add(missed, Relaxed);
        }
        if self.volume.gain == 0.0 && self.volume.silent {
            self.release_credit();
            return [0.0; 2];
        }
        let spend = self.use_reserve && self.outgoing.is_some();
        let mut out = self.current.frame(spend);
        if let Some(outgoing) = &mut self.outgoing {
            let old = outgoing.frame(spend);
            let enter = self.elapsed as f32 / self.fade as f32;
            for i in 0..2 {
                out[i] = old[i] * (1.0 - enter) + out[i] * enter;
            }
        }
        if self.fade != 0 {
            self.elapsed += 1;
            if self.elapsed == self.fade {
                self.finish_fade();
            }
        }
        self.cues.mix(&mut out);
        let gain = self.volume.gain;
        self.volume.advance();
        if self.volume.silent && self.volume.gain == 0.0 {
            self.cues.clear();
        }
        [out[0] * gain, out[1] * gain]
    }

    /// Fills interleaved Float32 stereo. A trailing odd sample is zeroed.
    /// Never allocates, frees, locks, waits or changes its clock for the odd sample.
    pub fn render(&mut self, out: &mut [f32]) {
        // A slice of initialized floats also meets the weaker validity
        // requirements of a slice of uninitialized floats of the same size.
        let out = unsafe { std::slice::from_raw_parts_mut(out.as_mut_ptr().cast(), out.len()) };
        self.render_uninit(out);
    }

    /// Like [`Self::render`] for storage that does not yet hold valid floats.
    /// Writes every element, including a trailing odd sample.
    pub fn render_uninit(&mut self, out: &mut [MaybeUninit<f32>]) {
        let (stereo, spare) = out.as_chunks_mut::<2>();
        for [left, right] in stereo {
            let [l, r] = self.frame();
            left.write(l);
            right.write(r);
        }
        if let Some(sample) = spare.first_mut() {
            sample.write(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_a_deck_retired_while_claiming_credit_is_recycled_before_replacement() {
        let pieces = crate::catalog_root().join("pieces");
        let shapes = std::fs::read_to_string(pieces.join("shapes.txt")).unwrap();
        let drift = std::fs::read_to_string(pieces.join("drift.txt")).unwrap();
        let written = |text, seed, silence| ReadingState {
            source: SoundSource::Score(ReadingScore::parse(text, seed).unwrap()),
            silence,
        };
        let initial = written(&shapes, 7, true);
        let waiting = written(&drift, 7, true);
        let awake = written(&drift, 7, false);
        let (mut control, mut audio) =
            SoundEngine::prepare_reading(8_000, initial.clone()).unwrap();
        let (mut witness, mut unchanged) =
            SoundEngine::prepare_reading(8_000, initial.clone()).unwrap();
        for (control, audio) in [(&mut control, &mut audio), (&mut witness, &mut unchanged)] {
            control
                .apply_reading_state_at(0, &waiting, Transition::Immediate)
                .unwrap();
            audio.render(&mut [0.0; 2]);
            control
                .apply_reading_state_at(20, &awake, Transition::Immediate)
                .unwrap();
            control
                .apply_reading_state_at(1_000, &waiting, Transition::Immediate)
                .unwrap();
        }
        assert_eq!(control.resident, 2);
        assert_eq!(
            control.apply_reading_state_at(2_000, &written(&drift, 8, true), Transition::Immediate),
            Err(SoundError::Busy)
        );
        assert_eq!(
            control.apply_reading_state_at(2_000, &initial, Transition::Immediate),
            Err(SoundError::Busy),
            "the queued wake can make Shapes inactive before cancellation"
        );
        // Drift starts and retires Shapes after the first recycle but before
        // credit is claimed. The retired deck still counts until destroyed.
        let (send, receive) = std::sync::mpsc::channel();
        control.before_credit = Some(Box::new(move || {
            let mut prefix = [0.0; 2 * 1_399];
            audio.render(&mut prefix);
            send.send((audio, prefix)).unwrap();
        }));
        control
            .apply_reading_state_at(2_000, &written(&drift, 8, true), Transition::Immediate)
            .unwrap();
        assert_eq!(control.resident, 2);
        assert!(control
            .shared
            .retired
            .iter()
            .all(|slot| slot.load(Acquire).is_null()));
        let (mut audio, actual_prefix) = receive.recv().unwrap();
        let mut expected_prefix = [0.0; 2 * 1_399];
        unchanged.render(&mut expected_prefix);
        assert_eq!(
            actual_prefix.map(f32::to_bits),
            expected_prefix.map(f32::to_bits)
        );

        witness
            .apply_reading_state_at(2_200, &awake, Transition::Immediate)
            .unwrap();
        let mut silent = [0.0; 2 * 800];
        audio.render(&mut silent);
        unchanged.render(&mut silent);
        control
            .apply_reading_state_at(2_200, &awake, Transition::Immediate)
            .unwrap();
        assert_eq!(control.resident, 2);
        let (mut actual, mut expected) = ([0.0; 2 * 800], [0.0; 2 * 800]);
        audio.render(&mut actual);
        unchanged.render(&mut expected);
        assert!(expected.iter().any(|&sample| sample != 0.0));
        assert!(
            actual.map(f32::to_bits) == expected.map(f32::to_bits),
            "resumed Drift must keep its position"
        );
        control
            .apply_reading_state(&awake, Transition::Immediate)
            .unwrap();
        assert_eq!(control.resident, 1);
    }
}
