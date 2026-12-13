/* Portable release probe: no device I/O, just the native callback entry. */
#include <assert.h>
#include <inttypes.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <time.h>

#define FOUR(s) s s s s
#define BAR_6 FOUR("[a2 e3 a3 c4 e4 g4] [a2 e3 a3 d4 e4 g4] " \
                   "[a2 e3 a3 c4 e4 g4] [a2 e3 a3 c4 e4 f4] ")
#define MODULATION "sequence.rate: 0.04 > 8 > 0.2\nsequence.depth: 0.4 > 1 > 0.4\n" \
                   "bass.rate: 0.125 > 9\nbass.depth: 0.3 > 0.8\nlead.depth: 0.2 > 0.6\n"
/* Each drum strikes at steps 0 and 5, where the incoming and outgoing
 * score decks start the overlap. */
#define OVERLAP_ACCENTS "x....x..x......."
#define DRUMS "kick: x.x..xx.x.x.....\nsnare: x...xx..x...x...\nhat: " FOUR("xxxx") "\n" \
              "open: " OVERLAP_ACCENTS "\ncrash: " OVERLAP_ACCENTS "\n"

/* The two permitted upper textures: three built-in mono lines, or a
 * six-note string chord with tails between strikes. Both play percussion. */
static const char reading_lines[] =
    "format 1\ntitle Shapes callback load\nkey a minor\ntempo 300\nrise 0\n"
    "[sound sequence]\nwave square\nwidth 0.5\npwm 0.3\ndetune 7\nlfo cutoff\ncutoff 900\n"
    "[sound lead]\nwave saw\ninterval 12\nnoise 0.12\nsub 0.3\ncutoff 3000\n"
    "[sound bass]\nwave square\nlfo width\nsub 0.3\ndetune 7\n"
    "[all]\nbars 1\nwind 0.4\necho 3\n"
    MODULATION
    "sequence: " FOUR("a3:1/2 e4:1/2 g4:1/2 a4:1/2 c5:1/2 a4:1/2 g4:1/2 e4:1/2 ") "\n"
    "lead: " FOUR("a4:1/2 c5:1/2 e5:1/2 g5:1/2 a5:1/2 e5:1/2 c5:1/2 e5:1/2 ") "\n"
    "bass: " FOUR("a2:1/2 e3:1/2 a2:1/2 c3:1/2 e3:1/2 a2:1/2 e3:1/2 a2:1/2 ") "\n"
    DRUMS;

static const char reading_strings[] =
    "format 1\ntitle Strings callback load\nkey a minor\ntempo 300\nrise 0\n"
    "[all]\nbars 1\nwind 0.4\necho 3\n"
    MODULATION
    "strings: " BAR_6 "\n"
    DRUMS "clap: " OVERLAP_ACCENTS "\n";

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

static TAReadingScoreV1 *stress_score(uint64_t seed, bool strings) {
    TAReadingScoreV1 *score = NULL;
    uint32_t line = 0;
    uint8_t message[256] = {0};
    const char *text = strings ? reading_strings : reading_lines;
    int rc = ta_reading_v1_score_parse((const uint8_t *)text, strlen(text), seed,
                                  &score, &line, message, sizeof message);
    if (rc != TA_READING_V1_OK) fprintf(stderr, "Stress score line %u: %s\n", line, message);
    assert(rc == TA_READING_V1_OK && score);
    return score;
}

static void advance_budget(TAReadingV1 *audio, uint32_t frames, uint32_t block, float *pcm) {
    while (frames) {
        uint32_t take = frames < block ? frames : block;
        assert(ta_reading_v1_render(audio, pcm, take, block) == TA_READING_V1_OK);
        frames -= take;
    }
}

static void reading_budget(const char *scenario, uint32_t block, bool strings, bool live) {
    enum { RATE = 48000, MEASURES = 4096 };
    assert(block == 128 || block == 256);
    TAReadingStateV1 scene = {"scifi", "ambient", 3, 7, 0};
    TAReadingStateV1 other = {"taverne", "lofi", 4, 9, 0};
    bool first_score = strcmp(scenario, "score") == 0 || strcmp(scenario, "score-score") == 0;
    bool second_score = strcmp(scenario, "scene-score") == 0 || strcmp(scenario, "score-score") == 0;
    bool solo = strcmp(scenario, "scene") == 0 || strcmp(scenario, "score") == 0;
    assert(!live || !solo);
    assert(solo || second_score || strcmp(scenario, "scene-scene") == 0);
    TAReadingScoreV1 *a = first_score ? stress_score(7, strings) : NULL;
    TAReadingScoreV1 *b = second_score ? stress_score(9, strings) : NULL;
    uint64_t empty = peak_kib();
    TAReadingV1 *audio = a ? ta_reading_v1_create_score(RATE, a, 0) : ta_reading_v1_create(RATE, &scene);
    assert(audio);
    float pcm[2 * 256];
    // Preserve the scene reference interval. At 300 BPM this is five
    // score steps, so both decks start notes and percussion together.
    const uint32_t interval = RATE / 4;
    advance_budget(audio, interval, block, pcm);
    uint64_t single = peak_kib();
    uint64_t timing[MEASURES];
    const uint64_t period = UINT64_C(1000000000) * block / RATE;
    // Two seconds fit inside four bars even at the maximum score tempo (300 BPM).
    const uint32_t fade = live ? 2 * RATE : RATE / 20;
    const uint32_t calls_per_fade = (fade + block - 1) / block;
    const size_t group = calls_per_fade * (live ? 2 : 1);
    const size_t count = solo ? MEASURES : MEASURES / group * group;
    for (size_t i = 0; i < count; i++) {
        if (!solo && i % calls_per_fade == 0) {
            const bool forward = i / calls_per_fade % 2 == 0;
            if (i != 0 && live) {
                // The live window ends before the fade does. Start the opposite
                // direction in a fresh session, at the same outgoing step.
                assert(ta_reading_v1_missed_cues(audio) == 0);
                ta_reading_v1_destroy(audio);
                const TAReadingScoreV1 *from = forward ? a : b;
                audio = from ? ta_reading_v1_create_score(RATE, from, 0)
                    : ta_reading_v1_create(RATE, forward ? &scene : &other);
                assert(audio);
                advance_budget(audio, interval, block, pcm);
            } else if (i != 0) {
                advance_budget(audio, interval - calls_per_fade * block, block, pcm);
            }
            const char *mode = live ? "lente" : "immediate";
            const TAReadingScoreV1 *score = forward ? b : a;
            int rc = score ? ta_reading_v1_apply_score(audio, score, 0, mode, TA_READING_V1_NEXT, NULL)
                : ta_reading_v1_apply_state(audio, forward ? &other : &scene, mode, TA_READING_V1_NEXT, NULL);
            assert(rc == TA_READING_V1_OK);
        }
        if ((!solo && i % calls_per_fade == 0) ||
            (live && (i % calls_per_fade) % (interval / block + 1) == 0) ||
            (solo && i % (interval / block + 1) == 0)) {
            for (size_t cue = 0; cue < 4; cue++) {
                assert(ta_reading_v1_trigger(audio, "craquement", TA_READING_V1_NEXT, NULL) == TA_READING_V1_OK);
            }
        }
        uint64_t start = ticks();
        int rc = ta_reading_v1_render(audio, pcm, block, block);
        timing[i] = ticks() - start;
        assert(rc == TA_READING_V1_OK);
    }
    uint64_t peak = peak_kib();
    uint64_t missed = ta_reading_v1_missed_cues(audio);
    assert(missed == 0);
    ta_reading_v1_destroy(audio);
    ta_reading_v1_score_destroy(a);
    ta_reading_v1_score_destroy(b);
    qsort(timing, count, sizeof *timing, by_duration);
    size_t overruns = 0;
    for (size_t i = 0; i < count; i++) overruns += timing[i] >= period;
    if (live) puts("Overlap: live synthesis (lente)");
    if (first_score || second_score) printf("Texture: %s\n", strings ? "strings" : "lines");
    printf("%s @ %d Hz / %u frames, %zu calls: p99 %.3f ms, p99.9 %.3f ms, max %.3f ms, period %.3f ms, overruns %zu; process peak RSS KiB before/one/peak=%" PRIu64 "/%" PRIu64 "/%" PRIu64 "; missed cues %" PRIu64 "\n",
           scenario, RATE, block, count, timing[(count * 99 + 99) / 100 - 1] / 1e6, timing[(count * 999 + 999) / 1000 - 1] / 1e6,
           timing[count - 1] / 1e6, period / 1e6, overruns, empty, single, peak, missed);
}

static bool run_budget(int argc, char **argv) {
    if (argc < 2 || (strcmp(argv[1], "--reading-budget") != 0 &&
                     strcmp(argv[1], "--reading-budget-live") != 0)) return false;
    assert(argc == 4 || argc == 5);
    assert(argc == 4 || strcmp(argv[4], "lines") == 0 || strcmp(argv[4], "strings") == 0);
    reading_budget(argv[2], (uint32_t)strtoul(argv[3], NULL, 10),
                   argc == 5 && strcmp(argv[4], "strings") == 0,
                   strcmp(argv[1], "--reading-budget-live") == 0);
    return true;
}
