#include <stdbool.h>

/* Exercises the same reading ABI in both bridge probes. */
static const char reading_excerpt[] =
    "format 1\ntitle Shapes excerpt\nkey a minor\ntempo 96\nrise 0\n"
    "[verse]\nbars 1\nsequence: a3:4 e4:4 a4:4 c5:4\n";

static TAReadingScoreV1 *reading_prepared(uint64_t seed) {
    TAReadingScoreV1 *score = NULL;
    uint8_t diagnostic[256];
    uint32_t line = 99;
    const char rejected[] = "format 1\nrepeat no\n";
    assert(ta_reading_v1_score_parse((const uint8_t *)rejected, sizeof rejected - 1,
                                seed, &score, &line, diagnostic, sizeof diagnostic) == TA_READING_V1_SCORE_ERROR);
    assert(!score && line == 2 && strstr((const char *)diagnostic, "repeat yes"));
    const uint8_t malformed[] = {'#', '\n', 0xC0, 0x80};
    uint8_t short_message[] = {99, 99};
    assert(ta_reading_v1_score_parse(malformed, sizeof malformed, seed, &score,
                                &line, short_message, 1) == TA_READING_V1_SCORE_ERROR);
    assert(!score && line == 2 && short_message[0] == 0 && short_message[1] == 99);
    assert(ta_reading_v1_score_parse((const uint8_t *)reading_excerpt, sizeof reading_excerpt - 1,
                                seed, &score, NULL, NULL, 0) == TA_READING_V1_OK);
    assert(score && line == 2);
    return score;
}

static void check_written_pcm(TAReadingV1 *session, uint64_t seed) {
    TAReadingScoreV1 *score = reading_prepared(seed);
    TAReadingV1 *reference = ta_reading_v1_create_score(48000, score, 0);
    assert(reference);
    ta_reading_v1_score_destroy(score);
    float pcm[2 * 128], want[2 * 128];
    bool heard = false;
    for (int i = 0; i < 80; i++) {
        assert(ta_reading_v1_render(session, pcm, 128, 128) == TA_READING_V1_OK);
        assert(ta_reading_v1_render(reference, want, 128, 128) == TA_READING_V1_OK);
        assert(memcmp(pcm, want, sizeof pcm) == 0);
        for (size_t j = 0; j < sizeof pcm / sizeof *pcm; j++) heard |= pcm[j] != 0.0f;
    }
    assert(heard && ta_reading_v1_next_frame(session) == 10240);
    ta_reading_v1_destroy(reference);
    puts("Reading score: 10240 stereo frames include nonzero samples and match C PCM after releasing the preparation handle");
}

static void check_score_change(TAReadingV1 *session, uint64_t seed) {
    enum { RATE = 48000, AT = 1000, FADE = 2400, KEEP = 512 };
    TAReadingStateV1 scene = {"scifi", "ambient", 3, seed, 0};
    TAReadingV1 *old = ta_reading_v1_create(RATE, &scene);
    TAReadingScoreV1 *score = reading_prepared(seed);
    TAReadingV1 *witness = ta_reading_v1_create_score(RATE, score, 0);
    ta_reading_v1_score_destroy(score);
    assert(old && witness);
    float pcm[2 * (AT + FADE + KEEP)], baseline[2 * (AT + FADE + KEEP)];
    float written[2 * (FADE + KEEP)];
    assert(ta_reading_v1_render(session, pcm, AT + FADE + KEEP, AT + FADE + KEEP) == TA_READING_V1_OK);
    assert(ta_reading_v1_render(old, baseline, AT + FADE + KEEP, AT + FADE + KEEP) == TA_READING_V1_OK);
    assert(ta_reading_v1_render(witness, written, FADE + KEEP, FADE + KEEP) == TA_READING_V1_OK);
    assert(memcmp(pcm, baseline, 2 * (AT + 1) * sizeof(float)) == 0);
    assert(memcmp(pcm + 2 * (AT + FADE), baseline + 2 * (AT + FADE), 2 * KEEP * sizeof(float)) != 0);
    assert(memcmp(pcm + 2 * (AT + FADE), written + 2 * FADE, 2 * KEEP * sizeof(float)) == 0);
    ta_reading_v1_destroy(old);
    ta_reading_v1_destroy(witness);
    printf("Reading score: scene changes at frame %d; incoming PCM matches after the %d-frame fade and handle release\n", AT, FADE);
}

#ifndef JVM_HOST
static void check_written_abi(TAReadingStateV1 scene) {
    TAReadingScoreV1 *score = reading_prepared(scene.seed);
    TAReadingV1 *session = ta_reading_v1_create_score(48000, score, 0);
    assert(session);
    assert(ta_reading_v1_apply_score(session, score, 0, "phrase", 8000, NULL) == TA_READING_V1_OK);
    assert(ta_reading_v1_apply_score(session, score, 0, "immediate", 0, NULL) == TA_READING_V1_OK);
    check_written_pcm(session, scene.seed);
    ta_reading_v1_destroy(session);

    scene.scene = "scifi";
    scene.style = "ambient";
    scene.intensity = 3;
    scene.silence = 0;
    session = ta_reading_v1_create(48000, &scene);
    assert(session);
    assert(ta_reading_v1_apply_score(session, score, 0, "immediate", 1000, NULL) == TA_READING_V1_OK);
    ta_reading_v1_score_destroy(score);
    check_score_change(session, scene.seed);
    ta_reading_v1_destroy(session);
}
#endif
