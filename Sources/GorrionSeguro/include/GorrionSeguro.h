#import <Foundation/Foundation.h>

NS_ASSUME_NONNULL_BEGIN

@interface GorrionSeguro : NSObject
+ (BOOL)intentar:(NS_NOESCAPE void (^)(void))bloque error:(NSError *_Nullable *_Nullable)error;
@end

NS_ASSUME_NONNULL_END
