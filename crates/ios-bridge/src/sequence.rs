use super::{FRAME_SHIFT, PART_LIMIT, STATUS_BITS};
use std::{
    cell::UnsafeCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, Thread},
    time::Duration,
};
use traceline_ambient::{AmbientConfig, AmbientEngine, Deck, Playlist, SoundBank};

// Only owning pointers cross the real-time stack when the deck changes parts.
type Engine = Box<AmbientEngine>;
type LiveDeck = Deck<Engine>;

// A single producer writes only when empty; a single consumer reads only
// when full. Both release ownership after moving the value, not before.
#[derive(Default)]
struct Slot {
    full: AtomicBool,
    engine: UnsafeCell<Option<Engine>>,
}

// The two calls below are private to the assigned producer and consumer
// of each slot. The last Arc drops the slots after both have left.
unsafe impl Sync for Slot {}

impl Slot {
    fn full(&self) -> bool {
        self.full.load(Ordering::Acquire)
    }

    fn put(&self, engine: &mut Option<Engine>) {
        if engine.is_some() && !self.full() {
            unsafe { *self.engine.get() = engine.take() };
            self.full.store(true, Ordering::Release);
        }
    }

    fn take(&self) -> Option<Engine> {
        if !self.full() {
            return None;
        }
        let engine = unsafe { (*self.engine.get()).take() };
        self.full.store(false, Ordering::Release);
        engine
    }
}

#[derive(Default)]
struct Exchange {
    ready: Slot,
    retired: Slot,
    stop: AtomicBool,
}

pub(super) struct Worker {
    exchange: Arc<Exchange>,
    thread: Thread,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.exchange.stop.store(true, Ordering::Release);
        self.thread.unpark();
        // Joining would delay Stop or a route change if warming is still in
        // progress. The worker owns everything it can touch until it exits.
    }
}

struct Part {
    due: u64,
    fade: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
enum Status {
    Active,
    Ended,
    Unavailable,
}

pub(super) struct Sequence {
    deck: LiveDeck,
    exchange: Arc<Exchange>,
    parts: Box<[Part]>,
    end: traceline_ambient::PlaylistEnd,
    index: usize,
    since: u64,
    frames: u64,
    status: Status,
    entering: Option<Engine>,
    retired: Option<Engine>,
}

impl Sequence {
    pub(super) fn prepare(
        playlist: &Playlist,
        base: AmbientConfig,
        bank: Option<&SoundBank>,
    ) -> Option<Self> {
        let rate = base.sample_rate;
        if playlist.len() > PART_LIMIT {
            return None;
        }
        let last = playlist.len() - 1;
        let end = playlist.end_frames(last, last != 0, rate)?;
        let parts: Box<[_]> = (0..playlist.len())
            .map(|index| Part {
                due: playlist.transition_frame(index, rate),
                fade: playlist.fade_seconds(index),
            })
            .collect();
        for (index, part) in parts.iter().enumerate().skip(1) {
            // Live playback requires the incoming fade to finish before the
            // next entry is due. Otherwise the offline runner can postpone
            // the next change until the end of one of its caller's blocks.
            let overlap = LiveDeck::overlap_frames(part.fade, rate);
            let next = if index == last { end.frame } else { part.due };
            if overlap > next {
                return None;
            }
        }
        let deck = LiveDeck::new(Box::new(playlist.engine(0, base, bank)));
        let exchange = Arc::new(Exchange::default());
        Some(Self {
            deck,
            exchange,
            parts,
            end,
            index: 0,
            since: 0,
            frames: 0,
            status: Status::Active,
            entering: None,
            retired: None,
        })
    }

    pub(super) fn open(
        playlist: Arc<Playlist>,
        base: AmbientConfig,
        bank: Option<SoundBank>,
    ) -> Option<(Self, Worker)> {
        let sequence = Self::prepare(&playlist, base, bank.as_ref())?;
        let exchange = Arc::clone(&sequence.exchange);
        let worker_exchange = Arc::clone(&exchange);
        let task = thread::Builder::new()
            .name("playlist preparation".into())
            .spawn(move || {
                let mut next = 1;
                while !worker_exchange.stop.load(Ordering::Acquire) {
                    drop(worker_exchange.retired.take());
                    if next < playlist.len() && !worker_exchange.ready.full() {
                        let engine = Box::new(playlist.entering(next, base, bank.as_ref()));
                        if worker_exchange.stop.load(Ordering::Acquire) {
                            break;
                        }
                        worker_exchange.ready.put(&mut Some(engine));
                        next += 1;
                    } else {
                        // Authored parts give seconds of headroom after the
                        // ready slot is taken. Stop also wakes this wait.
                        thread::park_timeout(Duration::from_millis(100));
                    }
                }
            })
            .ok()?;
        let worker = Worker {
            exchange,
            thread: task.thread().clone(),
        };
        Some((sequence, worker))
    }

    fn retire(&mut self) {
        self.exchange.retired.put(&mut self.retired);
        self.deck.retire_into(&mut self.retired);
        self.exchange.retired.put(&mut self.retired);
    }

    pub(super) fn render(&mut self, mut out: &mut [f32]) {
        while !out.is_empty() {
            self.retire();
            if self.status != Status::Active {
                out.fill(0.0);
                return;
            }
            let last = self.index + 1 == self.parts.len();
            let limit = if last {
                self.end.frame
            } else {
                self.parts[self.index].due
            };
            if self.since == limit {
                if last {
                    self.status = Status::Ended;
                } else {
                    self.entering = self.exchange.ready.take();
                    let next = self.index + 1;
                    if self.deck.fade_to(&mut self.entering, self.parts[next].fade) {
                        self.index = next;
                        self.since = 0;
                    } else {
                        // Do not play ahead, skip a part, or shift the fade
                        // if preparation missed its first sample.
                        self.status = Status::Unavailable;
                    }
                }
                continue;
            }
            let frames = ((out.len() / 2) as u64).min(limit - self.since) as usize;
            let (now, later) = out.split_at_mut(frames * 2);
            self.deck.render(now);
            if last {
                self.end.apply(self.since, now);
            }
            self.since += frames as u64;
            self.frames += frames as u64;
            if last && self.since == limit {
                self.status = Status::Ended;
            }
            out = later;
        }
        self.retire();
    }

    pub(super) fn frames(&self) -> u64 {
        self.frames
    }

    pub(super) fn snapshot(&self) -> u64 {
        let frames = self.since.min(u64::MAX >> FRAME_SHIFT);
        (frames << FRAME_SHIFT) | ((self.index as u64) << STATUS_BITS) | self.status as u64
    }
}
