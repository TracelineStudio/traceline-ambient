//! JNI control and native stereo rendering for host-owned audio streams.

mod score_playback;

#[path = "../../bridge-common/score.rs"]
mod score_abi;

#[path = "../../bridge-common/sound.rs"]
mod sound;
#[cfg(test)]
#[path = "../../bridge-common/test_heap.rs"]
mod test_heap;
pub use sound::*;

use jni::{
    errors::{Result, ThrowRuntimeExAndDefault},
    jni_str,
    objects::{JByteArray, JByteBuffer, JClass, JString},
    sys::{jboolean, jfloat, jint, jlong},
    Env, EnvUnowned,
};
use std::{ffi::CString, ptr};

fn handle(raw: jlong) -> *mut TAReadingV1 {
    usize::try_from(raw as u64)
        .ok()
        .map_or(ptr::null_mut(), |addr| addr as *mut TAReadingV1)
}

fn name(env: &Env<'_>, value: JString<'_>) -> Result<Option<CString>> {
    if value.is_null() {
        return Ok(None);
    }
    Ok(CString::new(value.try_to_string(env)?).ok())
}

fn state(
    scene: &CString,
    style: &CString,
    intensity: jint,
    seed: jlong,
    silence: jboolean,
) -> TAReadingStateV1 {
    TAReadingStateV1 {
        scene: scene.as_ptr(),
        style: style.as_ptr(),
        intensity,
        seed: seed as u64,
        silence: u32::from(silence),
    }
}

fn accepted_or_error(status: jint, frame: u64) -> jlong {
    match status {
        OK => frame as jlong,
        INVALID => -1,
        BUSY => -2,
        FULL => -3,
        LATE => -4,
        OUT_OF_ORDER => -5,
        _ => unreachable!("unknown sound status"),
    }
}

// A nonzero handle is an opaque pointer owned by the caller, not an ID.
// As with C, only a live handle may be used, one serialized producer may
// control it, and destruction requires exclusive ownership after draining.
#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_create<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    rate: jint,
    scene: JString<'a>,
    style: JString<'a>,
    intensity: jint,
    seed: jlong,
    silence: jboolean,
) -> jlong {
    env.with_env(|env| -> Result<_> {
        let (Some(scene), Some(style)) = (name(env, scene)?, name(env, style)?) else {
            return Ok(0);
        };
        let raw = state(&scene, &style, intensity, seed, silence);
        Ok(unsafe { ta_reading_v1_create(rate as u32, &raw) } as usize as jlong)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_applyState<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    session: jlong,
    scene: JString<'a>,
    style: JString<'a>,
    intensity: jint,
    seed: jlong,
    silence: jboolean,
    transition: JString<'a>,
    frame: jlong,
) -> jlong {
    env.with_env(|env| -> Result<_> {
        let (Some(scene), Some(style), Some(transition)) =
            (name(env, scene)?, name(env, style)?, name(env, transition)?)
        else {
            return Ok(i64::from(INVALID));
        };
        if frame < -1 {
            return Ok(i64::from(INVALID));
        }
        let raw = state(&scene, &style, intensity, seed, silence);
        let mut accepted = 0;
        let status = unsafe {
            ta_reading_v1_apply_state(
                handle(session),
                &raw,
                transition.as_ptr(),
                frame as u64,
                &mut accepted,
            )
        };
        Ok(accepted_or_error(status, accepted))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_trigger<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    session: jlong,
    event: JString<'a>,
    frame: jlong,
) -> jlong {
    env.with_env(|env| -> Result<_> {
        let Some(event) = name(env, event)? else {
            return Ok(i64::from(INVALID));
        };
        if frame < -1 {
            return Ok(i64::from(INVALID));
        }
        let mut accepted = 0;
        let status = unsafe {
            ta_reading_v1_trigger(handle(session), event.as_ptr(), frame as u64, &mut accepted)
        };
        Ok(accepted_or_error(status, accepted))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_nextFrame(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    session: jlong,
) -> jlong {
    unsafe { ta_reading_v1_next_frame(handle(session)) as jlong }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_missedCues(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    session: jlong,
) -> jlong {
    unsafe { ta_reading_v1_missed_cues(handle(session)) as jlong }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_seedFromUtf8<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    bytes: JByteArray<'a>,
) -> jlong {
    env.with_env(|env| -> Result<_> {
        let mut seed = 0;
        if bytes.is_null() || {
            let utf8 = env.convert_byte_array(bytes)?;
            unsafe { ta_reading_v1_seed_from_utf8(utf8.as_ptr(), utf8.len(), &mut seed) != OK }
        } {
            env.throw_new(
                jni_str!("java/lang/IllegalArgumentException"),
                jni_str!("Expected a non-null array of UTF-8 bytes"),
            )?;
        }
        Ok(seed as jlong)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_intensityFromLevel(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    level: jint,
) -> jfloat {
    let mut value = -1.0;
    unsafe { ta_reading_v1_intensity_from_level(level, &mut value) };
    value
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_destroy(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    session: jlong,
) {
    unsafe { ta_reading_v1_destroy(handle(session)) }
}

fn score_handle(raw: jlong) -> *mut TAReadingScoreV1 {
    usize::try_from(raw as u64).map_or(ptr::null_mut(), |addr| addr as *mut TAReadingScoreV1)
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_parseScoreNative<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    bytes: JByteArray<'a>,
    seed: jlong,
    diagnostic: JByteBuffer<'a>,
) -> jlong {
    env.with_env(|env| -> Result<_> {
        let message = env.get_direct_buffer_address(&diagnostic)?;
        let capacity = env.get_direct_buffer_capacity(&diagnostic)?;
        if capacity < size_of::<u32>() || !message.cast::<u32>().is_aligned() || bytes.is_null() {
            return Ok(i64::from(INVALID));
        }
        let len = bytes.len(env)?;
        let utf8 = if len <= traceline_score::ReadingScore::MAX_TEXT_BYTES {
            env.convert_byte_array(&bytes)?
        } else {
            Vec::new()
        };
        let mut score = ptr::null_mut();
        // The Java wrapper gives this call exclusive access to a fresh direct buffer.
        let status = unsafe {
            ta_reading_v1_score_parse(
                utf8.as_ptr(),
                len,
                seed as u64,
                &mut score,
                message.cast(),
                message.add(size_of::<u32>()),
                capacity - size_of::<u32>(),
            )
        };
        Ok(if status == OK {
            score as usize as jlong
        } else {
            i64::from(status)
        })
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_destroyScore(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    score: jlong,
) {
    unsafe { ta_reading_v1_score_destroy(score_handle(score)) }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_createScore(
    _env: EnvUnowned<'_>,
    _class: JClass<'_>,
    rate: jint,
    score: jlong,
    silence: jboolean,
) -> jlong {
    unsafe {
        ta_reading_v1_create_score(rate as u32, score_handle(score), u32::from(silence)) as usize
            as jlong
    }
}

#[no_mangle]
extern "system" fn Java_org_traceline_ambient_ReadingSoundV1_applyScore<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    session: jlong,
    score: jlong,
    silence: jboolean,
    transition: JString<'a>,
    frame: jlong,
) -> jlong {
    env.with_env(|env| -> Result<_> {
        let Some(transition) = name(env, transition)? else {
            return Ok(i64::from(INVALID));
        };
        if frame < -1 {
            return Ok(i64::from(INVALID));
        }
        let mut accepted = 0;
        let status = unsafe {
            ta_reading_v1_apply_score(
                handle(session),
                score_handle(score),
                u32::from(silence),
                transition.as_ptr(),
                frame as u64,
                &mut accepted,
            )
        };
        Ok(accepted_or_error(status, accepted))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
