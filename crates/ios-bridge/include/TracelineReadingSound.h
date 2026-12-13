#ifndef TRACELINE_READING_SOUND_H
#define TRACELINE_READING_SOUND_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Reading music, separate from the standalone score player.
typedef struct TASound TASound;
typedef struct TASoundScore TASoundScore;
typedef struct {
    const char *scene;  // Exact reading name, e.g. "scifi".
    const char *style;  // "ambient", "lofi", "folk" or "pulse".
    int32_t intensity; // 1 through 5, inclusive.
    uint64_t seed;
    uint32_t silence;  // 0 or 1.
} TASoundState;

enum {
    TA_SOUND_OK = 0,
    TA_SOUND_INVALID = -1,
    TA_SOUND_SCORE_ERROR = -2,
    TA_SOUND_BUSY = 1,
    TA_SOUND_FULL = 2,
    TA_SOUND_LATE = 3,
    TA_SOUND_OUT_OF_ORDER = 4,
};
#define TA_SOUND_NEXT UINT64_MAX

// Hash exact UTF-8 bytes, including embedded NUL. NULL is valid at length
// zero. Output is written only on success.
int32_t ta_sound_seed_from_utf8(const uint8_t *bytes, size_t len, uint64_t *out);

// Maps 1 through 5 to 0 through 1; output is written only on success.
int32_t ta_sound_intensity_from_level(int32_t level, float *out);

// Creation and all control calls run on one serialized producer. Names
// are NUL-terminated UTF-8 and are not retained. The rate is 8000–384000 Hz.
// Construction may allocate and returns NULL for invalid input.
TASound *ta_sound_create(uint32_t rate, const TASoundState *state);
uint64_t ta_sound_next_frame(const TASound *handle);
uint64_t ta_sound_missed_cues(const TASound *handle);

// Frame 0 is the first output sample pair. Use TA_SOUND_NEXT for the first
// unclaimed frame after preparation. A queued timestamp may not precede
// one already queued in its stream (state, including silence, or cue).
// An identical state queues nothing and does not reserve a timestamp.
// Accepted may be NULL; on success it receives the frame. A rejection
// neither queues nor writes.
// Transition is "phrase", "lente" or "immediate".
int32_t ta_sound_apply_state(TASound *handle, const TASoundState *state,
                             const char *transition, uint64_t frame,
                             uint64_t *accepted);
int32_t ta_sound_trigger(TASound *handle, const char *event, uint64_t frame,
                         uint64_t *accepted);

// Parse the app's UTF-8 score text on the control side. No file is opened.
// On success only out is written. On TA_SOUND_SCORE_ERROR only line and
// message are written (when supplied). Line is 1-based or 0 for a global
// error. Message is NUL-terminated UTF-8, truncated at a character boundary.
int32_t ta_sound_score_parse(const uint8_t *bytes, size_t len, uint64_t seed,
                             TASoundScore **out, uint32_t *line,
                             uint8_t *message, size_t capacity);
// Destroy on control. A prepared session or accepted change owns its music.
void ta_sound_score_destroy(TASoundScore *score);
TASound *ta_sound_create_score(uint32_t rate, const TASoundScore *score,
                               uint32_t silence);
int32_t ta_sound_apply_score(TASound *handle, const TASoundScore *score,
                             uint32_t silence, const char *transition,
                             uint64_t frame, uint64_t *accepted);

// One callback at a time; it may overlap the serialized producer. Stereo
// is an aligned, exclusively borrowed writable buffer with capacity_frames
// pairs of floats. Invalid size, NULL or misalignment fails without writing.
int32_t ta_sound_render(TASound *handle, float *stereo, uint32_t frames,
                        uint32_t capacity_frames);

// Stop and drain the audio callback and all control calls before destroying
// on the control thread. Accepts NULL; frees the handle immediately.
void ta_sound_destroy(TASound *handle);

#ifdef __cplusplus
}
#endif

#endif
