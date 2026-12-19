#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>

// Run on a worker. Return a PNG with the track’s display transform applied.
bool micron_video_poster(const char *source, const char *destination) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithPath:@(source)];
        AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
        AVAssetImageGenerator *gen = [[AVAssetImageGenerator alloc] initWithAsset:asset];
        gen.appliesPreferredTrackTransform = YES;
        gen.maximumSize = CGSizeMake(4096,4096);
        dispatch_semaphore_t ready = dispatch_semaphore_create(0);
        __block NSData *png;
        [gen generateCGImagesAsynchronouslyForTimes:@[[NSValue valueWithCMTime:kCMTimeZero]]
            completionHandler:^(CMTime requested, CGImageRef frame, CMTime actual,
                                AVAssetImageGeneratorResult result, NSError *error) {
                (void)requested; (void)actual; (void)result; (void)error;
                if (frame) {
                    NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:frame];
                    png = [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
                }
                dispatch_semaphore_signal(ready);
            }];
        if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 15 * NSEC_PER_SEC))) {
            [gen cancelAllCGImageGeneration];
            return false;
        }
        return [png writeToFile:@(destination) atomically:YES];
    }
}
