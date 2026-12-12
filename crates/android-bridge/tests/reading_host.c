#include "TracelineReadingSound.h"

#include <assert.h>
#include <stdbool.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#ifdef JVM_HOST
#include <jni.h>
#endif

enum { RATE = 48000, FRAMES = 10000, BLOCK = 128 };
static const uint8_t seed_text[] = {'A', 0, 0xf0, 0x9f, 0x94, 0x94};

static TASound *reference(void) {
    uint64_t seed;
    assert(ta_sound_seed_from_utf8(seed_text, sizeof seed_text, &seed) == TA_SOUND_OK);
    assert(seed == UINT64_C(0xf0280e509d24c019));
    TASoundState state = {"scifi", "ambient", 3, seed, 0};
    TASound *sound = ta_sound_create(RATE, &state);
    assert(sound);
    TASoundState next = {"taverne", "lofi", 4, seed + 1, 0};
    assert(ta_sound_apply_state(sound, &next, "immediate", 2391, NULL) == TA_SOUND_OK);
    assert(ta_sound_trigger(sound, "cloche", 2391, NULL) == TA_SOUND_OK);
    next.silence = 1;
    assert(ta_sound_apply_state(sound, &next, "lente", 5631, NULL) == TA_SOUND_OK);
    assert(ta_sound_trigger(sound, "alarme", 7200, NULL) == TA_SOUND_OK);
    next.silence = 0;
    assert(ta_sound_apply_state(sound, &next, "phrase", 8000, NULL) == TA_SOUND_OK);
    return sound;
}

static size_t render(TASound *sound, float *pcm, bool mixed) {
    const uint32_t sizes[] = {7, 61, 19, 127, 4};
    size_t calls = 0;
    for (uint32_t cursor = 0; cursor < FRAMES; calls++) {
        uint32_t frames = mixed ? sizes[calls % (sizeof sizes / sizeof *sizes)] : BLOCK;
        if (frames > FRAMES - cursor) frames = FRAMES - cursor;
        float out[2 * (BLOCK + 2)];
        out[0] = -9.0f;
        out[2 * frames + 1] = -8.0f;
        out[2 * frames + 2] = -7.0f;
        assert(ta_sound_render(sound, out + 1, frames, frames + 1) == TA_SOUND_OK);
        assert(out[0] == -9.0f && out[2 * frames + 1] == -8.0f && out[2 * frames + 2] == -7.0f);
        memcpy(pcm + 2 * cursor, out + 1, 2 * frames * sizeof(float));
        cursor += frames;
    }
    return calls;
}

static void check(TASound *candidate) {
    TASound *fixed = reference();
    float sentinel[] = {23, 24, 25, 26};
    _Alignas(float) unsigned char storage[8];
    assert(ta_sound_render(candidate, sentinel, 2, 1) == TA_SOUND_INVALID);
    assert(ta_sound_render(candidate, (float *)(storage + 1), 0, 0) == TA_SOUND_INVALID);
    assert(ta_sound_render(candidate, NULL, 0, 0) == TA_SOUND_INVALID);
    assert(ta_sound_render(NULL, sentinel, 1, 1) == TA_SOUND_INVALID);
#if UINTPTR_MAX == UINT32_MAX
    assert(ta_sound_render(candidate, sentinel, UINT32_MAX, UINT32_MAX) == TA_SOUND_INVALID);
    assert(ta_sound_render(candidate, sentinel, UINT32_C(1) << 28, UINT32_C(1) << 28)
           == TA_SOUND_INVALID);
#endif
    assert(ta_sound_render(candidate, sentinel, 0, 2) == TA_SOUND_OK);
    assert(sentinel[0] == 23 && sentinel[1] == 24 && sentinel[2] == 25 && sentinel[3] == 26);
    assert(ta_sound_next_frame(candidate) == 0);

    float want[2 * FRAMES], got[2 * FRAMES];
    size_t uniform = render(fixed, want, false), varied = render(candidate, got, true);
    assert(memcmp(want, got, sizeof got) == 0);
    assert(ta_sound_next_frame(candidate) == FRAMES && ta_sound_missed_cues(candidate) == 1);
    for (size_t i = 2 * 7071; i < 2 * 8000; i++) assert(got[i] == 0.0f);
    bool stereo = false;
    float jump = 0;
    for (size_t i = 0; i < 2 * FRAMES; i += 2) {
        assert(isfinite(got[i]) && isfinite(got[i + 1]));
        stereo |= got[i] != got[i + 1];
        if (i > 0) {
            jump = fmaxf(jump, fabsf(got[i] - got[i - 2]));
            jump = fmaxf(jump, fabsf(got[i + 1] - got[i - 1]));
        }
    }
    assert(stereo);
    ta_sound_destroy(fixed);
    printf("%zu-bit host: buffer guards held; %d stereo frames, %zu fixed and %zu mixed calls, exact PCM, one suppressed cue; max adjacent jump %.6f\n",
           8 * sizeof(void *), FRAMES, uniform, varied, jump);
    fflush(stdout);
}

#ifdef JVM_HOST
JNIEXPORT void JNICALL Java_org_traceline_ambient_ReadingHost_checkRender(
    JNIEnv *env, jclass type, jlong session) {
    (void)env;
    (void)type;
    check((TASound *)(uintptr_t)(uint64_t)session);
}
#else
int main(void) {
    TASound *candidate = reference();
    check(candidate);
    ta_sound_destroy(candidate);
    return 0;
}
#endif
