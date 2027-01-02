// Minimal macOS AudioToolbox output stream pulling interleaved stereo i16 PCM
// from the pure-Rust OP Nova mixer. Zero third-party dependencies.
#include <AudioToolbox/AudioToolbox.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef void (*NovaAudioCallback)(void *user_data, int16_t *out, uint32_t frames);

enum {
    NOVA_NUM_BUFFERS = 3,
    NOVA_BUFFER_FRAMES = 1024,
    NOVA_CHANNELS = 2
};

typedef struct {
    AudioQueueRef queue;
    AudioQueueBufferRef buffers[NOVA_NUM_BUFFERS];
    NovaAudioCallback callback;
    void *user_data;
    volatile int running;
} NovaAudioMac;

static void nova_audio_cb(void *in_user_data, AudioQueueRef in_aq, AudioQueueBufferRef in_buf) {
    NovaAudioMac *ctx = (NovaAudioMac *)in_user_data;
    if (!ctx || !ctx->running) {
        return;
    }
    int16_t *pcm = (int16_t *)in_buf->mAudioData;
    uint32_t bytes = NOVA_BUFFER_FRAMES * NOVA_CHANNELS * sizeof(int16_t);
    memset(pcm, 0, bytes);
    if (ctx->callback) {
        ctx->callback(ctx->user_data, pcm, NOVA_BUFFER_FRAMES);
    }
    in_buf->mAudioDataByteSize = bytes;
    AudioQueueEnqueueBuffer(in_aq, in_buf, 0, NULL);
}

void *nova_audio_mac_start(uint32_t sample_rate, NovaAudioCallback callback, void *user_data) {
    if (!callback || sample_rate == 0) {
        return NULL;
    }
    NovaAudioMac *ctx = (NovaAudioMac *)calloc(1, sizeof(NovaAudioMac));
    if (!ctx) {
        return NULL;
    }
    ctx->callback = callback;
    ctx->user_data = user_data;
    ctx->running = 1;

    AudioStreamBasicDescription fmt;
    memset(&fmt, 0, sizeof(fmt));
    fmt.mSampleRate = (Float64)sample_rate;
    fmt.mFormatID = kAudioFormatLinearPCM;
    fmt.mFormatFlags = kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked;
    fmt.mFramesPerPacket = 1;
    fmt.mChannelsPerFrame = NOVA_CHANNELS;
    fmt.mBitsPerChannel = 16;
    fmt.mBytesPerFrame = NOVA_CHANNELS * sizeof(int16_t);
    fmt.mBytesPerPacket = fmt.mBytesPerFrame;

    OSStatus status = AudioQueueNewOutput(&fmt, nova_audio_cb, ctx, NULL, NULL, 0, &ctx->queue);
    if (status != noErr || !ctx->queue) {
        free(ctx);
        return NULL;
    }

    uint32_t bytes = NOVA_BUFFER_FRAMES * NOVA_CHANNELS * sizeof(int16_t);
    for (int i = 0; i < NOVA_NUM_BUFFERS; i++) {
        status = AudioQueueAllocateBuffer(ctx->queue, bytes, &ctx->buffers[i]);
        if (status != noErr) {
            ctx->running = 0;
            AudioQueueDispose(ctx->queue, true);
            free(ctx);
            return NULL;
        }
        memset(ctx->buffers[i]->mAudioData, 0, bytes);
        ctx->buffers[i]->mAudioDataByteSize = bytes;
        AudioQueueEnqueueBuffer(ctx->queue, ctx->buffers[i], 0, NULL);
    }

    status = AudioQueueStart(ctx->queue, NULL);
    if (status != noErr) {
        ctx->running = 0;
        AudioQueueDispose(ctx->queue, true);
        free(ctx);
        return NULL;
    }
    return ctx;
}

void nova_audio_mac_stop(void *handle) {
    NovaAudioMac *ctx = (NovaAudioMac *)handle;
    if (!ctx) {
        return;
    }
    ctx->running = 0;
    if (ctx->queue) {
        AudioQueueStop(ctx->queue, true);
        AudioQueueDispose(ctx->queue, true);
        ctx->queue = NULL;
    }
    free(ctx);
}
