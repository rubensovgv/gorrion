import Foundation
import Testing

@testable import GorrionCore

@Test @MainActor func ronda7SinReproduccion() throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  for phase in [DictationPhase.starting, .recording(since: .now, mode: .hold)] {
    app.phase = phase
    app.togglePlayback(UUID())
    #expect(app.playingEntry == nil && app.notice == nil)
  }
}
