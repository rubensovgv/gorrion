import Foundation
import Synchronization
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

@Test @MainActor func presionDeMemoriaNoCierraLaApp() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let fired = Mutex(false)
  let (stream, ready) = AsyncStream<Void>.makeStream()
  var captured: (any DispatchSourceUserDataAdd)?
  app.permissions = { .denied }
  app.readKey = { _ in nil }
  app.configureKeys = { _, _ in [:] }
  app.makePressure = { queue in
    let source = DispatchSource.makeUserDataAddSource(queue: queue)
    captured = source
    return source
  }
  app.onPressure = {
    fired.withLock { $0 = true }
    ready.yield()
    ready.finish()
  }
  app.start()
  defer { app.shutdown() }
  let source = try #require(captured)
  source.add(data: 1)
  let timeout = Task {
    try? await Task.sleep(for: .seconds(5))
    ready.finish()
  }
  for await _ in stream {}
  timeout.cancel()
  #expect(fired.withLock { $0 })
}
