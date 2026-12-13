#include "score_callback.h"
#include <assert.h>
#include <jni.h>

JNIEXPORT jint JNICALL Java_org_traceline_ambient_ScorePlaybackProbe_stopAndDrain(
    JNIEnv *env, jclass type, jlong renderer, jobject buffer, jint frames) {
    (void)type;
    float *output = (*env)->GetDirectBufferAddress(env, buffer);
    jlong capacity = (*env)->GetDirectBufferCapacity(env, buffer);
    assert(output && frames >= 0 && capacity / (2 * (jlong)sizeof(float)) >= frames);
    return score_callback_stop_and_drain((TAScoreRendererV1 *)(uintptr_t)(uint64_t)renderer,
                                          output, (uint32_t)frames);
}
