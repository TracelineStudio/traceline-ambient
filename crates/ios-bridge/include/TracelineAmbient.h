#ifndef TRACELINE_AMBIENT_H
#define TRACELINE_AMBIENT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct TAPlayer TAPlayer;
typedef struct TAPlaylist TAPlaylist;

// All bank entry points take a readable NUL-terminated UTF-8 path that
// only needs to outlive the call. Verify the file against the release
// digest first, and call off the UI and render threads. Bank openers skip
// parsing when no part requests sampled instruments or kits. If needed
// bank preparation fails, retry with the built-in opener.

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
TAPlayer *ta_player_open_playlist_with_bank(const TAPlaylist *playlist, uint32_t rate,
                                            uint64_t seed, uint32_t fade_frames,
                                            const char *verified_bank);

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
TAPlayer *ta_player_from_score_with_bank(const TAScore *score, uint32_t rate,
                                         uint64_t seed, uint32_t fade_frames,
                                         const char *verified_bank);

// Prepare from a UTF-8 file path, resolving shared notation beside the score.
// Returns NULL on invalid input. The path only needs to outlive this call.
// Starts paused.
TAPlayer *ta_player_open(const char *path, uint32_t rate, uint64_t seed,
                         uint32_t fade_frames);

// Check that the verified file can be parsed as SF2.
bool ta_soundfont_readable(const char *verified_bank);
TAPlayer *ta_player_open_with_bank(const char *path, uint32_t rate,
                                   uint64_t seed, uint32_t fade_frames,
                                   const char *verified_bank);
// True if any part uses the bank during this run. For a playlist this
// describes the whole run, not the current part.
bool ta_player_uses_bank(const TAPlayer *player);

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

#include "TracelineReadingSound.h"

#endif
