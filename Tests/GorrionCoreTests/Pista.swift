import Foundation
import Testing

@testable import GorrionCore

private let vocabulary = [
  "Papelink", "Musiksbox", "Supabase", "Claude Code", "Klaviyo", "Etxeberria", "Vercel",
].map { DictionaryTerm(term: $0) }
@Test func pistaCerrada() {
  #expect(Words.prompt([]).isEmpty)
  #expect(Words.prompt(vocabulary).hasSuffix("Vercel."))
  let limit = Words.prompt([
    .init(term: String(repeating: "á", count: 111) + "a"), .init(term: "b"),
  ])
  #expect(limit.utf8.count == 224 && limit.hasSuffix("."))
  #expect(Words.prompt([.init(term: "Texto.")]) == "Texto.")
}
@Test func pistaReal() async throws {
  let env = ProcessInfo.processInfo.environment
  guard let m = env["GORRION_TEST_MODELS"], let q = env["GORRION_QA_AUDIO"],
    let d = env["GORRION_QA_DICT"]
  else { return }
  let p = Pipeline(catalog: Catalog(root: URL(fileURLWithPath: m)), getKey: { _ in nil })
  var s = AppSettings()
  s.engine = .whisperTurbo
  s.fallbackEnabled = false
  s.rescueWithAPI = false
  for i in 1...4 {
    let result = try await p.transcribe(
      URL(fileURLWithPath: d).appendingPathComponent("\(i).wav"), settings: s, terms: vocabulary)
    #expect(result.text.hasSuffix("."), "Frase \(i)")
  }
  for n in ["sil5", "tecl5", "resp5", "sala5"] {
    let result = try await p.transcribe(
      URL(fileURLWithPath: q).appendingPathComponent(n + ".wav"), settings: s, terms: vocabulary)
    #expect(result.text.isEmpty)
  }
  await p.local.clear()
}
