#ifndef TRACELINE_AMBIENT_H
#define TRACELINE_AMBIENT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct TAPlayer TAPlayer;
typedef struct TAPlaylist TAPlaylist;

// Parse a bundled playlist and its scores. These are control-thread calls.
// A part path is borrowed from the handle, in authored order from index zero.
TAPlaylist *ta_playlist_open(const char *path);
size_t ta_playlist_count(const TAPlaylist *playlist);
const char *ta_playlist_part_path(const TAPlaylist *playlist, size_t index);
void ta_playlist_destroy(TAPlaylist *playlist);

// Prepare a finite playlist, starting paused. The player keeps its own
// reference, so the playlist metadata handle can be released independently.
TAPlayer *ta_player_open_playlist(const TAPlaylist *playlist, uint32_t rate,
                                  uint64_t seed, uint32_t fade_frames);

typedef struct {
    uint32_t part;  // Zero-based current part.
    uint32_t status; // 0 active, 1 ended, 2 preparation missed the handoff.
    uint64_t part_frames;
} TASequenceState;

// One atomic snapshot keeps the current part and its clock together.
TASequenceState ta_player_sequence_state(const TAPlayer *player);

typedef struct TAScore TAScore;

// Parse UTF-8 bytes without resolving companion files. On failure, returns
// NULL and writes a diagnostic if error is non-NULL. The input need only
// outlive the call. A successfully parsed score is immutable.
TAScore *ta_score_parse(const uint8_t *bytes, size_t len, char **error);
const char *ta_score_title(const TAScore *score);
void ta_score_destroy(TAScore *score);
void ta_score_error_free(char *error);

// Prepare a paused player that does not borrow the parsed score.
TAPlayer *ta_player_from_score(const TAScore *score, uint32_t rate,
                               uint64_t seed, uint32_t fade_frames);

// Prepare from a UTF-8 file path, resolving shared notation beside the score.
// Returns NULL on invalid input. The path only needs to outlive this call.
// Starts paused.
TAPlayer *ta_player_open(const char *path, uint32_t rate, uint64_t seed,
                         uint32_t fade_frames);

// Pass a live handle to every control call. One control thread may publish
// commands and read snapshots during render.
void ta_player_set_running(TAPlayer *player, bool running);
uint64_t ta_player_frames(const TAPlayer *player);
bool ta_player_is_quiet(const TAPlayer *player);

// Pass a live handle to one callback at a time. Both planes must be aligned,
// writable and disjoint, with space for capacity floats. They need no initial
// values; success writes exactly the requested number of samples per plane.
// A null handle, null plane, or frame count above capacity returns false
// without writing.
bool ta_player_render(TAPlayer *player, float *left, float *right,
                      uint32_t frames, uint32_t capacity);

// Accepts NULL. For a live handle, the caller must exclude all in-flight and
// future calls before destroy; this function frees the handle immediately.
void ta_player_destroy(TAPlayer *player);

// Generated reading music. Existing ta_player_* handles still play scores.
typedef struct TASound TASound;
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

// One callback at a time; it may overlap the serialized producer. Stereo
// is an aligned, exclusively borrowed writable buffer with capacity_frames
// pairs of floats. Invalid size, NULL or misalignment fails without writing.
int32_t ta_sound_render(TASound *handle, float *stereo, uint32_t frames,
                        uint32_t capacity_frames);

// Stop and drain the audio callback and all control calls before destroying
// on the control thread. Accepts NULL; frees the handle immediately.
void ta_sound_destroy(TASound *handle);

#endif
