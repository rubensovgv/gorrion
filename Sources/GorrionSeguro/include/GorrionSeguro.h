#import <AVFAudio/AVFAudio.h>
#import <Foundation/Foundation.h>

NS_ASSUME_NONNULL_BEGIN

@interface GorrionSeguro : NSObject
+ (nullable AVAudioInputNode *)entrada:(AVAudioEngine *)motor error:(NSError *_Nullable *_Nullable)error;
+ (nullable AVAudioMixerNode *)mezclador:(AVAudioEngine *)motor error:(NSError *_Nullable *_Nullable)error;
+ (BOOL)adjuntar:(AVAudioNode *)nodo a:(AVAudioEngine *)motor error:(NSError *_Nullable *_Nullable)error;
+ (BOOL)conectar:(AVAudioEngine *)motor
              de:(AVAudioNode *)origen
               a:(AVAudioNode *)destino
         formato:(nullable AVAudioFormat *)formato
           error:(NSError *_Nullable *_Nullable)error;
+ (BOOL)tap:(AVAudioNode *)nodo
     marcos:(AVAudioFrameCount)marcos
    formato:(nullable AVAudioFormat *)formato
     bloque:(AVAudioNodeTapBlock)bloque
      error:(NSError *_Nullable *_Nullable)error;
+ (BOOL)quitarTap:(AVAudioNode *)nodo error:(NSError *_Nullable *_Nullable)error;
+ (BOOL)arrancar:(AVAudioEngine *)motor error:(NSError *_Nullable *_Nullable)error;
+ (BOOL)reproducir:(AVAudioPlayerNode *)nodo error:(NSError *_Nullable *_Nullable)error;
+ (BOOL)programar:(AVAudioPCMBuffer *)buffer en:(AVAudioPlayerNode *)nodo error:(NSError *_Nullable *_Nullable)error;
@end

NS_ASSUME_NONNULL_END
