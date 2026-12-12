use jni::{
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::{JByteArray, JByteBuffer, JClass},
    sys::{jboolean, jint, jlong},
    EnvUnowned,
};
use traceline_ambient::{AmbientConfig, AmbientEngine, Piece};

fn score_handle(raw: jlong) -> *mut AmbientEngine {
    usize::try_from(raw as u64).map_or(std::ptr::null_mut(), |addr| addr as *mut AmbientEngine)
}

#[no_mangle]
extern "system" fn Java_org_traceline_player_ScoreNative_create<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    bytes: JByteArray<'a>,
    rate: jint,
    seed: jlong,
) -> jlong {
    env.with_env(|env| -> Result<_> {
        if bytes.is_null() || !(8_000..=384_000).contains(&rate) {
            return Ok(0);
        }
        let bytes = env.convert_byte_array(&bytes)?;
        let Some(piece) = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| Piece::parse(text).ok())
        else {
            return Ok(0);
        };
        let config = AmbientConfig {
            sample_rate: rate as u32,
            seed: seed as u64,
            ..AmbientConfig::default()
        };
        Ok(Box::into_raw(Box::new(AmbientEngine::with_piece(config, piece))) as usize as jlong)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_player_ScoreNative_render<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    session: jlong,
    buffer: JByteBuffer<'a>,
    frames: jint,
) -> jint {
    env.with_env(|env| -> Result<_> {
        let engine = score_handle(session);
        let Some(samples) = usize::try_from(frames).ok().and_then(|n| n.checked_mul(2)) else {
            return Ok(-1);
        };
        let Some(bytes) = samples.checked_mul(size_of::<f32>()) else {
            return Ok(-1);
        };
        if engine.is_null() || bytes > isize::MAX as usize {
            return Ok(-1);
        }
        let (Ok(address), Ok(capacity)) = (
            env.get_direct_buffer_address(&buffer),
            env.get_direct_buffer_capacity(&buffer),
        ) else {
            return Ok(-1);
        };
        let pcm = address.cast::<f32>();
        if bytes > capacity || !pcm.is_aligned() {
            return Ok(-1);
        }
        // The worker is the sole owner of a live handle and a writable,
        // zero-initialized direct buffer, and cannot write it concurrently.
        unsafe { (*engine).render(std::slice::from_raw_parts_mut(pcm, samples)) };
        Ok(frames)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_player_ScoreNative_destroy(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    session: jlong,
) -> jboolean {
    let engine = score_handle(session);
    if engine.is_null() {
        return false;
    }
    // Only the owning worker may call this, outside all render calls.
    drop(unsafe { Box::from_raw(engine) });
    true
}
