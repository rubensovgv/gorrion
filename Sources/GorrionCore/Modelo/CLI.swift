import FluidAudio
import Foundation

public enum GorrionCLI {
  static func write(_ text: String) { FileHandle.standardError.write(Data((text + "\n").utf8)) }
  public static func run(arguments: [String]) async -> Int32? {
    let a = arguments
    func arg(_ flag: String) -> String? {
      guard let i = a.firstIndex(of: flag), a.indices.contains(i + 1), !a[i + 1].hasPrefix("--")
      else { return nil }
      return a[i + 1]
    }
    guard
      let action = a.first(where: {
        [
          "--import-key", "--import-groq-key", "--list-models", "--install-model", "--transcribe",
          "--import-handy",
        ].contains($0)
      })
    else { return nil }
    AppLogger.mirrorsToConsole = false
    AppLogger.minimumLevel = .error
    let catalog = Catalog(
      root: arg("--data-dir").map { URL(fileURLWithPath: $0) } ?? Catalog.standard)
    let pipeline = Pipeline(catalog: catalog)
    do {
      let store = try Store(catalog.root)
      var settings = try store.settings()
      Idioma.usar(settings.interfaceLanguage)
      var terms = try store.read("terms", [DictionaryTerm]())
      let invalid = Failure(t("Argumentos incorrectos", "Invalid arguments"))
      switch action {
      case "--list-models":
        for m in catalog.models {
          print(
            m.id.rawValue, m.sizeBytes,
            m.state == .installed ? t("Instalado", "Installed") : t("Disponible", "Available"))
        }
      case "--import-key", "--import-groq-key":
        guard let value = arg(action),
          let provider = action == "--import-key"
            ? APIProvider.allCases.first(where: { $0.rawValue.lowercased() == value.lowercased() })
            : .groq, let file = action == "--import-key" ? arg(value) : value
        else { throw invalid }
        let key = try String(contentsOfFile: file, encoding: .utf8).trimmingCharacters(
          in: .whitespacesAndNewlines)
        guard await provider.client.check(key) != .invalid else {
          throw Failure(t("No se pudo validar la clave", "Could not verify key"))
        }
        try Key.save(key, for: provider)
      case "--install-model":
        guard let name = arg(action), let id = EngineID(rawValue: name) else { throw invalid }
        try await catalog.install(id) { _ in }
      case "--import-handy":
        let before = terms.count
        for word in Words.handy
        where !terms.contains(where: { $0.term.caseInsensitiveCompare(word) == .orderedSame }) {
          terms.append(.init(term: word))
        }
        try store.set("terms", terms)
        print(t("Términos importados", "Imported terms"), terms.count - before)
      default:
        guard let file = arg(action) else { throw invalid }
        if let name = arg("--engine") {
          guard let id = EngineID(rawValue: name) else { throw invalid }
          settings.engine = id
        }
        if let lang = arg("--language") { settings.language = lang == "auto" ? nil : lang }
        let start = Date()
        let result = try await pipeline.transcribe(
          URL(fileURLWithPath: file), settings: settings, terms: terms)
        await pipeline.local.clear()
        print(result.text)
        write(
          result.engine.rawValue + " " + String(format: "%.3f s", Date().timeIntervalSince(start)))
        if result.review { write(t("Revisa el texto", "Review the transcript")) }
      }
      return 0
    } catch {
      await pipeline.local.clear()
      write(message(error))
      return 1
    }
  }
}
