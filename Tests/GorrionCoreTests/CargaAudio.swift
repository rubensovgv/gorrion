import AVFoundation
import Foundation
import Synchronization
import Testing

@testable import GorrionCore

@Test @MainActor func ronda7Carga() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  let a = UUID()
  let b = UUID()
  let started = Mutex(0)
  app.loadPlayback = { _ in
    started.withLock { $0 += 1 }
    try? await Task.sleep(for: .seconds(2))
    return Data()
  }
  app.togglePlayback(a)
  #expect(app.playingEntry == a)
  for _ in 0..<100 where started.withLock({ $0 }) < 1 {
    try await Task.sleep(for: .milliseconds(5))
  }
  app.togglePlayback(b)
  #expect(app.playingEntry == b)
  for _ in 0..<100 where started.withLock({ $0 }) < 2 {
    try await Task.sleep(for: .milliseconds(5))
  }
  #expect(started.withLock { $0 } == 2)
  app.togglePlayback(b)
  try await Task.sleep(for: .milliseconds(100))
  #expect(app.playingEntry == nil && app.notice == nil)
}

@Test @MainActor func posicionDuranteCarga() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.loadPlayback = { _ in
    try await Task.sleep(for: .seconds(5))
    return Data()
  }
  let a = UUID()
  let b = UUID()
  app.togglePlayback(a)
  app.seekPlayback(to: 0.25)
  app.seekPlayback(to: 0.75)
  #expect(app.playbackProgress == 0.75)
  app.togglePlayback(b)
  #expect(app.playbackProgress == 0)
  app.seekPlayback(to: 0.5)
  app.togglePlayback(b)
  #expect(app.playbackProgress == 0)
  var at: Double?
  app.startPlayback = { player in
    at = player.currentTime
    return true
  }
  app.loadPlayback = { _ in try Audio.flac([Float](repeating: 0, count: 16000)) }
  app.togglePlayback(a)
  app.seekPlayback(to: 0.6)
  for _ in 0..<100 where at == nil {
    try await Task.sleep(for: .milliseconds(10))
  }
  #expect(abs((at ?? -1) - 0.6) < 0.02)
}
