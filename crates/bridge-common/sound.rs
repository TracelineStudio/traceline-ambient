//! Shared C transport for reading music, compiled into both bridges.

use std::{
    cell::UnsafeCell,
    ffi::{c_char, CStr},
    mem::size_of,
    ptr, slice, str,
};
use traceline_score::{
    intensity_from_level, seed_from_text, Intensity, ReadingScore, ReadingState, Scene,
    SoundControl, SoundEngine, SoundError, SoundEvent, SoundSource, SoundState, Style, Transition,
};

pub(crate) const OK: i32 = 0;
pub(crate) const INVALID: i32 = -1;
pub(crate) const SCORE_ERROR: i32 = -2;

pub struct TAReadingScoreV1(ReadingScore);
pub(crate) const BUSY: i32 = 1;
pub(crate) const FULL: i32 = 2;
pub(crate) const LATE: i32 = 3;
pub(crate) const OUT_OF_ORDER: i32 = 4;

pub struct TAReadingV1 {
    control: UnsafeCell<SoundControl>,
    audio: UnsafeCell<SoundEngine>,
}

#[repr(C)]
pub struct TAReadingStateV1 {
    pub(crate) scene: *const c_char,
    pub(crate) style: *const c_char,
    pub(crate) intensity: i32,
    pub(crate) seed: u64,
    pub(crate) silence: u32,
}

unsafe fn name<'a>(raw: *const c_char) -> Option<&'a str> {
    if raw.is_null() {
        return None;
    }
    CStr::from_ptr(raw).to_str().ok()
}

unsafe fn state(raw: *const TAReadingStateV1) -> Option<SoundState> {
    if !raw.is_aligned() {
        return None;
    }
    let raw = raw.as_ref()?;
    Some(SoundState {
        scene: Scene::named(name(raw.scene)?)?,
        style: Style::named(name(raw.style)?)?,
        intensity: Intensity::new(raw.intensity)?,
        seed: raw.seed,
        silence: match raw.silence {
            0 => false,
            1 => true,
            _ => return None,
        },
    })
}

unsafe fn status(result: Result<u64, SoundError>, accepted: *mut u64) -> i32 {
    match result {
        Ok(frame) => {
            if !accepted.is_null() {
                accepted.write(frame);
            }
            OK
        }
        Err(SoundError::Busy) => BUSY,
        Err(SoundError::Full) => FULL,
        Err(SoundError::Late) => LATE,
        Err(SoundError::OutOfOrder) => OUT_OF_ORDER,
    }
}

/// # Safety
/// `bytes` must provide `len` readable bytes if nonempty. `out` must be
/// writable for one `u64` if non-null.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_seed_from_utf8(
    bytes: *const u8,
    len: usize,
    out: *mut u64,
) -> i32 {
    if out.is_null() || !out.is_aligned() || len > isize::MAX as usize {
        return INVALID;
    }
    let text = if len == 0 {
        ""
    } else {
        if bytes.is_null() {
            return INVALID;
        }
        let Ok(text) = str::from_utf8(slice::from_raw_parts(bytes, len)) else {
            return INVALID;
        };
        text
    };
    out.write(seed_from_text(text));
    OK
}

/// # Safety
/// `out` must be writable for one `f32` if non-null.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_intensity_from_level(level: i32, out: *mut f32) -> i32 {
    if out.is_null() || !out.is_aligned() {
        return INVALID;
    }
    let Some(value) = intensity_from_level(level) else {
        return INVALID;
    };
    out.write(value);
    OK
}

/// # Safety
/// `raw` must be null or a readable state. Each non-null name must be
/// a readable C string for this call.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_create(
    rate: u32,
    raw: *const TAReadingStateV1,
) -> *mut TAReadingV1 {
    let Some((control, audio)) = state(raw).and_then(|state| SoundEngine::prepare(rate, state))
    else {
        return ptr::null_mut();
    };
    boxed_session(control, audio)
}

fn boxed_session(control: SoundControl, audio: SoundEngine) -> *mut TAReadingV1 {
    Box::into_raw(Box::new(TAReadingV1 {
        control: UnsafeCell::new(control),
        audio: UnsafeCell::new(audio),
    }))
}

unsafe fn write_diagnostic(out: *mut u8, capacity: usize, message: &str) {
    if capacity != 0 {
        let mut len = message.len().min(capacity - 1);
        while !message.is_char_boundary(len) {
            len -= 1;
        }
        ptr::copy_nonoverlapping(message.as_ptr(), out, len);
        out.add(len).write(0);
    }
}

/// # Safety
/// For non-empty input within the text cap, `bytes` must provide `len`
/// readable bytes. `out` must be writable.
/// `line` is optional, and `message` must be writable for `capacity` bytes
/// when nonzero. Output regions must not overlap each other or the input.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_score_parse(
    bytes: *const u8,
    len: usize,
    seed: u64,
    out: *mut *mut TAReadingScoreV1,
    line: *mut u32,
    message: *mut u8,
    capacity: usize,
) -> i32 {
    if out.is_null()
        || !out.is_aligned()
        || !line.is_aligned()
        || (len != 0 && bytes.is_null())
        || (capacity != 0 && message.is_null())
        || capacity > isize::MAX as usize
    {
        return INVALID;
    }
    let error = if len > ReadingScore::MAX_TEXT_BYTES {
        traceline_score::PieceError { line: 0, message: "a reading score has at most 64 KiB of text: shorten the score or split it into pieces".into() }
    } else {
        let bytes = if len == 0 {
            &[]
        } else {
            slice::from_raw_parts(bytes, len)
        };
        match str::from_utf8(bytes) {
            Ok(text) => match ReadingScore::parse(text, seed) {
                Ok(score) => {
                    out.write(Box::into_raw(Box::new(TAReadingScoreV1(score))));
                    return OK;
                }
                Err(error) => error,
            },
            Err(error) => traceline_score::PieceError {
                line: bytes[..error.valid_up_to()]
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count()
                    + 1,
                message: "reading score text must be UTF-8: encode the score as UTF-8".into(),
            },
        }
    };
    if !line.is_null() {
        line.write(error.line as u32);
    }
    write_diagnostic(message, capacity, &error.message);
    SCORE_ERROR
}

/// # Safety
/// `score` must be null or an exclusively owned live score handle.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_score_destroy(score: *mut TAReadingScoreV1) {
    if !score.is_null() {
        drop(Box::from_raw(score));
    }
}

unsafe fn score_state(score: *const TAReadingScoreV1, silence: u32) -> Option<ReadingState> {
    if silence > 1 || !score.is_aligned() {
        return None;
    }
    Some(ReadingState {
        source: SoundSource::Score(score.as_ref()?.0.clone()),
        silence: silence != 0,
    })
}

/// # Safety
/// A non-null score must remain live for this call.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_create_score(
    rate: u32,
    score: *const TAReadingScoreV1,
    silence: u32,
) -> *mut TAReadingV1 {
    score_state(score, silence)
        .and_then(|state| SoundEngine::prepare_reading(rate, state))
        .map_or(ptr::null_mut(), |(control, audio)| {
            boxed_session(control, audio)
        })
}

/// # Safety
/// The session, transition and accepted frame follow `ta_reading_v1_apply_state`.
/// A non-null score must remain live for this call.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_apply_score(
    handle: *mut TAReadingV1,
    score: *const TAReadingScoreV1,
    silence: u32,
    transition: *const c_char,
    frame: u64,
    accepted: *mut u64,
) -> i32 {
    let (Some(handle), Some(state), Some(transition)) = (
        handle.as_ref(),
        score_state(score, silence),
        name(transition).and_then(Transition::named),
    ) else {
        return INVALID;
    };
    if !accepted.is_aligned() {
        return INVALID;
    }
    let control = &mut *handle.control.get();
    let result = if frame == u64::MAX {
        control.apply_reading_state(&state, transition)
    } else {
        control.apply_reading_state_at(frame, &state, transition)
    };
    status(result, accepted)
}

/// # Safety
/// `handle` must be null or live. Serialize this call with control calls.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_next_frame(handle: *const TAReadingV1) -> u64 {
    handle
        .as_ref()
        .map_or(0, |h| (&*h.control.get()).next_frame())
}

/// # Safety
/// `handle` must be null or live. Serialize this call with control calls.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_missed_cues(handle: *const TAReadingV1) -> u64 {
    handle
        .as_ref()
        .map_or(0, |h| (&*h.control.get()).missed_cues())
}

/// # Safety
/// `handle` must be null or live and used by one control caller at a time.
/// `raw` follows the creation contract. Non-null `transition` must be a
/// readable C string and non-null `accepted` writable for one `u64`.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_apply_state(
    handle: *mut TAReadingV1,
    raw: *const TAReadingStateV1,
    transition: *const c_char,
    frame: u64,
    accepted: *mut u64,
) -> i32 {
    let (Some(handle), Some(state), Some(transition)) = (
        handle.as_ref(),
        state(raw),
        name(transition).and_then(Transition::named),
    ) else {
        return INVALID;
    };
    if !accepted.is_aligned() {
        return INVALID;
    }
    let control = &mut *handle.control.get();
    let result = if frame == u64::MAX {
        control.apply_state(&state, transition)
    } else {
        control.apply_state_at(frame, &state, transition)
    };
    status(result, accepted)
}

/// # Safety
/// `handle` must be null or live and used by one control caller at a time.
/// Non-null `event` must be a readable C string and non-null `accepted`
/// writable for one `u64`.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_trigger(
    handle: *mut TAReadingV1,
    event: *const c_char,
    frame: u64,
    accepted: *mut u64,
) -> i32 {
    let (Some(handle), Some(event)) = (handle.as_ref(), name(event).and_then(SoundEvent::named))
    else {
        return INVALID;
    };
    if !accepted.is_aligned() {
        return INVALID;
    }
    let control = &mut *handle.control.get();
    let result = if frame == u64::MAX {
        control.trigger(event)
    } else {
        control.trigger_at(frame, event)
    };
    status(result, accepted)
}

/// # Safety
/// `handle` must be null or live and used by one render caller at a time.
/// `stereo`, if its metadata passes validation, must point to an exclusively
/// writable region of at least `capacity_frames` stereo pairs that does
/// not alias the handle.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_render(
    handle: *mut TAReadingV1,
    stereo: *mut f32,
    frames: u32,
    capacity_frames: u32,
) -> i32 {
    let Some(handle) = handle.as_ref() else {
        return INVALID;
    };
    let Some(len) = (frames as usize).checked_mul(2) else {
        return INVALID;
    };
    if frames > capacity_frames
        || stereo.is_null()
        || !stereo.is_aligned()
        || len > isize::MAX as usize / size_of::<f32>()
    {
        return INVALID;
    }
    (&mut *handle.audio.get()).render_uninit(slice::from_raw_parts_mut(stereo.cast(), len));
    OK
}

/// # Safety
/// `handle` must be null or live, with no pending or future control or
/// render calls.
#[no_mangle]
pub unsafe extern "C" fn ta_reading_v1_destroy(handle: *mut TAReadingV1) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_heap;

    #[test]
    fn c_render_rejects_misaligned_storage_before_borrowing_it() {
        let state = TAReadingStateV1 {
            scene: c"scifi".as_ptr(),
            style: c"ambient".as_ptr(),
            intensity: 3,
            seed: 0x97e12fc417cf2010,
            silence: 0,
        };
        let mut storage = [0x5ca1_ab1e_u32; 3];
        let stereo = storage.as_mut_ptr().cast::<u8>().wrapping_add(1).cast();
        unsafe {
            let handle = ta_reading_v1_create(48_000, &state);
            assert!(!handle.is_null());
            assert_eq!(ta_reading_v1_render(handle, stereo, 1, 1), INVALID);
            assert_eq!(ta_reading_v1_next_frame(handle), 0);
            ta_reading_v1_destroy(handle);
        }
        assert_eq!(storage, [0x5ca1_ab1e; 3]);
        println!("C render: misaligned storage rejected without writing or advancing");
    }

    #[test]
    fn c_transport_matches_rust_without_callback_heap_activity() {
        let rate = 44_100;
        let initial = TAReadingStateV1 {
            scene: c"scifi".as_ptr(),
            style: c"ambient".as_ptr(),
            intensity: 3,
            seed: 0x97e12fc417cf2010,
            silence: 0,
        };
        let next = TAReadingStateV1 {
            scene: c"action".as_ptr(),
            style: c"pulse".as_ptr(),
            intensity: 4,
            ..initial
        };
        let direct = SoundState {
            scene: Scene::SciFi,
            style: Style::Ambient,
            intensity: Intensity::new(3).unwrap(),
            seed: 0x97e12fc417cf2010,
            silence: false,
        };
        let (mut control, mut render) = SoundEngine::prepare(rate, direct).unwrap();
        let target = SoundState {
            scene: Scene::Action,
            style: Style::Pulse,
            intensity: Intensity::new(4).unwrap(),
            ..direct
        };
        assert_eq!(
            control.apply_state_at(317, &target, Transition::Immediate),
            Ok(317)
        );
        assert_eq!(control.trigger_at(350, SoundEvent::Porte), Ok(350));
        let mut rust = [0.0; 8192];
        render.render(&mut rust);
        let mut c = [0.0; 8192];
        let mut heap = [0; 3];
        unsafe {
            let handle = ta_reading_v1_create(rate, &initial);
            assert!(!handle.is_null());
            assert_eq!(
                ta_reading_v1_apply_state(
                    handle,
                    &next,
                    c"immediate".as_ptr(),
                    317,
                    ptr::null_mut()
                ),
                OK
            );
            assert_eq!(
                ta_reading_v1_trigger(handle, c"porte".as_ptr(), 350, ptr::null_mut()),
                OK
            );
            for block in c.chunks_mut(254) {
                let size = block.len() as u32 / 2;
                let (status, counts) = test_heap::measure(|| {
                    ta_reading_v1_render(handle, block.as_mut_ptr(), size, size)
                });
                assert_eq!(status, OK);
                for (total, count) in heap.iter_mut().zip(counts) {
                    *total += count;
                }
            }
            ta_reading_v1_destroy(handle);
        }
        assert!(rust.iter().zip(c).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(heap, [0; 3]);
        println!("C = Rust: 4096 stereo frames at 44.1 kHz, alloc/realloc/free {heap:?}");
    }
}
