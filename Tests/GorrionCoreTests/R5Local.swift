import Foundation
import Testing

@testable import GorrionCore

@Test func ronda5Muletilla() async throws {
  guard let dir = ProcessInfo.processInfo.environment["GORRION_QA_AUDIO"],
    let models = ProcessInfo.processInfo.environment["GORRION_TEST_MODELS"]
  else { return }
  var p = Pipeline(catalog: Catalog(root: URL(fileURLWithPath: models)), getKey: { _ in nil })
  p.override = { _, id in
    if id.isCloud { Issue.record("No debe salir del Mac") }
    return id == .parakeetV3 ? "Uh" : "Ok"
  }
  var s = AppSettings()
  s.engine = .parakeetV3
  let r = try await p.transcribe(
    URL(fileURLWithPath: dir).appendingPathComponent("s15_bajo.wav"), settings: s, terms: [])
  #expect(r.text == "Ok" && r.engine == .whisperTurbo && !r.review)
  p.override = { _, id in id == .parakeetV3 ? "Uh" : "Un viaje en barco" }
  let strange = try await p.transcribe(
    URL(fileURLWithPath: dir).appendingPathComponent("s15_bajo.wav"), settings: s, terms: [])
  #expect(strange.review)
}
