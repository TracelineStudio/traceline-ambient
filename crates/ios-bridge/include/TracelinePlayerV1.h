#ifndef TRACELINE_PLAYER_V1_H
#define TRACELINE_PLAYER_V1_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct TAPlayerV1 TAPlayerV1;
typedef struct TAPlaylistV1 TAPlaylistV1;

// All bank entry points take a readable NUL-terminated UTF-8 path that
// only needs to outlive the call. Verify the file against the release
// digest first, and call off the UI and render threads. Bank openers skip
// parsing when no part requests sampled instruments or kits. If needed
// bank preparation fails, retry with the built-in opener.

// Parse a bundled playlist and its scores. These are control-thread calls.
// A part path is borrowed from the handle, in authored order from index zero.
TAPlaylistV1 *ta_player_v1_playlist_open(const char *path);
size_t ta_player_v1_playlist_count(const TAPlaylistV1 *playlist);
const char *ta_player_v1_playlist_part_path(const TAPlaylistV1 *playlist, size_t index);
void ta_player_v1_playlist_destroy(TAPlaylistV1 *playlist);

// Prepare a finite playlist, starting paused. The player keeps its own
// reference, so the playlist metadata handle can be released independently.
TAPlayerV1 *ta_player_v1_open_playlist(const TAPlaylistV1 *playlist, uint32_t rate,
                                       uint64_t seed, uint32_t fade_frames);
TAPlayerV1 *ta_player_v1_open_playlist_with_bank(const TAPlaylistV1 *playlist, uint32_t rate,
                                                 uint64_t seed, uint32_t fade_frames,
                                                 const char *verified_bank);

typedef struct {
    uint32_t part;  // Zero-based current part.
    uint32_t status; // 0 active, 1 ended, 2 preparation missed the handoff.
    uint64_t part_frames;
} TAPlayerSequenceV1;

// One atomic snapshot keeps the current part and its clock together.
TAPlayerSequenceV1 ta_player_v1_sequence_state(const TAPlayerV1 *player);

typedef struct TAPlayerScoreV1 TAPlayerScoreV1;

// Parse UTF-8 bytes without resolving companion files. On failure, returns
// NULL and writes a diagnostic if error is non-NULL. The input need only
// outlive the call. A successfully parsed score is immutable.
TAPlayerScoreV1 *ta_player_v1_parse_score(const uint8_t *bytes, size_t len, char **error);
const char *ta_player_v1_score_title(const TAPlayerScoreV1 *score);
void ta_player_v1_score_destroy(TAPlayerScoreV1 *score);
void ta_player_v1_score_error_free(char *error);

// Prepare a paused player that does not borrow the parsed score.
TAPlayerV1 *ta_player_v1_from_score(const TAPlayerScoreV1 *score, uint32_t rate,
                                    uint64_t seed, uint32_t fade_frames);
TAPlayerV1 *ta_player_v1_from_score_with_bank(const TAPlayerScoreV1 *score, uint32_t rate,
                                              uint64_t seed, uint32_t fade_frames,
                                              const char *verified_bank);

// Prepare from a UTF-8 file path, resolving shared notation beside the score.
// Returns NULL on invalid input. The path only needs to outlive this call.
// Starts paused.
TAPlayerV1 *ta_player_v1_open(const char *path, uint32_t rate, uint64_t seed,
                              uint32_t fade_frames);

// Check that the verified file can be parsed as SF2.
bool ta_player_v1_soundfont_readable(const char *verified_bank);
TAPlayerV1 *ta_player_v1_open_with_bank(const char *path, uint32_t rate,
                                        uint64_t seed, uint32_t fade_frames,
                                        const char *verified_bank);
// True if any part uses the bank during this run. For a playlist this
// describes the whole run, not the current part.
bool ta_player_v1_uses_bank(const TAPlayerV1 *player);

// Pass a live handle to every control call. One control thread may publish
// commands and read snapshots during render.
void ta_player_v1_set_running(TAPlayerV1 *player, bool running);
uint64_t ta_player_v1_frames(const TAPlayerV1 *player);
bool ta_player_v1_is_quiet(const TAPlayerV1 *player);

// Pass a live handle to one callback at a time. Both planes must be aligned,
// writable and disjoint, with space for capacity floats. They need no initial
// values; success writes exactly the requested number of samples per plane.
// A null handle, null plane, or frame count above capacity returns false
// without writing.
bool ta_player_v1_render(TAPlayerV1 *player, float *left, float *right,
                         uint32_t frames, uint32_t capacity);

// Accepts NULL. For a live handle, the caller must exclude all in-flight and
// future calls before destroy; this function frees the handle immediately.
void ta_player_v1_destroy(TAPlayerV1 *player);

#endif
