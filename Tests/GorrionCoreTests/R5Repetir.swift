import Foundation
import Testing

@testable import GorrionCore

@Test @MainActor func ronda5Repetir() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let id = UUID()
  app.history = [
    .init(
      id: id, createdAt: .now, duration: 1, text: "Texto largo casi completo",
      engine: .whisperTurbo,
      status: .needsReview, errorMessage: nil, appName: nil, processingTime: nil, hasAudio: true)
  ]
  for text in ["Texto", "", "Nuevo texto mejor y completo"] {
    let job = Job(id: id, settings: app.settings, deliver: false)
    app.current = job
    await app.complete(
      job, .now,
      .success(.init(text: text, engine: .whisperTurbo, review: text == "Texto", used: [])))
    #expect(
      app.history[0].text.trimmingCharacters(in: .whitespaces)
        == (text == "Nuevo texto mejor y completo"
          ? "Nuevo texto mejor y completo" : "Texto largo casi completo"))
  }
}

@Test @MainActor func mejoraParcial() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let id = UUID()
  func words(_ n: Int) -> String { (0..<n).map { "alfa\($0)" }.joined(separator: " ") }
  let full = words(165) + " muchas gracias a todos muchas gracias a todos"
  app.history = [
    .init(
      id: id, createdAt: .now, duration: 110, text: words(130), engine: .whisperTurbo,
      status: .needsReview, errorMessage: nil, appName: nil, processingTime: nil, hasAudio: true)
  ]
  for text in [
    full, String(repeating: "esta frase se repite ", count: 60),
    words(162) + " muchas gracias a todos muchas gracias a todos",
  ] {
    let job = Job(id: id, settings: app.settings, deliver: false)
    app.current = job
    await app.complete(
      job, .now, .success(.init(text: text, engine: .whisperTurbo, review: true, used: [])))
    #expect(app.history[0].text.trimmingCharacters(in: .whitespaces) == full)
  }
}

@Test @MainActor func ronda7Limpia() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let base = "Esta mañana hemos revisado el catálogo de primavera con todo el equipo."
  for (old, new) in [
    (base + " y con todo", base),
    ("Son veinte y cinco euros con el diez por ciento", "Son 25 € con el 10 %"),
  ] {
    let id = UUID()
    app.history = [
      .init(
        id: id, createdAt: .now, duration: 20, text: old, engine: .parakeetV3, status: .needsReview,
        errorMessage: nil, appName: nil, processingTime: nil, hasAudio: true)
    ]
    let job = Job(id: id, settings: app.settings, deliver: false)
    app.current = job
    await app.complete(
      job, .now, .success(.init(text: new, engine: .whisperTurbo, review: false, used: [])))
    #expect(app.history[0].text.trimmingCharacters(in: .whitespaces) == new)
    #expect(app.history[0].status == .done)
  }
}
