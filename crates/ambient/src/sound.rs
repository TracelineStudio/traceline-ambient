//! Frame-addressed transport for generated reading music.

use crate::{AmbientConfig, AmbientEngine, Scene, Style};
use std::{
    cell::UnsafeCell,
    mem::MaybeUninit,
    ptr,
    sync::{
        atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicU8, Ordering::*},
        Arc,
    },
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundState {
    pub scene: Scene,
    pub style: Style,
    pub intensity: f32,
    pub seed: u64,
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
        loop {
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
    state: SoundState,
    transition: Transition,
    prepared: Option<Box<AmbientEngine>>,
}

struct Shared {
    gate: AtomicU64,
    music: Lane<Change, 0>,
    busy: AtomicBool,
    retired: [AtomicPtr<AmbientEngine>; 4],
}

impl Shared {
    fn retire(&self, engine: Box<AmbientEngine>) {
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

    fn recycle(&self) {
        for slot in &self.retired {
            let raw = slot.swap(ptr::null_mut(), Acquire);
            if !raw.is_null() {
                drop(unsafe { Box::from_raw(raw) });
            }
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.recycle();
        while self.music.pop(*self.gate.get_mut()).is_some() {}
    }
}

pub struct SoundControl {
    shared: Arc<Shared>,
    rate: u32,
    last: SoundState,
    last_frame: u64,
}

impl SoundControl {
    pub fn next_frame(&self) -> u64 {
        self.shared.gate.load(Acquire) >> FRAME_SHIFT
    }

    pub fn apply_state(
        &mut self,
        state: &SoundState,
        transition: Transition,
    ) -> Result<u64, SoundError> {
        self.submit(state, transition, None)
    }

    pub fn apply_state_at(
        &mut self,
        frame: u64,
        state: &SoundState,
        transition: Transition,
    ) -> Result<u64, SoundError> {
        self.submit(state, transition, Some(frame))
    }

    fn submit(
        &mut self,
        state: &SoundState,
        transition: Transition,
        at: Option<u64>,
    ) -> Result<u64, SoundError> {
        self.shared.recycle();
        if at.is_some_and(|frame| frame < self.next_frame() || frame > LAST_FRAME) {
            return Err(SoundError::Late);
        }
        if *state == self.last {
            return Ok(at.unwrap_or_else(|| self.next_frame()));
        }
        self.shared
            .busy
            .compare_exchange(false, true, AcqRel, Acquire)
            .map_err(|_| SoundError::Busy)?;
        let prepared = (state.style != self.last.style || state.seed != self.last.seed)
            .then(|| build(*state, self.rate));
        let result = self.shared.music.submit(
            &self.shared.gate,
            at,
            self.last_frame,
            Change {
                state: *state,
                transition,
                prepared,
            },
        );
        match result {
            Ok(frame) => {
                self.last_frame = frame;
                self.last = *state;
            }
            Err(_) => self.shared.busy.store(false, Release),
        }
        result
    }
}

pub struct SoundEngine {
    shared: Arc<Shared>,
    current: Box<AmbientEngine>,
    active: SoundState,
    pending: Option<Change>,
    outgoing: Option<Box<AmbientEngine>>,
    rate: u32,
    fade: u32,
    elapsed: u32,
}

fn build(state: SoundState, rate: u32) -> Box<AmbientEngine> {
    Box::new(AmbientEngine::new(AmbientConfig {
        sample_rate: rate,
        style: state.style,
        atmosphere: state.scene.atmosphere(),
        seed: state.seed,
        intensity: state.intensity,
        ..AmbientConfig::default()
    }))
}

impl SoundEngine {
    pub fn new(rate: u32, state: SoundState) -> (SoundControl, Self) {
        let current = build(state, rate);
        let rate = current.sample_rate();
        let shared = Arc::new(Shared {
            gate: AtomicU64::new(0),
            busy: AtomicBool::new(false),
            music: Lane::new(),
            retired: std::array::from_fn(|_| AtomicPtr::new(ptr::null_mut())),
        });
        (
            SoundControl {
                shared: shared.clone(),
                rate,
                last: state,
                last_frame: 0,
            },
            Self {
                shared,
                current,
                active: state,
                pending: None,
                outgoing: None,
                rate,
                fade: 0,
                elapsed: 0,
            },
        )
    }

    fn start(&mut self, change: Change) {
        let frames = match change.transition {
            Transition::Phrase => (self.rate + 2) / 4,
            Transition::Lente => self.current.reading_four_bars(),
            Transition::Immediate => (self.rate + 10) / 20,
        };
        if let Some(incoming) = change.prepared {
            self.outgoing = Some(std::mem::replace(&mut self.current, incoming));
            self.fade = frames;
        } else if change.state.scene != self.active.scene {
            self.current
                .glide_atmosphere(change.state.scene.atmosphere(), frames);
            self.fade = frames;
        }
        self.current.set_intensity(change.state.intensity);
        self.active = change.state;
        self.elapsed = 0;
        if self.fade == 0 {
            self.shared.busy.store(false, Release);
        }
    }

    fn frame(&mut self) -> [f32; 2] {
        let gate = self.shared.gate.fetch_add(FRAME_TICK, AcqRel);
        if let Some(change) = self.shared.music.take_due(gate) {
            self.pending = Some(change);
        }
        if self.pending.as_ref().is_some_and(|change| {
            change.transition != Transition::Phrase || self.current.at_reading_phrase_start()
        }) {
            let change = self.pending.take().unwrap();
            self.start(change);
        }
        let mut out = [0.0; 2];
        self.current.render(&mut out);
        if let Some(outgoing) = &mut self.outgoing {
            let mut old = [0.0; 2];
            outgoing.render(&mut old);
            let enter = self.elapsed as f32 / self.fade as f32;
            for i in 0..2 {
                out[i] = old[i] * (1.0 - enter) + out[i] * enter;
            }
        }
        if self.fade != 0 {
            self.elapsed += 1;
            if self.elapsed == self.fade {
                if let Some(old) = self.outgoing.take() {
                    self.shared.retire(old);
                }
                self.fade = 0;
                self.shared.busy.store(false, Release);
            }
        }
        out
    }

    pub fn render(&mut self, out: &mut [f32]) {
        let mut stereo = out.chunks_exact_mut(2);
        for frame in &mut stereo {
            frame.copy_from_slice(&self.frame());
        }
        stereo.into_remainder().fill(0.0);
    }
}
