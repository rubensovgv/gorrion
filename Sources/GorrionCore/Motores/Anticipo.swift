import CryptoKit
import Foundation

actor PrefixCache {
  private var results = [SHA256.Digest: Pipeline.Part]()
  private static func digest(_ samples: [Float]) -> SHA256.Digest {
    samples.withUnsafeBytes { SHA256.hash(data: $0) }
  }
  func get(_ samples: [Float]) -> Pipeline.Part? { results[Self.digest(samples)] }
  func process(file: URL, pipeline: Pipeline, options: AppSettings, terms: [DictionaryTerm]) async {
    var offset: UInt64 = 0
    var local = options
    local.fallbackEnabled = false
    local.rescueWithAPI = false
    do {
      while !Task.isCancelled {
        try await Task.sleep(for: .seconds(1), tolerance: .milliseconds(200))
        guard let size = try? Audio.size(file), size > Int(offset) + 90 * 64000 else { continue }
        let handle = try FileHandle(forReadingFrom: file)
        defer { try? handle.close() }
        try handle.seek(toOffset: offset)
        guard let bytes = try handle.read(upToCount: 91 * 64000) else { return }
        let usable = bytes.count & ~3
        guard usable > 0 else { return }
        let samples = bytes.prefix(usable).withUnsafeBytes { Array($0.bindMemory(to: Float.self)) }
        guard let piece = Audio.chunks(samples, seconds: 90).first,
          piece.samples.count < samples.count
        else { return }
        let (audio, seconds, review) = Voice.analyze(piece.samples, engine: options.engine)
        if review { return }
        if !audio.isEmpty {
          let result = try await pipeline.resolve(
            audio, voice: seconds, id: options.engine, options: local, terms: terms)
          guard !result.text.isEmpty, !result.review, !Task.isCancelled else { return }
          results[Self.digest(piece.samples)] = result
        }
        offset += UInt64(piece.samples.count * 4)
      }
    } catch { if !Task.isCancelled { report("prefix", error) } }
  }
}
