import AVFoundation
import CoreAudio
import FluidAudio
import Synchronization

actor MicrophoneTrial {
  final class Storage: Sendable { let samples = Mutex([Float]()) }
  let storage = Storage()
  private var engine: AVAudioEngine?
  private var monitor: NSObjectProtocol?
  private var direct = false
  private var replaying = false
  private var closed = false
  static func canMonitor(transport: UInt32, source: UInt32) -> Bool {
    source == 0x6864_706e
      || (transport != 0 && transport != kAudioDeviceTransportTypeBuiltIn
        && transport != kAudioDeviceTransportTypeUnknown)
  }
  func start(_ device: String?, meter: Meter, ended: @escaping @MainActor @Sendable () -> Void)
    throws
  {
    guard !closed else { return }
    stopEngine()
    let e = AVAudioEngine()
    let input = e.inputNode
    try Devices.select(device, input)
    let format = input.outputFormat(forBus: 0)
    guard format.sampleRate > 0, format.channelCount > 0 else {
      throw Failure(t("Sin micrófono", "No microphone"))
    }
    let out = Devices.get(1, kAudioHardwarePropertyDefaultOutputDevice, UInt32(0))
    direct = Self.canMonitor(
      transport: Devices.get(out, kAudioDevicePropertyTransportType, UInt32(0)),
      source: Devices.get(
        out, kAudioDevicePropertyDataSource, UInt32(0), scope: kAudioDevicePropertyScopeOutput))
    if direct { e.connect(input, to: e.mainMixerNode, format: format) }
    let converter = AudioConverter(sampleRate: 16000)
    let store = storage
    let listen = direct
    input.installTap(onBus: 0, bufferSize: 512, format: format) { @Sendable b, _ in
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
    engine = e
    monitor = NotificationCenter.default.addObserver(
      forName: .AVAudioEngineConfigurationChange, object: e, queue: nil
    ) { _ in Task { @MainActor in ended() } }
    try e.start()
  }
  func stopEngine() {
    if let monitor {
      NotificationCenter.default.removeObserver(monitor)
      self.monitor = nil
    }
    engine?.stop()
    if !replaying { engine?.inputNode.removeTap(onBus: 0) }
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
    e.attach(player)
    e.connect(player, to: e.mainMixerNode, format: buffer.format)
    player.installTap(onBus: 0, bufferSize: 512, format: buffer.format) { @Sendable b, _ in
      if let data = b.floatChannelData?[0] {
        meter.push(
          sqrt(
            UnsafeBufferPointer(start: data, count: Int(b.frameLength)).reduce(0) { $0 + $1 * $1 }
              / Float(max(1, b.frameLength))))
      }
    }
    try e.start()
    player.scheduleBuffer(buffer, completionCallbackType: .dataPlayedBack) { @Sendable _ in
      Task { @MainActor in ended() }
    }
    player.play()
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
    capture.meter.reset()
    trialTask = Task { [self, trial] in
      if microphonePermission != .granted { await requestMicrophone() }
      guard self.trial === trial else { return }
      guard microphonePermission == .granted else {
        stopTrial()
        return
      }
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
  func stopTrial() {
    guard let trial else { return }
    trialTask?.cancel()
    self.trial = nil
    testingMicrophone = false
    Task { await trial.stop() }
  }
}
