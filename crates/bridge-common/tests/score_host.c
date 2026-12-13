/* TRA-155: use only the public C boundary and repository score fixtures. */
#include "TracelineScore.h"
#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static size_t read_text(const char *path, uint8_t *text, size_t capacity) {
    FILE *file = fopen(path, "rb");
    assert(file);
    size_t count = fread(text, 1, capacity, file);
    assert(count > 0 && feof(file) && !ferror(file));
    assert(fclose(file) == 0);
    return count;
}

int main(int argc, char **argv) {
    assert(argc == 3);
    assert(ta_score_abi_version() == TA_SCORE_ABI_VERSION);
    uint8_t text[4096], shared[4096];
    size_t text_len = read_text(argv[1], text, sizeof(text));
    size_t shared_len = read_text(argv[2], shared, sizeof(shared));
    const uint8_t name[] = "shared.txt";
    uint8_t exact_name[sizeof(name)];
    size_t name_bytes = 99;
    assert(ta_score_v1_companion_name(text, text_len, NULL, 0, &name_bytes) == TA_SCORE_OK);
    assert(name_bytes == sizeof(name) - 1);
    memset(exact_name, 0x7f, sizeof(exact_name));
    assert(ta_score_v1_companion_name(text, text_len, exact_name, 1,
                                     &name_bytes) == TA_SCORE_BUFFER_ERROR);
    assert(name_bytes == sizeof(name) - 1 && exact_name[0] == 0x7f);
    assert(ta_score_v1_companion_name(text, text_len, exact_name, sizeof(exact_name),
                                     &name_bytes) == TA_SCORE_OK);
    assert(name_bytes == sizeof(name) - 1);
    assert(memcmp(exact_name, name, name_bytes) == 0 && exact_name[name_bytes] == 0x7f);
    TAScoreV1 *score = NULL;
    uint32_t line = 0;
    uint8_t message[512];
    assert(ta_score_v1_parse(text, text_len, NULL, 0, NULL, 0, &score,
                          &line, message, sizeof(message)) == TA_SCORE_TEXT_ERROR);
    assert(!score && line == 5 && strstr((char *)message, "shared.txt"));

    /* Size the message to leave only one byte before the UTF-8 opening quote. */
    char *quote = strstr((char *)message, "«");
    assert(quote);
    size_t prefix = (size_t)(quote - (char *)message);
    size_t tiny = prefix + 2;
    memset(message, 0x7f, sizeof(message));
    assert(ta_score_v1_parse(text, text_len, NULL, 0, NULL, 0, &score,
                          &line, message, tiny) == TA_SCORE_TEXT_ERROR);
    assert(message[prefix] == 0 && message[tiny] == 0x7f);

    assert(ta_score_v1_parse(text, text_len, exact_name, name_bytes,
                          shared, shared_len, &score, &line, message,
                          sizeof(message)) == TA_SCORE_OK);
    assert(score && line == 0 && message[0] == 0);
    /* The array has an actual NUL just outside the proper byte length. */
    TAScoreV1 *wrong = score;
    assert(ta_score_v1_parse(text, text_len, name, sizeof(name), shared, shared_len,
                          &wrong, &line, message, sizeof(message)) == TA_SCORE_TEXT_ERROR);
    assert(!wrong && line == 5);
    uint8_t first = text[0];
    text[0] = 0xff;
    assert(ta_score_v1_parse(text, text_len, NULL, 0, NULL, 0, &wrong, &line,
                          message, sizeof(message)) == TA_SCORE_TEXT_ERROR);
    assert(!wrong && line == 0 && strstr((char *)message, "UTF-8"));
    text[0] = first;
    assert(ta_score_v1_parse(text, text_len, name, sizeof(name) - 1, shared,
                          TA_SCORE_V1_MAX_UTF8_BYTES + 1, &wrong, &line, message,
                          sizeof(message)) == TA_SCORE_TEXT_ERROR);
    assert(!wrong && line == 5 && strstr((char *)message, "1 MiB"));

    TAScoreRendererV1 *renderer = NULL;
    const uint64_t seed = UINT64_C(0xfe8765432109abcd);
    assert(ta_score_v1_prepare(score, 7999, seed, TA_SCORE_STEREO, &renderer,
                            &line, message, sizeof(message)) == TA_SCORE_INVALID);
    assert(!renderer && line == 0 && strstr((char *)message, "Hz"));
    assert(ta_score_v1_prepare(score, 48000, seed, TA_SCORE_STEREO, &renderer,
                            &line, message, sizeof(message)) == TA_SCORE_OK);
    assert(renderer && line == 0 && message[0] == 0);
    ta_score_v1_destroy(score);

    enum { FRAMES = 2048 };
    float samples[FRAMES * 2 + 2];
    for (size_t i = 0; i < FRAMES * 2 + 2; ++i) samples[i] = -17.0f;
    assert(ta_score_v1_render(renderer, samples, FRAMES, FRAMES - 1) == TA_SCORE_BUFFER_ERROR);
    assert(ta_score_v1_render(renderer, NULL, FRAMES, FRAMES) == TA_SCORE_BUFFER_ERROR);
    assert(ta_score_v1_render(renderer, (uint8_t *)samples + 1,
                           FRAMES, FRAMES) == TA_SCORE_BUFFER_ERROR);
#if PTRDIFF_MAX <= INT32_MAX
    assert(ta_score_v1_render(renderer, samples, 0, UINT32_MAX) == TA_SCORE_BUFFER_ERROR);
#endif
    assert(ta_score_v1_render(renderer, samples, 0, FRAMES) == TA_SCORE_OK);
    assert(ta_score_v1_frames(renderer) == 0);
    for (size_t i = 0; i < FRAMES * 2 + 2; ++i) assert(samples[i] == -17.0f);
    assert(ta_score_v1_render(renderer, samples, FRAMES, FRAMES + 1) == TA_SCORE_OK);
    assert(ta_score_v1_frames(renderer) == FRAMES);
    float peak = 0;
    for (size_t i = 0; i < FRAMES * 2; ++i) {
        assert(isfinite(samples[i]) && samples[i] != -17.0f);
        peak = fmaxf(peak, fabsf(samples[i]));
    }
    assert(peak > 0 && samples[FRAMES * 2] == -17.0f && samples[FRAMES * 2 + 1] == -17.0f);
    ta_score_v1_renderer_destroy(renderer);
    printf("C score v%u: exact companion name, line 5 diagnostic, rejected buffers changed "
           "no samples or frames, %d rendered frames (peak %.6f)\n",
           ta_score_abi_version(), FRAMES, peak);
}
