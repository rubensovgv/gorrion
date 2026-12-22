import Foundation
import Testing

@testable import GorrionCore

@Test func dictionary() {
  let terms = [
    "Papelink", "Musiksbox", "commiteado", "pusheando", "Supabase", "Kie", "Ram", "skill", "UI",
    "A/B", "ABO", "ONU", "hero section", "Claude Code",
  ].map {
    DictionaryTerm(
      term: $0, soundsLike: [$0.lowercased()] + ($0 == "Papelink" ? ["papel ink"] : []))
  }
  let unchanged = "Creo que aquí hay un gran cambio. Quiero que me digas cómo hacer una prueba."
  #expect(Words.correct(unchanged, terms, fillers: true).0 == unchanged)
  for (input, expected) in [
    ("Papel ink, musiks box.", "Papelink, Musiksbox."),
    ("He comiteado y estoy puseando.", "He commiteado y estoy pusheando."),
    ("Supa base y Claude code.", "Supabase y Claude Code."),
    ("kie, ram, ui, a/b, abo, onu.", "Kie, Ram, UI, A/B, ABO, ONU."),
    ("Una hero section.", "Una hero section."), ("Comiteado.", "Commiteado."),
    ("Eh, vamos, mmm a casa.", "Vamos, a casa."),
  ] {
    #expect(Words.correct(input, terms, fillers: true).0 == expected)
  }
  #expect(
    Words.correct(
      "¿Uso clod cod?", [.init(term: "Claude Code", soundsLike: ["clod cod"])], fillers: false
    ).0 == "¿Uso Claude Code?")
  #expect(Words.prompt(terms + terms + terms).utf8.count <= 224)
}
@Test @MainActor func persistence() throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let db = try Store(root)
  try db.set("settings", ["engine": "whisperSmall", "language": "en", "interfaceLanguage": "es"])
  let app = try LiveGorrion(directory: root)
  #expect(app.settings.engine == .whisperSmall)
  #expect(app.settings.historyLimit == 20)
  app.settings.interfaceLanguage = .en
  #expect(app.settings.language == "en")
  #expect(app.models[0].languages.contains("languages"))
  app.settings.language = nil
  app.settings.historyLimit = 1
  let id = UUID()
  try Data(repeating: 0, count: 64000).write(to: db.audio(id))
  app.recover()
  #expect(app.history.first?.duration == 1)
  let e = HistoryEntry(
    id: UUID(), createdAt: .now, duration: 1, text: "uno dos tres", engine: .groqTurbo,
    status: .done, errorMessage: nil, appName: nil, processingTime: nil, hasAudio: false)
  app.history.insert(e, at: 0)
  app.totals.add(e)
  app.saveHistory()
  let restored = try LiveGorrion(directory: root)
  #expect(restored.settings.language == nil)
  #expect(restored.stats.wordsTotal == 3)
  #expect(restored.stats.secondsSaved == 3.5)
  #expect(restored.history.count == 2)
  restored.history[1].createdAt = .now.addingTimeInterval(-90000)
  restored.saveHistory()
  #expect(FileManager.default.fileExists(atPath: db.audio(id).path))
  restored.delete(id)
  restored.delete(e.id)
  let again = try LiveGorrion(directory: root)
  #expect(again.stats.wordsTotal == 3)
  #expect(again.history.isEmpty)
}
