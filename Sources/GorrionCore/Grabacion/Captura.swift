import AVFoundation
import Accelerate
import CoreAudio
import FluidAudio
import GorrionSeguro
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
  // ARQUITECTURA: el micro que ya es el del sistema no se fija, así el motor conserva su salida.
  @discardableResult
  static func select(_ device: String?, _ node: AVAudioInputNode) throws -> Bool {
    guard let device,
      var id = Devices.ids.first(where: { uid($0) == device || String($0) == device }),
      id != get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0)), let unit = node.audioUnit
    else { return false }
    guard
      AudioUnitSetProperty(
        unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &id, 4) == noErr
    else { throw Failure(t("Micrófono no disponible", "Microphone unavailable")) }
    return true
  }
  // CRÍTICO: tras fijar dispositivo el nodo declara el formato anterior; el real lo da la unidad.
  static func format(_ node: AVAudioInputNode) throws -> AVAudioFormat {
    var real = AudioStreamBasicDescription()
    var size = UInt32(MemoryLayout<AudioStreamBasicDescription>.size)
    var format = node.inputFormat(forBus: 0)
    if let unit = node.audioUnit,
      AudioUnitGetProperty(
        unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 1, &real, &size) == noErr,
      real.mSampleRate > 0, real.mChannelsPerFrame > 0,
      real.mSampleRate != format.sampleRate || real.mChannelsPerFrame != format.channelCount
    {
      let channels = real.mChannelsPerFrame
      if channels <= 2,
        let actual = AVAudioFormat(standardFormatWithSampleRate: real.mSampleRate, channels: channels)
      {
        format = actual
      } else if let layout = AVAudioChannelLayout(
        layoutTag: kAudioChannelLayoutTag_DiscreteInOrder | channels)
      {
        format = AVAudioFormat(
          commonFormat: .pcmFormatFloat32, sampleRate: real.mSampleRate, interleaved: false,
          channelLayout: layout)
      } else {
        throw unavailable
      }
    }
    guard format.sampleRate > 0, format.channelCount > 0 else {
      throw Failure(t("Sin micrófono", "No microphone"))
    }
    return format
  }
  static func id(_ device: String?) -> AudioDeviceID? {
    device.flatMap { d in ids.first { uid($0) == d || String($0) == d } }
  }
  static func bluetooth(_ device: String?) -> Bool {
    let id = id(device) ?? get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0))
    return [kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE].contains(
      get(id, kAudioDevicePropertyTransportType, UInt32(0)))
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
    return ids.filter { AudioObjectGetPropertyDataSize($0, &a, 0, nil, &size) == noErr && size > 0 }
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
        v.pending.removeAll(keepingCapacity: true)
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
final class Busy: Sendable { let count = Atomic<Int>(0) }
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
  // CRÍTICO: cada conexión tiene su época; un bloque tardío de la anterior no entra ni en el anillo
  // ni en el archivo. El anillo solo llega a disco delante del primer bloque real de la toma.
  func push(_ x: [Float], epoch: Int) throws -> Bool {
    try state.withLock { s in
      guard epoch == s.epoch else { return false }
      s.alive = ProcessInfo.processInfo.systemUptime
      if let sink = s.sink {
        if !s.pending.isEmpty {
          let before = s.pending
          s.pending = []
          try before.withUnsafeBytes { try sink.append($0) }
        }
        try x.withUnsafeBytes { try sink.append($0) }
        return true
      }
      s.ring.append(contentsOf: x)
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
actor Capture {
  nonisolated let meter: Meter
  nonisolated let opened = Atomic<Double>(0)
  nonisolated let wireless = Atomic<Bool>(false)
  nonisolated let heartbeat = Atomic<Double>(0)
  nonisolated let stopped = Atomic<Bool>(false)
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

  private var engine = AVAudioEngine()
  private let fondo: Fondo?
  private let session = UUID()
  private var handle: OpenFile?
  private var converter = AudioConverter(sampleRate: 16000)
  private var observer: NSObjectProtocol?
  var tapping = false
  var attached = false
  var bluetooth = false
  private var warm: (device: String?, system: AudioDeviceID)?
  private var wanted: String?
  private var revision = 0
  private let busy = Busy()
  private let feed = Feed()
  private var standby: (device: String?, system: AudioDeviceID, chosen: AudioDeviceID?)?
  private var delayedDetach: Task<Void, Never>?
  private var exhausted = false
  private var opening = false
  private var connected = false
  var engineID: ObjectIdentifier { ObjectIdentifier(engine) }
  var bluetoothDelay: Duration = .milliseconds(350)

  nonisolated var real: Bool { substitute == nil }
  // ARQUITECTURA: el motor queda montado con el micro elegido; en espera además queda arrancado.
  func prepare(_ device: String?, hot: Bool = false) {
    guard substitute == nil, sink == nil, !tapping, !reconnecting,
      !stopped.load(ordering: .relaxed)
    else { return }
    let system = Devices.get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0))
    // ARQUITECTURA: tocar inputNode con micro Bluetooth puede retener el perfil de llamada.
    if Devices.bluetooth(device) { return }
    if hot {
      do {
        wanted = device
        try connect(device)
        standby = (device, system, Devices.id(device))
        return
      } catch {
        detach()
        engine = AVAudioEngine()
      }
    }
    do {
      try Devices.select(device, try GorrionSeguro.entrada(engine))
      warm = (device, system)
    } catch { warm = nil }
  }
  func start(
    _ url: URL, _ settings: AppSettings, failure: @escaping @MainActor @Sendable (Error) -> Void
  ) async throws {
    self.failure = failure
    let ready = fondo?.start(session, settings.backgroundAudio, settings.microphoneID)
    do {
      try Self.checkSpace(url.deletingLastPathComponent())
      meter.reset()
      try Data().write(to: url, options: .withoutOverwriting)
      let file = OpenFile(try FileHandle(forWritingTo: url))
      handle = file
      sink = RecorderSink.direct { raw, offset in try file.write(raw, at: offset) }
      let sink = sink
      if let ready { for await _ in ready {} }
      try Task.checkCancellation()
      let waiting = standby
      standby = nil
      opening = true
      defer { opening = false }
      var live = false
      if let sink, let waiting, tapping, !reconnecting, engine.isRunning,
        waiting.device == settings.microphoneID,
        waiting.chosen == Devices.id(settings.microphoneID),
        waiting.system == Devices.get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0))
      {
        // CRÍTICO: la toma solo se da por abierta cuando llega un bloque nuevo; si no llega, se abre
        // desde cero y el anillo no llega a escribirse.
        let fresh = feed.attach(sink, window: 0.35)
        wanted = settings.microphoneID
        for _ in 0..<(fresh ? 60 : 140) where heartbeat.load(ordering: .acquiring) == 0 {
          try await Task.sleep(for: .milliseconds(5))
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
        try await reconnect(settings.microphoneID, opening: true)
        mark("conectado")
      }
      try Task.checkCancellation()
    } catch {
      fondo?.end(session)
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
      let system = Devices.get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0))
      let ready = attempts == 0 && warm.map { $0.device == wanted && $0.system == system } == true
      if !ready { engine = AVAudioEngine() }
      warm = nil
      let target = i < 2 ? wanted : nil
      // ARQUITECTURA: en espera no se arranca un micro Bluetooth; dejaría los auriculares en modo llamada.
      if standby != nil, !opening, Devices.bluetooth(target) {
        standby = nil
        return
      }
      do {
        try connect(target)
        if standby != nil {
          standby = (wanted, system, Devices.id(wanted))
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
  func connect(_ device: String?) throws {
    if let substitute {
      guard let sink else { return }
      try substitute(device, sink)
      return
    }
    let node = try GorrionSeguro.entrada(engine)
    try Devices.select(device, node)
    var actual = AudioDeviceID(0)
    var size = UInt32(4)
    if let unit = node.audioUnit,
      AudioUnitGetProperty(
        unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &actual, &size)
        == noErr
    {
      let transport = Devices.get(actual, kAudioDevicePropertyTransportType, UInt32(0))
      bluetooth = [kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE]
        .contains(transport)
      wireless.store(bluetooth, ordering: .relaxed)
    }
    let format = try Devices.format(node)
    let meter = meter
    let converter = converter
    let feed = feed
    let epoch = feed.epoch
    let busy = busy
    let block: @Sendable (AVAudioPCMBuffer, AVAudioTime) -> Void = { [weak self] buffer, _ in
      busy.count.add(1, ordering: .acquiringAndReleasing)
      defer { busy.count.subtract(1, ordering: .acquiringAndReleasing) }
      guard let self, !self.stopped.load(ordering: .relaxed) else { return }
      let x: [Float]
      do { x = try converter.resampleBuffer(buffer) } catch {
        guard let channel = buffer.floatChannelData?[0], buffer.frameLength > 0 else {
          report("convert", error)
          return
        }
        let rate = buffer.format.sampleRate / 16000
        x = (0..<Int(Double(buffer.frameLength) / rate)).map { channel[Int(Double($0) * rate)] }
      }
      guard !x.isEmpty else { return }
      do { guard try feed.push(x, epoch: epoch) else { return } } catch {
        Task { await self.awaitFailure(error) }
        return
      }
      self.heartbeat.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
      meter.push(vDSP.rootMeanSquare(x))
    }
    try GorrionSeguro.tap(node, marcos: 1024, formato: format, bloque: block)
    tapping = true
    attached = true
    try GorrionSeguro.arrancar(engine)
    connected = true
    observer = NotificationCenter.default.addObserver(
      forName: .AVAudioEngineConfigurationChange, object: engine, queue: .main
    ) { [weak self, weak engine] _ in
      Task { await self?.reconfigured(engine) }
    }
  }
  func reconfigured(_ source: AVAudioEngine?) async {
    guard let source, source === engine else { return }
    await changed(wanted)
  }
  func changed(_ device: String?) async {
    do { try await reconnect(device) } catch { await failure?(error) }
  }
  func untap() {
    if substitute == nil, tapping, let node = try? GorrionSeguro.entrada(engine) {
      try? GorrionSeguro.quitarTap(node)
    }
  }
  func detach() {
    delayedDetach?.cancel()
    delayedDetach = nil
    if let observer {
      NotificationCenter.default.removeObserver(observer)
      self.observer = nil
    }
    // CRÍTICO: al cerrar una toma la época no cambia; el bloque en vuelo todavía tiene que escribirse.
    if !stopped.load(ordering: .relaxed) { feed.renew() }
    engine.stop()
    untap()
    connected = false
    if tapping || attached || stopped.load(ordering: .relaxed) {
      tapping = false
      attached = false
      warm = nil
      engine = AVAudioEngine()
    }
  }
  func awaitFailure(_ error: Error) {
    let callback = failure
    Task { @MainActor in callback?(error) }
  }
  func stop() {
    stopped.store(true, ordering: .relaxed)
    fondo?.end(session)
    if bluetooth && tapping {
      untap()
      tapping = false
      let delay = bluetoothDelay
      delayedDetach = Task {
        try? await Task.sleep(for: delay)
        guard !Task.isCancelled else { return }
        detach()
      }
    } else {
      detach()
    }
    // CRÍTICO: un bloque que ya estaba convirtiendo termina de escribirse antes de cerrar el archivo.
    var waited = 0
    while busy.count.load(ordering: .acquiring) > 0, waited < 100 {
      usleep(2000)
      waited += 1
    }
    do {
      try sink?.append(Data())
      try handle?.synchronize()
    } catch {
      report("flush", error)
      awaitFailure(error)
    }
    do { try handle?.close() } catch { report("recording", error) }
    handle = nil
  }
}
