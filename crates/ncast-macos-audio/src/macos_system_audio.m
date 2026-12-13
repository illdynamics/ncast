// Native macOS system playback audio capture via ScreenCaptureKit.
//
// Exposes a small C ABI used by the `ncast-macos-audio` Rust crate. The stream
// captures system audio (SCStreamOutputTypeAudio) with a discard-only video
// path; video sample buffers are dropped and only audio is converted to
// interleaved S16LE and forwarded.
//
// ScreenCaptureKit delivers audio as non-interleaved (planar) 32-bit float
// LPCM (format flags kAudioFormatFlagIsFloat | Packed | NonInterleaved). We
// use CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer to obtain the
// planar buffers correctly, then interleave into a single S16LE PCM block.

#import <Foundation/Foundation.h>
#import <AppKit/AppKit.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreMedia/CMSampleBuffer.h>
#import <AudioToolbox/AudioToolbox.h>
#import <CoreGraphics/CoreGraphics.h>
#import <objc/runtime.h>

typedef void (*ncast_audio_callback)(const void *data, size_t len, double pts_sec, void *userdata);

// Keep NcastAudioOutput alive for the lifetime of its SCStream.
static const char kNcastAudioOutputKey = 0;

@interface NcastAudioOutput : NSObject <SCStreamOutput, SCStreamDelegate>
@property (nonatomic, assign) ncast_audio_callback callback;
@property (nonatomic, assign) void *userdata;
@property (nonatomic, strong) dispatch_queue_t sampleQueue;
@end

@implementation NcastAudioOutput
- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)b ofType:(SCStreamOutputType)type {
    (void)stream;
    if (type != SCStreamOutputTypeAudio || !self.callback) return;

    CMFormatDescriptionRef fmt = CMSampleBufferGetFormatDescription(b);
    if (!fmt) return;
    const AudioStreamBasicDescription *asbd = CMAudioFormatDescriptionGetStreamBasicDescription(fmt);
    if (!asbd) return;

    // Only handle float32 LPCM; anything else is ignored (ScreenCaptureKit on
    // macOS 13+ consistently delivers 32-bit float non-interleaved).
    if (asbd->mFormatID != kAudioFormatLinearPCM ||
        !(asbd->mFormatFlags & kAudioFormatFlagIsFloat) || asbd->mBitsPerChannel != 32) return;

    UInt32 ch = asbd->mChannelsPerFrame;
    UInt32 frames = (UInt32)CMSampleBufferGetNumSamples(b);
    if (ch == 0 || frames == 0) return;

    // Allocate an AudioBufferList large enough for `ch` planar buffers.
    size_t ablSize = offsetof(AudioBufferList, mBuffers) + sizeof(AudioBuffer) * ch;
    AudioBufferList *abl = (AudioBufferList *)malloc(ablSize);
    if (!abl) return;
    abl->mNumberBuffers = ch;

    CMBlockBufferRef retained = NULL;
    OSStatus st = CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer(
        b, NULL, abl, ablSize, NULL, NULL, 0, &retained);
    if (st != noErr) { free(abl); return; }

    BOOL nonInterleaved = (asbd->mFormatFlags & kAudioFormatFlagIsNonInterleaved) != 0;
    UInt32 srcChannels, srcFrames;
    // Determine frames/channels from the list.
    if (nonInterleaved) {
        // Planar: mNumberBuffers == channelCount, each buffer 1 channel.
        srcChannels = abl->mNumberBuffers;
        srcFrames = 0;
        for (UInt32 c = 0; c < abl->mNumberBuffers; c++) {
            UInt32 n = (UInt32)(abl->mBuffers[c].mDataByteSize / sizeof(float));
            if (n > srcFrames) srcFrames = n;
        }
    } else {
        // Interleaved: single buffer of `ch` channels.
        srcChannels = ch;
        srcFrames = (UInt32)(abl->mBuffers[0].mDataByteSize / (sizeof(float) * ch));
    }
    if (srcChannels == 0 || srcFrames == 0) { free(abl); if (retained) CFRelease(retained); return; }

    // Interleave float -> S16LE. The number of output channels is the smaller
    // of the requested channel count and the actual channel count.
    UInt32 outChannels = ch < srcChannels ? ch : srcChannels;
    size_t outBytes = (size_t)srcFrames * outChannels * sizeof(int16_t);
    int16_t *out = (int16_t *)malloc(outBytes);
    if (!out) { free(abl); if (retained) CFRelease(retained); return; }

    for (UInt32 f = 0; f < srcFrames; f++) {
        for (UInt32 c = 0; c < outChannels; c++) {
            float v = 0.0f;
            if (nonInterleaved) {
                AudioBuffer *buf = &abl->mBuffers[c];
                float *s = (float *)buf->mData;
                UInt32 cnt = (UInt32)(buf->mDataByteSize / sizeof(float));
                if (f < cnt) v = s[f];
            } else {
                float *s = (float *)abl->mBuffers[0].mData;
                UInt32 total = (UInt32)(abl->mBuffers[0].mDataByteSize / sizeof(float));
                UInt32 idx = f * ch + c;
                if (idx < total) v = s[idx];
            }
            if (v > 1.0f) v = 1.0f;
            if (v < -1.0f) v = -1.0f;
            out[f * outChannels + c] = (int16_t)(v * 32767.0f);
        }
    }

    CMTime pts = CMSampleBufferGetPresentationTimeStamp(b);
    double pts_sec = CMTimeGetSeconds(pts);
    if (isnan(pts_sec)) pts_sec = 0.0;
    self.callback(out, outBytes, pts_sec, self.userdata);
    free(out);
    free(abl);
    if (retained) CFRelease(retained);
}
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error { (void)stream; (void)error; }
@end

void *ncast_macos_audio_start(int sample_rate, int channels,
                              ncast_audio_callback callback, void *userdata,
                              unsigned char error_out[256]) {
    if (!callback) { snprintf((char *)error_out, 256, "no audio callback"); return NULL; }
    @autoreleasepool {
        BOOL hasAccess = CGPreflightScreenCaptureAccess();
        if (!hasAccess) {
            CGRequestScreenCaptureAccess();
            hasAccess = CGPreflightScreenCaptureAccess();
        }
        if (!hasAccess) { snprintf((char *)error_out, 256, "Screen Recording permission not granted"); return NULL; }

        if (@available(macOS 13.0, *)) {
            __block SCShareableContent *content = nil;
            __block NSError *listErr = nil;
            dispatch_semaphore_t sem = dispatch_semaphore_create(0);
            [SCShareableContent getShareableContentWithCompletionHandler:^(SCShareableContent *c, NSError *e) {
                content = c; listErr = e; dispatch_semaphore_signal(sem);
            }];
            if (dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC)) != 0) {
                snprintf((char *)error_out, 256, "SCShareableContent timed out");
                return NULL;
            }
            if (!content || listErr) {
                snprintf((char *)error_out, 256, "SCShareableContent: %s", listErr ? [[listErr localizedDescription] UTF8String] : "no content");
                return NULL;
            }
            if (content.displays.count == 0) { snprintf((char *)error_out, 256, "no display"); return NULL; }

            SCContentFilter *filter = [[SCContentFilter alloc] initWithDisplay:content.displays.firstObject excludingWindows:@[]];
            SCStreamConfiguration *config = [[SCStreamConfiguration alloc] init];
            config.capturesAudio = YES;
            // Do not capture Ncast's own output (avoids feedback and keeps the
            // stream on the actual system playback route).
            config.excludesCurrentProcessAudio = YES;
            config.sampleRate = sample_rate;
            config.channelCount = channels;
            config.width = 640; config.height = 360;
            config.minimumFrameInterval = CMTimeMake(1, 30);
            config.queueDepth = 8;
            config.showsCursor = NO;

            NcastAudioOutput *output = [[NcastAudioOutput alloc] init];
            // Do not expose Rust userdata until startup has completed successfully.
            output.callback = NULL;
            output.userdata = NULL;

            SCStream *stream = [[SCStream alloc] initWithFilter:filter configuration:config delegate:output];
            objc_setAssociatedObject(stream, &kNcastAudioOutputKey, output, OBJC_ASSOCIATION_RETAIN_NONATOMIC);

            dispatch_queue_t q = dispatch_queue_create("org.ncast.macos.audio.samples", DISPATCH_QUEUE_SERIAL);
            output.sampleQueue = q;
            NSError *addErr = nil;
            if (![stream addStreamOutput:output type:SCStreamOutputTypeAudio sampleHandlerQueue:q error:&addErr]) {
                snprintf((char *)error_out, 256, "addStreamOutput: %s", addErr ? [[addErr localizedDescription] UTF8String] : "failed");
                return NULL;
            }

            __block NSError *startErr = nil;
            dispatch_semaphore_t sem2 = dispatch_semaphore_create(0);
            [stream startCaptureWithCompletionHandler:^(NSError *e){ startErr = e; dispatch_semaphore_signal(sem2); }];
            long timedOut = dispatch_semaphore_wait(sem2, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC));
            if (timedOut || startErr) {
                [stream stopCaptureWithCompletionHandler:^(NSError *e){ (void)e; }];
                snprintf((char *)error_out, 256, "startCapture: %s", timedOut ? "timed out" : [[startErr localizedDescription] UTF8String]);
                return NULL;
            }
            dispatch_sync(q, ^{
                output.userdata = userdata;
                output.callback = callback;
            });
            return (__bridge_retained void *)stream;
        } else {
            snprintf((char *)error_out, 256, "ScreenCaptureKit system audio requires macOS 13+");
            return NULL;
        }
    }
}

void ncast_macos_audio_stop(void *handle) {
    if (!handle) return;
    @autoreleasepool {
        SCStream *stream = (__bridge_transfer SCStream *)handle;
        NcastAudioOutput *output = objc_getAssociatedObject(stream, &kNcastAudioOutputKey);
        // Serialize with every in-flight sample before Rust frees userdata.
        // Later queued samples see a null callback and cannot access it.
        dispatch_sync(output.sampleQueue, ^{
            output.callback = NULL;
            output.userdata = NULL;
        });
        NSError *removeError = nil;
        [stream removeStreamOutput:output type:SCStreamOutputTypeAudio error:&removeError];
        [stream stopCaptureWithCompletionHandler:^(NSError *e){ (void)e; }];
    }
}
