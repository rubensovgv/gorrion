import Foundation
import Synchronization
import Testing

@testable import GorrionCore

private func temporaryRoot() -> URL {
  FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
}
private func speechSample() throws -> [Float] {
  let url = temporaryRoot().appendingPathExtension("aiff")
  defer { try? FileManager.default.removeItem(at: url) }
  let process = Process()
  process.executableURL = URL(fileURLWithPath: "/usr/bin/say")
  process.arguments = [
    "-o", url.path, "-v", "Mónica",
    "Vamos a quedar en la puerta del cine a las ocho. Esta mañana hemos revisado el catálogo de primavera.",
  ]
  try process.run()
  process.waitUntilExit()
  return try Audio.read(url)
}
private let sample = Result { try speechSample() }
private func speech(_ seconds: Int) throws -> [Float] {
  let x = try sample.get()
  guard !x.isEmpty else { throw Store.failure }
  var a = [Float]()
  while a.count < seconds * 16000 { a += x }
  return Array(a.prefix(seconds * 16000))
}
private func response() -> String { (0..<180).map { "palabra\($0)" }.joined(separator: " ") }

@Test func vozRealYHuecos() throws {
  let loud = try speech(12)
  let quiet = loud.map { $0 * 0.003 }
  let silent = [Float](repeating: 0, count: 640000)
  #expect(Voice.analyze(loud + silent).seconds <= 13)
  #expect(Voice.analyze(loud + quiet).samples.count > 22 * 16000)
  #expect(Voice.analyze(quiet).seconds > 4)
  #expect(Voice.clean("...¿", trailingSilence: false).isEmpty)
  #expect(
    !Voice.looping(
      (0..<4).map { "Y ahora vamos con el siguiente punto número \($0) del curso." }.joined(
        separator: " "), seconds: 80))
  let text = "vamos a quedar en la puerta del cine a las ocho"
  try Groq.inspect(
    JSONSerialization.data(withJSONObject: ["segments": [["text": text]]]), language: "es",
    text: text)
}
@Test func rescatePrivado() async throws {
  let root = temporaryRoot()
  let calls = Mutex([EngineID]())
  var p = Pipeline(catalog: Catalog(root: root), getKey: { _ in "test" })
  let loop = String(repeating: "Es un poco más lento pero sigue siendo rápido. ", count: 40)
  var s = AppSettings()
  s.engine = .whisperTurbo
  s.fallbackEnabled = false
  let audio = try speech(8)
  for mode in 0...3 {
    s.rescueWithAPI = mode != 3
    calls.withLock { $0 = [] }
    p.override = { _, id in
      let n = calls.withLock {
        $0.append(id)
        return $0.count
      }
      if id.isCloud { return "Esta es una respuesta correcta del motor de respaldo." }
      if mode >= 2 { throw Store.failure }
      return mode == 0 && n > 1 ? "Texto corto bueno." : loop
    }
    let r = try await p.resolve(audio, voice: 8, id: s.engine, options: s, terms: [])
    let remote = calls.withLock { $0.contains(where: { $0.isCloud }) }
    #expect(remote == (mode == 2))
    if mode == 0 { #expect(r.text == "Texto corto bueno.") }
    if mode == 1 { #expect(r.text == "Es un poco más lento pero sigue siendo rápido." && r.review) }
    if mode == 3 { #expect(r.text.isEmpty && r.review) }
  }
}

@Test func tramosIndependientes() async throws {
  var p = Pipeline(catalog: Catalog(root: temporaryRoot()), getKey: { _ in nil })
  let x = try speech(200)
  var s = AppSettings()
  s.engine = .whisperTurbo
  s.rescueWithAPI = false
  for bad in ["", "Gracias por ver el vídeo.", "error"] {
    p.override = { audio, _ in
      if audio.count > 40 * 16000 { return response() }
      if bad == "error" { throw Store.failure }
      return bad
    }
    let result = try await p.run(x, s.engine, s, [])
    #expect(result.review && result.text == response() + " " + response())
  }
}

@Test func anticipoCrece() async throws {
  let url = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: url) }
  var x = try speech(100)
  if let dir = ProcessInfo.processInfo.environment["GORRION_QA_AUDIO"] {
    let pause = try Audio.read(URL(fileURLWithPath: dir).appendingPathComponent("resp5.wav"))
    x.replaceSubrange(320000..<(320000 + pause.count), with: pause)
  }
  let data = x.withUnsafeBytes { Data($0) }
  try data.prefix(64000).write(to: url)
  let cache = PrefixCache()
  var p = Pipeline(catalog: Catalog(root: temporaryRoot()), getKey: { _ in nil })
  let calls = Mutex(0)
  p.override = { _, _ in
    calls.withLock { $0 += 1 }
    return response()
  }
  var s = AppSettings()
  s.engine = .whisperTurbo
  let task = Task { [s, p] in await cache.process(file: url, pipeline: p, options: s, terms: []) }
  defer { task.cancel() }
  try await Task.sleep(for: .milliseconds(1300))
  #expect(calls.withLock { $0 } == 0)
  let file = try FileHandle(forWritingTo: url)
  try file.seekToEnd()
  try file.write(contentsOf: data.dropFirst(64000))
  try file.close()
  #expect(try Audio.size(url) == data.count)
  let piece = try #require(Audio.chunks(x, seconds: 90).first)
  for _ in 0..<80 {
    if await cache.get(piece.samples) != nil { break }
    try await Task.sleep(for: .milliseconds(100))
  }
  #expect(await cache.get(piece.samples)?.text == response())
  #expect(calls.withLock { $0 } == 1)
}

@Test @MainActor func microYEntrega() async throws {
  let root = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let x = try speech(5)
  let data = x.withUnsafeBytes { Data($0) }
  app.microphonePermission = .granted
  app.settings.engine = .whisperTurbo
  app.settings.microphoneID = "elegido"
  app.settings.trailingSpace = false
  app.settings.autoPaste = true
  let attempts = Mutex([String]())
  let box = Mutex<Capture?>(nil)
  let input = Capture(meter: app.voiceMeter) { device, sink in
    attempts.withLock { $0.append(device ?? "default") }
    _ = Task.detached {
      try await Task.sleep(for: .milliseconds(2600))
      try sink.append(Data(count: 6400))
      box.withLock { $0 }?.heartbeat.store(
        ProcessInfo.processInfo.systemUptime, ordering: .releasing)
      try await Task.sleep(for: .milliseconds(60))
      try sink.append(data)
      box.withLock { $0 }?.meter.push(0.1)
    }
  }
  box.withLock { $0 = input }
  app.capture = input
  app.pipeline.override = { _, _ in "Vamos a quedar en la puerta del cine." }
  var copies = [String]()
  app.sendCopy = {
    copies.append($0)
    return 1
  }
  app.delivery = .simulated(front: { 42 })
  app.key(.hold, true, time: 1)
  try await Task.sleep(for: .milliseconds(2400))
  #expect(app.phase == .starting)
  app.key(.hold, false, time: 3.7)
  for _ in 0..<80 {
    if !copies.isEmpty { break }
    try await Task.sleep(for: .milliseconds(50))
  }
  #expect(app.history.first?.status == .done)
  #expect(copies == ["Vamos a quedar en la puerta del cine."])
  #expect(attempts.withLock { $0 } == ["elegido"])
  app.shutdown()
}

private final class Throttle: URLProtocol, @unchecked Sendable {
  static let state = Mutex((count: 0, delay: "0.15"))
  override class func canInit(with request: URLRequest) -> Bool { true }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func stopLoading() {}
  override func startLoading() {
    let (n, delay) = Self.state.withLock {
      $0.count += 1
      return $0
    }
    let response = HTTPURLResponse(
      url: request.url!, statusCode: n == 1 ? 429 : 200, httpVersion: nil,
      headerFields: ["Retry-After": delay])!
    client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
    client?.urlProtocol(
      self, didLoad: Data(#"{"text":"La respuesta de la segunda petición."}"#.utf8))
    client?.urlProtocolDidFinishLoading(self)
  }
}
@Test func limiteGroq() async throws {
  let root = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: root) }
  let cfg = URLSessionConfiguration.ephemeral
  cfg.protocolClasses = [Throttle.self]
  let reasons = Mutex([RescueReason]())
  var p = Pipeline(
    catalog: Catalog(root: root), client: URLSession(configuration: cfg), getKey: { _ in "test" })
  p.rescue = { _, reason in reasons.withLock { $0.append(reason) } }
  let x = try speech(3)
  let s = AppSettings()
  let start = Date()
  let r = try await p.run(x, .groqTurbo, s, [])
  #expect(r.text.contains("segunda") && Date().timeIntervalSince(start) >= 0.14)
  #expect(Throttle.state.withLock { $0.count } == 2)
  try FileManager.default.createDirectory(
    at: p.catalog.folder(.whisperTurbo), withIntermediateDirectories: true)
  try Data().write(to: p.catalog.path(.whisperTurbo))
  Throttle.state.withLock { $0 = (0, "7") }
  p.override = { _, id in id.isCloud ? nil : "Resultado del motor local." }
  let second = Date()
  for _ in 0..<2 {
    let result = try await p.run(x, .groqTurbo, s, [])
    #expect(result.engine == .whisperTurbo && result.text == "Resultado del motor local.")
  }
  #expect(Throttle.state.withLock { $0.count } == 1)
  #expect(Date().timeIntervalSince(second) < 6)
  #expect(reasons.withLock { $0.last } == .limit)
  let header = HTTPURLResponse(
    url: URL(string: "https://example.invalid")!, statusCode: 429, httpVersion: nil,
    headerFields: ["x-ratelimit-reset-requests": "1m2.5s"])
  #expect(RateLimit(header).seconds == 62.5)
}

@Test @MainActor func historialDañado() throws {
  let root = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: root) }
  let db = try Store(root)
  let id = UUID()
  try db.set(
    "history",
    [
      Record(
        .init(
          id: id, createdAt: .now, duration: 1, text: "", engine: nil, status: .failed,
          errorMessage: "No se detectó voz", appName: nil, processingTime: nil, hasAudio: true))
    ])
  try db.exec("UPDATE state SET value=json_insert(value,'$[#]',1) WHERE name='history'")
  let app = try LiveGorrion(directory: root)
  app.settings.interfaceLanguage = .en
  #expect(app.history.first?.errorMessage == "No speech detected")
  app.settings.historyLimit = 2
  for i in 0..<50 {
    let cancelled = i % 2 == 0
    app.history.append(
      .init(
        id: UUID(), createdAt: .now, duration: 2, text: cancelled ? "" : "Texto", engine: nil,
        status: cancelled ? .cancelled : .needsReview, errorMessage: nil, appName: nil,
        processingTime: nil, hasAudio: false))
  }
  app.saveHistory()
  #expect(app.history.count == 2)
  #expect(!app.history.contains { $0.id == id })
  try db.exec("UPDATE state SET value=X'00' WHERE name='history'")
  let again = try LiveGorrion(directory: root)
  #expect(again.history.isEmpty)
}

@Test func foneticaDeMarcas() {
  let terms = ["Klaviyo", "Etxeberria", "Ram", "Kie", "skill"].map { DictionaryTerm(term: $0) }
  #expect(
    Words.correct("clavillo y Echeverria, que gran día aquí.", terms, fillers: false).0
      == "clavillo y Etxeberria, que gran día aquí.")
}
@Test @MainActor func sinEntradaContinua() async throws {
  let root = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperBase
  app.settings.microphoneID = "elegido"
  app.microphonePermission = .granted
  let calls = Mutex([String]())
  app.capture = Capture(meter: app.voiceMeter) { source, _ in
    calls.withLock { $0.append(source ?? "default") }
  }
  app.startOrStop()
  let deadline = ContinuousClock.now + .seconds(25)
  while calls.withLock({ $0.count }) < 3, ContinuousClock.now < deadline {
    try await Task.sleep(for: .milliseconds(50))
  }
  #expect(calls.withLock { $0 } == ["elegido", "elegido", "default"])
  #expect(app.active != nil && app.notice == .noMicrophoneSignal)
  app.cancel()
  try await Task.sleep(for: .milliseconds(150))
  #expect(app.history.isEmpty)
  app.shutdown()
}

@Test func llaveBloqueada() async throws {
  let root = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: root) }
  let c = Catalog(root: root)
  try FileManager.default.createDirectory(
    at: c.folder(.whisperTurbo), withIntermediateDirectories: true)
  try Data().write(to: c.path(.whisperTurbo))
  var p = Pipeline(
    catalog: c,
    getKey: { _ in
      Thread.sleep(forTimeInterval: 6)
      return nil
    })
  p.override = { _, id in id.isCloud ? nil : "Resultado local." }
  let start = Date()
  let r = try await p.run(speech(2), .groqTurbo, AppSettings(), [])
  #expect(r.engine == .whisperTurbo && Date().timeIntervalSince(start) < 5)
}

@Test @MainActor func llaveroDiferido() async throws {
  let root = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperBase
  let lookups = Mutex(0)
  app.readKey = { _ in
    lookups.withLock { $0 += 1 }
    return nil
  }
  app.permissions = { .denied }
  app.configureKeys = { _, _ in [:] }
  app.start()
  try await Task.sleep(for: .milliseconds(200))
  #expect(lookups.withLock { $0 } == 0)
  app.loadAPIKeys()
  try await Task.sleep(for: .milliseconds(300))
  #expect(lookups.withLock { $0 } == APIProvider.allCases.count)
  app.shutdown()
}

@Test @MainActor func microEnmudece() async throws {
  let root = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperBase
  app.microphonePermission = .granted
  let calls = Mutex(0)
  let box = Mutex<Capture?>(nil)
  let input = Capture(meter: app.voiceMeter) { _, sink in
    if calls.withLock({
      $0 += 1
      return $0
    }) == 1 {
      try sink.append(Data(count: 64000))
      box.withLock { $0 }?.meter.push(0.1)
    }
  }
  box.withLock { $0 = input }
  app.capture = input
  app.startOrStop()
  for _ in 0..<38 {
    try await Task.sleep(for: .milliseconds(100))
    input.heartbeat.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
    input.meter.push(0)
  }
  #expect(calls.withLock { $0 } == 1 && app.notice == .noMicrophoneSignal)
  app.cancel()
  app.shutdown()
}

@Test func cortesDeGroq() throws {
  let x = try speech(900)
  let parts = Audio.chunks(x, seconds: 113, balanced: true)
  #expect(parts.count == 8)
  #expect(parts.reduce(0) { $0 + $1.samples.count } == x.count)
}

@Test func muestrasRevision() async throws {
  let env = ProcessInfo.processInfo.environment
  guard let models = env["GORRION_TEST_MODELS"], let source = env["GORRION_QA_AUDIO"] else {
    return
  }
  let dir = URL(fileURLWithPath: source)
  let p = Pipeline(catalog: Catalog(root: URL(fileURLWithPath: models)), getKey: { _ in nil })
  var s = AppSettings()
  s.engine = .whisperTurbo
  s.fallbackEnabled = false
  s.rescueWithAPI = false
  let terms = [
    "Klaviyo", "Etxeberria", "Papelink", "Musiksbox", "Supabase", "Claude Code", "UI", "ONU",
  ].map { DictionaryTerm(term: $0) }
  for t in [[], terms] {
    let result = try await p.transcribe(
      dir.appendingPathComponent("Fes031.wav"), settings: s, terms: t)
    #expect(result.text.lowercased().contains("consecuencias"))
    #expect(!result.text.lowercased().contains("la política y la política"))
  }
  for name in ["resp30", "R022", "R070"] {
    let result = try await p.transcribe(
      dir.appendingPathComponent(name + ".wav"), settings: s, terms: [])
    #expect(result.text.isEmpty)
  }
  let input = dir.appendingPathComponent("dic.wav")
  var aliases = terms
  aliases[0].soundsLike = ["clavillo"]
  let corrected = try await p.transcribe(input, settings: s, terms: aliases)
  #expect(corrected.text.contains("Klaviyo") && corrected.text.contains("Etxeberria"))
  await p.local.clear()
}

@Test @MainActor func finalSinGuardarSeEntregaComoIncompleto() async throws {
  let root = temporaryRoot()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let x = try speech(5)
  let data = x.withUnsafeBytes { Data($0) }
  app.microphonePermission = .granted
  app.settings.engine = .whisperTurbo
  app.settings.trailingSpace = false
  let disco = Disco(false)
  let box = Mutex<Capture?>(nil)
  let input = Capture(meter: app.voiceMeter) { _, sink in
    try sink.append(data)
    box.withLock { $0 }?.heartbeat.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
    box.withLock { $0 }?.meter.push(0.1)
    disco.roto.store(true, ordering: .relaxed)
    try sink.append(Data(count: 6400))
  }
  await input.averiar(disco)
  await input.intentos(1)
  box.withLock { $0 = input }
  app.capture = input
  app.pipeline.override = { _, _ in "Esto es lo que llegó al disco." }
  var copies = [String]()
  app.sendCopy = {
    copies.append($0)
    return 1
  }
  app.delivery = .simulated(front: { 42 })
  app.startOrStop()
  for _ in 0..<200 where input.heartbeat.load(ordering: .acquiring) == 0 {
    try await Task.sleep(for: .milliseconds(10))
  }
  app.startOrStop()
  for _ in 0..<200 where copies.isEmpty {
    try await Task.sleep(for: .milliseconds(50))
  }
  #expect(copies == ["Esto es lo que llegó al disco."])
  #expect(app.history.first?.status == .needsReview)
  #expect(app.history.first?.errorMessage == LiveGorrion.unsaved)
  var incompleto = false
  for _ in 0..<40 where !incompleto {
    if case .delivered(_, _, _, let incomplete) = app.notice { incompleto = incomplete }
    try await Task.sleep(for: .milliseconds(25))
  }
  #expect(incompleto)
  app.shutdown()
}
