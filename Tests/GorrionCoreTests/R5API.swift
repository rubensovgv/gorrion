import Foundation
import Testing

@testable import GorrionCore

@Test(arguments: [true, false]) @MainActor func ronda5API(_ empty: Bool) async throws {
  guard let dir = ProcessInfo.processInfo.environment["GORRION_QA_AUDIO"] else { return }
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.settings.engine = .whisperTurbo
  app.pipeline.getKey = { $0 == .groq ? "test" : nil }
  app.pipeline.override = { _, id in
    if empty && id.isCloud { return "" }
    if id.isCloud { throw Failure("Groq · " + t("Clave rechazada", "Key rejected")) }
    throw Store.failure
  }
  app.sendCopy = { _ in 1 }
  let id = UUID()
  let x = try Audio.read(URL(fileURLWithPath: dir).appendingPathComponent("s23_bajo.wav"))
  try x.withUnsafeBytes { try Data($0).write(to: app.store.audio(id)) }
  app.history = [
    .init(
      id: id, createdAt: .now, duration: 1, text: "", engine: .whisperTurbo, status: .pending,
      errorMessage: nil, appName: nil, processingTime: nil, hasAudio: true)
  ]
  app.queue = [Job(id: id, settings: app.settings, deliver: true)]
  app.next()
  for _ in 0..<150 where app.current != nil { try await Task.sleep(for: .milliseconds(20)) }
  #expect(app.history[0].errorMessage?.contains("Groq") == true)
  if !empty {
    #expect(app.history[0].errorMessage?.contains(t("Clave rechazada", "Key rejected")) == true)
  }
  guard case .failed(_, _, .groqTurbo) = app.notice else {
    Issue.record("Falta la API")
    return
  }
}
