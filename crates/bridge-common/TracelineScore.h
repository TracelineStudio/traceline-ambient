#ifndef TRACELINE_SCORE_H
#define TRACELINE_SCORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define TA_SCORE_ABI_VERSION (1)
#define TA_SCORE_V1_MAX_UTF8_BYTES (1048576)
#define TA_SCORE_OK (0)
#define TA_SCORE_INVALID (-1)
#define TA_SCORE_TEXT_ERROR (-2)
#define TA_SCORE_BUFFER_ERROR (-3)
#define TA_SCORE_STEREO (0)
#define TA_SCORE_BINAURAL (1)

typedef struct TAScoreV1 TAScoreV1;
typedef struct TAScoreRendererV1 TAScoreRendererV1;

uint32_t ta_score_abi_version(void);

/*
 * Discover the exact album name before looking up companion text. This
 * scans the score header without validating notation or opening files.
 * Treat the returned name as untrusted text. Resolve it only within the
 * host's authorized context for the score document. The query returns
 * TA_SCORE_TEXT_ERROR for invalid UTF-8 or an oversized score.
 * Supply writable, aligned name_bytes. NULL name with zero capacity
 * queries the required length. A short buffer returns TA_SCORE_BUFFER_ERROR
 * and the required length without writing name. Success copies exactly
 * name_bytes UTF-8 bytes without a terminator. Zero bytes means no name.
 * Inputs and outputs are not retained and cannot overlap.
 */
int32_t ta_score_v1_companion_name(const uint8_t *text, size_t text_bytes,
                                   uint8_t *name, size_t capacity,
                                   size_t *name_bytes);

/*
 * Parse on control. Inputs are UTF-8 byte ranges, not C strings. A null
 * pointer requires zero bytes. Supply either no companion (zero lengths)
 * or its exact, nonempty album name and its text. The library never opens
 * files. The text, companion name and companion text each have a 1 MiB
 * limit. Companion text is checked only if the score requests that name.
 * Oversized ranges are not read. No input or diagnostic pointer is retained.
 *
 * Parse and prepare allocate. Each requires a writable, aligned out
 * pointer, set to NULL on failure. Optional diagnostic outputs are a
 * one-based line (0 for a whole-input error) and a UTF-8 message. With
 * nonzero capacity, message must be writable and the result is NUL
 * terminated, truncated only at a UTF-8 boundary. Success clears both.
 * Outputs must not alias each other, an input, or a handle. Invalid output
 * metadata returns TA_SCORE_INVALID without writing that diagnostic.
 * Invalid text or unresolved notation returns TA_SCORE_TEXT_ERROR.
 */
int32_t ta_score_v1_parse(const uint8_t *text, size_t text_bytes,
                         const uint8_t *companion_name, size_t name_bytes,
                         const uint8_t *companion_text, size_t companion_bytes,
                         TAScoreV1 **out, uint32_t *line, uint8_t *message,
                         size_t message_capacity);
void ta_score_v1_destroy(TAScoreV1 *score);

/*
 * Prepare at the negotiated 8000–384000 Hz, with the exact 64-bit seed.
 * V1 uses embedded instruments and the engine's usual fallbacks. Each
 * renderer owns its state; the score may be reused or destroyed after
 * this call returns. Serialize control calls on a score.
 */
int32_t ta_score_v1_prepare(const TAScoreV1 *score, uint32_t rate_hz, uint64_t seed,
                           uint32_t spatial, TAScoreRendererV1 **out,
                           uint32_t *line, uint8_t *message,
                           size_t message_capacity);

/*
 * Pass a live renderer to one caller at a time, including frame and end
 * queries. Render fills exactly frames * 2 native Float32 samples, left
 * then right, in borrowed, aligned, writable (possibly uninitialized)
 * storage. Both counts are in stereo frames, not samples or bytes.
 * A null or misaligned buffer, frames > capacity, or unrepresentable
 * capacity returns TA_SCORE_BUFFER_ERROR without writes or clock advance.
 * Zero frames are valid with a non-null aligned buffer. For valid metadata,
 * the caller guarantees that storage covers capacity_frames and does not
 * alias the renderer.
 * Render retains no storage and does not allocate, lock, or wait.
 */
int32_t ta_score_v1_render(TAScoreRendererV1 *renderer, void *interleaved,
                          uint32_t frames, uint32_t capacity_frames);
uint64_t ta_score_v1_frames(const TAScoreRendererV1 *renderer);
/* 1 after the last musical step of a finite score; its tail can still ring. */
uint32_t ta_score_v1_over(const TAScoreRendererV1 *renderer);

/*
 * NULL queries return 0 and NULL destroys do nothing. Non-null handles
 * must be live. Stop the host stream and drain all in-flight and future
 * calls before destroying the renderer off the callback. Destroy each
 * handle exactly once. The library never owns or controls the stream.
 */
void ta_score_v1_renderer_destroy(TAScoreRendererV1 *renderer);

#ifdef __cplusplus
}
#endif
#endif
