use crate::score_abi::*;
use jni::{
    errors::{Result, ThrowRuntimeExAndDefault},
    jni_str,
    objects::{JByteArray, JByteBuffer, JClass},
    sys::{jboolean, jbyteArray, jint, jlong},
    Env, EnvUnowned,
};
use std::ptr;
use traceline_score::Piece;

fn handle<T>(raw: jlong) -> *mut T {
    usize::try_from(raw as u64).map_or(ptr::null_mut(), |addr| addr as *mut T)
}

fn input(env: &Env<'_>, bytes: JByteArray<'_>) -> Result<Vec<i8>> {
    if bytes.is_null() {
        return Ok(Vec::new());
    }
    let len = bytes.len(env)?.min(Piece::MAX_DOCUMENT_BYTES + 1);
    let mut prefix = vec![0; len];
    bytes.get_region(env, 0, &mut prefix)?;
    Ok(prefix)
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
extern "system" fn Java_org_traceline_ambient_ScorePlayback_companionNameNative<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    text: JByteArray<'a>,
) -> jbyteArray {
    env.with_env(|env| -> Result<_> {
        let text = input(env, text)?;
        let mut length = 0;
        let status = unsafe {
            ta_score_v1_companion_name(
                text.as_ptr().cast(),
                text.len(),
                ptr::null_mut(),
                0,
                &mut length,
            )
        };
        if status != 0 {
            env.throw_new(
                jni_str!("java/lang/IllegalArgumentException"),
                jni_str!("Supply a score of at most 1 MiB in UTF-8"),
            )?;
            return Ok(ptr::null_mut());
        }
        if length == 0 {
            return Ok(ptr::null_mut());
        }
        let mut name = vec![0; length];
        let status = unsafe {
            ta_score_v1_companion_name(
                text.as_ptr().cast(),
                text.len(),
                name.as_mut_ptr(),
                name.len(),
                &mut length,
            )
        };
        if status != 0 {
            env.throw_new(
                jni_str!("java/lang/IllegalStateException"),
                jni_str!("Companion name length changed"),
            )?;
            return Ok(ptr::null_mut());
        }
        Ok(env.byte_array_from_slice(&name)?.into_raw())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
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
        let text = input(env, text)?;
        let name = input(env, name)?;
        let companion = input(env, companion)?;
        diagnostic(env, buffer, |out, line, msg, capacity| unsafe {
            ta_score_v1_parse(
                text.as_ptr().cast(),
                text.len(),
                name.as_ptr().cast(),
                name.len(),
                companion.as_ptr().cast(),
                companion.len(),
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
extern "system" fn Java_org_traceline_ambient_ScorePlayback_framesNative(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    renderer: jlong,
) -> jlong {
    unsafe { ta_score_v1_frames(handle(renderer)) as jlong }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_overNative(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    renderer: jlong,
) -> jboolean {
    unsafe { ta_score_v1_over(handle(renderer)) != 0 }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_destroyScoreNative(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    score: jlong,
) {
    unsafe { ta_score_v1_destroy(handle(score)) }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ScorePlayback_destroyRendererNative(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    renderer: jlong,
) {
    unsafe { ta_score_v1_renderer_destroy(handle(renderer)) }
}
