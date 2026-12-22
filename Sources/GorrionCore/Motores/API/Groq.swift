import Foundation

struct Groq: Client {
  let provider = APIProvider.groq
  let endpoint = "https://api.groq.com/openai/v1/audio/transcriptions"
  let validation = "https://api.groq.com/openai/v1/models"
  func request(_ c: Clip) -> URLRequest {
    multipart(
      c,
      [
        ("model", c.id == .groqLarge ? "whisper-large-v3" : "whisper-large-v3-turbo"),
        ("temperature", "0"), ("response_format", "verbose_json"), ("language", c.language),
        ("prompt", Words.prompt(c.terms)),
      ])
  }
}
struct BrokenSpeech: Error { let text: String }
extension Groq {
  var seconds: Int { 60 }
  static func inspect(_ data: Data, language: String?, text: String) throws {
    struct Segment: Decodable {
      let text: String, no_speech_prob: Double?, avg_logprob: Double?, compression_ratio: Double?
    }
    struct Result: Decodable { let segments: [Segment]?, language: String? }
    let r = try JSONDecoder().decode(Result.self, from: data)
    for s in r.segments ?? [] {
      if ((s.no_speech_prob ?? 0) > 0.7 && (s.avg_logprob ?? 0) < -0.8)
        || (s.compression_ratio ?? 0) > 2.6
      {
        throw BrokenSpeech(text: text)
      }
    }
  }
}

struct RateLimit: LocalizedError {
  let seconds: Double
  var errorDescription: String? { "Groq · " + t("Límite alcanzado", "Rate limit reached") }
  init(_ response: HTTPURLResponse?) {
    let value =
      response?.value(forHTTPHeaderField: "Retry-After") ?? response?.value(
        forHTTPHeaderField: "x-ratelimit-reset-requests") ?? ""
    let duration = value.matches(of: /([0-9]+(?:\.[0-9]+)?)(ms|s|m|h)/).reduce(0.0) {
      $0 + (Double($1.1) ?? 0)
        * (["ms": 0.001, "s": 1.0, "m": 60.0, "h": 3600.0][String($1.2)] ?? 1)
    }
    seconds = max(0, Double(value) ?? (duration > 0 ? duration : 60))
  }
}
actor Quota {
  private var until = [EngineID: Date]()
  func note(_ id: EngineID, _ delay: Double) {
    until[id] = max(until[id] ?? .distantPast, Date().addingTimeInterval(delay))
  }
  func remaining(_ id: EngineID) -> Double { max(0, until[id]?.timeIntervalSinceNow ?? 0) }
}
actor DictationLimit {
  private(set) var attemptedAPI: EngineID?
  private(set) var apiFailure: String?
  func recordFailure(_ id: EngineID, reason: String) {
    if id == attemptedAPI && apiFailure == nil { apiFailure = reason }
  }
  func recordAPI(_ id: EngineID) {
    if attemptedAPI == nil { attemptedAPI = id }
  }
  private var keys: [APIProvider: Task<String?, Never>] = [:]
  func key(_ provider: APIProvider, pipeline: Pipeline) async -> String? {
    if let task = keys[provider] { return await task.value }
    let task = Task { await pipeline.key(provider) }
    keys[provider] = task
    return await task.value
  }
  var local = false
  private var deadline: Date?
  func preferLocal() { local = true }
  func wait(_ delay: Double) async throws -> Bool {
    if deadline == nil { deadline = Date().addingTimeInterval(15) }
    guard delay <= deadline!.timeIntervalSinceNow else { return false }
    try await Task.sleep(for: .seconds(delay))
    return true
  }
}
