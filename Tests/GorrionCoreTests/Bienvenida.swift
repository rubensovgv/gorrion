import Foundation
import Testing

@testable import GorrionCore

@Test @MainActor func bienvenidaInterrumpida() throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let first = try LiveGorrion(directory: root)
  #expect(!first.settings.welcomed)
  let second = try LiveGorrion(directory: root)
  #expect(!second.settings.welcomed)
  second.settings.welcomed = true
  let third = try LiveGorrion(directory: root)
  #expect(third.settings.welcomed)
}

@Test(arguments: [true, false]) @MainActor func bienvenidaAnterior(_ hasSettings: Bool) throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let db = try Store(root)
  if hasSettings {
    try db.set("settings", ["historyLimit": 37])
  } else {
    try db.exec("DELETE FROM state WHERE name='settings'")
  }
  let app = try LiveGorrion(directory: root)
  #expect(app.history.isEmpty)
  #expect(app.settings.welcomed)
  #expect(app.settings.historyLimit == (hasSettings ? 37 : 20))
}
