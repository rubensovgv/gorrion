import AppKit
import Foundation

enum Words {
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
    s.lowercased().folding(options: .diacriticInsensitive, locale: Locale(identifier: "es")).filter
    { $0.isLetter || $0.isNumber }
  }
  static func sound(_ s: String) -> String {
    [
      ("tx", "ch"), ("ph", "f"), ("qu", "k"), ("ce", "se"), ("ci", "si"), ("c", "k"), ("v", "b"),
      ("z", "s"),
      ("x", "ks"), ("h", ""), ("ll", "y"), ("y", "i"), ("ii", "i"), ("mm", "m"), ("tt", "t"),
    ].reduce(s) { $0.replacingOccurrences(of: $1.0, with: $1.1) }
  }
  static func near(_ a: String, _ b: String) -> Bool {
    guard min(a.count, b.count) >= 6, abs(a.count - b.count) <= 2, a.first == b.first else {
      return false
    }
    var row = Array(0...b.count)
    for (i, c) in a.enumerated() {
      var next = [i + 1]
      for (j, d) in b.enumerated() {
        next.append(min(row[j] + (c == d ? 0 : 1), row[j + 1] + 1, next[j] + 1))
      }
      row = next
    }
    return row.last! <= (min(a.count, b.count) >= 9 ? 2 : 1)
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
      let value =
        common.contains(key(word))
        || ["es", "en"].contains { language in
          NSSpellChecker.shared.checkSpelling(
            of: word, startingAt: 0, language: language, wrap: false, inSpellDocumentWithTag: 0,
            wordCount: nil
          ).location == NSNotFound
        }
      lexicon[word] = value
      return value
    }
    var result =
      fillers
      ? text.replacingOccurrences(
        of: #"(?i)(?<![\w-])[¿¡]?(?:eh+|em+m+|mmm+|uh+|uh?m+|er+)\b(?!-)[,?!\. ]*"#, with: "",
        options: .regularExpression) : text
    if text.first?.isUppercase == true, result.first?.isLowercase == true {
      result = result.prefix(1).uppercased() + result.dropFirst()
    }
    if terms.isEmpty { return (result.trimmingCharacters(in: .whitespacesAndNewlines), []) }
    let spans = result.ranges(of: /[\p{L}\p{N}]+(?:\/[\p{L}\p{N}]+)*/)
    let rules = terms.map {
      ($0, key($0.term), $0.soundsLike.map { $0.lowercased() }, sound(key($0.term)))
    }
    var used = Set<UUID>()
    var edits = [(Range<String.Index>, String)]()
    var i = 0
    while i < spans.count {
      var best = 0
      var end = i + 1
      var match: DictionaryTerm?
      for j in i..<min(i + 6, spans.count) {
        let original = String(result[spans[i].lowerBound..<spans[j].upperBound])
        if j > i && !result[spans[j - 1].upperBound..<spans[j].lowerBound].allSatisfy({ $0 == " " })
        {
          break
        }
        let k = key(original)
        let phonetic = sound(k)
        for (t, target, aliases, s) in rules {
          var score = 0
          if aliases.contains(original.lowercased()) || original == t.term {
            score = 4
          } else if k.count >= 5 && !common.contains(k)
            && (j == i
              || original.split(separator: " ").allSatisfy({
                !common.contains(key(String($0))) && $0.count >= 2
              }))
          {
            if k == target {
              score = 3
            } else if phonetic == s {
              score = 2
            } else if j - i <= 1 && near(phonetic, s) {
              score = 1
            }
          }
          let properName =
            score == 2 && j == i && i > 0 && k.count >= 7
            && original.first?.isUppercase == true && t.term.first?.isUppercase == true
            && !result[spans[i - 1].upperBound..<spans[i].lowerBound].contains(where: {
              ".!?".contains($0)
            })
          if !properName && score > 0 && score < 4
            && original.split(separator: " ").allSatisfy({ known(String($0)) })
          {
            continue
          }
          if score > 0 && score >= best {
            best = score
            match = t
            end = j + 1
          }
        }
      }
      if let t = match {
        let range = spans[i].lowerBound..<spans[end - 1].upperBound
        var replacement = t.term
        if result[range].first?.isUppercase == true
          && (i == 0
            || result[spans[i - 1].upperBound..<range.lowerBound].contains(where: {
              ".!?".contains($0)
            }))
        {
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
