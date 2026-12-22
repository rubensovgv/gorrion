import Foundation

struct Totals: Codable {
  struct Day: Codable { var local = 0, cloud = 0, count = 0, seconds = 0.0 }
  var days = [String: Day]()
  init() {}
  static func key(_ date: Date) -> String {
    let d = Calendar.current.dateComponents([.year, .month, .day], from: date)
    return String(format: "%04d-%02d-%02d", d.year!, d.month!, d.day!)
  }
  enum CodingKeys: String, CodingKey { case days }
  init(from decoder: Decoder) throws {
    let c = try decoder.container(keyedBy: CodingKeys.self)
    if let values = try? c.decode([String: Day].self, forKey: .days) {
      days = values
      return
    }
    for (date, d) in try c.decode([Date: Day].self, forKey: .days) {
      let key = Self.key(date)
      var v = days[key] ?? Day()
      v.cloud += d.cloud
      v.local += d.local
      v.seconds += d.seconds
      v.count += d.count
      days[key] = v
    }
  }
  mutating func add(_ entry: HistoryEntry) {
    let date = Self.key(entry.createdAt)
    let words = entry.text.split(whereSeparator: { $0.isWhitespace }).count
    guard words > 0 else { return }
    var d = days[date] ?? Day()
    if entry.engine?.isCloud == true { d.cloud += words } else { d.local += words }
    d.count += 1
    d.seconds += entry.duration
    days[date] = d
  }
  var stats: Stats {
    let cal = Calendar.current
    let today = cal.startOfDay(for: .now)
    var result = Stats()
    var last: Date?
    var streak = 0
    for (key, d) in days.sorted(by: { $0.key < $1.key }) {
      let parts = key.split(separator: "-").compactMap { Int($0) }
      guard parts.count == 3,
        let day = cal.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2]))
      else { continue }
      let w = d.local + d.cloud
      result.days.append(.init(day: day, words: w, seconds: d.seconds, dictations: d.count))
      result.wordsTotal += w
      result.wordsLocal += d.local
      result.wordsCloud += d.cloud
      result.secondsTotal += d.seconds
      result.dictationsTotal += d.count
      if cal.isDate(day, inSameDayAs: today) { result.wordsToday += w }
      if cal.isDate(day, equalTo: today, toGranularity: .month) { result.wordsThisMonth += w }
      streak =
        (last.flatMap { cal.dateComponents([.day], from: $0, to: day).day } == 1 ? streak : 0) + 1
      result.bestStreak = max(streak, result.bestStreak)
      last = day
    }
    if let last, cal.isDateInToday(last) || cal.isDateInYesterday(last) {
      result.currentStreak = streak
    }
    result.secondsSaved = max(0, Double(result.wordsTotal) * 1.5 - result.secondsTotal)
    if result.secondsTotal > 0 {
      result.wordsPerMinute = Int(Double(result.wordsTotal) * 60 / result.secondsTotal)
    }
    return result
  }
}
