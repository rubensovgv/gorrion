#import <CoreAudio/CoreAudio.h>
#import <Foundation/Foundation.h>

NS_ASSUME_NONNULL_BEGIN

typedef struct GorrionNucleo GorrionNucleo;

NSUInteger GorrionEcoLeer(GorrionNucleo *nucleo, float *destino, NSUInteger marcos);

@interface GorrionEntrada : NSObject
- (nullable instancetype)initWithDispositivo:(AudioDeviceID)dispositivo
                                     canales:(NSArray<NSNumber *> *)canales
                                   capacidad:(NSUInteger)capacidad
                                         eco:(NSUInteger)eco
                                        cola:(dispatch_queue_t)cola
                                     llegada:(dispatch_block_t)llegada
                                       error:(NSError *_Nullable *_Nullable)error;
- (BOOL)arrancar:(NSError *_Nullable *_Nullable)error;
- (void)parar;
- (void)simular:(const AudioBufferList *)entrada;
- (NSUInteger)leer:(float *)destino marcos:(NSUInteger)marcos;
- (void)escucharConColchon:(NSUInteger)colchon tope:(NSUInteger)tope;
- (void)callar;
@property(nonatomic, readonly) GorrionNucleo *nucleo;
@property(nonatomic) NSUInteger umbral;
@property(nonatomic, readonly) NSUInteger disponibles;
@property(nonatomic, readonly) uint64_t perdidos;
@property(nonatomic, readonly) uint64_t raros;
@property(nonatomic, readonly) uint64_t ciclos;
@property(nonatomic, readonly) uint64_t cortes;
@property(nonatomic, readonly) double primero;
@property(nonatomic, readonly) double ultimo;
@end

NS_ASSUME_NONNULL_END
