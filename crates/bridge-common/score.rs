//! Versioned score playback shared by the iOS and Android libraries.

use std::{ffi::c_void, mem::MaybeUninit, ptr, slice, str};
use traceline_score::{AmbientEngine, Piece, RenderSpec, Spatial};

const OK: i32 = 0;
const INVALID: i32 = -1;
const TEXT_ERROR: i32 = -2;
pub(super) const BUFFER_ERROR: i32 = -3;

pub struct TAScoreV1(Piece);
pub struct TAScoreRendererV1(AmbientEngine);

#[no_mangle]
pub extern "C" fn ta_score_abi_version() -> u32 {
    1
}

struct Diagnostic {
    line: *mut u32,
    message: *mut u8,
    capacity: usize,
}

impl Diagnostic {
    fn valid(&self) -> bool {
        self.line.is_aligned()
            && self.capacity <= isize::MAX as usize
            && (self.capacity == 0 || !self.message.is_null())
    }

    unsafe fn write(&self, line: usize, message: &str) {
        if !self.line.is_null() {
            self.line.write(line as u32);
        }
        if self.capacity == 0 {
            return;
        }
        let mut len = 0;
        for ch in message.chars() {
            let mut utf8 = [0; 4];
            let bytes = if ch == '\0' { '\u{fffd}' } else { ch }
                .encode_utf8(&mut utf8)
                .as_bytes();
            if bytes.len() >= self.capacity - len {
                break;
            }
            ptr::copy_nonoverlapping(bytes.as_ptr(), self.message.add(len), bytes.len());
            len += bytes.len();
        }
        self.message.add(len).write(0);
    }
}

unsafe fn utf8<'a>(bytes: *const u8, len: usize) -> Result<&'a str, str::Utf8Error> {
    if len == 0 {
        Ok("")
    } else {
        str::from_utf8(slice::from_raw_parts(bytes, len))
    }
}

/// # Safety
/// Nonempty input and output ranges must be readable and writable respectively.
/// `name_bytes` must be aligned and writable. The ranges must not overlap.
#[no_mangle]
pub unsafe extern "C" fn ta_score_v1_companion_name(
    text: *const u8,
    text_bytes: usize,
    name: *mut u8,
    capacity: usize,
    name_bytes: *mut usize,
) -> i32 {
    if name_bytes.is_null() || !name_bytes.is_aligned() {
        return INVALID;
    }
    name_bytes.write(0);
    if (text.is_null() && text_bytes != 0)
        || (name.is_null() && capacity != 0)
        || capacity > isize::MAX as usize
    {
        return INVALID;
    }
    if text_bytes > Piece::MAX_DOCUMENT_BYTES {
        return TEXT_ERROR;
    }
    let Ok(text) = utf8(text, text_bytes) else {
        return TEXT_ERROR;
    };
    let Some(found) = Piece::companion_name(text) else {
        return OK;
    };
    name_bytes.write(found.len());
    if name.is_null() {
        return OK;
    }
    if capacity < found.len() {
        return BUFFER_ERROR;
    }
    ptr::copy_nonoverlapping(found.as_ptr(), name, found.len());
    OK
}

/// # Safety
/// Nonempty byte ranges must be readable (oversized input is not read).
/// Outputs must provide aligned writable storage and must not alias any input
/// or one another. All borrowed storage must remain valid during this call.
#[no_mangle]
pub unsafe extern "C" fn ta_score_v1_parse(
    text: *const u8,
    text_bytes: usize,
    companion_name: *const u8,
    name_bytes: usize,
    companion_text: *const u8,
    companion_bytes: usize,
    out: *mut *mut TAScoreV1,
    line: *mut u32,
    message: *mut u8,
    message_capacity: usize,
) -> i32 {
    if out.is_null() || !out.is_aligned() {
        return INVALID;
    }
    out.write(ptr::null_mut());
    let diagnostic = Diagnostic {
        line,
        message,
        capacity: message_capacity,
    };
    if !diagnostic.valid() {
        return INVALID;
    }
    if (text.is_null() && text_bytes != 0)
        || (companion_name.is_null() && name_bytes != 0)
        || (companion_text.is_null() && companion_bytes != 0)
        || (name_bytes == 0 && companion_bytes != 0)
    {
        diagnostic.write(
            0,
            "supply readable UTF-8 ranges and name the companion if supplied",
        );
        return INVALID;
    }
    if text_bytes > Piece::MAX_DOCUMENT_BYTES || name_bytes > Piece::MAX_DOCUMENT_BYTES {
        diagnostic.write(0, "the score or companion name exceeds 1 MiB: shorten it");
        return TEXT_ERROR;
    }
    let (Ok(text), Ok(name)) = (utf8(text, text_bytes), utf8(companion_name, name_bytes)) else {
        diagnostic.write(
            0,
            "the score or companion name is not UTF-8: encode it as UTF-8",
        );
        return TEXT_ERROR;
    };
    match Piece::parse_document(text, |requested| {
        if name != requested {
            return Err(format!("supply the companion text for « {requested} »"));
        }
        if companion_bytes > Piece::MAX_DOCUMENT_BYTES {
            return Err(format!(
                "the album « {requested} » exceeds 1 MiB: shorten the companion notation"
            ));
        }
        utf8(companion_text, companion_bytes)
            .map_err(|_| format!("the album « {requested} » is not UTF-8: encode it as UTF-8"))
    }) {
        Ok(piece) => {
            diagnostic.write(0, "");
            out.write(Box::into_raw(Box::new(TAScoreV1(piece))));
            OK
        }
        Err(error) => {
            diagnostic.write(error.line, &error.message);
            TEXT_ERROR
        }
    }
}

/// # Safety
/// A non-null score must be live and exclusively owned with no calls pending.
#[no_mangle]
pub unsafe extern "C" fn ta_score_v1_destroy(score: *mut TAScoreV1) {
    if !score.is_null() {
        drop(Box::from_raw(score));
    }
}

/// # Safety
/// A non-null score must be live. Output pointers must be aligned, writable,
/// and mutually disjoint from one another and the score.
#[no_mangle]
pub unsafe extern "C" fn ta_score_v1_prepare(
    score: *const TAScoreV1,
    rate_hz: u32,
    seed: u64,
    spatial: u32,
    out: *mut *mut TAScoreRendererV1,
    line: *mut u32,
    message: *mut u8,
    message_capacity: usize,
) -> i32 {
    if out.is_null() || !out.is_aligned() {
        return INVALID;
    }
    out.write(ptr::null_mut());
    let diagnostic = Diagnostic {
        line,
        message,
        capacity: message_capacity,
    };
    if !diagnostic.valid() {
        return INVALID;
    }
    if score.is_null() || !score.is_aligned() {
        diagnostic.write(0, "supply a live score handle");
        return INVALID;
    }
    let spatial = match spatial {
        0 => Spatial::Stereo,
        1 => Spatial::Binaural,
        _ => {
            diagnostic.write(0, "choose stereo or binaural placement");
            return INVALID;
        }
    };
    let spec = match RenderSpec::new(rate_hz, seed, spatial) {
        Ok(spec) => spec,
        Err(error) => {
            diagnostic.write(0, &error.to_string());
            return INVALID;
        }
    };
    let engine = AmbientEngine::prepare_piece(spec, (*score).0.clone(), None).unwrap();
    diagnostic.write(0, "");
    out.write(Box::into_raw(Box::new(TAScoreRendererV1(engine))));
    OK
}

fn stereo_samples(frames: u32, capacity: u32, max_slice_bytes: usize) -> Option<usize> {
    let capacity_bytes = u64::from(capacity) * (2 * size_of::<f32>()) as u64;
    if frames > capacity || capacity_bytes > max_slice_bytes as u64 {
        return None;
    }
    Some(frames as usize * 2)
}

/// # Safety
/// The renderer must be live and used exclusively for this call. The aligned
/// buffer must cover `capacity_frames` writable stereo frames and be disjoint
/// from all renderer storage. Its samples need not be initialized.
#[no_mangle]
pub unsafe extern "C" fn ta_score_v1_render(
    renderer: *mut TAScoreRendererV1,
    interleaved: *mut c_void,
    frames: u32,
    capacity_frames: u32,
) -> i32 {
    if renderer.is_null() || !renderer.is_aligned() {
        return INVALID;
    }
    let stereo = interleaved.cast::<MaybeUninit<f32>>();
    if stereo.is_null() || !stereo.is_aligned() {
        return BUFFER_ERROR;
    }
    let Some(samples) = stereo_samples(frames, capacity_frames, isize::MAX as usize) else {
        return BUFFER_ERROR;
    };
    (*renderer)
        .0
        .render_uninit(slice::from_raw_parts_mut(stereo, samples));
    OK
}

/// # Safety
/// The renderer must be null or live, with no overlapping calls.
#[no_mangle]
pub unsafe extern "C" fn ta_score_v1_frames(renderer: *const TAScoreRendererV1) -> u64 {
    renderer
        .as_ref()
        .map_or(0, |renderer| renderer.0.frames_rendered())
}

/// # Safety
/// The renderer must be null or live, with no overlapping calls.
#[no_mangle]
pub unsafe extern "C" fn ta_score_v1_over(renderer: *const TAScoreRendererV1) -> u32 {
    renderer
        .as_ref()
        .map_or(0, |renderer| u32::from(renderer.0.over()))
}

/// # Safety
/// The renderer must be null or live. Stop and drain all callers first.
#[no_mangle]
pub unsafe extern "C" fn ta_score_v1_renderer_destroy(renderer: *mut TAScoreRendererV1) {
    if !renderer.is_null() {
        drop(Box::from_raw(renderer));
    }
}

#[cfg(test)]
#[path = "score_tests.rs"]
mod tests;
