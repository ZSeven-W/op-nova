// Minimal macOS AudioToolbox output stream + ExtAudioFile compressed decoder
// (MP3 / AAC / M4A / FLAC / AIFF / CAF) pulling interleaved stereo PCM
// for the pure-Rust OP Nova mixer. Zero third-party dependencies.
#include <AudioToolbox/AudioToolbox.h>
#include <CoreFoundation/CoreFoundation.h>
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

// Decode any AudioToolbox-supported compressed or uncompressed audio file
// (MP3, AAC, M4A, FLAC, AIFF, CAF, WAV) directly to 48 kHz interleaved stereo f32.
int nova_audio_mac_decode_file(const char *path,
                               uint32_t sample_rate,
                               float **out_samples,
                               uint64_t *out_frames) {
    if (!path || !out_samples || !out_frames || sample_rate == 0) {
        return -1;
    }
    *out_samples = NULL;
    *out_frames = 0;

    CFURLRef url = CFURLCreateFromFileSystemRepresentation(
        kCFAllocatorDefault, (const UInt8 *)path, (CFIndex)strlen(path), false);
    if (!url) {
        return -2;
    }
    ExtAudioFileRef file = NULL;
    OSStatus st = ExtAudioFileOpenURL(url, &file);
    CFRelease(url);
    if (st != noErr || !file) {
        return -3;
    }

    AudioStreamBasicDescription client;
    memset(&client, 0, sizeof(client));
    client.mSampleRate = (Float64)sample_rate;
    client.mFormatID = kAudioFormatLinearPCM;
    client.mFormatFlags = kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked;
    client.mFramesPerPacket = 1;
    client.mChannelsPerFrame = 2;
    client.mBitsPerChannel = 32;
    client.mBytesPerFrame = 2 * sizeof(float);
    client.mBytesPerPacket = client.mBytesPerFrame;

    st = ExtAudioFileSetProperty(file, kExtAudioFileProperty_ClientDataFormat,
                                 sizeof(client), &client);
    if (st != noErr) {
        ExtAudioFileDispose(file);
        return -4;
    }

    const uint64_t max_frames = (uint64_t)sample_rate * 600ULL;
    const uint32_t chunk_frames = 4096;
    float *chunk = (float *)malloc((size_t)chunk_frames * 2 * sizeof(float));
    if (!chunk) {
        ExtAudioFileDispose(file);
        return -5;
    }

    uint64_t cap = 16384;
    uint64_t len = 0;
    float *buf = (float *)malloc((size_t)cap * 2 * sizeof(float));
    if (!buf) {
        free(chunk);
        ExtAudioFileDispose(file);
        return -5;
    }

    while (len < max_frames) {
        UInt32 n = chunk_frames;
        if (len + n > max_frames) {
            n = (UInt32)(max_frames - len);
        }
        AudioBufferList abl;
        abl.mNumberBuffers = 1;
        abl.mBuffers[0].mNumberChannels = 2;
        abl.mBuffers[0].mDataByteSize = n * 2 * sizeof(float);
        abl.mBuffers[0].mData = chunk;

        st = ExtAudioFileRead(file, &n, &abl);
        if (st != noErr) {
            free(buf);
            free(chunk);
            ExtAudioFileDispose(file);
            return -6;
        }
        if (n == 0) {
            break;
        }
        if (len + n > cap) {
            uint64_t next_cap = cap * 2;
            while (next_cap < len + n) {
                next_cap *= 2;
            }
            if (next_cap > max_frames) {
                next_cap = max_frames;
            }
            float *grown = (float *)realloc(buf, (size_t)next_cap * 2 * sizeof(float));
            if (!grown) {
                free(buf);
                free(chunk);
                ExtAudioFileDispose(file);
                return -5;
            }
            buf = grown;
            cap = next_cap;
        }
        memcpy(buf + len * 2, chunk, (size_t)n * 2 * sizeof(float));
        len += n;
    }

    free(chunk);
    ExtAudioFileDispose(file);
    if (len == 0) {
        free(buf);
        return -7;
    }
    *out_samples = buf;
    *out_frames = len;
    return 0;
}

void nova_audio_mac_free(float *samples) {
    free(samples);
}
