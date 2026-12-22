import Foundation
import Testing

@testable import GorrionCore

@Test @MainActor func inicioConPermiso() throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  var order = [String]()
  app.permissions = { .granted }
  app.readKey = { _ in nil }
  app.configureKeys = { values, _ in
    if values[.toggle] != nil { order.append("keys") }
    return [:]
  }
  app.warmInput = { order.append("audio") }
  app.start()
  #expect(order == ["keys", "audio"])
  app.pressed = 1
  app.beginCapturingShortcut()
  app.endCapturingShortcut()
  #expect(app.pressed == nil)
  app.shutdown()
}
