// ScreenCaptureKit display video producer. No AVFoundation or virtual display.
#import <Foundation/Foundation.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <objc/runtime.h>
#include <stdint.h>
#include <stdio.h>
#include <math.h>

typedef void (*ncast_video_callback)(const void *, size_t, uint32_t, uint32_t, size_t, double, void *);
static const char kNcastVideoOutputKey = 0;

@interface NcastVideoOutput : NSObject <SCStreamOutput, SCStreamDelegate>
@property (nonatomic, assign) ncast_video_callback callback;
@property (nonatomic, assign) void *userdata;
@property (nonatomic, strong) dispatch_queue_t sampleQueue;
@end

@implementation NcastVideoOutput
- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample ofType:(SCStreamOutputType)type {
    (void)stream;
    if (type != SCStreamOutputTypeScreen || !self.callback ||
        !CMSampleBufferIsValid(sample) || !CMSampleBufferDataIsReady(sample)) return;
    CFArrayRef attachments = CMSampleBufferGetSampleAttachmentsArray(sample, false);
    if (attachments && CFArrayGetCount(attachments) > 0) {
        NSDictionary *info = (__bridge NSDictionary *)CFArrayGetValueAtIndex(attachments, 0);
        NSNumber *status = info[SCStreamFrameInfoStatus];
        if (status && status.integerValue != SCFrameStatusComplete) return;
    }
    CVImageBufferRef image = CMSampleBufferGetImageBuffer(sample);
    if (!image || CVPixelBufferGetPixelFormatType(image) != kCVPixelFormatType_32BGRA ||
        CVPixelBufferIsPlanar(image)) return;
    if (CVPixelBufferLockBaseAddress(image, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) return;
    size_t width = CVPixelBufferGetWidth(image), height = CVPixelBufferGetHeight(image);
    size_t stride = CVPixelBufferGetBytesPerRow(image);
    const void *base = CVPixelBufferGetBaseAddress(image);
    double pts = CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sample));
    if (base && width && height && width <= UINT32_MAX && height <= UINT32_MAX &&
        width <= SIZE_MAX / 4 && stride >= width * 4 &&
        height <= SIZE_MAX / stride && isfinite(pts)) {
        self.callback(base, stride * height, (uint32_t)width, (uint32_t)height, stride, pts, self.userdata);
    }
    CVPixelBufferUnlockBaseAddress(image, kCVPixelBufferLock_ReadOnly);
}
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error {
    (void)stream; (void)error;
    // Serialize the terminal event with frame callbacks and teardown.
    dispatch_async(self.sampleQueue, ^{
        if (self.callback) self.callback(NULL, 0, 0, 0, 0, 0, self.userdata);
    });
}
@end

void *ncast_macos_video_start(uint32_t max_width, uint32_t max_height, uint32_t fps,
                             ncast_video_callback callback, void *userdata,
                             unsigned char error_out[256]) {
    @autoreleasepool {
        if (!callback || !max_width || !max_height || !fps) {
            snprintf((char *)error_out, 256, "invalid screen capture configuration");
            return NULL;
        }
        if (@available(macOS 13.0, *)) {
            if (!CGPreflightScreenCaptureAccess()) {
                CGRequestScreenCaptureAccess();
                if (!CGPreflightScreenCaptureAccess()) {
                    snprintf((char *)error_out, 256, "Screen Recording permission not granted");
                    return NULL;
                }
            }
            __block SCShareableContent *content = nil;
            __block NSError *listError = nil;
            dispatch_semaphore_t listed = dispatch_semaphore_create(0);
            [SCShareableContent getShareableContentWithCompletionHandler:^(SCShareableContent *c, NSError *e) {
                content = c; listError = e; dispatch_semaphore_signal(listed);
            }];
            if (dispatch_semaphore_wait(listed, dispatch_time(DISPATCH_TIME_NOW, 8 * NSEC_PER_SEC)) ||
                !content || listError || !content.displays.count) {
                snprintf((char *)error_out, 256, "ScreenCaptureKit: unable to enumerate displays");
                return NULL;
            }
            SCDisplay *display = content.displays.firstObject;
            for (SCDisplay *candidate in content.displays) {
                if (candidate.displayID == CGMainDisplayID()) { display = candidate; break; }
            }
            SCContentFilter *filter = [[SCContentFilter alloc] initWithDisplay:display excludingWindows:@[]];
            SCStreamConfiguration *config = [[SCStreamConfiguration alloc] init];
            size_t dw = display.width, dh = display.height;
            if (!dw || !dh) {
                snprintf((char *)error_out, 256, "ScreenCaptureKit: empty display");
                return NULL;
            }
            double scale = fmin((double)max_width / dw, (double)max_height / dh);
            scale = fmin(scale, 1.0);
            config.width = (size_t)fmax(2.0, floor(dw * scale / 2.0) * 2.0);
            config.height = (size_t)fmax(2.0, floor(dh * scale / 2.0) * 2.0);
            config.pixelFormat = kCVPixelFormatType_32BGRA;
            config.minimumFrameInterval = CMTimeMake(1, (int32_t)fps);
            config.queueDepth = 3;
            config.showsCursor = YES;
            config.capturesAudio = NO;
            NcastVideoOutput *output = [[NcastVideoOutput alloc] init];
            SCStream *stream = [[SCStream alloc] initWithFilter:filter configuration:config delegate:output];
            objc_setAssociatedObject(stream, &kNcastVideoOutputKey, output, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
            dispatch_queue_t q = dispatch_queue_create("org.ncast.macos.video.samples", DISPATCH_QUEUE_SERIAL);
            output.sampleQueue = q;
            NSError *addError = nil;
            if (![stream addStreamOutput:output type:SCStreamOutputTypeScreen sampleHandlerQueue:q error:&addError]) {
                snprintf((char *)error_out, 256, "ScreenCaptureKit add output: %s", addError ? addError.localizedDescription.UTF8String : "failed");
                return NULL;
            }
            // Install callback before start, so an initial static frame is not lost.
            dispatch_sync(q, ^{ output.userdata = userdata; output.callback = callback; });
            __block NSError *startError = nil;
            dispatch_semaphore_t started = dispatch_semaphore_create(0);
            [stream startCaptureWithCompletionHandler:^(NSError *e) {
                startError = e; dispatch_semaphore_signal(started);
            }];
            if (dispatch_semaphore_wait(started, dispatch_time(DISPATCH_TIME_NOW, 8 * NSEC_PER_SEC)) || startError) {
                dispatch_sync(q, ^{ output.callback = NULL; output.userdata = NULL; });
                [stream stopCaptureWithCompletionHandler:^(NSError *e){ (void)e; }];
                snprintf((char *)error_out, 256, "ScreenCaptureKit start: %s", startError ? startError.localizedDescription.UTF8String : "timed out");
                return NULL;
            }
            return (__bridge_retained void *)stream;
        }
        snprintf((char *)error_out, 256, "ScreenCaptureKit screen capture requires macOS 13+");
        return NULL;
    }
}

void ncast_macos_video_stop(void *handle) {
    if (!handle) return;
    @autoreleasepool {
        SCStream *stream = (__bridge_transfer SCStream *)handle;
        NcastVideoOutput *output = objc_getAssociatedObject(stream, &kNcastVideoOutputKey);
        dispatch_sync(output.sampleQueue, ^{ output.callback = NULL; output.userdata = NULL; });
        NSError *removeError = nil;
        [stream removeStreamOutput:output type:SCStreamOutputTypeScreen error:&removeError];
        [stream stopCaptureWithCompletionHandler:^(NSError *e){ (void)e; }];
    }
}
