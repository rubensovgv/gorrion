import AVFoundation
import CoreAudio
import FluidAudio
import GorrionSeguro
import Synchronization

actor MicrophoneTrial {
  final class Storage: Sendable { let samples = Mutex([Float]()) }
  let storage = Storage()
  private var engine: AVAudioEngine?
  private var output: AVAudioEngine?
  private var monitors = [NSObjectProtocol]()
  private var direct = false
  private var replaying = false
  private var closed = false
  private var restarts = 0
  static func canMonitor(transport: UInt32, source: UInt32) -> Bool {
    source == 0x6864_706e
      || (transport != 0 && transport != kAudioDeviceTransportTypeBuiltIn
        && transport != kAudioDeviceTransportTypeUnknown)
  }
  static func copy(_ buffer: AVAudioPCMBuffer) -> AVAudioPCMBuffer? {
    guard let copy = AVAudioPCMBuffer(pcmFormat: buffer.format, frameCapacity: buffer.frameLength)
    else { return nil }
    copy.frameLength = buffer.frameLength
    let from = UnsafeMutableAudioBufferListPointer(
      UnsafeMutablePointer(mutating: buffer.audioBufferList))
    let to = UnsafeMutableAudioBufferListPointer(copy.mutableAudioBufferList)
    for (a, b) in zip(from, to) {
      if let source = a.mData, let target = b.mData {
        memcpy(target, source, Int(min(a.mDataByteSize, b.mDataByteSize)))
      }
    }
    return copy
  }
  func start(
    _ device: String?, meter: Meter, again: Bool = false,
    ended: @escaping @MainActor @Sendable () -> Void
  ) throws {
    guard !closed else { return }
    if !again { restarts = 0 }
    stopEngine()
    let e = AVAudioEngine()
    let out = Devices.get(1, kAudioHardwarePropertyDefaultOutputDevice, UInt32(0))
    direct = Self.canMonitor(
      transport: Devices.get(out, kAudioDevicePropertyTransportType, UInt32(0)),
      source: Devices.get(
        out, kAudioDevicePropertyDataSource, UInt32(0), scope: kAudioDevicePropertyScopeOutput))
    let converter = AudioConverter(sampleRate: 16000)
    let store = storage
    let listen = direct
    engine = e
    do {
      let input = try GorrionSeguro.entrada(e)
      let chosen = try Devices.select(device, input)
      let format = try Devices.format(input)
      // ARQUITECTURA: entrada y salida comparten unidad; con un micro elegido la escucha va por otro motor.
      var player: AVAudioPlayerNode?
      if direct, !chosen {
        try GorrionSeguro.conectar(e, de: input, a: try GorrionSeguro.mezclador(e), formato: format)
      } else if direct {
        let o = AVAudioEngine()
        let p = AVAudioPlayerNode()
        try GorrionSeguro.adjuntar(p, a: o)
        try GorrionSeguro.conectar(o, de: p, a: try GorrionSeguro.mezclador(o), formato: format)
        output = o
        player = p
      }
      // CRÍTICO: fijar el micro puede avisar de un cambio que detiene el motor recién arrancado.
      for source in [e, output].compactMap({ $0 }) {
        monitors.append(
          NotificationCenter.default.addObserver(
            forName: .AVAudioEngineConfigurationChange, object: source, queue: nil
          ) { [weak self, weak e] _ in
            Task { await self?.changed(e, device, meter, ended) }
          })
      }
      if let output, let player {
        try GorrionSeguro.arrancar(output)
        try GorrionSeguro.reproducir(player)
      }
      let live = player
      try GorrionSeguro.tap(input, marcos: 512, formato: format) { @Sendable b, _ in
        if let live, let copy = Self.copy(b) { try? GorrionSeguro.programar(copy, en: live) }
        do {
          let x = try converter.resampleBuffer(b)
          meter.push(sqrt(x.reduce(0) { $0 + $1 * $1 } / Float(max(1, x.count))))
          if !listen {
            store.samples.withLock { $0.append(contentsOf: x.prefix(max(0, 320000 - $0.count))) }
          }
        } catch {
          report("trial", error)
          Task { @MainActor in ended() }
        }
      }
      try GorrionSeguro.arrancar(e)
    } catch { throw Devices.failure(error) }
  }
  func changed(
    _ e: AVAudioEngine?, _ device: String?, _ meter: Meter,
    _ ended: @escaping @MainActor @Sendable () -> Void
  ) {
    guard let e, engine === e, !closed, !replaying else { return }
    restarts += 1
    if restarts <= 2 {
      do {
        try start(device, meter: meter, again: true, ended: ended)
        return
      } catch { report("trial", error) }
    }
    Task { @MainActor in ended() }
  }
  func stopEngine() {
    monitors.forEach { NotificationCenter.default.removeObserver($0) }
    monitors.removeAll()
    output?.stop()
    engine?.stop()
    if !replaying, let engine, let node = try? GorrionSeguro.entrada(engine) {
      try? GorrionSeguro.quitarTap(node)
    }
    output = nil
    engine = nil
  }
  func stop() {
    closed = true
    stopEngine()
  }
  func replay(_ meter: Meter, ended: @escaping @MainActor @Sendable () -> Void) throws -> Bool {
    guard !closed, !direct, !replaying, engine != nil else { return false }
    stopEngine()
    let x = storage.samples.withLock { $0 }
    guard !x.isEmpty, meter.signal.load(ordering: .relaxed) else { return false }
    replaying = true
    let e = AVAudioEngine()
    let player = AVAudioPlayerNode()
    engine = e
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
    capture.meter.reset()
    trialTask = Task { [self, trial] in
      if microphonePermission != .granted { await requestMicrophone() }
      guard self.trial === trial else { return }
      guard microphonePermission == .granted else {
        stopTrial()
        return
      }
      await arming?.value
      guard self.trial === trial else { return }
      connectTrial()
      try? await Task.sleep(for: .seconds(2))
      guard self.trial === trial, !Task.isCancelled else { return }
      if !capture.meter.signal.load(ordering: .relaxed) { notice = .noMicrophoneSignal }
      try? await Task.sleep(for: .seconds(18))
      if self.trial === trial, !Task.isCancelled { finishTrial() }
    }
  }
  func connectTrial() {
    guard let trial else { return }
    Task { [self, trial] in
      do {
        try await trial.start(settings.microphoneID, meter: capture.meter) {
          [weak self, weak trial] in if self?.trial === trial { self?.stopTrial() }
        }
      } catch {
        if self.trial === trial {
          stopTrial()
          notice = .failed(entryID: nil, message: message(error))
        }
      }
    }
  }
  func finishTrial() {
    guard let trial else { return }
    trialTask?.cancel()
    trialTask = Task { [self, trial] in
      do {
        let playing = try await trial.replay(capture.meter) { [weak self, weak trial] in
          if self?.trial === trial { self?.stopTrial() }
        }
        if playing { try await Task.sleep(for: .seconds(21)) }
      } catch is CancellationError { return } catch { report("trial", error) }
      if self.trial === trial { stopTrial() }
    }
  }
  func stopTrial(rearm: Bool = true) {
    guard let trial else { return }
    trialTask?.cancel()
    self.trial = nil
    testingMicrophone = false
    let closing = Task.detached { await trial.stop() }
    if rearm, active == nil, phase != .starting, capture.real, simulateInput == nil,
      warmInput == nil, microphonePermission == .granted
    {
      let next = Capture(meter: voiceMeter, fondo: fondo)
      let old = capture
      old.stopped.store(true, ordering: .relaxed)
      capture = next
      arm(next, after: Task {
        await closing.value
        await old.stop()
      })
    }
  }
}
