//! Shared C transport for generated reading music, compiled into both bridges.

use std::{
    cell::UnsafeCell,
    ffi::{c_char, CStr},
    mem::size_of,
    ptr, slice, str,
};
use traceline_ambient::{
    intensity_from_level, seed_from_text, Intensity, Scene, SoundControl, SoundEngine, SoundError,
    SoundEvent, SoundState, Style, Transition,
};

pub(crate) const OK: i32 = 0;
pub(crate) const INVALID: i32 = -1;
pub(crate) const BUSY: i32 = 1;
pub(crate) const FULL: i32 = 2;
pub(crate) const LATE: i32 = 3;
pub(crate) const OUT_OF_ORDER: i32 = 4;

pub struct TASound {
    control: UnsafeCell<SoundControl>,
    audio: UnsafeCell<SoundEngine>,
}

#[repr(C)]
pub struct TASoundState {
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

unsafe fn state(raw: *const TASoundState) -> Option<SoundState> {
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
pub unsafe extern "C" fn ta_sound_seed_from_utf8(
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
pub unsafe extern "C" fn ta_sound_intensity_from_level(level: i32, out: *mut f32) -> i32 {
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
pub unsafe extern "C" fn ta_sound_create(rate: u32, raw: *const TASoundState) -> *mut TASound {
    let Some((control, audio)) = state(raw).and_then(|state| SoundEngine::prepare(rate, state))
    else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(TASound {
        control: UnsafeCell::new(control),
        audio: UnsafeCell::new(audio),
    }))
}

/// # Safety
/// `handle` must be null or live. Serialize this call with control calls.
#[no_mangle]
pub unsafe extern "C" fn ta_sound_next_frame(handle: *const TASound) -> u64 {
    handle
        .as_ref()
        .map_or(0, |h| (&*h.control.get()).next_frame())
}

/// # Safety
/// `handle` must be null or live. Serialize this call with control calls.
#[no_mangle]
pub unsafe extern "C" fn ta_sound_missed_cues(handle: *const TASound) -> u64 {
    handle
        .as_ref()
        .map_or(0, |h| (&*h.control.get()).missed_cues())
}

/// # Safety
/// `handle` must be null or live and used by one control caller at a time.
/// `raw` follows the creation contract. Non-null `transition` must be a
/// readable C string and non-null `accepted` writable for one `u64`.
#[no_mangle]
pub unsafe extern "C" fn ta_sound_apply_state(
    handle: *mut TASound,
    raw: *const TASoundState,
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
pub unsafe extern "C" fn ta_sound_trigger(
    handle: *mut TASound,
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
pub unsafe extern "C" fn ta_sound_render(
    handle: *mut TASound,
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
pub unsafe extern "C" fn ta_sound_destroy(handle: *mut TASound) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    struct Counted;
    thread_local! { static COUNTS: Cell<Option<[u64; 3]>> = const { Cell::new(None) }; }
    #[global_allocator]
    static ALLOCATOR: Counted = Counted;

    fn charge(index: usize) {
        let _ = COUNTS.try_with(|counts| {
            if let Some(mut pending) = counts.get() {
                pending[index] += 1;
                counts.set(Some(pending));
            }
        });
    }

    unsafe impl GlobalAlloc for Counted {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            charge(0);
            System.alloc(layout)
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            charge(1);
            System.realloc(ptr, layout, size)
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            charge(2);
            System.dealloc(ptr, layout)
        }
    }

    #[test]
    fn c_render_rejects_misaligned_storage_before_borrowing_it() {
        let state = TASoundState {
            scene: c"scifi".as_ptr(),
            style: c"ambient".as_ptr(),
            intensity: 3,
            seed: 0x97e12fc417cf2010,
            silence: 0,
        };
        let mut storage = [0x5ca1_ab1e_u32; 3];
        let stereo = storage.as_mut_ptr().cast::<u8>().wrapping_add(1).cast();
        unsafe {
            let handle = ta_sound_create(48_000, &state);
            assert!(!handle.is_null());
            assert_eq!(ta_sound_render(handle, stereo, 1, 1), INVALID);
            assert_eq!(ta_sound_next_frame(handle), 0);
            ta_sound_destroy(handle);
        }
        assert_eq!(storage, [0x5ca1_ab1e; 3]);
        println!("C render: misaligned storage rejected without writing or advancing");
    }

    #[test]
    fn c_transport_matches_rust_without_callback_heap_activity() {
        let rate = 44_100;
        let initial = TASoundState {
            scene: c"scifi".as_ptr(),
            style: c"ambient".as_ptr(),
            intensity: 3,
            seed: 0x97e12fc417cf2010,
            silence: 0,
        };
        let next = TASoundState {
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
            let handle = ta_sound_create(rate, &initial);
            assert!(!handle.is_null());
            assert_eq!(
                ta_sound_apply_state(handle, &next, c"immediate".as_ptr(), 317, ptr::null_mut()),
                OK
            );
            assert_eq!(
                ta_sound_trigger(handle, c"porte".as_ptr(), 350, ptr::null_mut()),
                OK
            );
            for block in c.chunks_mut(254) {
                let size = block.len() as u32 / 2;
                COUNTS.set(Some([0; 3]));
                let status = ta_sound_render(handle, block.as_mut_ptr(), size, size);
                let counts = COUNTS.replace(None).unwrap();
                assert_eq!(status, OK);
                for (total, count) in heap.iter_mut().zip(counts) {
                    *total += count;
                }
            }
            ta_sound_destroy(handle);
        }
        assert!(rust.iter().zip(c).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(heap, [0; 3]);
        println!("C = Rust: 4096 stereo frames at 44.1 kHz, alloc/realloc/free {heap:?}");
    }
}
