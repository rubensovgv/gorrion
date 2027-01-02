import Foundation

enum Network {
  static let session: URLSession = {
    let config = URLSessionConfiguration.ephemeral
    config.timeoutIntervalForResource = 100
    config.urlCache = nil
    config.httpCookieStorage = nil
    return URLSession(configuration: config)
  }()
}
extension APIProvider {
  var client: any Client {
    switch self {
    case .groq: Groq()
    case .openAI: OpenAI()
    case .elevenLabs: ElevenLabs()
    case .gemini: Gemini()
    case .deepgram: Deepgram()
    case .mistral: Mistral()
    }
  }
  var name: String {
    switch self {
    case .groq: "Groq"
    case .openAI: "OpenAI"
    case .elevenLabs: "ElevenLabs"
    case .gemini: "Gemini"
    case .deepgram: "Deepgram"
    case .mistral: "Mistral"
    }
  }
}
struct Clip {
  let data: Data, id: EngineID, language: String?, terms: [DictionaryTerm]
  var words: [String] {
    terms.sorted { $0.uses > $1.uses }.map(\.term).filter {
      !$0.isEmpty && $0.count <= 200 && !$0.contains(where: { $0.isNewline })
    }
  }
}
protocol Client: Sendable {
  var provider: APIProvider { get }
  var endpoint: String { get }
  var validation: String { get }
  var seconds: Int { get }
  func authorize(_ request: inout URLRequest, _ key: String)
  func request(_ clip: Clip) throws -> URLRequest
  func parse(_ data: Data) throws -> String
  func check(_ key: String) async -> APIKeyState
  func run(
    _ audio: [Float], id: EngineID, language: String?, terms: [DictionaryTerm], key: String,
    client: URLSession
  ) async throws -> String
}
extension Client {
  var seconds: Int { 480 }
  func authorize(_ r: inout URLRequest, _ key: String) {
    r.setValue("Bearer " + key, forHTTPHeaderField: "Authorization")
  }
  func warm() async {
    var r = URLRequest(url: URL(string: validation)!, timeoutInterval: 4)
    r.httpMethod = "HEAD"
    do { _ = try await Network.session.data(for: r) } catch { report("warm", error) }
  }
  func check(_ key: String) async -> APIKeyState {
    guard !key.isEmpty, key.utf8.count < 1024, !key.contains(where: { $0.isWhitespace }) else {
      return .invalid
    }
    var r = URLRequest(url: URL(string: validation)!, timeoutInterval: 6)
    authorize(&r, key)
    do {
      let (data, response) = try await Network.session.data(for: r)
      switch (response as? HTTPURLResponse)?.statusCode {
      case 200: return (try? JSONSerialization.jsonObject(with: data)) != nil ? .valid : .unverified
      case 401:
        return String(decoding: data, as: UTF8.self).lowercased().contains("permission")
          ? .unverified : .invalid
      default: return .unverified
      }
    } catch {
      report("check", error)
      return .unverified
    }
  }
  func multipart(_ clip: Clip, _ fields: [(String, String?)]) -> URLRequest {
    let boundary = UUID().uuidString
    var r = URLRequest(url: URL(string: endpoint)!)
    r.httpMethod = "POST"
    r.setValue("multipart/form-data; boundary=" + boundary, forHTTPHeaderField: "Content-Type")
    var body = Data()
    body.reserveCapacity(clip.data.count + 2048)
    func line(_ value: String) { body.append(Data((value + "\r\n").utf8)) }
    for (name, value) in fields {
      if let value, !value.isEmpty {
        line("--" + boundary)
        line("Content-Disposition: form-data; name=\"\(name)\"")
        line("")
        line(value)
      }
    }
    line("--" + boundary)
    line("Content-Disposition: form-data; name=\"file\"; filename=\"audio.flac\"")
    line("Content-Type: audio/flac")
    line("")
    body.append(clip.data)
    line("")
    line("--" + boundary + "--")
    r.httpBody = body
    return r
  }
  func parse(_ data: Data) throws -> String {
    try JSONDecoder().decode(TextResponse.self, from: data).text
  }
  func issue(_ text: String) -> Failure { Failure(provider.name + " · " + text) }
  func run(
    _ audio: [Float], id: EngineID, language: String?, terms: [DictionaryTerm], key: String,
    client: URLSession
  ) async throws -> String {
    var r = try request(.init(data: Audio.flac(audio), id: id, language: language, terms: terms))
    r.timeoutInterval = 10 + Double(audio.count) / 160000
    authorize(&r, key)
    for attempt in 0...1 {
      do {
        let (data, response) = try await client.data(for: r)
        let code = (response as? HTTPURLResponse)?.statusCode ?? 0
        if code == 200 {
          guard data.count < 16_000_000, let text = try? parse(data), !text.contains("\0") else {
            throw issue(t("Respuesta incorrecta", "Invalid response"))
          }
          if provider == .groq { try Groq.inspect(data, language: language, text: text) }
          return text
        }
        if code == 429, provider == .groq { throw RateLimit(response as? HTTPURLResponse) }
        let reason = String(decoding: data.prefix(4096), as: UTF8.self).lowercased()
        if code == 402
          || [
            "insufficient_quota", "quota_exceeded", "insufficient_balance", "insufficient credits",
            "out of credits",
          ].contains(where: reason.contains)
        {
          throw issue(t("Sin saldo", "No credit left"))
        }
        if code == 429, attempt == 0,
          let value = (response as? HTTPURLResponse)?.value(forHTTPHeaderField: "Retry-After"),
          let wait = Double(value), (0...3).contains(wait)
        {
          try await Task.sleep(for: .seconds(wait))
          continue
        }
        if code == 429 { throw issue(t("Límite alcanzado", "Rate limit reached")) }
        if code == 401 || code == 403 || reason.contains("api_key_invalid") {
          throw issue(t("Clave rechazada", "Key rejected"))
        }
        if code < 500 && code != 408 { throw issue(t("Audio rechazado", "Audio rejected")) }
      } catch let e as URLError {
        if e.code == .timedOut { break }
        if ![.networkConnectionLost, .cannotConnectToHost, .badServerResponse].contains(e.code)
          || attempt == 1
        {
          throw issue(t("Sin conexión", "No connection"))
        }
      }
      if attempt == 0 { try await Task.sleep(for: .milliseconds(220)) }
    }
    throw issue(t("No responde", "No response"))
  }
}
private struct TextResponse: Decodable { let text: String }
