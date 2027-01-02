import AVFoundation
import CoreAudio
import GorrionSeguro
import Synchronization

struct Forma: Equatable, Sendable {
  var rate: Double
  var canales: [Int]
  var total: Int { canales.reduce(0, +) }
}
protocol Fuente: AnyObject, Sendable {
  var device: AudioDeviceID { get }
  var sana: Bool { get }
  func activar(ventana: Double) -> Bool
  func vaciar()
  func stop()
}
extension Fuente {
  func activar(ventana: Double) -> Bool { false }
}
extension Devices {
  static func lista(
    _ id: AudioObjectID, _ selector: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope
  ) -> [UInt32] {
    var a = AudioObjectPropertyAddress(mSelector: selector, mScope: scope, mElement: 0)
    var size: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(id, &a, 0, nil, &size) == noErr, size >= 4 else { return [] }
    var values = [UInt32](repeating: 0, count: Int(size) / 4)
    guard AudioObjectGetPropertyData(id, &a, 0, nil, &size, &values) == noErr else { return [] }
    return Array(values.prefix(Int(size) / 4))
  }
  // CRÍTICO: el IOProc entrega cada flujo tal cual; solo se acepta Float32 nativo e intercalado.
  static func forma(_ id: AudioDeviceID) -> Forma? {
    let streams = lista(id, kAudioDevicePropertyStreams, kAudioDevicePropertyScopeInput)
    guard !streams.isEmpty, streams.count <= 32 else { return nil }
    var forma = Forma(rate: 0, canales: [])
    for stream in streams {
      let f = get(stream, kAudioStreamPropertyVirtualFormat, AudioStreamBasicDescription())
      let channels = Int(f.mChannelsPerFrame)
      guard f.mFormatID == kAudioFormatLinearPCM, f.mFormatFlags & kAudioFormatFlagIsFloat != 0,
        f.mFormatFlags & kAudioFormatFlagIsBigEndian == 0, f.mBitsPerChannel == 32,
        f.mSampleRate.isFinite, f.mSampleRate >= 8000, f.mSampleRate <= 768000, channels > 0,
        f.mFormatFlags & kAudioFormatFlagIsNonInterleaved == 0 || channels == 1,
        Int(f.mBytesPerFrame) == 4 * channels
      else { return nil }
      if forma.rate == 0 { forma.rate = f.mSampleRate }
      guard forma.rate == f.mSampleRate else { return nil }
      forma.canales.append(channels)
    }
    return forma.total <= 64 ? forma : nil
  }
  static func transport(_ id: AudioDeviceID) -> UInt32 {
    get(id, kAudioDevicePropertyTransportType, UInt32(0))
  }
  static func wireless(_ id: AudioDeviceID) -> Bool {
    var seen = Set<AudioDeviceID>()
    let all = Set(ids)
    func check(_ current: AudioDeviceID) -> Bool {
      guard seen.insert(current).inserted else { return false }
      let kind = transport(current)
      if kind == kAudioDeviceTransportTypeBluetooth || kind == kAudioDeviceTransportTypeBluetoothLE {
        return true
      }
      guard kind == kAudioDeviceTransportTypeAggregate else { return false }
      return lista(
        current, kAudioAggregateDevicePropertyActiveSubDeviceList, kAudioObjectPropertyScopeGlobal
      ).contains { $0 != current && all.contains($0) && check($0) }
    }
    return check(id)
  }
  // ARQUITECTURA: un micro Bluetooth o el del iPhone no se dejan abiertos en espera; el primero deja
  // los auriculares en modo llamada y el segundo mantiene ocupado el teléfono.
  static func standby(_ device: String?) -> Bool { resolve(device).map(standby) ?? false }
  static func standby(_ id: AudioDeviceID) -> Bool {
    let kind = transport(id)
    return !wireless(id) && kind != kAudioDeviceTransportTypeContinuityCaptureWired
      && kind != kAudioDeviceTransportTypeContinuityCaptureWireless
  }
  static func resolve(_ device: String?) -> AudioDeviceID? {
    if let chosen = id(device) { return chosen }
    let system = get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0))
    return system != 0 && ids.contains(system) ? system : ids.first
  }
}
// ARQUITECTURA: la entrada se lee directa del dispositivo con un IOProc de CoreAudio. AVAudioEngine
// une el micro a la salida del sistema y sigue al micro por defecto: deja los auriculares Bluetooth
// en modo llamada y bloquea el arranque. Aquí el micro elegido es el único dispositivo que se toca.
final class Entrada: Fuente, @unchecked Sendable {
  // CRÍTICO: la acción se guarda en una propiedad normal. Dentro de un `Mutex` genérico cada lectura
  // la envolvía en otra capa y, tras miles de entregas, llamarla desbordaba la pila.
  private final class Relevo: @unchecked Sendable {
    private let cerrojo = NSLock()
    private var accion: (@Sendable () -> Void)?
    func poner(_ nueva: @escaping @Sendable () -> Void) {
      cerrojo.lock()
      accion = nueva
      cerrojo.unlock()
    }
    func llamar() {
      cerrojo.lock()
      let actual = accion
      cerrojo.unlock()
      actual?()
    }
  }
  private static let eventos = DispatchQueue(label: "Gorrion.entrada.eventos", qos: .userInitiated)
  let device: AudioDeviceID
  let forma: Forma
  let format: AVAudioFormat
  let nucleo: GorrionEntrada
  private let cola = DispatchQueue(label: "Gorrion.entrada", qos: .userInitiated)
  private let bloque: @Sendable (AVAudioPCMBuffer) -> Void
  private let cambio: @Sendable () -> Void
  private let perdida: (@Sendable () -> Void)?
  private let trozo: Int
  private let scratch: UnsafeMutablePointer<Float>?
  private let buffer: AVAudioPCMBuffer
  private var entregado = false
  private var avisado: UInt64 = 0
  private var oyentes = [GorrionOyente]()
  static func trozo(_ rate: Double, _ seconds: Double) -> Int { max(64, Int(rate * seconds)) }
  static func format(_ forma: Forma) -> AVAudioFormat? {
    guard forma.total > 0 else { return nil }
    let channels = UInt32(forma.total)
    if channels <= 2 {
      return AVAudioFormat(standardFormatWithSampleRate: forma.rate, channels: channels)
    }
    guard let layout = AVAudioChannelLayout(layoutTag: kAudioChannelLayoutTag_DiscreteInOrder | channels)
    else { return nil }
    return AVAudioFormat(
      commonFormat: .pcmFormatFloat32, sampleRate: forma.rate, interleaved: false,
      channelLayout: layout)
  }
  init(
    device: AudioDeviceID, forma known: Forma? = nil, trozo seconds: Double = 0.1,
    eco: Bool = false, espera: Bool = false,
    bloque: @escaping @Sendable (AVAudioPCMBuffer) -> Void,
    perdida: (@Sendable () -> Void)? = nil, cambio: @escaping @Sendable () -> Void
  ) throws {
    guard let forma = known ?? Devices.forma(device), let format = Self.format(forma) else {
      throw Devices.unavailable
    }
    let trozo = Self.trozo(forma.rate, seconds)
    guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(trozo))
    else { throw Devices.unavailable }
    let relevo = Relevo()
    self.device = device
    self.forma = forma
    self.format = format
    self.bloque = bloque
    self.cambio = cambio
    self.perdida = perdida
    self.trozo = trozo
    self.buffer = buffer
    let scratch: UnsafeMutablePointer<Float>? =
      forma.total > 1 ? .allocate(capacity: trozo * forma.total) : nil
    self.scratch = scratch
    do {
      nucleo = try GorrionEntrada(
        dispositivo: device, canales: forma.canales.map { NSNumber(value: $0) },
        capacidad: UInt(forma.rate * 3), eco: eco ? UInt(forma.rate) : 0, cola: cola,
        llegada: { relevo.llamar() })
    } catch {
      scratch?.deallocate()
      throw error
    }
    nucleo.enEspera = espera
    nucleo.umbral = UInt(min(trozo, Self.trozo(forma.rate, 0.02)))
    relevo.poner { [weak self] in self?.entrega(false) }
  }
  deinit {
    quitarOyentes()
    nucleo.parar()
    scratch?.deallocate()
  }
  private func escuchar(
    _ id: AudioObjectID, _ selector: AudioObjectPropertySelector,
    _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal
  ) {
    if let oyente = GorrionOyente(
      objeto: id, selector: selector, ambito: scope, cola: Self.eventos, accion: cambio)
    {
      oyentes.append(oyente)
    }
  }
  private func quitarOyentes() {
    oyentes.forEach { $0.quitar() }
    oyentes.removeAll()
  }
  // CRÍTICO: los oyentes se instalan antes de arrancar y el formato se relee después; un micro
  // Bluetooth puede cambiar de frecuencia al entrar en modo llamada.
  func start() throws {
    let input = kAudioDevicePropertyScopeInput
    escuchar(device, kAudioDevicePropertyDeviceIsAlive)
    escuchar(device, kAudioDevicePropertyNominalSampleRate)
    escuchar(device, kAudioDevicePropertyStreams, input)
    escuchar(device, kAudioDevicePropertyStreamConfiguration, input)
    for stream in Devices.lista(device, kAudioDevicePropertyStreams, input) {
      escuchar(stream, kAudioStreamPropertyVirtualFormat)
    }
    escuchar(1, kAudioHardwarePropertyDefaultInputDevice)
    escuchar(1, kAudioHardwarePropertyDevices)
    do {
      try nucleo.arrancar()
      guard Devices.forma(device) == forma else { throw Devices.unavailable }
    } catch {
      quitarOyentes()
      nucleo.parar()
      throw error
    }
  }
  var sana: Bool {
    Devices.get(device, kAudioDevicePropertyDeviceIsAlive, UInt32(0)) != 0
      && Devices.forma(device) == forma
  }
  var primero: Double { nucleo.primero }
  // CRÍTICO: primero se para el IOProc y después se entrega lo que quedaba en el anillo, también el
  // resto menor de un trozo. Nunca se llama desde la cola consumidora.
  func stop() {
    quitarOyentes()
    nucleo.callar()
    nucleo.parar()
    if !nucleo.enEspera { cola.sync { entrega(true) } }
  }
  // ARQUITECTURA: al adoptar una entrada en espera se conserva 0,3 s del anillo C y se deja el
  // umbral justo por encima para que el siguiente ciclo real lo vuelque sin haber tocado Swift en reposo.
  func activar(ventana seconds: Double) -> Bool {
    let ultimo = nucleo.ultimo
    let fresh = seconds > 0 && ultimo > 0 && ProcessInfo.processInfo.systemUptime - ultimo < seconds
    let mantener = fresh ? UInt(forma.rate * 0.3) : 0
    let paso = UInt(min(trozo, Self.trozo(forma.rate, 0.02)))
    cola.sync {
      entregado = false
      nucleo.activarConVentana(mantener, umbral: paso)
    }
    return fresh
  }
  // ARQUITECTURA: tras vaciar, el siguiente trozo sale en cuanto hay 20 ms; así una toma que adopta
  // la espera tiene su primer bloque al momento.
  func vaciar() {
    cola.sync {
      entrega(true)
      entregado = false
      nucleo.umbral = UInt(min(trozo, Self.trozo(forma.rate, 0.02)))
    }
  }
  private func entrega(_ final: Bool) {
    guard !nucleo.enEspera else { return }
    let total = forma.total
    let perdidos = nucleo.perdidos
    if perdidos != avisado {
      avisado = perdidos
      report("entrada", Failure("anillo lleno: \(perdidos) marcos"))
      perdida?()
    }
    while true {
      let hay = Int(nucleo.disponibles)
      let minimo = entregado ? trozo : Int(nucleo.umbral)
      let n = min(trozo, hay)
      guard n > 0, final || hay >= minimo, let channels = buffer.floatChannelData else { return }
      let leidos: Int
      if total == 1 {
        leidos = Int(nucleo.leer(channels[0], marcos: UInt(n)))
      } else if let scratch {
        leidos = Int(nucleo.leer(scratch, marcos: UInt(n)))
        for c in 0..<total {
          let target = channels[c]
          for f in 0..<leidos { target[f] = scratch[f * total + c] }
        }
      } else {
        return
      }
      guard leidos > 0 else { return }
      buffer.frameLength = AVAudioFrameCount(leidos)
      if !entregado {
        entregado = true
        nucleo.umbral = UInt(trozo)
      }
      autoreleasepool { bloque(buffer) }
    }
  }
}
// ARQUITECTURA: avisa de micros que aparecen, desaparecen o pasan a ser el del sistema aunque no
// haya ninguna captura abierta.
final class Vigia: @unchecked Sendable {
  private static let eventos = DispatchQueue(label: "Gorrion.vigia", qos: .utility)
  private var oyentes = [GorrionOyente]()
  init(
    _ selectors: [AudioObjectPropertySelector] = [
      kAudioHardwarePropertyDevices, kAudioHardwarePropertyDefaultInputDevice,
    ], _ cambio: @escaping @Sendable () -> Void
  ) {
    for selector in selectors {
      if let oyente = GorrionOyente(
        objeto: 1, selector: selector, ambito: kAudioObjectPropertyScopeGlobal,
        cola: Self.eventos, accion: cambio)
      {
        oyentes.append(oyente)
      }
    }
  }
  deinit {
    oyentes.forEach { $0.quitar() }
    oyentes.removeAll()
  }
}
