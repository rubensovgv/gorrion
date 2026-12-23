#import "GorrionSeguro.h"

@implementation GorrionSeguro
+ (BOOL)intentar:(NS_NOESCAPE void (^)(void))bloque error:(NSError **)error {
  @try {
    bloque();
    return YES;
  } @catch (NSException *excepcion) {
    if (error) {
      *error = [NSError errorWithDomain:@"com.sovgv.gorrion.audio"
                                   code:-1
                               userInfo:@{NSLocalizedFailureReasonErrorKey : excepcion.reason ?: excepcion.name}];
    }
    return NO;
  }
}
@end
