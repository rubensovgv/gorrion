import Foundation
import Synchronization
import Testing

@testable import GorrionCore

private func tmp() -> URL {
  FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
}
private func say(_ t: String) throws -> [Float] {
  let u = tmp().appendingPathExtension("aiff")
  defer { try? FileManager.default.removeItem(at: u) }
  let p = Process()
  p.executableURL = URL(fileURLWithPath: "/usr/bin/say")
  p.arguments = ["-o", u.path, "-v", "Mónica", t]
  try p.run()
  p.waitUntilExit()
  return try Audio.read(u)
}
@Test func sondaNumeros() {
  for s in [
    "zero zero zero zero zero zero zero zero seven", "two two two two three four five six",
    "mi cuenta es la 1234 0000 0000 0000 0000 gracias por todo",
    "no, no, no, no, eso no es lo que quiero decir",
    "el código es cero cero cero cero siete y ya está",
  ] {
    #expect(Voice.collapsed(s) == s)
  }
  #expect(
    Voice.collapsed(String(repeating: "larga frase inventada ", count: 10))
      == "larga frase inventada")
}
@Test func sondaFinal() {
  let t = "hola a todos hoy vamos a ver el informe del mes y luego llamamos a Marta"
  #expect(Voice.confirmedEnd(t, "hoy vamos a ver el informe del mes") == nil)
}
@Test func sondaVoz() throws {
  let x = try say(
    "Vamos a quedar en la puerta del cine a las ocho. Esta mañana hemos revisado el catálogo de primavera."
  )
  let pause = [Float](repeating: 0, count: 80000)
  #expect(!Voice.analyze(x + pause).review)
  var bursts = pause
  for i in 16000..<64000 where i % 8000 < 2000 { bursts[i] = i % 2 == 0 ? 0.11 : -0.11 }
  #expect(!Voice.analyze(x + bursts).review)
  let faint = Voice.analyze(x + pause + x.map { $0 * 0.0003 })
  #expect(faint.review || faint.samples.count > x.count * 3 / 2)
  let q = x.map { $0 * 0.003 }
  var click = q
  for i in 0..<160 { click[click.count / 2 + i] = i % 2 == 0 ? 0.12 : -0.12 }
  for (n, a) in [
    ("baja", q), ("baja+clic", click), ("alta+baja", x + q), ("alta+baja+clic", x + click),
  ] {
    let r = Voice.analyze(a)
    #expect(r.samples.count > a.count - 16000, "Falta voz en \(n)")
  }
}
@Test func sondaVacioLocalSaleAPI() async throws {
  for v in [0.064, 0.1, 0.3] {
    let calls = Mutex([EngineID]())
    var p = Pipeline(catalog: Catalog(root: tmp()), getKey: { _ in "test" })
    p.override = { _, id in
      calls.withLock { $0.append(id) }
      return id.isCloud ? "Texto" : ""
    }
    var s = AppSettings()
    s.engine = .whisperTurbo
    let r = try await p.resolve(
      [Float](repeating: 0.01, count: 48000), voice: v, id: .whisperTurbo, options: s, terms: [])
    #expect(!calls.withLock { $0.contains(where: { $0.isCloud }) } && r.text.isEmpty)
  }
}
@Test func sondaMotorOculto() async throws {
  let root = tmp()
  defer { try? FileManager.default.removeItem(at: root) }
  let c = Catalog(root: root)
  try FileManager.default.createDirectory(
    at: c.path(.parakeetV3), withIntermediateDirectories: true)
  try FileManager.default.createDirectory(
    at: c.folder(.whisperBase), withIntermediateDirectories: true)
  try Data().write(to: c.path(.whisperBase))
  let x = try say(
    "Vamos a quedar en la puerta del cine a las ocho. Esta mañana hemos revisado el catálogo de primavera."
  )
  let a = x + [Float](repeating: 0, count: 90 * 16000) + x
  let cloud = Mutex(0)
  let n = Mutex(0)
  var p = Pipeline(catalog: c, getKey: { _ in "test" })
  p.override = { _, id in
    let ok = "Vamos a quedar en la puerta del cine a las ocho."
    if id == .whisperTurbo { throw Store.failure }
    if id.isCloud {
      cloud.withLock { $0 += 1 }
      return ok
    }
    if n.withLock({
      $0 += 1
      return $0
    }) == 1 {
      return ok
    }
    throw Store.failure
  }
  var s = AppSettings()
  s.engine = .whisperTurbo
  let r = try await p.run(a, .whisperTurbo, s, [])
  #expect(r.engine == .groqTurbo && cloud.withLock { $0 } == 1)
  n.withLock { $0 = 0 }
  let original = p.override
  p.getKey = { $0 == .groq ? "test" : nil }
  p.override = { audio, id in
    if id.isCloud { throw Store.failure }
    return try await original(audio, id)
  }
  let partial = try await p.run(a, .whisperTurbo, s, [])
  #expect(partial.attemptedAPI == .groqTurbo && partial.review && !partial.text.isEmpty)
  try await checkDelivery(partial)
}
@MainActor private func checkDelivery(_ partial: Transcript) async throws {
  let root = tmp()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperTurbo
  app.sendCopy = { _ in 1 }
  let id = UUID()
  app.history = [
    .init(
      id: id, createdAt: .now, duration: 1, text: "", engine: nil, status: .pending,
      errorMessage: nil, appName: nil, processingTime: nil, hasAudio: true)
  ]
  let job = Job(id: id, settings: app.settings, deliver: false)
  app.current = job
  await app.complete(job, .now, .success(partial))
  guard case .delivered(_, _, .groqTurbo, true) = app.notice else {
    Issue.record("Falta el aviso de API")
    return
  }
}
@Test(arguments: [true, false]) @MainActor func sondaFalloSinToma(_ create: Bool) async throws {
  let root = tmp()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperBase
  app.microphonePermission = .granted
  app.simulateInput = { _, url in
    if create { try Data().write(to: url) }
    throw Failure(t("Queda poco espacio", "Low disk space"))
  }
  app.startOrStop()
  for _ in 0..<60 where app.notice == nil { try await Task.sleep(for: .milliseconds(50)) }
  #expect(app.history.isEmpty)
  guard case .failed(nil, let reason, _) = app.notice, !reason.isEmpty else {
    Issue.record("Se anuncia una toma inexistente")
    app.shutdown()
    return
  }
  app.shutdown()
}
@Test @MainActor func sondaSegundoToque() async throws {
  let root = tmp()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperBase
  app.microphonePermission = .granted
  app.pipeline.override = { _, _ in "Texto" }
  app.sendCopy = { _ in 1 }
  app.delivery = .simulated(front: { nil })
  app.simulateInput = { input, url in
    try await Task.sleep(for: .milliseconds(2600))
    try Data(repeating: 0, count: 64000).write(to: url)
    input.meter.push(0.1)
    input.heartbeat.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
  }
  app.key(.toggle, true, time: 1)
  app.key(.toggle, false, time: 1.1)
  try await Task.sleep(for: .milliseconds(500))
  app.key(.toggle, true, time: 1.5)
  app.key(.toggle, false, time: 1.6)
  try await Task.sleep(for: .milliseconds(2800))
  #expect(app.active == nil)
  app.cancel()
  app.shutdown()
}
@Test @MainActor func sondaPausaConPuerta() async throws {
  let root = tmp()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperBase
  app.settings.microphoneID = "elegido"
  app.microphonePermission = .granted
  let calls = Mutex([String]())
  let input = Capture(meter: app.voiceMeter) { d, sink in
    calls.withLock { $0.append(d ?? "default") }
    try sink.append(Data(count: 6400))
  }
  app.capture = input
  app.startOrStop()
  for i in 0..<50 {
    try await Task.sleep(for: .milliseconds(100))
    input.heartbeat.store(ProcessInfo.processInfo.systemUptime, ordering: .releasing)
    input.meter.push(i < 10 ? 0.1 : 0)
  }
  #expect(calls.withLock { $0 } == ["elegido"] && app.notice == .noMicrophoneSignal)
  app.cancel()
  app.shutdown()
}
@Test @MainActor func sondaRepetirPeor() async throws {
  let root = tmp()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let id = UUID()
  app.history = [
    .init(
      id: id, createdAt: .now, duration: 9, text: "Texto bueno y completo", engine: .whisperTurbo,
      status: .done, errorMessage: nil, appName: nil, processingTime: nil, hasAudio: false)
  ]
  let job = Job(id: id, settings: app.settings, deliver: false)
  app.current = job
  await app.complete(
    job, .now, .success(.init(text: "Texto", engine: .whisperTurbo, review: true, used: [])))
  #expect(
    app.history[0].text == "Texto bueno y completo" && app.history[0].status == .done
      && app.notice != nil)
}
@Test @MainActor func sondaSinMuestras() async throws {
  let root = tmp()
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperBase
  app.microphonePermission = .granted
  app.simulateInput = { _, url in try Data().write(to: url) }
  app.startOrStop()
  try await Task.sleep(for: .milliseconds(150))
  app.startOrStop()
  try await Task.sleep(for: .seconds(2.3))
  #expect(app.phase == .starting && app.notice == .noMicrophoneSignal)
  try await Task.sleep(for: .seconds(3.2))
  #expect(app.active == nil && app.phase == .idle && app.notice == .noMicrophoneSignal)
  app.cancel()
  app.shutdown()
}
@Test func sondaPalabras() {
  let terms = [DictionaryTerm(term: "Klaviyo"), DictionaryTerm(term: "Etxeberria")]
  let s = "Golpeó el clavillo con un martillo."
  #expect(Words.correct(s, terms, fillers: false).0 == s)
}
@Test func sondaControles() async throws {
  let env = ProcessInfo.processInfo.environment
  guard let m = env["GORRION_TEST_MODELS"], let q = env["GORRION_QA_AUDIO"] else { return }
  let p = Pipeline(catalog: Catalog(root: URL(fileURLWithPath: m)), getKey: { _ in nil })
  var s = AppSettings()
  s.engine = .whisperTurbo
  s.fallbackEnabled = false
  s.rescueWithAPI = false
  for name in [
    "sil1", "sil5", "sil30", "sala5", "tecl5", "resp5", "R022", "R070", "resp30", "s03_bajo",
    "s10_bajo", "s19_bajo", "s23_bajo",
  ] {
    let r = try await p.transcribe(
      URL(fileURLWithPath: q).appendingPathComponent(name + ".wav"), settings: s, terms: [])
    if let expected = [
      "s03_bajo": "si", "s10_bajo": "vale", "s19_bajo": "ok", "s23_bajo": "gracias",
    ][name] {
      #expect(Words.key(r.text) == expected)
    } else {
      #expect(r.text.isEmpty)
    }
  }
  await p.local.clear()
}
@Test func sondaReal() async throws {
  guard let m = ProcessInfo.processInfo.environment["GORRION_TEST_MODELS"] else { return }
  let p = Pipeline(catalog: Catalog(root: URL(fileURLWithPath: m)), getKey: { _ in nil })
  var s = AppSettings()
  s.engine = .whisperTurbo
  s.fallbackEnabled = false
  s.rescueWithAPI = false
  let x = try say(
    "Vamos a quedar en la puerta del cine a las ocho. Esta mañana hemos revisado el catálogo de primavera."
  )
  var y = try say(
    "La clave de la caja fuerte es treinta y siete. Hay que llamar al notario el jueves."
  ).map { $0 * 0.003 }
  for i in 0..<160 { y[y.count / 2 + i] = i % 2 == 0 ? 0.12 : -0.12 }
  let r = try await p.run(x + y, .whisperTurbo, s, [])
  #expect(r.text.lowercased().contains("notario") && r.text.lowercased().contains("primavera"))
  await p.local.clear()
}
