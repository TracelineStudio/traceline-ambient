#ifdef __APPLE__
#define _DARWIN_C_SOURCE
#else
#define _POSIX_C_SOURCE 200809L
#endif

#include "TracelineReadingV1.h"

#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "../../bridge-common/reading_probe.h"
#include "../../bridge-common/reading_budget.h"

#define RATE 48000
#define BLOCK 128
#define MEASURES 4096

static size_t render(TAReadingV1 *sound, float *pcm, size_t frames, int mixed) {
    const uint32_t sizes[] = {7, 61, 19, 127, 4};
    size_t i = 0;
    for (size_t cursor = 0; cursor < frames; i++) {
        uint32_t step = mixed ? sizes[i % 5] : BLOCK;
        if (step > frames - cursor) step = (uint32_t)(frames - cursor);
        assert(ta_reading_v1_render(sound, pcm + 2 * cursor, step, step) == TA_READING_V1_OK);
        cursor += step;
    }
    return i;
}

static void arrange(TAReadingV1 *sound, TAReadingStateV1 next) {
    uint64_t accepted = UINT64_MAX;
    assert(ta_reading_v1_apply_state(sound, &next, "immediate", 2391, &accepted) == TA_READING_V1_OK && accepted == 2391);
    assert(ta_reading_v1_trigger(sound, "cloche", 2391, &accepted) == TA_READING_V1_OK && accepted == 2391);
    assert(ta_reading_v1_trigger(sound, "pas", 2390, &accepted) == TA_READING_V1_OUT_OF_ORDER && accepted == 2391);
    next.silence = 1;
    assert(ta_reading_v1_apply_state(sound, &next, "lente", 5631, NULL) == TA_READING_V1_OK);
    assert(ta_reading_v1_trigger(sound, "alarme", 7200, NULL) == TA_READING_V1_OK);
    next.silence = 0;
    assert(ta_reading_v1_apply_state(sound, &next, "phrase", 8000, NULL) == TA_READING_V1_OK);
}

static int compare(const void *p, const void *q) {
    uint64_t a = *(const uint64_t *)p, b = *(const uint64_t *)q;
    return (a > b) - (a < b);
}

static void budget(TAReadingStateV1 one, TAReadingStateV1 two) {
    TAReadingV1 *sound = ta_reading_v1_create(RATE, &one);
    assert(sound);
    uint64_t timing[MEASURES];
    float pcm[2 * BLOCK];
    for (size_t i = 0; i < MEASURES / 16; i++) {
        TAReadingStateV1 next = i % 2 == 0 ? two : one;
        assert(ta_reading_v1_apply_state(sound, &next, "immediate", TA_READING_V1_NEXT, NULL) == TA_READING_V1_OK);
        assert(ta_reading_v1_trigger(sound, "cloche", TA_READING_V1_NEXT, NULL) == TA_READING_V1_OK);
        for (size_t j = 0; j < 19; j++) {
            uint64_t start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
            int status = ta_reading_v1_render(sound, pcm, BLOCK, BLOCK);
            uint64_t duration = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start;
            assert(status == TA_READING_V1_OK);
            if (j < 16) timing[i * 16 + j] = duration;
        }
    }
    ta_reading_v1_destroy(sound);
    qsort(timing, MEASURES, sizeof(*timing), compare);
    uint64_t period = UINT64_C(1000000000) * BLOCK / RATE;
    size_t over = 0;
    for (size_t i = 0; i < MEASURES; i++) if (timing[i] >= period) over++;
    printf("%d overlapping %d-frame callbacks @ %d Hz: p50 %.3f ms, p99 %.3f ms, max %.3f ms, period %.3f ms, over %zu\n",
           MEASURES, BLOCK, RATE, timing[MEASURES / 2] / 1e6,
           timing[MEASURES * 99 / 100] / 1e6, timing[MEASURES - 1] / 1e6, period / 1e6, over);
}

int main(int argc, char **argv) {
    if (run_budget(argc, argv)) return 0;
    const uint8_t seed_bytes[] = {'A', 0, 0xf0, 0x9f, 0x94, 0x94};
    const uint8_t bad[] = {0xc0, 0x80};
    uint64_t seed = 0;
    assert(ta_reading_v1_seed_from_utf8(seed_bytes, sizeof(seed_bytes), &seed) == TA_READING_V1_OK);
    assert(seed == UINT64_C(0xf0280e509d24c019));
    assert(ta_reading_v1_seed_from_utf8(bad, sizeof(bad), &seed) == TA_READING_V1_INVALID);
    assert(seed == UINT64_C(0xf0280e509d24c019));
    float intensity = -1.0f;
    assert(ta_reading_v1_intensity_from_level(3, &intensity) == TA_READING_V1_OK && intensity == 0.5f);
    assert(ta_reading_v1_intensity_from_level(6, &intensity) == TA_READING_V1_INVALID && intensity == 0.5f);
    TAReadingStateV1 one = {"scifi", "ambient", 3, seed, 0};
    TAReadingStateV1 two = {"taverne", "lofi", 4, seed + 1, 0};
    TAReadingStateV1 invalid = {"scifi", "ambient", 6, seed, 0};
    assert(!ta_reading_v1_create(RATE, &invalid) && !ta_reading_v1_create(0, &one));
    TAReadingV1 *a = ta_reading_v1_create(RATE, &one), *b = ta_reading_v1_create(RATE, &one);
    assert(a && b);
    assert(ta_reading_v1_apply_state(a, &two, "cut", 0, NULL) == TA_READING_V1_INVALID);
    assert(ta_reading_v1_trigger(a, "unknown", 0, NULL) == TA_READING_V1_INVALID);
    float valid[4] = {23, 24, 25, 26};
    int invalid_capacity = ta_reading_v1_render(a, valid, 2, 1);
    bool unchanged = valid[0] == 23 && valid[1] == 24 && valid[2] == 25 && valid[3] == 26;
    if (invalid_capacity != TA_READING_V1_INVALID || !unchanged) {
        fprintf(stderr, "Capacity check: status %d, sentinels %s\n", invalid_capacity, unchanged ? "unchanged" : "written");
        return EXIT_FAILURE;
    }
    assert(ta_reading_v1_render(a, NULL, 0, 0) == TA_READING_V1_INVALID);
    assert(ta_reading_v1_render(NULL, valid, 1, 1) == TA_READING_V1_INVALID && valid[0] == 23);
    assert(ta_reading_v1_next_frame(a) == 0);
    arrange(a, two);
    arrange(b, two);
    enum { frames = 10000 };
    float *pcm_a = calloc(2 * frames, sizeof(float)), *pcm_b = calloc(2 * frames, sizeof(float));
    assert(pcm_a && pcm_b);
    size_t fixed = render(a, pcm_a, frames, 0), mixed = render(b, pcm_b, frames, 1);
    assert(memcmp(pcm_a, pcm_b, 2 * frames * sizeof(float)) == 0);
    assert(ta_reading_v1_next_frame(a) == frames && ta_reading_v1_missed_cues(a) == 1);
    assert(ta_reading_v1_trigger(a, "pas", 0, NULL) == TA_READING_V1_LATE);
    for (size_t i = 2 * 7071; i < 2 * 8000; i++) assert(pcm_a[i] == 0.0f);
    int wide = 0;
    for (size_t i = 0; i < 2 * frames; i += 2) {
        wide |= pcm_a[i] != pcm_a[i + 1];
        assert(isfinite(pcm_a[i]) && isfinite(pcm_a[i + 1]));
    }
    assert(wide);
    free(pcm_a);
    free(pcm_b);
    ta_reading_v1_destroy(a);
    ta_reading_v1_destroy(b);
    printf("ta_reading_v1_*: %d stereo frames, %zu fixed and %zu mixed calls, exact PCM and one suppressed cue\n", frames, fixed, mixed);
    check_written_abi(one);
    ta_reading_v1_score_destroy(stress_score(7, false));
    ta_reading_v1_score_destroy(stress_score(7, true));
    if (argc == 2 && strcmp(argv[1], "--budget") == 0) budget(one, two);
    return 0;
}
