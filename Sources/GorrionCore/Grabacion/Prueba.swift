import AVFoundation
import Accelerate
import CoreAudio
import FluidAudio
import GorrionSeguro
import Synchronization

actor MicrophoneTrial {
  final class Storage: Sendable { let samples = Mutex([Float]()) }
  final class Flag: Sendable { let on = Atomic<Bool>(false) }
  let storage = Storage()
  final class Marks: Sendable {
    let first = Atomic<Double>(0)
    let closing = Atomic<Bool>(false)
  }
  nonisolated let marks = Marks()
  private var entrada: Entrada?
  private var output: AVAudioEngine?
  private var playback: AVAudioEngine?
  private var playbackNode: AVAudioPlayerNode?
  nonisolated(unsafe) private var monitors = [NSObjectProtocol]()
  private var vigia: Vigia?
  private var cut: Flag?
  deinit {
    monitors.forEach { NotificationCenter.default.removeObserver($0) }
  }
  var direct = false
  private var replaying = false
  private var closed = false
  private var restarts = 0
  private var generation = 0
  private var route = 0
  // SEGURIDAD: la escucha en directo solo va a unos auriculares: la toma de cascos o un Bluetooth
  // con micro propio. Un altavoz USB, HDMI o Bluetooth acoplaría con el micro; ahí la prueba se
  // oye al parar.
  static func canMonitor(transport: UInt32, source: UInt32, headset: Bool) -> Bool {
    source == 0x6864_706e
      || (headset
        && (transport == kAudioDeviceTransportTypeBluetooth
          || transport == kAudioDeviceTransportTypeBluetoothLE))
  }
  static func listens() -> Bool {
    let out = Devices.get(1, kAudioHardwarePropertyDefaultOutputDevice, UInt32(0))
    let uid = Devices.uid(out) ?? ""
    return canMonitor(
      transport: Devices.transport(out),
      source: Devices.get(
        out, kAudioDevicePropertyDataSource, UInt32(0), scope: kAudioDevicePropertyScopeOutput),
      headset: uid.hasSuffix(":output") && Devices.id(uid.dropLast(7) + ":input") != nil)
  }
  // ARQUITECTURA: primero se abre el micro y después, aparte, la escucha. Una salida lenta nunca
  // retrasa la medida de una entrada que ya funciona.
  func start(
    _ device: String?, meter: Meter, again: Bool = false,
    ended: @escaping @MainActor @Sendable () -> Void
  ) throws {
    guard !closed else { return }
    if !again { restarts = 0 }
    stopEngine()
    generation += 1
    let n = generation
    guard let id = Devices.resolve(device) else { throw Failure(t("Sin micrófono", "No microphone")) }
    direct = Self.listens()
    let converter = AudioConverter(sampleRate: 16000)
    let store = storage
    let marks = marks
    let cut = Flag()
    self.cut = cut
    do {
      let source = try Entrada(
        device: id, eco: true,
        bloque: { b in
          guard !marks.closing.load(ordering: .relaxed) else { return }
          do {
            let x = try converter.resampleBuffer(b)
            guard !x.isEmpty else { return }
            if marks.first.load(ordering: .relaxed) == 0 {
              marks.first.store(ProcessInfo.processInfo.systemUptime, ordering: .relaxed)
            }
            meter.push(vDSP.rootMeanSquare(x))
            store.samples.withLock { $0.append(contentsOf: x.prefix(max(0, 320000 - $0.count))) }
          } catch {
            guard !cut.on.load(ordering: .relaxed) else { return }
            report("trial", error)
            Task { @MainActor in ended() }
          }
        },
        cambio: { [weak self] in Task { await self?.changed(n, device, meter, ended) } })
      try source.start()
      entrada = source
      // SEGURIDAD: la salida se vigila toda la prueba; si pasa a un altavoz la escucha se corta y,
      // si vuelve a unos auriculares, se reanuda.
      vigia = Vigia([kAudioHardwarePropertyDefaultOutputDevice]) { [weak self] in
        Task { await self?.rerouted(n, nil) }
      }
      if direct { listen(source, n) }
    } catch { throw Devices.failure(error) }
  }
  private func listen(_ source: Entrada, _ n: Int) {
    let rate = source.forma.rate
    guard let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1) else {
      direct = false
      return
    }
    let engine = AVAudioEngine()
    let core = source.nucleo.nucleo
    // CRÍTICO: este bloque corre en el hilo de salida y solo lee del anillo. El motor de salida se
    // para siempre antes de soltar la entrada.
    let node = AVAudioSourceNode(format: format) { _, _, frames, list in
      var read = false
      for b in UnsafeMutableAudioBufferListPointer(list) {
        guard let data = b.mData else { continue }
        if read {
          memset(data, 0, Int(b.mDataByteSize))
        } else {
          GorrionEcoLeer(core, data.assumingMemoryBound(to: Float.self), UInt(frames))
          read = true
        }
      }
      return noErr
    }
    route += 1
    let r = route
    do {
      try GorrionSeguro.adjuntar(node, a: engine)
      try GorrionSeguro.conectar(
        engine, de: node, a: try GorrionSeguro.mezclador(engine), formato: format)
      monitors.append(
        NotificationCenter.default.addObserver(
          forName: .AVAudioEngineConfigurationChange, object: engine, queue: nil
        ) { [weak self] _ in Task { await self?.rerouted(n, r) } })
      source.nucleo.escucharConColchon(UInt(rate * 0.03), tope: UInt(rate * 0.12))
      try GorrionSeguro.arrancar(engine)
      output = engine
    } catch {
      report("trial", error)
      mute()
      direct = false
    }
  }
  private func mute() {
    monitors.forEach { NotificationCenter.default.removeObserver($0) }
    monitors.removeAll()
    entrada?.nucleo.callar()
    output?.stop()
    output = nil
  }
  // SEGURIDAD: si la salida cambia a mitad, la escucha se corta antes de mirar adónde va ahora. Un
  // aviso de una salida que ya no es la vigente se ignora.
  func rerouted(_ n: Int, _ r: Int?) {
    guard n == generation, r == nil || r == route, !closed, !replaying, let entrada else { return }
    mute()
    direct = Self.listens()
    if direct { listen(entrada, n) }
  }
  func changed(
    _ n: Int, _ device: String?, _ meter: Meter, _ ended: @escaping @MainActor @Sendable () -> Void
  ) {
    guard n == generation, let entrada, !closed, !replaying else { return }
    if entrada.sana, Devices.resolve(device) == entrada.device { return }
    restarts += 1
    if restarts <= 3 {
      do {
        try start(device, meter: meter, again: true, ended: ended)
        return
      } catch { report("trial", error) }
    }
    Task { @MainActor in ended() }
  }
  func estado() -> String {
    "salida=\(output?.isRunning == true) cortes=\(entrada?.nucleo.cortes ?? 0) perdidos=\(entrada?.nucleo.perdidos ?? 0) muestras=\(storage.samples.withLock { $0.count })"
  }
  func stopEngine() {
    mute()
    vigia = nil
    cut?.on.store(true, ordering: .relaxed)
    entrada?.stop()
    entrada = nil
    if let playbackNode { _ = try? GorrionSeguro.quitarTap(playbackNode) }
    playbackNode = nil
    playback?.stop()
    playback = nil
  }
  func stop() {
    closed = true
    stopEngine()
  }
  func replay(_ meter: Meter, ended: @escaping @MainActor @Sendable () -> Void) throws -> Bool {
    guard !closed, !direct, !replaying, entrada != nil else { return false }
    stopEngine()
    let x = storage.samples.withLock { $0 }
    guard !x.isEmpty, meter.signal.load(ordering: .relaxed) else { return false }
    replaying = true
    let e = AVAudioEngine()
    let player = AVAudioPlayerNode()
    playback = e
    playbackNode = player
    let buffer = try Audio.buffer(x)
    do {
      try GorrionSeguro.adjuntar(player, a: e)
      try GorrionSeguro.conectar(
        e, de: player, a: try GorrionSeguro.mezclador(e), formato: buffer.format)
      try GorrionSeguro.tap(player, marcos: 512, formato: buffer.format) { @Sendable b, _ in
        if let data = b.floatChannelData?[0] {
          meter.push(
            sqrt(
              UnsafeBufferPointer(start: data, count: Int(b.frameLength)).reduce(0) {
                $0 + $1 * $1
              } / Float(max(1, b.frameLength))))
        }
      }
      try GorrionSeguro.arrancar(e)
    } catch { throw Devices.failure(error) }
    player.scheduleBuffer(buffer, completionCallbackType: .dataPlayedBack) { @Sendable _ in
      Task { @MainActor in ended() }
    }
    try GorrionSeguro.reproducir(player)
    return true
  }
}
extension LiveGorrion {
  public func toggleMicrophoneTest() {
    if testingMicrophone {
      finishTrial()
      return
    }
    guard active == nil, phase != .starting else { return }
    stopPlayback()
    let trial = MicrophoneTrial()
    self.trial = trial
    testingMicrophone = true
    rearm()
    trialMeter.reset()
    trialTask = Task { [self, trial] in
      if microphonePermission != .granted { await requestMicrophone() }
      guard self.trial === trial else { return }
      guard microphonePermission == .granted else {
        stopTrial()
        return
      }
      let pressed = ProcessInfo.processInfo.systemUptime
      let device = settings.microphoneID
      let meter = trialMeter
      // CRÍTICO: abrir va en su propia tarea; los plazos corren aunque el sistema tarde en contestar.
      let starter = Task { [self, trial] in
        do {
          try await trial.start(device, meter: meter) { [weak self, weak trial] in
            if self?.trial === trial { self?.stopTrial() }
          }
        } catch {
          if self.trial === trial {
            stopTrial()
            notice = .failed(entryID: nil, message: message(error))
          }
        }
      }
      defer { starter.cancel() }
      // CRÍTICO: «sin señal» cuenta desde que llega audio, no desde la pulsación, y un micro
      // Bluetooth entrega silencio digital un par de segundos mientras entra en modo llamada. Si
      // después hay señal, el aviso se retira.
      let patience: Double = Devices.standby(device) ? 2 : 5
      var warned = false
      while self.trial === trial, !Task.isCancelled {
        try? await Task.sleep(for: .milliseconds(100))
        guard self.trial === trial, !Task.isCancelled else { return }
        let now = ProcessInfo.processInfo.systemUptime
        let first = trial.marks.first.load(ordering: .relaxed)
        if first == 0, now - pressed > 12 {
          stopTrial()
          notice = .failed(entryID: nil, message: message(Devices.unavailable))
          return
        }
        if meter.signal.load(ordering: .relaxed) {
          if warned, notice == .noMicrophoneSignal { notice = nil }
          warned = false
        } else if !warned, first > 0 ? now - first > patience : now - pressed > patience + 4 {
          notice = .noMicrophoneSignal
          warned = true
        }
        if first > 0, now - first > 20 { break }
      }
      if self.trial === trial, !Task.isCancelled { finishTrial() }
    }
  }
  func restartTrial() {
    guard testingMicrophone else { return }
    stopTrial(rearm: false)
    toggleMicrophoneTest()
  }
  // CRÍTICO: si la prueba no contesta en 3 s se da por terminada y la limpieza sigue en segundo
  // plano; el botón nunca se queda en «Parar».
  func finishTrial() {
    guard let trial else { return }
    trialTask?.cancel()
    let meter = trialMeter
    let replay = Task { [self, trial] () -> Bool in
      do {
        return try await trial.replay(meter) { [weak self, weak trial] in
          if self?.trial === trial { self?.stopTrial() }
        }
      } catch {
        report("trial", error)
        return false
      }
    }
    trialTask = Task { [self, trial] in
      let (stream, answer) = AsyncStream<Bool>.makeStream()
      let waiter = Task {
        answer.yield(await replay.value)
        answer.finish()
      }
      let limit = Task {
        try? await Task.sleep(for: .seconds(3))
        answer.finish()
      }
      var playing = false
      for await value in stream { playing = value }
      waiter.cancel()
      limit.cancel()
      if !playing { replay.cancel() }
      if Task.isCancelled {
        replay.cancel()
        return
      }
      if playing { try? await Task.sleep(for: .seconds(21)) }
      if self.trial === trial, !Task.isCancelled { stopTrial() }
    }
  }
  func stopTrial(rearm: Bool = true) {
    guard let trial else { return }
    trialTask?.cancel()
    self.trial = nil
    testingMicrophone = false
    trial.marks.closing.store(true, ordering: .relaxed)
    if notice == .noMicrophoneSignal { notice = nil }
    Task.detached { await trial.stop() }
    if rearm, active == nil, phase != .starting, capture.real, simulateInput == nil,
      warmInput == nil, microphonePermission == .granted
    {
      let next = Capture(meter: voiceMeter, fondo: fondo)
      let old = capture
      old.stopped.store(true, ordering: .relaxed)
      capture = next
      arm(next, after: Task { await old.stop() })
    }
  }
}
