#import <AVFAudio/AVFAudio.h>
@import TracelinePlayerBridge;

NS_ASSUME_NONNULL_BEGIN

#if DEBUG
@class TAMixerProbe;
#endif

@interface TAAudioSource : NSObject
@property(nonatomic, readonly) AVAudioSourceNode *node;
- (instancetype)initWithPlayer:(TAPlayerV1 *)player format:(AVAudioFormat *)format;
// Call on the control thread before releasing the player or handing it to a new source.
- (void)retire;
#if DEBUG
- (void)observeDrainsWith:(TAMixerProbe *)probe NS_SWIFT_NAME(observeDrains(with:));
#endif
- (instancetype)init NS_UNAVAILABLE;
@end

#if DEBUG
typedef struct {
    uint32_t rate;
    uint32_t channels;
    uint32_t audibleBlocks;
    uint32_t presentedDrain;
    uint32_t requestedDrain;
    uint32_t blockFrames;
} TAMixerReading;

@interface TAMixerProbe : NSObject
- (void)observeMixer:(AVAudioMixerNode *)mixer NS_SWIFT_NAME(observe(_:));
- (void)armDrain;
- (TAMixerReading)reading;
@end
#endif

NS_ASSUME_NONNULL_END
