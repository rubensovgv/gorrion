import AVFoundation
import AppKit
import FluidAudio
import Observation
import ServiceManagement

@MainActor @Observable public final class LiveGorrion: GorrionModel {
  public internal(set) var phase: DictationPhase = .idle
  public internal(set) var notice: Notice? { didSet { noticeID += 1 } }
  public internal(set) var noticeID = 0
  // ARQUITECTURA: la prueba de micrófono tiene su propio medidor; nada de ella llega al del dictado.
  public var meter: any AudioMeter { testingMicrophone ? trialMeter : capture.meter }
  public internal(set) var history = [HistoryEntry]()
  public internal(set) var retranscribing = Set<UUID>()
  public internal(set) var playingEntry: UUID?
  public internal(set) var playbackProgress = 0.0
  public internal(set) var stats = Stats()
  public internal(set) var terms = [DictionaryTerm]()
  public internal(set) var models = [ModelInfo]()
  public var settings: AppSettings {
    willSet { Idioma.usar(newValue.interfaceLanguage) }
    didSet {
      persist {
        try store.set("settings", settings)
        try store.set("automaticLanguage", settings.language == nil)
        if settings.launchAtLogin != oldValue.launchAtLogin {
          if settings.launchAtLogin {
            try SMAppService.mainApp.register()
          } else {
            try SMAppService.mainApp.unregister()
          }
        }
      }
      if oldValue.engine != settings.engine || oldValue.language != settings.language {
        advance?.cancel()
        prefix = nil
      }
      if oldValue.engine != settings.engine, active == nil, current == nil, queue.isEmpty,
        phase != .starting
      {
        let p = pipeline
        Task { await p.local.releaseIfIdle() }
      }
      if oldValue.interfaceLanguage != settings.interfaceLanguage {
        reloadModels()
        for i in history.indices {
          history[i].errorMessage = HistoryError.label(history[i].errorMessage)
        }
      }
      if oldValue.historyLimit != settings.historyLimit { saveHistory() }
      if oldValue.microphoneID != settings.microphoneID { restartTrial() }
      if oldValue.microphoneID != settings.microphoneID
        || oldValue.alwaysReady != settings.alwaysReady
      {
        rearm()
      }
      if oldValue.microphoneID != settings.microphoneID, active != nil {
        let input = capture
        let uid = settings.microphoneID
        Task { await input.changed(uid) }
      }
    }
  }
  public internal(set) var shortcuts = Defaults.shortcuts
  public internal(set) var shortcutProblems = [ShortcutAction: ShortcutProblem]()
  public internal(set) var microphones = [AudioDevice]()
  public internal(set) var microphonePermission: PermissionState = .notDetermined
  public internal(set) var accessibilityPermission: PermissionState = .notDetermined
  public internal(set) var apiKeys: [APIProvider: APIKeyState] = Dictionary(
    uniqueKeysWithValues: APIProvider.allCases.map { ($0, .missing) })
  public var importableHandyTerms: Int {
    handy.filter { word in !terms.contains { $0.term.caseInsensitiveCompare(word) == .orderedSame }
    }.count
  }
  let handy = Words.handy
  let store: Store
  let fondo: Fondo?
  public var outputFactor: Float { fondo?.factor.load(ordering: .relaxed) ?? 1 }
  public func outputRestored() async { await fondo?.restored() }
  @ObservationIgnored var idleDelay = Duration.seconds(
    ProcessInfo.processInfo.physicalMemory > 9 << 30 ? 1200 : 300)
  @ObservationIgnored var idleRelease: Task<Void, Never>?
  func scheduleRelease() {
    idleRelease?.cancel()
    guard active == nil, current == nil, queue.isEmpty, phase != .starting else { return }
    idleRelease = Task { [weak self, idleDelay] in
      do { try await Task.sleep(for: idleDelay, tolerance: idleDelay / 10) } catch { return }
      guard let self, active == nil, current == nil, queue.isEmpty, phase != .starting else { return }
      if !(await pipeline.local.releaseIfIdle()) { scheduleRelease() }
    }
  }

  @ObservationIgnored var simulateInput: (@Sendable (Capture, URL) async throws -> Void)?
  @ObservationIgnored var pipeline: Pipeline
  @ObservationIgnored var pressure: (any DispatchSourceProtocol)?
  // ARQUITECTURA: sin dictado en marcha, la captura en reposo se rehace con el micro y el modo vigentes.
  // Durante la prueba de micrófono no queda en espera, para que lo dicho en ella no llegue a una toma.
  func rearm() {
    guard active == nil, phase != .starting, capture.real, simulateInput == nil, warmInput == nil,
      microphonePermission == .granted
    else { return }
    let old = capture
    let next = Capture(meter: voiceMeter, fondo: fondo)
    old.stopped.store(true, ordering: .relaxed)
    capture = next
    arm(next, after: Task { await old.stop() })
  }
  func arm(_ next: Capture, after closing: Task<Void, Never>) {
    let uid = settings.microphoneID
    let hot = settings.alwaysReady && !testingMicrophone
    let previous = arming
    arming = Task {
      await previous?.value
      await Self.wait(closing, seconds: 5)
      await next.prepare(uid, hot: hot)
    }
  }
  // CRÍTICO: un cierre que el sistema no termina no retiene los rearmes siguientes.
  static func wait(_ task: Task<Void, Never>, seconds: Double) async {
    let (stream, done) = AsyncStream<Void>.makeStream()
    let waiter = Task {
      await task.value
      done.finish()
    }
    let limit = Task {
      try? await Task.sleep(for: .seconds(seconds))
      done.finish()
    }
    for await _ in stream {}
    waiter.cancel()
    limit.cancel()
  }
  @ObservationIgnored var arming: Task<Void, Never>?
  @ObservationIgnored var vigia: Vigia?
  @ObservationIgnored var settling: Task<Void, Never>?
  // ARQUITECTURA: cuando aparece o desaparece un micro, o cambia el del sistema, la lista se pone
  // al día y la captura en reposo se rehace con lo que hay ahora.
  func devicesChanged() {
    settling?.cancel()
    settling = Task {
      try? await Task.sleep(for: .milliseconds(400))
      guard !Task.isCancelled, running else { return }
      microphones = Devices.inputs
      let input = capture
      await arming?.value
      let fits = await input.fits(settings.microphoneID, hot: settings.alwaysReady)
      if !Task.isCancelled, !fits, input === capture, !testingMicrophone { rearm() }
    }
  }
  @ObservationIgnored var preloading: Task<Void, Never>?
  @ObservationIgnored var draining: Capture?
  func preload() {
    guard simulateInput == nil, !settings.engine.isCloud,
      models.contains(where: { $0.id == settings.engine && $0.state == .installed })
    else { return }
    let id = settings.engine
    let p = pipeline
    preloading?.cancel()
    preloading = Task {
      defer { if !Task.isCancelled { scheduleRelease() } }
      do { try await p.local.prepare(id, path: p.catalog.path(id)) } catch {
        report("preload", error)
      }
    }
  }

  public internal(set) var testingMicrophone = false
  public internal(set) var rescue: RescueReason?
  @ObservationIgnored var trial: MicrophoneTrial?
  @ObservationIgnored var trialTask: Task<Void, Never>?
  let voiceMeter = Meter()
  let trialMeter = Meter()
  @ObservationIgnored var reviving = false
  @ObservationIgnored var startLimit: Task<Void, Never>?
  @ObservationIgnored lazy var capture = Capture(meter: voiceMeter, fondo: fondo)
  @ObservationIgnored var activity: NSObjectProtocol?
  @ObservationIgnored var opening: Task<Void, Never>?
  @ObservationIgnored var originID: String?
  @ObservationIgnored var sendCopy: @MainActor (String) -> Int? = Delivery.copy
  @ObservationIgnored var delivery = Delivery()
  @ObservationIgnored var delivering: Task<Void, Never>?
  @ObservationIgnored var pendingDeliveries = [(Job, String, Transcript)]()
  func activityChanged() {
    scheduleRelease()
    if active != nil || current != nil || !queue.isEmpty {
      if activity == nil {
        activity = ProcessInfo.processInfo.beginActivity(
          options: [.userInitiated, .idleSystemSleepDisabled], reason: "Gorrion")
      }
    } else if let activity {
      ProcessInfo.processInfo.endActivity(activity)
      self.activity = nil
    }
  }

  let hotkeys = Hotkeys()
  @ObservationIgnored var totals = Totals() { didSet { stats = totals.stats } }
  @ObservationIgnored var running = false
  @ObservationIgnored var capturing = false
  @ObservationIgnored var downloads = [EngineID: Task<Void, Never>]()
  @ObservationIgnored var startPlayback: @MainActor (AVAudioPlayer) -> Bool = { $0.play() }
  @ObservationIgnored var loadPlayback: @Sendable (URL) async throws -> Data = Audio.playbackData
  @ObservationIgnored var player: AVAudioPlayer?
  @ObservationIgnored var playback: Task<Void, Never>?
  @ObservationIgnored var prefix: PrefixCache?
  @ObservationIgnored var advance: Task<Void, Never>?
  @ObservationIgnored var active: HistoryEntry?
  @ObservationIgnored var pressed: TimeInterval?
  @ObservationIgnored var pendingFinish = false
  @ObservationIgnored var pressStarted = false
  @ObservationIgnored var generation = UUID()
  @ObservationIgnored var watchdog: Task<Void, Never>?
  @ObservationIgnored var queue = [Job]()
  @ObservationIgnored var current: Job?
  @ObservationIgnored var work: Task<Void, Never>?
  @ObservationIgnored var timeout: Task<Void, Never>?
  @ObservationIgnored var wakeObserver: NSObjectProtocol?
  @ObservationIgnored var dayObserver: NSObjectProtocol?
  public init(directory: URL? = nil) throws {
    AppLogger.mirrorsToConsole = false
    AppLogger.minimumLevel = .error
    let root = directory ?? Catalog.standard
    let db = try Store(root)
    store = db
    fondo = directory == nil ? Fondo(root, MacOutput()) : nil
    pipeline = Pipeline(catalog: Catalog(root: root))
    settings = try db.settings()
    Idioma.usar(settings.interfaceLanguage)
    terms = try db.read("terms", [DictionaryTerm]())
    shortcuts = try db.read("shortcuts", Defaults.shortcuts)
    totals = try db.read("totals", Totals())
    stats = totals.stats
    history = try db.records().map {
      $0.entry(FileManager.default.fileExists(atPath: db.audio($0.id).path))
    }
    guard Set(history.map(\.id)).count == history.count, history.allSatisfy({ $0.duration >= 0 }),
      Set(terms.map(\.id)).count == terms.count
    else { throw Store.failure }
    models = pipeline.catalog.models
  }
  @ObservationIgnored var permissions: (() -> PermissionState)?
  @ObservationIgnored var warmInput: (() -> Void)?
  @ObservationIgnored var configureKeys:
    (([ShortcutAction: Shortcut], Bool) -> [ShortcutAction: ShortcutProblem])?
  @ObservationIgnored var readKey: @Sendable (APIProvider) -> String? = { Key.read($0) }
  @ObservationIgnored var makePressure: (DispatchQueue) -> any DispatchSourceProtocol = {
    DispatchSource.makeMemoryPressureSource(eventMask: [.warning, .critical], queue: $0)
  }
  @ObservationIgnored var onPressure: (@Sendable () -> Void)?
  // CRÍTICO: setEventHandler no es @Sendable; creado desde @MainActor, Swift 6 exige la cola principal y aborta al dispararse en .global().
  nonisolated static func observePressure(
    _ source: any DispatchSourceProtocol, action: @escaping @Sendable () -> Void
  ) {
    source.setEventHandler { action() }
    source.resume()
  }
  public func start(preload shouldPreload: Bool = true) {
    guard !running else { return }
    running = true
    let monitor = makePressure(.global())
    let local = pipeline.local
    let onPressure = onPressure
    Self.observePressure(monitor) {
      Task {
        await local.clear()
        Voice.releaseVAD()
        await MainActor.run { Delivery.clearKept(.general) }
        onPressure?()
      }
    }
    pressure = monitor
    if shouldPreload, settings.engine == .parakeetV3 { preload() }
    recover()
    if let permissions { microphonePermission = permissions() } else { refreshPermissions() }

    hotkeys.fire = { [weak self] in self?.key($0, $1, time: $2) }
    register()
    wakeObserver = NSWorkspace.shared.notificationCenter.addObserver(
      forName: NSWorkspace.didWakeNotification, object: nil, queue: .main
    ) { [weak self] _ in
      Task { @MainActor in
        self?.register()
        self?.rearm()
      }
    }
    if microphonePermission == .granted {
      if let warmInput { warmInput() } else { arm(capture, after: Task {}) }
    }
    if fondo != nil {
      vigia = Vigia { [weak self] in Task { @MainActor in self?.devicesChanged() } }
    }
    dayObserver = NotificationCenter.default.addObserver(
      forName: .NSCalendarDayChanged, object: nil, queue: .main
    ) { [weak self] _ in Task { @MainActor in self?.refreshDay() } }
  }
  public func loadAPIKeys() {
    let readKey = readKey
    for provider in APIProvider.allCases where apiKeys[provider] == .missing {
      Task {
        if let key = await Task.detached(operation: { readKey(provider) }).value,
          apiKeys[provider] == .missing
        {
          apiKeys[provider] = .checking
          let state = await provider.client.check(key)
          if apiKeys[provider] == .checking { apiKeys[provider] = state }
        }
      }
    }
  }
  func refreshDay() {
    stats = totals.stats
    saveHistory()
  }
  public func shutdown() {
    stopTrial(rearm: false)
    vigia = nil
    settling?.cancel()
    advance?.cancel()
    pressure?.cancel()
    pressure = nil
    preloading?.cancel()
    running = false
    idleRelease?.cancel()
    generation = UUID()
    watchdog?.cancel()
    if let dayObserver {
      NotificationCenter.default.removeObserver(dayObserver)
      self.dayObserver = nil
    }
    if let wakeObserver {
      NSWorkspace.shared.notificationCenter.removeObserver(wakeObserver)
      self.wakeObserver = nil
    }
    hotkeys.stop()
    draining = nil
    Delivery.clearKept(.general)
    capture.stopped.store(true, ordering: .relaxed)
    opening?.cancel()
    let input = capture
    // CRÍTICO: fuera del hilo principal, que shutdown() bloquea; si no, el micro no se suelta.
    Task.detached(priority: .userInitiated) { await input.stop() }
    fondo?.shutdown()
    if let activity {
      ProcessInfo.processInfo.endActivity(activity)
      self.activity = nil
    }
    stopPlayback()
    delivering?.cancel()
    delivering = nil
    pendingDeliveries.removeAll()
    work?.cancel()
    timeout?.cancel()
    for task in downloads.values { task.cancel() }
    let done = DispatchSemaphore(value: 0)
    let local = pipeline.local
    Task.detached(priority: .userInitiated) {
      await local.clear()
      Voice.releaseVAD()
      done.signal()
    }
    if done.wait(timeout: .now() + 4) == .timedOut { report("shutdown", Store.failure) }
  }
  func persist(_ block: () throws -> Void) {
    do { try block() } catch {
      report("store", error)
      notice = .failed(entryID: nil, message: message(error))
    }
  }
  public func dismissNotice() { notice = nil }
  public func refreshPermissions() {
    switch AVCaptureDevice.authorizationStatus(for: .audio) {
    case .authorized: microphonePermission = .granted
    case .notDetermined: microphonePermission = .notDetermined
    default: microphonePermission = .denied
    }
    accessibilityPermission = AXIsProcessTrusted() ? .granted : .denied
    microphones = Devices.inputs
    if let old = settings.microphoneID, let n = UInt32(old), let uid = Devices.uid(n) {
      settings.microphoneID = uid
    }
  }
  public func requestMicrophone() async {
    if AVCaptureDevice.authorizationStatus(for: .audio) == .denied {
      openPrivacy("Microphone")
    } else {
      _ = await AVCaptureDevice.requestAccess(for: .audio)
    }
    refreshPermissions()
  }
  func openPrivacy(_ pane: String) {
    NSWorkspace.shared.open(
      URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_" + pane)!)
  }
  public func requestAccessibility() {
    _ = AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary)
    openPrivacy("Accessibility")
    refreshPermissions()
  }
  public func setAPIKey(_ key: String, for provider: APIProvider) async {
    let value = key.trimmingCharacters(in: .whitespacesAndNewlines)
    apiKeys[provider] = .checking
    let state = await provider.client.check(value)
    apiKeys[provider] = state
    if state == .valid || state == .unverified {
      do { try Key.save(value, for: provider) } catch {
        apiKeys[provider] = .unverified
        notice = .failed(entryID: nil, message: message(error))
      }
    }
  }
  public func removeAPIKey(for provider: APIProvider) {
    persist {
      try Key.save(nil, for: provider)
      apiKeys[provider] = .missing
    }
  }
}
