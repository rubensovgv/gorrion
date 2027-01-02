import AppKit
import Foundation
import Synchronization

enum Words {
  private static let spellCache = Mutex<[String: Bool]>([:])
  private static let spanish = Locale(identifier: "es")
  private static let fillerRegex = try! NSRegularExpression(
    pattern: #"(?i)(?<![\w-])[¿¡]?(?:eh+|em+m+|mmm+|uh+|uh?m+|er+)\b(?!-)[,?!\. ]*"#)
  static var handy: [String] {
    let file = Catalog.home.appendingPathComponent(
      "Library/Application Support/com.pais.handy/settings_store.json")
    guard let data = try? Data(contentsOf: file),
      let dict = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
    else { return [] }
    return dict["custom_words"] as? [String] ?? (dict["settings"] as? [String: Any])?[
      "custom_words"] as? [String] ?? []
  }
  static func prompt(_ terms: [DictionaryTerm]) -> String {
    var result = ""
    for term in terms.sorted(by: { $0.uses > $1.uses }) {
      let word = term.term.trimmingCharacters(in: .whitespacesAndNewlines)
      guard !word.isEmpty else { continue }
      let addition = (result.isEmpty ? "" : ", ") + word
      if result.utf8.count + addition.utf8.count + (word.hasSuffix(".") ? 0 : 1) <= 224 {
        result += addition
      }
    }
    return result.isEmpty || result.hasSuffix(".") ? result : result + "."
  }
  static func key(_ s: String) -> String {
    let utf8 = s.utf8
    var ascii = true
    for b in utf8 where b >= 0x80 {
      ascii = false
      break
    }
    if ascii {
      var out = [UInt8]()
      out.reserveCapacity(utf8.count)
      for b in utf8 {
        if b >= 0x41 && b <= 0x5A {
          out.append(b + 32)
        } else if (b >= 0x61 && b <= 0x7A) || (b >= 0x30 && b <= 0x39) {
          out.append(b)
        }
      }
      return String(decoding: out, as: UTF8.self)
    }
    return s.lowercased().folding(options: .diacriticInsensitive, locale: spanish).filter {
      $0.isLetter || $0.isNumber
    }
  }
  static func sound(_ s: String) -> String {
    let src = Array(s.utf8)
    let n = src.count
    var p1 = [UInt8]()
    p1.reserveCapacity(n)
    var i = 0
    while i < n {
      let b = src[i]
      let next: UInt8 = i + 1 < n ? src[i + 1] : 0
      switch b {
      case 0x74 where next == 0x78:
        p1.append(0x6B)
        i += 2
      case 0x70 where next == 0x68:
        p1.append(0x66)
        i += 2
      case 0x71 where next == 0x75:
        p1.append(0x6B)
        i += 2
      case 0x63:
        p1.append(next == 0x65 || next == 0x69 ? 0x73 : 0x6B)
        i += 1
      case 0x76:
        p1.append(0x62)
        i += 1
      case 0x7A:
        p1.append(0x73)
        i += 1
      case 0x78:
        p1.append(0x6B)
        p1.append(0x73)
        i += 1
      case 0x68:
        i += 1
      default:
        p1.append(b)
        i += 1
      }
    }
    var p2 = [UInt8]()
    p2.reserveCapacity(p1.count)
    i = 0
    let m = p1.count
    while i < m {
      let b = p1[i]
      if b == 0x6C && i + 1 < m && p1[i + 1] == 0x6C {
        p2.append(0x69)
        i += 2
      } else if b == 0x79 {
        p2.append(0x69)
        i += 1
      } else {
        p2.append(b)
        i += 1
      }
    }
    var out = [UInt8]()
    out.reserveCapacity(p2.count)
    i = 0
    let k = p2.count
    while i < k {
      let b = p2[i]
      if i + 1 < k && p2[i + 1] == b && (b == 0x69 || b == 0x6D || b == 0x74) {
        out.append(b)
        i += 2
      } else {
        out.append(b)
        i += 1
      }
    }
    return String(decoding: out, as: UTF8.self)
  }
  static func near(_ a: String, _ b: String) -> Bool {
    guard a.first == b.first else { return false }
    let aUTF8 = Array(a.utf8)
    let bUTF8 = Array(b.utf8)
    let allASCII = aUTF8.allSatisfy { $0 < 0x80 } && bUTF8.allSatisfy { $0 < 0x80 }
    if allASCII {
      return nearElements(aUTF8, bUTF8)
    }
    return nearElements(Array(a), Array(b))
  }
  private static func nearElements<T: Equatable>(_ a: [T], _ b: [T]) -> Bool {
    let minLen = min(a.count, b.count)
    guard minLen >= 6, abs(a.count - b.count) <= 2 else { return false }
    let limit = minLen >= 9 ? 2 : 1
    var prev = Array(0...b.count)
    var curr = [Int](repeating: 0, count: b.count + 1)
    for i in 0..<a.count {
      curr[0] = i + 1
      var rowMin = curr[0]
      let c = a[i]
      for j in 0..<b.count {
        let cost = prev[j] + (c == b[j] ? 0 : 1)
        let del = prev[j + 1] + 1
        let ins = curr[j] + 1
        let v = min(cost, min(del, ins))
        curr[j + 1] = v
        if v < rowMin { rowMin = v }
      }
      if rowMin > limit { return false }
      swap(&prev, &curr)
    }
    return prev[b.count] <= limit
  }
  static let common = Set(
    "que gran aqui para con como donde cuando porque desde sobre entre tienes tiene quiero puedes puedo tenemos estamos esta estas hacer tiempo correo trabajo cambiar cambios nada todos ahora siempre gracias tambien antes despues primero segundo clavillo mejor mensaje ejemplo manana prueba cuenta forma parte nuevo nueva punto equipo proyecto estaba mismo cosas mucho cuando"
      .split(separator: " ").map(String.init))
  static func correct(_ text: String, _ terms: [DictionaryTerm], fillers: Bool) -> (
    String, Set<UUID>
  ) {
    var lexicon = [String: Bool]()
    func known(_ s: String) -> Bool {
      let word = s.lowercased()
      if let cached = lexicon[word] { return cached }
      let value: Bool
      if common.contains(key(word)) {
        value = true
      } else {
        value = spellCache.withLock { cache in
          if let hit = cache[word] { return hit }
          let ok = ["es", "en"].contains { language in
            NSSpellChecker.shared.checkSpelling(
              of: word, startingAt: 0, language: language, wrap: false, inSpellDocumentWithTag: 0,
              wordCount: nil
            ).location == NSNotFound
          }
          if cache.count >= 4096 { cache.removeAll(keepingCapacity: true) }
          cache[word] = ok
          return ok
        }
      }
      lexicon[word] = value
      return value
    }
    var result: String
    if fillers {
      let ns = text as NSString
      result = fillerRegex.stringByReplacingMatches(
        in: text, range: NSRange(location: 0, length: ns.length), withTemplate: "")
    } else {
      result = text
    }
    if text.first?.isUppercase == true, result.first?.isLowercase == true {
      result = result.prefix(1).uppercased() + result.dropFirst()
    }
    if terms.isEmpty { return (result.trimmingCharacters(in: .whitespacesAndNewlines), []) }
    let spans = result.ranges(of: /[\p{L}\p{N}]+(?:\/[\p{L}\p{N}]+)*/)
    guard !spans.isEmpty else {
      return (result.trimmingCharacters(in: .whitespacesAndNewlines), [])
    }

    var exactMap = [String: Int]()
    var aliasMap = [String: Int]()
    var targetMap = [String: Int]()
    var phoneticMap = [String: [Int]]()
    var nearByFirst = [Character: [(Int, String)]]()
    var targets = [String]()
    targets.reserveCapacity(terms.count)
    exactMap.reserveCapacity(terms.count)
    targetMap.reserveCapacity(terms.count)
    phoneticMap.reserveCapacity(terms.count)
    for (idx, term) in terms.enumerated() {
      exactMap[term.term] = idx
      for alias in term.soundsLike {
        aliasMap[alias.lowercased()] = idx
      }
      let target = key(term.term)
      targets.append(target)
      if target.count >= 5 {
        targetMap[target] = idx
      }
      let s = sound(target)
      if !s.isEmpty {
        phoneticMap[s, default: []].append(idx)
        if s.count >= 6, let first = s.first {
          nearByFirst[first, default: []].append((idx, s))
        }
      }
    }

    let spanCount = spans.count
    var spanKeys = [String]()
    spanKeys.reserveCapacity(spanCount)
    var spanMultiOK = [Bool]()
    spanMultiOK.reserveCapacity(spanCount)
    var spaceAfter = [Bool](repeating: false, count: spanCount)
    var sentenceBreakBefore = [Bool](repeating: false, count: spanCount)
    for idx in 0..<spanCount {
      let sub = result[spans[idx]]
      let k = key(String(sub))
      spanKeys.append(k)
      spanMultiOK.append(!common.contains(k) && sub.count >= 2)
      if idx + 1 < spanCount {
        let gap = result[spans[idx].upperBound..<spans[idx + 1].lowerBound]
        spaceAfter[idx] = gap.allSatisfy { $0 == " " }
        sentenceBreakBefore[idx + 1] = gap.contains(where: { ".!?".contains($0) })
      }
    }

    var used = Set<UUID>()
    var edits = [(Range<String.Index>, String)]()
    var i = 0
    while i < spanCount {
      var best = 0
      var end = i + 1
      var match: DictionaryTerm?
      var k = ""
      var multiOK = true
      let maxJ = min(i + 6, spanCount)
      for j in i..<maxJ {
        if j > i && !spaceAfter[j - 1] { break }
        k += spanKeys[j]
        multiOK = multiOK && spanMultiOK[j]
        let spanRange = spans[i].lowerBound..<spans[j].upperBound
        let original = String(result[spanRange])
        let lower = original.lowercased()

        var score4Idx: Int?
        if let idx = exactMap[original] { score4Idx = idx }
        if let idx = aliasMap[lower], score4Idx == nil || idx > score4Idx! { score4Idx = idx }
        if let idx = score4Idx {
          best = 4
          match = terms[idx]
          end = j + 1
          continue
        }

        guard best < 4, k.count >= 5, !common.contains(k), j == i || multiOK else { continue }

        var allKnownCached: Bool?
        func isAllKnown() -> Bool {
          if let cached = allKnownCached { return cached }
          let v =
            j == i
            ? known(original)
            : (i...j).allSatisfy { known(String(result[spans[$0]])) }
          allKnownCached = v
          return v
        }

        if let idx = targetMap[k], !isAllKnown() {
          best = 3
          match = terms[idx]
          end = j + 1
          continue
        }

        guard best <= 2 else { continue }
        let phonetic = sound(k)

        if let indices = phoneticMap[phonetic] {
          let isAllKnownVal = isAllKnown()
          let canProperBase =
            j == i && i > 0 && k.count >= 7 && original.first?.isUppercase == true
            && !sentenceBreakBefore[i]
          if !isAllKnownVal {
            if let idx = indices.last {
              best = 2
              match = terms[idx]
              end = j + 1
              continue
            }
          } else if canProperBase {
            if let idx = indices.last(where: {
              targets[$0] != k && terms[$0].term.first?.isUppercase == true
            }) {
              best = 2
              match = terms[idx]
              end = j + 1
              continue
            }
          }
        }

        if best <= 1, j - i <= 1, phonetic.count >= 6, let first = phonetic.first,
          let candidates = nearByFirst[first]
        {
          var matchedIdx: Int?
          for (idx, s) in candidates.reversed() {
            if near(phonetic, s) {
              matchedIdx = idx
              break
            }
          }
          if let idx = matchedIdx, !isAllKnown() {
            best = 1
            match = terms[idx]
            end = j + 1
          }
        }
      }
      if let t = match {
        let range = spans[i].lowerBound..<spans[end - 1].upperBound
        var replacement = t.term
        if result[range].first?.isUppercase == true && (i == 0 || sentenceBreakBefore[i]) {
          replacement = replacement.prefix(1).uppercased() + replacement.dropFirst()
        }
        edits.append((range, replacement))
        used.insert(t.id)
      }
      i = end
    }
    for (r, s) in edits.reversed() { result.replaceSubrange(r, with: s) }
    return (result.trimmingCharacters(in: .whitespacesAndNewlines), used)
  }
}
