import Foundation
import Testing

@testable import GorrionCore

@MainActor private func addAudio(
  _ app: LiveGorrion, _ age: Double, _ status: EntryStatus, _ error: String? = nil
) throws -> UUID {
  let id = UUID()
  try Data(count: 64000).write(to: app.store.audio(id))
  let entry = HistoryEntry(
    id: id, createdAt: Date(timeIntervalSince1970: 1_600_000_000 - age), duration: 1,
    text: status == .done || status == .needsReview ? "Texto" : "", engine: nil, status: status,
    errorMessage: error, appName: nil, processingTime: nil, hasAudio: true)
  app.history.append(entry)
  if !entry.text.isEmpty { app.totals.add(entry) }
  return id
}

@MainActor private func verifyFiles(_ app: LiveGorrion, _ ids: [UUID]) throws {
  #expect(app.history.map(\.id) == ids)
  let files = try FileManager.default.contentsOfDirectory(atPath: app.store.root.path).filter {
    $0.hasSuffix(".pcm")
  }
  #expect(Set(files) == Set(ids.map { $0.uuidString + ".pcm" }))
}

@Test @MainActor func limiteConjunto() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let failure = try addAudio(app, 900000, .failed, "Sin conexión")
  _ = try addAudio(app, 8, .cancelled)
  let review = try addAudio(app, 2, .needsReview)
  let silence = try addAudio(app, 1, .failed, "No speech detected")
  let done = try addAudio(app, 3, .done)
  let cancelled = try addAudio(app, 0, .cancelled)
  _ = try addAudio(app, 4, .failed, "No se detectó voz")
  app.settings.historyLimit = 4
  try verifyFiles(app, [cancelled, silence, review, done, failure])
  app.settings.historyLimit = 2
  try verifyFiles(app, [cancelled, silence, failure])
  let again = try LiveGorrion(directory: root)
  again.recover()
  try verifyFiles(again, [cancelled, silence, failure])
  #expect(again.stats.wordsTotal == 2)
  again.sendCopy = { _ in 1 }
  let job = Job(id: failure, settings: again.settings, deliver: false)
  again.current = job
  again.retranscribing.insert(failure)
  await again.complete(
    job, .now, .success(.init(text: "Listo", engine: .whisperTurbo, review: false, used: [])))
  try verifyFiles(again, [cancelled, failure])
  #expect(again.history.last?.text == "Listo")
  #expect(again.stats.wordsTotal == 3)
}

@Test @MainActor func caducidadEnUso() throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let newest = try addAudio(app, 0, .done)
  let playing = try addAudio(app, 1, .cancelled)
  let queued = try addAudio(app, 2, .done)
  app.playingEntry = playing
  app.queue = [Job(id: queued, settings: app.settings, deliver: false)]
  app.settings.historyLimit = 1
  try verifyFiles(app, [newest, playing, queued])
  app.stopPlayback()
  app.saveHistory()
  try verifyFiles(app, [newest, queued])
  let again = try LiveGorrion(directory: root)
  again.recover()
  try verifyFiles(again, [newest])
}

@Test @MainActor func reintentoDeBorrado() throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let keep = try addAudio(app, 0, .done)
  let old = try addAudio(app, 1, .cancelled)
  let file = app.store.audio(old)
  try FileManager.default.removeItem(at: file)
  try FileManager.default.createDirectory(at: file, withIntermediateDirectories: false)
  app.settings.historyLimit = 1
  #expect(try app.store.read("deleting", Set<UUID>()) == [old])
  try FileManager.default.removeItem(at: file)
  try Data(count: 64000).write(to: file)
  let orphan = UUID()
  try Data(count: 64000).write(to: app.store.audio(orphan))
  let again = try LiveGorrion(directory: root)
  again.recover()
  try verifyFiles(again, [orphan, keep])
  #expect(try again.store.read("deleting", Set<UUID>()).isEmpty)
}

@Test(arguments: ["texto", "silencio", "cancelar", "entregado"])
@MainActor func reintentoAntiguo(_ action: String) async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let id = try addAudio(
    app, 900000, action == "entregado" ? .done : .failed,
    action == "entregado" ? nil : "Sin conexión")
  let recent = try (0..<20).map { try addAudio(app, Double($0), .done) }
  let job = Job(id: id, settings: app.settings, deliver: false)
  app.current = job
  app.retranscribing.insert(id)
  app.sendCopy = { _ in 1 }
  app.saveHistory()
  if action == "cancelar" {
    app.rescue = .failed
    app.cancel()
  } else {
    await app.complete(
      job, .now,
      .success(
        .init(
          text: action == "silencio" ? "" : "Listo", engine: .whisperTurbo, review: false, used: [])
      ))
  }
  let reopened = try LiveGorrion(directory: root)
  reopened.recover()
  try verifyFiles(reopened, Array(recent.prefix(action == "cancelar" ? 20 : 19)) + [id])
  let entry = try #require(reopened.history.last)
  if action == "cancelar" {
    #expect(entry.status == .failed && HistoryError.code(entry.errorMessage) == "offline")
    #expect(entry.resolvedAt == nil)
  } else {
    #expect(entry.resolvedAt != nil)
    if action == "silencio" {
      #expect(HistoryError.code(entry.errorMessage) == "noVoice")
    } else {
      #expect(entry.status == .done && entry.text == "Listo")
    }
  }
}
