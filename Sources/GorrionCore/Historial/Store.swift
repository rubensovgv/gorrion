import Foundation
import OSLog
import SQLite3

func report(_ operation: StaticString, _ error: Error) {
  Logger(subsystem: "com.sovgv.gorrion", category: "motor").error(
    "\(String(describing:operation),privacy:.public) \((error as NSError).code,privacy:.public)")
}
func mark(_ step: StaticString) {
  Logger(subsystem: "com.sovgv.gorrion", category: "tiempos").notice(
    "\(String(describing:step),privacy:.public)")
}
func message(_ error: Error) -> String {
  if let failure = error as? Failure { return failure.localizedDescription }
  if error is URLError { return t("Sin conexión", "No connection") }
  return t("No se pudo completar la operación", "Operation failed")
}
struct Record: Codable {
  let id: UUID, date: Date, duration: Double, text: String, engine: EngineID?, status: EntryStatus,
    error: String?, app: String?, time: Double?, resolvedAt: Date?
  init(_ e: HistoryEntry) {
    id = e.id
    date = e.createdAt
    resolvedAt = e.resolvedAt
    duration = e.duration
    text = e.text
    engine = e.engine
    status = e.status
    error = HistoryError.code(e.errorMessage)
    app = e.appName
    time = e.processingTime
  }
  func entry(_ audio: Bool) -> HistoryEntry {
    var entry = HistoryEntry(
      id: id, createdAt: date, duration: duration, text: text, engine: engine, status: status,
      errorMessage: HistoryError.label(error), appName: app, processingTime: time, hasAudio: audio)
    entry.resolvedAt = resolvedAt
    return entry
  }
}
final class Store {
  let root: URL
  private let db: OpaquePointer
  static var failure: Failure {
    Failure(t("No se pudo guardar el historial", "Could not save history"))
  }
  init(_ root: URL) throws {
    self.root = root
    try FileManager.default.createDirectory(
      at: root, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    let path = root.appendingPathComponent("Gorrion.sqlite").path
    let existing = FileManager.default.fileExists(atPath: path)
    var ptr: OpaquePointer?
    guard sqlite3_open(path, &ptr) == SQLITE_OK,
      let ptr
    else {
      sqlite3_close(ptr)
      throw Self.failure
    }
    db = ptr
    sqlite3_busy_timeout(db, 1000)
    try exec("CREATE TABLE IF NOT EXISTS state (name TEXT PRIMARY KEY, value BLOB NOT NULL)")
    if !existing { try set("settings", AppSettings()) }
  }
  deinit { sqlite3_close(db) }
  func exec(_ sql: String) throws {
    guard sqlite3_exec(db, sql, nil, nil, nil) == SQLITE_OK else { throw Self.failure }
  }
  func audio(_ id: UUID) -> URL { root.appendingPathComponent(id.uuidString + ".pcm") }
  func set<T: Encodable>(_ key: String, _ value: T) throws {
    var stmt: OpaquePointer?
    defer { sqlite3_finalize(stmt) }
    guard
      sqlite3_prepare_v2(db, "INSERT OR REPLACE INTO state VALUES (?,?)", -1, &stmt, nil)
        == SQLITE_OK
    else { throw Self.failure }
    let copy = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
    sqlite3_bind_text(stmt, 1, key, -1, copy)
    let data = try JSONEncoder().encode(value)
    guard
      data.withUnsafeBytes({ sqlite3_bind_blob(stmt, 2, $0.baseAddress, Int32($0.count), copy) })
        == SQLITE_OK, sqlite3_step(stmt) == SQLITE_DONE
    else { throw Self.failure }
  }
  func read<T: Decodable>(_ key: String, _ fallback: T) throws -> T {
    var stmt: OpaquePointer?
    defer { sqlite3_finalize(stmt) }
    guard
      sqlite3_prepare_v2(db, "SELECT value FROM state WHERE name=?", -1, &stmt, nil) == SQLITE_OK
    else { throw Self.failure }
    sqlite3_bind_text(stmt, 1, key, -1, unsafeBitCast(-1, to: sqlite3_destructor_type.self))
    let code = sqlite3_step(stmt)
    if code == SQLITE_DONE { return fallback }
    guard code == SQLITE_ROW, let ptr = sqlite3_column_blob(stmt, 0) else { throw Self.failure }
    let data = Data(bytes: ptr, count: Int(sqlite3_column_bytes(stmt, 0)))
    if key == "settings" { return try JSONDecoder().decode(T.self, from: Self.migrate(data)) }
    return try JSONDecoder().decode(T.self, from: data)
  }
  func records() throws -> [Record] {
    var seen = Set<UUID>()
    func valid(_ r: Record) -> Bool {
      r.duration >= 0 && r.duration.isFinite && seen.insert(r.id).inserted
    }
    if let records = try? read("history", [Record]()), records.allSatisfy(valid) { return records }
    seen.removeAll()
    let name = "damaged-" + UUID().uuidString
    try exec("INSERT INTO state SELECT '\(name)', value FROM state WHERE name='history'")
    var stmt: OpaquePointer?
    defer { sqlite3_finalize(stmt) }
    guard
      sqlite3_prepare_v2(db, "SELECT value FROM state WHERE name='history'", -1, &stmt, nil)
        == SQLITE_OK,
      sqlite3_step(stmt) == SQLITE_ROW, let ptr = sqlite3_column_blob(stmt, 0)
    else { return [] }
    let bytes = Data(bytes: ptr, count: Int(sqlite3_column_bytes(stmt, 0)))
    let items = (try? JSONSerialization.jsonObject(with: bytes)) as? [Any] ?? []
    return items.compactMap { item in
      guard item is [String: Any],
        let record = try? JSONDecoder().decode(
          Record.self, from: JSONSerialization.data(withJSONObject: item)), valid(record)
      else { return nil }
      return record
    }
  }
  static func migrate(_ data: Data) throws -> Data {
    guard let fields = try JSONSerialization.jsonObject(with: data) as? [String: Any],
      var defaults = try JSONSerialization.jsonObject(with: JSONEncoder().encode(AppSettings()))
        as? [String: Any]
    else { throw Self.failure }
    defaults["welcomed"] = true
    for (k, v) in fields {
      var candidate = defaults
      candidate[k] = v
      if (try? JSONDecoder().decode(
        AppSettings.self, from: JSONSerialization.data(withJSONObject: candidate))) != nil
      {
        defaults = candidate
      }
    }
    var s = try JSONDecoder().decode(
      AppSettings.self, from: JSONSerialization.data(withJSONObject: defaults))
    if !(1...10000).contains(s.historyLimit) { s.historyLimit = 20 }
    if s.fallbackEngine?.isCloud == true { s.fallbackEngine = nil }
    if let l = s.language, !(2...8).contains(l.count) || !l.allSatisfy({ $0.isLetter || $0 == "-" })
    {
      s.language = nil
    }
    return try JSONEncoder().encode(s)
  }
  func settings() throws -> AppSettings {
    var legacy = AppSettings()
    legacy.welcomed = true
    var s = try read("settings", legacy)
    if try read("automaticLanguage", false) { s.language = nil }
    return s
  }
}

enum HistoryError {
  static let labels: [String: (String, String)] = [
    "missingKey": ("Sin clave", "Key missing"),
    "noVoice": ("No se detectó voz", "No speech detected"),
    "empty": ("Sin texto", "Empty transcript"),
    "offline": ("Sin conexión", "No connection"),
    "timeout": ("Se agotó el tiempo", "Transcription timed out"),
    "failed": ("No se pudo completar la operación", "Operation failed"),
    "noAudio": ("No llega audio", "No audio received"),
    "space": ("Queda poco espacio", "Low disk space"),
    "microphone": ("Sin micrófono", "No microphone"),
    "permission": ("Permite el acceso al micrófono", "Allow microphone access"),
    "open": ("No se pudo iniciar la grabación", "Recording could not start"),
    "whisper": ("Whisper no terminó", "Whisper did not finish"),
    "whisperLoad": ("No se pudo abrir Whisper", "Could not open Whisper"),
    "save": ("No se pudo guardar el historial", "Could not save history"),
    "limit": ("Límite alcanzado", "Rate limit reached"),
    "credit": ("Sin saldo", "No credit left"),
    "key": ("Clave rechazada", "Key rejected"),
    "audio": ("Audio rechazado", "Audio rejected"),
    "response": ("Respuesta incorrecta", "Invalid response"),
    "unavailable": ("No responde", "No response"),
  ]
  static func code(_ value: String?) -> String? {
    guard let value else { return nil }
    for provider in APIProvider.allCases
    where [provider.name + " sin clave", provider.name + " key missing"].contains(value) {
      return provider.name + " · missingKey"
    }
    let parts = value.components(separatedBy: " · ")
    guard let last = parts.last,
      let key = labels.first(where: { $0.value.0 == last || $0.value.1 == last })?.key
    else { return value }
    return (parts.dropLast() + [key]).joined(separator: " · ")
  }
  static func label(_ value: String?) -> String? {
    guard let value = code(value) else { return nil }
    let parts = value.components(separatedBy: " · ")
    guard let last = parts.last, let pair = labels[last] else { return value }
    return (parts.dropLast() + [t(pair.0, pair.1)]).joined(separator: " · ")
  }
}
