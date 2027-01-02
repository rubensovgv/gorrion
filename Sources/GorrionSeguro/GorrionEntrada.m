#import "GorrionEntrada.h"
#import <mach/mach_time.h>
#import <os/lock.h>
#import <os/log.h>
#import <stdatomic.h>

#define GORRION_FLUJOS 32

// ARQUITECTURA: el ciclo de E/S solo copia a memoria ya reservada y publica índices atómicos. Sin
// cerrojos, sin reservas y sin objetos; la conversión y el disco van en la cola consumidora.
struct GorrionNucleo {
  float *datos;
  uint64_t mascara;
  uint32_t canales;
  uint32_t flujos;
  uint32_t porFlujo[GORRION_FLUJOS];
  float *eco;
  uint64_t mascaraEco;
  __unsafe_unretained dispatch_source_t aviso;
  _Atomic uint64_t escrito;
  _Atomic uint64_t leido;
  _Atomic uint64_t umbral;
  _Atomic uint64_t perdidos;
  _Atomic uint64_t raros;
  _Atomic uint64_t ciclos;
  _Atomic uint64_t primero;
  _Atomic uint64_t ultimo;
  _Atomic uint64_t ecoEscrito;
  _Atomic uint64_t ecoLeido;
  _Atomic uint64_t colchon;
  _Atomic uint64_t tope;
  _Atomic uint64_t cortes;
  _Atomic bool escucha;
  _Atomic bool sonando;
  _Atomic bool espera;
  _Atomic bool cerrado;
};

static uint64_t GorrionPotencia(uint64_t minimo) {
  uint64_t n = 1024;
  while (n < minimo) n <<= 1;
  return n;
}

static OSStatus GorrionCiclo(AudioObjectID dispositivo, const AudioTimeStamp *ahora,
                             const AudioBufferList *entrada, const AudioTimeStamp *momento,
                             AudioBufferList *salida, const AudioTimeStamp *momentoSalida,
                             void *contexto) {
  GorrionNucleo *n = contexto;
  if (atomic_load_explicit(&n->cerrado, memory_order_relaxed)) return noErr;
  if (!entrada || entrada->mNumberBuffers != n->flujos) {
    atomic_fetch_add_explicit(&n->raros, 1, memory_order_relaxed);
    return noErr;
  }
  uint64_t marcos = UINT64_MAX;
  for (uint32_t i = 0; i < n->flujos; i++) {
    const AudioBuffer *b = &entrada->mBuffers[i];
    uint32_t bytes = n->porFlujo[i] * (uint32_t)sizeof(float);
    if (!b->mData || b->mNumberChannels != n->porFlujo[i] || b->mDataByteSize % bytes != 0) {
      atomic_fetch_add_explicit(&n->raros, 1, memory_order_relaxed);
      return noErr;
    }
    uint64_t m = b->mDataByteSize / bytes;
    if (i > 0 && m != marcos) atomic_fetch_add_explicit(&n->raros, 1, memory_order_relaxed);
    if (m < marcos) marcos = m;
  }
  if (marcos == 0 || marcos == UINT64_MAX) return noErr;
  uint64_t reloj = mach_absolute_time();
  uint64_t cero = 0;
  atomic_compare_exchange_strong_explicit(&n->primero, &cero, reloj, memory_order_relaxed,
                                          memory_order_relaxed);
  atomic_store_explicit(&n->ultimo, reloj, memory_order_relaxed);
  atomic_fetch_add_explicit(&n->ciclos, 1, memory_order_relaxed);
  uint64_t w = atomic_load_explicit(&n->escrito, memory_order_relaxed);
  uint64_t r = atomic_load_explicit(&n->leido, memory_order_acquire);
  uint64_t capacidad = n->mascara + 1;
  bool espera = atomic_load_explicit(&n->espera, memory_order_acquire);
  if (!espera && marcos > capacidad - (w - r)) {
    atomic_fetch_add_explicit(&n->perdidos, marcos, memory_order_relaxed);
  } else {
    if (n->flujos == 1) {
      const float *origen = entrada->mBuffers[0].mData;
      uint64_t posicion = w & n->mascara;
      uint64_t primera = marcos < capacidad - posicion ? marcos : capacidad - posicion;
      memcpy(n->datos + posicion * n->canales, origen, primera * n->canales * sizeof(float));
      if (primera < marcos) {
        memcpy(n->datos, origen + primera * n->canales,
               (marcos - primera) * n->canales * sizeof(float));
      }
    } else {
      for (uint64_t f = 0; f < marcos; f++) {
        float *destino = n->datos + ((w + f) & n->mascara) * n->canales;
        for (uint32_t i = 0; i < n->flujos; i++) {
          const float *origen = entrada->mBuffers[i].mData;
          uint32_t c = n->porFlujo[i];
          for (uint32_t j = 0; j < c; j++) *destino++ = origen[f * c + j];
        }
      }
    }
    w += marcos;
    atomic_store_explicit(&n->escrito, w, memory_order_release);
  }
  if (n->eco && atomic_load_explicit(&n->escucha, memory_order_relaxed)) {
    uint64_t ew = atomic_load_explicit(&n->ecoEscrito, memory_order_relaxed);
    uint64_t er = atomic_load_explicit(&n->ecoLeido, memory_order_acquire);
    if (marcos <= n->mascaraEco + 1 - (ew - er)) {
      const float *origen = entrada->mBuffers[0].mData;
      uint32_t paso = n->porFlujo[0];
      float parte = 1.0f / (float)paso;
      for (uint64_t f = 0; f < marcos; f++) {
        float suma = 0;
        for (uint32_t j = 0; j < paso; j++) suma += origen[f * paso + j];
        n->eco[(ew + f) & n->mascaraEco] = suma * parte;
      }
      atomic_store_explicit(&n->ecoEscrito, ew + marcos, memory_order_release);
    }
  }
  if (!espera && w - r >= atomic_load_explicit(&n->umbral, memory_order_relaxed)) {
    dispatch_source_merge_data(n->aviso, 1);
  }
  return noErr;
}

// ARQUITECTURA: la escucha tira del anillo desde el hilo de salida. Espera a tener colchón antes de
// sonar y, si se queda sin muestras, calla y vuelve a llenarlo en vez de crujir en cada ciclo.
NSUInteger GorrionEcoLeer(GorrionNucleo *n, float *destino, NSUInteger marcos) {
  memset(destino, 0, marcos * sizeof(float));
  if (!n->eco) return 0;
  uint64_t w = atomic_load_explicit(&n->ecoEscrito, memory_order_acquire);
  uint64_t r = atomic_load_explicit(&n->ecoLeido, memory_order_relaxed);
  uint64_t hay = w - r;
  uint64_t colchon = atomic_load_explicit(&n->colchon, memory_order_relaxed);
  uint64_t tope = atomic_load_explicit(&n->tope, memory_order_relaxed);
  if (!atomic_load_explicit(&n->sonando, memory_order_relaxed)) {
    if (hay < colchon + marcos) return 0;
    atomic_store_explicit(&n->sonando, true, memory_order_relaxed);
  }
  if (hay > tope + marcos) {
    r = w - colchon - marcos;
    hay = colchon + marcos;
  }
  if (hay < marcos) {
    atomic_store_explicit(&n->sonando, false, memory_order_relaxed);
    atomic_fetch_add_explicit(&n->cortes, 1, memory_order_relaxed);
    atomic_store_explicit(&n->ecoLeido, w, memory_order_release);
    return 0;
  }
  for (NSUInteger f = 0; f < marcos; f++) destino[f] = n->eco[(r + f) & n->mascaraEco];
  atomic_store_explicit(&n->ecoLeido, r + marcos, memory_order_release);
  return marcos;
}

static NSError *GorrionFallo(OSStatus estado, NSString *paso) {
  return [NSError errorWithDomain:@"com.sovgv.gorrion.entrada"
                             code:estado
                         userInfo:@{NSLocalizedFailureReasonErrorKey : paso}];
}

static double GorrionSegundos(uint64_t reloj) {
  static mach_timebase_info_data_t base;
  static dispatch_once_t una;
  dispatch_once(&una, ^{
    mach_timebase_info(&base);
  });
  return reloj == 0 ? 0 : (double)reloj * base.numer / base.denom / 1e9;
}

@implementation GorrionEntrada {
  AudioDeviceID _dispositivo;
  AudioDeviceIOProcID _proc;
  dispatch_source_t _aviso;
  os_unfair_lock _cerrojo;
  _Atomic bool _retenido;
  BOOL _arrancando;
  BOOL _parado;
}

- (nullable instancetype)initWithDispositivo:(AudioDeviceID)dispositivo
                                     canales:(NSArray<NSNumber *> *)canales
                                   capacidad:(NSUInteger)capacidad
                                         eco:(NSUInteger)eco
                                        cola:(dispatch_queue_t)cola
                                     llegada:(dispatch_block_t)llegada
                                       error:(NSError **)error {
  self = [super init];
  if (!self) return nil;
  _cerrojo = OS_UNFAIR_LOCK_INIT;
  uint64_t total = 0;
  BOOL valido = canales.count > 0 && canales.count <= GORRION_FLUJOS && capacidad > 0 &&
                capacidad <= (1 << 24) && eco <= (1 << 24);
  for (NSNumber *c in canales) {
    if (c.unsignedIntValue == 0 || c.unsignedIntValue > 64) valido = NO;
    total += c.unsignedIntValue;
  }
  uint64_t marcos = valido ? GorrionPotencia(capacidad) : 0;
  if (!valido || total > 64 || marcos * total > (1 << 26)) {
    if (error) *error = GorrionFallo(kAudioHardwareUnsupportedOperationError, @"formato");
    return nil;
  }
  GorrionNucleo *n = calloc(1, sizeof(GorrionNucleo));
  if (n) n->datos = calloc(marcos * total, sizeof(float));
  if (n && eco > 0) n->eco = calloc(GorrionPotencia(eco), sizeof(float));
  if (!n || !n->datos || (eco > 0 && !n->eco)) {
    if (n) {
      free(n->datos);
      free(n->eco);
      free(n);
    }
    if (error) *error = GorrionFallo(kAudio_MemFullError, @"memoria");
    return nil;
  }
  n->mascara = marcos - 1;
  n->mascaraEco = eco > 0 ? GorrionPotencia(eco) - 1 : 0;
  n->canales = (uint32_t)total;
  n->flujos = (uint32_t)canales.count;
  for (NSUInteger i = 0; i < canales.count; i++) n->porFlujo[i] = canales[i].unsignedIntValue;
  atomic_init(&n->umbral, 1);
  _aviso = dispatch_source_create(DISPATCH_SOURCE_TYPE_DATA_ADD, 0, 0, cola);
  dispatch_source_set_event_handler(_aviso, llegada);
  dispatch_activate(_aviso);
  n->aviso = _aviso;
  _nucleo = n;
  _dispositivo = dispositivo;
  return self;
}

- (void)apagarSalidas:(AudioDeviceIOProcID)proc {
  AudioObjectPropertyAddress flujos = {kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput,
                                       kAudioObjectPropertyElementMain};
  UInt32 bytes = 0;
  if (AudioObjectGetPropertyDataSize(_dispositivo, &flujos, 0, NULL, &bytes) != noErr || bytes == 0)
    return;
  UInt32 cuenta = bytes / sizeof(AudioStreamID);
  UInt32 total = (UInt32)(offsetof(AudioHardwareIOProcStreamUsage, mStreamIsOn) +
                          cuenta * sizeof(UInt32));
  AudioHardwareIOProcStreamUsage *uso = calloc(1, total);
  if (!uso) return;
  uso->mIOProc = (void *)proc;
  uso->mNumberStreams = cuenta;
  AudioObjectPropertyAddress a = {kAudioDevicePropertyIOProcStreamUsage,
                                  kAudioObjectPropertyScopeOutput, kAudioObjectPropertyElementMain};
  AudioObjectSetPropertyData(_dispositivo, &a, 0, NULL, total, uso);
  free(uso);
}

- (BOOL)arrancar:(NSError **)error {
  os_unfair_lock_lock(&_cerrojo);
  if (_proc || _arrancando) {
    os_unfair_lock_unlock(&_cerrojo);
    return YES;
  }
  _arrancando = YES;
  _parado = NO;
  atomic_store_explicit(&_nucleo->cerrado, false, memory_order_release);
  os_unfair_lock_unlock(&_cerrojo);
  AudioDeviceIOProcID proc = NULL;
  OSStatus estado = AudioDeviceCreateIOProcID(_dispositivo, GorrionCiclo, _nucleo, &proc);
  if (estado != noErr || !proc) {
    os_unfair_lock_lock(&_cerrojo);
    _arrancando = NO;
    os_unfair_lock_unlock(&_cerrojo);
    if (error) *error = GorrionFallo(estado, @"crear");
    return NO;
  }
  [self apagarSalidas:proc];
  estado = AudioDeviceStart(_dispositivo, proc);
  if (estado != noErr) {
    [self retirar:proc];
    os_unfair_lock_lock(&_cerrojo);
    _arrancando = NO;
    os_unfair_lock_unlock(&_cerrojo);
    if (error) *error = GorrionFallo(estado, @"arrancar");
    return NO;
  }
  os_unfair_lock_lock(&_cerrojo);
  _arrancando = NO;
  BOOL cancelar = _parado;
  if (!cancelar) _proc = proc;
  os_unfair_lock_unlock(&_cerrojo);
  if (cancelar) {
    [self retirar:proc];
    if (error) *error = GorrionFallo(kAudioHardwareNotRunningError, @"parado");
    return NO;
  }
  return YES;
}

static os_log_t GorrionRegistro(void) {
  static os_log_t registro;
  static dispatch_once_t una;
  dispatch_once(&una, ^{
    registro = os_log_create("com.sovgv.gorrion", "motor");
  });
  return registro;
}

// CRÍTICO: si el IOProc no se puede retirar y no consta que el dispositivo haya desaparecido, su
// contexto no se libera nunca; perder esa memoria es preferible a que un ciclo escriba en memoria
// liberada.
- (void)retirar:(AudioDeviceIOProcID)proc {
  OSStatus parada = AudioDeviceStop(_dispositivo, proc);
  OSStatus estado = AudioDeviceDestroyIOProcID(_dispositivo, proc);
  if (estado == noErr) return;
  UInt32 vivo = 0;
  UInt32 bytes = sizeof(vivo);
  AudioObjectPropertyAddress a = {kAudioDevicePropertyDeviceIsAlive, kAudioObjectPropertyScopeGlobal,
                                  kAudioObjectPropertyElementMain};
  OSStatus consulta = AudioObjectGetPropertyData(_dispositivo, &a, 0, NULL, &bytes, &vivo);
  BOOL ausente = consulta == kAudioHardwareBadObjectError ||
                 consulta == kAudioHardwareBadDeviceError || (consulta == noErr && vivo == 0);
  if (!ausente) atomic_store(&_retenido, true);
  os_log_error(GorrionRegistro(),
               "entrada sin retirar: parada %d, destruccion %d, consulta %d, retenida %d", parada,
               estado, consulta, !ausente);
}

- (void)parar {
  atomic_store_explicit(&_nucleo->cerrado, true, memory_order_release);
  os_unfair_lock_lock(&_cerrojo);
  _parado = YES;
  AudioDeviceIOProcID proc = _proc;
  _proc = NULL;
  os_unfair_lock_unlock(&_cerrojo);
  if (proc) [self retirar:proc];
}

- (void)simular:(const AudioBufferList *)entrada {
  GorrionCiclo(_dispositivo, NULL, entrada, NULL, NULL, NULL, _nucleo);
}

- (NSUInteger)leer:(float *)destino marcos:(NSUInteger)marcos {
  GorrionNucleo *n = _nucleo;
  uint64_t w = atomic_load_explicit(&n->escrito, memory_order_acquire);
  uint64_t r = atomic_load_explicit(&n->leido, memory_order_relaxed);
  uint64_t toma = w - r < marcos ? w - r : marcos;
  uint64_t capacidad = n->mascara + 1;
  uint64_t posicion = r & n->mascara;
  uint64_t primera = toma < capacidad - posicion ? toma : capacidad - posicion;
  memcpy(destino, n->datos + posicion * n->canales, primera * n->canales * sizeof(float));
  if (primera < toma) {
    memcpy(destino + primera * n->canales, n->datos,
           (toma - primera) * n->canales * sizeof(float));
  }
  atomic_store_explicit(&n->leido, r + toma, memory_order_release);
  return toma;
}

- (void)escucharConColchon:(NSUInteger)colchon tope:(NSUInteger)tope {
  GorrionNucleo *n = _nucleo;
  if (!n->eco) return;
  atomic_store(&n->colchon, colchon);
  atomic_store(&n->tope, tope);
  atomic_store(&n->ecoLeido, atomic_load(&n->ecoEscrito));
  atomic_store(&n->sonando, false);
  atomic_store(&n->escucha, true);
}

- (void)callar {
  atomic_store(&_nucleo->escucha, false);
}

- (BOOL)enEspera {
  return atomic_load_explicit(&_nucleo->espera, memory_order_acquire);
}

- (void)setEnEspera:(BOOL)enEspera {
  atomic_store_explicit(&_nucleo->espera, enEspera, memory_order_release);
}

// ARQUITECTURA: al pasar de espera a toma se retrocede el puntero de lectura la ventana previa y se
// exige superar esa ventana más el umbral inicial; así el pre-roll solo llega a disco delante del
// primer ciclo nuevo y en espera no se despierta nunca la cola de Swift.
- (void)activarConVentana:(NSUInteger)ventana umbral:(NSUInteger)umbral {
  GorrionNucleo *n = _nucleo;
  uint64_t mitad = (n->mascara + 1) / 2;
  uint64_t mantener = ventana < mitad ? ventana : mitad;
  uint64_t w = atomic_load_explicit(&n->escrito, memory_order_acquire);
  uint64_t r = w > mantener ? w - mantener : 0;
  uint64_t previo = w - r;
  atomic_store_explicit(&n->leido, r, memory_order_release);
  atomic_store_explicit(&n->umbral, previo + (umbral > 0 ? umbral : 1), memory_order_release);
  atomic_store_explicit(&n->espera, false, memory_order_release);
}

- (NSUInteger)umbral {
  return atomic_load(&_nucleo->umbral);
}
- (void)setUmbral:(NSUInteger)umbral {
  atomic_store(&_nucleo->umbral, umbral > 0 ? umbral : 1);
}
- (NSUInteger)disponibles {
  GorrionNucleo *n = _nucleo;
  return atomic_load_explicit(&n->escrito, memory_order_acquire) -
         atomic_load_explicit(&n->leido, memory_order_relaxed);
}
- (uint64_t)perdidos {
  return atomic_load(&_nucleo->perdidos);
}
- (uint64_t)raros {
  return atomic_load(&_nucleo->raros);
}
- (uint64_t)ciclos {
  return atomic_load(&_nucleo->ciclos);
}
- (uint64_t)cortes {
  return atomic_load(&_nucleo->cortes);
}
- (double)primero {
  return GorrionSegundos(atomic_load(&_nucleo->primero));
}
- (double)ultimo {
  return GorrionSegundos(atomic_load(&_nucleo->ultimo));
}

// CRÍTICO: la memoria del núcleo se suelta un segundo después de retirar el IOProc, por si quedaba
// un ciclo en vuelo.
- (void)dealloc {
  GorrionNucleo *n = _nucleo;
  if (!n) return;
  [self parar];
  dispatch_source_t aviso = _aviso;
  dispatch_source_cancel(aviso);
  if (atomic_load(&_retenido)) {
    (void)(__bridge_retained void *)aviso;
    return;
  }
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC),
                 dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
                   (void)aviso;
                   free(n->datos);
                   free(n->eco);
                   free(n);
                 });
}
@end

@interface GorrionBandera : NSObject {
@public
  _Atomic bool activa;
}
@end

@implementation GorrionBandera
@end

// CRÍTICO: Swift puede materializar bloques @convention(block) distintos al capturarlos, haciendo
// que AudioObjectRemovePropertyListenerBlock nunca encuentre ni retire el oyente. Aquí se conserva
// la copia exacta del bloque en Objective-C para garantizar su baja.
@implementation GorrionOyente {
  AudioObjectID _objeto;
  AudioObjectPropertyAddress _direccion;
  dispatch_queue_t _cola;
  AudioObjectPropertyListenerBlock _bloque;
  GorrionBandera *_bandera;
  os_unfair_lock _cerrojo;
}

- (nullable instancetype)initWithObjeto:(AudioObjectID)objeto
                               selector:(AudioObjectPropertySelector)selector
                                 ambito:(AudioObjectPropertyScope)ambito
                                   cola:(dispatch_queue_t)cola
                                 accion:(dispatch_block_t)accion {
  self = [super init];
  if (!self) return nil;
  _cerrojo = OS_UNFAIR_LOCK_INIT;
  _objeto = objeto;
  _direccion = (AudioObjectPropertyAddress){selector, ambito, kAudioObjectPropertyElementMain};
  _cola = cola;
  GorrionBandera *bandera = [GorrionBandera new];
  atomic_init(&bandera->activa, true);
  dispatch_block_t copia = [accion copy];
  AudioObjectPropertyListenerBlock bloque =
      [^(UInt32 numero, const AudioObjectPropertyAddress *direcciones) {
        (void)numero;
        (void)direcciones;
        if (atomic_load_explicit(&bandera->activa, memory_order_acquire)) copia();
      } copy];
  AudioObjectPropertyAddress direccion = _direccion;
  if (AudioObjectAddPropertyListenerBlock(objeto, &direccion, cola, bloque) != noErr) return nil;
  _bloque = bloque;
  _bandera = bandera;
  return self;
}

- (void)quitar {
  os_unfair_lock_lock(&_cerrojo);
  AudioObjectPropertyListenerBlock bloque = _bloque;
  GorrionBandera *bandera = _bandera;
  dispatch_queue_t cola = _cola;
  _bloque = nil;
  _bandera = nil;
  _cola = nil;
  os_unfair_lock_unlock(&_cerrojo);
  if (bandera) atomic_store_explicit(&bandera->activa, false, memory_order_release);
  if (bloque && cola) {
    AudioObjectPropertyAddress direccion = _direccion;
    AudioObjectRemovePropertyListenerBlock(_objeto, &direccion, cola, bloque);
  }
}

- (void)dealloc {
  [self quitar];
}
@end
