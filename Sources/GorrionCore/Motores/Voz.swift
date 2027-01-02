import Accelerate
internal import CWhisper
import Foundation
import Synchronization

private final class VADPool: @unchecked Sendable {
  private let lock = Mutex<OpaquePointer?>(nil)
  func detect(_ samples: [Float]) -> [Float] {
    let path =
      Bundle.main.url(forResource: "silero", withExtension: "bin")
      ?? Catalog.home.appendingPathComponent("Library/Caches/gorrion-vendor/silero.bin")
    guard FileManager.default.fileExists(atPath: path.path) else { return [] }
    return lock.withLock { cached in
      if cached == nil {
        var config = whisper_vad_default_context_params()
        config.use_gpu = false
        config.n_threads = 1
        cached = whisper_vad_init_from_file_with_params(path.path, config)
      }
      guard let ctx = cached,
        whisper_vad_detect_speech(ctx, samples, Int32(samples.count)),
        let ptr = whisper_vad_probs(ctx)
      else { return [] }
      return Array(UnsafeBufferPointer(start: ptr, count: Int(whisper_vad_n_probs(ctx))))
    }
  }
  func release() {
    lock.withLock { cached in
      if let ctx = cached {
        whisper_vad_free(ctx)
        cached = nil
      }
    }
  }
}

enum Voice {
  private static let vad = VADPool()
  static let quiet: Void = {
    setenv("GGML_METAL_NO_RESIDENCY", "1", 1)
    whisper_log_set({ _, _, _ in }, nil)
  }()
  static func releaseVAD() { vad.release() }
  static func probabilities(_ samples: [Float]) -> [Float] {
    _ = quiet
    return vad.detect(samples)
  }
  static func speech(_ x: [Float]) -> [Float] {
    analyze(x).samples
  }
  static func detected(_ x: [Float]) -> [Float] { analyze(x).samples }
  static func analyze(_ x: [Float], engine: EngineID? = nil) -> (
    samples: [Float], seconds: Double, review: Bool
  ) {
    guard !x.isEmpty else { return ([], 0, false) }
    var padded =
      x.count < 24000
      ? [Float](repeating: 0, count: 3200) + x + [Float](repeating: 0, count: 19200) : x
    var probs = probabilities(padded)
    guard !probs.isEmpty else { return (x, 0, false) }
    func evidence(_ p: [Float]) -> Bool {
      p.contains { $0 > 0.6 } || p.lazy.filter { $0 > 0.18 }.prefix(3).count == 3
    }
    let initial = evidence(probs) ? probs.indices.filter { probs[$0] > 0.12 } : []
    var previous = -1
    var review = false
    for next in initial + [probs.count] {
      let start = previous + 1
      previous = next
      guard next - start > 93 || initial.isEmpty else { continue }
      let range = (start * 512)..<min(next * 512, padded.count)
      guard !range.isEmpty else { continue }
      let gap = Array(padded[range])
      let levels = stride(from: 0, to: gap.count, by: 320).map {
        vDSP.maximumMagnitude(gap[$0..<min($0 + 320, gap.count)])
      }.sorted()
      let peak = levels[levels.count * 95 / 100]
      guard peak > 0.00002, peak < 0.08 else { continue }
      let boosted = vDSP.clip(vDSP.multiply(0.35 / peak, gap), to: -0.5...0.5)
      let extra = probabilities(boosted)
      if peak > 0.0002, evidence(extra),
        boosted.count < 48000 || extra.lazy.filter({ $0 > 0.65 }).prefix(4).count == 4
      {
        padded.replaceSubrange(range, with: boosted)
        for k in extra.indices where start + k < next { probs[start + k] = extra[k] }
      } else if !review && gap.count >= 48000 {
        var streak = 0
        for probability in extra.dropFirst(7).dropLast(7) {
          streak = probability > 0.32 ? streak + 1 : 0
          if streak >= 5 {
            review = true
            break
          }
        }
      }
    }
    guard evidence(probs) else { return ([], 0, review) }
    let strong = probs.indices.filter { probs[$0] > 0.12 }
    var result = [Float]()
    result.reserveCapacity(padded.count)
    let longParakeet = engine == .parakeetV3 && x.count > 30 * 16000
    let preroll = longParakeet ? 16000 : 3840
    let tail = longParakeet ? 16000 : 4480
    var start = x.count < 32000 ? 0 : max(0, (strong.first ?? 0) * 512 - preroll)
    var last = start
    for frame in strong {
      let i = frame * 512
      if i - last > 48000 {
        result += padded[start..<min(last + 12800, padded.count)]
        start = max(0, i - 12800)
      }
      last = i
    }
    result += padded[start..<(x.count < 32000 ? padded.count : min(last + tail, padded.count))]
    let peak = vDSP.maximumMagnitude(result)
    if peak > 0 && peak < 0.03 {
      var scale = 0.35 / peak
      let count = vDSP_Length(result.count)
      result.withUnsafeMutableBufferPointer { buf in
        if let base = buf.baseAddress { vDSP_vsmul(base, 1, &scale, base, 1, count) }
      }
    }
    return (result, Double(strong.count) * 0.032, review)
  }
  static func clean(_ raw: String, trailingSilence: Bool) -> String {
    guard raw.contains(where: { $0.isLetter || $0.isNumber }) else { return "" }
    let tail =
      #"(?:gracias por ver (?:el|este) v[ií]deo|subt[ií]tulos (?:realizados )?por la comunidad de amara\.org|thanks? (?:you )?for watching|thank you for watching|subtitles by (?:the )?amara\.org community)"#
    let pattern = "(?i)" + (trailingSilence ? "(?:^|\\s+)" : "^\\s*") + "[¡!]*" + tail + "[.!\\s]*$"
    return raw.replacingOccurrences(of: pattern, with: "", options: .regularExpression)
      .replacingOccurrences(of: #"[¿¡\s]+$"#, with: "", options: .regularExpression)
      .trimmingCharacters(in: .whitespacesAndNewlines)
  }
  static func confirmedEnd(_ text: String, _ second: String) -> String? {
    let words = text.split(whereSeparator: { $0.isWhitespace })
    let suffix = second.split(whereSeparator: { $0.isWhitespace }).suffix(5).map {
      Words.key(String($0))
    }
    guard suffix.count == 5, words.count >= 5 else { return nil }
    return words.suffix(5).map { Words.key(String($0)) } == suffix ? text : nil
  }
  static func looping(_ text: String, seconds: Double) -> Bool {
    if Double(text.count) > 40 + seconds * 30 { return true }
    return collapsed(text) != text
  }
  private static let numbers = Set(
    """
    cero uno una un dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciseis diecisiete dieciocho diecinueve veinte treinta cuarenta cincuenta sesenta setenta ochenta noventa cien ciento doscientos trescientos cuatrocientos quinientos seiscientos setecientos ochocientos novecientos mil millon millones
    zero oh one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety hundred thousand million billion
    """.split(whereSeparator: { $0.isWhitespace }).map(String.init))
  private static func numerical(_ key: String) -> Bool {
    key.contains(where: { $0.isNumber }) || numbers.contains(key) || key.hasPrefix("veinti")
      || ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"].contains {
        prefix in key.hasPrefix(prefix) && numbers.contains(String(key.dropFirst(prefix.count)))
      }
  }
  static func collapsed(_ text: String) -> String {
    let fixed = text.replacingOccurrences(
      of: #"(?i)\b(\p{L}{1,3})\1{5,}\b"#, with: "$1", options: .regularExpression)
    let words = fixed.split(whereSeparator: { $0.isWhitespace })
    guard words.count >= 8 else { return fixed }
    let keys = words.map { Words.key(String($0)) }
    var i = 0
    var output = [Substring]()
    while i < words.count {
      var end = i + 1
      for n in 1..<(min(96, (words.count - i) / 4) + 1) where keys[i] == keys[i + n] {
        let phrase = keys[i..<i + n]
        if numericPhrase(phrase) { continue }
        var cursor = i + n
        while cursor + n <= words.count && keys[cursor..<cursor + n].elementsEqual(phrase) {
          cursor += n
        }
        if cursor - i >= (n == 1 ? 8 : 4 * n) {
          output += words[i..<i + n]
          end = cursor
          break
        }
      }
      if end == i + 1 { output.append(words[i]) }
      i = end
    }
    return output.count == words.count ? fixed : output.joined(separator: " ")
  }
  private static func numericPhrase(_ phrase: ArraySlice<String>) -> Bool {
    phrase.contains(where: numerical)
      && phrase.allSatisfy {
        numerical($0) || ["y", "and", "punto", "coma", "point", "dot"].contains($0)
      }
  }
  static func doubtful(_ text: String, voice: Double) -> Bool {
    let words = text.split(whereSeparator: { $0.isWhitespace })
    if words.count >= 6 {
      let keys = words.map { Words.key(String($0)) }
      for i in keys.indices where numerical(keys[i]) {
        for n in 1..<((keys.count - i) / 12 + 1) where keys[i] == keys[i + n] {
          let phrase = keys[i..<i + n]
          if numericPhrase(phrase)
            && (1..<12).allSatisfy({ offset in
              let start = i + offset * n
              return keys[start..<start + n].elementsEqual(phrase)
            })
          {
            return true
          }
        }
      }
      let suffix = keys.suffix(128)
      for count in 3...min(64, suffix.count / 2) {
        let phrase = suffix.suffix(count)
        if phrase.elementsEqual(suffix.dropLast(count).suffix(count)) && !numericPhrase(phrase) {
          return true
        }
      }
    }
    return text.isEmpty || collapsed(text) != text
      || (voice >= 4 && Double(words.count) < voice * 0.8)
      || text.range(
        of: #"(?i)(\p{L}{1,3})\1{5,}"#, options: .regularExpression)
        != nil
  }
}
