// Decode a local movie without copying its audio track or metadata to the model.
#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <math.h>
int nova_extract_frames(const char *source, const char *directory) {
    @autoreleasepool {
        NSString *path = [NSString stringWithUTF8String:source];
        NSString *dest = [NSString stringWithUTF8String:directory];
        if (!path || !dest) return 0;
        AVURLAsset *asset = [AVURLAsset URLAssetWithURL:[NSURL fileURLWithPath:path] options:nil];
        double duration = CMTimeGetSeconds(asset.duration);
        if (!isfinite(duration) || duration <= 0) return 0;
        AVAssetImageGenerator *gen = [AVAssetImageGenerator assetImageGeneratorWithAsset:asset];
        gen.appliesPreferredTrackTransform = YES;
        gen.maximumSize = CGSizeMake(1024, 1024);
        gen.requestedTimeToleranceBefore = gen.requestedTimeToleranceAfter = CMTimeMake(1, 6);
        int count=0;
        for (int i=0; i<4; i++) {
            CMTime t = CMTimeMakeWithSeconds(duration * (0.06+i*0.29), 600);
            CGImageRef frame = [gen copyCGImageAtTime:t actualTime:nil error:nil];
            if (!frame) continue;
            NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithCGImage:frame];
            CGImageRelease(frame);
            NSData *jpeg = [bitmap representationUsingType:NSBitmapImageFileTypeJPEG
                properties:@{NSImageCompressionFactor:@0.9}];
            NSString *file = [dest stringByAppendingPathComponent:[NSString stringWithFormat:@"%d.jpg", count]];
            if (![jpeg writeToFile:file atomically:YES]) return 0;
            count++;
        }
        return count;
    }
}
