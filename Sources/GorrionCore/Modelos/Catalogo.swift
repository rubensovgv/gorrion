import CryptoKit
import Foundation

struct Failure: LocalizedError {
  let errorDescription: String?
  let api: EngineID?
  init(_ text: String, api: EngineID? = nil) {
    errorDescription = text
    self.api = api
  }
}
struct Asset: Sendable {
  let name: String
  let bytes: Int64
  let hash: String
  let url: String
  func valid(_ file: URL) -> Bool {
    let fd = open(file.path, O_RDONLY)
    guard fd >= 0 else { return false }
    defer { close(fd) }
    var st = stat()
    guard fstat(fd, &st) == 0, st.st_size == bytes else { return false }
    var hasher = SHA256()
    var buf = [UInt8](repeating: 0, count: 1_048_576)
    var total: Int64 = 0
    while true {
      let n = buf.withUnsafeMutableBytes { raw -> Int in
        guard let base = raw.baseAddress else { return -1 }
        while true {
          let r = Darwin.read(fd, base, raw.count)
          if r < 0 && errno == EINTR { continue }
          return r
        }
      }
      if n < 0 { return false }
      if n == 0 { break }
      total += Int64(n)
      hasher.update(data: buf.prefix(n))
    }
    guard total == bytes else { return false }
    return hasher.finalize().map { String(format: "%02x", $0) }.joined() == hash
  }
}
struct Catalog: Sendable {
  static let home = FileManager.default.homeDirectoryForCurrentUser
  static let standard = home.appendingPathComponent("Library/Application Support/Gorrion")
  let root: URL
  var session = Network.session
  var assets: [Asset]?
  func folder(_ id: EngineID) -> URL { root.appendingPathComponent("Models/" + id.rawValue) }
  func path(_ id: EngineID) -> URL {
    id == .parakeetV3 ? folder(id) : folder(id).appendingPathComponent(id.files.first?.name ?? "")
  }
  func source(_ asset: Asset) -> URL? {
    [
      "Library/Application Support/superwhisper",
      "Library/Application Support/com.pais.handy/models",
      "Library/Application Support/Handy/models", ".cache/whisper.cpp", "whisper.cpp/models",
      "Library/Application Support/FluidAudio/Models/parakeet-tdt-0.6b-v3-coreml",
    ].map { Self.home.appendingPathComponent($0 + "/" + asset.name) }.first {
      (try? $0.resourceValues(forKeys: [.fileSizeKey]).fileSize) == Int(asset.bytes)
    }
  }
  var models: [ModelInfo] {
    [EngineID.parakeetV3, .whisperTurbo, .whisperLarge, .whisperSmall, .whisperBase].enumerated()
      .map { i, id in
        let p = id == .parakeetV3
        let url = p ? "FluidInference/parakeet-tdt-0.6b-v3-coreml" : "ggerganov/whisper.cpp"
        var state: ModelState = .notInstalled
        if (assets ?? id.files).allSatisfy({
          FileManager.default.fileExists(atPath: folder(id).appendingPathComponent($0.name).path)
        }) {
          state = .installed
        } else if let file = id.files.first, let found = source(file) {
          state = .foundOnDisk(
            source: found.deletingLastPathComponent().lastPathComponent)
        }
        return ModelInfo(
          id: id,
          name: [
            "Parakeet V3", "Whisper Large V3 Turbo", "Whisper Large V3", "Whisper Small",
            "Whisper Base",
          ][i], sizeBytes: (assets ?? id.files).reduce(0) { $0 + $1.bytes },
          speed: [5, 4, 2, 4, 5][i],
          accuracy: [3, 3, 3, 2, 1][i],
          languages: p ? t("25 idiomas", "25 languages") : t("99 idiomas", "99 languages"),
          pageURL: URL(string: "https://huggingface.co/" + url)!, state: state)
      }
  }
  func existing(_ id: EngineID, _ asset: Asset) -> Int64 {
    let file = folder(id).appendingPathExtension("partial").appendingPathComponent(asset.name)
    return min(
      asset.bytes, Int64((try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0))
  }
  func downloaded(_ id: EngineID) -> Int64 {
    (assets ?? id.files).reduce(0) { $0 + existing(id, $1) }
  }
  func install(_ id: EngineID, progress: @Sendable (ModelState) async -> Void) async throws {
    guard let info = models.first(where: { $0.id == id }) else {
      throw Failure(t("Modelo desconocido", "Unknown model"))
    }
    if info.state == .installed { return }
    let fm = FileManager.default
    let stage = folder(id).appendingPathExtension("partial")
    var done = downloaded(id)
    var last = Date()
    await progress(.downloading(progress: Double(done) / Double(info.sizeBytes)))
    for asset in assets ?? id.files {
      try Task.checkCancellation()
      let dst = stage.appendingPathComponent(asset.name)
      try fm.createDirectory(at: dst.deletingLastPathComponent(), withIntermediateDirectories: true)
      let previous = existing(id, asset)
      if !fm.fileExists(atPath: dst.path), let src = source(asset), asset.valid(src) {
        if clonefile(src.path, dst.path, 0) != 0 { try fm.copyItem(at: src, to: dst) }
      }
      if !fm.fileExists(atPath: dst.path) { try Data().write(to: dst) }
      if existing(id, asset) < asset.bytes {
        for try await offset in try FileStream.download(session, asset, dst) {
          try Task.checkCancellation()
          if Date().timeIntervalSince(last) >= 0.125 && offset >= previous {
            await progress(
              .downloading(progress: Double(done + offset - previous) / Double(info.sizeBytes)))
            last = Date()
          }
        }
      }
      done += asset.bytes - previous
    }
    try Task.checkCancellation()
    await progress(.downloading(progress: 1))
    let start = Date()
    var checking = false
    for asset in assets ?? id.files {
      try Task.checkCancellation()
      let dst = stage.appendingPathComponent(asset.name)
      if !checking, Date().timeIntervalSince(start) > 0.5 {
        checking = true
        await progress(.verifying)
      }
      guard asset.valid(dst) else {
        try fm.removeItem(at: dst)
        throw Failure(t("El archivo está dañado", "Corrupt file"))
      }
    }
    try Task.checkCancellation()
    if fm.fileExists(atPath: folder(id).path) { try fm.removeItem(at: folder(id)) }
    try fm.moveItem(at: stage, to: folder(id))
  }
}
