import Foundation

struct Deepgram: Client {
  let provider = APIProvider.deepgram
  let endpoint = "https://api.deepgram.com/v1/listen"
  let validation = "https://api.deepgram.com/v1/projects"
  func authorize(_ r: inout URLRequest, _ key: String) {
    r.setValue("Token " + key, forHTTPHeaderField: "Authorization")
  }
  func request(_ c: Clip) throws -> URLRequest {
    var url = URLComponents(string: endpoint)!
    var items = [
      URLQueryItem(name: "model", value: "nova-3"), URLQueryItem(name: "punctuate", value: "true"),
      URLQueryItem(name: "redact_usage", value: "true"),
      URLQueryItem(name: "language", value: c.language ?? "multi"),
    ]
    var budget = 500
    for word in c.words where word.utf8.count + 1 <= budget {
      budget -= word.utf8.count + 1
      items.append(.init(name: "keyterm", value: word))
    }
    url.queryItems = items
    guard let target = url.url else { throw issue(t("Petición incorrecta", "Invalid request")) }
    var r = URLRequest(url: target)
    r.httpMethod = "POST"
    r.httpBody = c.data
    r.setValue("audio/flac", forHTTPHeaderField: "Content-Type")
    return r
  }
  func parse(_ data: Data) throws -> String {
    struct Result: Decodable {
      struct Results: Decodable {
        struct Channel: Decodable {
          struct Alternative: Decodable { let transcript: String }
          let alternatives: [Alternative]
        }
        let channels: [Channel]
      }
      let results: Results
    }
    guard
      let value = try JSONDecoder().decode(Result.self, from: data).results.channels.first?
        .alternatives.first?.transcript
    else { throw issue(t("Respuesta incorrecta", "Invalid response")) }
    return value
  }
}
