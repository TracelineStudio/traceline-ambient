use crate::score_abi::*;
use jni::{
    errors::{Result, ThrowRuntimeExAndDefault},
    objects::{JByteArray, JByteBuffer, JClass},
    sys::{jboolean, jint, jlong},
    Env, EnvUnowned,
};
use std::ptr;
use traceline_score::Piece;

fn handle<T>(raw: jlong) -> *mut T {
    usize::try_from(raw as u64).map_or(ptr::null_mut(), |addr| addr as *mut T)
}

fn input(env: &mut Env<'_>, bytes: JByteArray<'_>) -> Result<(Vec<u8>, usize)> {
    if bytes.is_null() {
        return Ok((Vec::new(), 0));
    }
    let len = bytes.len(env)?;
    // The C parser rejects an oversized range without reading its bytes.
    let copy = if len <= Piece::MAX_DOCUMENT_BYTES {
        env.convert_byte_array(bytes)?
    } else {
        Vec::new()
    };
    Ok((copy, len))
}

fn diagnostic<T>(
    env: &mut Env<'_>,
    buffer: JByteBuffer<'_>,
    construct: impl FnOnce(*mut *mut T, *mut u32, *mut u8, usize) -> i32,
) -> Result<jlong> {
    let address = env.get_direct_buffer_address(&buffer)?;
    let capacity = env.get_direct_buffer_capacity(&buffer)?;
    let prefix = size_of::<i32>() + size_of::<u32>();
    if capacity <= prefix || !address.cast::<i32>().is_aligned() {
        return Ok(0);
    }
    let mut out = ptr::null_mut();
    // The private Java native methods always receive fresh diagnostic storage.
    unsafe {
        let status = construct(
            &mut out,
            address.add(size_of::<i32>()).cast(),
            address.add(prefix),
            capacity - prefix,
        );
        address.cast::<i32>().write(status);
    }
    Ok(out as usize as jlong)
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_abiVersion(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
) -> jint {
    ta_score_abi_version() as jint
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_parseNative<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    text: JByteArray<'a>,
    name: JByteArray<'a>,
    companion: JByteArray<'a>,
    buffer: JByteBuffer<'a>,
) -> jlong {
    env.with_env(|env| -> Result<_> {
        let (text, text_len) = input(env, text)?;
        let (name, name_len) = input(env, name)?;
        let (companion, companion_len) = input(env, companion)?;
        diagnostic(env, buffer, |out, line, msg, capacity| unsafe {
            ta_score_v1_parse(
                text.as_ptr(),
                text_len,
                name.as_ptr(),
                name_len,
                companion.as_ptr(),
                companion_len,
                out,
                line,
                msg,
                capacity,
            )
        })
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_prepareNative<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    score: jlong,
    rate: jint,
    seed: jlong,
    spatial: jint,
    buffer: JByteBuffer<'a>,
) -> jlong {
    env.with_env(|env| {
        diagnostic(env, buffer, |out, line, msg, capacity| unsafe {
            ta_score_v1_prepare(
                handle(score),
                rate as u32,
                seed as u64,
                spatial as u32,
                out,
                line,
                msg,
                capacity,
            )
        })
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_renderWorkerNative<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    renderer: jlong,
    buffer: JByteBuffer<'a>,
    frames: jint,
) -> jint {
    env.with_env(|env| -> Result<_> {
        let (Ok(address), Ok(capacity)) = (
            env.get_direct_buffer_address(&buffer),
            env.get_direct_buffer_capacity(&buffer),
        ) else {
            return Ok(BUFFER_ERROR);
        };
        let capacity = (capacity / (2 * size_of::<f32>())).min(u32::MAX as usize) as u32;
        // Java rejects non-direct and read-only views. The worker owns both
        // borrows exclusively, so the C path can validate and render normally.
        Ok(
            unsafe {
                ta_score_v1_render(handle(renderer), address.cast(), frames as u32, capacity)
            },
        )
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_frames(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    renderer: jlong,
) -> jlong {
    unsafe { ta_score_v1_frames(handle(renderer)) as jlong }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_over(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    renderer: jlong,
) -> jboolean {
    unsafe { ta_score_v1_over(handle(renderer)) != 0 }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_destroyScore(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    score: jlong,
) {
    unsafe { ta_score_v1_destroy(handle(score)) }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_destroyRenderer(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    renderer: jlong,
) {
    unsafe { ta_score_v1_renderer_destroy(handle(renderer)) }
}
