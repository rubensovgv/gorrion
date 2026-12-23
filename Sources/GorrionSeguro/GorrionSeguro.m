#import "GorrionSeguro.h"

static NSError *GorrionError(NSException *excepcion) {
  return [NSError errorWithDomain:@"com.sovgv.gorrion.audio"
                             code:-1
                         userInfo:@{NSLocalizedFailureReasonErrorKey : excepcion.reason ?: excepcion.name}];
}

// CRÍTICO: la excepción de AVFAudio se captura aquí, antes de cruzar ningún marco de Swift.
#define GORRION_INTENTAR(sentencia)                 \
  @try {                                            \
    sentencia;                                      \
    return YES;                                     \
  } @catch (NSException *excepcion) {               \
    if (error) *error = GorrionError(excepcion);    \
    return NO;                                      \
  }

@implementation GorrionSeguro
+ (AVAudioInputNode *)entrada:(AVAudioEngine *)motor error:(NSError **)error {
  @try {
    return motor.inputNode;
  } @catch (NSException *excepcion) {
    if (error) *error = GorrionError(excepcion);
    return nil;
  }
}
+ (AVAudioMixerNode *)mezclador:(AVAudioEngine *)motor error:(NSError **)error {
  @try {
    return motor.mainMixerNode;
  } @catch (NSException *excepcion) {
    if (error) *error = GorrionError(excepcion);
    return nil;
  }
}
+ (BOOL)adjuntar:(AVAudioNode *)nodo a:(AVAudioEngine *)motor error:(NSError **)error {
  GORRION_INTENTAR([motor attachNode:nodo])
}
+ (BOOL)conectar:(AVAudioEngine *)motor
              de:(AVAudioNode *)origen
               a:(AVAudioNode *)destino
         formato:(AVAudioFormat *)formato
           error:(NSError **)error {
  GORRION_INTENTAR([motor connect:origen to:destino format:formato])
}
+ (BOOL)tap:(AVAudioNode *)nodo
     marcos:(AVAudioFrameCount)marcos
    formato:(AVAudioFormat *)formato
     bloque:(AVAudioNodeTapBlock)bloque
      error:(NSError **)error {
  GORRION_INTENTAR([nodo installTapOnBus:0 bufferSize:marcos format:formato block:bloque])
}
+ (BOOL)quitarTap:(AVAudioNode *)nodo error:(NSError **)error {
  GORRION_INTENTAR([nodo removeTapOnBus:0])
}
+ (BOOL)arrancar:(AVAudioEngine *)motor error:(NSError **)error {
  @try {
    return [motor startAndReturnError:error];
  } @catch (NSException *excepcion) {
    if (error) *error = GorrionError(excepcion);
    return NO;
  }
}
+ (BOOL)reproducir:(AVAudioPlayerNode *)nodo error:(NSError **)error {
  GORRION_INTENTAR([nodo play])
}
+ (BOOL)programar:(AVAudioPCMBuffer *)buffer en:(AVAudioPlayerNode *)nodo error:(NSError **)error {
  GORRION_INTENTAR([nodo scheduleBuffer:buffer completionHandler:nil])
}
@end
