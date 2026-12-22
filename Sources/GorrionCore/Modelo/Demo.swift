import Foundation
import Observation

struct Defaults {
  static let shortcuts: [ShortcutAction: Shortcut] = [
    .toggle: .init(keyCode: 49, modifiers: 1 << 18), .hold: .init(keyCode: 49, modifiers: 1 << 18),
    .addToDictionary: .init(keyCode: 49, modifiers: 3 << 17),
    .pasteLast: .init(keyCode: 9, modifiers: 3 << 18),
    .cancel: .init(keyCode: 53, modifiers: 1 << 17),
  ]
}
private final class DemoMeter: AudioMeter {
  func sample(_ t: Double) -> Float {
    Float(abs(sin(t * 3) * cos(t * 13) * 0.6 + sin(t * 26) * 0.25) + 0.05)
  }
  var level: Float { sample(Date.timeIntervalSinceReferenceDate) }
  func levels(count: Int) -> [Float] {
    (0..<count).map { sample(Date.timeIntervalSinceReferenceDate - Double(count - $0) * 0.035) }
  }
}
@MainActor @Observable public final class DemoGorrion: GorrionModel {
  public var phase: DictationPhase = .idle
  public var notice: Notice? { didSet { noticeID += 1 } }
  public var noticeID = 0
  public let meter: any AudioMeter = DemoMeter()
  public var history = [HistoryEntry]()
  public var retranscribing = Set<UUID>()
  public var playingEntry: UUID?
  public var playbackProgress = 0.0
  public var stats = Stats()
  public var terms = [DictionaryTerm]()
  public var models = [ModelInfo]()
  public var settings = AppSettings() {
    willSet { Idioma.usar(newValue.interfaceLanguage) }
    didSet {
      if settings.interfaceLanguage != oldValue.interfaceLanguage, !models.isEmpty {
        loadModels(models.map(\.state))
      }
    }
  }
  public var shortcuts = Defaults.shortcuts
  public var shortcutProblems = [ShortcutAction: ShortcutProblem]()
  public var microphones = [
    AudioDevice(id: "1", name: t("Micrófono del MacBook Pro", "MacBook Pro Microphone")),
    AudioDevice(id: "2", name: "AirPods Pro"),
  ]
  public var microphonePermission: PermissionState = .granted
  public var accessibilityPermission: PermissionState = .granted
  public var apiKeys: [APIProvider: APIKeyState] = [
    .groq: .valid, .openAI: .valid, .elevenLabs: .invalid, .deepgram: .unverified,
    .gemini: .missing, .mistral: .missing,
  ]
  public var importableHandyTerms = 12
  public init(language: InterfaceLanguage? = nil) {
    if let language { settings.interfaceLanguage = language }
    Idioma.usar(settings.interfaceLanguage)
    let texts = [
      t("Mañana revisamos las fotos del catálogo antes de subirlas.", "Let's go over the catalogue photos tomorrow before we upload them."),
      t("Pásame el enlace de la presentación cuando puedas.", "Send me the link to the deck when you can."),
      t("La portada necesita un poco más de aire.", "The cover needs a little more breathing room."),
      t("He dejado los bocetos en la carpeta compartida.", "I left the sketches in the shared folder."),
      t("¿Puedes confirmar la reunión del jueves?", "Can you confirm Thursday's meeting?"),
      t("Me gusta más la versión con el fondo claro.", "I prefer the version with the light background."),
      t("Hay que revisar el formulario de contacto.", "We need to check the contact form."),
      t("Guarda una copia antes de cambiar el titular.", "Save a copy before you change the headline."),
      t("La prueba termina el viernes a las seis.", "The trial ends on Friday at six."),
      t("El pedido ya ha salido del taller.", "The order has left the workshop."),
      t("Vamos a preparar tres vídeos para la semana que viene.", "Let's get three videos ready for next week."),
      t("Acuérdate de pedir las muestras.", "Remember to order the samples."),
      t("La segunda foto queda mejor en móvil.", "The second photo looks better on mobile."),
      t("Te mando la última versión por correo.", "I'll email you the latest version."),
    ]
    for (i, sample) in texts.enumerated() {
      let s: EntryStatus =
        [3: EntryStatus.failed, 6: .cancelled, 9: .pending, 11: .needsReview][i] ?? .done
      history.append(
        .init(
          id: UUID(), createdAt: .now.addingTimeInterval(-Double(i * i * 1600)),
          duration: Double(i + 5), text: [.done, .needsReview].contains(s) ? sample : "",
          engine: i % 2 == 0 ? .groqTurbo : .parakeetV3, status: s,
          errorMessage: s == .failed ? t("Sin conexión", "No connection") : nil,
          appName: [t("Notas", "Notes"), "Safari", t("Mensajes", "Messages")][i % 3], processingTime: 0.68, hasAudio: true))
    }
    terms =
      "Kubernetes Figma Supabase Parakeet UI A/B API Shopify GitHub Claude Notion Klaviyo Vercel Groq Whisper AirPods Gorrión MacBook CoreML Webflow Canva Slack Swift Postgres Astro Docker Linear Blender"
      .split(separator: " ").enumerated().map {
        DictionaryTerm(term: String($1), uses: 90 - $0 * 3)
      }
    for i in (0..<182).reversed() {
      let day = Calendar.current.startOfDay(
        for: Calendar.current.date(byAdding: .day, value: -i, to: .now)!)
      let w = i % 13 == 9 ? 0 : (i * 793 + 728) % 2300
      stats.days.append(.init(day: day, words: w, seconds: Double(w) * 0.45, dictations: w / 24))
      stats.wordsTotal += w
      stats.secondsTotal += Double(w) * 0.45
      stats.dictationsTotal += w / 24
      if Calendar.current.isDate(day, equalTo: .now, toGranularity: .month) {
        stats.wordsThisMonth += w
      }
    }
    stats.wordsToday = 728
    stats.wordsCloud = stats.wordsTotal * 2 / 3
    stats.wordsLocal = stats.wordsTotal - stats.wordsCloud
    stats.currentStreak = 9
    stats.bestStreak = 12
    stats.wordsPerMinute = 133
    stats.secondsSaved = Double(stats.wordsTotal) * 1.5 - stats.secondsTotal
    let states: [ModelState] = [
      .installed, .foundOnDisk(source: "Handy"), .downloading(progress: 0.48), .notInstalled,
      .failed(message: t("Sin conexión", "No connection")),
    ]
    loadModels(states)
  }
  func loadModels(_ states: [ModelState]) {
    models = Catalog(
      root: FileManager.default.temporaryDirectory.appendingPathComponent("GorrionDemo")
    ).models.enumerated().map { i, m in
      var value = m
      value.state = states[i]
      if case .failed = value.state {
        value.state = .failed(message: t("Sin conexión", "No connection"))
      }
      return value
    }
  }
  public var testingMicrophone = false
  public func loadAPIKeys() {}
  public var rescue: RescueReason?
  @ObservationIgnored var trialTask: Task<Void, Never>?
  public func toggleMicrophoneTest() {
    trialTask?.cancel()
    testingMicrophone.toggle()
    if testingMicrophone {
      trialTask = Task {
        try? await Task.sleep(for: .seconds(20))
        if !Task.isCancelled { testingMicrophone = false }
      }
    }
  }
  public var outputFactor: Float { 1 }
  public func outputRestored() async {}
  public func startOrStop() {
    if testingMicrophone { toggleMicrophoneTest() }
    if case .recording = phase { finish() } else { phase = .recording(since: .now, mode: .toggle) }
  }
  public func finish() {
    guard case .recording = phase else { return }
    let p = DictationPhase.transcribing(since: .now, engine: settings.engine)
    phase = p
    Task {
      try? await Task.sleep(for: .seconds(1))
      if phase == p {
        phase = .idle
        notice = .delivered(words: 12, pasted: true, fallback: nil, incomplete: false)
      }
    }
  }
  public func cancel() {
    phase = .idle
    notice = .cancelled(entryID: UUID())
  }
  public func dismissNotice() { notice = nil }
  public func copyLast() {}
  public func pasteLast() { notice = .delivered(words: 12, pasted: true, fallback: nil, incomplete: false) }
  public func copy(_ id: UUID) { copyLast() }
  public func retranscribe(_ id: UUID, with engine: EngineID?) {
    retranscribing.insert(id)
    Task {
      try? await Task.sleep(for: .seconds(2))
      retranscribing.remove(id)
    }
  }
  public func togglePlayback(_ id: UUID) { playingEntry = playingEntry == id ? nil : id }
  public func seekPlayback(to fraction: Double) { playbackProgress = fraction }
  public func delete(_ id: UUID) { history.removeAll { $0.id == id } }
  public func waveform(for id: UUID, buckets: Int) async -> [Float] { meter.levels(count: buckets) }
  @discardableResult public func addTerm(_ term: String, soundsLike: [String]) -> Bool {
    guard !terms.contains(where: { $0.term == term }) else { return false }
    terms.insert(.init(term: term, soundsLike: soundsLike), at: 0)
    return true
  }
  public func updateTerm(_ term: DictionaryTerm) {
    if let i = terms.firstIndex(where: { $0.id == term.id }) { terms[i] = term }
  }
  public func deleteTerm(_ id: UUID) { terms.removeAll { $0.id == id } }
  public func importHandyTerms() { importableHandyTerms = 0 }
  public func install(_ id: EngineID) {
    if let i = models.firstIndex(where: { $0.id == id }) {
      models[i].state = .verifying
      Task {
        try? await Task.sleep(for: .seconds(1))
        if models[i].state == .verifying { models[i].state = .installed }
      }
    }
  }
  public func cancelInstall(_ id: EngineID) { uninstall(id) }
  public func uninstall(_ id: EngineID) {
    if let i = models.firstIndex(where: { $0.id == id }) { models[i].state = .notInstalled }
  }
  public func setShortcut(_ shortcut: Shortcut?, for action: ShortcutAction) {
    shortcuts[action] = shortcut
  }
  public func beginCapturingShortcut() {}
  public func endCapturingShortcut() {}
  public func setAPIKey(_ key: String, for provider: APIProvider) async {
    apiKeys[provider] = .valid
  }
  public func removeAPIKey(for provider: APIProvider) { apiKeys[provider] = .missing }
  public func requestMicrophone() async { microphonePermission = .granted }
  public func requestAccessibility() { accessibilityPermission = .granted }
  public func refreshPermissions() {}
}
