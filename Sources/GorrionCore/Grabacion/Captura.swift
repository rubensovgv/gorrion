import AVFoundation
import Accelerate
import CoreAudio
import FluidAudio
import Synchronization

private final class Cell: Sendable { let value = Atomic<Float>(0) }
final class Meter: AudioMeter {
  private let cells = (0..<256).map { _ in Cell() }
  private let index = Atomic<Int>(0)
  let nonzero = Atomic<Double>(0)
  let signal = Atomic<Bool>(false)
  func push(_ level: Float) {
    let i = index.load(ordering: .relaxed)
    cells[i % 256].value.store(min(1, sqrt(level * 6)), ordering: .relaxed)
    if level > 0 { nonzero.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing) }
    if level > 0.0001 { signal.store(true, ordering: .relaxed) }
    index.store(i + 1, ordering: .releasing)
  }
  func reset() {
    nonzero.store(0, ordering: .releasing)
    signal.store(false, ordering: .relaxed)
    index.store(0, ordering: .releasing)
  }
  var level: Float { levels(count: 1).first ?? 0 }
  func levels(count: Int) -> [Float] {
    let end = index.load(ordering: .acquiring)
    return (0..<max(0, count)).map {
      let n = end - count + $0
      return n < 0 || n < end - 256 ? 0 : cells[n % 256].value.load(ordering: .relaxed)
    }
  }
}
enum Devices {
  static func get<T>(
    _ id: AudioObjectID, _ selector: AudioObjectPropertySelector, _ initial: T,
    scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal
  ) -> T {
    var addr = AudioObjectPropertyAddress(mSelector: selector, mScope: scope, mElement: 0)
    var size = UInt32(MemoryLayout<T>.size)
    var result = initial
    let status = withUnsafeMutablePointer(to: &result) {
      AudioObjectGetPropertyData(id, &addr, 0, nil, &size, $0)
    }
    return status == noErr ? result : initial
  }
  static let unavailable = Failure(t("Micrófono no disponible", "Microphone unavailable"))
  static func failure(_ error: Error) -> Error {
    if error is Failure || error is CancellationError { return error }
    report("audio", error)
    return Failure(t("Micrófono no disponible", "Microphone unavailable"))
  }
  static func id(_ device: String?) -> AudioDeviceID? {
    device.flatMap { d in ids.first { uid($0) == d || String($0) == d } }
  }
  static func uid(_ id: AudioDeviceID) -> String? {
    get(id, kAudioDevicePropertyDeviceUID, Optional<Unmanaged<CFString>>.none)?.takeRetainedValue()
      as String?
  }
  static var inputs: [AudioDevice] {
    ids.compactMap { id in
      guard let uid = uid(id),
        let name = get(id, kAudioObjectPropertyName, Optional<Unmanaged<CFString>>.none)?
          .takeRetainedValue()
      else { return nil }
      return AudioDevice(id: uid, name: name as String)
    }
  }
  static var ids: [AudioDeviceID] {
    var a = AudioObjectPropertyAddress(
      mSelector: kAudioHardwarePropertyDevices, mScope: kAudioObjectPropertyScopeGlobal, mElement: 0
    )
    var size: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(1, &a, 0, nil, &size) == noErr else { return [] }
    var ids = [AudioDeviceID](repeating: 0, count: Int(size) / 4)
    guard AudioObjectGetPropertyData(1, &a, 0, nil, &size, &ids) == noErr else { return [] }
    a.mSelector = kAudioDevicePropertyStreams
    a.mScope = kAudioDevicePropertyScopeInput
    return ids.prefix(Int(size) / 4).filter {
      AudioObjectGetPropertyDataSize($0, &a, 0, nil, &size) == noErr && size > 0
    }
  }
}
final class RecorderSink: Sendable {
  struct State {
    var pending = Data()
    var written: UInt64 = 0
    var failures = 0
  }
  let state = Mutex(State())
  let writeRaw: @Sendable (UnsafeRawBufferPointer, UInt64) throws -> Void
  init(write: @escaping @Sendable (Data, UInt64) throws -> Void) {
    self.writeRaw = { raw, offset in try write(Data(raw), offset) }
  }
  private init(raw: @escaping @Sendable (UnsafeRawBufferPointer, UInt64) throws -> Void) {
    self.writeRaw = raw
  }
  static func direct(
    _ write: @escaping @Sendable (UnsafeRawBufferPointer, UInt64) throws -> Void
  ) -> RecorderSink {
    RecorderSink(raw: write)
  }
  func append(_ data: Data) throws {
    try data.withUnsafeBytes { try append($0) }
  }
  func append(_ bytes: UnsafeRawBufferPointer) throws {
    try state.withLock { v in
      if v.pending.isEmpty {
        guard !bytes.isEmpty else { return }
        do {
          try writeRaw(bytes, v.written)
          v.written += UInt64(bytes.count)
          v.failures = 0
        } catch {
          v.pending.append(contentsOf: bytes)
          v.failures += 1
          if v.failures >= 60 { throw error }
          if v.failures == 1 { report("buffer", error) }
        }
        return
      }
      if !bytes.isEmpty { v.pending.append(contentsOf: bytes) }
      do {
        try v.pending.withUnsafeBytes { try writeRaw($0, v.written) }
        v.written += UInt64(v.pending.count)
        v.pending.removeAll(keepingCapacity: v.pending.count <= 262_144)
        v.failures = 0
      } catch {
        v.failures += 1
        if v.failures >= 60 || bytes.isEmpty { throw error }
        if v.failures == 1 { report("buffer", error) }
      }
    }
  }
}
private final class OpenFile: Sendable {
  let handle: Mutex<FileHandle?>
  init(_ file: FileHandle) { handle = Mutex(file) }
  func write(_ raw: UnsafeRawBufferPointer, at offset: UInt64) throws {
    try handle.withLock { f in
      guard let f else { throw NSError(domain: NSPOSIXErrorDomain, code: Int(EBADF)) }
      guard let base = raw.baseAddress, !raw.isEmpty else { return }
      let fd = f.fileDescriptor
      var done = 0
      while done < raw.count {
        let n = Darwin.pwrite(
          fd, base.advanced(by: done), raw.count - done, off_t(offset) + off_t(done))
        if n < 0 {
          if errno == EINTR { continue }
          throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
        }
        if n == 0 { throw NSError(domain: NSPOSIXErrorDomain, code: Int(EIO)) }
        done += n
      }
    }
  }
  func synchronize() throws { try handle.withLock { try $0?.synchronize() } }
  func close() throws {
    try handle.withLock { f in
      defer { f = nil }
      try f?.close()
    }
  }
}
// ARQUITECTURA: con el micro en espera el audio solo vive en este anillo de 0,3 s, en memoria.
final class Feed: Sendable {
  struct State {
    var sink: RecorderSink?
    var ring = [Float]()
    var pending = [Float]()
    var alive = 0.0
    var epoch = 0
  }
  static let keep = 4800
  private let state = Mutex(State())
  var alive: Double { state.withLock { $0.alive } }
  var epoch: Int { state.withLock { $0.epoch } }
  func push(_ x: [Float], epoch: Int) throws -> Bool {
    try x.withUnsafeBufferPointer { try push($0, epoch: epoch) }
  }
  // CRÍTICO: cada conexión tiene su época; un bloque tardío de la anterior no entra ni en el anillo
  // ni en el archivo. El anillo solo llega a disco delante del primer bloque real de la toma.
  func push(_ samples: UnsafeBufferPointer<Float>, epoch: Int) throws -> Bool {
    try state.withLock { s in
      guard epoch == s.epoch else { return false }
      s.alive = ProcessInfo.processInfo.systemUptime
      if let sink = s.sink {
        if !s.pending.isEmpty {
          let before = s.pending
          s.pending = []
          try before.withUnsafeBytes { try sink.append($0) }
        }
        try sink.append(UnsafeRawBufferPointer(samples))
        return true
      }
      s.ring.append(contentsOf: samples)
      if s.ring.count > Self.keep { s.ring.removeFirst(s.ring.count - Self.keep) }
      return false
    }
  }
  func renew() {
    state.withLock { s in
      s.epoch += 1
      s.ring = []
      s.pending = []
      s.alive = 0
    }
  }
  @discardableResult
  func attach(_ sink: RecorderSink, window: Double) -> Bool {
    state.withLock { s in
      let fresh = window > 0 && ProcessInfo.processInfo.systemUptime - s.alive < window
      s.pending = fresh ? s.ring : []
      s.ring = []
      s.sink = sink
      return fresh
    }
  }
}
// ARQUITECTURA: conversor persistente sin reset() por trozo y con un único buffer de salida
// preasignado; evita cientos de asignaciones y discontinuidades de filtro en captura continua.
private final class StreamResampler: @unchecked Sendable {
  private let target = AVAudioFormat(
    commonFormat: .pcmFormatFloat32, sampleRate: 16000, channels: 1, interleaved: false)!
  private var inputFormat: AVAudioFormat?
  private var converter: AVAudioConverter?
  private var output: AVAudioPCMBuffer?
  private let fallback = AudioConverter(sampleRate: 16000)

  func convert(_ buffer: AVAudioPCMBuffer, _ body: (UnsafeBufferPointer<Float>) throws -> Void)
    throws
  {
    let frames = Int(buffer.frameLength)
    guard frames > 0 else { return }
    let src = buffer.format
    if src.sampleRate == 16000, src.channelCount == 1, !src.isInterleaved,
      src.commonFormat == .pcmFormatFloat32, let ptr = buffer.floatChannelData?[0]
    {
      try body(UnsafeBufferPointer(start: ptr, count: frames))
      return
    }
    if src.channelCount <= 2, !src.isInterleaved, src.commonFormat == .pcmFormatFloat32 {
      if inputFormat != src || converter == nil {
        converter = AVAudioConverter(from: src, to: target)
        converter?.sampleRateConverterQuality = AVAudioQuality.high.rawValue
        inputFormat = src
      }
      if let conv = converter {
        let ratio = 16000.0 / src.sampleRate
        let needed = max(256, Int(ceil(Double(frames) * ratio)) + 64)
        if output == nil || Int(output!.frameCapacity) < needed {
          output = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: AVAudioFrameCount(needed))
        }
        if let out = output {
          out.frameLength = out.frameCapacity
          var supplied = false
          var convError: NSError?
          let status = conv.convert(to: out, error: &convError) { _, outStatus in
            if supplied {
              outStatus.pointee = .noDataNow
              return nil
            }
            supplied = true
            outStatus.pointee = .haveData
            return buffer
          }
          if convError == nil, status != .error, out.frameLength > 0,
            let ptr = out.floatChannelData?[0]
          {
            try body(UnsafeBufferPointer(start: ptr, count: Int(out.frameLength)))
            return
          }
        }
      }
    }
    let samples = try fallback.resampleBuffer(buffer)
    try samples.withUnsafeBufferPointer(body)
  }
}

actor Capture {
  nonisolated let meter: Meter
  nonisolated let opened = Atomic<Double>(0)
  nonisolated let wireless = Atomic<Bool>(false)
  nonisolated let heartbeat = Atomic<Double>(0)
  nonisolated let stopped = Atomic<Bool>(false)
  nonisolated let closed = Atomic<Bool>(false)
  nonisolated let gaps = Atomic<Int>(0)
  nonisolated let unsettled = Atomic<Bool>(false)
  nonisolated let unsaved = Atomic<Bool>(false)
  var fault: (@Sendable () -> Bool)?
  var rescueTries = 60
  private enum Unfit: Error { case standby }
  private let substitute: (@Sendable (String?, RecorderSink) throws -> Void)?
  init(
    meter: Meter = Meter(), fondo: Fondo? = nil, substitute: (@Sendable (String?, RecorderSink) throws -> Void)? = nil
  ) {
    self.meter = meter
    self.fondo = fondo
    self.substitute = substitute
  }
  private var sink: RecorderSink?
  private var reconnecting = false
  private var failure: (@MainActor @Sendable (Error) -> Void)?

  var entrada: (any Fuente)?
  private let fondo: Fondo?
  private let session = UUID()
  private var handle: OpenFile?
  private var resampler = StreamResampler()
  var bluetooth = false
  private var wanted: String?
  private var revision = 0
  private var connection = 0
  private let feed = Feed()
  private struct Standby { let device: String? }
  private var standby: Standby?
  private var delayedDetach: Task<Void, Never>?
  private var exhausted = false
  private var opening = false
  private var connected = false
  private var sealed = false
  var bluetoothDelay: Duration = .milliseconds(350)

  nonisolated var real: Bool { substitute == nil }
  // ARQUITECTURA: en espera el micro queda abierto y su audio solo pasa por el anillo. Sin espera no
  // se toca ningún dispositivo hasta que empieza la toma: abrirlo cuesta unas decenas de milisegundos.
  func prepare(_ device: String?, hot: Bool = false) {
    guard substitute == nil, sink == nil, entrada == nil, !reconnecting,
      !stopped.load(ordering: .relaxed), hot
    else { return }
    wanted = device
    do {
      try connect(device, waiting: true)
      standby = Standby(device: device)
    } catch { detach() }
  }
  // ARQUITECTURA: dice si la captura en reposo ya es la que toca para este micro y este modo; si
  // lo es, un cambio en la lista de dispositivos no la rehace.
  func fits(_ device: String?, hot: Bool) -> Bool {
    guard substitute == nil, sink == nil, !reconnecting, !stopped.load(ordering: .relaxed) else {
      return true
    }
    let id = Devices.resolve(device)
    guard hot, let id, Devices.standby(id) else { return entrada == nil }
    return standby != nil && entrada?.device == id && entrada?.sana == true
  }
  func start(
    _ url: URL, _ settings: AppSettings, failure: @escaping @MainActor @Sendable (Error) -> Void
  ) async throws {
    guard !stopped.load(ordering: .relaxed) else { throw CancellationError() }
    self.failure = failure
    // CRÍTICO: el micro pedido se fija antes de la primera espera; si cambia mientras tanto, manda
    // el último.
    wanted = settings.microphoneID
    let ready = fondo?.start(session, settings.backgroundAudio, settings.microphoneID)
    var created = false
    do {
      try Self.checkSpace(url.deletingLastPathComponent())
      meter.reset()
      try Data().write(to: url, options: .withoutOverwriting)
      created = true
      let file = OpenFile(try FileHandle(forWritingTo: url))
      handle = file
      let fault = fault
      sink = RecorderSink.direct { raw, offset in
        if fault?() == true { throw NSError(domain: NSPOSIXErrorDomain, code: Int(EIO)) }
        try file.write(raw, at: offset)
      }
      let sink = sink
      if let ready { for await _ in ready {} }
      try Task.checkCancellation()
      guard !stopped.load(ordering: .relaxed) else { throw CancellationError() }
      let device = wanted
      let waiting = standby
      standby = nil
      opening = true
      defer { opening = false }
      var live = false
      // ARQUITECTURA: la espera vale si sigue abierta, sana y sobre el micro que toca ahora; que
      // el micro por defecto del sistema haya cambiado no importa cuando hay uno elegido.
      if let sink, let waiting, let entrada, connected, !reconnecting, waiting.device == device,
        entrada.device == Devices.resolve(device), entrada.sana
      {
        // CRÍTICO: la toma solo se da por abierta cuando llega un bloque nuevo; si no llega, se abre
        // desde cero y el anillo no llega a escribirse.
        feed.attach(sink, window: 0)
        let fresh = entrada.activar(ventana: 0.35)
        for _ in 0..<(fresh ? 60 : 140) where heartbeat.load(ordering: .acquiring) == 0 {
          try await Task.sleep(for: .milliseconds(5))
          guard !stopped.load(ordering: .relaxed) else { throw CancellationError() }
        }
        live = heartbeat.load(ordering: .acquiring) > 0
        if live {
          opened.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
          mark("en espera")
        }
      } else if let sink {
        detach()
        feed.attach(sink, window: 0)
      }
      if !live {
        try await reconnect(wanted, opening: true)
        mark("conectado")
      }
      try Task.checkCancellation()
      guard !stopped.load(ordering: .relaxed) else { throw CancellationError() }
    } catch {
      fondo?.end(session)
      if let file = handle {
        handle = nil
        try? file.close()
        if created, (try? Audio.size(url)) == 0 { try? FileManager.default.removeItem(at: url) }
      }
      throw error
    }
  }
  static func checkSpace(_ url: URL) throws {
    if let bytes = try url.resourceValues(forKeys: [.volumeAvailableCapacityKey])
      .volumeAvailableCapacity, bytes < 16 * 1024 * 1024
    {
      throw Failure(t("Queda poco espacio", "Low disk space"))
    }
  }
  // CRÍTICO: sin audio de la toma se desiste tras 8 intentos; con audio ya grabado se insiste sin límite.
  func reconnect(_ device: String?, opening first: Bool = false) async throws {
    wanted = device
    revision += 1
    guard !stopped.load(ordering: .relaxed) else { return }
    if reconnecting {
      guard first else { return }
      while reconnecting { try await Task.sleep(for: .milliseconds(20)) }
      if stopped.load(ordering: .relaxed) || connected { return }
      if exhausted { throw Devices.unavailable }
    }
    reconnecting = true
    exhausted = false
    defer { reconnecting = false }
    var seen = revision
    var i = 0
    var attempts = 0
    var quick = true
    var last: Error = Devices.unavailable
    while !Task.isCancelled {
      if stopped.load(ordering: .relaxed) { return }
      if seen != revision {
        seen = revision
        i = 0
        quick = true
      }
      detach()
      let target = i < 2 ? wanted : nil
      do {
        // ARQUITECTURA: en espera no se abre un micro Bluetooth; dejaría los auriculares en modo
        // llamada. El micro se resuelve una sola vez por intento y sobre ese se decide.
        do { try connect(target, waiting: standby != nil && !opening) } catch Unfit.standby {
          standby = nil
          return
        }
        if standby != nil {
          standby = Standby(device: wanted)
        } else {
          opened.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
        }
        return
      } catch {
        last = error
        attempts += 1
        let recording = heartbeat.load(ordering: .acquiring) > 0
        if attempts >= 8, !recording {
          detach()
          standby = nil
          exhausted = true
          if first || opening { throw Devices.failure(last) }
          return
        }
        i = (i + 1) % 4
        try await Task.sleep(for: .milliseconds(quick ? 120 : 500))
        quick = false
      }
    }
  }
  func connect(_ device: String?, waiting: Bool = false) throws {
    if let substitute {
      guard let sink else { return }
      try substitute(device, sink)
      return
    }
    guard let id = Devices.resolve(device) else { throw Failure(t("Sin micrófono", "No microphone")) }
    if waiting, !Devices.standby(id) { throw Unfit.standby }
    bluetooth = Devices.wireless(id)
    wireless.store(bluetooth, ordering: .relaxed)
    let meter = meter
    let resampler = resampler
    let feed = feed
    let epoch = feed.epoch
    connection += 1
    let n = connection
    let block: @Sendable (AVAudioPCMBuffer) -> Void = { [weak self] buffer in
      guard let self, !self.closed.load(ordering: .relaxed) else { return }
      let deliver: (UnsafeBufferPointer<Float>) throws -> Void = { samples in
        guard !samples.isEmpty else { return }
        guard try feed.push(samples, epoch: epoch) else { return }
        self.heartbeat.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
        var rms: Float = 0
        if let base = samples.baseAddress {
          vDSP_rmsqv(base, 1, &rms, vDSP_Length(samples.count))
        }
        meter.push(rms)
      }
      do {
        try resampler.convert(buffer, deliver)
      } catch {
        guard let channel = buffer.floatChannelData?[0], buffer.frameLength > 0 else {
          report("convert", error)
          return
        }
        let maxIdx = Int(buffer.frameLength) - 1
        let rate = buffer.format.sampleRate / 16000
        let x = (0..<Int(Double(buffer.frameLength) / rate)).map {
          channel[min(maxIdx, Int(Double($0) * rate))]
        }
        guard !x.isEmpty else { return }
        do { try x.withUnsafeBufferPointer(deliver) } catch {
          Task { await self.awaitFailure(error) }
        }
      }
    }
    let source = try Entrada(
      device: id, espera: waiting, bloque: block,
      perdida: { [weak self] in self?.gaps.add(1, ordering: .relaxed) },
      cambio: { [weak self] in Task { await self?.reconfigured(n) } })
    try source.start()
    entrada = source
    connected = true
  }
  // CRÍTICO: un aviso del sistema solo rehace la conexión si el micro murió, cambió de formato o, en
  // espera, dejó de ser el que toca. Con una toma en marcha y el micro sano no se cambia nada.
  func reconfigured(_ n: Int) async {
    guard n == connection, let entrada, !stopped.load(ordering: .relaxed) else { return }
    if entrada.sana, sink != nil || Devices.resolve(wanted) == entrada.device { return }
    await changed(wanted)
  }
  func changed(_ device: String?) async {
    do { try await reconnect(device) } catch { await failure?(error) }
  }
  // CRÍTICO: parar la entrada entrega antes lo que quedaba en su anillo, con la época todavía
  // vigente. Al cerrar una toma la época no cambia.
  func detach() {
    delayedDetach?.cancel()
    delayedDetach = nil
    entrada?.stop()
    entrada = nil
    if !stopped.load(ordering: .relaxed) { feed.renew() }
    connected = false
  }
  func awaitFailure(_ error: Error) {
    let callback = failure
    Task { @MainActor in callback?(error) }
  }
  // CRÍTICO: primero se entrega la cola de la toma y se cierra su archivo; soltar el micro viene
  // después y puede tardar lo que tarde el sistema sin afectar a lo grabado. Con Bluetooth el micro
  // se suelta un poco más tarde, para que el fin del dictado no coincida con el cambio de modo.
  func stop() {
    stopped.store(true, ordering: .relaxed)
    fondo?.end(session)
    entrada?.vaciar()
    closed.store(true, ordering: .relaxed)
    seal()
    if bluetooth, entrada != nil {
      let delay = bluetoothDelay
      delayedDetach = Task {
        try? await Task.sleep(for: delay)
        guard !Task.isCancelled else { return }
        detach()
      }
    } else {
      detach()
    }
  }
  // CRÍTICO: quien termina la toma marca `unsettled` antes de parar; aquí se desmarca cuando el
  // archivo queda escrito. Si el disco no admite la cola, el archivo sigue abierto y se insiste
  // medio minuto en segundo plano: mientras tanto la toma ni se borra ni se transcribe. Si no se
  // consigue, `unsaved` lo deja dicho.
  private func seal() {
    guard !sealed else { return }
    sealed = true
    guard let handle else {
      sink = nil
      failure = nil
      unsettled.store(false, ordering: .releasing)
      return
    }
    self.handle = nil
    do {
      try sink?.append(Data())
      try handle.synchronize()
      sink = nil
      failure = nil
      unsettled.store(false, ordering: .releasing)
    } catch {
      report("flush", error)
      awaitFailure(error)
      if let sink {
        self.sink = nil
        failure = nil
        unsettled.store(true, ordering: .releasing)
        let tries = rescueTries
        Task.detached { [self] in
          var saved = false
          for _ in 0..<tries where !saved {
            try? await Task.sleep(for: .milliseconds(500))
            do {
              try sink.append(Data())
              try handle.synchronize()
              saved = true
            } catch {}
          }
          do { try handle.close() } catch { report("recording", error) }
          if !saved { unsaved.store(true, ordering: .releasing) }
          unsettled.store(false, ordering: .releasing)
        }
        return
      }
      failure = nil
      unsettled.store(false, ordering: .releasing)
    }
    do { try handle.close() } catch { report("recording", error) }
  }
}
