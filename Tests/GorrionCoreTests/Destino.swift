import Foundation
import Testing

@testable import GorrionCore

@Test @MainActor func destinoPorDictado() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let own = getpid()
  let a = own + 1
  let b = own + 2
  app.settings.engine = .whisperTurbo
  app.settings.autoPaste = true
  app.microphonePermission = .granted
  app.simulateInput = { _, url in try Data(count: 64000).write(to: url) }
  var copies = 0
  var pasted = [pid_t?]()
  app.sendCopy = { _ in
    copies += 1
    return copies
  }
  var focused = a
  app.delivery = .simulated(front: { focused })
  app.delivery.change = { copies }
  app.delivery.post = { _ in
    pasted.append(focused)
    return .pegado
  }
  app.current = Job(id: UUID(), settings: app.settings, deliver: false)
  for origin in [own, a, a, a] {
    app.delivery.front = { origin }
    app.begin(.toggle)
    for _ in 0..<100 {
      if let id = app.active?.id, app.duration(app.store.audio(id)) > 0 { break }
      try await Task.sleep(for: .milliseconds(10))
    }
    app.end(.pending)
  }
  let jobs = app.queue
  app.queue = []
  #expect(jobs.count == 4)
  for (job, destination) in zip(jobs, [b, a, own, b]) {
    focused = destination
    app.delivery.front = { focused }
    app.current = job
    await app.complete(
      job, .now, .success(.init(text: "Hola", engine: .whisperTurbo, review: false, used: [])))
  }
  #expect(copies == 4)
  #expect(pasted == [b, a, b])
  app.shutdown()
}

extension Delivery {
  static func simulated(front: @escaping () -> pid_t?) -> Delivery {
    Delivery(
      front: front, trusted: { true }, secure: { false }, change: { 1 }, held: { false },
      wait: .zero, post: { _ in .pegado })
  }
}

@Test @MainActor func motivosEntrega() async {
  var d = Delivery.simulated(front: { getpid() + 1 })
  d.post = { _ in
    Issue.record("Pulsación inesperada")
    return .copia
  }
  #expect(await d.deliver(nil, enabled: true, origin: nil) == .copia)
  #expect(await d.deliver(1, enabled: false, origin: nil) == .ajuste)
  #expect(await d.deliver(2, enabled: true, origin: nil) == .portapapeles)
  d.held = { true }
  #expect(await d.deliver(1, enabled: true, origin: nil) == .modificadores)
  d.held = { false }
  d.front = { getpid() }
  #expect(await d.deliver(1, enabled: true, origin: nil) == .propia)
  d.secure = { true }
  #expect(await d.deliver(1, enabled: true, origin: nil) == .seguro)
  d.trusted = { false }
  #expect(await d.deliver(1, enabled: true, origin: nil) == .permiso)
}

@Test(arguments: [true, false]) @MainActor func entregaDuranteSegundoDictado(_ changed: Bool)
  async throws
{
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let settings = app.settings
  var clipboard = 0
  var posts = [Int]()
  app.delivery = .simulated(front: { getpid() + 1 })
  app.delivery.wait = .seconds(3)
  app.delivery.held = { app.pressed != nil }
  app.delivery.change = { clipboard }
  app.delivery.post = { _ in
    posts.append(clipboard)
    return .pegado
  }
  app.sendCopy = { _ in
    clipboard += 1
    return clipboard
  }
  app.pressed = 1
  app.pressStarted = true
  app.active = .init(
    id: UUID(), createdAt: .now, duration: 0, text: "", engine: nil, status: .pending,
    errorMessage: nil, appName: nil, processingTime: nil, hasAudio: true)
  app.phase = .recording(since: .now, mode: .toggle)
  func complete() async {
    let job = Job(id: UUID(), settings: settings, deliver: true)
    app.current = job
    app.history.append(
      .init(
        id: job.id, createdAt: .now, duration: 1, text: "", engine: nil, status: .pending,
        errorMessage: nil, appName: nil, processingTime: nil, hasAudio: false))
    await app.complete(
      job, .now, .success(.init(text: "Prueba", engine: .whisperTurbo, review: false, used: [])))
    #expect(app.current == nil)
  }
  await complete()
  try await Task.sleep(for: .milliseconds(3150))
  #expect(posts.isEmpty && app.delivering != nil && clipboard == 1)
  if changed { clipboard += 1 } else { await complete() }
  app.pressed = nil
  app.active = nil
  app.phase = .idle
  for _ in 0..<100 where app.delivering != nil { try await Task.sleep(for: .milliseconds(10)) }
  #expect(app.delivering == nil)
  #expect(posts == (changed ? [] : [1, 2]))
  app.delivery.held = { false }
}

@Test @MainActor func limiteDeEspera() async {
  var d = Delivery.simulated(front: { getpid() + 1 })
  d.maximumWait = .milliseconds(40)
  #expect(await d.command("v", unchanged: 1, recordingHeld: { true }) == .modificadores)
}

@Test(arguments: [false, true]) @MainActor func separacionDePegados(_ cancel: Bool) async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let texts = ["Primero", "Segundo", "Tercero"]
  var copies = [String]()
  var pasted = [String]()
  var gaps = [Duration]()
  var lastPost: ContinuousClock.Instant?
  var held = true
  app.delivery = .simulated(front: { getpid() + 1 })
  app.delivery.wait = .seconds(3)
  app.delivery.held = { held }
  app.delivery.change = { copies.count }
  app.sendCopy = { text in
    if let lastPost { gaps.append(lastPost.duration(to: .now)) }
    copies.append(text)
    return copies.count
  }
  app.delivery.post = { _ in
    pasted.append(copies.last ?? "")
    lastPost = .now
    return .pegado
  }
  for text in texts {
    let job = Job(id: UUID(), settings: app.settings, deliver: true)
    app.current = job
    app.history.append(
      .init(
        id: job.id, createdAt: .now, duration: 1, text: "", engine: nil, status: .pending,
        errorMessage: nil, appName: nil, processingTime: nil, hasAudio: false))
    await app.complete(
      job, .now, .success(.init(text: text, engine: .whisperTurbo, review: false, used: [])))
  }
  let worker = try #require(app.delivering)
  held = false
  if cancel {
    for _ in 0..<100 where pasted.isEmpty { try await Task.sleep(for: .milliseconds(10)) }
    try await Task.sleep(for: .milliseconds(180))
    worker.cancel()
  }
  await worker.value
  let expected = cancel ? [texts[0]] : texts
  #expect(copies == expected)
  #expect(pasted == expected)
  #expect(gaps.count == expected.count - 1)
  for gap in gaps { #expect(gap >= .milliseconds(490)) }
}
