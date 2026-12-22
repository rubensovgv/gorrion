import Foundation
import Testing

@testable import GorrionCore

@Test func ronda5Pausa() throws {
  guard let dir = ProcessInfo.processInfo.environment["GORRION_QA_AUDIO"] else { return }
  func wav(_ name: String) throws -> [Float] {
    try Audio.read(URL(fileURLWithPath: dir).appendingPathComponent(name + ".wav"))
  }
  let x = try wav("Fes031")
  for n in ["tecl5", "resp5", "sala5", "sil5", "resp30", "tecl30", "sala30", "R070"] {
    let a = try wav(n)
    let r = Voice.analyze(
      Array(x.suffix(60000)) + a + (n.hasSuffix("5") ? Array(x.suffix(60000)) : []))
    let review = r.review
    #expect(!review, "Pausa \(n)")
  }
}
