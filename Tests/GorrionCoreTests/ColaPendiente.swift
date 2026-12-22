import Foundation
import Testing

@testable import GorrionCore

@Test @MainActor func ronda7EnEspera() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperTurbo
  var previous = app.settings
  previous.engine = .whisperBase
  let first = Job(id: UUID(), settings: previous, deliver: false)
  app.current = first
  let id = UUID()
  app.active = .init(
    id: id, createdAt: .now, duration: 1, text: "", engine: .whisperTurbo, status: .pending,
    errorMessage: nil, appName: nil, processingTime: nil, hasAudio: true)
  app.phase = .recording(since: .now, mode: .toggle)
  try Data(count: 64000).write(to: app.store.audio(id))
  app.end(.pending)
  if case .transcribing(_, .whisperBase) = app.phase {
  } else {
    Issue.record("Falta el motor en curso")
  }
  await app.complete(first, .now, .failure(Store.failure))
  if case .transcribing(_, .whisperTurbo) = app.phase {} else { Issue.record("Falta el dictado") }
  app.work?.cancel()
  let job = try #require(app.current)
  app.sendCopy = { _ in 1 }
  app.delivery = .simulated(front: { nil })
  await app.complete(
    job, .now, .success(.init(text: "Hola", engine: .whisperTurbo, review: false, used: [])))
  #expect(app.phase == .idle)
  app.shutdown()
}

@Test(arguments: [true, false]) @MainActor func cancelarUltimoEnEspera(_ delivering: Bool) throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let current = Job(id: UUID(), settings: app.settings, deliver: delivering)
  app.current = current
  let ids = [UUID(), UUID()]
  for id in ids {
    try Data(count: 64000).write(to: app.store.audio(id))
    app.history.insert(
      .init(
        id: id, createdAt: .now, duration: 1, text: "", engine: .whisperTurbo, status: .pending,
        errorMessage: nil, appName: nil, processingTime: nil, hasAudio: true), at: 0)
    app.queue.append(Job(id: id, settings: app.settings, deliver: true))
  }
  let retry = Job(id: UUID(), settings: app.settings, deliver: false)
  app.queue.append(retry)
  app.restorePhase()
  #expect(app.needsCancel)
  for id in ids.reversed() {
    app.cancel()
    #expect(app.current?.token == current.token)
    #expect(app.history.first(where: { $0.id == id })?.status == .cancelled)
    #expect(try Data(contentsOf: app.store.audio(id)).count == 64000)
    #expect(app.notice == .cancelled(entryID: id))
    #expect(!app.queue.contains(where: { $0.id == id }))
  }
  #expect(app.queue.map(\.token) == [retry.token])
  #expect(app.needsCancel == delivering)
  #expect((app.phase == .idle) == !delivering)
  app.shutdown()
}
