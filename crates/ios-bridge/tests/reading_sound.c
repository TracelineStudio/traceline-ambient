#ifdef __APPLE__
#define _DARWIN_C_SOURCE
#else
#define _POSIX_C_SOURCE 200809L
#endif

#include "TracelineAmbient.h"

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

static size_t render(TASound *sound, float *pcm, size_t frames, int mixed) {
    const uint32_t sizes[] = {7, 61, 19, 127, 4};
    size_t i = 0;
    for (size_t cursor = 0; cursor < frames; i++) {
        uint32_t step = mixed ? sizes[i % 5] : BLOCK;
        if (step > frames - cursor) step = (uint32_t)(frames - cursor);
        assert(ta_sound_render(sound, pcm + 2 * cursor, step, step) == TA_SOUND_OK);
        cursor += step;
    }
    return i;
}

static void arrange(TASound *sound, TASoundState next) {
    uint64_t accepted = UINT64_MAX;
    assert(ta_sound_apply_state(sound, &next, "immediate", 2391, &accepted) == TA_SOUND_OK && accepted == 2391);
    assert(ta_sound_trigger(sound, "cloche", 2391, &accepted) == TA_SOUND_OK && accepted == 2391);
    assert(ta_sound_trigger(sound, "pas", 2390, &accepted) == TA_SOUND_OUT_OF_ORDER && accepted == 2391);
    next.silence = 1;
    assert(ta_sound_apply_state(sound, &next, "lente", 5631, NULL) == TA_SOUND_OK);
    assert(ta_sound_trigger(sound, "alarme", 7200, NULL) == TA_SOUND_OK);
    next.silence = 0;
    assert(ta_sound_apply_state(sound, &next, "phrase", 8000, NULL) == TA_SOUND_OK);
}

static void compatibility(void) {
    static const char score[] = "format 1\ntitle C bridge\n"
        "tempo 90\n[verse]\nbars 2\nstrings: [c3 g3 e4]:32\n";
    char *error = NULL;
    TAScore *parsed = ta_score_parse((const uint8_t *)score, strlen(score), &error);
    if (!parsed) fprintf(stderr, "Legacy score: %s\n", error);
    if (error) ta_score_error_free(error);
    assert(parsed && strcmp(ta_score_title(parsed), "C bridge") == 0);
    TAPlayer *old = ta_player_from_score(parsed, RATE, 42, 48);
    ta_score_destroy(parsed);
    assert(old && ta_player_is_quiet(old));
    ta_player_set_running(old, true);
    float left[BLOCK] = {0}, right[BLOCK] = {0};
    for (int i = 0; i < 32; i++) assert(ta_player_render(old, left, right, BLOCK, BLOCK));
    assert(ta_player_frames(old) == 32 * BLOCK && !ta_player_is_quiet(old));
    ta_player_set_running(old, false);
    assert(ta_player_render(old, left, right, BLOCK, BLOCK) && ta_player_is_quiet(old));
    assert(ta_player_frames(old) == 32 * BLOCK);
    ta_player_destroy(old);
    puts("ta_player_*: format 1 parsed and legacy pause held the position");
}

static int compare(const void *p, const void *q) {
    uint64_t a = *(const uint64_t *)p, b = *(const uint64_t *)q;
    return (a > b) - (a < b);
}

static void budget(TASoundState one, TASoundState two) {
    TASound *sound = ta_sound_create(RATE, &one);
    assert(sound);
    uint64_t timing[MEASURES];
    float pcm[2 * BLOCK];
    for (size_t i = 0; i < MEASURES / 16; i++) {
        TASoundState next = i % 2 == 0 ? two : one;
        assert(ta_sound_apply_state(sound, &next, "immediate", TA_SOUND_NEXT, NULL) == TA_SOUND_OK);
        assert(ta_sound_trigger(sound, "cloche", TA_SOUND_NEXT, NULL) == TA_SOUND_OK);
        for (size_t j = 0; j < 19; j++) {
            uint64_t start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
            int status = ta_sound_render(sound, pcm, BLOCK, BLOCK);
            uint64_t duration = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start;
            assert(status == TA_SOUND_OK);
            if (j < 16) timing[i * 16 + j] = duration;
        }
    }
    ta_sound_destroy(sound);
    qsort(timing, MEASURES, sizeof(*timing), compare);
    uint64_t period = UINT64_C(1000000000) * BLOCK / RATE;
    size_t over = 0;
    for (size_t i = 0; i < MEASURES; i++) if (timing[i] >= period) over++;
    printf("%d overlapping %d-frame callbacks @ %d Hz: p50 %.3f ms, p99 %.3f ms, max %.3f ms, period %.3f ms, over %zu\n",
           MEASURES, BLOCK, RATE, timing[MEASURES / 2] / 1e6,
           timing[MEASURES * 99 / 100] / 1e6, timing[MEASURES - 1] / 1e6, period / 1e6, over);
}

int main(int argc, char **argv) {
    if ((argc == 4 || argc == 5) && strcmp(argv[1], "--reading-budget") == 0) {
        assert(argc == 4 || strcmp(argv[4], "lines") == 0 || strcmp(argv[4], "strings") == 0);
        reading_budget(argv[2], (uint32_t)strtoul(argv[3], NULL, 10),
                       argc == 5 && strcmp(argv[4], "strings") == 0);
        return 0;
    }
    const uint8_t seed_bytes[] = {'A', 0, 0xf0, 0x9f, 0x94, 0x94};
    const uint8_t bad[] = {0xc0, 0x80};
    uint64_t seed = 0;
    assert(ta_sound_seed_from_utf8(seed_bytes, sizeof(seed_bytes), &seed) == TA_SOUND_OK);
    assert(seed == UINT64_C(0xf0280e509d24c019));
    assert(ta_sound_seed_from_utf8(bad, sizeof(bad), &seed) == TA_SOUND_INVALID);
    assert(seed == UINT64_C(0xf0280e509d24c019));
    float intensity = -1.0f;
    assert(ta_sound_intensity_from_level(3, &intensity) == TA_SOUND_OK && intensity == 0.5f);
    assert(ta_sound_intensity_from_level(6, &intensity) == TA_SOUND_INVALID && intensity == 0.5f);
    TASoundState one = {"scifi", "ambient", 3, seed, 0};
    TASoundState two = {"taverne", "lofi", 4, seed + 1, 0};
    TASoundState invalid = {"scifi", "ambient", 6, seed, 0};
    assert(!ta_sound_create(RATE, &invalid) && !ta_sound_create(0, &one));
    TASound *a = ta_sound_create(RATE, &one), *b = ta_sound_create(RATE, &one);
    assert(a && b);
    assert(ta_sound_apply_state(a, &two, "cut", 0, NULL) == TA_SOUND_INVALID);
    assert(ta_sound_trigger(a, "unknown", 0, NULL) == TA_SOUND_INVALID);
    float valid[4] = {23, 24, 25, 26};
    int invalid_capacity = ta_sound_render(a, valid, 2, 1);
    bool unchanged = valid[0] == 23 && valid[1] == 24 && valid[2] == 25 && valid[3] == 26;
    if (invalid_capacity != TA_SOUND_INVALID || !unchanged) {
        fprintf(stderr, "Capacity check: status %d, sentinels %s\n", invalid_capacity, unchanged ? "unchanged" : "written");
        return EXIT_FAILURE;
    }
    assert(ta_sound_render(a, NULL, 0, 0) == TA_SOUND_INVALID);
    assert(ta_sound_render(NULL, valid, 1, 1) == TA_SOUND_INVALID && valid[0] == 23);
    assert(ta_sound_next_frame(a) == 0);
    arrange(a, two);
    arrange(b, two);
    enum { frames = 10000 };
    float *pcm_a = calloc(2 * frames, sizeof(float)), *pcm_b = calloc(2 * frames, sizeof(float));
    assert(pcm_a && pcm_b);
    size_t fixed = render(a, pcm_a, frames, 0), mixed = render(b, pcm_b, frames, 1);
    assert(memcmp(pcm_a, pcm_b, 2 * frames * sizeof(float)) == 0);
    assert(ta_sound_next_frame(a) == frames && ta_sound_missed_cues(a) == 1);
    assert(ta_sound_trigger(a, "pas", 0, NULL) == TA_SOUND_LATE);
    for (size_t i = 2 * 7071; i < 2 * 8000; i++) assert(pcm_a[i] == 0.0f);
    int wide = 0;
    for (size_t i = 0; i < 2 * frames; i += 2) {
        wide |= pcm_a[i] != pcm_a[i + 1];
        assert(isfinite(pcm_a[i]) && isfinite(pcm_a[i + 1]));
    }
    assert(wide);
    free(pcm_a);
    free(pcm_b);
    ta_sound_destroy(a);
    ta_sound_destroy(b);
    printf("ta_sound_*: %d stereo frames, %zu fixed and %zu mixed calls, exact PCM and one suppressed cue\n", frames, fixed, mixed);
    compatibility();
    check_written_abi(one);
    ta_sound_score_destroy(stress_score(7, false));
    ta_sound_score_destroy(stress_score(7, true));
    if (argc == 2 && strcmp(argv[1], "--budget") == 0) budget(one, two);
    return 0;
}
