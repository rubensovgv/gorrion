import Foundation
import Testing

@testable import GorrionCore

@Test @MainActor func recoveryAndKeys() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  #expect(app.shortcuts[.cancel] == Shortcut(keyCode: 53, modifiers: 1 << 17))
  let original = app.shortcuts[.toggle]
  app.setShortcut(.init(keyCode: 54, modifiers: 1 << 20), for: .toggle)
  #expect(app.shortcuts[.toggle] == original)
  app.setShortcut(.init(keyCode: 53, modifiers: 0), for: .cancel)
  let reload = try LiveGorrion(directory: root)
  #expect(reload.shortcuts[.cancel]?.modifiers == 0)
  let id = UUID()
  try Data(repeating: 0, count: 64000).write(to: app.store.audio(id))
  app.recover()
  #expect(app.history.first?.status == .failed)
  app.current = Job(id: id, settings: app.settings, deliver: true)
  app.restorePhase()
  app.cancel()
  #expect(app.phase == .idle)
  #expect(app.history.first?.status == .failed)
  app.sendCopy = { _ in 1 }
  let job = Job(id: id, settings: app.settings, deliver: false)
  app.current = job
  await app.complete(
    job, .now, .success(.init(text: "Hola mundo", engine: .whisperTurbo, review: false, used: [])))
  #expect(app.stats.wordsTotal == 2)
  #expect(app.notice == .delivered(words: 2, pasted: false, fallback: .whisperTurbo, incomplete: false))
  for engine in [EngineID.whisperBase, .whisperTurbo] {
    let folder = app.pipeline.catalog.folder(engine)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    try Data().write(to: app.pipeline.catalog.path(engine))
  }
  app.settings.engine = .whisperBase
  app.uninstall(.whisperBase)
  #expect(app.settings.engine == .whisperTurbo)
}
@Test func cuts() {
  var x = [Float](repeating: 0.004, count: 160000)
  x[80000] = 1
  let result = Audio.chunks(x, seconds: 60)
  #expect(result.reduce(0) { $0 + $1.samples.count } == x.count)
  #expect(Groq().seconds == 60)
}
@Test func ordinary() {
  let terms = ["Notion", "Cursor", "Musiks+", "Meta"].map { DictionaryTerm(term: $0) }
  let sample = "La noción de cursos y gráficos es mi meta."
  #expect(Words.correct(sample, terms, fillers: true).0 == sample)
  for (a, b) in [("¿eh?", ""), ("Eh.", ""), ("Uh-huh", "Uh-huh"), ("um, uhm, er, yes", "yes")] {
    #expect(Words.correct(a, [], fillers: true).0 == b)
  }
}
@Test func migrateStats() throws {
  struct Old: Encodable { var days: [Date: Totals.Day] }
  let a = Calendar.current.startOfDay(for: .now)
  let data = try JSONEncoder().encode(
    Old(days: [a: .init(local: 4, count: 1), a.addingTimeInterval(3600): .init(cloud: 5, count: 1)])
  )
  let migrated = try JSONDecoder().decode(Totals.self, from: data)
  #expect(migrated.stats.wordsToday == 9)
  #expect(migrated.stats.days.count == 1)
}
