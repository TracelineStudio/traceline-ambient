#ifdef __APPLE__
#define _DARWIN_C_SOURCE
#else
#define _POSIX_C_SOURCE 200809L
#endif

#include "TracelineReadingSound.h"

#include <assert.h>
#include <stdbool.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../../bridge-common/reading_probe.h"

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

static size_t render(TASound *sound, float *pcm, uint32_t length, bool mixed) {
    const uint32_t sizes[] = {7, 61, 19, 127, 4};
    size_t calls = 0;
    for (uint32_t cursor = 0; cursor < length; calls++) {
        uint32_t frames = mixed ? sizes[calls % (sizeof sizes / sizeof *sizes)] : BLOCK;
        if (frames > length - cursor) frames = length - cursor;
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
    assert(ta_sound_render(candidate, sentinel, 2, 1) == TA_SOUND_INVALID);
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
    size_t uniform = render(fixed, want, FRAMES, false), varied = render(candidate, got, FRAMES, true);
    assert(memcmp(want, got, sizeof got) == 0);
    assert(ta_sound_next_frame(candidate) == FRAMES && ta_sound_missed_cues(candidate) == 1);
    for (size_t i = 2 * 7071; i < 2 * 8000; i++) assert(got[i] == 0.0f);
    bool stereo = false;
    for (size_t i = 0; i < 2 * FRAMES; i += 2) {
        assert(isfinite(got[i]) && isfinite(got[i + 1]));
        stereo |= got[i] != got[i + 1];
    }
    assert(stereo);
    ta_sound_destroy(fixed);
    printf("%zu-bit host: buffer guards held; %d stereo frames, %zu fixed and %zu mixed calls, exact PCM, one suppressed cue\n",
           8 * sizeof(void *), FRAMES, uniform, varied);
    fflush(stdout);
}

static const TASoundState musical_initial = {
    "scifi", "ambient", 3, UINT64_C(0x97e12fc417cf2010), 0
};
enum Mode { IMMEDIATE, PHRASE, SLOW, TRANSITION_COUNT };
static const char *transitions[TRANSITION_COUNT] = {
    [IMMEDIATE] = "immediate", [PHRASE] = "phrase", [SLOW] = "lente"
};

static TASound *initial_session(void) {
    TASound *sound = ta_sound_create(RATE, &musical_initial);
    assert(sound);
    return sound;
}

static void transition(TASound *sound, enum Mode mode, uint64_t frame) {
    TASoundState target = musical_initial;
    target.style = "lofi";
    static const char chapter[] = "Le quai de nuit";
    assert(ta_sound_seed_from_utf8((const uint8_t *)chapter, sizeof chapter - 1,
                                   &target.seed) == TA_SOUND_OK);
    assert(ta_sound_apply_state(sound, &target, transitions[mode], frame, NULL) == TA_SOUND_OK);
}

static float stereo_step(const float *a, const float *b) {
    return fmaxf(fabsf(a[0] - b[0]), fabsf(a[1] - b[1]));
}

static float max_step(const float *pcm, uint32_t from, uint32_t to) {
    float max = 0;
    for (uint32_t i = from; i < to; i++)
        max = fmaxf(max, stereo_step(pcm + 2 * (i - 1), pcm + 2 * i));
    return max;
}

static void check_transition(TASound *candidate, enum Mode mode, uint32_t request) {
    // Free ambient has a four-bar control grid at 80 BPM, with no reset of its loops.
    assert(mode >= IMMEDIATE && mode < TRANSITION_COUNT);
    const uint32_t grid = RATE * 12, window = 64;
    uint32_t start = mode == PHRASE ? (request / grid + 1) * grid : request;
    uint32_t duration = mode == IMMEDIATE ? RATE / 20 : mode == PHRASE ? RATE / 4 : grid;
    uint32_t end = start + duration, length = end + window;
    float *got = malloc(2 * length * sizeof(float));
    float *before = malloc(2 * length * sizeof(float));
    float *after = malloc(2 * (duration + window) * sizeof(float));
    assert(got && before && after);
    TASound *witness = initial_session();
    transition(witness, mode, request);
    render(witness, before, length, false);
    ta_sound_destroy(witness);
    render(candidate, got, length, true);
    assert(memcmp(before, got, 2 * length * sizeof(float)) == 0);

    witness = initial_session();
    render(witness, before, length, false);
    ta_sound_destroy(witness);
    witness = initial_session();
    transition(witness, IMMEDIATE, 0);
    render(witness, after, duration + window, false);
    ta_sound_destroy(witness);

    assert(memcmp(got, before, 2 * (start + 1) * sizeof(float)) == 0);
    assert(memcmp(got + 2 * end, after + 2 * duration, 2 * window * sizeof(float)) == 0);
    float start_ref = max_step(before, start - window, start + window);
    // The incoming witness also had a preparation fade. Its boundary
    // must not set the limit for the boundary being tested.
    float end_ref = fmaxf(max_step(before, end - window, end + window),
                          max_step(after, duration + 2, duration + window));
    float opening = max_step(got, start - window, start + window);
    float closing = max_step(got, end - window, end + window);
    float abrupt_start = stereo_step(before + 2 * (start - 1), after);
    float abrupt_end = stereo_step(before + 2 * (end - 1), after + 2 * duration);
    float open_limit = start_ref * 1.15f + 0.0001f, close_limit = end_ref * 1.15f + 0.0001f;
    printf("%s: PCM exact; fade [%u, %u); opening %.6f / %.6f limit; closing %.6f / %.6f limit; abrupt splices %.6f, %.6f\n",
           transitions[mode], start, end, opening, open_limit, closing, close_limit, abrupt_start, abrupt_end);
    fflush(stdout);
    assert(opening <= open_limit && closing <= close_limit);
    assert(abrupt_start > open_limit);
    assert(abrupt_end > close_limit);
    free(after);
    free(before);
    free(got);
}

#ifdef JVM_HOST
JNIEXPORT void JNICALL Java_org_traceline_ambient_ReadingHost_checkRender(
    JNIEnv *env, jclass type, jlong session) {
    (void)env;
    (void)type;
    check((TASound *)(uintptr_t)(uint64_t)session);
}

JNIEXPORT void JNICALL Java_org_traceline_ambient_ReadingHost_checkTransition(
    JNIEnv *env, jclass type, jlong session, jint mode, jint frame) {
    (void)env;
    (void)type;
    check_transition((TASound *)(uintptr_t)(uint64_t)session, (enum Mode)mode, (uint32_t)frame);
}
JNIEXPORT jbyteArray JNICALL Java_org_traceline_ambient_ReadingHost_writtenText(
    JNIEnv *env, jclass type) {
    (void)type;
    jsize len = sizeof reading_excerpt - 1;
    jbyteArray result = (*env)->NewByteArray(env, len);
    if (result) (*env)->SetByteArrayRegion(env, result, 0, len, (const jbyte *)reading_excerpt);
    return result;
}

JNIEXPORT void JNICALL Java_org_traceline_ambient_ReadingHost_checkWrittenRender(
    JNIEnv *env, jclass type, jlong session, jlong seed) {
    (void)env;
    (void)type;
    check_written_pcm((TASound *)(uintptr_t)(uint64_t)session, (uint64_t)seed);
}
JNIEXPORT void JNICALL Java_org_traceline_ambient_ReadingHost_checkScoreChange(
    JNIEnv *env, jclass type, jlong session, jlong seed) {
    (void)env;
    (void)type;
    check_score_change((TASound *)(uintptr_t)(uint64_t)session, (uint64_t)seed);
}
#else
#include "../../bridge-common/reading_budget.h"
int main(int argc, char **argv) {
    if ((argc == 4 || argc == 5) && strcmp(argv[1], "--reading-budget") == 0) {
        assert(argc == 4 || strcmp(argv[4], "lines") == 0 || strcmp(argv[4], "strings") == 0);
        reading_budget(argv[2], (uint32_t)strtoul(argv[3], NULL, 10),
                       argc == 5 && strcmp(argv[4], "strings") == 0);
        return 0;
    }
    TASound *candidate = reference();
    check(candidate);
    ta_sound_destroy(candidate);
    for (enum Mode mode = IMMEDIATE; mode < TRANSITION_COUNT; mode++) {
        uint32_t request = 244157;
        candidate = initial_session();
        transition(candidate, mode, request);
        check_transition(candidate, mode, request);
        ta_sound_destroy(candidate);
    }
    check_written_abi(musical_initial);
    return 0;
}
#endif
