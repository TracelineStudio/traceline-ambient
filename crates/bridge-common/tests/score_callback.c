/* A disposable host stream: pause with one callback in flight, request stop,
 * let that last callback write and join before the owner can destroy. */
#include "score_callback.h"
#include <assert.h>
#include <pthread.h>

struct Run {
    pthread_mutex_t lock;
    pthread_cond_t change;
    int entered;
    int stopping;
    TAScoreRendererV1 *renderer;
    float *output;
    uint32_t frames;
    int32_t status;
};

static void *stream(void *context) {
    struct Run *run = context;
    assert(pthread_mutex_lock(&run->lock) == 0);
    run->entered = 1;
    assert(pthread_cond_signal(&run->change) == 0);
    while (!run->stopping) assert(pthread_cond_wait(&run->change, &run->lock) == 0);
    assert(pthread_mutex_unlock(&run->lock) == 0);
    run->status = ta_score_v1_render(run->renderer, run->output, run->frames, run->frames);
    return NULL;
}

int32_t score_callback_stop_and_drain(TAScoreRendererV1 *renderer, float *output, uint32_t frames) {
    struct Run run = {.renderer = renderer, .output = output, .frames = frames};
    assert(pthread_mutex_init(&run.lock, NULL) == 0);
    assert(pthread_cond_init(&run.change, NULL) == 0);
    pthread_t thread;
    assert(pthread_create(&thread, NULL, stream, &run) == 0);
    assert(pthread_mutex_lock(&run.lock) == 0);
    while (!run.entered) assert(pthread_cond_wait(&run.change, &run.lock) == 0);
    run.stopping = 1;
    assert(pthread_cond_signal(&run.change) == 0);
    assert(pthread_mutex_unlock(&run.lock) == 0);
    assert(pthread_join(thread, NULL) == 0);
    assert(pthread_cond_destroy(&run.change) == 0);
    assert(pthread_mutex_destroy(&run.lock) == 0);
    return run.status;
}
