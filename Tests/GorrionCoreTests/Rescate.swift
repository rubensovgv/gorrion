import Foundation
import Synchronization
import Testing

@testable import GorrionCore

@Test func tramoFallido() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let catalog = Catalog(root: root)
  try FileManager.default.createDirectory(
    at: catalog.folder(.whisperTurbo), withIntermediateDirectories: true)
  try Data().write(to: catalog.path(.whisperTurbo))
  var p = Pipeline(catalog: catalog, getKey: { _ in nil })
  let x = [Float](repeating: 0.1, count: 16000)
  var settings = AppSettings()
  let calls = Mutex(0)
  p.override = { _, _ in
    if calls.withLock({
      $0 += 1
      return $0
    }) > 1 {
      throw Store.failure
    }
    return "Hola"
  }
  settings.fallbackEnabled = false
  let first = try await p.resolve(x, voice: 1.6, id: .groqTurbo, options: settings, terms: [])
  #expect(!first.review)
  calls.withLock { $0 = 0 }
  let second = try await p.resolve(x, voice: 9, id: .groqTurbo, options: settings, terms: [])
  #expect(second.text == "Hola" && second.review)
  settings.fallbackEnabled = true
  p.limit = 0.1
  for hang in [false, true] {
    p.override = { _, id in
      if id == .groqTurbo {
        if hang { try await Task.sleep(for: .seconds(5)) }
        throw Store.failure
      }
      return "Texto recuperado"
    }
    let result = try await p.resolve(x, voice: 1, id: .groqTurbo, options: settings, terms: [])
    #expect(result.id == .whisperTurbo && result.text == "Texto recuperado")
  }
}
@Test func diccionarioNoSeDictaSolo() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let catalog = Catalog(root: root)
  try FileManager.default.createDirectory(
    at: catalog.folder(.whisperTurbo), withIntermediateDirectories: true)
  try Data().write(to: catalog.path(.whisperTurbo))
  var p = Pipeline(catalog: catalog, getKey: { _ in nil })
  let x = [Float](repeating: 0.1, count: 16000)
  let calls = Mutex(0)
  for (voice, hinted, plain, expected, times) in [
    (0.19, "Zorvex.", "Gracias.", "", 2), (0.19, "Zorvex, me gusta.", "", "", 2),
    (0.19, "Zorvex.", "zorvex", "Zorvex.", 2), (0.19, "Sí.", "Sí, sí.", "Sí.", 1),
    (0.8, "Zorvex.", "Gracias.", "Zorvex.", 1),
  ] {
    calls.withLock { $0 = 0 }
    p.override = { _, _ in
      calls.withLock {
        $0 += 1
        return $0 == 1 ? hinted : plain
      }
    }
    let part = try await p.resolve(
      x, voice: voice, id: .whisperTurbo, options: AppSettings(),
      terms: [DictionaryTerm(term: "Zorvex")])
    #expect(part.text == expected && !part.review && calls.withLock { $0 } == times)
  }
}
@Test func escrituraInterrumpida() throws {
  let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: url) }
  try Data().write(to: url)
  let file = try FileHandle(forWritingTo: url)
  let failed = Mutex(false)
  let sink = RecorderSink { data, n in
    if n == 64000 * 3,
      failed.withLock({
        let previous = $0
        $0 = true
        return !previous
      })
    {
      throw Store.failure
    }
    try file.seek(toOffset: n)
    try file.write(contentsOf: data)
  }
  for i in 0..<900 { try sink.append(Data(repeating: UInt8(i % 251), count: 64000)) }
  try file.close()
  let data = try Data(contentsOf: url, options: .mappedIfSafe)
  #expect(data.count == 57_600_000)
  #expect((0..<900).allSatisfy { data[$0 * 64000] == UInt8($0 % 251) })
}
@Test func vozYRuido() {
  for seconds in [1, 5, 30] {
    let n = 16000 * seconds
    var seed: UInt64 = 1234
    let room = (0..<n).map { _ in
      seed = seed &* 6_364_136_223_846_793_005 &+ 1
      return Float(Int(seed >> 48) - 32768) / 4_000_000
    }
    let keyboard = room.enumerated().map { $0.offset % 3200 < 64 ? $0.element * 15 : $0.element }
    let breath = room.enumerated().map { $0.element * Float(abs(sin(Double($0.offset) / 5000))) }
    for (index, x) in [[Float](repeating: 0, count: n), room, keyboard, breath].enumerated() {
      let count = Voice.speech(x).count
      #expect(
        count == 0, "duration \(seconds) type \(index) peak \(Voice.probabilities(x).max() ?? 0)")
    }
  }
  #expect(Voice.clean("Hola. Gracias por ver el vídeo.", trailingSilence: true) == "Hola.")
  #expect(Voice.clean("Thank you for watching.", trailingSilence: false) == "")
  #expect(Voice.clean("Hola ¿", trailingSilence: false) == "Hola")
  #expect(Voice.doubtful("lalalalalalalala", voice: 1))
}
@Test @MainActor func arranqueLento() async throws {
  for delay in [500, 2000] {
    let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let app = try LiveGorrion(directory: root)
    app.settings.engine = .whisperBase
    app.microphonePermission = .granted
    app.simulateInput = { input, url in
      try await Task.sleep(for: .milliseconds(delay))
      try Data(repeating: 1, count: 64000).write(to: url)
      input.meter.push(0.1)
      input.heartbeat.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
    }
    app.key(.toggle, true, time: 4)
    try await Task.sleep(for: .milliseconds(120))
    #expect(app.phase == .starting)
    try await Task.sleep(for: .milliseconds(delay))
    app.key(.toggle, false, time: 4.08)
    try await Task.sleep(for: .milliseconds(160))
    guard case .recording = app.phase else {
      Issue.record("No siguió grabando")
      return
    }
    app.cancel()
    #expect(app.history.first?.status == .cancelled)
    app.shutdown()
  }
}
@Test func fragmentosGroq() throws {
  let json = Data(
    #"{"segments":[{"compression_ratio":3,"text":"los ni estaban jugando cuando empez a llover"}]}"#
      .utf8)
  #expect(throws: BrokenSpeech.self) { try Groq.inspect(json, language: "es", text: "incompleto") }
  #expect(Voice.doubtful("Acordamos la fecha de entrega. La fecha de entrega.", voice: 1))
}
@Test func cambioDeEntrada() async throws {
  let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: url) }
  let attempts = Mutex([String]())
  let input = Capture { sub, sink in
    attempts.withLock { $0.append(sub ?? "default") }
    if sub == "gone" { throw Store.failure }
    try sink.append(Data(repeating: 1, count: 64000))
  }
  var s = AppSettings()
  s.microphoneID = "first"
  try await input.start(url, s) { _ in Issue.record("Fallo de entrada") }
  try await input.reconnect("gone")
  try await input.reconnect("last")
  await input.stop()
  let calls = attempts.withLock { $0 }
  #expect(calls == ["first", "gone", "gone", "default", "last"])
  let size = try Data(contentsOf: url).count
  #expect(size == 192000)
}
@Test @MainActor func entregaOrdenada() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  var log = [String]()
  app.sendCopy = { text in
    log.append(text)
    return 1
  }
  app.delivery = .simulated(front: { 22 })
  app.delivery.post = { _ in
    log.append("paste")
    return .pegado
  }
  for target in [22, 23] {
    let id = UUID()
    app.history.append(
      .init(
        id: id, createdAt: .now, duration: 1, text: "", engine: .whisperTurbo, status: .pending,
        errorMessage: nil, appName: nil, processingTime: nil, hasAudio: false))
    let job = Job(id: id, settings: app.settings, deliver: true, originID: String(target))
    app.current = job
    await app.complete(
      job, .now,
      .success(.init(text: String(target), engine: .whisperTurbo, review: false, used: [])))
  }
  #expect(log == ["22", "paste", "23", "paste"])
  #expect(app.stats.dictationsTotal == 2)
}
@Test @MainActor func antesDeLaPrimeraMuestra() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperTurbo
  app.microphonePermission = .granted
  app.simulateInput = { _, _ in try await Task.sleep(for: .seconds(1)) }
  app.startOrStop()
  app.cancel()
  try await Task.sleep(for: .milliseconds(50))
  #expect(app.phase == .idle)
  #expect(app.history.isEmpty)
  app.shutdown()
}
@Test @MainActor func cambioDeIdiomaYTeclas() throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.interfaceLanguage = .es
  #expect(app.models[0].languages == "25 idiomas")
  app.settings.interfaceLanguage = .en
  #expect(app.models[0].languages == "25 languages")
  app.permissions = { .denied }
  app.readKey = { _ in nil }
  var registrations = [Bool]()
  app.configureKeys = { _, recording in
    registrations.append(recording)
    return [:]
  }
  app.start()
  app.current = Job(id: UUID(), settings: app.settings, deliver: true)
  app.setShortcut(.init(keyCode: 53, modifiers: 1 << 17), for: .cancel)
  app.current = nil
  app.register()
  #expect(registrations == [false, true, false])
  app.shutdown()
}
