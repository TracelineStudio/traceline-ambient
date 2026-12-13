//! The player owns the score from prepare to destroy. The render caller alone
//! can touch the DSP state; the control thread sees only atomic snapshots.

use std::{
    cell::UnsafeCell,
    ffi::{c_char, CStr, CString},
    mem::MaybeUninit,
    ptr, slice,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use traceline_score::{AmbientConfig, AmbientEngine, Piece, Playlist, SoundBank};

#[path = "../../bridge-common/score.rs"]
mod score_abi;
mod sequence;

#[path = "../../bridge-common/sound.rs"]
mod sound;
#[cfg(test)]
#[path = "../../bridge-common/test_heap.rs"]
mod test_heap;
use sequence::{Sequence, Worker};
pub use sound::*;

const CHUNK: usize = 256;

const STATUS_BITS: u32 = 2;
const STATUS_MASK: u64 = (1 << STATUS_BITS) - 1;
const PART_BITS: u32 = 14;
const FRAME_SHIFT: u32 = STATUS_BITS + PART_BITS;
const PART_LIMIT: usize = 1 << PART_BITS;

#[repr(C)]
pub struct TAPlayerSequenceV1 {
    pub part: u32,
    pub status: u32,
    pub part_frames: u64,
}

pub struct TAPlayerScoreV1 {
    piece: Piece,
    title: CString,
}

pub struct TAPlayerV1 {
    render: UnsafeCell<Render>,
    command: AtomicU64,
    quiet: AtomicU64,
    frames: AtomicU64,
    sequence: AtomicU64,
    _worker: Option<Worker>,
    uses_bank: bool,
}

enum Source {
    Score(Box<AmbientEngine>),
    Playlist(Box<Sequence>),
}

impl Source {
    fn render(&mut self, out: &mut [f32]) {
        match self {
            Self::Score(engine) => engine.render(out),
            Self::Playlist(sequence) => sequence.render(out),
        }
    }

    fn frames(&self) -> u64 {
        match self {
            Self::Score(engine) => engine.frames_rendered(),
            Self::Playlist(sequence) => sequence.frames(),
        }
    }

    fn snapshot(&self) -> u64 {
        match self {
            Self::Score(_) => 0,
            Self::Playlist(sequence) => sequence.snapshot(),
        }
    }
}

struct Render {
    source: Source,
    scratch: [f32; CHUNK * 2],
    command: u64,
    fade: u32,
    remaining: u32,
    last: [f32; 2],
}

impl Render {
    fn fill(
        &mut self,
        command: u64,
        left: &mut [MaybeUninit<f32>],
        right: &mut [MaybeUninit<f32>],
    ) {
        if command != self.command {
            self.remaining = self.fade;
            self.command = command;
        }
        if command & 1 == 0 {
            for (l, r) in left.iter_mut().zip(right) {
                // Decay the last output rather than spending score frames
                // after Pause, so the next Play resumes on the next sample.
                let gain = if self.remaining > 1 {
                    (self.remaining - 1) as f32 / self.fade as f32
                } else {
                    0.0
                };
                l.write(self.last[0] * gain);
                r.write(self.last[1] * gain);
                self.remaining = self.remaining.saturating_sub(1);
            }
            if self.remaining == 0 {
                self.last = [0.0; 2];
            }
            return;
        }
        for (left, right) in left.chunks_mut(CHUNK).zip(right.chunks_mut(CHUNK)) {
            let scratch = &mut self.scratch[..left.len() * 2];
            self.source.render(scratch);
            for ((l, r), pair) in left.iter_mut().zip(right).zip(scratch.as_chunks::<2>().0) {
                let gain = if self.remaining == 0 {
                    1.0
                } else {
                    self.remaining -= 1;
                    (self.fade - self.remaining) as f32 / self.fade as f32
                };
                self.last = [pair[0] * gain, pair[1] * gain];
                l.write(self.last[0]);
                r.write(self.last[1]);
            }
        }
        if self.source.snapshot() & STATUS_MASK != 0 {
            self.last = [0.0; 2];
        }
    }
}

impl TAPlayerV1 {
    fn new(source: Source, fade: u32, worker: Option<Worker>, uses_bank: bool) -> *mut Self {
        Box::into_raw(Box::new(Self {
            render: UnsafeCell::new(Render {
                source,
                scratch: [0.0; CHUNK * 2],
                command: 0,
                fade,
                remaining: 0,
                last: [0.0; 2],
            }),
            command: AtomicU64::new(0),
            quiet: AtomicU64::new(0),
            frames: AtomicU64::new(0),
            sequence: AtomicU64::new(0),
            _worker: worker,
            uses_bank,
        }))
    }
}

/// # Safety
/// A non-null `path` must point to a readable NUL-terminated string for this call.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_open(
    path: *const c_char,
    rate: u32,
    seed: u64,
    fade_frames: u32,
) -> *mut TAPlayerV1 {
    unsafe { open_player(path, rate, seed, fade_frames, None) }
}

/// # Safety
/// `path` and `verified_bank` must point to readable NUL-terminated strings
/// for this call. Verify the bank against the release digest before calling.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_open_with_bank(
    path: *const c_char,
    rate: u32,
    seed: u64,
    fade_frames: u32,
    verified_bank: *const c_char,
) -> *mut TAPlayerV1 {
    unsafe { open_player(path, rate, seed, fade_frames, Some(verified_bank)) }
}

/// # Safety
/// `verified_bank` must point to a readable NUL-terminated string for this
/// call. Verify the bank against the release digest before calling.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_soundfont_readable(verified_bank: *const c_char) -> bool {
    unsafe { open_bank(verified_bank) }.is_some()
}

unsafe fn open_bank(path: *const c_char) -> Option<SoundBank> {
    if path.is_null() {
        return None;
    }
    let path = unsafe { CStr::from_ptr(path) }.to_str().ok()?;
    let file = std::fs::File::open(path).ok()?;
    SoundBank::read_from(std::io::BufReader::new(file)).ok()
}

unsafe fn open_player(
    path: *const c_char,
    rate: u32,
    seed: u64,
    fade_frames: u32,
    verified_bank: Option<*const c_char>,
) -> *mut TAPlayerV1 {
    if path.is_null() || !(8_000..=384_000).contains(&rate) {
        return std::ptr::null_mut();
    }
    let Ok(path) = (unsafe { CStr::from_ptr(path) }).to_str() else {
        return std::ptr::null_mut();
    };
    let Ok(piece) = Piece::open(path) else {
        return std::ptr::null_mut();
    };
    prepare(piece, rate, seed, fade_frames, verified_bank)
}

/// # Safety
/// For nonzero `len`, `bytes` must point to `len` readable bytes in one
/// allocation. `error` must be null or writable for one pointer. Free a
/// returned error with `ta_player_v1_score_error_free` and a score with `ta_player_v1_score_destroy`.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_parse_score(
    bytes: *const u8,
    len: usize,
    error: *mut *mut c_char,
) -> *mut TAPlayerScoreV1 {
    if let Some(error) = unsafe { error.as_mut() } {
        *error = ptr::null_mut();
    }
    let bytes = if len == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(bytes, len) }
    };
    let parsed = std::str::from_utf8(bytes)
        .map_err(|_| "Save the score as UTF-8 text.".to_owned())
        .and_then(|text| {
            Piece::parse_document_with_expansion_limit(text, |name| {
                Err(format!("the score needs the companion notation file « {name} »: choose a self-contained score"))
            })
            .map_err(|error| error.to_string())
        });
    match parsed {
        Ok(piece) => {
            let title = display_text(piece.title());
            Box::into_raw(Box::new(TAPlayerScoreV1 { piece, title }))
        }
        Err(message) => {
            if let Some(error) = unsafe { error.as_mut() } {
                *error = display_text(&message).into_raw();
            }
            ptr::null_mut()
        }
    }
}

fn display_text(text: &str) -> CString {
    CString::new(text.replace('\0', "�")).expect("interior NULs were replaced")
}

/// # Safety
/// `score` must be live. The returned string is borrowed from it.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_score_title(score: *const TAPlayerScoreV1) -> *const c_char {
    unsafe { &*score }.title.as_ptr()
}

/// # Safety
/// `score` must be live. The returned player does not borrow it.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_from_score(
    score: *const TAPlayerScoreV1,
    rate: u32,
    seed: u64,
    fade_frames: u32,
) -> *mut TAPlayerV1 {
    unsafe { from_score(score, rate, seed, fade_frames, None) }
}

/// # Safety
/// `score` must be live and `bank` must point to a readable NUL-terminated
/// path for this call. Verify the bank against the release digest first.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_from_score_with_bank(
    score: *const TAPlayerScoreV1,
    rate: u32,
    seed: u64,
    fade_frames: u32,
    bank: *const c_char,
) -> *mut TAPlayerV1 {
    unsafe { from_score(score, rate, seed, fade_frames, Some(bank)) }
}

unsafe fn from_score(
    score: *const TAPlayerScoreV1,
    rate: u32,
    seed: u64,
    fade_frames: u32,
    bank: Option<*const c_char>,
) -> *mut TAPlayerV1 {
    if score.is_null() || !(8_000..=384_000).contains(&rate) {
        return ptr::null_mut();
    }
    prepare(
        unsafe { &*score }.piece.clone(),
        rate,
        seed,
        fade_frames,
        bank,
    )
}

/// # Safety
/// `score` must be a live handle from `ta_player_v1_parse_score` with no other calls in flight.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_score_destroy(score: *mut TAPlayerScoreV1) {
    drop(unsafe { Box::from_raw(score) });
}

/// # Safety
/// `error` must be a non-null message returned by `ta_player_v1_parse_score`.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_score_error_free(error: *mut c_char) {
    drop(unsafe { CString::from_raw(error) });
}

fn prepare(
    piece: Piece,
    rate: u32,
    seed: u64,
    fade_frames: u32,
    verified_bank: Option<*const c_char>,
) -> *mut TAPlayerV1 {
    let config = AmbientConfig {
        sample_rate: rate,
        seed,
        ..AmbientConfig::default()
    };
    let bank = if let Some(path) = verified_bank.filter(|_| piece.requests_soundfont()) {
        let Some(bank) = (unsafe { open_bank(path) }) else {
            return std::ptr::null_mut();
        };
        Some(bank)
    } else {
        None
    };
    let uses_bank = bank
        .as_ref()
        .is_some_and(|bank| piece.players(Some(bank), rate) != piece.players(None, rate));
    let engine = match bank.as_ref() {
        Some(bank) => AmbientEngine::with_bank(config, Some(piece), bank),
        None => AmbientEngine::with_piece(config, piece),
    };
    TAPlayerV1::new(
        Source::Score(Box::new(engine)),
        fade_frames,
        None,
        uses_bank,
    )
}

pub struct TAPlaylistV1 {
    playlist: Arc<Playlist>,
    paths: Vec<CString>,
}

/// # Safety
/// A non-null `path` must point to a readable NUL-terminated string for this call.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_playlist_open(path: *const c_char) -> *mut TAPlaylistV1 {
    fn open(path: &str) -> Option<TAPlaylistV1> {
        let playlist = Playlist::open(path).ok()?;
        let paths = (0..playlist.len())
            .map(|index| CString::new(playlist.score_path(index)?).ok())
            .collect::<Option<Vec<_>>>()?;
        Some(TAPlaylistV1 {
            playlist: Arc::new(playlist),
            paths,
        })
    }
    if path.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { CStr::from_ptr(path) }
        .to_str()
        .ok()
        .and_then(open)
        .map_or(std::ptr::null_mut(), |playlist| {
            Box::into_raw(Box::new(playlist))
        })
}

/// # Safety
/// `playlist` must be live.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_playlist_count(playlist: *const TAPlaylistV1) -> usize {
    unsafe { &*playlist }.paths.len()
}

/// # Safety
/// `playlist` must be live. The returned string is borrowed from it.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_playlist_part_path(
    playlist: *const TAPlaylistV1,
    index: usize,
) -> *const c_char {
    unsafe { &*playlist }
        .paths
        .get(index)
        .map_or(std::ptr::null(), |path| path.as_ptr())
}

/// # Safety
/// `playlist` must be live during this call. The player keeps independent ownership.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_open_playlist(
    playlist: *const TAPlaylistV1,
    rate: u32,
    seed: u64,
    fade_frames: u32,
) -> *mut TAPlayerV1 {
    unsafe { open_playlist(playlist, rate, seed, fade_frames, None) }
}

/// # Safety
/// `playlist` must be live and `bank` must point to a readable NUL-terminated
/// path for this call. Verify the bank against the release digest first.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_open_playlist_with_bank(
    playlist: *const TAPlaylistV1,
    rate: u32,
    seed: u64,
    fade_frames: u32,
    bank: *const c_char,
) -> *mut TAPlayerV1 {
    unsafe { open_playlist(playlist, rate, seed, fade_frames, Some(bank)) }
}

unsafe fn open_playlist(
    playlist: *const TAPlaylistV1,
    rate: u32,
    seed: u64,
    fade_frames: u32,
    verified_bank: Option<*const c_char>,
) -> *mut TAPlayerV1 {
    if playlist.is_null() || !(8_000..=384_000).contains(&rate) {
        return std::ptr::null_mut();
    }
    let base = AmbientConfig {
        sample_rate: rate,
        seed,
        ..AmbientConfig::default()
    };
    let playlist = Arc::clone(&unsafe { &*playlist }.playlist);
    let bank = if let Some(path) = verified_bank.filter(|_| playlist.requests_soundfont()) {
        let Some(bank) = (unsafe { open_bank(path) }) else {
            return ptr::null_mut();
        };
        Some(bank)
    } else {
        None
    };
    let uses_bank = bank
        .as_ref()
        .is_some_and(|bank| playlist.uses_soundfont(bank, rate));
    Sequence::open(playlist, base, bank).map_or(ptr::null_mut(), |(sequence, worker)| {
        TAPlayerV1::new(
            Source::Playlist(Box::new(sequence)),
            fade_frames,
            Some(worker),
            uses_bank,
        )
    })
}

/// # Safety
/// `playlist` must be null or a live metadata handle with no calls in flight.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_playlist_destroy(playlist: *mut TAPlaylistV1) {
    if !playlist.is_null() {
        drop(unsafe { Box::from_raw(playlist) });
    }
}

/// # Safety
/// `player` must be live.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_sequence_state(
    player: *const TAPlayerV1,
) -> TAPlayerSequenceV1 {
    let state = unsafe { &*player }.sequence.load(Ordering::Acquire);
    TAPlayerSequenceV1 {
        part: ((state >> STATUS_BITS) as u32) & (PART_LIMIT as u32 - 1),
        status: (state & STATUS_MASK) as u32,
        part_frames: state >> FRAME_SHIFT,
    }
}

/// Reports whether any part of the prepared run uses the bank, regardless
/// of which part a playlist is currently playing.
///
/// # Safety
/// `player` must be live. This value never changes after preparation.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_uses_bank(player: *const TAPlayerV1) -> bool {
    unsafe { &*player }.uses_bank
}

/// # Safety
/// `player` must be live. Only one control caller may write commands.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_set_running(player: *mut TAPlayerV1, running: bool) {
    let player = unsafe { &*player };
    let old = player.command.load(Ordering::Relaxed);
    if (old & 1 != 0) != running {
        // A generation makes even a Pause/Play between callbacks restart
        // the ramp (for example after replacing a disconnected route).
        player.command.store(old.wrapping_add(1), Ordering::Release);
    }
}

/// # Safety
/// `player` must be live.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_frames(player: *const TAPlayerV1) -> u64 {
    unsafe { &*player }.frames.load(Ordering::Acquire)
}

/// # Safety
/// `player` must be live.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_is_quiet(player: *const TAPlayerV1) -> bool {
    let player = unsafe { &*player };
    let command = player.command.load(Ordering::Relaxed);
    command & 1 == 0 && player.quiet.load(Ordering::Acquire) == command
}

/// # Safety
/// `player` must be null or live, with only one render call at a time.
/// Each non-null plane must be aligned and exclusively writable for `capacity`
/// samples in one allocation. The planes must not overlap each other or the
/// player. Each `frames`-sample prefix must fit in `isize::MAX` bytes; its
/// samples need not be initialized.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_render(
    player: *mut TAPlayerV1,
    left: *mut f32,
    right: *mut f32,
    frames: u32,
    capacity: u32,
) -> bool {
    if player.is_null() || left.is_null() || right.is_null() || frames > capacity {
        return false;
    }
    let player = unsafe { &*player };
    let render = unsafe { &mut *player.render.get() };
    let left = unsafe { slice::from_raw_parts_mut(left.cast(), frames as usize) };
    let right = unsafe { slice::from_raw_parts_mut(right.cast(), frames as usize) };
    let command = player.command.load(Ordering::Acquire);
    render.fill(command, left, right);
    if command & 1 != 0 {
        player
            .frames
            .store(render.source.frames(), Ordering::Release);
        player
            .sequence
            .store(render.source.snapshot(), Ordering::Release);
    } else if render.remaining == 0 {
        player.quiet.store(command, Ordering::Release);
    }
    true
}

/// # Safety
/// `player` must be null or a live player handle. No calls
/// may be in flight or start after entering this function.
#[no_mangle]
pub unsafe extern "C" fn ta_player_v1_destroy(player: *mut TAPlayerV1) {
    if !player.is_null() {
        drop(unsafe { Box::from_raw(player) });
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod playlist_tests;
