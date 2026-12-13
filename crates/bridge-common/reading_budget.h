/* Portable release probe: no device I/O, just the native callback entry. */
#include <assert.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <time.h>

#define FOUR(s) s s s s
#define BAR_6 FOUR("[a2 e3 a3 c4 e4 g4]:4 ")
#define DRUMS "kick: " FOUR("x.x.") "\nsnare: " FOUR("x.x.") "\nhat: " FOUR("xxxx") "\n" \
              "open: " FOUR("x...") "\ncrash: " FOUR("x...") "\n"

/* The two permitted upper textures: three built-in mono lines, or a
 * six-note string chord with tails between strikes. Both play percussion. */
static const char reading_lines[] =
    "format 1\ntitle Shapes callback load\nkey a minor\ntempo 240\nrise 0\n"
    "[sound sequence]\nwave square\nwidth 0.5\npwm 0.3\ndetune 7\nlfo cutoff\ncutoff 900\n"
    "[sound lead]\nwave saw\ninterval 12\nnoise 0.12\nsub 0.3\ncutoff 3000\n"
    "[sound bass]\nwave square\nlfo width\nsub 0.3\ndetune 7\n"
    "[all]\nbars 1\nwind 0.4\necho 3\n"
    "sequence: a3:4 e4:4 a4:4 c5:4\n"
    "lead: a4:4 c5:4 e5:4 a5:4\n"
    "bass: a2:4 e3:4 a2:4 c3:4\n"
    DRUMS;

static const char reading_strings[] =
    "format 1\ntitle Strings callback load\nkey a minor\ntempo 240\nrise 0\n"
    "[all]\nbars 1\nwind 0.4\necho 3\n"
    "strings: " BAR_6 "\n"
    DRUMS "clap: " FOUR("x...") "\n";

static uint64_t ticks(void) {
    struct timespec time;
    int rc = clock_gettime(CLOCK_MONOTONIC, &time);
    assert(rc == 0);
    return (uint64_t)time.tv_sec * UINT64_C(1000000000) + (uint64_t)time.tv_nsec;
}

static int by_duration(const void *p, const void *q) {
    uint64_t a = *(const uint64_t *)p, b = *(const uint64_t *)q;
    return (a > b) - (a < b);
}

static uint64_t peak_kib(void) {
    struct rusage usage;
    assert(getrusage(RUSAGE_SELF, &usage) == 0);
#ifdef __APPLE__
    return (uint64_t)usage.ru_maxrss / 1024;
#else
    return (uint64_t)usage.ru_maxrss;
#endif
}

static TASoundScore *stress_score(uint64_t seed, bool strings) {
    TASoundScore *score = NULL;
    uint32_t line = 0;
    uint8_t message[256] = {0};
    const char *text = strings ? reading_strings : reading_lines;
    int rc = ta_sound_score_parse((const uint8_t *)text, strlen(text), seed,
                                  &score, &line, message, sizeof message);
    if (rc != TA_SOUND_OK) fprintf(stderr, "Stress score line %u: %s\n", line, message);
    assert(rc == TA_SOUND_OK && score);
    return score;
}

static void reading_budget(const char *scenario, uint32_t block, bool strings) {
    enum { RATE = 48000, MEASURES = 4096 };
    assert(block == 128 || block == 256);
    TASoundState scene = {"scifi", "ambient", 3, 7, 0};
    TASoundState other = {"taverne", "lofi", 4, 9, 0};
    bool first_score = strcmp(scenario, "score") == 0 || strcmp(scenario, "score-score") == 0;
    bool second_score = strcmp(scenario, "scene-score") == 0 || strcmp(scenario, "score-score") == 0;
    bool solo = strcmp(scenario, "scene") == 0 || strcmp(scenario, "score") == 0;
    assert(solo || second_score || strcmp(scenario, "scene-scene") == 0);
    TASoundScore *a = first_score ? stress_score(7, strings) : NULL;
    TASoundScore *b = second_score ? stress_score(9, strings) : NULL;
    uint64_t empty = peak_kib();
    TASound *audio = a ? ta_sound_create_score(RATE, a, 0) : ta_sound_create(RATE, &scene);
    assert(audio);
    float pcm[2 * 256];
    // At 240 BPM all melodic tracks start together every 12,000 frames.
    // Align the decks so the incoming and outgoing peaks share a callback.
    const uint32_t beat = RATE / 4;
    for (uint32_t at = 0; at < beat;) {
        uint32_t take = beat - at < block ? beat - at : block;
        assert(ta_sound_render(audio, pcm, take, block) == TA_SOUND_OK);
        at += take;
    }
    uint64_t single = peak_kib();
    uint64_t timing[MEASURES];
    const uint64_t period = UINT64_C(1000000000) * block / RATE;
    const uint32_t fade = RATE / 20;
    const uint32_t calls_per_fade = (fade + block - 1) / block;
    const size_t count = solo ? MEASURES : MEASURES / calls_per_fade * calls_per_fade;
    for (size_t i = 0; i < count; i++) {
        if (!solo && i % calls_per_fade == 0) {
            if (i != 0) {
                // Pad the incoming deck to its next downbeat, after all
                // four short cues have ended. None of that padding is timed.
                for (uint32_t tail = calls_per_fade * block; tail < beat;) {
                    uint32_t take = beat - tail < block ? beat - tail : block;
                    assert(ta_sound_render(audio, pcm, take, block) == TA_SOUND_OK);
                    tail += take;
                }
            }
            const bool forward = i / calls_per_fade % 2 == 0;
            const TASoundScore *score = forward ? b : a;
            int rc = score ? ta_sound_apply_score(audio, score, 0, "immediate", TA_SOUND_NEXT, NULL)
                : ta_sound_apply_state(audio, forward ? &other : &scene, "immediate", TA_SOUND_NEXT, NULL);
            assert(rc == TA_SOUND_OK);
        }
        if ((!solo && i % calls_per_fade == 0) || (solo && i % (beat / block + 1) == 0)) {
            for (size_t cue = 0; cue < 4; cue++) {
                assert(ta_sound_trigger(audio, "craquement", TA_SOUND_NEXT, NULL) == TA_SOUND_OK);
            }
        }
        uint64_t start = ticks();
        int rc = ta_sound_render(audio, pcm, block, block);
        timing[i] = ticks() - start;
        assert(rc == TA_SOUND_OK);
    }
    uint64_t peak = peak_kib();
    uint64_t missed = ta_sound_missed_cues(audio);
    assert(missed == 0);
    ta_sound_destroy(audio);
    ta_sound_score_destroy(a);
    ta_sound_score_destroy(b);
    qsort(timing, count, sizeof *timing, by_duration);
    size_t overruns = 0;
    for (size_t i = 0; i < count; i++) overruns += timing[i] >= period;
    if (first_score || second_score) printf("Texture: %s\n", strings ? "strings" : "lines");
    printf("%s @ %d Hz / %u frames, %zu calls: p99 %.3f ms, p99.9 %.3f ms, max %.3f ms, period %.3f ms, overruns %zu; process peak RSS KiB before/one/peak=%" PRIu64 "/%" PRIu64 "/%" PRIu64 "; missed cues %" PRIu64 "\n",
           scenario, RATE, block, count, timing[(count * 99 + 99) / 100 - 1] / 1e6, timing[(count * 999 + 999) / 1000 - 1] / 1e6,
           timing[count - 1] / 1e6, period / 1e6, overruns, empty, single, peak, missed);
}
