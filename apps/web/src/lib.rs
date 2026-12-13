use std::{cell::RefCell, str};
use traceline_score::{AmbientEngine, Piece, Spatial};

const CAPACITY_FRAMES: usize = 256;

struct Session {
    input: Vec<u8>,
    diagnostic: String,
    engine: Option<AmbientEngine>,
    stereo: [f32; CAPACITY_FRAMES * 2],
}

thread_local! {
    static SESSION: RefCell<Session> = const { RefCell::new(Session {
        input: Vec::new(),
        diagnostic: String::new(),
        engine: None,
        stereo: [0.0; CAPACITY_FRAMES * 2],
    }) };
}

// One instance belongs to one worklet. Only control calls can allocate;
// the worklet must not retain a memory view across those calls.
#[no_mangle]
extern "C" fn score_input(len: usize) -> *mut u8 {
    SESSION.with_borrow_mut(|session| {
        if session.engine.is_some() || len == 0 || len > Piece::MAX_DOCUMENT_BYTES {
            return std::ptr::null_mut();
        }
        session.input.resize(len, 0);
        session.input.as_mut_ptr()
    })
}

#[no_mangle]
extern "C" fn score_prepare(rate: u32) -> bool {
    SESSION.with_borrow_mut(|session| {
        if session.engine.is_some() {
            return false;
        }
        let input = std::mem::take(&mut session.input);
        match prepare(&input, rate) {
            Ok(engine) => {
                session.engine = Some(engine);
                session.diagnostic.clear();
                true
            }
            Err(diagnostic) => {
                session.diagnostic = diagnostic;
                false
            }
        }
    })
}

fn prepare(input: &[u8], rate: u32) -> Result<AmbientEngine, String> {
    let text = str::from_utf8(input).map_err(|_| "Save the score as UTF-8.")?;
    let piece = Piece::parse_document(text, |name| {
        Err(format!(
            "this example cannot load the album « {name} »: use a self-contained score"
        ))
    })
    .map_err(|error| error.to_string())?;
    AmbientEngine::prepare_piece((rate, 1, Spatial::Stereo), piece, None)
        .map_err(|error| error.to_string())
}

#[no_mangle]
extern "C" fn score_error_ptr() -> *const u8 {
    SESSION.with_borrow(|session| session.diagnostic.as_ptr())
}

#[no_mangle]
extern "C" fn score_error_len() -> usize {
    SESSION.with_borrow(|session| session.diagnostic.len())
}

#[no_mangle]
extern "C" fn score_output() -> *const f32 {
    SESSION.with_borrow(|session| session.stereo.as_ptr())
}

#[no_mangle]
extern "C" fn score_capacity() -> usize {
    CAPACITY_FRAMES
}

#[no_mangle]
extern "C" fn score_render(frames: usize) -> bool {
    if frames > CAPACITY_FRAMES {
        return false;
    }
    SESSION.with_borrow_mut(|session| {
        let Some(engine) = &mut session.engine else {
            return false;
        };
        engine.render(&mut session.stereo[..frames * 2]);
        true
    })
}
